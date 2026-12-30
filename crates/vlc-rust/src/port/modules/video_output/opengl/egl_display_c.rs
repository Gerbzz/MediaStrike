//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/egl_display.c`
//! (and its paired declarations in `modules/video_output/opengl/egl_display.h`).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/egl_display.c`
//! - Copyright (C) 2021 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Capability string used to probe EGL display provider modules (`"egl display"`).
pub const EGL_DISPLAY_CAPABILITY: &str = "egl display";

/// Default module filter name when `name` is `None` or empty (`"any"`).
pub const DEFAULT_EGL_DISPLAY_NAME: &str = "any";

/// Sentinel representing `EGL_NO_DISPLAY`.
pub const EGL_NO_DISPLAY: EglDisplay = EglDisplay(0);

/// Opaque handle representing an `EGLDisplay` reference-counted display connection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EglDisplay(pub usize);

impl EglDisplay {
    /// Returns `true` if this handle is valid (i.e. not [`EGL_NO_DISPLAY`]).
    pub const fn is_valid(self) -> bool {
        self.0 != EGL_NO_DISPLAY.0
    }
}

/// Callback type for closing a [`VlcEglDisplay`] (`vlc_egl_display_ops::close`).
pub type VlcEglDisplayCloseFn = fn(&mut VlcEglDisplay);

/// Callback type for opening a [`VlcEglDisplay`] (`vlc_egl_display_open_fn`).
pub type VlcEglDisplayOpenFn = fn(&mut VlcEglDisplay) -> VlcResult<()>;

/// Operations vtable for an opened EGL display (`struct vlc_egl_display_ops`).
#[derive(Copy, Clone, Default)]
pub struct VlcEglDisplayOps {
    /// Optional close callback invoked when deleting/dropping the display.
    pub close: Option<VlcEglDisplayCloseFn>,
}

impl fmt::Debug for VlcEglDisplayOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcEglDisplayOps")
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// Lightweight parent object context mirroring `vlc_object_t` and its logger.
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    /// Object name for diagnostics.
    pub name: String,
    /// Diagnostic messages logged during module probing.
    pub logs: Vec<String>,
}

impl VlcObject {
    /// Creates a new parent object context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            logs: Vec::new(),
        }
    }

    /// Appends a diagnostic log entry.
    pub fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

/// Descriptor for an `"egl display"` plugin module (`module_t`).
#[derive(Clone)]
pub struct VlcEglDisplayModule {
    /// Canonical module name.
    pub name: String,
    /// Capability string (expected to be [`EGL_DISPLAY_CAPABILITY`]).
    pub capability: String,
    /// Module priority score (higher is probed earlier).
    pub score: i32,
    /// Additional shortcut aliases matched by [`match_egl_display_modules`].
    pub shortcuts: Vec<String>,
    /// Mapped module open entrypoint (`vlc_module_map` result).
    pub open: Option<VlcEglDisplayOpenFn>,
}

impl VlcEglDisplayModule {
    /// Creates a new module descriptor with capability `"egl display"`.
    pub fn new(
        name: impl Into<String>,
        score: i32,
        open: Option<VlcEglDisplayOpenFn>,
    ) -> Self {
        Self {
            name: name.into(),
            capability: EGL_DISPLAY_CAPABILITY.to_string(),
            score,
            shortcuts: Vec::new(),
            open,
        }
    }

    /// Adds shortcut aliases for this module.
    pub fn with_shortcuts<I, S>(mut self, shortcuts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.shortcuts = shortcuts.into_iter().map(Into::into).collect();
        self
    }

    /// Returns `true` if `candidate` matches this module's name or any shortcut.
    fn matches_name(&self, candidate: &str) -> bool {
        self.name.eq_ignore_ascii_case(candidate)
            || self
                .shortcuts
                .iter()
                .any(|s| s.eq_ignore_ascii_case(candidate))
    }
}

impl fmt::Debug for VlcEglDisplayModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcEglDisplayModule")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .field("shortcuts", &self.shortcuts)
            .field("has_open", &self.open.is_some())
            .finish()
    }
}

/// Structure for module `"egl display"`, representing an internally refcounted
/// EGL display (`struct vlc_egl_display`).
pub struct VlcEglDisplay {
    /// Name of the parent `vlc_object_t`, if provided.
    pub parent_name: Option<String>,
    /// Name of the module that successfully opened this display.
    pub module_name: Option<String>,
    /// Opened `EGLDisplay` handle (`EGL_NO_DISPLAY` until opened).
    pub display: EglDisplay,
    /// Operations table populated by the opened module.
    pub ops: Option<VlcEglDisplayOps>,
    /// Module-private state (`void *sys`).
    pub sys: Option<Box<dyn Any>>,
    /// Guards against duplicate `close` execution between `delete` and `Drop`.
    closed: bool,
}

