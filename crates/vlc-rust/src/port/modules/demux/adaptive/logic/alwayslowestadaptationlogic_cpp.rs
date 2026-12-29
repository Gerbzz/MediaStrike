//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/AlwaysLowestAdaptationLogic.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/adaptive/logic/AlwaysLowestAdaptationLogic.cpp`
//! - Header file: `modules/demux/adaptive/logic/AlwaysLowestAdaptationLogic.hpp`
//! - Copyright (C) 2014 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use crate::prelude::*;

/// Adaptive stream representation metadata (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseRepresentation {
    pub id: String,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Creates a new representation descriptor.
    pub fn new(id: impl Into<String>, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
        }
    }

    /// Returns the representation identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Returns the nominal bandwidth in bits per second.
    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the video width in pixels (or `0` if unspecified).
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns the video height in pixels (or `0` if unspecified).
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Strict weak ordering comparator by bandwidth (`BaseRepresentation::bwCompare`).
    pub fn bw_compare(a: &Self, b: &Self) -> bool {
        a.bandwidth < b.bandwidth
    }
}

/// Collection of representations sorted by ascending bandwidth (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseAdaptationSet {
    representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an empty adaptation set.
    pub fn new() -> Self {
        Self {
            representations: Vec::new(),
        }
    }

    /// Inserts a representation in ascending bandwidth order (matching `std::upper_bound` on `bwCompare`).
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        let pos = self
            .representations
            .partition_point(|existing| existing.bandwidth <= rep.bandwidth);
        self.representations.insert(pos, rep);
    }

    /// Returns all representations ordered from lowest to highest bandwidth.
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }

    /// Returns `true` if the adaptation set contains no representations.
    pub fn is_empty(&self) -> bool {
        self.representations.is_empty()
    }

    /// Returns the number of representations in this adaptation set.
    pub fn len(&self) -> usize {
        self.representations.len()
    }
}

/// Adaptation logic strategy identifier (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest,
    AlwaysLowest,
    RateBased,
    FixedRate,
    Predictive,
    NearOptimal,
}

/// Common interface for adaptive bitrate selection logic (`adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic {
    /// Selects the next representation for `adapt_set` given the optional `current` representation.
    fn get_next_representation<'a>(
        &mut self,
        adapt_set: Option<&'a BaseAdaptationSet>,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Observes a completed segment download (`updateDownloadRate`).
    fn update_download_rate(
        &mut self,
        _id: &str,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }

    /// Sets the maximum device resolution constraint (`setMaxDeviceResolution`).
    fn set_max_device_resolution(&mut self, width: i32, height: i32);
}

/// Helper for selecting representations from an adaptation set (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RepresentationSelector {
    max_width: i32,
    max_height: i32,
}

impl RepresentationSelector {
    /// Creates a selector with the given maximum device dimensions.
    pub const fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the configured maximum width and height.
    pub const fn max_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Selects the lowest-bandwidth representation in `adapt_set`, or `None` if unavailable.
    pub fn lowest<'a>(&self, adapt_set: Option<&'a BaseAdaptationSet>) -> Option<&'a BaseRepresentation> {
        adapt_set.and_then(|set| set.representations().first())
    }
}

/// Adaptation logic that unconditionally selects the lowest available representation
/// (`adaptive::logic::AlwaysLowestAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlwaysLowestAdaptationLogic {
    max_width: i32,
    max_height: i32,
}

impl Default for AlwaysLowestAdaptationLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl AlwaysLowestAdaptationLogic {
    /// Creates a new `AlwaysLowestAdaptationLogic` with unconstrained device resolution (`i32::MAX`).
    pub const fn new() -> Self {
        Self {
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the logic strategy kind (`LogicType::AlwaysLowest`).
    pub const fn logic_type(&self) -> LogicType {
        LogicType::AlwaysLowest
    }

    /// Sets the maximum device resolution; non-positive dimensions reset the bound to `i32::MAX`.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Returns the current `(max_width, max_height)` device resolution limits.
    pub const fn max_device_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Returns the lowest representation in `adapt_set`, ignoring the current representation.
    pub fn get_next_representation<'a>(
        &self,
        adapt_set: Option<&'a BaseAdaptationSet>,
        _current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let selector = RepresentationSelector::new(self.max_width, self.max_height);
        selector.lowest(adapt_set)
    }
}

impl AdaptationLogic for AlwaysLowestAdaptationLogic {
    fn get_next_representation<'a>(
        &mut self,
        adapt_set: Option<&'a BaseAdaptationSet>,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        AlwaysLowestAdaptationLogic::get_next_representation(self, adapt_set, current)
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        AlwaysLowestAdaptationLogic::set_max_device_resolution(self, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_none_for_missing_or_empty_adaptation_set() {
        let mut logic = AlwaysLowestAdaptationLogic::new();
        assert_eq!(logic.logic_type(), LogicType::AlwaysLowest);
        assert_eq!(AdaptationLogic::get_next_representation(&mut logic, None, None), None);

        let empty = BaseAdaptationSet::new();
        assert!(empty.is_empty());
        assert_eq!(logic.get_next_representation(Some(&empty), None), None);
    }

    #[test]
    fn always_selects_lowest_bandwidth_representation() {
        let mut set = BaseAdaptationSet::new();
        let high = BaseRepresentation::new("1080p", 5_000_000, 1920, 1080);
        let mid = BaseRepresentation::new("720p", 2_500_000, 1280, 720);
        let low = BaseRepresentation::new("360p", 600_000, 640, 360);

        set.add_representation(high.clone());
        set.add_representation(mid);
        set.add_representation(low.clone());
        assert_eq!(set.len(), 3);

        let mut logic = AlwaysLowestAdaptationLogic::default();
        logic.update_download_rate("seg-1", 1_048_576, vlc_tick_from_ms(100), vlc_tick_from_sec(2));

        let picked_initial = logic.get_next_representation(Some(&set), None);
        assert_eq!(picked_initial, Some(&low));

        let picked_with_current = logic.get_next_representation(Some(&set), Some(&high));
        assert_eq!(picked_with_current, Some(&low));
    }

    #[test]
    fn preserves_insertion_order_for_equal_bandwidth() {
        let mut set = BaseAdaptationSet::new();
        let first = BaseRepresentation::new("rep-a", 1_000_000, 640, 360);
        let second = BaseRepresentation::new("rep-b", 1_000_000, 854, 480);

        set.add_representation(first.clone());
        set.add_representation(second);

        let logic = AlwaysLowestAdaptationLogic::new();
        let picked = logic.get_next_representation(Some(&set), None);
        assert_eq!(picked.map(BaseRepresentation::id), Some(first.id()));
    }

    #[test]
    fn resolution_limits_update_and_lowest_remains_unfiltered() {
        let mut logic = AlwaysLowestAdaptationLogic::new();
        assert_eq!(logic.max_device_resolution(), (i32::MAX, i32::MAX));

        logic.set_max_device_resolution(320, 240);
        assert_eq!(logic.max_device_resolution(), (320, 240));

        let mut set = BaseAdaptationSet::new();
        let lowest = BaseRepresentation::new("sd", 400_000, 640, 360);
        set.add_representation(lowest.clone());
        set.add_representation(BaseRepresentation::new("hd", 3_000_000, 1280, 720));

        // Matches upstream RepresentationSelector::lowest(), which returns the first representation.
        assert_eq!(logic.get_next_representation(Some(&set), None), Some(&lowest));

        logic.set_max_device_resolution(0, -1);
        assert_eq!(logic.max_device_resolution(), (i32::MAX, i32::MAX));
    }
}
