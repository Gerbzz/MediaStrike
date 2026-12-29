//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BasePeriod.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/BasePeriod.cpp` (and `BasePeriod.h`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::Ordering;
use std::fmt;

use crate::prelude::*;

/// Identifier matching `adaptive::ID` (`modules/demux/adaptive/ID.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(String);

impl AdaptiveId {
    /// Constructs an `AdaptiveId` from a string slice.
    pub fn from_str_id(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Constructs an `AdaptiveId` from a numeric identifier (`ID(uint64_t)`).
    pub fn from_u64(id: u64) -> Self {
        Self(id.to_string())
    }

    /// Returns the string representation (`ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Adaptation-set role classification (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum RoleValue {
    #[default]
    Main = 0,
    Alternate = 1,
    Supplementary = 2,
    Commentary = 3,
    Dub = 4,
    Caption = 5,
    Subtitle = 6,
}

/// Adaptation-set role wrapper (`adaptive::playlist::Role`).
///
/// Upstream `Role::operator<(const Role &other)` compares `value > other.value`,
/// placing higher-discriminant roles (e.g., `Subtitle`, `Caption`) ahead of
/// `Main` when inserted via `BasePeriod::addAdaptationSet`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    /// Creates a new `Role` with the given `RoleValue`.
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    /// Returns the underlying `RoleValue`.
    pub const fn value(self) -> RoleValue {
        self.value
    }

    /// Returns `true` if this role is `RoleValue::Main` (`Role::isDefault()`).
    pub const fn is_default(self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    /// Returns `true` if the track may be auto-selected (`Role::autoSelectable()`).
    pub const fn auto_selectable(self) -> bool {
        matches!(
            self.value,
            RoleValue::Main | RoleValue::Alternate | RoleValue::Subtitle | RoleValue::Caption
        )
    }
}

impl Ord for Role {
    fn cmp(&self, other: &Self) -> Ordering {
        // Mirrors upstream `Role::operator<`: `self.value > other.value`.
        (other.value as u8).cmp(&(self.value as u8))
    }
}

impl PartialOrd for Role {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Lightweight handle representing the owning `BasePlaylist *` reference.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePlaylistRef {
    pub id: u64,
    pub url: String,
}

impl BasePlaylistRef {
    /// Creates a new playlist reference handle.
    pub fn new(id: u64, url: impl Into<String>) -> Self {
        Self { id, url: url.into() }
    }
}

/// Summary debug representation for an attached `AbstractSegmentBaseType` profile.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentProfileSummary {
    pub label: String,
}

impl SegmentProfileSummary {
    /// Creates a new segment profile summary label for debug output.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }

    /// Formats the debug line at the requested indentation depth.
    pub fn debug_line(&self, indent: usize) -> String {
        let mut line = " ".repeat(indent);
        line.push_str(&self.label);
        line
    }
}

/// Adaptation set entry managed by `BasePeriod` (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    id: AdaptiveId,
    role: Role,
    lang: String,
    pub description: String,
    segment_aligned: Option<bool>,
    bitswitch_able: Option<bool>,
}

impl BaseAdaptationSet {
    /// Constructs a new `BaseAdaptationSet` with the given identifier and default `Main` role.
    pub fn new(id: AdaptiveId) -> Self {
        Self {
            id,
            role: Role::new(RoleValue::Main),
            lang: String::new(),
            description: String::new(),
            segment_aligned: None,
            bitswitch_able: None,
        }
    }

    /// Returns the unique adaptation set identifier (`Unique::getID()`).
    pub fn get_id(&self) -> &AdaptiveId {
        &self.id
    }

    /// Updates the unique adaptation set identifier (`Unique::setID()`).
    pub fn set_id(&mut self, id: AdaptiveId) {
        self.id = id;
    }

    /// Returns the adaptation set role (`BaseAdaptationSet::getRole()`).
    pub const fn get_role(&self) -> Role {
        self.role
    }

    /// Sets the adaptation set role (`BaseAdaptationSet::setRole()`).
    pub fn set_role(&mut self, role: Role) {
        self.role = role;
    }

    /// Returns the language tag (`BaseAdaptationSet::getLang()`).
    pub fn get_lang(&self) -> &str {
        &self.lang
    }

    /// Sets the language tag (`BaseAdaptationSet::setLang()`).
    pub fn set_lang(&mut self, lang: impl Into<String>) {
        self.lang = lang.into();
    }

    /// Sets whether segments are aligned across representations.
    pub fn set_segment_aligned(&mut self, aligned: bool) {
        self.segment_aligned = Some(aligned);
    }

    /// Returns segment alignment state if configured.
    pub const fn is_segment_aligned(&self) -> Option<bool> {
        self.segment_aligned
    }

    /// Sets whether bit-switching is enabled across representations.
    pub fn set_bitswitch_able(&mut self, switchable: bool) {
        self.bitswitch_able = Some(switchable);
    }

