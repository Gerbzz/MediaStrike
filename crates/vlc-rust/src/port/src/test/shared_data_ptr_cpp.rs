//! Pure-Rust port of `videolan/vlc` `src/test/shared_data_ptr.cpp`.
//!
//! Upstream provenance:
//! - Source: `src/test/shared_data_ptr.cpp` (exercising `vlc::vlc_shared_data_ptr`
//!   from `include/vlc_cxx_helpers.hpp`)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VideoLAN / VLC authors)
//!
//! This module provides a safe, deterministic pure-Rust model of VLC's
//! intrusive reference-counted RAII smart pointer (`vlc_shared_data_ptr`)
//! and ports all test scenarios from `src/test/shared_data_ptr.cpp`:
//! - `test_raii`
//! - `test_assignment`
//! - `test_reset`
//! - `test_vector`

#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::Cell;
use std::rc::Rc;

/// Trait representing a C-style shared resource with explicit `hold` and
/// `release` reference-counting operations (mirroring `HOLD` / `RELEASE`
/// template parameters of `vlc::vlc_shared_data_ptr`).
pub trait SharedResource {
    /// Increment the intrusive reference count.
    fn hold(&self);

    /// Decrement the intrusive reference count.
    fn release(&self);
}

/// Safe RAII wrapper for a shared resource managed via explicit `hold` and
/// `release` hooks, mirroring `vlc::vlc_shared_data_ptr<T, HOLD, RELEASE>`.
#[derive(Debug)]
pub struct SharedDataPtr<T: SharedResource> {
    ptr: Option<Rc<T>>,
}

impl<T: SharedResource> Default for SharedDataPtr<T> {
    fn default() -> Self {
        Self { ptr: None }
    }
}

impl<T: SharedResource> SharedDataPtr<T> {
    /// Create an empty (`nullptr`) `SharedDataPtr`.
    pub const fn null() -> Self {
        Self { ptr: None }
    }

    /// Wrap a shared resource.
    ///
    /// If `ptr` is `Some` and `hold` is `true`, `T::hold` is invoked (preserving
    /// caller shared ownership). If `hold` is `false`, caller ownership is
    /// transferred directly into this wrapper without calling `T::hold`.
    pub fn new(ptr: Option<Rc<T>>, hold: bool) -> Self {
        if hold {
            if let Some(ref inner) = ptr {
                inner.hold();
            }
        }
        Self { ptr }
    }

    /// Returns `true` if this wrapper currently holds a resource (`operator bool()`).
    pub fn is_valid(&self) -> bool {
        self.ptr.is_some()
    }

    /// Borrow the underlying resource if present (`operator->()` / `get()`).
    pub fn get(&self) -> Option<&T> {
        self.ptr.as_deref()
    }

    /// Borrow the underlying `Rc<T>` handle if present.
    pub fn rc(&self) -> Option<&Rc<T>> {
        self.ptr.as_ref()
    }

    /// Replace the managed resource.
    ///
    /// Mirrors `vlc_shared_data_ptr::reset(newptr, hold)`:
    /// acquires `new_ptr` (when `hold` is `true`) *before* releasing the
    /// previously held resource so resetting to the same resource remains safe.
    pub fn reset(&mut self, new_ptr: Option<Rc<T>>, hold: bool) {
        if hold {
            if let Some(ref inner) = new_ptr {
                inner.hold();
            }
        }
        if let Some(ref prev) = self.ptr {
            prev.release();
        }
        self.ptr = new_ptr;
    }

    /// Copy-assign from another `SharedDataPtr` (`operator=(const &other)`).
    pub fn assign(&mut self, other: &Self) {
        self.reset(other.ptr.clone(), true);
    }

    /// Move-assign from another `SharedDataPtr` (`operator=(&&other)`),
    /// leaving `other` empty (`None`) without altering reference counts.
    pub fn move_from(&mut self, other: &mut Self) {
        if std::ptr::eq(self, other) {
            return;
        }
        let taken = other.ptr.take();
        self.reset(taken, false);
    }
}

impl<T: SharedResource> Clone for SharedDataPtr<T> {
    fn clone(&self) -> Self {
        Self::new(self.ptr.clone(), true)
    }
}