impl VlcEglDisplay {
    fn new_unopened(parent: Option<&VlcObject>) -> Self {
        Self {
            parent_name: parent.map(|p| p.name.clone()),
            module_name: None,
            display: EGL_NO_DISPLAY,
            ops: None,
            sys: None,
            closed: false,
        }
    }

    fn reset_probe_state(&mut self) {
        self.module_name = None;
        self.display = EGL_NO_DISPLAY;
        self.ops = None;
        self.sys = None;
    }

    fn close_once(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(close_fn) = self.ops.and_then(|ops| ops.close) {
            close_fn(self);
        }
        self.ops = None;
        self.display = EGL_NO_DISPLAY;
        self.sys = None;
    }
}

impl fmt::Debug for VlcEglDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcEglDisplay")
            .field("parent_name", &self.parent_name)
            .field("module_name", &self.module_name)
            .field("display", &self.display)
            .field("ops", &self.ops)
            .field("has_sys", &self.sys.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl Drop for VlcEglDisplay {
    fn drop(&mut self) {
        self.close_once();
    }
}

/// Matches EGL display modules using VLC `vlc_module_match("egl display", name, strict, ...)`
/// semantics.
///
/// - `None` or `""` normalizes to `"any"`.
/// - `"none"` stops matching immediately.
/// - `"any"` selects all remaining capability-matching modules with `score > 0`
///   (or all modules if `strict == false`) sorted by descending `score`.
/// - Explicit comma-separated module names/shortcuts are matched in requested order.
pub fn match_egl_display_modules<'a>(
    modules: &'a [VlcEglDisplayModule],
    name: Option<&str>,
    strict: bool,
) -> Vec<&'a VlcEglDisplayModule> {
    let raw_name = match name {
        Some(n) if !n.is_empty() => n,
        _ => DEFAULT_EGL_DISPLAY_NAME,
    };

    let mut cap_modules: Vec<(usize, &'a VlcEglDisplayModule)> = modules
        .iter()
        .enumerate()
        .filter(|(_, m)| m.capability == EGL_DISPLAY_CAPABILITY)
        .collect();
    cap_modules.sort_by(|(idx_a, a), (idx_b, b)| {
        b.score.cmp(&a.score).then_with(|| idx_a.cmp(idx_b))
    });

    let mut matched: Vec<&'a VlcEglDisplayModule> = Vec::new();
    let mut used = vec![false; modules.len()];

    for token in raw_name.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if token.eq_ignore_ascii_case("none") {
            break;
        }

        if token.eq_ignore_ascii_case(DEFAULT_EGL_DISPLAY_NAME) {
            for &(orig_idx, module) in &cap_modules {
                if !used[orig_idx] && (!strict || module.score > 0) {
                    used[orig_idx] = true;
                    matched.push(module);
                }
            }
            break;
        }

        for &(orig_idx, module) in &cap_modules {
            if !used[orig_idx] && module.matches_name(token) {
                used[orig_idx] = true;
                matched.push(module);
            }
        }
    }

    matched
}

/// Probes and opens an EGL display module from `modules`, mirroring
/// `vlc_egl_display_New(vlc_object_t *parent, const char *name)`.
///
/// # Panics
///
/// Panics if a module's `open` function returns `Ok(())` while leaving
/// `display.display == EGL_NO_DISPLAY`, matching the upstream `assert(display->display != EGL_NO_DISPLAY)`.
pub fn vlc_egl_display_new_with_modules(
    mut parent: Option<&mut VlcObject>,
    name: Option<&str>,
    modules: &[VlcEglDisplayModule],
) -> VlcResult<Box<VlcEglDisplay>> {
    let mut display = Box::new(VlcEglDisplay::new_unopened(parent.as_deref()));
    let effective_name = match name {
        Some(n) if !n.is_empty() => n,
        _ => DEFAULT_EGL_DISPLAY_NAME,
    };

    let candidates = match_egl_display_modules(modules, Some(effective_name), true);
    for module in candidates {
        display.reset_probe_state();

        let Some(open_fn) = module.open else {
            if let Some(p) = parent.as_deref_mut() {
                p.log(format!("egl display module '{}' has no open callback", module.name));
            }
            continue;
        };

        if open_fn(&mut display).is_ok() {
            assert_ne!(
                display.display, EGL_NO_DISPLAY,
                "egl display module '{}' succeeded without setting a valid EglDisplay",
                module.name
            );
            display.module_name = Some(module.name.clone());
            return Ok(display);
        } else if let Some(p) = parent.as_deref_mut() {
            p.log(format!("egl display module '{}' failed to open", module.name));
        }
    }

    display.closed = true;
    Err(VlcError::NotFound(format!(
        "no matching '{}' module succeeded for '{}'",
        EGL_DISPLAY_CAPABILITY, effective_name
    )))
}

/// Creates a new EGL display using the default empty module set, mirroring
/// `vlc_egl_display_New(vlc_object_t *parent, const char *name)`.
pub fn vlc_egl_display_new(
    parent: Option<&mut VlcObject>,
    name: Option<&str>,
) -> VlcResult<Box<VlcEglDisplay>> {
    vlc_egl_display_new_with_modules(parent, name, &[])
}

