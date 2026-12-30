//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCMediaSourceTableViewSortingTest.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCMediaSourceTableViewSortingTest.m`
//! - Companion contract: `modules/gui/macosx/library/media-source/VLCMediaSourceTableViewSorting.{h,m}`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use crate::prelude::*;

/// Sort key for item display name (`VLCSortingNameKey`).
pub const VLC_SORTING_NAME_KEY: &str = "name";
/// Sort key for item child/entry count (`VLCSortingCountKey`).
pub const VLC_SORTING_COUNT_KEY: &str = "count";
/// Sort key for item kind/type (`VLCSortingKindKey`).
pub const VLC_SORTING_KIND_KEY: &str = "kind";
/// Sort key for item tags (`VLCSortingTagsKey`).
pub const VLC_SORTING_TAGS_KEY: &str = "tags";

static NEXT_SORTING_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// Comparison mode matching macOS `NSSortDescriptor` selectors used in browse table sorting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VlcSortComparator {
    /// Standard value comparison (`@selector(compare:)`).
    #[default]
    Compare,
    /// Case-insensitive natural/numeric-aware string comparison (`@selector(localizedStandardCompare:)`).
    LocalizedStandardCompare,
}

/// Pure-Rust equivalent of `NSSortDescriptor` for browse table sorting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSortDescriptor {
    pub key: String,
    pub ascending: bool,
    pub comparator: VlcSortComparator,
}

impl VlcSortDescriptor {
    /// Creates a descriptor using standard comparison (`@selector(compare:)`).
    pub fn new(key: impl Into<String>, ascending: bool) -> Self {
        Self {
            key: key.into(),
            ascending,
            comparator: VlcSortComparator::Compare,
        }
    }

    /// Creates a descriptor with an explicit comparator mode.
    pub fn with_comparator(
        key: impl Into<String>,
        ascending: bool,
        comparator: VlcSortComparator,
    ) -> Self {
        Self {
            key: key.into(),
            ascending,
            comparator,
        }
    }

    /// Returns a copy of this descriptor with inverted sort direction (`reversedSortDescriptor`).
    pub fn reversed(&self) -> Self {
        Self {
            key: self.key.clone(),
            ascending: !self.ascending,
            comparator: self.comparator,
        }
    }

    /// Compares two optional `VlcValue`s according to this descriptor's comparator and direction.
    pub fn compare_values(&self, left: Option<&VlcValue>, right: Option<&VlcValue>) -> Ordering {
        let base = match (left, right) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(l), Some(r)) => compare_vlc_values(l, r, self.comparator),
        };
        if self.ascending {
            base
        } else {
            base.reverse()
        }
    }
}

/// Identity token used to cache per-item sort keys within a single `sorted_items` pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortCacheKey {
    /// Shared object identity across repeated references to the same item.
    ObjectId(u64),
    /// Per-slot identity for plain value items without shared reference identity.
    Index(usize),
}

/// Trait providing a per-pass cache identity for sortable items.
pub trait VlcSortItemIdentity {
    fn sort_cache_key(&self, index: usize) -> SortCacheKey;
}

impl VlcSortItemIdentity for VlcSortingItem {
    fn sort_cache_key(&self, _index: usize) -> SortCacheKey {
        SortCacheKey::ObjectId(self.id)
    }
}

impl VlcSortItemIdentity for Rc<RefCell<VlcSortingItem>> {
    fn sort_cache_key(&self, _index: usize) -> SortCacheKey {
        SortCacheKey::ObjectId(self.borrow().id)
    }
}

impl VlcSortItemIdentity for HashMap<String, VlcValue> {
    fn sort_cache_key(&self, index: usize) -> SortCacheKey {
        SortCacheKey::Index(index)
    }
}

impl VlcSortItemIdentity for VlcMeta {
    fn sort_cache_key(&self, index: usize) -> SortCacheKey {
        SortCacheKey::Index(index)
    }
}

