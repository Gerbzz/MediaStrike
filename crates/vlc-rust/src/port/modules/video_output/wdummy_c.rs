//! Pure-Rust port of `videolan/vlc` `modules/video_output/wdummy.c`.
//!
//! Upstream file: `modules/video_output/wdummy.c` ("Dummy video window provider for legacy video plugins")
//! Copyright © 2009, 2018 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later version.

use crate::prelude::*;

/// Upstream module short name (`set_shortname(N_("Dummy window"))`).
pub const MODULE_SHORTNAME: &str = "Dummy window";

/// Upstream module description (`set_description(N_("Dummy window"))`).
pub const MODULE_DESCRIPTION: &str = "Dummy window";

/// Upstream module capability (`set_capability("vout window", 1)`).
pub const MODULE_CAPABILITY: &str = "vout window";

/// Upstream module capability priority score.
pub const MODULE_SCORE: i32 = 1;

/// Upstream module shortcuts (`add_shortcut("dummy")`).
pub const MODULE_SHORTCUTS: &[&str] = &["dummy"];

/// Upstream module subcategory identifier (`SUBCAT_VIDEO_VOUT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModuleSubcategory {
    VideoVout,
}

/// Static descriptor mirroring the `vlc_module_begin()` / `vlc_module_end()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: ModuleSubcategory,
    pub capability: &'static str,
    pub score: i32,
    pub shortcuts: &'static [&'static str],
}

/// Module descriptor instance for `wdummy`.
pub const MODULE_DESCRIPTOR: VlcModuleDescriptor = VlcModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: ModuleSubcategory::VideoVout,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcuts: MODULE_SHORTCUTS,
};

/// Window handle type (`enum vlc_window_type` from `vlc_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    /// Dummy window (not an actual window).
    #[default]
    Dummy,
    /// X11 window.
    Xid,
    /// Win32 or OS/2 window.
    Hwnd,
    /// macOS/iOS view.
    NsObject,
    /// Android native window.
    AndroidNative,
    /// Wayland surface.
    Wayland,
    /// Win32 DirectComposition.
    Dcomp,
    /// DRM KMS CRTC.
    Kms,
    /// MMAL window.
    Mmal,
}

/// Window stacking state (`enum vlc_window_state` from `vlc_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowState {
    #[default]
    Normal,
    Above,
    Below,
}

/// Desired window configuration (`vlc_window_cfg_t` from `vlc_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl VlcWindowCfg {
    /// Creates a windowed configuration with the given pixel dimensions.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            x: 0,
            y: 0,
            width,
            height,
        }
    }
}

/// Owner event callbacks (`struct vlc_window_callbacks` from `vlc_window.h`).
pub trait VlcWindowCallbacks {
    /// Invoked when the window reports a pixel size (`vlc_window_callbacks::resized`).
    fn resized(&mut self, width: u32, height: u32);

    /// Invoked when the window is requested to close (`vlc_window_callbacks::closed`).
    fn closed(&mut self) {}

    /// Invoked when the window state changes (`vlc_window_callbacks::state_changed`).
    fn state_changed(&mut self, _state: VlcWindowState) {}

    /// Invoked when the window transitions to windowed mode.
    fn windowed(&mut self) {}

    /// Invoked when the window transitions to fullscreen mode.
    fn fullscreened(&mut self, _output_id: Option<&str>) {}
}

/// Window provider operations table (`struct vlc_window_operations` from `vlc_window.h`).
pub trait VlcWindowOperations: Sync {
    /// Enables the window with the requested configuration.
    fn enable(&self, wnd: &mut VlcWindow, cfg: &VlcWindowCfg) -> VlcResult<()>;

    /// Disables the window.
    fn disable(&self, _wnd: &mut VlcWindow) {}

    /// Requests a window resize to `(width, height)` pixels.
    fn resize(&self, wnd: &mut VlcWindow, width: u32, height: u32);

    /// Destroys the window and releases associated resources.
    fn destroy(&self, _wnd: &mut VlcWindow) {}

    /// Requests a window stacking state change.
    fn set_state(&self, _wnd: &mut VlcWindow, _state: VlcWindowState) {}

    /// Requests exit from fullscreen mode.
    fn unset_fullscreen(&self, _wnd: &mut VlcWindow) {}

    /// Requests entry into fullscreen mode on an optional output identifier.
    fn set_fullscreen(&self, _wnd: &mut VlcWindow, _id: Option<&str>) {}

    /// Requests a new window title.
    fn set_title(&self, _wnd: &mut VlcWindow, _title: &str) {}
}

/// Operations implementation for the dummy window (`static const struct vlc_window_operations ops`).
#[derive(Debug, Copy, Clone, Default)]
pub struct DummyWindowOps;

/// Static operations table instance assigned by [`open`].
pub static DUMMY_OPS: DummyWindowOps = DummyWindowOps;

impl VlcWindowOperations for DummyWindowOps {
    fn enable(&self, wnd: &mut VlcWindow, cfg: &VlcWindowCfg) -> VlcResult<()> {
        enable(wnd, cfg)
    }

    fn resize(&self, wnd: &mut VlcWindow, width: u32, height: u32) {
        resize(wnd, width, height);
    }
}

