//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_base_model.cpp`.
//!
//! Preserves upstream GPL-2.0-or-later provenance:
//! Copyright (C) 2024 VLC authors and VideoLAN.
//!
//! This self-contained module provides the pure-Rust equivalents of the test
//! fixtures (`Item`, `Model`, `ManualBackend`, `ManualLoader`, `ManualModel`)
//! along with the underlying `BaseModel`, `ListCache`, and
//! `LocalListCacheLoader` state machines exercised by `TestBaseModel`.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::rc::{Rc, Weak};
use std::sync::Arc;

#[allow(unused_imports)]
use crate::prelude::*;

/// Test item mirroring `struct Item { int id; }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: i32,
}

impl Item {
    pub fn new(id: i32) -> Self {
        Self { id }
    }
}

/// Shared pointer handle matching `using ItemPtr = std::shared_ptr<Item>;`.
pub type ItemPtr = Arc<Item>;

/// Pointer-identity comparison matching `ListCache<ItemPtr>::compareItems`.
pub fn compare_item_ptrs(a: &ItemPtr, b: &ItemPtr) -> bool {
    Arc::ptr_eq(a, b)
}

/// Sort order matching `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SortOrder {
    #[default]
    AscendingOrder,
    DescendingOrder,
}

/// Asynchronous list loader interface mirroring `ListCacheLoader<T>`.
pub trait ListCacheLoader<T> {
    fn cancel_task(&self, task_id: usize);
    fn count_task(&self, cb: Box<dyn FnOnce(usize, usize)>) -> usize;
    fn load_task(
        &self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<T>)>,
    ) -> usize;
    fn count_and_load_task(
        &self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<T>)>,
    ) -> usize;
}

struct RemoveListener {
    id: usize,
    single_shot: bool,
    cb: Box<dyn FnMut(i32, i32)>,
}

/// Signal hub for `BaseModel` observers and `SignalSpy` equivalents.
#[derive(Default)]
pub struct SignalHub {
    next_listener_id: usize,
    model_reset: Vec<(usize, Box<dyn FnMut()>)>,
    rows_inserted: Vec<(usize, Box<dyn FnMut(i32, i32)>)>,
    rows_removed: Vec<RemoveListener>,
    rows_moved: Vec<(usize, Box<dyn FnMut(i32, i32, i32)>)>,
    data_changed: Vec<(usize, Box<dyn FnMut(i32, i32)>)>,
    count_changed: Vec<(usize, Box<dyn FnMut(usize)>)>,
    maximum_count_changed: Vec<(usize, Box<dyn FnMut(usize)>)>,
    loading_changed: Vec<(usize, Box<dyn FnMut()>)>,
    limit_changed: Vec<(usize, Box<dyn FnMut()>)>,
    offset_changed: Vec<(usize, Box<dyn FnMut()>)>,
    chunk_size_changed: Vec<(usize, Box<dyn FnMut()>)>,
    search_pattern_changed: Vec<(usize, Box<dyn FnMut()>)>,
    sort_order_changed: Vec<(usize, Box<dyn FnMut()>)>,
    sort_criteria_changed: Vec<(usize, Box<dyn FnMut()>)>,
}

impl SignalHub {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> usize {
        self.next_listener_id += 1;
        self.next_listener_id
    }
}

/// Shared signal bus allowing re-entrant slot invocation without holding mutable borrows.
#[derive(Clone, Default)]
pub struct SharedSignalHub {
    inner: Rc<RefCell<SignalHub>>,
}

impl SharedSignalHub {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(SignalHub::new())),
        }
    }

    pub fn connect_model_reset(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.model_reset.push((id, Box::new(cb)));
        id
    }

    pub fn connect_rows_inserted(&self, cb: impl FnMut(i32, i32) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.rows_inserted.push((id, Box::new(cb)));
        id
    }

    pub fn connect_rows_removed(&self, cb: impl FnMut(i32, i32) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.rows_removed.push(RemoveListener {
            id,
            single_shot: false,
            cb: Box::new(cb),
        });
        id
    }

    pub fn connect_rows_removed_once(&self, cb: impl FnOnce(i32, i32) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        let mut opt_cb = Some(cb);
        hub.rows_removed.push(RemoveListener {
            id,
            single_shot: true,
            cb: Box::new(move |first, last| {
                if let Some(f) = opt_cb.take() {
                    f(first, last);
                }
            }),
        });
        id
    }

    pub fn disconnect_rows_removed(&self, target_id: usize) {
        self.inner
            .borrow_mut()
            .rows_removed
            .retain(|entry| entry.id != target_id);
    }

    pub fn connect_rows_moved(&self, cb: impl FnMut(i32, i32, i32) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.rows_moved.push((id, Box::new(cb)));
        id
    }

    pub fn connect_data_changed(&self, cb: impl FnMut(i32, i32) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.data_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_count_changed(&self, cb: impl FnMut(usize) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.count_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_maximum_count_changed(&self, cb: impl FnMut(usize) + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.maximum_count_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_loading_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.loading_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_limit_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.limit_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_offset_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.offset_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_chunk_size_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.chunk_size_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_search_pattern_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.search_pattern_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_sort_order_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.sort_order_changed.push((id, Box::new(cb)));
        id
    }

    pub fn connect_sort_criteria_changed(&self, cb: impl FnMut() + 'static) -> usize {
        let mut hub = self.inner.borrow_mut();
        let id = hub.alloc_id();
        hub.sort_criteria_changed.push((id, Box::new(cb)));
        id
    }

    pub fn emit_model_reset(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().model_reset);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.model_reset);
        hub.model_reset = cbs;
    }

    pub fn emit_rows_inserted(&self, first: i32, last: i32) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().rows_inserted);
        for (_, cb) in &mut cbs {
            cb(first, last);
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.rows_inserted);
        hub.rows_inserted = cbs;
    }

    pub fn emit_rows_removed(&self, first: i32, last: i32) {
        let ids: Vec<usize> = self
            .inner
            .borrow()
            .rows_removed
            .iter()
            .map(|entry| entry.id)
            .collect();
        for target_id in ids {
            let mut removed = None;
            {
                let mut hub = self.inner.borrow_mut();
                if let Some(pos) = hub.rows_removed.iter().position(|e| e.id == target_id) {
                    removed = Some(hub.rows_removed.remove(pos));
                }
            }
            if let Some(mut entry) = removed {
                (entry.cb)(first, last);
                if !entry.single_shot {
                    self.inner.borrow_mut().rows_removed.push(entry);
                }
            }
        }
    }

    pub fn emit_rows_moved(&self, first: i32, last: i32, dest: i32) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().rows_moved);
        for (_, cb) in &mut cbs {
            cb(first, last, dest);
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.rows_moved);
        hub.rows_moved = cbs;
    }

    pub fn emit_data_changed(&self, top_left: i32, bottom_right: i32) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().data_changed);
        for (_, cb) in &mut cbs {
            cb(top_left, bottom_right);
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.data_changed);
        hub.data_changed = cbs;
    }

    pub fn emit_count_changed(&self, count: usize) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().count_changed);
        for (_, cb) in &mut cbs {
            cb(count);
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.count_changed);
        hub.count_changed = cbs;
    }

    pub fn emit_maximum_count_changed(&self, max_count: usize) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().maximum_count_changed);
        for (_, cb) in &mut cbs {
            cb(max_count);
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.maximum_count_changed);
        hub.maximum_count_changed = cbs;
    }

    pub fn emit_loading_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().loading_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.loading_changed);
        hub.loading_changed = cbs;
    }

    pub fn emit_limit_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().limit_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.limit_changed);
        hub.limit_changed = cbs;
    }

    pub fn emit_offset_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().offset_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.offset_changed);
        hub.offset_changed = cbs;
    }

    pub fn emit_chunk_size_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().chunk_size_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.chunk_size_changed);
        hub.chunk_size_changed = cbs;
    }

    pub fn emit_search_pattern_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().search_pattern_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.search_pattern_changed);
        hub.search_pattern_changed = cbs;
    }

    pub fn emit_sort_order_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().sort_order_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.sort_order_changed);
        hub.sort_order_changed = cbs;
    }

    pub fn emit_sort_criteria_changed(&self) {
        let mut cbs = std::mem::take(&mut self.inner.borrow_mut().sort_criteria_changed);
        for (_, cb) in &mut cbs {
            cb();
        }
        let mut hub = self.inner.borrow_mut();
        cbs.append(&mut hub.sort_criteria_changed);
        hub.sort_criteria_changed = cbs;
    }
}

/// Signal recorder mirroring `QSignalSpy` for row/reset/dataChanged assertions.
#[derive(Clone, Default)]
pub struct RangeSpy {
    records: Rc<RefCell<Vec<(i32, i32)>>>,
}

