//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/media-source/VLCMediaSourceTableViewSorting.h`
//!
//! Browse table sorting for media-source table views, applying ordered sort
//! descriptors where the first descriptor is the primary sort key and each
//! subsequent descriptor breaks ties left by preceding ones.
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers)

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::prelude::*;

/// Comparison strategy used by a [`SortDescriptor`] when comparing string values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SortComparison {
    /// Standard lexicographical comparison for text and numeric comparison for numbers.
    #[default]
    Standard,
    /// Case-insensitive comparison for text (matching `NSString` case-insensitive sorting).
    CaseInsensitive,
    /// Natural numeric-aware, case-insensitive comparison (matching Finder /
    /// `localizedStandardCompare:`).
    LocalizedStandard,
}

/// Typed property value returned by `value_for_item` when sorting media-source rows.
///
/// Mirrors the dynamic `id` values (`NSString`, `NSNumber`, `nil` / `NSNull`) compared
/// by `NSSortDescriptor` in `VLCMediaSourceTableViewSorting`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum SortValue {
    /// Missing / `nil` value. Ordered before all non-null values in ascending order.
    #[default]
    Null,
    /// Boolean value (`false < true`).
    Bool(bool),
    /// Signed 64-bit integer value.
    Int(i64),
    /// Unsigned 64-bit integer value.
    UInt(u64),
    /// Floating-point value.
    Float(f64),
    /// Textual value.
    Text(String),
    /// Microsecond VLC tick / timestamp value.
    Tick(VlcTick),
}

impl SortValue {
    /// Returns a category rank to guarantee strict weak ordering across heterogeneous types.
    const fn category_rank(&self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Bool(_) => 1,
            Self::Int(_) | Self::UInt(_) | Self::Float(_) | Self::Tick(_) => 2,
            Self::Text(_) => 3,
        }
    }

    /// Compares two [`SortValue`] instances using the requested [`SortComparison`] mode.
    pub fn compare_with(&self, other: &Self, mode: SortComparison) -> Ordering {
        let rank_cmp = self.category_rank().cmp(&other.category_rank());
        if rank_cmp != Ordering::Equal {
            return rank_cmp;
        }

        match (self, other) {
            (Self::Null, Self::Null) => Ordering::Equal,
            (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => compare_strings(a, b, mode),
            (Self::Float(a), Self::Float(b)) => normalize_zero(*a).total_cmp(&normalize_zero(*b)),
            (Self::Float(a), b) => compare_i128_with_f64(numeric_to_i128(b), *a).reverse(),
            (a, Self::Float(b)) => compare_i128_with_f64(numeric_to_i128(a), *b),
            (a, b) => numeric_to_i128(a).cmp(&numeric_to_i128(b)),
        }
    }
}

impl From<VlcValue> for SortValue {
    fn from(value: VlcValue) -> Self {
        match value {
            VlcValue::Bool(b) => Self::Bool(b),
            VlcValue::Int(i) => Self::Int(i),
            VlcValue::Float(f) => Self::Float(f as f64),
            VlcValue::String(s) => Self::Text(s),
            VlcValue::Coords { x, y } => Self::Text(format!("{x},{y}")),
            VlcValue::Void => Self::Null,
        }
    }
}

impl From<&VlcValue> for SortValue {
    fn from(value: &VlcValue) -> Self {
        value.clone().into()
    }
}

impl From<String> for SortValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for SortValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<i64> for SortValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<i32> for SortValue {
    fn from(value: i32) -> Self {
        Self::Int(value as i64)
    }
}

impl From<u64> for SortValue {
    fn from(value: u64) -> Self {
        Self::UInt(value)
    }
}

impl From<f64> for SortValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<bool> for SortValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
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

const fn normalize_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

const fn numeric_to_i128(value: &SortValue) -> i128 {
    match value {
        SortValue::Int(i) | SortValue::Tick(i) => *i as i128,
        SortValue::UInt(u) => *u as i128,
        _ => 0,
    }
}

