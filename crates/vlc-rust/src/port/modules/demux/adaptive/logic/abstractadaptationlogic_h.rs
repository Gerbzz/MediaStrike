//! Pure-Rust port of `videolan/vlc`
//! [`modules/demux/adaptive/logic/AbstractAdaptationLogic.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/demux/adaptive/logic/AbstractAdaptationLogic.h)
//! (and base method behavior from `AbstractAdaptationLogic.cpp`).
//!
//! Copyright (C) 2010 - 2011 Klagenfurt University
//! Authors: Christopher Mueller, Christian Timmerer
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! Defines the base adaptation logic interface, download-rate observer and
//! segment-tracker listener contracts, device resolution constraints, and the
//! [`LogicType`] selector enum for adaptive streaming (DASH / HLS / Smooth).

use std::fmt;

use crate::prelude::*;

/// Identifier for an adaptive stream or resource (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(String);

impl AdaptiveId {
    /// Creates an identifier from a string (`ID(const std::string &)`).
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates an identifier from a numeric value (`ID(uint64_t)`).
    pub fn from_u64(id: u64) -> Self {
        if id == 0 {
            Self(String::new())
        } else {
            Self(id.to_string())
        }
    }

    /// Returns the identifier string (`ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lightweight safe handle representing a parent VLC object (`vlc_object_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObjectHandle {
    pub id: u64,
    pub name: String,
    pub meta: VlcMeta,
}

impl VlcObjectHandle {
    /// Creates a named object handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Summary descriptor for an adaptive media representation
/// (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: AdaptiveId,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Creates a representation descriptor with the given ID, bitrate (bps),
    /// and video dimensions.
    pub fn new(id: AdaptiveId, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id,
            bandwidth,
            width,
            height,
        }
    }
}

/// Collection of alternative representations for a media component
/// (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub id: AdaptiveId,
    pub representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates an adaptation set with the given ID and candidate representations.
    pub fn new(id: AdaptiveId, representations: Vec<BaseRepresentation>) -> Self {
        Self { id, representations }
    }

    /// Returns a slice of candidate representations.
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Event kinds emitted by `SegmentTracker` (`adaptive::TrackerEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackerEventType {
    Discontinuity,
    SegmentGap,
    RepresentationSwitch,
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange,
    SegmentChange,
    BufferingStateUpdate,
    BufferingLevelChange,
    PositionChange,
}

/// Segment tracker notification payload (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TrackerEvent {
    Discontinuity {
        sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<AdaptiveId>,
        next: Option<AdaptiveId>,
    },
    RepresentationUpdated {
        rep: AdaptiveId,
    },
    RepresentationUpdateFailed {
        rep: AdaptiveId,
    },
    FormatChange,
    SegmentChange {
        id: AdaptiveId,
        sequence: u64,
        display_time: VlcTick,
        start_time: VlcTick,
        duration: VlcTick,
    },
    BufferingStateUpdate {
        id: AdaptiveId,
        enabled: bool,
    },
    BufferingLevelChange {
        id: AdaptiveId,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    },
    PositionChange {
        resume_time: VlcTick,
    },
}

impl TrackerEvent {
    /// Returns the event discriminant (`TrackerEvent::getType()`).
    pub const fn event_type(&self) -> TrackerEventType {
        match self {
            Self::Discontinuity { .. } => TrackerEventType::Discontinuity,
            Self::SegmentGap => TrackerEventType::SegmentGap,
            Self::RepresentationSwitch { .. } => TrackerEventType::RepresentationSwitch,
            Self::RepresentationUpdated { .. } => TrackerEventType::RepresentationUpdated,
            Self::RepresentationUpdateFailed { .. } => TrackerEventType::RepresentationUpdateFailed,
            Self::FormatChange => TrackerEventType::FormatChange,
            Self::SegmentChange { .. } => TrackerEventType::SegmentChange,
            Self::BufferingStateUpdate { .. } => TrackerEventType::BufferingStateUpdate,
            Self::BufferingLevelChange { .. } => TrackerEventType::BufferingLevelChange,
            Self::PositionChange { .. } => TrackerEventType::PositionChange,
        }
    }
}

/// Observer interface for chunk download throughput updates
/// (`adaptive::IDownloadRateObserver`).
pub trait DownloadRateObserver {
    /// Notifies the observer that `bytes` were downloaded over `duration`
    /// starting/ending with media/wall timing `media_duration`.
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        bytes: usize,
        duration: VlcTick,
        media_duration: VlcTick,
    );
}

/// Listener interface for segment-tracker lifecycle events
/// (`adaptive::SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListener {
    /// Handles a segment tracker event.
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Available adaptive bitrate selection algorithms
/// (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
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

impl LogicType {
    /// Returns the canonical string identifier for this adaptation logic type.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::AlwaysBest => "always-best",
            Self::AlwaysLowest => "always-lowest",
            Self::RateBased => "rate-based",
            Self::FixedRate => "fixed-rate",
            Self::Predictive => "predictive",
            Self::NearOptimal => "near-optimal",
        }
    }
}

