//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_window.mm`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/macosx/macosx_window.mm` (and companion declarations in `macosx_window.hpp`)
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>, Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later dual provenance)
//!
//! Implements the macOS AppKit windowing backend for VLC's `skins2` engine:
//! - `VlcSkinsContentView`: layer-backed image view with tracking-area management and
//!   alpha/mask hit-testing via `HitTestGraphics`.
//! - `VlcSkinsWindowDelegate`: forwards key focus gain/loss (`EvtFocus`) and vetoes
//!   native close buttons (`windowShouldClose -> false`) so the skins engine owns lifecycle.
//! - `VlcSkinsWindow`: borderless, transparent, shadow-casting `NSWindow` host.
//! - `MacOSXWindow`: `OSWindow` implementation handling `TopWindow`, `FullscreenWindow`,
//!   and embedded `VoutWindow` subviews, top-left skins-to-bottom-left Cocoa coordinate
//!   conversion, window levels, opacity, reparenting, OS handle export (`VLC_WINDOW_TYPE_NSOBJECT`),
//!   and dirty-rect invalidation.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::prelude::*;

/// Default initial frame dimension used for newly created windows and vout views (`100x100`).
pub const DEFAULT_WINDOW_SIZE: f64 = 100.0;

/// Standard AppKit window style mask bits mirrored from `<AppKit/NSWindow.h>`.
pub mod style_mask {
    pub const BORDERLESS: u32 = 0;
    pub const MINIATURIZABLE: u32 = 1 << 2;
}

/// Standard AppKit window levels mirrored from `<AppKit/NSWindow.h>` / `<CoreGraphics/CGWindowLevel.h>`.
pub mod window_level {
    pub const NORMAL: i32 = 0;
    pub const FLOATING: i32 = 3;
    pub const MAIN_MENU: i32 = 24;
    /// Fullscreen skins windows sit one level above `NSMainMenuWindowLevel`.
    pub const FULLSCREEN_ABOVE_MAIN_MENU: i32 = MAIN_MENU + 1;
}

/// AppKit window collection behavior flags mirrored from `<AppKit/NSWindow.h>`.
pub mod collection_behavior {
    pub const DEFAULT: u32 = 0;
    pub const STATIONARY: u32 = 1 << 4;
}

/// AppKit application presentation options mirrored from `<AppKit/NSApplication.h>`.
pub mod presentation_options {
    pub const DEFAULT: u32 = 0;
    pub const HIDE_DOCK: u32 = 1 << 1;
    pub const HIDE_MENU_BAR: u32 = 1 << 3;
}

/// AppKit tracking area option flags mirrored from `<AppKit/NSTrackingArea.h>`.
pub mod tracking_options {
    pub const MOUSE_ENTERED_AND_EXITED: u32 = 0x01;
    pub const MOUSE_MOVED: u32 = 0x02;
    pub const ACTIVE_ALWAYS: u32 = 0x80;
    pub const IN_VISIBLE_RECT: u32 = 0x200;

    /// Combined tracking flags configured by `-[VLCSkinsContentView updateTrackingAreas]`.
    pub const SKINS_DEFAULT: u32 =
        MOUSE_ENTERED_AND_EXITED | MOUSE_MOVED | ACTIVE_ALWAYS | IN_VISIBLE_RECT;
}

/// Backing store mode (`NSBackingStoreType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BackingStoreType {
    #[default]
    Buffered,
}

/// Subview / child window z-ordering (`NSWindowOrderingMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowOrderingMode {
    Above,
    Below,
}

/// Image scaling mode (`NSImageScaling`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageScaling {
    #[default]
    None,
}

/// Image alignment mode (`NSImageAlignment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageAlignment {
    #[default]
    TopLeft,
}

/// Simplified window background color state used by `MacOSXWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowColor {
    #[default]
    Clear,
    Black,
}

/// Skins2 window category (`GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    FullscreenWindow,
    VoutWindow,
}

/// VLC window handle backend type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    NsObject,
}

/// 2D point in Cocoa view/screen coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle in Cocoa view/screen coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains_point(self, p: NsPoint) -> bool {
        p.x >= self.x
            && p.x < self.x + self.width
            && p.y >= self.y
            && p.y < self.y + self.height
    }
}

