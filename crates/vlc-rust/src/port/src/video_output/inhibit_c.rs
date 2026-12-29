//! Pure-Rust port of `videolan/vlc` `src/video_output/inhibit.c` (and its
//! companion interface declarations in `src/video_output/inhibit.h` and
//! `include/vlc_inhibit.h`).
//!
//! Screen saver and power-management inhibition object lifecycle: creates an
//! `"inhibit"` child object under a parent window/video-output object, probes
//! registered `"inhibit"` capability modules via `module_need`, dispatches
//! inhibition flag updates (`VLC_INHIBIT_*`), and tears down the bound module
//! cleanly via `module_unneed` and `vlc_object_delete`.
//!
//! # License
//! Ported from `videolan/vlc` (`src/video_output/inhibit.c`), Copyright (C) 2009
//! Rémi Denis-Courmont. Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::any::Any;
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Deref, DerefMut};

use crate::prelude::*;

/// Capability string passed to `module_need` in `vlc_inhibit_Create`.
pub const INHIBIT_CAPABILITY: &str = "inhibit";

/// Custom VLC object type name passed to `vlc_custom_create`.
pub const INHIBIT_OBJECT_NAME: &str = "inhibit";

/// No inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;

/// Processor is in use - do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;

/// Display is in use - do not blank/lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;

/// Inhibition flags used during audio playback (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;

/// Inhibition flags used during video playback (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Bitmask of `enum vlc_inhibit_flags` from `include/vlc_inhibit.h`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct InhibitFlags(pub u32);

impl InhibitFlags {
    pub const NONE: Self = Self(VLC_INHIBIT_NONE);
    pub const SUSPEND: Self = Self(VLC_INHIBIT_SUSPEND);
    pub const DISPLAY: Self = Self(VLC_INHIBIT_DISPLAY);
    pub const AUDIO: Self = Self(VLC_INHIBIT_AUDIO);
    pub const VIDEO: Self = Self(VLC_INHIBIT_VIDEO);

    /// Creates flags from a raw bitmask, keeping only defined bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & VLC_INHIBIT_VIDEO)
    }

    /// Returns the raw `u32` bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` when no inhibition flags are active.
    pub const fn is_none(self) -> bool {
        self.0 == VLC_INHIBIT_NONE
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if suspend inhibition is requested.
    pub const fn is_suspend_inhibited(self) -> bool {
        (self.0 & VLC_INHIBIT_SUSPEND) != 0
    }

    /// Returns `true` if display blanking/locking inhibition is requested.
    pub const fn is_display_inhibited(self) -> bool {
        (self.0 & VLC_INHIBIT_DISPLAY) != 0
    }
}

impl fmt::Debug for InhibitFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "InhibitFlags(0x{:x}: suspend={}, display={})",
            self.0,
            self.is_suspend_inhibited(),
            self.is_display_inhibited()
        )
    }
}

impl BitOr for InhibitFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for InhibitFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for InhibitFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for InhibitFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Minimal representation of the parent `vlc_object_t` / `struct vlc_window`
/// passed to `vlc_inhibit_Create` and retrieved via `vlc_inhibit_GetWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcWindowRef {
    pub object_id: u64,
    pub object_type: String,
    pub window_handle: Option<u64>,
    pub title: Option<String>,
}

impl VlcWindowRef {
    /// Creates a new parent window/object descriptor.
    pub fn new(object_id: u64, object_type: impl Into<String>) -> Self {
        Self {
            object_id,
            object_type: object_type.into(),
            window_handle: None,
            title: None,
        }
    }

    /// Associates a native window handle identifier with this parent object.
    pub fn with_window_handle(mut self, handle: u64) -> Self {
        self.window_handle = Some(handle);
        self
    }

