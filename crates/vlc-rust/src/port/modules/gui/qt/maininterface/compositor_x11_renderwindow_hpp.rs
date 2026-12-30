//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/maininterface/compositor_x11_renderwindow.hpp`
//!
//! Upstream provenance:
//! - Original copyright: (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream `COPYING` / `COPYING.LIB`)
//!
//! Provides the X11 composited render window types and state machines:
//! - [`RenderTask`]: offscreen interface/video surface blending and back-texture management
//! - [`X11DamageObserver`]: separate-connection XDamage event listener
//! - [`CompositorX11RenderWindow`]: window lifecycle, geometry, acrylic, and extended-frame orchestration

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// X11 atom name used by GTK/KWin/XFCE/Enlightenment for client-side extended frame margins.
pub const GTK_FRAME_EXTENTS_ATOM: &str = "_GTK_FRAME_EXTENTS";

/// Backing-store size alignment (in pixels) used when growing the render surface.
pub const RENDER_SIZE_ALIGNMENT: i32 = 128;

/// Null XCB resource identifier (`XCB_NONE`).
pub const XCB_NONE: u32 = 0;

/// Event offset for `XCB_DAMAGE_NOTIFY` relative to the XDamage base event code.
pub const XCB_DAMAGE_NOTIFY_EVENT_OFFSET: u8 = 0;

/// XCB drawable identifier (`xcb_drawable_t`).
pub type XcbDrawable = u32;

/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// XCB Render picture identifier (`xcb_render_picture_t`).
pub type XcbRenderPicture = u32;

/// XCB Damage handle identifier (`xcb_damage_damage_t`).
pub type XcbDamageDamage = u32;

/// XCB atom identifier (`xcb_atom_t`).
pub type XcbAtom = u32;

/// Rounds `value` up to the next multiple of `align` (mirroring `vlc_align`).
pub const fn vlc_align(value: i32, align: i32) -> i32 {
    if align <= 1 || value <= 0 {
        return value;
    }
    let rem = value % align;
    if rem == 0 {
        value
    } else {
        value.saturating_add(align - rem)
    }
}

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    /// Creates a new [`Point`].
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    /// Invalid sentinel size matching a default-constructed `QSize(-1, -1)`.
    pub const INVALID: Self = Self {
        width: -1,
        height: -1,
    };

    /// Creates a new [`Size`].
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are non-negative (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` if either dimension is zero or negative (`QSize::isEmpty`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Scales this size by a device pixel ratio.
    pub fn scaled_by(self, device_pixel_ratio: f64) -> Self {
        if !self.is_valid() {
            return self;
        }
        Self {
            width: ((self.width as f64) * device_pixel_ratio).round() as i32,
            height: ((self.height as f64) * device_pixel_ratio).round() as i32,
        }
    }
}

/// 2D integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Creates a new [`Rect`].
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns the top-left origin of the rectangle.
    pub const fn top_left(self) -> Point {
        Point {
            x: self.x,
            y: self.y,
        }
    }

    /// Returns the size of the rectangle.
    pub const fn size(self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// Moves the top-left corner while keeping width and height unchanged (`QRect::moveTopLeft`).
    pub fn move_top_left(&mut self, pos: Point) {
        self.x = pos.x;
        self.y = pos.y;
    }

    /// Updates width and height while keeping the top-left corner unchanged (`QRect::setSize`).
    pub fn set_size(&mut self, size: Size) {
        self.width = size.width;
        self.height = size.height;
    }
}

/// Window visibility state mirroring `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowVisibility {
    #[default]
    Hidden,
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Qt interface metadata required by the X11 compositor (`qt_intf_t` subset).
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntfContext {
    pub interface_id: u64,
    pub x11_screen: i32,
    pub root_window: XcbWindow,
    pub device_pixel_ratio: f64,
}

impl Default for QtIntfContext {
    fn default() -> Self {
        Self {
            interface_id: 0,
            x11_screen: 0,
            root_window: XCB_NONE,
            device_pixel_ratio: 1.0,
        }
    }
}

/// State representing a `CompositorX11RenderClient` attached to a child window.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RenderClientState {
    pub window_id: XcbWindow,
    pub picture: XcbRenderPicture,
    pub pixmap_reset_count: u32,
}

impl RenderClientState {
    /// Creates a new client state bound to `window_id` with an initial XRender picture ID.
    pub const fn new(window_id: XcbWindow, picture: XcbRenderPicture) -> Self {
        Self {
            window_id,
            picture,
            pixmap_reset_count: 0,
        }
    }

    /// Resets the backing pixmap (`CompositorX11RenderClient::resetPixmap`).
    pub fn reset_pixmap(&mut self) {
        self.pixmap_reset_count = self.pixmap_reset_count.saturating_add(1);
    }

    /// Returns the XRender picture handle (`CompositorX11RenderClient::getPicture`).
    pub const fn get_picture(&self) -> XcbRenderPicture {
        self.picture
    }
}

/// State representing a `CompositorX11UISurface`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UiSurfaceState {
    pub window_id: XcbWindow,
    pub size: Size,
    pub offscreen_window_id: Option<XcbWindow>,
}

