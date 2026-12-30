//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_x11_renderwindow.cpp`.
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
//! Upstream license: GPL-2.0-or-later (ported for MediaStrike `vlc-rust`, LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! This module implements the X11 composited render window, offscreen backing
//! picture management (`RenderTask`), XDamage event observer (`X11DamageObserver`),
//! and window/video/UI surface orchestration (`CompositorX11RenderWindow`) using
//! safe, pure Rust with an abstracted XCB backend trait.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// X11 atom name for GTK client-side frame extents.
pub const GTK_FRAME_EXTENTS: &str = "_GTK_FRAME_EXTENTS";

/// Backing render-target size alignment granularity (pixels) on window growth.
pub const RENDER_ALIGN_GRANULARITY: i32 = 128;

/// XCB window attribute flag for background pixmap (`XCB_CW_BACK_PIXMAP`).
pub const XCB_CW_BACK_PIXMAP: u32 = 1;

/// XCB null atom (`XCB_ATOM_NONE`).
pub const XCB_ATOM_NONE: u32 = 0;

/// XCB cardinal atom (`XCB_ATOM_CARDINAL`).
pub const XCB_ATOM_CARDINAL: u32 = 6;

/// XCB property replace mode (`XCB_PROP_MODE_REPLACE`).
pub const XCB_PROP_MODE_REPLACE: u8 = 0;

/// XDamage notify event offset (`XCB_DAMAGE_NOTIFY`).
pub const XCB_DAMAGE_NOTIFY: u8 = 0;

/// XDamage raw-rectangles report level (`XCB_DAMAGE_REPORT_LEVEL_RAW_RECTANGLES`).
pub const XCB_DAMAGE_REPORT_LEVEL_RAW_RECTANGLES: u8 = 0;

/// XCB resource ID types.
pub type XcbWindow = u32;
pub type XcbDrawable = u32;
pub type XcbPixmap = u32;
pub type XcbAtom = u32;
pub type XcbVisualId = u32;
pub type XcbRenderPicture = u32;
pub type XcbRenderPictFormat = u32;
pub type XcbDamage = u32;

/// XRender picture compositing operators (`xcb_render_pict_op_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XcbRenderPictOp {
    Src,
    Over,
}

/// XRender RGBA color (`xcb_render_color_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderColor {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub alpha: u16,
}

/// XCB integer rectangle (`xcb_rectangle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbRectangle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// Simplified XCB event stream entries polled by `X11DamageObserver`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XcbEvent {
    DamageNotify {
        response_type: u8,
        damage: XcbDamage,
    },
    Other {
        response_type: u8,
    },
}

impl XcbEvent {
    pub const fn response_type(&self) -> u8 {
        match *self {
            Self::DamageNotify { response_type, .. } => response_type,
            Self::Other { response_type } => response_type,
        }
    }
}

/// 2D point mirroring `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring `QSize` (invalid when either dimension is negative).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Default for Size {
    fn default() -> Self {
        Self::invalid()
    }
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn invalid() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    pub fn scaled(&self, device_pixel_ratio: f64) -> Self {
        if !self.is_valid() {
            return *self;
        }
        Self {
            width: ((self.width as f64) * device_pixel_ratio).round() as i32,
            height: ((self.height as f64) * device_pixel_ratio).round() as i32,
        }
    }
}

/// 2D rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn move_top_left(&mut self, pos: Point) {
        self.x = pos.x;
        self.y = pos.y;
    }

    pub fn set_size(&mut self, size: Size) {
        self.width = size.width;
        self.height = size.height;
    }
}

/// Window visibility state mirroring `QWindow::Visibility`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WindowVisibility {
    #[default]
    Hidden,
    AutomaticVisibility,
    Windowed,
    Minimized,
    Maximized,
    FullScreen,
}

/// Mirrors `vlc_align(x, align)` for power-of-two alignment.
pub const fn vlc_align(value: i32, align: i32) -> i32 {
    if align <= 1 {
        return value;
    }
    value.saturating_add(align - 1) & !(align - 1)
}

/// Validates that `value` fits within `u16` (`assertUint16Range` in upstream C++).
pub fn validate_uint16_range(value: i32) -> VlcResult<u16> {
    if value < 0 || value > u16::MAX as i32 {
        return Err(VlcError::InvalidArg(format!(
            "dimension {value} out of u16 range [0, {}]",
            u16::MAX
        )));
    }
    Ok(value as u16)
}

fn to_i16_clamped(value: i32) -> i16 {
    value.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

fn to_u16_clamped(value: i32) -> u16 {
    value.clamp(0, u16::MAX as i32) as u16
}

/// Minimal `qt_intf_t` / `MainCtx` context needed by the X11 render window.
#[derive(Debug, Clone)]
pub struct QtIntfContext {
    pub main_window_dpr: f64,
    pub warnings: Vec<String>,
}

impl Default for QtIntfContext {
    fn default() -> Self {
        Self {
            main_window_dpr: 1.0,
            warnings: Vec::new(),
        }
    }
}

impl QtIntfContext {
    pub fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }
}

