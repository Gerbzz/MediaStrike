//! Pure-Rust port of `videolan/vlc` `modules/stream_out/duplicate.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/duplicate.c` (~645 LOC)
//! - Copyright (C) 2003-2004 the VideoLAN team
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the `duplicate` (shortcut `dup`) stream output (`sout output` /
//! `sout filter`) module, including:
//! - Configuration chain parsing (`dst`, `select`, `suffix`)
//! - Elementary stream selection grammar (`audio`/`video`/`spu`, `no-*`,
//!   `es=<range>`, `prgm=<range>`/`program=<range>`)
//! - Per-branch ES ID suffixing (`SuffixESID`)
//! - Frame fan-out with zero-copy move on the last branch
//! - `SOUT_STREAM_ID_SPU_HIGHLIGHT` control fan-out
//! - `PCRSelector` barrier synchronization forwarding the minimum PCR across
//!   all duplicated chains once every branch has reported a PCR

use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Sentinel PCR value meaning "unset" (`VLC_TICK_MIN` in `duplicate.c`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "Duplicate stream output";

/// Primary module capability (`set_capability("sout output", 50)`).
pub const MODULE_CAPABILITY: &str = "sout output";

/// Primary module priority.
pub const MODULE_PRIORITY: i32 = 50;

/// Submodule capability (`set_capability("sout filter", 0)`).
pub const SUBMODULE_CAPABILITY: &str = "sout filter";

/// Submodule priority.
pub const SUBMODULE_PRIORITY: i32 = 0;

/// Registered module shortcuts (`add_shortcut("duplicate", "dup")`).
pub const MODULE_SHORTCUTS: &[&str] = &["duplicate", "dup"];

/// Module subcategory identifier (`SUBCAT_SOUT_STREAM`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_STREAM";

/// Control query ID corresponding to `SOUT_STREAM_ID_SPU_HIGHLIGHT`.
pub const SOUT_STREAM_ID_SPU_HIGHLIGHT: i32 = 0x0001;

/// Static descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub submodule_capability: &'static str,
    pub submodule_priority: i32,
    pub shortcuts: &'static [&'static str],
    pub subcategory: &'static str,
}

/// Module descriptor instance for `duplicate`.
pub const DUPLICATE_MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    priority: MODULE_PRIORITY,
    submodule_capability: SUBMODULE_CAPABILITY,
    submodule_priority: SUBMODULE_PRIORITY,
    shortcuts: MODULE_SHORTCUTS,
    subcategory: MODULE_SUBCATEGORY,
};

/// Elementary stream format fields inspected by `duplicate` (`es_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
}

impl EsFormat {
    pub const fn new(cat: EsCategory, codec: VlcFourcc, id: i32, group: i32) -> Self {
        Self {
            cat,
            codec,
            id,
            group,
        }
    }
}

/// Subpicture highlight payload (`vlc_spu_highlight_t`) for
/// `SOUT_STREAM_ID_SPU_HIGHLIGHT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Configuration chain item (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

impl ConfigChainItem {
    pub fn new(name: impl Into<String>, value: Option<impl Into<String>>) -> Self {
        Self {
            name: name.into(),
            value: value.map(Into::into),
        }
    }
}

/// Log severity emitted by `duplicate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Logger interface corresponding to `msg_Dbg` / `msg_Err` / `vlc_error`.
pub trait SoutLogger {
    fn log(&mut self, level: LogLevel, msg: &str);
}

/// No-op logger for callers that do not collect diagnostics.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopLogger;

impl SoutLogger for NoopLogger {
    fn log(&mut self, _level: LogLevel, _msg: &str) {}
}

/// In-memory logger useful for diagnostics and unit tests.
#[derive(Debug, Default, Clone)]
pub struct VecLogger {
    pub entries: Vec<(LogLevel, String)>,
}

impl SoutLogger for VecLogger {
    fn log(&mut self, level: LogLevel, msg: &str) {
        self.entries.push((level, msg.to_string()));
    }
}

/// Control queries handled by `Control` in `duplicate.c`.
pub enum SoutControlQuery<'a, Id> {
    SpuHighlight {
        id: &'a mut Id,
        highlight: &'a SpuHighlight,
    },
    Other {
        query: i32,
    },
}

/// Abstract stream output stage (`sout_stream_t` + `sout_stream_operations`).
pub trait SoutStream {
    type Id;

    fn add(&mut self, fmt: &EsFormat, es_id: &str) -> Option<Self::Id>;
    fn del(&mut self, id: Self::Id);
    fn send(&mut self, id: &mut Self::Id, frame: VlcFrame) -> VlcResult<()>;
    fn set_pcr(&mut self, pcr: VlcTick);

