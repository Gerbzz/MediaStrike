//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/render.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/xcb/render.c`
//! - Copyright © 2009-2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Implements the X11 RENDER (XCB) video output module: extension capability
//! negotiation, ARGB/Alpha picture format & X11 visual discovery, homogeneous
//! fixed-point orientation/scaling transforms, SHM-attached and fallback image
//! upload, subpicture alpha compositing, and display lifecycle management.

use std::fmt;

use crate::prelude::*;

/// Module metadata constants matching `vlc_module_begin()` in `render.c`.
pub const MODULE_SHORTNAME: &str = "RENDER";
pub const MODULE_DESCRIPTION: &str = "X11 RENDER video output (XCB)";
pub const MODULE_SHORTCUTS: &[&str] = &["x11-render", "xcb-render", "render"];
pub const RENDER_DISPLAY_PRIORITY: i32 = 200;

/// Configuration option name and default value for X11 RENDER scaling filter.
pub const RENDER_FILTER_OPTION: &str = "x11-render-filter";
pub const RENDER_FILTER_OPTION_TEXT: &str = "Scaling mode";
pub const DEFAULT_RENDER_FILTER: &str = "good";

/// Supported X11 RENDER filter names (`filter_names` in `render.c`).
pub const FILTER_NAMES: &[&str] = &["nearest", "bilinear", "fast", "good", "best"];

/// Human-readable descriptions for `FILTER_NAMES` (`filter_descs` in `render.c`).
pub const FILTER_DESCS: &[&str] = &[
    "Nearest neighbor (bad quality)",
    "Bilinear",
    "Fast",
    "Good",
    "Best",
];

/// Requested XCB RENDER extension protocol version (`0.11`) and minimum (`0.6`).
pub const RENDER_PROTOCOL_MAJOR: u32 = 0;
pub const RENDER_PROTOCOL_MINOR: u32 = 11;
pub const RENDER_MIN_MINOR: u32 = 6;

/// VLC 32-bit packed RGBA/ARGB/BGRA/ABGR fourcc constants from `vlc_fourcc.h`.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// XCB resource identifier aliases.
pub type XcbPixmap = u32;
pub type XcbWindow = u32;
pub type XcbRenderPicture = u32;
pub type XcbRenderPictFormat = u32;
pub type XcbGContext = u32;
pub type XcbShmSeg = u32;
pub type XcbColormap = u32;
pub type XcbVisualId = u32;

/// Sentinel XCB RENDER picture ID (`XCB_RENDER_PICTURE_NONE`).
pub const XCB_RENDER_PICTURE_NONE: XcbRenderPicture = 0;

/// XCB configure-window bitmask flags used by `SetDisplaySize`.
pub const XCB_CONFIG_WINDOW_WIDTH: u16 = 1 << 2;
pub const XCB_CONFIG_WINDOW_HEIGHT: u16 = 1 << 3;

/// XCB create-window attribute bitmask flags used by `Open`.
pub const XCB_CW_BORDER_PIXEL: u32 = 1 << 3;
pub const XCB_CW_EVENT_MASK: u32 = 1 << 11;
pub const XCB_CW_COLORMAP: u32 = 1 << 13;

/// Video frame orientation matching `video_orientation_t` in `vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Returns `true` when X and Y axes are transposed (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// XCB image pixel transfer format (`xcb_image_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbImageFormat {
    XYBitmap = 0,
    XYPixmap = 1,
    ZPixmap = 2,
}

/// XCB RENDER picture format type (`xcb_render_pict_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbRenderPictType {
    Indexed = 0,
    Direct = 1,
}

/// XCB RENDER compositing operator (`xcb_render_pict_op_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbRenderPictOp {
    Src = 1,
    Over = 3,
    InReverse = 8,
    Add = 12,
}

/// XCB colormap allocation mode (`xcb_colormap_alloc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbColormapAlloc {
    None = 0,
    All = 1,
}

/// XCB window class (`xcb_window_class_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u16)]
pub enum XcbWindowClass {
    CopyFromParent = 0,
    InputOutput = 1,
    InputOnly = 2,
}

/// XCB pixmap format descriptor (`xcb_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbFormat {
    pub depth: u8,
    pub bits_per_pixel: u8,
    pub scanline_pad: u8,
}

/// XCB RENDER direct-color channel shifts and masks (`xcb_render_directformat_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbRenderDirectFormat {
    pub red_shift: u16,
    pub red_mask: u16,
    pub green_shift: u16,
    pub green_mask: u16,
    pub blue_shift: u16,
    pub blue_mask: u16,
    pub alpha_shift: u16,
    pub alpha_mask: u16,
}

/// XCB RENDER picture format entry (`xcb_render_pictforminfo_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbRenderPictFormInfo {
    pub id: XcbRenderPictFormat,
    pub pict_type: XcbRenderPictType,
    pub depth: u8,
    pub direct: XcbRenderDirectFormat,
    pub colormap: XcbColormap,
}

/// XCB RENDER visual-to-format mapping (`xcb_render_pictvisual_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbRenderPictVisual {
    pub visual: XcbVisualId,
    pub format: XcbRenderPictFormat,
}

/// XCB RENDER depth entry (`xcb_render_pictdepth_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictDepth {
    pub depth: u8,
    pub visuals: Vec<XcbRenderPictVisual>,
}

/// XCB RENDER screen entry (`xcb_render_pictscreen_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderPictScreen {
    pub depths: Vec<XcbRenderPictDepth>,
    pub fallback: XcbRenderPictFormat,
}

/// XCB root screen descriptor (`xcb_screen_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbScreen {
    pub root: XcbWindow,
    pub black_pixel: u32,
    pub root_visual: XcbVisualId,
}

/// XCB connection setup data (`xcb_setup_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbSetup {
    pub image_byte_order_msb: bool,
    pub pixmap_formats: Vec<XcbFormat>,
    pub roots: Vec<XcbScreen>,
}

/// Reply to `xcb_render_query_version`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbRenderQueryVersionReply {
    pub major_version: u32,
    pub minor_version: u32,
}

/// Reply to `xcb_render_query_pict_formats`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbRenderQueryPictFormatsReply {
    pub formats: Vec<XcbRenderPictFormInfo>,
    pub screens: Vec<XcbRenderPictScreen>,
}

/// X11 rectangle (`xcb_rectangle_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbRectangle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

/// XCB RENDER 16-bit RGBA color (`xcb_render_color_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbRenderColor {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub alpha: u16,
}

/// XCB RENDER 3x3 fixed-point homogeneous transform (`xcb_render_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbRenderTransform {
    pub matrix11: i32,
    pub matrix12: i32,
    pub matrix13: i32,
    pub matrix21: i32,
    pub matrix22: i32,
    pub matrix23: i32,
    pub matrix31: i32,
    pub matrix32: i32,
    pub matrix33: i32,
}

/// Video format subset required by X11 RENDER (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub chroma: VlcFourcc,
    pub orientation: VideoOrientation,
}

/// Video output placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Display window configuration (`vout_display_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutDisplayConfig {
    pub window_xid: XcbWindow,
    pub display_width: u32,
    pub display_height: u32,
}