impl<T: SharedResource> Drop for SharedDataPtr<T> {
    fn drop(&mut self) {
        if let Some(ref inner) = self.ptr {
            inner.release();
        }
    }
}

impl<T: SharedResource> PartialEq for SharedDataPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.ptr, &other.ptr) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T: SharedResource> Eq for SharedDataPtr<T> {}

/// Mock reference-counted resource matching `struct mockrc` in
/// `src/test/shared_data_ptr.cpp`.
#[derive(Debug)]
pub struct MockRc {
    count: Cell<i32>,
}

impl Default for MockRc {
    fn default() -> Self {
        Self::new()
    }
}

impl MockRc {
    /// Construct a `MockRc` initialized with `count = 1`.
    pub fn new() -> Self {
        Self {
            count: Cell::new(1),
        }
    }

    /// Return the current reference count.
    pub fn count(&self) -> i32 {
        self.count.get()
    }
}

/// Port of `mockrc_Hold(mockrc *p)`.
pub fn mockrc_hold(p: &MockRc) {
    let cur = p.count.get();
    assert!(cur > 0, "mockrc_hold called with non-positive count: {cur}");
    p.count.set(cur + 1);
}

/// Port of `mockrc_Release(mockrc *p)`.
pub fn mockrc_release(p: &MockRc) {
    let cur = p.count.get();
    assert!(
        cur > 0,
        "mockrc_release called with non-positive count: {cur}"
    );
    p.count.set(cur - 1);
}

impl SharedResource for MockRc {
    fn hold(&self) {
        mockrc_hold(self);
    }

    fn release(&self) {
        mockrc_release(self);
    }
}

/// Type alias matching `using MockRcPtr = ::vlc::vlc_shared_data_ptr<mockrc, ...>;`.
pub type MockRcPtr = SharedDataPtr<MockRc>;

/// Deterministic Fisher-Yates shuffle using a fixed-seed xorshift64 PRNG.
fn deterministic_shuffle<T>(slice: &mut [T], seed: u64) {
    let mut state = if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed };
    for i in (1..slice.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state as usize) % (i + 1);
        slice.swap(i, j);
    }
}

/// Port of `test_raii()` from `src/test/shared_data_ptr.cpp`.
pub fn test_raii() {
    let mock = Rc::new(MockRc::new());

    {
        let ptr = MockRcPtr::new(Some(Rc::clone(&mock)), true);
        assert!(ptr.is_valid());
        assert_eq!(mock.count(), 2);
        assert_eq!(ptr.get().expect("ptr must hold mock").count(), 2);

        {
            mockrc_hold(&mock);
            /* transfer the ownership */
            let ptr2 = MockRcPtr::new(Some(Rc::clone(&mock)), false);
            assert!(ptr2.is_valid());
            assert_eq!(ptr.get().expect("ptr must hold mock").count(), 3);
        }

        assert_eq!(ptr.get().expect("ptr must hold mock").count(), 2);
    }

    assert_eq!(mock.count(), 1);
}

/// Port of `test_assignment()` from `src/test/shared_data_ptr.cpp`.
pub fn test_assignment() {
    let mock = Rc::new(MockRc::new());

    let mut ptr = MockRcPtr::new(Some(Rc::clone(&mock)), false);
    assert_eq!(mock.count(), 1);

    {
        let mut ptr2 = ptr.clone();
        assert_eq!(mock.count(), 2);

        {
            let mut ptr3 = std::mem::take(&mut ptr2);
            assert_eq!(mock.count(), 2);

            /* assign a nullptr, this releases the previous one */
            ptr3 = MockRcPtr::default();
            assert_eq!(mock.count(), 1);

            ptr3 = MockRcPtr::new(Some(Rc::clone(&mock)), true);
            assert_eq!(mock.count(), 2);

            let _ptr4 = std::mem::take(&mut ptr3);
            assert_eq!(mock.count(), 2);
            assert!(!ptr3.is_valid());
        }
        /* _ptr4 is the only wrapper alive (ptr3 had been moved), count is
         * decremented by 1 */
        assert_eq!(mock.count(), 1);
    }

    /* ptr2 had been moved, no decrement */
    assert_eq!(mock.count(), 1);

    /* self-assignment should have no effect */
    let same = ptr.rc().cloned();
    ptr.reset(same, true);
    assert_eq!(mock.count(), 1);
}

