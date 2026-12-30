//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSImage+VLCAdditions.m`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance.
//!
//! This module ports the macOS `NSImage (VLCAdditions)` category into
//! self-contained pure Rust:
//! - Named VLC application, sidebar, B&W source, placeholder, and playback control image descriptors
//! - ISO 3166-1 alpha-2 country code flag emoji rendering (`flag_image_for_country_code`)
//! - QuickLook local path / `file://` URL thumbnail preview dispatch
//! - Conversion from exported `VLC_CODEC_ARGB` picture frames (`image_from_vlc_picture`)
//! - Multi-image frame compositing (`composite_image_with_images`)
//! - `SourceIn` color tinting (`VlcImage::image_tinted_with_color`)
//! - Square-grid layout calculation (`frames_for_composite_image_square_grid`)

use crate::prelude::*;
use std::path::Path;

/// `VLC_CODEC_ARGB` four-character code used by `picture_Export`.
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// System symbol name used on macOS 11+ for `VLCResetTemplateImage`.
pub const SYMBOL_ARROW_COUNTERCLOCKWISE: &str = "arrow.counterclockwise";

/// Fallback AppKit named image for `VLCResetTemplateImage` (`NSImageNameRefreshTemplate`).
pub const NS_IMAGE_NAME_REFRESH_TEMPLATE: &str = "NSRefreshTemplate";

/// Named asset identifiers matching `NSImage+VLCAdditions.m`.
pub mod asset_names {
    pub const VLC_APP_ICON: &str = "VLC";
    pub const VLC_XMAS_APP_ICON: &str = "VLC-Xmas";
    pub const VLC_STATUS_BAR_ICON: &str = "VLCStatusBarIcon";

    pub const VLC_SIDEBAR_MOVIE: &str = "sidebar-movie";
    pub const VLC_SIDEBAR_MUSIC: &str = "sidebar-music";

    pub const VLC_BW_HOME: &str = "bw-home";
    pub const VLC_BW_MUSIC: &str = "bw-Music";
    pub const VLC_BW_SERVER1: &str = "bw-Server1";
    pub const VLC_BW_SERVER2: &str = "bw-server2";
    pub const VLC_BW_USB1: &str = "bw-usb1";
    pub const VLC_BW_USB2: &str = "bw-usb2";
    pub const VLC_DEFAULT_APP_ICON: &str = "NXdefaultappicon";
    pub const VLC_FOLLOW: &str = "NXFollow";

    pub const VLC_NO_ART: &str = "noart.png";
    pub const VLC_PLACEHOLDER_VIDEO: &str = "placeholder-video";
    pub const VLC_PLACEHOLDER_GROUP: &str = "placeholder-group2";
    pub const VLC_PLACEHOLDER_MUSIC: &str = "placeholder-music";
    pub const VLC_GENERIC: &str = "generic";

    pub const VLC_PLAY_TEMPLATE: &str = "VLCPlayTemplate";
    pub const VLC_PAUSE_TEMPLATE: &str = "VLCPauseTemplate";
    pub const VLC_BACKWARD_TEMPLATE: &str = "VLCBackwardTemplate";
    pub const VLC_FORWARD_TEMPLATE: &str = "VLCForwardTemplate";
    pub const VLC_FULLSCREEN_OFF_TEMPLATE: &str = "VLCFullscreenOffTemplate";
    pub const VLC_VOLUME_ON_TEMPLATE: &str = "VLCVolumeOnTemplate";
    pub const VLC_VOLUME_OFF_TEMPLATE: &str = "VLCVolumeOffTemplate";
    pub const VLC_STOP: &str = "stop";
    pub const VLC_STOP_PRESSED: &str = "stop-pressed";
    pub const VLC_SHUFFLE_OFF: &str = "shuffleOff";
    pub const VLC_SHUFFLE_ON: &str = "shuffleOn";
    pub const VLC_REPEAT_ALL: &str = "repeatAll";
    pub const VLC_REPEAT_ONE: &str = "repeatOne";
    pub const VLC_REPEAT_OFF: &str = "repeatOff";
}

/// 2D size in points/pixels (mirrors Cocoa `NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_valid_positive(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// 2D point (mirrors Cocoa `NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcPoint {
    pub x: f64,
    pub y: f64,
}

impl VlcPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle (mirrors Cocoa `NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcRect {
    pub origin: VlcPoint,
    pub size: VlcSize,
}

impl VlcRect {
    pub const ZERO: Self = Self {
        origin: VlcPoint::ZERO,
        size: VlcSize::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: VlcPoint::new(x, y),
            size: VlcSize::new(width, height),
        }
    }
}

/// 8-bit RGBA color (mirrors `NSColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl VlcColor {
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_floats(r: f64, g: f64, b: f64, a: f64) -> Self {
        let to_u8 = |v: f64| -> u8 {
            if !v.is_finite() {
                0
            } else {
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        };
        Self {
            r: to_u8(r),
            g: to_u8(g),
            b: to_u8(b),
            a: to_u8(a),
        }
    }
}

/// Compositing operation corresponding to AppKit `NSCompositingOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcCompositingOperation {
    SourceOver,
    SourceIn,
    Overlay,
}

/// Bitmap pixel layout format (mirrors `NSBitmapFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcBitmapFormat {
    #[default]
    Rgba8,
    ThirtyTwoBitLittleEndian,
}

