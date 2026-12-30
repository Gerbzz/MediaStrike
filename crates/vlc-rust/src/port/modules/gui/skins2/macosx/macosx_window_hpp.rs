//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_window.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/macosx/macosx_window.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>, Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later crate provenance)
//!
//! Provides the macOS skins2 window implementation (`MacOSXWindow` / `MacOsxWindow`),
//! the `OSWindow` (`OsWindow`) interface contract, `GenericWindow` window-type and
//! descriptor state, AppKit `NSWindow` / `VLCSkinsWindow` / `NSView` representations,
//! and `vlc_window_t` handle binding in 100% safe pure Rust.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn alloc_object_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Default initial frame dimensions used when constructing a skins2 macOS window.
pub const DEFAULT_WINDOW_WIDTH: i32 = 100;
pub const DEFAULT_WINDOW_HEIGHT: i32 = 100;

/// Window classification mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Upstream C++ enum alias (`GenericWindow::WindowType_t`).
pub type WindowTypeT = WindowType;

/// Cocoa rectangle geometry mirroring `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    /// Construct an `NsRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Bitmask mirroring AppKit `NSWindowStyleMask` flags used by `VLCSkinsWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStyleMask(pub u32);

impl WindowStyleMask {
    pub const BORDERLESS: Self = Self(0);
    pub const MINIATURIZABLE: Self = Self(1 << 2);
    pub const TOP_WINDOW_DEFAULT: Self = Self(Self::BORDERLESS.0 | Self::MINIATURIZABLE.0);

    /// Returns `true` if all bits in `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Window level mirroring Cocoa `NSWindowLevel` constants used in `MacOSXWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum WindowLevel {
    #[default]
    Normal = 0,
    Floating = 3,
    MainMenuPlusOne = 25,
}

/// Collection behavior mirroring `NSWindowCollectionBehavior`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CollectionBehavior {
    #[default]
    Default,
    Stationary,
}

/// Application presentation options toggled for fullscreen windows (`NSApplicationPresentationOptions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PresentationOptions(pub u32);

impl PresentationOptions {
    pub const DEFAULT: Self = Self(0);
    pub const HIDE_DOCK: Self = Self(1 << 0);
    pub const HIDE_MENU_BAR: Self = Self(1 << 1);
    pub const FULLSCREEN_SKIN: Self = Self(Self::HIDE_DOCK.0 | Self::HIDE_MENU_BAR.0);

    /// Returns `true` if all bits in `other` are enabled.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Video output window handle type mirroring `enum vlc_window_type` in `<vlc_window.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
}

/// Capabilities reported on `vlc_window_t::info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Native handle union field mirroring `vlc_window_t::handle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    /// Cocoa `NSView *` handle (`VLC_WINDOW_TYPE_NSOBJECT`).
    NsObject(u64),
}

/// Pure-Rust representation of `struct vlc_window` (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub info: VlcWindowInfo,
    pub handle: VlcWindowHandle,
}

impl VlcWindow {
    /// Construct an unbound `VlcWindow`.
    pub const fn new() -> Self {
        Self {
            window_type: VlcWindowType::Dummy,
            info: VlcWindowInfo {
                has_double_click: false,
            },
            handle: VlcWindowHandle::None,
        }
    }
}

/// Pure-Rust model of an AppKit `NSView` (`m_pVoutView` or `VLCSkinsContentView`).
#[derive(Debug, Clone, PartialEq)]
pub struct NsView {
    pub view_id: u64,
    pub frame: NsRect,
    pub hidden: bool,
    pub autoresizes_subviews: bool,
    pub alpha_value: f64,
    pub superview_id: Option<u64>,
    pub subview_ids: Vec<u64>,
    pub invalidated_rects: Vec<NsRect>,
}

impl NsView {
    /// Construct an `NsView` with the given frame.
    pub fn new(frame: NsRect) -> Self {
        Self {
            view_id: alloc_object_id(),
            frame,
            hidden: false,
            autoresizes_subviews: false,
            alpha_value: 1.0,
            superview_id: None,
            subview_ids: Vec::new(),
            invalidated_rects: Vec::new(),
        }
    }

