//! Pure-Rust port of `modules/gui/skins2/utils/pointer.hpp` from `videolan/vlc`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under GPL-2.0-or-later.

use std::ops::Deref;
use std::rc::Rc;

use crate::prelude::*;

/// Reference-counting smart pointer ported from `CountedPtr<T>` in
/// `modules/gui/skins2/utils/pointer.hpp`.
///
/// Mirrors the C++ `CountedPtr<T>` semantics in safe Rust:
/// - A null `CountedPtr` (`None`) has `strong_count() == 0` and `unique() == true`.
/// - Cloning increments the reference count (`acquire`).
/// - Dropping or reassigning decrements the reference count and drops the
///   managed `T` when the last reference is released (`release`).
#[derive(Debug)]
pub struct CountedPtr<T: ?Sized> {
    inner: Option<Rc<T>>,
}

impl<T> CountedPtr<T> {
    /// Creates a `CountedPtr` from an optional owned value (`CountedPtr(T *pPtr = 0)`).
    pub fn new(ptr: Option<T>) -> Self {
        Self {
            inner: ptr.map(Rc::new),
        }
    }

    /// Creates a non-null `CountedPtr` owning `value`.
    pub fn from_value(value: T) -> Self {
        Self {
            inner: Some(Rc::new(value)),
        }
    }

    /// Replaces the managed value with `value` (or clears to null if `None`),
    /// releasing any previously held reference.
    pub fn reset(&mut self, value: Option<T>) {
        self.inner = value.map(Rc::new);
    }

    /// Returns a mutable reference to the inner value, cloning it out of a
    /// shared allocation if necessary (copy-on-write). Returns `None` if null.
    pub fn make_mut(&mut self) -> Option<&mut T>
    where
        T: Clone,
    {
        self.inner.as_mut().map(Rc::make_mut)
    }

    /// Extracts the inner value if this `CountedPtr` is non-null and unique.
    pub fn try_unwrap(self) -> Result<T, Self> {
        match self.inner {
            Some(rc) => Rc::try_unwrap(rc).map_err(|rc| Self { inner: Some(rc) }),
            None => Err(Self { inner: None }),
        }
    }
}

impl<T: ?Sized> CountedPtr<T> {
    /// Creates a null `CountedPtr`.
    pub const fn null() -> Self {
        Self { inner: None }
    }

    /// Wraps an existing `Rc<T>` in a `CountedPtr`.
    pub fn from_rc(rc: Rc<T>) -> Self {
        Self { inner: Some(rc) }
    }

    /// Returns `true` if the pointer is null.
    pub fn is_null(&self) -> bool {
        self.inner.is_none()
    }

    /// Returns an immutable reference to the managed value, or `None` if null
    /// (mirrors `CountedPtr::get()`).
    pub fn get(&self) -> Option<&T> {
        self.inner.as_deref()
    }

    /// Returns an immutable reference to the managed value, or `Err(VlcError::NoObj)` if null.
    pub fn try_get(&self) -> VlcResult<&T> {
        self.inner.as_deref().ok_or(VlcError::NoObj)
    }

    /// Returns a mutable reference if the pointer is non-null and unique.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.inner.as_mut().and_then(Rc::get_mut)
    }

    /// Returns `true` if the pointer holds the sole reference or is null
    /// (mirrors `m_pCounter ? m_pCounter->m_count == 1 : true`).
    pub fn unique(&self) -> bool {
        match &self.inner {
            Some(rc) => Rc::strong_count(rc) == 1,
            None => true,
        }
    }

    /// Returns the current reference count (`0` when null).
    pub fn strong_count(&self) -> usize {
        match &self.inner {
            Some(rc) => Rc::strong_count(rc),
            None => 0,
        }
    }

    /// Returns `true` if both `CountedPtr` instances point to the same allocation
    /// or are both null.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.inner, &other.inner) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Releases the current reference and sets this pointer to null.
    pub fn clear(&mut self) {
        self.inner = None;
    }

    /// Consumes the `CountedPtr`, returning the underlying `Option<Rc<T>>`.
    pub fn into_rc(self) -> Option<Rc<T>> {
        self.inner
    }
}

impl<T: ?Sized> Clone for CountedPtr<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

