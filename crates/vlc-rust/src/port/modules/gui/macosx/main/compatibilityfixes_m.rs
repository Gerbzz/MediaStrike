//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/CompatibilityFixes.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/main/CompatibilityFixes.m`
//! - Copyright (C) 2011-2017 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later /
//!   GPL-2.0-or-later VLC port tree)
//!
//! Provides safe pure-Rust equivalents of the macOS AppKit compatibility
//! constants (`NSAppearanceNameDarkAqua`,
//! `NSCollectionViewSupplementaryElementKind`) and the Objective-C runtime
//! method-override swap helper (`swapoutOverride`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Fallback constant for `NSAppearanceNameDarkAqua` introduced in macOS 10.14
/// (`#ifndef MAC_OS_X_VERSION_10_14`).
#[doc(alias = "NSAppearanceNameDarkAqua")]
pub const NS_APPEARANCE_NAME_DARK_AQUA: &str = "NSAppearanceNameDarkAqua";

/// Fallback constant for `NSCollectionViewSupplementaryElementKind` introduced
/// in macOS 10.13 (`#ifndef MAC_OS_X_VERSION_10_13`).
#[doc(alias = "NSCollectionViewSupplementaryElementKind")]
pub const NS_COLLECTION_VIEW_SUPPLEMENTARY_ELEMENT_KIND: &str =
    "NSCollectionViewSupplementaryElementKind";

/// Function signature modeling an Objective-C method implementation (`IMP`).
pub type ImpFn = fn(&[VlcValue]) -> VlcResult<VlcValue>;

/// Pure-Rust representation of an Objective-C `IMP` (method implementation).
#[derive(Clone, Copy)]
pub struct Imp {
    /// Human-readable symbol name identifying the implementation.
    pub symbol: &'static str,
    /// Safe function pointer backing this method implementation.
    pub func: ImpFn,
}

impl Imp {
    /// Creates a new method implementation descriptor.
    pub const fn new(symbol: &'static str, func: ImpFn) -> Self {
        Self { symbol, func }
    }

    /// Invokes the underlying method implementation with the supplied arguments.
    pub fn call(&self, args: &[VlcValue]) -> VlcResult<VlcValue> {
        (self.func)(args)
    }
}

impl PartialEq for Imp {
    fn eq(&self, other: &Self) -> bool {
        self.symbol == other.symbol
    }
}

impl Eq for Imp {}

impl fmt::Debug for Imp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Imp").field("symbol", &self.symbol).finish()
    }
}

/// Pure-Rust model of an Objective-C `Class` entry holding a superclass link
/// and an instance method table mapping selectors to [`Imp`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjcClass {
    /// Class name.
    pub name: String,
    /// Optional superclass name (`nil` for root classes such as `NSObject`).
    pub superclass: Option<String>,
    /// Instance methods declared directly on this class, keyed by selector.
    pub instance_methods: HashMap<String, Imp>,
}

impl ObjcClass {
    /// Creates a new class descriptor with an optional superclass.
    pub fn new(name: impl Into<String>, superclass: Option<&str>) -> Self {
        Self {
            name: name.into(),
            superclass: superclass.map(str::to_owned),
            instance_methods: HashMap::new(),
        }
    }

    /// Registers or replaces an instance method on this class for `selector`.
    pub fn add_instance_method(&mut self, selector: impl Into<String>, imp: Imp) {
        self.instance_methods.insert(selector.into(), imp);
    }
}

/// Safe in-memory model of the Objective-C runtime class/method registry used
/// to perform `class_getInstanceMethod`, `class_getMethodImplementation`,
/// `method_setImplementation`, and `swapoutOverride`.
#[derive(Debug, Clone, Default)]
pub struct ObjcRuntime {
    classes: HashMap<String, ObjcClass>,
}