/// Color space name corresponding to AppKit bitmap color spaces.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcColorSpace {
    #[default]
    CalibratedRgb,
    DeviceRgb,
}

/// In-memory raster image representation (mirrors `NSBitmapImageRep`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcBitmapRep {
    pub pixels_wide: usize,
    pub pixels_high: usize,
    pub bits_per_sample: u8,
    pub samples_per_pixel: u8,
    pub has_alpha: bool,
    pub is_planar: bool,
    pub color_space: VlcColorSpace,
    pub bitmap_format: VlcBitmapFormat,
    pub bytes_per_row: usize,
    pub bits_per_pixel: u8,
    pub size: VlcSize,
    pub data: Vec<u8>,
}

impl VlcBitmapRep {
    /// Allocates a 32-bpp, 4-sample-per-pixel, non-planar RGBA8 bitmap filled with `fill`.
    pub fn new(
        pixels_wide: usize,
        pixels_high: usize,
        size: VlcSize,
        color_space: VlcColorSpace,
        bitmap_format: VlcBitmapFormat,
        fill: VlcColor,
    ) -> VlcResult<Self> {
        if pixels_wide == 0 || pixels_high == 0 {
            return Err(VlcError::InvalidArg(
                "bitmap dimensions must be non-zero".to_string(),
            ));
        }
        let bytes_per_row = pixels_wide
            .checked_mul(4)
            .ok_or(VlcError::NoMem)?;
        let total_bytes = bytes_per_row
            .checked_mul(pixels_high)
            .ok_or(VlcError::NoMem)?;

        let mut data = Vec::with_capacity(total_bytes);
        let pixel = match bitmap_format {
            VlcBitmapFormat::Rgba8 => [fill.r, fill.g, fill.b, fill.a],
            VlcBitmapFormat::ThirtyTwoBitLittleEndian => [fill.a, fill.r, fill.g, fill.b],
        };
        for _ in 0..(pixels_wide * pixels_high) {
            data.extend_from_slice(&pixel);
        }

        Ok(Self {
            pixels_wide,
            pixels_high,
            bits_per_sample: 8,
            samples_per_pixel: 4,
            has_alpha: true,
            is_planar: false,
            color_space,
            bitmap_format,
            bytes_per_row,
            bits_per_pixel: 32,
            size,
            data,
        })
    }

    /// Reads the pixel at `(x, y)` in normalized RGBA order.
    pub fn get_pixel_rgba(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        if x >= self.pixels_wide || y >= self.pixels_high {
            return None;
        }
        let offset = y.checked_mul(self.bytes_per_row)?.checked_add(x * 4)?;
        let slice = self.data.get(offset..offset + 4)?;
        match self.bitmap_format {
            VlcBitmapFormat::Rgba8 => Some([slice[0], slice[1], slice[2], slice[3]]),
            VlcBitmapFormat::ThirtyTwoBitLittleEndian => {
                // `VLC_CODEC_ARGB` byte order `[A, R, G, B]`
                Some([slice[1], slice[2], slice[3], slice[0]])
            }
        }
    }

    /// Writes an RGBA pixel at `(x, y)` preserving the bitmap's native pixel format.
    pub fn set_pixel_rgba(&mut self, x: usize, y: usize, rgba: [u8; 4]) -> bool {
        if x >= self.pixels_wide || y >= self.pixels_high {
            return false;
        }
        let Some(offset) = y.checked_mul(self.bytes_per_row).and_then(|r| r.checked_add(x * 4)) else {
            return false;
        };
        let Some(slice) = self.data.get_mut(offset..offset + 4) else {
            return false;
        };
        match self.bitmap_format {
            VlcBitmapFormat::Rgba8 => {
                slice.copy_from_slice(&rgba);
            }
            VlcBitmapFormat::ThirtyTwoBitLittleEndian => {
                slice[0] = rgba[3];
                slice[1] = rgba[0];
                slice[2] = rgba[1];
                slice[3] = rgba[2];
            }
        }
        true
    }
}

/// Describes how a `VlcImage` was created or backed.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcImageSource {
    Named(String),
    SystemSymbol {
        symbol: String,
        fallback_named: String,
    },
    Emoji {
        emoji: String,
        font_size: f64,
        draw_origin: VlcPoint,
    },
    VlcPicture {
        chroma: VlcFourcc,
        width: u32,
        height: u32,
    },
    QuickLookPreview {
        url: String,
        icon_mode: bool,
    },
    Composite {
        layer_count: usize,
    },
    Bitmap,
}

