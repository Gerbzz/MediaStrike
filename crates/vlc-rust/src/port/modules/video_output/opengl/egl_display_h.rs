//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/egl_display.h`
//! (Reference-counted EGL display module interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/opengl/egl_display.h`
//! - Copyright (C) 2021 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   also compatible with `GPL-2.0-or-later` in MediaStrike.
//!
//! Defines the `"egl display"` module contract (`VlcEglDisplay`,
//! `VlcEglDisplayOps`, `VlcEglDisplayOpenFn`) and lifecycle helpers
//! (`vlc_egl_display_New`, `vlc_egl_display_Delete`) for opening an EGL
//! display guaranteed to be internally reference-counted.

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Module capability string for EGL display providers (`"egl display"`).
pub const VLC_EGL_DISPLAY_CAPABILITY: &str = "egl display";

/// Opaque handle representing an `EGLDisplay` (`void *` in `<EGL/egl.h>`).
///
/// A value of `0` corresponds to `EGL_NO_DISPLAY`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EglDisplay(pub usize);

/// Sentinel value representing no EGL display (`EGL_NO_DISPLAY`).
pub const EGL_NO_DISPLAY: EglDisplay = EglDisplay(0);

impl EglDisplay {
    /// Creates an [`EglDisplay`] from a raw non-pointer integer handle.
    pub const fn from_raw(raw: usize) -> Self {
        Self(raw)
    }

    /// Returns the raw integer representation of this handle.
    pub const fn as_raw(self) -> usize {
        self.0
    }

    /// Returns `true` when this handle is not [`EGL_NO_DISPLAY`].
    pub const fn is_valid(self) -> bool {
        self.0 != EGL_NO_DISPLAY.0
    }
}

/// Lightweight VLC object metadata mirroring `struct vlc_object_t obj`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectHeader {
    pub object_name: String,
    pub parent_name: Option<String>,
}

impl VlcObjectHeader {
    /// Creates object metadata with the given object name.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            parent_name: None,
        }
    }

    /// Creates child object metadata inheriting `parent`'s object name.
    pub fn with_parent(object_name: impl Into<String>, parent: Option<&Self>) -> Self {
        Self {
            object_name: object_name.into(),
            parent_name: parent.map(|p| p.object_name.clone()),
        }
    }
}

/// Callback signature invoked when closing a [`VlcEglDisplay`]
/// (`void (*close)(struct vlc_egl_display *display)`).
pub type VlcEglDisplayCloseFn = fn(&mut VlcEglDisplay);

/// Operations vtable for a [`VlcEglDisplay`] (`struct vlc_egl_display_ops`).
#[derive(Copy, Clone, Default)]
pub struct VlcEglDisplayOps {
    /// Optional teardown callback invoked by [`vlc_egl_display_Delete`] or `Drop`.
    pub close: Option<VlcEglDisplayCloseFn>,
}

impl fmt::Debug for VlcEglDisplayOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcEglDisplayOps")
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// Module entry-point signature (`vlc_egl_display_open_fn`).
///
/// An implementation must initialize `display.display` to a valid
/// [`EglDisplay`] (not [`EGL_NO_DISPLAY`]), optionally attach `display.ops`
/// and `display.sys`, and return `Ok(())` on success (`VLC_SUCCESS`) or an
/// error on failure.
pub type VlcEglDisplayOpenFn = fn(&mut VlcEglDisplay) -> VlcResult<()>;

/// Descriptor for a registered `"egl display"` provider module.
#[derive(Clone)]
pub struct VlcEglDisplayModule {
    pub name: String,
    pub priority: i32,
    pub open: VlcEglDisplayOpenFn,
}

impl fmt::Debug for VlcEglDisplayModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcEglDisplayModule")
            .field("name", &self.name)
            .field("priority", &self.priority)
            .finish()
    }
}

impl VlcEglDisplayModule {
    /// Creates a new EGL display module descriptor.
    pub fn new(name: impl Into<String>, priority: i32, open: VlcEglDisplayOpenFn) -> Self {
        Self {
            name: name.into(),
            priority,
            open,
        }
    }
}

/// Structure for module `"egl display"`, to open an EGL display guaranteed to
/// be internally refcounted (`struct vlc_egl_display`).
pub struct VlcEglDisplay {
    pub obj: VlcObjectHeader,
    pub display: EglDisplay,
    pub ops: Option<VlcEglDisplayOps>,
    sys: Option<Box<dyn Any + Send + Sync>>,
    closed: bool,
}

