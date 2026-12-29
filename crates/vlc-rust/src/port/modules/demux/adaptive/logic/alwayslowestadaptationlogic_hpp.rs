//! Pure-Rust port of `videolan/vlc` header `modules/demux/adaptive/logic/AlwaysLowestAdaptationLogic.hpp`.
//!
//! Upstream provenance:
//! - Header file: `modules/demux/adaptive/logic/AlwaysLowestAdaptationLogic.hpp`
//! - Copyright (C) 2014 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::fmt;

use crate::prelude::*;

/// Identifier for an adaptive stream or track (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct StreamId(pub String);

impl StreamId {
    /// Creates a new stream identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Returns the identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when the identifier is non-empty.
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Safe handle representing an upstream VLC object reference (`vlc_object_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObjectRef {
    pub id: u64,
    pub name: String,
    pub meta: VlcMeta,
}

impl VlcObjectRef {
    /// Creates a named object reference with the given numeric identifier.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Adaptive media representation descriptor (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: StreamId,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Creates a new representation with identifier, nominal bandwidth (bps), and resolution.
    pub fn new(id: impl Into<String>, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: StreamId::new(id),
            bandwidth,
            width,
            height,
        }
    }

    /// Returns the representation identifier.
    pub fn id(&self) -> &StreamId {
        &self.id
    }

    /// Returns the nominal bandwidth in bits per second.
    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the coded video width in pixels (or `0` when unspecified).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the coded video height in pixels (or `0` when unspecified).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Strict weak ordering predicate by bandwidth (`BaseRepresentation::bwCompare`).
    pub const fn bw_compare(a: &Self, b: &Self) -> bool {
        a.bandwidth < b.bandwidth
    }
}

/// Ordered collection of representations in a media adaptation set
/// (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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

    /// Builds an adaptation set sorted by ascending bandwidth.
    pub fn from_representations(mut representations: Vec<BaseRepresentation>) -> Self {
        representations.sort_by_key(|rep| rep.bandwidth);
        Self { representations }
    }

    /// Inserts a representation while preserving ascending bandwidth order.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        let pos = self
            .representations
            .partition_point(|existing| existing.bandwidth <= rep.bandwidth);
        self.representations.insert(pos, rep);
    }

    /// Returns the slice of representations ordered from lowest to highest bandwidth.
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }

    /// Returns `true` if no representations are present.
    pub fn is_empty(&self) -> bool {
        self.representations.is_empty()
    }

    /// Returns the number of representations in this adaptation set.
    pub fn len(&self) -> usize {
        self.representations.len()
    }
}

/// Segment tracker event payload (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TrackerEvent {
    Discontinuity { sequence_number: u64 },
    SegmentGap,
    RepresentationSwitch { prev: Option<StreamId>, next: Option<StreamId> },
    SegmentChange { id: StreamId, sequence: u64, duration: VlcTick },
    FormatChange,
}

/// Supported adaptive bitrate selection algorithms (`AbstractAdaptationLogic::LogicType`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest = 1,
    AlwaysLowest = 2,
    RateBased = 3,
    FixedRate = 4,
    Predictive = 5,
    NearOptimal = 6,
}

/// Abstract adaptation logic contract (`adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic {
    /// Selects the next representation for `adapt_set` given an optional `current` representation.
    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Observes a completed chunk download measurement (`updateDownloadRate`).
    fn update_download_rate(
        &mut self,
        _id: &StreamId,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }

    /// Handles a segment tracker notification (`trackerEvent`).
    fn tracker_event(&mut self, _event: &TrackerEvent) {}

    /// Configures maximum device video resolution (`<= 0` resets that axis to `i32::MAX`).
    fn set_max_device_resolution(&mut self, width: i32, height: i32);

    /// Returns the concrete adaptation logic strategy identifier.
    fn logic_type(&self) -> LogicType;
}

/// Representation selector helper (`adaptive::logic::RepresentationSelector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RepresentationSelector {
    max_width: i32,
    max_height: i32,
}

impl RepresentationSelector {
    /// Constructs a selector bounded by `(max_width, max_height)`.
    pub const fn new(max_width: i32, max_height: i32) -> Self {
        Self {
            max_width,
            max_height,
        }
    }

    /// Returns the configured maximum device dimensions.
    pub const fn max_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Selects the lowest-bandwidth representation in `adapt_set`, or `None` if empty.
    pub fn lowest<'a>(&self, adapt_set: &'a BaseAdaptationSet) -> Option<&'a BaseRepresentation> {
        adapt_set.representations().first()
    }
}

/// Adaptation logic that unconditionally selects the lowest representation
/// (`adaptive::logic::AlwaysLowestAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AlwaysLowestAdaptationLogic {
    object: Option<VlcObjectRef>,
    max_width: i32,
    max_height: i32,
}

impl Default for AlwaysLowestAdaptationLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl AlwaysLowestAdaptationLogic {
    /// Constructs an `AlwaysLowestAdaptationLogic` with no parent object and unconstrained resolution.
    pub const fn new() -> Self {
        Self {
            object: None,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Constructs an `AlwaysLowestAdaptationLogic` bound to a VLC parent object
    /// (`AlwaysLowestAdaptationLogic::AlwaysLowestAdaptationLogic(vlc_object_t *)`).
    pub fn with_object(object: VlcObjectRef) -> Self {
        Self {
            object: Some(object),
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the associated VLC parent object reference, if any.
    pub fn object(&self) -> Option<&VlcObjectRef> {
        self.object.as_ref()
    }

    /// Returns the configured `(max_width, max_height)` device resolution bounds.
    pub const fn max_device_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Updates the maximum device resolution; non-positive values reset the bound to `i32::MAX`.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Returns the strategy discriminant (`LogicType::AlwaysLowest`).
    pub const fn logic_type(&self) -> LogicType {
        LogicType::AlwaysLowest
    }

    /// Selects the lowest representation in `adapt_set`, ignoring `current`
    /// (`AlwaysLowestAdaptationLogic::getNextRepresentation`).
    pub fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        _current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let selector = RepresentationSelector::new(self.max_width, self.max_height);
        selector.lowest(adapt_set)
    }

    /// Default no-op download rate observer inherited from `AbstractAdaptationLogic`.
    pub fn update_download_rate(
        &mut self,
        _id: &StreamId,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }

    /// Default no-op segment tracker listener inherited from `AbstractAdaptationLogic`.
    pub fn tracker_event(&mut self, _event: &TrackerEvent) {}
}

impl AdaptationLogic for AlwaysLowestAdaptationLogic {
    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        AlwaysLowestAdaptationLogic::get_next_representation(self, adapt_set, current)
    }

    fn update_download_rate(
        &mut self,
        id: &StreamId,
        size: usize,
        time: VlcTick,
        duration: VlcTick,
    ) {
        AlwaysLowestAdaptationLogic::update_download_rate(self, id, size, time, duration);
    }

    fn tracker_event(&mut self, event: &TrackerEvent) {
        AlwaysLowestAdaptationLogic::tracker_event(self, event);
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        AlwaysLowestAdaptationLogic::set_max_device_resolution(self, width, height);
    }

    fn logic_type(&self) -> LogicType {
        AlwaysLowestAdaptationLogic::logic_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adaptation_set() -> BaseAdaptationSet {
        BaseAdaptationSet::from_representations(vec![
            BaseRepresentation::new("1080p", 5_000_000, 1920, 1080),
            BaseRepresentation::new("240p", 350_000, 426, 240),
            BaseRepresentation::new("720p", 2_200_000, 1280, 720),
        ])
    }

    #[test]
    fn constructs_with_object_and_unbounded_resolution() {
        let obj = VlcObjectRef::new(7, "adaptive");
        let logic = AlwaysLowestAdaptationLogic::with_object(obj.clone());

        assert_eq!(logic.object(), Some(&obj));
        assert_eq!(logic.max_device_resolution(), (i32::MAX, i32::MAX));
        assert_eq!(logic.logic_type(), LogicType::AlwaysLowest);
        assert_eq!(AlwaysLowestAdaptationLogic::default().object(), None);
    }

    #[test]
    fn always_selects_lowest_regardless_of_current_or_resolution() {
        let mut logic = AlwaysLowestAdaptationLogic::new();
        let set = sample_adaptation_set();
        let highest = &set.representations()[2];

        assert_eq!(
            logic.get_next_representation(&set, None).map(|r| r.id().as_str()),
            Some("240p")
        );
        assert_eq!(
            logic
                .get_next_representation(&set, Some(highest))
                .map(BaseRepresentation::bandwidth),
            Some(350_000)
        );

        logic.set_max_device_resolution(320, 180);
        assert_eq!(logic.max_device_resolution(), (320, 180));
        // RepresentationSelector::lowest() returns the first entry unconditionally.
        assert_eq!(
            logic.get_next_representation(&set, Some(highest)).map(|r| r.id().as_str()),
            Some("240p")
        );

        logic.set_max_device_resolution(0, -10);
        assert_eq!(logic.max_device_resolution(), (i32::MAX, i32::MAX));
    }

    #[test]
    fn handles_empty_set_and_trait_callbacks() {
        let mut logic = AlwaysLowestAdaptationLogic::new();
        let empty = BaseAdaptationSet::new();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);

        let iface: &mut dyn AdaptationLogic = &mut logic;
        assert_eq!(iface.logic_type(), LogicType::AlwaysLowest);
        assert!(iface.get_next_representation(&empty, None).is_none());

        iface.update_download_rate(
            &StreamId::new("video"),
            65_536,
            vlc_tick_from_ms(120),
            vlc_tick_from_sec(2),
        );
        iface.tracker_event(&TrackerEvent::SegmentChange {
            id: StreamId::new("video"),
            sequence: 1,
            duration: vlc_tick_from_sec(2),
        });
    }

    #[test]
    fn add_representation_preserves_bandwidth_order_and_ties() {
        let mut set = BaseAdaptationSet::new();
        set.add_representation(BaseRepresentation::new("b-second-insert", 500_000, 640, 360));
        set.add_representation(BaseRepresentation::new("c-tie", 500_000, 854, 480));
        set.add_representation(BaseRepresentation::new("a-lowest", 250_000, 320, 180));

        assert!(BaseRepresentation::bw_compare(
            &set.representations()[0],
            &set.representations()[1]
        ));

        let logic = AlwaysLowestAdaptationLogic::new();
        let picked = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(picked.id().as_str(), "a-lowest");
    }
}