/// Abstracted XCB/XRender/XDamage connection interface.
pub trait XcbBackend {
    fn flush(&mut self);
    fn generate_id(&mut self) -> u32;
    fn get_window_visual(&self, wid: XcbWindow) -> VlcResult<XcbVisualId>;
    fn find_visual_format(&self, visual: XcbVisualId) -> VlcResult<(XcbRenderPictFormat, u8)>;
    fn create_pixmap_checked(
        &mut self,
        depth: u8,
        pid: XcbPixmap,
        drawable: XcbDrawable,
        width: u16,
        height: u16,
    ) -> VlcResult<()>;
    fn free_pixmap(&mut self, pid: XcbPixmap);
    fn change_window_back_pixmap_checked(
        &mut self,
        wid: XcbWindow,
        pixmap: XcbPixmap,
    ) -> VlcResult<()>;
    fn render_create_picture_checked(
        &mut self,
        picture: XcbRenderPicture,
        drawable: XcbDrawable,
        format: XcbRenderPictFormat,
    ) -> VlcResult<()>;
    fn render_free_picture(&mut self, picture: XcbRenderPicture);
    fn render_fill_rectangles(
        &mut self,
        op: XcbRenderPictOp,
        dst: XcbRenderPicture,
        color: XcbRenderColor,
        rects: &[XcbRectangle],
    );
    #[allow(clippy::too_many_arguments)]
    fn render_composite(
        &mut self,
        op: XcbRenderPictOp,
        src: XcbRenderPicture,
        mask: XcbRenderPicture,
        dst: XcbRenderPicture,
        src_x: i16,
        src_y: i16,
        mask_x: i16,
        mask_y: i16,
        dst_x: i16,
        dst_y: i16,
        width: u16,
        height: u16,
    );
    fn clear_area(
        &mut self,
        exposures: bool,
        wid: XcbWindow,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    );
    fn query_damage_extension(&self) -> Option<(bool, u8)>;
    fn get_file_descriptor(&self) -> i32;
    fn damage_create_checked(
        &mut self,
        damage: XcbDamage,
        drawable: XcbDrawable,
        level: u8,
    ) -> VlcResult<()>;
    fn damage_destroy(&mut self, damage: XcbDamage);
    fn poll_for_event(&mut self) -> Option<XcbEvent>;
    fn intern_atom(&mut self, name: &str) -> XcbAtom;
    fn wm_screen_has_compositor(&self, screen: i32) -> bool;
    fn wm_net_support(&self, root_window: XcbWindow, atom: XcbAtom) -> bool;
    fn change_property_cardinal32(
        &mut self,
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        data: &[u32],
    );
}

/// Recorded XCB operation emitted by `InMemoryXcbBackend` for verification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RecordedXcbOp {
    Flush,
    CreatePixmap {
        depth: u8,
        pid: XcbPixmap,
        drawable: XcbDrawable,
        width: u16,
        height: u16,
    },
    FreePixmap(XcbPixmap),
    SetBackPixmap {
        wid: XcbWindow,
        pixmap: XcbPixmap,
    },
    CreatePicture {
        picture: XcbRenderPicture,
        drawable: XcbDrawable,
        format: XcbRenderPictFormat,
    },
    FreePicture(XcbRenderPicture),
    FillRectangles {
        op: XcbRenderPictOp,
        dst: XcbRenderPicture,
        color: XcbRenderColor,
        rects: Vec<XcbRectangle>,
    },
    Composite {
        op: XcbRenderPictOp,
        src: XcbRenderPicture,
        dst: XcbRenderPicture,
        dst_x: i16,
        dst_y: i16,
        width: u16,
        height: u16,
    },
    ClearArea {
        exposures: bool,
        wid: XcbWindow,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    },
    DamageCreate {
        damage: XcbDamage,
        drawable: XcbDrawable,
        level: u8,
    },
    DamageDestroy(XcbDamage),
    ChangePropertyCardinal32 {
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        data: Vec<u32>,
    },
}

/// Pure-Rust in-memory XCB backend useful for headless composition and tests.
#[derive(Debug, Clone)]
pub struct InMemoryXcbBackend {
    next_id: u32,
    pub fd: i32,
    pub damage_extension: Option<(bool, u8)>,
    pub window_visuals: HashMap<XcbWindow, XcbVisualId>,
    pub visual_formats: HashMap<XcbVisualId, (XcbRenderPictFormat, u8)>,
    pub atoms: HashMap<String, XcbAtom>,
    pub compositor_screens: HashMap<i32, bool>,
    pub net_supported: HashMap<(XcbWindow, XcbAtom), bool>,
    pub properties: HashMap<(XcbWindow, XcbAtom), Vec<u32>>,
    pub events: VecDeque<XcbEvent>,
    pub ops: Vec<RecordedXcbOp>,
    pub fail_create_pixmap: bool,
    pub fail_damage_create: bool,
}

impl Default for InMemoryXcbBackend {
    fn default() -> Self {
        let mut backend = Self {
            next_id: 100,
            fd: 7,
            damage_extension: Some((true, 80)),
            window_visuals: HashMap::new(),
            visual_formats: HashMap::new(),
            atoms: HashMap::new(),
            compositor_screens: HashMap::new(),
            net_supported: HashMap::new(),
            properties: HashMap::new(),
            events: VecDeque::new(),
            ops: Vec::new(),
            fail_create_pixmap: false,
            fail_damage_create: false,
        };
        backend.visual_formats.insert(1, (32, 32));
        backend
    }
}

impl XcbBackend for InMemoryXcbBackend {
    fn flush(&mut self) {
        self.ops.push(RecordedXcbOp::Flush);
    }