impl UiSurfaceState {
    /// Creates a new UI surface descriptor.
    pub const fn new(
        window_id: XcbWindow,
        size: Size,
        offscreen_window_id: Option<XcbWindow>,
    ) -> Self {
        Self {
            window_id,
            size,
            offscreen_window_id,
        }
    }
}

/// XDamage event payload polled from an X11 connection.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct X11DamageEvent {
    pub response_type: u8,
    pub damage: XcbDamageDamage,
}

/// Recorded XCB render operation emitted by [`RenderTask::render`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RenderOp {
    /// Clear the back texture using `XCB_RENDER_PICT_OP_SRC` with transparent black.
    ClearBackTexture {
        drawingarea: XcbRenderPicture,
        width: u16,
        height: u16,
    },
    /// Composite the embedded video picture using `XCB_RENDER_PICT_OP_SRC`.
    CompositeVideo {
        src: XcbRenderPicture,
        dst: XcbRenderPicture,
        rect: Rect,
    },
    /// Composite the Qt UI interface picture using `XCB_RENDER_PICT_OP_OVER`.
    CompositeInterface {
        src: XcbRenderPicture,
        dst: XcbRenderPicture,
        size: Size,
    },
    /// Trigger exposure of the destination window via `xcb_clear_area`.
    ClearArea { window: XcbDrawable },
}

/// Pure-Rust abstraction over the XCB connection operations used by the X11 render window.
pub trait X11Backend {
    fn flush(&mut self);
    fn generate_id(&mut self) -> u32;
    fn connection_fd(&self) -> i32;
    fn query_damage_extension(&self) -> Option<u8>;
    fn create_damage(&mut self, damage: XcbDamageDamage, drawable: XcbDrawable) -> VlcResult<()>;
    fn destroy_damage(&mut self, damage: XcbDamageDamage);
    fn poll_damage_events(&mut self) -> Vec<X11DamageEvent>;
    fn create_back_texture(&mut self, wid: XcbDrawable, size: Size) -> VlcResult<XcbRenderPicture>;
    fn free_picture(&mut self, picture: XcbRenderPicture);
    fn record_render_op(&mut self, op: RenderOp);
    fn wm_screen_has_compositor(&self, screen: i32) -> bool;
    fn wm_net_support(&self, root_window: XcbWindow, atom_name: &str) -> bool;
    fn set_gtk_frame_extents(&mut self, wid: XcbWindow, margins: [u32; 4]);
}

/// Deterministic in-memory [`X11Backend`] for headless execution and unit verification.
#[derive(Debug, Clone)]
pub struct VirtualX11Backend {
    pub next_xid: u32,
    pub conn_fd: i32,
    pub xdamage_base_event: Option<u8>,
    pub has_compositor: bool,
    pub supports_gtk_frame_extents: bool,
    pub flush_count: u32,
    pub active_damages: Vec<(XcbDamageDamage, XcbDrawable)>,
    pub pending_events: Vec<X11DamageEvent>,
    pub allocated_pictures: Vec<(XcbRenderPicture, XcbDrawable, Size)>,
    pub render_ops: Vec<RenderOp>,
    pub gtk_frame_extents: Option<(XcbWindow, [u32; 4])>,
}

impl Default for VirtualX11Backend {
    fn default() -> Self {
        Self {
            next_xid: 100,
            conn_fd: 3,
            xdamage_base_event: Some(90),
            has_compositor: true,
            supports_gtk_frame_extents: true,
            flush_count: 0,
            active_damages: Vec::new(),
            pending_events: Vec::new(),
            allocated_pictures: Vec::new(),
            render_ops: Vec::new(),
            gtk_frame_extents: None,
        }
    }
}

impl X11Backend for VirtualX11Backend {
    fn flush(&mut self) {
        self.flush_count = self.flush_count.saturating_add(1);
    }

    fn generate_id(&mut self) -> u32 {
        let id = self.next_xid;
        self.next_xid = self.next_xid.saturating_add(1);
        id
    }

    fn connection_fd(&self) -> i32 {
        self.conn_fd
    }

    fn query_damage_extension(&self) -> Option<u8> {
        self.xdamage_base_event
    }

    fn create_damage(&mut self, damage: XcbDamageDamage, drawable: XcbDrawable) -> VlcResult<()> {
        if damage == XCB_NONE || drawable == XCB_NONE {
            return Err(VlcError::InvalidArg(
                "damage and drawable IDs must be non-zero".to_owned(),
            ));
        }
        self.active_damages.push((damage, drawable));
        Ok(())
    }

    fn destroy_damage(&mut self, damage: XcbDamageDamage) {
        self.active_damages.retain(|(id, _)| *id != damage);
    }

    fn poll_damage_events(&mut self) -> Vec<X11DamageEvent> {
        std::mem::take(&mut self.pending_events)
    }

    fn create_back_texture(&mut self, wid: XcbDrawable, size: Size) -> VlcResult<XcbRenderPicture> {
        if wid == XCB_NONE || size.is_empty() {
            return Err(VlcError::InvalidArg(
                "invalid window or surface size for back texture".to_owned(),
            ));
        }
        let pic = self.generate_id();
        self.allocated_pictures.push((pic, wid, size));
        Ok(pic)
    }