impl RangeSpy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spy_inserted(hub: &SharedSignalHub) -> Self {
        let spy = Self::new();
        let records = spy.records.clone();
        hub.connect_rows_inserted(move |first, last| {
            records.borrow_mut().push((first, last));
        });
        spy
    }

    pub fn spy_removed(hub: &SharedSignalHub) -> Self {
        let spy = Self::new();
        let records = spy.records.clone();
        hub.connect_rows_removed(move |first, last| {
            records.borrow_mut().push((first, last));
        });
        spy
    }

    pub fn spy_data_changed(hub: &SharedSignalHub) -> Self {
        let spy = Self::new();
        let records = spy.records.clone();
        hub.connect_data_changed(move |top_left, bottom_right| {
            records.borrow_mut().push((top_left, bottom_right));
        });
        spy
    }

    pub fn ranges(&self) -> Vec<(i32, i32)> {
        self.records.borrow().clone()
    }

    pub fn count(&self) -> usize {
        self.records.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.borrow().is_empty()
    }
}

/// Signal counter mirroring `QSignalSpy` for parameterless signals like `modelReset`.
#[derive(Clone, Default)]
pub struct CountSpy {
    count: Rc<RefCell<usize>>,
}

impl CountSpy {
    pub fn spy_model_reset(hub: &SharedSignalHub) -> Self {
        let spy = Self::default();
        let count = spy.count.clone();
        hub.connect_model_reset(move || {
            *count.borrow_mut() += 1;
        });
        spy
    }

    pub fn count(&self) -> usize {
        *self.count.borrow()
    }
}

/// Helper matching `rowRanges(const QSignalSpy&)` in `test_base_model.cpp`.
pub fn row_ranges(spy: &RangeSpy) -> Vec<(i32, i32)> {
    spy.ranges()
}

/// Internal cache payload mirroring `ListCache<T>::CacheData`.
pub struct CacheData<T> {
    pub list: Vec<T>,
    pub query_count: usize,
    pub maximum_count: usize,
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

#[derive(Debug, Clone, Copy)]
enum DiffOp {
    Insert { index: usize, count: usize, x: usize },
    Remove { index: usize, count: usize, x: usize },
}

fn compute_diff_ops<T>(
    old_slice: &[T],
    new_slice: &[T],
    compare: fn(&T, &T) -> bool,
) -> Vec<DiffOp> {
    let len_old = old_slice.len();
    let len_new = new_slice.len();

    let mut prefix = 0usize;
    while prefix < len_old && prefix < len_new && compare(&old_slice[prefix], &new_slice[prefix]) {
        prefix += 1;
    }

    let mut suffix = 0usize;
    while suffix < (len_old - prefix)
        && suffix < (len_new - prefix)
        && compare(
            &old_slice[len_old - 1 - suffix],
            &new_slice[len_new - 1 - suffix],
        )
    {
        suffix += 1;
    }

    let a = &old_slice[prefix..len_old - suffix];
    let b = &new_slice[prefix..len_new - suffix];
    let n = a.len();
    let m = b.len();

    let mut ops: Vec<DiffOp> = Vec::new();
    let push_remove = |ops: &mut Vec<DiffOp>, index: usize, x: usize| {
        if let Some(DiffOp::Remove {
            index: prev_idx,
            count,
            x: prev_x,
        }) = ops.last_mut()
        {
            if *prev_idx == index && *prev_x + *count == x {
                *count += 1;
                return;
            }
        }
        ops.push(DiffOp::Remove {
            index,
            count: 1,
            x,
        });
    };
    let push_insert = |ops: &mut Vec<DiffOp>, index: usize, x: usize| {
        if let Some(DiffOp::Insert {
            index: prev_idx,
            count,
            x: prev_x,
        }) = ops.last_mut()
        {
            if *prev_idx + *count == index && *prev_x == x {
                *count += 1;
                return;
            }
        }
        ops.push(DiffOp::Insert {
            index,
            count: 1,
            x,
        });
    };

    if n == 0 && m == 0 {
        return ops;
    }

    // Bound DP table size so adversarial inputs cannot allocate excessively.
    if n.saturating_mul(m) > 1_000_000 {
        if n > 0 {
            ops.push(DiffOp::Remove {
                index: prefix,
                count: n,
                x: prefix,
            });
        }
        if m > 0 {
            ops.push(DiffOp::Insert {
                index: prefix,
                count: m,
                x: prefix + n,
            });
        }
        return ops;
    }

    let cols = m + 1;
    let mut dp = vec![0usize; (n + 1) * cols];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * cols + j] = if compare(&a[i], &b[j]) {
                dp[(i + 1) * cols + (j + 1)] + 1
            } else {
                dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
            };
        }
    }

    let mut i = 0usize;
    let mut j = 0usize;
    let mut cur_index = prefix;
    let mut cur_x = prefix;

    while i < n || j < m {
        if i < n && j < m && compare(&a[i], &b[j]) {
            i += 1;
            j += 1;
            cur_index += 1;
            cur_x += 1;
        } else if i < n && (j == m || dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)]) {
            push_remove(&mut ops, cur_index, cur_x);
            i += 1;
            cur_x += 1;
        } else {
            push_insert(&mut ops, cur_index, cur_x);
            j += 1;
            cur_index += 1;
        }
    }

    ops
}

struct ListCacheInner<T: 'static> {
    loader: Rc<dyn ListCacheLoader<T>>,
    compare: fn(&T, &T) -> bool,
    chunk_size: usize,
    limit: usize,
    offset: usize,
    max_referred_index: usize,
    need_reload: bool,
    append_task: usize,
    count_task: usize,
    cached_data: Option<CacheData<T>>,
    old_data: Option<CacheData<T>>,
    partial_index: usize,
    partial_x: usize,
    partial_loaded_count: usize,
    signals: SharedSignalHub,
    active: bool,
}

impl<T: 'static> ListCacheInner<T> {
    fn count_with_limit(&self, maximum_count: usize) -> usize {
        let count = maximum_count.saturating_sub(self.offset);
        if self.limit == 0 {
            count
        } else {
            self.limit.min(count)
        }
    }
}

/// Chunked paginated cache mirroring `ListCache<T>`.
pub struct ListCache<T: 'static> {
    inner: Rc<RefCell<ListCacheInner<T>>>,
}

impl<T: 'static> Clone for ListCache<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<T: 'static> ListCache<T> {
    pub const COUNT_UNINITIALIZED: isize = -1;

    pub fn new(
        loader: Rc<dyn ListCacheLoader<T>>,
        compare: fn(&T, &T) -> bool,
        limit: usize,
        offset: usize,
        chunk_size: usize,
        signals: SharedSignalHub,
    ) -> Self {
        Self {
            inner: Rc::new(RefCell::new(ListCacheInner {
                loader,
                compare,
                chunk_size,
                limit,
                offset,
                max_referred_index: 0,
                need_reload: false,
                append_task: 0,
                count_task: 0,
                cached_data: None,
                old_data: None,
                partial_index: 0,
                partial_x: 0,
                partial_loaded_count: 0,
                signals,
                active: true,
            })),
        }
    }

    pub fn deactivate(&self) {
        let (loader, append_task, count_task) = {
            let mut inner = self.inner.borrow_mut();
            inner.active = false;
            let append = std::mem::take(&mut inner.append_task);
            let count = std::mem::take(&mut inner.count_task);
            (inner.loader.clone(), append, count)
        };
        if append_task != 0 {
            loader.cancel_task(append_task);
        }
        if count_task != 0 {
            loader.cancel_task(count_task);
        }
    }

    pub fn get_cloned(&self, index: usize) -> Option<T>
    where
        T: Clone,
    {
        let inner = self.inner.borrow();
        if let Some(ref old_data) = inner.old_data {
            if let Some(ref cached_data) = inner.cached_data {
                if index >= inner.partial_loaded_count {
                    return None;
                } else if index >= inner.partial_index {
                    let old_idx = inner.partial_x + (index - inner.partial_index);
                    return old_data.list.get(old_idx).cloned();
                } else {
                    return cached_data.list.get(index).cloned();
                }
            } else {
                if index >= old_data.loaded_count {
                    return None;
                }
                return old_data.list.get(index).cloned();
            }
        }

        let cached = inner.cached_data.as_ref()?;
        if index + 1 > cached.loaded_count {
            return None;
        }
        cached.list.get(index).cloned()
    }

    pub fn query_count(&self) -> isize {
        let inner = self.inner.borrow();
        if let Some(ref c) = inner.cached_data {
            c.query_count as isize
        } else if let Some(ref o) = inner.old_data {
            o.query_count as isize
        } else {
            Self::COUNT_UNINITIALIZED
        }
    }

    pub fn maximum_count(&self) -> isize {
        let inner = self.inner.borrow();
        if let Some(ref c) = inner.cached_data {
            c.maximum_count as isize
        } else if let Some(ref o) = inner.old_data {
            o.maximum_count as isize
        } else {
            Self::COUNT_UNINITIALIZED
        }
    }

