//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/locallistcacheloader.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/locallistcacheloader.hpp`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later VLC port)
//!
//! Provides an in-memory [`ListCacheLoader`] implementation ([`LocalListCacheLoader`])
//! backed by a [`ModelSource`] that supports pattern filtering, custom sorting,
//! revision-based cache invalidation, and cancellable queued task execution.

use std::cmp::Ordering;
use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::rc::{Rc, Weak as RcWeak};
use std::sync::{Arc, Weak as ArcWeak};

use crate::prelude::*;

/// Abstract loader interface corresponding to `ListCacheLoader<T>` in
/// `modules/gui/qt/util/listcacheloader.hpp`.
///
/// Operations return a non-zero `task_id` that can be cancelled via
/// [`ListCacheLoader::cancel_task`] before queued execution completes.
pub trait ListCacheLoader<T> {
    /// Cancels a previously scheduled task by its `task_id`.
    fn cancel_task(&mut self, task_id: usize);

    /// Schedules an asynchronous count operation, invoking `cb(task_id, total_count)`.
    fn count_task(&mut self, cb: Box<dyn FnOnce(usize, usize)>) -> usize;

    /// Schedules an asynchronous slice load, invoking `cb(task_id, items)`.
    fn load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<T>)>,
    ) -> usize;

    /// Schedules an asynchronous count-and-load operation, invoking
    /// `cb(task_id, total_count, items)`.
    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<T>)>,
    ) -> usize;
}

/// Data source interface corresponding to `LocalListCacheLoader<T>::ModelSource`.
///
/// Implementations supply revision numbers (incremented on every model change)
/// and filtered item vectors matching a query pattern.
pub trait ModelSource<T> {
    /// Returns the current revision of the underlying model.
    ///
    /// Upstream expects implementations to increment the revision whenever the
    /// model changes (starting above `0` once populated).
    fn get_model_revision(&self) -> usize;

    /// Returns all items matching `pattern`.
    fn get_model_data(&self, pattern: &str) -> Vec<T>;

    /// Returns `true` if the model source is being destroyed / shutting down.
    ///
    /// Mirrors `ModelSource::isDying()` in the upstream C++ implementation.
    fn is_dying(&self) -> bool {
        false
    }
}

impl<T, S: ModelSource<T> + ?Sized> ModelSource<T> for Rc<S> {
    fn get_model_revision(&self) -> usize {
        (**self).get_model_revision()
    }

    fn get_model_data(&self, pattern: &str) -> Vec<T> {
        (**self).get_model_data(pattern)
    }

    fn is_dying(&self) -> bool {
        (**self).is_dying()
    }
}

impl<T, S: ModelSource<T> + ?Sized> ModelSource<T> for Arc<S> {
    fn get_model_revision(&self) -> usize {
        (**self).get_model_revision()
    }

    fn get_model_data(&self, pattern: &str) -> Vec<T> {
        (**self).get_model_data(pattern)
    }

    fn is_dying(&self) -> bool {
        (**self).is_dying()
    }
}

impl<T, S: ModelSource<T> + ?Sized> ModelSource<T> for Box<S> {
    fn get_model_revision(&self) -> usize {
        (**self).get_model_revision()
    }

    fn get_model_data(&self, pattern: &str) -> Vec<T> {
        (**self).get_model_data(pattern)
    }

    fn is_dying(&self) -> bool {
        (**self).is_dying()
    }
}

impl<T, S: ModelSource<T> + ?Sized> ModelSource<T> for RcWeak<S> {
    fn get_model_revision(&self) -> usize {
        self.upgrade().map_or(0, |s| s.get_model_revision())
    }

    fn get_model_data(&self, pattern: &str) -> Vec<T> {
        self.upgrade()
            .map_or_else(Vec::new, |s| s.get_model_data(pattern))
    }

    fn is_dying(&self) -> bool {
        self.upgrade().map_or(true, |s| s.is_dying())
    }
}

impl<T, S: ModelSource<T> + ?Sized> ModelSource<T> for ArcWeak<S> {
    fn get_model_revision(&self) -> usize {
        self.upgrade().map_or(0, |s| s.get_model_revision())
    }

    fn get_model_data(&self, pattern: &str) -> Vec<T> {
        self.upgrade()
            .map_or_else(Vec::new, |s| s.get_model_data(pattern))
    }

    fn is_dying(&self) -> bool {
        self.upgrade().map_or(true, |s| s.is_dying())
    }
}

struct QueuedTask {
    id: usize,
    task: Box<dyn FnOnce(usize)>,
}

