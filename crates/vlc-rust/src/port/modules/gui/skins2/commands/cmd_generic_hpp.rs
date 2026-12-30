//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_generic.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/commands/cmd_generic.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! Defines the skins2 generic command abstraction (`CmdGeneric`), reference-counted
//! command handle (`CmdGenericPtr` / `CountedPtr`), interface-bound base metadata
//! (`SkinObject`), and command/callback helpers corresponding to `DEFINE_COMMAND`
//! and `DEFINE_CALLBACK`.

use std::fmt;
use std::ops::Deref;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Opaque identifier representing a skins2 `intf_thread_t *` interface context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct SkinIntfId(pub usize);

impl SkinIntfId {
    /// Creates a new interface handle identifier from a raw numeric token.
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric token.
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

/// Base state for skins2 objects (`SkinObject` from `skin_common.hpp`),
/// storing the optional interface context associated with a command.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinObject {
    intf: Option<SkinIntfId>,
}

impl SkinObject {
    /// Constructs a `SkinObject` bound to an optional interface context.
    pub const fn new(intf: Option<SkinIntfId>) -> Self {
        Self { intf }
    }

    /// Returns the associated interface context (`getIntf()`).
    pub const fn get_intf(&self) -> Option<SkinIntfId> {
        self.intf
    }
}

/// Reference-counted smart pointer mirroring `CountedPtr<T>` from
/// `modules/gui/skins2/utils/pointer.hpp`.
#[derive(Debug)]
pub struct CountedPtr<T: ?Sized> {
    inner: Arc<T>,
}

impl<T> CountedPtr<T> {
    /// Wraps a newly allocated value in a reference-counted pointer.
    pub fn new(value: T) -> Self {
        Self {
            inner: Arc::new(value),
        }
    }
}

impl<T: ?Sized> CountedPtr<T> {
    /// Wraps an existing `Arc<T>` in a `CountedPtr<T>`.
    pub fn from_arc(inner: Arc<T>) -> Self {
        Self { inner }
    }

    /// Returns a reference to the underlying `Arc<T>`.
    pub fn as_arc(&self) -> &Arc<T> {
        &self.inner
    }

    /// Returns `true` if this is the only strong reference to the target (`unique()`).
    pub fn unique(&self) -> bool {
        Arc::strong_count(&self.inner) == 1
    }

    /// Returns the current strong reference count.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns `true` if both `CountedPtr` instances point to the same allocation.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<T: ?Sized> Clone for CountedPtr<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T: ?Sized> Deref for CountedPtr<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// Base trait for all skins2 commands (`CmdGeneric`).
pub trait CmdGeneric: Send {
    /// Performs the real job of the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the type name of the command (`virtual std::string getType() const`).
    /// Defaults to an empty string, matching upstream `CmdGeneric::getType()`.
    fn get_type(&self) -> String {
        String::new()
    }

    /// During queue reductions, checks whether this command should be removed
    /// when compared against `other` (`virtual bool checkRemove(CmdGeneric *) const`).
    /// Defaults to `true`, matching upstream `CmdGeneric::checkRemove()`.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }

    /// Returns the associated interface context (`SkinObject::getIntf()`), if any.
    fn get_intf(&self) -> Option<SkinIntfId> {
        None
    }
}

/// Reference-counted polymorphic handle to a [`CmdGeneric`] (`typedef CountedPtr<CmdGeneric> CmdGenericPtr`).
#[derive(Clone)]
pub struct CmdGenericPtr {
    inner: CountedPtr<Mutex<Box<dyn CmdGeneric>>>,
}

impl CmdGenericPtr {
    /// Wraps any concrete [`CmdGeneric`] implementation in a [`CmdGenericPtr`].
    pub fn new<C: CmdGeneric + 'static>(cmd: C) -> Self {
        Self::from_boxed(Box::new(cmd))
    }

    /// Wraps an already boxed [`CmdGeneric`] trait object in a [`CmdGenericPtr`].
    pub fn from_boxed(cmd: Box<dyn CmdGeneric>) -> Self {
        Self {
            inner: CountedPtr::new(Mutex::new(cmd)),
        }
    }

