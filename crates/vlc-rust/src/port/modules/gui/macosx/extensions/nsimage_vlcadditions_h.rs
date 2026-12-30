//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSImage+VLCAdditions.h`.
//!
//! Upstream source: `modules/gui/macosx/extensions/NSImage+VLCAdditions.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! matching upstream `NSImage+VLCAdditions.h` (and compatible with
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` dual provenance in MediaStrike).
//!
//! Provides Cocoa-independent pure-Rust representations and helpers for the
//! `NSImage (VLCAdditions)` category:
//! - Named application, sidebar, B&W media source, placeholder, and playback
//!   control image asset descriptors (`VlcAssetKind`, `VlcNsImage::named`).
//! - QuickLook local path and `file://` URL preview resolution (sync and
//!   completion-callback forms via `QuickLookPreviewProvider`).
//! - Conversion from decoded VLC picture buffers (`VlcPictureBuffer` /
//!   `VlcObjectHandle`) to RGBA8 `VlcNsImage` surfaces.
//! - Square-grid frame layout calculation and multi-image compositing.
//! - Country-code flag image synthesis and `SourceIn` color tinting.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// FourCC for 32-bit ARGB pixel buffers (`VLC_CODEC_ARGB`).
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// System symbol name used on macOS 11+ for `VLCResetTemplateImage`.
pub const VLC_RESET_SYSTEM_SYMBOL: &str = "arrow.counterclockwise";

/// Fallback AppKit asset name for `VLCResetTemplateImage` (`NSImageNameRefreshTemplate`).
pub const VLC_REFRESH_TEMPLATE_FALLBACK: &str = "NSRefreshTemplate";

/// 2D point matching AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size matching AppKit `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_positive(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    pub fn pixel_dimensions(self) -> (usize, usize) {
        let w = if self.width.is_finite() && self.width > 0.0 {
            self.width.ceil().max(1.0) as usize
        } else {
            1
        };
        let h = if self.height.is_finite() && self.height > 0.0 {
            self.height.ceil().max(1.0) as usize
        } else {
            1
        };
        (w, h)
    }
}

/// 2D rectangle matching AppKit `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// 8-bit RGBA color matching `NSColor` tint inputs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl NsColor {
    pub const WHITE: Self = Self::rgba(255, 255, 255, 255);
    pub const BLACK: Self = Self::rgba(0, 0, 0, 255);
    pub const CLEAR: Self = Self::rgba(0, 0, 0, 0);

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// Logical grouping of built-in `NSImage (VLCAdditions)` image properties.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcAssetCategory {
    App,
    Sidebar,
    BwMediaSource,
    Placeholder,
    PlaybackControl,
}

/// Every named image class property declared in `NSImage+VLCAdditions.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcAssetKind {
    // App images
    VlcAppIconImage,
    VlcXmasAppIconImage,
    VlcStatusBarIconImage,

    // Sidebar images
    VlcSidebarMovieImage,
    VlcSidebarMusicImage,

    // B&W media source images
    VlcBwHomeImage,
    VlcBwMusicImage,
    VlcBwServer1Image,
    VlcBwServer2Image,
    VlcBwUsb1Image,
    VlcBwUsb2Image,
    VlcDefaultAppIconImage,
    VlcFollowImage,

    // Placeholder images
    VlcNoArtImage,
    VlcPlaceholderVideoImage,
    VlcPlaceholderGroupImage,
    VlcPlaceholderMusicImage,
    VlcGenericImage,

    // Playback control images
    VlcPlayTemplateImage,
    VlcPauseTemplateImage,
    VlcBackwardTemplateImage,
    VlcForwardTemplateImage,
    VlcFullscreenOffTemplateImage,
    VlcVolumeOnTemplateImage,
    VlcVolumeOffTemplateImage,
    VlcStopImage,
    VlcStopPressedImage,
    VlcShuffleOffImage,
    VlcShuffleOnImage,
    VlcRepeatAllImage,
    VlcRepeatOneImage,
    VlcRepeatOffImage,
    VlcResetTemplateImage,
}