    /// Returns bit-switching capability if configured.
    pub const fn is_bit_switchable(&self) -> Option<bool> {
        self.bitswitch_able
    }

    /// Produces debug lines for this adaptation set at `indent` spaces.
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut line = " ".repeat(indent);
        line.push_str("AdaptationSet");
        if self.id.is_valid() {
            line.push_str(" id=");
            line.push_str(self.id.as_str());
        }
        if !self.lang.is_empty() {
            line.push_str(" lang=");
            line.push_str(&self.lang);
        }
        vec![line]
    }
}

/// Adaptive streaming period (`adaptive::playlist::BasePeriod`).
///
/// Mirrors `modules/demux/adaptive/playlist/BasePeriod.cpp`:
/// - Initializes `duration = 0` and `start_time = 0` (`VLC_TICK_INVALID`).
/// - Maintains `adaptation_sets` ordered by `Role` (`adaptation_set.get_role() < s.get_role()`).
/// - Tracks insertion-order children (`child_indices`) corresponding to `SegmentInformation::childs`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePeriod {
    pub duration: VlcTick,
    pub start_time: VlcTick,
    adaptation_sets: Vec<BaseAdaptationSet>,
    child_indices: Vec<usize>,
    playlist: Option<BasePlaylistRef>,
    profile: Option<SegmentProfileSummary>,
}

impl BasePeriod {
    /// Creates a new `BasePeriod` bound to an optional owning playlist.
    ///
    /// Matches `BasePeriod::BasePeriod(BasePlaylist *playlist_)`:
    /// sets `duration = 0` and `start_time = 0`.
    pub fn new(playlist: Option<BasePlaylistRef>) -> Self {
        Self {
            duration: 0,
            start_time: 0,
            adaptation_sets: Vec::new(),
            child_indices: Vec::new(),
            playlist,
            profile: None,
        }
    }

    /// Returns the owning playlist handle (`BasePeriod::getPlaylist()`).
    pub fn get_playlist(&self) -> Option<&BasePlaylistRef> {
        self.playlist.as_ref()
    }

    /// Returns the optional segment profile (`SegmentInformation::getProfile()`).
    pub fn get_profile(&self) -> Option<&SegmentProfileSummary> {
        self.profile.as_ref()
    }

    /// Attaches or clears the segment profile summary used during debug dumps.
    pub fn set_profile(&mut self, profile: Option<SegmentProfileSummary>) {
        self.profile = profile;
    }

    /// Returns all adaptation sets in role-ordered sequence (`BasePeriod::getAdaptationSets()`).
    pub fn get_adaptation_sets(&self) -> &[BaseAdaptationSet] {
        &self.adaptation_sets
    }

    /// Returns mutable access to all adaptation sets.
    pub fn get_adaptation_sets_mut(&mut self) -> &mut [BaseAdaptationSet] {
        &mut self.adaptation_sets
    }

    /// Returns adaptation sets in raw insertion order (`SegmentInformation::childs`).
    pub fn childs(&self) -> Vec<&BaseAdaptationSet> {
        self.child_indices
            .iter()
            .filter_map(|&idx| self.adaptation_sets.get(idx))
            .collect()
    }

    /// Inserts an adaptation set sorted by `Role` (`BasePeriod::addAdaptationSet()`).
    ///
    /// Mirrors `std::find_if` with `adaptationSet->getRole() < s->getRole()`, inserting
    /// before the first matching element while appending to `childs` in insertion order.
    pub fn add_adaptation_set(&mut self, adaptation_set: BaseAdaptationSet) {
        let pos = self
            .adaptation_sets
            .iter()
            .position(|s| adaptation_set.get_role() < s.get_role())
            .unwrap_or(self.adaptation_sets.len());

        self.adaptation_sets.insert(pos, adaptation_set);

        for idx in &mut self.child_indices {
            if *idx >= pos {
                *idx += 1;
            }
        }
        self.child_indices.push(pos);
    }

    /// Finds an adaptation set by its `AdaptiveId` (`BasePeriod::getAdaptationSetByID()`).
    pub fn get_adaptation_set_by_id(&self, id: &AdaptiveId) -> Option<&BaseAdaptationSet> {
        self.adaptation_sets.iter().find(|s| s.get_id() == id)
    }

    /// Finds a mutable adaptation set by its `AdaptiveId`.
    pub fn get_adaptation_set_by_id_mut(
        &mut self,
        id: &AdaptiveId,
    ) -> Option<&mut BaseAdaptationSet> {
        self.adaptation_sets.iter_mut().find(|s| s.get_id() == id)
    }