    /// Returns `true` if this handle is the sole owner of the command.
    pub fn unique(&self) -> bool {
        self.inner.unique()
    }

    /// Returns the current reference count of this command handle.
    pub fn strong_count(&self) -> usize {
        self.inner.strong_count()
    }

    /// Returns `true` if both handles point to the same underlying command instance.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.inner.ptr_eq(&other.inner)
    }

    /// Executes the underlying command, returning an error if the mutex is poisoned.
    pub fn try_execute(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
        guard.execute();
        Ok(())
    }

    /// Executes the underlying command.
    pub fn execute(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.execute();
        }
    }

    /// Returns the command's type string (`getType()`).
    pub fn get_type(&self) -> VlcResult<String> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
        Ok(guard.get_type())
    }

    /// Returns the command's associated interface context (`getIntf()`).
    pub fn get_intf(&self) -> VlcResult<Option<SkinIntfId>> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
        Ok(guard.get_intf())
    }

    /// Checks whether this command should be removed when reduced against `other`.
    /// Acquires locks in canonical address order to prevent ABBA deadlocks and handles
    /// self-comparison (`self.ptr_eq(other)`) without re-locking.
    pub fn check_remove(&self, other: &Self) -> VlcResult<bool> {
        if self.ptr_eq(other) {
            let guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
            return Ok(guard.check_remove(&**guard));
        }

        let self_addr = Arc::as_ptr(self.inner.as_arc()) as usize;
        let other_addr = Arc::as_ptr(other.inner.as_arc()) as usize;

        if self_addr < other_addr {
            let self_guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
            let other_guard = other
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
            Ok(self_guard.check_remove(&**other_guard))
        } else {
            let other_guard = other
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
            let self_guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("CmdGeneric mutex poisoned".to_string()))?;
            Ok(self_guard.check_remove(&**other_guard))
        }
    }
}

impl fmt::Debug for CmdGenericPtr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cmd_type = self.get_type().unwrap_or_else(|_| "<poisoned>".to_string());
        f.debug_struct("CmdGenericPtr")
            .field("type", &cmd_type)
            .field("strong_count", &self.strong_count())
            .finish()
    }
}

/// Formats the canonical callback command type name produced by `DEFINE_CALLBACK`:
/// `"Cmd<Parent><Action>"`.
pub fn callback_type_name(parent: &str, action: &str) -> String {
    format!("Cmd{parent}{action}")
}

/// Concrete command implementation mirroring classes generated by `DEFINE_COMMAND(name, type)`.
pub struct SimpleCommand<F>
where
    F: FnMut(Option<SkinIntfId>) + Send,
{
    base: SkinObject,
    cmd_type: String,
    action: F,
}

impl<F> SimpleCommand<F>
where
    F: FnMut(Option<SkinIntfId>) + Send,
{
    /// Creates a new simple command with an interface context, type identifier, and action.
    pub fn new(intf: Option<SkinIntfId>, cmd_type: impl Into<String>, action: F) -> Self {
        Self {
            base: SkinObject::new(intf),
            cmd_type: cmd_type.into(),
            action,
        }
    }
}

impl<F> CmdGeneric for SimpleCommand<F>
where
    F: FnMut(Option<SkinIntfId>) + Send,
{
    fn execute(&mut self) {
        (self.action)(self.base.get_intf());
    }

    fn get_type(&self) -> String {
        self.cmd_type.clone()
    }

    fn get_intf(&self) -> Option<SkinIntfId> {
        self.base.get_intf()
    }
}

/// Concrete callback command implementation mirroring classes generated by
/// `DEFINE_CALLBACK(parent, action)`, holding a non-owning `Weak<Mutex<P>>` back-reference
/// to the parent object so embedded callbacks do not form reference cycles.
pub struct CallbackCommand<P, F>
where
    P: Send + 'static,
    F: FnMut(&mut P, Option<SkinIntfId>) + Send,
{
    base: SkinObject,
    parent: Weak<Mutex<P>>,
    cmd_type: String,
    action: F,
}

