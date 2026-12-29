//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/Representationselectors.cpp`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2014 - VideoLAN and VLC authors
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Adaptive playlist representation descriptor mirroring the fields of
/// `adaptive::playlist::BaseRepresentation` used by `RepresentationSelector`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseRepresentation {
    width: i32,
    height: i32,
    bandwidth: u64,
}

impl BaseRepresentation {
    /// Creates a representation with explicit video dimensions and bandwidth (bps).
    pub const fn new(width: i32, height: i32, bandwidth: u64) -> Self {
        Self {
            width,
            height,
            bandwidth,
        }
    }

    /// Creates a representation with zeroed dimensions and the given bandwidth (bps).
    pub const fn with_bandwidth(bandwidth: u64) -> Self {
        Self {
            width: 0,
            height: 0,
            bandwidth,
        }
    }

    /// Returns the representation width in pixels (`CommonAttributesElements::getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Sets the representation width in pixels.
    pub fn set_width(&mut self, width: i32) {
        self.width = width;
    }

    /// Returns the representation height in pixels (`CommonAttributesElements::getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Sets the representation height in pixels.
    pub fn set_height(&mut self, height: i32) {
        self.height = height;
    }

    /// Returns the required bitrate in bits per second (`BaseRepresentation::getBandwidth`).
    pub const fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Sets the required bitrate in bits per second.
    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    /// Strict-weak-ordering bandwidth comparator (`BaseRepresentation::bwCompare`).
    pub const fn bw_compare(a: &Self, b: &Self) -> bool {
        a.bandwidth < b.bandwidth
    }
}

/// Adaptation set container mirroring `adaptive::playlist::BaseAdaptationSet::getRepresentations`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseAdaptationSet {
    representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an empty adaptation set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an adaptation set populated with the given representations.
    pub fn with_representations(representations: Vec<BaseRepresentation>) -> Self {
        Self { representations }
    }

    /// Appends a representation to this adaptation set.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
    }

    /// Returns all representations in this adaptation set.
    pub fn get_representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Selects adaptive stream representations bounded by maximum display dimensions
/// and target bitrate (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct RepresentationSelector {
    maxwidth: i32,
    maxheight: i32,
}

impl RepresentationSelector {
    /// Constructs a selector constraining selection to `width <= maxwidth` and
    /// `height <= maxheight`.
    pub const fn new(maxwidth: i32, maxheight: i32) -> Self {
        Self {
            maxwidth,
            maxheight,
        }
    }

    /// Returns the configured maximum width constraint.
    pub const fn max_width(&self) -> i32 {
        self.maxwidth
    }

    /// Returns the configured maximum height constraint.
    pub const fn max_height(&self) -> i32 {
        self.maxheight
    }