/// Planar pixel buffer slice (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pitch: i32,
    pub pixel_pitch: i32,
    pub lines: i32,
    pub pixels: Vec<u8>,
}

impl PicturePlane {
    /// Returns `(pixel_width, lines)` derived safely from `pitch / pixel_pitch`.
    pub fn dimensions(&self) -> VlcResult<(u16, u16)> {
        if self.pixel_pitch <= 0 || self.pitch < 0 || self.lines < 0 {
            return Err(VlcError::InvalidArg(
                "invalid picture plane pitch or line count".into(),
            ));
        }
        let width = self.pitch / self.pixel_pitch;
        let width_u16 = u16::try_from(width)
            .map_err(|_| VlcError::InvalidArg("plane width exceeds u16".into()))?;
        let lines_u16 = u16::try_from(self.lines)
            .map_err(|_| VlcError::InvalidArg("plane lines exceed u16".into()))?;
        Ok((width_u16, lines_u16))
    }

    /// Returns the total byte span (`pitch * lines`) capped to available pixel bytes.
    pub fn byte_len(&self) -> usize {
        if self.pitch <= 0 || self.lines <= 0 {
            return 0;
        }
        let expected = (self.pitch as usize).saturating_mul(self.lines as usize);
        expected.min(self.pixels.len())
    }
}

/// Shared memory picture buffer metadata (`picture_buffer_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PictureBuffer {
    pub fd: Option<i32>,
    pub offset: usize,
}

/// Video or subpicture frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub buffer: Option<PictureBuffer>,
}

/// Rendered subpicture region (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegionRendered {
    pub picture: Picture,
    pub place: VoutDisplayPlace,
    pub alpha: u8,
}

/// Rendered subpicture frame (`vlc_render_subpicture`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Drawable XIDs allocated by `Open` (`sys->drawable` in `render.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RenderDrawables {
    pub source: XcbPixmap,
    pub crop: XcbPixmap,
    pub scale: XcbPixmap,
    pub subpic: XcbPixmap,
    pub subpic_crop: XcbPixmap,
    pub alpha: XcbPixmap,
    pub dest: XcbWindow,
}

/// RENDER picture XIDs allocated by `Open` (`sys->picture` in `render.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RenderPictures {
    pub source: XcbRenderPicture,
    pub crop: XcbRenderPicture,
    pub scale: XcbRenderPicture,
    pub subpic: XcbRenderPicture,
    pub subpic_crop: XcbRenderPicture,
    pub alpha: XcbRenderPicture,
    pub dest: XcbRenderPicture,
}

/// Selected ARGB and 8-bit Alpha RENDER formats (`sys->format` in `render.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RenderFormats {
    pub argb: XcbRenderPictFormat,
    pub alpha: XcbRenderPictFormat,
}

/// Private state of the X11 RENDER display (`vout_display_sys_t` in `render.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplaySys {
    pub drawable: RenderDrawables,
    pub picture: RenderPictures,
    pub format: RenderFormats,
    pub gc: XcbGContext,
    pub segment: XcbShmSeg,
    pub root: XcbWindow,
    pub filter: Option<String>,
    pub src_x: i32,
    pub src_y: i32,
    pub spu_chromas: [VlcFourcc; 2],
}

/// Diagnostic log severity produced during XCB RENDER operations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RenderLogLevel {
    Debug,
    Error,
}

/// Diagnostic message captured by `XcbRenderBackend`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RenderLogEntry {
    pub level: RenderLogLevel,
    pub message: String,
}

/// Abstract XCB + XCB-RENDER + XCB-SHM transport trait mirroring the C calls in `render.c`.
pub trait XcbRenderBackend {
    fn get_setup(&self) -> &XcbSetup;
    fn generate_id(&mut self) -> u32;
    fn render_query_version(
        &mut self,
        major: u32,
        minor: u32,
    ) -> VlcResult<XcbRenderQueryVersionReply>;
    fn render_query_pict_formats(&mut self) -> VlcResult<XcbRenderQueryPictFormatsReply>;
    fn shm_check(&mut self) -> bool;
    fn shm_attach_fd(&mut self, segment: XcbShmSeg, fd: i32, read_only: bool) -> VlcResult<()>;
    fn shm_detach(&mut self, segment: XcbShmSeg);

    #[allow(clippy::too_many_arguments)]
    fn shm_put_image(
        &mut self,
        drawable: XcbPixmap,
        gc: XcbGContext,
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
    );

    #[allow(clippy::too_many_arguments)]
    fn put_image(
        &mut self,
        format: XcbImageFormat,
        drawable: XcbPixmap,
        gc: XcbGContext,
        width: u16,
        height: u16,
        dst_x: i16,
        dst_y: i16,
        left_pad: u8,
        depth: u8,
        data: &[u8],
    );

    fn create_pixmap(
        &mut self,
        depth: u8,
        pid: XcbPixmap,
        drawable: XcbWindow,
        width: u16,
        height: u16,
    );
    fn free_pixmap(&mut self, pid: XcbPixmap);
    fn create_gc(&mut self, cid: XcbGContext, drawable: XcbWindow);
    fn create_colormap(
        &mut self,
        alloc: XcbColormapAlloc,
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
        class: XcbWindowClass,
        visual: XcbVisualId,
        value_mask: u32,
        value_list: &[u32],
    );
    fn configure_window(&mut self, wid: XcbWindow, value_mask: u16, value_list: &[u32]);
    fn map_window(&mut self, wid: XcbWindow);

    fn render_create_picture(
        &mut self,
        pid: XcbRenderPicture,
        drawable: XcbWindow,
        format: XcbRenderPictFormat,
    );
    fn render_free_picture(&mut self, pid: XcbRenderPicture);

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

    #[allow(clippy::too_many_arguments)]
    fn render_composite_checked(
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
    ) -> VlcResult<()>;

    fn render_fill_rectangles(
        &mut self,
        op: XcbRenderPictOp,
        dst: XcbRenderPicture,
        color: XcbRenderColor,
        rects: &[XcbRectangle],
    );
    fn render_set_picture_transform(
        &mut self,
        picture: XcbRenderPicture,
        transform: XcbRenderTransform,
    );
    fn render_set_picture_filter(&mut self, picture: XcbRenderPicture, filter: &str);
    fn manage_events(&mut self) -> VlcResult<()>;
    fn flush(&mut self);
    fn disconnect(&mut self);
    fn log(&mut self, level: RenderLogLevel, msg: &str);
}

/// Port of `vlc_xcb_DepthToPixmapFormat` (`pictures.c` helper used by `ParseFormat`).
pub fn depth_to_pixmap_format(setup: &XcbSetup, depth: u8) -> Option<&XcbFormat> {
    for fmt in &setup.pixmap_formats {
        if fmt.depth == depth {
            if fmt.bits_per_pixel < depth
                || fmt.bits_per_pixel == 0
                || (fmt.scanline_pad % fmt.bits_per_pixel) != 0
            {
                return None;
            }
            return Some(fmt);
        }
    }
    None
}

