//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/VLCLibraryContainerArtworkView.m`
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under GPL-2.0-or-later (and compatible LGPL-2.1-or-later VLC core provenance).

#[allow(unused_imports)]
use crate::prelude::*;

/// AppKit sentinel value (`NSViewNoIntrinsicMetric = -1.0`) indicating that a
/// view has no intrinsic size constraint along an axis.
pub const NS_VIEW_NO_INTRINSIC_METRIC: f64 = -1.0;

/// Two-dimensional size mirroring AppKit's `NSSize` (`CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Constructs an `NsSize` from `width` and `height` (mirroring `NSMakeSize`).
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns an `NsSize` where both dimensions use `NS_VIEW_NO_INTRINSIC_METRIC`.
    pub const fn no_intrinsic() -> Self {
        Self {
            width: NS_VIEW_NO_INTRINSIC_METRIC,
            height: NS_VIEW_NO_INTRINSIC_METRIC,
        }
    }

    /// Returns `true` if `width` defines a concrete intrinsic metric.
    pub fn has_intrinsic_width(self) -> bool {
        self.width != NS_VIEW_NO_INTRINSIC_METRIC
    }

    /// Returns `true` if `height` defines a concrete intrinsic metric.
    pub fn has_intrinsic_height(self) -> bool {
        self.height != NS_VIEW_NO_INTRINSIC_METRIC
    }
}

/// Pure-Rust representation of `VLCLibraryContainerArtworkView` (subclass of `VLCImageView`).
///
/// Defers sizing to adjacent text and controls by reporting no intrinsic content
/// metric on either axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcLibraryContainerArtworkView;

impl VlcLibraryContainerArtworkView {
    /// Creates a new `VlcLibraryContainerArtworkView` instance.
    pub const fn new() -> Self {
        Self
    }

    /// Mirrors `-[VLCLibraryContainerArtworkView intrinsicContentSize]`.
    ///
    /// The adjacent text and controls determine the artwork size.
    pub const fn intrinsic_content_size(&self) -> NsSize {
        NsSize::new(NS_VIEW_NO_INTRINSIC_METRIC, NS_VIEW_NO_INTRINSIC_METRIC)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intrinsic_content_size_uses_no_intrinsic_metric() {
        let view = VlcLibraryContainerArtworkView::new();
        let size = view.intrinsic_content_size();
        assert_eq!(size.width, NS_VIEW_NO_INTRINSIC_METRIC);
        assert_eq!(size.height, NS_VIEW_NO_INTRINSIC_METRIC);
        assert_eq!(size, NsSize::no_intrinsic());
        assert!(!size.has_intrinsic_width());
        assert!(!size.has_intrinsic_height());
    }

    #[test]
    fn ns_size_construction_and_helpers() {
        let explicit = NsSize::new(256.0, 144.0);
        assert_eq!(explicit.width, 256.0);
        assert_eq!(explicit.height, 144.0);
        assert!(explicit.has_intrinsic_width());
        assert!(explicit.has_intrinsic_height());

        let zero = NsSize::default();
        assert_eq!(zero, NsSize::new(0.0, 0.0));
        assert!(zero.has_intrinsic_width());
        assert!(zero.has_intrinsic_height());
    }

    #[test]
    fn default_and_new_equivalence() {
        let a = VlcLibraryContainerArtworkView::new();
        let b = VlcLibraryContainerArtworkView::default();
        assert_eq!(a, b);
        assert_eq!(a.intrinsic_content_size(), b.intrinsic_content_size());
    }
}