    /// Associates a window title with this parent object.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

/// C-style alias matching `struct vlc_window`.
pub type vlc_window = VlcWindowRef;

/// C-style alias matching `vlc_object_t` parent passed to `vlc_inhibit_Create`.
pub type vlc_object_t = VlcWindowRef;

/// Opaque type-erased module state matching `vlc_inhibit_sys_t *p_sys`.
pub type InhibitSys = Box<dyn Any + Send + Sync>;

/// Callback invoked to update the active screen-saver/power inhibition flags.
pub type InhibitCallback =
    Box<dyn FnMut(&mut VlcInhibit, InhibitFlags) -> VlcResult<()> + Send + Sync>;

/// Module activation callback (`int (*open)(vlc_inhibit_t *)`).
pub type InhibitOpenFn = fn(&mut VlcInhibit) -> VlcResult<()>;

/// Module deactivation callback (`void (*close)(vlc_inhibit_t *)`).
pub type InhibitCloseFn = fn(&mut VlcInhibit);

/// Descriptor for a registered `"inhibit"` capability module (`module_t`).
#[derive(Clone)]
pub struct InhibitModule {
    pub name: String,
    pub capability: String,
    pub score: i32,
    pub open: InhibitOpenFn,
    pub close: Option<InhibitCloseFn>,
}

impl fmt::Debug for InhibitModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InhibitModule")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

impl InhibitModule {
    /// Constructs a module descriptor with capability `"inhibit"`.
    pub fn new(
        name: impl Into<String>,
        score: i32,
        open: InhibitOpenFn,
        close: Option<InhibitCloseFn>,
    ) -> Self {
        Self {
            name: name.into(),
            capability: INHIBIT_CAPABILITY.to_string(),
            score,
            open,
            close,
        }
    }
}

/// C-style alias matching `module_t`.
pub type module_t = InhibitModule;

/// Registry of available `"inhibit"` modules probed by `module_need`.
#[derive(Debug, Default, Clone)]
pub struct InhibitModuleRegistry {
    modules: Vec<InhibitModule>,
}

impl InhibitModuleRegistry {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self {
            modules: Vec::new(),
        }
    }

    /// Registers a module candidate.
    pub fn register(&mut self, module: InhibitModule) {
        self.modules.push(module);
    }

    /// Returns the number of registered modules.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// Returns `true` if no modules are registered.
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Probes registered modules matching `capability`, optional `name`, and
    /// `strict` mode in descending score order (mirrors `module_need`).
    fn probe(
        &self,
        ih: &mut VlcInhibit,
        capability: &str,
        name: Option<&str>,
        strict: bool,
    ) -> Option<InhibitModule> {
        let mut candidates: Vec<&InhibitModule> = self
            .modules
            .iter()
            .filter(|m| m.capability == capability)
            .filter(|m| match name {
                Some(n) if !n.is_empty() && n != "any" => m.name == n,
                _ => !strict || m.score > 0,
            })
            .filter(|m| m.score > 0 || name.is_some())
            .collect();

        candidates.sort_by(|a, b| b.score.cmp(&a.score));

        for candidate in candidates {
            ih.p_sys = None;
            ih.inhibit = None;
            if (candidate.open)(ih).is_ok() {
                return Some(candidate.clone());
            }
        }

        ih.p_sys = None;
        ih.inhibit = None;
        None
    }
}

/// Public screen-saver inhibition interface (`struct vlc_inhibit` / `vlc_inhibit_t`).
pub struct VlcInhibit {
    pub object_name: &'static str,
    pub parent: Option<VlcWindowRef>,
    pub active_flags: InhibitFlags,
    pub p_sys: Option<InhibitSys>,
    pub inhibit: Option<InhibitCallback>,
}

impl fmt::Debug for VlcInhibit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcInhibit")
            .field("object_name", &self.object_name)
            .field("parent", &self.parent)
            .field("active_flags", &self.active_flags)
            .field("has_sys", &self.p_sys.is_some())
            .field("has_inhibit_cb", &self.inhibit.is_some())
            .finish()
    }
}

impl VlcInhibit {
    /// Allocates an uninitialized `"inhibit"` object attached to `parent`.
    fn new(parent: Option<VlcWindowRef>) -> Self {
        Self {
            object_name: INHIBIT_OBJECT_NAME,
            parent,
            active_flags: InhibitFlags::NONE,
            p_sys: None,
            inhibit: None,
        }
    }

