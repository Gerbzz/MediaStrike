//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCMediaSourceDeviceCollectionViewItem.h`
//! from `videolan/vlc`.
//!
//! Upstream header:
//! - File: `modules/gui/macosx/library/media-source/VLCMediaSourceDeviceCollectionViewItem.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne
//! - Provenance / License: GPL-2.0-or-later (within the `vlc-rust` LGPL-2.1-or-later /
//!   GPL-2.0-or-later MediaStrike port).
//!
//! Declares the reusable macOS collection view cell identifier and the
//! `VLCMediaSourceDeviceCollectionViewItem` interface (`NSCollectionViewItem`
//! subclass) exposing `titleTextField` and `mediaImageView` outlets.

use crate::prelude::*;

/// Collection view cell reuse identifier (`VLCMediaSourceDeviceCellIdentifier`).
pub const VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER: &str = "VLCMediaSourceDeviceCellIdentifier";

/// Content gravity modes mirroring `VLCImageView` layout behavior.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcImageViewContentGravity {
    #[default]
    Center,
    Resize,
    ResizeAspect,
    ResizeAspectFill,
}

/// Pure-Rust image payload backing `VlcImageView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcImageData {
    pub width: u32,
    pub height: u32,
    pub fourcc: VlcFourcc,
    pub bytes: Vec<u8>,
}

impl VlcImageData {
    /// Creates a new image payload buffer with explicit dimensions and pixel format.
    pub fn new(width: u32, height: u32, fourcc: VlcFourcc, bytes: Vec<u8>) -> Self {
        Self {
            width,
            height,
            fourcc,
            bytes,
        }
    }
}

/// Pure-Rust model of `@class VLCImageView` (`views/VLCImageView.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcImageView {
    pub image: Option<VlcImageData>,
    pub crops_images_to_rounded_corners: bool,
    pub content_gravity: VlcImageViewContentGravity,
}

impl VlcImageView {
    /// Creates an empty `VlcImageView` with default center gravity.
    pub fn new() -> Self {
        Self::default()
    }

    /// Assigns or clears the displayed image.
    pub fn set_image(&mut self, image: Option<VlcImageData>) {
        self.image = image;
    }

    /// Clears the displayed image.
    pub fn clear(&mut self) {
        self.image = None;
    }

    /// Returns `true` if an image is currently assigned.
    pub fn has_image(&self) -> bool {
        self.image.is_some()
    }
}

/// Pure-Rust model of an `NSTextField` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub placeholder_string: Option<String>,
    pub is_editable: bool,
    pub is_selectable: bool,
}

impl NsTextField {
    /// Creates an empty, non-editable label text field.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a label text field initialized with `text`.
    pub fn with_text(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            ..Self::default()
        }
    }

    /// Sets the displayed text value.
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Clears the displayed text value.
    pub fn clear(&mut self) {
        self.string_value.clear();
    }
}

/// Pure-Rust port of `VLCMediaSourceDeviceCollectionViewItem : NSCollectionViewItem`.
///
/// Mirrors the two `IBOutlet` properties from the upstream Objective-C header:
/// - `titleTextField` (`NSTextField *`)
/// - `mediaImageView` (`VLCImageView *`)
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaSourceDeviceCollectionViewItem {
    pub title_text_field: Option<NsTextField>,
    pub media_image_view: Option<VlcImageView>,
    pub view_loaded: bool,
    pub selected: bool,
}

impl Default for VlcMediaSourceDeviceCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaSourceDeviceCollectionViewItem {
    /// Creates a collection view item with default connected outlets.
    pub fn new() -> Self {
        Self {
            title_text_field: Some(NsTextField::new()),
            media_image_view: Some(VlcImageView::new()),
            view_loaded: false,
            selected: false,
        }
    }

    /// Creates a collection view item with unconnected (`None`) weak outlets,
    /// matching pre-nib-awakening state.
    pub fn unbound() -> Self {
        Self {
            title_text_field: None,
            media_image_view: None,
            view_loaded: false,
            selected: false,
        }
    }