/// Task-ID allocator, cancellation registry, and queued-task runner mirroring
/// `LocalListCacheLoaderObj` in `modules/gui/qt/util/locallistcacheloader.hpp`.
///
/// In upstream Qt, `runTaskAsync` posts a lambda to the receiver's event loop
/// via `QMetaObject::invokeMethod(..., Qt::QueuedConnection)` and skips
/// execution if `taskId` was removed from `m_validTasks`. Here, tasks are
/// queued deterministically and dispatched by [`Self::step_task`] or
/// [`Self::flush_tasks`].
#[derive(Default)]
pub struct LocalListCacheLoaderObj {
    task_counter: usize,
    valid_tasks: HashSet<usize>,
    pending_tasks: VecDeque<QueuedTask>,
}

impl fmt::Debug for LocalListCacheLoaderObj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalListCacheLoaderObj")
            .field("task_counter", &self.task_counter)
            .field("valid_tasks", &self.valid_tasks)
            .field("pending_tasks_len", &self.pending_tasks.len())
            .finish()
    }
}

impl LocalListCacheLoaderObj {
    /// Creates a new `LocalListCacheLoaderObj` with counter `0` and no tasks.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a new monotonically increasing task ID and marks it valid.
    ///
    /// Task IDs begin at `1` (matching `++m_taskCounter`). Wraps past `0` if
    /// `usize::MAX` were ever reached so `0` is never reused as an active ID.
    pub fn allocate_task(&mut self) -> usize {
        self.task_counter = self.task_counter.wrapping_add(1);
        if self.task_counter == 0 {
            self.task_counter = 1;
        }
        let task_id = self.task_counter;
        self.valid_tasks.insert(task_id);
        task_id
    }

    /// Marks `task_id` as cancelled by removing it from the valid-task set.
    ///
    /// Returns `true` if `task_id` was still pending/valid.
    pub fn cancel_task(&mut self, task_id: usize) -> bool {
        self.valid_tasks.remove(&task_id)
    }

    /// Returns `true` if `task_id` is currently registered as valid.
    pub fn is_task_valid(&self, task_id: usize) -> bool {
        self.valid_tasks.contains(&task_id)
    }

    /// Atomically checks and consumes `task_id` from the valid-task set.
    ///
    /// Mirrors the `find` + `erase` guard inside `LocalListCacheLoaderObj::runTaskAsync`.
    pub fn take_valid_task(&mut self, task_id: usize) -> bool {
        self.valid_tasks.remove(&task_id)
    }

    /// Queues `task` for deferred execution, returning its assigned `task_id`.
    pub fn run_task_async<F>(&mut self, task: F) -> usize
    where
        F: FnOnce(usize) + 'static,
    {
        let task_id = self.allocate_task();
        self.pending_tasks.push_back(QueuedTask {
            id: task_id,
            task: Box::new(task),
        });
        task_id
    }

    /// Pops and executes the next queued task if it has not been cancelled.
    ///
    /// Returns `true` if a queued entry was popped (even if cancelled), or
    /// `false` if the queue was empty.
    pub fn step_task(&mut self) -> bool {
        let Some(queued) = self.pending_tasks.pop_front() else {
            return false;
        };
        if self.take_valid_task(queued.id) {
            (queued.task)(queued.id);
        }
        true
    }

    /// Executes all queued tasks in FIFO order, skipping cancelled tasks.
    ///
    /// Returns the number of valid tasks that actually executed.
    pub fn flush_tasks(&mut self) -> usize {
        let mut executed = 0;
        while let Some(queued) = self.pending_tasks.pop_front() {
            if self.take_valid_task(queued.id) {
                (queued.task)(queued.id);
                executed += 1;
            }
        }
        executed
    }

    /// Returns the number of standalone tasks currently waiting in the queue.
    pub fn pending_count(&self) -> usize {
        self.pending_tasks.len()
    }

    /// Returns the number of active (non-cancelled, non-executed) task IDs.
    pub fn valid_task_count(&self) -> usize {
        self.valid_tasks.len()
    }

    /// Returns the most recently allocated task counter value.
    pub fn task_counter(&self) -> usize {
        self.task_counter
    }
}

/// Comparator function type for sorting cached items.
pub type ItemCompare<T> = Box<dyn FnMut(&T, &T) -> Ordering>;

enum PendingCacheOp<T> {
    Count {
        task_id: usize,
        cb: Box<dyn FnOnce(usize, usize)>,
    },
    Load {
        task_id: usize,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<T>)>,
    },
    CountAndLoad {
        task_id: usize,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<T>)>,
    },
}

impl<T> PendingCacheOp<T> {
    fn task_id(&self) -> usize {
        match self {
            Self::Count { task_id, .. }
            | Self::Load { task_id, .. }
            | Self::CountAndLoad { task_id, .. } => *task_id,
        }
    }
}

