//! Pure-Rust port of `videolan/vlc` `modules/video_output/drawable_os2.c`
//! ("Legacy monolithic LibVLC video window provider").
//!
//! Upstream copyright & license:
//! - Copyright © 2009 Rémi Denis-Courmont
//! - GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Option label for `"drawable-hwnd"` (`HWND_TEXT`).
pub const HWND_TEXT: &str = "Window handle (HWND)";

/// Long description for `"drawable-hwnd"` (`HWND_LONGTEXT`).
pub const HWND_LONGTEXT: &str =
    "Video will be embedded in this pre-existing window. If zero, a new window will be created.";

/// Configuration variable name holding the pre-existing window handle.
pub const VAR_DRAWABLE_HWND: &str = "drawable-hwnd";

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub option_name: &'static str,
    pub option_default: i64,
    pub option_volatile: bool,
}

/// Static module descriptor for `drawable_os2`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: "Drawable",
    description: "Embedded window video",
    capability: "vout window",
    score: 70,
    shortcut: "embed-hwnd",
    option_name: VAR_DRAWABLE_HWND,
    option_default: 0,
    option_volatile: true,
};

/// Window handle kind (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    /// Native OS/2 / Win32 HWND (`VLC_WINDOW_TYPE_HWND`).
    Hwnd,
}

/// Native window handle payload (`wnd->handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Hwnd(usize),
}

/// Window operation table (`struct vlc_window_operations`).
#[derive(Debug, Copy, Clone)]
pub struct VlcWindowOps {
    pub destroy: fn(&mut VlcWindow) -> VlcResult<()>,
}

/// Default operations table (`ops`) bound by [`open`].
pub const WINDOW_OPS: VlcWindowOps = VlcWindowOps { destroy: close };

/// Pure-Rust representation of `vlc_window_t` for the drawable provider.
#[derive(Debug, Clone, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
    pub ops: Option<VlcWindowOps>,
    pub sys: usize,
    vars: HashMap<String, VlcValue>,
    warnings: Vec<String>,
}

impl VlcWindow {
    /// Creates a new uninitialized `VlcWindow`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new `VlcWindow` with `"drawable-hwnd"` pre-populated.
    pub fn with_hwnd(hwnd: usize) -> Self {
        let mut wnd = Self::new();
        wnd.set_var(VAR_DRAWABLE_HWND, VlcValue::Int(hwnd as i64));
        wnd
    }

    /// Sets a window variable (e.g., `"drawable-hwnd"`).
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads an inherited integer variable (`var_InheritInteger`), defaulting to `0`.
    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// Returns recorded warning messages (e.g., busy HWND notices).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

/// Thread-safe list of busy drawables (`serializer` + `used` in upstream C),
/// preventing overlapping video tracks on the same HWND.
#[derive(Debug)]
pub struct DrawableRegistry {
    used: Mutex<Vec<usize>>,
}

impl DrawableRegistry {
    /// Creates an empty drawable registry.
    pub const fn new() -> Self {
        Self {
            used: Mutex::new(Vec::new()),
        }
    }

    fn lock_used(&self) -> std::sync::MutexGuard<'_, Vec<usize>> {
        self.used.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Marks `val` as busy if non-zero and not already registered.
    pub fn acquire(&self, val: usize) -> VlcResult<()> {
        if val == 0 {
            return Err(VlcError::Generic("drawable-hwnd is zero".to_string()));
        }

        let mut used = self.lock_used();
        if used.contains(&val) {
            return Err(VlcError::Generic(format!("HWND 0x{val:X} is busy")));
        }
        used.push(val);
        Ok(())
    }

    /// Removes `val` from the list of busy drawables (`RemoveDrawable`).
    pub fn release(&self, val: usize) -> VlcResult<()> {
        if val == 0 {
            return Err(VlcError::InvalidArg("cannot release zero HWND".to_string()));
        }

        let mut used = self.lock_used();
        let Some(pos) = used.iter().position(|&entry| entry == val) else {
            return Err(VlcError::NotFound(format!("HWND 0x{val:X} is not active")));
        };
        used.remove(pos);
        if used.is_empty() {
            used.shrink_to_fit();
        }
        Ok(())
    }

    /// Returns `true` if `val` is currently in the busy list.
    pub fn is_busy(&self, val: usize) -> bool {
        self.lock_used().contains(&val)
    }

    /// Returns the number of currently active drawables.
    pub fn busy_count(&self) -> usize {
        self.lock_used().len()
    }
}

impl Default for DrawableRegistry {
    fn default() -> Self {
        Self::new()
    }
}

static SERIALIZER: DrawableRegistry = DrawableRegistry::new();

/// Returns a reference to the process-wide drawable registry (`serializer`).
pub fn global_registry() -> &'static DrawableRegistry {
    &SERIALIZER
}

/// Removes a drawable handle from the global busy list (`RemoveDrawable`).
pub fn remove_drawable(val: usize) -> VlcResult<()> {
    SERIALIZER.release(val)
}

