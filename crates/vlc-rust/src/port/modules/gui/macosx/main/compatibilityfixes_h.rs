//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/main/CompatibilityFixes.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/main/CompatibilityFixes.h`
//! - Copyright (C) 2011-2018 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Marvin Scholz
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)
//!
//! Provides macOS SDK version compatibility constants, window collection behavior
//! flags, the `NSView (VLCCompatibility)` `clipsToBounds` abstraction, the
//! `OSX_BIGSUR_AND_HIGHER` version predicate, and a safe pure-Rust model of
//! `swapoutOverride(Class, SEL)`.

use std::collections::HashMap;

use crate::prelude::*;

/// Appearance name constant backported when building against macOS SDKs older than 10.14
/// (`extern NSString *const NSAppearanceNameDarkAqua`).
pub const NS_APPEARANCE_NAME_DARK_AQUA: &str = "NSAppearanceNameDarkAqua";

/// Collection view supplementary element kind backported when building against macOS SDKs older than 10.13
/// (`extern NSString *const NSCollectionViewSupplementaryElementKind`).
pub const NS_COLLECTION_VIEW_SUPPLEMENTARY_ELEMENT_KIND: &str =
    "NSCollectionViewSupplementaryElementKind";

/// Window collection behavior bitflag backported when building against macOS SDKs older than 13.0
/// (`NSWindowCollectionBehaviorCanJoinAllApplications = 1 << 18`).
pub const NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_APPLICATIONS: u64 = 1 << 18;

/// AppKit version threshold corresponding to macOS 11.0 Big Sur (`2022.00`).
pub const NS_APPKIT_VERSION_NUMBER_BIG_SUR: f64 = 2022.00;

/// Equivalent of `#define OSX_BIGSUR_AND_HIGHER (NSAppKitVersionNumber >= 2022.00)`.
pub const fn osx_bigsur_and_higher(ns_appkit_version_number: f64) -> bool {
    ns_appkit_version_number >= NS_APPKIT_VERSION_NUMBER_BIG_SUR
}

/// Bitmask wrapper for `NSWindowCollectionBehavior` flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsWindowCollectionBehavior(pub u64);

impl NsWindowCollectionBehavior {
    /// Allows a window to join all applications (`1 << 18`).
    pub const CAN_JOIN_ALL_APPLICATIONS: Self =
        Self(NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_APPLICATIONS);

    /// Creates a new behavior bitmask from raw flags.
    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    /// Returns the raw integer representation of the flags.
    pub const fn bits(self) -> u64 {
        self.0
    }

    /// Checks whether all bits of `flag` are set in `self`.
    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }

    /// Returns a new mask with `flag` bits enabled.
    pub const fn with(self, flag: Self) -> Self {
        Self(self.0 | flag.0)
    }
}

/// Pure-Rust representation of `@interface NSView (VLCCompatibility)`
/// declaring `@property BOOL clipsToBounds;` for SDKs older than macOS 14.0.
pub trait NsViewVlcCompatibility {
    /// Returns whether the view clips subviews to its bounds.
    fn clips_to_bounds(&self) -> bool;

    /// Sets whether the view clips subviews to its bounds.
    fn set_clips_to_bounds(&mut self, clips_to_bounds: bool);
}

/// Default state holder implementing [`NsViewVlcCompatibility`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct NsViewCompatState {
    clips_to_bounds: bool,
}

impl NsViewCompatState {
    /// Creates a new `NsViewCompatState` with `clips_to_bounds` defaulting to `false`.
    pub const fn new() -> Self {
        Self {
            clips_to_bounds: false,
        }
    }

    /// Creates a new `NsViewCompatState` with an explicit initial `clips_to_bounds` value.
    pub const fn with_clips_to_bounds(clips_to_bounds: bool) -> Self {
        Self { clips_to_bounds }
    }
}

impl NsViewVlcCompatibility for NsViewCompatState {
    fn clips_to_bounds(&self) -> bool {
        self.clips_to_bounds
    }

    fn set_clips_to_bounds(&mut self, clips_to_bounds: bool) {
        self.clips_to_bounds = clips_to_bounds;
    }
}

/// Opaque method implementation token modeling an Objective-C `IMP`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ObjcImp(pub usize);

/// Safe pure-Rust model of an Objective-C `Class` method table for compatibility swizzling.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ObjcClass {
    pub name: String,
    pub superclass: Option<String>,
    pub methods: HashMap<String, ObjcImp>,
}

impl ObjcClass {
    /// Creates a new class descriptor with an optional superclass name.
    pub fn new(name: impl Into<String>, superclass: Option<impl Into<String>>) -> Self {
        Self {
            name: name.into(),
            superclass: superclass.map(Into::into),
            methods: HashMap::new(),
        }
    }

    /// Registers or replaces an instance method implementation for `selector`.
    pub fn register_method(&mut self, selector: impl Into<String>, imp: ObjcImp) {
        self.methods.insert(selector.into(), imp);
    }

    /// Looks up an instance method implementation declared directly on this class.
    pub fn instance_method(&self, selector: &str) -> Option<ObjcImp> {
        self.methods.get(selector).copied()
    }
}

/// Safe pure-Rust class hierarchy registry supporting [`swapout_override`].
#[derive(Debug, Clone, Default)]
pub struct ObjcRuntime {
    classes: HashMap<String, ObjcClass>,
}