impl<P, F> CallbackCommand<P, F>
where
    P: Send + 'static,
    F: FnMut(&mut P, Option<SkinIntfId>) + Send,
{
    /// Creates a callback command from a weak parent reference.
    pub fn from_weak(
        intf: Option<SkinIntfId>,
        parent: Weak<Mutex<P>>,
        parent_name: &str,
        action_name: &str,
        action: F,
    ) -> Self {
        Self {
            base: SkinObject::new(intf),
            parent,
            cmd_type: callback_type_name(parent_name, action_name),
            action,
        }
    }

    /// Creates a callback command from a strong parent reference, downgrading it to `Weak`.
    pub fn from_arc(
        intf: Option<SkinIntfId>,
        parent: &Arc<Mutex<P>>,
        parent_name: &str,
        action_name: &str,
        action: F,
    ) -> Self {
        Self::from_weak(
            intf,
            Arc::downgrade(parent),
            parent_name,
            action_name,
            action,
        )
    }

    /// Returns `true` if the parent object is still alive.
    pub fn is_parent_alive(&self) -> bool {
        self.parent.strong_count() > 0
    }
}

impl<P, F> CmdGeneric for CallbackCommand<P, F>
where
    P: Send + 'static,
    F: FnMut(&mut P, Option<SkinIntfId>) + Send,
{
    fn execute(&mut self) {
        if let Some(parent_arc) = self.parent.upgrade() {
            if let Ok(mut parent_guard) = parent_arc.lock() {
                (self.action)(&mut parent_guard, self.base.get_intf());
            }
        }
    }

    fn get_type(&self) -> String {
        self.cmd_type.clone()
    }

    fn get_intf(&self) -> Option<SkinIntfId> {
        self.base.get_intf()
    }
}

/// Macro equivalent to `DEFINE_COMMAND(name, type)` in `cmd_generic.hpp`.
/// Defines a named command struct implementing [`CmdGeneric`].
#[allow(unused_macros)]
macro_rules! define_command {
    ($vis:vis $cmd_ident:ident, $type_str:expr, |$intf_arg:ident| $body:block) => {
        $vis struct $cmd_ident {
            base: SkinObject,
        }

        impl $cmd_ident {
            $vis const fn new(intf: Option<SkinIntfId>) -> Self {
                Self {
                    base: SkinObject::new(intf),
                }
            }
        }

        impl CmdGeneric for $cmd_ident {
            fn execute(&mut self) {
                let $intf_arg = self.base.get_intf();
                $body
            }

            fn get_type(&self) -> String {
                String::from($type_str)
            }

            fn get_intf(&self) -> Option<SkinIntfId> {
                self.base.get_intf()
            }
        }
    };
}

