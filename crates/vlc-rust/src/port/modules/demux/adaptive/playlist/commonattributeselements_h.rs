//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/CommonAttributesElements.h`.
//!
//! Copyright © 2011 VideoLAN
//! Upstream author: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::sync::Arc;

use crate::prelude::*;

/// Generic ratio value mirroring `adaptive::Ratio<T>` from `adaptive/tools/Properties.hpp`.
///
/// Defaults to `(0, 0)`, which is treated as unset/invalid by [`Ratio::is_valid`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Ratio<T> {
    num: T,
    den: T,
}

impl<T: Default> Default for Ratio<T> {
    fn default() -> Self {
        Self {
            num: T::default(),
            den: T::default(),
        }
    }
}

impl<T: Copy + Default + PartialEq> Ratio<T> {
    /// Creates a new ratio from numerator (`width`) and denominator (`height`).
    pub fn new(num: T, den: T) -> Self {
        Self { num, den }
    }

    /// Returns `true` when both numerator and denominator are non-zero.
    pub fn is_valid(&self) -> bool {
        let zero = T::default();
        self.num != zero && self.den != zero
    }

    /// Returns the numerator component.
    pub fn num(&self) -> T {
        self.num
    }

    /// Returns the denominator component.
    pub fn den(&self) -> T {
        self.den
    }

    /// Returns the width component (alias for [`Ratio::num`]).
    pub fn width(&self) -> T {
        self.num
    }

    /// Returns the height component (alias for [`Ratio::den`]).
    pub fn height(&self) -> T {
        self.den
    }
}

impl Ratio<u32> {
    /// Const constructor for `Ratio<u32>`.
    pub const fn from_parts(num: u32, den: u32) -> Self {
        Self { num, den }
    }

    /// Converts this ratio into a [`VlcRational`].
    pub const fn to_vlc_rational(self) -> VlcRational {
        VlcRational::new(self.num, self.den)
    }
}

impl From<Ratio<u32>> for VlcRational {
    fn from(value: Ratio<u32>) -> Self {
        value.to_vlc_rational()
    }
}

/// Sample/pixel aspect ratio (`AspectRatio = Ratio<unsigned int>`).
pub type AspectRatio = Ratio<u32>;

/// Frame or audio sample rate (`Rate = Ratio<unsigned int>`).
pub type Rate = Ratio<u32>;

/// Trait representing the virtual interface of `adaptive::playlist::CommonAttributesElements`.
pub trait CommonAttributes {
    fn get_mime_type(&self) -> &str;
    fn get_width(&self) -> i32;
    fn get_height(&self) -> i32;
    fn get_aspect_ratio(&self) -> &AspectRatio;
    fn get_frame_rate(&self) -> &Rate;
    fn get_sample_rate(&self) -> &Rate;
}

/// Common DASH playlist attributes and elements with hierarchical parent inheritance.
///
/// Unset attributes (`""` for MIME type, `-1` for width/height, invalid `Ratio`
/// for aspect/frame/sample rates) transparently fall back to `parent_common_attributes`
/// when a parent element is attached.
#[derive(Debug, Clone, Eq, PartialEq)]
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
        Self::new(None)
    }
}

impl CommonAttributesElements {
    /// Sentinel value for an unset width or height attribute.
    pub const UNSET_DIMENSION: i32 = -1;

    /// Creates a new `CommonAttributesElements` with optional parent inheritance.
    pub fn new(parent_common_attributes: Option<Arc<CommonAttributesElements>>) -> Self {
        Self {
            mime_type: String::new(),
            width: Self::UNSET_DIMENSION,
            height: Self::UNSET_DIMENSION,
            aspect_ratio: AspectRatio::default(),
            frame_rate: Rate::default(),
            sample_rate: Rate::default(),
            parent_common_attributes,
        }
    }

    /// Creates a new `CommonAttributesElements` inheriting unset attributes from `parent`.
    pub fn with_parent(parent: Arc<CommonAttributesElements>) -> Self {
        Self::new(Some(parent))
    }

    /// Returns the attached parent attributes element, if any.
    pub fn parent(&self) -> Option<&Arc<CommonAttributesElements>> {
        self.parent_common_attributes.as_ref()
    }

    /// Replaces or clears the parent attributes element used for fallback lookups.
    pub fn set_parent(&mut self, parent: Option<Arc<CommonAttributesElements>>) {
        self.parent_common_attributes = parent;
    }

    /// Returns the MIME type, falling back to the parent chain when empty.
    pub fn get_mime_type(&self) -> &str {
        if !self.mime_type.is_empty() {
            &self.mime_type
        } else if let Some(parent) = &self.parent_common_attributes {
            parent.get_mime_type()
        } else {
            &self.mime_type
        }
    }

    /// Sets the MIME type attribute.
    pub fn set_mime_type(&mut self, mime_type: impl Into<String>) {
        self.mime_type = mime_type.into();
    }

    /// Returns the width in pixels, or `-1` if unset across the inheritance chain.
    pub fn get_width(&self) -> i32 {
        if self.width != Self::UNSET_DIMENSION {
            self.width
        } else if let Some(parent) = &self.parent_common_attributes {
            parent.get_width()
        } else {
            self.width
        }
    }

    /// Sets the width in pixels. Non-positive values are ignored, matching upstream VLC.
    pub fn set_width(&mut self, width: i32) {
        if width > 0 {
            self.width = width;
        }
    }

    /// Returns the height in pixels, or `-1` if unset across the inheritance chain.
    pub fn get_height(&self) -> i32 {
        if self.height != Self::UNSET_DIMENSION {
            self.height
        } else if let Some(parent) = &self.parent_common_attributes {
            parent.get_height()
        } else {
            self.height
        }
    }