/// In-memory [`ListCacheLoader`] implementation corresponding to
/// `LocalListCacheLoader<T>` in `modules/gui/qt/util/locallistcacheloader.hpp`.
///
/// Retrieves data from a [`ModelSource`], filters by `pattern`, sorts using
/// `compare`, caches the sorted vector keyed by `revision`, and serves
/// asynchronous count/load operations with task cancellation.
pub struct LocalListCacheLoader<T, S> {
    obj: LocalListCacheLoaderObj,
    pub source: S,
    compare: ItemCompare<T>,
    pub pattern: String,
    pub items: Vec<T>,
    pub revision: usize,
    pending_ops: VecDeque<PendingCacheOp<T>>,
}

impl<T: fmt::Debug, S: fmt::Debug> fmt::Debug for LocalListCacheLoader<T, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalListCacheLoader")
            .field("obj", &self.obj)
            .field("source", &self.source)
            .field("pattern", &self.pattern)
            .field("items", &self.items)
            .field("revision", &self.revision)
            .field("pending_ops_len", &self.pending_ops.len())
            .finish()
    }
}

impl<T: Clone + 'static, S: ModelSource<T>> LocalListCacheLoader<T, S> {
    /// Creates a new `LocalListCacheLoader` using a standard Rust [`Ordering`] comparator.
    pub fn new<F>(source: S, pattern: impl Into<String>, compare: F) -> Self
    where
        F: FnMut(&T, &T) -> Ordering + 'static,
    {
        Self {
            obj: LocalListCacheLoaderObj::new(),
            source,
            compare: Box::new(compare),
            pattern: pattern.into(),
            items: Vec::new(),
            revision: 0,
            pending_ops: VecDeque::new(),
        }
    }

    /// Creates a new `LocalListCacheLoader` using a C++-style strict-weak-ordering
    /// predicate `less(a, b) -> bool` (equivalent to `ItemCompare` in upstream VLC).
    pub fn with_less_comparator<F>(source: S, pattern: impl Into<String>, mut less: F) -> Self
    where
        F: FnMut(&T, &T) -> bool + 'static,
    {
        Self::new(source, pattern, move |a, b| {
            if less(a, b) {
                Ordering::Less
            } else if less(b, a) {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
    }

    /// Refreshes the cached, sorted item list from `source` if its revision changed.
    ///
    /// Returns `false` if `source.is_dying()` is `true`, and `true` otherwise.
    pub fn update_data(&mut self) -> bool {
        if self.source.is_dying() {
            return false;
        }

        let current_revision = self.source.get_model_revision();
        if self.revision == current_revision {
            return true;
        }

        let mut next_items = self.source.get_model_data(&self.pattern);
        next_items.sort_by(|a, b| (self.compare)(a, b));
        self.items = next_items;
        self.revision = self.source.get_model_revision();

        true
    }

    /// Copies the requested slice `[offset .. offset + limit]` (or to the end
    /// when `limit == 0` or `offset + limit > items.len()`).
    fn slice_items(&self, offset: usize, limit: usize) -> Vec<T> {
        if offset >= self.items.len() {
            return Vec::new();
        }
        let end = if limit == 0 {
            self.items.len()
        } else {
            offset.saturating_add(limit).min(self.items.len())
        };
        self.items[offset..end].to_vec()
    }

    /// Dispatches the next queued cache task if one exists.
    ///
    /// Returns `true` if an entry was popped from the queue, or `false` if empty.
    pub fn step_task(&mut self) -> bool {
        let Some(op) = self.pending_ops.pop_front() else {
            return false;
        };
        self.execute_pending_op(op);
        true
    }

    /// Processes all currently queued cache tasks in FIFO order.
    ///
    /// Returns the number of valid tasks whose callbacks were invoked.
    pub fn flush_tasks(&mut self) -> usize {
        let mut executed = 0;
        while let Some(op) = self.pending_ops.pop_front() {
            if self.execute_pending_op(op) {
                executed += 1;
            }
        }
        executed
    }

    fn execute_pending_op(&mut self, op: PendingCacheOp<T>) -> bool {
        let task_id = op.task_id();
        if !self.obj.take_valid_task(task_id) {
            return false;
        }
        if !self.update_data() {
            return false;
        }
        match op {
            PendingCacheOp::Count { task_id, cb } => {
                cb(task_id, self.items.len());
            }
            PendingCacheOp::Load {
                task_id,
                offset,
                limit,
                cb,
            } => {
                let data = self.slice_items(offset, limit);
                cb(task_id, data);
            }
            PendingCacheOp::CountAndLoad {
                task_id,
                offset,
                limit,
                cb,
            } => {
                let data = self.slice_items(offset, limit);
                cb(task_id, self.items.len(), data);
            }
        }
        true
    }

    /// Convenience generic wrapper around [`ListCacheLoader::count_task`].
    pub fn count_task_with<F>(&mut self, cb: F) -> usize
    where
        F: FnOnce(usize, usize) + 'static,
    {
        self.count_task(Box::new(cb))
    }

    /// Convenience generic wrapper around [`ListCacheLoader::load_task`].
    pub fn load_task_with<F>(&mut self, offset: usize, limit: usize, cb: F) -> usize
    where
        F: FnOnce(usize, Vec<T>) + 'static,
    {
        self.load_task(offset, limit, Box::new(cb))
    }

    /// Convenience generic wrapper around [`ListCacheLoader::count_and_load_task`].
    pub fn count_and_load_task_with<F>(&mut self, offset: usize, limit: usize, cb: F) -> usize
    where
        F: FnOnce(usize, usize, Vec<T>) + 'static,
    {
        self.count_and_load_task(offset, limit, Box::new(cb))
    }

    /// Returns the number of queued cache operations awaiting dispatch.
    pub fn pending_count(&self) -> usize {
        self.pending_ops.len()
    }

    /// Returns `true` if `task_id` has not yet been cancelled or consumed.
    pub fn is_task_valid(&self, task_id: usize) -> bool {
        self.obj.is_task_valid(task_id)
    }

    /// Returns the cached sorted items.
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Returns the cached model revision.
    pub fn revision(&self) -> usize {
        self.revision
    }

    /// Returns the active filter pattern.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }
}

impl<T: Clone + 'static, S: ModelSource<T>> ListCacheLoader<T> for LocalListCacheLoader<T, S> {
    fn cancel_task(&mut self, task_id: usize) {
        self.obj.cancel_task(task_id);
    }

    fn count_task(&mut self, cb: Box<dyn FnOnce(usize, usize)>) -> usize {
        let task_id = self.obj.allocate_task();
        self.pending_ops
            .push_back(PendingCacheOp::Count { task_id, cb });
        task_id
    }

    fn load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<T>)>,
    ) -> usize {
        let task_id = self.obj.allocate_task();
        self.pending_ops.push_back(PendingCacheOp::Load {
            task_id,
            offset,
            limit,
            cb,
        });
        task_id
    }

    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<T>)>,
    ) -> usize {
        let task_id = self.obj.allocate_task();
        self.pending_ops.push_back(PendingCacheOp::CountAndLoad {
            task_id,
            offset,
            limit,
            cb,
        });
        task_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Debug)]
    struct MockSource {
        revision: Cell<usize>,
        dying: Cell<bool>,
        data_fetches: Cell<usize>,
        rows: RefCell<Vec<String>>,
    }

    impl MockSource {
        fn new(revision: usize, rows: Vec<&str>) -> Self {
            Self {
                revision: Cell::new(revision),
                dying: Cell::new(false),
                data_fetches: Cell::new(0),
                rows: RefCell::new(rows.into_iter().map(str::to_owned).collect()),
            }
        }

        fn set_rows(&self, new_revision: usize, rows: Vec<&str>) {
            *self.rows.borrow_mut() = rows.into_iter().map(str::to_owned).collect();
            self.revision.set(new_revision);
        }
    }

    impl ModelSource<String> for MockSource {
        fn get_model_revision(&self) -> usize {
            self.revision.get()
        }

        fn get_model_data(&self, pattern: &str) -> Vec<String> {
            self.data_fetches.set(self.data_fetches.get() + 1);
            self.rows
                .borrow()
                .iter()
                .filter(|item| pattern.is_empty() || item.contains(pattern))
                .cloned()
                .collect()
        }

        fn is_dying(&self) -> bool {
            self.dying.get()
        }
    }

    #[test]
    fn obj_task_allocation_and_cancellation() {
        let mut obj = LocalListCacheLoaderObj::new();
        let ran = Rc::new(RefCell::new(Vec::new()));

        let r1 = Rc::clone(&ran);
        let id1 = obj.run_task_async(move |id| r1.borrow_mut().push(id));
        let r2 = Rc::clone(&ran);
        let id2 = obj.run_task_async(move |id| r2.borrow_mut().push(id));
        let r3 = Rc::clone(&ran);
        let id3 = obj.run_task_async(move |id| r3.borrow_mut().push(id));

        assert_eq!((id1, id2, id3), (1, 2, 3));
        assert!(obj.cancel_task(id2));
        assert!(!obj.cancel_task(id2));
        assert!(!obj.is_task_valid(id2));

        let executed = obj.flush_tasks();
        assert_eq!(executed, 2);
        assert_eq!(*ran.borrow(), vec![1, 3]);
        assert_eq!(obj.pending_count(), 0);
        assert_eq!(obj.valid_task_count(), 0);
    }

    #[test]
    fn count_load_and_pagination_slices() {
        let src = Rc::new(MockSource::new(
            1,
            vec!["track_c", "other", "track_a", "track_b", "track_d"],
        ));
        let mut loader = LocalListCacheLoader::with_less_comparator(
            Rc::clone(&src),
            "track_",
            |a: &String, b: &String| a < b,
        );

        let count_out = Rc::new(RefCell::new(None));
        let c_out = Rc::clone(&count_out);
        let t1 = loader.count_task_with(move |id, count| {
            *c_out.borrow_mut() = Some((id, count));
        });

        let load_out = Rc::new(RefCell::new(None));
        let l_out = Rc::clone(&load_out);
        let t2 = loader.load_task_with(1, 2, move |id, data| {
            *l_out.borrow_mut() = Some((id, data));
        });

        let both_out = Rc::new(RefCell::new(None));
        let b_out = Rc::clone(&both_out);
        let t3 = loader.count_and_load_task_with(2, 0, move |id, count, data| {
            *b_out.borrow_mut() = Some((id, count, data));
        });

        let overflow_out = Rc::new(RefCell::new(None));
        let o_out = Rc::clone(&overflow_out);
        let t4 = loader.load_task_with(3, usize::MAX, move |id, data| {
            *o_out.borrow_mut() = Some((id, data));
        });

        let oob_out = Rc::new(RefCell::new(None));
        let ob_out = Rc::clone(&oob_out);
        let t5 = loader.load_task_with(99, 10, move |id, data| {
            *ob_out.borrow_mut() = Some((id, data));
        });

        assert_eq!(loader.flush_tasks(), 5);
        assert_eq!(*count_out.borrow(), Some((t1, 4)));
        assert_eq!(
            *load_out.borrow(),
            Some((t2, vec!["track_b".to_owned(), "track_c".to_owned()]))
        );
        assert_eq!(
            *both_out.borrow(),
            Some((t3, 4, vec!["track_c".to_owned(), "track_d".to_owned()]))
        );
        assert_eq!(*overflow_out.borrow(), Some((t4, vec!["track_d".to_owned()])));
        assert_eq!(*oob_out.borrow(), Some((t5, Vec::new())));
    }

    #[test]
    fn revision_caching_and_refresh() {
        let src = Rc::new(MockSource::new(1, vec!["b", "a"]));
        let mut loader = LocalListCacheLoader::new(Rc::clone(&src), "", Ord::cmp);

        assert!(loader.update_data());
        assert_eq!(loader.items(), &["a".to_owned(), "b".to_owned()]);
        assert_eq!(loader.revision(), 1);
        assert_eq!(src.data_fetches.get(), 1);

        // Same revision: cached data is reused without calling get_model_data again.
        assert!(loader.update_data());
        assert_eq!(src.data_fetches.get(), 1);

        // Bumped revision triggers re-fetch and re-sort.
        src.set_rows(2, vec!["z", "m", "a"]);
        assert!(loader.update_data());
        assert_eq!(
            loader.items(),
            &["a".to_owned(), "m".to_owned(), "z".to_owned()]
        );
        assert_eq!(loader.revision(), 2);
        assert_eq!(src.data_fetches.get(), 2);
    }

    #[test]
    fn dying_source_and_cancelled_tasks_do_not_invoke_callbacks() {
        let src = Rc::new(MockSource::new(1, vec!["x", "y"]));
        let weak_src = Rc::downgrade(&src);
        let mut loader = LocalListCacheLoader::new(weak_src, "", Ord::cmp);

        let invoked = Rc::new(Cell::new(0usize));

        let inv1 = Rc::clone(&invoked);
        let cancelled_id = loader.count_task_with(move |_, _| {
            inv1.set(inv1.get() + 1);
        });
        loader.cancel_task(cancelled_id);

        let inv2 = Rc::clone(&invoked);
        let _pending_id = loader.load_task_with(0, 10, move |_, _| {
            inv2.set(inv2.get() + 1);
        });

        // Drop the backing source before tasks flush so Weak upgrades fail -> is_dying() == true.
        drop(src);
        assert!(!loader.update_data());
        assert_eq!(loader.flush_tasks(), 0);
        assert_eq!(invoked.get(), 0);
    }
}