/// Converts top-left skins coordinates `(left, top, width, height)` into bottom-left
/// Cocoa coordinates given `container_height` (either parent view height or main screen height).
pub fn skins_to_cocoa_rect(
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    container_height: f64,
) -> NsRect {
    NsRect::new(
        f64::from(left),
        container_height - f64::from(top) - f64::from(height),
        f64::from(width),
        f64::from(height),
    )
}

/// Converts a Cocoa bottom-left local view point into top-left skins integer coordinates.
/// Matches `int x = local.x; int y = [self bounds].size.height - local.y;`.
pub fn cocoa_to_skins_point(local: NsPoint, bounds_height: f64) -> (i32, i32) {
    let x = local.x as i32;
    let y = (bounds_height - local.y) as i32;
    (x, y)
}

/// Hit-test graphics interface mirrored from `MacOSXGraphics::hit(int x, int y)`.
pub trait HitTestGraphics {
    fn hit(&self, x: i32, y: i32) -> bool;
}

/// Events emitted by `MacOSXWindow` and `VlcSkinsWindowDelegate` into `GenericWindow::processEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SkinsWindowEvent {
    Focus { gained: bool },
    Refresh {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
}

/// State representation of `GenericWindow` consumed by `MacOSXWindow`.
#[derive(Debug, Clone)]
pub struct GenericWindow {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    pub events: Vec<SkinsWindowEvent>,
}

impl GenericWindow {
    pub fn new(id: u64, width: i32, height: i32) -> Self {
        Self {
            id,
            width,
            height,
            events: Vec::new(),
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn process_event(&mut self, event: SkinsWindowEvent) {
        self.events.push(event);
    }

    pub fn drain_events(&mut self) -> Vec<SkinsWindowEvent> {
        std::mem::take(&mut self.events)
    }
}

/// Mouse tracking area configuration (`NSTrackingArea`).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackingArea {
    pub rect: NsRect,
    pub options: u32,
    pub owner_window_id: Option<u64>,
}

/// Native view state modeling both `VLCSkinsContentView` and `NSView` (`m_pVoutView`).
pub struct NativeView {
    pub id: u64,
    pub frame: NsRect,
    pub bounds: NsRect,
    pub hidden: bool,
    pub autoresizes_subviews: bool,
    pub alpha_value: f64,
    pub image_scaling: ImageScaling,
    pub image_alignment: ImageAlignment,
    pub wants_layer: bool,
    pub tracking_area: Option<TrackingArea>,
    pub hit_test_graphics: Option<Rc<dyn HitTestGraphics>>,
    pub superview_id: Option<u64>,
    pub subviews: Vec<(u64, WindowOrderingMode)>,
    pub dirty_rects: Vec<NsRect>,
    pub display_count: u64,
}

impl std::fmt::Debug for NativeView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeView")
            .field("id", &self.id)
            .field("frame", &self.frame)
            .field("bounds", &self.bounds)
            .field("hidden", &self.hidden)
            .field("autoresizes_subviews", &self.autoresizes_subviews)
            .field("alpha_value", &self.alpha_value)
            .field("wants_layer", &self.wants_layer)
            .field("tracking_area", &self.tracking_area)
            .field("has_hit_test_graphics", &self.hit_test_graphics.is_some())
            .field("superview_id", &self.superview_id)
            .field("subviews", &self.subviews)
            .field("dirty_rects", &self.dirty_rects)
            .field("display_count", &self.display_count)
            .finish()
    }
}

impl NativeView {
    /// Creates a standard `NSView` (used for `m_pVoutView`).
    pub fn new_vout_view(id: u64, frame: NsRect) -> Self {
        Self {
            id,
            frame,
            bounds: NsRect::new(0.0, 0.0, frame.width, frame.height),
            hidden: false,
            autoresizes_subviews: false,
            alpha_value: 1.0,
            image_scaling: ImageScaling::None,
            image_alignment: ImageAlignment::TopLeft,
            wants_layer: false,
            tracking_area: None,
            hit_test_graphics: None,
            superview_id: None,
            subviews: Vec::new(),
            dirty_rects: Vec::new(),
            display_count: 0,
        }
    }