/// Abstract window object (`vlc_window_t` from `vlc_window.h`).
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub ops: Option<&'static dyn VlcWindowOperations>,
    pub enabled: bool,
    pub last_reported_size: Option<(u32, u32)>,
    callbacks: Option<Box<dyn VlcWindowCallbacks + Send>>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcWindow {
    /// Creates an uninitialized window handle with no callbacks or operations attached.
    pub fn new() -> Self {
        Self {
            window_type: VlcWindowType::Dummy,
            ops: None,
            enabled: false,
            last_reported_size: None,
            callbacks: None,
        }
    }

    /// Creates a window handle wired to the given owner callbacks.
    pub fn with_callbacks(callbacks: Box<dyn VlcWindowCallbacks + Send>) -> Self {
        Self {
            window_type: VlcWindowType::Dummy,
            ops: None,
            enabled: false,
            last_reported_size: None,
            callbacks: Some(callbacks),
        }
    }

    /// Installs or replaces the owner callbacks.
    pub fn set_callbacks(&mut self, callbacks: Box<dyn VlcWindowCallbacks + Send>) {
        self.callbacks = Some(callbacks);
    }

    /// Reports the current window size to the owner (`vlc_window_ReportSize`).
    pub fn report_size(&mut self, width: u32, height: u32) {
        self.last_reported_size = Some((width, height));
        if let Some(cb) = self.callbacks.as_mut() {
            cb.resized(width, height);
        }
    }

    /// Enables the window via its installed `ops` table.
    pub fn enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        let Some(ops) = self.ops else {
            return Err(VlcError::Unsupported(
                "window operations not initialized".to_string(),
            ));
        };
        ops.enable(self, cfg)?;
        self.enabled = true;
        Ok(())
    }

    /// Requests a resize via the installed `ops` table.
    pub fn resize(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let Some(ops) = self.ops else {
            return Err(VlcError::Unsupported(
                "window operations not initialized".to_string(),
            ));
        };
        ops.resize(self, width, height);
        Ok(())
    }

    /// Disables the window via its installed `ops` table.
    pub fn disable(&mut self) {
        if let Some(ops) = self.ops {
            ops.disable(self);
        }
        self.enabled = false;
    }
}

/// Reports the current window size (`vlc_window_ReportSize`).
pub fn vlc_window_report_size(wnd: &mut VlcWindow, width: u32, height: u32) {
    wnd.report_size(width, height);
}

/// Dummy window `Enable` callback (`Enable(vlc_window_t *wnd, const vlc_window_cfg_t *cfg)`).
///
/// Immediately reports `cfg.width` and `cfg.height` back to the window owner and returns `Ok(())`.
pub fn enable(wnd: &mut VlcWindow, cfg: &VlcWindowCfg) -> VlcResult<()> {
    vlc_window_report_size(wnd, cfg.width, cfg.height);
    Ok(())
}

/// Dummy window `resize` callback (`vlc_window_ReportSize`).
pub fn resize(wnd: &mut VlcWindow, width: u32, height: u32) {
    vlc_window_report_size(wnd, width, height);
}

/// Module probe / open entry point (`Open(vlc_window_t *wnd)`).
///
/// Configures `wnd` as `VlcWindowType::Dummy` and attaches [`DUMMY_OPS`].
pub fn open(wnd: &mut VlcWindow) -> VlcResult<()> {
    wnd.window_type = VlcWindowType::Dummy;
    wnd.ops = Some(&DUMMY_OPS);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct RecordingCallbacks {
        sizes: Arc<Mutex<Vec<(u32, u32)>>>,
    }

    impl VlcWindowCallbacks for RecordingCallbacks {
        fn resized(&mut self, width: u32, height: u32) {
            if let Ok(mut guard) = self.sizes.lock() {
                guard.push((width, height));
            }
        }
    }

    #[test]
    fn open_sets_dummy_type_and_ops() {
        let mut wnd = VlcWindow {
            window_type: VlcWindowType::Xid,
            ..VlcWindow::new()
        };
        assert!(wnd.ops.is_none());

        open(&mut wnd).expect("dummy window open should succeed");
        assert_eq!(wnd.window_type, VlcWindowType::Dummy);
        assert!(wnd.ops.is_some());
    }

    #[test]
    fn enable_and_resize_report_dimensions_to_owner() {
        let sizes = Arc::new(Mutex::new(Vec::new()));
        let mut wnd = VlcWindow::with_callbacks(Box::new(RecordingCallbacks {
            sizes: Arc::clone(&sizes),
        }));

        open(&mut wnd).expect("open should succeed");
        let cfg = VlcWindowCfg::new(1920, 1080);
        wnd.enable(&cfg).expect("enable should succeed");
        assert!(wnd.enabled);
        assert_eq!(wnd.last_reported_size, Some((1920, 1080)));

        wnd.resize(1280, 720).expect("resize should succeed");
        assert_eq!(wnd.last_reported_size, Some((1280, 720)));

        let recorded = sizes.lock().expect("mutex should not be poisoned").clone();
        assert_eq!(recorded, vec![(1920, 1080), (1280, 720)]);
    }

    #[test]
    fn module_descriptor_matches_upstream_metadata() {
        assert_eq!(MODULE_DESCRIPTOR.shortname, "Dummy window");
        assert_eq!(MODULE_DESCRIPTOR.description, "Dummy window");
        assert_eq!(MODULE_DESCRIPTOR.subcategory, ModuleSubcategory::VideoVout);
        assert_eq!(MODULE_DESCRIPTOR.capability, "vout window");
        assert_eq!(MODULE_DESCRIPTOR.score, 1);
        assert_eq!(MODULE_DESCRIPTOR.shortcuts, &["dummy"]);
    }

    #[test]
    fn operations_fail_cleanly_before_open() {
        let mut wnd = VlcWindow::new();
        let cfg = VlcWindowCfg::new(640, 480);

        assert!(matches!(wnd.enable(&cfg), Err(VlcError::Unsupported(_))));
        assert!(matches!(wnd.resize(800, 600), Err(VlcError::Unsupported(_))));
    }
}
