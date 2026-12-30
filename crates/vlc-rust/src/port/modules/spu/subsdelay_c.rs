//! Pure-Rust port of `videolan/vlc` `modules/spu/subsdelay.c` (Subsdelay SPU filter).
//!
//! Copyright © 2011 VideoLAN (upstream C authors: Yuval Tze)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version, or (where applicable in downstream
//! combinations) the GNU General Public License as published by the Free
//! Software Foundation; either version 2.0 of the License, or (at your option)
//! any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::fmt;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

// ============================================================================
// Module descriptions & configuration keys
// ============================================================================

pub const SUBSDELAY_HELP: &str = "Change subtitle delay";

pub const MODE_TEXT: &str = "Delay calculation mode";
pub const MODE_LONGTEXT: &str = "Absolute delay - add absolute delay to each subtitle. \
    Relative to source delay - multiply subtitle delay. \
    Relative to source content - determine subtitle delay from its content (text).";

pub const FACTOR_TEXT: &str = "Calculation factor";
pub const FACTOR_LONGTEXT: &str =
    "Calculation factor. In Absolute delay mode the factor represents seconds.";

pub const OVERLAP_TEXT: &str = "Maximum overlapping subtitles";
pub const OVERLAP_LONGTEXT: &str = "Maximum number of subtitles allowed at the same time.";

pub const MIN_ALPHA_TEXT: &str = "Minimum alpha value";
pub const MIN_ALPHA_LONGTEXT: &str =
    "Alpha value of the earliest subtitle, where 0 is fully transparent and 255 is fully opaque.";

pub const MIN_STOPS_INTERVAL_TEXT: &str = "Interval between two disappearances";
pub const MIN_STOPS_INTERVAL_LONGTEXT: &str =
    "Minimum time (in milliseconds) that subtitle should stay after its predecessor has disappeared \
    (subtitle delay will be extended to meet this requirement).";

pub const MIN_STOP_START_INTERVAL_TEXT: &str = "Interval between disappearance and appearance";
pub const MIN_STOP_START_INTERVAL_LONGTEXT: &str =
    "Minimum time (in milliseconds) between subtitle disappearance and newer subtitle appearance \
    (earlier subtitle delay will be extended to fill the gap).";

pub const MIN_START_STOP_INTERVAL_TEXT: &str = "Interval between appearance and disappearance";
pub const MIN_START_STOP_INTERVAL_LONGTEXT: &str =
    "Minimum time (in milliseconds) that subtitle should stay after newer subtitle has appeared \
    (earlier subtitle delay will be shortened to avoid the overlap).";

pub const MODE_VALUES: [i32; 3] = [0, 1, 2];
pub const MODE_DESCRIPTIONS: [&str; 3] = [
    "Absolute delay",
    "Relative to source delay",
    "Relative to source content",
];

pub const CFG_PREFIX: &str = "subsdelay-";
pub const CFG_MODE: &str = "subsdelay-mode";
pub const CFG_FACTOR: &str = "subsdelay-factor";
pub const CFG_OVERLAP: &str = "subsdelay-overlap";
pub const CFG_MIN_ALPHA: &str = "subsdelay-min-alpha";
pub const CFG_MIN_STOPS_INTERVAL: &str = "subsdelay-min-stops";
pub const CFG_MIN_STOP_START_INTERVAL: &str = "subsdelay-min-stop-start";
pub const CFG_MIN_START_STOP_INTERVAL: &str = "subsdelay-min-start-stop";

pub const FILTER_OPTIONS: [&str; 3] = ["mode", "factor", "overlap"];

/// Maximum subtitles handled on the heap (`SUBSDELAY_MAX_ENTRIES`).
pub const SUBSDELAY_MAX_ENTRIES: usize = 16;

pub const SUBSDELAY_MODE_ABSOLUTE: i32 = 0;
pub const SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY: i32 = 1;
pub const SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT: i32 = 2;

/// Default temporary stop extension for ephemer subtitles (`20` seconds).
pub const SUBSDELAY_EPHEMER_DELAY_SEC: i64 = 20;
/// Fallback delay when mode is unrecognized (`10` seconds).
pub const SUBSDELAY_FALLBACK_DELAY_SEC: i64 = 10;
/// Trim applied to computed `subpic.stop` (`100` ms).
pub const SUBSDELAY_STOP_TRIM_MS: i64 = 100;

/// Subpicture alignment bitflags mirroring `vlc_subpicture.h`.
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x01;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x02;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x04;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x08;
pub const SUBPICTURE_ALIGN_MASK: i32 = 0x0f;

/// Delay calculation mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SubsdelayMode {
    Absolute = SUBSDELAY_MODE_ABSOLUTE,
    #[default]
    RelativeSourceDelay = SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY,
    RelativeSourceContent = SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT,
}

impl TryFrom<i64> for SubsdelayMode {
    type Error = VlcError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Absolute),
            1 => Ok(Self::RelativeSourceDelay),
            2 => Ok(Self::RelativeSourceContent),
            _ => Err(VlcError::InvalidArg(format!("unknown subsdelay mode: {value}"))),
        }
    }
}

impl From<SubsdelayMode> for i32 {
    fn from(mode: SubsdelayMode) -> Self {
        mode as i32
    }
}

