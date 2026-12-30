//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/variable.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/utils/variable.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with MediaStrike VLC Rust port provenance;
//!   see upstream `GPL-2.0-or-later` / `LGPL-2.1-or-later` headers).
//!
//! Defines the base `SkinObject` / `Variable` abstraction and the reference-counted
//! `VariablePtr` (`CountedPtr<Variable>`) handle used across skins2 variables.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Safe opaque identifier representing an upstream `intf_thread_t *` handle.
pub type IntfThreadId = usize;

/// Base interface mirroring `SkinObject` from `modules/gui/skins2/src/skin_common.hpp`.
///
/// Every skins2 object carries an optional reference/identifier to the owning
/// interface thread (`getIntf()`).
pub trait SkinObject {
    /// Returns the owning interface thread identifier (`getIntf()`), if bound.
    fn get_intf(&self) -> Option<IntfThreadId>;
}

/// Reusable base state for types implementing [`SkinObject`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SkinObjectBase {
    intf_id: Option<IntfThreadId>,
}

impl SkinObjectBase {
    /// Creates a new `SkinObjectBase` bound to an optional interface thread ID.
    pub const fn new(intf_id: Option<IntfThreadId>) -> Self {
        Self { intf_id }
    }

    /// Returns the bound interface thread identifier (`getIntf()`).
    pub const fn get_intf(&self) -> Option<IntfThreadId> {
        self.intf_id
    }
}

impl SkinObject for SkinObjectBase {
    fn get_intf(&self) -> Option<IntfThreadId> {
        self.intf_id
    }
}

/// Reusable base state for concrete [`Variable`] implementations, mirroring
/// `Variable( intf_thread_t *pIntf ) : SkinObject( pIntf ) {}`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct VariableBase {
    skin: SkinObjectBase,
}

impl VariableBase {
    /// Constructs a new `VariableBase` bound to `intf_id`.
    pub const fn new(intf_id: Option<IntfThreadId>) -> Self {
        Self {
            skin: SkinObjectBase::new(intf_id),
        }
    }

    /// Returns the owning interface thread identifier (`getIntf()`).
    pub const fn get_intf(&self) -> Option<IntfThreadId> {
        self.skin.get_intf()
    }
}

impl SkinObject for VariableBase {
    fn get_intf(&self) -> Option<IntfThreadId> {
        self.skin.get_intf()
    }
}

/// Object-safe `Any` upcasting helper for [`Variable`] trait objects.
pub trait VariableAny {
    /// Returns a shared [`Any`] reference for runtime downcasting.
    fn as_any(&self) -> &dyn Any;

    /// Returns a mutable [`Any`] reference for runtime downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Any> VariableAny for T {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Base trait for skins2 variable objects (`class Variable : public SkinObject`).
pub trait Variable: SkinObject + VariableAny {
    /// Get the variable type identifier (`virtual const std::string &getType() const = 0`).
    fn get_type(&self) -> &str;

    /// Alias matching the upstream C++ method name `Variable::getType()`.
    fn getType(&self) -> &str {
        self.get_type()
    }
}

/// Reference-counted smart pointer mirroring `CountedPtr<T>` from
/// `modules/gui/skins2/utils/pointer.hpp`.
///
/// Wraps `Option<Arc<T>>` so null handles (`CountedPtr::null()` / `Default`) and
/// `unique()` semantics match the upstream C++ `CountedPtr` implementation.
pub struct CountedPtr<T: ?Sized>(Option<Arc<T>>);

impl<T> CountedPtr<T> {
    /// Wraps a newly allocated value in a reference-counted pointer.
    pub fn new(value: T) -> Self {
        Self(Some(Arc::new(value)))
    }
}

impl<T: ?Sized> CountedPtr<T> {
    /// Creates a null `CountedPtr` (equivalent to `CountedPtr(0)`).
    pub const fn null() -> Self {
        Self(None)
    }

    /// Wraps an existing `Arc<T>` into a `CountedPtr<T>`.
    pub fn from_arc(arc: Arc<T>) -> Self {
        Self(Some(arc))
    }

    /// Returns a borrowed reference to the pointee, or `None` if null.
    pub fn get(&self) -> Option<&T> {
        self.0.as_deref()
    }

    /// Returns the underlying `Arc<T>` if non-null.
    pub fn as_arc(&self) -> Option<&Arc<T>> {
        self.0.as_ref()
    }

    /// Returns `true` if the pointer is null.
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }

    /// Returns `true` when null or when this is the sole strong reference,
    /// matching upstream `CountedPtr::unique()`.
    pub fn unique(&self) -> bool {
        self.0
            .as_ref()
            .map_or(true, |arc| Arc::strong_count(arc) == 1)
    }

    /// Returns the number of strong references (`0` when null).
    pub fn strong_count(&self) -> usize {
        self.0.as_ref().map_or(0, Arc::strong_count)
    }

    /// Returns `true` if both pointers are null or point to the same allocation.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Releases the held reference, resetting the pointer to null.
    pub fn reset(&mut self) {
        self.0 = None;
    }
}

impl<T: Variable + 'static> CountedPtr<T> {
    /// Converts a typed `CountedPtr<T>` into a type-erased [`VariablePtr`].
    pub fn into_variable_ptr(self) -> VariablePtr {
        match self.0 {
            Some(arc) => {
                let var: Arc<dyn Variable> = arc;
                CountedPtr(Some(var))
            }
            None => CountedPtr::null(),
        }
    }

    /// Clones a typed `CountedPtr<T>` into a type-erased [`VariablePtr`].
    pub fn to_variable_ptr(&self) -> VariablePtr {
        self.clone().into_variable_ptr()
    }
}