    /// Record an invalidated display rectangle (`setNeedsDisplayInRect:` + `displayIfNeeded`).
    pub fn invalidate_cocoa_rect(&mut self, rect: NsRect) {
        self.invalidated_rects.push(rect);
    }

    /// Detach this view from any superview (`removeFromSuperview`).
    pub fn remove_from_superview(&mut self) {
        self.superview_id = None;
    }
}

/// Pure-Rust model of `VLCSkinsWindow` (subclass of `NSWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcSkinsWindow {
    pub window_id: u64,
    pub owner_window_id: u64,
    pub frame: NsRect,
    pub style_mask: WindowStyleMask,
    pub level: WindowLevel,
    pub opaque: bool,
    pub has_shadow: bool,
    pub accepts_mouse_moved_events: bool,
    pub released_when_closed: bool,
    pub collection_behavior: CollectionBehavior,
    pub alpha_value: f64,
    pub visible: bool,
    pub is_key_window: bool,
    pub order_rank: u64,
    pub content_view: NsView,
    pub parent_window_id: Option<u64>,
    pub child_window_ids: Vec<u64>,
    pub closed: bool,
}

/// Upstream Objective-C class alias (`VLCSkinsWindow` / `NSWindow`).
pub type NsWindow = VlcSkinsWindow;

impl VlcSkinsWindow {
    /// Initialize a `VLCSkinsWindow` matching `initWithOwner:contentRect:styleMask:backing:defer:`.
    pub fn new(owner_window_id: u64, content_rect: NsRect, style_mask: WindowStyleMask) -> Self {
        let bounds = NsRect::new(0.0, 0.0, content_rect.width, content_rect.height);
        Self {
            window_id: alloc_object_id(),
            owner_window_id,
            frame: content_rect,
            style_mask,
            level: WindowLevel::Normal,
            opaque: false,
            has_shadow: true,
            accepts_mouse_moved_events: true,
            released_when_closed: false,
            collection_behavior: CollectionBehavior::Default,
            alpha_value: 1.0,
            visible: false,
            is_key_window: false,
            order_rank: 0,
            content_view: NsView::new(bounds),
            parent_window_id: None,
            child_window_ids: Vec::new(),
            closed: false,
        }
    }

    /// Update the window frame (`setFrame:display:`) and keep `content_view` bounds synchronized.
    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
        self.content_view.frame = NsRect::new(0.0, 0.0, frame.width, frame.height);
    }

    /// Close the window (`[m_pWindow close]`).
    pub fn close(&mut self) {
        self.visible = false;
        self.is_key_window = false;
        self.closed = true;
    }
}

/// Pure-Rust representation of `GenericWindow` referenced by `MacOSXWindow::m_rWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindow {
    pub id: u64,
    pub window_type: WindowType,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
    pub refresh_regions: Vec<(i32, i32, i32, i32)>,
}

impl GenericWindow {
    /// Create a `GenericWindow` state descriptor.
    pub fn new(
        x_pos: i32,
        y_pos: i32,
        width: i32,
        height: i32,
        drag_drop: bool,
        play_on_drop: bool,
        window_type: WindowType,
    ) -> Self {
        Self {
            id: alloc_object_id(),
            window_type,
            left: x_pos,
            top: y_pos,
            width: width.max(0),
            height: height.max(0),
            drag_drop,
            play_on_drop,
            visible: false,
            refresh_regions: Vec::new(),
        }
    }

    /// Record an `EvtRefresh` dispatched to `m_rWindow.processEvent(evt)`.
    pub fn record_refresh(&mut self, left: i32, top: i32, width: i32, height: i32) {
        self.refresh_regions.push((left, top, width, height));
    }
}

/// Pure-Rust representation of `MacOSXDragDrop *m_pDropTarget`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOsxDragDropTarget {
    pub intf_id: usize,
    pub window_id: u64,
    pub play_on_drop: bool,
    pub attached: bool,
}

impl MacOsxDragDropTarget {
    /// Attach a drag-and-drop target to a `VLCSkinsWindow`.
    pub const fn new(intf_id: usize, window_id: u64, play_on_drop: bool) -> Self {
        Self {
            intf_id,
            window_id,
            play_on_drop,
            attached: true,
        }
    }