/// Port of `ParseFormat` with explicit endianness selection (`WORDS_BIGENDIAN`).
///
/// Converts an XCB RENDER `Direct` 32-bit picture format into a VLC fourcc chroma.
pub fn parse_format(
    setup: &XcbSetup,
    pfi: &XcbRenderPictFormInfo,
    big_endian: bool,
) -> Option<VlcFourcc> {
    if pfi.pict_type != XcbRenderPictType::Direct {
        return None;
    }

    let pixfmt = depth_to_pixmap_format(setup, pfi.depth)?;
    let bpp = pixfmt.bits_per_pixel;
    let d = &pfi.direct;

    if pfi.depth == 32
        && bpp == 32
        && d.red_mask == 0xff
        && d.green_mask == 0xff
        && d.blue_mask == 0xff
        && d.alpha_mask == 0xff
    {
        if big_endian {
            if d.red_shift == 24 && d.green_shift == 16 && d.blue_shift == 8 {
                return Some(VLC_CODEC_RGBA);
            }
            if d.red_shift == 8 && d.green_shift == 16 && d.blue_shift == 24 {
                return Some(VLC_CODEC_BGRA);
            }
            if d.red_shift == 16 && d.green_shift == 8 && d.blue_shift == 0 {
                return Some(VLC_CODEC_ARGB);
            }
            if d.red_shift == 0 && d.green_shift == 8 && d.blue_shift == 16 {
                return Some(VLC_CODEC_ABGR);
            }
        } else {
            if d.red_shift == 0 && d.green_shift == 8 && d.blue_shift == 16 {
                return Some(VLC_CODEC_RGBA);
            }
            if d.red_shift == 16 && d.green_shift == 8 && d.blue_shift == 0 {
                return Some(VLC_CODEC_BGRA);
            }
            if d.red_shift == 8 && d.green_shift == 16 && d.blue_shift == 24 {
                return Some(VLC_CODEC_ARGB);
            }
            if d.red_shift == 24 && d.green_shift == 16 && d.blue_shift == 8 {
                return Some(VLC_CODEC_ABGR);
            }
        }
    }

    None
}

/// Port of `ParseFormat` using the host target's endianness.
pub fn parse_format_native(setup: &XcbSetup, pfi: &XcbRenderPictFormInfo) -> Option<VlcFourcc> {
    parse_format(setup, pfi, cfg!(target_endian = "big"))
}

/// Port of `FindPictScreen` (`render.c`).
///
/// Finds the RENDER screen descriptor matching `screen_index` in `setup.roots`.
pub fn find_pict_screen<'a>(
    setup: &XcbSetup,
    screen_index: usize,
    reply: &'a XcbRenderQueryPictFormatsReply,
) -> Option<&'a XcbRenderPictScreen> {
    if screen_index >= setup.roots.len() {
        return None;
    }
    reply.screens.get(screen_index)
}

/// Port of `FindVisual` (`render.c`).
///
/// Finds the X11 visual ID associated with RENDER picture format `fmt_id` on `screen_index`.
pub fn find_visual(
    setup: &XcbSetup,
    screen_index: usize,
    reply: &XcbRenderQueryPictFormatsReply,
    fmt_id: XcbRenderPictFormat,
) -> Option<XcbVisualId> {
    let rs = find_pict_screen(setup, screen_index, reply)?;
    for rd in &rs.depths {
        for pv in &rd.visuals {
            if pv.format == fmt_id {
                return Some(pv.visual);
            }
        }
    }
    None
}

/// Port of `CheckRender` (`render.c`).
///
/// Verifies that the X server exposes RENDER version `0.6` .. `0.x`.
pub fn check_render(backend: &mut impl XcbRenderBackend) -> bool {
    let reply = match backend.render_query_version(RENDER_PROTOCOL_MAJOR, RENDER_PROTOCOL_MINOR) {
        Ok(r) => r,
        Err(_) => {
            backend.log(RenderLogLevel::Error, "RENDER extension not available");
            return false;
        }
    };

    if reply.major_version > 0 {
        backend.log(
            RenderLogLevel::Debug,
            &format!(
                "RENDER extension v{}.{} unknown",
                reply.major_version, reply.minor_version
            ),
        );
        false
    } else if reply.major_version == 0 && reply.minor_version < RENDER_MIN_MINOR {
        backend.log(
            RenderLogLevel::Debug,
            &format!(
                "RENDER extension v{}.{} too old",
                reply.major_version, reply.minor_version
            ),
        );
        false
    } else {
        backend.log(
            RenderLogLevel::Debug,
            &format!(
                "using RENDER extension v{}.{}",
                reply.major_version, reply.minor_version
            ),
        );
        true
    }
}

/// Computes `(src_x, src_y, transform)` for `CreateBuffers` (`render.c`).
///
/// Maps destination placement coordinates back to source crop coordinates in
/// homogeneous fixed-point RENDER matrix coordinates.
pub fn compute_crop_transform(
    orientation: VideoOrientation,
    visible_width: u32,
    visible_height: u32,
    place: &VoutDisplayPlace,
) -> VlcResult<(i32, i32, XcbRenderTransform)> {
    let pw = i32::try_from(place.width)
        .map_err(|_| VlcError::InvalidArg("place width overflows i32".into()))?;
    let ph = i32::try_from(place.height)
        .map_err(|_| VlcError::InvalidArg("place height overflows i32".into()))?;
    let vw = i32::try_from(visible_width)
        .map_err(|_| VlcError::InvalidArg("visible_width overflows i32".into()))?;
    let vh = i32::try_from(visible_height)
        .map_err(|_| VlcError::InvalidArg("visible_height overflows i32".into()))?;

    let mut ax: i32 = ph;
    let mut ay: i32 = pw;
    let mut bx: i32 = 0;
    let mut by: i32 = 0;

    match orientation {
        VideoOrientation::TopLeft | VideoOrientation::LeftTop => {}
        VideoOrientation::TopRight | VideoOrientation::RightTop => {
            ax = -ax;
            bx -= pw;
        }
        VideoOrientation::BottomLeft | VideoOrientation::LeftBottom => {
            ay = -ay;
            by -= ph;
        }
        VideoOrientation::BottomRight | VideoOrientation::RightBottom => {
            ax = -ax;
            ay = -ay;
            bx -= pw;
            by -= ph;
        }
    }

    let z = pw
        .checked_mul(ph)
        .ok_or_else(|| VlcError::InvalidArg("place area overflows i32".into()))?;

    let mut transform = XcbRenderTransform {
        matrix33: z,
        ..XcbRenderTransform::default()
    };

    if orientation.is_swap() {
        transform.matrix12 = ay.saturating_mul(vw);
        transform.matrix21 = ax.saturating_mul(vh);
    } else {
        transform.matrix11 = ax.saturating_mul(vw);
        transform.matrix22 = ay.saturating_mul(vh);
    }

    Ok((bx, by, transform))
}