fn compare_i128_with_f64(i: i128, f: f64) -> Ordering {
    if f.is_nan() {
        return if f.is_sign_negative() {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    if f.is_infinite() {
        return if f.is_sign_positive() {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }

    // 2^127 exact in IEEE-754 binary64; i128 spans [-2^127, 2^127 - 1].
    const TWO_POW_127: f64 = 170_141_183_460_469_231_731_687_303_715_884_105_728.0;
    if f >= TWO_POW_127 {
        return Ordering::Less;
    }
    if f < -TWO_POW_127 {
        return Ordering::Greater;
    }

    let trunc = f.trunc() as i128;
    match i.cmp(&trunc) {
        Ordering::Equal => {
            let frac = f.fract();
            if frac > 0.0 {
                Ordering::Less
            } else if frac < 0.0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        }
        non_eq => non_eq,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NaturalToken {
    Digits {
        trimmed: String,
        raw_len: usize,
    },
    Text(String),
}

impl Ord for NaturalToken {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (
                Self::Digits {
                    trimmed: l_trimmed,
                    raw_len: l_raw_len,
                },
                Self::Digits {
                    trimmed: r_trimmed,
                    raw_len: r_raw_len,
                },
            ) => l_trimmed
                .len()
                .cmp(&r_trimmed.len())
                .then_with(|| l_trimmed.cmp(r_trimmed))
                .then_with(|| l_raw_len.cmp(r_raw_len)),
            (Self::Digits { .. }, Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Digits { .. }) => Ordering::Greater,
            (Self::Text(l), Self::Text(r)) => l.cmp(r),
        }
    }
}

impl PartialOrd for NaturalToken {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn tokenize_natural(input: &str) -> Vec<NaturalToken> {
    let mut tokens = Vec::new();
    let mut rest = input;

    while !rest.is_empty() {
        let first = rest.chars().next().expect("non-empty slice");
        if first.is_ascii_digit() {
            let end = rest
                .char_indices()
                .find(|&(_, ch)| !ch.is_ascii_digit())
                .map_or(rest.len(), |(idx, _)| idx);
            let digits = &rest[..end];
            let trimmed = digits.trim_start_matches('0').to_owned();
            tokens.push(NaturalToken::Digits {
                trimmed,
                raw_len: digits.len(),
            });
            rest = &rest[end..];
        } else {
            let end = rest
                .char_indices()
                .find(|&(_, ch)| ch.is_ascii_digit())
                .map_or(rest.len(), |(idx, _)| idx);
            let text = rest[..end].to_lowercase();
            tokens.push(NaturalToken::Text(text));
            rest = &rest[end..];
        }
    }

    tokens
}

fn compare_strings(left: &str, right: &str, mode: SortComparison) -> Ordering {
    match mode {
        SortComparison::Standard => left.cmp(right),
        SortComparison::CaseInsensitive => left.to_lowercase().cmp(&right.to_lowercase()),
        SortComparison::LocalizedStandard => tokenize_natural(left).cmp(&tokenize_natural(right)),
    }
}

/// Pure-Rust representation of an `NSSortDescriptor` entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SortDescriptor {
    /// Property key evaluated via `value_for_item`.
    pub key: String,
    /// `true` for ascending order, `false` for descending order.
    pub ascending: bool,
    /// String comparison strategy.
    pub comparison: SortComparison,
}

impl SortDescriptor {
    /// Creates a new descriptor using [`SortComparison::Standard`].
    pub fn new(key: impl Into<String>, ascending: bool) -> Self {
        Self {
            key: key.into(),
            ascending,
            comparison: SortComparison::Standard,
        }
    }

    /// Creates a new descriptor with an explicit [`SortComparison`] mode.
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

    /// Returns the descriptor's sort key.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Returns `true` if sorting is ascending.
    pub const fn ascending(&self) -> bool {
        self.ascending
    }

    /// Returns the comparison mode.
    pub const fn comparison(&self) -> SortComparison {
        self.comparison
    }

    /// Returns a copy of this descriptor with its sort direction inverted.
    pub fn reversed(&self) -> Self {
        Self {
            key: self.key.clone(),
            ascending: !self.ascending,
            comparison: self.comparison,
        }
    }

    /// Compares two [`SortValue`] instances according to this descriptor's
    /// comparison mode and direction.
    pub fn compare_values(&self, left: &SortValue, right: &SortValue) -> Ordering {
        let ord = left.compare_with(right, self.comparison);
        if self.ascending { ord } else { ord.reverse() }
    }

    /// Compares two cached key-value property maps (mirroring
    /// `-[NSSortDescriptor compareObject:toObject:]`).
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

/// Browse table sorting coordinator for `VLCMediaSourceTableViewSorting`.
///
/// Descriptors are applied in array order: the first descriptor is the primary
/// sort, and each subsequent descriptor breaks ties left by the preceding ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaSourceTableViewSorting {
    sort_descriptors: Vec<SortDescriptor>,
}

/// Upstream Objective-C symbol alias for [`VlcMediaSourceTableViewSorting`].
pub type VLCMediaSourceTableViewSorting = VlcMediaSourceTableViewSorting;

impl VlcMediaSourceTableViewSorting {
    /// Initializes a sorter with the given ordered vector of descriptors
    /// (mirrors `-[VLCMediaSourceTableViewSorting initWithSortDescriptors:]`).
    pub fn new(sort_descriptors: Vec<SortDescriptor>) -> Self {
        Self { sort_descriptors }
    }

    /// Returns the configured descriptors in priority order.
    pub fn sort_descriptors(&self) -> &[SortDescriptor] {
        &self.sort_descriptors
    }

    /// Returns `true` if any configured descriptor uses `sort_descriptor_key`,
    /// including tie breakers, and `false` otherwise.
    ///
    /// This query leaves descriptor order and priority unchanged
    /// (mirrors `-[VLCMediaSourceTableViewSorting sortsByKey:]`).
    pub fn sorts_by_key(&self, sort_descriptor_key: &str) -> bool {
        self.sort_descriptors
            .iter()
            .any(|descriptor| descriptor.key == sort_descriptor_key)
    }

    /// Returns sorted item indices into `items`, preserving input order for ties.
    ///
    /// Each item's active descriptor keys are read at most once before sorting
    /// begins to avoid repeated metadata lookups during comparisons.
    pub fn sorted_indices<T, F>(&self, items: &[T], mut value_for_item: F) -> Vec<usize>
    where
        F: FnMut(&T, &str) -> SortValue,
    {
        let mut indices: Vec<usize> = (0..items.len()).collect();
        if self.sort_descriptors.is_empty() || items.len() <= 1 {
            return indices;
        }

        let mut unique_keys: Vec<&str> = Vec::with_capacity(self.sort_descriptors.len());
        for descriptor in &self.sort_descriptors {
            if !unique_keys.contains(&descriptor.key.as_str()) {
                unique_keys.push(descriptor.key.as_str());
            }
        }

        let mut cached_values: Vec<HashMap<&str, SortValue>> = Vec::with_capacity(items.len());
        for item in items {
            let mut row_map = HashMap::with_capacity(unique_keys.len());
            for &key in &unique_keys {
                row_map.insert(key, value_for_item(item, key));
            }
            cached_values.push(row_map);
        }

        indices.sort_by(|&left_idx, &right_idx| {
            let left_map = &cached_values[left_idx];
            let right_map = &cached_values[right_idx];

            for descriptor in &self.sort_descriptors {
                let left_val = left_map
                    .get(descriptor.key.as_str())
                    .unwrap_or(&SortValue::Null);
                let right_val = right_map
                    .get(descriptor.key.as_str())
                    .unwrap_or(&SortValue::Null);
                let result = descriptor.compare_values(left_val, right_val);
                if result != Ordering::Equal {
                    return result;
                }
            }

            Ordering::Equal
        });

        indices
    }

    /// Returns a new vector containing cloned items sorted according to the
    /// configured descriptors while preserving input order for ties
    /// (mirrors `-[VLCMediaSourceTableViewSorting sortedItems:valueForItem:]`).
    pub fn sorted_items<T, F>(&self, items: &[T], value_for_item: F) -> Vec<T>
    where
        T: Clone,
        F: FnMut(&T, &str) -> SortValue,
    {
        if self.sort_descriptors.is_empty() {
            return items.to_vec();
        }
        let indices = self.sorted_indices(items, value_for_item);
        indices.into_iter().map(|idx| items[idx].clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Row {
        id: usize,
        kind: &'static str,
        name: &'static str,
        size: Option<u64>,
    }

    #[test]
    fn sorts_by_key_checks_primary_and_tie_breakers_without_mutating() {
        let descriptors = vec![
            SortDescriptor::new("kind", true),
            SortDescriptor::new("name", false),
        ];
        let sorting = VlcMediaSourceTableViewSorting::new(descriptors.clone());

        assert!(sorting.sorts_by_key("kind"));
        assert!(sorting.sorts_by_key("name"));
        assert!(!sorting.sorts_by_key("size"));
        assert_eq!(sorting.sort_descriptors(), descriptors.as_slice());
    }

    #[test]
    fn empty_descriptors_returns_input_order_without_reading_values() {
        let rows = vec![
            Row { id: 1, kind: "b", name: "Beta", size: Some(10) },
            Row { id: 2, kind: "a", name: "Alpha", size: Some(20) },
        ];
        let sorting = VlcMediaSourceTableViewSorting::new(Vec::new());
        let mut calls = 0usize;

        let sorted = sorting.sorted_items(&rows, |_, _| {
            calls += 1;
            SortValue::Null
        });

        assert_eq!(calls, 0);
        assert_eq!(sorted, rows);
    }

    #[test]
    fn primary_tie_breaker_stability_and_single_read_caching() {
        let rows = vec![
            Row { id: 1, kind: "file", name: "Track 10", size: Some(100) },
            Row { id: 2, kind: "dir", name: "Albums", size: None },
            Row { id: 3, kind: "file", name: "Track 2", size: Some(200) },
            Row { id: 4, kind: "file", name: "Track 2", size: Some(50) },
        ];

        let sorting = VlcMediaSourceTableViewSorting::new(vec![
            SortDescriptor::with_comparison("kind", true, SortComparison::Standard),
            SortDescriptor::with_comparison("name", true, SortComparison::LocalizedStandard),
            // Duplicate key verifies `value_for_item` still caches per unique key.
            SortDescriptor::with_comparison("name", true, SortComparison::Standard),
        ]);

        let mut lookups = 0usize;
        let sorted = sorting.sorted_items(&rows, |row, key| {
            lookups += 1;
            match key {
                "kind" => row.kind.into(),
                "name" => row.name.into(),
                "size" => row.size.into(),
                _ => SortValue::Null,
            }
        });

        // 4 items * 2 unique keys ("kind", "name") = 8 calls.
        assert_eq!(lookups, 8);
        let ids: Vec<usize> = sorted.iter().map(|r| r.id).collect();
        // "dir" < "file"; "Track 2" < "Track 10"; rows 3 and 4 tie and preserve order.
        assert_eq!(ids, vec![2, 3, 4, 1]);
    }

    #[test]
    fn numeric_null_and_descending_comparison_edge_cases() {
        let desc = SortDescriptor::new("size", false);
        assert_eq!(
            desc.compare_values(&SortValue::Null, &SortValue::UInt(0)),
            Ordering::Greater
        );
        assert_eq!(
            desc.compare_values(&SortValue::Int(10), &SortValue::Float(10.5)),
            Ordering::Greater
        );

        let asc = desc.reversed();
        assert!(asc.ascending());
        assert_eq!(
            asc.compare_values(&SortValue::Int(10), &SortValue::Float(10.5)),
            Ordering::Less
        );
        assert_eq!(
            asc.compare_values(&SortValue::Int(0), &SortValue::Float(-0.0)),
            Ordering::Equal
        );
        assert_eq!(
            asc.compare_values(
                &SortValue::from(VlcValue::Int(42)),
                &SortValue::Tick(42),
            ),
            Ordering::Equal
        );
    }
}
