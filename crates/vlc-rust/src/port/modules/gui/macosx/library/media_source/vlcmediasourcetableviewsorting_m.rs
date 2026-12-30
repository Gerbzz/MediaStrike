//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/media-source/VLCMediaSourceTableViewSorting.m`
//! (with public interface from `VLCMediaSourceTableViewSorting.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (GPL-2.0-or-later; project-wide VLC provenance:
//!   LGPL-2.1-or-later / GPL-2.0-or-later).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::Hash;

use crate::prelude::*;

/// Comparison strategy applied to a [`SortDescriptor`], mirroring Foundation's
/// `NSSortDescriptor` selector semantics (`compare:`, `caseInsensitiveCompare:`,
/// and `localizedStandardCompare:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SortComparison {
    /// Standard value / lexicographical comparison (`compare:`).
    #[default]
    Standard,
    /// Case-insensitive Unicode-lowercase comparison for strings.
    CaseInsensitive,
    /// Case-insensitive natural/numeric string comparison (`"2" < "10"`).
    Natural,
}

/// Sortable field value extracted for an item during table sorting.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SortValue {
    /// Missing / `nil` metadata value.
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    String(String),
    Coords { x: i32, y: i32 },
}

impl SortValue {
    /// Returns the ordering family rank so heterogeneous comparisons remain
    /// strictly total and transitive.
    const fn family_rank(&self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Bool(_) => 1,
            Self::Int(_) | Self::UInt(_) => 2,
            Self::Float(_) => 3,
            Self::String(_) => 4,
            Self::Coords { .. } => 5,
        }
    }

    /// Compares two [`SortValue`] instances in ascending order under `mode`.
    /// `SortValue::Null` always sorts before non-null values.
    pub fn compare(&self, other: &Self, mode: SortComparison) -> Ordering {
        match (self, other) {
            (Self::Null, Self::Null) => Ordering::Equal,
            (Self::Null, _) => Ordering::Less,
            (_, Self::Null) => Ordering::Greater,
            (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
            (Self::Int(a), Self::Int(b)) => a.cmp(b),
            (Self::UInt(a), Self::UInt(b)) => a.cmp(b),
            (Self::Int(a), Self::UInt(b)) => i128::from(*a).cmp(&i128::from(*b)),
            (Self::UInt(a), Self::Int(b)) => i128::from(*a).cmp(&i128::from(*b)),
            (Self::Float(a), Self::Float(b)) => a.total_cmp(b),
            (Self::String(a), Self::String(b)) => match mode {
                SortComparison::Standard => a.cmp(b),
                SortComparison::CaseInsensitive => cmp_case_insensitive(a, b),
                SortComparison::Natural => cmp_natural_case_insensitive(a, b),
            },
            (Self::Coords { x: ax, y: ay }, Self::Coords { x: bx, y: by }) => {
                ax.cmp(bx).then_with(|| ay.cmp(by))
            }
            _ => self.family_rank().cmp(&other.family_rank()),
        }
    }
}

impl From<VlcValue> for SortValue {
    fn from(value: VlcValue) -> Self {
        match value {
            VlcValue::Bool(v) => Self::Bool(v),
            VlcValue::Int(v) => Self::Int(v),
            VlcValue::Float(v) => Self::Float(f64::from(v)),
            VlcValue::String(v) => Self::String(v),
            VlcValue::Coords { x, y } => Self::Coords { x, y },
            VlcValue::Void => Self::Null,
        }
    }
}

impl From<bool> for SortValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i32> for SortValue {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<i64> for SortValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u32> for SortValue {
    fn from(value: u32) -> Self {
        Self::UInt(u64::from(value))
    }
}

impl From<u64> for SortValue {
    fn from(value: u64) -> Self {
        Self::UInt(value)
    }
}

impl From<f32> for SortValue {
    fn from(value: f32) -> Self {
        Self::Float(f64::from(value))
    }
}

impl From<f64> for SortValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<String> for SortValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for SortValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl<T: Into<SortValue>> From<Option<T>> for SortValue {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(v) => v.into(),
            None => Self::Null,
        }
    }
}

