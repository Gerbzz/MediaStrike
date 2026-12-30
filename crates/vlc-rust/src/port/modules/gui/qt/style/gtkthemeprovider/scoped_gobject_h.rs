//! Pure-Rust port of `modules/gui/qt/style/gtkthemeprovider/scoped_gobject.h`
//! from `videolan/vlc`.
//!
//! # License & Provenance
//!
//! Ported from upstream VLC (`modules/gui/qt/style/gtkthemeprovider/scoped_gobject.h`),
//! Copyright (C) 2022 VLC authors and VideoLAN, licensed under the GNU General
//! Public License as published by the Free Software Foundation; either version 2
//! of the License, or (at your option) any later version (`GPL-2.0-or-later`).
//!
//! Upstream file notes original derivation from the Chromium project:
//! Copyright 2017 The Chromium Authors. All rights reserved. Governed by a
//! BSD-style license.
//!
//! # Overview
//!
//! Provides [`ScopedGObject<T>`], an RAII smart reference wrapper analogous to
//! `std::shared_ptr` for GLib/GObject types, together with [`take_g_object`]
//! (adopts a newly created or floating reference without adding an extra ref)
//! and [`wrap_g_object`] (retains an existing non-floating reference by
//! incrementing its reference count).

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Reference-counting operations required by [`ScopedGObject<T>`].
///
/// Matches the GLib primitives used in `scoped_gobject.h`:
/// `g_object_is_floating`, `g_object_ref_sink`, `g_object_ref`, and
/// `g_object_unref`.
///
/// Implementing `unref` as a trait method preserves the upstream design point
/// where specific types (such as `GtkStyleContext`) can provide specialized
/// unref behavior.
pub trait GObjectOps: Clone {
    /// Returns `true` if the object currently holds a floating reference
    /// (`g_object_is_floating`).
    fn is_floating(&self) -> bool;

    /// Sinks a floating reference into a strong reference, or increments the
    /// reference count if not floating (`g_object_ref_sink`).
    fn ref_sink(&self);

    /// Increments the strong reference count (`g_object_ref`).
    ///
    /// Implementations should assert that the object is not floating.
    fn ref_inc(&self);

    /// Decrements the strong reference count (`g_object_unref`).
    fn unref(&self);
}

#[derive(Debug)]
struct GObjectInner<T> {
    ref_count: AtomicUsize,
    floating: AtomicBool,
    disposed: AtomicBool,
    value: T,
}

/// Safe pure-Rust reference-counted GObject handle supporting floating
/// references and disposal tracking.
///
/// Cloning [`GObjectRef<T>`] copies the underlying handle (analogous to copying
/// a raw `T*` pointer in C/C++); the GObject reference count itself is managed
/// explicitly through [`GObjectOps`] (and automatically by [`ScopedGObject`]).
#[derive(Debug)]
pub struct GObjectRef<T> {
    inner: Arc<GObjectInner<T>>,
}

impl<T> Clone for GObjectRef<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T> GObjectRef<T> {
    /// Creates a new non-floating GObject with an initial reference count of 1.
    pub fn new(value: T) -> Self {
        Self {
            inner: Arc::new(GObjectInner {
                ref_count: AtomicUsize::new(1),
                floating: AtomicBool::new(false),
                disposed: AtomicBool::new(false),
                value,
            }),
        }
    }

    /// Creates a new floating (`GInitiallyUnowned`-style) GObject with an
    /// initial reference count of 1 and `floating == true`.
    pub fn new_floating(value: T) -> Self {
        Self {
            inner: Arc::new(GObjectInner {
                ref_count: AtomicUsize::new(1),
                floating: AtomicBool::new(true),
                disposed: AtomicBool::new(false),
                value,
            }),
        }
    }

    /// Returns a shared reference to the wrapped value.
    pub fn get(&self) -> &T {
        &self.inner.value
    }

    /// Returns the current GObject reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.ref_count.load(Ordering::SeqCst)
    }

    /// Returns `true` once the GObject reference count has dropped to zero.
    pub fn is_disposed(&self) -> bool {
        self.inner.disposed.load(Ordering::SeqCst)
    }

    /// Returns `true` if `self` and `other` point to the same underlying object.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<T> GObjectOps for GObjectRef<T> {
    fn is_floating(&self) -> bool {
        self.inner.floating.load(Ordering::SeqCst)
    }

    fn ref_sink(&self) {
        if self
            .inner
            .floating
            .compare_exchange(true, false, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            self.ref_inc();
        }
    }

    fn ref_inc(&self) {
        assert!(
            !self.is_floating(),
            "cannot ref a floating GObject without sinking it first"
        );
        assert!(
            !self.is_disposed(),
            "cannot ref an already-disposed GObject"
        );
        self.inner.ref_count.fetch_add(1, Ordering::SeqCst);
    }

    fn unref(&self) {
        let prev = self.inner.ref_count.fetch_sub(1, Ordering::SeqCst);
        assert!(prev > 0, "GObject unref underflow (ref_count was already 0)");
        if prev == 1 {
            self.inner.disposed.store(true, Ordering::SeqCst);
        }
    }
}