    fn generate_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    fn get_window_visual(&self, wid: XcbWindow) -> VlcResult<XcbVisualId> {
        self.window_visuals
            .get(&wid)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("missing visual for window {wid}")))
    }

    fn find_visual_format(&self, visual: XcbVisualId) -> VlcResult<(XcbRenderPictFormat, u8)> {
        self.visual_formats
            .get(&visual)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("missing format for visual {visual}")))
    }

    fn create_pixmap_checked(
        &mut self,
        depth: u8,
        pid: XcbPixmap,
        drawable: XcbDrawable,
        width: u16,
        height: u16,
    ) -> VlcResult<()> {
        if self.fail_create_pixmap {
            return Err(VlcError::Io("xcb_create_pixmap failed".into()));
        }
        self.ops.push(RecordedXcbOp::CreatePixmap {
            depth,
            pid,
            drawable,
            width,
            height,
        });
        Ok(())
    }

    fn free_pixmap(&mut self, pid: XcbPixmap) {
        self.ops.push(RecordedXcbOp::FreePixmap(pid));
    }

    fn change_window_back_pixmap_checked(
        &mut self,
        wid: XcbWindow,
        pixmap: XcbPixmap,
    ) -> VlcResult<()> {
        self.ops.push(RecordedXcbOp::SetBackPixmap { wid, pixmap });
        Ok(())
    }

    fn render_create_picture_checked(
        &mut self,
        picture: XcbRenderPicture,
        drawable: XcbDrawable,
        format: XcbRenderPictFormat,
    ) -> VlcResult<()> {
        self.ops.push(RecordedXcbOp::CreatePicture {
            picture,
            drawable,
            format,
        });
        Ok(())
    }

    fn render_free_picture(&mut self, picture: XcbRenderPicture) {
        self.ops.push(RecordedXcbOp::FreePicture(picture));
    }

    fn render_fill_rectangles(
        &mut self,
        op: XcbRenderPictOp,
        dst: XcbRenderPicture,
        color: XcbRenderColor,
        rects: &[XcbRectangle],
    ) {
        self.ops.push(RecordedXcbOp::FillRectangles {
            op,
            dst,
            color,
            rects: rects.to_vec(),
        });
    }

    fn render_composite(
        &mut self,
        op: XcbRenderPictOp,
        src: XcbRenderPicture,
        _mask: XcbRenderPicture,
        dst: XcbRenderPicture,
        _src_x: i16,
        _src_y: i16,
        _mask_x: i16,
        _mask_y: i16,
        dst_x: i16,
        dst_y: i16,
        width: u16,
        height: u16,
    ) {
        self.ops.push(RecordedXcbOp::Composite {
            op,
            src,
            dst,
            dst_x,
            dst_y,
            width,
            height,
        });
    }

    fn clear_area(
        &mut self,
        exposures: bool,
        wid: XcbWindow,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    ) {
        self.ops.push(RecordedXcbOp::ClearArea {
            exposures,
            wid,
            x,
            y,
            width,
            height,
        });
    }

    fn query_damage_extension(&self) -> Option<(bool, u8)> {
        self.damage_extension
    }

    fn get_file_descriptor(&self) -> i32 {
        self.fd
    }

    fn damage_create_checked(
        &mut self,
        damage: XcbDamage,
        drawable: XcbDrawable,
        level: u8,
    ) -> VlcResult<()> {
        if self.fail_damage_create {
            return Err(VlcError::Io("xcb_damage_create failed".into()));
        }
        self.ops.push(RecordedXcbOp::DamageCreate {
            damage,
            drawable,
            level,
        });
        Ok(())
    }

    fn damage_destroy(&mut self, damage: XcbDamage) {
        self.ops.push(RecordedXcbOp::DamageDestroy(damage));
    }

    fn poll_for_event(&mut self) -> Option<XcbEvent> {
        self.events.pop_front()
    }

    fn intern_atom(&mut self, name: &str) -> XcbAtom {
        if let Some(&atom) = self.atoms.get(name) {
            return atom;
        }
        let atom = self.generate_id();
        self.atoms.insert(name.to_string(), atom);
        atom
    }

    fn wm_screen_has_compositor(&self, screen: i32) -> bool {
        self.compositor_screens.get(&screen).copied().unwrap_or(false)
    }

    fn wm_net_support(&self, root_window: XcbWindow, atom: XcbAtom) -> bool {
        self.net_supported
            .get(&(root_window, atom))
            .copied()
            .unwrap_or(false)
    }

    fn change_property_cardinal32(
        &mut self,
        mode: u8,
        wid: XcbWindow,
        property: XcbAtom,
        data: &[u32],
    ) {
        self.properties.insert((wid, property), data.to_vec());
        self.ops.push(RecordedXcbOp::ChangePropertyCardinal32 {
            mode,
            wid,
            property,
            data: data.to_vec(),
        });
    }
}

/// Client surface wrapper mirroring `CompositorX11RenderClient`.
#[derive(Debug, Clone)]
pub struct CompositorX11RenderClient {
    pub wid: XcbWindow,
    picture: XcbRenderPicture,
    pixmap: XcbPixmap,
    pub reset_count: u32,
}

impl CompositorX11RenderClient {
    pub fn new(wid: XcbWindow) -> Self {
        Self {
            wid,
            picture: 0,
            pixmap: 0,
            reset_count: 0,
        }
    }

    pub fn reset_pixmap(&mut self, conn: &mut dyn XcbBackend) {
        if self.picture != 0 {
            conn.render_free_picture(self.picture);
            self.picture = 0;
        }
        if self.pixmap != 0 {
            conn.free_pixmap(self.pixmap);
            self.pixmap = 0;
        }
        self.reset_count += 1;
    }

    pub fn get_picture(&mut self, conn: &mut dyn XcbBackend) -> XcbRenderPicture {
        if self.picture != 0 {
            return self.picture;
        }
        let Ok(visual) = conn.get_window_visual(self.wid) else {
            return 0;
        };
        let Ok((fmt, depth)) = conn.find_visual_format(visual) else {
            return 0;
        };
        let pixmap = conn.generate_id();
        if conn
            .create_pixmap_checked(depth, pixmap, self.wid, 1, 1)
            .is_err()
        {
            return 0;
        }
        let picture = conn.generate_id();
        if conn
            .render_create_picture_checked(picture, pixmap, fmt)
            .is_err()
        {
            conn.free_pixmap(pixmap);
            return 0;
        }
        self.pixmap = pixmap;
        self.picture = picture;
        picture
    }

    pub const fn current_picture(&self) -> XcbRenderPicture {
        self.picture
    }
}

/// UI surface handle mirroring `CompositorX11UISurface`.
#[derive(Debug, Clone)]
pub struct CompositorX11UISurface {
    pub wid: XcbWindow,
    pub offscreen_window: Option<XcbWindow>,
    pub size: Size,
}

impl CompositorX11UISurface {
    pub fn new(wid: XcbWindow, offscreen_window: Option<XcbWindow>, size: Size) -> Self {
        Self {
            wid,
            offscreen_window,
            size,
        }
    }

    pub const fn win_id(&self) -> XcbWindow {
        self.wid
    }

    pub const fn get_offscreen_window(&self) -> Option<XcbWindow> {
        self.offscreen_window
    }
}

/// Video window handle mirroring `QWindow` for embedded video.
#[derive(Debug, Clone)]
pub struct VideoWindowHandle {
    pub wid: XcbWindow,
    pub size: Size,
}

impl VideoWindowHandle {
    pub fn new(wid: XcbWindow, size: Size) -> Self {
        Self { wid, size }
    }

    pub const fn win_id(&self) -> XcbWindow {
        self.wid
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
    }
}