/// Pure-Rust representation of `NSImage` for `NSImage+VLCAdditions`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImage {
    pub size: VlcSize,
    pub source: VlcImageSource,
    pub bitmap: Option<VlcBitmapRep>,
    pub tint: Option<VlcColor>,
    pub is_template: bool,
}

impl VlcImage {
    /// Creates a named image descriptor (`[NSImage imageNamed:name]`).
    pub fn named(name: impl Into<String>) -> Self {
        let name = name.into();
        let is_template = name.ends_with("Template");
        Self {
            size: VlcSize::ZERO,
            source: VlcImageSource::Named(name),
            bitmap: None,
            tint: None,
            is_template,
        }
    }

    /// Creates a system symbol image with a fallback named asset.
    pub fn system_symbol(symbol: impl Into<String>, fallback_named: impl Into<String>) -> Self {
        let fallback = fallback_named.into();
        let is_template = fallback.ends_with("Template");
        Self {
            size: VlcSize::ZERO,
            source: VlcImageSource::SystemSymbol {
                symbol: symbol.into(),
                fallback_named: fallback,
            },
            bitmap: None,
            tint: None,
            is_template,
        }
    }

    /// Creates an image backed by a `VlcBitmapRep`.
    pub fn from_bitmap(bitmap: VlcBitmapRep, source: VlcImageSource) -> Self {
        Self {
            size: bitmap.size,
            source,
            bitmap: Some(bitmap),
            tint: None,
            is_template: false,
        }
    }

    // -------------------------------------------------------------------------
    // App images
    // -------------------------------------------------------------------------

    pub fn vlc_app_icon_image() -> Self {
        Self::named(asset_names::VLC_APP_ICON)
    }

    pub fn vlc_xmas_app_icon_image() -> Self {
        Self::named(asset_names::VLC_XMAS_APP_ICON)
    }

    pub fn vlc_status_bar_icon_image() -> Self {
        Self::named(asset_names::VLC_STATUS_BAR_ICON)
    }

    // -------------------------------------------------------------------------
    // Sidebar images
    // -------------------------------------------------------------------------

    pub fn vlc_sidebar_movie_image() -> Self {
        Self::named(asset_names::VLC_SIDEBAR_MOVIE)
    }

    pub fn vlc_sidebar_music_image() -> Self {
        Self::named(asset_names::VLC_SIDEBAR_MUSIC)
    }

    // -------------------------------------------------------------------------
    // B&W media source images
    // -------------------------------------------------------------------------

    pub fn vlc_bw_home_image() -> Self {
        Self::named(asset_names::VLC_BW_HOME)
    }

    pub fn vlc_bw_music_image() -> Self {
        Self::named(asset_names::VLC_BW_MUSIC)
    }

    pub fn vlc_bw_server1_image() -> Self {
        Self::named(asset_names::VLC_BW_SERVER1)
    }

    pub fn vlc_bw_server2_image() -> Self {
        Self::named(asset_names::VLC_BW_SERVER2)
    }

    pub fn vlc_bw_usb1_image() -> Self {
        Self::named(asset_names::VLC_BW_USB1)
    }

    pub fn vlc_bw_usb2_image() -> Self {
        Self::named(asset_names::VLC_BW_USB2)
    }

    pub fn vlc_default_app_icon_image() -> Self {
        Self::named(asset_names::VLC_DEFAULT_APP_ICON)
    }

    pub fn vlc_follow_image() -> Self {
        Self::named(asset_names::VLC_FOLLOW)
    }

    // -------------------------------------------------------------------------
    // Placeholder images
    // -------------------------------------------------------------------------

    pub fn vlc_no_art_image() -> Self {
        Self::named(asset_names::VLC_NO_ART)
    }

    pub fn vlc_placeholder_video_image() -> Self {
        Self::named(asset_names::VLC_PLACEHOLDER_VIDEO)
    }

    pub fn vlc_placeholder_group_image() -> Self {
        Self::named(asset_names::VLC_PLACEHOLDER_GROUP)
    }

    pub fn vlc_placeholder_music_image() -> Self {
        Self::named(asset_names::VLC_PLACEHOLDER_MUSIC)
    }

    pub fn vlc_generic_image() -> Self {
        Self::named(asset_names::VLC_GENERIC)
    }

    // -------------------------------------------------------------------------
    // Playback control & template images
    // -------------------------------------------------------------------------

    pub fn vlc_reset_template_image() -> Self {
        Self::system_symbol(SYMBOL_ARROW_COUNTERCLOCKWISE, NS_IMAGE_NAME_REFRESH_TEMPLATE)
    }

    pub fn vlc_play_template_image() -> Self {
        Self::named(asset_names::VLC_PLAY_TEMPLATE)
    }

    pub fn vlc_pause_template_image() -> Self {
        Self::named(asset_names::VLC_PAUSE_TEMPLATE)
    }

    pub fn vlc_backward_template_image() -> Self {
        Self::named(asset_names::VLC_BACKWARD_TEMPLATE)
    }