/// Pure-Rust representation of an `NSSortDescriptor` binding a metadata key,
/// sort direction, and string comparison mode.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SortDescriptor {
    key: String,
    ascending: bool,
    comparison: SortComparison,
}

impl SortDescriptor {
    /// Creates a new sort descriptor with [`SortComparison::Standard`].
    pub fn new(key: impl Into<String>, ascending: bool) -> Self {
        Self {
            key: key.into(),
            ascending,
            comparison: SortComparison::Standard,
        }
    }

    /// Creates a new sort descriptor with an explicit [`SortComparison`].
    pub fn with_comparison(
        key: impl Into<String>,
        ascending: bool,
        comparison: SortComparison,
    ) -> Self {
        Self {
            key: key.into(),
            ascending,
            comparison,
        }
    }

    /// Convenience constructor for an ascending [`SortComparison::Standard`] descriptor.
    pub fn ascending(key: impl Into<String>) -> Self {
        Self::new(key, true)
    }

    /// Convenience constructor for a descending [`SortComparison::Standard`] descriptor.
    pub fn descending(key: impl Into<String>) -> Self {
        Self::new(key, false)
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn ascending_order(&self) -> bool {
        self.ascending
    }

    pub fn comparison(&self) -> SortComparison {
        self.comparison
    }

    /// Returns a copy of this descriptor with its sort direction flipped,
    /// matching `-[NSSortDescriptor reversedSortDescriptor]`.
    pub fn reversed(&self) -> Self {
        Self {
            key: self.key.clone(),
            ascending: !self.ascending,
            comparison: self.comparison,
        }
    }

    /// Compares two extracted [`SortValue`]s according to this descriptor's
    /// comparison mode and direction.
    pub fn compare_values(&self, left: &SortValue, right: &SortValue) -> Ordering {
        let ord = left.compare(right, self.comparison);
        if self.ascending { ord } else { ord.reverse() }
    }

    /// Compares two per-item cached key-value dictionaries by `self.key`,
    /// mirroring `[descriptor compareObject:leftDict toObject:rightDict]`.
    pub fn compare_maps(
        &self,
        left: &HashMap<String, SortValue>,
        right: &HashMap<String, SortValue>,
    ) -> Ordering {
        let left_val = left.get(&self.key).unwrap_or(&SortValue::Null);
        let right_val = right.get(&self.key).unwrap_or(&SortValue::Null);
        self.compare_values(left_val, right_val)
    }
}

/// Browse table sorting helper (`VLCMediaSourceTableViewSorting`).
///
/// Descriptors are applied in array order: the first is the primary sort, and
/// each subsequent descriptor breaks ties left by the preceding ones.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaSourceTableViewSorting {
    sort_descriptors: Vec<SortDescriptor>,
}

impl VlcMediaSourceTableViewSorting {
    /// Initializes a sorter with a snapshot copy of `sort_descriptors`
    /// (`initWithSortDescriptors:`).
    pub fn new(sort_descriptors: Vec<SortDescriptor>) -> Self {
        Self { sort_descriptors }
    }

    /// Returns the configured sort descriptors in priority order.
    pub fn sort_descriptors(&self) -> &[SortDescriptor] {
        &self.sort_descriptors
    }

    /// Returns `true` if any configured descriptor uses `sort_descriptor_key`,
    /// including tie breakers, and `false` otherwise (`sortsByKey:`).
    ///
    /// This query leaves descriptor order and priority unchanged.
    pub fn sorts_by_key(&self, sort_descriptor_key: &str) -> bool {
        self.sort_descriptors
            .iter()
            .any(|descriptor| descriptor.key() == sort_descriptor_key)
    }

    /// Returns a newly sorted copy of `items`, preserving input order when all
    /// descriptors compare equal (`sortedItems:valueForItem:`).
    ///
    /// Active descriptor keys for each item are evaluated at most once per call
    /// and are not cached across calls.
    pub fn sorted_items<T, F>(&self, items: &[T], mut value_for_item: F) -> Vec<T>
    where
        T: Clone,
        F: FnMut(&T, &str) -> SortValue,
    {
        self.sorted_items_with_cache(items, |idx, _| idx, |item, key| value_for_item(item, key))
    }