// ============================================================================
// Self-contained Subpicture & Region types mirroring VLC SPU structures
// ============================================================================

/// A styled text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextSegment {
    pub text: String,
}

impl TextSegment {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// A subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureRegion {
    pub x: i32,
    pub y: i32,
    pub align: i32,
    pub is_absolute: bool,
    pub is_in_window: bool,
    pub is_text: bool,
    pub text_segments: Vec<TextSegment>,
}

impl SubpictureRegion {
    pub fn new_text(text: impl Into<String>) -> Self {
        Self {
            x: 0,
            y: 0,
            align: 0,
            is_absolute: false,
            is_in_window: false,
            is_text: true,
            text_segments: vec![TextSegment::new(text)],
        }
    }
}

/// Parameters passed to a subpicture updater (`struct vlc_spu_updater_configuration`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuUpdaterConfig {
    pub pts: VlcTick,
    pub video_src_width: u32,
    pub video_src_height: u32,
    pub video_dst_width: u32,
    pub video_dst_height: u32,
}

/// Dynamic subpicture updater callback (`subpicture_updater_t`).
pub type SubpicUpdaterFn = Box<dyn FnMut(&mut Subpicture, &SpuUpdaterConfig) + Send>;

/// Subpicture unit (`subpicture_t`).
#[derive(Clone)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub is_ephemer: bool,
    pub is_subtitle: bool,
    pub alpha: i32,
    pub regions: Vec<SubpictureRegion>,
    pub updater: Option<Arc<Mutex<SubpicUpdaterFn>>>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            is_ephemer: false,
            is_subtitle: true,
            alpha: 255,
            regions: Vec::new(),
            updater: None,
        }
    }
}

impl fmt::Debug for Subpicture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subpicture")
            .field("start", &self.start)
            .field("stop", &self.stop)
            .field("is_ephemer", &self.is_ephemer)
            .field("is_subtitle", &self.is_subtitle)
            .field("alpha", &self.alpha)
            .field("regions", &self.regions)
            .field("has_updater", &self.updater.is_some())
            .finish()
    }
}

impl Subpicture {
    /// Creates a new subtitle subpicture with an optional text region.
    pub fn new_subtitle(start: VlcTick, stop: VlcTick, text: Option<&str>) -> Self {
        let regions = match text {
            Some(t) => vec![SubpictureRegion::new_text(t)],
            None => Vec::new(),
        };
        Self {
            start,
            stop,
            is_ephemer: false,
            is_subtitle: true,
            alpha: 255,
            regions,
            updater: None,
        }
    }

    /// Attaches a dynamic updater callback.
    pub fn with_updater<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Subpicture, &SpuUpdaterConfig) + Send + 'static,
    {
        self.updater = Some(Arc::new(Mutex::new(Box::new(f))));
        self
    }
}

// ============================================================================
// Filter configuration & heap entries
// ============================================================================

/// Configuration parameters for `SubsdelayFilter` (`filter_sys_t` settings).
#[derive(Debug, Clone, PartialEq)]
pub struct SubsdelayConfig {
    pub mode: i32,
    pub factor: f32,
    pub overlap: i32,
    pub min_alpha: i32,
    pub min_stops_interval: VlcTick,
    pub min_stop_start_interval: VlcTick,
    pub min_start_stop_interval: VlcTick,
}

impl Default for SubsdelayConfig {
    fn default() -> Self {
        Self {
            mode: SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY,
            factor: 2.0,
            overlap: 3,
            min_alpha: 70,
            min_stops_interval: vlc_tick_from_ms(1000),
            min_stop_start_interval: vlc_tick_from_ms(1000),
            min_start_stop_interval: vlc_tick_from_ms(1000),
        }
    }
}

/// Internal heap entry (`subsdelay_heap_entry_t`).
#[derive(Debug)]
struct SubsdelayHeapEntry {
    id: u64,
    subpic: Arc<Mutex<Subpicture>>,
    source: Subpicture,
    attached: bool,
    update_stop: bool,
    update_ephemer: bool,
    update_position: bool,
    check_empty: bool,
    new_stop: VlcTick,
    last_region_x: i32,
    last_region_y: i32,
    last_region_align: i32,
    last_region_absolute: bool,
    last_region_in_window: bool,
    last_region_saved: bool,
}

impl SubsdelayHeapEntry {
    fn new(id: u64, mut source: Subpicture) -> Self {
        let mut cloned = source.clone();
        cloned.updater = None;

        // `source.regions` is kept in sync through `subpic`; avoid sharing mutated state prematurely
        if source.updater.is_some() {
            source.regions.clear();
        }

        let update_ephemer = source.is_ephemer;
        let new_stop = source.stop;

        Self {
            id,
            subpic: Arc::new(Mutex::new(cloned)),
            source,
            attached: true,
            update_stop: true,
            update_ephemer,
            update_position: true,
            check_empty: true,
            new_stop,
            last_region_x: 0,
            last_region_y: 0,
            last_region_align: 0,
            last_region_absolute: false,
            last_region_in_window: false,
            last_region_saved: false,
        }
    }

