//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/common.c`
//! (with paired interface types from `modules/video_output/win32/common.h` and `events.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/win32/common.c`
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>, Martell Malone <martellmalone@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! This module contains the safe-Rust equivalent of the Windows video output
//! common window lifecycle helpers (`CommonWindowInit`, `CommonVideoHWND`,
//! `CommonWindowClean`, and `CommonDisplaySizeChanged`).

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Video alignment constants mirroring `VLC_VIDEO_ALIGN_*` in `vlc_vout_display.h`.
pub const VLC_VIDEO_ALIGN_CENTER: i8 = 0;
pub const VLC_VIDEO_ALIGN_LEFT: i8 = 1;
pub const VLC_VIDEO_ALIGN_RIGHT: i8 = 2;
pub const VLC_VIDEO_ALIGN_TOP: i8 = 1;
pub const VLC_VIDEO_ALIGN_BOTTOM: i8 = 2;

/// Opaque Win32 window handle (`HWND`) represented safely without raw pointers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle (`NULL`).
    pub const NULL: Self = Self(0);

    /// Returns `true` if this handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Win32 `RECT` representation (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WinRect {
    /// Constructs a new `WinRect`.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    /// Equivalent to `RECTWidth(r)` in `modules/video_output/win32/common.h`.
    pub const fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// Equivalent to `RECTHeight(r)` in `modules/video_output/win32/common.h`.
    pub const fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

/// Video alignment within the display (`vlc_video_align_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoAlign {
    pub horizontal: i8,
    pub vertical: i8,
}

/// Video automatic scale fitting (`enum vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoFitting {
    #[default]
    None,
    Smaller,
    Larger,
    Width,
    Height,
}

/// Area used to position subpictures (`enum vlc_subpicture_area`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcSubpictureArea {
    #[default]
    Video,
    Window,
    VideoCrop,
}

/// Display placement and zoom configuration (`struct vout_display_placement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub align: VlcVideoAlign,
    pub fitting: VlcVideoFitting,
    pub zoom: VlcRational,
    pub full_fill: VlcSubpictureArea,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            align: VlcVideoAlign::default(),
            fitting: VlcVideoFitting::None,
            zoom: VlcRational::new(1, 1),
            full_fill: VlcSubpictureArea::Video,
        }
    }
}

/// Spherical/360° viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Host window descriptor (`vlc_window_t`) passed via `vout_display_cfg_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub hwnd: Hwnd,
    pub width: u32,
    pub height: u32,
    pub title: String,
}

impl VlcWindow {
    /// Creates a new window descriptor for a given native handle and dimensions.
    pub fn new(hwnd: Hwnd, width: u32, height: u32) -> Self {
        Self {
            hwnd,
            width,
            height,
            title: String::new(),
        }
    }
}

/// Callback invoked when projection gestures move the viewpoint (`vout_display_owner_t`).
pub type ViewpointMovedCallback = Arc<dyn Fn(&VlcViewpoint) + Send + Sync>;

/// Owner callbacks for a video output display (`struct vout_display_owner_t`).
#[derive(Clone, Default)]
pub struct VoutDisplayOwner {
    pub viewpoint_moved: Option<ViewpointMovedCallback>,
}

impl VoutDisplayOwner {
    /// Creates an owner without callbacks.
    pub fn empty() -> Self {
        Self { viewpoint_moved: None }
    }

    /// Creates an owner with a `viewpoint_moved` callback.
    pub fn with_viewpoint_moved<F>(cb: F) -> Self
    where
        F: Fn(&VlcViewpoint) + Send + Sync + 'static,
    {
        Self {
            viewpoint_moved: Some(Arc::new(cb)),
        }
    }

    /// Forwards a viewpoint update if a callback is registered.
    pub fn notify_viewpoint_moved(&self, vp: &VlcViewpoint) {
        if let Some(cb) = &self.viewpoint_moved {
            cb(vp);
        }
    }
}

impl fmt::Debug for VoutDisplayOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoutDisplayOwner")
            .field("has_viewpoint_moved", &self.viewpoint_moved.is_some())
            .finish()
    }
}

/// Video output display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutDisplayCfg {
    pub window: Option<VlcWindow>,
    pub display: VoutDisplayPlacement,
}

/// Video output display context (`vout_display_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutDisplay {
    pub object_name: String,
    pub cfg: VoutDisplayCfg,
    pub owner: VoutDisplayOwner,
}