impl<T: ?Sized> Clone for CountedPtr<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: ?Sized> Default for CountedPtr<T> {
    fn default() -> Self {
        Self::null()
    }
}

impl<T: ?Sized> PartialEq for CountedPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

impl<T: ?Sized> Eq for CountedPtr<T> {}

impl<T: ?Sized> fmt::Debug for CountedPtr<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some(arc) => f
                .debug_struct("CountedPtr")
                .field("strong_count", &Arc::strong_count(arc))
                .finish(),
            None => f.write_str("CountedPtr(null)"),
        }
    }
}

/// Reference-counted pointer to a polymorphic [`Variable`] (`typedef CountedPtr<Variable> VariablePtr`).
pub type VariablePtr = CountedPtr<dyn Variable>;

impl VariablePtr {
    /// Returns the variable type string (`getType()`) when non-null.
    pub fn get_type(&self) -> Option<&str> {
        self.get().map(|v| v.get_type())
    }

    /// Returns a reference to the underlying [`Variable`], or `VlcError::NoVar` if null.
    pub fn try_get(&self) -> VlcResult<&dyn Variable> {
        self.get().ok_or(VlcError::NoVar)
    }

    /// Attempts to downcast the pointee to concrete variable type `T`.
    pub fn downcast_ref<T: Variable + 'static>(&self) -> Option<&T> {
        self.get().and_then(|v| v.as_any().downcast_ref::<T>())
    }

    /// Attempts to downcast the pointee to `T`, returning `NoVar` if null
    /// or `BadVar` if the concrete type differs.
    pub fn try_downcast_ref<T: Variable + 'static>(&self) -> VlcResult<&T> {
        let var = self.try_get()?;
        var.as_any().downcast_ref::<T>().ok_or(VlcError::BadVar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct TestBoolVar {
        base: VariableBase,
        value: bool,
    }

    impl TestBoolVar {
        fn new(intf_id: Option<IntfThreadId>, value: bool) -> Self {
            Self {
                base: VariableBase::new(intf_id),
                value,
            }
        }
    }

    impl SkinObject for TestBoolVar {
        fn get_intf(&self) -> Option<IntfThreadId> {
            self.base.get_intf()
        }
    }

    impl Variable for TestBoolVar {
        fn get_type(&self) -> &str {
            "bool"
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct TestTextVar {
        base: VariableBase,
        text: String,
    }

    impl SkinObject for TestTextVar {
        fn get_intf(&self) -> Option<IntfThreadId> {
            self.base.get_intf()
        }
    }

    impl Variable for TestTextVar {
        fn get_type(&self) -> &str {
            "text"
        }
    }

    #[test]
    fn variable_base_and_type_contract() {
        let var = TestBoolVar::new(Some(0x1234), true);
        assert_eq!(var.get_type(), "bool");
        assert_eq!(var.getType(), "bool");
        assert_eq!(var.get_intf(), Some(0x1234));
        assert!(var.value);

        let unbound = VariableBase::new(None);
        assert_eq!(unbound.get_intf(), None);
    }

    #[test]
    fn counted_ptr_null_clone_and_unique_semantics() {
        let null_ptr: CountedPtr<TestBoolVar> = CountedPtr::null();
        assert!(null_ptr.is_null());
        assert!(null_ptr.unique());
        assert_eq!(null_ptr.strong_count(), 0);
        assert!(null_ptr.get().is_none());
        assert_eq!(null_ptr, CountedPtr::default());

        let mut ptr1 = CountedPtr::new(TestBoolVar::new(Some(7), false));
        assert!(!ptr1.is_null());
        assert!(ptr1.unique());
        assert_eq!(ptr1.strong_count(), 1);

        let ptr2 = ptr1.clone();
        assert!(!ptr1.unique());
        assert!(!ptr2.unique());
        assert_eq!(ptr1.strong_count(), 2);
        assert_eq!(ptr1, ptr2);
        assert_eq!(ptr2.get().map(|v| v.value), Some(false));

        ptr1.reset();
        assert!(ptr1.is_null());
        assert!(ptr2.unique());
        assert_eq!(ptr2.strong_count(), 1);
    }

    #[test]
    fn variable_ptr_erasure_and_downcast() {
        let typed = CountedPtr::new(TestBoolVar::new(Some(99), true));
        let ptr: VariablePtr = typed.to_variable_ptr();
        assert_eq!(ptr.get_type(), Some("bool"));
        assert_eq!(ptr.strong_count(), 2);

        let downcasted = ptr.try_downcast_ref::<TestBoolVar>().unwrap();
        assert!(downcasted.value);
        assert_eq!(downcasted.get_intf(), Some(99));

        assert_eq!(
            ptr.try_downcast_ref::<TestTextVar>(),
            Err(VlcError::BadVar)
        );
        assert!(ptr.downcast_ref::<TestTextVar>().is_none());

        let empty = VariablePtr::null();
        assert_eq!(empty.get_type(), None);
        assert_eq!(empty.try_downcast_ref::<TestBoolVar>(), Err(VlcError::NoVar));
    }
}
