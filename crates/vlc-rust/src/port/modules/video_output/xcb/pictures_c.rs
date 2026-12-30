//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/pictures.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/xcb/pictures.c` (and `pictures.h`)
//! - Copyright © 2009-2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License (LGPL-2.1-or-later) / GPL-2.0-or-later
//!
//! Provides XCB pixmap format lookup, X11 visual-to-VLC `VideoFormat` chroma
//! conversion, and MIT-SHM extension version checking.

use crate::prelude::*;

/// XCB image byte / bit order constants (`xcb_image_order_t`).
pub const XCB_IMAGE_ORDER_LSB_FIRST: u8 = 0;
pub const XCB_IMAGE_ORDER_MSB_FIRST: u8 = 1;

/// Native host pixel byte order corresponding to `ORDER` in `pictures.h`.
#[cfg(target_endian = "big")]
pub const XCB_NATIVE_ORDER: u8 = XCB_IMAGE_ORDER_MSB_FIRST;
#[cfg(target_endian = "little")]
pub const XCB_NATIVE_ORDER: u8 = XCB_IMAGE_ORDER_LSB_FIRST;

/// X11 visual class constants (`xcb_visual_class_t`).
pub const XCB_VISUAL_CLASS_STATIC_GRAY: u8 = 0;
pub const XCB_VISUAL_CLASS_GRAY_SCALE: u8 = 1;
pub const XCB_VISUAL_CLASS_STATIC_COLOR: u8 = 2;
pub const XCB_VISUAL_CLASS_PSEUDO_COLOR: u8 = 3;
pub const XCB_VISUAL_CLASS_TRUE_COLOR: u8 = 4;
pub const XCB_VISUAL_CLASS_DIRECT_COLOR: u8 = 5;

/// VLC FourCC chroma codes used by XCB visual-to-format mapping (`vlc_fourcc.h`).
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
    pub depth: u8,
    pub bits_per_pixel: u8,
    pub scanline_pad: u8,
}

/// X11 visual type descriptor (`xcb_visualtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct XcbVisualType {
    pub visual_id: u32,
    pub class: u8,
    pub bits_per_rgb_value: u8,
    pub colormap_entries: u16,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
}

/// X11 connection setup information (`xcb_setup_t`) relevant to pixmap formats.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XcbSetup {
    pub image_byte_order: u8,
    pub bitmap_format_bit_order: u8,
    pub bitmap_format_scanline_unit: u8,
    pub bitmap_format_scanline_pad: u8,
    pub pixmap_formats: Vec<XcbFormat>,
}

/// Minimal VLC video format subset populated by `vlc_xcb_visual_to_format` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

/// Reply payload from `xcb_shm_query_version` (`xcb_shm_query_version_reply_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbShmVersion {
    pub major_version: u16,
    pub minor_version: u16,
    pub shared_pixmaps: bool,
}

/// Abstraction over an XCB connection capable of querying MIT-SHM support.
pub trait XcbShmConnection {
    fn query_shm_version(&self) -> Option<XcbShmVersion>;
}

/// Log severity levels emitted by `xcb_shm_check`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XcbLogLevel {
    Error,
    Warn,
    Debug,
}

/// Optional logger sink replacing `msg_Err` / `msg_Dbg` / `msg_Warn`.
pub trait XcbLogger {
    fn log(&mut self, level: XcbLogLevel, message: &str);
}

impl XcbLogger for Vec<(XcbLogLevel, String)> {
    fn log(&mut self, level: XcbLogLevel, message: &str) {
        self.push((level, message.to_owned()));
    }
}