    fn apply_new_stop(&self) {
        if !self.update_stop {
            if let Ok(mut sp) = self.subpic.lock() {
                sp.stop = self.new_stop - vlc_tick_from_ms(SUBSDELAY_STOP_TRIM_MS);
            }
        }
    }
}

/// Snapshot of a heap entry for inspection and diagnostics.
#[derive(Debug, Clone)]
pub struct HeapEntrySnapshot {
    pub id: u64,
    pub source_start: VlcTick,
    pub source_stop: VlcTick,
    pub new_stop: VlcTick,
    pub subpic_stop: VlcTick,
    pub subpic_alpha: i32,
    pub update_stop: bool,
    pub update_ephemer: bool,
    pub check_empty: bool,
}

/// Subtitle heap (`subsdelay_heap_t`).
#[derive(Debug, Default)]
struct SubsdelayHeap {
    entries: Vec<SubsdelayHeapEntry>,
}

impl SubsdelayHeap {
    fn push(&mut self, id: u64, source: Subpicture) -> Option<usize> {
        if self.entries.len() >= SUBSDELAY_MAX_ENTRIES {
            return None;
        }

        let source_start = source.start;
        let entry = SubsdelayHeapEntry::new(id, source);

        let mut insert_idx = self.entries.len();
        for (idx, existing) in self.entries.iter().enumerate() {
            if existing.source.start > source_start {
                insert_idx = idx;
                break;
            }
        }

        if insert_idx > 0 {
            let prev = &mut self.entries[insert_idx - 1];
            if prev.update_ephemer {
                prev.source.stop = source_start;
                prev.update_ephemer = false;
            }
        }

        self.entries.insert(insert_idx, entry);
        Some(insert_idx)
    }

    fn remove_by_id(&mut self, id: u64) -> Option<SubsdelayHeapEntry> {
        let idx = self.entries.iter().position(|e| e.id == id)?;
        let mut entry = self.entries.remove(idx);
        entry.attached = false;
        Some(entry)
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    /// Counts non-empty subtitles strictly after `idx` whose `source.start <= date`.
    fn count_overlap(&self, idx: usize, date: VlcTick) -> i32 {
        let mut overlaps = 0;
        for curr in self.entries.iter().skip(idx + 1) {
            if curr.source.start > date {
                break;
            }
            if !curr.check_empty {
                overlaps += 1;
            }
        }
        overlaps
    }
}

#[derive(Debug)]
struct SubsdelayInner {
    config: SubsdelayConfig,
    heap: SubsdelayHeap,
    next_id: u64,
}

/// Result returned by [`SubsdelayFilter::filter`].
#[derive(Debug)]
pub enum FilterOutcome {
    /// Subpicture passed through untouched (non-subtitle or heap full).
    Bypass(Subpicture),
    /// Empty subtitle dropped because stop calculation makes empty terminators redundant.
    Dropped,
    /// Subtitle cloned, scheduled onto the heap, and returned as an interactive handle.
    Filtered(SubsdelaySubpicHandle),
}

/// Handle to a filtered subpicture tracked by [`SubsdelayFilter`].
///
/// Mirrors the cloned `subpicture_t *` with attached `SubpicUpdateWrapper` /
/// `SubpicDestroyWrapper` callbacks. Dropping this handle detaches and destroys
/// the corresponding heap entry.
#[derive(Debug)]
pub struct SubsdelaySubpicHandle {
    id: u64,
    subpic: Arc<Mutex<Subpicture>>,
    inner: Weak<Mutex<SubsdelayInner>>,
    destroyed: bool,
}

impl SubsdelaySubpicHandle {
    /// Returns a cloned snapshot of the filtered subpicture.
    pub fn snapshot(&self) -> Subpicture {
        self.subpic
            .lock()
            .map(|sp| sp.clone())
            .unwrap_or_default()
    }

    /// Returns the entry ID in the subsdelay heap.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Runs `SubpicUpdateWrapper` and `SubpicLocalUpdate` for the given configuration.
    pub fn update(&self, cfg: &SpuUpdaterConfig) {
        let Some(inner_arc) = self.inner.upgrade() else {
            return;
        };

        // Phase 1: Save last region metadata and prepare source update under inner lock.
        let prep = {
            let Ok(mut inner) = inner_arc.lock() else {
                return;
            };
            let Some(idx) = inner.heap.index_of(self.id) else {
                return;
            };
            let entry = &mut inner.heap.entries[idx];
            if !entry.attached {
                return;
            }

            entry.last_region_saved = false;
            let has_source_updater = entry.source.updater.is_some();

            if let Ok(mut sp) = entry.subpic.lock() {
                if let Some(region) = sp.regions.first() {
                    entry.last_region_x = region.x;
                    entry.last_region_y = region.y;
                    entry.last_region_align = region.align;
                    entry.last_region_absolute = region.is_absolute;
                    entry.last_region_in_window = region.is_in_window;
                    entry.last_region_saved = true;
                }
                if has_source_updater {
                    sp.regions.clear();
                }
            }

            let new_pts = compute_scaled_pts(
                entry.source.start,
                entry.source.stop,
                entry.new_stop,
                cfg.pts,
            );
            let mut new_cfg = *cfg;
            new_cfg.pts = new_pts;

            entry.source.updater.as_ref().map(|updater| {
                let mut src_copy = entry.source.clone();
                src_copy.updater = None;
                (Arc::clone(updater), src_copy, new_cfg)
            })
        };

        // Phase 2: Invoke external source updater outside `inner` lock to prevent reentrancy deadlocks.
        let updated_regions = if let Some((updater, mut src_copy, new_cfg)) = prep {
            if let Ok(mut f) = updater.lock() {
                (f)(&mut src_copy, &new_cfg);
            }
            Some(src_copy.regions)
        } else {
            None
        };

        // Phase 3: Transfer updated regions and run `SubpicLocalUpdate`.
        if let Ok(mut inner) = inner_arc.lock() {
            if let Some(regions) = updated_regions {
                if let Some(idx) = inner.heap.index_of(self.id) {
                    if let Ok(mut sp) = inner.heap.entries[idx].subpic.lock() {
                        sp.regions = regions;
                    }
                }
            }
            subpic_local_update(&mut inner, self.id, cfg.pts);
        }
    }