impl fmt::Debug for VlcEglDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcEglDisplay")
            .field("obj", &self.obj)
            .field("display", &self.display)
            .field("ops", &self.ops)
            .field("has_sys", &self.sys.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcEglDisplay {
    /// Allocates an uninitialized [`VlcEglDisplay`] with `display = EGL_NO_DISPLAY`
    /// and `ops = None`.
    pub fn new(parent: Option<&VlcObjectHeader>) -> Self {
        Self {
            obj: VlcObjectHeader::with_parent(VLC_EGL_DISPLAY_CAPABILITY, parent),
            display: EGL_NO_DISPLAY,
            ops: None,
            sys: None,
            closed: false,
        }
    }

    /// Probes the provided `"egl display"` `modules` matching `name` (defaulting
    /// to `"any"` when `name` is `None` or empty) in descending priority order.
    pub fn open_with_modules(
        parent: Option<&VlcObjectHeader>,
        name: Option<&str>,
        modules: &[VlcEglDisplayModule],
    ) -> VlcResult<Self> {
        let requested = match name {
            Some(n) if !n.is_empty() => n,
            _ => "any",
        };

        let mut candidates: Vec<(usize, &VlcEglDisplayModule)> = modules
            .iter()
            .enumerate()
            .filter(|(_, m)| requested == "any" || m.name == requested)
            .collect();

        // Sort highest priority first, preserving slice order on equal priorities.
        candidates.sort_by(|(idx_a, a), (idx_b, b)| {
            b.priority.cmp(&a.priority).then_with(|| idx_a.cmp(idx_b))
        });

        for (_, module) in candidates {
            let mut display = Self::new(parent);
            if (module.open)(&mut display).is_ok() {
                if display.display.is_valid() {
                    return Ok(display);
                }
                display.close();
                return Err(VlcError::Generic(format!(
                    "egl display module '{}' returned Ok without setting a valid EGLDisplay",
                    module.name
                )));
            }
            display.close();
        }

        Err(VlcError::NotFound(format!(
            "no '{VLC_EGL_DISPLAY_CAPABILITY}' module matched '{requested}'"
        )))
    }

    /// Attaches typed private module state (`void *sys`).
    pub fn set_sys<T: Any + Send + Sync>(&mut self, sys: T) {
        self.sys = Some(Box::new(sys));
    }

    /// Returns a shared reference to the typed private module state if present
    /// and matching `T`.
    pub fn sys<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.sys.as_deref().and_then(|b| b.downcast_ref::<T>())
    }

    /// Returns a mutable reference to the typed private module state if present
    /// and matching `T`.
    pub fn sys_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.sys.as_deref_mut().and_then(|b| b.downcast_mut::<T>())
    }

    /// Removes and returns the typed private module state if present and
    /// matching `T`.
    pub fn take_sys<T: Any + Send + Sync>(&mut self) -> Option<T> {
        if self.sys.as_deref().is_some_and(|b| b.is::<T>()) {
            self.sys
                .take()
                .and_then(|b| b.downcast::<T>().ok())
                .map(|boxed| *boxed)
        } else {
            None
        }
    }

    /// Clears any attached private module state.
    pub fn clear_sys(&mut self) {
        self.sys = None;
    }

    /// Returns `true` if private module state is currently attached.
    pub fn has_sys(&self) -> bool {
        self.sys.is_some()
    }

    /// Invokes `ops.close` once (if present) and resets `display` and `sys`.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;

        let close_fn = self.ops.and_then(|ops| ops.close);
        if let Some(close) = close_fn {
            close(self);
        }

        self.display = EGL_NO_DISPLAY;
        self.ops = None;
        self.sys = None;
    }
}

impl Drop for VlcEglDisplay {
    fn drop(&mut self) {
        self.close();
    }
}

/// Opens an internally reference-counted EGL display using matching `"egl display"`
/// modules (`vlc_egl_display_New`).
#[allow(non_snake_case)]
pub fn vlc_egl_display_New(
    parent: Option<&VlcObjectHeader>,
    name: Option<&str>,
    modules: &[VlcEglDisplayModule],
) -> VlcResult<VlcEglDisplay> {
    VlcEglDisplay::open_with_modules(parent, name, modules)
}