    /// Stores typed backend private data into `p_sys`.
    pub fn set_sys<T: Any + Send + Sync>(&mut self, sys: T) {
        self.p_sys = Some(Box::new(sys));
    }

    /// Borrows typed backend private data from `p_sys`.
    pub fn sys<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.p_sys.as_deref().and_then(|s| s.downcast_ref::<T>())
    }

    /// Mutably borrows typed backend private data from `p_sys`.
    pub fn sys_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.p_sys.as_deref_mut().and_then(|s| s.downcast_mut::<T>())
    }

    /// Returns the parent window reference (`vlc_inhibit_GetWindow`).
    pub fn window(&self) -> Option<&VlcWindowRef> {
        self.parent.as_ref()
    }

    /// Updates inhibition state (`vlc_inhibit_Set`).
    pub fn set(&mut self, flags: InhibitFlags) -> VlcResult<()> {
        let mut cb = self.inhibit.take().ok_or_else(|| {
            VlcError::Unsupported("inhibit callback is not bound by a loaded module".into())
        })?;
        let res = cb(self, flags);
        self.inhibit = Some(cb);
        if res.is_ok() {
            self.active_flags = flags;
        }
        res
    }
}

/// C-style alias matching `vlc_inhibit_t`.
pub type vlc_inhibit_t = VlcInhibit;

/// Private wrapper matching `inhibit_t` in `src/video_output/inhibit.c`:
/// ```c
/// typedef struct
/// {
///     vlc_inhibit_t ih;
///     module_t *module;
/// } inhibit_t;
/// ```
#[derive(Debug)]
pub struct InhibitInstance {
    pub ih: VlcInhibit,
    pub module: Option<InhibitModule>,
    deleted: bool,
}

/// C-style alias matching `inhibit_t`.
pub type inhibit_t = InhibitInstance;

impl Deref for InhibitInstance {
    type Target = VlcInhibit;

    fn deref(&self) -> &Self::Target {
        &self.ih
    }
}

impl DerefMut for InhibitInstance {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.ih
    }
}

impl Drop for InhibitInstance {
    fn drop(&mut self) {
        if !self.deleted {
            self.teardown();
        }
    }
}

impl InhibitInstance {
    fn teardown(&mut self) {
        if let Some(module) = self.module.take() {
            module_unneed(&mut self.ih, &module);
        }
        vlc_object_delete(&mut self.ih);
        self.deleted = true;
    }

    /// Returns the name of the currently bound inhibit module, if any.
    pub fn module_name(&self) -> Option<&str> {
        self.module.as_ref().map(|m| m.name.as_str())
    }
}

/// Allocates a custom `"inhibit"` object (`vlc_custom_create(parent, ..., "inhibit")`).
pub fn vlc_custom_create_inhibit(parent: Option<VlcWindowRef>) -> InhibitInstance {
    InhibitInstance {
        ih: VlcInhibit::new(parent),
        module: None,
        deleted: false,
    }
}

/// Probes and activates the highest-scoring matching module (`module_need`).
pub fn module_need(
    ih: &mut VlcInhibit,
    registry: &InhibitModuleRegistry,
    capability: &str,
    name: Option<&str>,
    strict: bool,
) -> Option<InhibitModule> {
    registry.probe(ih, capability, name, strict)
}

/// Deactivates a previously loaded inhibit module (`module_unneed`).
pub fn module_unneed(ih: &mut VlcInhibit, module: &InhibitModule) {
    if let Some(close) = module.close {
        close(ih);
    }
    ih.inhibit = None;
    ih.p_sys = None;
    ih.active_flags = InhibitFlags::NONE;
}

/// Releases object-owned state (`vlc_object_delete`).
pub fn vlc_object_delete(ih: &mut VlcInhibit) {
    ih.inhibit = None;
    ih.p_sys = None;
    ih.parent = None;
    ih.active_flags = InhibitFlags::NONE;
}