impl VlcAssetKind {
    /// Returns all 33 built-in asset variants declared in `NSImage+VLCAdditions.h`.
    pub const ALL: [Self; 33] = [
        Self::VlcAppIconImage,
        Self::VlcXmasAppIconImage,
        Self::VlcStatusBarIconImage,
        Self::VlcSidebarMovieImage,
        Self::VlcSidebarMusicImage,
        Self::VlcBwHomeImage,
        Self::VlcBwMusicImage,
        Self::VlcBwServer1Image,
        Self::VlcBwServer2Image,
        Self::VlcBwUsb1Image,
        Self::VlcBwUsb2Image,
        Self::VlcDefaultAppIconImage,
        Self::VlcFollowImage,
        Self::VlcNoArtImage,
        Self::VlcPlaceholderVideoImage,
        Self::VlcPlaceholderGroupImage,
        Self::VlcPlaceholderMusicImage,
        Self::VlcGenericImage,
        Self::VlcPlayTemplateImage,
        Self::VlcPauseTemplateImage,
        Self::VlcBackwardTemplateImage,
        Self::VlcForwardTemplateImage,
        Self::VlcFullscreenOffTemplateImage,
        Self::VlcVolumeOnTemplateImage,
        Self::VlcVolumeOffTemplateImage,
        Self::VlcStopImage,
        Self::VlcStopPressedImage,
        Self::VlcShuffleOffImage,
        Self::VlcShuffleOnImage,
        Self::VlcRepeatAllImage,
        Self::VlcRepeatOneImage,
        Self::VlcRepeatOffImage,
        Self::VlcResetTemplateImage,
    ];

    /// Upstream AppKit resource name passed to `[NSImage imageNamed:...]`.
    pub const fn asset_name(self) -> &'static str {
        match self {
            Self::VlcAppIconImage => "VLC",
            Self::VlcXmasAppIconImage => "VLC-Xmas",
            Self::VlcStatusBarIconImage => "VLCStatusBarIcon",
            Self::VlcSidebarMovieImage => "sidebar-movie",
            Self::VlcSidebarMusicImage => "sidebar-music",
            Self::VlcBwHomeImage => "bw-home",
            Self::VlcBwMusicImage => "bw-Music",
            Self::VlcBwServer1Image => "bw-Server1",
            Self::VlcBwServer2Image => "bw-server2",
            Self::VlcBwUsb1Image => "bw-usb1",
            Self::VlcBwUsb2Image => "bw-usb2",
            Self::VlcDefaultAppIconImage => "NXdefaultappicon",
            Self::VlcFollowImage => "NXFollow",
            Self::VlcNoArtImage => "noart.png",
            Self::VlcPlaceholderVideoImage => "placeholder-video",
            Self::VlcPlaceholderGroupImage => "placeholder-group2",
            Self::VlcPlaceholderMusicImage => "placeholder-music",
            Self::VlcGenericImage => "generic",
            Self::VlcPlayTemplateImage => "VLCPlayTemplate",
            Self::VlcPauseTemplateImage => "VLCPauseTemplate",
            Self::VlcBackwardTemplateImage => "VLCBackwardTemplate",
            Self::VlcForwardTemplateImage => "VLCForwardTemplate",
            Self::VlcFullscreenOffTemplateImage => "VLCFullscreenOffTemplate",
            Self::VlcVolumeOnTemplateImage => "VLCVolumeOnTemplate",
            Self::VlcVolumeOffTemplateImage => "VLCVolumeOffTemplate",
            Self::VlcStopImage => "stop",
            Self::VlcStopPressedImage => "stop-pressed",
            Self::VlcShuffleOffImage => "shuffleOff",
            Self::VlcShuffleOnImage => "shuffleOn",
            Self::VlcRepeatAllImage => "repeatAll",
            Self::VlcRepeatOneImage => "repeatOne",
            Self::VlcRepeatOffImage => "repeatOff",
            Self::VlcResetTemplateImage => VLC_REFRESH_TEMPLATE_FALLBACK,
        }
    }

    /// Optional SF Symbol name used when available (macOS 11+ for `VLCResetTemplateImage`).
    pub const fn system_symbol_name(self) -> Option<&'static str> {
        match self {
            Self::VlcResetTemplateImage => Some(VLC_RESET_SYSTEM_SYMBOL),
            _ => None,
        }
    }

    /// Category matching the header comment sections.
    pub const fn category(self) -> VlcAssetCategory {
        match self {
            Self::VlcAppIconImage | Self::VlcXmasAppIconImage | Self::VlcStatusBarIconImage => {
                VlcAssetCategory::App
            }
            Self::VlcSidebarMovieImage | Self::VlcSidebarMusicImage => VlcAssetCategory::Sidebar,
            Self::VlcBwHomeImage
            | Self::VlcBwMusicImage
            | Self::VlcBwServer1Image
            | Self::VlcBwServer2Image
            | Self::VlcBwUsb1Image
            | Self::VlcBwUsb2Image
            | Self::VlcDefaultAppIconImage
            | Self::VlcFollowImage => VlcAssetCategory::BwMediaSource,
            Self::VlcNoArtImage
            | Self::VlcPlaceholderVideoImage
            | Self::VlcPlaceholderGroupImage
            | Self::VlcPlaceholderMusicImage
            | Self::VlcGenericImage => VlcAssetCategory::Placeholder,
            Self::VlcPlayTemplateImage
            | Self::VlcPauseTemplateImage
            | Self::VlcBackwardTemplateImage
            | Self::VlcForwardTemplateImage
            | Self::VlcFullscreenOffTemplateImage
            | Self::VlcVolumeOnTemplateImage
            | Self::VlcVolumeOffTemplateImage
            | Self::VlcStopImage
            | Self::VlcStopPressedImage
            | Self::VlcShuffleOffImage
            | Self::VlcShuffleOnImage
            | Self::VlcRepeatAllImage
            | Self::VlcRepeatOneImage
            | Self::VlcRepeatOffImage
            | Self::VlcResetTemplateImage => VlcAssetCategory::PlaybackControl,
        }
    }

    /// Whether the asset is an AppKit template image intended for dynamic tinting.
    pub const fn is_template(self) -> bool {
        matches!(
            self,
            Self::VlcPlayTemplateImage
                | Self::VlcPauseTemplateImage
                | Self::VlcBackwardTemplateImage
                | Self::VlcForwardTemplateImage
                | Self::VlcFullscreenOffTemplateImage
                | Self::VlcVolumeOnTemplateImage
                | Self::VlcVolumeOffTemplateImage
                | Self::VlcResetTemplateImage
        )
    }
}