    fn free_picture(&mut self, picture: XcbRenderPicture) {
        self.allocated_pictures.retain(|(id, _, _)| *id != picture);
    }

    fn record_render_op(&mut self, op: RenderOp) {
        self.render_ops.push(op);
    }

    fn wm_screen_has_compositor(&self, _screen: i32) -> bool {
        self.has_compositor
    }

    fn wm_net_support(&self, _root_window: XcbWindow, atom_name: &str) -> bool {
        atom_name == GTK_FRAME_EXTENTS_ATOM && self.supports_gtk_frame_extents
    }

    fn set_gtk_frame_extents(&mut self, wid: XcbWindow, margins: [u32; 4]) {
        self.gtk_frame_extents = Some((wid, margins));
    }
}

/// Offscreen surface compositor task (`vlc::RenderTask`).
///
/// Grabs the offscreen surfaces from the interface and video windows and blends them
/// into the window's backing XRender picture whenever either surface updates.
#[derive(Debug)]
pub struct RenderTask {
    intf: QtIntfContext,
    picture_lock: Arc<Mutex<()>>,
    drawingarea: XcbRenderPicture,
    render_size: Size,
    resize_requested: bool,
    wid: XcbDrawable,
    refresh_request_id: u32,
    video_position: Rect,
    interface_size: Size,
    video_client: Option<RenderClientState>,
    video_embed: bool,
    interface_client: Option<RenderClientState>,
    has_acrylic: bool,
    has_extended_frame: bool,
    visible: bool,
    pending_refresh_signals: Vec<u32>,
}

impl RenderTask {
    /// Creates a new [`RenderTask`] for drawable `wid`.
    pub fn new(
        intf: QtIntfContext,
        wid: XcbDrawable,
        picture_lock: Arc<Mutex<()>>,
    ) -> VlcResult<Self> {
        if wid == XCB_NONE {
            return Err(VlcError::InvalidArg(
                "RenderTask requires a non-zero window drawable ID".to_owned(),
            ));
        }
        Ok(Self {
            intf,
            picture_lock,
            drawingarea: XCB_NONE,
            render_size: Size::INVALID,
            resize_requested: true,
            wid,
            refresh_request_id: 0,
            video_position: Rect::default(),
            interface_size: Size::default(),
            video_client: None,
            video_embed: false,
            interface_client: None,
            has_acrylic: false,
            has_extended_frame: false,
            visible: true,
            pending_refresh_signals: Vec::new(),
        })
    }

    /// Returns the associated interface context.
    pub fn intf(&self) -> &QtIntfContext {
        &self.intf
    }

    /// Returns the current backing render size.
    pub const fn render_size(&self) -> Size {
        self.render_size
    }

    /// Returns the current refresh request generation counter.
    pub const fn refresh_request_id(&self) -> u32 {
        self.refresh_request_id
    }

    /// Returns `true` if video embedding is enabled.
    pub const fn is_video_embedded(&self) -> bool {
        self.video_embed
    }

    /// Returns the cached video composition rectangle.
    pub const fn video_position(&self) -> Rect {
        self.video_position
    }

    /// Returns the cached interface surface size.
    pub const fn interface_size(&self) -> Size {
        self.interface_size
    }