impl ObjcRuntime {
    /// Creates an empty runtime registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a class in the runtime, returning an error if `name` is empty
    /// or equals its own superclass.
    pub fn register_class(&mut self, cls: ObjcClass) -> VlcResult<()> {
        if cls.name.is_empty() {
            return Err(VlcError::InvalidArg("class name must not be empty".into()));
        }
        if cls.superclass.as_deref() == Some(cls.name.as_str()) {
            return Err(VlcError::InvalidArg(format!(
                "class `{}` cannot be its own superclass",
                cls.name
            )));
        }
        self.classes.insert(cls.name.clone(), cls);
        Ok(())
    }

    /// Returns a reference to the named class, if registered.
    pub fn class(&self, name: &str) -> Option<&ObjcClass> {
        self.classes.get(name)
    }

    /// Returns a mutable reference to the named class, if registered.
    pub fn class_mut(&mut self, name: &str) -> Option<&mut ObjcClass> {
        self.classes.get_mut(name)
    }

    /// Returns the superclass name of `cls`, mirroring `[cls superclass]`.
    pub fn superclass_of(&self, cls: &str) -> Option<&str> {
        self.classes
            .get(cls)
            .and_then(|c| c.superclass.as_deref())
    }

    /// Resolves the defining class and current [`Imp`] for an instance method
    /// starting at `cls` and walking up the superclass chain, mirroring
    /// `class_getInstanceMethod(cls, selector)`.
    ///
    /// Guards against cyclic superclass graphs by capping traversal at the
    /// number of registered classes.
    pub fn class_get_instance_method(&self, cls: &str, selector: &str) -> Option<(String, Imp)> {
        let mut current = Some(cls);
        let max_hops = self.classes.len();
        let mut hops = 0usize;

        while let Some(name) = current {
            if hops > max_hops {
                return None;
            }
            let entry = self.classes.get(name)?;
            if let Some(&imp) = entry.instance_methods.get(selector) {
                return Some((entry.name.clone(), imp));
            }
            current = entry.superclass.as_deref();
            hops += 1;
        }

        None
    }

    /// Returns the [`Imp`] that would be invoked for `selector` on `cls`,
    /// mirroring `class_getMethodImplementation(cls, selector)`.
    pub fn class_get_method_implementation(&self, cls: &str, selector: &str) -> Option<Imp> {
        self.class_get_instance_method(cls, selector)
            .map(|(_, imp)| imp)
    }

    /// Updates the [`Imp`] of the method identified by `(defining_cls, selector)`,
    /// mirroring `method_setImplementation`. Returns `true` if the method slot
    /// existed and was updated.
    pub fn method_set_implementation(
        &mut self,
        defining_cls: &str,
        selector: &str,
        new_imp: Imp,
    ) -> bool {
        let Some(entry) = self.classes.get_mut(defining_cls) else {
            return false;
        };
        if let Some(slot) = entry.instance_methods.get_mut(selector) {
            *slot = new_imp;
            true
        } else {
            false
        }
    }

    /// Dispatches `selector` on `cls` with `args`, returning `VlcError::NotFound`
    /// if the class or selector is not registered.
    pub fn send_message(
        &self,
        cls: &str,
        selector: &str,
        args: &[VlcValue],
    ) -> VlcResult<VlcValue> {
        let imp = self
            .class_get_method_implementation(cls, selector)
            .ok_or_else(|| VlcError::NotFound(format!("[{cls} {selector}]")))?;
        imp.call(args)
    }
}