/// Compositing worker mirroring `vlc::RenderTask`.
#[derive(Debug)]
pub struct RenderTask {
    picture_lock: Arc<Mutex<()>>,
    drawingarea: XcbRenderPicture,
    render_size: Size,
    resize_requested: bool,
    wid: XcbDrawable,
    refresh_request_id: u32,
    video_position: Rect,
    interface_size: Size,
    video_embed: bool,
    has_acrylic: bool,
    has_extended_frame: bool,
    visible: bool,
}

impl RenderTask {
    pub fn new(wid: XcbDrawable, picture_lock: Arc<Mutex<()>>) -> VlcResult<Self> {
        if wid == 0 {
            return Err(VlcError::InvalidArg("render window drawable id must be non-zero".into()));
        }
        Ok(Self {
            picture_lock,
            drawingarea: 0,
            render_size: Size::invalid(),
            resize_requested: true,
            wid,
            refresh_request_id: 0,
            video_position: Rect::default(),
            interface_size: Size::invalid(),
            video_embed: false,
            has_acrylic: false,
            has_extended_frame: false,
            visible: true,
        })
    }

    pub const fn refresh_request_id(&self) -> u32 {
        self.refresh_request_id
    }

    pub const fn render_size(&self) -> Size {
        self.render_size
    }

    pub const fn resize_requested(&self) -> bool {
        self.resize_requested
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn is_video_embedded(&self) -> bool {
        self.video_embed
    }

    pub const fn video_position(&self) -> Rect {
        self.video_position
    }

    pub const fn interface_size(&self) -> Size {
        self.interface_size
    }

    pub fn request_refresh(&self) -> u32 {
        self.refresh_request_id
    }

    /// Performs one compositing pass if `request_id` is current and window is visible.
    ///
    /// Returns `Ok(true)` if rendering occurred, `Ok(false)` if skipped due to
    /// stale request ID or invisible window.
    pub fn render(
        &mut self,
        intf: &mut QtIntfContext,
        conn: &mut dyn XcbBackend,
        request_id: u32,
        interface_client: Option<&mut CompositorX11RenderClient>,
        mut video_client: Option<&mut CompositorX11RenderClient>,
    ) -> VlcResult<bool> {
        if request_id != self.refresh_request_id {
            return Ok(false);
        }
        if !self.visible {
            return Ok(false);
        }

        let interface_client = interface_client.ok_or_else(|| {
            VlcError::InvalidArg("interface client must be attached before rendering".into())
        })?;

        conn.flush();
        let drawingarea = self.get_back_texture(intf, conn)?;
        if drawingarea == 0 {
            return Ok(false);
        }

        if self.has_acrylic || self.has_extended_frame {
            let clear = XcbRenderColor {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 0,
            };
            let rect = XcbRectangle {
                x: 0,
                y: 0,
                width: to_u16_clamped(self.render_size.width),
                height: to_u16_clamped(self.render_size.height),
            };
            conn.render_fill_rectangles(XcbRenderPictOp::Src, drawingarea, clear, &[rect]);
        }

        {
            let _guard = self
                .picture_lock
                .lock()
                .map_err(|_| VlcError::Generic("picture mutex poisoned".into()))?;

            if self.video_embed {
                let vc = video_client.take().ok_or_else(|| {
                    VlcError::InvalidArg("video_embed is enabled without a video client".into())
                })?;
                let pic = vc.get_picture(conn);
                if pic != 0 {
                    conn.render_composite(
                        XcbRenderPictOp::Src,
                        pic,
                        0,
                        drawingarea,
                        0,
                        0,
                        0,
                        0,
                        to_i16_clamped(self.video_position.x),
                        to_i16_clamped(self.video_position.y),
                        to_u16_clamped(self.video_position.width),
                        to_u16_clamped(self.video_position.height),
                    );
                }
            }

            let pic = interface_client.get_picture(conn);
            if pic != 0 {
                conn.render_composite(
                    XcbRenderPictOp::Over,
                    pic,
                    0,
                    drawingarea,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    to_u16_clamped(self.interface_size.width),
                    to_u16_clamped(self.interface_size.height),
                );
            }
        }

        conn.clear_area(false, self.wid, 0, 0, 0, 0);
        self.refresh_request_id = self.refresh_request_id.wrapping_add(1);
        Ok(true)
    }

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
            self.render_size.width = vlc_align(new_size.width, RENDER_ALIGN_GRANULARITY);
            self.render_size.height = vlc_align(new_size.height, RENDER_ALIGN_GRANULARITY);
        }

        validate_uint16_range(self.render_size.width)?;
        validate_uint16_range(self.render_size.height)?;

        self.resize_requested = true;
        Ok(())
    }

    pub fn on_register_video_window(&mut self, surface: u32) {
        self.video_embed = surface != 0;
    }

    /// Updates video rect; returns `Some(refresh_request_id)` if changed.
    pub fn on_video_position_changed(&mut self, position: Rect) -> Option<u32> {
        if self.video_position == position {
            return None;
        }
        self.video_position = position;
        Some(self.refresh_request_id)
    }

    pub fn on_interface_size_changed(&mut self, size: Size) {
        if self.interface_size == size {
            return;
        }
        self.interface_size = size;
    }

    pub fn on_visibility_changed(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn on_acrylic_changed(&mut self, enabled: bool) {
        self.has_acrylic = enabled;
    }

    pub fn on_extended_frame_changed(&mut self, enabled: bool) {
        self.has_extended_frame = enabled;
    }

    fn get_back_texture(
        &mut self,
        intf: &mut QtIntfContext,
        conn: &mut dyn XcbBackend,
    ) -> VlcResult<XcbRenderPicture> {
        if self.drawingarea != 0 && !self.resize_requested {
            return Ok(self.drawingarea);
        }

        let visual = match conn.get_window_visual(self.wid) {
            Ok(v) => v,
            Err(err) => {
                intf.warn(format!(
                    "error: getting window attributes xcb_get_window_attributes_reply: {err}"
                ));
                return Ok(0);
            }
        };

        let (fmt, depth) = conn.find_visual_format(visual)?;

        let width = validate_uint16_range(self.render_size.width)?;
        let height = validate_uint16_range(self.render_size.height)?;

        let background = conn.generate_id();
        if let Err(err) = conn.create_pixmap_checked(depth, background, self.wid, width, height) {
            intf.warn(format!("error: creating xcb_create_pixmap: {err}"));
            return Ok(0);
        }

        if let Err(err) = conn.change_window_back_pixmap_checked(self.wid, background) {
            intf.warn(format!("error: xcb_change_window_attributes_checked: {err}"));
            conn.free_pixmap(background);
            return Ok(0);
        }

        if self.drawingarea != 0 {
            conn.render_free_picture(self.drawingarea);
            self.drawingarea = 0;
        }

        let new_picture = conn.generate_id();
        if let Err(err) = conn.render_create_picture_checked(new_picture, background, fmt) {
            intf.warn(format!("error: xcb_render_create_picture_checked: {err}"));
            conn.free_pixmap(background);
            return Ok(0);
        }

        // Release client pixmap handle; the X server retains the backing store via the Picture/window.
        conn.free_pixmap(background);

        self.drawingarea = new_picture;
        self.resize_requested = false;
        Ok(self.drawingarea)
    }

    pub fn release(&mut self, conn: &mut dyn XcbBackend) {
        if self.drawingarea != 0 {
            conn.render_free_picture(self.drawingarea);
            self.drawingarea = 0;
        }
    }
}

