//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/CommonAttributesElements.cpp`.
//!
//! Defines the common attributes and elements shared by adaptive streaming
//! playlist nodes (e.g., DASH `Period`, `AdaptationSet`, `Representation`),
//! supporting hierarchical fallback to a parent `CommonAttributesElements`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/CommonAttributesElements.cpp`
//!   (with declarations from `CommonAttributesElements.h` and `tools/Properties.hpp`)
//! - Copyright (C) 2011, 2014 VideoLAN and VLC Authors
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Rational ratio helper mirroring `adaptive::Ratio<T>` from `tools/Properties.hpp`.
///
/// Unlike [`VlcRational`] (whose default denominator is `1`), `Ratio` defaults
/// to `0 / 0` and is considered valid only when both numerator and denominator
/// are non-zero.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Ratio<T = u32> {
    m_num: T,
    m_den: T,
}

impl<T: Copy> Ratio<T> {
    /// Creates a new `Ratio` with the given numerator and denominator.
    pub const fn new(num: T, den: T) -> Self {
        Self {
            m_num: num,
            m_den: den,
        }
    }

    /// Returns the numerator.
    pub const fn num(&self) -> T {
        self.m_num
    }

    /// Returns the denominator.
    pub const fn den(&self) -> T {
        self.m_den
    }

    /// Returns the width component (alias for [`Self::num`]).
    pub const fn width(&self) -> T {
        self.m_num
    }

    /// Returns the height component (alias for [`Self::den`]).
    pub const fn height(&self) -> T {
        self.m_den
    }
}

impl<T: Default + PartialEq> Ratio<T> {
    /// Returns `true` when both numerator and denominator are non-zero.
    pub fn is_valid(&self) -> bool {
        let zero = T::default();
        self.m_num != zero && self.m_den != zero
    }
}

impl From<Ratio<u32>> for VlcRational {
    fn from(r: Ratio<u32>) -> Self {
        VlcRational::new(r.num(), r.den())
    }
}

/// Sample or display aspect ratio (`AspectRatio = Ratio<unsigned int>`).
pub type AspectRatio = Ratio<u32>;

/// Frame rate or audio sample rate (`Rate = Ratio<unsigned int>`).
pub type Rate = Ratio<u32>;

/// Common attributes and elements shared across adaptive playlist entities.
///
/// Each attribute resolves to the local value when explicitly set/valid, and
/// otherwise delegates recursively to `parent_common_attributes` if present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonAttributesElements {
    mime_type: String,
    width: i32,
    height: i32,
    aspect_ratio: AspectRatio,
    frame_rate: Rate,
    sample_rate: Rate,
    parent_common_attributes: Option<Arc<CommonAttributesElements>>,
}

impl Default for CommonAttributesElements {
    fn default() -> Self {
        Self::new()
    }
}

impl CommonAttributesElements {
    /// Constructs a standalone `CommonAttributesElements` with unset (`-1` / empty / invalid) values.
    pub fn new() -> Self {
        Self {
            mime_type: String::new(),
            width: -1,
            height: -1,
            aspect_ratio: AspectRatio::default(),
            frame_rate: Rate::default(),
            sample_rate: Rate::default(),
            parent_common_attributes: None,
        }
    }

    /// Constructs a `CommonAttributesElements` inheriting unset values from `parent`.
    pub fn with_parent(parent: Arc<CommonAttributesElements>) -> Self {
        let mut elem = Self::new();
        elem.parent_common_attributes = Some(parent);
        elem
    }

    /// Updates or clears the parent `CommonAttributesElements` reference.
    pub fn set_parent(&mut self, parent: Option<Arc<CommonAttributesElements>>) {
        self.parent_common_attributes = parent;
    }

    /// Returns the parent `CommonAttributesElements`, if any.
    pub fn parent(&self) -> Option<&Arc<CommonAttributesElements>> {
        self.parent_common_attributes.as_ref()
    }

    /// Returns the MIME type, falling back to the parent if locally empty.
    pub fn get_mime_type(&self) -> &str {
        if !self.mime_type.is_empty() {
            return &self.mime_type;
        }
        if let Some(ref parent) = self.parent_common_attributes {
            return parent.get_mime_type();
        }
        &self.mime_type
    }

    /// Sets the local MIME type.
    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    /// Returns the width in pixels, or `-1` if unset on both self and ancestors.
    pub fn get_width(&self) -> i32 {
        if self.width != -1 {
            return self.width;
        }
        if let Some(ref parent) = self.parent_common_attributes {
            return parent.get_width();
        }
        self.width
    }

    /// Sets the width in pixels; values `<= 0` are ignored.
    pub fn set_width(&mut self, width: i32) {
        if width > 0 {
            self.width = width;
        }
    }