/// Port of `test_reset()` from `src/test/shared_data_ptr.cpp`.
pub fn test_reset() {
    let mock = Rc::new(MockRc::new());

    {
        let mut ptr = MockRcPtr::new(Some(Rc::clone(&mock)), false);
        assert_eq!(mock.count(), 1);

        /* hold once, release once, count is not changed */
        ptr.reset(Some(Rc::clone(&mock)), true);
        assert_eq!(mock.count(), 1);

        mockrc_hold(&mock);
        assert_eq!(mock.count(), 2);

        ptr.reset(None, true);
        assert_eq!(mock.count(), 1);

        ptr.reset(Some(Rc::clone(&mock)), false);
        assert_eq!(mock.count(), 1);
    }

    /* ownership had transferred to ptr, which has been destroyed */
    assert_eq!(mock.count(), 0);
}

/// Port of `test_vector()` from `src/test/shared_data_ptr.cpp`.
pub fn test_vector() {
    let mock = Rc::new(MockRc::new());

    {
        let mut vec = vec![MockRcPtr::new(Some(Rc::clone(&mock)), false); 10];
        assert_eq!(mock.count(), 10);

        deterministic_shuffle(&mut vec, 0x564c_435f_5445_5354);
        assert_eq!(mock.count(), 10);

        {
            let mut vec2 = vec.clone();
            assert_eq!(mock.count(), 20);

            vec2.push(MockRcPtr::new(Some(Rc::clone(&mock)), true));
            assert_eq!(mock.count(), 21);
        }

        assert_eq!(mock.count(), 10);

        vec.drain(2..6);
        assert_eq!(mock.count(), 6);

        vec.push(MockRcPtr::new(Some(Rc::clone(&mock)), true));
        assert_eq!(mock.count(), 7);
    }

    /* ownership was transferred to vec constructor */
    assert_eq!(mock.count(), 0);
}

/// Run all ported test cases (equivalent to `main()` in `src/test/shared_data_ptr.cpp`).
pub fn run_all_tests() {
    test_raii();
    test_assignment();
    test_reset();
    test_vector();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raii_hold_and_ownership_transfer() {
        test_raii();
    }

    #[test]
    fn assignment_copy_move_and_self_reset() {
        test_assignment();
    }

    #[test]
    fn reset_hold_transfer_and_clear() {
        test_reset();
    }

    #[test]
    fn vector_clone_shuffle_drain_and_push() {
        test_vector();
    }

    #[test]
    fn equality_null_and_move_from_edge_cases() {
        let mock_a = Rc::new(MockRc::new());
        let mock_b = Rc::new(MockRc::new());

        let mut a1 = MockRcPtr::new(Some(Rc::clone(&mock_a)), true);
        let a2 = a1.clone();
        let mut b1 = MockRcPtr::new(Some(Rc::clone(&mock_b)), true);
        let empty = MockRcPtr::null();

        assert_eq!(a1, a2);
        assert_ne!(a1, b1);
        assert_ne!(a1, empty);
        assert_eq!(empty, MockRcPtr::default());
        assert!(!empty.is_valid());
        assert!(empty.get().is_none());

        // Move from b1 into a1 transfers ownership cleanly.
        a1.move_from(&mut b1);
        assert!(!b1.is_valid());
        assert_eq!(mock_a.count(), 2); // original + a2
        assert_eq!(mock_b.count(), 2); // original + a1 (moved from b1)

        // assign overwrites a1 with a2 (mock_a), releasing mock_b.
        a1.assign(&a2);
        assert_eq!(a1, a2);
        assert_eq!(mock_a.count(), 3);
        assert_eq!(mock_b.count(), 1);

        drop(a1);
        drop(a2);
        assert_eq!(mock_a.count(), 1);
        assert_eq!(mock_b.count(), 1);

        run_all_tests();
    }
}
