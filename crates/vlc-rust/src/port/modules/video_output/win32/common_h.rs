//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/common.h`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/win32/common.h`
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin, Damien Fouilleul, Martell Malone
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Windows video output common window and geometry declarations.

#[allow(unused_imports)]
use crate::prelude::*;

/// Opaque Win32 window handle (`HWND`) represented safely without raw pointers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle (`NULL` / `0`).
    pub const NULL: Self = Self(0);

    /// Creates a handle wrapper from a non-zero or zero raw identifier.
    pub const fn new(raw: usize) -> Self {
        Self(raw)
    }

    /// Returns `true` if this handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Pure-Rust representation of Win32 `RECT` (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WinRect {
    /// Constructs a `WinRect` from its bounding coordinates.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Returns the width (`right - left`), mirroring `RECTWidth(r)`.
    pub const fn width(&self) -> i32 {
        rect_width(self)
    }

    /// Returns the height (`bottom - top`), mirroring `RECTHeight(r)`.
    pub const fn height(&self) -> i32 {
        rect_height(self)
    }

    /// Returns `true` if the rectangle has non-positive width or height.
    pub const fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }
}

/// Computes `right - left` as `i32` (`LONG`), mirroring `RECTWidth(r)`.
#[inline]
pub const fn rect_width(r: &WinRect) -> i32 {
    r.right.wrapping_sub(r.left)
}

/// Computes `bottom - top` as `i32` (`LONG`), mirroring `RECTHeight(r)`.
#[inline]
pub const fn rect_height(r: &WinRect) -> i32 {
    r.bottom.wrapping_sub(r.top)
}

/// Compatibility alias for the C macro `RECTWidth(r)`.
#[inline]
#[allow(non_snake_case)]
pub const fn RECTWidth(r: &WinRect) -> i32 {
    rect_width(r)
}

/// Compatibility alias for the C macro `RECTHeight(r)`.
#[inline]
#[allow(non_snake_case)]
pub const fn RECTHeight(r: &WinRect) -> i32 {
    rect_height(r)
}

/// Video output display configuration subset mirroring `vout_display_cfg_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub window: Option<Hwnd>,
    pub display_width: u32,
    pub display_height: u32,
    pub is_display_filled: bool,
    pub sar: VlcRational,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window: None,
            display_width: 0,
            display_height: 0,
            is_display_filled: true,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Video output display descriptor subset mirroring `vout_display_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoutDisplay {
    pub cfg: VoutDisplayCfg,
    pub has_owner: bool,
    pub title: String,
}

impl VoutDisplay {
    /// Creates a new `VoutDisplay` descriptor with the supplied configuration.
    pub fn new(cfg: VoutDisplayCfg) -> Self {
        Self {
            cfg,
            has_owner: false,
            title: String::new(),
        }
    }
}

/// Win32 video output event thread state (`struct event_thread_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EventThread {
    parent_window: Hwnd,
    video_hwnd: Hwnd,
    display_rect: WinRect,
    projection_gestures: bool,
    size_change_count: u64,
    active: bool,
}

impl EventThread {
    /// Returns the parent window handle associated with this event thread.
    pub const fn parent_window(&self) -> Hwnd {
        self.parent_window
    }

    /// Returns the managed video child window handle.
    pub const fn video_hwnd(&self) -> Hwnd {
        self.video_hwnd
    }

    /// Returns the tracked display rectangle.
    pub const fn display_rect(&self) -> WinRect {
        self.display_rect
    }

    /// Returns whether projection gestures were enabled on initialization.
    pub const fn projection_gestures(&self) -> bool {
        self.projection_gestures
    }

    /// Returns the number of display size change notifications received.
    pub const fn size_change_count(&self) -> u64 {
        self.size_change_count
    }

    /// Returns `true` while the event thread is active.
    pub const fn is_active(&self) -> bool {
        self.active
    }
}

/// Initializes the Win32 common video output window and event thread (`CommonWindowInit`).
///
/// Fails with `VlcError::Generic` if `vd.cfg.window` is missing or null.
pub fn common_window_init(
    vd: &VoutDisplay,
    projection_gestures: bool,
) -> VlcResult<EventThread> {
    let parent_window = match vd.cfg.window {
        Some(hwnd) if !hwnd.is_null() => hwnd,
        _ => {
            return Err(VlcError::Generic(
                "cannot initialize common window without a valid parent HWND".to_string(),
            ));
        }
    };

    let child_raw = if parent_window.0 == usize::MAX {
        1
    } else {
        parent_window.0 + 1
    };
    let right = i32::try_from(vd.cfg.display_width).unwrap_or(i32::MAX);
    let bottom = i32::try_from(vd.cfg.display_height).unwrap_or(i32::MAX);

    Ok(EventThread {
        parent_window,
        video_hwnd: Hwnd::new(child_raw),
        display_rect: WinRect::new(0, 0, right, bottom),
        projection_gestures,
        size_change_count: 0,
        active: true,
    })
}

