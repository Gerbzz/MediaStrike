//! Pure-Rust port of `videolan/vlc` header `modules/demux/adaptive/logic/AlwaysBestAdaptationLogic.h`.
//!
//! Original C++ copyright:
//! Copyright (C) 2010 - 2011 Klagenfurt University
//! Authors: Christopher Mueller, Christian Timmerer
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Identifier for an adaptive stream segment or track (`adaptive::ID`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct StreamId(pub String);

impl StreamId {
    /// Creates a new stream identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

/// Adaptive streaming representation descriptor (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseRepresentation {
    pub id: String,
    pub bandwidth: u64,
    pub width: i32,
    pub height: i32,
}

impl BaseRepresentation {
    /// Creates a new representation with the given identifier, bandwidth (bps), and resolution.
    pub fn new(id: impl Into<String>, bandwidth: u64, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
        }
    }

    /// Returns the nominal bandwidth in bits per second.
    pub fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Returns the coded video width in pixels (or `0` for non-video).
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Returns the coded video height in pixels (or `0` for non-video).
    pub fn height(&self) -> i32 {
        self.height
    }
}

/// Collection of representations belonging to a single media track (`adaptive::playlist::BaseAdaptationSet`).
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

    /// Builds an adaptation set from representations, sorted by ascending bandwidth.
    pub fn from_representations(mut representations: Vec<BaseRepresentation>) -> Self {
        representations.sort_by_key(|rep| rep.bandwidth);
        Self { representations }
    }

    /// Adds a representation while maintaining ascending bandwidth order.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
        self.representations.sort_by_key(|r| r.bandwidth);
    }

    /// Returns the ordered slice of representations in this adaptation set.
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }
}

/// Supported adaptive bit-rate selection algorithms (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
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

/// Common interface implemented by adaptive bitrate selection strategies (`AbstractAdaptationLogic`).
pub trait AdaptationLogic {
    /// Selects the next representation for `adapt_set` given an optional `current` representation.
    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Notifies the adaptation logic of a completed chunk download measurement.
    fn update_download_rate(
        &mut self,
        _id: &StreamId,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }

    /// Configures the maximum allowed device video resolution (`<= 0` means unconstrained).
    fn set_max_device_resolution(&mut self, width: i32, height: i32);

    /// Returns the concrete algorithm variant.
    fn logic_type(&self) -> LogicType;
}

/// Adaptation logic that always picks the highest-bandwidth representation
/// fitting within the configured maximum device resolution (`AlwaysBestAdaptationLogic`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlwaysBestAdaptationLogic {
    object_label: Option<String>,
    max_width: i32,
    max_height: i32,
}

impl Default for AlwaysBestAdaptationLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl AlwaysBestAdaptationLogic {
    /// Constructs a new `AlwaysBestAdaptationLogic` with unconstrained device resolution.
    pub fn new() -> Self {
        Self {
            object_label: None,
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Constructs a new `AlwaysBestAdaptationLogic` associated with a VLC object label.
    pub fn with_object(object_label: impl Into<String>) -> Self {
        Self {
            object_label: Some(object_label.into()),
            max_width: i32::MAX,
            max_height: i32::MAX,
        }
    }

    /// Returns the associated VLC object label, if any.
    pub fn object_label(&self) -> Option<&str> {
        self.object_label.as_deref()
    }

    /// Returns the configured maximum width and height constraints.
    pub fn max_device_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Sets the maximum device resolution (`<= 0` resets that axis to `i32::MAX`).
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = if width > 0 { width } else { i32::MAX };
        self.max_height = if height > 0 { height } else { i32::MAX };
    }

    /// Selects the highest representation in `adapt_set` whose dimensions fit within
    /// `(max_width, max_height)`, falling back to the lowest representation if none fit,
    /// or `None` if the adaptation set is empty.
    pub fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        _current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        let reps = adapt_set.representations();
        for rep in reps.iter().rev() {
            if rep.width() <= self.max_width && rep.height() <= self.max_height {
                return Some(rep);
            }
        }
        reps.first()
    }
}

impl AdaptationLogic for AlwaysBestAdaptationLogic {
    fn get_next_representation<'a>(
        &self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        AlwaysBestAdaptationLogic::get_next_representation(self, adapt_set, current)
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        AlwaysBestAdaptationLogic::set_max_device_resolution(self, width, height);
    }

    fn logic_type(&self) -> LogicType {
        LogicType::AlwaysBest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_set() -> BaseAdaptationSet {
        BaseAdaptationSet::from_representations(vec![
            BaseRepresentation::new("1080p", 5_000_000, 1920, 1080),
            BaseRepresentation::new("360p", 800_000, 640, 360),
            BaseRepresentation::new("720p", 2_500_000, 1280, 720),
        ])
    }

    #[test]
    fn selects_highest_unconstrained_representation() {
        let logic = AlwaysBestAdaptationLogic::with_object("adaptive");
        let set = sample_set();
        let lowest = set.representations().first();

        assert_eq!(logic.object_label(), Some("adaptive"));
        assert_eq!(logic.max_device_resolution(), (i32::MAX, i32::MAX));
        assert_eq!(logic.logic_type(), LogicType::AlwaysBest);

        let chosen = logic.get_next_representation(&set, lowest).unwrap();
        assert_eq!(chosen.id, "1080p");
        assert_eq!(chosen.bandwidth(), 5_000_000);
    }

    #[test]
    fn respects_max_device_resolution_and_falls_back_to_lowest() {
        let mut logic = AlwaysBestAdaptationLogic::new();
        let set = sample_set();

        logic.set_max_device_resolution(1280, 720);
        let chosen = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(chosen.id, "720p");

        // When all representations exceed max resolution, selector falls back to lowest.
        logic.set_max_device_resolution(320, 240);
        let fallback = logic.get_next_representation(&set, None).unwrap();
        assert_eq!(fallback.id, "360p");

        // Non-positive dimensions reset to unconstrained i32::MAX.
        logic.set_max_device_resolution(0, -1);
        assert_eq!(logic.max_device_resolution(), (i32::MAX, i32::MAX));
        assert_eq!(logic.get_next_representation(&set, None).unwrap().id, "1080p");
    }

    #[test]
    fn handles_empty_adaptation_set_and_trait_dispatch() {
        let mut logic = AlwaysBestAdaptationLogic::new();
        let empty = BaseAdaptationSet::new();

        let iface: &mut dyn AdaptationLogic = &mut logic;
        iface.update_download_rate(
            &StreamId::new("video"),
            1024,
            vlc_tick_from_ms(50),
            vlc_tick_from_sec(2),
        );
        assert!(iface.get_next_representation(&empty, None).is_none());
    }
}
