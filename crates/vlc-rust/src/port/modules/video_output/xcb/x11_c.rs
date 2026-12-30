//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/x11.c`.
//!
//! Upstream file: `modules/video_output/xcb/x11.c` (~418 LOC)
//! Brief: X C Bindings (XCB) X11 video output module for VLC media player.
//!
//! Copyright © 2009 Rémi Denis-Courmont (upstream VLC C implementation).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! matching upstream `videolan/vlc` licensing.

use crate::prelude::*;

/// Upstream VLC module descriptor metadata from `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "X11";
pub const MODULE_DESCRIPTION: &str = "X11 video output (XCB)";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_CAPABILITY: &str = "vout display";
pub const MODULE_PRIORITY: u32 = 100;
pub const MODULE_SHORTCUTS: &[&str] = &["xcb-x11", "x11"];

/// XCB protocol identifier types.
pub type XcbWindow = u32;
pub type XcbGcontext = u32;
pub type XcbShmSeg = u32;
pub type XcbVisualId = u32;
pub type XcbColormap = u32;
pub type XcbVoidCookie = u32;

/// XCB `xcb_cw_t` create-window value mask flags.
pub const XCB_CW_BACK_PIXEL: u32 = 1 << 1;
pub const XCB_CW_BORDER_PIXEL: u32 = 1 << 3;
pub const XCB_CW_BIT_GRAVITY: u32 = 1 << 4;
pub const XCB_CW_EVENT_MASK: u32 = 1 << 11;
pub const XCB_CW_COLORMAP: u32 = 1 << 13;

/// XCB `xcb_config_window_t` flags.
pub const XCB_CONFIG_WINDOW_WIDTH: u16 = 1 << 2;
pub const XCB_CONFIG_WINDOW_HEIGHT: u16 = 1 << 3;

/// XCB `xcb_gravity_t` constants.
pub const XCB_GRAVITY_NORTH_WEST: u32 = 1;

/// XCB `xcb_colormap_alloc_t` constants.
pub const XCB_COLORMAP_ALLOC_NONE: u8 = 0;

/// XCB `xcb_window_class_t` constants.
pub const XCB_WINDOW_CLASS_INPUT_OUTPUT: u16 = 1;

/// XCB `xcb_image_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbImageFormat {
    XyBitmap = 0,
    XyPixmap = 1,
    ZPixmap = 2,
}

/// XCB `xcb_visual_class_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbVisualClass {
    StaticGray = 0,
    GrayScale = 1,
    StaticColor = 2,
    PseudoColor = 3,
    TrueColor = 4,
    DirectColor = 5,
}

/// XCB `xcb_image_order_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbImageOrder {
    LsbFirst = 0,
    MsbFirst = 1,
}

/// XCB `xcb_rectangle_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbRectangle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// XCB `xcb_generic_error_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbGenericError {
    pub response_type: u8,
    pub error_code: u8,
    pub sequence: u16,
    pub resource_id: u32,
    pub minor_code: u16,
    pub major_code: u8,
}

/// XCB `xcb_visualtype_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbVisualType {
    pub visual_id: XcbVisualId,
    pub class: XcbVisualClass,
    pub bits_per_rgb_value: u8,
    pub colormap_entries: u16,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
}

/// XCB `xcb_depth_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbDepth {
    pub depth: u8,
    pub visuals: Vec<XcbVisualType>,
}

/// XCB `xcb_format_t` (pixmap format).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbFormat {
    pub depth: u8,
    pub bits_per_pixel: u8,
    pub scanline_pad: u8,
}

/// XCB `xcb_screen_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbScreen {
    pub root: XcbWindow,
    pub default_colormap: XcbColormap,
    pub white_pixel: u32,
    pub black_pixel: u32,
    pub width_in_pixels: u16,
    pub height_in_pixels: u16,
    pub root_depth: u8,
    pub root_visual: XcbVisualId,
    pub allowed_depths: Vec<XcbDepth>,
}

/// XCB `xcb_setup_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbSetup {
    pub image_byte_order: XcbImageOrder,
    pub bitmap_format_bit_order: XcbImageOrder,
    pub bitmap_format_scanline_unit: u8,
    pub bitmap_format_scanline_pad: u8,
    pub pixmap_formats: Vec<XcbFormat>,
    pub roots: Vec<XcbScreen>,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

impl VideoOrientation {
    /// Returns `true` if width/height axes are transposed relative to `TopLeft`.
    pub const fn swaps_axes(self) -> bool {
        matches!(
            self,
            Self::LeftTop | Self::RightTop | Self::LeftBottom | Self::RightBottom
        )
    }
}

/// Simplified `video_format_t` carrying geometry, chroma, masks, and orientation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_rmask: u32,
    pub i_gmask: u32,
    pub i_bmask: u32,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc(0),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_rmask: 0,
            i_gmask: 0,
            i_bmask: 0,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Equivalent of `video_format_ApplyRotation`.
