//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/media-source/VLCMediaSourceDeviceCollectionViewItem.m`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (per upstream file header; project context LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Collection view cell reuse identifier (`VLCMediaSourceDeviceCellIdentifier`).
pub const VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER: &str = "VLCMediaSourceDeviceCellIdentifier";

/// Image scaling and alignment mode (`VLCImageViewContentGravity`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    #[default]
    Center,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Resize,
    ResizeAspect,
    ResizeAspectFill,
}

/// Pure-Rust image buffer representation mirroring `NSImage` usage in `VLCImageView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl VlcImage {
    /// Creates a new image container with explicit dimensions and raw pixel bytes.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Returns `true` when the image has zero area or empty pixel payload.
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0 || self.pixels.is_empty()
    }
}

/// Pure-Rust text field model mirroring `NSTextField` outlet (`titleTextField`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcTextField {
    pub string_value: String,
}

impl VlcTextField {
    /// Creates a new text field with the given initial string.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
        }
    }
}

/// Pure-Rust image view model mirroring `VLCImageView` outlet (`mediaImageView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcImageView {
    pub image: Option<VlcImage>,
    pub content_gravity: VlcImageViewContentGravity,
    pub crops_images_to_rounded_corners: bool,
    pub circular_artwork: bool,
    pub image_url: Option<String>,
}

impl VlcImageView {
    /// Creates a default `VlcImageView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a remote/local image URL and an optional placeholder image.
    pub fn set_image_url(&mut self, url: impl Into<String>, placeholder_image: Option<VlcImage>) {
        self.image_url = Some(url.into());
        self.image = placeholder_image;
    }
}

/// Pure-Rust port of `VLCMediaSourceDeviceCollectionViewItem` (`NSCollectionViewItem` subclass).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaSourceDeviceCollectionViewItem {
    pub title_text_field: VlcTextField,
    pub media_image_view: VlcImageView,
    view_loaded: bool,
}

impl VlcMediaSourceDeviceCollectionViewItem {
    /// Creates a new uninitialized collection view item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the upstream reuse identifier string (`VLCMediaSourceDeviceCellIdentifier`).
    pub const fn cell_identifier() -> &'static str {
        VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER
    }

    /// Returns whether `view_did_load` has been invoked on this item.
    pub const fn is_view_loaded(&self) -> bool {
        self.view_loaded
    }

    /// Configures view outlets after nib/view loading (`-[VLCMediaSourceDeviceCollectionViewItem viewDidLoad]`).
    pub fn view_did_load(&mut self) {
        self.view_loaded = true;
        self.media_image_view.crops_images_to_rounded_corners = true;
        self.media_image_view.content_gravity = VlcImageViewContentGravity::Center;
    }

    /// Resets transient per-cell image content before collection view reuse (`-[VLCMediaSourceDeviceCollectionViewItem prepareForReuse]`).
    pub fn prepare_for_reuse(&mut self) {
        self.media_image_view.image = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_identifier_matches_upstream() {
        assert_eq!(
            VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER,
            "VLCMediaSourceDeviceCellIdentifier"
        );
        assert_eq!(
            VlcMediaSourceDeviceCollectionViewItem::cell_identifier(),
            "VLCMediaSourceDeviceCellIdentifier"
        );
    }

    #[test]
    fn view_did_load_configures_rounded_corners_and_center_gravity() {
        let mut item = VlcMediaSourceDeviceCollectionViewItem::new();
        item.media_image_view.content_gravity = VlcImageViewContentGravity::ResizeAspectFill;
        assert!(!item.is_view_loaded());
        assert!(!item.media_image_view.crops_images_to_rounded_corners);

        item.view_did_load();

        assert!(item.is_view_loaded());
        assert!(item.media_image_view.crops_images_to_rounded_corners);
        assert_eq!(
            item.media_image_view.content_gravity,
            VlcImageViewContentGravity::Center
        );
    }

    #[test]
    fn prepare_for_reuse_clears_image_while_preserving_view_config() {
        let mut item = VlcMediaSourceDeviceCollectionViewItem::new();
        item.view_did_load();
        item.title_text_field = VlcTextField::new("USB Drive");
        item.media_image_view.image = Some(VlcImage::new(2, 2, vec![255; 16]));

        assert!(item.media_image_view.image.is_some());
        assert!(!item.media_image_view.image.as_ref().unwrap().is_empty());

        item.prepare_for_reuse();

        assert!(item.media_image_view.image.is_none());
        assert!(item.media_image_view.crops_images_to_rounded_corners);
        assert_eq!(
            item.media_image_view.content_gravity,
            VlcImageViewContentGravity::Center
        );
        assert_eq!(item.title_text_field.string_value, "USB Drive");
    }

    #[test]
    fn image_view_set_image_url_sets_placeholder_and_clears_on_reuse() {
        let mut item = VlcMediaSourceDeviceCollectionViewItem::new();
        item.view_did_load();
        let placeholder = VlcImage::new(1, 1, vec![0, 0, 0, 255]);
        item.media_image_view
            .set_image_url("file:///tmp/device.png", Some(placeholder.clone()));

        assert_eq!(
            item.media_image_view.image_url.as_deref(),
            Some("file:///tmp/device.png")
        );
        assert_eq!(item.media_image_view.image, Some(placeholder));

        item.prepare_for_reuse();
        assert!(item.media_image_view.image.is_none());
    }
}
