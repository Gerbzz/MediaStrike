//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/AbstractAdaptationLogic.cpp`
//! (and its paired declaration `modules/demux/adaptive/logic/AbstractAdaptationLogic.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Identifier for an adaptive stream / track (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct AdaptiveId(pub String);

impl AdaptiveId {
    /// Creates a new adaptive stream identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Returns the identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lightweight descriptor for an adaptive media representation
/// (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    pub id: AdaptiveId,
    pub bandwidth_bps: u64,
    pub width: i32,
    pub height: i32,
}

/// Collection of representations belonging to a single adaptation set
/// (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub id: AdaptiveId,
    pub representations: Vec<BaseRepresentation>,
}

/// Segment tracker event types (`adaptive::TrackerEvent::Type`).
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

/// Event emitted by `SegmentTracker` (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TrackerEvent {
    pub event_type: TrackerEventType,
}

impl TrackerEvent {
    /// Constructs a new `TrackerEvent` of the given type.
    pub const fn new(event_type: TrackerEventType) -> Self {
        Self { event_type }
    }

    /// Returns the event type (`TrackerEvent::getType`).
    pub const fn get_type(&self) -> TrackerEventType {
        self.event_type
    }
}

/// Available adaptive bitrate (ABR) selection algorithms (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Observer notified of segment download throughput measurements
/// (`adaptive::IDownloadRateObserver`).
pub trait DownloadRateObserver {
    fn update_download_rate(
        &mut self,
        id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        duration: VlcTick,
    );
}

/// Listener for segment tracker lifecycle events (`adaptive::SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListener {
    fn tracker_event(&mut self, _event: &TrackerEvent) {}
}

/// Core adaptation logic interface (`adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic: DownloadRateObserver + SegmentTrackerListener {
    fn get_next_representation(
        &mut self,
        adaptation_set: &BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<BaseRepresentation>;
}

/// Shared base state and default behavior for adaptive logic implementations
/// (`adaptive::logic::AbstractAdaptationLogic`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AbstractAdaptationLogic {
    obj_name: String,
    max_width: i32,
    max_height: i32,
}

impl AbstractAdaptationLogic {
    /// Constructs a new `AbstractAdaptationLogic` bound to a VLC object context name.
    ///
    /// Mirrors `AbstractAdaptationLogic::AbstractAdaptationLogic(vlc_object_t *obj)` where
    /// `maxwidth` and `maxheight` default to `std::numeric_limits<int>::max()`.
    pub fn new(obj_name: impl Into<String>) -> Self {
        Self {
            obj_name: obj_name.into(),
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the associated VLC object context name.
    pub fn obj_name(&self) -> &str {
        &self.obj_name
    }

    /// Returns the configured maximum device width in pixels (`maxwidth`).
    pub const fn max_width(&self) -> i32 {
        self.max_width
    }

    /// Returns the configured maximum device height in pixels (`maxheight`).
    pub const fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Sets the maximum device resolution constraint (`setMaxDeviceResolution(int w, int h)`).
    ///
    /// Non-positive dimensions (`<= 0`) reset the corresponding axis back to `i32::MAX`
    /// (unbounded), matching upstream `AbstractAdaptationLogic::setMaxDeviceResolution`.
    pub fn set_max_device_resolution(&mut self, w: i32, h: i32) {
        self.max_width = if w > 0 { w } else { i32::MAX };
        self.max_height = if h > 0 { h } else { i32::MAX };
    }

    /// Checks whether a given `(width, height)` fits within the configured device limits.
    pub const fn fits_max_resolution(&self, width: i32, height: i32) -> bool {
        width <= self.max_width && height <= self.max_height
    }
}

impl DownloadRateObserver for AbstractAdaptationLogic {
    /// Default no-op implementation matching `AbstractAdaptationLogic::updateDownloadRate`.
    fn update_download_rate(
        &mut self,
        _id: &AdaptiveId,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }
}

impl SegmentTrackerListener for AbstractAdaptationLogic {
    /// Default no-op implementation matching `AbstractAdaptationLogic::trackerEvent`.
    fn tracker_event(&mut self, _event: &TrackerEvent) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_unbounded_resolution() {
        let logic = AbstractAdaptationLogic::new("adaptive-demux");
        assert_eq!(logic.obj_name(), "adaptive-demux");
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);
        assert!(logic.fits_max_resolution(3840, 2160));
    }

    #[test]
    fn set_max_device_resolution_handles_positive_and_non_positive_values() {
        let mut logic = AbstractAdaptationLogic::new("adaptive-demux");

        logic.set_max_device_resolution(1920, 1080);
        assert_eq!(logic.max_width(), 1920);
        assert_eq!(logic.max_height(), 1080);
        assert!(logic.fits_max_resolution(1920, 1080));
        assert!(!logic.fits_max_resolution(3840, 2160));

        // Zero or negative dimensions reset that axis to i32::MAX.
        logic.set_max_device_resolution(0, -480);
        assert_eq!(logic.max_width(), i32::MAX);
        assert_eq!(logic.max_height(), i32::MAX);

        // Mixed positive and non-positive dimensions.
        logic.set_max_device_resolution(1280, 0);
        assert_eq!(logic.max_width(), 1280);
        assert_eq!(logic.max_height(), i32::MAX);
    }

    #[test]
    fn default_observer_and_tracker_callbacks_are_safe_noops() {
        let mut logic = AbstractAdaptationLogic::new("adaptive-demux");
        logic.set_max_device_resolution(1280, 720);

        let id = AdaptiveId::new("video-0");
        logic.update_download_rate(&id, 65_536, vlc_tick_from_ms(50), vlc_tick_from_sec(2));
        logic.tracker_event(&TrackerEvent::new(TrackerEventType::SegmentChange));

        // State must remain unchanged after default no-op callbacks.
        assert_eq!(logic.max_width(), 1280);
        assert_eq!(logic.max_height(), 720);
    }

    #[test]
    fn logic_type_discriminants_match_upstream_enum() {
        assert_eq!(LogicType::default(), LogicType::Default);
        assert_eq!(LogicType::Default as u32, 0);
        assert_eq!(LogicType::AlwaysBest as u32, 1);
        assert_eq!(LogicType::AlwaysLowest as u32, 2);
        assert_eq!(LogicType::RateBased as u32, 3);
        assert_eq!(LogicType::FixedRate as u32, 4);
        assert_eq!(LogicType::Predictive as u32, 5);
        assert_eq!(LogicType::NearOptimal as u32, 6);
    }
}