pub fn video_format_apply_rotation(src: &VideoFormat) -> VideoFormat {
    let mut dst = src.clone();
    match src.orientation {
        VideoOrientation::TopLeft => {}
        VideoOrientation::TopRight => {
            dst.i_x_offset = src
                .i_width
                .saturating_sub(src.i_x_offset.saturating_add(src.i_visible_width));
        }
        VideoOrientation::BottomLeft => {
            dst.i_y_offset = src
                .i_height
                .saturating_sub(src.i_y_offset.saturating_add(src.i_visible_height));
        }
        VideoOrientation::BottomRight => {
            dst.i_x_offset = src
                .i_width
                .saturating_sub(src.i_x_offset.saturating_add(src.i_visible_width));
            dst.i_y_offset = src
                .i_height
                .saturating_sub(src.i_y_offset.saturating_add(src.i_visible_height));
        }
        VideoOrientation::LeftTop => {
            dst.i_width = src.i_height;
            dst.i_height = src.i_width;
            dst.i_visible_width = src.i_visible_height;
            dst.i_visible_height = src.i_visible_width;
            dst.i_x_offset = src.i_y_offset;
            dst.i_y_offset = src.i_x_offset;
            dst.i_sar_num = src.i_sar_den;
            dst.i_sar_den = src.i_sar_num;
        }
        VideoOrientation::RightTop => {
            dst.i_width = src.i_height;
            dst.i_height = src.i_width;
            dst.i_visible_width = src.i_visible_height;
            dst.i_visible_height = src.i_visible_width;
            dst.i_x_offset = src
                .i_height
                .saturating_sub(src.i_y_offset.saturating_add(src.i_visible_height));
            dst.i_y_offset = src.i_x_offset;
            dst.i_sar_num = src.i_sar_den;
            dst.i_sar_den = src.i_sar_num;
        }
        VideoOrientation::LeftBottom => {
            dst.i_width = src.i_height;
            dst.i_height = src.i_width;
            dst.i_visible_width = src.i_visible_height;
            dst.i_visible_height = src.i_visible_width;
            dst.i_x_offset = src.i_y_offset;
            dst.i_y_offset = src
                .i_width
                .saturating_sub(src.i_x_offset.saturating_add(src.i_visible_width));
            dst.i_sar_num = src.i_sar_den;
            dst.i_sar_den = src.i_sar_num;
        }
        VideoOrientation::RightBottom => {
            dst.i_width = src.i_height;
            dst.i_height = src.i_width;
            dst.i_visible_width = src.i_visible_height;
            dst.i_visible_height = src.i_visible_width;
            dst.i_x_offset = src
                .i_height
                .saturating_sub(src.i_y_offset.saturating_add(src.i_visible_height));
            dst.i_y_offset = src
                .i_width
                .saturating_sub(src.i_x_offset.saturating_add(src.i_visible_width));
            dst.i_sar_num = src.i_sar_den;
            dst.i_sar_den = src.i_sar_num;
        }
    }
    dst.orientation = VideoOrientation::TopLeft;
    dst
}

/// Plane storage (`plane_t`) inside `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub i_lines: u32,
    pub i_pitch: u32,
    pub i_pixel_pitch: u32,
    pub i_visible_lines: u32,
    pub i_visible_pitch: u32,
}

/// XCB picture buffer metadata (`picture_buffer_t` attached via `pic->p_sys`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PictureBuffer {
    pub fd: i32,
    pub offset: u32,
}