impl VoutDisplay {
    /// Creates a new `VoutDisplay` with the given object name, configuration, and owner.
    pub fn new(
        object_name: impl Into<String>,
        cfg: VoutDisplayCfg,
        owner: VoutDisplayOwner,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            cfg,
            owner,
        }
    }
}

/// Managed Win32 video event thread state (`struct event_thread_t`).
#[derive(Debug, Clone)]
pub struct EventThread {
    object_name: String,
    parent_window: VlcWindow,
    video_hwnd: Hwnd,
    display: VoutDisplayPlacement,
    owner: Option<VoutDisplayOwner>,
    size_updates: u64,
    active: bool,
}

impl EventThread {
    /// Mirrors `EventThreadCreate(VLC_OBJECT(vd), window, display, owner)`.
    ///
    /// Fails if the parent window has a null `HWND` or zero-sized unusable state
    /// cannot bind a child video window handle.
    pub fn create(
        object_name: &str,
        parent_window: &VlcWindow,
        display: &VoutDisplayPlacement,
        owner: Option<&VoutDisplayOwner>,
    ) -> VlcResult<Self> {
        if parent_window.hwnd.is_null() {
            return Err(VlcError::Generic(
                "cannot create Win32 event thread for null parent HWND".to_string(),
            ));
        }

        // Derive a distinct non-null child video HWND deterministically from the
        // parent handle while ensuring it never collides with Hwnd::NULL.
        let child_raw = parent_window.hwnd.0.wrapping_add(1).max(1);
        let video_hwnd = Hwnd(child_raw);

        Ok(Self {
            object_name: object_name.to_string(),
            parent_window: parent_window.clone(),
            video_hwnd,
            display: *display,
            owner: owner.cloned(),
            size_updates: 0,
            active: true,
        })
    }

    /// Mirrors `EventThreadVideoHWND(event)`.
    pub const fn video_hwnd(&self) -> Hwnd {
        self.video_hwnd
    }

    /// Mirrors `EventThreadUpdateSize(event)`.
    pub fn update_size(&mut self) {
        if self.active {
            self.size_updates = self.size_updates.saturating_add(1);
        }
    }

    /// Mirrors `EventThreadDestroy(event)`.
    pub fn destroy(mut self) {
        self.active = false;
        self.owner = None;
    }

    /// Returns the object name associated with this event thread.
    pub fn object_name(&self) -> &str {
        &self.object_name
    }

    /// Returns the parent window descriptor.
    pub const fn parent_window(&self) -> &VlcWindow {
        &self.parent_window
    }

    /// Returns the current display placement configuration.
    pub const fn display(&self) -> &VoutDisplayPlacement {
        &self.display
    }

    /// Returns the owner callbacks if `projection_gestures` was enabled.
    pub const fn owner(&self) -> Option<&VoutDisplayOwner> {
        self.owner.as_ref()
    }

    /// Returns the number of size update notifications processed.
    pub const fn size_updates(&self) -> u64 {
        self.size_updates
    }

    /// Returns `true` if the event thread is still active.
    pub const fn is_active(&self) -> bool {
        self.active
    }
}

/// Initializes the common Win32 video window and event thread.
///
/// Mirrors `CommonWindowInit(vout_display_t *vd, struct event_thread_t **event, bool projection_gestures)`:
/// 1. Resets `*event` to `None`.
/// 2. Returns `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) if `vd.cfg.window` is `None`.
/// 3. Creates the `EventThread`, passing `&vd.owner` only when `projection_gestures` is `true`.
/// 4. Stores the created `EventThread` in `*event` and returns `Ok(())` (`VLC_SUCCESS`),
///    or leaves `*event = None` and returns `Err(VlcError::Generic(_))` on failure.
pub fn common_window_init(
    vd: &VoutDisplay,
    event: &mut Option<EventThread>,
    projection_gestures: bool,
) -> VlcResult<()> {
    *event = None;

    let Some(window) = vd.cfg.window.as_ref() else {
        return Err(VlcError::Generic(
            "vout display configuration has no window".to_string(),
        ));
    };

    let owner = if projection_gestures {
        Some(&vd.owner)
    } else {
        None
    };

    let created = EventThread::create(&vd.object_name, window, &vd.cfg.display, owner)?;
    *event = Some(created);
    Ok(())
}