    /// Detach the drag-and-drop target (`~MacOSXDragDrop()`).
    pub fn detach(&mut self) {
        self.attached = false;
    }
}

/// Pure-Rust trait matching the virtual interface of `OSWindow` (`os_window.hpp`).
pub trait OsWindow {
    /// Show the window.
    fn show(&mut self);

    /// Hide the window.
    fn hide(&mut self);

    /// Move and resize the window using skins2 top-left coordinates.
    fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32);

    /// Bring the window on top.
    fn raise(&mut self);

    /// Set the opacity of the window (`0` = transparent, `255` = opaque).
    fn set_opacity(&mut self, value: u8);

    /// Toggle the window always-on-top level.
    fn toggle_on_top(&mut self, on_top: bool);

    /// Set the native window handle on `vlc_window_t` for video output.
    fn set_os_handle(&self, wnd: &mut VlcWindow);

    /// Reparent the window and reposition it at `(x, y, w, h)`.
    fn reparent(&mut self, parent: Option<&MacOsxWindow>, x: i32, y: i32, w: i32, h: i32);

    /// Invalidate a region of the window.
    fn invalidate_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool;
}

/// macOS implementation of `OSWindow` (`MacOSXWindow` in `macosx_window.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacOsxWindow {
    /// Opaque VLC interface handle (`intf_thread_t *`).
    intf_id: usize,
    /// Associated `GenericWindow` (`m_rWindow`).
    r_window: GenericWindow,
    /// `VLCSkinsWindow` handle (used for `TopWindow`/`FullscreenWindow`/`FscWindow`).
    window: Option<VlcSkinsWindow>,
    /// `NSView` handle (used for `VoutWindow`, embedded in parent's content view).
    vout_view: Option<NsView>,
    /// Parent window (`m_pParent`) ID, if any.
    parent_id: Option<u64>,
    /// Parent `NSWindow` ID cached when embedded/reparented.
    parent_ns_window_id: Option<u64>,
    /// Window type (`m_type`).
    window_type: WindowType,
    /// Drag & drop handler (`m_pDropTarget`).
    drop_target: Option<MacOsxDragDropTarget>,
    /// Main screen frame used for skins2 top-left <-> Cocoa bottom-left Y conversion.
    screen_frame: NsRect,
    /// Current application presentation options updated on fullscreen show/hide.
    presentation_options: PresentationOptions,
    /// Monotonic counter tracking window ordering operations (`raise` / `show`).
    order_counter: u64,
    /// Tick of the most recent `show` or `invalidate_rect` activity (`VlcTick`).
    last_activity_tick: VlcTick,
}

/// Upstream C++ class name alias (`MacOSXWindow`).
pub type MacOSXWindow = MacOsxWindow;

impl MacOsxWindow {
    /// Construct a `MacOSXWindow` with a default `1920x1080` main-screen coordinate frame.
    ///
    /// Mirrors `MacOSXWindow::MacOSXWindow(intf_thread_t *, GenericWindow &, bool, bool, MacOSXWindow *, GenericWindow::WindowType_t)`.
    pub fn new(
        intf_id: usize,
        r_window: GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&MacOsxWindow>,
        window_type: WindowType,
    ) -> Self {
        Self::with_screen_frame(
            intf_id,
            r_window,
            drag_drop,
            play_on_drop,
            parent,
            window_type,
            NsRect::new(0.0, 0.0, 1920.0, 1080.0),
        )
    }