impl fmt::Display for LogicType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl TryFrom<i32> for LogicType {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Default),
            1 => Ok(Self::AlwaysBest),
            2 => Ok(Self::AlwaysLowest),
            3 => Ok(Self::RateBased),
            4 => Ok(Self::FixedRate),
            5 => Ok(Self::Predictive),
            6 => Ok(Self::NearOptimal),
            _ => Err(VlcError::InvalidArg(format!("unknown LogicType value: {value}"))),
        }
    }
}

/// Core state and default callbacks shared by all adaptation logic
/// implementations (`adaptive::logic::AbstractAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AbstractAdaptationLogic {
    obj: Option<VlcObjectHandle>,
    max_width: i32,
    max_height: i32,
}

impl AbstractAdaptationLogic {
    /// Constructs a new base adaptation logic instance bound to an optional
    /// VLC parent object (`AbstractAdaptationLogic::AbstractAdaptationLogic(vlc_object_t *)`).
    ///
    /// Both `max_width` and `max_height` default to `i32::MAX` (unconstrained).
    pub fn new(obj: Option<VlcObjectHandle>) -> Self {
        Self {
            obj,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the associated parent object handle (`p_obj`), if any.
    pub fn object(&self) -> Option<&VlcObjectHandle> {
        self.obj.as_ref()
    }

    /// Returns the configured maximum device width (`maxwidth`).
    pub const fn max_width(&self) -> i32 {
        self.max_width
    }

    /// Returns the configured maximum device height (`maxheight`).
    pub const fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Sets the maximum device resolution constraint
    /// (`AbstractAdaptationLogic::setMaxDeviceResolution(int, int)`).
    ///
    /// Non-positive dimensions reset the corresponding axis to `i32::MAX`
    /// (unconstrained), matching upstream VLC behavior.
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Checks whether a representation with dimensions `(width, height)` fits
    /// within the configured maximum device resolution.
    pub const fn fits_max_resolution(&self, width: i32, height: i32) -> bool {
        width <= self.max_width && height <= self.max_height
    }

    /// Default no-op download-rate callback
    /// (`AbstractAdaptationLogic::updateDownloadRate`).
    pub fn update_download_rate(
        &mut self,
        _id: &AdaptiveId,
        _bytes: usize,
        _duration: VlcTick,
        _media_duration: VlcTick,
    ) {
    }

    /// Default no-op tracker event callback
    /// (`AbstractAdaptationLogic::trackerEvent`).
    pub fn tracker_event(&mut self, _event: &TrackerEvent) {}
}

impl DownloadRateObserver for AbstractAdaptationLogic {
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        bytes: usize,
        duration: VlcTick,
        media_duration: VlcTick,
    ) {
        AbstractAdaptationLogic::update_download_rate(self, id, bytes, duration, media_duration);
    }
}

impl SegmentTrackerListener for AbstractAdaptationLogic {
    fn tracker_event(&mut self, event: &TrackerEvent) {
        AbstractAdaptationLogic::tracker_event(self, event);
    }
}

/// Abstract adaptation logic trait representing the pure-virtual contract of
/// `adaptive::logic::AbstractAdaptationLogic`.
pub trait AdaptationLogic: DownloadRateObserver + SegmentTrackerListener {
    /// Selects the next representation to download from `adaptation_set` given
    /// the `current` representation (`getNextRepresentation`).
    fn get_next_representation<'a>(
        &mut self,
        adaptation_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Returns a reference to the shared base adaptation logic state.
    fn base(&self) -> &AbstractAdaptationLogic;

    /// Returns a mutable reference to the shared base adaptation logic state.
    fn base_mut(&mut self) -> &mut AbstractAdaptationLogic;