    pub fn vlc_forward_template_image() -> Self {
        Self::named(asset_names::VLC_FORWARD_TEMPLATE)
    }

    pub fn vlc_fullscreen_off_template_image() -> Self {
        Self::named(asset_names::VLC_FULLSCREEN_OFF_TEMPLATE)
    }

    pub fn vlc_volume_on_template_image() -> Self {
        Self::named(asset_names::VLC_VOLUME_ON_TEMPLATE)
    }

    pub fn vlc_volume_off_template_image() -> Self {
        Self::named(asset_names::VLC_VOLUME_OFF_TEMPLATE)
    }

    pub fn vlc_stop_image() -> Self {
        Self::named(asset_names::VLC_STOP)
    }

    pub fn vlc_stop_pressed_image() -> Self {
        Self::named(asset_names::VLC_STOP_PRESSED)
    }

    pub fn vlc_shuffle_off_image() -> Self {
        Self::named(asset_names::VLC_SHUFFLE_OFF)
    }

    pub fn vlc_shuffle_on_image() -> Self {
        Self::named(asset_names::VLC_SHUFFLE_ON)
    }

    pub fn vlc_repeat_all_image() -> Self {
        Self::named(asset_names::VLC_REPEAT_ALL)
    }

    pub fn vlc_repeat_one_image() -> Self {
        Self::named(asset_names::VLC_REPEAT_ONE)
    }

    pub fn vlc_repeat_off_image() -> Self {
        Self::named(asset_names::VLC_REPEAT_OFF)
    }

    /// Ports `- (instancetype)imageTintedWithColor:(NSColor *)color`.
    ///
    /// Clones `self` and, when `color` is `Some`, applies `NSCompositingOperationSourceIn`
    /// over `{NSZeroPoint, image.size}` so the RGB channels take `color` while preserving
    /// the destination alpha mask modulated by `color.a`.
    pub fn image_tinted_with_color(&self, color: Option<VlcColor>) -> Self {
        let mut tinted = self.clone();
        let Some(tint_color) = color else {
            return tinted;
        };

        tinted.tint = Some(tint_color);
        if let Some(bitmap) = tinted.bitmap.as_mut() {
            let w = bitmap.pixels_wide;
            let h = bitmap.pixels_high;
            let tint_a = tint_color.a as u16;
            for y in 0..h {
                for x in 0..w {
                    if let Some(dst) = bitmap.get_pixel_rgba(x, y) {
                        let out_a = ((dst[3] as u16 * tint_a + 127) / 255) as u8;
                        let out_rgba = if out_a == 0 {
                            [0, 0, 0, 0]
                        } else {
                            [tint_color.r, tint_color.g, tint_color.b, out_a]
                        };
                        bitmap.set_pixel_rgba(x, y, out_rgba);
                    }
                }
            }
        }
        tinted
    }
}

/// Converts a 2-letter ISO 3166-1 alpha-2 country code into its Unicode flag emoji.
///
/// Mirrors `flagEmojiStringForCountryCode()` from `NSString+Helpers.m`.
pub fn flag_emoji_string_for_country_code(country_code: &str) -> Option<String> {
    let upper = country_code.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    if bytes.len() != 2 {
        return None;
    }

    let mut emoji = String::with_capacity(8);
    for &b in bytes {
        if !b.is_ascii_uppercase() {
            return None;
        }
        let scalar = 0x1F1E6_u32 + u32::from(b - b'A');
        let ch = char::from_u32(scalar)?;
        emoji.push(ch);
    }
    Some(emoji)
}

/// Ports static helper `ImageFromEmoji(NSString *emoji, NSSize size)`.
///
/// Allocates an RGBA8 bitmap (`MAX(ceil(width), 1)` x `MAX(ceil(height), 1)`),
/// fills it with white (`NSColor.whiteColor`), computes a fitted system font size,
/// and records the centered draw origin alongside the bitmap.
pub fn image_from_emoji(emoji: &str, size: VlcSize) -> VlcResult<VlcImage> {
    if !size.is_valid_positive() {
        return Err(VlcError::InvalidArg(
            "emoji image size must be finite and positive".to_string(),
        ));
    }

    let pixels_wide = (size.width.ceil() as isize).max(1) as usize;
    let pixels_high = (size.height.ceil() as isize).max(1) as usize;

    let bitmap = VlcBitmapRep::new(
        pixels_wide,
        pixels_high,
        size,
        VlcColorSpace::CalibratedRgb,
        VlcBitmapFormat::Rgba8,
        VlcColor::WHITE,
    )?;

    let initial_font_size = size.width.min(size.height);
    // Approximate square glyph advance for emoji layout fitting.
    let glyph_count = emoji.chars().count().max(1) as f64;
    let mut emoji_width = initial_font_size * glyph_count.min(1.5);
    let mut emoji_height = initial_font_size;
    let mut font_size = initial_font_size;

    if emoji_width > size.width || emoji_height > size.height {
        let scale = (size.width / emoji_width).min(size.height / emoji_height);
        font_size = (initial_font_size * scale).floor().max(1.0);
        emoji_width = font_size * glyph_count.min(1.5);
        emoji_height = font_size;
    }

    let draw_origin = VlcPoint::new(
        (size.width - emoji_width) / 2.0,
        (size.height - emoji_height) / 2.0,
    );

    Ok(VlcImage::from_bitmap(
        bitmap,
        VlcImageSource::Emoji {
            emoji: emoji.to_string(),
            font_size,
            draw_origin,
        },
    ))
}