    pub fn loaded_count(&self) -> isize {
        let inner = self.inner.borrow();
        if let Some(ref c) = inner.cached_data {
            c.loaded_count as isize
        } else {
            Self::COUNT_UNINITIALIZED
        }
    }

    pub fn init_count(&self) {
        self.async_count_and_load();
    }

    pub fn refer(&self, index: usize) {
        let req_len = index + 1;
        let action = {
            let mut inner = self.inner.borrow_mut();
            let Some(ref cached) = inner.cached_data else {
                return;
            };
            if req_len > cached.query_count || req_len <= cached.loaded_count {
                return;
            }
            if req_len > inner.max_referred_index {
                inner.max_referred_index = req_len;
                if inner.append_task == 0 && inner.count_task == 0 {
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if action {
            self.async_fetch_more();
        }
    }

    pub fn delete_item(&self, pred: impl Fn(&T) -> bool) -> isize {
        let (pos, visible, query_count, maximum_count, signals) = {
            let mut inner = self.inner.borrow_mut();
            if inner.old_data.is_some() {
                return -1;
            }
            let Some(ref mut cached) = inner.cached_data else {
                return -1;
            };
            let Some(pos) = cached.list.iter().position(pred) else {
                return -1;
            };
            let visible = pos < cached.query_count;
            cached.list.remove(pos);
            let delta = cached.loaded_count - cached.list.len();
            cached.loaded_count -= delta;
            cached.maximum_count -= delta;
            if visible {
                cached.query_count -= delta;
            }
            (
                pos,
                visible,
                cached.query_count,
                cached.maximum_count,
                inner.signals.clone(),
            )
        };

        if visible {
            signals.emit_rows_removed(pos as i32, pos as i32);
        }
        self.apply_limit();

        let (qc, mc) = {
            let inner = self.inner.borrow();
            let c = inner.cached_data.as_ref().unwrap();
            (c.query_count, c.maximum_count)
        };
        let _ = (query_count, maximum_count);
        signals.emit_local_size(qc, mc);
        pos as isize
    }

    pub fn insert_item(&self, item: T, position: usize) {
        let (visible, signals) = {
            let mut inner = self.inner.borrow_mut();
            if inner.old_data.is_some() {
                return;
            }
            let Some(ref mut cached) = inner.cached_data else {
                return;
            };
            if position > cached.list.len() {
                return;
            }
            let visible = position <= cached.query_count;
            cached.list.insert(position, item);
            cached.loaded_count += 1;
            cached.maximum_count += 1;
            if visible {
                cached.query_count += 1;
            }
            (visible, inner.signals.clone())
        };

        if visible {
            signals.emit_rows_inserted(position as i32, position as i32);
        }
        self.apply_limit();

        let (qc, mc) = {
            let inner = self.inner.borrow();
            let c = inner.cached_data.as_ref().unwrap();
            (c.query_count, c.maximum_count)
        };
        signals.emit_local_size(qc, mc);
    }

    pub fn set_limit(&self, limit: usize) {
        let signals = {
            let mut inner = self.inner.borrow_mut();
            inner.limit = limit;
            if inner.cached_data.is_none() || inner.old_data.is_some() {
                return;
            }
            inner.signals.clone()
        };

        if self.apply_limit() {
            let (qc, mc) = {
                let inner = self.inner.borrow();
                let c = inner.cached_data.as_ref().unwrap();
                (c.query_count, c.maximum_count)
            };
            signals.emit_local_size(qc, mc);
        }
    }

    pub fn set_offset(&self, offset: usize) {
        enum OffsetAction<T> {
            Noop,
            ShiftForward {
                cancel_append: Option<(Rc<dyn ListCacheLoader<T>>, usize)>,
                removed_rows: usize,
                signals: SharedSignalHub,
            },
            Reload {
                cancel_count: Option<(Rc<dyn ListCacheLoader<T>>, usize)>,
            },
        }

        let action: OffsetAction<T> = {
            let mut inner = self.inner.borrow_mut();
            if inner.offset == offset {
                OffsetAction::Noop
            } else if inner.cached_data.is_some()
                && inner.old_data.is_none()
                && inner.count_task == 0
                && offset > inner.offset
            {
                let delta = offset - inner.offset;
                let loader = inner.loader.clone();
                let signals = inner.signals.clone();
                let loaded_count = inner.cached_data.as_ref().unwrap().loaded_count;
                let query_count = inner.cached_data.as_ref().unwrap().query_count;

                let dropped_items = delta.min(loaded_count);
                let removed_rows = delta.min(query_count);
                inner.offset = offset;

                let cancel_append = if inner.append_task != 0 && delta > loaded_count {
                    let task_id = inner.append_task;
                    inner.append_task = 0;
                    Some((loader, task_id))
                } else {
                    None
                };

                if let Some(ref mut cached) = inner.cached_data {
                    cached.list.drain(0..dropped_items);
                    cached.loaded_count -= dropped_items;
                    cached.query_count -= removed_rows;
                }
                inner.max_referred_index = inner.max_referred_index.saturating_sub(delta);

                OffsetAction::ShiftForward {
                    cancel_append,
                    removed_rows,
                    signals,
                }
            } else {
                inner.offset = offset;
                let cancel_count = if inner.count_task != 0 {
                    let task_id = inner.count_task;
                    inner.count_task = 0;
                    Some((inner.loader.clone(), task_id))
                } else {
                    None
                };
                OffsetAction::Reload { cancel_count }
            }
        };

        match action {
            OffsetAction::Noop => {}
            OffsetAction::ShiftForward {
                cancel_append,
                removed_rows,
                signals,
            } => {
                if let Some((loader, task_id)) = cancel_append {
                    loader.cancel_task(task_id);
                }
                if removed_rows > 0 {
                    signals.emit_rows_removed(0, (removed_rows - 1) as i32);
                }
                let limit_changed = self.apply_limit();
                if limit_changed || removed_rows > 0 {
                    let (qc, mc) = {
                        let inner = self.inner.borrow();
                        let c = inner.cached_data.as_ref().unwrap();
                        (c.query_count, c.maximum_count)
                    };
                    signals.emit_local_size(qc, mc);
                }
                let need_fetch = self.inner.borrow().append_task == 0;
                if need_fetch {
                    self.async_fetch_more();
                }
            }
            OffsetAction::Reload { cancel_count } => {
                if let Some((loader, task_id)) = cancel_count {
                    loader.cancel_task(task_id);
                }
                self.invalidate();
            }
        }
    }

    pub fn invalidate(&self) {
        let (cancel_append, should_reload) = {
            let mut inner = self.inner.borrow_mut();
            if inner.cached_data.is_some() {
                if inner.old_data.is_none() {
                    inner.old_data = inner.cached_data.take();
                    inner.partial_x = 0;
                } else {
                    inner.cached_data = None;
                }
            }

            let cancel_append = if inner.append_task != 0 {
                let task_id = inner.append_task;
                inner.append_task = 0;
                Some((inner.loader.clone(), task_id))
            } else {
                None
            };

            let should_reload = if inner.count_task != 0 {
                inner.need_reload = true;
                false
            } else {
                true
            };
            (cancel_append, should_reload)
        };

        if let Some((loader, task_id)) = cancel_append {
            loader.cancel_task(task_id);
        }
        if should_reload {
            self.async_count_and_load();
        }
    }

    fn apply_limit(&self) -> bool {
        enum LimitDelta {
            Unchanged,
            Shrank {
                old_qc: usize,
                new_qc: usize,
                signals: SharedSignalHub,
            },
            Grew {
                old_qc: usize,
                new_qc: usize,
                signals: SharedSignalHub,
            },
        }

        let delta = {
            let mut inner = self.inner.borrow_mut();
            let max_count = inner
                .cached_data
                .as_ref()
                .expect("apply_limit requires cached_data")
                .maximum_count;
            let new_qc = inner.count_with_limit(max_count);
            let signals = inner.signals.clone();
            let cached = inner.cached_data.as_mut().unwrap();
            let old_qc = cached.query_count;
            if new_qc == old_qc {
                LimitDelta::Unchanged
            } else if new_qc < old_qc {
                cached.query_count = new_qc;
                LimitDelta::Shrank {
                    old_qc,
                    new_qc,
                    signals,
                }
            } else {
                cached.query_count = new_qc;
                LimitDelta::Grew {
                    old_qc,
                    new_qc,
                    signals,
                }
            }
        };

        match delta {
            LimitDelta::Unchanged => false,
            LimitDelta::Shrank {
                old_qc,
                new_qc,
                signals,
            } => {
                signals.emit_rows_removed(new_qc as i32, (old_qc - 1) as i32);
                true
            }
            LimitDelta::Grew {
                old_qc,
                new_qc,
                signals,
            } => {
                signals.emit_rows_inserted(old_qc as i32, (new_qc - 1) as i32);
                true
            }
        }
    }

    fn partial_update(&self) {
        let (ops, signals, mut partial_qc, mut partial_mc, new_qc, new_mc, limit) = {
            let mut inner = self.inner.borrow_mut();
            let compare = inner.compare;
            let old = inner.old_data.as_ref().unwrap();
            let cached = inner.cached_data.as_ref().unwrap();

            let len_old = old.loaded_count.min(old.query_count);
            let len_new = cached.loaded_count.min(cached.query_count);
            let ops = compute_diff_ops(&old.list[..len_old], &cached.list[..len_new], compare);

            let old_loaded = old.loaded_count;
            let old_qc = old.query_count;
            let old_mc = old.maximum_count;
            let new_qc = cached.query_count;
            let new_mc = cached.maximum_count;
            let limit = inner.limit;
            let signals = inner.signals.clone();

            inner.partial_index = 0;
            inner.partial_loaded_count = old_loaded;

            (ops, signals, old_qc, old_mc, new_qc, new_mc, limit)
        };

        for op in ops {
            match op {
                DiffOp::Insert { index, count, x } => {
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.partial_x = x;
                        inner.partial_index = index;
                    }
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.partial_index += count;
                        inner.partial_loaded_count += count;
                    }
                    partial_qc += count;
                    partial_mc += count;
                    signals.emit_rows_inserted(index as i32, (index + count - 1) as i32);
                    signals.emit_local_size(partial_qc, partial_mc);
                }
                DiffOp::Remove { index, count, x } => {
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.partial_x = x;
                        inner.partial_index = index;
                    }
                    {
                        let mut inner = self.inner.borrow_mut();
                        inner.partial_loaded_count -= count;
                        inner.partial_x += count;
                    }
                    partial_qc -= count;
                    partial_mc -= count;
                    signals.emit_rows_removed(index as i32, (index + count - 1) as i32);
                    signals.emit_local_size(partial_qc, partial_mc);
                }
            }
        }

        {
            let mut inner = self.inner.borrow_mut();
            inner.old_data = None;
        }

        if partial_qc != new_qc {
            if partial_qc > new_qc {
                signals.emit_rows_removed(new_qc as i32, (partial_qc - 1) as i32);
                signals.emit_local_size(new_qc, new_mc);
            } else {
                signals.emit_rows_inserted(partial_qc as i32, (new_qc - 1) as i32);
                signals.emit_local_size(new_qc, new_mc);
            }
        }

        self.set_limit(limit);
    }