/// Pure-Rust representation of `struct vlc_object_t` passed to `imageFromVLCPicture:vlcObject:size:`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcObjectHandle {
    pub object_name: String,
    pub active: bool,
    pub properties: HashMap<String, VlcValue>,
}

impl Default for VlcObjectHandle {
    fn default() -> Self {
        Self {
            object_name: String::from("macosx"),
            active: true,
            properties: HashMap::new(),
        }
    }
}

impl VlcObjectHandle {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            active: true,
            properties: HashMap::new(),
        }
    }
}

/// Pure-Rust representation of `struct picture_t` exported for image conversion.
///
/// Matches the `picture_Export(..., VLC_CODEC_ARGB, ...)` contract in
/// `NSImage+VLCAdditions`: expects 4 bytes per pixel (`ARGB`) when `chroma == VLC_CODEC_ARGB`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPictureBuffer {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub pts: VlcTick,
    pub data: Vec<u8>,
}

impl VlcPictureBuffer {
    pub fn new_argb(width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            chroma: VLC_CODEC_ARGB,
            pts: VLC_TICK_INVALID,
            data,
        }
    }
}

/// Abstraction for QuickLook thumbnail backends (abstracting `QLThumbnailGenerator` / `QLThumbnailImageCreate`).
pub trait QuickLookPreviewProvider {
    fn generate_preview(&self, local_path: &Path, size: NsSize) -> Option<VlcNsImage>;
}

/// Default QuickLook provider for platforms/environments without macOS QuickLook services.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullQuickLookProvider;

impl QuickLookPreviewProvider for NullQuickLookProvider {
    fn generate_preview(&self, _local_path: &Path, _size: NsSize) -> Option<VlcNsImage> {
        None
    }
}

/// In-memory QuickLook provider useful for deterministic testing and pre-cached thumbnails.
#[derive(Debug, Default, Clone)]
pub struct InMemoryQuickLookProvider {
    entries: HashMap<PathBuf, VlcNsImage>,
}

impl InMemoryQuickLookProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, path: impl Into<PathBuf>, image: VlcNsImage) {
        self.entries.insert(path.into(), image);
    }
}

impl QuickLookPreviewProvider for InMemoryQuickLookProvider {
    fn generate_preview(&self, local_path: &Path, size: NsSize) -> Option<VlcNsImage> {
        let img = self.entries.get(local_path)?;
        if size.is_positive() {
            Some(img.resized(size))
        } else {
            Some(img.clone())
        }
    }
}

/// Pure-Rust representation of `NSImage` with `VLCAdditions` extensions.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcNsImage {
    pub name: Option<String>,
    pub system_symbol: Option<String>,
    pub is_template: bool,
    pub emoji_glyph: Option<String>,
    pub size: NsSize,
    pub pixel_width: usize,
    pub pixel_height: usize,
    /// Straight 8-bit RGBA pixels (`pixel_width * pixel_height * 4` bytes).
    pub rgba_pixels: Vec<u8>,
}

impl VlcNsImage {
    /// Creates an empty transparent RGBA image with the given logical size.
    pub fn with_size(size: NsSize) -> Self {
        let (pixel_width, pixel_height) = size.pixel_dimensions();
        Self {
            name: None,
            system_symbol: None,
            is_template: false,
            emoji_glyph: None,
            size,
            pixel_width,
            pixel_height,
            rgba_pixels: vec![0u8; pixel_width * pixel_height * 4],
        }
    }

