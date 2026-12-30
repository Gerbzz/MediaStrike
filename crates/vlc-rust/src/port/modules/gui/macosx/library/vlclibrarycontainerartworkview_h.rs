//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryContainerArtworkView.h`.
//!
//! Upstream `videolan/vlc` provenance:
//! - Path: `modules/gui/macosx/library/VLCLibraryContainerArtworkView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream GPLv2+ / LGPLv2.1+ headers)
//!
//! Declares `VLCLibraryContainerArtworkView`, a subclass of `VLCImageView` used
//! in the macOS library UI for container artwork whose layout size is driven by
//! adjacent text and controls rather than an intrinsic image metric.

use crate::prelude::*;

/// AppKit `NSViewNoIntrinsicMetric` sentinel (`-1.0`), indicating no intrinsic
/// size constraint along an axis.
pub const NS_VIEW_NO_INTRINSIC_METRIC: f64 = -1.0;

/// Two-dimensional layout size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl Default for NsSize {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
        }
    }
}

impl NsSize {
    /// Creates a new `NsSize` from width and height.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns a size where neither dimension defines an intrinsic metric.
    pub const fn no_intrinsic_metric() -> Self {
        Self {
            width: NS_VIEW_NO_INTRINSIC_METRIC,
            height: NS_VIEW_NO_INTRINSIC_METRIC,
        }
    }
}

/// Content gravity options inherited from `VLCImageView` (`VLCImageViewContentGravity`).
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

/// Behavioral contract inherited from `VLCImageView`.
pub trait VlcImageViewInterface {
    fn content_gravity(&self) -> VlcImageViewContentGravity;
    fn set_content_gravity(&mut self, gravity: VlcImageViewContentGravity);

    fn crops_images_to_rounded_corners(&self) -> bool;
    fn set_crops_images_to_rounded_corners(&mut self, crops: bool);

    fn circular_artwork(&self) -> bool;
    fn set_circular_artwork(&mut self, circular: bool);

    fn set_image_url(
        &mut self,
        url: &str,
        placeholder_image: Option<&str>,
    ) -> VlcResult<()>;
}

/// Pure-Rust representation of `@interface VLCLibraryContainerArtworkView : VLCImageView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCLibraryContainerArtworkView {
    pub content_gravity: VlcImageViewContentGravity,
    pub crops_images_to_rounded_corners: bool,
    pub circular_artwork: bool,
    pub image_url: Option<String>,
    pub placeholder_image: Option<String>,
}

impl VLCLibraryContainerArtworkView {
    /// Creates a new `VLCLibraryContainerArtworkView` with default `VLCImageView` properties.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the intrinsic content size (`NSViewNoIntrinsicMetric` on both axes,
    /// since adjacent text and controls determine the artwork size).
    pub const fn intrinsic_content_size(&self) -> NsSize {
        NsSize::no_intrinsic_metric()
    }

    /// Clears the currently assigned image URL and placeholder image identifier.
    pub fn clear_image(&mut self) {
        self.image_url = None;
        self.placeholder_image = None;
    }

    /// Returns the currently configured image URL, if any.
    pub fn image_url(&self) -> Option<&str> {
        self.image_url.as_deref()
    }

    /// Returns the currently configured placeholder image name/identifier, if any.
    pub fn placeholder_image(&self) -> Option<&str> {
        self.placeholder_image.as_deref()
    }
}

impl VlcImageViewInterface for VLCLibraryContainerArtworkView {
    fn content_gravity(&self) -> VlcImageViewContentGravity {
        self.content_gravity
    }

    fn set_content_gravity(&mut self, gravity: VlcImageViewContentGravity) {
        self.content_gravity = gravity;
    }

    fn crops_images_to_rounded_corners(&self) -> bool {
        self.crops_images_to_rounded_corners
    }

    fn set_crops_images_to_rounded_corners(&mut self, crops: bool) {
        self.crops_images_to_rounded_corners = crops;
    }

    fn circular_artwork(&self) -> bool {
        self.circular_artwork
    }

    fn set_circular_artwork(&mut self, circular: bool) {
        self.circular_artwork = circular;
    }

    fn set_image_url(
        &mut self,
        url: &str,
        placeholder_image: Option<&str>,
    ) -> VlcResult<()> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                "VLCLibraryContainerArtworkView image URL must not be empty".to_string(),
            ));
        }
        self.image_url = Some(trimmed.to_string());
        self.placeholder_image = placeholder_image.map(ToOwned::to_owned);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_and_intrinsic_content_size() {
        let view = VLCLibraryContainerArtworkView::new();
        assert_eq!(view.content_gravity(), VlcImageViewContentGravity::Center);
        assert!(!view.crops_images_to_rounded_corners());
        assert!(!view.circular_artwork());
        assert_eq!(view.image_url(), None);
        assert_eq!(view.placeholder_image(), None);

        let intrinsic = view.intrinsic_content_size();
        assert_eq!(intrinsic.width, NS_VIEW_NO_INTRINSIC_METRIC);
        assert_eq!(intrinsic.height, NS_VIEW_NO_INTRINSIC_METRIC);
    }

    #[test]
    fn set_image_url_updates_and_validates() {
        let mut view = VLCLibraryContainerArtworkView::new();
        view.set_image_url("file:///tmp/cover.jpg", Some("album-placeholder"))
            .expect("valid URL should succeed");

        assert_eq!(view.image_url(), Some("file:///tmp/cover.jpg"));
        assert_eq!(view.placeholder_image(), Some("album-placeholder"));

        let err = view
            .set_image_url("   ", None)
            .expect_err("empty URL must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(view.image_url(), Some("file:///tmp/cover.jpg"));

        view.clear_image();
        assert_eq!(view.image_url(), None);
        assert_eq!(view.placeholder_image(), None);
    }

    #[test]
    fn inherited_vlc_image_view_interface_properties() {
        let mut view = VLCLibraryContainerArtworkView::new();
        let iface: &mut dyn VlcImageViewInterface = &mut view;

        iface.set_content_gravity(VlcImageViewContentGravity::ResizeAspectFill);
        iface.set_crops_images_to_rounded_corners(true);
        iface.set_circular_artwork(true);

        assert_eq!(
            iface.content_gravity(),
            VlcImageViewContentGravity::ResizeAspectFill
        );
        assert!(iface.crops_images_to_rounded_corners());
        assert!(iface.circular_artwork());
    }
}