/// X11 Damage extension listener mirroring `vlc::X11DamageObserver`.
#[derive(Debug)]
pub struct X11DamageObserver {
    pub conn_fd: i32,
    pub damage: XcbDamage,
    pub xdamage_base_event: u8,
    pub listening: bool,
}

impl Default for X11DamageObserver {
    fn default() -> Self {
        Self::new()
    }
}

impl X11DamageObserver {
    pub fn new() -> Self {
        Self {
            conn_fd: 0,
            damage: 0,
            xdamage_base_event: 0,
            listening: false,
        }
    }

    pub fn init(&mut self, conn: &dyn XcbBackend) -> bool {
        let Some((present, first_event)) = conn.query_damage_extension() else {
            return false;
        };
        if !present {
            return false;
        }
        self.xdamage_base_event = first_event;
        self.conn_fd = conn.get_file_descriptor();
        true
    }

    pub fn start(&mut self) {
        self.listening = true;
    }

    pub fn on_register_surface_damage(
        &mut self,
        intf: &mut QtIntfContext,
        conn: &mut dyn XcbBackend,
        wid: XcbDrawable,
    ) -> bool {
        if self.damage != 0 {
            conn.damage_destroy(self.damage);
            self.damage = 0;
        }
        if wid != 0 {
            let new_damage = conn.generate_id();
            if conn
                .damage_create_checked(new_damage, wid, XCB_DAMAGE_REPORT_LEVEL_RAW_RECTANGLES)
                .is_err()
            {
                intf.warn("error while registering damage on surface");
                return false;
            }
            self.damage = new_damage;
        }
        true
    }

    /// Drains pending XCB events and returns `true` when damage matches our registered handle.
    pub fn on_event(&mut self, conn: &mut dyn XcbBackend) -> bool {
        let mut is_refresh_needed = false;
        let expected_type = self.xdamage_base_event.wrapping_add(XCB_DAMAGE_NOTIFY);
        while let Some(event) = conn.poll_for_event() {
            if let XcbEvent::DamageNotify {
                response_type,
                damage,
            } = event
            {
                if response_type == expected_type && damage == self.damage {
                    is_refresh_needed = true;
                }
            }
        }
        is_refresh_needed
    }
}

/// Signals emitted by `CompositorX11RenderWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RenderWindowSignal {
    WindowSizeChanged(Size),
    RequestUiRefresh,
    VideoPositionChanged(Rect),
    VideoSurfaceChanged(Option<XcbWindow>),
    VisibilityChanged(bool),
    RegisterVideoWindow(XcbWindow),
    HasExtendedFrameChanged(bool),
    AcrylicChanged(bool),
}

/// Pure-Rust port of `vlc::CompositorX11RenderWindow`.
#[derive(Debug)]
pub struct CompositorX11RenderWindow {
    pub intf: QtIntfContext,
    pub wid: XcbWindow,
    pub size: Size,
    pub device_pixel_ratio: f64,
    picture_lock: Arc<Mutex<()>>,
    render_task: Option<RenderTask>,
    damage_observer: Option<X11DamageObserver>,
    rendering_active: bool,
    has_acrylic: bool,
    support_extended_frame: bool,
    has_extended_frame: bool,
    video_window: Option<VideoWindowHandle>,
    video_client: Option<CompositorX11RenderClient>,
    video_position: Rect,
    interface_window: Option<CompositorX11UISurface>,
    interface_client: Option<CompositorX11RenderClient>,
    last_visibility: WindowVisibility,
    emitted_signals: Vec<RenderWindowSignal>,
}

impl CompositorX11RenderWindow {
    pub fn new(
        intf: QtIntfContext,
        wid: XcbWindow,
        size: Size,
        device_pixel_ratio: f64,
        initial_visibility: WindowVisibility,
    ) -> Self {
        Self {
            intf,
            wid,
            size,
            device_pixel_ratio,
            picture_lock: Arc::new(Mutex::new(())),
            render_task: None,
            damage_observer: None,
            rendering_active: false,
            has_acrylic: false,
            support_extended_frame: false,
            has_extended_frame: false,
            video_window: None,
            video_client: None,
            video_position: Rect::default(),
            interface_window: None,
            interface_client: None,
            last_visibility: initial_visibility,
            emitted_signals: Vec::new(),
        }
    }

    pub const fn has_acrylic(&self) -> bool {
        self.has_acrylic
    }

    pub const fn support_extended_frame(&self) -> bool {
        self.support_extended_frame
    }

    pub const fn has_extended_frame(&self) -> bool {
        self.has_extended_frame
    }

    pub const fn is_rendering_active(&self) -> bool {
        self.rendering_active
    }

    pub const fn video_position(&self) -> Rect {
        self.video_position
    }

    pub fn drain_signals(&mut self) -> Vec<RenderWindowSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    pub fn render_task(&self) -> Option<&RenderTask> {
        self.render_task.as_ref()
    }

