//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_generic.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_generic.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later
//!
//! Defines the base interface (`EvtGeneric`) for skins2 OS events, inheriting
//! the skin interface association from `SkinObject` and requiring subclasses
//! to expose a string representation of their event type via `get_as_string`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Safe opaque handle mirroring `intf_thread_t *` in `SkinObject` / `EvtGeneric`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct IntfHandle(pub usize);

impl IntfHandle {
    /// Creates a null interface handle.
    pub const fn null() -> Self {
        Self(0)
    }

    /// Creates a handle from a non-zero interface identifier.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns `true` if this handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the underlying numeric identifier.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Base state corresponding to `SkinObject` (`m_pIntf`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinObjectBase {
    intf: IntfHandle,
}

impl SkinObjectBase {
    /// Constructs a `SkinObjectBase` bound to `intf` (`SkinObject(intf_thread_t *pIntf)`).
    pub const fn new(intf: IntfHandle) -> Self {
        Self { intf }
    }

    /// Returns the associated interface handle (`SkinObject::getIntf()`).
    pub const fn get_intf(&self) -> IntfHandle {
        self.intf
    }

    /// Returns the interface handle or `VlcError::NoObj` when null.
    pub fn require_intf(&self) -> VlcResult<IntfHandle> {
        if self.intf.is_null() {
            Err(VlcError::NoObj)
        } else {
            Ok(self.intf)
        }
    }
}

/// Trait representation of C++ `SkinObject` base class.
pub trait SkinObject {
    /// Returns the associated skin interface handle (`getIntf()`).
    fn get_intf(&self) -> IntfHandle;
}

impl SkinObject for SkinObjectBase {
    fn get_intf(&self) -> IntfHandle {
        self.intf
    }
}

/// Protected base subobject for `EvtGeneric` subclasses (`EvtGeneric(intf_thread_t *pIntf)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EvtGenericBase {
    skin: SkinObjectBase,
}

impl EvtGenericBase {
    /// Constructs the base state for a skins2 OS event (`EvtGeneric::EvtGeneric`).
    pub const fn new(intf: IntfHandle) -> Self {
        Self {
            skin: SkinObjectBase::new(intf),
        }
    }

    /// Returns the underlying `SkinObjectBase`.
    pub const fn as_skin_object(&self) -> &SkinObjectBase {
        &self.skin
    }
}

impl SkinObject for EvtGenericBase {
    fn get_intf(&self) -> IntfHandle {
        self.skin.get_intf()
    }
}

/// Base trait for skins2 OS events (`class EvtGeneric : public SkinObject`).
pub trait EvtGeneric: SkinObject + fmt::Debug {
    /// Returns the type/description of the event (`EvtGeneric::getAsString()`).
    fn get_as_string(&self) -> String;
}

impl<T: EvtGeneric + ?Sized> EvtGeneric for Box<T> {
    fn get_as_string(&self) -> String {
        (**self).get_as_string()
    }
}

impl<T: SkinObject + ?Sized> SkinObject for Box<T> {
    fn get_intf(&self) -> IntfHandle {
        (**self).get_intf()
    }
}

/// Formats any `EvtGeneric` event using its `get_as_string()` representation.
pub fn format_evt_generic(evt: &dyn EvtGeneric) -> String {
    evt.get_as_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct DummyEvent {
        base: EvtGenericBase,
        label: &'static str,
    }

    impl DummyEvent {
        fn new(intf: IntfHandle, label: &'static str) -> Self {
            Self {
                base: EvtGenericBase::new(intf),
                label,
            }
        }
    }

    impl SkinObject for DummyEvent {
        fn get_intf(&self) -> IntfHandle {
            self.base.get_intf()
        }
    }

    impl EvtGeneric for DummyEvent {
        fn get_as_string(&self) -> String {
            self.label.to_string()
        }
    }

    #[test]
    fn intf_handle_null_and_non_null() {
        let null_h = IntfHandle::null();
        assert!(null_h.is_null());
        assert_eq!(null_h.as_usize(), 0);
        assert_eq!(SkinObjectBase::new(null_h).require_intf(), Err(VlcError::NoObj));

        let valid_h = IntfHandle::new(42);
        assert!(!valid_h.is_null());
        assert_eq!(valid_h.as_usize(), 42);
        assert_eq!(SkinObjectBase::new(valid_h).require_intf(), Ok(valid_h));
    }

    #[test]
    fn evt_generic_base_preserves_intf() {
        let intf = IntfHandle::new(0x1234);
        let base = EvtGenericBase::new(intf);
        assert_eq!(base.get_intf(), intf);
        assert_eq!(base.as_skin_object().get_intf(), intf);
    }

    #[test]
    fn evt_generic_trait_object_and_boxed_dispatch() {
        let intf = IntfHandle::new(7);
        let evt = DummyEvent::new(intf, "mouse:left:down");
        let dyn_ref: &dyn EvtGeneric = &evt;
        assert_eq!(dyn_ref.get_intf(), intf);
        assert_eq!(dyn_ref.get_as_string(), "mouse:left:down");
        assert_eq!(format_evt_generic(dyn_ref), "mouse:left:down");

        let boxed: Box<dyn EvtGeneric> = Box::new(evt);
        assert_eq!(boxed.get_intf(), intf);
        assert_eq!(boxed.get_as_string(), "mouse:left:down");
    }
}