/// Ports `+ (nullable NSImage *)flagImageForCountryCode:(NSString *)countryCode size:(NSSize)size`.
pub fn flag_image_for_country_code(country_code: &str, size: VlcSize) -> Option<VlcImage> {
    if !size.is_valid_positive() {
        return None;
    }

    let uppercase_code = country_code.to_ascii_uppercase();
    let emoji = flag_emoji_string_for_country_code(&uppercase_code)?;
    image_from_emoji(&emoji, size).ok()
}

/// Exported VLC video picture descriptor matching `picture_t` + `video_format_t`
/// consumed by `+ (NSImage *)imageFromVLCPicture:vlcObject:size:`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcExportedPicture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub frame: VlcFrame,
}

/// Ports `+ (NSImage *)imageFromVLCPicture:(picture_t *)picture vlcObject:(vlc_object_t *)object size:(NSSize)size`.
///
/// Validates `VLC_CODEC_ARGB` pixel buffer bounds (`bytes_per_row = width * 4`,
/// `expected_size = bytes_per_row * height`, `frame.data.len() >= expected_size`)
/// and constructs a 32-bpp little-endian `VlcBitmapRep` in `DeviceRgb` color space.
pub fn image_from_vlc_picture(picture: &VlcExportedPicture) -> VlcResult<VlcImage> {
    if picture.chroma != VLC_CODEC_ARGB {
        return Err(VlcError::Unsupported(format!(
            "expected VLC_CODEC_ARGB ({VLC_CODEC_ARGB}), got {}",
            picture.chroma
        )));
    }
    if picture.width == 0 || picture.height == 0 {
        return Err(VlcError::InvalidArg(
            "picture dimensions must be non-zero".to_string(),
        ));
    }

    let pixels_wide = picture.width as usize;
    let pixels_high = picture.height as usize;
    let bytes_per_row = pixels_wide
        .checked_mul(4)
        .ok_or(VlcError::NoMem)?;
    let expected_size = bytes_per_row
        .checked_mul(pixels_high)
        .ok_or(VlcError::NoMem)?;

    if picture.frame.data.len() < expected_size {
        return Err(VlcError::InvalidArg(format!(
            "picture buffer too small: got {} bytes, expected at least {expected_size}",
            picture.frame.data.len()
        )));
    }

    let size = VlcSize::new(picture.width as f64, picture.height as f64);
    let bitmap = VlcBitmapRep {
        pixels_wide,
        pixels_high,
        bits_per_sample: 8,
        samples_per_pixel: 4,
        has_alpha: true,
        is_planar: false,
        color_space: VlcColorSpace::DeviceRgb,
        bitmap_format: VlcBitmapFormat::ThirtyTwoBitLittleEndian,
        bytes_per_row,
        bits_per_pixel: 32,
        size,
        data: picture.frame.data[..expected_size].to_vec(),
    };

    Ok(VlcImage::from_bitmap(
        bitmap,
        VlcImageSource::VlcPicture {
            chroma: picture.chroma,
            width: picture.width,
            height: picture.height,
        },
    ))
}

/// Abstracts QuickLook thumbnail generation for local `file://` URLs.
pub trait QuickLookThumbnailBackend {
    fn generate_thumbnail(
        &self,
        file_url: &str,
        size: VlcSize,
        icon_mode: bool,
    ) -> Option<VlcImage>;
}

/// Default pure-Rust QuickLook backend that validates local file existence and
/// produces a placeholder `VlcImage` descriptor with `QuickLookPreview` provenance.
#[derive(Debug, Default, Copy, Clone)]
pub struct LocalFileQuickLookBackend;

impl QuickLookThumbnailBackend for LocalFileQuickLookBackend {
    fn generate_thumbnail(
        &self,
        file_url: &str,
        size: VlcSize,
        icon_mode: bool,
    ) -> Option<VlcImage> {
        let local_path = local_path_from_file_url(file_url)?;
        if !Path::new(local_path).exists() {
            return None;
        }
        let pixels_wide = (size.width.ceil() as isize).max(1) as usize;
        let pixels_high = (size.height.ceil() as isize).max(1) as usize;
        let bitmap = VlcBitmapRep::new(
            pixels_wide,
            pixels_high,
            size,
            VlcColorSpace::CalibratedRgb,
            VlcBitmapFormat::Rgba8,
            VlcColor::TRANSPARENT,
        )
        .ok()?;
        Some(VlcImage::from_bitmap(
            bitmap,
            VlcImageSource::QuickLookPreview {
                url: file_url.to_string(),
                icon_mode,
            },
        ))
    }
}