/// RAII smart pointer for GObject-compatible handles, ported from C++
/// `ScopedGObject<T>`.
///
/// Cloning increments the underlying object's reference count (`Ref`), and
/// dropping decrements it (`Unref`).
pub struct ScopedGObject<T: GObjectOps> {
    obj: Option<T>,
}

impl<T: GObjectOps> Default for ScopedGObject<T> {
    fn default() -> Self {
        Self { obj: None }
    }
}

impl<T: GObjectOps> Clone for ScopedGObject<T> {
    fn clone(&self) -> Self {
        let cloned = Self {
            obj: self.obj.clone(),
        };
        cloned.ref_obj();
        cloned
    }
}

impl<T: GObjectOps> Drop for ScopedGObject<T> {
    fn drop(&mut self) {
        self.unref_obj();
    }
}

impl<T: GObjectOps + fmt::Debug> fmt::Debug for ScopedGObject<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScopedGObject")
            .field("obj", &self.obj)
            .finish()
    }
}

impl<T: GObjectOps> ScopedGObject<T> {
    /// Creates an empty (null) `ScopedGObject`.
    pub fn null() -> Self {
        Self::default()
    }

    /// Private constructor mirroring `explicit ScopedGObject(T* obj)`.
    fn from_raw_opt(obj: Option<T>) -> Self {
        Self { obj }
    }

    /// Returns a reference to the underlying handle, or `None` if empty.
    ///
    /// Mirrors `T* get()`.
    pub fn get(&self) -> Option<&T> {
        self.obj.as_ref()
    }

    /// Returns `true` if this `ScopedGObject` holds no object.
    pub fn is_null(&self) -> bool {
        self.obj.is_none()
    }

    /// Move-constructs a `ScopedGObject`, leaving `other` empty without
    /// modifying the object's reference count.
    ///
    /// Mirrors `ScopedGObject(ScopedGObject<T>&& other)`.
    pub fn move_from(other: &mut Self) -> Self {
        Self {
            obj: other.obj.take(),
        }
    }

    /// Copy-assigns from `other`, incrementing `other`'s reference count and
    /// releasing any previously held object.
    ///
    /// Mirrors `ScopedGObject<T>& operator=(const ScopedGObject<T>& other)`.
    pub fn assign(&mut self, other: &Self) {
        let next = other.obj.clone();
        if let Some(ref obj) = next {
            assert!(
                !obj.is_floating(),
                "cannot ref a floating GObject without sinking it first"
            );
            obj.ref_inc();
        }
        self.reset();
        self.obj = next;
    }

    /// Move-assigns from `other`, releasing any previously held object and
    /// leaving `other` empty.
    ///
    /// Mirrors `ScopedGObject<T>& operator=(ScopedGObject<T>&& other)`.
    pub fn assign_move(&mut self, other: &mut Self) {
        if std::ptr::eq(self, other) {
            return;
        }
        let next = other.obj.take();
        self.reset();
        self.obj = next;
    }

    /// Releases the held object (calling `unref`) and resets to empty.
    pub fn reset(&mut self) {
        self.unref_obj();
        self.obj = None;
    }

    /// Removes the floating reference from `obj` if it has one (`RefSink`).
    fn ref_sink_obj(&self) {
        if let Some(ref obj) = self.obj {
            if obj.is_floating() {
                obj.ref_sink();
            }
        }
    }

    /// Increments the reference count if `obj` is present (`Ref`).
    fn ref_obj(&self) {
        if let Some(ref obj) = self.obj {
            assert!(
                !obj.is_floating(),
                "cannot ref a floating GObject without sinking it first"
            );
            obj.ref_inc();
        }
    }

    /// Decrements the reference count if `obj` is present (`Unref`).
    fn unref_obj(&self) {
        if let Some(ref obj) = self.obj {
            obj.unref();
        }
    }
}

/// Creates a [`ScopedGObject<T>`] without increasing a non-floating GObject's
/// reference count, sinking any floating reference if present.
///
/// Mirrors `TakeGObject(T* obj)`. Typically used to adopt a newly-created
/// GObject (which starts with a reference count of 1 by default).
pub fn take_g_object<T: GObjectOps>(obj: T) -> ScopedGObject<T> {
    take_g_object_opt(Some(obj))
}

/// Optional-handle variant of [`take_g_object`], returning an empty
/// [`ScopedGObject<T>`] when `obj` is `None`.
pub fn take_g_object_opt<T: GObjectOps>(obj: Option<T>) -> ScopedGObject<T> {
    let scoped = ScopedGObject::from_raw_opt(obj);
    scoped.ref_sink_obj();
    scoped
}

