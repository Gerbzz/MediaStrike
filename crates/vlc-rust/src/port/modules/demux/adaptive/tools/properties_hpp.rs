//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Properties.hpp`.
//!
//! Copyright (C) 2014 - VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Generic ratio pair representing either a rational value (`num`/`den`)
/// or dimensions (`width`/`height`), ported from `Ratio<T>` in
/// `modules/demux/adaptive/tools/Properties.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Ratio<T> {
    m_num: T,
    m_den: T,
}

impl<T: Default> Default for Ratio<T> {
    /// Constructs an invalid zeroed ratio (`m_num = 0, m_den = 0`), matching `Ratio()`.
    fn default() -> Self {
        Self {
            m_num: T::default(),
            m_den: T::default(),
        }
    }
}

impl<T> Ratio<T> {
    /// Constructs a ratio from numerator/width `n` and denominator/height `d`.
    pub const fn new(n: T, d: T) -> Self {
        Self { m_num: n, m_den: d }
    }

    /// Returns `true` when both components are non-zero (`m_num && m_den`).
    pub fn is_valid(&self) -> bool
    where
        T: Default + PartialEq,
    {
        let zero = T::default();
        self.m_num != zero && self.m_den != zero
    }
}

impl<T: Copy> Ratio<T> {
    /// Returns the numerator component (`num()`).
    pub const fn num(&self) -> T {
        self.m_num
    }

    /// Returns the denominator component (`den()`).
    pub const fn den(&self) -> T {
        self.m_den
    }

    /// Returns the width alias for the numerator component (`width()`).
    pub const fn width(&self) -> T {
        self.m_num
    }

    /// Returns the height alias for the denominator component (`height()`).
    pub const fn height(&self) -> T {
        self.m_den
    }
}

impl From<VlcRational> for Ratio<u32> {
    fn from(r: VlcRational) -> Self {
        Self::new(r.num, r.den)
    }
}

impl From<Ratio<u32>> for VlcRational {
    fn from(r: Ratio<u32>) -> Self {
        Self::new(r.num(), r.den())
    }
}

/// Display/pixel aspect ratio (`using AspectRatio = Ratio<unsigned int>`).
pub type AspectRatio = Ratio<u32>;

/// Media rate ratio (`using Rate = Ratio<unsigned int>`).
pub type Rate = Ratio<u32>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ratio_is_zero_and_invalid() {
        let ar = AspectRatio::default();
        assert_eq!(ar.num(), 0);
        assert_eq!(ar.den(), 0);
        assert_eq!(ar.width(), 0);
        assert_eq!(ar.height(), 0);
        assert!(!ar.is_valid());
    }

    #[test]
    fn validity_requires_both_components_nonzero() {
        assert!(!Rate::new(0, 1000).is_valid());
        assert!(!Rate::new(30000, 0).is_valid());
        assert!(!Rate::new(0, 0).is_valid());

        let valid = Rate::new(30000, 1001);
        assert!(valid.is_valid());
        assert_eq!(valid.num(), 30000);
        assert_eq!(valid.den(), 1001);
    }

    #[test]
    fn dimension_aliases_and_rational_conversions() {
        let ar = AspectRatio::new(1920, 1080);
        assert_eq!(ar.width(), 1920);
        assert_eq!(ar.height(), 1080);
        assert_eq!(ar.num(), ar.width());
        assert_eq!(ar.den(), ar.height());

        let vlc_rat: VlcRational = ar.into();
        assert_eq!(vlc_rat, VlcRational::new(1920, 1080));
        assert_eq!(AspectRatio::from(vlc_rat), ar);
    }
}
