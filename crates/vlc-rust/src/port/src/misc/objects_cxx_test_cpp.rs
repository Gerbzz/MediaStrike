//! Pure-Rust port of `videolan/vlc` `src/misc/objects_cxx_test.cpp`.
//!
//! Upstream provenance:
//! - File: `src/misc/objects_cxx_test.cpp` (`vlc_object_t` C++ helper tests)
//! - Copyright (C) 2023 Videolabs (Alexandre Janniaux <ajanni@videolabs.io>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Verifies that typed C++ object creation (`vlc_object_create<T>`) runs the
//! type's default constructor without zero-overwriting the embedded
//! `vlc_object_t` internals, invokes the type's destructor on typed deletion
//! (`vlc_object_delete`), and skips the C++ destructor when an untyped
//! zero-initialized C object is deleted via its base `vlc_object_t` handle.

use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static OBJECT_TYPE_DESTRUCTOR_CALLED: Cell<bool> = const { Cell::new(false) };
}

/// Private internals attached to an initialized [`VlcObject`]
/// (`struct vlc_object_internals`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObjectInternals {
    pub id: u64,
    pub type_name: String,
    pub parent_id: Option<u64>,
    pub vars_destroyed: bool,
}

/// Common VLC object base (`struct vlc_object_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObject {
    /// Internal object state (`priv` in C; `Some` once initialized).
    pub internals: Option<VlcObjectInternals>,
    pub no_interact: bool,
    /// Module probe flag when the probe is forced.
    pub force: bool,
}

impl VlcObject {
    /// Creates an uninitialized [`VlcObject`].
    pub const fn new() -> Self {
        Self {
            internals: None,
            no_interact: false,
            force: false,
        }
    }

    /// Returns `true` when private object internals are initialized (`obj.priv != NULL`).
    pub const fn has_priv(&self) -> bool {
        self.internals.is_some()
    }
}

/// Trait implemented by compound VLC object types embedding a [`VlcObject`]
/// (analogous to `VLC_OBJECT(x)` in `vlc_objects.h`).
pub trait VlcObjectSub {
    fn vlc_object(&self) -> &VlcObject;
    fn vlc_object_mut(&mut self) -> &mut VlcObject;
}

impl VlcObjectSub for VlcObject {
    fn vlc_object(&self) -> &VlcObject {
        self
    }

    fn vlc_object_mut(&mut self) -> &mut VlcObject {
        self
    }
}

/// Trait representing zero-initialized C-style object allocation
/// (`vlc_object_create(parent, sizeof(T))`).
pub trait VlcZeroInit {
    fn zeroed() -> Self;
}

/// Type-safe [`VlcObject`] reference projection (`VLC_OBJECT(x)`).
pub fn vlc_object<T: VlcObjectSub>(obj: &T) -> &VlcObject {
    obj.vlc_object()
}

/// Type-safe mutable [`VlcObject`] reference projection (`VLC_OBJECT(x)`).
pub fn vlc_object_mut<T: VlcObjectSub>(obj: &mut T) -> &mut VlcObject {
    obj.vlc_object_mut()
}

/// Standalone test stub for `var_DestroyAll(vlc_object_t *)`.
pub fn var_destroy_all(obj: &mut VlcObject) {
    if let Some(internals) = obj.internals.as_mut() {
        internals.vars_destroyed = true;
    }
}

/// Initializes a [`VlcObject`] with an optional parent and type name
/// (`vlc_object_init`).
pub fn vlc_object_init(
    obj: &mut VlcObject,
    parent: Option<&VlcObject>,
    type_name: &str,
) -> VlcResult<()> {
    let parent_id = match parent {
        Some(p) => {
            let internals = p.internals.as_ref().ok_or(VlcError::NoObj)?;
            Some(internals.id)
        }
        None => None,
    };

    let id = NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed);
    obj.internals = Some(VlcObjectInternals {
        id,
        type_name: type_name.to_owned(),
        parent_id,
        vars_destroyed: false,
    });
    Ok(())
}