    /// Returns the height in pixels, or `-1` if unset on both self and ancestors.
    pub fn get_height(&self) -> i32 {
        if self.height != -1 {
            return self.height;
        }
        if let Some(ref parent) = self.parent_common_attributes {
            return parent.get_height();
        }
        self.height
    }

    /// Sets the height in pixels; values `<= 0` are ignored.
    pub fn set_height(&mut self, height: i32) {
        if height > 0 {
            self.height = height;
        }
    }

    /// Sets the aspect ratio.
    pub fn set_aspect_ratio(&mut self, r: AspectRatio) {
        self.aspect_ratio = r;
    }

    /// Returns the aspect ratio, falling back to the parent if locally invalid.
    pub fn get_aspect_ratio(&self) -> &AspectRatio {
        if self.aspect_ratio.is_valid() {
            return &self.aspect_ratio;
        }
        if let Some(ref parent) = self.parent_common_attributes {
            return parent.get_aspect_ratio();
        }
        &self.aspect_ratio
    }

    /// Returns the frame rate, falling back to the parent if locally invalid.
    pub fn get_frame_rate(&self) -> &Rate {
        if self.frame_rate.is_valid() {
            return &self.frame_rate;
        }
        if let Some(ref parent) = self.parent_common_attributes {
            return parent.get_frame_rate();
        }
        &self.frame_rate
    }

    /// Sets the frame rate.
    pub fn set_frame_rate(&mut self, r: Rate) {
        self.frame_rate = r;
    }

    /// Returns the sample rate, falling back to the parent if locally invalid.
    pub fn get_sample_rate(&self) -> &Rate {
        if self.sample_rate.is_valid() {
            return &self.sample_rate;
        }
        if let Some(ref parent) = self.parent_common_attributes {
            return parent.get_sample_rate();
        }
        &self.sample_rate
    }

    /// Sets the sample rate.
    pub fn set_sample_rate(&mut self, r: Rate) {
        self.sample_rate = r;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_non_positive_dimensions() {
        let mut attrs = CommonAttributesElements::new();
        assert_eq!(attrs.get_mime_type(), "");
        assert_eq!(attrs.get_width(), -1);
        assert_eq!(attrs.get_height(), -1);
        assert!(!attrs.get_aspect_ratio().is_valid());
        assert!(!attrs.get_frame_rate().is_valid());
        assert!(!attrs.get_sample_rate().is_valid());

        attrs.set_width(0);
        attrs.set_width(-100);
        attrs.set_height(0);
        attrs.set_height(-50);
        assert_eq!(attrs.get_width(), -1);
        assert_eq!(attrs.get_height(), -1);

        attrs.set_width(1920);
        attrs.set_height(1080);
        assert_eq!(attrs.get_width(), 1920);
        assert_eq!(attrs.get_height(), 1080);
    }

    #[test]
    fn parent_inheritance_and_child_override() {
        let mut grandparent = CommonAttributesElements::new();
        grandparent.set_mime_type("video/mp4");
        grandparent.set_width(1280);
        grandparent.set_height(720);
        grandparent.set_aspect_ratio(AspectRatio::new(16, 9));
        grandparent.set_frame_rate(Rate::new(30000, 1001));
        grandparent.set_sample_rate(Rate::new(48000, 1));

        let mut parent = CommonAttributesElements::with_parent(Arc::new(grandparent));
        parent.set_width(1920);

        let mut child = CommonAttributesElements::with_parent(Arc::new(parent));
        child.set_height(1080);
        child.set_frame_rate(Rate::new(60, 1));

        assert_eq!(child.get_mime_type(), "video/mp4");
        assert_eq!(child.get_width(), 1920);
        assert_eq!(child.get_height(), 1080);
        assert_eq!(child.get_aspect_ratio(), &AspectRatio::new(16, 9));
        assert_eq!(child.get_frame_rate(), &Rate::new(60, 1));
        assert_eq!(child.get_sample_rate(), &Rate::new(48000, 1));
    }

    #[test]
    fn ratio_validity_and_rational_conversion() {
        let empty = AspectRatio::default();
        assert!(!empty.is_valid());
        assert!(!AspectRatio::new(16, 0).is_valid());
        assert!(!AspectRatio::new(0, 9).is_valid());

        let sar = AspectRatio::new(4, 3);
        assert!(sar.is_valid());
        assert_eq!(sar.num(), 4);
        assert_eq!(sar.den(), 3);
        assert_eq!(sar.width(), 4);
        assert_eq!(sar.height(), 3);

        let vlc_rat: VlcRational = sar.into();
        assert_eq!(vlc_rat, VlcRational::new(4, 3));
    }
}