    /// Returns the first representation in `adapt_set`, or `None` if empty.
    pub fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set.get_representations().first()
    }

    /// Returns the highest representation (scanning from the end) within
    /// `maxwidth`/`maxheight`, falling back to `lowest(adapt_set)`.
    pub fn highest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        let reps = adapt_set.get_representations();
        for rep in reps.iter().rev() {
            if rep.get_width() <= self.maxwidth && rep.get_height() <= self.maxheight {
                return Some(rep);
            }
        }
        self.lowest(adapt_set)
    }

    /// Returns the next representation with strictly higher bandwidth than `rep`
    /// if it fits within `maxwidth`/`maxheight`; otherwise returns `rep`.
    pub fn higher<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.get_representations();
        let idx = reps.partition_point(|item| !BaseRepresentation::bw_compare(rep, item));
        let mut upper_rep = reps.get(idx).unwrap_or(rep);
        if upper_rep.get_width() > self.maxwidth || upper_rep.get_height() > self.maxheight {
            upper_rep = rep;
        }
        upper_rep
    }

    /// Returns the representation immediately preceding the lower bound of `rep`
    /// by bandwidth, or `rep` itself if none precedes it.
    pub fn lower<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.get_representations();
        let idx = reps.partition_point(|item| BaseRepresentation::bw_compare(item, rep));
        if idx > 0 {
            &reps[idx - 1]
        } else {
            rep
        }
    }

    /// Selects the highest-bandwidth representation within dimension constraints
    /// using `u64::MAX` as the exclusive bitrate ceiling.
    pub fn select<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        self.select_bitrate(Some(adapt_set), u64::MAX)
    }

    /// Selects the best representation for `adapt_set` strictly below `bitrate`
    /// (returning `None` if `adapt_set` is `None` or empty).
    pub fn select_bitrate<'a>(
        &self,
        adapt_set: Option<&'a BaseAdaptationSet>,
        bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let set = adapt_set?;
        let reps = set.get_representations();
        self.select_from_slice(reps, 0, bitrate)
    }

    /// Scans `reps` for the highest bandwidth strictly within
    /// `(minbitrate, maxbitrate)` and within `maxwidth`/`maxheight`, falling
    /// back to the minimum-bandwidth representation in `reps`.
    pub fn select_from_slice<'a>(
        &self,
        reps: &'a [BaseRepresentation],
        mut minbitrate: u64,
        maxbitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let mut candidate: Option<&'a BaseRepresentation> = None;
        let mut lowest: Option<&'a BaseRepresentation> = None;

        for rep in reps {
            if lowest.is_none_or(|low| rep.get_bandwidth() < low.get_bandwidth()) {
                lowest = Some(rep);
            }

            if rep.get_width() > self.maxwidth || rep.get_height() > self.maxheight {
                continue;
            }

            if rep.get_bandwidth() < maxbitrate && rep.get_bandwidth() > minbitrate {
                candidate = Some(rep);
                minbitrate = rep.get_bandwidth();
            }
        }

        candidate.or(lowest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_set() -> BaseAdaptationSet {
        BaseAdaptationSet::with_representations(vec![
            BaseRepresentation::new(640, 360, 400_000),
            BaseRepresentation::new(1280, 720, 1_500_000),
            BaseRepresentation::new(1920, 1080, 4_000_000),
            BaseRepresentation::new(3840, 2160, 12_000_000),
        ])
    }

    #[test]
    fn lowest_and_highest_respect_dimension_bounds() {
        let set = sample_set();
        let selector = RepresentationSelector::new(1920, 1080);

        assert_eq!(selector.lowest(&set).map(|r| r.get_bandwidth()), Some(400_000));
        assert_eq!(selector.highest(&set).map(|r| r.get_bandwidth()), Some(4_000_000));

        // When no representation satisfies maxwidth/maxheight, highest falls back to lowest.
        let tiny_selector = RepresentationSelector::new(320, 240);
        assert_eq!(
            tiny_selector.highest(&set).map(|r| r.get_bandwidth()),
            Some(400_000)
        );
    }

    #[test]
    fn higher_and_lower_step_by_bandwidth_and_clamp_at_bounds() {
        let set = sample_set();
        let selector = RepresentationSelector::new(1920, 1080);
        let reps = set.get_representations();

        assert_eq!(selector.higher(&set, &reps[0]).get_bandwidth(), 1_500_000);
        assert_eq!(selector.higher(&set, &reps[1]).get_bandwidth(), 4_000_000);
        // 4K exceeds maxwidth/maxheight, so higher stays on 1080p.
        assert_eq!(selector.higher(&set, &reps[2]).get_bandwidth(), 4_000_000);
        // At the end of the list, higher stays on the input representation.
        assert_eq!(selector.higher(&set, &reps[3]).get_bandwidth(), 12_000_000);

        assert_eq!(selector.lower(&set, &reps[0]).get_bandwidth(), 400_000);
        assert_eq!(selector.lower(&set, &reps[2]).get_bandwidth(), 1_500_000);
    }

    #[test]
    fn select_respects_exclusive_bitrate_ceiling_and_lowest_fallback() {
        let set = sample_set();
        let selector = RepresentationSelector::new(1920, 1080);

        // Unbounded select picks highest within maxwidth/maxheight.
        assert_eq!(selector.select(&set).map(|r| r.get_bandwidth()), Some(4_000_000));

        // Strict `< maxbitrate` excludes exact match 1_500_000 and picks 400_000.
        assert_eq!(
            selector.select_bitrate(Some(&set), 1_500_000).map(|r| r.get_bandwidth()),
            Some(400_000)
        );

        // Below minimum bandwidth still falls back to the lowest-bandwidth rep.
        assert_eq!(
            selector.select_bitrate(Some(&set), 100_000).map(|r| r.get_bandwidth()),
            Some(400_000)
        );

        // None adaptation set or empty adaptation set returns None.
        let empty = BaseAdaptationSet::new();
        assert_eq!(selector.select_bitrate(None, 2_000_000), None);
        assert_eq!(selector.select(&empty), None);
    }

    #[test]
    fn select_from_slice_fallback_finds_min_bandwidth_even_unsorted() {
        let reps = vec![
            BaseRepresentation::new(3840, 2160, 10_000_000),
            BaseRepresentation::new(1920, 1080, 2_000_000),
            BaseRepresentation::new(1280, 720, 5_000_000),
        ];
        let selector = RepresentationSelector::new(1920, 1080);

        // No rep has bandwidth < 1_000_000, so fallback returns the minimum-bandwidth rep (2_000_000).
        assert_eq!(
            selector.select_from_slice(&reps, 0, 1_000_000).map(|r| r.get_bandwidth()),
            Some(2_000_000)
        );
    }
}