/// Deinitializes a [`VlcObject`], destroying its variables and clearing
/// private internals (`vlc_object_deinit`).
pub fn vlc_object_deinit(obj: &mut VlcObject) {
    var_destroy_all(obj);
    obj.internals = None;
}

/// Allocates and default-constructs a typed VLC child object without
/// zero-overwriting the initialized `VlcObject` base (`vlc_object_create<T>(parent)`).
pub fn vlc_object_create<T: VlcObjectSub + Default>(parent: &VlcObject) -> VlcResult<Box<T>> {
    if !parent.has_priv() {
        return Err(VlcError::NoObj);
    }

    let mut obj = Box::new(T::default());
    vlc_object_init(
        obj.vlc_object_mut(),
        Some(parent),
        std::any::type_name::<T>(),
    )?;
    Ok(obj)
}

/// Deletes a typed VLC child object, deinitializing its base `VlcObject`
/// and running `T`'s destructor (`vlc_object_delete(child)`).
pub fn vlc_object_delete<T: VlcObjectSub>(mut obj: Box<T>) {
    vlc_object_deinit(obj.vlc_object_mut());
    drop(obj);
}

/// Handle to an untyped C-allocated object whose `T` fields were
/// zero-initialized and whose `Drop` implementation is NOT invoked when
/// deleted through the base `VlcObject` handle.
#[derive(Debug)]
pub struct VlcRawObject<T: VlcObjectSub> {
    inner: Box<ManuallyDrop<T>>,
}

impl<T: VlcObjectSub> Deref for VlcRawObject<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<T: VlcObjectSub> DerefMut for VlcRawObject<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

/// Allocates a zero-initialized C-style child object with initialized
/// `VlcObject` internals (`vlc_object_create(parent, sizeof(T))`).
pub fn vlc_object_create_untyped<T: VlcObjectSub + VlcZeroInit>(
    parent: &VlcObject,
) -> VlcResult<VlcRawObject<T>> {
    if !parent.has_priv() {
        return Err(VlcError::NoObj);
    }

    let mut inner = Box::new(ManuallyDrop::new(T::zeroed()));
    vlc_object_init(inner.vlc_object_mut(), Some(parent), "generic")?;
    Ok(VlcRawObject { inner })
}

/// Deletes a raw C-style object through its base [`VlcObject`] handle:
/// deinitializes `VlcObject` internals without invoking `T`'s C++ destructor
/// (`vlc_object_delete(VLC_OBJECT(child_c))`).
pub fn vlc_object_delete_base<T: VlcObjectSub>(mut obj: VlcRawObject<T>) {
    vlc_object_deinit(obj.inner.vlc_object_mut());
    // Dropping `Box<ManuallyDrop<T>>` frees the heap allocation without calling
    // `T::drop`, matching C `vlc_object_delete(VLC_OBJECT(child_c))`.
}

/// Test object mirroring `struct ObjectType` in `objects_cxx_test.cpp`.
#[derive(Debug)]
pub struct ObjectType {
    pub obj: VlcObject,
    pub value: i32,
}

impl ObjectType {
    /// Returns whether `ObjectType`'s destructor has been called on this thread.
    pub fn destructor_called() -> bool {
        OBJECT_TYPE_DESTRUCTOR_CALLED.with(|flag| flag.get())
    }

    /// Sets the `destructor_called` flag on this thread.
    pub fn set_destructor_called(called: bool) {
        OBJECT_TYPE_DESTRUCTOR_CALLED.with(|flag| flag.set(called));
    }
}

impl Default for ObjectType {
    fn default() -> Self {
        Self {
            obj: VlcObject::new(),
            value: 5,
        }
    }
}

impl VlcZeroInit for ObjectType {
    fn zeroed() -> Self {
        Self {
            obj: VlcObject::new(),
            value: 0,
        }
    }
}

impl VlcObjectSub for ObjectType {
    fn vlc_object(&self) -> &VlcObject {
        &self.obj
    }

    fn vlc_object_mut(&mut self) -> &mut VlcObject {
        &mut self.obj
    }
}