    /// Creates a `VLCSkinsContentView` initialized per `-[VLCSkinsWindow initWithOwner:...]`.
    pub fn new_skins_content_view(id: u64, bounds: NsRect) -> Self {
        Self {
            id,
            frame: bounds,
            bounds: NsRect::new(0.0, 0.0, bounds.width, bounds.height),
            hidden: false,
            autoresizes_subviews: true,
            alpha_value: 1.0,
            image_scaling: ImageScaling::None,
            image_alignment: ImageAlignment::TopLeft,
            wants_layer: true,
            tracking_area: None,
            hit_test_graphics: None,
            superview_id: None,
            subviews: Vec::new(),
            dirty_rects: Vec::new(),
            display_count: 0,
        }
    }

    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
        self.bounds = NsRect::new(0.0, 0.0, frame.width, frame.height);
    }

    pub fn set_hit_test_graphics(&mut self, graphics: Option<Rc<dyn HitTestGraphics>>) {
        self.hit_test_graphics = graphics;
    }

    /// Mirrors `-[VLCSkinsContentView updateTrackingAreas]`.
    pub fn update_tracking_areas(&mut self, owner_window_id: Option<u64>) {
        self.tracking_area = Some(TrackingArea {
            rect: self.bounds,
            options: tracking_options::SKINS_DEFAULT,
            owner_window_id,
        });
    }

    /// Mirrors `-[VLCSkinsContentView hitTest:]`.
    /// `point_in_superview` is converted to view-local coordinates via subtracting `frame.x`/`frame.y`.
    pub fn hit_test(&self, point_in_superview: NsPoint) -> bool {
        let local = NsPoint::new(
            point_in_superview.x - self.frame.x,
            point_in_superview.y - self.frame.y,
        );
        if let Some(ref graphics) = self.hit_test_graphics {
            let (x, y) = cocoa_to_skins_point(local, self.bounds.height);
            if !graphics.hit(x, y) {
                return false;
            }
        }
        self.bounds.contains_point(local)
    }

    /// Mirrors `[contentView setNeedsDisplayInRect:rect]` + `[contentView displayIfNeeded]`.
    pub fn invalidate_and_display(&mut self, rect: NsRect) {
        self.dirty_rects.push(rect);
        self.display_count = self.display_count.saturating_add(1);
    }
}

/// Native window delegate modeling `VLCSkinsWindowDelegate`.
#[derive(Debug, Clone)]
pub struct VlcSkinsWindowDelegate {
    pub generic_window: Rc<RefCell<GenericWindow>>,
}

impl VlcSkinsWindowDelegate {
    pub fn new(generic_window: Rc<RefCell<GenericWindow>>) -> Self {
        Self { generic_window }
    }

    /// Mirrors `-[VLCSkinsWindowDelegate windowDidBecomeKey:]`.
    pub fn window_did_become_key(&self) {
        self.generic_window
            .borrow_mut()
            .process_event(SkinsWindowEvent::Focus { gained: true });
    }

    /// Mirrors `-[VLCSkinsWindowDelegate windowDidResignKey:]`.
    pub fn window_did_resign_key(&self) {
        self.generic_window
            .borrow_mut()
            .process_event(SkinsWindowEvent::Focus { gained: false });
    }

    /// Mirrors `-[VLCSkinsWindowDelegate windowShouldClose:]` ("Let the skins system handle closing").
    pub fn window_should_close(&self) -> bool {
        false
    }
}

/// Native window model mirroring `VLCSkinsWindow`.
#[derive(Debug)]
pub struct VlcSkinsWindow {
    pub id: u64,
    pub frame: NsRect,
    pub style_mask: u32,
    pub backing: BackingStoreType,
    pub defer: bool,
    pub delegate: VlcSkinsWindowDelegate,
    pub released_when_closed: bool,
    pub opaque: bool,
    pub background_color: WindowColor,
    pub has_shadow: bool,
    pub accepts_mouse_moved_events: bool,
    pub level: i32,
    pub collection_behavior: u32,
    pub alpha_value: f64,
    pub visible: bool,
    pub is_key: bool,
    pub closed: bool,
    pub content_view: Rc<RefCell<NativeView>>,
    pub child_windows: Vec<(u64, WindowOrderingMode)>,
    pub has_hit_test_graphics: bool,
}