    /// Construct a `MacOSXWindow` using an explicit main-screen `NsRect`.
    pub fn with_screen_frame(
        intf_id: usize,
        r_window: GenericWindow,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&MacOsxWindow>,
        window_type: WindowType,
        screen_frame: NsRect,
    ) -> Self {
        let parent_id = parent.map(|p| p.r_window.id);
        let parent_ns_window_id = parent.and_then(|p| p.window.as_ref().map(|w| w.window_id));

        if window_type == WindowType::VoutWindow {
            let mut vout_view = NsView::new(NsRect::new(
                0.0,
                0.0,
                f64::from(DEFAULT_WINDOW_WIDTH),
                f64::from(DEFAULT_WINDOW_HEIGHT),
            ));
            vout_view.hidden = true;
            vout_view.autoresizes_subviews = true;
            vout_view.superview_id = parent
                .and_then(|p| p.window.as_ref().map(|w| w.content_view.view_id));

            return Self {
                intf_id,
                r_window,
                window: None,
                vout_view: Some(vout_view),
                parent_id,
                parent_ns_window_id,
                window_type,
                drop_target: None,
                screen_frame,
                presentation_options: PresentationOptions::DEFAULT,
                order_counter: 0,
                last_activity_tick: VLC_TICK_INVALID,
            };
        }

        let (style_mask, content_rect) = match window_type {
            WindowType::FullscreenWindow => (WindowStyleMask::BORDERLESS, screen_frame),
            WindowType::TopWindow | WindowType::FscWindow | WindowType::VoutWindow => (
                WindowStyleMask::TOP_WINDOW_DEFAULT,
                NsRect::new(
                    0.0,
                    0.0,
                    f64::from(DEFAULT_WINDOW_WIDTH),
                    f64::from(DEFAULT_WINDOW_HEIGHT),
                ),
            ),
        };

        let mut ns_window = VlcSkinsWindow::new(r_window.id, content_rect, style_mask);
        if window_type == WindowType::FullscreenWindow {
            ns_window.level = WindowLevel::MainMenuPlusOne;
            ns_window.opaque = true;
            ns_window.collection_behavior = CollectionBehavior::Stationary;
        }
        ns_window.parent_window_id = parent_ns_window_id;

        let drop_target = if drag_drop {
            Some(MacOsxDragDropTarget::new(
                intf_id,
                ns_window.window_id,
                play_on_drop,
            ))
        } else {
            None
        };

        Self {
            intf_id,
            r_window,
            window: Some(ns_window),
            vout_view: None,
            parent_id,
            parent_ns_window_id,
            window_type,
            drop_target,
            screen_frame,
            presentation_options: PresentationOptions::DEFAULT,
            order_counter: 0,
            last_activity_tick: VLC_TICK_INVALID,
        }
    }

    /// Return the associated VLC interface identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Get the underlying `NSWindow` / `VLCSkinsWindow` (`getNSWindow()`).
    pub const fn get_ns_window(&self) -> Option<&VlcSkinsWindow> {
        self.window.as_ref()
    }

    /// Mutable access to the underlying `VLCSkinsWindow`, if present.
    pub fn get_ns_window_mut(&mut self) -> Option<&mut VlcSkinsWindow> {
        self.window.as_mut()
    }

    /// Get the associated `GenericWindow` (`getGenericWindow()`).
    pub const fn get_generic_window(&self) -> &GenericWindow {
        &self.r_window
    }

    /// Mutable access to the associated `GenericWindow`.
    pub fn get_generic_window_mut(&mut self) -> &mut GenericWindow {
        &mut self.r_window
    }

    /// Get the embedded `NSView` for `VoutWindow`, if present.
    pub const fn vout_view(&self) -> Option<&NsView> {
        self.vout_view.as_ref()
    }

    /// Return the window type (`m_type`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Return the parent `MacOSXWindow` ID (`m_pParent`), if set.
    pub const fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Return the attached drag-and-drop target (`m_pDropTarget`), if any.
    pub const fn drop_target(&self) -> Option<&MacOsxDragDropTarget> {
        self.drop_target.as_ref()
    }

    /// Return the current Cocoa presentation options.
    pub const fn presentation_options(&self) -> PresentationOptions {
        self.presentation_options
    }

    /// Return the main-screen coordinate frame used by this window.
    pub const fn screen_frame(&self) -> NsRect {
        self.screen_frame
    }

    /// Return the tick of the last `show` or `invalidate_rect` event (`VlcTick`).
    pub const fn last_activity_tick(&self) -> VlcTick {
        self.last_activity_tick
    }

    /// Show the window (`MacOSXWindow::show()`).
    pub fn show(&mut self) {
        if let Some(view) = self.vout_view.as_mut() {
            view.hidden = false;
        } else if let Some(win) = self.window.as_mut() {
            self.order_counter = self.order_counter.saturating_add(1);
            win.visible = true;
            win.is_key_window = true;
            win.order_rank = self.order_counter;
            if self.window_type == WindowType::FullscreenWindow {
                self.presentation_options = PresentationOptions::FULLSCREEN_SKIN;
            }
        }

        self.r_window.visible = true;
        self.r_window
            .record_refresh(0, 0, self.r_window.width, self.r_window.height);
        if self.last_activity_tick == VLC_TICK_INVALID {
            self.last_activity_tick = VLC_TICK_0;
        }
    }