/// Creates and initializes a screen-saver inhibitor (`vlc_inhibit_Create`).
///
/// Mirrors `src/video_output/inhibit.c`:
/// 1. Allocates `inhibit_t` attached to `parent` with object name `"inhibit"`.
/// 2. Initializes `ih.p_sys = None` and `ih.inhibit = None`.
/// 3. Calls `module_need(ih, registry, "inhibit", None, false)`.
/// 4. If no module attaches, cleans up via `vlc_object_delete` and returns
///    `Err(VlcError::NotFound(...))`.
pub fn vlc_inhibit_Create(
    parent: Option<VlcWindowRef>,
    registry: &InhibitModuleRegistry,
) -> VlcResult<InhibitInstance> {
    let mut priv_ih = vlc_custom_create_inhibit(parent);
    priv_ih.ih.p_sys = None;
    priv_ih.ih.inhibit = None;

    let loaded = module_need(&mut priv_ih.ih, registry, INHIBIT_CAPABILITY, None, false);
    match loaded {
        Some(module) => {
            priv_ih.module = Some(module);
            Ok(priv_ih)
        }
        None => {
            vlc_object_delete(&mut priv_ih.ih);
            priv_ih.deleted = true;
            Err(VlcError::NotFound(
                "no suitable \"inhibit\" module found".to_string(),
            ))
        }
    }
}

/// Destroys an inhibitor created by `vlc_inhibit_Create` (`vlc_inhibit_Destroy`).
///
/// Calls `module_unneed` for the bound module and releases the object with
/// `vlc_object_delete`.
pub fn vlc_inhibit_Destroy(mut ih: InhibitInstance) {
    ih.teardown();
}

/// Updates the inhibition flags on an active inhibitor (`vlc_inhibit_Set`).
pub fn vlc_inhibit_Set(ih: &mut VlcInhibit, flags: u32) -> VlcResult<()> {
    ih.set(InhibitFlags::from_bits_truncate(flags))
}