    /// Drains pending `requestRefreshInternal(requestId)` signal emissions.
    pub fn drain_refresh_signals(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pending_refresh_signals)
    }

    /// Composites the video and interface surfaces into the backing texture (`RenderTask::render`).
    pub fn render(
        &mut self,
        backend: &mut dyn X11Backend,
        request_id: u32,
    ) -> VlcResult<bool> {
        if request_id != self.refresh_request_id {
            return Ok(false);
        }
        if !self.visible {
            return Ok(false);
        }
        if self.interface_client.is_none() {
            return Err(VlcError::NoObj);
        }

        backend.flush();
        let drawingarea = self.get_back_texture(backend)?;
        if drawingarea == XCB_NONE {
            return Err(VlcError::Generic(
                "failed to obtain XRender backing texture".to_owned(),
            ));
        }

        if self.has_acrylic || self.has_extended_frame {
            let width = u16::try_from(self.render_size.width).map_err(|_| {
                VlcError::InvalidArg("render width out of uint16 range".to_owned())
            })?;
            let height = u16::try_from(self.render_size.height).map_err(|_| {
                VlcError::InvalidArg("render height out of uint16 range".to_owned())
            })?;
            backend.record_render_op(RenderOp::ClearBackTexture {
                drawingarea,
                width,
                height,
            });
        }

        {
            let _guard = self
                .picture_lock
                .lock()
                .map_err(|_| VlcError::Generic("picture lock poisoned".to_owned()))?;

            if self.video_embed {
                let video_client = self.video_client.as_ref().ok_or(VlcError::NoObj)?;
                let pic = video_client.get_picture();
                if pic != XCB_NONE {
                    backend.record_render_op(RenderOp::CompositeVideo {
                        src: pic,
                        dst: drawingarea,
                        rect: self.video_position,
                    });
                }
            }

            if let Some(iface_client) = self.interface_client.as_ref() {
                let pic = iface_client.get_picture();
                if pic != XCB_NONE {
                    backend.record_render_op(RenderOp::CompositeInterface {
                        src: pic,
                        dst: drawingarea,
                        size: self.interface_size,
                    });
                }
            }
        }

        backend.record_render_op(RenderOp::ClearArea { window: self.wid });
        self.refresh_request_id = self.refresh_request_id.wrapping_add(1);
        Ok(true)
    }

    /// Updates the backing render size when the window grows (`RenderTask::onWindowSizeChanged`).
    pub fn on_window_size_changed(&mut self, new_size: Size) -> VlcResult<()> {
        if self.render_size.is_valid()
            && new_size.width <= self.render_size.width
            && new_size.height <= self.render_size.height
        {
            return Ok(());
        }

        if !self.render_size.is_valid() {
            self.render_size = new_size;
        } else {
            self.render_size = Size::new(
                vlc_align(new_size.width, RENDER_SIZE_ALIGNMENT),
                vlc_align(new_size.height, RENDER_SIZE_ALIGNMENT),
            );
        }

        if self.render_size.width < 0
            || self.render_size.width > i32::from(u16::MAX)
            || self.render_size.height < 0
            || self.render_size.height > i32::from(u16::MAX)
        {
            return Err(VlcError::InvalidArg(
                "render size exceeds X11 uint16 bounds".to_owned(),
            ));
        }

        self.resize_requested = true;
        Ok(())
    }

    /// Emits `requestRefreshInternal` for the current generation (`RenderTask::requestRefresh`).
    pub fn request_refresh(&mut self) {
        self.pending_refresh_signals.push(self.refresh_request_id);
    }

    /// Updates the interface render client (`RenderTask::onInterfaceSurfaceChanged`).
    pub fn on_interface_surface_changed(&mut self, client: Option<RenderClientState>) {
        self.interface_client = client;
    }

    /// Updates the video render client (`RenderTask::onVideoSurfaceChanged`).
    pub fn on_video_surface_changed(&mut self, client: Option<RenderClientState>) {
        self.video_client = client;
    }

    /// Enables or disables video surface embedding (`RenderTask::onRegisterVideoWindow`).
    pub fn on_register_video_window(&mut self, surface: u32) {
        self.video_embed = surface != 0;
    }

    /// Updates the video rectangle and requests a refresh on change (`RenderTask::onVideoPositionChanged`).
    pub fn on_video_position_changed(&mut self, position: Rect) {
        if self.video_position == position {
            return;
        }
        self.video_position = position;
        self.pending_refresh_signals.push(self.refresh_request_id);
    }

    /// Updates the cached interface size (`RenderTask::onInterfaceSizeChanged`).
    pub fn on_interface_size_changed(&mut self, size: Size) {
        if self.interface_size == size {
            return;
        }
        self.interface_size = size;
    }

    /// Updates window visibility (`RenderTask::onVisibilityChanged`).
    pub fn on_visibility_changed(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Enables or disables acrylic background clearing (`RenderTask::onAcrylicChanged`).
    pub fn on_acrylic_changed(&mut self, enabled: bool) {
        self.has_acrylic = enabled;
    }

    /// Enables or disables extended frame clearing (`RenderTask::onExtendedFrameChanged`).
    pub fn on_extended_frame_changed(&mut self, enabled: bool) {
        self.has_extended_frame = enabled;
    }

    /// Allocates or returns the cached XRender backing picture (`RenderTask::getBackTexture`).
    fn get_back_texture(&mut self, backend: &mut dyn X11Backend) -> VlcResult<XcbRenderPicture> {
        if self.drawingarea != XCB_NONE && !self.resize_requested {
            return Ok(self.drawingarea);
        }

        if self.drawingarea != XCB_NONE {
            backend.free_picture(self.drawingarea);
            self.drawingarea = XCB_NONE;
        }

        let picture = backend.create_back_texture(self.wid, self.render_size)?;
        self.drawingarea = picture;
        self.resize_requested = false;
        Ok(self.drawingarea)
    }
}

/// Separate-connection XDamage observer (`vlc::X11DamageObserver`).
///
/// Registers XDamage notifications on a video surface and emits `needRefresh` so composition
/// continues even when the Qt main thread is stalled.
#[derive(Debug)]
pub struct X11DamageObserver {
    pub intf: QtIntfContext,
    pub conn_fd: i32,
    /// Active XDamage handle (`m_dammage` upstream).
    pub damage: XcbDamageDamage,
    pub xdamage_base_event: u8,
    socket_notifier_active: bool,
    need_refresh_count: usize,
}

impl X11DamageObserver {
    /// Creates a new [`X11DamageObserver`].
    pub fn new(intf: QtIntfContext) -> Self {
        Self {
            intf,
            conn_fd: 0,
            damage: XCB_NONE,
            xdamage_base_event: 0,
            socket_notifier_active: false,
            need_refresh_count: 0,
        }
    }

