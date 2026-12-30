//! Pure-Rust port of `modules/gui/qt/util/listcache.hpp` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/util/listcache.hpp` (Copyright (C) 2020 VLC authors and VideoLAN, GPL-2.0-or-later)
//! - `modules/gui/qt/util/listcache.hxx` (Copyright (C) 2021 VLC authors and VideoLAN, GPL-2.0-or-later)
//! - `modules/gui/qt/util/listcacheloader.hpp` (Copyright (C) 2020 VLC authors and VideoLAN, GPL-2.0-or-later)
//! - `include/vlc_diffutil.h` / `src/misc/diffutil.c` (Copyright (C) 2022 VLC authors and VideoLAN, LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;
use std::collections::BTreeSet;

/// Sentinel returned by `ListCache::query_count`, `maximum_count`, and `loaded_count`
/// when the cache has not yet been initialized.
pub const COUNT_UNINITIALIZED: isize = -1;

/// Half-open index range `[offset, offset + count)` mirroring upstream `MLRange`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct MlRange {
    pub offset: usize,
    pub count: usize,
}

/// Upstream C++ type alias for [`MlRange`].
pub type MLRange = MlRange;

impl MlRange {
    /// Creates a new `MlRange` starting at `offset` with `count` elements.
    pub const fn new(offset: usize, count: usize) -> Self {
        Self { offset, count }
    }

    /// Returns `true` when `count == 0`.
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Returns `true` if `index` lies inside `[offset, offset + count)`.
    pub const fn contains(&self, index: usize) -> bool {
        index >= self.offset && index < self.offset.saturating_add(self.count)
    }

    /// Resets the range to `(0, 0)`.
    pub fn reset(&mut self) {
        self.offset = 0;
        self.count = 0;
    }

    /// Returns the overlapping range of `self` and `other`, matching upstream `MLRange::overlap`.
    pub fn overlap(&self, other: &Self) -> Self {
        if self.is_empty() || other.is_empty() {
            return Self::default();
        }
        if self.contains(other.offset) {
            Self::new(other.offset, self.offset.saturating_add(self.count) - other.offset)
        } else if other.contains(self.offset) {
            Self::new(self.offset, other.offset.saturating_add(other.count) - self.offset)
        } else {
            Self::default()
        }
    }
}

/// Signals emitted by `ListCacheBase` in Qt, represented as strongly typed Rust events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCacheEvent {
    LocalSizeChanged {
        query_size: usize,
        maximum_size: usize,
    },
    LocalDataChanged {
        source_first: usize,
        source_last: usize,
    },
    BeginInsertRows {
        source_first: usize,
        source_last: usize,
    },
    EndInsertRows,
    BeginRemoveRows {
        source_first: usize,
        source_last: usize,
    },
    EndRemoveRows,
    BeginMoveRows {
        source_first: usize,
        source_last: usize,
        destination: usize,
    },
    EndMoveRows,
}

/// Base signal collector mirroring `ListCacheBase`.
#[derive(Debug, Default)]
pub struct ListCacheBase {
    events: Vec<ListCacheEvent>,
}

impl ListCacheBase {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn emit(&mut self, event: ListCacheEvent) {
        self.events.push(event);
    }

    pub fn events(&self) -> &[ListCacheEvent] {
        &self.events
    }

    pub fn drain_events(&mut self) -> Vec<ListCacheEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }
}

/// Completion payload produced by an asynchronous [`ListCacheLoader`] task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaderCompletion<T> {
    Count {
        task_id: u64,
        count: usize,
    },
    Load {
        task_id: u64,
        data: Vec<T>,
    },
    CountAndLoad {
        task_id: u64,
        count: usize,
        data: Vec<T>,
    },
}

/// Loader interface mirroring `ListCacheLoader<T>`.
pub trait ListCacheLoader<T> {
    fn cancel_task(&mut self, task_id: u64);
    fn count_task(&mut self) -> u64;
    fn load_task(&mut self, offset: usize, limit: usize) -> u64;
    fn count_and_load_task(&mut self, offset: usize, limit: usize) -> u64;

    /// Drains any completed task results queued for delivery on the UI thread.
    fn take_completions(&mut self) -> Vec<LoaderCompletion<T>> {
        Vec::new()
    }
}

/// Cached slice snapshot mirroring `ListCache<T>::CacheData`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheData<T> {
    pub list: Vec<T>,
    /// Number of items visible for the current `(offset, limit)` query:
    /// `min(maximum_count - offset, limit)` (or `maximum_count - offset` when `limit == 0`).
    pub query_count: usize,
    /// Total number of items in the underlying table/model.
    pub maximum_count: usize,
    /// Number of items currently loaded into `list`.
    pub loaded_count: usize,
}