impl VlcSkinsWindow {
    pub fn new(
        id: u64,
        content_view_id: u64,
        generic_window: Rc<RefCell<GenericWindow>>,
        content_rect: NsRect,
        style_mask: u32,
        backing: BackingStoreType,
        defer: bool,
    ) -> Self {
        let bounds = NsRect::new(0.0, 0.0, content_rect.width, content_rect.height);
        let content_view = Rc::new(RefCell::new(NativeView::new_skins_content_view(
            content_view_id,
            bounds,
        )));
        Self {
            id,
            frame: content_rect,
            style_mask,
            backing,
            defer,
            delegate: VlcSkinsWindowDelegate::new(generic_window),
            released_when_closed: false,
            opaque: false,
            background_color: WindowColor::Clear,
            has_shadow: true,
            accepts_mouse_moved_events: true,
            level: window_level::NORMAL,
            collection_behavior: collection_behavior::DEFAULT,
            alpha_value: 1.0,
            visible: false,
            is_key: false,
            closed: false,
            content_view,
            child_windows: Vec::new(),
            has_hit_test_graphics: false,
        }
    }

    pub fn set_hit_test_graphics(&mut self, graphics: Option<Rc<dyn HitTestGraphics>>) {
        self.has_hit_test_graphics = graphics.is_some();
        self.content_view
            .borrow_mut()
            .set_hit_test_graphics(graphics);
    }

    pub fn can_become_key_window(&self) -> bool {
        true
    }

    pub fn can_become_main_window(&self) -> bool {
        true
    }

    pub fn make_key_and_order_front(&mut self) {
        self.visible = true;
        if self.can_become_key_window() && !self.is_key {
            self.is_key = true;
            self.delegate.window_did_become_key();
        }
    }

    pub fn order_front(&mut self) {
        self.visible = true;
    }

    pub fn order_out(&mut self) {
        self.visible = false;
        if self.is_key {
            self.is_key = false;
            self.delegate.window_did_resign_key();
        }
    }

    pub fn set_frame(&mut self, frame: NsRect, _display: bool) {
        self.frame = frame;
        let bounds = NsRect::new(0.0, 0.0, frame.width, frame.height);
        self.content_view.borrow_mut().set_frame(bounds);
    }

    pub fn add_child_window(&mut self, child_id: u64, ordered: WindowOrderingMode) {
        self.remove_child_window(child_id);
        self.child_windows.push((child_id, ordered));
    }

    pub fn remove_child_window(&mut self, child_id: u64) {
        self.child_windows.retain(|(id, _)| *id != child_id);
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.visible = false;
        self.is_key = false;
    }
}

/// Drag-and-drop attachment record (`MacOSXDragDrop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MacOSXDragDropConfig {
    pub window_id: u64,
    pub play_on_drop: bool,
    pub generic_window_id: u64,
}

/// Video output window descriptor passed to `MacOSXWindow::set_os_handle` (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowHandle {
    pub window_type: Option<VlcWindowType>,
    pub has_double_click: bool,
    pub nsobject_id: Option<u64>,
}

/// Shared host environment representing `NSScreen`, `NSApp`, and `MacOSXFactory::m_windowMap`.
#[derive(Debug)]
pub struct MacOSXHostContext {
    pub main_screen_frame: NsRect,
    pub presentation_options: u32,
    pub window_map: HashMap<u64, Rc<RefCell<GenericWindow>>>,
    next_handle_id: u64,
}

impl Default for MacOSXHostContext {
    fn default() -> Self {
        Self::new(NsRect::new(0.0, 0.0, 1920.0, 1080.0))
    }
}