    /// Explicitly destroys this cloned subpicture and removes its entry from the heap.
    pub fn destroy(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        if let Some(inner_arc) = self.inner.upgrade() {
            if let Ok(mut inner) = inner_arc.lock() {
                inner.heap.remove_by_id(self.id);
            }
        }
    }
}

impl Drop for SubsdelaySubpicHandle {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// Pure-Rust `subsdelay` subtitle delay SPU filter.
#[derive(Debug, Clone)]
pub struct SubsdelayFilter {
    inner: Arc<Mutex<SubsdelayInner>>,
}

impl Default for SubsdelayFilter {
    fn default() -> Self {
        Self::create()
    }
}

impl SubsdelayFilter {
    /// Creates a subsdelay filter with default VLC configuration (`SubsdelayCreate`).
    pub fn create() -> Self {
        Self::new(SubsdelayConfig::default())
    }

    /// Creates a subsdelay filter with explicit configuration.
    pub fn new(config: SubsdelayConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(SubsdelayInner {
                config,
                heap: SubsdelayHeap::default(),
                next_id: 1,
            })),
        }
    }

    /// Returns a copy of the current configuration.
    pub fn config(&self) -> SubsdelayConfig {
        self.inner
            .lock()
            .map(|g| g.config.clone())
            .unwrap_or_default()
    }

    /// Filters an incoming subpicture (`SubsdelayFilter`).
    pub fn filter(&self, mut subpic: Subpicture) -> FilterOutcome {
        if !subpic.is_subtitle {
            return FilterOutcome::Bypass(subpic);
        }

        if subpic_is_empty(&subpic) {
            return FilterOutcome::Dropped;
        }

        let Ok(mut inner) = self.inner.lock() else {
            return FilterOutcome::Bypass(subpic);
        };

        let id = inner.next_id;
        inner.next_id = inner.next_id.saturating_add(1);

        let Some(insert_idx) = inner.heap.push(id, subpic.clone()) else {
            return FilterOutcome::Bypass(subpic);
        };

        let subpic_arc = Arc::clone(&inner.heap.entries[insert_idx].subpic);
        if let Ok(mut sp) = subpic_arc.lock() {
            if sp.is_ephemer {
                sp.stop = sp.start + vlc_tick_from_sec(SUBSDELAY_EPHEMER_DELAY_SEC);
                sp.is_ephemer = false;
            }
            subpic = sp.clone();
        }
        let _ = subpic;

        enforce_delay_rules(&mut inner);

        FilterOutcome::Filtered(SubsdelaySubpicHandle {
            id,
            subpic: subpic_arc,
            inner: Arc::downgrade(&self.inner),
            destroyed: false,
        })
    }

    /// Handles dynamic parameter updates (`SubsdelayCallback`).
    pub fn set_var(&self, var_name: &str, newval: VlcValue) -> VlcResult<()> {
        let Ok(mut inner) = self.inner.lock() else {
            return Err(VlcError::Generic("subsdelay lock poisoned".to_string()));
        };

        match var_name {
            CFG_MODE => match newval {
                VlcValue::Int(v) => inner.config.mode = v as i32,
                _ => return Err(VlcError::BadVar),
            },
            CFG_FACTOR => match newval {
                VlcValue::Float(v) => inner.config.factor = v,
                _ => return Err(VlcError::BadVar),
            },
            CFG_OVERLAP => match newval {
                VlcValue::Int(v) => inner.config.overlap = v as i32,
                _ => return Err(VlcError::BadVar),
            },
            CFG_MIN_ALPHA => match newval {
                VlcValue::Int(v) => inner.config.min_alpha = v as i32,
                _ => return Err(VlcError::BadVar),
            },
            CFG_MIN_STOPS_INTERVAL => match newval {
                VlcValue::Int(v) => inner.config.min_stops_interval = vlc_tick_from_ms(v),
                _ => return Err(VlcError::BadVar),
            },
            CFG_MIN_STOP_START_INTERVAL => match newval {
                VlcValue::Int(v) => inner.config.min_stop_start_interval = vlc_tick_from_ms(v),
                _ => return Err(VlcError::BadVar),
            },
            CFG_MIN_START_STOP_INTERVAL => match newval {
                VlcValue::Int(v) => inner.config.min_start_stop_interval = vlc_tick_from_ms(v),
                _ => return Err(VlcError::BadVar),
            },
            _ => return Err(VlcError::NoVar),
        }

        recalculate_delays(&mut inner);
        Ok(())
    }