/// Converts 8-bit VLC subpicture region alpha (`0..=255`) to 16-bit RENDER alpha (`0..=0xffff`).
///
/// Mirrors `lroundf(reg->i_alpha * (0xffffp0f / 0xffp0f))` in `RenderRegion`.
pub fn compute_subpic_alpha(alpha: u8) -> u16 {
    const ALPHA_FIXED: f32 = (0xffffu16 as f32) / (0xffu8 as f32);
    ((alpha as f32) * ALPHA_FIXED).round() as u16
}

/// Computes the homogeneous scaling transform used by `RenderRegion` (`render.c`).
pub fn compute_subpic_transform(
    visible_width: u32,
    visible_height: u32,
    place_width: u32,
    place_height: u32,
) -> VlcResult<XcbRenderTransform> {
    if place_width == 0 || place_height == 0 {
        return Err(VlcError::InvalidArg(
            "subpicture destination dimensions must be non-zero".into(),
        ));
    }
    let m11 = (10_000i64 * i64::from(visible_width)) / i64::from(place_width);
    let m22 = (10_000i64 * i64::from(visible_height)) / i64::from(place_height);
    let matrix11 = i32::try_from(m11)
        .map_err(|_| VlcError::InvalidArg("subpicture transform matrix11 overflow".into()))?;
    let matrix22 = i32::try_from(m22)
        .map_err(|_| VlcError::InvalidArg("subpicture transform matrix22 overflow".into()))?;

    Ok(XcbRenderTransform {
        matrix11,
        matrix22,
        matrix33: 10_000,
        ..XcbRenderTransform::default()
    })
}

/// Converts an X11 filter name to ISO 8859-1 compatible ASCII/Latin-1 string,
/// mirroring `ToCharset("ISO 8859-1", filter, ...)` in `Open`.
pub fn to_iso_8859_1_filter(filter: &str) -> Option<String> {
    if filter.chars().all(|c| (c as u32) <= 0xff) {
        Some(filter.to_string())
    } else {
        None
    }
}

/// Stateful X11 RENDER display controller porting `vout_display_t` + `ops` from `render.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbRenderDisplay {
    pub sys: VoutDisplaySys,
    pub source: VideoFormat,
    pub place: VoutDisplayPlace,
    pub cfg: VoutDisplayConfig,
    pub subpicture_chromas: Vec<VlcFourcc>,
}

impl XcbRenderDisplay {
    /// Port of `Open(vout_display_t *vd, video_format_t *fmtp, ...)` in `render.c`.
    pub fn open(
        backend: &mut impl XcbRenderBackend,
        mut source: VideoFormat,
        place: VoutDisplayPlace,
        cfg: VoutDisplayConfig,
        screen_index: usize,
        filter_setting: Option<&str>,
    ) -> VlcResult<Self> {
        let screen = *backend
            .get_setup()
            .roots
            .get(screen_index)
            .ok_or_else(|| VlcError::Generic("X11 screen index out of range".into()))?;

        if !check_render(backend) {
            backend.disconnect();
            return Err(VlcError::Generic("RENDER extension check failed".into()));
        }

        let pic_fmt_r = match backend.render_query_pict_formats() {
            Ok(r) => r,
            Err(err) => {
                backend.disconnect();
                return Err(err);
            }
        };

        let setup = backend.get_setup().clone();
        let mut format = RenderFormats::default();
        let mut visual: XcbVisualId = 0;

        for pic_fmt in &pic_fmt_r.formats {
            if pic_fmt.depth == 8 && pic_fmt.direct.alpha_mask == 0xff {
                format.alpha = pic_fmt.id;
                continue;
            }

            let Some(vid) = find_visual(&setup, screen_index, &pic_fmt_r, pic_fmt.id) else {
                continue;
            };
            if vid == 0 {
                continue;
            }

            if pic_fmt.depth != 32 {
                continue;
            }

            let Some(chroma) = parse_format_native(&setup, pic_fmt) else {
                continue;
            };

            source.chroma = chroma;
            format.argb = pic_fmt.id;
            visual = vid;
        }

        if format.argb == 0 || format.alpha == 0 {
            backend.disconnect();
            return Err(VlcError::Generic(
                "missing 32-bit ARGB or 8-bit alpha RENDER format".into(),
            ));
        }

        backend.log(
            RenderLogLevel::Debug,
            &format!("using RENDER picture format {}", format.argb),
        );
        backend.log(
            RenderLogLevel::Debug,
            &format!("using X11 visual 0x{visual:x}"),
        );

        let filter = if let Some(f) = filter_setting {
            backend.log(RenderLogLevel::Debug, &format!("using filter \"{f}\""));
            to_iso_8859_1_filter(f)
        } else {
            None
        };

        let drawable = RenderDrawables {
            source: backend.generate_id(),
            crop: backend.generate_id(),
            scale: backend.generate_id(),
            subpic: backend.generate_id(),
            subpic_crop: backend.generate_id(),
            alpha: backend.generate_id(),
            dest: backend.generate_id(),
        };
        let picture = RenderPictures {
            source: backend.generate_id(),
            crop: backend.generate_id(),
            scale: backend.generate_id(),
            subpic: backend.generate_id(),
            subpic_crop: backend.generate_id(),
            alpha: backend.generate_id(),
            dest: backend.generate_id(),
        };
        let gc = backend.generate_id();
        let segment = if backend.shm_check() {
            backend.generate_id()
        } else {
            0
        };

        let cmap = backend.generate_id();
        let cw_mask = XCB_CW_BORDER_PIXEL | XCB_CW_EVENT_MASK | XCB_CW_COLORMAP;
        let cw_list = [screen.black_pixel, 0, cmap];

        backend.create_colormap(XcbColormapAlloc::None, cmap, screen.root, visual);
        backend.create_pixmap(
            32,
            drawable.source,
            screen.root,
            source.width as u16,
            source.height as u16,
        );
        backend.create_gc(gc, drawable.source);
        backend.create_window(
            32,
            drawable.dest,
            cfg.window_xid,
            0,
            0,
            cfg.display_width as u16,
            cfg.display_height as u16,
            0,
            XcbWindowClass::InputOutput,
            visual,
            cw_mask,
            &cw_list,
        );
        backend.render_create_picture(picture.source, drawable.source, format.argb);
        backend.render_create_picture(picture.dest, drawable.dest, format.argb);

        let spu_chromas = [source.chroma, VlcFourcc(0)];
        let sys = VoutDisplaySys {
            drawable,
            picture,
            format,
            gc,
            segment,
            root: screen.root,
            filter,
            src_x: 0,
            src_y: 0,
            spu_chromas,
        };

        let mut display = Self {
            sys,
            source,
            place,
            cfg,
            subpicture_chromas: vec![spu_chromas[0]],
        };
        display.create_buffers(backend)?;
        backend.map_window(display.sys.drawable.dest);

        Ok(display)
    }

    /// Port of `PictureAttach` (`render.c`).
    pub fn picture_attach(
        &self,
        backend: &mut impl XcbRenderBackend,
        pic: &Picture,
    ) -> Option<usize> {
        let segment = self.sys.segment;
        let buf = pic.buffer?;
        let fd = buf.fd?;
        if segment == 0 || fd == -1 {
            return None;
        }
        if backend.shm_attach_fd(segment, fd, true).is_err() {
            return None;
        }
        Some(buf.offset)
    }

