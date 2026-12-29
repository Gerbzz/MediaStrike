//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/Representationselectors.hpp`.
//!
//! Copyright (C) 2014 - VideoLAN and VLC authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::cmp::Ordering;

use crate::prelude::*;

/// Minimal representation metadata mirrored from `adaptive::playlist::BaseRepresentation`
/// as forward-declared by `Representationselectors.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseRepresentation {
    pub id: String,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Creates a new `BaseRepresentation` with the given identifier, bandwidth (bps),
    /// and video dimensions.
    pub fn new(id: impl Into<String>, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
        }
    }

    /// Returns the representation's bandwidth in bits per second (`getBandwidth()`).
    pub const fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the representation's width in pixels (`getWidth()`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Returns the representation's height in pixels (`getHeight()`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Strict weak ordering comparator matching `BaseRepresentation::bwCompare`.
    pub const fn bw_compare(a: &Self, b: &Self) -> bool {
        a.bandwidth < b.bandwidth
    }

    /// Total ordering comparator by bandwidth.
    pub fn bw_ordering(a: &Self, b: &Self) -> Ordering {
        a.bandwidth.cmp(&b.bandwidth)
    }
}

/// Adaptation set container mirrored from `adaptive::playlist::BaseAdaptationSet`
/// as forward-declared by `Representationselectors.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseAdaptationSet {
    representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates a new `BaseAdaptationSet` from the provided representations.
    pub fn new(representations: Vec<BaseRepresentation>) -> Self {
        Self { representations }
    }

    /// Appends a representation to the adaptation set.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
    }

    /// Sorts the representations in ascending bandwidth order using `BaseRepresentation::bw_ordering`.
    pub fn sort_by_bandwidth(&mut self) {
        self.representations.sort_by(BaseRepresentation::bw_ordering);
    }

    /// Returns all representations in this adaptation set (`getRepresentations()`).
    pub fn get_representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Adaptive representation selector bounded by maximum display dimensions
/// (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepresentationSelector {
    pub maxwidth: i32,
    pub maxheight: i32,
}

impl Default for RepresentationSelector {
    fn default() -> Self {
        Self::unconstrained()
    }
}

impl RepresentationSelector {
    /// Constructs a `RepresentationSelector` constrained to `maxwidth` x `maxheight`.
    pub const fn new(maxwidth: i32, maxheight: i32) -> Self {
        Self {
            maxwidth,
            maxheight,
        }
    }

    /// Constructs a `RepresentationSelector` with no dimension upper bound.
    pub const fn unconstrained() -> Self {
        Self {
            maxwidth: i32::MAX,
            maxheight: i32::MAX,
        }
    }

    /// Returns the configured maximum width.
    pub const fn max_width(&self) -> i32 {
        self.maxwidth
    }

    /// Returns the configured maximum height.
    pub const fn max_height(&self) -> i32 {
        self.maxheight
    }

