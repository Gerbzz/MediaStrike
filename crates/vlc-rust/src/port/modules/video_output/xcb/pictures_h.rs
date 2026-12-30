//! Pure-Rust port of `videolan/vlc` header `modules/video_output/xcb/pictures.h`
//! (XCB pictures allocation and pixel format conversion declarations).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/xcb/pictures.h`
//! - Copyright © 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use crate::prelude::*;

/// XCB byte order constant for least-significant-byte-first (`XCB_IMAGE_ORDER_LSB_FIRST`).
pub const XCB_IMAGE_ORDER_LSB_FIRST: u8 = 0;

/// XCB byte order constant for most-significant-byte-first (`XCB_IMAGE_ORDER_MSB_FIRST`).
pub const XCB_IMAGE_ORDER_MSB_FIRST: u8 = 1;

/// XCB image byte / bit order (`xcb_image_order_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum XcbImageOrder {
    #[default]
    LsbFirst = XCB_IMAGE_ORDER_LSB_FIRST,
    MsbFirst = XCB_IMAGE_ORDER_MSB_FIRST,
}

impl XcbImageOrder {
    /// Converts a raw X11 wire byte-order value into [`XcbImageOrder`].
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            XCB_IMAGE_ORDER_LSB_FIRST => Some(Self::LsbFirst),
            XCB_IMAGE_ORDER_MSB_FIRST => Some(Self::MsbFirst),
            _ => None,
        }
    }

    /// Returns the raw X11 wire byte-order value.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Host image byte order macro (`ORDER` from `modules/video_output/xcb/pictures.h`):
/// `XCB_IMAGE_ORDER_MSB_FIRST` on big-endian targets, `XCB_IMAGE_ORDER_LSB_FIRST` otherwise.
#[cfg(target_endian = "big")]
pub const ORDER: XcbImageOrder = XcbImageOrder::MsbFirst;

/// Host image byte order macro (`ORDER` from `modules/video_output/xcb/pictures.h`):
/// `XCB_IMAGE_ORDER_MSB_FIRST` on big-endian targets, `XCB_IMAGE_ORDER_LSB_FIRST` otherwise.
#[cfg(not(target_endian = "big"))]
pub const ORDER: XcbImageOrder = XcbImageOrder::LsbFirst;

/// Raw `u8` representation of [`ORDER`].
pub const ORDER_U8: u8 = ORDER.as_u8();

/// XCB visual class constants (`xcb_visual_class_t`).
pub const XCB_VISUAL_CLASS_STATIC_GRAY: u8 = 0;
pub const XCB_VISUAL_CLASS_GRAY_SCALE: u8 = 1;
pub const XCB_VISUAL_CLASS_STATIC_COLOR: u8 = 2;
pub const XCB_VISUAL_CLASS_PSEUDO_COLOR: u8 = 3;
pub const XCB_VISUAL_CLASS_TRUE_COLOR: u8 = 4;
pub const XCB_VISUAL_CLASS_DIRECT_COLOR: u8 = 5;

/// XCB visual class enumeration (`xcb_visual_class_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum XcbVisualClass {
    StaticGray = XCB_VISUAL_CLASS_STATIC_GRAY,
    GrayScale = XCB_VISUAL_CLASS_GRAY_SCALE,
    StaticColor = XCB_VISUAL_CLASS_STATIC_COLOR,
    PseudoColor = XCB_VISUAL_CLASS_PSEUDO_COLOR,
    TrueColor = XCB_VISUAL_CLASS_TRUE_COLOR,
    DirectColor = XCB_VISUAL_CLASS_DIRECT_COLOR,
}

impl XcbVisualClass {
    /// Converts a raw X11 visual class identifier into [`XcbVisualClass`].
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            XCB_VISUAL_CLASS_STATIC_GRAY => Some(Self::StaticGray),
            XCB_VISUAL_CLASS_GRAY_SCALE => Some(Self::GrayScale),
            XCB_VISUAL_CLASS_STATIC_COLOR => Some(Self::StaticColor),
            XCB_VISUAL_CLASS_PSEUDO_COLOR => Some(Self::PseudoColor),
            XCB_VISUAL_CLASS_TRUE_COLOR => Some(Self::TrueColor),
            XCB_VISUAL_CLASS_DIRECT_COLOR => Some(Self::DirectColor),
            _ => None,
        }
    }
}