/// Cleans up and releases an initialized `EventThread` (`CommonWindowClean`).
pub fn common_window_clean(event: Option<EventThread>) {
    if let Some(mut ev) = event {
        ev.active = false;
        ev.video_hwnd = Hwnd::NULL;
    }
}

/// Returns the video `Hwnd` owned by the event thread, or `Hwnd::NULL` (`CommonVideoHWND`).
pub fn common_video_hwnd(event: Option<&EventThread>) -> Hwnd {
    event.map_or(Hwnd::NULL, |ev| ev.video_hwnd())
}

/// Notifies the event thread that the display size has changed (`CommonDisplaySizeChanged`).
pub fn common_display_size_changed(event: Option<&mut EventThread>) {
    if let Some(ev) = event {
        if ev.active {
            ev.size_change_count = ev.size_change_count.saturating_add(1);
        }
    }
}

/// Compatibility alias for C `CommonWindowInit`.
#[allow(non_snake_case)]
pub fn CommonWindowInit(
    vd: &VoutDisplay,
    event: &mut Option<EventThread>,
    projection_gestures: bool,
) -> VlcResult<()> {
    *event = None;
    let initialized = common_window_init(vd, projection_gestures)?;
    *event = Some(initialized);
    Ok(())
}

/// Compatibility alias for C `CommonWindowClean`.
#[allow(non_snake_case)]
pub fn CommonWindowClean(event: Option<EventThread>) {
    common_window_clean(event);
}

/// Compatibility alias for C `CommonVideoHWND`.
#[allow(non_snake_case)]
pub fn CommonVideoHWND(event: Option<&EventThread>) -> Hwnd {
    common_video_hwnd(event)
}

/// Compatibility alias for C `CommonDisplaySizeChanged`.
#[allow(non_snake_case)]
pub fn CommonDisplaySizeChanged(event: Option<&mut EventThread>) {
    common_display_size_changed(event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_width_and_height_calculations() {
        let rect = WinRect::new(10, 25, 1930, 1105);
        assert_eq!(rect_width(&rect), 1920);
        assert_eq!(rect_height(&rect), 1080);
        assert_eq!(RECTWidth(&rect), 1920);
        assert_eq!(RECTHeight(&rect), 1080);
        assert!(!rect.is_empty());

        let empty = WinRect::new(100, 100, 100, 200);
        assert_eq!(empty.width(), 0);
        assert_eq!(empty.height(), 100);
        assert!(empty.is_empty());
    }

    #[test]
    fn common_window_init_requires_non_null_window() {
        let missing_cfg = VoutDisplay::default();
        assert!(matches!(
            common_window_init(&missing_cfg, false),
            Err(VlcError::Generic(_))
        ));

        let mut null_cfg = VoutDisplay::default();
        null_cfg.cfg.window = Some(Hwnd::NULL);
        let mut slot = None;
        assert!(matches!(
            CommonWindowInit(&null_cfg, &mut slot, true),
            Err(VlcError::Generic(_))
        ));
        assert!(slot.is_none());
    }

    #[test]
    fn common_window_lifecycle_and_size_updates() {
        let mut vd = VoutDisplay::new(VoutDisplayCfg {
            window: Some(Hwnd::new(0x1234)),
            display_width: 1280,
            display_height: 720,
            ..VoutDisplayCfg::default()
        });
        vd.has_owner = true;

        let mut event = None;
        assert!(CommonWindowInit(&vd, &mut event, true).is_ok());

        let hwnd = CommonVideoHWND(event.as_ref());
        assert!(!hwnd.is_null());
        assert_ne!(hwnd, Hwnd::new(0x1234));

        let ev_ref = event.as_ref().expect("event thread should be initialized");
        assert!(ev_ref.is_active());
        assert!(ev_ref.projection_gestures());
        assert_eq!(ev_ref.display_rect(), WinRect::new(0, 0, 1280, 720));
        assert_eq!(ev_ref.size_change_count(), 0);

        CommonDisplaySizeChanged(event.as_mut());
        CommonDisplaySizeChanged(event.as_mut());
        assert_eq!(event.as_ref().unwrap().size_change_count(), 2);

        CommonWindowClean(event.take());
        assert_eq!(CommonVideoHWND(event.as_ref()), Hwnd::NULL);
        CommonDisplaySizeChanged(event.as_mut());
    }
}