impl<T: ?Sized> Default for CountedPtr<T> {
    fn default() -> Self {
        Self::null()
    }
}

impl<T: ?Sized + PartialEq> PartialEq for CountedPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl<T: ?Sized + Eq> Eq for CountedPtr<T> {}

impl<T: ?Sized> Deref for CountedPtr<T> {
    type Target = T;

    /// Dereferences the managed value (mirrors `operator*` / `operator->`).
    ///
    /// # Panics
    /// Panics if the `CountedPtr` is null; use [`CountedPtr::get`] or
    /// [`CountedPtr::try_get`] for fallible access.
    fn deref(&self) -> &Self::Target {
        self.inner
            .as_deref()
            .expect("CountedPtr::deref called on a null pointer")
    }
}

impl<T> From<T> for CountedPtr<T> {
    fn from(value: T) -> Self {
        Self::from_value(value)
    }
}

impl<T> From<Option<T>> for CountedPtr<T> {
    fn from(value: Option<T>) -> Self {
        Self::new(value)
    }
}

impl<T: ?Sized> From<Rc<T>> for CountedPtr<T> {
    fn from(rc: Rc<T>) -> Self {
        Self::from_rc(rc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct DropCounter<'a> {
        value: i32,
        drops: &'a Cell<usize>,
    }

    impl Drop for DropCounter<'_> {
        fn drop(&mut self) {
            self.drops.set(self.drops.get() + 1);
        }
    }

    #[test]
    fn null_pointer_is_unique_and_empty() {
        let ptr: CountedPtr<i32> = CountedPtr::null();
        assert!(ptr.is_null());
        assert!(ptr.unique());
        assert_eq!(ptr.strong_count(), 0);
        assert_eq!(ptr.get(), None);
        assert_eq!(ptr.try_get(), Err(VlcError::NoObj));

        let default_ptr = CountedPtr::<i32>::default();
        assert!(ptr.ptr_eq(&default_ptr));
        assert_eq!(ptr, default_ptr);
    }

    #[test]
    fn acquire_and_release_manage_refcount_and_drop() {
        let drops = Cell::new(0);
        {
            let p1 = CountedPtr::from_value(DropCounter {
                value: 42,
                drops: &drops,
            });
            assert!(!p1.is_null());
            assert!(p1.unique());
            assert_eq!(p1.strong_count(), 1);
            assert_eq!(p1.value, 42);

            let p2 = p1.clone();
            assert!(!p1.unique());
            assert!(!p2.unique());
            assert_eq!(p1.strong_count(), 2);
            assert!(p1.ptr_eq(&p2));
            assert_eq!(drops.get(), 0);

            drop(p2);
            assert!(p1.unique());
            assert_eq!(p1.strong_count(), 1);
            assert_eq!(drops.get(), 0);
        }
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn assignment_reset_and_clear_release_previous() {
        let drops_a = Cell::new(0);
        let drops_b = Cell::new(0);

        let mut p1 = CountedPtr::from_value(DropCounter {
            value: 1,
            drops: &drops_a,
        });
        let p2 = CountedPtr::from_value(DropCounter {
            value: 2,
            drops: &drops_b,
        });

        p1 = p2.clone();
        assert_eq!(drops_a.get(), 1);
        assert_eq!(drops_b.get(), 0);
        assert_eq!(p1.value, 2);
        assert_eq!(p1.strong_count(), 2);

        p1.clear();
        assert!(p1.is_null());
        assert_eq!(drops_b.get(), 0);
        assert!(p2.unique());

        drop(p2);
        assert_eq!(drops_b.get(), 1);
    }

    #[test]
    fn get_mut_and_try_unwrap_respect_uniqueness() {
        let mut p1 = CountedPtr::new(Some(10));
        assert_eq!(p1.get(), Some(&10));
        assert_eq!(*p1, 10);

        if let Some(val) = p1.get_mut() {
            *val = 20;
        }
        assert_eq!(*p1, 20);

        let p2 = p1.clone();
        assert!(p1.get_mut().is_none());
        let p1 = p1.try_unwrap().expect_err("shared pointer must not unwrap");
        drop(p2);

        assert_eq!(p1.try_unwrap().ok(), Some(20));
    }
}