/// Returns the parent window reference associated with `ih` (`vlc_inhibit_GetWindow`).
pub fn vlc_inhibit_GetWindow(ih: &VlcInhibit) -> Option<&VlcWindowRef> {
    ih.window()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Debug)]
    struct MockInhibitSys {
        last_flags: u32,
        calls: usize,
    }

    fn mock_inhibit_cb(ih: &mut VlcInhibit, flags: InhibitFlags) -> VlcResult<()> {
        let sys = ih
            .sys_mut::<MockInhibitSys>()
            .ok_or_else(|| VlcError::Generic("missing MockInhibitSys".into()))?;
        sys.calls += 1;
        sys.last_flags = flags.bits();
        Ok(())
    }

    fn failing_open(ih: &mut VlcInhibit) -> VlcResult<()> {
        ih.set_sys(42_u32);
        Err(VlcError::Unsupported("not available".into()))
    }

    fn make_mock_module(name: &str, score: i32) -> InhibitModule {
        fn open(ih: &mut VlcInhibit) -> VlcResult<()> {
            ih.set_sys(MockInhibitSys {
                last_flags: VLC_INHIBIT_NONE,
                calls: 0,
            });
            ih.inhibit = Some(Box::new(mock_inhibit_cb));
            Ok(())
        }
        fn close(ih: &mut VlcInhibit) {
            if let Some(sys) = ih.sys_mut::<MockInhibitSys>() {
                sys.last_flags = VLC_INHIBIT_NONE;
            }
        }
        InhibitModule::new(name, score, open, Some(close))
    }

    #[test]
    fn inhibit_flags_constants_and_bitmask_ops() {
        assert_eq!(VLC_INHIBIT_NONE, 0);
        assert_eq!(VLC_INHIBIT_AUDIO, VLC_INHIBIT_SUSPEND);
        assert_eq!(VLC_INHIBIT_VIDEO, VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY);

        let video = InhibitFlags::AUDIO | InhibitFlags::DISPLAY;
        assert_eq!(video, InhibitFlags::VIDEO);
        assert!(video.is_suspend_inhibited());
        assert!(video.is_display_inhibited());
        assert!(video.contains(InhibitFlags::AUDIO));

        let truncated = InhibitFlags::from_bits_truncate(0xFFFF_FFFF);
        assert_eq!(truncated, InhibitFlags::VIDEO);
        assert!(InhibitFlags::NONE.is_none());
    }

    #[test]
    fn create_fails_cleanly_when_no_module_matches() {
        let mut registry = InhibitModuleRegistry::new();
        registry.register(InhibitModule::new("broken", 50, failing_open, None));

        let parent = VlcWindowRef::new(42, "window").with_window_handle(0xDEAD_BEEF);
        let err = vlc_inhibit_Create(Some(parent), &registry).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn create_selects_highest_scoring_working_module_and_dispatches_flags() {
        let mut registry = InhibitModuleRegistry::new();
        registry.register(InhibitModule::new("broken-high", 100, failing_open, None));
        registry.register(make_mock_module("low-inhibit", 10));
        registry.register(make_mock_module("xdg-inhibit", 50));

        let parent = VlcWindowRef::new(7, "window")
            .with_window_handle(0x1234)
            .with_title("MediaStrike Player");

        let mut ih = vlc_inhibit_Create(Some(parent.clone()), &registry)
            .expect("expected xdg-inhibit module to attach");

        assert_eq!(ih.module_name(), Some("xdg-inhibit"));
        assert_eq!(ih.object_name, INHIBIT_OBJECT_NAME);
        assert_eq!(vlc_inhibit_GetWindow(&ih), Some(&parent));
        assert_eq!(ih.active_flags, InhibitFlags::NONE);

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_VIDEO).expect("set video inhibit");
        assert_eq!(ih.active_flags, InhibitFlags::VIDEO);

        let sys = ih.sys::<MockInhibitSys>().expect("sys state present");
        assert_eq!(sys.calls, 1);
        assert_eq!(sys.last_flags, VLC_INHIBIT_VIDEO);

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_NONE).expect("clear inhibit");
        assert_eq!(ih.active_flags, InhibitFlags::NONE);
        assert_eq!(ih.sys::<MockInhibitSys>().unwrap().calls, 2);

        vlc_inhibit_Destroy(ih);
    }

    #[test]
    fn destroy_runs_module_unneed_close_and_clears_state() {
        static CLOSED_COUNT: AtomicU32 = AtomicU32::new(0);

        fn open_tracked(ih: &mut VlcInhibit) -> VlcResult<()> {
            ih.set_sys(MockInhibitSys {
                last_flags: VLC_INHIBIT_NONE,
                calls: 0,
            });
            ih.inhibit = Some(Box::new(mock_inhibit_cb));
            Ok(())
        }

        fn close_tracked(ih: &mut VlcInhibit) {
            if ih.sys::<MockInhibitSys>().is_some() {
                CLOSED_COUNT.fetch_add(1, Ordering::SeqCst);
            }
        }

        CLOSED_COUNT.store(0, Ordering::SeqCst);
        let mut registry = InhibitModuleRegistry::new();
        registry.register(InhibitModule::new(
            "tracked",
            20,
            open_tracked,
            Some(close_tracked),
        ));

        let mut ih = vlc_inhibit_Create(None, &registry).expect("module should load");
        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_AUDIO).expect("audio inhibit");
        assert_eq!(ih.active_flags, InhibitFlags::AUDIO);

        vlc_inhibit_Destroy(ih);
        assert_eq!(CLOSED_COUNT.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn uninitialized_set_errors_and_named_probe_selects_explicit_module() {
        let mut raw = vlc_custom_create_inhibit(None);
        let err = vlc_inhibit_Set(&mut raw, VLC_INHIBIT_DISPLAY).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let mut registry = InhibitModuleRegistry::new();
        assert!(registry.is_empty());
        registry.register(make_mock_module("alpha", 10));
        registry.register(make_mock_module("beta", 90));
        assert_eq!(registry.len(), 2);

        let loaded = module_need(
            &mut raw.ih,
            &registry,
            INHIBIT_CAPABILITY,
            Some("alpha"),
            true,
        )
        .expect("explicit module name should match");
        assert_eq!(loaded.name, "alpha");
        raw.module = Some(loaded);

        vlc_inhibit_Set(&mut raw, VLC_INHIBIT_DISPLAY).expect("callback now active");
        assert_eq!(raw.active_flags, InhibitFlags::DISPLAY);
    }
}