/// Minimum required MIT-SHM extension version (`1.2`) verified by `XCB_shm_Check`.
pub const XCB_SHM_MIN_MAJOR_VERSION: u16 = 1;
pub const XCB_SHM_MIN_MINOR_VERSION: u16 = 2;

/// VLC RGB/Grey pixel format FourCC codes (`<vlc_fourcc.h>`) produced by
/// [`vlc_xcb_visual_to_format`].
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// X11 pixmap format descriptor (`xcb_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbFormat {
    /// Color depth in bits per pixel.
    pub depth: u8,
    /// Storage stride in bits per pixel (`>= depth`).
    pub bits_per_pixel: u8,
    /// Scanline padding alignment in bits (must be a multiple of `bits_per_pixel`).
    pub scanline_pad: u8,
}

impl XcbFormat {
    /// Creates a new [`XcbFormat`].
    pub const fn new(depth: u8, bits_per_pixel: u8, scanline_pad: u8) -> Self {
        Self {
            depth,
            bits_per_pixel,
            scanline_pad,
        }
    }

    /// Validates that the pixmap format is usable (`bits_per_pixel >= depth`,
    /// non-zero `bits_per_pixel`, and `scanline_pad % bits_per_pixel == 0`).
    pub const fn is_valid(&self) -> bool {
        self.bits_per_pixel != 0
            && self.bits_per_pixel >= self.depth
            && (self.scanline_pad % self.bits_per_pixel) == 0
    }
}

/// X11 connection setup information (`xcb_setup_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbSetup {
    /// Byte order of pixel image data (`XcbImageOrder`).
    pub image_byte_order: XcbImageOrder,
    /// Bit order within bitmap scanline units.
    pub bitmap_format_bit_order: XcbImageOrder,
    /// Bitmap scanline unit size in bits.
    pub bitmap_format_scanline_unit: u8,
    /// Bitmap scanline padding in bits.
    pub bitmap_format_scanline_pad: u8,
    /// Supported pixmap formats advertised by the X11 server.
    pub pixmap_formats: Vec<XcbFormat>,
}

impl XcbSetup {
    /// Constructs an [`XcbSetup`] with the given byte order and pixmap format list.
    pub fn new(image_byte_order: XcbImageOrder, pixmap_formats: Vec<XcbFormat>) -> Self {
        Self {
            image_byte_order,
            bitmap_format_bit_order: image_byte_order,
            bitmap_format_scanline_unit: 32,
            bitmap_format_scanline_pad: 32,
            pixmap_formats,
        }
    }
}

/// X11 visual type descriptor (`xcb_visualtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbVisualType {
    /// Visual ID (`xcb_visualid_t`).
    pub visual_id: u32,
    /// Visual class (`XCB_VISUAL_CLASS_*`).
    pub class: u8,
    /// Bits per RGB value in colormap entries.
    pub bits_per_rgb_value: u8,
    /// Number of colormap entries.
    pub colormap_entries: u16,
    /// Red bitmask for `TrueColor` / `DirectColor` visuals.
    pub red_mask: u32,
    /// Green bitmask for `TrueColor` / `DirectColor` visuals.
    pub green_mask: u32,
    /// Blue bitmask for `TrueColor` / `DirectColor` visuals.
    pub blue_mask: u32,
}

impl XcbVisualType {
    /// Returns the typed [`XcbVisualClass`] if `self.class` is recognized.
    pub const fn visual_class(&self) -> Option<XcbVisualClass> {
        XcbVisualClass::from_u8(self.class)
    }
}