    fn async_count_and_load(&self) {
        let (prev_count_task, loader, offset, count) = {
            let mut inner = self.inner.borrow_mut();
            let prev = std::mem::take(&mut inner.count_task);
            let count = inner.max_referred_index.max(inner.chunk_size);
            (prev, inner.loader.clone(), inner.offset, count)
        };

        if prev_count_task != 0 {
            loader.cancel_task(prev_count_task);
        }

        let weak_self: Weak<RefCell<ListCacheInner<T>>> = Rc::downgrade(&self.inner);
        let task_id = loader.count_and_load_task(
            offset,
            count,
            Box::new(move |task_id, mut maximum_count, list| {
                let Some(rc_inner) = weak_self.upgrade() else {
                    return;
                };
                let cache = ListCache { inner: rc_inner };

                enum PostCount {
                    Ignore,
                    PartialUpdate,
                    InsertedAll {
                        query_count: usize,
                        maximum_count: usize,
                        signals: SharedSignalHub,
                    },
                    Empty {
                        maximum_count: usize,
                        signals: SharedSignalHub,
                    },
                }

                let post = {
                    let mut inner = cache.inner.borrow_mut();
                    if !inner.active || inner.count_task != task_id {
                        PostCount::Ignore
                    } else {
                        if list.len() > maximum_count {
                            maximum_count = list.len();
                            inner.need_reload = true;
                        }
                        let query_count = inner.count_with_limit(maximum_count);
                        inner.cached_data = Some(CacheData::new(list, query_count, maximum_count));

                        if inner.old_data.is_some() {
                            PostCount::PartialUpdate
                        } else {
                            let signals = inner.signals.clone();
                            if query_count > 0 {
                                PostCount::InsertedAll {
                                    query_count,
                                    maximum_count,
                                    signals,
                                }
                            } else {
                                PostCount::Empty {
                                    maximum_count,
                                    signals,
                                }
                            }
                        }
                    }
                };

                match post {
                    PostCount::Ignore => return,
                    PostCount::PartialUpdate => cache.partial_update(),
                    PostCount::InsertedAll {
                        query_count,
                        maximum_count,
                        signals,
                    } => {
                        signals.emit_rows_inserted(0, (query_count - 1) as i32);
                        signals.emit_local_size(query_count, maximum_count);
                    }
                    PostCount::Empty {
                        maximum_count,
                        signals,
                    } => {
                        signals.emit_local_size(0, maximum_count);
                    }
                }

                enum FollowUp {
                    None,
                    Reload,
                    FetchMore,
                }

                let follow_up = {
                    let mut inner = cache.inner.borrow_mut();
                    inner.count_task = 0;
                    if inner.need_reload {
                        inner.need_reload = false;
                        inner.old_data = inner.cached_data.take();
                        inner.partial_x = 0;
                        FollowUp::Reload
                    } else {
                        let (loaded_count, query_count) = {
                            let c = inner.cached_data.as_ref().unwrap();
                            (c.loaded_count, c.query_count)
                        };
                        if inner.max_referred_index < loaded_count {
                            inner.max_referred_index = loaded_count;
                            FollowUp::None
                        } else if inner.max_referred_index > loaded_count
                            && inner.max_referred_index <= query_count
                        {
                            FollowUp::FetchMore
                        } else {
                            FollowUp::None
                        }
                    }
                };

                match follow_up {
                    FollowUp::None => {}
                    FollowUp::Reload => cache.async_count_and_load(),
                    FollowUp::FetchMore => cache.async_fetch_more(),
                }
            }),
        );

        let mut inner = self.inner.borrow_mut();
        if inner.active {
            inner.count_task = task_id;
        }
    }

    fn async_fetch_more(&self) {
        let (prev_append, loader, offset, count) = {
            let mut inner = self.inner.borrow_mut();
            let (query_count, loaded_count) = {
                let c = inner
                    .cached_data
                    .as_ref()
                    .expect("async_fetch_more requires cached_data");
                (c.query_count, c.loaded_count)
            };
            inner.max_referred_index = query_count.min(inner.max_referred_index);
            if inner.max_referred_index <= loaded_count {
                return;
            }
            let prev = std::mem::take(&mut inner.append_task);
            let needed = ((inner.max_referred_index - loaded_count) / inner.chunk_size + 1)
                * inner.chunk_size;
            (
                prev,
                inner.loader.clone(),
                inner.offset + loaded_count,
                needed,
            )
        };

        if prev_append != 0 {
            loader.cancel_task(prev_append);
        }

        let weak_self: Weak<RefCell<ListCacheInner<T>>> = Rc::downgrade(&self.inner);
        let task_id = loader.load_task(
            offset,
            count,
            Box::new(move |task_id, list| {
                let Some(rc_inner) = weak_self.upgrade() else {
                    return;
                };
                let cache = ListCache { inner: rc_inner };

                let (notify_range, signals, need_more) = {
                    let mut inner = cache.inner.borrow_mut();
                    if !inner.active || inner.append_task != task_id {
                        return;
                    }
                    let signals = inner.signals.clone();
                    let updated_count = list.len();
                    let notify = {
                        let cached = inner.cached_data.as_mut().unwrap();
                        let updated_offset = cached.loaded_count;
                        cached.list.extend(list);
                        cached.loaded_count += updated_count;
                        let visible_end = cached.loaded_count.min(cached.query_count);
                        if updated_offset < visible_end {
                            Some((updated_offset as i32, (visible_end - 1) as i32))
                        } else {
                            None
                        }
                    };
                    inner.append_task = 0;
                    let loaded_count = inner.cached_data.as_ref().unwrap().loaded_count;
                    let need_more = inner.max_referred_index > loaded_count;
                    (notify, signals, need_more)
                };

                if let Some((first, last)) = notify_range {
                    signals.emit_data_changed(first, last);
                }
                if need_more {
                    cache.async_fetch_more();
                }
            }),
        );

        let mut inner = self.inner.borrow_mut();
        if inner.active {
            inner.append_task = task_id;
        }
    }
}

impl SharedSignalHub {
    fn emit_local_size(&self, query_count: usize, maximum_count: usize) {
        self.emit_count_changed(query_count);
        self.emit_maximum_count_changed(maximum_count);
        self.emit_loading_changed();
    }
}

/// Loader factory hook implemented by concrete `BaseModel` subclasses.
pub trait LoaderFactory<T: 'static> {
    fn create_loader(&self, search_pattern: &str) -> Rc<dyn ListCacheLoader<T>>;
    fn initialize_model(&self) -> bool {
        true
    }
}