    pub fn damage_observer(&self) -> Option<&X11DamageObserver> {
        self.damage_observer.as_ref()
    }

    pub fn handle_visibility_changed(
        &mut self,
        conn: &mut dyn XcbBackend,
        qt_conn: &mut dyn XcbBackend,
        visibility: WindowVisibility,
    ) {
        if visibility == WindowVisibility::Minimized {
            self.emit_visibility(false);
        } else if self.last_visibility == WindowVisibility::Minimized
            && visibility != WindowVisibility::Hidden
        {
            // KWin X11 does not send expose event when restoring from minimized state.
            self.reset_client_pixmaps(conn, qt_conn);
            self.emit_visibility(true);
            self.emit_request_ui_refresh();
        }
        self.last_visibility = visibility;
    }

    pub fn init(
        &mut self,
        conn: &dyn XcbBackend,
        qt_conn: &mut dyn XcbBackend,
        x11_screen: Option<i32>,
        root_window: Option<XcbWindow>,
    ) -> bool {
        let mut observer = X11DamageObserver::new();
        if !observer.init(conn) {
            self.intf.warn("can't initialize X11 damage");
            return false;
        }
        self.damage_observer = Some(observer);

        if let Some(screen) = x11_screen {
            if screen != 0 && !qt_conn.wm_screen_has_compositor(screen) {
                return true;
            }
        }

        if let Some(root_win) = root_window {
            let gtk_extend_frame = qt_conn.intern_atom(GTK_FRAME_EXTENTS);
            if gtk_extend_frame != XCB_ATOM_NONE
                && qt_conn.wm_net_support(root_win, gtk_extend_frame)
            {
                self.support_extended_frame = true;
            }
        }

        true
    }

    pub fn start_rendering(&mut self) -> VlcResult<bool> {
        if self.interface_window.is_none() {
            return Err(VlcError::InvalidArg(
                "interface window must be set before start_rendering".into(),
            ));
        }

        let mut task = RenderTask::new(self.wid, Arc::clone(&self.picture_lock))?;
        let scaled_size = self.size.scaled(self.device_pixel_ratio);
        task.on_window_size_changed(scaled_size)?;
        task.on_acrylic_changed(self.has_acrylic);
        task.on_extended_frame_changed(self.has_extended_frame);
        if let Some(ui) = &self.interface_window {
            task.on_interface_size_changed(ui.size.scaled(self.device_pixel_ratio));
        }

        if let Some(observer) = &mut self.damage_observer {
            observer.start();
        }

        self.render_task = Some(task);
        self.rendering_active = true;
        Ok(true)
    }

    pub fn stop_rendering(&mut self, conn: &mut dyn XcbBackend) {
        if let Some(mut task) = self.render_task.take() {
            task.release(conn);
        }
        if let Some(mut vc) = self.video_client.take() {
            vc.reset_pixmap(conn);
        }
        self.video_window = None;
        if let Some(mut ic) = self.interface_client.take() {
            ic.reset_pixmap(conn);
        }
        self.interface_window = None;
        self.rendering_active = false;
    }

    pub fn reset_client_pixmaps(
        &mut self,
        conn: &mut dyn XcbBackend,
        qt_conn: &mut dyn XcbBackend,
    ) {
        if let Ok(_guard) = self.picture_lock.lock() {
            qt_conn.flush();
            if let Some(ic) = &mut self.interface_client {
                ic.reset_pixmap(conn);
                ic.get_picture(conn);
            }
            if let Some(vc) = &mut self.video_client {
                vc.reset_pixmap(conn);
                vc.get_picture(conn);
            }
        }
    }

    pub fn expose_event(&mut self, conn: &mut dyn XcbBackend, qt_conn: &mut dyn XcbBackend) {
        self.reset_client_pixmaps(conn, qt_conn);
        self.emit_request_ui_refresh();
    }

    pub fn resize_event(
        &mut self,
        conn: &mut dyn XcbBackend,
        qt_conn: &mut dyn XcbBackend,
        new_size: Size,
    ) -> VlcResult<()> {
        self.size = new_size;
        self.reset_client_pixmaps(conn, qt_conn);
        let scaled = new_size.scaled(self.device_pixel_ratio);
        if let Some(task) = &mut self.render_task {
            task.on_window_size_changed(scaled)?;
        }
        self.emitted_signals
            .push(RenderWindowSignal::WindowSizeChanged(scaled));
        self.emit_request_ui_refresh();
        Ok(())
    }

    pub fn show_event(&mut self, conn: &mut dyn XcbBackend, qt_conn: &mut dyn XcbBackend) {
        self.reset_client_pixmaps(conn, qt_conn);
        self.emit_visibility(true);
        self.emit_request_ui_refresh();
    }

    pub fn hide_event(&mut self) {
        self.emit_visibility(false);
    }

    pub fn set_video_position(&mut self, position: Point, signal_change: bool) {
        if self.video_window.is_some() && self.video_client.is_some() {
            self.video_position.move_top_left(position);
            if signal_change {
                if let Some(task) = &mut self.render_task {
                    task.on_video_position_changed(self.video_position);
                }
                self.emitted_signals
                    .push(RenderWindowSignal::VideoPositionChanged(self.video_position));
            }
        }
    }

    pub fn set_video_size(
        &mut self,
        conn: &mut dyn XcbBackend,
        qt_conn: &mut dyn XcbBackend,
        size: Size,
        signal_change: bool,
    ) {
        if let (Some(vw), Some(vc)) = (&mut self.video_window, &mut self.video_client) {
            vw.resize(size);
            if let Ok(_guard) = self.picture_lock.lock() {
                qt_conn.flush();
                vc.reset_pixmap(conn);
                vc.get_picture(conn);
            }
            self.video_position.set_size(size.scaled(self.device_pixel_ratio));
            if signal_change {
                if let Some(task) = &mut self.render_task {
                    task.on_video_position_changed(self.video_position);
                }
                self.emitted_signals
                    .push(RenderWindowSignal::VideoPositionChanged(self.video_position));
            }
        }
    }