    /// Creates an image backed by explicit RGBA8 pixels.
    pub fn from_rgba(
        pixel_width: usize,
        pixel_height: usize,
        rgba_pixels: Vec<u8>,
    ) -> VlcResult<Self> {
        let expected = pixel_width
            .checked_mul(pixel_height)
            .and_then(|n| n.checked_mul(4))
            .ok_or(VlcError::InvalidArg("image dimensions overflow".into()))?;
        if rgba_pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} RGBA bytes, got {}",
                rgba_pixels.len()
            )));
        }
        Ok(Self {
            name: None,
            system_symbol: None,
            is_template: false,
            emoji_glyph: None,
            size: NsSize::new(pixel_width as f64, pixel_height as f64),
            pixel_width,
            pixel_height,
            rgba_pixels,
        })
    }

    /// Resolves a named bundle asset descriptor (`[NSImage imageNamed:...]`).
    pub fn named(kind: VlcAssetKind) -> Self {
        Self {
            name: Some(kind.asset_name().to_string()),
            system_symbol: kind.system_symbol_name().map(str::to_string),
            is_template: kind.is_template(),
            emoji_glyph: None,
            size: NsSize::ZERO,
            pixel_width: 0,
            pixel_height: 0,
            rgba_pixels: Vec::new(),
        }
    }

    // ---------------------------------------------------------------------
    // Class property equivalents from `NSImage+VLCAdditions.h`
    // ---------------------------------------------------------------------

    pub fn vlc_app_icon_image() -> Self {
        Self::named(VlcAssetKind::VlcAppIconImage)
    }

    pub fn vlc_xmas_app_icon_image() -> Self {
        Self::named(VlcAssetKind::VlcXmasAppIconImage)
    }

    pub fn vlc_status_bar_icon_image() -> Self {
        Self::named(VlcAssetKind::VlcStatusBarIconImage)
    }

    pub fn vlc_sidebar_movie_image() -> Self {
        Self::named(VlcAssetKind::VlcSidebarMovieImage)
    }

    pub fn vlc_sidebar_music_image() -> Self {
        Self::named(VlcAssetKind::VlcSidebarMusicImage)
    }

    pub fn vlc_bw_home_image() -> Self {
        Self::named(VlcAssetKind::VlcBwHomeImage)
    }

    pub fn vlc_bw_music_image() -> Self {
        Self::named(VlcAssetKind::VlcBwMusicImage)
    }

    pub fn vlc_bw_server1_image() -> Self {
        Self::named(VlcAssetKind::VlcBwServer1Image)
    }

    pub fn vlc_bw_server2_image() -> Self {
        Self::named(VlcAssetKind::VlcBwServer2Image)
    }

    pub fn vlc_bw_usb1_image() -> Self {
        Self::named(VlcAssetKind::VlcBwUsb1Image)
    }

    pub fn vlc_bw_usb2_image() -> Self {
        Self::named(VlcAssetKind::VlcBwUsb2Image)
    }

    pub fn vlc_default_app_icon_image() -> Self {
        Self::named(VlcAssetKind::VlcDefaultAppIconImage)
    }

    pub fn vlc_follow_image() -> Self {
        Self::named(VlcAssetKind::VlcFollowImage)
    }

    pub fn vlc_no_art_image() -> Self {
        Self::named(VlcAssetKind::VlcNoArtImage)
    }

    pub fn vlc_placeholder_video_image() -> Self {
        Self::named(VlcAssetKind::VlcPlaceholderVideoImage)
    }

    pub fn vlc_placeholder_group_image() -> Self {
        Self::named(VlcAssetKind::VlcPlaceholderGroupImage)
    }

    pub fn vlc_placeholder_music_image() -> Self {
        Self::named(VlcAssetKind::VlcPlaceholderMusicImage)
    }

    pub fn vlc_generic_image() -> Self {
        Self::named(VlcAssetKind::VlcGenericImage)
    }

    pub fn vlc_play_template_image() -> Self {
        Self::named(VlcAssetKind::VlcPlayTemplateImage)
    }

    pub fn vlc_pause_template_image() -> Self {
        Self::named(VlcAssetKind::VlcPauseTemplateImage)
    }

    pub fn vlc_backward_template_image() -> Self {
        Self::named(VlcAssetKind::VlcBackwardTemplateImage)
    }

    pub fn vlc_forward_template_image() -> Self {
        Self::named(VlcAssetKind::VlcForwardTemplateImage)
    }

    pub fn vlc_fullscreen_off_template_image() -> Self {
        Self::named(VlcAssetKind::VlcFullscreenOffTemplateImage)
    }

    pub fn vlc_volume_on_template_image() -> Self {
        Self::named(VlcAssetKind::VlcVolumeOnTemplateImage)
    }

    pub fn vlc_volume_off_template_image() -> Self {
        Self::named(VlcAssetKind::VlcVolumeOffTemplateImage)
    }

    pub fn vlc_stop_image() -> Self {
        Self::named(VlcAssetKind::VlcStopImage)
    }

    pub fn vlc_stop_pressed_image() -> Self {
        Self::named(VlcAssetKind::VlcStopPressedImage)
    }

    pub fn vlc_shuffle_off_image() -> Self {
        Self::named(VlcAssetKind::VlcShuffleOffImage)
    }

    pub fn vlc_shuffle_on_image() -> Self {
        Self::named(VlcAssetKind::VlcShuffleOnImage)
    }

    pub fn vlc_repeat_all_image() -> Self {
        Self::named(VlcAssetKind::VlcRepeatAllImage)
    }

    pub fn vlc_repeat_one_image() -> Self {
        Self::named(VlcAssetKind::VlcRepeatOneImage)
    }

    pub fn vlc_repeat_off_image() -> Self {
        Self::named(VlcAssetKind::VlcRepeatOffImage)
    }

    pub fn vlc_reset_template_image() -> Self {
        Self::named(VlcAssetKind::VlcResetTemplateImage)
    }

    // ---------------------------------------------------------------------
    // QuickLook preview helpers
    // ---------------------------------------------------------------------

    /// Async-style QuickLook preview for a local filesystem path (`quickLookPreviewForLocalPath:withSize:completionHandler:`).
    pub fn quick_look_preview_for_local_path_with_completion<P, F>(
        provider: &P,
        path: &str,
        size: NsSize,
        completion_handler: F,
    ) where
        P: QuickLookPreviewProvider + ?Sized,
        F: FnOnce(Option<Self>),
    {
        if path.is_empty() {
            completion_handler(None);
            return;
        }
        let image = Self::quick_look_preview_for_local_path(provider, path, size);
        completion_handler(image);
    }

    /// Async-style QuickLook preview for a `file://` URL (`quickLookPreviewForLocalURL:withSize:completionHandler:`).
    pub fn quick_look_preview_for_local_url_with_completion<P, F>(
        provider: &P,
        url: &str,
        size: NsSize,
        completion_handler: F,
    ) where
        P: QuickLookPreviewProvider + ?Sized,
        F: FnOnce(Option<Self>),
    {
        let image = Self::quick_look_preview_for_local_url(provider, url, size);
        completion_handler(image);
    }

    /// Synchronous QuickLook preview for a local filesystem path (`quickLookPreviewForLocalPath:withSize:`).
    pub fn quick_look_preview_for_local_path<P>(
        provider: &P,
        path: &str,
        size: NsSize,
    ) -> Option<Self>
    where
        P: QuickLookPreviewProvider + ?Sized,
    {
        if path.is_empty() {
            return None;
        }
        provider.generate_preview(Path::new(path), size)
    }

    /// Synchronous QuickLook preview for a `file://` URL (`quickLookPreviewForLocalURL:withSize:`).
    pub fn quick_look_preview_for_local_url<P>(
        provider: &P,
        url: &str,
        size: NsSize,
    ) -> Option<Self>
    where
        P: QuickLookPreviewProvider + ?Sized,
    {
        let path = parse_local_file_url(url)?;
        provider.generate_preview(&path, size)
    }

    // ---------------------------------------------------------------------
    // Picture conversion, compositing, grid layout, flags, and tinting
    // ---------------------------------------------------------------------

    /// Converts a VLC picture buffer into a `VlcNsImage` (`imageFromVLCPicture:vlcObject:size:`).
    ///
    /// Expects `VLC_CODEC_ARGB` data (`[A, R, G, B]` per pixel) matching upstream `picture_Export`,
    /// validates buffer size against `width * height * 4`, converts pixels to RGBA8, and
    /// optionally resizes when `size` is strictly positive and differs from native dimensions.
    pub fn image_from_vlc_picture(
        picture: Option<&VlcPictureBuffer>,
        object: Option<&VlcObjectHandle>,
        size: NsSize,
    ) -> VlcResult<Option<Self>> {
        let (Some(picture), Some(object)) = (picture, object) else {
            return Ok(None);
        };
        if !object.active {
            return Ok(None);
        }
        if picture.width == 0 || picture.height == 0 {
            return Ok(None);
        }
        if picture.chroma != VLC_CODEC_ARGB {
            return Err(VlcError::Unsupported(format!(
                "unsupported picture chroma {}, expected {}",
                picture.chroma, VLC_CODEC_ARGB
            )));
        }

        let w = picture.width as usize;
        let h = picture.height as usize;
        let expected_bytes = w
            .checked_mul(h)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::InvalidArg("picture dimensions overflow".into()))?;
        if picture.data.len() < expected_bytes {
            return Ok(None);
        }

        let mut rgba = Vec::with_capacity(expected_bytes);
        for chunk in picture.data[..expected_bytes].chunks_exact(4) {
            let [a, r, g, b] = [chunk[0], chunk[1], chunk[2], chunk[3]];
            rgba.extend_from_slice(&[r, g, b, a]);
        }

        let image = Self::from_rgba(w, h, rgba)?;
        if size.is_positive() && (w as f64 != size.width || h as f64 != size.height) {
            Ok(Some(image.resized(size)))
        } else {
            Ok(Some(image))
        }
    }

    /// Computes square-grid sub-frames for compositing up to `grid_item_count` images
    /// (`framesForCompositeImageSquareGridWithImages:size:gridItemCount:`).
    pub fn frames_for_composite_image_square_grid_with_images(
        images: &[Self],
        size: NsSize,
        grid_item_count: usize,
    ) -> Vec<NsRect> {
        if grid_item_count == 0 {
            return Vec::new();
        }

        let actual_grid_item_count = if images.len() >= grid_item_count {
            grid_item_count
        } else {
            1
        };

        let grid_divisor = if actual_grid_item_count > 1 {
            (actual_grid_item_count as f64).sqrt().ceil().round().max(1.0) as usize
        } else {
            1
        };

        let item_width = size.width / grid_divisor as f64;
        let item_height = size.height / grid_divisor as f64;

        let mut rects = Vec::with_capacity(actual_grid_item_count);
        for i in 0..actual_grid_item_count {
            let x_pos = (i % grid_divisor) as f64 * item_width;
            let y_pos = (i / grid_divisor) as f64 * item_height;
            rects.push(NsRect::new(x_pos, y_pos, item_width, item_height));
        }
        rects
    }

    /// Composites `images` into the corresponding `frames` on a canvas of `size`
    /// (`compositeImageWithImages:frames:size:`).
    pub fn composite_image_with_images(
        images: &[Self],
        frames: &[NsRect],
        size: NsSize,
    ) -> Self {
        let mut canvas = Self::with_size(size);
        for (image, rect) in images.iter().zip(frames.iter()) {
            canvas.blit_over(image, *rect);
        }
        canvas
    }

    /// Synthesizes a country flag image for an ISO 3166-1 alpha-2 country code
    /// (`flagImageForCountryCode:size:`).
    pub fn flag_image_for_country_code(country_code: &str, size: NsSize) -> Option<Self> {
        if !size.is_positive() {
            return None;
        }
        let emoji = flag_emoji_string_for_country_code(country_code)?;
        let (pixel_width, pixel_height) = size.pixel_dimensions();
        let mut rgba_pixels = Vec::with_capacity(pixel_width * pixel_height * 4);
        for _ in 0..(pixel_width * pixel_height) {
            rgba_pixels.extend_from_slice(&[255, 255, 255, 255]);
        }

        Some(Self {
            name: Some(format!("flag-{}", country_code.to_ascii_uppercase())),
            system_symbol: None,
            is_template: false,
            emoji_glyph: Some(emoji),
            size,
            pixel_width,
            pixel_height,
            rgba_pixels,
        })
    }

    /// Returns a copy of this image tinted with `color` using `SourceIn` compositing
    /// (`imageTintedWithColor:`).
    pub fn image_tinted_with_color(&self, color: Option<NsColor>) -> Self {
        let mut out = self.clone();
        let Some(tint) = color else {
            return out;
        };

        for px in out.rgba_pixels.chunks_exact_mut(4) {
            let dst_a = px[3] as u16;
            if dst_a == 0 {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
                px[3] = 0;
            } else {
                let out_a = ((dst_a * tint.a as u16 + 127) / 255) as u8;
                if out_a == 0 {
                    px[0] = 0;
                    px[1] = 0;
                    px[2] = 0;
                    px[3] = 0;
                } else {
                    px[0] = tint.r;
                    px[1] = tint.g;
                    px[2] = tint.b;
                    px[3] = out_a;
                }
            }
        }
        out
    }

    /// Nearest-neighbor resize into an explicit `NsSize` canvas.
    pub fn resized(&self, size: NsSize) -> Self {
        let (dst_w, dst_h) = size.pixel_dimensions();
        if self.pixel_width == 0 || self.pixel_height == 0 || self.rgba_pixels.is_empty() {
            let mut empty = Self::with_size(size);
            empty.name = self.name.clone();
            empty.system_symbol = self.system_symbol.clone();
            empty.is_template = self.is_template;
            empty.emoji_glyph = self.emoji_glyph.clone();
            return empty;
        }

        let mut out = vec![0u8; dst_w * dst_h * 4];
        for y in 0..dst_h {
            let src_y = (y * self.pixel_height) / dst_h;
            for x in 0..dst_w {
                let src_x = (x * self.pixel_width) / dst_w;
                let src_idx = (src_y * self.pixel_width + src_x) * 4;
                let dst_idx = (y * dst_w + x) * 4;
                out[dst_idx..dst_idx + 4].copy_from_slice(&self.rgba_pixels[src_idx..src_idx + 4]);
            }
        }

        Self {
            name: self.name.clone(),
            system_symbol: self.system_symbol.clone(),
            is_template: self.is_template,
            emoji_glyph: self.emoji_glyph.clone(),
            size,
            pixel_width: dst_w,
            pixel_height: dst_h,
            rgba_pixels: out,
        }
    }

    fn blit_over(&mut self, src: &Self, rect: NsRect) {
        if src.pixel_width == 0
            || src.pixel_height == 0
            || src.rgba_pixels.is_empty()
            || self.pixel_width == 0
            || self.pixel_height == 0
            || !rect.size.is_positive()
            || !rect.origin.x.is_finite()
            || !rect.origin.y.is_finite()
        {
            return;
        }

        let x0 = rect.origin.x.floor() as isize;
        let y0 = rect.origin.y.floor() as isize;
        let x1 = (rect.origin.x + rect.size.width).ceil() as isize;
        let y1 = (rect.origin.y + rect.size.height).ceil() as isize;
        let rect_w = (x1 - x0).max(1) as usize;
        let rect_h = (y1 - y0).max(1) as usize;

        let min_x = x0.max(0) as usize;
        let min_y = y0.max(0) as usize;
        let max_x = (x1.min(self.pixel_width as isize)).max(0) as usize;
        let max_y = (y1.min(self.pixel_height as isize)).max(0) as usize;

        for dy in min_y..max_y {
            let local_y = (dy as isize - y0) as usize;
            let src_y = ((local_y * src.pixel_height) / rect_h).min(src.pixel_height - 1);
            for dx in min_x..max_x {
                let local_x = (dx as isize - x0) as usize;
                let src_x = ((local_x * src.pixel_width) / rect_w).min(src.pixel_width - 1);

                let src_idx = (src_y * src.pixel_width + src_x) * 4;
                let dst_idx = (dy * self.pixel_width + dx) * 4;

                let sr = src.rgba_pixels[src_idx] as u32;
                let sg = src.rgba_pixels[src_idx + 1] as u32;
                let sb = src.rgba_pixels[src_idx + 2] as u32;
                let sa = src.rgba_pixels[src_idx + 3] as u32;

                if sa == 0 {
                    continue;
                }
                if sa == 255 {
                    self.rgba_pixels[dst_idx..dst_idx + 4]
                        .copy_from_slice(&src.rgba_pixels[src_idx..src_idx + 4]);
                    continue;
                }

                let dr = self.rgba_pixels[dst_idx] as u32;
                let dg = self.rgba_pixels[dst_idx + 1] as u32;
                let db = self.rgba_pixels[dst_idx + 2] as u32;
                let da = self.rgba_pixels[dst_idx + 3] as u32;

                let inv_sa = 255 - sa;
                let out_a = sa + (da * inv_sa + 127) / 255;
                if out_a == 0 {
                    self.rgba_pixels[dst_idx..dst_idx + 4].fill(0);
                } else {
                    let premul_r = sr * sa + (dr * da * inv_sa + 127) / 255;
                    let premul_g = sg * sa + (dg * da * inv_sa + 127) / 255;
                    let premul_b = sb * sa + (db * da * inv_sa + 127) / 255;
                    self.rgba_pixels[dst_idx] = (premul_r / out_a).min(255) as u8;
                    self.rgba_pixels[dst_idx + 1] = (premul_g / out_a).min(255) as u8;
                    self.rgba_pixels[dst_idx + 2] = (premul_b / out_a).min(255) as u8;
                    self.rgba_pixels[dst_idx + 3] = out_a.min(255) as u8;
                }
            }
        }
    }
}