impl ObjcRuntime {
    /// Creates an empty class registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a class in the runtime table.
    pub fn register_class(&mut self, cls: ObjcClass) {
        self.classes.insert(cls.name.clone(), cls);
    }

    /// Returns a reference to a registered class by name.
    pub fn class(&self, name: &str) -> Option<&ObjcClass> {
        self.classes.get(name)
    }

    /// Resolves a method implementation along `cls` and its superclass chain.
    pub fn resolve_method_implementation(&self, cls: &str, selector: &str) -> Option<ObjcImp> {
        let mut current = Some(cls);
        let mut remaining_hops = self.classes.len();

        while let Some(class_name) = current {
            let class_obj = self.classes.get(class_name)?;
            if let Some(imp) = class_obj.instance_method(selector) {
                return Some(imp);
            }
            if remaining_hops == 0 {
                return None;
            }
            remaining_hops -= 1;
            current = class_obj.superclass.as_deref();
        }

        None
    }
}

/// Pure-Rust port of `void swapoutOverride(Class _Nonnull cls, SEL _Nonnull selector);`.
///
/// Swaps out the implementation of `selector` on `cls` with the implementation of that
/// selector from `cls`'s superclass chain, provided both `cls` and its superclass chain
/// implement `selector`.
///
/// Returns `Ok(true)` if the override was swapped, `Ok(false)` if either the subclass
/// method or superclass implementation was absent, or `Err(VlcError::NotFound)` if `cls`
/// is not registered or `selector` is empty.
pub fn swapout_override(
    runtime: &mut ObjcRuntime,
    cls: &str,
    selector: &str,
) -> VlcResult<bool> {
    if cls.is_empty() || selector.is_empty() {
        return Err(VlcError::InvalidArg(
            "class name and selector must be non-empty".to_owned(),
        ));
    }

    let (has_subclass_method, superclass_name) = {
        let class_obj = runtime
            .classes
            .get(cls)
            .ok_or_else(|| VlcError::NotFound(format!("class `{cls}` not registered")))?;
        (
            class_obj.instance_method(selector).is_some(),
            class_obj.superclass.clone(),
        )
    };

    if !has_subclass_method {
        return Ok(false);
    }

    let Some(super_name) = superclass_name else {
        return Ok(false);
    };

    let Some(base_imp) = runtime.resolve_method_implementation(&super_name, selector) else {
        return Ok(false);
    };

    if let Some(class_obj) = runtime.classes.get_mut(cls) {
        class_obj.register_method(selector, base_imp);
        return Ok(true);
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatibility_constants_and_bigsur_macro() {
        assert_eq!(NS_APPEARANCE_NAME_DARK_AQUA, "NSAppearanceNameDarkAqua");
        assert_eq!(
            NS_COLLECTION_VIEW_SUPPLEMENTARY_ELEMENT_KIND,
            "NSCollectionViewSupplementaryElementKind"
        );
        assert_eq!(
            NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_APPLICATIONS,
            1 << 18
        );
        assert!(!osx_bigsur_and_higher(1894.0));
        assert!(osx_bigsur_and_higher(2022.0));
        assert!(osx_bigsur_and_higher(2487.6));

        let behavior = NsWindowCollectionBehavior::default()
            .with(NsWindowCollectionBehavior::CAN_JOIN_ALL_APPLICATIONS);
        assert!(behavior.contains(NsWindowCollectionBehavior::CAN_JOIN_ALL_APPLICATIONS));
        assert_eq!(behavior.bits(), 1 << 18);
    }

    #[test]
    fn nsview_clips_to_bounds_compat() {
        let mut view = NsViewCompatState::new();
        assert!(!view.clips_to_bounds());
        view.set_clips_to_bounds(true);
        assert!(view.clips_to_bounds());

        let preset = NsViewCompatState::with_clips_to_bounds(true);
        assert!(preset.clips_to_bounds());
    }

    #[test]
    fn swapout_override_replaces_subclass_imp_with_superclass_imp() {
        let mut rt = ObjcRuntime::new();

        let mut base = ObjcClass::new("NSView", None::<&str>);
        base.register_method("drawRect:", ObjcImp(100));
        rt.register_class(base);

        let mut mid = ObjcClass::new("VLCBaseView", Some("NSView"));
        mid.register_method("layout", ObjcImp(200));
        rt.register_class(mid);

        let mut sub = ObjcClass::new("VLCCustomView", Some("VLCBaseView"));
        sub.register_method("drawRect:", ObjcImp(300));
        rt.register_class(sub);

        let swapped = swapout_override(&mut rt, "VLCCustomView", "drawRect:")
            .expect("registered class should succeed");
        assert!(swapped);
        assert_eq!(
            rt.class("VLCCustomView")
                .and_then(|c| c.instance_method("drawRect:")),
            Some(ObjcImp(100))
        );
    }

    #[test]
    fn swapout_override_handles_missing_and_invalid_inputs() {
        let mut rt = ObjcRuntime::new();
        let mut base = ObjcClass::new("NSObject", None::<&str>);
        base.register_method("init", ObjcImp(1));
        rt.register_class(base);

        let sub = ObjcClass::new("VLCObject", Some("NSObject"));
        rt.register_class(sub);

        assert_eq!(
            swapout_override(&mut rt, "VLCObject", "init"),
            Ok(false)
        );
        assert!(matches!(
            swapout_override(&mut rt, "MissingClass", "init"),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            swapout_override(&mut rt, "", "init"),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