    /// Updates the maximum device resolution constraint on the base state.
    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.base_mut().set_max_device_resolution(width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct HighestWithinLimitLogic {
        base: AbstractAdaptationLogic,
    }

    impl DownloadRateObserver for HighestWithinLimitLogic {
        fn update_download_rate(
            &mut self,
            id: &AdaptiveId,
            bytes: usize,
            duration: VlcTick,
            media_duration: VlcTick,
        ) {
            self.base
                .update_download_rate(id, bytes, duration, media_duration);
        }
    }

    impl SegmentTrackerListener for HighestWithinLimitLogic {
        fn tracker_event(&mut self, event: &TrackerEvent) {
            self.base.tracker_event(event);
        }
    }

    impl AdaptationLogic for HighestWithinLimitLogic {
        fn get_next_representation<'a>(
            &mut self,
            adaptation_set: &'a BaseAdaptationSet,
            _current: Option<&'a BaseRepresentation>,
        ) -> Option<&'a BaseRepresentation> {
            adaptation_set
                .representations()
                .iter()
                .filter(|rep| self.base.fits_max_resolution(rep.width, rep.height))
                .max_by_key(|rep| rep.bandwidth)
        }

        fn base(&self) -> &AbstractAdaptationLogic {
            &self.base
        }

        fn base_mut(&mut self) -> &mut AbstractAdaptationLogic {
            &mut self.base
        }
    }

    #[test]
    fn default_resolution_is_unbounded_and_non_positive_resets() {
        let obj = VlcObjectHandle::new(42, "adaptive");
        let mut logic = AbstractAdaptationLogic::new(Some(obj.clone()));

        assert_eq!(logic.object(), Some(&obj));
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);

        logic.set_max_device_resolution(1920, 1080);
        assert_eq!(logic.max_width(), 1920);
        assert_eq!(logic.max_height(), 1080);
        assert!(logic.fits_max_resolution(1920, 1080));
        assert!(!logic.fits_max_resolution(3840, 2160));

        logic.set_max_device_resolution(0, -1);
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);
        assert!(logic.fits_max_resolution(3840, 2160));
    }

    #[test]
    fn logic_type_discriminants_and_conversions_match_upstream() {
        assert_eq!(LogicType::default(), LogicType::Default);
        assert_eq!(LogicType::Default as i32, 0);
        assert_eq!(LogicType::AlwaysBest as i32, 1);
        assert_eq!(LogicType::AlwaysLowest as i32, 2);
        assert_eq!(LogicType::RateBased as i32, 3);
        assert_eq!(LogicType::FixedRate as i32, 4);
        assert_eq!(LogicType::Predictive as i32, 5);
        assert_eq!(LogicType::NearOptimal as i32, 6);

        assert_eq!(LogicType::try_from(3), Ok(LogicType::RateBased));
        assert_eq!(LogicType::try_from(6), Ok(LogicType::NearOptimal));
        assert!(LogicType::try_from(7).is_err());
        assert_eq!(LogicType::NearOptimal.to_string(), "near-optimal");
    }

    #[test]
    fn adaptation_logic_trait_and_callbacks_work() {
        let mut logic = HighestWithinLimitLogic {
            base: AbstractAdaptationLogic::new(None),
        };
        logic.set_max_device_resolution(1280, 720);

        let set = BaseAdaptationSet::new(
            AdaptiveId::new("video"),
            vec![
                BaseRepresentation::new(AdaptiveId::new("low"), 400_000, 640, 360),
                BaseRepresentation::new(AdaptiveId::new("hd"), 2_500_000, 1280, 720),
                BaseRepresentation::new(AdaptiveId::new("fhd"), 5_000_000, 1920, 1080),
            ],
        );

        let picked = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(picked.id.as_str(), "hd");

        logic.update_download_rate(
            &AdaptiveId::from_u64(1),
            65_536,
            vlc_tick_from_ms(100),
            vlc_tick_from_sec(2),
        );
        let event = TrackerEvent::SegmentChange {
            id: AdaptiveId::new("video"),
            sequence: 10,
            display_time: VLC_TICK_0,
            start_time: VLC_TICK_0,
            duration: VLC_TICK_INVALID,
        };
        assert_eq!(event.event_type(), TrackerEventType::SegmentChange);
        logic.tracker_event(&event);
    }
}