    fn flush(&mut self, _id: &mut Self::Id) {}

    fn control_spu_highlight(
        &mut self,
        _id: &mut Self::Id,
        _highlight: &SpuHighlight,
    ) -> VlcResult<()> {
        Err(VlcError::Generic("unsupported sout control".to_string()))
    }

    fn close(&mut self) {}
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shared PCR barrier coordinator across all `PcrSelector` branch endpoints.
///
/// Matches `PCRSelectorSetPCR` in `duplicate.c`: each duplicated chain writes
/// its PCR into its own slot; once every active branch has reported a PCR other
/// than `VLC_TICK_MIN`, the minimum PCR across all branches is forwarded to
/// `next` and all branch slots are reset to `VLC_TICK_MIN`.
#[derive(Debug)]
pub struct PcrSelectorHub<N> {
    pcrs: Mutex<Vec<VlcTick>>,
    next: Mutex<N>,
}

impl<N> PcrSelectorHub<N> {
    pub fn new(next: N) -> Self {
        Self {
            pcrs: Mutex::new(Vec::new()),
            next: Mutex::new(next),
        }
    }

    /// Access the downstream `next` stream (`p_stream->p_next`).
    pub fn next(&self) -> &Mutex<N> {
        &self.next
    }

    /// Snapshot of current per-branch PCR values (testing/inspection helper).
    pub fn branch_pcrs(&self) -> Vec<VlcTick> {
        lock_unpoisoned(&self.pcrs).clone()
    }

    fn reserve_slot(&self) -> usize {
        let mut pcrs = lock_unpoisoned(&self.pcrs);
        let slot = pcrs.len();
        pcrs.push(VLC_TICK_MIN);
        slot
    }

    fn rollback_slot(&self, slot: usize) {
        let mut pcrs = lock_unpoisoned(&self.pcrs);
        if slot + 1 == pcrs.len() {
            pcrs.pop();
        }
    }
}

/// Endpoint of a single duplicated `sout` chain before rejoining `p_next`.
///
/// Mirrors `PCRSelectorNew` and `PCRSelector*` callbacks in `duplicate.c`.
#[derive(Debug)]
pub struct PcrSelector<N> {
    hub: Arc<PcrSelectorHub<N>>,
    slot: usize,
}

impl<N> Clone for PcrSelector<N> {
    fn clone(&self) -> Self {
        Self {
            hub: Arc::clone(&self.hub),
            slot: self.slot,
        }
    }
}

impl<N: SoutStream> SoutStream for PcrSelector<N> {
    type Id = N::Id;

    fn add(&mut self, fmt: &EsFormat, es_id: &str) -> Option<Self::Id> {
        lock_unpoisoned(&self.hub.next).add(fmt, es_id)
    }

    fn del(&mut self, id: Self::Id) {
        lock_unpoisoned(&self.hub.next).del(id);
    }

    fn send(&mut self, id: &mut Self::Id, frame: VlcFrame) -> VlcResult<()> {
        lock_unpoisoned(&self.hub.next).send(id, frame)
    }

    fn flush(&mut self, id: &mut Self::Id) {
        lock_unpoisoned(&self.hub.next).flush(id);
    }

