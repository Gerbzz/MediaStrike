//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BasePeriod.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/adaptive/playlist/BasePeriod.h` (Klagenfurt University, 2010–2011;
//!   authors Christopher Mueller, Christian Timmerer; VideoLAN / VLC authors)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   or GNU General Public License v2.0 or later (`GPL-2.0-or-later`).
//!
//! Represents an adaptive streaming playlist period (`adaptive::playlist::BasePeriod`),
//! inheriting `SegmentInformation` properties and managing an ordered collection of
//! `BaseAdaptationSet` entries alongside period start time, duration, and owning playlist.

use std::cmp::Ordering;
use std::fmt;

use crate::prelude::*;

/// Identifier matching `adaptive::ID` (`modules/demux/adaptive/ID.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct ID(String);

impl ID {
    /// Creates an `ID` from a string identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Creates a numeric `ID` formatted as decimal text, matching `ID(uint64_t)`.
    pub fn from_u64(id: u64) -> Self {
        Self(id.to_string())
    }

    /// Returns the underlying identifier string (`ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for ID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Adaptation set role discriminant (`adaptive::playlist::Role::Value`).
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

/// Adaptation set role wrapper (`adaptive::playlist::Role`).
///
/// Ordering mirrors upstream `Role::operator<` (`return value > other.value`),
/// placing higher-discriminant roles (e.g., `Subtitle`) before `Main` when inserted
/// via `BasePeriod::add_adaptation_set`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    /// Creates a `Role` from a `RoleValue`.
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    /// Returns the underlying `RoleValue`.
    pub const fn value(self) -> RoleValue {
        self.value
    }

    /// Returns `true` if the role is `RoleValue::Main` (`Role::isDefault()`).
    pub const fn is_default(self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    /// Returns `true` for roles that may be auto-selected (`Role::autoSelectable()`).
    pub const fn auto_selectable(self) -> bool {
        matches!(
            self.value,
            RoleValue::Main | RoleValue::Alternate | RoleValue::Subtitle | RoleValue::Caption
        )
    }
}

impl Ord for Role {
    fn cmp(&self, other: &Self) -> Ordering {
        // Matches C++ `Role::operator<` returning `self.value > other.value`.
        (other.value as u8).cmp(&(self.value as u8))
    }
}

impl PartialOrd for Role {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Lightweight playlist metadata corresponding to `adaptive::playlist::BasePlaylist`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePlaylist {
    pub url: String,
    pub duration: VlcTick,
    pub min_update_period: VlcTick,
    pub is_live: bool,
}

impl BasePlaylist {
    /// Creates a new `BasePlaylist` descriptor with default timings.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            duration: VLC_TICK_INVALID,
            min_update_period: VLC_TICK_INVALID,
            is_live: false,
        }
    }
}

/// Adaptation set entry managed by `BasePeriod` (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub id: ID,
    pub role: Role,
    pub lang: String,
    pub description: String,
    pub segment_aligned: Option<bool>,
    pub bitswitch_able: Option<bool>,
}

impl BaseAdaptationSet {
    /// Creates a new `BaseAdaptationSet` with the given identifier and role.
    pub fn new(id: ID, role: Role) -> Self {
        Self {
            id,
            role,
            lang: String::new(),
            description: String::new(),
            segment_aligned: None,
            bitswitch_able: None,
        }
    }

    /// Returns the adaptation set's `ID` (`Unique::getID()`).
    pub fn get_id(&self) -> &ID {
        &self.id
    }

    /// Sets the adaptation set's `ID` (`Unique::setID()`).
    pub fn set_id(&mut self, id: ID) {
        self.id = id;
    }

    /// Returns the adaptation set's `Role` (`BaseAdaptationSet::getRole()`).
    pub fn get_role(&self) -> &Role {
        &self.role
    }

    /// Sets the adaptation set's `Role` (`BaseAdaptationSet::setRole()`).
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

    /// Formats a debug description line at the requested indentation level.
    pub fn debug(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        if self.lang.is_empty() {
            format!("{pad}AdaptationSet id={} role={:?}", self.id, self.role.value())
        } else {
            format!(
                "{pad}AdaptationSet id={} role={:?} lang={}",
                self.id,
                self.role.value(),
                self.lang
            )
        }
    }
}

/// Common segment information interface (`adaptive::playlist::SegmentInformation`).
pub trait SegmentInformation {
    /// Returns the period start timestamp (`getPeriodStart()`).
    fn get_period_start(&self) -> VlcTick;

    /// Returns the period duration (`getPeriodDuration()`).
    fn get_period_duration(&self) -> VlcTick;

    /// Returns the owning playlist, if attached (`getPlaylist()`).
    fn get_playlist(&self) -> Option<&BasePlaylist>;
}

/// Period node in an adaptive streaming manifest (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasePeriod {
    /// Period duration in VLC ticks (`BasePeriod::duration`).
    pub duration: VlcTick,
    /// Period start time in VLC ticks (`BasePeriod::startTime`).
    pub start_time: VlcTick,
    adaptation_sets: Vec<BaseAdaptationSet>,
    playlist: Option<BasePlaylist>,
}

impl Default for BasePeriod {
    fn default() -> Self {
        Self::new(None)
    }
}

impl BasePeriod {
    /// Constructs a `BasePeriod` attached to an optional `BasePlaylist` (`BasePeriod(BasePlaylist *)`).
    ///
    /// Initializes `duration` and `start_time` to `0`, matching upstream `BasePeriod.cpp`.
    pub fn new(playlist: Option<BasePlaylist>) -> Self {
        Self {
            duration: 0,
            start_time: 0,
            adaptation_sets: Vec::new(),
            playlist,
        }
    }