impl MacOSXHostContext {
    pub fn new(main_screen_frame: NsRect) -> Self {
        Self {
            main_screen_frame,
            presentation_options: presentation_options::DEFAULT,
            window_map: HashMap::new(),
            next_handle_id: 1,
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_handle_id;
        self.next_handle_id = self.next_handle_id.saturating_add(1);
        id
    }
}

/// macOS `OSWindow` implementation ported from `MacOSXWindow`.
pub struct MacOSXWindow {
    host: Rc<RefCell<MacOSXHostContext>>,
    generic_window: Rc<RefCell<GenericWindow>>,
    window: Option<Rc<RefCell<VlcSkinsWindow>>>,
    vout_view: Option<Rc<RefCell<NativeView>>>,
    parent_window: Option<Rc<RefCell<VlcSkinsWindow>>>,
    window_type: WindowType,
    drop_target: Option<MacOSXDragDropConfig>,
}

impl MacOSXWindow {
    /// Creates and registers a `MacOSXWindow` for `TopWindow`, `FullscreenWindow`, or `VoutWindow`.
    pub fn new(
        host: Rc<RefCell<MacOSXHostContext>>,
        generic_window: Rc<RefCell<GenericWindow>>,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&MacOSXWindow>,
        window_type: WindowType,
    ) -> Self {
        let parent_window = parent.and_then(|p| p.window.clone());

        if window_type == WindowType::VoutWindow {
            let view_id = host.borrow_mut().alloc_id();
            let mut view = NativeView::new_vout_view(
                view_id,
                NsRect::new(0.0, 0.0, DEFAULT_WINDOW_SIZE, DEFAULT_WINDOW_SIZE),
            );
            view.hidden = true;
            view.autoresizes_subviews = true;

            if let Some(ref parent_win) = parent_window {
                let parent_content = parent_win.borrow().content_view.clone();
                view.superview_id = Some(parent_content.borrow().id);
                parent_content
                    .borrow_mut()
                    .subviews
                    .push((view_id, WindowOrderingMode::Below));
            }

            return Self {
                host,
                generic_window,
                window: None,
                vout_view: Some(Rc::new(RefCell::new(view))),
                parent_window,
                window_type,
                drop_target: None,
            };
        }

        let (style_mask, content_rect) = match window_type {
            WindowType::FullscreenWindow => (
                style_mask::BORDERLESS,
                host.borrow().main_screen_frame,
            ),
            WindowType::TopWindow | WindowType::VoutWindow => (
                style_mask::BORDERLESS | style_mask::MINIATURIZABLE,
                NsRect::new(0.0, 0.0, DEFAULT_WINDOW_SIZE, DEFAULT_WINDOW_SIZE),
            ),
        };

        let (win_id, content_view_id) = {
            let mut ctx = host.borrow_mut();
            let w = ctx.alloc_id();
            let v = ctx.alloc_id();
            (w, v)
        };

        let mut skins_win = VlcSkinsWindow::new(
            win_id,
            content_view_id,
            generic_window.clone(),
            content_rect,
            style_mask,
            BackingStoreType::Buffered,
            true,
        );

        host.borrow_mut()
            .window_map
            .insert(win_id, generic_window.clone());

        let drop_target = if drag_drop {
            Some(MacOSXDragDropConfig {
                window_id: win_id,
                play_on_drop,
                generic_window_id: generic_window.borrow().id,
            })
        } else {
            None
        };

        if window_type == WindowType::FullscreenWindow {
            skins_win.level = window_level::FULLSCREEN_ABOVE_MAIN_MENU;
            skins_win.background_color = WindowColor::Black;
            skins_win.opaque = true;
            skins_win.collection_behavior = collection_behavior::STATIONARY;
        }

        if let Some(ref parent_win) = parent_window {
            parent_win
                .borrow_mut()
                .add_child_window(win_id, WindowOrderingMode::Above);
        }

        Self {
            host,
            generic_window,
            window: Some(Rc::new(RefCell::new(skins_win))),
            vout_view: None,
            parent_window,
            window_type,
            drop_target,
        }
    }

    pub fn window_type(&self) -> WindowType {
        self.window_type
    }

    pub fn ns_window(&self) -> Option<Rc<RefCell<VlcSkinsWindow>>> {
        self.window.clone()
    }

    pub fn vout_view(&self) -> Option<Rc<RefCell<NativeView>>> {
        self.vout_view.clone()
    }

    pub fn generic_window(&self) -> &Rc<RefCell<GenericWindow>> {
        &self.generic_window
    }

    pub fn drop_target(&self) -> Option<&MacOSXDragDropConfig> {
        self.drop_target.as_ref()
    }