    fn control_spu_highlight(
        &mut self,
        id: &mut Self::Id,
        highlight: &SpuHighlight,
    ) -> VlcResult<()> {
        lock_unpoisoned(&self.hub.next).control_spu_highlight(id, highlight)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        let min_pcr = {
            let mut pcrs = lock_unpoisoned(&self.hub.pcrs);
            let mut min_val = pcr;
            for (idx, slot_pcr) in pcrs.iter_mut().enumerate() {
                if idx == self.slot {
                    *slot_pcr = pcr;
                } else if *slot_pcr < min_val {
                    min_val = *slot_pcr;
                }
            }

            // One of the selectors has not received a PCR yet and was
            // defaulted to VLC_TICK_MIN.
            if min_val == VLC_TICK_MIN {
                return;
            }

            // Reset all selectors PCR values.
            for slot_pcr in pcrs.iter_mut() {
                *slot_pcr = VLC_TICK_MIN;
            }

            min_val
        };

        // Forward outside the `pcrs` lock to prevent lock-order inversions.
        lock_unpoisoned(&self.hub.next).set_pcr(min_pcr);
    }
}

/// Per-branch state (`duplicated_stream_t`).
#[derive(Debug)]
pub struct DuplicatedStream<S> {
    pub stream: S,
    pub select_chain: Option<String>,
    pub es_id_suffix: Option<String>,
    pub pcr_slot: Option<usize>,
}

/// Per-ES target binding (`duplicated_id_t`).
#[derive(Debug)]
pub struct DuplicatedId<Id> {
    pub id: Id,
    pub es_id: String,
    pub stream_index: usize,
}

/// Handle returned by `DuplicateSout::add` (`sout_stream_id_sys_t`).
#[derive(Debug)]
pub struct DuplicateStreamId<Id> {
    pub dup_ids: Vec<DuplicatedId<Id>>,
}

/// Pure-Rust `duplicate` stream output module (`sout_stream_sys_t`).
pub struct DuplicateSout<S: SoutStream, N: SoutStream = S> {
    streams: Vec<DuplicatedStream<S>>,
    hub: Option<Arc<PcrSelectorHub<N>>>,
    closed: bool,
}

impl<S: SoutStream, N: SoutStream> DuplicateSout<S, N> {
    /// Opens and configures a `duplicate` stream output instance (`Open` in
    /// `duplicate.c`).
    ///
    /// Processes `dst`, `select`, and `suffix` options sequentially from `cfg`.
    /// When `next` is `Some`, each `dst` chain is terminated with a
    /// `PcrSelector` backed by a shared `PcrSelectorHub`.
    pub fn open<F>(
        cfg: &[ConfigChainItem],
        next: Option<N>,
        mut chain_factory: F,
        logger: &mut dyn SoutLogger,
    ) -> VlcResult<Self>
    where
        F: FnMut(&str, Option<PcrSelector<N>>) -> Option<S>,
    {
        let hub = next.map(|n| Arc::new(PcrSelectorHub::new(n)));
        let mut streams: Vec<DuplicatedStream<S>> = Vec::new();

        for item in cfg {
            if item.name.starts_with("dst") {
                let (selector, slot) = match &hub {
                    Some(h) => {
                        let slot = h.reserve_slot();
                        (
                            Some(PcrSelector {
                                hub: Arc::clone(h),
                                slot,
                            }),
                            Some(slot),
                        )
                    }
                    None => (None, None),
                };

                let dst_val = item.value.as_deref().unwrap_or("");
                logger.log(LogLevel::Debug, &format!(" * adding `{dst_val}'"));

                if let Some(stream) = chain_factory(dst_val, selector) {
                    streams.push(DuplicatedStream {
                        stream,
                        select_chain: None,
                        es_id_suffix: None,
                        pcr_slot: slot,
                    });
                } else if let (Some(h), Some(slot_idx)) = (&hub, slot) {
                    h.rollback_slot(slot_idx);
                }
            } else if item.name.starts_with("select") {
                if let Some(val) = item.value.as_deref()
                    && !val.is_empty()
                {
                    if let Some(last) = streams.last_mut() {
                        logger.log(LogLevel::Debug, &format!(" * apply selection `{val}'"));
                        last.select_chain = Some(val.to_string());
                    } else {
                        logger.log(LogLevel::Error, &format!(" * ignore selection `{val}'"));
                    }
                }
            } else if item.name.starts_with("suffix") {
                if let Some(val) = item.value.as_deref()
                    && !val.is_empty()
                {
                    if let Some(last) = streams.last_mut() {
                        logger.log(LogLevel::Debug, &format!(" * apply ES ID suffix `{val}'"));
                        last.es_id_suffix = Some(val.to_string());
                    } else {
                        logger.log(LogLevel::Error, &format!(" * ignore ES ID suffix `{val}'"));
                    }
                }
            } else {
                logger.log(
                    LogLevel::Error,
                    &format!(" * ignore unknown option `{}'", item.name),
                );
            }
        }

        if streams.is_empty() {
            logger.log(LogLevel::Error, "no destination given");
            return Err(VlcError::Generic("no destination given".to_string()));
        }

        Ok(Self {
            streams,
            hub,
            closed: false,
        })
    }

    /// Number of active duplicated output chains.
    pub fn stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Read-only view of configured duplicated output chains.
    pub fn streams(&self) -> &[DuplicatedStream<S>] {
        &self.streams
    }

    /// Access the shared `PcrSelectorHub`, if opened as a `sout filter`.
    pub fn pcr_hub(&self) -> Option<&Arc<PcrSelectorHub<N>>> {
        self.hub.as_ref()
    }