struct BaseModelState<T: 'static> {
    search_pattern: String,
    sort_order: SortOrder,
    sort_criteria: String,
    limit: usize,
    offset: usize,
    chunk_size: usize,
    qml_initializing: bool,
    cache: Option<ListCache<T>>,
    factory: Rc<dyn LoaderFactory<T>>,
    compare: fn(&T, &T) -> bool,
    signals: SharedSignalHub,
}

/// Shared base model state machine mirroring `BaseModel` + `BaseModelPrivateT<T>`.
pub struct BaseModel<T: 'static> {
    state: Rc<RefCell<BaseModelState<T>>>,
}

impl<T: 'static> Clone for BaseModel<T> {
    fn clone(&self) -> Self {
        Self {
            state: Rc::clone(&self.state),
        }
    }
}

impl<T: 'static> BaseModel<T> {
    pub fn new(factory: Rc<dyn LoaderFactory<T>>, compare: fn(&T, &T) -> bool) -> Self {
        let signals = SharedSignalHub::new();
        let model = Self {
            state: Rc::new(RefCell::new(BaseModelState {
                search_pattern: String::new(),
                sort_order: SortOrder::AscendingOrder,
                sort_criteria: String::new(),
                limit: 0,
                offset: 0,
                chunk_size: 100,
                qml_initializing: false,
                cache: None,
                factory,
                compare,
                signals: signals.clone(),
            })),
        };

        let m1 = model.clone();
        signals.connect_sort_criteria_changed(move || m1.reset_cache());
        let m2 = model.clone();
        signals.connect_sort_order_changed(move || m2.reset_cache());
        let m3 = model.clone();
        signals.connect_search_pattern_changed(move || m3.reset_cache());

        model
    }

    pub fn signals(&self) -> SharedSignalHub {
        self.state.borrow().signals.clone()
    }

    pub fn get_limit(&self) -> usize {
        self.state.borrow().limit
    }

    pub fn set_limit(&self, limit: usize) {
        let (cache, signals) = {
            let mut st = self.state.borrow_mut();
            if st.limit == limit {
                return;
            }
            st.limit = limit;
            (st.cache.clone(), st.signals.clone())
        };
        if let Some(c) = cache {
            c.set_limit(limit);
        }
        signals.emit_limit_changed();
    }

    pub fn get_offset(&self) -> usize {
        self.state.borrow().offset
    }

    pub fn set_offset(&self, offset: usize) {
        let (cache, signals) = {
            let mut st = self.state.borrow_mut();
            if st.offset == offset {
                return;
            }
            st.offset = offset;
            (st.cache.clone(), st.signals.clone())
        };
        if let Some(c) = cache {
            c.set_offset(offset);
        }
        signals.emit_offset_changed();
    }

    pub fn get_chunk_size(&self) -> usize {
        self.state.borrow().chunk_size
    }

    pub fn set_chunk_size(&self, chunk_size: usize) {
        let signals = {
            let mut st = self.state.borrow_mut();
            if chunk_size == 0 || st.chunk_size == chunk_size {
                return;
            }
            st.chunk_size = chunk_size;
            st.signals.clone()
        };
        signals.emit_chunk_size_changed();
    }

    pub fn search_pattern(&self) -> String {
        self.state.borrow().search_pattern.clone()
    }

    pub fn set_search_pattern(&self, pattern: &str) {
        let signals = {
            let mut st = self.state.borrow_mut();
            if pattern == st.search_pattern {
                return;
            }
            st.search_pattern = pattern.to_string();
            st.signals.clone()
        };
        signals.emit_search_pattern_changed();
    }

    pub fn get_sort_order(&self) -> SortOrder {
        self.state.borrow().sort_order
    }

    pub fn set_sort_order(&self, order: SortOrder) {
        let signals = {
            let mut st = self.state.borrow_mut();
            if st.sort_order == order {
                return;
            }
            st.sort_order = order;
            st.signals.clone()
        };
        signals.emit_sort_order_changed();
    }

    pub fn get_sort_criteria(&self) -> String {
        self.state.borrow().sort_criteria.clone()
    }

    pub fn set_sort_criteria(&self, criteria: &str) {
        let signals = {
            let mut st = self.state.borrow_mut();
            if st.sort_criteria == criteria {
                return;
            }
            st.sort_criteria = criteria.to_string();
            st.signals.clone()
        };
        signals.emit_sort_criteria_changed();
    }

    pub fn get_count(&self) -> usize {
        let cache = self.state.borrow().cache.clone();
        let Some(c) = cache else {
            return 0;
        };
        let qc = c.query_count();
        if qc == ListCache::<T>::COUNT_UNINITIALIZED {
            0
        } else {
            qc as usize
        }
    }

    pub fn get_loaded_count(&self) -> usize {
        let cache = self.state.borrow().cache.clone();
        let Some(c) = cache else {
            return 0;
        };
        let lc = c.loaded_count();
        if lc == ListCache::<T>::COUNT_UNINITIALIZED {
            0
        } else {
            lc as usize
        }
    }

    pub fn get_maximum_count(&self) -> usize {
        let cache = self.state.borrow().cache.clone();
        let Some(c) = cache else {
            return 0;
        };
        let mc = c.maximum_count();
        if mc == ListCache::<T>::COUNT_UNINITIALIZED {
            0
        } else {
            mc as usize
        }
    }

    pub fn row_count(&self) -> i32 {
        self.get_count() as i32
    }

    pub fn loading(&self) -> bool {
        let cache = self.state.borrow().cache.clone();
        match cache {
            None => true,
            Some(c) => c.query_count() == ListCache::<T>::COUNT_UNINITIALIZED,
        }
    }

    pub fn item(&self, signed_idx: i32) -> Option<T>
    where
        T: Clone,
    {
        let cache = self.state.borrow().cache.clone()?;
        let count = cache.query_count();
        if count <= 0 || signed_idx < 0 || (signed_idx as isize) >= count {
            return None;
        }
        let idx = signed_idx as usize;
        cache.refer(idx);
        cache.get_cloned(idx)
    }

    pub fn class_begin(&self) {
        self.state.borrow_mut().qml_initializing = true;
    }

    pub fn component_complete(&self) {
        let init_ok = {
            let mut st = self.state.borrow_mut();
            st.qml_initializing = false;
            st.factory.initialize_model()
        };
        if init_ok {
            self.validate_cache();
        }
    }

    pub fn validate_cache(&self) {
        let cache = {
            let mut st = self.state.borrow_mut();
            if st.cache.is_some() || st.qml_initializing {
                return;
            }
            let loader = st.factory.create_loader(&st.search_pattern);
            let cache = ListCache::new(
                loader,
                st.compare,
                st.limit,
                st.offset,
                st.chunk_size,
                st.signals.clone(),
            );
            st.cache = Some(cache.clone());
            cache
        };
        cache.init_count();
    }

    pub fn reset_cache(&self) {
        let (old_cache, signals) = {
            let mut st = self.state.borrow_mut();
            (st.cache.take(), st.signals.clone())
        };
        if let Some(c) = old_cache {
            c.deactivate();
        }
        signals.emit_model_reset();
        self.validate_cache();
    }

    pub fn invalidate_cache(&self) {
        let (cache, signals) = {
            let st = self.state.borrow();
            (st.cache.clone(), st.signals.clone())
        };
        if let Some(c) = cache {
            c.invalidate();
            signals.emit_loading_changed();
        } else {
            self.validate_cache();
        }
    }

    pub fn cache(&self) -> Option<ListCache<T>> {
        self.state.borrow().cache.clone()
    }
}

/// Deterministic single-threaded queued-connection task queue mirroring `QMetaObject::invokeMethod(..., Qt::QueuedConnection)`.
#[derive(Clone, Default)]
pub struct LocalTaskQueue {
    tasks: Rc<RefCell<VecDeque<Box<dyn FnOnce()>>>>,
}

impl LocalTaskQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn post(&self, task: impl FnOnce() + 'static) {
        self.tasks.borrow_mut().push_back(Box::new(task));
    }

    pub fn process_one(&self) -> bool {
        let task = self.tasks.borrow_mut().pop_front();
        match task {
            Some(f) => {
                f();
                true
            }
            None => false,
        }
    }

    pub fn process_all(&self) -> bool {
        for _ in 0..1000 {
            if !self.process_one() {
                return true;
            }
        }
        self.tasks.borrow().is_empty()
    }
}

/// Data source interface mirroring `LocalListCacheLoader<T>::ModelSource`.
pub trait LocalModelSource<T> {
    fn get_model_revision(&self) -> usize;
    fn get_model_data(&self, pattern: &str) -> Vec<T>;
}

struct LocalLoaderState<T> {
    source: Rc<dyn LocalModelSource<T>>,
    compare: fn(&T, &T) -> std::cmp::Ordering,
    pattern: String,
    items: Vec<T>,
    revision: usize,
    task_counter: usize,
    valid_tasks: HashSet<usize>,
    queue: LocalTaskQueue,
}