/// Video elementary stream picture format (`video_format_t` from `<vlc_es.h>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    /// Pixel format FourCC (`i_chroma`).
    pub i_chroma: VlcFourcc,
    /// Picture width in pixels (`i_width`).
    pub i_width: u32,
    /// Picture height in pixels (`i_height`).
    pub i_height: u32,
    /// Visible crop width in pixels (`i_visible_width`).
    pub i_visible_width: u32,
    /// Visible crop height in pixels (`i_visible_height`).
    pub i_visible_height: u32,
    /// Horizontal visible offset (`i_x_offset`).
    pub i_x_offset: u32,
    /// Vertical visible offset (`i_y_offset`).
    pub i_y_offset: u32,
    /// Sample aspect ratio numerator (`i_sar_num`).
    pub i_sar_num: u32,
    /// Sample aspect ratio denominator (`i_sar_den`).
    pub i_sar_den: u32,
    /// Red bitmask (`i_rmask`).
    pub i_rmask: u32,
    /// Green bitmask (`i_gmask`).
    pub i_gmask: u32,
    /// Blue bitmask (`i_bmask`).
    pub i_bmask: u32,
}

impl VideoFormat {
    /// Creates a new [`VideoFormat`] initialized with the given chroma FourCC.
    pub const fn with_chroma(i_chroma: VlcFourcc) -> Self {
        Self {
            i_chroma,
            i_width: 0,
            i_height: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_rmask: 0,
            i_gmask: 0,
            i_bmask: 0,
        }
    }
}

/// Diagnostic log severity matching VLC `msg_Err` / `msg_Warn` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLogLevel {
    Err,
    Warn,
    Dbg,
}

/// Minimal VLC object context (`vlc_object_t`) capturing diagnostic messages
/// emitted during XCB setup/SHM probing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectContext {
    pub object_name: String,
    pub logs: Vec<(VlcLogLevel, String)>,
}

impl VlcObjectContext {
    /// Creates a named [`VlcObjectContext`].
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            logs: Vec::new(),
        }
    }

    fn log(&mut self, level: VlcLogLevel, msg: impl Into<String>) {
        self.logs.push((level, msg.into()));
    }
}

/// Reply payload of `xcb_shm_query_version` (`xcb_shm_query_version_reply_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbShmVersionReply {
    pub shared_pixmaps: bool,
    pub major_version: u16,
    pub minor_version: u16,
    pub uid: u16,
    pub gid: u16,
    pub pixmap_format: u8,
}

impl XcbShmVersionReply {
    /// Creates a [`XcbShmVersionReply`] for a given MIT-SHM major/minor version.
    pub const fn new(major_version: u16, minor_version: u16) -> Self {
        Self {
            shared_pixmaps: false,
            major_version,
            minor_version,
            uid: 0,
            gid: 0,
            pixmap_format: 0,
        }
    }
}

/// Pure-Rust representation of an XCB connection (`xcb_connection_t`)
/// for querying MIT-SHM capability and connection state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbConnection {
    pub has_error: bool,
    pub shm_version: Option<XcbShmVersionReply>,
}

impl XcbConnection {
    /// Creates an active [`XcbConnection`] with optional MIT-SHM extension version info.
    pub const fn new(shm_version: Option<XcbShmVersionReply>) -> Self {
        Self {
            has_error: false,
            shm_version,
        }
    }

    /// Queries the MIT-SHM extension version (`xcb_shm_query_version_reply`).
    pub const fn shm_query_version(&self) -> Option<XcbShmVersionReply> {
        if self.has_error {
            None
        } else {
            self.shm_version
        }
    }
}

/// Finds the XCB pixmap format matching `depth` in `setup`.
///
/// Mirrors `vlc_xcb_DepthToPixmapFormat(const xcb_setup_t *, uint_fast8_t depth)`
/// declared in `modules/video_output/xcb/pictures.h`:
/// returns `None` if no matching format exists or if the matched format fails
/// sanity validation (`bits_per_pixel < depth` or `scanline_pad % bits_per_pixel != 0`).
pub fn vlc_xcb_depth_to_pixmap_format(setup: &XcbSetup, depth: u8) -> Option<&XcbFormat> {
    for fmt in &setup.pixmap_formats {
        if fmt.depth == depth {
            if !fmt.is_valid() {
                return None;
            }
            return Some(fmt);
        }
    }
    None
}