    /// Destroys the filter, restoring original source stop times (`SubsdelayDestroy` / `SubsdelayHeapDestroy`).
    pub fn destroy(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            for entry in &mut inner.heap.entries {
                if let Ok(mut sp) = entry.subpic.lock() {
                    sp.stop = entry.source.stop;
                }
                entry.attached = false;
            }
        }
    }

    /// Returns the number of entries currently on the heap.
    pub fn entry_count(&self) -> usize {
        self.inner.lock().map(|g| g.heap.entries.len()).unwrap_or(0)
    }

    /// Returns snapshots of all entries currently on the heap in chronological order.
    pub fn snapshot_entries(&self) -> Vec<HeapEntrySnapshot> {
        let Ok(inner) = self.inner.lock() else {
            return Vec::new();
        };
        inner
            .heap
            .entries
            .iter()
            .map(|e| {
                let (subpic_stop, subpic_alpha) = e
                    .subpic
                    .lock()
                    .map(|sp| (sp.stop, sp.alpha))
                    .unwrap_or((e.new_stop, e.source.alpha));
                HeapEntrySnapshot {
                    id: e.id,
                    source_start: e.source.start,
                    source_stop: e.source.stop,
                    new_stop: e.new_stop,
                    subpic_stop,
                    subpic_alpha,
                    update_stop: e.update_stop,
                    update_ephemer: e.update_ephemer,
                    check_empty: e.check_empty,
                }
            })
            .collect()
    }
}

// ============================================================================
// Core delay, overlap, alpha & text-ranking algorithms
// ============================================================================

fn compute_scaled_pts(
    source_start: VlcTick,
    source_stop: VlcTick,
    new_stop: VlcTick,
    pts: VlcTick,
) -> VlcTick {
    let denom = new_stop - source_start;
    if denom == 0 {
        return source_start;
    }
    let ratio = ((source_stop - source_start) as f64 * (pts - source_start) as f64) / (denom as f64);
    source_start + (ratio as VlcTick)
}

fn subpic_local_update(inner: &mut SubsdelayInner, entry_id: u64, ts: VlcTick) {
    let Some(idx) = inner.heap.index_of(entry_id) else {
        return;
    };
    if !inner.heap.entries[idx].attached {
        return;
    }

    let check_empty_needed = inner.heap.entries[idx].check_empty;
    if check_empty_needed {
        let is_empty_region = inner.heap.entries[idx]
            .subpic
            .lock()
            .ok()
            .and_then(|sp| sp.regions.first().map(subsdelay_is_text_empty));

        if let Some(empty) = is_empty_region {
            if empty {
                if let Ok(mut sp) = inner.heap.entries[idx].subpic.lock() {
                    sp.is_ephemer = false;
                    sp.stop = sp.start;
                }
                inner.heap.remove_by_id(entry_id);
                return;
            }
            inner.heap.entries[idx].check_empty = false;
        }
    }

    let should_estimate =
        inner.heap.entries[idx].update_stop && !inner.heap.entries[idx].update_ephemer;
    if should_estimate {
        let delay = {
            let entry = &inner.heap.entries[idx];
            let sp_guard = entry.subpic.lock().ok();
            subsdelay_estimate_delay(&inner.config, &entry.source, sp_guard.as_deref())
        };
        inner.heap.entries[idx].new_stop = inner.heap.entries[idx].source.start + delay;
        inner.heap.entries[idx].update_stop = false;
        enforce_delay_rules(inner);
    }

    // Re-locate idx in case enforce_delay_rules ran (order unchanged, idx still valid)
    let Some(idx) = inner.heap.index_of(entry_id) else {
        return;
    };

    let overlapping = inner.heap.count_overlap(idx, ts);
    let source_alpha = inner.heap.entries[idx].source.alpha;
    let alpha = subsdelay_calculate_alpha(
        inner.config.overlap,
        inner.config.min_alpha,
        overlapping,
        source_alpha,
    );

    let entry = &mut inner.heap.entries[idx];
    if let Ok(mut sp) = entry.subpic.lock() {
        sp.alpha = alpha;

        if entry.update_position {
            if let Some(region) = sp.regions.first_mut() {
                region.is_absolute = false;
                region.is_in_window = false;
                region.x = 0;
                region.y = 10;
                region.align = (region.align & !SUBPICTURE_ALIGN_MASK) | SUBPICTURE_ALIGN_BOTTOM;
            }
            entry.update_position = false;
        } else if entry.last_region_saved {
            if let Some(region) = sp.regions.first_mut() {
                region.is_absolute = entry.last_region_absolute;
                region.is_in_window = entry.last_region_in_window;
                region.x = entry.last_region_x;
                region.y = entry.last_region_y;
                region.align = entry.last_region_align;
            }
        }
    }
}