/// In-memory sorting/filtering loader mirroring `LocalListCacheLoader<T>`.
#[derive(Clone)]
pub struct LocalListCacheLoader<T: Clone + 'static> {
    inner: Rc<RefCell<LocalLoaderState<T>>>,
}

impl<T: Clone + 'static> LocalListCacheLoader<T> {
    pub fn new(
        source: Rc<dyn LocalModelSource<T>>,
        pattern: String,
        compare: fn(&T, &T) -> std::cmp::Ordering,
        queue: LocalTaskQueue,
    ) -> Self {
        Self {
            inner: Rc::new(RefCell::new(LocalLoaderState {
                source,
                compare,
                pattern,
                items: Vec::new(),
                revision: 0,
                task_counter: 0,
                valid_tasks: HashSet::new(),
                queue,
            })),
        }
    }

    fn update_data(&self) -> Vec<T> {
        let (source, pattern, compare, prev_rev) = {
            let inner = self.inner.borrow();
            (
                inner.source.clone(),
                inner.pattern.clone(),
                inner.compare,
                inner.revision,
            )
        };
        let rev = source.get_model_revision();
        if prev_rev != rev {
            let mut items = source.get_model_data(&pattern);
            items.sort_by(compare);
            let mut inner = self.inner.borrow_mut();
            inner.items = items.clone();
            inner.revision = rev;
            items
        } else {
            self.inner.borrow().items.clone()
        }
    }

    fn run_task_async(&self, task: impl FnOnce(usize) + 'static) -> usize {
        let (task_id, queue) = {
            let mut inner = self.inner.borrow_mut();
            inner.task_counter += 1;
            let id = inner.task_counter;
            inner.valid_tasks.insert(id);
            (id, inner.queue.clone())
        };

        let weak = Rc::downgrade(&self.inner);
        queue.post(move || {
            let Some(rc) = weak.upgrade() else {
                return;
            };
            let valid = rc.borrow_mut().valid_tasks.remove(&task_id);
            if valid {
                task(task_id);
            }
        });
        task_id
    }
}

impl<T: Clone + 'static> ListCacheLoader<T> for LocalListCacheLoader<T> {
    fn cancel_task(&self, task_id: usize) {
        self.inner.borrow_mut().valid_tasks.remove(&task_id);
    }

    fn count_task(&self, cb: Box<dyn FnOnce(usize, usize)>) -> usize {
        let loader = self.clone();
        self.run_task_async(move |task_id| {
            let items = loader.update_data();
            cb(task_id, items.len());
        })
    }

    fn load_task(
        &self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<T>)>,
    ) -> usize {
        let loader = self.clone();
        self.run_task_async(move |task_id| {
            let items = loader.update_data();
            let data = if offset < items.len() {
                if limit == 0 || offset + limit > items.len() {
                    items[offset..].to_vec()
                } else {
                    items[offset..offset + limit].to_vec()
                }
            } else {
                Vec::new()
            };
            cb(task_id, data);
        })
    }

    fn count_and_load_task(
        &self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<T>)>,
    ) -> usize {
        let loader = self.clone();
        self.run_task_async(move |task_id| {
            let items = loader.update_data();
            let total = items.len();
            let data = if offset < total {
                if limit == 0 || offset + limit > total {
                    items[offset..].to_vec()
                } else {
                    items[offset..offset + limit].to_vec()
                }
            } else {
                Vec::new()
            };
            cb(task_id, total, data);
        })
    }
}

#[derive(Default)]
struct ModelSourceData {
    rev: usize,
    items: Vec<ItemPtr>,
}

struct ModelFactory {
    source: Rc<RefCell<ModelSourceData>>,
    queue: LocalTaskQueue,
}

impl LocalModelSource<ItemPtr> for RefCell<ModelSourceData> {
    fn get_model_revision(&self) -> usize {
        self.borrow().rev
    }

    fn get_model_data(&self, _pattern: &str) -> Vec<ItemPtr> {
        self.borrow().items.clone()
    }
}

impl LoaderFactory<ItemPtr> for ModelFactory {
    fn create_loader(&self, search_pattern: &str) -> Rc<dyn ListCacheLoader<ItemPtr>> {
        Rc::new(LocalListCacheLoader::new(
            self.source.clone(),
            search_pattern.to_string(),
            |l, r| l.id.cmp(&r.id),
            self.queue.clone(),
        ))
    }
}

/// Concrete local-loader model mirroring `class Model : public BaseModel`.
#[derive(Clone)]
pub struct Model {
    base: BaseModel<ItemPtr>,
    source: Rc<RefCell<ModelSourceData>>,
    queue: LocalTaskQueue,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    pub fn new() -> Self {
        let source = Rc::new(RefCell::new(ModelSourceData::default()));
        let queue = LocalTaskQueue::new();
        let factory = Rc::new(ModelFactory {
            source: source.clone(),
            queue: queue.clone(),
        });
        Self {
            base: BaseModel::new(factory, compare_item_ptrs),
            source,
            queue,
        }
    }

    pub fn data(&self, row: i32, _role: i32) -> VlcValue {
        match self.base.item(row) {
            Some(item) => VlcValue::Int(item.id as i64),
            None => VlcValue::Void,
        }
    }

    pub fn append(&self, id: i32) {
        {
            let mut src = self.source.borrow_mut();
            src.items.push(Arc::new(Item::new(id)));
            src.rev += 1;
        }
        self.base.invalidate_cache();
    }

    pub fn signals(&self) -> SharedSignalHub {
        self.base.signals()
    }

    pub fn reset_cache(&self) {
        self.base.reset_cache();
    }

    pub fn invalidate_cache(&self) {
        self.base.invalidate_cache();
    }

    pub fn set_limit(&self, limit: usize) {
        self.base.set_limit(limit);
    }

    pub fn get_count(&self) -> usize {
        self.base.get_count()
    }

    pub fn get_maximum_count(&self) -> usize {
        self.base.get_maximum_count()
    }

    pub fn loading(&self) -> bool {
        self.base.loading()
    }

    pub fn process_events_until(&self, pred: impl Fn(&Self) -> bool) -> bool {
        if pred(self) {
            return true;
        }
        for _ in 0..1000 {
            if !self.queue.process_one() {
                break;
            }
            if pred(self) {
                return true;
            }
        }
        pred(self)
    }
}

/// Request type mirroring `ManualBackend::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RequestType {
    Count,
    Load,
    CountAndLoad,
}

/// Recorded loader request mirroring `ManualBackend::Request`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Request {
    pub id: usize,
    pub req_type: RequestType,
    pub offset: usize,
    pub limit: usize,
}

/// Deferred loader task mirroring `ManualBackend::Task`.
pub struct Task {
    pub req: Request,
    pub count_cb: Option<Box<dyn FnOnce(usize, usize)>>,
    pub load_cb: Option<Box<dyn FnOnce(usize, Vec<ItemPtr>)>>,
    pub count_and_load_cb: Option<Box<dyn FnOnce(usize, usize, Vec<ItemPtr>)>>,
}

/// Deterministic manual loader backend mirroring `struct ManualBackend`.
pub struct ManualBackend {
    pub items: Vec<ItemPtr>,
    pub pending: VecDeque<Task>,
    pub history: Vec<Request>,
    pub cancelled: Vec<usize>,
    pub next_id: usize,
}

impl Default for ManualBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl ManualBackend {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            pending: VecDeque::new(),
            history: Vec::new(),
            cancelled: Vec::new(),
            next_id: 1,
        }
    }

    pub fn set_items(&mut self, count: i32) {
        self.items.clear();
        for i in 0..count {
            self.items.push(Arc::new(Item::new(i)));
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.cancelled.clear();
    }

    pub fn push(&mut self, mut task: Task) -> usize {
        task.req.id = self.next_id;
        self.next_id += 1;
        let id = task.req.id;
        self.history.push(task.req);
        self.pending.push_back(task);
        id
    }

    pub fn is_cancelled(&self, id: usize) -> bool {
        self.cancelled.contains(&id)
    }

    pub fn slice(&self, offset: usize, limit: usize) -> Vec<ItemPtr> {
        if offset >= self.items.len() {
            return Vec::new();
        }
        let mut count = limit.min(self.items.len() - offset);
        if limit == 0 {
            count = self.items.len() - offset;
        }
        self.items[offset..offset + count].to_vec()
    }
}

/// Shared handle to `ManualBackend` allowing `run_next`/`run_all` without holding borrows across callbacks.
#[derive(Clone, Default)]
pub struct SharedManualBackend {
    inner: Rc<RefCell<ManualBackend>>,
}