    /// Hide the window (`MacOSXWindow::hide()`).
    pub fn hide(&mut self) {
        if let Some(view) = self.vout_view.as_mut() {
            view.hidden = true;
        } else if let Some(win) = self.window.as_mut() {
            if self.window_type == WindowType::FullscreenWindow {
                self.presentation_options = PresentationOptions::DEFAULT;
            }
            win.visible = false;
            win.is_key_window = false;
        }
        self.r_window.visible = false;
    }

    /// Move and resize the window (`MacOSXWindow::moveResize()`), converting from
    /// top-left skins2 coordinates to bottom-left Cocoa coordinates.
    pub fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32) {
        self.r_window.left = left;
        self.r_window.top = top;
        self.r_window.width = width.max(0);
        self.r_window.height = height.max(0);

        let w = f64::from(width);
        let h = f64::from(height);
        let x = f64::from(left);

        if let Some(view) = self.vout_view.as_mut() {
            let parent_height = self.screen_frame.height;
            let cocoa_y = parent_height - f64::from(top) - h;
            view.frame = NsRect::new(x, cocoa_y, w, h);
        } else if let Some(win) = self.window.as_mut() {
            let cocoa_y = self.screen_frame.height - f64::from(top) - h;
            win.set_frame(NsRect::new(x, cocoa_y, w, h));
        }
    }

    /// Bring the window to the front (`MacOSXWindow::raise()`).
    pub fn raise(&mut self) {
        if let Some(win) = self.window.as_mut() {
            self.order_counter = self.order_counter.saturating_add(1);
            win.visible = true;
            win.order_rank = self.order_counter;
        }
    }

    /// Set the opacity of the window (`0` = transparent, `255` = opaque).
    pub fn set_opacity(&mut self, value: u8) {
        let alpha = f64::from(value) / 255.0;
        if let Some(view) = self.vout_view.as_mut() {
            view.alpha_value = alpha;
        } else if let Some(win) = self.window.as_mut() {
            win.alpha_value = alpha;
        }
    }

    /// Toggle always-on-top window level (`MacOSXWindow::toggleOnTop()`).
    pub fn toggle_on_top(&mut self, on_top: bool) {
        if let Some(win) = self.window.as_mut() {
            win.level = if on_top {
                WindowLevel::Floating
            } else {
                WindowLevel::Normal
            };
        }
    }

    /// Populate `wnd` with the native Cocoa `NSView` handle for video output
    /// (`MacOSXWindow::setOSHandle(vlc_window_t *pWnd)`).
    pub fn set_os_handle(&self, wnd: &mut VlcWindow) {
        if let Some(view) = self.vout_view.as_ref() {
            wnd.window_type = VlcWindowType::NsObject;
            wnd.info.has_double_click = true;
            wnd.handle = VlcWindowHandle::NsObject(view.view_id);
        } else if let Some(win) = self.window.as_ref() {
            wnd.window_type = VlcWindowType::NsObject;
            wnd.info.has_double_click = true;
            wnd.handle = VlcWindowHandle::NsObject(win.content_view.view_id);
        }
    }

    /// Reparent the window under `parent` and apply `(x, y, w, h)` geometry
    /// (`MacOSXWindow::reparent()`).
    pub fn reparent(
        &mut self,
        parent: Option<&MacOsxWindow>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        self.parent_id = parent.map(|p| p.r_window.id);
        self.parent_ns_window_id = parent.and_then(|p| p.window.as_ref().map(|win| win.window_id));

        if let Some(view) = self.vout_view.as_mut() {
            view.remove_from_superview();
            if let Some(parent_win) = parent.and_then(|p| p.get_ns_window()) {
                view.superview_id = Some(parent_win.content_view.view_id);
                self.screen_frame = parent_win.content_view.frame;
            }
        } else if let Some(win) = self.window.as_mut() {
            win.parent_window_id = self.parent_ns_window_id;
        }

        self.move_resize(x, y, w, h);
    }

    /// Invalidate a window region (`MacOSXWindow::invalidateRect()`), flipping
    /// top-left skins2 coordinates to bottom-left content view coordinates.
    pub fn invalidate_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if self.vout_view.is_some() {
            // The vout module manages its own rendering.
            return true;
        }

        if let Some(win) = self.window.as_mut() {
            let content_height = win.content_view.frame.height;
            let cocoa_y = content_height - f64::from(y) - f64::from(h);
            let rect = NsRect::new(f64::from(x), cocoa_y, f64::from(w), f64::from(h));
            win.content_view.invalidate_cocoa_rect(rect);
            if self.last_activity_tick == VLC_TICK_INVALID {
                self.last_activity_tick = VLC_TICK_0;
            }
        }

        true
    }

    /// Explicit destructor cleanup mirroring `MacOSXWindow::~MacOSXWindow()`.
    pub fn close(&mut self) {
        if let Some(target) = self.drop_target.as_mut() {
            target.detach();
        }
        self.drop_target = None;

        if let Some(mut view) = self.vout_view.take() {
            view.remove_from_superview();
        } else if let Some(mut win) = self.window.take() {
            win.parent_window_id = None;
            win.close();
        }
        self.r_window.visible = false;
    }
}