impl Drop for ObjectType {
    fn drop(&mut self) {
        Self::set_destructor_called(true);
    }
}

/// Executes the full test sequence from `objects_cxx_test.cpp::main`.
pub fn run_objects_cxx_test() -> VlcResult<()> {
    ObjectType::set_destructor_called(false);

    let mut root = Box::new(VlcObject::new());
    vlc_object_init(&mut root, None, "root")?;

    let child = vlc_object_create::<ObjectType>(&root)?;

    // Ensure default constructor has been called.
    if child.value != 5 {
        return Err(VlcError::Generic(format!(
            "expected child.value == 5, got {}",
            child.value
        )));
    }
    if ObjectType::destructor_called() {
        return Err(VlcError::Generic(
            "expected destructor_called == false before delete".into(),
        ));
    }

    // Ensure no zero-initialization wiped the embedded vlc_object_t internals.
    if !child.obj.has_priv() {
        return Err(VlcError::Generic(
            "expected child.obj.internals to be initialized".into(),
        ));
    }

    // Ensure destructor is called on typed delete.
    vlc_object_delete(child);
    if !ObjectType::destructor_called() {
        return Err(VlcError::Generic(
            "expected destructor_called == true after typed delete".into(),
        ));
    }
    ObjectType::set_destructor_called(false);

    // Ensure destructor is NOT called for untyped C objects.
    let child_c = vlc_object_create_untyped::<ObjectType>(&root)?;
    if child_c.value != 0 {
        return Err(VlcError::Generic(format!(
            "expected child_c.value == 0, got {}",
            child_c.value
        )));
    }
    if !vlc_object(&*child_c).has_priv() {
        return Err(VlcError::Generic(
            "expected child_c.obj.internals to be initialized".into(),
        ));
    }

    vlc_object_delete_base(child_c);
    if ObjectType::destructor_called() {
        return Err(VlcError::Generic(
            "expected destructor_called == false after base delete".into(),
        ));
    }

    vlc_object_deinit(&mut root);
    drop(root);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_objects_cxx_full_lifecycle() {
        assert_eq!(run_objects_cxx_test(), Ok(()));
    }

    #[test]
    fn test_typed_object_preserves_default_and_runs_destructor() {
        ObjectType::set_destructor_called(false);

        let mut root = VlcObject::new();
        assert_eq!(vlc_object_init(&mut root, None, "root"), Ok(()));

        let child = vlc_object_create::<ObjectType>(&root).expect("create typed child");
        assert_eq!(child.value, 5);
        assert!(child.obj.has_priv());
        assert_eq!(
            child.obj.internals.as_ref().and_then(|i| i.parent_id),
            root.internals.as_ref().map(|i| i.id)
        );
        assert!(!ObjectType::destructor_called());

        vlc_object_delete(child);
        assert!(ObjectType::destructor_called());

        vlc_object_deinit(&mut root);
        assert!(!root.has_priv());
    }

    #[test]
    fn test_untyped_object_zero_init_and_skips_cxx_destructor() {
        ObjectType::set_destructor_called(false);

        let mut root = VlcObject::new();
        vlc_object_init(&mut root, None, "root").expect("init root");

        let mut child_c =
            vlc_object_create_untyped::<ObjectType>(&root).expect("create untyped child");
        assert_eq!(child_c.value, 0);
        assert!(vlc_object(&*child_c).has_priv());
        assert!(vlc_object_mut(&mut *child_c).has_priv());

        vlc_object_delete_base(child_c);
        assert!(!ObjectType::destructor_called());

        vlc_object_deinit(&mut root);
    }

    #[test]
    fn test_uninitialized_parent_is_rejected() {
        let uninit_root = VlcObject::new();
        assert_eq!(
            vlc_object_create::<ObjectType>(&uninit_root).unwrap_err(),
            VlcError::NoObj
        );
        assert_eq!(
            vlc_object_create_untyped::<ObjectType>(&uninit_root).unwrap_err(),
            VlcError::NoObj
        );
    }
}