/// Converts a local filesystem path into a `file://` URL string (`[NSURL fileURLWithPath:]`).
pub fn file_url_from_path(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    if path.starts_with('/') {
        Some(format!("file://{path}"))
    } else {
        Some(format!("file:///{path}"))
    }
}

/// Returns `true` if `url` is a valid `file://` URL (`url.isFileURL`).
pub fn is_file_url(url: &str) -> bool {
    url.starts_with("file://") && url.len() > "file://".len()
}

/// Extracts the local path component from a `file://` URL.
pub fn local_path_from_file_url(url: &str) -> Option<&str> {
    if !is_file_url(url) {
        return None;
    }
    let rest = &url["file://".len()..];
    // Handle `file:///C:/...` on Windows vs `file:///path` on POSIX
    if rest.starts_with('/') && rest.as_bytes().get(2) == Some(&b':') {
        Some(&rest[1..])
    } else {
        Some(rest)
    }
}

/// Ports synchronous `+ (instancetype)quickLookPreviewForLocalPath:(NSString *)path withSize:(NSSize)size`.
pub fn quick_look_preview_for_local_path(
    path: &str,
    size: VlcSize,
    backend: &dyn QuickLookThumbnailBackend,
) -> Option<VlcImage> {
    let url = file_url_from_path(path)?;
    quick_look_preview_for_local_url(&url, size, backend)
}

/// Ports synchronous `+ (instancetype)quickLookPreviewForLocalURL:(NSURL *)url withSize:(NSSize)size`.
pub fn quick_look_preview_for_local_url(
    url: &str,
    size: VlcSize,
    backend: &dyn QuickLookThumbnailBackend,
) -> Option<VlcImage> {
    if !is_file_url(url) || !size.is_valid_positive() {
        return None;
    }
    // Upstream sets `kQLThumbnailOptionIconModeKey : @NO`.
    backend.generate_thumbnail(url, size, false)
}

/// Ports asynchronous `+ (void)quickLookPreviewForLocalPath:withSize:completionHandler:`.
pub fn quick_look_preview_for_local_path_with_completion<F>(
    path: &str,
    size: VlcSize,
    backend: &dyn QuickLookThumbnailBackend,
    completion_handler: F,
) where
    F: FnOnce(Option<VlcImage>),
{
    let Some(url) = file_url_from_path(path) else {
        completion_handler(None);
        return;
    };
    quick_look_preview_for_local_url_with_completion(&url, size, backend, completion_handler);
}

/// Ports asynchronous `+ (void)quickLookPreviewForLocalURL:withSize:completionHandler:`.
pub fn quick_look_preview_for_local_url_with_completion<F>(
    url: &str,
    size: VlcSize,
    backend: &dyn QuickLookThumbnailBackend,
    completion_handler: F,
) where
    F: FnOnce(Option<VlcImage>),
{
    if !is_file_url(url) || !size.is_valid_positive() {
        completion_handler(None);
        return;
    }
    let image = backend.generate_thumbnail(url, size, false);
    completion_handler(image);
}

/// Blends a source pixel over a destination pixel using `Overlay` compositing
/// (`NSCompositingOperationOverlay`).
fn blend_overlay_channel(src: f64, dst: f64) -> f64 {
    if dst <= 0.5 {
        2.0 * src * dst
    } else {
        1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
    }
}

fn composite_pixel_overlay(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa = src[3] as f64 / 255.0;
    let da = dst[3] as f64 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return [0, 0, 0, 0];
    }

    let mut out = [0u8; 4];
    for c in 0..3 {
        let sc = src[c] as f64 / 255.0;
        let dc = dst[c] as f64 / 255.0;
        let blended = blend_overlay_channel(sc, dc);
        // Porter-Duff compositing with blend mode B(Cb, Cs):
        // Co = sa*(1-da)*Cs + da*(1-sa)*Cb + sa*da*B(Cb, Cs)
        let premul = sa * (1.0 - da) * sc + da * (1.0 - sa) * dc + sa * da * blended;
        let unpremul = (premul / out_a).clamp(0.0, 1.0);
        out[c] = (unpremul * 255.0).round() as u8;
    }
    out[3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
    out
}

