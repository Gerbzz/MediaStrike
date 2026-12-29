//! Pure-Rust port of `modules/demux/adaptive/tools/Macros.hpp` from `videolan/vlc`.
//!
//! Preserves upstream provenance:
//! Copyright (C) 2025 VideoLabs, VideoLAN and VLC Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Upstream C++ defines three class-boilerplate preprocessor macros for the adaptive demuxer:
//! - `PREREQ_COPYMOVEASSIGN(classname, op)` (`default` or `delete` for copy/move/assign)
//! - `PREREQ_VIRTUAL(classname)` (`PREREQ_COPYMOVEASSIGN(classname, delete)` for polymorphic bases)
//! - `PREREQ_INTERFACE(classname)` (default constructor, virtual destructor, defaulted copy/move/assign)
//!
//! In safe Rust, these semantics map to explicit copy/move policy metadata (`CopyMoveOp`,
//! `PrereqPolicy`), zero-sized structural markers (`PrereqVirtualMarker` with `PhantomPinned`
//! and no `Copy`/`Clone`, and `PrereqInterfaceMarker` with `Default`/`Copy`/`Clone`),
//! `dyn`-compatible traits (`PrereqVirtual`, `PrereqInterface`, `PrereqInterfaceConstructible`),
//! and declarative macros (`prereq_copymoveassign!`, `prereq_virtual!`, `prereq_interface!`,
//! plus upstream-named aliases `PREREQ_COPYMOVEASSIGN!`, `PREREQ_VIRTUAL!`, `PREREQ_INTERFACE!`).

use std::fmt;
use std::marker::PhantomPinned;
use std::pin::Pin;

use crate::prelude::*;

/// Copy, move, and assignment policy corresponding to the `op` argument of
/// `PREREQ_COPYMOVEASSIGN(classname, op)` in `Macros.hpp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CopyMoveOp {
    /// C++ `= default`: copyable/cloneable and movable.
    Default,
    /// C++ `= delete`: non-copyable and non-movable once pinned.
    Delete,
}

impl CopyMoveOp {
    /// Returns the C++ keyword token used in `PREREQ_COPYMOVEASSIGN(classname, op)`.
    pub const fn as_cpp_keyword(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Delete => "delete",
        }
    }

    /// Returns `true` when copy construction and copy assignment are permitted.
    pub const fn allows_copy(self) -> bool {
        matches!(self, Self::Default)
    }

    /// Returns `true` when move construction and move assignment are permitted.
    pub const fn allows_move(self) -> bool {
        matches!(self, Self::Default)
    }

    /// Parses a C++ `PREREQ_COPYMOVEASSIGN` operator token (`"default"` or `"delete"`).
    pub fn parse(token: &str) -> VlcResult<Self> {
        match token.trim() {
            "default" => Ok(Self::Default),
            "delete" => Ok(Self::Delete),
            other => Err(VlcError::InvalidArg(format!(
                "invalid PREREQ_COPYMOVEASSIGN op: {other:?}"
            ))),
        }
    }
}

impl fmt::Display for CopyMoveOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_cpp_keyword())
    }
}

/// Trait recording the `PREREQ_COPYMOVEASSIGN` policy associated with a type.
pub trait PrereqPolicy {
    /// Whether copy/move/assignment are defaulted or deleted.
    const COPY_MOVE_OP: CopyMoveOp;
}

/// Object-safe base trait for polymorphic classes annotated with `PREREQ_VIRTUAL(classname)`.
///
/// Types implementing this trait represent non-copyable virtual base classes whose destructor
/// runs dynamically when dropped through `Box<dyn PrereqVirtual>` or `Pin<Box<dyn PrereqVirtual>>`.
pub trait PrereqVirtual {
    /// Identifies the concrete virtual type name (Rust equivalent of virtual RTTI).
    fn virtual_type_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

/// Object-safe trait for abstract interfaces annotated with `PREREQ_INTERFACE(classname)`.
///
/// `Drop` serves as the virtual destructor (`virtual ~classname() = default;`).
pub trait PrereqInterface {
    /// Identifies the concrete interface implementation name.
    fn interface_type_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

/// Extension supertrait for concrete `PREREQ_INTERFACE` types that support default construction
/// (`classname() = default;`) while keeping `PrereqInterface` itself `dyn`-compatible.
pub trait PrereqInterfaceConstructible: PrereqInterface + Default {}

impl<T: PrereqInterface + Default> PrereqInterfaceConstructible for T {}

/// Zero-sized marker field modeling `PREREQ_VIRTUAL(classname)` (`= delete` copy/move/assign).
///
/// Embedding `_prereq: PrereqVirtualMarker` in a struct:
/// - prevents deriving `Copy` or `Clone` (modeling deleted copy constructor/assignment),
/// - marks the struct `!Unpin` via [`PhantomPinned`] so pinned instances cannot be moved in safe Rust.
#[derive(Debug, Default)]
pub struct PrereqVirtualMarker {
    _pinned: PhantomPinned,
}

impl PrereqVirtualMarker {
    /// Creates a new `PrereqVirtualMarker`.
    pub const fn new() -> Self {
        Self {
            _pinned: PhantomPinned,
        }
    }