/// Upstream C-name alias for [`vlc_xcb_depth_to_pixmap_format`].
#[allow(non_snake_case)]
pub fn vlc_xcb_DepthToPixmapFormat(setup: &XcbSetup, depth: u8) -> Option<&XcbFormat> {
    vlc_xcb_depth_to_pixmap_format(setup, depth)
}

/// Converts an X11 visual and depth to a VLC [`VideoFormat`] chroma.
///
/// Mirrors `vlc_xcb_VisualToFormat(const xcb_setup_t *, uint_fast8_t depth,
/// const xcb_visualtype_t *, video_format_t *)` declared in
/// `modules/video_output/xcb/pictures.h`.
pub fn vlc_xcb_visual_to_format(
    setup: &XcbSetup,
    depth: u8,
    vt: &XcbVisualType,
    f: &mut VideoFormat,
) -> bool {
    match vt.visual_class() {
        Some(XcbVisualClass::TrueColor) => match depth {
            32 | 24 => {
                if vt.red_mask.count_ones() != 8
                    || vt.green_mask.count_ones() != 8
                    || vt.blue_mask.count_ones() != 8
                {
                    return false;
                }
            }
            16 | 15 => {
                let green_bits = u32::from(depth) - 10;
                if vt.red_mask.count_ones() != 5
                    || vt.green_mask.count_ones() != green_bits
                    || vt.blue_mask.count_ones() != 5
                {
                    return false;
                }
            }
            8 => {}
            _ => return false,
        },
        Some(XcbVisualClass::StaticGray) => {
            if depth != 8 {
                return false;
            }
        }
        _ => return false,
    }

    let Some(fmt) = vlc_xcb_depth_to_pixmap_format(setup, depth) else {
        return false;
    };

    let msb = setup.image_byte_order == XcbImageOrder::MsbFirst;

    match fmt.depth {
        32 | 24 => {
            if fmt.depth == 32 && fmt.bits_per_pixel != 32 {
                return false;
            }
            if fmt.bits_per_pixel == 32 {
                f.i_chroma = match (vt.red_mask, vt.green_mask, vt.blue_mask) {
                    (0x00ff_0000, 0x0000_ff00, 0x0000_00ff) => {
                        if msb { VLC_CODEC_XRGB } else { VLC_CODEC_BGRX }
                    }
                    (0x0000_00ff, 0x0000_ff00, 0x00ff_0000) => {
                        if msb { VLC_CODEC_XBGR } else { VLC_CODEC_RGBX }
                    }
                    (0xff00_0000, 0x00ff_0000, 0x0000_ff00) => {
                        if msb { VLC_CODEC_RGBX } else { VLC_CODEC_XBGR }
                    }
                    (0x0000_ff00, 0x00ff_0000, 0xff00_0000) => {
                        if msb { VLC_CODEC_BGRX } else { VLC_CODEC_XRGB }
                    }
                    _ => return false,
                };
            } else if fmt.bits_per_pixel == 24 {
                f.i_chroma = match (vt.red_mask, vt.green_mask, vt.blue_mask) {
                    (0x00ff_0000, 0x0000_ff00, 0x0000_00ff) => {
                        if msb { VLC_CODEC_RGB24 } else { VLC_CODEC_BGR24 }
                    }
                    (0x0000_00ff, 0x0000_ff00, 0x00ff_0000) => {
                        if msb { VLC_CODEC_BGR24 } else { VLC_CODEC_RGB24 }
                    }
                    _ => return false,
                };
            } else {
                return false;
            }
        }
        16 => {
            if fmt.bits_per_pixel != 16 {
                return false;
            }
            f.i_chroma = match (vt.red_mask, vt.green_mask, vt.blue_mask) {
                (0xf800, 0x07e0, 0x001f) => {
                    if msb { VLC_CODEC_RGB565BE } else { VLC_CODEC_RGB565LE }
                }
                (0x001f, 0x07e0, 0xf800) => {
                    if msb { VLC_CODEC_BGR565BE } else { VLC_CODEC_BGR565LE }
                }
                _ => return false,
            };
        }
        15 => {
            if fmt.bits_per_pixel != 16 {
                return false;
            }
            f.i_chroma = match (vt.red_mask, vt.green_mask, vt.blue_mask) {
                (0x7c00, 0x03e0, 0x001f) => {
                    if msb { VLC_CODEC_RGB555BE } else { VLC_CODEC_RGB555LE }
                }
                (0x001f, 0x03e0, 0x7c00) => {
                    if msb { VLC_CODEC_BGR555BE } else { VLC_CODEC_BGR555LE }
                }
                _ => return false,
            };
        }
        8 => {
            if fmt.bits_per_pixel != 8 {
                return false;
            }
            f.i_chroma = if vt.class == XCB_VISUAL_CLASS_TRUE_COLOR {
                VLC_CODEC_RGB233
            } else {
                VLC_CODEC_GREY
            };
        }
        _ => return false,
    }

    true
}