    /// Registers a new elementary stream across all matching duplicated outputs
    /// (`Add` in `duplicate.c`).
    pub fn add_with_logger(
        &mut self,
        fmt: &EsFormat,
        es_id: &str,
        logger: &mut dyn SoutLogger,
    ) -> Option<DuplicateStreamId<S::Id>> {
        logger.log(
            LogLevel::Debug,
            &format!(
                "duplicated a new stream codec={} (es={} group={})",
                fmt.codec, fmt.id, fmt.group
            ),
        );

        let mut dup_ids = Vec::new();
        for (idx, dup_stream) in self.streams.iter_mut().enumerate() {
            if es_selected(logger, fmt, dup_stream.select_chain.as_deref()) {
                let dup_es_id =
                    suffix_es_id(idx, es_id, dup_stream.es_id_suffix.as_deref());
                match dup_stream.stream.add(fmt, &dup_es_id) {
                    None => {
                        logger.log(LogLevel::Debug, &format!("    - failed for output {idx}"));
                    }
                    Some(next_id) => {
                        logger.log(LogLevel::Debug, &format!("    - added for output {idx}"));
                        dup_ids.push(DuplicatedId {
                            id: next_id,
                            es_id: dup_es_id,
                            stream_index: idx,
                        });
                    }
                }
            } else {
                logger.log(LogLevel::Debug, &format!("    - ignored for output {idx}"));
            }
        }

        if dup_ids.is_empty() {
            None
        } else {
            Some(DuplicateStreamId { dup_ids })
        }
    }

    /// Removes an elementary stream from every duplicated output it was added
    /// to (`Del` in `duplicate.c`).
    pub fn del(&mut self, mut id: DuplicateStreamId<S::Id>) {
        for dup_id in id.dup_ids.drain(..) {
            if let Some(dup_stream) = self.streams.get_mut(dup_id.stream_index) {
                dup_stream.stream.del(dup_id.id);
            }
        }
    }

    /// Duplicates and sends `frame` to every selected output (`Send` in
    /// `duplicate.c`). Moves `frame` on the final branch without cloning.
    pub fn send(
        &mut self,
        id: &mut DuplicateStreamId<S::Id>,
        frame: VlcFrame,
    ) -> VlcResult<()> {
        let count = id.dup_ids.len();
        if count == 0 {
            return Err(VlcError::InvalidArg(
                "DuplicateStreamId has no duplicated outputs".to_string(),
            ));
        }

        let mut pending = Some(frame);
        for (i, dup_id) in id.dup_ids.iter_mut().enumerate() {
            let is_last = i + 1 == count;
            let to_send = if is_last {
                pending.take().ok_or(VlcError::NoMem)?
            } else {
                pending.as_ref().ok_or(VlcError::NoMem)?.clone()
            };

            if let Some(dup_stream) = self.streams.get_mut(dup_id.stream_index) {
                let _ = dup_stream.stream.send(&mut dup_id.id, to_send);
            }
        }

        Ok(())
    }

    /// Forwards PCR to every duplicated output stream (`SetPCR` in `duplicate.c`).
    pub fn set_pcr(&mut self, pcr: VlcTick) {
        for dup_stream in &mut self.streams {
            dup_stream.stream.set_pcr(pcr);
        }
    }

    /// Fans out supported controls (`SOUT_STREAM_ID_SPU_HIGHLIGHT`) to all
    /// duplicated outputs (`Control` in `duplicate.c`).
    pub fn control(&mut self, query: SoutControlQuery<'_, DuplicateStreamId<S::Id>>) -> VlcResult<()> {
        match query {
            SoutControlQuery::SpuHighlight { id, highlight } => {
                for dup_id in &mut id.dup_ids {
                    if let Some(dup_stream) = self.streams.get_mut(dup_id.stream_index) {
                        let _ = dup_stream
                            .stream
                            .control_spu_highlight(&mut dup_id.id, highlight);
                    }
                }
                Ok(())
            }
            SoutControlQuery::Other { .. } => {
                Err(VlcError::Generic("unsupported sout control".to_string()))
            }
        }
    }

    /// Closes all duplicated output chains without closing `next` (`Close` in
    /// `duplicate.c`). Idempotent.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        for dup_stream in &mut self.streams {
            dup_stream.stream.close();
        }
    }
}

impl<S: SoutStream, N: SoutStream> Drop for DuplicateSout<S, N> {
    fn drop(&mut self) {
        self.close();
    }
}

impl<S: SoutStream, N: SoutStream> SoutStream for DuplicateSout<S, N> {
    type Id = DuplicateStreamId<S::Id>;

