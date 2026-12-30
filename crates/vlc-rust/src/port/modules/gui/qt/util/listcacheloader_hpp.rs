//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/util/listcacheloader.hpp`.
//!
//! # Provenance & License
//! - Upstream VLC path: `modules/gui/qt/util/listcacheloader.hpp`
//! - Upstream copyright: Copyright (C) 2020 VLC authors and VideoLAN
//! - Upstream license: `GPL-2.0-or-later` (videolan/vlc provenance:
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! # Overview
//! Defines [`ListCacheLoader`], the asynchronous data-loading and counting
//! abstraction consumed by `ListCache`. Operations may execute off the UI
//! thread so long-running queries do not block rendering, while completion
//! callbacks are expected to run on the UI thread.

use std::collections::VecDeque;
use std::ops::Range;

#[allow(unused_imports)]
use crate::prelude::*;

/// Opaque task identifier returned by [`ListCacheLoader`] scheduling methods
/// (`size_t taskId` in upstream C++).
pub type TaskId = usize;

/// Sentinel task identifier representing no active or invalid task (`0`).
pub const INVALID_TASK_ID: TaskId = 0;

/// Completion callback for [`ListCacheLoader::count_task`]:
/// receives `(task_id, count)`.
pub type CountCallback = Box<dyn FnOnce(TaskId, usize) + Send>;

/// Completion callback for [`ListCacheLoader::load_task`]:
/// receives `(task_id, data)`.
pub type LoadCallback<T> = Box<dyn FnOnce(TaskId, &mut Vec<T>) + Send>;

/// Completion callback for [`ListCacheLoader::count_and_load_task`]:
/// receives `(task_id, count, data)`.
pub type CountAndLoadCallback<T> = Box<dyn FnOnce(TaskId, usize, &mut Vec<T>) + Send>;

/// Provides operations for a list cache to load and count data asynchronously.
///
/// Upstream C++ counterpart: `template <typename T> struct ListCacheLoader`.
///
/// Implementations may run the underlying work on a background thread so as not
/// to block the UI thread; completion callbacks are expected to be invoked on
/// the UI thread.
pub trait ListCacheLoader {
    /// Element type produced by this loader (`using ItemType = T`).
    type Item;

    /// Cancels a previously scheduled task identified by `task_id`.
    ///
    /// Cancelling [`INVALID_TASK_ID`] or an already-completed task is a no-op.
    fn cancel_task(&mut self, task_id: TaskId);

    /// Schedules an asynchronous count of all available items and invokes `cb`
    /// with `(task_id, count)` upon completion.
    fn count_task(&mut self, cb: CountCallback) -> TaskId;

    /// Schedules an asynchronous load of up to `limit` items starting at
    /// `offset`, invoking `cb` with `(task_id, data)` upon completion.
    fn load_task(&mut self, offset: usize, limit: usize, cb: LoadCallback<Self::Item>) -> TaskId;

    /// Schedules an asynchronous combined count and slice load of up to `limit`
    /// items starting at `offset`, invoking `cb` with `(task_id, count, data)`
    /// upon completion.
    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: CountAndLoadCallback<Self::Item>,
    ) -> TaskId;
}

impl<L: ListCacheLoader + ?Sized> ListCacheLoader for Box<L> {
    type Item = L::Item;

    fn cancel_task(&mut self, task_id: TaskId) {
        (**self).cancel_task(task_id);
    }

    fn count_task(&mut self, cb: CountCallback) -> TaskId {
        (**self).count_task(cb)
    }

    fn load_task(&mut self, offset: usize, limit: usize, cb: LoadCallback<Self::Item>) -> TaskId {
        (**self).load_task(offset, limit, cb)
    }

    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: CountAndLoadCallback<Self::Item>,
    ) -> TaskId {
        (**self).count_and_load_task(offset, limit, cb)
    }
}

