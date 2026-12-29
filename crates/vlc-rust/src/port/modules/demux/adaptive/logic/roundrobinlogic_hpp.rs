//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/logic/RoundRobinLogic.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/logic/RoundRobinLogic.hpp`
//!   (and matching state-transition contract in `RoundRobinLogic.cpp`)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), consistent with
//!   `videolan/vlc`.
//!
//! Note: Upstream wraps `RoundRobinLogic` under `#ifdef ADAPTIVE_DEBUGGING_LOGIC`.
//! This module provides the safe, pure-Rust representation of the round-robin
//! adaptation logic unconditionally for deterministic testing and integration.

use crate::prelude::VlcTick;

/// Number of `get_next_representation` calls before advancing to the next
/// representation index (`RoundRobinLogic::QUANTUM = 2` upstream).
pub const QUANTUM: u32 = RoundRobinLogic::QUANTUM;

/// Adaptation logic classification matching `AbstractAdaptationLogic::LogicType`.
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

/// Minimal representation descriptor mirroring `adaptive::playlist::BaseRepresentation`
/// for self-contained adaptation-logic selection.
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

    /// Sets the video dimensions for this representation.
    pub fn with_resolution(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
}

/// Minimal adaptation set container mirroring `adaptive::playlist::BaseAdaptationSet`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseAdaptationSet {
    representations: Vec<BaseRepresentation>,
}

impl BaseAdaptationSet {
    /// Creates a new adaptation set from a list of representations.
    pub fn new(representations: Vec<BaseRepresentation>) -> Self {
        Self { representations }
    }

    /// Returns all representations in the adaptation set (`getRepresentations()`).
    pub fn get_representations(&self) -> &[BaseRepresentation] {
        &self.representations
    }

    /// Appends a representation to the adaptation set.
    pub fn push(&mut self, representation: BaseRepresentation) {
        self.representations.push(representation);
    }
}

/// Abstract adaptation logic interface mirroring `adaptive::logic::AbstractAdaptationLogic`.
pub trait AdaptationLogic {
    /// Selects the next representation from `adapt_set` given the `current` representation.
    fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation>;

    /// Observes a completed segment download (`IDownloadRateObserver::updateDownloadRate`).
    fn update_download_rate(
        &mut self,
        _id: &str,
        _bytes: usize,
        _duration: VlcTick,
        _offset: VlcTick,
    ) {
    }

    /// Configures maximum target device resolution (`setMaxDeviceResolution`).
    fn set_max_device_resolution(&mut self, width: i32, height: i32);
}

/// Debugging adaptation logic that cycles sequentially through available
/// representations every [`RoundRobinLogic::QUANTUM`] invocations.
///
/// Mirrors `adaptive::logic::RoundRobinLogic` from
/// `modules/demux/adaptive/logic/RoundRobinLogic.hpp`.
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
    /// Upstream `static const unsigned QUANTUM = 2;`.
    pub const QUANTUM: u32 = 2;

    /// Constructs a new `RoundRobinLogic` with `index = 0` and `call = 0`.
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

    /// Returns the cumulative number of non-empty selection calls made so far.
    pub fn call_count(&self) -> u64 {
        self.call
    }

    /// Returns the configured maximum device resolution `(max_width, max_height)`.
    pub fn max_device_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }

    /// Sets the maximum device resolution (`AbstractAdaptationLogic::setMaxDeviceResolution`).
    pub fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        self.max_width = width;
        self.max_height = height;
    }

    /// Resets the round-robin index and call counter to zero.
    pub fn reset(&mut self) {
        self.index = 0;
        self.call = 0;
    }

    /// Computes the next representation index for a slice of length `count`.
    ///
    /// Returns `None` when `count == 0` without advancing `call` or `index`,
    /// matching `if (adaptSet->getRepresentations().size() == 0) return nullptr;`.
    pub fn next_index(&mut self, count: usize) -> Option<usize> {
        if count == 0 {
            return None;
        }
        self.call = self.call.wrapping_add(1);
        if (self.call % u64::from(Self::QUANTUM)) == 0 {
            self.index += 1;
        }
        if self.index >= count {
            self.index = 0;
        }
        Some(self.index)
    }

    /// Selects the next representation from an arbitrary slice of representations.
    pub fn select_from_slice<'a, R>(
        &mut self,
        representations: &'a [R],
        _current: Option<&R>,
    ) -> Option<&'a R> {
        let idx = self.next_index(representations.len())?;
        representations.get(idx)
    }

    /// Mirrors `RoundRobinLogic::getNextRepresentation(BaseAdaptationSet *, BaseRepresentation *)`.
    pub fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        self.select_from_slice(adapt_set.get_representations(), current)
    }
}

