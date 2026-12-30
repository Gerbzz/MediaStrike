//! Pure-Rust port of `modules/gui/macosx/extensions/NSIndexSet+VLCAdditions.h`.
//!
//! Upstream source: `videolan/vlc` — `modules/gui/macosx/extensions/NSIndexSet+VLCAdditions.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use crate::prelude::*;

/// Pure-Rust representation of Cocoa/AppKit's `NSIndexPath` item-in-section pair
/// (`[NSIndexPath indexPathForItem:idx inSection:section]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct VlcIndexPath {
    /// Section index (`NSInteger`).
    pub section: isize,
    /// Item index within the section (`NSUInteger`).
    pub item: usize,
}

impl VlcIndexPath {
    /// Constructs an index path for `item` within `section`, matching
    /// `+[NSIndexPath indexPathForItem:inSection:]`.
    pub const fn for_item_in_section(item: usize, section: isize) -> Self {
        Self { section, item }
    }

    /// Returns the item index (`NSIndexPath.item`).
    pub const fn item(&self) -> usize {
        self.item
    }

    /// Returns the section index (`NSIndexPath.section`).
    pub const fn section(&self) -> isize {
        self.section
    }
}

/// Pure-Rust representation of Foundation's `NSIndexSet` storing a sorted set of
/// unique unsigned integer indices (`NSUInteger`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct VlcIndexSet {
    indexes: BTreeSet<usize>,
}

impl VlcIndexSet {
    /// Creates an empty index set.
    pub const fn new() -> Self {
        Self {
            indexes: BTreeSet::new(),
        }
    }

    /// Creates an index set containing a single index.
    pub fn with_index(index: usize) -> Self {
        let mut indexes = BTreeSet::new();
        indexes.insert(index);
        Self { indexes }
    }

    /// Creates an index set populated with every index in `range`.
    pub fn with_indexes_in_range(range: Range<usize>) -> Self {
        Self {
            indexes: range.collect(),
        }
    }

    /// Inserts an index into the set, returning `true` if it was newly added.
    pub fn insert(&mut self, index: usize) -> bool {
        self.indexes.insert(index)
    }

    /// Removes an index from the set, returning `true` if it was present.
    pub fn remove(&mut self, index: usize) -> bool {
        self.indexes.remove(&index)
    }

    /// Returns `true` if `index` is contained in the set.
    pub fn contains(&self, index: usize) -> bool {
        self.indexes.contains(&index)
    }

    /// Returns the number of indices in the set (`NSIndexSet.count`).
    pub fn len(&self) -> usize {
        self.indexes.len()
    }

    /// Returns `true` if the set contains no indices.
    pub fn is_empty(&self) -> bool {
        self.indexes.is_empty()
    }

    /// Returns the smallest index in the set (`NSIndexSet.firstIndex`), or `None` if empty.
    pub fn first_index(&self) -> Option<usize> {
        self.indexes.first().copied()
    }

    /// Returns the largest index in the set (`NSIndexSet.lastIndex`), or `None` if empty.
    pub fn last_index(&self) -> Option<usize> {
        self.indexes.last().copied()
    }

    /// Returns an iterator over the sorted indices in ascending order.
    pub fn iter(&self) -> std::collections::btree_set::Iter<'_, usize> {
        self.indexes.iter()
    }

    /// Iterates over every index in ascending order, stopping early if `f` sets `*stop = true`.
    ///
    /// Mirrors `-[NSIndexSet enumerateIndexesUsingBlock:]`.
    pub fn enumerate_indexes<F>(&self, mut f: F)
    where
        F: FnMut(usize, &mut bool),
    {
        let mut stop = false;
        for &idx in &self.indexes {
            f(idx, &mut stop);
            if stop {
                break;
            }
        }
    }

    /// Converts all indices in this set into `VlcIndexPath` entries under `section`.
    ///
    /// Mirrors `-[NSIndexSet(VLCAdditions) indexPathSetWithSection:]`.
    pub fn index_path_set_with_section(&self, section: isize) -> HashSet<VlcIndexPath> {
        let mut index_path_set = HashSet::with_capacity(self.indexes.len());
        self.enumerate_indexes(|idx, _stop| {
            index_path_set.insert(VlcIndexPath::for_item_in_section(idx, section));
        });
        index_path_set
    }
}

impl FromIterator<usize> for VlcIndexSet {
    fn from_iter<T: IntoIterator<Item = usize>>(iter: T) -> Self {
        Self {
            indexes: iter.into_iter().collect(),
        }
    }
}