    /// Probes the XDamage extension and records the connection FD (`X11DamageObserver::init`).
    pub fn init(&mut self, backend: &dyn X11Backend) -> bool {
        let Some(base_event) = backend.query_damage_extension() else {
            return false;
        };
        self.xdamage_base_event = base_event;
        self.conn_fd = backend.connection_fd();
        true
    }

    /// Activates socket notification listening (`X11DamageObserver::start`).
    pub fn start(&mut self) {
        self.socket_notifier_active = true;
    }

    /// Returns `true` if the socket notifier is active.
    pub const fn is_started(&self) -> bool {
        self.socket_notifier_active
    }

    /// Registers or clears XDamage monitoring for `surface` (`X11DamageObserver::onRegisterSurfaceDamage`).
    pub fn on_register_surface_damage(
        &mut self,
        backend: &mut dyn X11Backend,
        surface: u32,
    ) -> bool {
        if self.damage != XCB_NONE {
            backend.destroy_damage(self.damage);
            self.damage = XCB_NONE;
        }
        if surface != XCB_NONE {
            let new_damage = backend.generate_id();
            if backend.create_damage(new_damage, surface).is_err() {
                return false;
            }
            self.damage = new_damage;
        }
        true
    }

    /// Polls pending X11 events and emits `needRefresh` on matching damage (`X11DamageObserver::onEvent`).
    pub fn on_event(&mut self, backend: &mut dyn X11Backend) -> bool {
        let expected_type = self
            .xdamage_base_event
            .wrapping_add(XCB_DAMAGE_NOTIFY_EVENT_OFFSET);
        let mut is_refresh_needed = false;

        for event in backend.poll_damage_events() {
            if event.response_type == expected_type && event.damage == self.damage {
                is_refresh_needed = true;
            }
        }

        if is_refresh_needed {
            self.need_refresh_count = self.need_refresh_count.saturating_add(1);
        }
        is_refresh_needed
    }

    /// Consumes and returns the number of emitted `needRefresh` signals.
    pub fn take_need_refresh_count(&mut self) -> usize {
        let count = self.need_refresh_count;
        self.need_refresh_count = 0;
        count
    }
}

/// Signals emitted by [`CompositorX11RenderWindow`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RenderWindowSignal {
    WindowSizeChanged(Size),
    RequestUiRefresh,
    VideoPositionChanged(Rect),
    VideoSurfaceChanged(Option<XcbWindow>),
    /// Upstream `visiblityChanged(bool)`.
    VisibilityChanged(bool),
    RegisterVideoWindow(u32),
    HasExtendedFrameChanged(bool),
    AcrylicChanged(bool),
}

/// X11 composited render window coordinating `RenderTask` and `X11DamageObserver`
/// (`vlc::CompositorX11RenderWindow`).
#[derive(Debug)]
pub struct CompositorX11RenderWindow {
    intf: QtIntfContext,
    render_thread_active: bool,
    render_task: Option<RenderTask>,
    damage_observer: Option<X11DamageObserver>,
    picture_lock: Arc<Mutex<()>>,
    wid: XcbWindow,
    size: Size,
    has_acrylic: bool,
    support_extended_frame: bool,
    has_extended_frame: bool,
    video_window: Option<XcbWindow>,
    video_client: Option<RenderClientState>,
    video_position: Rect,
    interface_window: Option<UiSurfaceState>,
    interface_client: Option<RenderClientState>,
    last_visibility: WindowVisibility,
    signals: Vec<RenderWindowSignal>,
}

impl CompositorX11RenderWindow {
    /// Creates a new [`CompositorX11RenderWindow`] bound to `wid`.
    pub fn new(intf: QtIntfContext, wid: XcbWindow, initial_size: Size) -> Self {
        Self {
            intf,
            render_thread_active: false,
            render_task: None,
            damage_observer: None,
            picture_lock: Arc::new(Mutex::new(())),
            wid,
            size: initial_size,
            has_acrylic: false,
            support_extended_frame: false,
            has_extended_frame: false,
            video_window: None,
            video_client: None,
            video_position: Rect::default(),
            interface_window: None,
            interface_client: None,
            last_visibility: WindowVisibility::Windowed,
            signals: Vec::new(),
        }
    }

    /// Initializes the damage observer and probes compositor/extended-frame support
    /// (`CompositorX11RenderWindow::init`).
    pub fn init(&mut self, backend: &dyn X11Backend) -> bool {
        let mut observer = X11DamageObserver::new(self.intf.clone());
        if !observer.init(backend) {
            return false;
        }
        self.damage_observer = Some(observer);

        if self.intf.x11_screen != 0 && !backend.wm_screen_has_compositor(self.intf.x11_screen) {
            return true;
        }

        if backend.wm_net_support(self.intf.root_window, GTK_FRAME_EXTENTS_ATOM) {
            self.support_extended_frame = true;
        }

        true
    }