    fn add(&mut self, fmt: &EsFormat, es_id: &str) -> Option<Self::Id> {
        let mut noop = NoopLogger;
        self.add_with_logger(fmt, es_id, &mut noop)
    }

    fn del(&mut self, id: Self::Id) {
        DuplicateSout::del(self, id);
    }

    fn send(&mut self, id: &mut Self::Id, frame: VlcFrame) -> VlcResult<()> {
        DuplicateSout::send(self, id, frame)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        DuplicateSout::set_pcr(self, pcr);
    }

    fn control_spu_highlight(
        &mut self,
        id: &mut Self::Id,
        highlight: &SpuHighlight,
    ) -> VlcResult<()> {
        self.control(SoutControlQuery::SpuHighlight { id, highlight })
    }

    fn close(&mut self) {
        DuplicateSout::close(self);
    }
}

/// Derives the per-output ES ID string (`SuffixESID` in `duplicate.c`).
///
/// - When `suffix` is `None`:
///   - `stream_index == 0` returns `es_id` unchanged.
///   - `stream_index > 0` returns `"{es_id}/duplicated-stream-{stream_index}"`.
/// - When `suffix` is `Some(sfx)`: returns `"{es_id}/{sfx}"`.
pub fn suffix_es_id(stream_index: usize, es_id: &str, suffix: Option<&str>) -> String {
    match suffix {
        None => {
            if stream_index == 0 {
                es_id.to_string()
            } else {
                format!("{es_id}/duplicated-stream-{stream_index}")
            }
        }
        Some(sfx) => format!("{es_id}/{sfx}"),
    }
}

/// Parses an integer prefix matching C `sscanf(..., "%d", ...)` semantics
/// (leading ASCII whitespace, optional `+`/`-`, followed by ASCII digits).
fn parse_c_int_prefix(s: &str) -> Option<(i32, &str)> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let mut idx = 0;
    if bytes[idx] == b'+' || bytes[idx] == b'-' {
        idx += 1;
    }
    let digit_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == digit_start {
        return None;
    }

    let val: i32 = trimmed[..idx].parse().ok()?;
    Some((val, &trimmed[idx..]))
}