    /// Port of `PictureDetach` (`render.c`).
    pub fn picture_detach(&self, backend: &mut impl XcbRenderBackend) {
        backend.shm_detach(self.sys.segment);
    }

    /// Port of `RenderRegion` (`render.c`).
    pub fn render_region(
        &self,
        backend: &mut impl XcbRenderBackend,
        reg: &SubpictureRegionRendered,
    ) -> VlcResult<()> {
        let pic = &reg.picture;
        let plane = pic
            .planes
            .first()
            .ok_or_else(|| VlcError::InvalidArg("subpicture region has no pixel plane".into()))?;
        let (plane_w, plane_h) = plane.dimensions()?;
        let sw = u16::try_from(reg.place.width)
            .map_err(|_| VlcError::InvalidArg("subpicture width exceeds u16".into()))?;
        let sh = u16::try_from(reg.place.height)
            .map_err(|_| VlcError::InvalidArg("subpicture height exceeds u16".into()))?;
        let rects = [XcbRectangle {
            x: 0,
            y: 0,
            width: sw,
            height: sh,
        }];

        backend.create_pixmap(
            32,
            self.sys.drawable.subpic,
            self.sys.root,
            pic.format.width as u16,
            pic.format.height as u16,
        );
        backend.create_pixmap(32, self.sys.drawable.subpic_crop, self.sys.root, sw, sh);
        backend.create_pixmap(8, self.sys.drawable.alpha, self.sys.root, sw, sh);
        backend.render_create_picture(
            self.sys.picture.subpic,
            self.sys.drawable.subpic,
            self.sys.format.argb,
        );
        backend.render_create_picture(
            self.sys.picture.subpic_crop,
            self.sys.drawable.subpic_crop,
            self.sys.format.argb,
        );
        backend.render_create_picture(
            self.sys.picture.alpha,
            self.sys.drawable.alpha,
            self.sys.format.alpha,
        );

        // Upload region
        let data_len = plane.byte_len();
        backend.put_image(
            XcbImageFormat::ZPixmap,
            self.sys.drawable.subpic,
            self.sys.gc,
            plane_w,
            plane_h,
            0,
            0,
            0,
            32,
            &plane.pixels[..data_len],
        );

        // Crop the picture with pixel accuracy
        backend.render_composite(
            XcbRenderPictOp::Src,
            self.sys.picture.subpic,
            XCB_RENDER_PICTURE_NONE,
            self.sys.picture.subpic_crop,
            pic.format.x_offset as i16,
            pic.format.y_offset as i16,
            0,
            0,
            0,
            0,
            pic.format.visible_width as u16,
            pic.format.visible_height as u16,
        );

        // Copy alpha channel
        backend.render_composite(
            XcbRenderPictOp::Src,
            self.sys.picture.subpic_crop,
            XCB_RENDER_PICTURE_NONE,
            self.sys.picture.alpha,
            0,
            0,
            0,
            0,
            0,
            0,
            sw,
            sh,
        );

        // Force alpha channel to maximum (compensates pre-multiplied RGB vs straight RGB)
        const ALPHA_ONE_COLOR: XcbRenderColor = XcbRenderColor {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 0xffff,
        };
        backend.render_fill_rectangles(
            XcbRenderPictOp::Add,
            self.sys.picture.subpic_crop,
            ALPHA_ONE_COLOR,
            &rects,
        );

        // Multiply by region and subpicture alpha factors
        let alpha_color = XcbRenderColor {
            red: 0,
            green: 0,
            blue: 0,
            alpha: compute_subpic_alpha(reg.alpha),
        };
        backend.render_fill_rectangles(
            XcbRenderPictOp::InReverse,
            self.sys.picture.subpic_crop,
            alpha_color,
            &rects,
        );

        let transform = compute_subpic_transform(
            pic.format.visible_width,
            pic.format.visible_height,
            reg.place.width,
            reg.place.height,
        )?;

        backend.render_set_picture_transform(self.sys.picture.subpic_crop, transform);
        backend.render_set_picture_transform(self.sys.picture.alpha, transform);

        if let Some(ref filter) = self.sys.filter {
            backend.render_set_picture_filter(self.sys.picture.subpic_crop, filter);
            backend.render_set_picture_filter(self.sys.picture.alpha, filter);
        }

        backend.render_composite(
            XcbRenderPictOp::Over,
            self.sys.picture.subpic_crop,
            self.sys.picture.alpha,
            self.sys.picture.scale,
            0,
            0,
            0,
            0,
            reg.place.x as i16,
            reg.place.y as i16,
            sw,
            sh,
        );

        backend.render_free_picture(self.sys.picture.alpha);
        backend.render_free_picture(self.sys.picture.subpic_crop);
        backend.render_free_picture(self.sys.picture.subpic);
        backend.free_pixmap(self.sys.drawable.alpha);
        backend.free_pixmap(self.sys.drawable.subpic_crop);
        backend.free_pixmap(self.sys.drawable.subpic);

        Ok(())
    }

    /// Port of `Prepare` (`render.c`).
    pub fn prepare(
        &self,
        backend: &mut impl XcbRenderBackend,
        pic: &Picture,
        subpic: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) -> VlcResult<()> {
        let plane = pic
            .planes
            .first()
            .ok_or_else(|| VlcError::InvalidArg("picture has no pixel plane".into()))?;
        let (plane_w, plane_h) = plane.dimensions()?;

        let offset = self.picture_attach(backend, pic);
        if let Some(shm_offset) = offset {
            backend.shm_put_image(
                self.sys.drawable.source,
                self.sys.gc,
                plane_w,
                plane_h,
                0,
                0,
                plane_w,
                plane_h,
                0,
                0,
                32,
                XcbImageFormat::ZPixmap,
                false,
                self.sys.segment,
                shm_offset as u32,
            );
        } else {
            let data_len = plane.byte_len();
            backend.put_image(
                XcbImageFormat::ZPixmap,
                self.sys.drawable.source,
                self.sys.gc,
                plane_w,
                plane_h,
                0,
                0,
                0,
                32,
                &plane.pixels[..data_len],
            );
        }

        // Crop the picture with pixel accuracy
        backend.render_composite(
            XcbRenderPictOp::Src,
            self.sys.picture.source,
            XCB_RENDER_PICTURE_NONE,
            self.sys.picture.crop,
            self.source.x_offset as i16,
            self.source.y_offset as i16,
            0,
            0,
            0,
            0,
            self.source.visible_width as u16,
            self.source.visible_height as u16,
        );

        // Blank background
        const BLACK_COLOR: XcbRenderColor = XcbRenderColor {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 0xffff,
        };
        let rects = [XcbRectangle {
            x: 0,
            y: 0,
            width: self.cfg.display_width as u16,
            height: self.cfg.display_height as u16,
        }];
        backend.render_fill_rectangles(
            XcbRenderPictOp::Src,
            self.sys.picture.scale,
            BLACK_COLOR,
            &rects,
        );

        // Scale and orient the picture
        backend.render_composite(
            XcbRenderPictOp::Src,
            self.sys.picture.crop,
            XCB_RENDER_PICTURE_NONE,
            self.sys.picture.scale,
            self.sys.src_x as i16,
            self.sys.src_y as i16,
            0,
            0,
            self.place.x as i16,
            self.place.y as i16,
            self.place.width as u16,
            self.place.height as u16,
        );

        if offset.is_some() {
            self.picture_detach(backend);
        }

        // Blend subpictures
        if let Some(spu) = subpic {
            for region in &spu.regions {
                self.render_region(backend, region)?;
            }
        }

        backend.flush();
        Ok(())
    }