    /// Creates and initializes the render task and starts the damage observer
    /// (`CompositorX11RenderWindow::startRendering`).
    pub fn start_rendering(&mut self, backend: &mut dyn X11Backend) -> VlcResult<bool> {
        if self.interface_window.is_none() {
            return Err(VlcError::NoObj);
        }

        let mut task = RenderTask::new(
            self.intf.clone(),
            self.wid,
            Arc::clone(&self.picture_lock),
        )?;
        task.on_interface_surface_changed(self.interface_client.clone());
        task.on_video_surface_changed(self.video_client.clone());
        task.on_window_size_changed(self.size.scaled_by(self.intf.device_pixel_ratio))?;
        task.on_acrylic_changed(self.has_acrylic);
        task.on_extended_frame_changed(self.has_extended_frame);

        if let Some(observer) = self.damage_observer.as_mut() {
            observer.start();
        } else {
            let mut observer = X11DamageObserver::new(self.intf.clone());
            if observer.init(backend) {
                observer.start();
            }
            self.damage_observer = Some(observer);
        }

        self.render_task = Some(task);
        self.render_thread_active = true;
        Ok(true)
    }

    /// Stops rendering and tears down client state (`CompositorX11RenderWindow::stopRendering`).
    pub fn stop_rendering(&mut self, backend: &mut dyn X11Backend) {
        if let Some(observer) = self.damage_observer.as_mut() {
            observer.on_register_surface_damage(backend, XCB_NONE);
        }
        self.render_thread_active = false;
        self.render_task = None;
        self.video_client = None;
        self.video_window = None;
        self.interface_client = None;
        self.interface_window = None;
    }

    /// Updates the embedded video origin (`CompositorX11RenderWindow::setVideoPosition`).
    pub fn set_video_position(&mut self, position: Point, signal_change: bool) {
        if self.video_window.is_some() && self.video_client.is_some() {
            self.video_position.move_top_left(position);
            if signal_change {
                self.signals
                    .push(RenderWindowSignal::VideoPositionChanged(self.video_position));
            }
        }
    }

    /// Updates the embedded video size and resets client pixmaps (`CompositorX11RenderWindow::setVideoSize`).
    pub fn set_video_size(
        &mut self,
        backend: &mut dyn X11Backend,
        size: Size,
        signal_change: bool,
    ) -> VlcResult<()> {
        if self.video_window.is_some() && self.video_client.is_some() {
            {
                let _guard = self
                    .picture_lock
                    .lock()
                    .map_err(|_| VlcError::Generic("picture lock poisoned".to_owned()))?;
                backend.flush();
                if let Some(client) = self.video_client.as_mut() {
                    client.reset_pixmap();
                    let _ = client.get_picture();
                }
            }
            self.video_position
                .set_size(size.scaled_by(self.intf.device_pixel_ratio));
            if signal_change {
                self.signals
                    .push(RenderWindowSignal::VideoPositionChanged(self.video_position));
            }
        }
        Ok(())
    }

    /// Updates both position and/or size atomically (`CompositorX11RenderWindow::setVideoGeometry`).
    pub fn set_video_geometry(
        &mut self,
        backend: &mut dyn X11Backend,
        position: Option<Point>,
        size: Option<Size>,
    ) -> VlcResult<()> {
        match (position, size) {
            (Some(pos), Some(sz)) => {
                self.set_video_size(backend, sz, false)?;
                self.set_video_position(pos, true);
            }
            (None, Some(sz)) => {
                self.set_video_size(backend, sz, true)?;
            }
            (Some(pos), None) => {
                self.set_video_position(pos, true);
            }
            (None, None) => {}
        }
        Ok(())
    }

    /// Returns whether acrylic transparency is enabled (`CompositorX11RenderWindow::hasAcrylic`).
    pub const fn has_acrylic(&self) -> bool {
        self.has_acrylic
    }

    /// Enables or disables acrylic transparency (`CompositorX11RenderWindow::setAcrylic`).
    pub fn set_acrylic(&mut self, value: bool) {
        if self.has_acrylic == value {
            return;
        }
        self.has_acrylic = value;
        self.signals.push(RenderWindowSignal::AcrylicChanged(value));
    }

    /// Returns whether the WM supports extended frame extents (`CompositorX11RenderWindow::supportExtendedFrame`).
    pub const fn support_extended_frame(&self) -> bool {
        self.support_extended_frame
    }

    /// Returns whether extended frame extents are currently active.
    pub const fn has_extended_frame(&self) -> bool {
        self.has_extended_frame
    }

    /// Attaches a video child window (`CompositorX11RenderWindow::setVideoWindow`).
    pub fn set_video_window(&mut self, backend: &mut dyn X11Backend, window_id: XcbWindow) {
        backend.flush();
        let picture = backend.generate_id();
        self.video_client = Some(RenderClientState::new(window_id, picture));
        self.video_position = Rect::new(0, 0, 0, 0);
        self.video_window = Some(window_id);
        self.signals
            .push(RenderWindowSignal::VideoSurfaceChanged(Some(window_id)));
    }

    /// Attaches the Qt UI surface (`CompositorX11RenderWindow::setInterfaceWindow`).
    pub fn set_interface_window(&mut self, backend: &mut dyn X11Backend, surface: UiSurfaceState) {
        backend.flush();
        let picture = backend.generate_id();
        self.interface_client = Some(RenderClientState::new(surface.window_id, picture));
        self.interface_window = Some(surface);
    }