/// Checks whether `num` falls inside `range` (`"N"` or `"A-B"` or `"B-A"`),
/// matching `NumInRange` (`sscanf(psz_range, "%d-%d", ...)`) in `duplicate.c`.
pub fn num_in_range(range: &str, num: i32) -> bool {
    let Some((begin_range, rest)) = parse_c_int_prefix(range) else {
        return false;
    };

    if let Some(after_dash) = rest.strip_prefix('-')
        && let Some((end_range, _)) = parse_c_int_prefix(after_dash)
    {
        return (num >= begin_range && num <= end_range)
            || (begin_range > end_range && num <= begin_range && num >= end_range);
    }

    begin_range == num
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum TriState {
    Untested,
    Failed,
    Succeeded,
}

fn eval_select_token(
    logger: &mut dyn SoutLogger,
    fmt: &EsFormat,
    token: &str,
    cat: &mut TriState,
    es: &mut TriState,
    prgm: &mut TriState,
) {
    if token.starts_with("no-audio") || token.starts_with("noaudio") {
        if *cat == TriState::Untested {
            *cat = if fmt.cat != EsCategory::Audio {
                TriState::Succeeded
            } else {
                TriState::Failed
            };
        }
    } else if token.starts_with("no-video") || token.starts_with("novideo") {
        if *cat == TriState::Untested {
            *cat = if fmt.cat != EsCategory::Video {
                TriState::Succeeded
            } else {
                TriState::Failed
            };
        }
    } else if token.starts_with("no-spu") || token.starts_with("nospu") {
        if *cat == TriState::Untested {
            *cat = if fmt.cat != EsCategory::Spu {
                TriState::Succeeded
            } else {
                TriState::Failed
            };
        }
    } else if token.starts_with("audio") {
        if *cat == TriState::Untested {
            *cat = if fmt.cat == EsCategory::Audio {
                TriState::Succeeded
            } else {
                TriState::Failed
            };
        }
    } else if token.starts_with("video") {
        if *cat == TriState::Untested {
            *cat = if fmt.cat == EsCategory::Video {
                TriState::Succeeded
            } else {
                TriState::Failed
            };
        }
    } else if token.starts_with("spu") {
        if *cat == TriState::Untested {
            *cat = if fmt.cat == EsCategory::Spu {
                TriState::Succeeded
            } else {
                TriState::Failed
            };
        }
    } else if let Some((key, arg)) = token.split_once('=') {
        match key {
            "no-es" | "noes" => {
                if *es == TriState::Untested {
                    *es = if num_in_range(arg, fmt.id) {
                        TriState::Failed
                    } else {
                        TriState::Untested
                    };
                }
            }
            "es" => {
                if *es == TriState::Untested {
                    *es = if num_in_range(arg, fmt.id) {
                        TriState::Succeeded
                    } else {
                        TriState::Untested
                    };
                }
            }
            "no-prgm" | "noprgm" | "no-program" | "noprogram" => {
                if fmt.group >= 0 && *prgm == TriState::Untested {
                    *prgm = if num_in_range(arg, fmt.group) {
                        TriState::Failed
                    } else {
                        TriState::Untested
                    };
                }
            }
            "prgm" | "program" => {
                if fmt.group >= 0 && *prgm == TriState::Untested {
                    *prgm = if num_in_range(arg, fmt.group) {
                        TriState::Succeeded
                    } else {
                        TriState::Untested
                    };
                }
            }
            _ => {}
        }
    } else {
        logger.log(LogLevel::Error, &format!("unknown args ({token})"));
    }
}

/// Evaluates whether an elementary stream matches a `select=` expression
/// (`ESSelected` in `duplicate.c`).
///
/// Empty or `None` selection strings match every ES. Non-empty strings accept
/// comma-separated tokens:
/// - `(no-)audio`, `(no-)video`, `(no-)spu`
/// - `(no-)es=<start>-<end>` or `(no-)es=<num>`
/// - `(no-)prgm=<start>-<end>` / `(no-)program=<start>-<end>` (or single `<num>`)
pub fn es_selected(
    logger: &mut dyn SoutLogger,
    fmt: &EsFormat,
    select: Option<&str>,
) -> bool {
    let Some(select) = select else {
        return true;
    };
    if select.is_empty() {
        return true;
    }

    let mut cat = TriState::Untested;
    let mut es = TriState::Untested;
    let mut prgm = TriState::Untested;

    let mut rest = select;
    while !rest.is_empty() {
        rest = rest.trim_start_matches([' ', '\t']);
        if let Some(comma_idx) = rest.find(',') {
            if comma_idx == 0 {
                rest = &rest[1..];
                continue;
            }
            let token = &rest[..comma_idx];
            rest = &rest[comma_idx + 1..];
            eval_select_token(logger, fmt, token, &mut cat, &mut es, &mut prgm);
        } else {
            let token = rest;
            rest = "";
            eval_select_token(logger, fmt, token, &mut cat, &mut es, &mut prgm);
        }
    }

    cat == TriState::Succeeded || es == TriState::Succeeded || prgm == TriState::Succeeded
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct MockSinkState {
        added: Vec<(EsFormat, String)>,
        deleted: Vec<usize>,
        sent: Vec<(usize, Vec<u8>)>,
        pcrs: Vec<VlcTick>,
        highlights: Vec<(usize, SpuHighlight)>,
        closed: bool,
        reject_add: bool,
    }

    struct MockBranch {
        state: Rc<RefCell<MockSinkState>>,
        selector: Option<PcrSelector<MockNext>>,
        next_id: usize,
    }

    impl SoutStream for MockBranch {
        type Id = (usize, Option<usize>);

        fn add(&mut self, fmt: &EsFormat, es_id: &str) -> Option<Self::Id> {
            if self.state.borrow().reject_add {
                return None;
            }
            let id = self.next_id;
            self.next_id += 1;
            self.state.borrow_mut().added.push((*fmt, es_id.to_string()));
            let inner = self.selector.as_mut().and_then(|s| s.add(fmt, es_id));
            Some((id, inner))
        }

        fn del(&mut self, id: Self::Id) {
            self.state.borrow_mut().deleted.push(id.0);
            if let (Some(sel), Some(inner)) = (&mut self.selector, id.1) {
                sel.del(inner);
            }
        }

        fn send(&mut self, id: &mut Self::Id, frame: VlcFrame) -> VlcResult<()> {
            self.state.borrow_mut().sent.push((id.0, frame.data.clone()));
            if let (Some(sel), Some(inner)) = (&mut self.selector, id.1.as_mut()) {
                sel.send(inner, frame)?;
            }
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.state.borrow_mut().pcrs.push(pcr);
            if let Some(sel) = &mut self.selector {
                sel.set_pcr(pcr);
            }
        }

        fn control_spu_highlight(
            &mut self,
            id: &mut Self::Id,
            highlight: &SpuHighlight,
        ) -> VlcResult<()> {
            self.state.borrow_mut().highlights.push((id.0, *highlight));
            if let (Some(sel), Some(inner)) = (&mut self.selector, id.1.as_mut()) {
                sel.control_spu_highlight(inner, highlight)?;
            }
            Ok(())
        }

        fn close(&mut self) {
            self.state.borrow_mut().closed = true;
            if let Some(sel) = &mut self.selector {
                sel.close();
            }
        }
    }

    #[derive(Debug, Default)]
    struct MockNext {
        added: Vec<String>,
        deleted: Vec<usize>,
        sent: Vec<(usize, Vec<u8>)>,
        pcrs: Vec<VlcTick>,
        highlights: Vec<(usize, SpuHighlight)>,
        closed: bool,
        next_id: usize,
    }

    impl SoutStream for MockNext {
        type Id = usize;

        fn add(&mut self, _fmt: &EsFormat, es_id: &str) -> Option<Self::Id> {
            let id = self.next_id;
            self.next_id += 1;
            self.added.push(es_id.to_string());
            Some(id)
        }

        fn del(&mut self, id: Self::Id) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: &mut Self::Id, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((*id, frame.data));
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn control_spu_highlight(
            &mut self,
            id: &mut Self::Id,
            highlight: &SpuHighlight,
        ) -> VlcResult<()> {
            self.highlights.push((*id, *highlight));
            Ok(())
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    #[test]
    fn num_in_range_and_suffix_es_id() {
        assert!(num_in_range("42", 42));
        assert!(!num_in_range("42", 41));
        assert!(num_in_range("10-20", 10));
        assert!(num_in_range("10-20", 15));
        assert!(num_in_range("10-20", 20));
        assert!(!num_in_range("10-20", 21));
        assert!(num_in_range("20-10", 15));
        assert!(num_in_range("-5--2", -3));
        assert!(!num_in_range("invalid", 0));
        assert!(!num_in_range("", 0));

        assert_eq!(suffix_es_id(0, "video/0", None), "video/0");
        assert_eq!(
            suffix_es_id(1, "video/0", None),
            "video/0/duplicated-stream-1"
        );
        assert_eq!(suffix_es_id(0, "video/0", Some("hd")), "video/0/hd");
        assert_eq!(suffix_es_id(2, "video/0", Some("sd")), "video/0/sd");
    }

    #[test]
    fn es_selected_categories_ids_and_programs() {
        let mut logger = VecLogger::default();
        let video = EsFormat::new(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
            101,
            5,
        );
        let audio = EsFormat::new(
            EsCategory::Audio,
            VlcFourcc::from_bytes(*b"mp4a"),
            102,
            5,
        );
        let spu = EsFormat::new(
            EsCategory::Spu,
            VlcFourcc::from_bytes(*b"subt"),
            103,
            -1,
        );

        assert!(es_selected(&mut logger, &video, None));
        assert!(es_selected(&mut logger, &video, Some("")));
        assert!(es_selected(&mut logger, &video, Some("video")));
        assert!(!es_selected(&mut logger, &audio, Some("video")));
        assert!(es_selected(&mut logger, &audio, Some("no-video")));
        assert!(!es_selected(&mut logger, &spu, Some("nospu")));
        assert!(es_selected(&mut logger, &video, Some("es=100-105")));
        assert!(!es_selected(
            &mut logger,
            &video,
            Some("no-es=101,es=100-105")
        ));
        assert!(es_selected(&mut logger, &audio, Some("program=5")));
        assert!(!es_selected(&mut logger, &spu, Some("program=5")));
        assert!(!es_selected(
            &mut logger,
            &audio,
            Some("no-prgm=5,prgm=1-10")
        ));
        assert!(!es_selected(&mut logger, &video, Some("bogus")));
        assert!(logger
            .entries
            .iter()
            .any(|(lvl, msg)| *lvl == LogLevel::Error && msg == "unknown args (bogus)"));
    }

    #[test]
    fn open_requires_destination_and_ignores_early_options() {
        let mut logger = VecLogger::default();
        let cfg = vec![
            ConfigChainItem::new("select", Some("video")),
            ConfigChainItem::new("suffix", Some("main")),
            ConfigChainItem::new("unknown_opt", Some("1")),
        ];
        let res = DuplicateSout::<MockBranch, MockNext>::open(
            &cfg,
            None,
            |_, _| None,
            &mut logger,
        );
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(logger
            .entries
            .iter()
            .any(|(l, m)| *l == LogLevel::Error && m == "no destination given"));
        assert!(logger
            .entries
            .iter()
            .any(|(l, m)| *l == LogLevel::Error && m.contains("ignore selection")));
        assert!(logger
            .entries
            .iter()
            .any(|(l, m)| *l == LogLevel::Error && m.contains("ignore ES ID suffix")));
        assert!(logger
            .entries
            .iter()
            .any(|(l, m)| *l == LogLevel::Error && m.contains("ignore unknown option")));
    }

    #[test]
    fn fanout_send_control_and_pcr_barrier() {
        let mut logger = VecLogger::default();
        let cfg = vec![
            ConfigChainItem::new("dst", Some("std{access=file,dst=a.ts}")),
            ConfigChainItem::new("select", Some("video")),
            ConfigChainItem::new("suffix", Some("primary")),
            ConfigChainItem::new("dst", Some("std{access=file,dst=b.ts}")),
            ConfigChainItem::new("select", Some("video,es=10")),
        ];

        let branch_states: Rc<RefCell<Vec<Rc<RefCell<MockSinkState>>>>> =
            Rc::new(RefCell::new(Vec::new()));
        let states_ref = Rc::clone(&branch_states);

        let mut dup = DuplicateSout::open(
            &cfg,
            Some(MockNext::default()),
            move |_spec, selector| {
                let st = Rc::new(RefCell::new(MockSinkState::default()));
                states_ref.borrow_mut().push(Rc::clone(&st));
                Some(MockBranch {
                    state: st,
                    selector,
                    next_id: 0,
                })
            },
            &mut logger,
        )
        .expect("duplicate open succeeds");

        assert_eq!(dup.stream_count(), 2);

        let fmt = EsFormat::new(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
            10,
            1,
        );
        let mut es_handle = dup
            .add_with_logger(&fmt, "vid/0", &mut logger)
            .expect("both branches accept video");
        assert_eq!(es_handle.dup_ids.len(), 2);
        assert_eq!(es_handle.dup_ids[0].es_id, "vid/0/primary");
        assert_eq!(
            es_handle.dup_ids[1].es_id,
            "vid/0/duplicated-stream-1"
        );

        let frame = VlcFrame::new(vec![0xAA, 0xBB, 0xCC]);
        dup.send(&mut es_handle, frame).expect("send succeeds");

        let hl = SpuHighlight {
            x_start: 1,
            x_end: 100,
            y_start: 2,
            y_end: 50,
            palette: [1, 2, 3, 4],
        };
        dup.control(SoutControlQuery::SpuHighlight {
            id: &mut es_handle,
            highlight: &hl,
        })
        .expect("SPU highlight control succeeds");

        {
            let states = branch_states.borrow();
            assert_eq!(states[0].borrow().sent, vec![(0, vec![0xAA, 0xBB, 0xCC])]);
            assert_eq!(states[1].borrow().sent, vec![(0, vec![0xAA, 0xBB, 0xCC])]);
            assert_eq!(states[0].borrow().highlights, vec![(0, hl)]);
            assert_eq!(states[1].borrow().highlights, vec![(0, hl)]);
        }

        // Test PCR barrier via individual branch selectors:
        // Branch 0 reports 200 -> next receives nothing yet (branch 1 is unset).
        // Branch 1 reports 150 -> both set, next receives min(200, 150) = 150 and resets.
        dup.streams[0].stream.set_pcr(200);
        {
            let hub = dup.pcr_hub().expect("filter mode has pcr hub");
            assert!(lock_unpoisoned(hub.next()).pcrs.is_empty());
        }
        dup.streams[1].stream.set_pcr(150);
        {
            let hub = dup.pcr_hub().expect("filter mode has pcr hub");
            assert_eq!(lock_unpoisoned(hub.next()).pcrs, vec![150]);
            assert_eq!(hub.branch_pcrs(), vec![VLC_TICK_MIN, VLC_TICK_MIN]);
        }

        // Normal SetPCR fans out same PCR to both branches -> barrier fires once with 500.
        dup.set_pcr(500);
        {
            let hub = dup.pcr_hub().expect("filter mode has pcr hub");
            assert_eq!(lock_unpoisoned(hub.next()).pcrs, vec![150, 500]);
        }

        dup.del(es_handle);
        dup.close();
        {
            let states = branch_states.borrow();
            assert!(states[0].borrow().closed);
            assert!(states[1].borrow().closed);
            let hub = dup.pcr_hub().expect("filter mode has pcr hub");
            assert!(!lock_unpoisoned(hub.next()).closed);
        }
    }
}