    /// Port of `Display` (`render.c`).
    pub fn display(&self, backend: &mut impl XcbRenderBackend, _pic: &Picture) {
        let _ = backend.manage_events();

        if let Err(err) = backend.render_composite_checked(
            XcbRenderPictOp::Src,
            self.sys.picture.scale,
            XCB_RENDER_PICTURE_NONE,
            self.sys.picture.dest,
            0,
            0,
            0,
            0,
            0,
            0,
            self.cfg.display_width as u16,
            self.cfg.display_height as u16,
        ) {
            backend.log(
                RenderLogLevel::Debug,
                &format!("cannot composite: RENDER error ({err})"),
            );
        }
    }

    /// Port of `CreateBuffers` (`render.c`).
    pub fn create_buffers(&mut self, backend: &mut impl XcbRenderBackend) -> VlcResult<()> {
        backend.create_pixmap(
            32,
            self.sys.drawable.crop,
            self.sys.root,
            self.source.visible_width as u16,
            self.source.visible_height as u16,
        );
        backend.create_pixmap(
            32,
            self.sys.drawable.scale,
            self.sys.root,
            self.cfg.display_width as u16,
            self.cfg.display_height as u16,
        );
        backend.render_create_picture(
            self.sys.picture.crop,
            self.sys.drawable.crop,
            self.sys.format.argb,
        );
        backend.render_create_picture(
            self.sys.picture.scale,
            self.sys.drawable.scale,
            self.sys.format.argb,
        );

        let (src_x, src_y, transform) = compute_crop_transform(
            self.source.orientation,
            self.source.visible_width,
            self.source.visible_height,
            &self.place,
        )?;
        self.sys.src_x = src_x;
        self.sys.src_y = src_y;

        backend.render_set_picture_transform(self.sys.picture.crop, transform);
        if let Some(ref filter) = self.sys.filter {
            backend.render_set_picture_filter(self.sys.picture.crop, filter);
        }
        Ok(())
    }

    /// Port of `DeleteBuffers` (`render.c`).
    pub fn delete_buffers(&self, backend: &mut impl XcbRenderBackend) {
        backend.render_free_picture(self.sys.picture.scale);
        backend.render_free_picture(self.sys.picture.crop);
        backend.free_pixmap(self.sys.drawable.scale);
        backend.free_pixmap(self.sys.drawable.crop);
    }

    /// Port of `UpdateOutput` (`render.c`).
    pub fn update_output(&mut self, backend: &mut impl XcbRenderBackend) -> VlcResult<()> {
        self.delete_buffers(backend);
        self.create_buffers(backend)?;
        backend.flush();
        Ok(())
    }

    /// Port of `SetDisplaySize` (`render.c`).
    pub fn set_display_size(
        &mut self,
        backend: &mut impl XcbRenderBackend,
        width: u32,
        height: u32,
    ) -> VlcResult<()> {
        self.cfg.display_width = width;
        self.cfg.display_height = height;

        let mask = XCB_CONFIG_WINDOW_WIDTH | XCB_CONFIG_WINDOW_HEIGHT;
        let values = [width, height];
        backend.configure_window(self.sys.drawable.dest, mask, &values);

        self.delete_buffers(backend);
        self.create_buffers(backend)?;
        backend.flush();
        Ok(())
    }

    /// Port of `PlacementChanged` (`render.c`).
    pub fn placement_changed(
        &mut self,
        backend: &mut impl XcbRenderBackend,
        place: VoutDisplayPlace,
    ) -> VlcResult<()> {
        self.place = place;
        self.update_output(backend)
    }

    /// Port of `AspectChanged` (`render.c`).
    pub fn aspect_changed(
        &mut self,
        backend: &mut impl XcbRenderBackend,
        source: VideoFormat,
    ) -> VlcResult<()> {
        self.source = source;
        self.update_output(backend)
    }

    /// Port of `Close` (`render.c`).
    pub fn close(mut self, backend: &mut impl XcbRenderBackend) {
        self.sys.filter = None;
        backend.disconnect();
    }
}