impl Drop for MacOsxWindow {
    fn drop(&mut self) {
        self.close();
    }
}

impl OsWindow for MacOsxWindow {
    fn show(&mut self) {
        MacOsxWindow::show(self);
    }

    fn hide(&mut self) {
        MacOsxWindow::hide(self);
    }

    fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32) {
        MacOsxWindow::move_resize(self, left, top, width, height);
    }

    fn raise(&mut self) {
        MacOsxWindow::raise(self);
    }

    fn set_opacity(&mut self, value: u8) {
        MacOsxWindow::set_opacity(self, value);
    }

    fn toggle_on_top(&mut self, on_top: bool) {
        MacOsxWindow::toggle_on_top(self, on_top);
    }

    fn set_os_handle(&self, wnd: &mut VlcWindow) {
        MacOsxWindow::set_os_handle(self, wnd);
    }

    fn reparent(&mut self, parent: Option<&MacOsxWindow>, x: i32, y: i32, w: i32, h: i32) {
        MacOsxWindow::reparent(self, parent, x, y, w, h);
    }

    fn invalidate_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool {
        MacOsxWindow::invalidate_rect(self, x, y, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_top_fullscreen_and_vout_windows_faithfully() {
        let top_generic = GenericWindow::new(10, 20, 400, 300, true, true, WindowType::TopWindow);
        let top = MacOSXWindow::new(1, top_generic, true, true, None, WindowType::TopWindow);

        let ns_top = top.get_ns_window().expect("TopWindow creates VLCSkinsWindow");
        assert!(ns_top.style_mask.contains(WindowStyleMask::MINIATURIZABLE));
        assert_eq!(ns_top.level, WindowLevel::Normal);
        assert!(!ns_top.opaque);
        assert!(top.vout_view().is_none());
        assert!(top.drop_target().is_some_and(|d| d.attached && d.play_on_drop));

        let fs_generic = GenericWindow::new(0, 0, 1920, 1080, false, false, WindowType::FullscreenWindow);
        let fs = MacOSXWindow::new(1, fs_generic, false, false, None, WindowType::FullscreenWindow);
        let ns_fs = fs.get_ns_window().expect("FullscreenWindow creates VLCSkinsWindow");
        assert_eq!(ns_fs.level, WindowLevel::MainMenuPlusOne);
        assert!(ns_fs.opaque);
        assert_eq!(ns_fs.collection_behavior, CollectionBehavior::Stationary);
        assert!(fs.drop_target().is_none());

        let vout_generic = GenericWindow::new(0, 0, 320, 240, false, false, WindowType::VoutWindow);
        let vout = MacOSXWindow::new(1, vout_generic, true, true, Some(&top), WindowType::VoutWindow);
        assert!(vout.get_ns_window().is_none());
        let view = vout.vout_view().expect("VoutWindow creates NSView");
        assert!(view.hidden);
        assert!(view.autoresizes_subviews);
        assert_eq!(view.superview_id, Some(ns_top.content_view.view_id));
    }

    #[test]
    fn show_hide_raise_opacity_and_on_top_state_transitions() {
        let generic = GenericWindow::new(0, 0, 800, 600, false, false, WindowType::FullscreenWindow);
        let mut win = MacOsxWindow::new(9, generic, false, false, None, WindowType::FullscreenWindow);

        win.show();
        assert!(win.get_generic_window().visible);
        assert!(win.get_ns_window().is_some_and(|w| w.visible && w.is_key_window));
        assert_eq!(win.presentation_options(), PresentationOptions::FULLSCREEN_SKIN);
        assert_eq!(win.get_generic_window().refresh_regions, vec![(0, 0, 800, 600)]);
        assert_eq!(win.last_activity_tick(), VLC_TICK_0);

        let initial_rank = win.get_ns_window().unwrap().order_rank;
        win.raise();
        assert!(win.get_ns_window().unwrap().order_rank > initial_rank);

        win.set_opacity(0);
        assert_eq!(win.get_ns_window().unwrap().alpha_value, 0.0);
        win.set_opacity(255);
        assert_eq!(win.get_ns_window().unwrap().alpha_value, 1.0);

        win.toggle_on_top(true);
        assert_eq!(win.get_ns_window().unwrap().level, WindowLevel::Floating);
        win.toggle_on_top(false);
        assert_eq!(win.get_ns_window().unwrap().level, WindowLevel::Normal);

        win.hide();
        assert!(!win.get_generic_window().visible);
        assert!(win.get_ns_window().is_some_and(|w| !w.visible && !w.is_key_window));
        assert_eq!(win.presentation_options(), PresentationOptions::DEFAULT);
    }

    #[test]
    fn move_resize_and_invalidate_rect_flip_y_coordinates() {
        let generic = GenericWindow::new(0, 0, 400, 200, false, false, WindowType::TopWindow);
        let mut win = MacOsxWindow::with_screen_frame(
            2,
            generic,
            false,
            false,
            None,
            WindowType::TopWindow,
            NsRect::new(0.0, 0.0, 1440.0, 900.0),
        );

        win.move_resize(100, 50, 400, 200);
        let frame = win.get_ns_window().unwrap().frame;
        assert_eq!(frame, NsRect::new(100.0, 650.0, 400.0, 200.0));

        assert!(win.invalidate_rect(10, 20, 80, 40));
        let rects = &win.get_ns_window().unwrap().content_view.invalidated_rects;
        assert_eq!(rects, &[NsRect::new(10.0, 140.0, 80.0, 40.0)]);
    }

    #[test]
    fn os_handle_reparent_and_close_behave_cleanly() {
        let parent_a = MacOsxWindow::new(
            1,
            GenericWindow::new(0, 0, 640, 480, false, false, WindowType::TopWindow),
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        let mut parent_b = MacOsxWindow::new(
            1,
            GenericWindow::new(0, 0, 800, 600, false, false, WindowType::TopWindow),
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        parent_b.move_resize(0, 0, 800, 600);

        let mut vout = MacOsxWindow::new(
            1,
            GenericWindow::new(0, 0, 320, 240, false, false, WindowType::VoutWindow),
            false,
            false,
            Some(&parent_a),
            WindowType::VoutWindow,
        );

        let mut vlc_wnd = VlcWindow::new();
        vout.set_os_handle(&mut vlc_wnd);
        assert_eq!(vlc_wnd.window_type, VlcWindowType::NsObject);
        assert!(vlc_wnd.info.has_double_click);
        assert_eq!(
            vlc_wnd.handle,
            VlcWindowHandle::NsObject(vout.vout_view().unwrap().view_id)
        );

        vout.reparent(Some(&parent_b), 20, 30, 640, 360);
        assert_eq!(vout.parent_id(), Some(parent_b.get_generic_window().id));
        assert_eq!(
            vout.vout_view().unwrap().superview_id,
            Some(parent_b.get_ns_window().unwrap().content_view.view_id)
        );
        assert_eq!(
            vout.vout_view().unwrap().frame,
            NsRect::new(20.0, 210.0, 640.0, 360.0)
        );

        vout.close();
        assert!(vout.vout_view().is_none());
    }
}