    /// Variant of [`Self::sorted_items`] that deduplicates cached metadata by
    /// caller-supplied object identity `K` (mirroring `NSMapTable` with
    /// `NSPointerFunctionsObjectPointerPersonality` when the same underlying
    /// object appears multiple times in `items`).
    pub fn sorted_items_by_identity<T, K, Id, F>(
        &self,
        items: &[T],
        mut identity: Id,
        value_for_item: F,
    ) -> Vec<T>
    where
        T: Clone,
        K: Eq + Hash,
        Id: FnMut(&T) -> K,
        F: FnMut(&T, &str) -> SortValue,
    {
        self.sorted_items_with_cache(items, |_, item| identity(item), value_for_item)
    }

    fn sorted_items_with_cache<T, K, Id, F>(
        &self,
        items: &[T],
        mut identity: Id,
        mut value_for_item: F,
    ) -> Vec<T>
    where
        T: Clone,
        K: Eq + Hash,
        Id: FnMut(usize, &T) -> K,
        F: FnMut(&T, &str) -> SortValue,
    {
        if self.sort_descriptors.is_empty() {
            return items.to_vec();
        }

        // Cache by identity for this call only; subsequent sorts read fresh values.
        let mut values_by_identity: HashMap<K, usize> = HashMap::with_capacity(items.len());
        let mut cached_maps: Vec<HashMap<String, SortValue>> = Vec::with_capacity(items.len());
        let mut item_cache_slots: Vec<usize> = Vec::with_capacity(items.len());

        // Read each distinct object's active keys once to avoid metadata reads during comparisons.
        for (idx, item) in items.iter().enumerate() {
            let key_id = identity(idx, item);
            if let Some(&slot) = values_by_identity.get(&key_id) {
                item_cache_slots.push(slot);
                continue;
            }

            let mut values = HashMap::with_capacity(self.sort_descriptors.len());
            for descriptor in &self.sort_descriptors {
                let key = descriptor.key();
                if !values.contains_key(key) {
                    values.insert(key.to_owned(), value_for_item(item, key));
                }
            }

            let slot = cached_maps.len();
            cached_maps.push(values);
            values_by_identity.insert(key_id, slot);
            item_cache_slots.push(slot);
        }

        // Sort original item indices stably, preserving input order when all descriptors tie.
        let mut indices: Vec<usize> = (0..items.len()).collect();
        indices.sort_by(|&left_idx, &right_idx| {
            let left_map = &cached_maps[item_cache_slots[left_idx]];
            let right_map = &cached_maps[item_cache_slots[right_idx]];
            for descriptor in &self.sort_descriptors {
                let result = descriptor.compare_maps(left_map, right_map);
                if result != Ordering::Equal {
                    return result;
                }
            }
            Ordering::Equal
        });

        indices.into_iter().map(|i| items[i].clone()).collect()
    }
}

impl From<Vec<SortDescriptor>> for VlcMediaSourceTableViewSorting {
    fn from(sort_descriptors: Vec<SortDescriptor>) -> Self {
        Self::new(sort_descriptors)
    }
}

fn cmp_case_insensitive(left: &str, right: &str) -> Ordering {
    let mut left_chars = left.chars().flat_map(char::to_lowercase);
    let mut right_chars = right.chars().flat_map(char::to_lowercase);
    loop {
        match (left_chars.next(), right_chars.next()) {
            (Some(l), Some(r)) => match l.cmp(&r) {
                Ordering::Equal => continue,
                non_eq => return non_eq,
            },
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum NaturalToken<'a> {
    Number { significant: &'a str, raw_len: usize },
    Char(char),
}

impl<'a> Ord for NaturalToken<'a> {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (
                Self::Number {
                    significant: ls,
                    raw_len: lr,
                },
                Self::Number {
                    significant: rs,
                    raw_len: rr,
                },
            ) => ls
                .len()
                .cmp(&rs.len())
                .then_with(|| ls.cmp(rs))
                .then_with(|| lr.cmp(rr)),
            (Self::Number { .. }, Self::Char(_)) => Ordering::Less,
            (Self::Char(_), Self::Number { .. }) => Ordering::Greater,
            (Self::Char(l), Self::Char(r)) => l.cmp(r),
        }
    }
}

impl<'a> PartialOrd for NaturalToken<'a> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct NaturalTokens<'a> {
    rest: &'a str,
    pending_lower: Option<std::char::ToLowercase>,
}