/// Find the XCB pixmap format matching `depth` and validate its layout.
///
/// Mirrors `vlc_xcb_DepthToPixmapFormat` from `modules/video_output/xcb/pictures.c`.
/// Returns `None` if no matching format exists or if `bits_per_pixel < depth`,
/// `bits_per_pixel == 0`, or `scanline_pad` is not a multiple of `bits_per_pixel`.
pub fn vlc_xcb_depth_to_pixmap_format(setup: &XcbSetup, depth: u8) -> Option<&XcbFormat> {
    for fmt in &setup.pixmap_formats {
        if fmt.depth == depth {
            // Sanity check: unusable format is as good as none.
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

/// Convert an X11 visual and depth into a VLC `VideoFormat` chroma.
///
/// Mirrors `vlc_xcb_VisualToFormat` from `modules/video_output/xcb/pictures.c`.
/// Updates `format.i_chroma` and returns `true` when supported, or leaves
/// `format` untouched and returns `false` otherwise.
pub fn vlc_xcb_visual_to_format(
    setup: &XcbSetup,
    depth: u8,
    vt: &XcbVisualType,
    format: &mut VideoFormat,
) -> bool {
    match vt.class {
        XCB_VISUAL_CLASS_TRUE_COLOR => {
            // Check that VLC supports the TrueColor visual.
            match depth {
                // TODO: 30 bits HDR RGB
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
                8 => {
                    // VLC does not use masks for 8-bits.
                }
                _ => return false,
            }
        }
        XCB_VISUAL_CLASS_STATIC_GRAY => {
            if depth != 8 {
                return false;
            }
        }
        _ => return false,
    }

    let Some(fmt) = vlc_xcb_depth_to_pixmap_format(setup, depth) else {
        return false;
    };

    let msb = setup.image_byte_order == XCB_IMAGE_ORDER_MSB_FIRST;
    let masks = (vt.red_mask, vt.green_mask, vt.blue_mask);

    let chroma = match fmt.depth {
        32 | 24 => {
            if fmt.depth == 32 && fmt.bits_per_pixel != 32 {
                return false;
            }
            match fmt.bits_per_pixel {
                32 => match masks {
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
                },
                24 => match masks {
                    (0x00ff_0000, 0x0000_ff00, 0x0000_00ff) => {
                        if msb { VLC_CODEC_RGB24 } else { VLC_CODEC_BGR24 }
                    }
                    (0x0000_00ff, 0x0000_ff00, 0x00ff_0000) => {
                        if msb { VLC_CODEC_BGR24 } else { VLC_CODEC_RGB24 }
                    }
                    _ => return false,
                },
                _ => return false,
            }
        }
        16 => {
            if fmt.bits_per_pixel != 16 {
                return false;
            }
            match masks {
                (0xf800, 0x07e0, 0x001f) => {
                    if msb { VLC_CODEC_RGB565BE } else { VLC_CODEC_RGB565LE }
                }
                (0x001f, 0x07e0, 0xf800) => {
                    if msb { VLC_CODEC_BGR565BE } else { VLC_CODEC_BGR565LE }
                }
                _ => return false,
            }
        }
        15 => {
            if fmt.bits_per_pixel != 16 {
                return false;
            }
            match masks {
                (0x7c00, 0x03e0, 0x001f) => {
                    if msb { VLC_CODEC_RGB555BE } else { VLC_CODEC_RGB555LE }
                }
                (0x001f, 0x03e0, 0x7c00) => {
                    if msb { VLC_CODEC_BGR555BE } else { VLC_CODEC_BGR555LE }
                }
                _ => return false,
            }
        }
        8 => {
            if fmt.bits_per_pixel != 8 {
                return false;
            }
            if vt.class == XCB_VISUAL_CLASS_TRUE_COLOR {
                VLC_CODEC_RGB233
            } else {
                VLC_CODEC_GREY
            }
        }
        _ => return false,
    };

    format.i_chroma = chroma;
    true
}

/// Check MIT-SHM shared memory extension availability and minimum version (`>= 1.2`).
///
/// Mirrors `XCB_shm_Check` from `modules/video_output/xcb/pictures.c`.
pub fn xcb_shm_check(
    conn: &dyn XcbShmConnection,
    mut logger: Option<&mut dyn XcbLogger>,
) -> bool {
    let Some(reply) = conn.query_shm_version() else {
        if let Some(log) = logger.as_deref_mut() {
            log.log(XcbLogLevel::Error, "MIT-SHM extension not available");
            log.log(XcbLogLevel::Warn, "display will be slow");
        }
        return false;
    };

    if let Some(log) = logger.as_deref_mut() {
        log.log(
            XcbLogLevel::Debug,
            &format!(
                "MIT-SHM extension version {}.{}",
                reply.major_version, reply.minor_version
            ),
        );
    }

    if reply.major_version == 1 && reply.minor_version < 2 {
        if let Some(log) = logger.as_deref_mut() {
            log.log(XcbLogLevel::Error, "MIT-SHM extension too old");
            log.log(XcbLogLevel::Warn, "display will be slow");
        }
        return false;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockShmConn(Option<XcbShmVersion>);

    impl XcbShmConnection for MockShmConn {
        fn query_shm_version(&self) -> Option<XcbShmVersion> {
            self.0
        }
    }

    fn base_setup(order: u8) -> XcbSetup {
        XcbSetup {
            image_byte_order: order,
            bitmap_format_bit_order: order,
            bitmap_format_scanline_unit: 32,
            bitmap_format_scanline_pad: 32,
            pixmap_formats: vec![
                XcbFormat { depth: 8, bits_per_pixel: 8, scanline_pad: 32 },
                XcbFormat { depth: 15, bits_per_pixel: 16, scanline_pad: 32 },
                XcbFormat { depth: 16, bits_per_pixel: 16, scanline_pad: 32 },
                XcbFormat { depth: 24, bits_per_pixel: 32, scanline_pad: 32 },
                XcbFormat { depth: 32, bits_per_pixel: 32, scanline_pad: 32 },
            ],
        }
    }

    #[test]
    fn depth_to_pixmap_format_validates_bpp_and_pad() {
        let mut setup = base_setup(XCB_IMAGE_ORDER_LSB_FIRST);
        assert_eq!(
            vlc_xcb_depth_to_pixmap_format(&setup, 24),
            Some(&XcbFormat { depth: 24, bits_per_pixel: 32, scanline_pad: 32 })
        );
        assert_eq!(vlc_xcb_depth_to_pixmap_format(&setup, 30), None);

        // Unusable: scanline_pad not divisible by bits_per_pixel, or bpp < depth.
        setup.pixmap_formats = vec![
            XcbFormat { depth: 24, bits_per_pixel: 24, scanline_pad: 32 },
            XcbFormat { depth: 16, bits_per_pixel: 8, scanline_pad: 32 },
            XcbFormat { depth: 0, bits_per_pixel: 0, scanline_pad: 8 },
        ];
        assert_eq!(vlc_xcb_depth_to_pixmap_format(&setup, 24), None);
        assert_eq!(vlc_xcb_depth_to_pixmap_format(&setup, 16), None);
        assert_eq!(vlc_xcb_depth_to_pixmap_format(&setup, 0), None);
    }

    #[test]
    fn visual_to_format_true_color_32_24_16_15_and_byte_orders() {
        let le = base_setup(XCB_IMAGE_ORDER_LSB_FIRST);
        let be = base_setup(XCB_IMAGE_ORDER_MSB_FIRST);
        let mut fmt = VideoFormat::default();

        let vt_rgb = XcbVisualType {
            class: XCB_VISUAL_CLASS_TRUE_COLOR,
            red_mask: 0x00ff_0000,
            green_mask: 0x0000_ff00,
            blue_mask: 0x0000_00ff,
            ..Default::default()
        };
        assert!(vlc_xcb_visual_to_format(&le, 24, &vt_rgb, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_BGRX);
        assert!(vlc_xcb_visual_to_format(&be, 32, &vt_rgb, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_XRGB);

        let vt_565 = XcbVisualType {
            class: XCB_VISUAL_CLASS_TRUE_COLOR,
            red_mask: 0xf800,
            green_mask: 0x07e0,
            blue_mask: 0x001f,
            ..Default::default()
        };
        assert!(vlc_xcb_visual_to_format(&le, 16, &vt_565, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_RGB565LE);
        assert!(vlc_xcb_visual_to_format(&be, 16, &vt_565, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_RGB565BE);

        let vt_555 = XcbVisualType {
            class: XCB_VISUAL_CLASS_TRUE_COLOR,
            red_mask: 0x001f,
            green_mask: 0x03e0,
            blue_mask: 0x7c00,
            ..Default::default()
        };
        assert!(vlc_xcb_visual_to_format(&le, 15, &vt_555, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_BGR555LE);
    }

    #[test]
    fn visual_to_format_8bit_and_rejects_unsupported() {
        let setup = base_setup(XCB_IMAGE_ORDER_LSB_FIRST);
        let mut fmt = VideoFormat::default();

        let gray = XcbVisualType {
            class: XCB_VISUAL_CLASS_STATIC_GRAY,
            ..Default::default()
        };
        assert!(vlc_xcb_visual_to_format(&setup, 8, &gray, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_GREY);
        assert!(!vlc_xcb_visual_to_format(&setup, 16, &gray, &mut fmt));

        let rgb233 = XcbVisualType {
            class: XCB_VISUAL_CLASS_TRUE_COLOR,
            ..Default::default()
        };
        assert!(vlc_xcb_visual_to_format(&setup, 8, &rgb233, &mut fmt));
        assert_eq!(fmt.i_chroma, VLC_CODEC_RGB233);

        let pseudo = XcbVisualType {
            class: XCB_VISUAL_CLASS_PSEUDO_COLOR,
            ..Default::default()
        };
        assert!(!vlc_xcb_visual_to_format(&setup, 8, &pseudo, &mut fmt));
    }

    #[test]
    fn shm_check_enforces_availability_and_min_version() {
        let mut logs = Vec::new();
        assert!(!xcb_shm_check(&MockShmConn(None), Some(&mut logs)));
        assert_eq!(
            logs,
            vec![
                (XcbLogLevel::Error, "MIT-SHM extension not available".to_string()),
                (XcbLogLevel::Warn, "display will be slow".to_string()),
            ]
        );

        logs.clear();
        let old = MockShmConn(Some(XcbShmVersion {
            major_version: 1,
            minor_version: 1,
            shared_pixmaps: true,
        }));
        assert!(!xcb_shm_check(&old, Some(&mut logs)));
        assert_eq!(logs.last().map(|l| l.1.as_str()), Some("display will be slow"));

        let ok = MockShmConn(Some(XcbShmVersion {
            major_version: 1,
            minor_version: 2,
            shared_pixmaps: true,
        }));
        assert!(xcb_shm_check(&ok, None));
    }
}