/// Creates a [`ScopedGObject<T>`] and increases the GObject's reference count
/// by 1.
///
/// Mirrors `WrapGObject(T* obj)`. Typically used to retain an existing
/// non-floating GObject.
pub fn wrap_g_object<T: GObjectOps>(obj: T) -> ScopedGObject<T> {
    wrap_g_object_opt(Some(obj))
}

/// Optional-handle variant of [`wrap_g_object`], returning an empty
/// [`ScopedGObject<T>`] when `obj` is `None`.
pub fn wrap_g_object_opt<T: GObjectOps>(obj: Option<T>) -> ScopedGObject<T> {
    let scoped = ScopedGObject::from_raw_opt(obj);
    scoped.ref_obj();
    scoped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_non_floating_and_clone_drop_lifecycle() {
        let raw = GObjectRef::new("gtk-widget");
        assert_eq!(raw.ref_count(), 1);
        assert!(!raw.is_floating());

        let s1 = take_g_object(raw.clone());
        assert_eq!(raw.ref_count(), 1);
        assert_eq!(s1.get().map(|r| *r.get()), Some("gtk-widget"));

        {
            let s2 = s1.clone();
            assert_eq!(raw.ref_count(), 2);
            assert!(!raw.is_disposed());
            drop(s2);
        }

        assert_eq!(raw.ref_count(), 1);
        assert!(!raw.is_disposed());
        drop(s1);
        assert_eq!(raw.ref_count(), 0);
        assert!(raw.is_disposed());
    }

    #[test]
    fn take_floating_sinks_without_extra_ref_and_wrap_increments() {
        let raw = GObjectRef::new_floating(42u32);
        assert!(raw.is_floating());
        assert_eq!(raw.ref_count(), 1);

        let s1 = take_g_object(raw.clone());
        assert!(!raw.is_floating());
        assert_eq!(raw.ref_count(), 1);

        let s2 = wrap_g_object(raw.clone());
        assert_eq!(raw.ref_count(), 2);

        drop(s1);
        assert_eq!(raw.ref_count(), 1);
        assert!(!raw.is_disposed());

        drop(s2);
        assert_eq!(raw.ref_count(), 0);
        assert!(raw.is_disposed());
    }

    #[test]
    #[should_panic(expected = "floating")]
    fn wrap_floating_panics_matching_cpp_assert() {
        let floating = GObjectRef::new_floating(99i32);
        let _ = wrap_g_object(floating);
    }

    #[test]
    fn copy_assign_move_assign_and_null_handles() {
        let empty: ScopedGObject<GObjectRef<i32>> = take_g_object_opt(None);
        assert!(empty.is_null());
        let empty_wrap: ScopedGObject<GObjectRef<i32>> = wrap_g_object_opt(None);
        assert!(empty_wrap.is_null());

        let obj1 = GObjectRef::new(10);
        let obj2 = GObjectRef::new(20);
        let mut a = take_g_object(obj1.clone());
        let b = take_g_object(obj2.clone());

        // Copy assignment unrefs obj1 and refs obj2.
        a.assign(&b);
        assert!(obj1.is_disposed());
        assert_eq!(obj2.ref_count(), 2);
        assert_eq!(a.get().map(|r| *r.get()), Some(20));

        // Move construction transfers ownership without touching ref_count.
        let mut c = ScopedGObject::move_from(&mut a);
        assert!(a.is_null());
        assert_eq!(obj2.ref_count(), 2);

        // Move assignment releases b's ref into a and clears c.
        a.assign_move(&mut c);
        assert!(c.is_null());
        assert_eq!(obj2.ref_count(), 2);

        drop(a);
        drop(b);
        assert!(obj2.is_disposed());
    }

    #[test]
    fn custom_unref_overload_for_specialized_gobject() {
        #[derive(Clone)]
        struct GtkStyleContextStub {
            refs: Arc<AtomicUsize>,
            custom_unrefs: Arc<AtomicUsize>,
        }

        impl GObjectOps for GtkStyleContextStub {
            fn is_floating(&self) -> bool {
                false
            }
            fn ref_sink(&self) {}
            fn ref_inc(&self) {
                self.refs.fetch_add(1, Ordering::SeqCst);
            }
            fn unref(&self) {
                self.refs.fetch_sub(1, Ordering::SeqCst);
                self.custom_unrefs.fetch_add(1, Ordering::SeqCst);
            }
        }

        let refs = Arc::new(AtomicUsize::new(1));
        let custom_unrefs = Arc::new(AtomicUsize::new(0));
        let ctx = GtkStyleContextStub {
            refs: Arc::clone(&refs),
            custom_unrefs: Arc::clone(&custom_unrefs),
        };

        let scoped = take_g_object(ctx);
        let cloned = scoped.clone();
        assert_eq!(refs.load(Ordering::SeqCst), 2);
        drop(cloned);
        drop(scoped);
        assert_eq!(refs.load(Ordering::SeqCst), 0);
        assert_eq!(custom_unrefs.load(Ordering::SeqCst), 2);
    }
}