impl AdaptationLogic for RoundRobinLogic {
    fn get_next_representation<'a>(
        &mut self,
        adapt_set: &'a BaseAdaptationSet,
        current: Option<&'a BaseRepresentation>,
    ) -> Option<&'a BaseRepresentation> {
        RoundRobinLogic::get_next_representation(self, adapt_set, current)
    }

    fn set_max_device_resolution(&mut self, width: i32, height: i32) {
        RoundRobinLogic::set_max_device_resolution(self, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_set(count: usize) -> BaseAdaptationSet {
        let reps = (0..count)
            .map(|i| BaseRepresentation::new(format!("rep-{i}"), (i as u64 + 1) * 500_000))
            .collect();
        BaseAdaptationSet::new(reps)
    }

    #[test]
    fn empty_adaptation_set_returns_none_without_advancing_state() {
        let mut logic = RoundRobinLogic::new();
        let empty = BaseAdaptationSet::default();

        assert_eq!(RoundRobinLogic::QUANTUM, 2);
        assert!(logic.get_next_representation(&empty, None).is_none());
        assert_eq!(logic.call_count(), 0);
        assert_eq!(logic.index(), 0);
    }

    #[test]
    fn round_robin_advances_every_quantum_and_wraps() {
        let mut logic = RoundRobinLogic::new();
        let adapt_set = sample_set(3);

        // Call 1: call=1 (odd) -> index stays 0
        // Call 2: call=2 (even) -> index=1
        // Call 3: call=3 (odd) -> index stays 1
        // Call 4: call=4 (even) -> index=2
        // Call 5: call=5 (odd) -> index stays 2
        // Call 6: call=6 (even) -> index wraps to 0
        // Call 7: call=7 (odd) -> index stays 0
        let expected_ids = ["rep-0", "rep-1", "rep-1", "rep-2", "rep-2", "rep-0", "rep-0"];
        let mut current: Option<&BaseRepresentation> = None;

        for expected in expected_ids {
            let next = logic.get_next_representation(&adapt_set, current);
            let rep = next.expect("non-empty set must yield a representation");
            assert_eq!(rep.id, expected);
            current = Some(rep);
        }
        assert_eq!(logic.call_count(), 7);
        assert_eq!(logic.index(), 0);
    }

    #[test]
    fn single_representation_clamps_index_to_zero() {
        let mut logic = RoundRobinLogic::new();
        let adapt_set = sample_set(1);

        for expected_call in 1..=5 {
            let rep = logic
                .get_next_representation(&adapt_set, None)
                .expect("single-item set must yield rep-0");
            assert_eq!(rep.id, "rep-0");
            assert_eq!(logic.index(), 0);
            assert_eq!(logic.call_count(), expected_call);
        }
    }

    #[test]
    fn trait_interface_and_resolution_configuration() {
        let mut logic = RoundRobinLogic::new();
        let adapt_set = sample_set(2);

        AdaptationLogic::set_max_device_resolution(&mut logic, 1920, 1080);
        assert_eq!(logic.max_device_resolution(), (1920, 1080));
        AdaptationLogic::update_download_rate(&mut logic, "seg-1", 1024, 1_000_000, 0);

        let first = AdaptationLogic::get_next_representation(&mut logic, &adapt_set, None)
            .map(|r| r.id.as_str());
        let second = AdaptationLogic::get_next_representation(&mut logic, &adapt_set, None)
            .map(|r| r.id.as_str());
        assert_eq!(first, Some("rep-0"));
        assert_eq!(second, Some("rep-1"));

        logic.reset();
        assert_eq!(logic.index(), 0);
        assert_eq!(logic.call_count(), 0);
    }
}