impl IntoIterator for VlcIndexSet {
    type Item = usize;
    type IntoIter = std::collections::btree_set::IntoIter<usize>;

    fn into_iter(self) -> Self::IntoIter {
        self.indexes.into_iter()
    }
}

impl<'a> IntoIterator for &'a VlcIndexSet {
    type Item = &'a usize;
    type IntoIter = std::collections::btree_set::Iter<'a, usize>;

    fn into_iter(self) -> Self::IntoIter {
        self.indexes.iter()
    }
}

/// Rust counterpart to the Objective-C category `@interface NSIndexSet (VLCAdditions)`.
pub trait NSIndexSetVlcAdditions {
    /// Converts every index in the set into an index path with the given `section`,
    /// mirroring `- (NSSet<NSIndexPath *> *)indexPathSetWithSection:(NSInteger)section;`.
    fn index_path_set_with_section(&self, section: isize) -> HashSet<VlcIndexPath>;
}

impl NSIndexSetVlcAdditions for VlcIndexSet {
    fn index_path_set_with_section(&self, section: isize) -> HashSet<VlcIndexPath> {
        VlcIndexSet::index_path_set_with_section(self, section)
    }
}

impl NSIndexSetVlcAdditions for BTreeSet<usize> {
    fn index_path_set_with_section(&self, section: isize) -> HashSet<VlcIndexPath> {
        self.iter()
            .map(|&idx| VlcIndexPath::for_item_in_section(idx, section))
            .collect()
    }
}

impl NSIndexSetVlcAdditions for HashSet<usize> {
    fn index_path_set_with_section(&self, section: isize) -> HashSet<VlcIndexPath> {
        self.iter()
            .map(|&idx| VlcIndexPath::for_item_in_section(idx, section))
            .collect()
    }
}

impl NSIndexSetVlcAdditions for [usize] {
    fn index_path_set_with_section(&self, section: isize) -> HashSet<VlcIndexPath> {
        self.iter()
            .map(|&idx| VlcIndexPath::for_item_in_section(idx, section))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_index_set_produces_empty_index_path_set() {
        let empty = VlcIndexSet::new();
        assert!(empty.is_empty());
        assert!(empty.index_path_set_with_section(0).is_empty());

        let std_empty = BTreeSet::<usize>::new();
        assert!(NSIndexSetVlcAdditions::index_path_set_with_section(&std_empty, 3).is_empty());
    }

    #[test]
    fn index_path_set_with_section_maps_all_indices() {
        let set: VlcIndexSet = [0, 3, 7].into_iter().collect();
        let paths = set.index_path_set_with_section(2);

        let expected: HashSet<VlcIndexPath> = [
            VlcIndexPath::for_item_in_section(0, 2),
            VlcIndexPath::for_item_in_section(3, 2),
            VlcIndexPath::for_item_in_section(7, 2),
        ]
        .into_iter()
        .collect();

        assert_eq!(paths, expected);
    }

    #[test]
    fn range_and_trait_impls_support_arbitrary_sections() {
        let range_set = VlcIndexSet::with_indexes_in_range(5..8);
        assert_eq!(range_set.len(), 3);
        assert_eq!(range_set.first_index(), Some(5));
        assert_eq!(range_set.last_index(), Some(7));

        let paths = NSIndexSetVlcAdditions::index_path_set_with_section(&range_set, -1);
        assert_eq!(paths.len(), 3);
        assert!(paths.contains(&VlcIndexPath::for_item_in_section(5, -1)));
        assert!(paths.contains(&VlcIndexPath::for_item_in_section(6, -1)));
        assert!(paths.contains(&VlcIndexPath::for_item_in_section(7, -1)));

        let hash_set: HashSet<usize> = [1, 4].into_iter().collect();
        let hash_paths = NSIndexSetVlcAdditions::index_path_set_with_section(&hash_set, 0);
        assert_eq!(hash_paths.len(), 2);
        assert!(hash_paths.contains(&VlcIndexPath::for_item_in_section(4, 0)));
    }

    #[test]
    fn enumerate_indexes_supports_early_stop() {
        let set: VlcIndexSet = [10, 2, 5, 8].into_iter().collect();
        let mut visited = Vec::new();
        set.enumerate_indexes(|idx, stop| {
            visited.push(idx);
            if idx == 5 {
                *stop = true;
            }
        });
        assert_eq!(visited, vec![2, 5]);
    }
}