    /// Shows the window (or unhides the embedded vout view) and emits `EvtRefresh`.
    pub fn show(&self) {
        if let Some(ref view) = self.vout_view {
            view.borrow_mut().hidden = false;
        } else if let Some(ref win) = self.window {
            win.borrow_mut().make_key_and_order_front();
            if self.window_type == WindowType::FullscreenWindow {
                self.host.borrow_mut().presentation_options =
                    presentation_options::HIDE_DOCK | presentation_options::HIDE_MENU_BAR;
            }
        }

        let (w, h) = {
            let gw = self.generic_window.borrow();
            (gw.width(), gw.height())
        };
        self.generic_window
            .borrow_mut()
            .process_event(SkinsWindowEvent::Refresh {
                x: 0,
                y: 0,
                width: w,
                height: h,
            });
    }

    /// Hides the window (restoring presentation options when leaving fullscreen).
    pub fn hide(&self) {
        if let Some(ref view) = self.vout_view {
            view.borrow_mut().hidden = true;
        } else if let Some(ref win) = self.window {
            if self.window_type == WindowType::FullscreenWindow {
                self.host.borrow_mut().presentation_options = presentation_options::DEFAULT;
            }
            win.borrow_mut().order_out();
        }
    }

    /// Moves and resizes the window or vout view, converting skins top-left coordinates to Cocoa bottom-left.
    pub fn move_resize(&self, left: i32, top: i32, width: i32, height: i32) {
        if let Some(ref view) = self.vout_view {
            let parent_height = self
                .parent_window
                .as_ref()
                .map(|p| p.borrow().content_view.borrow().bounds.height)
                .unwrap_or(0.0);
            let frame = skins_to_cocoa_rect(left, top, width, height, parent_height);
            view.borrow_mut().set_frame(frame);
        } else if let Some(ref win) = self.window {
            let screen_height = self.host.borrow().main_screen_frame.height;
            let frame = skins_to_cocoa_rect(left, top, width, height, screen_height);
            win.borrow_mut().set_frame(frame, true);
        }
    }

    /// Brings the window to the front (`orderFront`).
    pub fn raise(&self) {
        if let Some(ref win) = self.window {
            win.borrow_mut().order_front();
        }
    }

    /// Sets window or vout-view opacity (`0` = transparent, `255` = opaque).
    pub fn set_opacity(&self, value: u8) {
        let alpha = f64::from(value) / 255.0;
        if let Some(ref view) = self.vout_view {
            view.borrow_mut().alpha_value = alpha;
        } else if let Some(ref win) = self.window {
            win.borrow_mut().alpha_value = alpha;
        }
    }

    /// Toggles always-on-top floating window level.
    pub fn toggle_on_top(&self, on_top: bool) {
        if let Some(ref win) = self.window {
            win.borrow_mut().level = if on_top {
                window_level::FLOATING
            } else {
                window_level::NORMAL
            };
        }
    }

    /// Populates a `VlcWindowHandle` with the `NSView` handle for video output embedding.
    pub fn set_os_handle(&self, wnd: &mut VlcWindowHandle) {
        if let Some(ref view) = self.vout_view {
            wnd.window_type = Some(VlcWindowType::NsObject);
            wnd.has_double_click = true;
            wnd.nsobject_id = Some(view.borrow().id);
        } else if let Some(ref win) = self.window {
            wnd.window_type = Some(VlcWindowType::NsObject);
            wnd.has_double_click = true;
            wnd.nsobject_id = Some(win.borrow().content_view.borrow().id);
        }
    }

    /// Checked variant of `set_os_handle` returning `VlcResult<()>` if no native handle exists.
    pub fn try_set_os_handle(&self, wnd: &mut VlcWindowHandle) -> VlcResult<()> {
        if self.vout_view.is_none() && self.window.is_none() {
            return Err(VlcError::NoObj);
        }
        self.set_os_handle(wnd);
        Ok(())
    }