impl fmt::Display for XcbRenderTransform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[[{}, {}, {}], [{}, {}, {}], [{}, {}, {}]]",
            self.matrix11,
            self.matrix12,
            self.matrix13,
            self.matrix21,
            self.matrix22,
            self.matrix23,
            self.matrix31,
            self.matrix32,
            self.matrix33
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Eq, PartialEq)]
    enum RecordedOp {
        ShmAttach(XcbShmSeg, i32),
        ShmDetach(XcbShmSeg),
        ShmPutImage(XcbPixmap, u32),
        PutImage(XcbPixmap, usize),
        CreatePixmap(u8, XcbPixmap, u16, u16),
        FreePixmap(XcbPixmap),
        CreateWindow(XcbWindow, XcbVisualId, u16, u16),
        ConfigureWindow(XcbWindow, u16, Vec<u32>),
        MapWindow(XcbWindow),
        CreatePicture(XcbRenderPicture, XcbWindow, XcbRenderPictFormat),
        FreePicture(XcbRenderPicture),
        Composite(XcbRenderPictOp, XcbRenderPicture, XcbRenderPicture, XcbRenderPicture),
        FillRects(XcbRenderPictOp, XcbRenderPicture, XcbRenderColor),
        SetTransform(XcbRenderPicture, XcbRenderTransform),
        SetFilter(XcbRenderPicture, String),
        Flush,
        Disconnect,
    }

    struct MockBackend {
        setup: XcbSetup,
        version: Option<XcbRenderQueryVersionReply>,
        pict_formats: XcbRenderQueryPictFormatsReply,
        shm_supported: bool,
        shm_attach_ok: bool,
        next_id: u32,
        ops: Vec<RecordedOp>,
        logs: Vec<RenderLogEntry>,
    }

    impl MockBackend {
        fn standard(shm_supported: bool) -> Self {
            Self {
                setup: XcbSetup {
                    image_byte_order_msb: false,
                    pixmap_formats: vec![
                        XcbFormat {
                            depth: 8,
                            bits_per_pixel: 8,
                            scanline_pad: 8,
                        },
                        XcbFormat {
                            depth: 32,
                            bits_per_pixel: 32,
                            scanline_pad: 32,
                        },
                    ],
                    roots: vec![XcbScreen {
                        root: 100,
                        black_pixel: 0,
                        root_visual: 0x21,
                    }],
                },
                version: Some(XcbRenderQueryVersionReply {
                    major_version: 0,
                    minor_version: 11,
                }),
                pict_formats: XcbRenderQueryPictFormatsReply {
                    formats: vec![
                        XcbRenderPictFormInfo {
                            id: 1,
                            pict_type: XcbRenderPictType::Direct,
                            depth: 8,
                            direct: XcbRenderDirectFormat {
                                alpha_mask: 0xff,
                                ..Default::default()
                            },
                            colormap: 0,
                        },
                        XcbRenderPictFormInfo {
                            id: 2,
                            pict_type: XcbRenderPictType::Direct,
                            depth: 32,
                            direct: XcbRenderDirectFormat {
                                red_shift: 16,
                                red_mask: 0xff,
                                green_shift: 8,
                                green_mask: 0xff,
                                blue_shift: 0,
                                blue_mask: 0xff,
                                alpha_shift: 24,
                                alpha_mask: 0xff,
                            },
                            colormap: 0,
                        },
                    ],
                    screens: vec![XcbRenderPictScreen {
                        depths: vec![XcbRenderPictDepth {
                            depth: 32,
                            visuals: vec![XcbRenderPictVisual {
                                visual: 0x42,
                                format: 2,
                            }],
                        }],
                        fallback: 2,
                    }],
                },
                shm_supported,
                shm_attach_ok: true,
                next_id: 1000,
                ops: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl XcbRenderBackend for MockBackend {
        fn get_setup(&self) -> &XcbSetup {
            &self.setup
        }
        fn generate_id(&mut self) -> u32 {
            self.next_id += 1;
            self.next_id
        }
        fn render_query_version(
            &mut self,
            _major: u32,
            _minor: u32,
        ) -> VlcResult<XcbRenderQueryVersionReply> {
            self.version
                .ok_or_else(|| VlcError::Unsupported("no RENDER extension".into()))
        }
        fn render_query_pict_formats(&mut self) -> VlcResult<XcbRenderQueryPictFormatsReply> {
            Ok(self.pict_formats.clone())
        }
        fn shm_check(&mut self) -> bool {
            self.shm_supported
        }
        fn shm_attach_fd(&mut self, segment: XcbShmSeg, fd: i32, _read_only: bool) -> VlcResult<()> {
            if self.shm_attach_ok {
                self.ops.push(RecordedOp::ShmAttach(segment, fd));
                Ok(())
            } else {
                Err(VlcError::Io("remote X11".into()))
            }
        }
        fn shm_detach(&mut self, segment: XcbShmSeg) {
            self.ops.push(RecordedOp::ShmDetach(segment));
        }
        fn shm_put_image(
            &mut self,
            drawable: XcbPixmap,
            _gc: XcbGContext,
            _total_width: u16,
            _total_height: u16,
            _src_x: u16,
            _src_y: u16,
            _src_width: u16,
            _src_height: u16,
            _dst_x: i16,
            _dst_y: i16,
            _depth: u8,
            _format: XcbImageFormat,
            _send_event: bool,
            _shmseg: XcbShmSeg,
            offset: u32,
        ) {
            self.ops.push(RecordedOp::ShmPutImage(drawable, offset));
        }
        fn put_image(
            &mut self,
            _format: XcbImageFormat,
            drawable: XcbPixmap,
            _gc: XcbGContext,
            _width: u16,
            _height: u16,
            _dst_x: i16,
            _dst_y: i16,
            _left_pad: u8,
            _depth: u8,
            data: &[u8],
        ) {
            self.ops.push(RecordedOp::PutImage(drawable, data.len()));
        }
        fn create_pixmap(
            &mut self,
            depth: u8,
            pid: XcbPixmap,
            _drawable: XcbWindow,
            width: u16,
            height: u16,
        ) {
            self.ops
                .push(RecordedOp::CreatePixmap(depth, pid, width, height));
        }
        fn free_pixmap(&mut self, pid: XcbPixmap) {
            self.ops.push(RecordedOp::FreePixmap(pid));
        }
        fn create_gc(&mut self, _cid: XcbGContext, _drawable: XcbWindow) {}
        fn create_colormap(
            &mut self,
            _alloc: XcbColormapAlloc,
            _mid: XcbColormap,
            _window: XcbWindow,
            _visual: XcbVisualId,
        ) {
        }
        fn create_window(
            &mut self,
            _depth: u8,
            wid: XcbWindow,
            _parent: XcbWindow,
            _x: i16,
            _y: i16,
            width: u16,
            height: u16,
            _border_width: u16,
            _class: XcbWindowClass,
            visual: XcbVisualId,
            _value_mask: u32,
            _value_list: &[u32],
        ) {
            self.ops
                .push(RecordedOp::CreateWindow(wid, visual, width, height));
        }
        fn configure_window(&mut self, wid: XcbWindow, value_mask: u16, value_list: &[u32]) {
            self.ops.push(RecordedOp::ConfigureWindow(
                wid,
                value_mask,
                value_list.to_vec(),
            ));
        }
        fn map_window(&mut self, wid: XcbWindow) {
            self.ops.push(RecordedOp::MapWindow(wid));
        }
        fn render_create_picture(
            &mut self,
            pid: XcbRenderPicture,
            drawable: XcbWindow,
            format: XcbRenderPictFormat,
        ) {
            self.ops
                .push(RecordedOp::CreatePicture(pid, drawable, format));
        }
        fn render_free_picture(&mut self, pid: XcbRenderPicture) {
            self.ops.push(RecordedOp::FreePicture(pid));
        }
        fn render_composite(
            &mut self,
            op: XcbRenderPictOp,
            src: XcbRenderPicture,
            mask: XcbRenderPicture,
            dst: XcbRenderPicture,
            _src_x: i16,
            _src_y: i16,
            _mask_x: i16,
            _mask_y: i16,
            _dst_x: i16,
            _dst_y: i16,
            _width: u16,
            _height: u16,
        ) {
            self.ops.push(RecordedOp::Composite(op, src, mask, dst));
        }
        fn render_composite_checked(
            &mut self,
            op: XcbRenderPictOp,
            src: XcbRenderPicture,
            mask: XcbRenderPicture,
            dst: XcbRenderPicture,
            _src_x: i16,
            _src_y: i16,
            _mask_x: i16,
            _mask_y: i16,
            _dst_x: i16,
            _dst_y: i16,
            _width: u16,
            _height: u16,
        ) -> VlcResult<()> {
            self.ops.push(RecordedOp::Composite(op, src, mask, dst));
            Ok(())
        }
        fn render_fill_rectangles(
            &mut self,
            op: XcbRenderPictOp,
            dst: XcbRenderPicture,
            color: XcbRenderColor,
            _rects: &[XcbRectangle],
        ) {
            self.ops.push(RecordedOp::FillRects(op, dst, color));
        }
        fn render_set_picture_transform(
            &mut self,
            picture: XcbRenderPicture,
            transform: XcbRenderTransform,
        ) {
            self.ops.push(RecordedOp::SetTransform(picture, transform));
        }
        fn render_set_picture_filter(&mut self, picture: XcbRenderPicture, filter: &str) {
            self.ops
                .push(RecordedOp::SetFilter(picture, filter.to_string()));
        }
        fn manage_events(&mut self) -> VlcResult<()> {
            Ok(())
        }
        fn flush(&mut self) {
            self.ops.push(RecordedOp::Flush);
        }
        fn disconnect(&mut self) {
            self.ops.push(RecordedOp::Disconnect);
        }
        fn log(&mut self, level: RenderLogLevel, msg: &str) {
            self.logs.push(RenderLogEntry {
                level,
                message: msg.to_string(),
            });
        }
    }

    #[test]
    fn parse_format_endianness_and_masks() {
        let setup = XcbSetup {
            image_byte_order_msb: false,
            pixmap_formats: vec![XcbFormat {
                depth: 32,
                bits_per_pixel: 32,
                scanline_pad: 32,
            }],
            roots: vec![],
        };
        let pfi = XcbRenderPictFormInfo {
            id: 10,
            pict_type: XcbRenderPictType::Direct,
            depth: 32,
            direct: XcbRenderDirectFormat {
                red_shift: 16,
                red_mask: 0xff,
                green_shift: 8,
                green_mask: 0xff,
                blue_shift: 0,
                blue_mask: 0xff,
                alpha_shift: 24,
                alpha_mask: 0xff,
            },
            colormap: 0,
        };

        assert_eq!(parse_format(&setup, &pfi, false), Some(VLC_CODEC_BGRA));
        assert_eq!(parse_format(&setup, &pfi, true), Some(VLC_CODEC_ARGB));

        let indexed = XcbRenderPictFormInfo {
            pict_type: XcbRenderPictType::Indexed,
            ..pfi
        };
        assert_eq!(parse_format(&setup, &indexed, false), None);
    }

    #[test]
    fn crop_transform_orientations_and_swap() {
        let place = VoutDisplayPlace {
            x: 10,
            y: 20,
            width: 640,
            height: 480,
        };

        let (sx, sy, t_tl) =
            compute_crop_transform(VideoOrientation::TopLeft, 1920, 1080, &place).unwrap();
        assert_eq!((sx, sy), (0, 0));
        assert_eq!(t_tl.matrix11, 480 * 1920);
        assert_eq!(t_tl.matrix22, 640 * 1080);
        assert_eq!(t_tl.matrix12, 0);
        assert_eq!(t_tl.matrix21, 0);
        assert_eq!(t_tl.matrix33, 640 * 480);

        let (sx_br, sy_br, t_br) =
            compute_crop_transform(VideoOrientation::BottomRight, 1920, 1080, &place).unwrap();
        assert_eq!((sx_br, sy_br), (-640, -480));
        assert_eq!(t_br.matrix11, -480 * 1920);
        assert_eq!(t_br.matrix22, -640 * 1080);

        let (sx_rt, sy_rt, t_rt) =
            compute_crop_transform(VideoOrientation::RightTop, 1920, 1080, &place).unwrap();
        assert_eq!((sx_rt, sy_rt), (-640, 0));
        assert_eq!(t_rt.matrix11, 0);
        assert_eq!(t_rt.matrix22, 0);
        assert_eq!(t_rt.matrix12, 640 * 1920);
        assert_eq!(t_rt.matrix21, -480 * 1080);
    }

    #[test]
    fn check_render_version_bounds() {
        let mut backend = MockBackend::standard(true);
        assert!(check_render(&mut backend));

        backend.version = Some(XcbRenderQueryVersionReply {
            major_version: 0,
            minor_version: 5,
        });
        assert!(!check_render(&mut backend));

        backend.version = Some(XcbRenderQueryVersionReply {
            major_version: 1,
            minor_version: 0,
        });
        assert!(!check_render(&mut backend));

        backend.version = None;
        assert!(!check_render(&mut backend));
    }

    #[test]
    fn open_prepare_subpic_resize_and_close_lifecycle() {
        let mut backend = MockBackend::standard(true);
        let source = VideoFormat {
            width: 320,
            height: 240,
            x_offset: 0,
            y_offset: 0,
            visible_width: 320,
            visible_height: 240,
            chroma: VlcFourcc(0),
            orientation: VideoOrientation::TopLeft,
        };
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 640,
            height: 480,
        };
        let cfg = VoutDisplayConfig {
            window_xid: 55,
            display_width: 640,
            display_height: 480,
        };

        let mut disp =
            XcbRenderDisplay::open(&mut backend, source, place, cfg, 0, Some("good")).unwrap();
        assert_ne!(disp.sys.format.argb, 0);
        assert_ne!(disp.sys.format.alpha, 0);
        assert_eq!(disp.sys.filter.as_deref(), Some("good"));
        assert!(disp.sys.segment != 0);

        let pic = Picture {
            format: disp.source.clone(),
            planes: vec![PicturePlane {
                pitch: 320 * 4,
                pixel_pitch: 4,
                lines: 240,
                pixels: vec![0u8; 320 * 4 * 240],
            }],
            buffer: Some(PictureBuffer {
                fd: Some(7),
                offset: 64,
            }),
        };

        let subpic = RenderSubpicture {
            regions: vec![SubpictureRegionRendered {
                picture: Picture {
                    format: VideoFormat {
                        width: 100,
                        height: 50,
                        x_offset: 0,
                        y_offset: 0,
                        visible_width: 100,
                        visible_height: 50,
                        chroma: disp.source.chroma,
                        orientation: VideoOrientation::TopLeft,
                    },
                    planes: vec![PicturePlane {
                        pitch: 100 * 4,
                        pixel_pitch: 4,
                        lines: 50,
                        pixels: vec![0xffu8; 100 * 4 * 50],
                    }],
                    buffer: None,
                },
                place: VoutDisplayPlace {
                    x: 20,
                    y: 10,
                    width: 200,
                    height: 100,
                },
                alpha: 128,
            }],
        };

        backend.ops.clear();
        disp.prepare(&mut backend, &pic, Some(&subpic), VLC_TICK_0)
            .unwrap();
        assert!(backend
            .ops
            .iter()
            .any(|op| matches!(op, RecordedOp::ShmAttach(_, 7))));
        assert!(backend
            .ops
            .iter()
            .any(|op| matches!(op, RecordedOp::ShmPutImage(_, 64))));
        assert!(backend
            .ops
            .iter()
            .any(|op| matches!(op, RecordedOp::ShmDetach(_))));
        assert!(backend.ops.iter().any(|op| matches!(
            op,
            RecordedOp::Composite(XcbRenderPictOp::Over, _, _, _)
        )));
        assert_eq!(compute_subpic_alpha(0), 0);
        assert_eq!(compute_subpic_alpha(255), 0xffff);

        disp.display(&mut backend, &pic);
        disp.set_display_size(&mut backend, 800, 600).unwrap();
        assert!(backend.ops.iter().any(|op| matches!(
            op,
            RecordedOp::ConfigureWindow(_, _, vals) if vals == &[800, 600]
        )));

        disp.close(&mut backend);
        assert_eq!(backend.ops.last(), Some(&RecordedOp::Disconnect));
    }
}