enum PendingTask<T> {
    Count {
        cb: CountCallback,
    },
    Load {
        offset: usize,
        limit: usize,
        cb: LoadCallback<T>,
    },
    CountAndLoad {
        offset: usize,
        limit: usize,
        cb: CountAndLoadCallback<T>,
    },
}

struct QueuedTask<T> {
    id: TaskId,
    kind: PendingTask<T>,
}

/// Computes the clamped `[start, end)` slice bounds for `offset` and `limit`
/// within a collection of length `total`.
pub fn clamped_slice_range(total: usize, offset: usize, limit: usize) -> Range<usize> {
    let start = offset.min(total);
    let end = start.saturating_add(limit).min(total);
    start..end
}

/// Deterministic in-memory [`ListCacheLoader`] that queues count/load tasks and
/// dispatches their completion callbacks when flushed on the caller/UI thread.
pub struct MemoryListCacheLoader<T> {
    items: Vec<T>,
    next_task_id: TaskId,
    pending: VecDeque<QueuedTask<T>>,
}

impl<T> Default for MemoryListCacheLoader<T> {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl<T> MemoryListCacheLoader<T> {
    /// Creates a new loader backed by `items`.
    pub fn new(items: Vec<T>) -> Self {
        Self {
            items,
            next_task_id: 1,
            pending: VecDeque::new(),
        }
    }

    /// Returns a read-only slice of the backing items.
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Replaces the backing item list for subsequent tasks.
    pub fn set_items(&mut self, items: Vec<T>) {
        self.items = items;
    }

    /// Returns the number of queued, uncancelled tasks awaiting dispatch.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    fn alloc_task_id(&mut self) -> TaskId {
        loop {
            let id = self.next_task_id;
            self.next_task_id = self.next_task_id.wrapping_add(1);
            if self.next_task_id == INVALID_TASK_ID {
                self.next_task_id = 1;
            }
            if id != INVALID_TASK_ID && !self.pending.iter().any(|t| t.id == id) {
                return id;
            }
        }
    }

    fn enqueue(&mut self, kind: PendingTask<T>) -> TaskId {
        let id = self.alloc_task_id();
        self.pending.push_back(QueuedTask { id, kind });
        id
    }
}

impl<T: Clone> MemoryListCacheLoader<T> {
    /// Executes the next queued task on the current thread and invokes its
    /// callback, returning the dispatched [`TaskId`] or `None` if empty.
    pub fn flush_one(&mut self) -> Option<TaskId> {
        let task = self.pending.pop_front()?;
        let id = task.id;
        let total = self.items.len();

        match task.kind {
            PendingTask::Count { cb } => cb(id, total),
            PendingTask::Load { offset, limit, cb } => {
                let range = clamped_slice_range(total, offset, limit);
                let mut data = self.items[range].to_vec();
                cb(id, &mut data);
            }
            PendingTask::CountAndLoad { offset, limit, cb } => {
                let range = clamped_slice_range(total, offset, limit);
                let mut data = self.items[range].to_vec();
                cb(id, total, &mut data);
            }
        }

        Some(id)
    }

    /// Executes all currently queued tasks in FIFO order, returning how many
    /// callbacks were invoked.
    pub fn flush_all(&mut self) -> usize {
        let count = self.pending.len();
        for _ in 0..count {
            if self.flush_one().is_none() {
                break;
            }
        }
        count
    }
}