    /// Enables video surface embedding (`CompositorX11RenderWindow::enableVideoWindow`).
    pub fn enable_video_window(&mut self) {
        if let Some(wid) = self.video_window {
            self.signals
                .push(RenderWindowSignal::RegisterVideoWindow(wid));
        }
    }

    /// Disables video surface embedding (`CompositorX11RenderWindow::disableVideoWindow`).
    pub fn disable_video_window(&mut self) {
        if self.video_window.is_some() {
            self.signals
                .push(RenderWindowSignal::RegisterVideoWindow(XCB_NONE));
        }
    }

    /// Returns the offscreen QQuickWindow handle if an interface surface is attached
    /// (`CompositorX11RenderWindow::getOffscreenWindow`).
    pub fn get_offscreen_window(&self) -> Option<XcbWindow> {
        self.interface_window
            .as_ref()
            .and_then(|surface| surface.offscreen_window_id)
    }

    /// Handles window exposure (`CompositorX11RenderWindow::exposeEvent`).
    pub fn expose_event(&mut self, backend: &mut dyn X11Backend) -> VlcResult<()> {
        self.reset_client_pixmaps(backend)?;
        self.signals.push(RenderWindowSignal::RequestUiRefresh);
        Ok(())
    }

    /// Handles window resize (`CompositorX11RenderWindow::resizeEvent`).
    pub fn resize_event(&mut self, backend: &mut dyn X11Backend, new_size: Size) -> VlcResult<()> {
        self.size = new_size;
        self.reset_client_pixmaps(backend)?;
        let scaled = new_size.scaled_by(self.intf.device_pixel_ratio);
        self.signals
            .push(RenderWindowSignal::WindowSizeChanged(scaled));
        self.signals.push(RenderWindowSignal::RequestUiRefresh);
        Ok(())
    }

    /// Handles window show (`CompositorX11RenderWindow::showEvent`).
    pub fn show_event(&mut self, backend: &mut dyn X11Backend) -> VlcResult<()> {
        self.reset_client_pixmaps(backend)?;
        self.signals
            .push(RenderWindowSignal::VisibilityChanged(true));
        self.signals.push(RenderWindowSignal::RequestUiRefresh);
        Ok(())
    }

    /// Handles window hide (`CompositorX11RenderWindow::hideEvent`).
    pub fn hide_event(&mut self) {
        self.signals
            .push(RenderWindowSignal::VisibilityChanged(false));
    }

    /// Handles `QWindow::visibilityChanged` transitions including KWin minimize-restore quirk.
    pub fn handle_visibility_changed(
        &mut self,
        backend: &mut dyn X11Backend,
        visibility: WindowVisibility,
    ) -> VlcResult<()> {
        if visibility == WindowVisibility::Minimized {
            self.signals
                .push(RenderWindowSignal::VisibilityChanged(false));
        } else if self.last_visibility == WindowVisibility::Minimized
            && visibility != WindowVisibility::Hidden
        {
            self.reset_client_pixmaps(backend)?;
            self.signals
                .push(RenderWindowSignal::VisibilityChanged(true));
            self.signals.push(RenderWindowSignal::RequestUiRefresh);
        }
        self.last_visibility = visibility;
        Ok(())
    }

    /// Updates `_GTK_FRAME_EXTENTS` X11 property when window margin changes
    /// (`CompositorX11RenderWindow::onWindowExtendedMarginChanged`).
    pub fn on_window_extended_margin_changed(
        &mut self,
        backend: &mut dyn X11Backend,
        margin: u32,
    ) {
        let scaled = ((margin as f64) * self.intf.device_pixel_ratio).round() as u32;
        let val = [scaled, scaled, scaled, scaled];
        backend.set_gtk_frame_extents(self.wid, val);
        self.set_has_extended_frame(margin != 0);
    }

    /// Returns a mutable reference to the active [`RenderTask`], if started.
    pub fn render_task_mut(&mut self) -> Option<&mut RenderTask> {
        self.render_task.as_mut()
    }

    /// Returns a mutable reference to the [`X11DamageObserver`], if initialized.
    pub fn damage_observer_mut(&mut self) -> Option<&mut X11DamageObserver> {
        self.damage_observer.as_mut()
    }

    /// Returns `true` if the render thread/task loop is active.
    pub const fn is_rendering(&self) -> bool {
        self.render_thread_active
    }

    /// Drains all signals emitted by this render window.
    pub fn drain_signals(&mut self) -> Vec<RenderWindowSignal> {
        std::mem::take(&mut self.signals)
    }

    fn reset_client_pixmaps(&mut self, backend: &mut dyn X11Backend) -> VlcResult<()> {
        let _guard = self
            .picture_lock
            .lock()
            .map_err(|_| VlcError::Generic("picture lock poisoned".to_owned()))?;
        backend.flush();
        if let Some(client) = self.interface_client.as_mut() {
            client.reset_pixmap();
            let _ = client.get_picture();
        }
        if let Some(client) = self.video_client.as_mut() {
            client.reset_pixmap();
            let _ = client.get_picture();
        }
        Ok(())
    }