/// Enforces all 4 delay rules across the heap (`SubsdelayEnforceDelayRules`).
fn enforce_delay_rules(inner: &mut SubsdelayInner) {
    let entries = &mut inner.heap.entries;
    let count = entries.len();
    let overlap = inner.config.overlap.max(0) as usize;
    let min_stops_interval = inner.config.min_stops_interval;
    let min_stop_start_interval = inner.config.min_stop_start_interval;
    let min_start_stop_interval = inner.config.min_start_stop_interval;

    // Step 1 - enforce min stops interval rule (extend delays)
    for i in 0..count.saturating_sub(1) {
        let candidate = entries[i].new_stop + min_stops_interval;
        if candidate > entries[i + 1].new_stop {
            entries[i + 1].new_stop = candidate;
        }
    }

    // Step 2 - enforce min stop start interval rule (extend delays)
    for i in 0..count {
        let limit = count.min(i + 1 + overlap);
        for j in (i + 1)..limit {
            let offset = entries[j].source.start - entries[i].new_stop;
            if offset <= 0 {
                continue;
            }
            if offset < min_stop_start_interval {
                entries[i].new_stop = entries[j].source.start;
            }
            break;
        }
    }

    // Step 3 - enforce min start stop interval rule (shorten delays)
    for i in 0..count {
        let limit = count.min(i + 1 + overlap);
        for j in (i + 1)..limit {
            let offset = entries[i].new_stop - entries[j].source.start;
            if offset <= 0 {
                break;
            }
            if offset < min_start_stop_interval {
                entries[i].new_stop = entries[j].source.start;
                break;
            }
        }
    }

    // Step 4 - enforce max overlapping rule (shorten delays)
    for i in 0..count.saturating_sub(overlap) {
        let cut = entries[i + overlap].source.start;
        if cut < entries[i].new_stop {
            entries[i].new_stop = cut;
        }
    }

    // Finally - apply new stop values to subpictures
    for entry in entries.iter() {
        entry.apply_new_stop();
    }
}

/// Recalculates subtitle delays after a parameter change (`SubsdelayRecalculateDelays`).
fn recalculate_delays(inner: &mut SubsdelayInner) {
    for entry in &mut inner.heap.entries {
        if !entry.update_ephemer {
            let sp_guard = entry.subpic.lock().ok();
            let delay = subsdelay_estimate_delay(&inner.config, &entry.source, sp_guard.as_deref());
            entry.new_stop = entry.source.start + delay;
            entry.update_stop = false;
        }
    }

    enforce_delay_rules(inner);
}

/// Estimates new subtitle duration according to its content and mode (`SubsdelayEstimateDelay`).
pub fn subsdelay_estimate_delay(
    config: &SubsdelayConfig,
    source: &Subpicture,
    subpic: Option<&Subpicture>,
) -> VlcTick {
    let mut mode = config.mode;

    if mode == SUBSDELAY_MODE_ABSOLUTE {
        let extra = ((config.factor as f64) * (CLOCK_FREQ as f64)).round() as VlcTick;
        return source.stop - source.start + extra;
    }

    if mode == SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT {
        if let Some(sp) = subpic {
            if let Some(region) = sp.regions.first() {
                if let Some(seg) = region.text_segments.first() {
                    let rank = subsdelay_get_text_rank(&seg.text);
                    return (((config.factor as f64) * (rank as f64)) * (CLOCK_FREQ as f64))
                        .round() as VlcTick;
                }
            }
        }
        // Content is unavailable; fall back to source delay mode.
        mode = SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY;
    }

    if mode == SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY {
        return ((config.factor as f64) * ((source.stop - source.start) as f64)).round()
            as VlcTick;
    }

    vlc_tick_from_sec(SUBSDELAY_FALLBACK_DELAY_SEC)
}

/// Calculates subtitle alpha from source alpha and number of newer overlapping subtitles
/// (`SubsdelayCalculateAlpha`).
pub fn subsdelay_calculate_alpha(
    overlap_max: i32,
    min_alpha: i32,
    mut overlapping: i32,
    source_alpha: i32,
) -> i32 {
    if overlapping > overlap_max - 1 {
        overlapping = (overlap_max - 1).max(0);
    }
    if overlapping < 0 {
        overlapping = 0;
    }

    let new_alpha = match overlap_max {
        1 => 255,
        2 => 255 - overlapping * (255 - min_alpha),
        3 => 255 - overlapping * (255 - min_alpha) / 2,
        _ => 255 - overlapping * (255 - min_alpha) / 3,
    };

    (source_alpha * new_alpha) / 255
}

/// Calculates single word rank according to its length (`SubsdelayGetWordRank`).
pub fn subsdelay_get_word_rank(length: i32) -> i32 {
    const RANK_TABLE: [i32; 20] = [
        300, 300, 300, 330, 363, 399, 438, 481, 529, 581, 639, 702, 772, 849, 933, 1026, 1128,
        1240, 1364, 1500,
    ];

    if length < 1 {
        return 0;
    }
    let clamped = length.min(20) as usize;
    RANK_TABLE[clamped - 1]
}