    pub fn set_video_geometry(
        &mut self,
        conn: &mut dyn XcbBackend,
        qt_conn: &mut dyn XcbBackend,
        position: Option<Point>,
        size: Option<Size>,
    ) {
        match (position, size) {
            (Some(pos), Some(sz)) => {
                self.set_video_size(conn, qt_conn, sz, false);
                self.set_video_position(pos, true);
            }
            (None, Some(sz)) => self.set_video_size(conn, qt_conn, sz, true),
            (Some(pos), None) => self.set_video_position(pos, true),
            (None, None) => {}
        }
    }

    pub fn set_acrylic(&mut self, value: bool) {
        if self.has_acrylic == value {
            return;
        }
        self.has_acrylic = value;
        if let Some(task) = &mut self.render_task {
            task.on_acrylic_changed(value);
        }
        self.emitted_signals
            .push(RenderWindowSignal::AcrylicChanged(value));
    }

    pub fn set_video_window(&mut self, qt_conn: &mut dyn XcbBackend, window: VideoWindowHandle) {
        qt_conn.flush();
        let wid = window.win_id();
        self.video_client = Some(CompositorX11RenderClient::new(wid));
        self.video_position = Rect::default();
        self.video_window = Some(window);
        self.emitted_signals
            .push(RenderWindowSignal::VideoSurfaceChanged(Some(wid)));
    }

    pub fn enable_video_window(&mut self, conn: &mut dyn XcbBackend) {
        let Some(wid) = self.video_window.as_ref().map(|w| w.win_id()) else {
            return;
        };
        self.dispatch_register_video_window(conn, wid);
    }

    pub fn disable_video_window(&mut self, conn: &mut dyn XcbBackend) {
        if self.video_window.is_none() {
            return;
        }
        self.dispatch_register_video_window(conn, 0);
    }

    pub fn get_offscreen_window(&self) -> Option<XcbWindow> {
        self.interface_window
            .as_ref()
            .and_then(|w| w.get_offscreen_window())
    }

    pub fn set_interface_window(
        &mut self,
        qt_conn: &mut dyn XcbBackend,
        window: CompositorX11UISurface,
    ) {
        qt_conn.flush();
        let wid = window.win_id();
        self.interface_client = Some(CompositorX11RenderClient::new(wid));
        self.interface_window = Some(window);
    }

    pub fn set_has_extended_frame(&mut self, has_extended_frame: bool) {
        if has_extended_frame == self.has_extended_frame {
            return;
        }
        self.has_extended_frame = has_extended_frame;
        if let Some(task) = &mut self.render_task {
            task.on_extended_frame_changed(has_extended_frame);
        }
        self.emitted_signals
            .push(RenderWindowSignal::HasExtendedFrameChanged(
                has_extended_frame,
            ));
    }

    pub fn on_window_extended_margin_changed(
        &mut self,
        conn: &mut dyn XcbBackend,
        margin: u32,
    ) {
        let gtk_extend_frame = conn.intern_atom(GTK_FRAME_EXTENTS);
        let scaled_margin = ((margin as f64) * self.intf.main_window_dpr).round() as u32;
        let val = [scaled_margin; 4];
        conn.change_property_cardinal32(XCB_PROP_MODE_REPLACE, self.wid, gtk_extend_frame, &val);
        self.set_has_extended_frame(scaled_margin != 0);
    }

    /// Runs a render pass using the attached `RenderTask` and client surfaces.
    pub fn render_current(&mut self, conn: &mut dyn XcbBackend) -> VlcResult<bool> {
        let Some(task) = &mut self.render_task else {
            return Ok(false);
        };
        let req_id = task.refresh_request_id();
        task.render(
            &mut self.intf,
            conn,
            req_id,
            self.interface_client.as_mut(),
            self.video_client.as_mut(),
        )
    }

    /// Polls pending XDamage events and triggers a UI refresh signal if needed.
    pub fn process_damage_events(&mut self, conn: &mut dyn XcbBackend) -> bool {
        let refresh = self
            .damage_observer
            .as_mut()
            .is_some_and(|obs| obs.on_event(conn));
        if refresh {
            self.emit_request_ui_refresh();
        }
        refresh
    }

    fn dispatch_register_video_window(&mut self, conn: &mut dyn XcbBackend, xid: XcbWindow) {
        if let Some(task) = &mut self.render_task {
            task.on_register_video_window(xid);
        }
        if let Some(obs) = &mut self.damage_observer {
            obs.on_register_surface_damage(&mut self.intf, conn, xid);
        }
        self.emitted_signals
            .push(RenderWindowSignal::RegisterVideoWindow(xid));
    }

    fn emit_visibility(&mut self, visible: bool) {
        if let Some(task) = &mut self.render_task {
            task.on_visibility_changed(visible);
        }
        self.emitted_signals
            .push(RenderWindowSignal::VisibilityChanged(visible));
    }