/// Converts a 2-letter ISO 3166-1 alpha-2 country code into Regional Indicator emoji text.
pub fn flag_emoji_string_for_country_code(country_code: &str) -> Option<String> {
    let bytes = country_code.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let mut out = String::with_capacity(8);
    for &b in bytes {
        let upper = b.to_ascii_uppercase();
        if !upper.is_ascii_uppercase() {
            return None;
        }
        let codepoint = 0x1F1E6_u32 + (upper - b'A') as u32;
        out.push(char::from_u32(codepoint)?);
    }
    Some(out)
}

/// Extracts a local filesystem path from a `file://` URL string, rejecting non-file URLs.
pub fn parse_local_file_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return None;
    };

    if path_part.is_empty() {
        return None;
    }
    let decoded = percent_decode_utf8(&path_part);
    Some(PathBuf::from(decoded))
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
                decoded.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_assets_and_reset_template_match_upstream() {
        assert_eq!(VlcAssetKind::ALL.len(), 33);
        let app = VlcNsImage::vlc_app_icon_image();
        assert_eq!(app.name.as_deref(), Some("VLC"));
        assert!(!app.is_template);

        let reset = VlcNsImage::vlc_reset_template_image();
        assert_eq!(reset.name.as_deref(), Some("NSRefreshTemplate"));
        assert_eq!(reset.system_symbol.as_deref(), Some("arrow.counterclockwise"));
        assert!(reset.is_template);

        let no_art = VlcNsImage::vlc_no_art_image();
        assert_eq!(no_art.name.as_deref(), Some("noart.png"));
    }

    #[test]
    fn square_grid_frames_and_compositing() {
        let red = VlcNsImage::from_rgba(1, 1, vec![255, 0, 0, 255]).unwrap();
        let blue = VlcNsImage::from_rgba(1, 1, vec![0, 0, 255, 255]).unwrap();
        let green = VlcNsImage::from_rgba(1, 1, vec![0, 255, 0, 255]).unwrap();
        let yellow = VlcNsImage::from_rgba(1, 1, vec![255, 255, 0, 255]).unwrap();
        let imgs = [red, blue, green, yellow];

        let size = NsSize::new(100.0, 100.0);
        let frames =
            VlcNsImage::frames_for_composite_image_square_grid_with_images(&imgs, size, 4);
        assert_eq!(frames.len(), 4);
        assert_eq!(frames[0], NsRect::new(0.0, 0.0, 50.0, 50.0));
        assert_eq!(frames[1], NsRect::new(50.0, 0.0, 50.0, 50.0));
        assert_eq!(frames[2], NsRect::new(0.0, 50.0, 50.0, 50.0));
        assert_eq!(frames[3], NsRect::new(50.0, 50.0, 50.0, 50.0));

        // Insufficient images falls back to single full-frame item, matching upstream.
        let fallback = VlcNsImage::frames_for_composite_image_square_grid_with_images(
            &imgs[..2],
            size,
            4,
        );
        assert_eq!(fallback, vec![NsRect::new(0.0, 0.0, 100.0, 100.0)]);

        let composite = VlcNsImage::composite_image_with_images(&imgs, &frames, size);
        assert_eq!(composite.pixel_width, 100);
        assert_eq!(composite.pixel_height, 100);
        // Top-left pixel (0,0) -> red; bottom-right pixel (99,99) -> yellow.
        assert_eq!(&composite.rgba_pixels[0..4], &[255, 0, 0, 255]);
        let last = (99 * 100 + 99) * 4;
        assert_eq!(&composite.rgba_pixels[last..last + 4], &[255, 255, 0, 255]);
    }

    #[test]
    fn vlc_picture_conversion_and_tinting() {
        let obj = VlcObjectHandle::new("vout");
        // 2x1 ARGB pixels: opaque red [255, 255, 0, 0], half-alpha green [128, 0, 255, 0]
        let pic = VlcPictureBuffer::new_argb(2, 1, vec![255, 255, 0, 0, 128, 0, 255, 0]);
        let img =
            VlcNsImage::image_from_vlc_picture(Some(&pic), Some(&obj), NsSize::new(2.0, 1.0))
                .unwrap()
                .unwrap();
        assert_eq!(img.rgba_pixels, vec![255, 0, 0, 255, 0, 255, 0, 128]);

        let tinted = img.image_tinted_with_color(Some(NsColor::rgba(10, 20, 30, 255)));
        assert_eq!(tinted.rgba_pixels, vec![10, 20, 30, 255, 10, 20, 30, 128]);

        assert!(
            VlcNsImage::image_from_vlc_picture(None, Some(&obj), NsSize::new(2.0, 1.0))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn country_flag_and_quicklook_url_handling() {
        assert_eq!(flag_emoji_string_for_country_code("fr").as_deref(), Some("🇫🇷"));
        assert!(flag_emoji_string_for_country_code("USA").is_none());
        assert!(VlcNsImage::flag_image_for_country_code("US", NsSize::ZERO).is_none());

        let flag = VlcNsImage::flag_image_for_country_code("de", NsSize::new(32.0, 24.0)).unwrap();
        assert_eq!(flag.emoji_glyph.as_deref(), Some("🇩🇪"));
        assert_eq!(flag.pixel_width, 32);
        assert_eq!(flag.pixel_height, 24);

        let mut provider = InMemoryQuickLookProvider::new();
        let sample = VlcNsImage::from_rgba(2, 2, vec![42; 16]).unwrap();
        provider.insert(PathBuf::from("/tmp/movie clip.mp4"), sample);

        let mut got = None;
        VlcNsImage::quick_look_preview_for_local_url_with_completion(
            &provider,
            "file:///tmp/movie%20clip.mp4",
            NsSize::new(16.0, 16.0),
            |img| got = img,
        );
        let preview = got.expect("expected preview image");
        assert_eq!(preview.pixel_width, 16);
        assert_eq!(preview.pixel_height, 16);

        assert!(
            VlcNsImage::quick_look_preview_for_local_url(
                &provider,
                "https://example.com/a.mp4",
                NsSize::new(16.0, 16.0)
            )
            .is_none()
        );
    }
}