/// Calculates text rank (`SubsdelayGetTextRank`).
pub fn subsdelay_get_text_rank(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut word_length = 0i32;
    let mut rank = 0i32;
    let mut skip_esc = false;
    let mut skip_tag = false;

    while i < bytes.len() {
        let c = bytes[i];
        i += 1;

        if c == b'\\' && !skip_esc {
            skip_esc = true;
            continue;
        }

        if c == b'<' && !skip_esc {
            skip_tag = true;
            continue;
        }

        if !skip_esc && !skip_tag {
            if matches!(c, b' ' | b',' | b'.' | b'-' | b'?' | b'!') {
                if word_length > 0 {
                    rank += subsdelay_get_word_rank(word_length);
                }
                word_length = 0;
            } else {
                word_length += 1;
            }
        }

        skip_esc = false;

        if c == b'>' {
            skip_tag = false;
        }
    }

    if word_length > 0 {
        rank += subsdelay_get_word_rank(word_length);
    }

    rank
}

/// Checks if a subpicture region's text contains spaces only (`SubsdelayIsTextEmpty`).
pub fn subsdelay_is_text_empty(region: &SubpictureRegion) -> bool {
    if !region.is_text {
        return true;
    }
    for segment in &region.text_segments {
        if segment.text.bytes().any(|b| b != b' ') {
            return false;
        }
    }
    true
}