/// Macro equivalent to `DEFINE_CALLBACK(parent, action)` in `cmd_generic.hpp`.
/// Defines a named callback command struct bound to `parent` with type name
/// `"Cmd<parent><action>"`.
#[allow(unused_macros)]
macro_rules! define_callback {
    ($vis:vis $cmd_ident:ident, $parent_ty:ident, $action_name:ident, |$parent_arg:ident, $intf_arg:ident| $body:block) => {
        $vis struct $cmd_ident {
            base: SkinObject,
            parent: Weak<Mutex<$parent_ty>>,
        }

        impl $cmd_ident {
            $vis fn new(intf: Option<SkinIntfId>, parent: &Arc<Mutex<$parent_ty>>) -> Self {
                Self {
                    base: SkinObject::new(intf),
                    parent: Arc::downgrade(parent),
                }
            }
        }

        impl CmdGeneric for $cmd_ident {
            fn execute(&mut self) {
                if let Some(parent_arc) = self.parent.upgrade() {
                    if let Ok(mut $parent_arg) = parent_arc.lock() {
                        let $intf_arg = self.base.get_intf();
                        $body
                    }
                }
            }

            fn get_type(&self) -> String {
                concat!("Cmd", stringify!($parent_ty), stringify!($action_name)).to_string()
            }

            fn get_intf(&self) -> Option<SkinIntfId> {
                self.base.get_intf()
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct DefaultCmd;
    impl CmdGeneric for DefaultCmd {
        fn execute(&mut self) {}
    }

    struct DedupeCmd {
        tag: &'static str,
        removable: bool,
    }
    impl CmdGeneric for DedupeCmd {
        fn execute(&mut self) {}
        fn get_type(&self) -> String {
            self.tag.to_string()
        }
        fn check_remove(&self, other: &dyn CmdGeneric) -> bool {
            self.removable && other.get_type() == self.tag
        }
    }

    #[test]
    fn default_trait_methods_and_refcount() {
        let ptr = CmdGenericPtr::new(DefaultCmd);
        assert!(ptr.unique());
        assert_eq!(ptr.strong_count(), 1);
        assert_eq!(ptr.get_type().unwrap(), "");
        assert_eq!(ptr.get_intf().unwrap(), None);
        assert!(ptr.check_remove(&ptr).unwrap());

        let ptr2 = ptr.clone();
        assert!(!ptr.unique());
        assert_eq!(ptr2.strong_count(), 2);
        assert!(ptr.ptr_eq(&ptr2));
        drop(ptr2);
        assert!(ptr.unique());
    }

    #[test]
    fn simple_command_and_define_command_macro() {
        static CALLS: AtomicUsize = AtomicUsize::new(0);

        define_command!(CmdTestPing, "ping", |intf| {
            assert_eq!(intf, Some(SkinIntfId::new(42)));
            CALLS.fetch_add(1, Ordering::SeqCst);
        });

        let macro_cmd = CmdGenericPtr::new(CmdTestPing::new(Some(SkinIntfId::new(42))));
        assert_eq!(macro_cmd.get_type().unwrap(), "ping");
        assert_eq!(macro_cmd.get_intf().unwrap(), Some(SkinIntfId::new(42)));
        macro_cmd.try_execute().unwrap();
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);

        let counter = Arc::new(AtomicUsize::new(0));
        let counter_clone = Arc::clone(&counter);
        let simple = CmdGenericPtr::new(SimpleCommand::new(
            Some(SkinIntfId::new(7)),
            "simple_inc",
            move |intf| {
                assert_eq!(intf, Some(SkinIntfId::new(7)));
                counter_clone.fetch_add(1, Ordering::SeqCst);
            },
        ));
        assert_eq!(simple.get_type().unwrap(), "simple_inc");
        simple.execute();
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn callback_command_and_weak_parent_lifetime() {
        struct MockParent {
            hits: usize,
        }

        let parent = Arc::new(Mutex::new(MockParent { hits: 0 }));
        let mut cb = CallbackCommand::from_arc(
            Some(SkinIntfId::new(9)),
            &parent,
            "VlcProc",
            "OnPlay",
            |p, intf| {
                assert_eq!(intf, Some(SkinIntfId::new(9)));
                p.hits += 1;
            },
        );
        assert_eq!(cb.get_type(), "CmdVlcProcOnPlay");
        assert!(cb.is_parent_alive());
        cb.execute();
        assert_eq!(parent.lock().unwrap().hits, 1);

        define_callback!(CmdMockParentReset, MockParent, Reset, |p, _intf| {
            p.hits = 0;
        });
        let mut macro_cb = CmdMockParentReset::new(None, &parent);
        assert_eq!(macro_cb.get_type(), "CmdMockParentReset");
        macro_cb.execute();
        assert_eq!(parent.lock().unwrap().hits, 0);

        drop(parent);
        assert!(!cb.is_parent_alive());
        cb.execute();
    }

    #[test]
    fn check_remove_respects_command_type_and_ordering() {
        let a1 = CmdGenericPtr::new(DedupeCmd {
            tag: "resize",
            removable: true,
        });
        let a2 = CmdGenericPtr::new(DedupeCmd {
            tag: "resize",
            removable: true,
        });
        let b = CmdGenericPtr::new(DedupeCmd {
            tag: "play",
            removable: true,
        });
        let c = CmdGenericPtr::new(DedupeCmd {
            tag: "resize",
            removable: false,
        });

        assert!(a1.check_remove(&a2).unwrap());
        assert!(a2.check_remove(&a1).unwrap());
        assert!(!a1.check_remove(&b).unwrap());
        assert!(!c.check_remove(&a1).unwrap());
    }
}