/// Closes and destroys a [`VlcEglDisplay`] (`vlc_egl_display_Delete`).
#[allow(non_snake_case)]
pub fn vlc_egl_display_Delete(mut display: VlcEglDisplay) {
    display.close();
    drop(display);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct TestSys {
        tag: &'static str,
        close_count: Arc<AtomicUsize>,
    }

    fn close_test_sys(display: &mut VlcEglDisplay) {
        if let Some(sys) = display.sys::<TestSys>() {
            sys.close_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn egl_display_handle_and_defaults() {
        assert_eq!(EGL_NO_DISPLAY.as_raw(), 0);
        assert!(!EGL_NO_DISPLAY.is_valid());

        let valid = EglDisplay::from_raw(0x1234);
        assert!(valid.is_valid());
        assert_eq!(valid.as_raw(), 0x1234);

        let parent = VlcObjectHeader::new("vout_opengl");
        let disp = VlcEglDisplay::new(Some(&parent));
        assert_eq!(disp.display, EGL_NO_DISPLAY);
        assert!(disp.ops.is_none());
        assert!(!disp.has_sys());
        assert_eq!(disp.obj.object_name, VLC_EGL_DISPLAY_CAPABILITY);
        assert_eq!(disp.obj.parent_name.as_deref(), Some("vout_opengl"));
    }

    #[test]
    fn typed_sys_lifecycle() {
        let mut disp = VlcEglDisplay::new(None);
        disp.set_sys(42_u64);
        assert!(disp.has_sys());
        assert_eq!(disp.sys::<u64>(), Some(&42));
        assert_eq!(disp.sys::<i32>(), None);

        if let Some(val) = disp.sys_mut::<u64>() {
            *val = 99;
        }
        assert_eq!(disp.take_sys::<i32>(), None);
        assert_eq!(disp.take_sys::<u64>(), Some(99));
        assert!(!disp.has_sys());
    }

    #[test]
    fn open_with_modules_probes_priority_and_fallback() {
        fn open_fail(_d: &mut VlcEglDisplay) -> VlcResult<()> {
            Err(VlcError::Unsupported("not available".into()))
        }
        fn open_x11(d: &mut VlcEglDisplay) -> VlcResult<()> {
            d.display = EglDisplay::from_raw(100);
            Ok(())
        }
        fn open_wayland(d: &mut VlcEglDisplay) -> VlcResult<()> {
            d.display = EglDisplay::from_raw(200);
            Ok(())
        }

        let modules = [
            VlcEglDisplayModule::new("x11", 10, open_x11),
            VlcEglDisplayModule::new("broken_hi", 100, open_fail),
            VlcEglDisplayModule::new("wayland", 20, open_wayland),
        ];

        // None / "" resolves to "any": skips broken_hi (100), selects wayland (20).
        let disp_any = vlc_egl_display_New(None, None, &modules).unwrap();
        assert_eq!(disp_any.display, EglDisplay::from_raw(200));

        let disp_empty = vlc_egl_display_New(None, Some(""), &modules).unwrap();
        assert_eq!(disp_empty.display, EglDisplay::from_raw(200));

        // Explicit module name selects x11 despite lower priority.
        let disp_x11 = vlc_egl_display_New(None, Some("x11"), &modules).unwrap();
        assert_eq!(disp_x11.display, EglDisplay::from_raw(100));
    }

    #[test]
    fn open_rejects_no_display_invariant_and_unmatched_name() {
        fn open_missing_handle(_d: &mut VlcEglDisplay) -> VlcResult<()> {
            Ok(())
        }
        let modules = [VlcEglDisplayModule::new("bad", 50, open_missing_handle)];

        let err = vlc_egl_display_New(None, Some("bad"), &modules).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let err_missing = vlc_egl_display_New(None, Some("gbm"), &modules).unwrap_err();
        assert!(matches!(err_missing, VlcError::NotFound(_)));
    }

    #[test]
    fn delete_and_drop_invoke_close_once() {
        let close_count = Arc::new(AtomicUsize::new(0));
        let mut disp = VlcEglDisplay::new(None);
        disp.display = EglDisplay::from_raw(0xBEEF);
        disp.ops = Some(VlcEglDisplayOps {
            close: Some(close_test_sys),
        });
        disp.set_sys(TestSys {
            tag: "egl",
            close_count: Arc::clone(&close_count),
        });

        assert_eq!(disp.sys::<TestSys>().map(|s| s.tag), Some("egl"));
        vlc_egl_display_Delete(disp);
        assert_eq!(close_count.load(Ordering::SeqCst), 1);

        // Dropping after an explicit close also must not double-close.
        let close_count2 = Arc::new(AtomicUsize::new(0));
        let mut disp2 = VlcEglDisplay::new(None);
        disp2.display = EglDisplay::from_raw(0xCAFE);
        disp2.ops = Some(VlcEglDisplayOps {
            close: Some(close_test_sys),
        });
        disp2.set_sys(TestSys {
            tag: "egl2",
            close_count: Arc::clone(&close_count2),
        });
        disp2.close();
        assert_eq!(disp2.display, EGL_NO_DISPLAY);
        assert!(!disp2.has_sys());
        drop(disp2);
        assert_eq!(close_count2.load(Ordering::SeqCst), 1);
    }
}