impl Default for PictureBuffer {
    fn default() -> Self {
        Self { fd: -1, offset: 0 }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub plane: PicturePlane,
    pub p_sys: PictureBuffer,
}

/// Rendered subpicture placeholder (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RenderSubpicture {
    pub empty: bool,
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display size configuration (`display` member of `vout_display_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplaySize {
    pub width: u32,
    pub height: u32,
}

/// Window handle (`vlc_window_t` X11 XID handle).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub xid: XcbWindow,
    pub display: Option<u32>,
}

/// Video output display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayCfg {
    pub window: VlcWindow,
    pub display: VoutDisplaySize,
}

/// Opaque video context (`vlc_video_context`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub id: u32,
}

/// Log entry severity matching VLC `msg_Dbg` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Dbg,
    Err,
}

/// Recorded log message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogRecord {
    pub level: LogLevel,
    pub message: String,
}

/// XCB protocol operation recorded by [`VirtualXcbConnection`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XcbCommand {
    CreateColormap {
        alloc: u8,
        mid: XcbColormap,
        window: XcbWindow,
        visual: XcbVisualId,
    },
    CreateWindow {
        depth: u8,
        wid: XcbWindow,
        parent: XcbWindow,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        border_width: u16,
        class: u16,
        visual: XcbVisualId,
        value_mask: u32,
        value_list: Vec<u32>,
    },
    MapWindow {
        window: XcbWindow,
    },
    CreateGc {
        cid: XcbGcontext,
        drawable: XcbWindow,
        value_mask: u32,
        value_list: Vec<u32>,
    },
    ConfigureWindow {
        window: XcbWindow,
        value_mask: u16,
        value_list: Vec<u32>,
    },
    PolyFillRectangle {
        drawable: XcbWindow,
        gc: XcbGcontext,
        rectangles: Vec<XcbRectangle>,
    },
    ShmAttachFd {
        shmseg: XcbShmSeg,
        fd: i32,
        read_only: bool,
    },
    ShmPutImage {
        drawable: XcbWindow,
        gc: XcbGcontext,
        total_width: u16,
        total_height: u16,
        src_x: u16,
        src_y: u16,
        src_width: u16,
        src_height: u16,
        dst_x: i16,
        dst_y: i16,
        depth: u8,
        format: XcbImageFormat,
        send_event: bool,
        shmseg: XcbShmSeg,
        offset: u32,
    },
    ShmDetach {
        shmseg: XcbShmSeg,
    },
    PutImage {
        format: XcbImageFormat,
        drawable: XcbWindow,
        gc: XcbGcontext,
        width: u16,
        height: u16,
        dst_x: i16,
        dst_y: i16,
        left_pad: u8,
        depth: u8,
        data_len: usize,
        checked: bool,
    },
    ManageEvents,
    Disconnect,
}

/// Abstract XCB connection interface for safe pure-Rust X11 display execution.
pub trait XcbConnection {
    fn generate_id(&mut self) -> u32;
    fn get_setup(&self) -> &XcbSetup;
    fn primary_screen(&self) -> Option<&XcbScreen>;
    fn check_shm(&self) -> bool;
    fn dup_fd(&self, fd: i32) -> Option<i32>;
    fn manage_events(&mut self) -> VlcResult<()>;

    fn create_colormap(
        &mut self,
        alloc: u8,
        mid: XcbColormap,
        window: XcbWindow,
        visual: XcbVisualId,
    );

    #[allow(clippy::too_many_arguments)]
    fn create_window(
        &mut self,
        depth: u8,
        wid: XcbWindow,
        parent: XcbWindow,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        border_width: u16,
        class: u16,
        visual: XcbVisualId,
        value_mask: u32,
        value_list: &[u32],
    );

    fn map_window(&mut self, window: XcbWindow);

    fn create_gc(
        &mut self,
        cid: XcbGcontext,
        drawable: XcbWindow,
        value_mask: u32,
        value_list: &[u32],
    );

    fn configure_window(&mut self, window: XcbWindow, value_mask: u16, value_list: &[u32]);

    fn poly_fill_rectangle(
        &mut self,
        drawable: XcbWindow,
        gc: XcbGcontext,
        rectangles: &[XcbRectangle],
    );

    fn shm_attach_fd_checked(
        &mut self,
        shmseg: XcbShmSeg,
        fd: i32,
        read_only: bool,
    ) -> XcbVoidCookie;

    #[allow(clippy::too_many_arguments)]
    fn shm_put_image_checked(
        &mut self,
        drawable: XcbWindow,
        gc: XcbGcontext,
        total_width: u16,
        total_height: u16,
        src_x: u16,
        src_y: u16,
        src_width: u16,
        src_height: u16,
        dst_x: i16,
        dst_y: i16,
        depth: u8,
        format: XcbImageFormat,
        send_event: bool,
        shmseg: XcbShmSeg,
        offset: u32,
    ) -> XcbVoidCookie;

    fn shm_detach(&mut self, shmseg: XcbShmSeg);

    #[allow(clippy::too_many_arguments)]
    fn put_image(
        &mut self,
        format: XcbImageFormat,
        drawable: XcbWindow,
        gc: XcbGcontext,
        width: u16,
        height: u16,
        dst_x: i16,
        dst_y: i16,
        left_pad: u8,
        depth: u8,
        data: &[u8],
    );

    #[allow(clippy::too_many_arguments)]
    fn put_image_checked(
        &mut self,
        format: XcbImageFormat,
        drawable: XcbWindow,
        gc: XcbGcontext,
        width: u16,
        height: u16,
        dst_x: i16,
        dst_y: i16,
        left_pad: u8,
        depth: u8,
        data: &[u8],
    ) -> XcbVoidCookie;

    fn request_check(&mut self, cookie: XcbVoidCookie) -> Option<XcbGenericError>;
    fn disconnect(&mut self);
}

/// Deterministic in-memory XCB connection for pure-Rust operation and unit testing.
#[derive(Debug, Clone)]
pub struct VirtualXcbConnection {
    pub setup: XcbSetup,
    pub shm_supported: bool,
    pub fail_next_shm_attach: bool,
    pub fail_next_put_image: bool,
    pub next_xid: u32,
    pub next_cookie: u32,
    pub pending_errors: Vec<(XcbVoidCookie, XcbGenericError)>,
    pub commands: Vec<XcbCommand>,
    pub disconnected: bool,
}

impl VirtualXcbConnection {
    /// Creates a virtual XCB connection from a server setup description.
    pub fn new(setup: XcbSetup, shm_supported: bool) -> Self {
        Self {
            setup,
            shm_supported,
            fail_next_shm_attach: false,
            fail_next_put_image: false,
            next_xid: 0x0100_0001,
            next_cookie: 1,
            pending_errors: Vec::new(),
            commands: Vec::new(),
            disconnected: false,
        }
    }

    fn alloc_cookie(&mut self) -> XcbVoidCookie {
        let ck = self.next_cookie;
        self.next_cookie = self.next_cookie.wrapping_add(1).max(1);
        ck
    }
}

impl XcbConnection for VirtualXcbConnection {
    fn generate_id(&mut self) -> u32 {
        let id = self.next_xid;
        self.next_xid = self.next_xid.wrapping_add(1).max(1);
        id
    }

    fn get_setup(&self) -> &XcbSetup {
        &self.setup
    }

    fn primary_screen(&self) -> Option<&XcbScreen> {
        self.setup.roots.first()
    }

    fn check_shm(&self) -> bool {
        self.shm_supported
    }

    fn dup_fd(&self, fd: i32) -> Option<i32> {
        if fd < 0 { None } else { Some(fd) }
    }

    fn manage_events(&mut self) -> VlcResult<()> {
        self.commands.push(XcbCommand::ManageEvents);
        Ok(())
    }

    fn create_colormap(
        &mut self,
        alloc: u8,
        mid: XcbColormap,
        window: XcbWindow,
        visual: XcbVisualId,
    ) {
        self.commands.push(XcbCommand::CreateColormap {
            alloc,
            mid,
            window,
            visual,
        });
    }

    fn create_window(
        &mut self,
        depth: u8,
        wid: XcbWindow,
        parent: XcbWindow,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
        border_width: u16,
        class: u16,
        visual: XcbVisualId,
        value_mask: u32,
        value_list: &[u32],
    ) {
        self.commands.push(XcbCommand::CreateWindow {
            depth,
            wid,
            parent,
            x,
            y,
            width,
            height,
            border_width,
            class,
            visual,
            value_mask,
            value_list: value_list.to_vec(),
        });
    }

    fn map_window(&mut self, window: XcbWindow) {
        self.commands.push(XcbCommand::MapWindow { window });
    }

    fn create_gc(
        &mut self,
        cid: XcbGcontext,
        drawable: XcbWindow,
        value_mask: u32,
        value_list: &[u32],
    ) {
        self.commands.push(XcbCommand::CreateGc {
            cid,
            drawable,
            value_mask,
            value_list: value_list.to_vec(),
        });
    }

    fn configure_window(&mut self, window: XcbWindow, value_mask: u16, value_list: &[u32]) {
        self.commands.push(XcbCommand::ConfigureWindow {
            window,
            value_mask,
            value_list: value_list.to_vec(),
        });
    }

    fn poly_fill_rectangle(
        &mut self,
        drawable: XcbWindow,
        gc: XcbGcontext,
        rectangles: &[XcbRectangle],
    ) {
        self.commands.push(XcbCommand::PolyFillRectangle {
            drawable,
            gc,
            rectangles: rectangles.to_vec(),
        });
    }

    fn shm_attach_fd_checked(
        &mut self,
        shmseg: XcbShmSeg,
        fd: i32,
        read_only: bool,
    ) -> XcbVoidCookie {
        let ck = self.alloc_cookie();
        self.commands.push(XcbCommand::ShmAttachFd {
            shmseg,
            fd,
            read_only,
        });
        if self.fail_next_shm_attach {
            self.fail_next_shm_attach = false;
            self.pending_errors.push((
                ck,
                XcbGenericError {
                    response_type: 0,
                    error_code: 10,
                    sequence: ck as u16,
                    resource_id: shmseg,
                    minor_code: 6,
                    major_code: 130,
                },
            ));
        }
        ck
    }

    fn shm_put_image_checked(
        &mut self,
        drawable: XcbWindow,
        gc: XcbGcontext,
        total_width: u16,
        total_height: u16,
        src_x: u16,
        src_y: u16,
        src_width: u16,
        src_height: u16,
        dst_x: i16,
        dst_y: i16,
        depth: u8,
        format: XcbImageFormat,
        send_event: bool,
        shmseg: XcbShmSeg,
        offset: u32,
    ) -> XcbVoidCookie {
        let ck = self.alloc_cookie();
        self.commands.push(XcbCommand::ShmPutImage {
            drawable,
            gc,
            total_width,
            total_height,
            src_x,
            src_y,
            src_width,
            src_height,
            dst_x,
            dst_y,
            depth,
            format,
            send_event,
            shmseg,
            offset,
        });
        if self.fail_next_put_image {
            self.fail_next_put_image = false;
            self.pending_errors.push((
                ck,
                XcbGenericError {
                    response_type: 0,
                    error_code: 8,
                    sequence: ck as u16,
                    resource_id: drawable,
                    minor_code: 3,
                    major_code: 130,
                },
            ));
        }
        ck
    }

    fn shm_detach(&mut self, shmseg: XcbShmSeg) {
        self.commands.push(XcbCommand::ShmDetach { shmseg });
    }

    fn put_image(
        &mut self,
        format: XcbImageFormat,
        drawable: XcbWindow,
        gc: XcbGcontext,
        width: u16,
        height: u16,
        dst_x: i16,
        dst_y: i16,
        left_pad: u8,
        depth: u8,
        data: &[u8],
    ) {
        self.commands.push(XcbCommand::PutImage {
            format,
            drawable,
            gc,
            width,
            height,
            dst_x,
            dst_y,
            left_pad,
            depth,
            data_len: data.len(),
            checked: false,
        });
    }

    fn put_image_checked(
        &mut self,
        format: XcbImageFormat,
        drawable: XcbWindow,
        gc: XcbGcontext,
        width: u16,
        height: u16,
        dst_x: i16,
        dst_y: i16,
        left_pad: u8,
        depth: u8,
        data: &[u8],
    ) -> XcbVoidCookie {
        let ck = self.alloc_cookie();
        self.commands.push(XcbCommand::PutImage {
            format,
            drawable,
            gc,
            width,
            height,
            dst_x,
            dst_y,
            left_pad,
            depth,
            data_len: data.len(),
            checked: true,
        });
        if self.fail_next_put_image {
            self.fail_next_put_image = false;
            self.pending_errors.push((
                ck,
                XcbGenericError {
                    response_type: 0,
                    error_code: 8,
                    sequence: ck as u16,
                    resource_id: drawable,
                    minor_code: 0,
                    major_code: 72,
                },
            ));
        }
        ck
    }

    fn request_check(&mut self, cookie: XcbVoidCookie) -> Option<XcbGenericError> {
        if let Some(pos) = self.pending_errors.iter().position(|(c, _)| *c == cookie) {
            Some(self.pending_errors.remove(pos).1)
        } else {
            None
        }
    }

    fn disconnect(&mut self) {
        self.disconnected = true;
        self.commands.push(XcbCommand::Disconnect);
    }
}

/// Finds the matching `xcb_format_t` for `depth` (`vlc_xcb_DepthToPixmapFormat`).
pub fn vlc_xcb_depth_to_pixmap_format(setup: &XcbSetup, depth: u8) -> Option<&XcbFormat> {
    setup.pixmap_formats.iter().find(|fmt| fmt.depth == depth)
}

/// Maps an XCB visual type and depth to a VLC `VideoFormat` (`vlc_xcb_VisualToFormat`).
///
/// Mirrors `modules/video_output/xcb/pictures.c` visual-to-chroma mapping for
/// 1/4/8/15/16/24/32-bit X11 visuals.
pub fn vlc_xcb_visual_to_format(
    setup: &XcbSetup,
    depth: u8,
    vt: &XcbVisualType,
    fmt: &mut VideoFormat,
) -> bool {
    let Some(pix) = vlc_xcb_depth_to_pixmap_format(setup, depth) else {
        return false;
    };

    let bpp = pix.bits_per_pixel;
    let little_endian = setup.image_byte_order == XcbImageOrder::LsbFirst;

    match (depth, bpp, vt.class) {
        (24, 32, XcbVisualClass::TrueColor | XcbVisualClass::DirectColor) => {
            fmt.i_chroma = if little_endian {
                VlcFourcc::from_bytes(*b"BGRA")
            } else {
                VlcFourcc::from_bytes(*b"ARGB")
            };
        }
        (32, 32, XcbVisualClass::TrueColor | XcbVisualClass::DirectColor) => {
            fmt.i_chroma = if little_endian {
                VlcFourcc::from_bytes(*b"BGRA")
            } else {
                VlcFourcc::from_bytes(*b"ARGB")
            };
        }
        (24, 24, XcbVisualClass::TrueColor | XcbVisualClass::DirectColor) => {
            fmt.i_chroma = VlcFourcc::from_bytes(*b"RV24");
        }
        (16, 16, XcbVisualClass::TrueColor | XcbVisualClass::DirectColor) => {
            fmt.i_chroma = VlcFourcc::from_bytes(*b"RV16");
        }
        (15, 16, XcbVisualClass::TrueColor | XcbVisualClass::DirectColor) => {
            fmt.i_chroma = VlcFourcc::from_bytes(*b"RV15");
        }
        (8, 8, XcbVisualClass::TrueColor | XcbVisualClass::DirectColor) => {
            fmt.i_chroma = VlcFourcc::from_bytes(*b"RGB2");
        }
        (8, 8, XcbVisualClass::StaticGray | XcbVisualClass::GrayScale) => {
            fmt.i_chroma = VlcFourcc::from_bytes(*b"GREY");
        }
        _ => return false,
    }

    if matches!(
        vt.class,
        XcbVisualClass::TrueColor | XcbVisualClass::DirectColor
    ) {
        if vt.red_mask == 0 || vt.green_mask == 0 || vt.blue_mask == 0 {
            return false;
        }
        fmt.i_rmask = vt.red_mask;
        fmt.i_gmask = vt.green_mask;
        fmt.i_bmask = vt.blue_mask;
    } else {
        fmt.i_rmask = 0;
        fmt.i_gmask = 0;
        fmt.i_bmask = 0;
    }
    true
}

/// Port of `DepthToFormat` in `modules/video_output/xcb/x11.c`.
pub fn depth_to_format(
    setup: &XcbSetup,
    depth: &XcbDepth,
    fmt: &mut VideoFormat,
) -> XcbVisualId {
    for vt in &depth.visuals {
        if vlc_xcb_visual_to_format(setup, depth.depth, vt, fmt) {
            return vt.visual_id;
        }
    }
    0
}

/// Port of `ScreenToFormat` in `modules/video_output/xcb/x11.c`.
pub fn screen_to_format(
    setup: &XcbSetup,
    screen: &XcbScreen,
    bits: &mut u8,
    source: &VideoFormat,
    fmtp: &mut VideoFormat,
) -> XcbVisualId {
    let mut visual: XcbVisualId = 0;
    *bits = 0;

    for depth in &screen.allowed_depths {
        if depth.depth <= *bits {
            continue; // no better than earlier depth
        }

        let mut fmt = video_format_apply_rotation(source);
        let vid = depth_to_format(setup, depth, &mut fmt);
        if vid != 0 {
            *bits = depth.depth;
            *fmtp = fmt;
            visual = vid;
        }
    }

    visual
}

/// Port of `vout_display_sys_t` in `modules/video_output/xcb/x11.c`.
pub struct VoutDisplaySys<C: XcbConnection> {
    pub conn: C,
    pub window: XcbWindow,
    pub gc: XcbGcontext,
    pub segment: XcbShmSeg,
    pub attached: bool,
    pub depth: u8,
}

/// Pure-Rust X11 XCB video output display (`vout_display_t` + `vout_display_sys_t`).
pub struct X11Display<C: XcbConnection> {
    pub cfg: VoutDisplayCfg,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub logs: Vec<LogRecord>,
    pub sys: Option<VoutDisplaySys<C>>,
}

impl<C: XcbConnection> X11Display<C> {
    fn msg_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(LogRecord {
            level: LogLevel::Dbg,
            message: message.into(),
        });
    }

    fn msg_err(&mut self, message: impl Into<String>) {
        self.logs.push(LogRecord {
            level: LogLevel::Err,
            message: message.into(),
        });
    }

    /// Port of `Open` (`modules/video_output/xcb/x11.c`).
    ///
    /// Probes the X server connection, picks the deepest supported visual/format,
    /// creates the output window and GC, initializes optional XCB-SHM segment ID,
    /// and updates `fmt` via `reset_pictures`.
    pub fn open(
        mut conn: C,
        cfg: VoutDisplayCfg,
        source: VideoFormat,
        place: VoutDisplayPlace,
        _context: Option<&VlcVideoContext>,
    ) -> VlcResult<Self> {
        let mut vd = Self {
            cfg,
            source,
            fmt: VideoFormat::default(),
            place,
            logs: Vec::new(),
            sys: None,
        };

        let Some(scr) = conn.primary_screen().cloned() else {
            conn.disconnect();
            return Err(VlcError::Generic("no X11 screen available".to_string()));
        };

        let mut depth: u8 = 0;
        let mut fmtp = VideoFormat::default();
        let vid = {
            let setup = conn.get_setup();
            screen_to_format(setup, &scr, &mut depth, &vd.source, &mut fmtp)
        };

        if vid == 0 {
            vd.msg_err("no supported visual & pixel format");
            conn.disconnect();
            return Err(VlcError::Generic(
                "no supported visual & pixel format".to_string(),
            ));
        }

        vd.msg_dbg(format!("using X11 visual ID 0x{vid:x}"));
        vd.msg_dbg(format!(" {depth} bits depth"));

        // Create colormap (needed to select non-default visual)
        let cmap = if vid != scr.root_visual {
            let id = conn.generate_id();
            conn.create_colormap(XCB_COLORMAP_ALLOC_NONE, id, scr.root, vid);
            id
        } else {
            scr.default_colormap
        };

        // Create window
        let mask = XCB_CW_BACK_PIXEL
            | XCB_CW_BORDER_PIXEL
            | XCB_CW_BIT_GRAVITY
            | XCB_CW_EVENT_MASK
            | XCB_CW_COLORMAP;
        let values = [
            scr.black_pixel,
            scr.black_pixel,
            XCB_GRAVITY_NORTH_WEST,
            0,
            cmap,
        ];

        let window = conn.generate_id();
        let gc = conn.generate_id();
        let disp_w = u16::try_from(vd.cfg.display.width).unwrap_or(u16::MAX);
        let disp_h = u16::try_from(vd.cfg.display.height).unwrap_or(u16::MAX);

        conn.create_window(
            depth,
            window,
            vd.cfg.window.xid,
            0,
            0,
            disp_w,
            disp_h,
            0,
            XCB_WINDOW_CLASS_INPUT_OUTPUT,
            vid,
            mask,
            &values,
        );
        conn.map_window(window);
        // Create graphic context
        conn.create_gc(gc, window, 0, &[]);

        vd.msg_dbg(format!("using X11 window {window:08x}"));
        vd.msg_dbg(format!("using X11 graphic context {gc:08x}"));

        let segment = if conn.check_shm() {
            conn.generate_id()
        } else {
            0
        };

        vd.sys = Some(VoutDisplaySys {
            conn,
            window,
            gc,
            segment,
            attached: false,
            depth,
        });

        vd.fmt = fmtp;
        let mut next_fmt = vd.fmt.clone();
        vd.reset_pictures(&mut next_fmt)?;
        vd.fmt = next_fmt;

        Ok(vd)
    }

    /// Port of `Prepare` (`modules/video_output/xcb/x11.c`).
    pub fn prepare(
        &mut self,
        pic: &Picture,
        _subpic: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) {
        let Some(sys) = self.sys.as_mut() else {
            return;
        };

        sys.attached = false;

        if sys.segment == 0 {
            return; // SHM extension not supported
        }
        if pic.p_sys.fd == -1 {
            return; // not a shareable picture buffer
        }

        let Some(fd) = sys.conn.dup_fd(pic.p_sys.fd) else {
            return;
        };

        let c = sys.conn.shm_attach_fd_checked(sys.segment, fd, true);
        if sys.conn.request_check(c).is_some() {
            // attach failure (likely remote access)
            return;
        }

        sys.attached = true;
    }

    /// Computes up to 4 border blackout rectangles surrounding `self.place`.
    pub fn compute_border_rectangles(&self) -> Vec<XcbRectangle> {
        let mut rectv = Vec::with_capacity(4);
        let disp_w = self.cfg.display.width as i64;
        let disp_h = self.cfg.display.height as i64;
        let px = self.place.x as i64;
        let py = self.place.y as i64;
        let pw = self.place.width as i64;
        let ph = self.place.height as i64;

        if px > 0 {
            rectv.push(XcbRectangle {
                x: 0,
                y: 0,
                width: px.clamp(0, u16::MAX as i64) as u16,
                height: disp_h.clamp(0, u16::MAX as i64) as u16,
            });
        }
        if px + pw < disp_w {
            let rx = px + pw;
            rectv.push(XcbRectangle {
                x: rx.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                y: 0,
                width: (disp_w - rx).clamp(0, u16::MAX as i64) as u16,
                height: disp_h.clamp(0, u16::MAX as i64) as u16,
            });
        }
        if py > 0 {
            rectv.push(XcbRectangle {
                x: px.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                y: 0,
                width: pw.clamp(0, u16::MAX as i64) as u16,
                height: py.clamp(0, u16::MAX as i64) as u16,
            });
        }
        if py + ph < disp_h {
            let ry = py + ph;
            rectv.push(XcbRectangle {
                x: px.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                y: ry.clamp(i16::MIN as i64, i16::MAX as i64) as i16,
                width: pw.clamp(0, u16::MAX as i64) as u16,
                height: (disp_h - ry).clamp(0, u16::MAX as i64) as u16,
            });
        }

        rectv
    }

    /// Port of `Display` (`modules/video_output/xcb/x11.c`).
    pub fn display(&mut self, pic: &Picture) {
        let rectv = self.compute_border_rectangles();
        let place_x = self.place.x.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let place_y = self.place.y.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let place_h = self.place.height.min(i16::MAX as u32) as i16;

        let err = {
            let Some(sys) = self.sys.as_mut() else {
                return;
            };

            let _ = sys.conn.manage_events();

            // Black out the borders
            sys.conn.poly_fill_rectangle(sys.window, sys.gc, &rectv);

            // Draw the picture
            let ck = if sys.attached {
                let real_w = if pic.plane.i_pixel_pitch > 0 {
                    (pic.plane.i_pitch / pic.plane.i_pixel_pitch).min(u16::MAX as u32) as u16
                } else {
                    0
                };
                sys.conn.shm_put_image_checked(
                    sys.window,
                    sys.gc,
                    real_w,
                    pic.plane.i_lines.min(u16::MAX as u32) as u16,
                    self.fmt.i_x_offset.min(u16::MAX as u32) as u16,
                    self.fmt.i_y_offset.min(u16::MAX as u32) as u16,
                    self.fmt.i_visible_width.min(u16::MAX as u32) as u16,
                    self.fmt.i_visible_height.min(u16::MAX as u32) as u16,
                    place_x,
                    place_y,
                    sys.depth,
                    XcbImageFormat::ZPixmap,
                    false,
                    sys.segment,
                    pic.p_sys.offset,
                )
            } else {
                let pitch = pic.plane.i_pitch as usize;
                let pixel_pitch = pic.plane.i_pixel_pitch as usize;
                let offset = (self.fmt.i_x_offset as usize)
                    .saturating_mul(pixel_pitch)
                    .saturating_add((self.fmt.i_y_offset as usize).saturating_mul(pitch));
                let mut lines = pic.plane.i_lines.saturating_sub(self.fmt.i_y_offset) as usize;

                if self.fmt.i_x_offset > 0 && lines > 0 {
                    // Draw the last line separately as the scan line padding would
                    // potentially reach beyond the end of the picture buffer.
                    lines -= 1;
                    let last_start = offset.saturating_add(lines.saturating_mul(pitch));
                    let vis_pitch = pic.plane.i_visible_pitch as usize;
                    let last_slice = safe_slice(&pic.plane.pixels, last_start, vis_pitch);
                    sys.conn.put_image(
                        XcbImageFormat::ZPixmap,
                        sys.window,
                        sys.gc,
                        vis_pitch.min(u16::MAX as usize) as u16,
                        1,
                        place_x,
                        place_y.saturating_add(place_h.saturating_sub(1)),
                        0,
                        sys.depth,
                        last_slice,
                    );
                }

                let real_w = if pixel_pitch > 0 {
                    (pitch / pixel_pitch).min(u16::MAX as usize) as u16
                } else {
                    0
                };
                let body_len = pitch.saturating_mul(lines);
                let body_slice = safe_slice(&pic.plane.pixels, offset, body_len);

                sys.conn.put_image_checked(
                    XcbImageFormat::ZPixmap,
                    sys.window,
                    sys.gc,
                    real_w,
                    lines.min(u16::MAX as usize) as u16,
                    place_x,
                    place_y,
                    0,
                    sys.depth,
                    body_slice,
                )
            };

            let err = sys.conn.request_check(ck);
            if sys.attached {
                sys.conn.shm_detach(sys.segment);
            }
            err
        };

        if let Some(e) = err {
            self.msg_err(format!("cannot put image: X11 error {}", e.error_code));
        }
    }

    /// Port of `ResetPictures` (`modules/video_output/xcb/x11.c`).
    pub fn reset_pictures(&self, f: &mut VideoFormat) -> VlcResult<()> {
        let src = video_format_apply_rotation(&self.source);
        if src.i_visible_width == 0 || src.i_visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "source visible dimensions must be non-zero".to_string(),
            ));
        }

        f.i_width = src.i_width.saturating_mul(self.place.width) / src.i_visible_width;
        f.i_height = src.i_height.saturating_mul(self.place.height) / src.i_visible_height;

        f.i_visible_width = self.place.width;
        f.i_visible_height = self.place.height;
        f.i_x_offset = src.i_x_offset.saturating_mul(self.place.width) / src.i_visible_width;
        f.i_y_offset = src.i_y_offset.saturating_mul(self.place.height) / src.i_visible_height;
        Ok(())
    }

    /// Port of `PlacementChanged` (`modules/video_output/xcb/x11.c`).
    pub fn placement_changed(&self, place: &VoutDisplayPlace) -> VlcResult<()> {
        if place.width != self.fmt.i_visible_width || place.height != self.fmt.i_visible_height {
            return Err(VlcError::Generic(
                "placement size differs from format visible size".to_string(),
            ));
        }
        Ok(())
    }

    /// Port of `AspectChanged` (`modules/video_output/xcb/x11.c`).
    pub fn aspect_changed(&self, _source: &VideoFormat) -> VlcResult<()> {
        if self.place.width != self.fmt.i_visible_width
            || self.place.height != self.fmt.i_visible_height
        {
            return Err(VlcError::Generic(
                "place size differs from format visible size".to_string(),
            ));
        }
        Ok(())
    }

    /// Port of `SetDisplaySize` (`modules/video_output/xcb/x11.c`).
    pub fn set_display_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let Some(sys) = self.sys.as_mut() else {
            return Err(VlcError::NoObj);
        };

        let mask = XCB_CONFIG_WINDOW_WIDTH | XCB_CONFIG_WINDOW_HEIGHT;
        let values = [width, height];
        sys.conn.configure_window(sys.window, mask, &values);

        if self.place.width != self.fmt.i_visible_width
            || self.place.height != self.fmt.i_visible_height
        {
            return Err(VlcError::Generic(
                "display size update requires picture reset".to_string(),
            ));
        }
        Ok(())
    }

    /// Port of `Close` (`modules/video_output/xcb/x11.c`).
    pub fn close(&mut self) -> Option<C> {
        let mut sys = self.sys.take()?;
        sys.conn.disconnect();
        Some(sys.conn)
    }
}

fn safe_slice(data: &[u8], start: usize, len: usize) -> &[u8] {
    if start >= data.len() || len == 0 {
        return &[];
    }
    let end = start.saturating_add(len).min(data.len());
    &data[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_setup(with_24_and_16: bool) -> XcbSetup {
        let mut depths = vec![XcbDepth {
            depth: 16,
            visuals: vec![XcbVisualType {
                visual_id: 0x21,
                class: XcbVisualClass::TrueColor,
                bits_per_rgb_value: 6,
                colormap_entries: 64,
                red_mask: 0xf800,
                green_mask: 0x07e0,
                blue_mask: 0x001f,
            }],
        }];
        if with_24_and_16 {
            depths.push(XcbDepth {
                depth: 24,
                visuals: vec![XcbVisualType {
                    visual_id: 0x24,
                    class: XcbVisualClass::TrueColor,
                    bits_per_rgb_value: 8,
                    colormap_entries: 256,
                    red_mask: 0x00ff_0000,
                    green_mask: 0x0000_ff00,
                    blue_mask: 0x0000_00ff,
                }],
            });
        }
        XcbSetup {
            image_byte_order: XcbImageOrder::LsbFirst,
            bitmap_format_bit_order: XcbImageOrder::LsbFirst,
            bitmap_format_scanline_unit: 32,
            bitmap_format_scanline_pad: 32,
            pixmap_formats: vec![
                XcbFormat {
                    depth: 16,
                    bits_per_pixel: 16,
                    scanline_pad: 32,
                },
                XcbFormat {
                    depth: 24,
                    bits_per_pixel: 32,
                    scanline_pad: 32,
                },
            ],
            roots: vec![XcbScreen {
                root: 0x100,
                default_colormap: 0x20,
                white_pixel: 0x00ff_ffff,
                black_pixel: 0x0000_0000,
                width_in_pixels: 1920,
                height_in_pixels: 1080,
                root_depth: 24,
                root_visual: 0x21, // intentionally differs from 0x24 to test colormap creation
                allowed_depths: depths,
            }],
        }
    }

    fn sample_source() -> VideoFormat {
        VideoFormat {
            i_chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: 640,
            i_height: 480,
            i_x_offset: 16,
            i_y_offset: 8,
            i_visible_width: 608,
            i_visible_height: 464,
            orientation: VideoOrientation::TopLeft,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn screen_to_format_selects_deepest_visual_and_applies_rotation() {
        let setup = sample_setup(true);
        let mut src = sample_source();
        src.orientation = VideoOrientation::LeftTop;
        let mut bits = 0;
        let mut fmt = VideoFormat::default();

        let vid = screen_to_format(&setup, &setup.roots[0], &mut bits, &src, &mut fmt);
        assert_eq!(vid, 0x24);
        assert_eq!(bits, 24);
        assert_eq!(fmt.i_chroma, VlcFourcc::from_bytes(*b"BGRA"));
        assert_eq!(fmt.i_width, 480);
        assert_eq!(fmt.i_height, 640);
        assert_eq!(fmt.i_visible_width, 464);
        assert_eq!(fmt.i_visible_height, 608);
        assert_eq!(fmt.i_x_offset, 8);
        assert_eq!(fmt.i_y_offset, 16);
    }

    #[test]
    fn open_creates_colormap_window_gc_and_resets_pictures() {
        let conn = VirtualXcbConnection::new(sample_setup(true), true);
        let cfg = VoutDisplayCfg {
            window: VlcWindow {
                xid: 0x999,
                display: None,
            },
            display: VoutDisplaySize {
                width: 1280,
                height: 720,
            },
        };
        let place = VoutDisplayPlace {
            x: 160,
            y: 0,
            width: 960,
            height: 720,
        };

        let mut vd = X11Display::open(conn, cfg, sample_source(), place, None).expect("open succeeds");
        assert_eq!(vd.fmt.i_visible_width, 960);
        assert_eq!(vd.fmt.i_visible_height, 720);
        let sys = vd.sys.as_ref().unwrap();
        assert_eq!(sys.depth, 24);
        assert_ne!(sys.segment, 0);

        let cmds = &sys.conn.commands;
        assert!(matches!(cmds[0], XcbCommand::CreateColormap { visual: 0x24, .. }));
        assert!(matches!(cmds[1], XcbCommand::CreateWindow { parent: 0x999, .. }));
        assert!(matches!(cmds[2], XcbCommand::MapWindow { .. }));
        assert!(matches!(cmds[3], XcbCommand::CreateGc { .. }));

        let closed_conn = vd.close().expect("conn returned");
        assert!(closed_conn.disconnected);
    }

    #[test]
    fn display_computes_borders_and_splits_last_line_when_x_offset_nonzero() {
        let conn = VirtualXcbConnection::new(sample_setup(false), false);
        let cfg = VoutDisplayCfg {
            window: VlcWindow {
                xid: 0x555,
                display: None,
            },
            display: VoutDisplaySize {
                width: 800,
                height: 600,
            },
        };
        let place = VoutDisplayPlace {
            x: 100,
            y: 50,
            width: 600,
            height: 500,
        };

        let mut vd = X11Display::open(conn, cfg, sample_source(), place, None).expect("open");
        vd.fmt.i_x_offset = 4;
        vd.fmt.i_y_offset = 2;

        let pic = Picture {
            plane: PicturePlane {
                pixels: vec![0xaa; 640 * 10 * 2],
                i_lines: 10,
                i_pitch: 640 * 2,
                i_pixel_pitch: 2,
                i_visible_lines: 8,
                i_visible_pitch: 600 * 2,
            },
            p_sys: PictureBuffer { fd: -1, offset: 0 },
        };

        vd.prepare(&pic, None, VLC_TICK_0);
        assert!(!vd.sys.as_ref().unwrap().attached);
        vd.display(&pic);

        let cmds = &vd.sys.as_ref().unwrap().conn.commands;
        let fill = cmds
            .iter()
            .find_map(|c| match c {
                XcbCommand::PolyFillRectangle { rectangles, .. } => Some(rectangles),
                _ => None,
            })
            .expect("border fill");
        assert_eq!(fill.len(), 4);

        let put_images: Vec<_> = cmds
            .iter()
            .filter_map(|c| match c {
                XcbCommand::PutImage {
                    height,
                    dst_y,
                    checked,
                    ..
                } => Some((*height, *dst_y, *checked)),
                _ => None,
            })
            .collect();
        // Last line drawn unchecked at y + height - 1, preceding 7 lines drawn checked.
        assert_eq!(put_images, vec![(1, 549, false), (7, 50, true)]);
    }

    #[test]
    fn shm_prepare_display_detach_and_error_logging() {
        let mut conn = VirtualXcbConnection::new(sample_setup(true), true);
        conn.fail_next_put_image = true;
        let cfg = VoutDisplayCfg {
            window: VlcWindow {
                xid: 0x777,
                display: None,
            },
            display: VoutDisplaySize {
                width: 640,
                height: 480,
            },
        };
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        };

        let mut vd = X11Display::open(conn, cfg, sample_source(), place, None).expect("open");
        let pic = Picture {
            plane: PicturePlane {
                pixels: Vec::new(),
                i_lines: 480,
                i_pitch: 640 * 4,
                i_pixel_pitch: 4,
                i_visible_lines: 480,
                i_visible_pitch: 640 * 4,
            },
            p_sys: PictureBuffer { fd: 42, offset: 64 },
        };

        vd.prepare(&pic, None, VLC_TICK_0);
        assert!(vd.sys.as_ref().unwrap().attached);
        vd.display(&pic);

        assert!(
            vd.logs
                .iter()
                .any(|l| l.level == LogLevel::Err && l.message.contains("cannot put image"))
        );
        let cmds = &vd.sys.as_ref().unwrap().conn.commands;
        assert!(cmds.iter().any(|c| matches!(c, XcbCommand::ShmPutImage { offset: 64, .. })));
        assert!(cmds.iter().any(|c| matches!(c, XcbCommand::ShmDetach { .. })));

        assert!(vd.placement_changed(&place).is_ok());
        let resized = VoutDisplayPlace {
            width: 800,
            ..place
        };
        assert!(vd.placement_changed(&resized).is_err());
        assert!(vd.set_display_size(800, 600).is_ok());
    }
}
