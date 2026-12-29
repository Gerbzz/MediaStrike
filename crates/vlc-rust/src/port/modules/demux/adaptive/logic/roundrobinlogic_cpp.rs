//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/RoundRobinLogic.cpp`
//! (and its paired declaration `modules/demux/adaptive/logic/RoundRobinLogic.hpp`).
//!
//! Upstream provenance: `videolan/vlc` — licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Implements the debugging round-robin adaptive bitrate (ABR) selection logic, which cycles
//! sequentially through all representations in an adaptation set, advancing to the next
//! representation every [`RoundRobinLogic::QUANTUM`] calls.

use crate::prelude::*;

/// Number of `get_next_representation` calls before advancing the representation index
/// (`RoundRobinLogic::QUANTUM = 2`).
pub const ROUND_ROBIN_QUANTUM: u64 = 2;

/// Adaptation logic algorithm classification (`AbstractAdaptationLogic::LogicType`).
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

/// Minimal representation descriptor mirroring `adaptive::playlist::BaseRepresentation`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseRepresentation {
    pub id: String,
    pub bandwidth: u64,
    pub width: u32,
    pub height: u32,
}

impl BaseRepresentation {
    /// Creates a new representation descriptor.
    pub fn new(id: impl Into<String>, bandwidth: u64) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width: 0,
            height: 0,
        }
    }

    /// Creates a new representation descriptor with video dimensions.
    pub fn with_resolution(
        id: impl Into<String>,
        bandwidth: u64,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            id: id.into(),
            bandwidth,
            width,
            height,
        }
    }
}

/// Minimal adaptation set container mirroring `adaptive::playlist::BaseAdaptationSet`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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

    /// Creates an adaptation set initialized with the given representations.
    pub fn from_representations(representations: Vec<BaseRepresentation>) -> Self {
        Self { representations }
    }

    /// Adds a representation to the adaptation set.
    pub fn add_representation(&mut self, rep: BaseRepresentation) {
        self.representations.push(rep);
    }

    /// Returns the ordered slice of representations (`getRepresentations()`).
    pub fn representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }

    /// Returns mutable access to the representation vector.
    pub fn representations_mut(&mut self) -> &mut Vec<BaseRepresentation> {
        &mut self.representations
    }
}

/// Interface mirroring `adaptive::logic::AbstractAdaptationLogic`.
pub trait AdaptationLogic {
    /// Selects the next representation from `adapt_set` given the optional `current` one.
    fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Observes a completed segment download (`IDownloadRateObserver::updateDownloadRate`).
    fn update_download_rate(
        &mut self,
        _id: &str,
        _size: usize,
        _time: VlcTick,
        _duration: VlcTick,
    ) {
    }

    /// Sets the maximum device display resolution (`setMaxDeviceResolution`).
    fn set_max_device_resolution(&mut self, max_width: i32, max_height: i32);
}

/// Debugging adaptation logic (`adaptive::logic::RoundRobinLogic`) that cycles through
/// available representations, staying on each for [`Self::QUANTUM`] calls before advancing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundRobinLogic {
    index: usize,
    call: u64,
    max_width: i32,
    max_height: i32,
}

impl Default for RoundRobinLogic {
    fn default() -> Self {
        Self::new()
    }
}

impl RoundRobinLogic {
    /// Number of calls per representation before advancing (`static const unsigned QUANTUM = 2`).
    pub const QUANTUM: u64 = ROUND_ROBIN_QUANTUM;

    /// Constructs a new `RoundRobinLogic` instance with `index = 0` and `call = 0`.
    pub fn new() -> Self {
        Self {
            index: 0,
            call: 0,
            max_width: 0,
            max_height: 0,
        }
    }

    /// Returns the current representation index.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Returns the total number of representation queries processed so far.
    pub fn call_count(&self) -> u64 {
        self.call
    }

    /// Resets the round-robin state (`index = 0`, `call = 0`).
    pub fn reset(&mut self) {
        self.index = 0;
        self.call = 0;
    }

    /// Returns the configured maximum device resolution `(max_width, max_height)`.
    pub fn max_device_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Sets the maximum device resolution (`AbstractAdaptationLogic::setMaxDeviceResolution`).
    pub fn set_max_device_resolution(&mut self, max_width: i32, max_height: i32) {
        self.max_width = max_width;
        self.max_height = max_height;
    }