    /// Returns an immutable slice of all `BaseAdaptationSet` entries (`getAdaptationSets()`).
    pub fn get_adaptation_sets(&self) -> &[BaseAdaptationSet] {
        &self.adaptation_sets
    }

    /// Looks up a `BaseAdaptationSet` by `ID` (`getAdaptationSetByID(const ID &)`).
    pub fn get_adaptation_set_by_id(&self, id: &ID) -> Option<&BaseAdaptationSet> {
        self.adaptation_sets.iter().find(|set| set.get_id() == id)
    }

    /// Looks up a mutable `BaseAdaptationSet` by `ID`.
    pub fn get_adaptation_set_by_id_mut(&mut self, id: &ID) -> Option<&mut BaseAdaptationSet> {
        self.adaptation_sets.iter_mut().find(|set| set.get_id() == id)
    }

    /// Inserts a `BaseAdaptationSet` ordered by `Role` (`addAdaptationSet(BaseAdaptationSet *)`).
    ///
    /// Inserts before the first existing set where `adaptation_set.role < existing.role`,
    /// preserving insertion order among sets with equal roles.
    pub fn add_adaptation_set(&mut self, adaptation_set: BaseAdaptationSet) {
        let insert_idx = self
            .adaptation_sets
            .iter()
            .position(|existing| adaptation_set.get_role() < existing.get_role())
            .unwrap_or(self.adaptation_sets.len());
        self.adaptation_sets.insert(insert_idx, adaptation_set);
    }

    /// Formats a human-readable debug dump of the period and its adaptation sets (`debug()`).
    pub fn debug(&self, indent: usize) -> String {
        let mut lines = Vec::with_capacity(1 + self.adaptation_sets.len());
        lines.push(format!("{}Period", " ".repeat(indent)));
        for set in &self.adaptation_sets {
            lines.push(set.debug(indent + 1));
        }
        lines.join("\n")
    }

    /// Returns the period start timestamp (`getPeriodStart() const override`).
    pub fn get_period_start(&self) -> VlcTick {
        self.start_time
    }

    /// Returns the period duration (`getPeriodDuration() const override`).
    pub fn get_period_duration(&self) -> VlcTick {
        self.duration
    }

    /// Returns a reference to the owning `BasePlaylist`, if present (`getPlaylist() const override`).
    pub fn get_playlist(&self) -> Option<&BasePlaylist> {
        self.playlist.as_ref()
    }
}

impl SegmentInformation for BasePeriod {
    fn get_period_start(&self) -> VlcTick {
        BasePeriod::get_period_start(self)
    }

    fn get_period_duration(&self) -> VlcTick {
        BasePeriod::get_period_duration(self)
    }

    fn get_playlist(&self) -> Option<&BasePlaylist> {
        BasePeriod::get_playlist(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_period_defaults_and_segment_info_trait() {
        let mut playlist = BasePlaylist::new("https://example.invalid/manifest.mpd");
        playlist.duration = vlc_tick_from_sec(120);

        let mut period = BasePeriod::new(Some(playlist));
        assert_eq!(period.start_time, 0);
        assert_eq!(period.duration, 0);
        assert!(period.get_adaptation_sets().is_empty());

        period.start_time = vlc_tick_from_sec(10);
        period.duration = vlc_tick_from_sec(30);

        let seg_info: &dyn SegmentInformation = &period;
        assert_eq!(seg_info.get_period_start(), vlc_tick_from_sec(10));
        assert_eq!(seg_info.get_period_duration(), vlc_tick_from_sec(30));
        assert_eq!(
            seg_info.get_playlist().map(|p| p.url.as_str()),
            Some("https://example.invalid/manifest.mpd")
        );
    }

    #[test]
    fn add_adaptation_set_orders_by_role_and_keeps_fifo_within_role() {
        let mut period = BasePeriod::new(None);
        period.add_adaptation_set(BaseAdaptationSet::new(
            ID::new("main-1"),
            Role::new(RoleValue::Main),
        ));
        period.add_adaptation_set(BaseAdaptationSet::new(
            ID::new("sub-1"),
            Role::new(RoleValue::Subtitle),
        ));
        period.add_adaptation_set(BaseAdaptationSet::new(
            ID::new("alt-1"),
            Role::new(RoleValue::Alternate),
        ));
        period.add_adaptation_set(BaseAdaptationSet::new(
            ID::new("main-2"),
            Role::new(RoleValue::Main),
        ));

        let ids: Vec<&str> = period
            .get_adaptation_sets()
            .iter()
            .map(|s| s.get_id().as_str())
            .collect();
        assert_eq!(ids, vec!["sub-1", "alt-1", "main-1", "main-2"]);
    }

    #[test]
    fn get_adaptation_set_by_id_lookup() {
        let mut period = BasePeriod::new(None);
        let mut audio = BaseAdaptationSet::new(ID::from_u64(42), Role::new(RoleValue::Alternate));
        audio.set_lang("en");
        period.add_adaptation_set(audio);

        let found = period.get_adaptation_set_by_id(&ID::from_u64(42));
        assert!(found.is_some());
        assert_eq!(found.unwrap().get_lang(), "en");
        assert!(period.get_adaptation_set_by_id(&ID::new("missing")).is_none());
    }

    #[test]
    fn debug_formats_period_and_indented_children() {
        let mut period = BasePeriod::new(None);
        let mut set = BaseAdaptationSet::new(ID::new("v0"), Role::new(RoleValue::Main));
        set.set_lang("und");
        period.add_adaptation_set(set);

        let dump = period.debug(2);
        let lines: Vec<&str> = dump.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "  Period");
        assert_eq!(lines[1], "   AdaptationSet id=v0 role=Main lang=und");
    }
}