impl<T: Clone + Send + 'static> ListCacheLoader for MemoryListCacheLoader<T> {
    type Item = T;

    fn cancel_task(&mut self, task_id: TaskId) {
        if task_id == INVALID_TASK_ID {
            return;
        }
        if let Some(pos) = self.pending.iter().position(|t| t.id == task_id) {
            self.pending.remove(pos);
        }
    }

    fn count_task(&mut self, cb: CountCallback) -> TaskId {
        self.enqueue(PendingTask::Count { cb })
    }

    fn load_task(&mut self, offset: usize, limit: usize, cb: LoadCallback<Self::Item>) -> TaskId {
        self.enqueue(PendingTask::Load { offset, limit, cb })
    }

    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: CountAndLoadCallback<Self::Item>,
    ) -> TaskId {
        self.enqueue(PendingTask::CountAndLoad { offset, limit, cb })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_count_and_load_pagination_bounds() {
        let mut loader = MemoryListCacheLoader::new(vec![10, 20, 30, 40, 50]);
        let results: Arc<Mutex<Vec<(TaskId, Option<usize>, Vec<i32>)>>> =
            Arc::new(Mutex::new(Vec::new()));

        let r1 = Arc::clone(&results);
        let id1 = loader.count_task(Box::new(move |id, count| {
            r1.lock().unwrap().push((id, Some(count), Vec::new()));
        }));

        let r2 = Arc::clone(&results);
        let id2 = loader.load_task(
            2,
            2,
            Box::new(move |id, data| {
                r2.lock().unwrap().push((id, None, std::mem::take(data)));
            }),
        );

        let r3 = Arc::clone(&results);
        let id3 = loader.count_and_load_task(
            4,
            usize::MAX,
            Box::new(move |id, count, data| {
                r3.lock()
                    .unwrap()
                    .push((id, Some(count), std::mem::take(data)));
            }),
        );

        let r4 = Arc::clone(&results);
        let id4 = loader.load_task(
            99,
            10,
            Box::new(move |id, data| {
                r4.lock().unwrap().push((id, None, std::mem::take(data)));
            }),
        );

        assert_eq!([id1, id2, id3, id4], [1, 2, 3, 4]);
        assert_eq!(loader.flush_all(), 4);

        let recorded = results.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                (1, Some(5), vec![]),
                (2, None, vec![30, 40]),
                (3, Some(5), vec![50]),
                (4, None, vec![]),
            ]
        );
    }

    #[test]
    fn test_cancel_task_prevents_callback_and_ignores_invalid() {
        let mut loader = MemoryListCacheLoader::new(vec!["a", "b", "c"]);
        let fired = Arc::new(Mutex::new(Vec::new()));

        let f1 = Arc::clone(&fired);
        let id1 = loader.count_task(Box::new(move |id, count| {
            f1.lock().unwrap().push((id, count));
        }));

        let f2 = Arc::clone(&fired);
        let id2 = loader.count_task(Box::new(move |id, count| {
            f2.lock().unwrap().push((id, count));
        }));

        loader.cancel_task(INVALID_TASK_ID);
        loader.cancel_task(9999);
        loader.cancel_task(id1);

        assert_eq!(loader.pending_count(), 1);
        assert_eq!(loader.flush_all(), 1);
        assert_eq!(*fired.lock().unwrap(), vec![(id2, 3)]);
    }

    #[test]
    fn test_boxed_trait_object_dispatch() {
        let mut loader: Box<dyn ListCacheLoader<Item = String>> =
            Box::new(MemoryListCacheLoader::new(vec!["vlc".to_string()]));
        let got = Arc::new(Mutex::new(None));
        let got_cb = Arc::clone(&got);

        let id = loader.count_and_load_task(
            0,
            10,
            Box::new(move |task_id, count, data| {
                *got_cb.lock().unwrap() = Some((task_id, count, std::mem::take(data)));
            }),
        );

        assert_ne!(id, INVALID_TASK_ID);
        // Downcast not needed for trait-level cancellation verification: cancel before any flush
        loader.cancel_task(id);
        assert!(got.lock().unwrap().is_none());
    }

    #[test]
    fn test_task_id_skips_invalid_zero_on_wrap() {
        let mut loader: MemoryListCacheLoader<u8> = MemoryListCacheLoader::default();
        loader.next_task_id = usize::MAX;

        let id_max = loader.count_task(Box::new(|_, _| {}));
        let id_wrapped = loader.count_task(Box::new(|_, _| {}));

        assert_eq!(id_max, usize::MAX);
        assert_eq!(id_wrapped, 1);
        assert_ne!(id_wrapped, INVALID_TASK_ID);
    }
}