/// Upstream C-name alias for [`vlc_xcb_visual_to_format`].
#[allow(non_snake_case)]
pub fn vlc_xcb_VisualToFormat(
    setup: &XcbSetup,
    depth: u8,
    vt: &XcbVisualType,
    f: &mut VideoFormat,
) -> bool {
    vlc_xcb_visual_to_format(setup, depth, vt, f)
}

/// Checks whether MIT-SHM shared memory extension >= 1.2 is supported on `conn`.
///
/// Mirrors `XCB_shm_Check(vlc_object_t *obj, xcb_connection_t *conn)` declared in
/// `modules/video_output/xcb/pictures.h`.
pub fn xcb_shm_check(obj: &mut VlcObjectContext, conn: &XcbConnection) -> bool {
    let Some(reply) = conn.shm_query_version() else {
        obj.log(VlcLogLevel::Err, "MIT-SHM extension not available");
        obj.log(VlcLogLevel::Warn, "display will be slow");
        return false;
    };

    obj.log(
        VlcLogLevel::Dbg,
        format!(
            "MIT-SHM extension version {}.{}",
            reply.major_version, reply.minor_version
        ),
    );

    if reply.major_version == 0
        || (reply.major_version == XCB_SHM_MIN_MAJOR_VERSION
            && reply.minor_version < XCB_SHM_MIN_MINOR_VERSION)
    {
        obj.log(VlcLogLevel::Err, "MIT-SHM extension too old");
        obj.log(VlcLogLevel::Warn, "display will be slow");
        return false;
    }

    true
}