    /// Allocates and pins a `PrereqVirtual` value on the heap, preventing subsequent moves.
    pub fn pin_box<T: PrereqVirtual>(value: T) -> Pin<Box<T>> {
        Box::pin(value)
    }
}

/// Zero-sized marker field modeling `PREREQ_INTERFACE(classname)`
/// (`classname() = default; virtual ~classname() = default;`, defaulted copy/move/assign).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PrereqInterfaceMarker;

impl PrereqInterfaceMarker {
    /// Creates a new `PrereqInterfaceMarker`.
    pub const fn new() -> Self {
        Self
    }
}

/// Implements [`PrereqPolicy`] for `$ty` with either `default` or `delete`.
#[macro_export]
macro_rules! prereq_copymoveassign {
    ($ty:ty, default) => {
        impl $crate::port::modules::demux::adaptive::tools::macros_hpp::PrereqPolicy for $ty {
            const COPY_MOVE_OP: $crate::port::modules::demux::adaptive::tools::macros_hpp::CopyMoveOp =
                $crate::port::modules::demux::adaptive::tools::macros_hpp::CopyMoveOp::Default;
        }
    };
    ($ty:ty, delete) => {
        impl $crate::port::modules::demux::adaptive::tools::macros_hpp::PrereqPolicy for $ty {
            const COPY_MOVE_OP: $crate::port::modules::demux::adaptive::tools::macros_hpp::CopyMoveOp =
                $crate::port::modules::demux::adaptive::tools::macros_hpp::CopyMoveOp::Delete;
        }
    };
}

/// Marks `$ty` as a polymorphic non-copyable virtual type (`PREREQ_VIRTUAL(classname)`).
#[macro_export]
macro_rules! prereq_virtual {
    ($ty:ty) => {
        $crate::prereq_copymoveassign!($ty, delete);
        impl $crate::port::modules::demux::adaptive::tools::macros_hpp::PrereqVirtual for $ty {}
    };
}

/// Marks `$ty` as an interface type with defaulted copy/move/assign (`PREREQ_INTERFACE(classname)`).
#[macro_export]
macro_rules! prereq_interface {
    ($ty:ty) => {
        $crate::prereq_copymoveassign!($ty, default);
        impl $crate::port::modules::demux::adaptive::tools::macros_hpp::PrereqInterface for $ty {}
    };
}

/// Upstream-named alias for [`prereq_copymoveassign!`].
#[macro_export]
macro_rules! PREREQ_COPYMOVEASSIGN {
    ($ty:ty, default) => {
        $crate::prereq_copymoveassign!($ty, default);
    };
    ($ty:ty, delete) => {
        $crate::prereq_copymoveassign!($ty, delete);
    };
}

/// Upstream-named alias for [`prereq_virtual!`].
#[macro_export]
macro_rules! PREREQ_VIRTUAL {
    ($ty:ty) => {
        $crate::prereq_virtual!($ty);
    };
}

/// Upstream-named alias for [`prereq_interface!`].
#[macro_export]
macro_rules! PREREQ_INTERFACE {
    ($ty:ty) => {
        $crate::prereq_interface!($ty);
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SampleVirtual {
        id: u32,
        _prereq: PrereqVirtualMarker,
    }

    PREREQ_VIRTUAL!(SampleVirtual);

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    struct SampleInterface {
        flags: u32,
        _prereq: PrereqInterfaceMarker,
    }

    PREREQ_INTERFACE!(SampleInterface);

    struct ExplicitPolicy;
    PREREQ_COPYMOVEASSIGN!(ExplicitPolicy, default);

    #[test]
    fn copy_move_op_parse_and_semantics() {
        let def = CopyMoveOp::parse("default").expect("valid default token");
        let del = CopyMoveOp::parse(" delete ").expect("valid delete token");

        assert_eq!(def, CopyMoveOp::Default);
        assert_eq!(del, CopyMoveOp::Delete);
        assert_eq!(def.as_cpp_keyword(), "default");
        assert_eq!(del.as_cpp_keyword(), "delete");
        assert!(def.allows_copy() && def.allows_move());
        assert!(!del.allows_copy() && !del.allows_move());
        assert_eq!(def.to_string(), "default");
        assert_eq!(del.to_string(), "delete");

        let err = CopyMoveOp::parse("invalid").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn virtual_marker_and_macro_policy() {
        assert_eq!(SampleVirtual::COPY_MOVE_OP, CopyMoveOp::Delete);
        assert_eq!(std::mem::size_of::<PrereqVirtualMarker>(), 0);

        let pinned: Pin<Box<SampleVirtual>> = PrereqVirtualMarker::pin_box(SampleVirtual {
            id: 42,
            _prereq: PrereqVirtualMarker::new(),
        });
        assert_eq!(pinned.id, 42);

        let dyn_pinned: Pin<Box<dyn PrereqVirtual>> = pinned;
        assert!(dyn_pinned.virtual_type_name().contains("SampleVirtual"));
    }

    #[test]
    fn interface_marker_and_constructible_trait() {
        assert_eq!(SampleInterface::COPY_MOVE_OP, CopyMoveOp::Default);
        assert_eq!(ExplicitPolicy::COPY_MOVE_OP, CopyMoveOp::Default);
        assert_eq!(std::mem::size_of::<PrereqInterfaceMarker>(), 0);

        fn make_default<T: PrereqInterfaceConstructible>() -> T {
            T::default()
        }

        let mut iface: SampleInterface = make_default();
        iface.flags = 7;
        let copied = iface;
        assert_eq!(copied, iface);

        let dyn_iface: Box<dyn PrereqInterface> = Box::new(copied);
        assert!(dyn_iface.interface_type_name().contains("SampleInterface"));
    }
}