    /// Advances the round-robin counter and returns the selected representation index for a
    /// list of `representation_count` items, or `None` when the list is empty.
    pub fn next_index(&mut self, representation_count: usize) -> Option<usize> {
        if representation_count == 0 {
            return None;
        }
        self.call = self.call.wrapping_add(1);
        if (self.call % Self::QUANTUM) == 0 {
            self.index = self.index.wrapping_add(1);
        }
        if self.index >= representation_count {
            self.index = 0;
        }
        Some(self.index)
    }

    /// Generic slice-based selection helper using the exact `RoundRobinLogic` stepping rules.
    pub fn select_from<'a, T>(&mut self, representations: &'a [T]) -> Option<&'a T> {
        let idx = self.next_index(representations.len())?;
        representations.get(idx)
    }

    /// Port of `RoundRobinLogic::getNextRepresentation(BaseAdaptationSet *, BaseRepresentation *)`.
    pub fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        _current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        self.select_from(adapt_set.representations())
    }
}

impl AdaptationLogic for RoundRobinLogic {
    fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        RoundRobinLogic::get_next_representation(self, adapt_set, current)
    }

    fn set_max_device_resolution(&mut self, max_width: i32, max_height: i32) {
        RoundRobinLogic::set_max_device_resolution(self, max_width, max_height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_set(count: usize) -> BaseAdaptationSet {
        let reps = (0..count)
            .map(|i| BaseRepresentation::new(format!("rep-{i}"), (i as u64 + 1) * 500_000))
            .collect();
        BaseAdaptationSet::from_representations(reps)
    }

    #[test]
    fn empty_adaptation_set_returns_none_and_does_not_advance() {
        let mut logic = RoundRobinLogic::new();
        let empty = BaseAdaptationSet::new();

        assert_eq!(RoundRobinLogic::QUANTUM, 2);
        assert!(logic.get_next_representation(&empty, None).is_none());
        assert_eq!(logic.call_count(), 0);
        assert_eq!(logic.index(), 0);
    }

    #[test]
    fn cycles_every_quantum_calls_and_wraps_around() {
        let mut logic = RoundRobinLogic::new();
        let set = sample_set(3);

        // Call 1: call=1 (odd) -> index stays 0
        // Call 2: call=2 (even) -> index increments to 1
        // Call 3: call=3 (odd) -> index stays 1
        // Call 4: call=4 (even) -> index increments to 2
        // Call 5: call=5 (odd) -> index stays 2
        // Call 6: call=6 (even) -> index increments to 3 -> wraps to 0
        // Call 7: call=7 (odd) -> index stays 0
        let expected_ids = [
            "rep-0", "rep-1", "rep-1", "rep-2", "rep-2", "rep-0", "rep-0",
        ];

        let actual_ids: Vec<&str> = (0..expected_ids.len())
            .map(|_| {
                logic
                    .get_next_representation(&set, None)
                    .expect("non-empty adaptation set")
                    .id
                    .as_str()
            })
            .collect();

        assert_eq!(actual_ids, expected_ids);
        assert_eq!(logic.call_count(), 7);
        assert_eq!(logic.index(), 0);
    }

    #[test]
    fn clamps_index_when_representation_count_shrinks() {
        let mut logic = RoundRobinLogic::new();
        let large = sample_set(4);

        // Advance to index 2 (call 4)
        for _ in 0..4 {
            assert!(logic.get_next_representation(&large, None).is_some());
        }
        assert_eq!(logic.index(), 2);

        // Shrink adaptation set to 2 items: index=2 is now >= len, so it resets to 0.
        let small = sample_set(2);
        let picked = logic.get_next_representation(&small, None).unwrap();
        assert_eq!(picked.id, "rep-0");
        assert_eq!(logic.index(), 0);
        assert_eq!(logic.call_count(), 5);
    }

    #[test]
    fn trait_and_reset_behavior() {
        let mut logic = RoundRobinLogic::new();
        let set = sample_set(2);

        AdaptationLogic::set_max_device_resolution(&mut logic, 1920, 1080);
        assert_eq!(logic.max_device_resolution(), (1920, 1080));

        let first = AdaptationLogic::get_next_representation(&mut logic, &set, None).unwrap();
        let second = AdaptationLogic::get_next_representation(&mut logic, &set, Some(first)).unwrap();
        assert_eq!(second.id, "rep-1");

        logic.reset();
        assert_eq!(logic.index(), 0);
        assert_eq!(logic.call_count(), 0);
    }
}