    /// Reparents the window or vout view under `new_parent` and applies `(x, y, w, h)`.
    pub fn reparent(&mut self, new_parent: Option<&MacOSXWindow>, x: i32, y: i32, w: i32, h: i32) {
        let prev_parent = self.parent_window.take();
        let next_parent = new_parent.and_then(|p| p.window.clone());

        if let Some(ref view) = self.vout_view {
            let view_id = view.borrow().id;
            if let Some(ref old_p) = prev_parent {
                old_p
                    .borrow()
                    .content_view
                    .borrow_mut()
                    .subviews
                    .retain(|(id, _)| *id != view_id);
            }
            view.borrow_mut().superview_id = None;

            if let Some(ref new_p) = next_parent {
                let parent_content = new_p.borrow().content_view.clone();
                view.borrow_mut().superview_id = Some(parent_content.borrow().id);
                parent_content
                    .borrow_mut()
                    .subviews
                    .push((view_id, WindowOrderingMode::Below));
            }
        } else if let Some(ref win) = self.window {
            let win_id = win.borrow().id;
            if let Some(ref old_p) = prev_parent {
                old_p.borrow_mut().remove_child_window(win_id);
            }
            if let Some(ref new_p) = next_parent {
                new_p.borrow_mut().remove_child_window(win_id);
                new_p
                    .borrow_mut()
                    .add_child_window(win_id, WindowOrderingMode::Above);
            }
        }

        self.parent_window = next_parent;
        self.move_resize(x, y, w, h);
    }

    /// Invalidates a skins-coordinate dirty region and triggers display on the content view.
    pub fn invalidate_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if self.vout_view.is_some() {
            // The vout module manages its own rendering.
            return true;
        }

        if let Some(ref win) = self.window {
            let content_view = win.borrow().content_view.clone();
            let mut cv = content_view.borrow_mut();
            let rect = skins_to_cocoa_rect(x, y, w, h, cv.bounds.height);
            cv.invalidate_and_display(rect);
        }

        true
    }
}