    /// Sets the height in pixels. Non-positive values are ignored, matching upstream VLC.
    pub fn set_height(&mut self, height: i32) {
        if height > 0 {
            self.height = height;
        }
    }

    /// Returns the aspect ratio, falling back to the parent chain when invalid.
    pub fn get_aspect_ratio(&self) -> &AspectRatio {
        if self.aspect_ratio.is_valid() {
            &self.aspect_ratio
        } else if let Some(parent) = &self.parent_common_attributes {
            parent.get_aspect_ratio()
        } else {
            &self.aspect_ratio
        }
    }

    /// Sets the aspect ratio attribute.
    pub fn set_aspect_ratio(&mut self, aspect_ratio: AspectRatio) {
        self.aspect_ratio = aspect_ratio;
    }

    /// Returns the frame rate, falling back to the parent chain when invalid.
    pub fn get_frame_rate(&self) -> &Rate {
        if self.frame_rate.is_valid() {
            &self.frame_rate
        } else if let Some(parent) = &self.parent_common_attributes {
            parent.get_frame_rate()
        } else {
            &self.frame_rate
        }
    }

    /// Sets the frame rate attribute.
    pub fn set_frame_rate(&mut self, frame_rate: Rate) {
        self.frame_rate = frame_rate;
    }

    /// Returns the audio sample rate, falling back to the parent chain when invalid.
    pub fn get_sample_rate(&self) -> &Rate {
        if self.sample_rate.is_valid() {
            &self.sample_rate
        } else if let Some(parent) = &self.parent_common_attributes {
            parent.get_sample_rate()
        } else {
            &self.sample_rate
        }
    }

    /// Sets the audio sample rate attribute.
    pub fn set_sample_rate(&mut self, sample_rate: Rate) {
        self.sample_rate = sample_rate;
    }
}

impl CommonAttributes for CommonAttributesElements {
    fn get_mime_type(&self) -> &str {
        CommonAttributesElements::get_mime_type(self)
    }

    fn get_width(&self) -> i32 {
        CommonAttributesElements::get_width(self)
    }

    fn get_height(&self) -> i32 {
        CommonAttributesElements::get_height(self)
    }

    fn get_aspect_ratio(&self) -> &AspectRatio {
        CommonAttributesElements::get_aspect_ratio(self)
    }

    fn get_frame_rate(&self) -> &Rate {
        CommonAttributesElements::get_frame_rate(self)
    }

    fn get_sample_rate(&self) -> &Rate {
        CommonAttributesElements::get_sample_rate(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_ratio_validity() {
        let attrs = CommonAttributesElements::default();
        assert_eq!(attrs.get_mime_type(), "");
        assert_eq!(attrs.get_width(), -1);
        assert_eq!(attrs.get_height(), -1);
        assert!(!attrs.get_aspect_ratio().is_valid());
        assert!(!attrs.get_frame_rate().is_valid());
        assert!(!attrs.get_sample_rate().is_valid());

        let r_zero_den = AspectRatio::new(16, 0);
        assert!(!r_zero_den.is_valid());
        let r_valid = AspectRatio::new(16, 9);
        assert!(r_valid.is_valid());
        assert_eq!(r_valid.width(), 16);
        assert_eq!(r_valid.height(), 9);
        assert_eq!(r_valid.to_vlc_rational(), VlcRational::new(16, 9));
    }

    #[test]
    fn non_positive_dimensions_are_ignored() {
        let mut attrs = CommonAttributesElements::default();
        attrs.set_width(0);
        attrs.set_width(-480);
        attrs.set_height(0);
        attrs.set_height(-10);
        assert_eq!(attrs.get_width(), -1);
        assert_eq!(attrs.get_height(), -1);

        attrs.set_width(1920);
        attrs.set_height(1080);
        assert_eq!(attrs.get_width(), 1920);
        assert_eq!(attrs.get_height(), 1080);

        // Subsequent non-positive writes keep the previously valid dimension.
        attrs.set_width(-1);
        attrs.set_height(0);
        assert_eq!(attrs.get_width(), 1920);
        assert_eq!(attrs.get_height(), 1080);
    }

    #[test]
    fn parent_inheritance_and_child_overrides() {
        let mut root = CommonAttributesElements::default();
        root.set_mime_type("video/mp4");
        root.set_width(1280);
        root.set_height(720);
        root.set_aspect_ratio(AspectRatio::new(16, 9));
        root.set_frame_rate(Rate::new(30000, 1001));
        root.set_sample_rate(Rate::new(48000, 1));

        let mid = Arc::new(CommonAttributesElements::with_parent(Arc::new(root)));
        let mut leaf = CommonAttributesElements::with_parent(Arc::clone(&mid));

        // Unset leaf inherits all values across multi-level parent chain.
        assert_eq!(leaf.get_mime_type(), "video/mp4");
        assert_eq!(leaf.get_width(), 1280);
        assert_eq!(leaf.get_height(), 720);
        assert_eq!(*leaf.get_aspect_ratio(), AspectRatio::new(16, 9));
        assert_eq!(*leaf.get_frame_rate(), Rate::new(30000, 1001));
        assert_eq!(*leaf.get_sample_rate(), Rate::new(48000, 1));

        // Child overrides apply locally without affecting parent defaults.
        leaf.set_mime_type("video/webm");
        leaf.set_width(1920);
        leaf.set_frame_rate(Rate::new(60, 1));

        assert_eq!(leaf.get_mime_type(), "video/webm");
        assert_eq!(leaf.get_width(), 1920);
        assert_eq!(leaf.get_height(), 720);
        assert_eq!(*leaf.get_frame_rate(), Rate::new(60, 1));
        assert_eq!(mid.get_mime_type(), "video/mp4");
        assert_eq!(mid.get_width(), 1280);
    }
}