/// Checks if a subpicture's first region contains empty text (`SubpicIsEmpty`).
pub fn subpic_is_empty(subpic: &Subpicture) -> bool {
    subpic
        .regions
        .first()
        .is_some_and(subsdelay_is_text_empty)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_word_and_text_rank() {
        assert_eq!(subsdelay_get_word_rank(0), 0);
        assert_eq!(subsdelay_get_word_rank(-3), 0);
        assert_eq!(subsdelay_get_word_rank(1), 300);
        assert_eq!(subsdelay_get_word_rank(3), 300);
        assert_eq!(subsdelay_get_word_rank(4), 330);
        assert_eq!(subsdelay_get_word_rank(20), 1500);
        assert_eq!(subsdelay_get_word_rank(42), 1500);

        // "Hi, there!" -> "Hi" (len 2 -> 300) + "there" (len 5 -> 363) = 663
        assert_eq!(subsdelay_get_text_rank("Hi, there!"), 663);
        // Tag skipped after delimiter space: "ok <b>no</b>" -> "ok" (300) + "no" (300)
        assert_eq!(subsdelay_get_text_rank("ok <b>no"), 600);
        // Escaped backslash sequence skips next character
        assert_eq!(subsdelay_get_text_rank("a\\nb"), 300);
    }

    #[test]
    fn test_is_text_empty() {
        let non_text = SubpictureRegion {
            is_text: false,
            text_segments: vec![TextSegment::new("ignored")],
            ..Default::default()
        };
        assert!(subsdelay_is_text_empty(&non_text));

        let spaces_only = SubpictureRegion {
            is_text: true,
            text_segments: vec![TextSegment::new(""), TextSegment::new("   ")],
            ..Default::default()
        };
        assert!(subsdelay_is_text_empty(&spaces_only));

        let non_empty = SubpictureRegion {
            is_text: true,
            text_segments: vec![TextSegment::new("   "), TextSegment::new(" hello ")],
            ..Default::default()
        };
        assert!(!subsdelay_is_text_empty(&non_empty));
    }

    #[test]
    fn test_estimate_delay_and_calculate_alpha() {
        let src = Subpicture::new_subtitle(
            vlc_tick_from_sec(10),
            vlc_tick_from_sec(13),
            Some("hi"),
        );

        let abs_cfg = SubsdelayConfig {
            mode: SUBSDELAY_MODE_ABSOLUTE,
            factor: 1.5,
            ..Default::default()
        };
        assert_eq!(
            subsdelay_estimate_delay(&abs_cfg, &src, Some(&src)),
            vlc_tick_from_ms(4500)
        );

        let rel_cfg = SubsdelayConfig {
            mode: SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY,
            factor: 2.0,
            ..Default::default()
        };
        assert_eq!(
            subsdelay_estimate_delay(&rel_cfg, &src, Some(&src)),
            vlc_tick_from_sec(6)
        );

        // Content mode with text vs fallback when subpic has no regions
        let content_cfg = SubsdelayConfig {
            mode: SUBSDELAY_MODE_RELATIVE_SOURCE_CONTENT,
            factor: 0.01,
            ..Default::default()
        };
        // "hi" rank = 300 -> 0.01 * 300 = 3.0s
        assert_eq!(
            subsdelay_estimate_delay(&content_cfg, &src, Some(&src)),
            vlc_tick_from_sec(3)
        );
        // No subpic -> falls back to relative source delay (0.01 * 3s = 30ms)
        assert_eq!(
            subsdelay_estimate_delay(&content_cfg, &src, None),
            vlc_tick_from_ms(30)
        );

        assert_eq!(subsdelay_calculate_alpha(1, 70, 2, 255), 255);
        assert_eq!(subsdelay_calculate_alpha(2, 70, 1, 255), 70);
        assert_eq!(subsdelay_calculate_alpha(3, 55, 1, 255), 155);
        assert_eq!(subsdelay_calculate_alpha(3, 55, 5, 255), 55);
    }

    #[test]
    fn test_filter_rules_and_ephemer_handling() {
        let cfg = SubsdelayConfig {
            mode: SUBSDELAY_MODE_RELATIVE_SOURCE_DELAY,
            factor: 2.0,
            overlap: 2,
            min_alpha: 70,
            min_stops_interval: vlc_tick_from_ms(1000),
            min_stop_start_interval: vlc_tick_from_ms(500),
            min_start_stop_interval: vlc_tick_from_ms(500),
        };
        let filter = SubsdelayFilter::new(cfg);

        // Non-subtitle bypasses filter
        let mut non_sub = Subpicture::new_subtitle(100, 200, Some("osd"));
        non_sub.is_subtitle = false;
        assert!(matches!(filter.filter(non_sub), FilterOutcome::Bypass(_)));

        // Empty text subtitle is dropped
        let empty_sub = Subpicture::new_subtitle(100, 200, Some("   "));
        assert!(matches!(filter.filter(empty_sub), FilterOutcome::Dropped));

        // Push 3 overlapping subtitles (overlap limit = 2)
        let h1 = match filter.filter(Subpicture::new_subtitle(
            vlc_tick_from_sec(1),
            vlc_tick_from_sec(4),
            Some("first"),
        )) {
            FilterOutcome::Filtered(h) => h,
            _ => panic!("expected filtered h1"),
        };
        let h2 = match filter.filter(Subpicture::new_subtitle(
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(3),
            Some("second"),
        )) {
            FilterOutcome::Filtered(h) => h,
            _ => panic!("expected filtered h2"),
        };
        let h3 = match filter.filter(Subpicture::new_subtitle(
            vlc_tick_from_sec(3),
            vlc_tick_from_sec(4),
            Some("third"),
        )) {
            FilterOutcome::Filtered(h) => h,
            _ => panic!("expected filtered h3"),
        };

        h1.update(&SpuUpdaterConfig {
            pts: vlc_tick_from_sec(1),
            ..Default::default()
        });
        h2.update(&SpuUpdaterConfig {
            pts: vlc_tick_from_sec(2),
            ..Default::default()
        });
        h3.update(&SpuUpdaterConfig {
            pts: vlc_tick_from_sec(3),
            ..Default::default()
        });

        let entries = filter.snapshot_entries();
        assert_eq!(entries.len(), 3);
        // Step 4: overlap = 2 cuts entry 0's new_stop to entry 2's start (3s)
        assert_eq!(entries[0].new_stop, vlc_tick_from_sec(3));
        assert_eq!(entries[0].subpic_stop, vlc_tick_from_ms(2900));
        // Step 1: min_stops_interval (1000ms) pushes entry 1 to >= 4s and entry 2 to >= 5s
        assert!(entries[1].new_stop >= entries[0].new_stop + vlc_tick_from_ms(1000));
        assert!(entries[2].new_stop >= entries[1].new_stop + vlc_tick_from_ms(1000));

        // Position updated on first LocalUpdate
        let snap1 = h1.snapshot();
        assert_eq!(snap1.regions[0].y, 10);
        assert_eq!(
            snap1.regions[0].align & SUBPICTURE_ALIGN_MASK,
            SUBPICTURE_ALIGN_BOTTOM
        );
    }

    #[test]
    fn test_callbacks_and_destroy_lifecycle() {
        let filter = SubsdelayFilter::create();

        let mut eph = Subpicture::new_subtitle(vlc_tick_from_sec(5), 0, Some("ephemer"));
        eph.is_ephemer = true;
        let h_eph = match filter.filter(eph) {
            FilterOutcome::Filtered(h) => h,
            _ => panic!("expected filtered ephemer"),
        };
        assert_eq!(h_eph.snapshot().stop, vlc_tick_from_sec(25));
        assert!(!h_eph.snapshot().is_ephemer);

        // Next subtitle resolves previous ephemer entry's source.stop
        let next = Subpicture::new_subtitle(
            vlc_tick_from_sec(7),
            vlc_tick_from_sec(9),
            Some("next"),
        );
        let h_next = match filter.filter(next) {
            FilterOutcome::Filtered(h) => h,
            _ => panic!("expected filtered next"),
        };
        let entries = filter.snapshot_entries();
        assert_eq!(entries[0].source_stop, vlc_tick_from_sec(7));
        assert!(!entries[0].update_ephemer);

        // Dynamic parameter callback updates factor and recalculates delays
        filter
            .set_var(CFG_FACTOR, VlcValue::Float(3.0))
            .expect("valid factor");
        assert_eq!(
            filter.set_var(CFG_FACTOR, VlcValue::Int(3)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            filter.set_var("subsdelay-unknown", VlcValue::Int(1)),
            Err(VlcError::NoVar)
        );

        let entries_after = filter.snapshot_entries();
        // next: 7s + 3.0 * 2s = 13s
        assert_eq!(entries_after[1].new_stop, vlc_tick_from_sec(13));
        assert_eq!(entries_after[1].subpic_stop, vlc_tick_from_ms(12900));

        // Destroy restores original source stops and dropping removes entries
        filter.destroy();
        assert_eq!(h_next.snapshot().stop, vlc_tick_from_sec(9));

        drop(h_eph);
        drop(h_next);
        assert_eq!(filter.entry_count(), 0);
    }
}