impl SharedManualBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_items(&self, count: i32) {
        self.inner.borrow_mut().set_items(count);
    }

    pub fn clear_history(&self) {
        self.inner.borrow_mut().clear_history();
    }

    pub fn is_cancelled(&self, id: usize) -> bool {
        self.inner.borrow().is_cancelled(id)
    }

    pub fn history(&self) -> Vec<Request> {
        self.inner.borrow().history.clone()
    }

    pub fn pending_len(&self) -> usize {
        self.inner.borrow().pending.len()
    }

    pub fn front_pending_id(&self) -> Option<usize> {
        self.inner.borrow().pending.front().map(|t| t.req.id)
    }

    /// Complete the oldest pending task; returns `false` if there is none.
    pub fn run_next(&self) -> bool {
        let (task, total, sliced) = {
            let mut b = self.inner.borrow_mut();
            let Some(task) = b.pending.pop_front() else {
                return false;
            };
            let total = b.items.len();
            let sliced = match task.req.req_type {
                RequestType::Count => Vec::new(),
                RequestType::Load | RequestType::CountAndLoad => {
                    b.slice(task.req.offset, task.req.limit)
                }
            };
            (task, total, sliced)
        };

        match task.req.req_type {
            RequestType::Count => {
                if let Some(cb) = task.count_cb {
                    cb(task.req.id, total);
                }
            }
            RequestType::Load => {
                if let Some(cb) = task.load_cb {
                    cb(task.req.id, sliced);
                }
            }
            RequestType::CountAndLoad => {
                if let Some(cb) = task.count_and_load_cb {
                    cb(task.req.id, total, sliced);
                }
            }
        }
        true
    }

    /// Run pending tasks up to 100 iterations; returns `false` if the cache keeps requesting data.
    pub fn run_all(&self) -> bool {
        for _ in 0..100 {
            if !self.run_next() {
                break;
            }
        }
        self.inner.borrow().pending.is_empty()
    }
}

/// Loader forwarding tasks into `ManualBackend`, mirroring `struct ManualLoader`.
pub struct ManualLoader {
    backend: SharedManualBackend,
}

impl ManualLoader {
    pub fn new(backend: SharedManualBackend) -> Self {
        Self { backend }
    }
}

impl ListCacheLoader<ItemPtr> for ManualLoader {
    fn cancel_task(&self, task_id: usize) {
        let mut b = self.backend.inner.borrow_mut();
        b.cancelled.push(task_id);
        b.pending.retain(|t| t.req.id != task_id);
    }

    fn count_task(&self, cb: Box<dyn FnOnce(usize, usize)>) -> usize {
        self.backend.inner.borrow_mut().push(Task {
            req: Request {
                id: 0,
                req_type: RequestType::Count,
                offset: 0,
                limit: 0,
            },
            count_cb: Some(cb),
            load_cb: None,
            count_and_load_cb: None,
        })
    }

    fn load_task(
        &self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<ItemPtr>)>,
    ) -> usize {
        self.backend.inner.borrow_mut().push(Task {
            req: Request {
                id: 0,
                req_type: RequestType::Load,
                offset,
                limit,
            },
            count_cb: None,
            load_cb: Some(cb),
            count_and_load_cb: None,
        })
    }

    fn count_and_load_task(
        &self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<ItemPtr>)>,
    ) -> usize {
        self.backend.inner.borrow_mut().push(Task {
            req: Request {
                id: 0,
                req_type: RequestType::CountAndLoad,
                offset,
                limit,
            },
            count_cb: None,
            load_cb: None,
            count_and_load_cb: Some(cb),
        })
    }
}

struct ManualModelFactory {
    backend: SharedManualBackend,
}

impl LoaderFactory<ItemPtr> for ManualModelFactory {
    fn create_loader(&self, _search_pattern: &str) -> Rc<dyn ListCacheLoader<ItemPtr>> {
        Rc::new(ManualLoader::new(self.backend.clone()))
    }
}

/// Test model backed by `ManualBackend`, mirroring `class ManualModel : public BaseModel`.
#[derive(Clone)]
pub struct ManualModel {
    base: BaseModel<ItemPtr>,
    backend: SharedManualBackend,
}

impl Default for ManualModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ManualModel {
    pub fn new() -> Self {
        let backend = SharedManualBackend::new();
        let factory = Rc::new(ManualModelFactory {
            backend: backend.clone(),
        });
        Self {
            base: BaseModel::new(factory, compare_item_ptrs),
            backend,
        }
    }

    pub fn data(&self, row: i32, _role: i32) -> VlcValue {
        match self.base.item(row) {
            Some(item) => VlcValue::Int(item.id as i64),
            None => VlcValue::Void,
        }
    }

    pub fn backend(&self) -> &SharedManualBackend {
        &self.backend
    }

    pub fn signals(&self) -> SharedSignalHub {
        self.base.signals()
    }

    pub fn delete_from_cache(&self, id: i32) {
        if let Some(cache) = self.base.cache() {
            cache.delete_item(|item| item.id == id);
        }
    }

    pub fn insert_in_cache(&self, id: i32, position: usize) {
        if let Some(cache) = self.base.cache() {
            cache.insert_item(Arc::new(Item::new(id)), position);
        }
    }

    pub fn set_chunk_size(&self, chunk_size: usize) {
        self.base.set_chunk_size(chunk_size);
    }

    pub fn set_limit(&self, limit: usize) {
        self.base.set_limit(limit);
    }

    pub fn set_offset(&self, offset: usize) {
        self.base.set_offset(offset);
    }

    pub fn invalidate_cache(&self) {
        self.base.invalidate_cache();
    }

    pub fn get_count(&self) -> usize {
        self.base.get_count()
    }

    pub fn get_loaded_count(&self) -> usize {
        self.base.get_loaded_count()
    }

    pub fn get_maximum_count(&self) -> usize {
        self.base.get_maximum_count()
    }

    pub fn row_count(&self) -> i32 {
        self.base.row_count()
    }
}

/// Read item id at `row`, mirroring `idAt(const QAbstractListModel&, int row)`.
pub trait DataLookup {
    fn data_at_row(&self, row: i32) -> VlcValue;
}

impl DataLookup for Model {
    fn data_at_row(&self, row: i32) -> VlcValue {
        self.data(row, 0)
    }
}

impl DataLookup for ManualModel {
    fn data_at_row(&self, row: i32) -> VlcValue {
        self.data(row, 0)
    }
}

pub fn id_at(m: &dyn DataLookup, row: i32) -> VlcValue {
    m.data_at_row(row)
}