/// Ports `+ (instancetype)compositeImageWithImages:(NSArray<NSImage *> *)images frames:(NSArray<NSValue *> *)frames size:(NSSize)size`.
///
/// Draws each image in `images` into the corresponding rectangle in `frames`
/// (stopping at `min(images.len(), frames.len())`) using `NSCompositingOperationOverlay`.
pub fn composite_image_with_images(
    images: &[VlcImage],
    frames: &[VlcRect],
    size: VlcSize,
) -> VlcResult<VlcImage> {
    if !size.is_valid_positive() {
        return Err(VlcError::InvalidArg(
            "composite image size must be finite and positive".to_string(),
        ));
    }

    let dst_w = (size.width.ceil() as isize).max(1) as usize;
    let dst_h = (size.height.ceil() as isize).max(1) as usize;
    let mut dst_bitmap = VlcBitmapRep::new(
        dst_w,
        dst_h,
        size,
        VlcColorSpace::CalibratedRgb,
        VlcBitmapFormat::Rgba8,
        VlcColor::TRANSPARENT,
    )?;

    let layer_count = images.len().min(frames.len());
    for idx in 0..layer_count {
        let image = &images[idx];
        let rect = frames[idx];
        let Some(src_bitmap) = image.bitmap.as_ref() else {
            continue;
        };
        if rect.size.width <= 0.0
            || rect.size.height <= 0.0
            || src_bitmap.pixels_wide == 0
            || src_bitmap.pixels_high == 0
        {
            continue;
        }

        let x_start = (rect.origin.x.floor() as isize).max(0) as usize;
        let y_start = (rect.origin.y.floor() as isize).max(0) as usize;
        let x_end = ((rect.origin.x + rect.size.width).ceil() as isize)
            .clamp(0, dst_w as isize) as usize;
        let y_end = ((rect.origin.y + rect.size.height).ceil() as isize)
            .clamp(0, dst_h as isize) as usize;

        for dy in y_start..y_end {
            let v = ((dy as f64 + 0.5) - rect.origin.y) / rect.size.height;
            let sy = ((v * src_bitmap.pixels_high as f64).floor() as isize)
                .clamp(0, src_bitmap.pixels_high as isize - 1) as usize;
            for dx in x_start..x_end {
                let u = ((dx as f64 + 0.5) - rect.origin.x) / rect.size.width;
                let sx = ((u * src_bitmap.pixels_wide as f64).floor() as isize)
                    .clamp(0, src_bitmap.pixels_wide as isize - 1) as usize;
                if let (Some(dst_px), Some(src_px)) = (
                    dst_bitmap.get_pixel_rgba(dx, dy),
                    src_bitmap.get_pixel_rgba(sx, sy),
                ) {
                    let out_px = composite_pixel_overlay(dst_px, src_px);
                    dst_bitmap.set_pixel_rgba(dx, dy, out_px);
                }
            }
        }
    }

    Ok(VlcImage::from_bitmap(
        dst_bitmap,
        VlcImageSource::Composite { layer_count },
    ))
}