/// Test double mirroring `VLCSortingItem` from `VLCMediaSourceTableViewSortingTest.m`.
///
/// Tracks per-key read counts and preserves distinct object identity across items
/// with identical field values.
#[derive(Debug, Clone)]
pub struct VlcSortingItem {
    id: u64,
    values: HashMap<String, VlcValue>,
    value_read_counts: HashMap<String, usize>,
}

impl VlcSortingItem {
    /// Creates a new `VlcSortingItem` with the given key-value map and a unique object ID.
    pub fn new(values: HashMap<String, VlcValue>) -> Self {
        Self {
            id: NEXT_SORTING_ITEM_ID.fetch_add(1, AtomicOrdering::Relaxed),
            values,
            value_read_counts: HashMap::new(),
        }
    }

    /// Returns this item's unique object identity token.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the item's current sort values map.
    pub fn values(&self) -> &HashMap<String, VlcValue> {
        &self.values
    }

    /// Replaces the item's sort values map (`item.values = ...`).
    pub fn set_values(&mut self, values: HashMap<String, VlcValue>) {
        self.values = values;
    }

    /// Returns the number of times each key has been read via [`Self::sort_value_for_key`].
    pub fn value_read_counts(&self) -> &HashMap<String, usize> {
        &self.value_read_counts
    }

    /// Increments the read count for `key` and returns the stored value, if any.
    pub fn sort_value_for_key(&mut self, key: &str) -> Option<VlcValue> {
        let count = self.value_read_counts.entry(key.to_string()).or_insert(0);
        *count += 1;
        self.values.get(key).cloned()
    }
}

/// Pure-Rust implementation of `VLCMediaSourceTableViewSorting` tested by `VLCMediaSourceTableViewSortingTest.m`.
#[derive(Debug, Clone, Default)]
pub struct VlcMediaSourceTableViewSorting {
    sort_descriptors: Vec<VlcSortDescriptor>,
}

impl VlcMediaSourceTableViewSorting {
    /// Descriptors are applied in slice order: the first is the primary sort,
    /// and each subsequent descriptor breaks ties left by the preceding ones.
    pub fn new(sort_descriptors: Vec<VlcSortDescriptor>) -> Self {
        Self { sort_descriptors }
    }

    /// Returns the configured sort descriptors in priority order.
    pub fn sort_descriptors(&self) -> &[VlcSortDescriptor] {
        &self.sort_descriptors
    }

    /// Returns `true` if any configured descriptor uses `key`, including tie breakers,
    /// leaving descriptor order and priority unchanged.
    pub fn sorts_by_key(&self, key: &str) -> bool {
        self.sort_descriptors.iter().any(|d| d.key == key)
    }