/// Create a model with `item_count` items and complete its first load, mirroring `initModel(...)`.
pub fn init_model(
    m: &ManualModel,
    item_count: i32,
    chunk_size: usize,
    limit: usize,
    offset: usize,
) -> bool {
    m.backend().set_items(item_count);
    m.set_chunk_size(chunk_size);
    m.set_limit(limit);
    m.set_offset(offset);
    m.invalidate_cache();
    let ret = m.backend().run_all();
    m.backend().clear_history();
    ret
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_null_reset() {
        let m = Model::new();
        m.reset_cache();
    }

    #[test]
    fn test_invalidate_on_invalidate() {
        let m = Model::new();
        m.invalidate_cache();

        let m_slot = m.clone();
        m.signals().connect_loading_changed(move || {
            m_slot.set_limit(1);
        });
        assert!(m.process_events_until(|model| !model.loading()));
    }

    #[test]
    fn test_sanity() {
        let m = Model::new();
        m.invalidate_cache();

        m.set_limit(2);
        m.append(1);
        m.append(2);
        assert!(m.process_events_until(|model| model.get_count() == 2));

        m.set_limit(1);
        assert!(m.process_events_until(|model| model.get_count() == 1));
        assert_eq!(m.get_maximum_count(), 2);

        m.set_limit(2);
        assert!(m.process_events_until(|model| model.get_count() == 2));
        for i in 0..2 {
            assert_eq!(id_at(&m, i), VlcValue::Int((i + 1) as i64));
        }
    }

    #[test]
    fn test_limit_change_within_loaded_data() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 10, 0));
        assert_eq!(m.get_count(), 10);
        assert_eq!(m.get_loaded_count(), 20);

        let reset_spy = CountSpy::spy_model_reset(&m.signals());
        let inserted_spy = RangeSpy::spy_inserted(&m.signals());
        let removed_spy = RangeSpy::spy_removed(&m.signals());

        m.set_limit(15);
        assert_eq!(reset_spy.count(), 0);
        assert_eq!(row_ranges(&inserted_spy), vec![(10, 14)]);
        assert_eq!(m.get_count(), 15);
        assert_eq!(id_at(&m, 12), VlcValue::Int(12));
        assert!(m.backend().history().is_empty());

        m.set_limit(5);
        assert_eq!(reset_spy.count(), 0);
        assert_eq!(row_ranges(&removed_spy), vec![(5, 14)]);
        assert_eq!(m.get_count(), 5);
        assert!(m.backend().history().is_empty());
    }

    #[test]
    fn test_limit_grow_past_loaded_data() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 10, 0));

        let reset_spy = CountSpy::spy_model_reset(&m.signals());
        let inserted_spy = RangeSpy::spy_inserted(&m.signals());

        m.set_limit(30);
        assert_eq!(reset_spy.count(), 0);
        assert_eq!(row_ranges(&inserted_spy), vec![(10, 29)]);
        assert_eq!(m.get_count(), 30);

        assert_eq!(id_at(&m, 25), VlcValue::Void);
        let history = m.backend().history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].offset, 20);

        assert!(m.backend().run_all());
        assert_eq!(id_at(&m, 25), VlcValue::Int(25));
        assert_eq!(id_at(&m, 29), VlcValue::Int(29));
        assert_eq!(reset_spy.count(), 0);
    }

    #[test]
    fn test_fetch_data_changed_within_row_count() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 10, 0));

        let changed_spy = RangeSpy::spy_data_changed(&m.signals());

        m.set_limit(25);
        assert!(m.backend().run_all());
        id_at(&m, 22);

        assert!(m.backend().run_all());
        assert_eq!(id_at(&m, 24), VlcValue::Int(24));

        assert!(!changed_spy.is_empty());
        for (top_left, bottom_right) in changed_spy.ranges() {
            assert!(top_left >= 0);
            assert!(bottom_right >= top_left);
            assert!(bottom_right < 25);
        }
    }

    #[test]
    fn test_limit_shrink_during_fetch() {
        let m = ManualModel::new();
        assert!(init_model(&m, 100, 10, 0, 0));
        assert_eq!(m.get_loaded_count(), 10);

        id_at(&m, 15);
        assert_eq!(m.backend().pending_len(), 1);
        id_at(&m, 45);
        assert_eq!(m.backend().pending_len(), 1);

        m.backend().clear_history();
        m.set_limit(5);

        assert!(m.backend().run_all());
        for req in m.backend().history() {
            assert!(
                req.limit <= m.get_maximum_count(),
                "requested {} items at offset {}",
                req.limit,
                req.offset
            );
        }
        assert_eq!(m.get_count(), 5);
    }

    #[test]
    fn test_offset_count() {
        let cases = [
            (50, 0, 45, 5),   // no limit
            (50, 10, 45, 5),  // limit past the end
            (50, 2, 45, 2),   // limit before the end
            (50, 0, 60, 0),   // offset past the end
        ];

        for (item_count, limit, offset, expected_count) in cases {
            let m = ManualModel::new();
            assert!(init_model(&m, item_count, 20, limit, offset));
            assert_eq!(m.get_count(), expected_count);
            assert_eq!(m.get_maximum_count(), item_count as usize);
            if expected_count > 0 {
                assert_eq!(id_at(&m, 0), VlcValue::Int(offset as i64));
                assert_eq!(
                    id_at(&m, (expected_count - 1) as i32),
                    VlcValue::Int((offset + expected_count - 1) as i64)
                );
            }
        }
    }

    #[test]
    fn test_offset_count_limit_grow() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 2, 45));
        assert_eq!(m.get_count(), 2);

        m.set_limit(10);
        assert!(m.backend().run_all());
        assert_eq!(m.get_count(), 5);
    }

    #[test]
    fn test_offset_change_no_reset() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 0, 0));

        let reset_spy = CountSpy::spy_model_reset(&m.signals());

        m.set_offset(5);
        assert!(m.backend().run_all());
        assert_eq!(reset_spy.count(), 0);
        assert_eq!(id_at(&m, 0), VlcValue::Int(5));
        assert_eq!(id_at(&m, 10), VlcValue::Int(15));
    }

    #[test]
    fn test_offset_change_during_load() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 0, 30));

        m.set_offset(10);
        assert_eq!(m.backend().pending_len(), 1);
        m.set_offset(20);

        for _ in 0..100 {
            if !m.backend().run_next() {
                break;
            }
            assert_ne!(id_at(&m, 0), VlcValue::Int(10));
        }
        assert_eq!(id_at(&m, 0), VlcValue::Int(20));
    }

    #[test]
    fn test_delete_hidden_item() {
        let m = ManualModel::new();
        assert!(init_model(&m, 20, 20, 0, 0));
        assert_eq!(m.get_loaded_count(), 20);

        m.set_limit(5);
        assert!(m.backend().run_all());
        assert_eq!(m.get_count(), 5);

        let removed_spy = RangeSpy::spy_removed(&m.signals());
        m.delete_from_cache(10);
        assert_eq!(row_ranges(&removed_spy), Vec::<(i32, i32)>::new());
        assert_eq!(m.get_count(), 5);
    }

    #[test]
    fn test_delete_visible_item_with_limit() {
        let m = ManualModel::new();
        assert!(init_model(&m, 20, 20, 5, 0));
        assert_eq!(m.get_loaded_count(), 20);

        let removed_spy = RangeSpy::spy_removed(&m.signals());
        m.delete_from_cache(0);
        assert_eq!(row_ranges(&removed_spy), vec![(0, 0)]);
        assert_eq!(m.get_maximum_count(), 19);
        assert_eq!(m.get_count(), 5);
        assert_eq!(id_at(&m, 0), VlcValue::Int(1));
        assert_eq!(id_at(&m, 4), VlcValue::Int(5));
    }

    #[test]
    fn test_insert_item_with_limit() {
        let m = ManualModel::new();
        assert!(init_model(&m, 20, 20, 5, 0));

        m.insert_in_cache(100, 0);
        assert_eq!(m.get_maximum_count(), 21);
        assert_eq!(m.get_count(), 5);
        assert_eq!(id_at(&m, 0), VlcValue::Int(100));
        assert_eq!(id_at(&m, 4), VlcValue::Int(3));
    }

    #[test]
    fn test_offset_decrease() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 0, 10));
        assert_eq!(id_at(&m, 0), VlcValue::Int(10));

        let reset_spy = CountSpy::spy_model_reset(&m.signals());

        m.set_offset(5);
        assert!(m.backend().run_all());
        assert_eq!(reset_spy.count(), 0);
        assert_eq!(m.get_count(), 45);
        assert_eq!(id_at(&m, 0), VlcValue::Int(5));
        assert_eq!(id_at(&m, 10), VlcValue::Int(15));
    }

    #[test]
    fn test_offset_shift_during_fetch() {
        let m = ManualModel::new();
        assert!(init_model(&m, 100, 10, 0, 0));

        id_at(&m, 15);
        assert_eq!(m.backend().pending_len(), 1);
        let fetch_id = m.backend().front_pending_id().unwrap();

        m.set_offset(5);
        assert!(!m.backend().is_cancelled(fetch_id));

        assert!(m.backend().run_all());
        assert_eq!(m.get_count(), 95);
        assert_eq!(id_at(&m, 0), VlcValue::Int(5));
        assert_eq!(id_at(&m, 4), VlcValue::Int(9));
        assert_eq!(id_at(&m, 10), VlcValue::Int(15));
    }

    #[test]
    fn test_offset_skip_past_loaded_data_during_fetch() {
        let m = ManualModel::new();
        assert!(init_model(&m, 100, 10, 0, 0));

        id_at(&m, 15);
        assert_eq!(m.backend().pending_len(), 1);
        let fetch_id = m.backend().front_pending_id().unwrap();
        m.backend().clear_history();

        m.set_offset(50);
        assert!(m.backend().is_cancelled(fetch_id));

        assert!(m.backend().run_all());
        assert_eq!(m.get_count(), 50);
        id_at(&m, 0);
        assert!(m.backend().run_all());
        assert_eq!(id_at(&m, 0), VlcValue::Int(50));
        for req in m.backend().history() {
            assert!(
                req.offset >= 50,
                "requested {} items at offset {}",
                req.limit,
                req.offset
            );
        }
    }

    #[test]
    fn test_limit_change_during_offset_change() {
        let m = ManualModel::new();
        assert!(init_model(&m, 50, 20, 10, 0));

        let row_count = Rc::new(RefCell::new(m.row_count()));
        let row_count_consistent = Rc::new(RefCell::new(true));

        let check_row_count = {
            let row_count = row_count.clone();
            let consistent = row_count_consistent.clone();
            let m_ref = m.clone();
            move |first: i32, last: i32, sign: i32| {
                let mut rc = row_count.borrow_mut();
                *rc += sign * (last - first + 1);
                let mut ok = consistent.borrow_mut();
                *ok &= *rc == m_ref.row_count();
            }
        };

        let check_ins = check_row_count.clone();
        m.signals().connect_rows_inserted(move |first, last| {
            check_ins(first, last, 1);
        });
        let check_rem = check_row_count;
        m.signals().connect_rows_removed(move |first, last| {
            check_rem(first, last, -1);
        });
        let m_limit = m.clone();
        m.signals().connect_rows_removed_once(move |_, _| {
            m_limit.set_limit(5);
        });

        m.set_offset(3);
        assert!(m.backend().run_all());
        assert!(*row_count_consistent.borrow());
        assert_eq!(m.get_count(), 5);
        assert_eq!(*row_count.borrow(), 5);
        assert_eq!(id_at(&m, 0), VlcValue::Int(3));
        assert_eq!(id_at(&m, 4), VlcValue::Int(7));
    }
}