/// Opens the embedded drawable window using the global registry (`Open`).
pub fn open(wnd: &mut VlcWindow) -> VlcResult<()> {
    open_in(wnd, &SERIALIZER)
}

/// Opens the embedded drawable window against an explicit [`DrawableRegistry`].
pub fn open_in(wnd: &mut VlcWindow, registry: &DrawableRegistry) -> VlcResult<()> {
    let raw = wnd.var_inherit_integer(VAR_DRAWABLE_HWND);
    let val = raw as usize;
    if val == 0 {
        return Err(VlcError::Generic("drawable-hwnd is zero".to_string()));
    }

    if let Err(err) = registry.acquire(val) {
        wnd.warnings.push(format!("HWND 0x{val:X} is busy"));
        return Err(err);
    }

    wnd.window_type = VlcWindowType::Hwnd;
    wnd.handle = VlcWindowHandle::Hwnd(val);
    wnd.ops = Some(WINDOW_OPS);
    wnd.sys = val;
    Ok(())
}

/// Releases the drawable window from the global registry (`Close`).
pub fn close(wnd: &mut VlcWindow) -> VlcResult<()> {
    close_in(wnd, &SERIALIZER)
}

/// Releases the drawable window from an explicit [`DrawableRegistry`].
pub fn close_in(wnd: &mut VlcWindow, registry: &DrawableRegistry) -> VlcResult<()> {
    let val = wnd.sys;
    wnd.sys = 0;
    wnd.handle = VlcWindowHandle::None;
    wnd.window_type = VlcWindowType::Unknown;
    wnd.ops = None;
    registry.release(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_matches_upstream() {
        assert_eq!(HWND_TEXT, "Window handle (HWND)");
        assert!(HWND_LONGTEXT.contains("pre-existing window"));
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Drawable");
        assert_eq!(MODULE_DESCRIPTOR.description, "Embedded window video");
        assert_eq!(MODULE_DESCRIPTOR.capability, "vout window");
        assert_eq!(MODULE_DESCRIPTOR.score, 70);
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "embed-hwnd");
        assert_eq!(MODULE_DESCRIPTOR.option_name, "drawable-hwnd");
        assert_eq!(MODULE_DESCRIPTOR.option_default, 0);
        assert!(MODULE_DESCRIPTOR.option_volatile);
    }

    #[test]
    fn open_rejects_zero_hwnd() {
        let reg = DrawableRegistry::new();
        let mut wnd = VlcWindow::new();
        let err = open_in(&mut wnd, &reg).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(wnd.sys, 0);
        assert_eq!(wnd.window_type, VlcWindowType::Unknown);
        assert_eq!(reg.busy_count(), 0);
    }

    #[test]
    fn open_close_and_busy_collision() {
        let reg = DrawableRegistry::new();
        let hwnd = 0x1234_ABCDusize;

        let mut wnd1 = VlcWindow::with_hwnd(hwnd);
        open_in(&mut wnd1, &reg).expect("first open must succeed");
        assert_eq!(wnd1.window_type, VlcWindowType::Hwnd);
        assert_eq!(wnd1.handle, VlcWindowHandle::Hwnd(hwnd));
        assert_eq!(wnd1.sys, hwnd);
        assert!(wnd1.ops.is_some());
        assert!(reg.is_busy(hwnd));

        let mut wnd2 = VlcWindow::with_hwnd(hwnd);
        let err = open_in(&mut wnd2, &reg).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(wnd2.warnings(), &["HWND 0x1234ABCD is busy"]);
        assert_eq!(wnd2.sys, 0);

        close_in(&mut wnd1, &reg).expect("close must release hwnd");
        assert!(!reg.is_busy(hwnd));
        assert_eq!(reg.busy_count(), 0);
        assert_eq!(wnd1.handle, VlcWindowHandle::None);

        open_in(&mut wnd2, &reg).expect("reopen after close must succeed");
        close_in(&mut wnd2, &reg).expect("second close must succeed");
        assert_eq!(reg.busy_count(), 0);
    }

    #[test]
    fn global_open_and_destroy_op_roundtrip() {
        let hwnd1 = 0xCAFE_0001usize;
        let hwnd2 = 0xCAFE_0002usize;

        let mut w1 = VlcWindow::with_hwnd(hwnd1);
        let mut w2 = VlcWindow::with_hwnd(hwnd2);
        open(&mut w1).expect("open w1");
        open(&mut w2).expect("open w2");
        assert!(global_registry().is_busy(hwnd1));
        assert!(global_registry().is_busy(hwnd2));

        let destroy = w1.ops.expect("ops set").destroy;
        destroy(&mut w1).expect("destroy w1");
        assert!(!global_registry().is_busy(hwnd1));
        assert!(global_registry().is_busy(hwnd2));

        close(&mut w2).expect("close w2");
        assert!(!global_registry().is_busy(hwnd2));
    }
}