    fn set_has_extended_frame(&mut self, has_extended_frame: bool) {
        if has_extended_frame == self.has_extended_frame {
            return;
        }
        self.has_extended_frame = has_extended_frame;
        self.signals
            .push(RenderWindowSignal::HasExtendedFrameChanged(has_extended_frame));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_task_size_alignment_and_blend() {
        let mut backend = VirtualX11Backend::default();
        let lock = Arc::new(Mutex::new(()));
        let mut task = RenderTask::new(QtIntfContext::default(), 42, lock).unwrap();

        task.on_window_size_changed(Size::new(640, 360)).unwrap();
        assert_eq!(task.render_size(), Size::new(640, 360));

        // Shrinking does not reallocate.
        task.on_window_size_changed(Size::new(320, 240)).unwrap();
        assert_eq!(task.render_size(), Size::new(640, 360));

        // Growing aligns to 128-pixel boundaries.
        task.on_window_size_changed(Size::new(641, 361)).unwrap();
        assert_eq!(task.render_size(), Size::new(768, 384));

        task.on_interface_surface_changed(Some(RenderClientState::new(10, 11)));
        task.on_interface_size_changed(Size::new(641, 361));
        task.on_video_surface_changed(Some(RenderClientState::new(20, 21)));
        task.on_register_video_window(20);
        task.on_video_position_changed(Rect::new(10, 20, 300, 200));
        task.on_acrylic_changed(true);

        // Stale request ID is ignored.
        assert!(!task.render(&mut backend, 99).unwrap());
        // Matching request ID composites video + UI + clear_area and increments generation.
        assert!(task.render(&mut backend, 0).unwrap());
        assert_eq!(task.refresh_request_id(), 1);
        assert_eq!(backend.render_ops.len(), 4);
    }

    #[test]
    fn test_damage_observer_registration_and_events() {
        let mut backend = VirtualX11Backend::default();
        let mut observer = X11DamageObserver::new(QtIntfContext::default());
        assert!(observer.init(&backend));
        observer.start();
        assert!(observer.is_started());

        assert!(observer.on_register_surface_damage(&mut backend, 500));
        let dmg_id = observer.damage;
        assert_ne!(dmg_id, XCB_NONE);

        // Unrelated damage event does not trigger refresh.
        backend.pending_events.push(X11DamageEvent {
            response_type: 90,
            damage: dmg_id + 1,
        });
        assert!(!observer.on_event(&mut backend));

        // Matching damage event emits needRefresh.
        backend.pending_events.push(X11DamageEvent {
            response_type: 90,
            damage: dmg_id,
        });
        assert!(observer.on_event(&mut backend));
        assert_eq!(observer.take_need_refresh_count(), 1);

        // Passing 0 destroys active damage handle.
        assert!(observer.on_register_surface_damage(&mut backend, 0));
        assert_eq!(observer.damage, XCB_NONE);
        assert!(backend.active_damages.is_empty());
    }

    #[test]
    fn test_render_window_lifecycle_geometry_and_visibility() {
        let mut backend = VirtualX11Backend::default();
        let intf = QtIntfContext {
            interface_id: 1,
            x11_screen: 0,
            root_window: 1,
            device_pixel_ratio: 2.0,
        };
        let mut win = CompositorX11RenderWindow::new(intf, 77, Size::new(800, 600));
        assert!(win.init(&backend));
        assert!(win.support_extended_frame());

        win.set_interface_window(
            &mut backend,
            UiSurfaceState::new(88, Size::new(800, 600), Some(99)),
        );
        assert_eq!(win.get_offscreen_window(), Some(99));

        win.set_video_window(&mut backend, 120);
        win.set_video_geometry(&mut backend, Some(Point::new(16, 32)), Some(Size::new(200, 100)))
            .unwrap();
        win.enable_video_window();
        win.on_window_extended_margin_changed(&mut backend, 12);

        assert!(win.start_rendering(&mut backend).unwrap());
        assert!(win.is_rendering());
        assert!(win.has_extended_frame());
        assert_eq!(backend.gtk_frame_extents, Some((77, [24, 24, 24, 24])));

        // Minimize then restore triggers client reset + visibility + refresh signals.
        win.handle_visibility_changed(&mut backend, WindowVisibility::Minimized)
            .unwrap();
        win.handle_visibility_changed(&mut backend, WindowVisibility::Windowed)
            .unwrap();
        let signals = win.drain_signals();
        assert!(signals.contains(&RenderWindowSignal::VideoPositionChanged(Rect::new(
            16, 32, 400, 200
        ))));
        assert!(signals.contains(&RenderWindowSignal::RegisterVideoWindow(120)));
        assert!(signals.contains(&RenderWindowSignal::VisibilityChanged(false)));
        assert!(signals.contains(&RenderWindowSignal::VisibilityChanged(true)));
        assert!(signals.contains(&RenderWindowSignal::RequestUiRefresh));

        win.stop_rendering(&mut backend);
        assert!(!win.is_rendering());
        assert_eq!(win.get_offscreen_window(), None);
    }
}
