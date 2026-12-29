//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/AlwaysBestAdaptationLogic.cpp`.
//!
//! Upstream provenance:
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!            Christian Timmerer <christian.timmerer@itec.uni-klu.ac.at>
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! `AlwaysBestAdaptationLogic` selects the highest-bandwidth representation in
//! an adaptation set that fits within the configured maximum device resolution,
//! falling back to the lowest representation when all exceed the cap.

#[allow(unused_imports)]
use crate::prelude::*;

/// Adaptation logic strategy variants matching `AbstractAdaptationLogic::LogicType`.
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

/// Representation metadata used during adaptive stream selection
/// (mirrors `adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq)]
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

    /// Returns the nominal stream bandwidth in bits per second.
    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the video width in pixels (or `0` for non-video / unspecified).
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns the video height in pixels (or `0` for non-video / unspecified).
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Bandwidth comparator matching `BaseRepresentation::bwCompare`.
    pub fn bw_compare(&self, other: &Self) -> std::cmp::Ordering {
        self.bandwidth.cmp(&other.bandwidth)
    }
}

/// Collection of representations belonging to a single media adaptation set
/// (mirrors `adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BaseAdaptationSet {
    representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an empty adaptation set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds an adaptation set sorted ascending by bandwidth, matching
    /// `BaseAdaptationSet::getRepresentations()` ordering in upstream VLC.
    pub fn from_representations(mut representations: Vec<BaseRepresentation>) -> Self {
        representations.sort_by(BaseRepresentation::bw_compare);
        Self { representations }
    }

    /// Inserts a representation while maintaining ascending bandwidth order.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
        self.representations.sort_by(BaseRepresentation::bw_compare);
    }

    /// Returns the representations ordered from lowest to highest bandwidth.
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Resolution-constrained representation selector
/// (mirrors `adaptive::logic::RepresentationSelector` for `AlwaysBestAdaptationLogic`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RepresentationSelector {
    max_width: i32,
    max_height: i32,
}

impl RepresentationSelector {
    /// Constructs a selector constrained by `max_width` and `max_height`.
    pub const fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the lowest-bandwidth representation in `adapt_set`, if any.
    pub fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set.representations().first()
    }

    /// Returns the highest-bandwidth representation whose dimensions do not exceed
    /// `(max_width, max_height)`, falling back to `lowest(adapt_set)` if none match.
    pub fn highest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        for rep in adapt_set.representations().iter().rev() {
            if rep.width() <= self.max_width && rep.height() <= self.max_height {
                return Some(rep);
            }
        }
        self.lowest(adapt_set)
    }
}

/// Common interface for adaptive streaming bitrate/quality selection policies
/// (mirrors `adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic {
    /// Returns the concrete logic type identifier.
    fn logic_type(&self) -> LogicType;

    /// Selects the next representation for `adapt_set` given the `current` one.
    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Observes download rate metrics for adaptive logics that track throughput.
    fn update_download_rate(
        &mut self,
        _id: &str,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }

    /// Updates the maximum allowed device resolution (`<= 0` resets to unbounded).
    fn set_max_device_resolution(&mut self, width: i32, height: i32);
}

/// Adaptation logic that always picks the highest-quality representation
/// permitted by the maximum device resolution
/// (port of `adaptive::logic::AlwaysBestAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlwaysBestAdaptationLogic {
    max_width: i32,
    max_height: i32,
}

impl Default for AlwaysBestAdaptationLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl AlwaysBestAdaptationLogic {
    /// Creates a new `AlwaysBestAdaptationLogic` with unbounded device resolution
    /// (`i32::MAX` x `i32::MAX`), matching `AbstractAdaptationLogic(vlc_object_t *)`.
    pub const fn new() -> Self {
        Self {
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the currently configured maximum width constraint.
    pub const fn max_width(&self) -> i32 {
        self.max_width
    }

    /// Returns the currently configured maximum height constraint.
    pub const fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Sets the maximum device resolution; non-positive dimensions restore `i32::MAX`,
    /// matching `AbstractAdaptationLogic::setMaxDeviceResolution`.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Selects the highest representation within the configured resolution cap,
    /// ignoring the current representation, matching
    /// `AlwaysBestAdaptationLogic::getNextRepresentation`.
    pub fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        _current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let selector = RepresentationSelector::new(self.max_width, self.max_height);
        selector.highest(adapt_set)
    }
}

impl AdaptationLogic for AlwaysBestAdaptationLogic {
    fn logic_type(&self) -> LogicType {
        LogicType::AlwaysBest
    }

    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        AlwaysBestAdaptationLogic::get_next_representation(self, adapt_set, current)
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        AlwaysBestAdaptationLogic::set_max_device_resolution(self, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adaptation_set() -> BaseAdaptationSet {
        BaseAdaptationSet::from_representations(vec![
            BaseRepresentation::new("720p", 2_500_000, 1280, 720),
            BaseRepresentation::new("360p", 800_000, 640, 360),
            BaseRepresentation::new("1080p", 5_000_000, 1920, 1080),
            BaseRepresentation::new("4k", 15_000_000, 3840, 2160),
        ])
    }

    #[test]
    fn selects_highest_unbounded_regardless_of_current() {
        let logic = AlwaysBestAdaptationLogic::new();
        assert_eq!(logic.logic_type(), LogicType::AlwaysBest);
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);

        let set = sample_adaptation_set();
        let lowest = set.representations().first();
        let selected = logic.get_next_representation(&set, lowest).unwrap();
        assert_eq!(selected.id(), "4k");
        assert_eq!(selected.bandwidth(), 15_000_000);
    }

    #[test]
    fn respects_max_device_resolution_and_resets_on_non_positive() {
        let mut logic = AlwaysBestAdaptationLogic::new();
        let set = sample_adaptation_set();

        logic.set_max_device_resolution(1920, 1080);
        assert_eq!(
            logic.get_next_representation(&set, None).map(BaseRepresentation::id),
            Some("1080p")
        );

        // Non-positive width/height resets that axis to i32::MAX.
        logic.set_max_device_resolution(0, -1);
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);
        assert_eq!(
            logic.get_next_representation(&set, None).map(BaseRepresentation::id),
            Some("4k")
        );
    }

    #[test]
    fn falls_back_to_lowest_when_all_exceed_cap_or_none_when_empty() {
        let mut logic = AlwaysBestAdaptationLogic::new();
        let set = sample_adaptation_set();

        logic.set_max_device_resolution(320, 240);
        let selected = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(selected.id(), "360p");

        let empty = BaseAdaptationSet::new();
        assert!(logic.get_next_representation(&empty, None).is_none());
    }
}