/// Ports `+ (NSArray<NSValue *> *)framesForCompositeImageSquareGridWithImages:(NSArray<NSImage *> *)images size:(NSSize)size gridItemCount:(NSUInteger)gridItemCount`.
///
/// Computes square-grid tile rectangles for `grid_item_count` items, falling back
/// to a single full-size item when `images.len() < grid_item_count`.
pub fn frames_for_composite_image_square_grid(
    images: &[VlcImage],
    size: VlcSize,
    grid_item_count: usize,
) -> Vec<VlcRect> {
    let sqrt_axis_item_count = (grid_item_count as f64).sqrt().ceil();
    let round_axis_item_count = (sqrt_axis_item_count as f32).round() as usize;

    // Default to just one item if there are not enough images
    let actual_grid_item_count = if images.len() >= grid_item_count {
        grid_item_count
    } else {
        1
    };

    // Default to just one item if there are not enough images
    let grid_divisor = if actual_grid_item_count > 1 {
        round_axis_item_count.max(1)
    } else {
        1
    };

    let item_width = size.width / grid_divisor as f64;
    let item_height = size.height / grid_divisor as f64;

    let mut rects = Vec::with_capacity(actual_grid_item_count);
    for i in 0..actual_grid_item_count {
        let x_pos = (i % grid_divisor) as f64 * item_width;
        let y_pos = (i / grid_divisor) as f64 * item_height;
        rects.push(VlcRect::new(x_pos, y_pos, item_width, item_height));
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_and_template_assets_match_upstream_identifiers() {
        let app_icon = VlcImage::vlc_app_icon_image();
        assert_eq!(
            app_icon.source,
            VlcImageSource::Named("VLC".to_string())
        );
        assert!(!app_icon.is_template);

        let play = VlcImage::vlc_play_template_image();
        assert_eq!(
            play.source,
            VlcImageSource::Named("VLCPlayTemplate".to_string())
        );
        assert!(play.is_template);

        let reset = VlcImage::vlc_reset_template_image();
        assert_eq!(
            reset.source,
            VlcImageSource::SystemSymbol {
                symbol: "arrow.counterclockwise".to_string(),
                fallback_named: "NSRefreshTemplate".to_string(),
            }
        );
        assert!(reset.is_template);
    }

    #[test]
    fn flag_image_for_country_code_converts_and_validates() {
        assert_eq!(
            flag_emoji_string_for_country_code("us").as_deref(),
            Some("🇺🇸")
        );
        assert_eq!(
            flag_emoji_string_for_country_code("FR").as_deref(),
            Some("🇫🇷")
        );
        assert_eq!(flag_emoji_string_for_country_code("USA"), None);
        assert_eq!(flag_emoji_string_for_country_code("1A"), None);

        assert!(flag_image_for_country_code("de", VlcSize::new(0.0, 24.0)).is_none());
        let flag = flag_image_for_country_code("de", VlcSize::new(32.0, 24.0))
            .expect("valid country code and positive size should produce image");
        let bitmap = flag.bitmap.expect("flag image should have bitmap");
        assert_eq!(bitmap.pixels_wide, 32);
        assert_eq!(bitmap.pixels_high, 24);
        assert_eq!(bitmap.get_pixel_rgba(0, 0), Some([255, 255, 255, 255]));
    }

    #[test]
    fn square_grid_frames_handle_full_partial_and_fallback_counts() {
        let images = vec![
            VlcImage::vlc_generic_image(),
            VlcImage::vlc_generic_image(),
            VlcImage::vlc_generic_image(),
            VlcImage::vlc_generic_image(),
        ];
        let size = VlcSize::new(100.0, 100.0);

        let grid4 = frames_for_composite_image_square_grid(&images, size, 4);
        assert_eq!(
            grid4,
            vec![
                VlcRect::new(0.0, 0.0, 50.0, 50.0),
                VlcRect::new(50.0, 0.0, 50.0, 50.0),
                VlcRect::new(0.0, 50.0, 50.0, 50.0),
                VlcRect::new(50.0, 50.0, 50.0, 50.0),
            ]
        );

        // Fewer images than requested -> falls back to 1 full-size frame
        let fallback = frames_for_composite_image_square_grid(&images[..2], size, 4);
        assert_eq!(fallback, vec![VlcRect::new(0.0, 0.0, 100.0, 100.0)]);
    }

    #[test]
    fn image_from_vlc_picture_validates_argb_buffer_and_tinting() {
        // 2x2 ARGB pixels: [A, R, G, B]
        let argb_bytes = vec![
            255, 10, 20, 30, // (0,0) opaque
            128, 40, 50, 60, // (1,0) semi-transparent
            0, 70, 80, 90,   // (0,1) transparent
            255, 200, 100, 50, // (1,1) opaque
        ];
        let picture = VlcExportedPicture {
            width: 2,
            height: 2,
            chroma: VLC_CODEC_ARGB,
            frame: VlcFrame::new(argb_bytes),
        };

        let img = image_from_vlc_picture(&picture).expect("valid ARGB picture");
        let bmp = img.bitmap.as_ref().expect("bitmap rep");
        assert_eq!(bmp.bytes_per_row, 8);
        assert_eq!(bmp.bits_per_pixel, 32);
        assert_eq!(bmp.get_pixel_rgba(0, 0), Some([10, 20, 30, 255]));

        let tinted = img.image_tinted_with_color(Some(VlcColor::rgba(255, 0, 0, 255)));
        let tbmp = tinted.bitmap.as_ref().expect("tinted bitmap");
        assert_eq!(tbmp.get_pixel_rgba(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(tbmp.get_pixel_rgba(1, 0), Some([255, 0, 0, 128]));
        assert_eq!(tbmp.get_pixel_rgba(0, 1), Some([0, 0, 0, 0]));

        // Undersized buffer fails
        let bad = VlcExportedPicture {
            width: 2,
            height: 2,
            chroma: VLC_CODEC_ARGB,
            frame: VlcFrame::new(vec![0u8; 15]),
        };
        assert!(image_from_vlc_picture(&bad).is_err());
    }

    #[test]
    fn composite_and_quicklook_url_validation_work_deterministically() {
        let bmp_a = VlcBitmapRep::new(
            2,
            2,
            VlcSize::new(2.0, 2.0),
            VlcColorSpace::CalibratedRgb,
            VlcBitmapFormat::Rgba8,
            VlcColor::rgba(200, 100, 50, 255),
        )
        .unwrap();
        let img_a = VlcImage::from_bitmap(bmp_a, VlcImageSource::Bitmap);
        let comp = composite_image_with_images(
            &[img_a],
            &[VlcRect::new(0.0, 0.0, 4.0, 4.0)],
            VlcSize::new(4.0, 4.0),
        )
        .expect("composite succeeds");
        let comp_bmp = comp.bitmap.expect("composite bitmap");
        assert_eq!(comp_bmp.pixels_wide, 4);
        assert_eq!(comp_bmp.get_pixel_rgba(2, 2), Some([200, 100, 50, 255]));

        let backend = LocalFileQuickLookBackend;
        assert!(quick_look_preview_for_local_path("", VlcSize::new(64.0, 64.0), &backend).is_none());
        assert!(
            quick_look_preview_for_local_url("https://example.com/a.mp4", VlcSize::new(64.0, 64.0), &backend)
                .is_none()
        );
    }
}