impl Drop for MacOSXWindow {
    fn drop(&mut self) {
        self.drop_target = None;

        if let Some(ref win) = self.window {
            let win_id = win.borrow().id;
            self.host.borrow_mut().window_map.remove(&win_id);
        }

        if let Some(ref view) = self.vout_view {
            let view_id = view.borrow().id;
            if let Some(ref parent) = self.parent_window {
                parent
                    .borrow()
                    .content_view
                    .borrow_mut()
                    .subviews
                    .retain(|(id, _)| *id != view_id);
            }
            view.borrow_mut().superview_id = None;
            self.vout_view = None;
        } else if let Some(ref win) = self.window {
            let win_id = win.borrow().id;
            if let Some(ref parent) = self.parent_window {
                parent.borrow_mut().remove_child_window(win_id);
            }
            win.borrow_mut().close();
            self.window = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MaskRect {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    }

    impl HitTestGraphics for MaskRect {
        fn hit(&self, x: i32, y: i32) -> bool {
            x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
        }
    }

    #[test]
    fn coordinate_conversion_and_hit_testing() {
        // Screen height 1000, window at top-left (10, 20), size 200x100 -> Cocoa y = 1000 - 20 - 100 = 880
        let rect = skins_to_cocoa_rect(10, 20, 200, 100, 1000.0);
        assert_eq!(rect, NsRect::new(10.0, 880.0, 200.0, 100.0));

        let mut view = NativeView::new_skins_content_view(1, NsRect::new(0.0, 0.0, 200.0, 100.0));
        view.update_tracking_areas(Some(42));
        assert_eq!(
            view.tracking_area.as_ref().map(|t| t.options),
            Some(tracking_options::SKINS_DEFAULT)
        );

        view.set_hit_test_graphics(Some(Rc::new(MaskRect {
            x0: 10,
            y0: 10,
            x1: 50,
            y1: 50,
        })));
        // Cocoa local y = 75 corresponds to skins y = 100 - 75 = 25 (inside [10, 50))
        assert!(view.hit_test(NsPoint::new(20.0, 75.0)));
        // Cocoa local y = 95 corresponds to skins y = 100 - 95 = 5 (outside [10, 50))
        assert!(!view.hit_test(NsPoint::new(20.0, 95.0)));
    }

    #[test]
    fn top_and_fullscreen_window_lifecycle_and_events() {
        let host = Rc::new(RefCell::new(MacOSXHostContext::new(NsRect::new(
            0.0, 0.0, 1440.0, 900.0,
        ))));
        let gw = Rc::new(RefCell::new(GenericWindow::new(7, 640, 480)));

        let fs = MacOSXWindow::new(
            host.clone(),
            gw.clone(),
            true,
            true,
            None,
            WindowType::FullscreenWindow,
        );
        let win = fs.ns_window().expect("fullscreen window created");
        {
            let w = win.borrow();
            assert_eq!(w.level, window_level::FULLSCREEN_ABOVE_MAIN_MENU);
            assert_eq!(w.background_color, WindowColor::Black);
            assert!(w.opaque);
            assert_eq!(w.collection_behavior, collection_behavior::STATIONARY);
            assert!(!w.delegate.window_should_close());
        }

        fs.show();
        assert_eq!(
            host.borrow().presentation_options,
            presentation_options::HIDE_DOCK | presentation_options::HIDE_MENU_BAR
        );
        let events = gw.borrow_mut().drain_events();
        assert_eq!(
            events,
            vec![
                SkinsWindowEvent::Focus { gained: true },
                SkinsWindowEvent::Refresh {
                    x: 0,
                    y: 0,
                    width: 640,
                    height: 480,
                }
            ]
        );

        fs.hide();
        assert_eq!(
            host.borrow().presentation_options,
            presentation_options::DEFAULT
        );
        assert_eq!(
            gw.borrow_mut().drain_events(),
            vec![SkinsWindowEvent::Focus { gained: false }]
        );

        drop(fs);
        assert!(host.borrow().window_map.is_empty());
    }

    #[test]
    fn vout_window_reparent_opacity_and_os_handle() {
        let host = Rc::new(RefCell::new(MacOSXHostContext::default()));
        let parent_gw1 = Rc::new(RefCell::new(GenericWindow::new(1, 800, 600)));
        let parent_gw2 = Rc::new(RefCell::new(GenericWindow::new(2, 1024, 768)));
        let vout_gw = Rc::new(RefCell::new(GenericWindow::new(3, 320, 240)));

        let parent1 = MacOSXWindow::new(
            host.clone(),
            parent_gw1,
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        parent1.move_resize(0, 0, 800, 600);

        let parent2 = MacOSXWindow::new(
            host.clone(),
            parent_gw2,
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        parent2.move_resize(0, 0, 1024, 768);

        let mut vout = MacOSXWindow::new(
            host.clone(),
            vout_gw,
            false,
            false,
            Some(&parent1),
            WindowType::VoutWindow,
        );
        assert!(vout.ns_window().is_none());
        let view = vout.vout_view().expect("vout view created");
        assert!(view.borrow().hidden);

        vout.reparent(Some(&parent2), 100, 50, 320, 240);
        // parent2 height = 768 -> y = 768 - 50 - 240 = 478
        assert_eq!(view.borrow().frame, NsRect::new(100.0, 478.0, 320.0, 240.0));
        assert!(
            parent1
                .ns_window()
                .unwrap()
                .borrow()
                .content_view
                .borrow()
                .subviews
                .is_empty()
        );
        assert_eq!(
            parent2
                .ns_window()
                .unwrap()
                .borrow()
                .content_view
                .borrow()
                .subviews
                .len(),
            1
        );

        vout.set_opacity(128);
        assert!((view.borrow().alpha_value - (128.0 / 255.0)).abs() < 1e-12);

        let mut handle = VlcWindowHandle::default();
        vout.try_set_os_handle(&mut handle).expect("valid vout handle");
        assert_eq!(handle.window_type, Some(VlcWindowType::NsObject));
        assert!(handle.has_double_click);
        assert_eq!(handle.nsobject_id, Some(view.borrow().id));
    }

    #[test]
    fn toggle_on_top_and_invalidate_rect() {
        let host = Rc::new(RefCell::new(MacOSXHostContext::default()));
        let gw = Rc::new(RefCell::new(GenericWindow::new(9, 400, 300)));
        let win = MacOSXWindow::new(
            host,
            gw,
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        win.move_resize(50, 60, 400, 300);
        win.toggle_on_top(true);
        assert_eq!(
            win.ns_window().unwrap().borrow().level,
            window_level::FLOATING
        );
        win.toggle_on_top(false);
        assert_eq!(win.ns_window().unwrap().borrow().level, window_level::NORMAL);

        assert!(win.invalidate_rect(10, 20, 30, 40));
        let ns_win = win.ns_window().unwrap();
        let cv = ns_win.borrow().content_view.clone();
        let cv_ref = cv.borrow();
        assert_eq!(cv_ref.display_count, 1);
        // bounds height = 300 -> y = 300 - 20 - 40 = 240
        assert_eq!(cv_ref.dirty_rects, vec![NsRect::new(10.0, 240.0, 30.0, 40.0)]);
    }
}