    /// Returns the collection view cell reuse identifier.
    pub const fn cell_identifier() -> &'static str {
        VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER
    }

    /// Connects both interface outlets to this collection view item.
    pub fn bind_outlets(&mut self, title_text_field: NsTextField, media_image_view: VlcImageView) {
        self.title_text_field = Some(title_text_field);
        self.media_image_view = Some(media_image_view);
    }

    /// Applies initial view configuration upon load (`viewDidLoad`), enabling
    /// rounded-corner cropping and centered gravity on `mediaImageView`.
    pub fn view_did_load(&mut self) -> VlcResult<()> {
        let image_view = self.media_image_view.as_mut().ok_or(VlcError::NoObj)?;
        image_view.crops_images_to_rounded_corners = true;
        image_view.content_gravity = VlcImageViewContentGravity::Center;
        self.view_loaded = true;
        Ok(())
    }

    /// Resets transient item state before cell reuse (`prepareForReuse`).
    pub fn prepare_for_reuse(&mut self) {
        if let Some(image_view) = self.media_image_view.as_mut() {
            image_view.clear();
        }
        if let Some(title_field) = self.title_text_field.as_mut() {
            title_field.clear();
        }
        self.selected = false;
    }

    /// Updates `titleTextField` with a new device title.
    pub fn set_title(&mut self, title: impl Into<String>) -> VlcResult<()> {
        let title_field = self.title_text_field.as_mut().ok_or(VlcError::NoObj)?;
        title_field.set_string_value(title);
        Ok(())
    }

    /// Returns the current device title from `titleTextField`, if connected.
    pub fn title(&self) -> Option<&str> {
        self.title_text_field
            .as_ref()
            .map(|field| field.string_value.as_str())
    }

    /// Updates or clears the image shown in `mediaImageView`.
    pub fn set_media_image(&mut self, image: Option<VlcImageData>) -> VlcResult<()> {
        let image_view = self.media_image_view.as_mut().ok_or(VlcError::NoObj)?;
        image_view.set_image(image);
        Ok(())
    }

    /// Populates the item's title outlet from `VlcMeta` (using the `"title"` key).
    pub fn configure_from_meta(&mut self, meta: &VlcMeta) -> VlcResult<()> {
        let title = meta.get("title").unwrap_or_default();
        self.set_title(title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_identifier_matches_upstream_constant() {
        assert_eq!(
            VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER,
            "VLCMediaSourceDeviceCellIdentifier"
        );
        assert_eq!(
            VlcMediaSourceDeviceCollectionViewItem::cell_identifier(),
            VLC_MEDIA_SOURCE_DEVICE_CELL_IDENTIFIER
        );
    }

    #[test]
    fn view_did_load_configures_media_image_view() {
        let mut item = VlcMediaSourceDeviceCollectionViewItem::new();
        assert!(!item.view_loaded);

        item.view_did_load().expect("connected outlets should load");

        assert!(item.view_loaded);
        let image_view = item.media_image_view.as_ref().expect("image view exists");
        assert!(image_view.crops_images_to_rounded_corners);
        assert_eq!(
            image_view.content_gravity,
            VlcImageViewContentGravity::Center
        );
    }

    #[test]
    fn prepare_for_reuse_clears_image_title_and_selection() {
        let mut item = VlcMediaSourceDeviceCollectionViewItem::new();
        item.view_did_load().expect("view_did_load should succeed");

        let mut meta = VlcMeta::new();
        meta.set("title", "USB Media Drive");
        item.configure_from_meta(&meta).expect("title should update");

        let img = VlcImageData::new(2, 2, VlcFourcc::from_bytes(*b"RGBA"), vec![255; 16]);
        item.set_media_image(Some(img))
            .expect("image should attach");
        item.selected = true;

        assert_eq!(item.title(), Some("USB Media Drive"));
        assert!(
            item.media_image_view
                .as_ref()
                .is_some_and(VlcImageView::has_image)
        );

        item.prepare_for_reuse();

        assert_eq!(item.title(), Some(""));
        assert!(
            item.media_image_view
                .as_ref()
                .is_some_and(|v| !v.has_image())
        );
        assert!(!item.selected);
    }

    #[test]
    fn unbound_outlets_fail_until_bound() {
        let mut item = VlcMediaSourceDeviceCollectionViewItem::unbound();
        assert_eq!(item.title(), None);
        assert_eq!(item.view_did_load(), Err(VlcError::NoObj));
        assert_eq!(item.set_title("NAS"), Err(VlcError::NoObj));
        assert_eq!(item.set_media_image(None), Err(VlcError::NoObj));

        item.bind_outlets(NsTextField::with_text("NAS"), VlcImageView::new());
        assert!(item.view_did_load().is_ok());
        assert_eq!(item.title(), Some("NAS"));
    }
}