/// Upstream C-name alias for [`xcb_shm_check`].
#[allow(non_snake_case)]
pub fn XCB_shm_Check(obj: &mut VlcObjectContext, conn: &XcbConnection) -> bool {
    xcb_shm_check(obj, conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_order_matches_target_endianness() {
        #[cfg(target_endian = "big")]
        {
            assert_eq!(ORDER, XcbImageOrder::MsbFirst);
            assert_eq!(ORDER_U8, XCB_IMAGE_ORDER_MSB_FIRST);
        }
        #[cfg(not(target_endian = "big"))]
        {
            assert_eq!(ORDER, XcbImageOrder::LsbFirst);
            assert_eq!(ORDER_U8, XCB_IMAGE_ORDER_LSB_FIRST);
        }
        assert_eq!(XcbImageOrder::from_u8(0), Some(XcbImageOrder::LsbFirst));
        assert_eq!(XcbImageOrder::from_u8(1), Some(XcbImageOrder::MsbFirst));
        assert_eq!(XcbImageOrder::from_u8(2), None);
    }

    #[test]
    fn test_depth_to_pixmap_format_validation() {
        let setup = XcbSetup::new(
            XcbImageOrder::LsbFirst,
            vec![
                XcbFormat::new(24, 32, 32),
                XcbFormat::new(16, 16, 32),
                XcbFormat::new(15, 8, 32),  // invalid: bpp < depth
                XcbFormat::new(12, 16, 24), // invalid: scanline_pad % bpp != 0
                XcbFormat::new(8, 0, 32),   // invalid: bpp == 0
            ],
        );

        assert_eq!(
            vlc_xcb_DepthToPixmapFormat(&setup, 24),
            Some(&XcbFormat::new(24, 32, 32))
        );
        assert_eq!(
            vlc_xcb_DepthToPixmapFormat(&setup, 16),
            Some(&XcbFormat::new(16, 16, 32))
        );
        assert_eq!(vlc_xcb_DepthToPixmapFormat(&setup, 15), None);
        assert_eq!(vlc_xcb_DepthToPixmapFormat(&setup, 12), None);
        assert_eq!(vlc_xcb_DepthToPixmapFormat(&setup, 8), None);
        assert_eq!(vlc_xcb_DepthToPixmapFormat(&setup, 32), None);
    }

    #[test]
    fn test_visual_to_format_conversions() {
        let setup_lsb = XcbSetup::new(
            XcbImageOrder::LsbFirst,
            vec![
                XcbFormat::new(32, 32, 32),
                XcbFormat::new(24, 32, 32),
                XcbFormat::new(16, 16, 32),
                XcbFormat::new(15, 16, 32),
                XcbFormat::new(8, 8, 32),
            ],
        );
        let setup_msb = XcbSetup::new(XcbImageOrder::MsbFirst, setup_lsb.pixmap_formats.clone());

        let vt_rgb = XcbVisualType {
            visual_id: 0x21,
            class: XCB_VISUAL_CLASS_TRUE_COLOR,
            red_mask: 0x00ff_0000,
            green_mask: 0x0000_ff00,
            blue_mask: 0x0000_00ff,
            ..Default::default()
        };

        let mut fmt = VideoFormat::default();
        assert!(vlc_xcb_VisualToFormat(&setup_lsb, 24, &vt_rgb, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_BGRX);

        assert!(vlc_xcb_VisualToFormat(&setup_msb, 32, &vt_rgb, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_XRGB);

        let vt_565 = XcbVisualType {
            class: XCB_VISUAL_CLASS_TRUE_COLOR,
            red_mask: 0xf800,
            green_mask: 0x07e0,
            blue_mask: 0x001f,
            ..Default::default()
        };
        assert!(vlc_xcb_VisualToFormat(&setup_lsb, 16, &vt_565, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_RGB565LE);

        let vt_gray = XcbVisualType {
            class: XCB_VISUAL_CLASS_STATIC_GRAY,
            ..Default::default()
        };
        assert!(vlc_xcb_VisualToFormat(&setup_lsb, 8, &vt_gray, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_GREY);
        assert!(!vlc_xcb_VisualToFormat(&setup_lsb, 16, &vt_gray, &mut fmt));

        let vt_bad_class = XcbVisualType {
            class: XCB_VISUAL_CLASS_PSEUDO_COLOR,
            ..Default::default()
        };
        assert!(!vlc_xcb_VisualToFormat(&setup_lsb, 8, &vt_bad_class, &mut fmt));
    }

    #[test]
    fn test_xcb_shm_check_versions() {
        let mut obj = VlcObjectContext::new("xcb");
        let missing = XcbConnection::new(None);
        assert!(!XCB_shm_Check(&mut obj, &missing));
        assert!(obj.logs.iter().any(|(lvl, msg)| {
            *lvl == VlcLogLevel::Err && msg.contains("not available")
        }));

        let mut obj_old = VlcObjectContext::new("xcb");
        let old = XcbConnection::new(Some(XcbShmVersionReply::new(1, 1)));
        assert!(!XCB_shm_Check(&mut obj_old, &old));
        assert!(obj_old.logs.iter().any(|(lvl, msg)| {
            *lvl == VlcLogLevel::Err && msg.contains("too old")
        }));

        let mut obj_ok = VlcObjectContext::new("xcb");
        let ok = XcbConnection::new(Some(XcbShmVersionReply::new(1, 2)));
        assert!(XCB_shm_Check(&mut obj_ok, &ok));

        let mut obj_v2 = VlcObjectContext::new("xcb");
        let v2 = XcbConnection::new(Some(XcbShmVersionReply::new(2, 0)));
        assert!(XCB_shm_Check(&mut obj_v2, &v2));
    }
}