impl<'a> NaturalTokens<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            rest: s,
            pending_lower: None,
        }
    }
}

impl<'a> Iterator for NaturalTokens<'a> {
    type Item = NaturalToken<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(ref mut iter) = self.pending_lower {
            if let Some(ch) = iter.next() {
                return Some(NaturalToken::Char(ch));
            }
            self.pending_lower = None;
        }

        let first = self.rest.chars().next()?;
        if first.is_ascii_digit() {
            let digit_end = self
                .rest
                .char_indices()
                .find(|&(_, c)| !c.is_ascii_digit())
                .map_or(self.rest.len(), |(idx, _)| idx);
            let raw = &self.rest[..digit_end];
            self.rest = &self.rest[digit_end..];
            let significant = raw.trim_start_matches('0');
            Some(NaturalToken::Number {
                significant,
                raw_len: raw.len(),
            })
        } else {
            self.rest = &self.rest[first.len_utf8()..];
            let mut lower = first.to_lowercase();
            let ch = lower.next()?;
            self.pending_lower = Some(lower);
            Some(NaturalToken::Char(ch))
        }
    }
}

fn cmp_natural_case_insensitive(left: &str, right: &str) -> Ordering {
    NaturalTokens::new(left).cmp(NaturalTokens::new(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct MediaRow {
        id: usize,
        name: String,
        duration_ms: Option<i64>,
        track: i64,
    }

    #[test]
    fn sorts_by_key_checks_primary_and_tie_breakers() {
        let sorting = VlcMediaSourceTableViewSorting::new(vec![
            SortDescriptor::ascending("artist"),
            SortDescriptor::descending("duration"),
            SortDescriptor::ascending("title"),
        ]);

        assert!(sorting.sorts_by_key("artist"));
        assert!(sorting.sorts_by_key("duration"));
        assert!(sorting.sorts_by_key("title"));
        assert!(!sorting.sorts_by_key("album"));
        assert_eq!(
            sorting
                .sort_descriptors()
                .iter()
                .map(SortDescriptor::key)
                .collect::<Vec<_>>(),
            vec!["artist", "duration", "title"]
        );
    }

    #[test]
    fn empty_descriptors_returns_input_order_without_reading_values() {
        let sorting = VlcMediaSourceTableViewSorting::new(Vec::new());
        let rows = vec![
            MediaRow {
                id: 1,
                name: "Zulu".into(),
                duration_ms: Some(100),
                track: 2,
            },
            MediaRow {
                id: 2,
                name: "Alpha".into(),
                duration_ms: Some(50),
                track: 1,
            },
        ];

        let reads = Cell::new(0usize);
        let sorted = sorting.sorted_items(&rows, |_, _| {
            reads.set(reads.get() + 1);
            SortValue::Null
        });

        assert_eq!(sorted, rows);
        assert_eq!(reads.get(), 0);
    }

    #[test]
    fn caches_per_call_deduplicates_keys_and_preserves_stability() {
        let sorting = VlcMediaSourceTableViewSorting::new(vec![
            SortDescriptor::with_comparison("name", true, SortComparison::CaseInsensitive),
            SortDescriptor::descending("duration"),
            SortDescriptor::with_comparison("name", true, SortComparison::CaseInsensitive),
        ]);

        let rows = vec![
            MediaRow {
                id: 1,
                name: "beta".into(),
                duration_ms: Some(200),
                track: 1,
            },
            MediaRow {
                id: 2,
                name: "Alpha".into(),
                duration_ms: None,
                track: 2,
            },
            MediaRow {
                id: 3,
                name: "alpha".into(),
                duration_ms: Some(300),
                track: 3,
            },
            MediaRow {
                id: 4,
                name: "ALPHA".into(),
                duration_ms: Some(300),
                track: 4,
            },
        ];

        let reads = Cell::new(0usize);
        let sorted = sorting.sorted_items(&rows, |row, key| {
            reads.set(reads.get() + 1);
            match key {
                "name" => SortValue::from(row.name.as_str()),
                "duration" => SortValue::from(row.duration_ms),
                _ => SortValue::Null,
            }
        });

        // 4 items * 2 distinct keys ("name", "duration") = 8 reads total despite 3 descriptors
        // and O(N log N) comparisons.
        assert_eq!(reads.get(), 8);

        // "Alpha" / "alpha" / "ALPHA" tie on CaseInsensitive "name"; descending "duration"
        // places non-null 300 before None (null sorts last when descending); ids 3 and 4 tie
        // on all descriptors so input order (3 before 4) is preserved.
        let ids: Vec<usize> = sorted.iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![3, 4, 2, 1]);

        // Subsequent sort calls must read fresh values instead of reusing prior cache.
        let fresh_sorted = sorting.sorted_items(&rows, |row, key| {
            reads.set(reads.get() + 1);
            match key {
                "name" => SortValue::from(row.name.as_str()),
                "duration" => {
                    let updated = if row.id == 3 { Some(100) } else { row.duration_ms };
                    SortValue::from(updated)
                }
                _ => SortValue::Null,
            }
        });
        assert_eq!(reads.get(), 16);
        let fresh_ids: Vec<usize> = fresh_sorted.iter().map(|r| r.id).collect();
        assert_eq!(fresh_ids, vec![4, 3, 2, 1]);
    }

    #[test]
    fn identity_cache_reads_duplicate_objects_once_and_natural_sorts_numbers() {
        let sorting = VlcMediaSourceTableViewSorting::new(vec![
            SortDescriptor::with_comparison("name", true, SortComparison::Natural),
            SortDescriptor::ascending("track"),
        ]);

        let rows = vec![
            MediaRow {
                id: 10,
                name: "Track 10".into(),
                duration_ms: None,
                track: 10,
            },
            MediaRow {
                id: 2,
                name: "Track 2".into(),
                duration_ms: None,
                track: 2,
            },
            MediaRow {
                id: 10,
                name: "Track 10".into(),
                duration_ms: None,
                track: 10,
            },
        ];

        let reads = Cell::new(0usize);
        let sorted = sorting.sorted_items_by_identity(
            &rows,
            |row| row.id,
            |row, key| {
                reads.set(reads.get() + 1);
                match key {
                    "name" => SortValue::from(row.name.as_str()),
                    "track" => SortValue::from(row.track),
                    _ => SortValue::Null,
                }
            },
        );

        // Only 2 distinct identities (10 and 2) * 2 keys = 4 reads.
        assert_eq!(reads.get(), 4);
        assert_eq!(
            sorted.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![2, 10, 10]
        );
    }

    #[test]
    fn vlc_value_conversion_and_reversed_descriptor() {
        let desc = SortDescriptor::ascending("tick");
        let rev = desc.reversed();
        assert!(!rev.ascending_order());

        let v1 = SortValue::from(VlcValue::Int(vlc_tick_from_ms(250)));
        let v2 = SortValue::from(VlcValue::Int(vlc_tick_from_sec(1)));
        let v_void = SortValue::from(VlcValue::Void);

        assert_eq!(desc.compare_values(&v1, &v2), Ordering::Less);
        assert_eq!(rev.compare_values(&v1, &v2), Ordering::Greater);
        assert_eq!(desc.compare_values(&v_void, &v1), Ordering::Less);
        assert_eq!(rev.compare_values(&v_void, &v1), Ordering::Greater);
    }
}