/// Returns the video `HWND` managed by the event thread.
///
/// Mirrors `CommonVideoHWND(const struct event_thread_t *event)`.
pub fn common_video_hwnd(event: Option<&EventThread>) -> Hwnd {
    match event {
        Some(ev) => ev.video_hwnd(),
        None => Hwnd::NULL,
    }
}

/// Cleans up and destroys the common Win32 event thread if present.
///
/// Mirrors `CommonWindowClean(struct event_thread_t *event)`.
pub fn common_window_clean(event: &mut Option<EventThread>) {
    if let Some(ev) = event.take() {
        ev.destroy();
    }
}

/// Notifies the event thread that the display dimensions changed.
///
/// Mirrors `CommonDisplaySizeChanged(struct event_thread_t *event)`.
pub fn common_display_size_changed(event: Option<&mut EventThread>) {
    if let Some(ev) = event {
        ev.update_size();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn make_display(window: Option<VlcWindow>) -> VoutDisplay {
        let cfg = VoutDisplayCfg {
            window,
            display: VoutDisplayPlacement {
                width: 1920,
                height: 1080,
                ..VoutDisplayPlacement::default()
            },
        };
        VoutDisplay::new("direct3d11", cfg, VoutDisplayOwner::empty())
    }

    #[test]
    fn init_fails_and_clears_event_when_window_is_none() {
        let valid_vd = make_display(Some(VlcWindow::new(Hwnd(0x1000), 1280, 720)));
        let mut event = None;
        assert!(common_window_init(&valid_vd, &mut event, false).is_ok());
        assert!(event.is_some());

        let missing_window_vd = make_display(None);
        let res = common_window_init(&missing_window_vd, &mut event, false);
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(event.is_none());
    }

    #[test]
    fn init_fails_when_window_hwnd_is_null() {
        let vd = make_display(Some(VlcWindow::new(Hwnd::NULL, 640, 480)));
        let mut event = None;
        let res = common_window_init(&vd, &mut event, true);
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(event.is_none());
        assert_eq!(common_video_hwnd(event.as_ref()), Hwnd::NULL);
    }

    #[test]
    fn init_hwnd_projection_gestures_and_clean_lifecycle() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = Arc::clone(&calls);

        let owner = VoutDisplayOwner::with_viewpoint_moved(move |_vp| {
            calls_clone.fetch_add(1, Ordering::SeqCst);
        });
        let cfg = VoutDisplayCfg {
            window: Some(VlcWindow::new(Hwnd(0x2000), 1920, 1080)),
            display: VoutDisplayPlacement {
                width: 1920,
                height: 1080,
                ..VoutDisplayPlacement::default()
            },
        };
        let vd = VoutDisplay::new("glwin32", cfg, owner);

        let mut event = None;
        common_window_init(&vd, &mut event, false).expect("init without gestures");
        assert!(event.as_ref().unwrap().owner().is_none());
        assert!(!common_video_hwnd(event.as_ref()).is_null());

        common_window_clean(&mut event);
        assert!(event.is_none());
        assert_eq!(common_video_hwnd(event.as_ref()), Hwnd::NULL);

        common_window_init(&vd, &mut event, true).expect("init with gestures");
        let ev = event.as_ref().unwrap();
        assert!(ev.is_active());
        assert_eq!(ev.display().width, 1920);
        assert_eq!(ev.display().height, 1080);
        ev.owner()
            .expect("owner must be attached when projection_gestures is true")
            .notify_viewpoint_moved(&VlcViewpoint {
                yaw: 15.0,
                pitch: -5.0,
                roll: 0.0,
                fov: 80.0,
            });
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        common_window_clean(&mut event);
        assert!(event.is_none());
    }

    #[test]
    fn display_size_changed_handles_none_and_updates_active_event() {
        common_display_size_changed(None);

        let vd = make_display(Some(VlcWindow::new(Hwnd(0x4000), 800, 600)));
        let mut event = None;
        common_window_init(&vd, &mut event, false).expect("init");
        assert_eq!(event.as_ref().unwrap().size_updates(), 0);

        common_display_size_changed(event.as_mut());
        common_display_size_changed(event.as_mut());
        assert_eq!(event.as_ref().unwrap().size_updates(), 2);

        let rect = WinRect::new(10, 20, 1290, 740);
        assert_eq!(rect.width(), 1280);
        assert_eq!(rect.height(), 720);
    }
}