    /// Emits indented debug lines for this period, its profile, and its adaptation sets
    /// (`BasePeriod::debug()`).
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        self.debug_with(indent, |line| lines.push(line.to_owned()));
        lines
    }

    /// Streams indented debug lines to a sink (`msg_Dbg` equivalent).
    pub fn debug_with<F>(&self, indent: usize, mut sink: F)
    where
        F: FnMut(&str),
    {
        let mut text = " ".repeat(indent);
        text.push_str("Period");
        sink(&text);

        let child_indent = indent.saturating_add(1);
        if let Some(profile) = self.get_profile() {
            let profile_line = profile.debug_line(child_indent);
            sink(&profile_line);
        }

        for adaptation_set in &self.adaptation_sets {
            for line in adaptation_set.debug(child_indent) {
                sink(&line);
            }
        }
    }

    /// Returns the period start tick (`BasePeriod::getPeriodStart()`).
    pub const fn get_period_start(&self) -> VlcTick {
        self.start_time
    }

    /// Returns the period duration tick (`BasePeriod::getPeriodDuration()`).
    pub const fn get_period_duration(&self) -> VlcTick {
        self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_ticks_and_playlist() {
        let playlist = BasePlaylistRef::new(42, "https://example.com/manifest.mpd");
        let mut period = BasePeriod::new(Some(playlist.clone()));

        assert_eq!(period.get_period_start(), 0);
        assert_eq!(period.get_period_duration(), 0);
        assert_eq!(period.get_playlist(), Some(&playlist));
        assert!(period.get_adaptation_sets().is_empty());

        period.start_time = vlc_tick_from_sec(10);
        period.duration = vlc_tick_from_ms(5_500);
        assert_eq!(period.get_period_start(), 10 * CLOCK_FREQ);
        assert_eq!(period.get_period_duration(), 5_500_000);
    }

    #[test]
    fn add_adaptation_set_orders_by_role_and_preserves_childs_insertion_order() {
        let mut period = BasePeriod::new(None);

        let mut main_video = BaseAdaptationSet::new(AdaptiveId::from_str_id("video-main"));
        main_video.set_role(Role::new(RoleValue::Main));

        let mut alt_audio = BaseAdaptationSet::new(AdaptiveId::from_str_id("audio-alt"));
        alt_audio.set_role(Role::new(RoleValue::Alternate));

        let mut subtitles = BaseAdaptationSet::new(AdaptiveId::from_str_id("subs-en"));
        subtitles.set_role(Role::new(RoleValue::Subtitle));

        let mut main_audio = BaseAdaptationSet::new(AdaptiveId::from_str_id("audio-main"));
        main_audio.set_role(Role::new(RoleValue::Main));

        period.add_adaptation_set(main_video);
        period.add_adaptation_set(alt_audio);
        period.add_adaptation_set(subtitles);
        period.add_adaptation_set(main_audio);

        // Upstream Role::operator< orders higher RoleValue discriminants first,
        // preserving FIFO order among equal roles.
        let ordered_ids: Vec<&str> = period
            .get_adaptation_sets()
            .iter()
            .map(|s| s.get_id().as_str())
            .collect();
        assert_eq!(
            ordered_ids,
            vec!["subs-en", "audio-alt", "video-main", "audio-main"]
        );

        // `childs` preserves exact insertion order.
        let child_ids: Vec<&str> = period
            .childs()
            .into_iter()
            .map(|s| s.get_id().as_str())
            .collect();
        assert_eq!(
            child_ids,
            vec!["video-main", "audio-alt", "subs-en", "audio-main"]
        );
    }

    #[test]
    fn lookup_by_id_returns_matching_adaptation_set_or_none() {
        let mut period = BasePeriod::new(None);

        let mut first = BaseAdaptationSet::new(AdaptiveId::from_u64(101));
        first.set_lang("en");
        let mut second = BaseAdaptationSet::new(AdaptiveId::from_u64(202));
        second.set_lang("fr");

        period.add_adaptation_set(first);
        period.add_adaptation_set(second);

        let found = period
            .get_adaptation_set_by_id(&AdaptiveId::from_u64(202))
            .expect("expected adaptation set 202");
        assert_eq!(found.get_lang(), "fr");

        assert!(period
            .get_adaptation_set_by_id(&AdaptiveId::from_u64(999))
            .is_none());
    }

    #[test]
    fn debug_formats_period_profile_and_adaptation_sets_with_indentation() {
        let mut period = BasePeriod::new(None);
        period.set_profile(Some(SegmentProfileSummary::new("SegmentTemplate")));

        let mut aset = BaseAdaptationSet::new(AdaptiveId::from_str_id("1"));
        aset.set_lang("de");
        period.add_adaptation_set(aset);

        let lines = period.debug(2);
        assert_eq!(
            lines,
            vec![
                "  Period".to_string(),
                "   SegmentTemplate".to_string(),
                "   AdaptationSet id=1 lang=de".to_string(),
            ]
        );
    }
}