/// Closes and deletes an opened [`VlcEglDisplay`], mirroring
/// `vlc_egl_display_Delete(struct vlc_egl_display *display)`.
pub fn vlc_egl_display_delete(mut display: Box<VlcEglDisplay>) {
    display.close_once();
    drop(display);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static THREAD_CLOSE_COUNT: Cell<usize> = Cell::new(0);
    }

    fn open_fail(_display: &mut VlcEglDisplay) -> VlcResult<()> {
        Err(VlcError::Generic("probe failed".to_string()))
    }

    fn open_success_x11(display: &mut VlcEglDisplay) -> VlcResult<()> {
        display.display = EglDisplay(0x1234);
        display.ops = Some(VlcEglDisplayOps {
            close: Some(close_counter),
        });
        display.sys = Some(Box::new(42u32));
        Ok(())
    }

    fn open_success_wayland(display: &mut VlcEglDisplay) -> VlcResult<()> {
        display.display = EglDisplay(0x5678);
        Ok(())
    }

    fn open_missing_display(_display: &mut VlcEglDisplay) -> VlcResult<()> {
        Ok(())
    }

    fn close_counter(display: &mut VlcEglDisplay) {
        if let Some(val) = display.sys.as_ref().and_then(|s| s.downcast_ref::<u32>()) {
            assert_eq!(*val, 42);
        }
        THREAD_CLOSE_COUNT.with(|c| c.set(c.get() + 1));
    }

    #[test]
    fn empty_or_none_name_defaults_to_any_and_probes_by_score() {
        let modules = vec![
            VlcEglDisplayModule::new("fallback", 5, Some(open_success_x11)),
            VlcEglDisplayModule::new("failing_high", 20, Some(open_fail)),
            VlcEglDisplayModule::new("zero_score", 0, Some(open_success_wayland)),
        ];

        let mut parent = VlcObject::new("vout");
        let disp = vlc_egl_display_new_with_modules(Some(&mut parent), Some(""), &modules)
            .expect("should fall back to lower-scoring working module");
        assert_eq!(disp.display, EglDisplay(0x1234));
        assert_eq!(disp.module_name.as_deref(), Some("fallback"));
        assert_eq!(parent.logs.len(), 1);

        let disp_none = vlc_egl_display_new_with_modules(None, None, &modules)
            .expect("None name should default to any");
        assert_eq!(disp_none.module_name.as_deref(), Some("fallback"));
    }

    #[test]
    fn explicit_name_and_shortcut_matching_respects_order() {
        let modules = vec![
            VlcEglDisplayModule::new("egl_x11", 10, Some(open_success_x11))
                .with_shortcuts(["x11"]),
            VlcEglDisplayModule::new("egl_wl", 0, Some(open_success_wayland))
                .with_shortcuts(["wayland"]),
        ];

        let disp = vlc_egl_display_new_with_modules(None, Some("wayland, x11"), &modules)
            .expect("explicit zero-score shortcut should match when named");
        assert_eq!(disp.module_name.as_deref(), Some("egl_wl"));
        assert_eq!(disp.display, EglDisplay(0x5678));
    }

    #[test]
    fn delete_invokes_close_once_and_prevents_double_close() {
        THREAD_CLOSE_COUNT.with(|c| c.set(0));
        let modules = vec![VlcEglDisplayModule::new("egl_x11", 10, Some(open_success_x11))];

        let disp = vlc_egl_display_new_with_modules(None, Some("egl_x11"), &modules)
            .expect("module should open");
        vlc_egl_display_delete(disp);
        assert_eq!(THREAD_CLOSE_COUNT.with(|c| c.get()), 1);
    }

    #[test]
    fn none_or_all_failing_modules_returns_not_found() {
        let modules = vec![
            VlcEglDisplayModule::new("failing", 10, Some(open_fail)),
            VlcEglDisplayModule::new("unmapped", 5, None),
        ];

        let err = vlc_egl_display_new_with_modules(None, None, &modules).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));

        let ok_modules = vec![VlcEglDisplayModule::new("x11", 10, Some(open_success_x11))];
        let err_none = vlc_egl_display_new_with_modules(None, Some("none"), &ok_modules).unwrap_err();
        assert!(matches!(err_none, VlcError::NotFound(_)));

        assert!(matches!(vlc_egl_display_new(None, None), Err(VlcError::NotFound(_))));
    }

    #[test]
    #[should_panic(expected = "without setting a valid EglDisplay")]
    fn open_succeeding_without_display_handle_panics() {
        let modules = vec![VlcEglDisplayModule::new(
            "broken",
            10,
            Some(open_missing_display),
        )];
        let _ = vlc_egl_display_new_with_modules(None, Some("broken"), &modules);
    }
}