    /// Sorts `items` stably using the configured descriptors.
    ///
    /// When no descriptors are configured, returns a copy of `items` immediately without
    /// invoking `value_for_item`. Within each call, active descriptor keys are read once
    /// per distinct item identity; subsequent calls read fresh values.
    pub fn sorted_items<T, F>(&self, items: &[T], mut value_for_item: F) -> Vec<T>
    where
        T: Clone + VlcSortItemIdentity,
        F: FnMut(&T, &str) -> Option<VlcValue>,
    {
        if self.sort_descriptors.is_empty() {
            return items.to_vec();
        }

        let mut values_by_item: HashMap<SortCacheKey, HashMap<String, Option<VlcValue>>> =
            HashMap::with_capacity(items.len());
        let mut indexed: Vec<(SortCacheKey, T)> = Vec::with_capacity(items.len());

        for (idx, item) in items.iter().enumerate() {
            let cache_key = item.sort_cache_key(idx);
            if !values_by_item.contains_key(&cache_key) {
                let mut values = HashMap::new();
                for descriptor in &self.sort_descriptors {
                    if !values.contains_key(&descriptor.key) {
                        let val = value_for_item(item, &descriptor.key);
                        values.insert(descriptor.key.clone(), val);
                    }
                }
                values_by_item.insert(cache_key, values);
            }
            indexed.push((cache_key, item.clone()));
        }

        indexed.sort_by(|(left_key, _), (right_key, _)| {
            let left_vals = &values_by_item[left_key];
            let right_vals = &values_by_item[right_key];
            for descriptor in &self.sort_descriptors {
                let l = left_vals.get(&descriptor.key).and_then(|v| v.as_ref());
                let r = right_vals.get(&descriptor.key).and_then(|v| v.as_ref());
                let ord = descriptor.compare_values(l, r);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        });

        indexed.into_iter().map(|(_, item)| item).collect()
    }
}

fn value_variant_rank(v: &VlcValue) -> u8 {
    match v {
        VlcValue::Void => 0,
        VlcValue::Bool(_) => 1,
        VlcValue::Int(_) => 2,
        VlcValue::Float(_) => 3,
        VlcValue::String(_) => 4,
        VlcValue::Coords { .. } => 5,
    }
}

fn compare_vlc_values(
    left: &VlcValue,
    right: &VlcValue,
    comparator: VlcSortComparator,
) -> Ordering {
    match (left, right) {
        (VlcValue::Void, VlcValue::Void) => Ordering::Equal,
        (VlcValue::Void, _) => Ordering::Less,
        (_, VlcValue::Void) => Ordering::Greater,
        (VlcValue::Bool(a), VlcValue::Bool(b)) => a.cmp(b),
        (VlcValue::Int(a), VlcValue::Int(b)) => a.cmp(b),
        (VlcValue::Float(a), VlcValue::Float(b)) => a.total_cmp(b),
        (VlcValue::String(a), VlcValue::String(b)) => match comparator {
            VlcSortComparator::Compare => a.cmp(b),
            VlcSortComparator::LocalizedStandardCompare => localized_standard_compare(a, b),
        },
        (VlcValue::Coords { x: ax, y: ay }, VlcValue::Coords { x: bx, y: by }) => {
            ax.cmp(bx).then_with(|| ay.cmp(by))
        }
        _ => value_variant_rank(left).cmp(&value_variant_rank(right)),
    }
}

/// Natural numeric and case-insensitive comparison approximating Finder /
/// `NSString.localizedStandardCompare:`.
pub fn localized_standard_compare(left: &str, right: &str) -> Ordering {
    natural_compare_pass(left, right, true).then_with(|| natural_compare_pass(left, right, false))
}

fn next_natural_segment(s: &str) -> (&str, bool, &str) {
    let mut chars = s.char_indices();
    let Some((_, first)) = chars.next() else {
        return ("", false, "");
    };
    if first.is_ascii_digit() {
        let end = s
            .bytes()
            .position(|b| !b.is_ascii_digit())
            .unwrap_or(s.len());
        (&s[..end], true, &s[end..])
    } else {
        let end = s
            .char_indices()
            .find(|&(_, c)| c.is_ascii_digit())
            .map(|(i, _)| i)
            .unwrap_or(s.len());
        (&s[..end], false, &s[end..])
    }
}

fn compare_digit_runs(a: &str, b: &str) -> Ordering {
    let a_trimmed = a.trim_start_matches('0');
    let b_trimmed = b.trim_start_matches('0');
    a_trimmed
        .len()
        .cmp(&b_trimmed.len())
        .then_with(|| a_trimmed.cmp(b_trimmed))
        .then_with(|| a.len().cmp(&b.len()))
}

fn natural_compare_pass(mut left: &str, mut right: &str, case_insensitive: bool) -> Ordering {
    while !left.is_empty() || !right.is_empty() {
        let (a_seg, a_is_num, a_rest) = next_natural_segment(left);
        let (b_seg, b_is_num, b_rest) = next_natural_segment(right);

        if a_seg.is_empty() {
            return Ordering::Less;
        }
        if b_seg.is_empty() {
            return Ordering::Greater;
        }

        let ord = match (a_is_num, b_is_num) {
            (true, true) => compare_digit_runs(a_seg, b_seg),
            (false, false) => {
                if case_insensitive {
                    compare_case_insensitive(a_seg, b_seg)
                } else {
                    a_seg.cmp(b_seg)
                }
            }
            _ => {
                let ac = a_seg.chars().next().unwrap_or('\0');
                let bc = b_seg.chars().next().unwrap_or('\0');
                if case_insensitive {
                    ac.to_lowercase().cmp(bc.to_lowercase())
                } else {
                    ac.cmp(&bc)
                }
            }
        };

        if ord != Ordering::Equal {
            return ord;
        }

        left = a_rest;
        right = b_rest;
    }
    Ordering::Equal
}

fn compare_case_insensitive(a: &str, b: &str) -> Ordering {
    let mut a_chars = a.chars().flat_map(|c| c.to_lowercase());
    let mut b_chars = b.chars().flat_map(|c| c.to_lowercase());
    loop {
        match (a_chars.next(), b_chars.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) => {
                let ord = ac.cmp(&bc);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict(pairs: &[(&str, VlcValue)]) -> HashMap<String, VlcValue> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn test_name_sorting_uses_natural_order_and_reverses() {
        let items = vec![
            dict(&[(VLC_SORTING_NAME_KEY, VlcValue::String("Video 10".into()))]),
            dict(&[(VLC_SORTING_NAME_KEY, VlcValue::String("video 2".into()))]),
            dict(&[(VLC_SORTING_NAME_KEY, VlcValue::String("Video 1".into()))]),
        ];
        let descriptor = VlcSortDescriptor::with_comparator(
            VLC_SORTING_NAME_KEY,
            true,
            VlcSortComparator::LocalizedStandardCompare,
        );
        let ascending = VlcMediaSourceTableViewSorting::new(vec![descriptor.clone()]);
        let descending = VlcMediaSourceTableViewSorting::new(vec![descriptor.reversed()]);
        let value_for_item =
            |item: &HashMap<String, VlcValue>, key: &str| item.get(key).cloned();

        assert_eq!(
            ascending.sorted_items(&items, value_for_item),
            vec![items[2].clone(), items[1].clone(), items[0].clone()]
        );
        assert_eq!(
            descending.sorted_items(&items, value_for_item),
            vec![items[0].clone(), items[1].clone(), items[2].clone()]
        );
    }

    #[test]
    fn test_counts_sort_numerically_including_unknown_counts() {
        let items = vec![
            dict(&[(VLC_SORTING_COUNT_KEY, VlcValue::Int(10))]),
            dict(&[(VLC_SORTING_COUNT_KEY, VlcValue::Int(2))]),
            dict(&[(VLC_SORTING_COUNT_KEY, VlcValue::Int(-1))]),
            dict(&[(VLC_SORTING_COUNT_KEY, VlcValue::Int(0))]),
        ];
        let descriptor = VlcSortDescriptor::new(VLC_SORTING_COUNT_KEY, true);
        let ascending = VlcMediaSourceTableViewSorting::new(vec![descriptor.clone()]);
        let descending = VlcMediaSourceTableViewSorting::new(vec![descriptor.reversed()]);
        let value_for_item =
            |item: &HashMap<String, VlcValue>, key: &str| item.get(key).cloned();

        assert_eq!(
            ascending.sorted_items(&items, value_for_item),
            vec![
                items[2].clone(),
                items[3].clone(),
                items[1].clone(),
                items[0].clone()
            ]
        );
        assert_eq!(
            descending.sorted_items(&items, value_for_item),
            vec![
                items[0].clone(),
                items[1].clone(),
                items[3].clone(),
                items[2].clone()
            ]
        );
    }

    #[test]
    fn test_sort_queries_and_unsorted_items_do_not_read_values() {
        let name = VlcSortDescriptor::new(VLC_SORTING_NAME_KEY, true);
        let count = VlcSortDescriptor::new(VLC_SORTING_COUNT_KEY, true);
        let names_and_counts = VlcMediaSourceTableViewSorting::new(vec![name, count]);
        assert!(names_and_counts.sorts_by_key(VLC_SORTING_NAME_KEY));
        assert!(names_and_counts.sorts_by_key(VLC_SORTING_COUNT_KEY));
        assert!(!names_and_counts.sorts_by_key(VLC_SORTING_KIND_KEY));
        assert!(!names_and_counts.sorts_by_key(VLC_SORTING_TAGS_KEY));

        let kind = VlcSortDescriptor::new(VLC_SORTING_KIND_KEY, true);
        let tags = VlcSortDescriptor::new(VLC_SORTING_TAGS_KEY, false);
        let kinds_and_tags = VlcMediaSourceTableViewSorting::new(vec![kind, tags]);
        assert!(kinds_and_tags.sorts_by_key(VLC_SORTING_KIND_KEY));
        assert!(kinds_and_tags.sorts_by_key(VLC_SORTING_TAGS_KEY));
        assert!(!kinds_and_tags.sorts_by_key(VLC_SORTING_NAME_KEY));
        assert!(!kinds_and_tags.sorts_by_key(VLC_SORTING_COUNT_KEY));

        let items = vec![
            dict(&[(VLC_SORTING_NAME_KEY, VlcValue::String("B".into()))]),
            dict(&[(VLC_SORTING_NAME_KEY, VlcValue::String("A".into()))]),
        ];
        let unsorted = VlcMediaSourceTableViewSorting::new(Vec::new());
        assert!(!unsorted.sorts_by_key(VLC_SORTING_NAME_KEY));
        assert!(!unsorted.sorts_by_key(VLC_SORTING_COUNT_KEY));
        assert!(!unsorted.sorts_by_key(VLC_SORTING_KIND_KEY));
        assert!(!unsorted.sorts_by_key(VLC_SORTING_TAGS_KEY));

        let sorted = unsorted.sorted_items(&items, |_, _| {
            panic!("Discovery order should not read sort values");
        });
        assert_eq!(sorted, items);

        let empty: Vec<HashMap<String, VlcValue>> = Vec::new();
        let sorted_empty = unsorted.sorted_items(&empty, |_, _| {
            panic!("An empty list should not read sort values");
        });
        assert!(sorted_empty.is_empty());
    }

    #[test]
    fn test_secondary_descriptors_and_stable_ties_preserve_object_identity() {
        let items = vec![
            Rc::new(RefCell::new(VlcSortingItem::new(dict(&[
                (VLC_SORTING_KIND_KEY, VlcValue::String("File".into())),
                (VLC_SORTING_NAME_KEY, VlcValue::String("B".into())),
            ])))),
            Rc::new(RefCell::new(VlcSortingItem::new(dict(&[
                (VLC_SORTING_KIND_KEY, VlcValue::String("File".into())),
                (VLC_SORTING_NAME_KEY, VlcValue::String("A".into())),
            ])))),
            Rc::new(RefCell::new(VlcSortingItem::new(dict(&[
                (VLC_SORTING_KIND_KEY, VlcValue::String("File".into())),
                (VLC_SORTING_NAME_KEY, VlcValue::String("A".into())),
            ])))),
        ];
        let kind = VlcSortDescriptor::new(VLC_SORTING_KIND_KEY, true);
        let name = VlcSortDescriptor::new(VLC_SORTING_NAME_KEY, true);
        let sorting = VlcMediaSourceTableViewSorting::new(vec![kind, name]);
        let sorted = sorting.sorted_items(&items, |item, key| {
            item.borrow_mut().sort_value_for_key(key)
        });

        assert!(Rc::ptr_eq(&sorted[0], &items[1]));
        assert!(Rc::ptr_eq(&sorted[1], &items[2]));
        assert!(Rc::ptr_eq(&sorted[2], &items[0]));
    }

    #[test]
    fn test_only_active_keys_read_once_and_resorting_reads_updated_values() {
        let first = Rc::new(RefCell::new(VlcSortingItem::new(dict(&[
            (VLC_SORTING_NAME_KEY, VlcValue::String("Folder".into())),
            (VLC_SORTING_COUNT_KEY, VlcValue::Int(2)),
            (VLC_SORTING_KIND_KEY, VlcValue::String("Directory".into())),
            (VLC_SORTING_TAGS_KEY, VlcValue::String("Blue".into())),
        ]))));
        let second = Rc::new(RefCell::new(VlcSortingItem::new(dict(&[
            (VLC_SORTING_NAME_KEY, VlcValue::String("Folder".into())),
            (VLC_SORTING_COUNT_KEY, VlcValue::Int(1)),
            (VLC_SORTING_KIND_KEY, VlcValue::String("Directory".into())),
            (VLC_SORTING_TAGS_KEY, VlcValue::String("Red".into())),
        ]))));
        let repeated_items = vec![Rc::clone(&first), Rc::clone(&second), Rc::clone(&first)];
        let name = VlcSortDescriptor::new(VLC_SORTING_NAME_KEY, true);
        let count = VlcSortDescriptor::new(VLC_SORTING_COUNT_KEY, true);
        let sorting = VlcMediaSourceTableViewSorting::new(vec![name.clone(), count.clone(), name]);

        let sorted = sorting.sorted_items(&repeated_items, |item, key| {
            item.borrow_mut().sort_value_for_key(key)
        });
        assert!(Rc::ptr_eq(&sorted[0], &second));
        assert!(Rc::ptr_eq(&sorted[1], &first));
        assert!(Rc::ptr_eq(&sorted[2], &first));

        for item in [&first, &second] {
            let borrowed = item.borrow();
            let counts = borrowed.value_read_counts();
            assert_eq!(counts.get(VLC_SORTING_NAME_KEY), Some(&1));
            assert_eq!(counts.get(VLC_SORTING_COUNT_KEY), Some(&1));
            assert_eq!(counts.get(VLC_SORTING_KIND_KEY), None);
            assert_eq!(counts.get(VLC_SORTING_TAGS_KEY), None);
        }

        // Verify sorting again reads updated values rather than reusing stale cached data.
        let item_a = Rc::new(RefCell::new(VlcSortingItem::new(dict(&[(
            VLC_SORTING_COUNT_KEY,
            VlcValue::Int(-1),
        )]))));
        let item_b = Rc::new(RefCell::new(VlcSortingItem::new(dict(&[(
            VLC_SORTING_COUNT_KEY,
            VlcValue::Int(2),
        )]))));
        let items = vec![Rc::clone(&item_a), Rc::clone(&item_b)];
        let resort = VlcMediaSourceTableViewSorting::new(vec![count]);

        let first_pass = resort.sorted_items(&items, |item, key| {
            item.borrow_mut().sort_value_for_key(key)
        });
        assert!(Rc::ptr_eq(&first_pass[0], &item_a));

        item_a
            .borrow_mut()
            .set_values(dict(&[(VLC_SORTING_COUNT_KEY, VlcValue::Int(10))]));
        let second_pass = resort.sorted_items(&items, |item, key| {
            item.borrow_mut().sort_value_for_key(key)
        });
        assert!(Rc::ptr_eq(&second_pass[0], &item_b));
        assert_eq!(
            item_a.borrow().value_read_counts().get(VLC_SORTING_COUNT_KEY),
            Some(&2)
        );
        assert_eq!(
            item_b.borrow().value_read_counts().get(VLC_SORTING_COUNT_KEY),
            Some(&2)
        );
    }
}