impl<T> CacheData<T> {
    pub fn new(list: Vec<T>, query_count: usize, maximum_count: usize) -> Self {
        let loaded_count = list.len();
        Self {
            list,
            query_count,
            maximum_count,
            loaded_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartialIndexRedirectOp {
    Add { x: usize },
    Del,
}

#[derive(Debug, Clone, Copy)]
struct PartialIndexRedirect {
    op: PartialIndexRedirectOp,
    index: usize,
    count: usize,
}

impl PartialIndexRedirect {
    const fn new_del(index: usize, count: usize) -> Self {
        Self {
            op: PartialIndexRedirectOp::Del,
            index,
            count,
        }
    }

    const fn new_add(index: usize, count: usize, x: usize) -> Self {
        Self {
            op: PartialIndexRedirectOp::Add { x },
            index,
            count,
        }
    }
}

impl PartialEq for PartialIndexRedirect {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl Eq for PartialIndexRedirect {}

impl Ord for PartialIndexRedirect {
    fn cmp(&self, other: &Self) -> Ordering {
        self.index.cmp(&other.index)
    }
}

impl PartialOrd for PartialIndexRedirect {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// ============================================================================
// Self-contained Myers diffutil (from `vlc_diffutil.h` / `src/misc/diffutil.c`)
// ============================================================================

#[derive(Debug, Clone, Copy, Default)]
struct SnakePoint {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy)]
struct DiffBox {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    size: i32,
    delta: i32,
}

struct DiffContext<'a, T> {
    old_list: &'a [T],
    new_list: &'a [T],
    compare: fn(&T, &T) -> bool,
    z: i32,
    forward: Vec<i32>,
    backward: Vec<i32>,
}

impl<'a, T> DiffContext<'a, T> {
    fn is_same(&self, old_idx: i32, new_idx: i32) -> bool {
        (self.compare)(&self.old_list[old_idx as usize], &self.new_list[new_idx as usize])
    }

    fn forwards(&mut self, b: &DiffBox, d: i32) -> Option<[SnakePoint; 2]> {
        let z = self.z;
        let mut k = d;
        while k >= -d {
            let c = k - b.delta;
            let k_minus = (k - 1).rem_euclid(z) as usize;
            let k_plus = (k + 1).rem_euclid(z) as usize;

            let (px, mut x) = if k == -d || (k != d && self.forward[k_minus] < self.forward[k_plus]) {
                let px = self.forward[k_plus];
                (px, px)
            } else {
                let px = self.forward[k_minus];
                (px, px + 1)
            };

            let mut y = b.top + (x - b.left) - k;
            let py = if d == 0 || x != px { y } else { y - 1 };

            while x < b.right && y < b.bottom && self.is_same(x, y) {
                x += 1;
                y += 1;
            }
            let k_idx = k.rem_euclid(z) as usize;
            self.forward[k_idx] = x;

            if b.delta.rem_euclid(2) != 0 && -(d - 1) <= c && c <= d - 1 {
                let c_idx = c.rem_euclid(z) as usize;
                if y >= self.backward[c_idx] {
                    return Some([
                        SnakePoint { x: px, y: py },
                        SnakePoint { x, y },
                    ]);
                }
            }
            k -= 2;
        }
        None
    }

    fn backward(&mut self, b: &DiffBox, d: i32) -> Option<[SnakePoint; 2]> {
        let z = self.z;
        let mut c = d;
        while c >= -d {
            let k = c + b.delta;
            let c_minus = (c - 1).rem_euclid(z) as usize;
            let c_plus = (c + 1).rem_euclid(z) as usize;

            let (py, mut y) = if c == -d || (c != d && self.backward[c_minus] > self.backward[c_plus]) {
                let py = self.backward[c_plus];
                (py, py)
            } else {
                let py = self.backward[c_minus];
                (py, py - 1)
            };

            let mut x = b.left + (y - b.top) + k;
            let px = if d == 0 || y != py { x } else { x + 1 };

            while x > b.left && y > b.top && self.is_same(x - 1, y - 1) {
                x -= 1;
                y -= 1;
            }
            let c_idx = c.rem_euclid(z) as usize;
            self.backward[c_idx] = y;

            if b.delta.rem_euclid(2) == 0 && -d <= k && k <= d {
                let k_idx = k.rem_euclid(z) as usize;
                if x <= self.forward[k_idx] {
                    return Some([
                        SnakePoint { x, y },
                        SnakePoint { x: px, y: py },
                    ]);
                }
            }
            c -= 2;
        }
        None
    }

    fn find_mid_point(&mut self, b: &DiffBox) -> Option<[SnakePoint; 2]> {
        if b.size == 0 {
            return None;
        }
        let boxmax = (b.size + 1) / 2;
        self.forward[1] = b.left;
        self.backward[1] = b.bottom;

        for i in 0..=boxmax {
            if let Some(s) = self.forwards(b, i) {
                return Some(s);
            }
            if let Some(s) = self.backward(b, i) {
                return Some(s);
            }
        }
        None
    }

    fn find_path(&mut self, left: i32, top: i32, right: i32, bottom: i32) -> Option<Vec<SnakePoint>> {
        let width = right - left;
        let height = bottom - top;
        let b = DiffBox {
            left,
            right,
            top,
            bottom,
            size: width + height,
            delta: width - height,
        };

        let snake = self.find_mid_point(&b)?;
        let head = self.find_path(b.left, b.top, snake[0].x, snake[0].y);
        let tail = self.find_path(snake[1].x, snake[1].y, b.right, b.bottom);

        let mut merged = match head {
            Some(h) => h,
            None => vec![snake[0]],
        };
        match tail {
            Some(t) => merged.extend(t),
            None => merged.push(snake[1]),
        }
        Some(merged)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiffOpKind {
    Insert { x: u32, y: u32, index: u32 },
    Remove { x: u32, y: u32, index: u32 },
    Move { from: u32, to: u32, x: u32, y: u32 },
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiffChange {
    kind: DiffOpKind,
    count: u32,
}

fn build_diff_changes<T>(
    old_list: &[T],
    new_list: &[T],
    compare: fn(&T, &T) -> bool,
    use_move: bool,
) -> Vec<DiffChange> {
    let old_size = old_list.len() as i32;
    let new_size = new_list.len() as i32;
    if old_size == 0 && new_size == 0 {
        return Vec::new();
    }

    let z = 2 * (old_size + new_size) + 1;
    let mut ctx = DiffContext {
        old_list,
        new_list,
        compare,
        z,
        forward: vec![0; z as usize],
        backward: vec![0; z as usize],
    };

    let Some(snake) = ctx.find_path(0, 0, old_size, new_size) else {
        return Vec::new();
    };

    let mut result: Vec<DiffChange> = Vec::new();
    let mut head: u32 = 0;
    let mut count_insert: u32 = 0;
    let mut count_remove: u32 = 0;

    let push_insert = |result: &mut Vec<DiffChange>,
                       head: &mut u32,
                       count_insert: &mut u32,
                       old_pos: u32,
                       new_pos: u32| {
        if !use_move {
            if let Some(prev) = result.last_mut() {
                if let DiffOpKind::Insert { y, .. } = prev.kind {
                    if y + prev.count == new_pos {
                        *head += 1;
                        prev.count += 1;
                        return;
                    }
                }
            }
        }
        result.push(DiffChange {
            kind: DiffOpKind::Insert {
                x: old_pos,
                y: new_pos,
                index: *head,
            },
            count: 1,
        });
        *head += 1;
        *count_insert += 1;
    };

    let push_remove = |result: &mut Vec<DiffChange>,
                       head: u32,
                       count_remove: &mut u32,
                       old_pos: u32,
                       new_pos: u32| {
        if !use_move {
            if let Some(prev) = result.last_mut() {
                if let DiffOpKind::Remove { x, .. } = prev.kind {
                    if x + prev.count == old_pos {
                        prev.count += 1;
                        return;
                    }
                }
            }
        }
        result.push(DiffChange {
            kind: DiffOpKind::Remove {
                x: old_pos,
                y: new_pos,
                index: head,
            },
            count: 1,
        });
        *count_remove += 1;
    };

    for i in 1..snake.len() {
        let mut x1 = snake[i - 1].x;
        let mut y1 = snake[i - 1].y;
        let x2 = snake[i].x;
        let y2 = snake[i].y;

        while x1 < x2 && y1 < y2 && compare(&old_list[x1 as usize], &new_list[y1 as usize]) {
            head += 1;
            x1 += 1;
            y1 += 1;
        }

        let sign = (x2 - x1) - (y2 - y1);
        if sign < 0 {
            push_insert(&mut result, &mut head, &mut count_insert, x1 as u32, y1 as u32);
            y1 += 1;
        } else if sign > 0 {
            push_remove(&mut result, head, &mut count_remove, x1 as u32, y1 as u32);
            x1 += 1;
        }

        while x1 < x2 && y1 < y2 && compare(&old_list[x1 as usize], &new_list[y1 as usize]) {
            head += 1;
            x1 += 1;
            y1 += 1;
        }
    }

    if use_move {
        let mut prev_idx: Option<usize> = None;
        let len = result.len();
        for i in 0..len {
            match result[i].kind {
                DiffOpKind::Insert { .. } => {
                    count_insert = count_insert.saturating_sub(1);
                }
                DiffOpKind::Remove { .. } => {
                    count_remove = count_remove.saturating_sub(1);
                }
                _ => {}
            }

            match result[i].kind {
                DiffOpKind::Insert {
                    y: ins_y,
                    index: to_x,
                    ..
                } if count_remove > 0 => {
                    let mut delta: i32 = -1;
                    for j in (i + 1)..len {
                        match result[j].kind {
                            DiffOpKind::Remove {
                                x: rem_x,
                                index: from_x,
                                ..
                            } => {
                                if compare(&old_list[rem_x as usize], &new_list[ins_y as usize]) {
                                    result[i].kind = DiffOpKind::Move {
                                        from: (from_x as i32 + delta) as u32,
                                        to: to_x,
                                        x: rem_x,
                                        y: ins_y,
                                    };
                                    result[j].kind = DiffOpKind::Ignore;
                                    count_remove = count_remove.saturating_sub(1);
                                    break;
                                } else {
                                    delta += 1;
                                }
                            }
                            DiffOpKind::Insert { .. } => {
                                delta -= 1;
                            }
                            _ => {}
                        }
                    }
                }
                DiffOpKind::Remove {
                    x: rem_x,
                    index: from_x,
                    ..
                } if count_insert > 0 => {
                    let mut delta: i32 = 1;
                    for j in (i + 1)..len {
                        match result[j].kind {
                            DiffOpKind::Insert {
                                y: ins_y,
                                index: to_x,
                                ..
                            } => {
                                if compare(&old_list[rem_x as usize], &new_list[ins_y as usize]) {
                                    result[i].kind = DiffOpKind::Move {
                                        from: from_x,
                                        to: (to_x as i32 + delta) as u32,
                                        x: rem_x,
                                        y: ins_y,
                                    };
                                    result[j].kind = DiffOpKind::Ignore;
                                    count_insert = count_insert.saturating_sub(1);
                                    break;
                                } else {
                                    delta -= 1;
                                }
                            }
                            DiffOpKind::Remove { .. } => {
                                delta += 1;
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }

            if result[i].kind == DiffOpKind::Ignore {
                continue;
            }

            if let Some(p_idx) = prev_idx {
                let can_merge = match (result[p_idx].kind, result[i].kind) {
                    (
                        DiffOpKind::Insert { index: p_index, .. },
                        DiffOpKind::Insert { index: c_index, .. },
                    ) => c_index == p_index + result[p_idx].count,
                    (
                        DiffOpKind::Remove { index: p_index, .. },
                        DiffOpKind::Remove { index: c_index, .. },
                    ) => c_index == p_index,
                    (
                        DiffOpKind::Move {
                            from: p_from,
                            to: p_to,
                            ..
                        },
                        DiffOpKind::Move {
                            from: c_from,
                            to: c_to,
                            ..
                        },
                    ) => {
                        (c_from == p_from && c_to == p_to)
                            || (c_from == p_from + result[p_idx].count
                                && c_to == p_to + result[p_idx].count)
                    }
                    _ => false,
                };
                if can_merge {
                    result[p_idx].count += 1;
                    result[i].kind = DiffOpKind::Ignore;
                }
            }

            if result[i].kind != DiffOpKind::Ignore {
                prev_idx = Some(i);
            }
        }
    }

    result
}

// ============================================================================
// ListCache<T, L>
// ============================================================================

/// Chunked list cache with incremental diffing and signal emission,
/// mirroring `ListCache<T>` in `modules/gui/qt/util/listcache.hpp`.
pub struct ListCache<T, L>
where
    L: ListCacheLoader<T>,
{
    base: ListCacheBase,
    compare_items: fn(&T, &T) -> bool,
    use_move: bool,
    loader: L,
    chunk_size: usize,
    /// `0` limit means no limit.
    limit: usize,
    offset: usize,
    /// Highest index requested by the view (1-based; `0` means nothing referenced).
    max_refered_index: usize,
    need_reload: bool,
    append_task: u64,
    count_task: u64,
    cached_data: Option<CacheData<T>>,
    old_data: Option<CacheData<T>>,
    range_requested: MlRange,
    // Partial update window state while diffing old_data into cached_data
    partial_index: usize,
    partial_x: usize,
    partial_loaded_count: usize,
    partial_index_redirect: BTreeSet<PartialIndexRedirect>,
}

impl<T, L> ListCache<T, L>
where
    L: ListCacheLoader<T>,
    T: PartialEq,
{
    /// Creates a new `ListCache` using `PartialEq::eq` to compare items.
    pub fn new(
        loader: L,
        use_move: bool,
        limit: usize,
        offset: usize,
        chunk_size: usize,
    ) -> Self {
        Self::with_comparator(loader, use_move, limit, offset, chunk_size, PartialEq::eq)
    }
}

impl<T, L> ListCache<T, L>
where
    L: ListCacheLoader<T>,
{
    pub const COUNT_UNINITIALIZED: isize = COUNT_UNINITIALIZED;

    /// Creates a new `ListCache` with an explicit item identity comparator (mirroring
    /// upstream `ListCache<T>::compareItems`).
    pub fn with_comparator(
        loader: L,
        use_move: bool,
        limit: usize,
        offset: usize,
        chunk_size: usize,
        compare_items: fn(&T, &T) -> bool,
    ) -> Self {
        Self {
            base: ListCacheBase::new(),
            compare_items,
            use_move,
            loader,
            chunk_size,
            limit,
            offset,
            max_refered_index: 0,
            need_reload: false,
            append_task: 0,
            count_task: 0,
            cached_data: None,
            old_data: None,
            range_requested: MlRange::default(),
            partial_index: 0,
            partial_x: 0,
            partial_loaded_count: 0,
            partial_index_redirect: BTreeSet::new(),
        }
    }

    /// Returns a reference to the underlying `ListCacheBase` event log.
    pub fn base(&self) -> &ListCacheBase {
        &self.base
    }

    /// Returns a mutable reference to the underlying `ListCacheBase` event log.
    pub fn base_mut(&mut self) -> &mut ListCacheBase {
        &mut self.base
    }

    /// Drains all emitted `ListCacheEvent`s since the last drain.
    pub fn drain_events(&mut self) -> Vec<ListCacheEvent> {
        self.base.drain_events()
    }

    /// Returns a reference to the loader.
    pub fn loader(&self) -> &L {
        &self.loader
    }

    /// Returns a mutable reference to the loader.
    pub fn loader_mut(&mut self) -> &mut L {
        &mut self.loader
    }

    /// Returns the currently tracked requested range.
    pub const fn range_requested(&self) -> MlRange {
        self.range_requested
    }

    /// Drains any pending completions from the loader and applies them.
    pub fn process_completions(&mut self) {
        let completions = self.loader.take_completions();
        for completion in completions {
            match completion {
                LoaderCompletion::Count { task_id, count } => {
                    if self.count_task == task_id {
                        self.on_count_and_load_completed(task_id, count, Vec::new());
                    }
                }
                LoaderCompletion::Load { task_id, data } => {
                    self.on_load_completed(task_id, data);
                }
                LoaderCompletion::CountAndLoad {
                    task_id,
                    count,
                    data,
                } => {
                    self.on_count_and_load_completed(task_id, count, data);
                }
            }
        }
    }

    fn fixup_index_for_move(&self, mut index: usize) -> usize {
        for hole in &self.partial_index_redirect {
            match hole.op {
                PartialIndexRedirectOp::Del => {
                    if hole.index <= index {
                        index += hole.count;
                    } else {
                        break;
                    }
                }
                PartialIndexRedirectOp::Add { x } => {
                    if hole.index <= index {
                        if hole.count > 0 && index < hole.index + hole.count {
                            return x + (index - hole.index);
                        } else {
                            index -= hole.count;
                        }
                    } else {
                        break;
                    }
                }
            }
        }
        index
    }

    /// Returns the item at `index` if locally loaded, without invoking the loader.
    pub fn get(&self, index: usize) -> Option<&T> {
        if let Some(ref old_data) = self.old_data {
            if let Some(ref cached_data) = self.cached_data {
                if index >= self.partial_loaded_count {
                    return None;
                } else if index >= self.partial_index {
                    let mut idx = index;
                    if self.use_move {
                        idx = self.fixup_index_for_move(idx);
                    }
                    let mapped = idx.checked_add(self.partial_x)?.checked_sub(self.partial_index)?;
                    return old_data.list.get(mapped);
                } else {
                    return cached_data.list.get(index);
                }
            } else {
                if index >= old_data.loaded_count {
                    return None;
                }
                return old_data.list.get(index);
            }
        }

        let cached_data = self.cached_data.as_ref()?;
        if index >= cached_data.loaded_count {
            return None;
        }
        cached_data.list.get(index)
    }

    /// Returns `(index, item)` for the first item in the cache matching predicate `f`.
    pub fn find<F>(&self, mut f: F) -> Option<(usize, &T)>
    where
        F: FnMut(&T) -> bool,
    {
        let cached = self.cached_data.as_ref()?;
        if cached.query_count == 0 {
            return None;
        }
        cached.list.iter().enumerate().find(|(_, item)| f(item))
    }

    /// Replaces an item matching `new_item` (via `compare_items`).
    /// Returns `Some(pos)` if replaced, or `None` if absent or mid-reload.
    pub fn update_item(&mut self, new_item: T) -> Option<usize> {
        if self.old_data.is_some() {
            return None;
        }
        let cached = self.cached_data.as_mut()?;
        let compare = self.compare_items;
        let pos = cached.list.iter().position(|item| compare(item, &new_item))?;
        cached.list[pos] = new_item;
        if pos < cached.query_count {
            self.base.emit(ListCacheEvent::LocalDataChanged {
                source_first: pos,
                source_last: pos,
            });
        }
        Some(pos)
    }

    /// Inserts `item` at `position` and emits row/size events.
    pub fn insert_item(&mut self, item: T, position: usize) {
        if self.old_data.is_some() {
            return;
        }
        let Some(cached) = self.cached_data.as_mut() else {
            return;
        };
        if position > cached.list.len() {
            return;
        }

        let visible = position <= cached.query_count;
        if visible {
            self.base.emit(ListCacheEvent::BeginInsertRows {
                source_first: position,
                source_last: position,
            });
        }
        cached.list.insert(position, item);
        cached.loaded_count += 1;
        cached.maximum_count += 1;
        if visible {
            cached.query_count += 1;
            self.base.emit(ListCacheEvent::EndInsertRows);
        }
        self.apply_limit();
        let cached = self.cached_data.as_ref().unwrap();
        self.base.emit(ListCacheEvent::LocalSizeChanged {
            query_size: cached.query_count,
            maximum_size: cached.maximum_count,
        });
    }

    /// Inserts a sequence of items at `position` and emits row/size events.
    pub fn insert_item_list<I>(&mut self, items: I, position: usize)
    where
        I: IntoIterator<Item = T>,
    {
        if self.old_data.is_some() {
            return;
        }
        let Some(cached) = self.cached_data.as_mut() else {
            return;
        };
        if position > cached.list.len() {
            return;
        }
        let items_vec: Vec<T> = items.into_iter().collect();
        let count = items_vec.len();
        if count == 0 {
            return;
        }

        let visible = position <= cached.query_count;
        if visible {
            self.base.emit(ListCacheEvent::BeginInsertRows {
                source_first: position,
                source_last: position + count - 1,
            });
        }
        cached.list.splice(position..position, items_vec);
        cached.loaded_count += count;
        cached.maximum_count += count;
        if visible {
            cached.query_count += count;
            self.base.emit(ListCacheEvent::EndInsertRows);
        }
        self.apply_limit();
        let cached = self.cached_data.as_ref().unwrap();
        self.base.emit(ListCacheEvent::LocalSizeChanged {
            query_size: cached.query_count,
            maximum_size: cached.maximum_count,
        });
    }

    /// Removes the first item matching predicate `f`.
    /// Returns `Some(pos)` if removed, or `None` if not found or mid-reload.
    pub fn delete_item<F>(&mut self, mut f: F) -> Option<usize>
    where
        F: FnMut(&T) -> bool,
    {
        if self.old_data.is_some() {
            return None;
        }
        let cached = self.cached_data.as_mut()?;
        let pos = cached.list.iter().position(|item| f(item))?;
        let visible = pos < cached.query_count;

        if visible {
            self.base.emit(ListCacheEvent::BeginRemoveRows {
                source_first: pos,
                source_last: pos,
            });
        }
        cached.list.remove(pos);
        let delta = cached.loaded_count - cached.list.len();
        cached.loaded_count -= delta;
        cached.maximum_count = cached.maximum_count.saturating_sub(delta);
        if visible {
            cached.query_count = cached.query_count.saturating_sub(delta);
            self.base.emit(ListCacheEvent::EndRemoveRows);
        }
        self.apply_limit();
        let cached = self.cached_data.as_ref().unwrap();
        self.base.emit(ListCacheEvent::LocalSizeChanged {
            query_size: cached.query_count,
            maximum_size: cached.maximum_count,
        });
        Some(pos)
    }

    /// Moves cached items in `[first, last]` to destination index `to`.
    pub fn move_range(&mut self, first: usize, last: usize, to: usize) {
        assert!(first <= last);
        if first <= to && to <= last {
            return;
        }
        let Some(cached) = self.cached_data.as_mut() else {
            return;
        };
        assert!(last < cached.list.len());
        assert!(to <= cached.list.len());

        self.base.emit(ListCacheEvent::BeginMoveRows {
            source_first: first,
            source_last: last,
            destination: to,
        });

        let mut slots: Vec<Option<T>> = std::mem::take(&mut cached.list)
            .into_iter()
            .map(Some)
            .collect();
        let len = slots.len();
        let mut tmp = Vec::with_capacity(len);

        if to < first {
            for slot in &mut slots[0..to] {
                tmp.push(slot.take().unwrap());
            }
            for slot in &mut slots[first..=last] {
                tmp.push(slot.take().unwrap());
            }
            for slot in &mut slots[to..first] {
                tmp.push(slot.take().unwrap());
            }
            for slot in &mut slots[(last + 1)..len] {
                tmp.push(slot.take().unwrap());
            }
        } else {
            for slot in &mut slots[0..first] {
                tmp.push(slot.take().unwrap());
            }
            for slot in &mut slots[(last + 1)..to] {
                tmp.push(slot.take().unwrap());
            }
            for slot in &mut slots[first..=last] {
                tmp.push(slot.take().unwrap());
            }
            for slot in &mut slots[to..len] {
                tmp.push(slot.take().unwrap());
            }
        }

        cached.list = tmp;
        self.base.emit(ListCacheEvent::EndMoveRows);
    }

    /// Removes items in `[first, last]` from the cache.
    pub fn delete_range(&mut self, first: usize, last: usize) {
        let Some(cached) = self.cached_data.as_mut() else {
            return;
        };
        assert!(first <= last);
        assert!(last < cached.query_count);

        self.base.emit(ListCacheEvent::BeginRemoveRows {
            source_first: first,
            source_last: last,
        });
        if first < cached.loaded_count {
            let end = (last + 1).min(cached.loaded_count);
            cached.list.drain(first..end);
            cached.loaded_count = cached.list.len();
        }
        let range_size = (last + 1) - first;
        cached.query_count -= range_size;
        cached.maximum_count -= range_size;
        self.base.emit(ListCacheEvent::EndRemoveRows);
        self.apply_limit();
        let cached = self.cached_data.as_ref().unwrap();
        self.base.emit(ListCacheEvent::LocalSizeChanged {
            query_size: cached.query_count,
            maximum_size: cached.maximum_count,
        });
    }

    /// Returns the number of visible items, or `COUNT_UNINITIALIZED`.
    pub fn query_count(&self) -> isize {
        if let Some(ref cached) = self.cached_data {
            cached.query_count as isize
        } else if let Some(ref old) = self.old_data {
            old.query_count as isize
        } else {
            COUNT_UNINITIALIZED
        }
    }

    /// Returns the total number of items in the underlying table without `limit`,
    /// or `COUNT_UNINITIALIZED`.
    pub fn maximum_count(&self) -> isize {
        if let Some(ref cached) = self.cached_data {
            cached.maximum_count as isize
        } else if let Some(ref old) = self.old_data {
            old.maximum_count as isize
        } else {
            COUNT_UNINITIALIZED
        }
    }

    /// Returns the number of currently loaded items, or `COUNT_UNINITIALIZED`.
    pub fn loaded_count(&self) -> isize {
        if let Some(ref cached) = self.cached_data {
            cached.loaded_count as isize
        } else {
            COUNT_UNINITIALIZED
        }
    }

    /// Initializes the list count and initial chunk load.
    pub fn init_count(&mut self) {
        assert!(self.cached_data.is_none());
        self.async_count_and_load();
    }

    /// Requests that the cache load at least up to `index`.
    pub fn refer(&mut self, mut index: usize) {
        index += 1;
        let Some(ref cached) = self.cached_data else {
            return;
        };
        if index > cached.query_count || index <= cached.loaded_count {
            return;
        }
        if index > self.max_refered_index {
            self.max_refered_index = index;
            if self.append_task == 0 && self.count_task == 0 {
                self.async_fetch_more();
            }
        }
    }

    /// Requests fetching an additional chunk of items.
    pub fn fetch_more(&mut self) {
        let (loaded_count, query_count, is_old) = if let Some(ref cached) = self.cached_data {
            (cached.loaded_count, cached.query_count, false)
        } else if let Some(ref old) = self.old_data {
            (old.loaded_count, old.query_count, true)
        } else {
            return;
        };

        if loaded_count >= query_count {
            return;
        }
        if self.max_refered_index >= loaded_count + self.chunk_size {
            return;
        }
        self.max_refered_index = (loaded_count + self.chunk_size).min(query_count);
        if self.append_task == 0 && !is_old {
            self.async_fetch_more();
        }
    }

    /// Invalidates the current cache and starts an asynchronous reload + diff.
    pub fn invalidate(&mut self) {
        if self.cached_data.is_some() {
            if self.old_data.is_none() {
                self.old_data = self.cached_data.take();
                self.partial_x = 0;
            } else {
                self.cached_data = None;
            }
        }

        if self.append_task != 0 {
            self.loader.cancel_task(self.append_task);
            self.append_task = 0;
        }

        if self.count_task != 0 {
            self.need_reload = true;
        } else {
            self.async_count_and_load();
        }
    }

    /// Updates the query limit (`0` = unlimited).
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        if self.cached_data.is_none() || self.old_data.is_some() {
            return;
        }
        if self.apply_limit() {
            let cached = self.cached_data.as_ref().unwrap();
            self.base.emit(ListCacheEvent::LocalSizeChanged {
                query_size: cached.query_count,
                maximum_size: cached.maximum_count,
            });
        }
    }

    /// Updates the query offset, shifting the cached window in-place when advancing
    /// within a settled cache or invalidating otherwise.
    pub fn set_offset(&mut self, offset: usize) {
        if self.offset == offset {
            return;
        }

        if self.cached_data.is_some()
            && self.old_data.is_none()
            && self.count_task == 0
            && offset > self.offset
        {
            let delta = offset - self.offset;
            let (loaded_count, query_count) = {
                let cached = self.cached_data.as_ref().unwrap();
                (cached.loaded_count, cached.query_count)
            };
            let dropped_items = delta.min(loaded_count);
            let removed_rows = delta.min(query_count);
            self.offset = offset;

            if self.append_task != 0 && delta > loaded_count {
                self.loader.cancel_task(self.append_task);
                self.append_task = 0;
            }

            if removed_rows > 0 {
                self.base.emit(ListCacheEvent::BeginRemoveRows {
                    source_first: 0,
                    source_last: removed_rows - 1,
                });
            }
            {
                let cached = self.cached_data.as_mut().unwrap();
                cached.list.drain(0..dropped_items);
                cached.loaded_count -= dropped_items;
                cached.query_count -= removed_rows;
            }
            if removed_rows > 0 {
                self.base.emit(ListCacheEvent::EndRemoveRows);
            }

            self.max_refered_index = self.max_refered_index.saturating_sub(delta);
            let limit_changed = self.apply_limit();
            if limit_changed || removed_rows > 0 {
                let cached = self.cached_data.as_ref().unwrap();
                self.base.emit(ListCacheEvent::LocalSizeChanged {
                    query_size: cached.query_count,
                    maximum_size: cached.maximum_count,
                });
            }
            if self.append_task == 0 {
                self.async_fetch_more();
            }
            return;
        }

        self.offset = offset;
        if self.count_task != 0 {
            self.loader.cancel_task(self.count_task);
            self.count_task = 0;
        }
        self.invalidate();
    }

    /// Callback invoked on the UI thread when a `count_and_load_task` finishes.
    pub fn on_count_and_load_completed(
        &mut self,
        task_id: u64,
        mut maximum_count: usize,
        list: Vec<T>,
    ) {
        if self.count_task != task_id {
            return;
        }

        if list.len() > maximum_count {
            maximum_count = list.len();
            self.need_reload = true;
        }

        let query_count = self.count_with_limit(maximum_count);
        self.cached_data = Some(CacheData::new(list, query_count, maximum_count));

        if self.old_data.is_some() {
            self.partial_update();
        } else {
            let (q, m) = {
                let cached = self.cached_data.as_ref().unwrap();
                (cached.query_count, cached.maximum_count)
            };
            if q > 0 {
                self.base.emit(ListCacheEvent::BeginInsertRows {
                    source_first: 0,
                    source_last: q - 1,
                });
                self.base.emit(ListCacheEvent::EndInsertRows);
                self.base.emit(ListCacheEvent::LocalSizeChanged {
                    query_size: q,
                    maximum_size: m,
                });
            } else {
                self.base.emit(ListCacheEvent::LocalSizeChanged {
                    query_size: 0,
                    maximum_size: m,
                });
            }
        }

        self.count_task = 0;

        let (loaded_count, cur_query_count) = {
            let cached = self.cached_data.as_ref().unwrap();
            (cached.loaded_count, cached.query_count)
        };

        if self.need_reload {
            self.need_reload = false;
            self.old_data = self.cached_data.take();
            self.partial_x = 0;
            self.async_count_and_load();
        } else if self.max_refered_index < loaded_count {
            self.max_refered_index = loaded_count;
        } else if self.max_refered_index > loaded_count && self.max_refered_index <= cur_query_count
        {
            self.async_fetch_more();
        }
    }

    /// Callback invoked on the UI thread when a `load_task` finishes.
    pub fn on_load_completed(&mut self, task_id: u64, mut list: Vec<T>) {
        if task_id != self.append_task {
            return;
        }
        let cached = self
            .cached_data
            .as_mut()
            .expect("on_load_completed called without cached_data");

        let updated_offset = cached.loaded_count;
        let updated_count = list.len();
        cached.list.append(&mut list);
        cached.loaded_count += updated_count;
        let visible_end = cached.loaded_count.min(cached.query_count);
        if updated_offset < visible_end {
            self.base.emit(ListCacheEvent::LocalDataChanged {
                source_first: updated_offset,
                source_last: visible_end - 1,
            });
        }

        let need_more = self.max_refered_index > cached.loaded_count;
        self.append_task = 0;
        if need_more {
            self.async_fetch_more();
        }
    }

    /// Returns the active `count_task` ID (`0` if none).
    pub const fn active_count_task(&self) -> u64 {
        self.count_task
    }

    /// Returns the active `append_task` ID (`0` if none).
    pub const fn active_append_task(&self) -> u64 {
        self.append_task
    }

    fn count_with_limit(&self, maximum_count: usize) -> usize {
        let count = maximum_count.saturating_sub(self.offset);
        if self.limit == 0 {
            count
        } else {
            self.limit.min(count)
        }
    }

    fn apply_limit(&mut self) -> bool {
        let (new_query_count, old_query_count) = {
            let cached = self
                .cached_data
                .as_ref()
                .expect("apply_limit called without cached_data");
            (self.count_with_limit(cached.maximum_count), cached.query_count)
        };
        if new_query_count == old_query_count {
            return false;
        }

        if new_query_count < old_query_count {
            self.base.emit(ListCacheEvent::BeginRemoveRows {
                source_first: new_query_count,
                source_last: old_query_count - 1,
            });
            self.cached_data.as_mut().unwrap().query_count = new_query_count;
            self.base.emit(ListCacheEvent::EndRemoveRows);
        } else {
            self.base.emit(ListCacheEvent::BeginInsertRows {
                source_first: old_query_count,
                source_last: new_query_count - 1,
            });
            self.cached_data.as_mut().unwrap().query_count = new_query_count;
            self.base.emit(ListCacheEvent::EndInsertRows);
        }
        true
    }

    fn async_count_and_load(&mut self) {
        if self.count_task != 0 {
            self.loader.cancel_task(self.count_task);
        }
        let count = self.max_refered_index.max(self.chunk_size);
        self.range_requested = MlRange::new(self.offset, count);
        self.count_task = self.loader.count_and_load_task(self.offset, count);
    }

    fn async_fetch_more(&mut self) {
        let (query_count, loaded_count) = {
            let cached = self
                .cached_data
                .as_ref()
                .expect("async_fetch_more called without cached_data");
            (cached.query_count, cached.loaded_count)
        };

        self.max_refered_index = query_count.min(self.max_refered_index);
        if self.max_refered_index <= loaded_count {
            return;
        }
        if self.append_task != 0 {
            self.loader.cancel_task(self.append_task);
        }
        let chunk = self.chunk_size.max(1);
        let count = ((self.max_refered_index - loaded_count) / chunk + 1) * chunk;
        self.range_requested = MlRange::new(self.offset + loaded_count, count);
        self.append_task = self.loader.load_task(self.offset + loaded_count, count);
    }

    fn partial_update(&mut self) {
        let old_data = self
            .old_data
            .as_ref()
            .expect("partial_update called without old_data");
        let cached_data = self
            .cached_data
            .as_ref()
            .expect("partial_update called without cached_data");

        let old_len = old_data.loaded_count.min(old_data.query_count);
        let new_len = cached_data.loaded_count.min(cached_data.query_count);

        let changes = build_diff_changes(
            &old_data.list[..old_len],
            &cached_data.list[..new_len],
            self.compare_items,
            self.use_move,
        );

        self.partial_index = 0;
        self.partial_loaded_count = old_data.loaded_count;
        let mut partial_query_count = old_data.query_count;
        let mut partial_maximum_count = old_data.maximum_count;

        for change in changes {
            let count = change.count as usize;
            match change.kind {
                DiffOpKind::Ignore => {}
                DiffOpKind::Insert { x, index, .. } => {
                    let index = index as usize;
                    self.partial_x = x as usize;
                    self.partial_index = index;
                    self.base.emit(ListCacheEvent::BeginInsertRows {
                        source_first: index,
                        source_last: index + count - 1,
                    });
                    self.partial_index += count;
                    self.partial_loaded_count += count;
                    partial_query_count += count;
                    partial_maximum_count += count;
                    self.base.emit(ListCacheEvent::EndInsertRows);
                    self.base.emit(ListCacheEvent::LocalSizeChanged {
                        query_size: partial_query_count,
                        maximum_size: partial_maximum_count,
                    });
                }
                DiffOpKind::Remove { x, index, .. } => {
                    let index = index as usize;
                    self.partial_x = x as usize;
                    self.partial_index = index;
                    self.base.emit(ListCacheEvent::BeginRemoveRows {
                        source_first: index,
                        source_last: index + count - 1,
                    });
                    self.partial_loaded_count -= count;
                    self.partial_x += count;
                    partial_query_count -= count;
                    partial_maximum_count -= count;
                    self.base.emit(ListCacheEvent::EndRemoveRows);
                    self.base.emit(ListCacheEvent::LocalSizeChanged {
                        query_size: partial_query_count,
                        maximum_size: partial_maximum_count,
                    });
                }
                DiffOpKind::Move { from, to, x, .. } => {
                    let from = from as usize;
                    let to = to as usize;
                    let x = x as usize;
                    self.partial_x = x;
                    if from > to {
                        self.partial_index = to;
                        self.base.emit(ListCacheEvent::BeginMoveRows {
                            source_first: from,
                            source_last: from + count - 1,
                            destination: to,
                        });
                        self.partial_index_redirect
                            .insert(PartialIndexRedirect::new_del(from, count));
                        self.partial_index += count;
                    } else {
                        self.partial_index = from + count - 1;
                        self.base.emit(ListCacheEvent::BeginMoveRows {
                            source_first: from,
                            source_last: from + count - 1,
                            destination: to,
                        });
                        self.partial_index_redirect
                            .insert(PartialIndexRedirect::new_add(to, count, x));
                        self.partial_index = from + 1;
                        self.partial_x += count;
                    }
                    self.base.emit(ListCacheEvent::EndMoveRows);
                }
            }
        }

        if self.use_move {
            self.partial_index_redirect.clear();
        }
        self.old_data = None;

        let (cached_query_count, cached_maximum_count) = {
            let cached = self.cached_data.as_ref().unwrap();
            (cached.query_count, cached.maximum_count)
        };

        if partial_query_count != cached_query_count {
            if partial_query_count > cached_query_count {
                self.base.emit(ListCacheEvent::BeginRemoveRows {
                    source_first: cached_query_count,
                    source_last: partial_query_count - 1,
                });
                self.base.emit(ListCacheEvent::EndRemoveRows);
                self.base.emit(ListCacheEvent::LocalSizeChanged {
                    query_size: cached_query_count,
                    maximum_size: cached_maximum_count,
                });
            } else {
                self.base.emit(ListCacheEvent::BeginInsertRows {
                    source_first: partial_query_count,
                    source_last: cached_query_count - 1,
                });
                self.base.emit(ListCacheEvent::EndInsertRows);
                self.base.emit(ListCacheEvent::LocalSizeChanged {
                    query_size: cached_query_count,
                    maximum_size: cached_maximum_count,
                });
            }
        }

        self.set_limit(self.limit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockLoader {
        next_id: u64,
        backing: Vec<i32>,
        cancelled: Vec<u64>,
        completions: Vec<LoaderCompletion<i32>>,
    }

    impl MockLoader {
        fn new(backing: Vec<i32>) -> Self {
            Self {
                next_id: 1,
                backing,
                cancelled: Vec::new(),
                completions: Vec::new(),
            }
        }
    }

    impl ListCacheLoader<i32> for MockLoader {
        fn cancel_task(&mut self, task_id: u64) {
            self.cancelled.push(task_id);
        }

        fn count_task(&mut self) -> u64 {
            let id = self.next_id;
            self.next_id += 1;
            self.completions.push(LoaderCompletion::Count {
                task_id: id,
                count: self.backing.len(),
            });
            id
        }

        fn load_task(&mut self, offset: usize, limit: usize) -> u64 {
            let id = self.next_id;
            self.next_id += 1;
            let slice = if offset < self.backing.len() {
                let end = (offset + limit).min(self.backing.len());
                self.backing[offset..end].to_vec()
            } else {
                Vec::new()
            };
            self.completions.push(LoaderCompletion::Load {
                task_id: id,
                data: slice,
            });
            id
        }

        fn count_and_load_task(&mut self, offset: usize, limit: usize) -> u64 {
            let id = self.next_id;
            self.next_id += 1;
            let slice = if offset < self.backing.len() {
                let end = (offset + limit).min(self.backing.len());
                self.backing[offset..end].to_vec()
            } else {
                Vec::new()
            };
            self.completions.push(LoaderCompletion::CountAndLoad {
                task_id: id,
                count: self.backing.len(),
                data: slice,
            });
            id
        }

        fn take_completions(&mut self) -> Vec<LoaderCompletion<i32>> {
            std::mem::take(&mut self.completions)
        }
    }

    #[test]
    fn ml_range_operations() {
        let mut r = MlRange::new(10, 5);
        assert!(!r.is_empty());
        assert!(r.contains(10));
        assert!(r.contains(14));
        assert!(!r.contains(9));
        assert!(!r.contains(15));

        let ov = r.overlap(&MlRange::new(12, 6));
        assert_eq!(ov, MlRange::new(12, 3));
        assert!(r.overlap(&MlRange::new(20, 4)).is_empty());

        r.reset();
        assert!(r.is_empty());
        assert_eq!(r, MlRange::default());
    }

    #[test]
    fn init_refer_fetch_more_and_local_mutations() {
        let backing: Vec<i32> = (0..10).collect();
        let mut cache = ListCache::new(MockLoader::new(backing), false, 0, 0, 3);
        assert_eq!(cache.query_count(), COUNT_UNINITIALIZED);
        assert_eq!(cache.maximum_count(), COUNT_UNINITIALIZED);
        assert_eq!(cache.loaded_count(), COUNT_UNINITIALIZED);

        cache.init_count();
        cache.process_completions();

        assert_eq!(cache.query_count(), 10);
        assert_eq!(cache.maximum_count(), 10);
        assert_eq!(cache.loaded_count(), 3);
        assert_eq!(cache.get(0), Some(&0));
        assert_eq!(cache.get(3), None);

        cache.refer(5);
        cache.process_completions();
        assert_eq!(cache.loaded_count(), 9);
        assert_eq!(cache.get(5), Some(&5));

        cache.insert_item(99, 1);
        assert_eq!(cache.get(1), Some(&99));
        assert_eq!(cache.query_count(), 11);

        assert_eq!(cache.update_item(99), Some(1));
        assert_eq!(cache.find(|x| *x == 99), Some((1, &99)));

        assert_eq!(cache.delete_item(|x| *x == 99), Some(1));
        assert_eq!(cache.query_count(), 10);

        cache.move_range(0, 1, 4);
        assert_eq!(cache.get(0), Some(&2));
        assert_eq!(cache.get(2), Some(&0));
        assert_eq!(cache.get(3), Some(&1));
    }

    #[test]
    fn invalidate_diffs_changes_and_moves() {
        let mut cache = ListCache::new(MockLoader::new(vec![1, 2, 3, 4]), true, 0, 0, 10);
        cache.init_count();
        cache.process_completions();
        cache.drain_events();

        // Mutate backing list: move 4 before 2, insert 99 at end
        cache.loader_mut().backing = vec![1, 4, 2, 3, 99];
        cache.invalidate();
        cache.process_completions();

        let events = cache.drain_events();
        assert!(events.iter().any(|e| matches!(e, ListCacheEvent::BeginMoveRows { .. })));
        assert!(events.iter().any(|e| matches!(e, ListCacheEvent::BeginInsertRows { .. })));
        assert_eq!(cache.query_count(), 5);
        assert_eq!(cache.get(1), Some(&4));
        assert_eq!(cache.get(4), Some(&99));
    }

    #[test]
    fn set_limit_and_set_offset_windowing() {
        let mut cache = ListCache::new(MockLoader::new((0..10).collect()), false, 5, 0, 5);
        cache.init_count();
        cache.process_completions();
        assert_eq!(cache.query_count(), 5);
        assert_eq!(cache.maximum_count(), 10);

        cache.set_limit(3);
        assert_eq!(cache.query_count(), 3);

        // Advancing offset within loaded window drops prefix in-place
        cache.drain_events();
        cache.set_offset(2);
        assert_eq!(cache.get(0), Some(&2));
        assert_eq!(cache.query_count(), 3);
        let events = cache.drain_events();
        assert!(events.iter().any(|e| matches!(
            e,
            ListCacheEvent::BeginRemoveRows {
                source_first: 0,
                source_last: 1
            }
        )));
    }
}