    /// Returns the lowest representation in `adapt_set`, or `None` if empty.
    pub fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set.get_representations().first()
    }

    /// Returns the highest representation in `adapt_set` whose dimensions fit within
    /// `maxwidth` x `maxheight`, falling back to `lowest(adapt_set)`.
    pub fn highest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        let reps = adapt_set.get_representations();
        for rep in reps.iter().rev() {
            if rep.get_width() <= self.maxwidth && rep.get_height() <= self.maxheight {
                return Some(rep);
            }
        }
        self.lowest(adapt_set)
    }

    /// Returns the next higher-bandwidth representation after `rep` within `adapt_set`
    /// that fits within `maxwidth` x `maxheight`, or `rep` if none exists.
    pub fn higher<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.get_representations();
        let idx = reps.partition_point(|r| !BaseRepresentation::bw_compare(rep, r));
        let upper_rep = reps.get(idx).unwrap_or(rep);
        if upper_rep.get_width() > self.maxwidth || upper_rep.get_height() > self.maxheight {
            rep
        } else {
            upper_rep
        }
    }

    /// Returns the next lower-bandwidth representation before `rep` within `adapt_set`,
    /// or `rep` if already at or below the lowest entry.
    pub fn lower<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        rep: &'a BaseRepresentation,
    ) -> &'a BaseRepresentation {
        let reps = adapt_set.get_representations();
        let idx = reps.partition_point(|r| BaseRepresentation::bw_compare(r, rep));
        if idx > 0 {
            &reps[idx - 1]
        } else {
            rep
        }
    }

    /// Selects the highest-bandwidth representation fitting `maxwidth` x `maxheight`.
    pub fn select<'a>(
        &self,
        adapt_set: Option<&'a BaseAdaptationSet>,
    ) -> Option<&'a BaseRepresentation> {
        self.select_with_bitrate(adapt_set, u64::MAX)
    }

    /// Selects the highest-bandwidth representation strictly below `bitrate` and within
    /// `maxwidth` x `maxheight`, falling back to the lowest-bandwidth representation.
    pub fn select_with_bitrate<'a>(
        &self,
        adapt_set: Option<&'a BaseAdaptationSet>,
        bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let adapt_set = adapt_set?;
        self.select_in_range(adapt_set.get_representations(), 0, bitrate)
    }

    /// Selects the highest-bandwidth representation from `reps` with bandwidth strictly
    /// in `(min_bitrate, max_bitrate)` and dimensions within `maxwidth` x `maxheight`,
    /// falling back to the lowest-bandwidth representation overall.
    pub fn select_in_range<'a>(
        &self,
        reps: &'a [BaseRepresentation],
        mut min_bitrate: u64,
        max_bitrate: u64,
    ) -> Option<&'a BaseRepresentation> {
        let mut candidate: Option<&'a BaseRepresentation> = None;
        let mut lowest: Option<&'a BaseRepresentation> = None;

        for rep in reps {
            let bw = rep.get_bandwidth();
            if lowest.is_none_or(|l| bw < l.get_bandwidth()) {
                lowest = Some(rep);
            }

            if rep.get_width() > self.maxwidth || rep.get_height() > self.maxheight {
                continue;
            }

            if bw < max_bitrate && bw > min_bitrate {
                candidate = Some(rep);
                min_bitrate = bw;
            }
        }

        candidate.or(lowest)
    }

    /// Validates that `adapt_set` contains at least one selectable representation,
    /// returning a `VlcResult` for idiomatic error propagation.
    pub fn try_select<'a>(
        &self,
        adapt_set: Option<&'a BaseAdaptationSet>,
        bitrate: u64,
    ) -> VlcResult<&'a BaseRepresentation> {
        self.select_with_bitrate(adapt_set, bitrate)
            .ok_or_else(|| VlcError::NotFound("no representation available".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_set() -> BaseAdaptationSet {
        let mut set = BaseAdaptationSet::new(vec![
            BaseRepresentation::new("1080p", 5_000_000, 1920, 1080),
            BaseRepresentation::new("360p", 500_000, 640, 360),
            BaseRepresentation::new("720p", 2_500_000, 1280, 720),
            BaseRepresentation::new("480p", 1_000_000, 854, 480),
        ]);
        set.sort_by_bandwidth();
        set
    }

    #[test]
    fn lowest_and_highest_respect_dimension_caps() {
        let set = sample_set();
        let selector = RepresentationSelector::new(1280, 720);

        assert_eq!(selector.lowest(&set).map(|r| r.id.as_str()), Some("360p"));
        assert_eq!(selector.highest(&set).map(|r| r.id.as_str()), Some("720p"));

        // When no representation fits the dimension cap, highest falls back to lowest.
        let tiny = RepresentationSelector::new(320, 240);
        assert_eq!(tiny.highest(&set).map(|r| r.id.as_str()), Some("360p"));

        let empty = BaseAdaptationSet::default();
        assert_eq!(selector.lowest(&empty), None);
        assert_eq!(selector.highest(&empty), None);
    }

    #[test]
    fn higher_and_lower_step_and_clamp() {
        let set = sample_set();
        let reps = set.get_representations();
        let selector = RepresentationSelector::new(1280, 720);

        let r360 = &reps[0];
        let r480 = &reps[1];
        let r720 = &reps[2];

        assert_eq!(selector.higher(&set, r360).id, "480p");
        assert_eq!(selector.higher(&set, r480).id, "720p");
        // Next representation (1080p) exceeds 1280x720, so higher stays at 720p.
        assert_eq!(selector.higher(&set, r720).id, "720p");

        assert_eq!(selector.lower(&set, r360).id, "360p");
        assert_eq!(selector.lower(&set, r720).id, "480p");
    }

    #[test]
    fn select_respects_bitrate_and_dimension_limits() {
        let set = sample_set();
        let selector = RepresentationSelector::new(1280, 720);

        assert_eq!(
            selector.select(Some(&set)).map(|r| r.id.as_str()),
            Some("720p")
        );
        // Strictly less than 2_500_000 selects 480p (1_000_000).
        assert_eq!(
            selector
                .select_with_bitrate(Some(&set), 2_500_000)
                .map(|r| r.id.as_str()),
            Some("480p")
        );
        // Below minimum available bandwidth falls back to lowest.
        assert_eq!(
            selector
                .select_with_bitrate(Some(&set), 400_000)
                .map(|r| r.id.as_str()),
            Some("360p")
        );
        assert_eq!(selector.select(None), None);
        assert!(matches!(
            selector.try_select(None, 1_000_000),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn select_in_range_handles_unsorted_and_zero_bandwidth() {
        let reps = vec![
            BaseRepresentation::new("high", 4_000_000, 1920, 1080),
            BaseRepresentation::new("zero", 0, 320, 240),
            BaseRepresentation::new("mid", 1_500_000, 1280, 720),
            BaseRepresentation::new("low", 600_000, 640, 360),
        ];
        let selector = RepresentationSelector::new(1280, 720);

        let picked = selector.select_in_range(&reps, 500_000, 3_000_000);
        assert_eq!(picked.map(|r| r.id.as_str()), Some("mid"));

        // If no representation falls in (min, max), fallback is lowest bandwidth ("zero").
        let fallback = selector.select_in_range(&reps, 2_000_000, 3_000_000);
        assert_eq!(fallback.map(|r| r.id.as_str()), Some("zero"));
    }
}