    fn emit_request_ui_refresh(&mut self) {
        self.emitted_signals
            .push(RenderWindowSignal::RequestUiRefresh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_backend_with_windows(main_wid: XcbWindow, ui_wid: XcbWindow, vid_wid: XcbWindow) -> InMemoryXcbBackend {
        let mut backend = InMemoryXcbBackend::default();
        backend.window_visuals.insert(main_wid, 1);
        backend.window_visuals.insert(ui_wid, 1);
        backend.window_visuals.insert(vid_wid, 1);
        backend.compositor_screens.insert(0, true);
        let atom = backend.intern_atom(GTK_FRAME_EXTENTS);
        backend.net_supported.insert((1, atom), true);
        backend
    }

    #[test]
    fn render_task_size_alignment_and_u16_bounds() {
        let lock = Arc::new(Mutex::new(()));
        let mut task = RenderTask::new(10, lock).unwrap();

        // First valid size sets exact render size without 128-px alignment.
        task.on_window_size_changed(Size::new(800, 600)).unwrap();
        assert_eq!(task.render_size(), Size::new(800, 600));
        assert!(task.resize_requested());

        // Shrinking does not shrink backing store or trigger resize.
        task.on_window_size_changed(Size::new(640, 480)).unwrap();
        assert_eq!(task.render_size(), Size::new(800, 600));

        // Growing aligns up to 128-px boundary.
        task.on_window_size_changed(Size::new(801, 650)).unwrap();
        assert_eq!(task.render_size(), Size::new(896, 768));

        // Out-of-range u16 dimension is rejected.
        let err = task.on_window_size_changed(Size::new(70_000, 600)).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn damage_observer_filters_non_matching_events() {
        let mut intf = QtIntfContext::default();
        let mut backend = InMemoryXcbBackend::default();
        let mut obs = X11DamageObserver::new();
        assert!(obs.init(&backend));
        obs.start();
        assert!(obs.on_register_surface_damage(&mut intf, &mut backend, 42));

        let registered = obs.damage;
        let base = obs.xdamage_base_event;

        // Non-matching damage handle should not trigger refresh.
        backend.events.push_back(XcbEvent::DamageNotify {
            response_type: base + XCB_DAMAGE_NOTIFY,
            damage: registered + 1,
        });
        assert!(!obs.on_event(&mut backend));

        // Matching damage handle triggers refresh.
        backend.events.push_back(XcbEvent::DamageNotify {
            response_type: base + XCB_DAMAGE_NOTIFY,
            damage: registered,
        });
        assert!(obs.on_event(&mut backend));
    }

    #[test]
    fn compositor_window_lifecycle_rendering_and_extended_frame() {
        let main_wid = 10;
        let ui_wid = 20;
        let vid_wid = 30;
        let mut conn = setup_backend_with_windows(main_wid, ui_wid, vid_wid);
        let mut qt_conn = setup_backend_with_windows(main_wid, ui_wid, vid_wid);

        let intf = QtIntfContext {
            main_window_dpr: 2.0,
            ..Default::default()
        };
        let mut win = CompositorX11RenderWindow::new(
            intf,
            main_wid,
            Size::new(1280, 720),
            2.0,
            WindowVisibility::Windowed,
        );

        assert!(win.init(&conn, &mut qt_conn, Some(0), Some(1)));
        assert!(win.support_extended_frame());

        win.set_interface_window(
            &mut qt_conn,
            CompositorX11UISurface::new(ui_wid, Some(99), Size::new(1280, 720)),
        );
        assert_eq!(win.get_offscreen_window(), Some(99));

        win.set_video_window(&mut qt_conn, VideoWindowHandle::new(vid_wid, Size::new(640, 360)));
        assert!(win.start_rendering().unwrap());
        assert!(win.is_rendering_active());

        win.enable_video_window(&mut conn);
        win.set_video_geometry(
            &mut conn,
            &mut qt_conn,
            Some(Point::new(100, 50)),
            Some(Size::new(320, 180)),
        );
        assert_eq!(win.video_position(), Rect::new(100, 50, 640, 360));

        // Extended margin scales by DPR and updates _GTK_FRAME_EXTENTS property.
        win.on_window_extended_margin_changed(&mut conn, 12);
        assert!(win.has_extended_frame());
        let atom = conn.intern_atom(GTK_FRAME_EXTENTS);
        assert_eq!(conn.properties.get(&(main_wid, atom)), Some(&vec![24, 24, 24, 24]));

        // Perform a render pass: should fill clear rect (extended frame), composite video + UI, and clear area.
        assert!(win.render_current(&mut conn).unwrap());
        assert!(conn.ops.iter().any(|op| matches!(op, RecordedXcbOp::FillRectangles { .. })));
        assert!(conn.ops.iter().any(|op| matches!(op, RecordedXcbOp::Composite { op: XcbRenderPictOp::Src, .. })));
        assert!(conn.ops.iter().any(|op| matches!(op, RecordedXcbOp::Composite { op: XcbRenderPictOp::Over, .. })));
        assert!(conn.ops.iter().any(|op| matches!(op, RecordedXcbOp::ClearArea { wid: 10, .. })));

        // Minimizing hides rendering; restoring resets pixmaps and requests refresh.
        win.drain_signals();
        win.handle_visibility_changed(&mut conn, &mut qt_conn, WindowVisibility::Minimized);
        assert!(!win.render_current(&mut conn).unwrap());
        win.handle_visibility_changed(&mut conn, &mut qt_conn, WindowVisibility::Windowed);
        let sigs = win.drain_signals();
        assert!(sigs.contains(&RenderWindowSignal::VisibilityChanged(false)));
        assert!(sigs.contains(&RenderWindowSignal::VisibilityChanged(true)));
        assert!(sigs.contains(&RenderWindowSignal::RequestUiRefresh));

        win.disable_video_window(&mut conn);
        win.stop_rendering(&mut conn);
        assert!(!win.is_rendering_active());
    }

    #[test]
    fn render_task_coalesces_stale_request_ids_and_caches_back_texture() {
        let mut conn = setup_backend_with_windows(10, 20, 30);
        let mut intf = QtIntfContext::default();
        let mut ui = CompositorX11RenderClient::new(20);
        let mut task = RenderTask::new(10, Arc::new(Mutex::new(()))).unwrap();

        task.on_window_size_changed(Size::new(640, 480)).unwrap();
        task.on_interface_size_changed(Size::new(640, 480));
        task.on_acrylic_changed(true);

        // Stale request id is ignored.
        assert!(!task.render(&mut intf, &mut conn, 99, Some(&mut ui), None).unwrap());

        // Matching request id renders and increments refresh_request_id.
        let req0 = task.request_refresh();
        assert!(task.render(&mut intf, &mut conn, req0, Some(&mut ui), None).unwrap());
        assert_eq!(task.refresh_request_id(), req0 + 1);
        assert!(!task.resize_requested());

        // Second render reuses cached back texture without creating a second window back pixmap.
        let set_back_count_1 = conn
            .ops
            .iter()
            .filter(|op| matches!(op, RecordedXcbOp::SetBackPixmap { .. }))
            .count();
        assert_eq!(set_back_count_1, 1);

        let req1 = task.request_refresh();
        assert!(task.render(&mut intf, &mut conn, req1, Some(&mut ui), None).unwrap());
        let set_back_count_2 = conn
            .ops
            .iter()
            .filter(|op| matches!(op, RecordedXcbOp::SetBackPixmap { .. }))
            .count();
        assert_eq!(set_back_count_2, 1);

        task.release(&mut conn);
    }
}