/// Swaps out the implementation of the method at `selector` in class `cls`
/// with the implementation of that method from its superclass.
///
/// Faithfully ports `void swapoutOverride(Class cls, SEL selector)` from
/// `modules/gui/macosx/main/CompatibilityFixes.m`.
///
/// Note: `cls` must be a subclass of another class and both must implement
/// `selector` for the swap to take effect; otherwise this function leaves the
/// runtime unchanged and returns `false`.
#[doc(alias = "swapoutOverride")]
pub fn swapout_override(runtime: &mut ObjcRuntime, cls: &str, selector: &str) -> bool {
    let Some(super_name) = runtime.superclass_of(cls).map(str::to_owned) else {
        return false;
    };
    let Some((defining_cls, _subclass_meth)) = runtime.class_get_instance_method(cls, selector)
    else {
        return false;
    };
    let Some(base_imp) = runtime.class_get_method_implementation(&super_name, selector) else {
        return false;
    };

    runtime.method_set_implementation(&defining_cls, selector, base_imp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_draw(_args: &[VlcValue]) -> VlcResult<VlcValue> {
        Ok(VlcValue::String("base_draw".into()))
    }

    fn override_draw(_args: &[VlcValue]) -> VlcResult<VlcValue> {
        Ok(VlcValue::String("override_draw".into()))
    }

    #[test]
    fn compatibility_string_constants_match_appkit_names() {
        assert_eq!(NS_APPEARANCE_NAME_DARK_AQUA, "NSAppearanceNameDarkAqua");
        assert_eq!(
            NS_COLLECTION_VIEW_SUPPLEMENTARY_ELEMENT_KIND,
            "NSCollectionViewSupplementaryElementKind"
        );
    }

    #[test]
    fn swapout_override_restores_superclass_implementation() {
        let mut rt = ObjcRuntime::new();

        let mut base = ObjcClass::new("NSView", None);
        base.add_instance_method("drawRect:", Imp::new("base_draw", base_draw));

        let mut sub = ObjcClass::new("VLCCompatView", Some("NSView"));
        sub.add_instance_method("drawRect:", Imp::new("override_draw", override_draw));

        rt.register_class(base).expect("register base");
        rt.register_class(sub).expect("register subclass");

        assert_eq!(
            rt.send_message("VLCCompatView", "drawRect:", &[]),
            Ok(VlcValue::String("override_draw".into()))
        );

        assert!(swapout_override(&mut rt, "VLCCompatView", "drawRect:"));

        assert_eq!(
            rt.send_message("VLCCompatView", "drawRect:", &[]),
            Ok(VlcValue::String("base_draw".into()))
        );
    }

    #[test]
    fn swapout_override_walks_superclass_chain() {
        let mut rt = ObjcRuntime::new();

        let mut root = ObjcClass::new("NSResponder", None);
        root.add_instance_method("drawRect:", Imp::new("base_draw", base_draw));

        let middle = ObjcClass::new("NSView", Some("NSResponder"));

        let mut leaf = ObjcClass::new("VLCSubView", Some("NSView"));
        leaf.add_instance_method("drawRect:", Imp::new("override_draw", override_draw));

        rt.register_class(root).expect("register root");
        rt.register_class(middle).expect("register middle");
        rt.register_class(leaf).expect("register leaf");

        assert!(swapout_override(&mut rt, "VLCSubView", "drawRect:"));
        assert_eq!(
            rt.send_message("VLCSubView", "drawRect:", &[]),
            Ok(VlcValue::String("base_draw".into()))
        );
    }

    #[test]
    fn swapout_override_is_noop_when_superclass_or_selector_missing() {
        let mut rt = ObjcRuntime::new();

        let mut root = ObjcClass::new("NSView", None);
        root.add_instance_method("drawRect:", Imp::new("base_draw", base_draw));

        let mut sub = ObjcClass::new("VLCOnlySub", Some("NSView"));
        sub.add_instance_method("customOnly:", Imp::new("override_draw", override_draw));

        rt.register_class(root).expect("register root");
        rt.register_class(sub).expect("register sub");

        // Root class has no superclass.
        assert!(!swapout_override(&mut rt, "NSView", "drawRect:"));
        // Superclass does not implement `customOnly:`.
        assert!(!swapout_override(&mut rt, "VLCOnlySub", "customOnly:"));
        // Unknown class / selector.
        assert!(!swapout_override(&mut rt, "MissingClass", "drawRect:"));
        assert!(!swapout_override(&mut rt, "VLCOnlySub", "missingSelector:"));

        // Existing subclass method remains untouched.
        assert_eq!(
            rt.send_message("VLCOnlySub", "customOnly:", &[]),
            Ok(VlcValue::String("override_draw".into()))
        );
    }
}
