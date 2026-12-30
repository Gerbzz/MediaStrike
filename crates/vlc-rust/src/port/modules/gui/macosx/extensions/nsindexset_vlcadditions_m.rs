//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSIndexSet+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSIndexSet+VLCAdditions.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (upstream macOS interface module; crate: LGPL-2.1-or-later)
//!
//! Provides the `VLCAdditions` extension on `NSIndexSet` (`IndexSet` / `BTreeSet<usize>`)
//! converting a set of item indexes into a set of `(section, item)` `IndexPath` values.

use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::ops::Range;

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust representation of AppKit/UIKit `NSIndexPath` for a collection item
/// within a section (`[NSIndexPath indexPathForItem:idx inSection:section]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    /// Section index (`NSInteger`).
    pub section: isize,
    /// Item index within the section (`NSUInteger`).
    pub item: usize,
}

impl IndexPath {
    /// Creates an `IndexPath` for `item` in `section`, mirroring
    /// `[NSIndexPath indexPathForItem:item inSection:section]`.
    pub const fn for_item_in_section(item: usize, section: isize) -> Self {
        Self { section, item }
    }

    /// Returns the item index within the section.
    pub const fn item(&self) -> usize {
        self.item
    }

    /// Returns the section index.
    pub const fn section(&self) -> isize {
        self.section
    }
}

impl fmt::Display for IndexPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IndexPath(section={}, item={})", self.section, self.item)
    }
}

/// Pure-Rust representation of Foundation `NSIndexSet`: an ordered, deduplicated
/// collection of unsigned integer indexes (`NSUInteger`).
#[derive(Debug, Clone, Default, Eq, PartialEq, Hash)]
pub struct IndexSet {
    indexes: BTreeSet<usize>,
}

impl IndexSet {
    /// Creates an empty `IndexSet`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an `IndexSet` containing a single `index`.
    pub fn with_index(index: usize) -> Self {
        let mut indexes = BTreeSet::new();
        indexes.insert(index);
        Self { indexes }
    }

    /// Creates an `IndexSet` covering the half-open `range` of indexes.
    pub fn from_range(range: Range<usize>) -> Self {
        Self {
            indexes: range.collect(),
        }
    }

    /// Creates an `IndexSet` from any iterator of `usize` indexes.
    pub fn from_indexes<I: IntoIterator<Item = usize>>(iter: I) -> Self {
        Self {
            indexes: iter.into_iter().collect(),
        }
    }

    /// Inserts an index into the set, returning `true` if it was not already present.
    pub fn insert(&mut self, index: usize) -> bool {
        self.indexes.insert(index)
    }

    /// Returns `true` if `index` is contained in the set.
    pub fn contains(&self, index: usize) -> bool {
        self.indexes.contains(&index)
    }

    /// Returns the number of indexes in the set.
    pub fn len(&self) -> usize {
        self.indexes.len()
    }

    /// Returns `true` if the set contains no indexes.
    pub fn is_empty(&self) -> bool {
        self.indexes.is_empty()
    }

    /// Iterates over all indexes in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.indexes.iter().copied()
    }

    /// Returns a reference to the underlying ordered set of indexes.
    pub const fn as_btree_set(&self) -> &BTreeSet<usize> {
        &self.indexes
    }

    /// Enumerates indexes in ascending order, mirroring
    /// `-[NSIndexSet enumerateIndexesUsingBlock:]`.
    ///
    /// Setting `*stop = true` halts enumeration after the current callback invocation.
    pub fn enumerate_indexes<F>(&self, mut block: F)
    where
        F: FnMut(usize, &mut bool),
    {
        let mut stop = false;
        for &idx in &self.indexes {
            block(idx, &mut stop);
            if stop {
                break;
            }
        }
    }

    /// Converts every index in this `IndexSet` into an `IndexPath` in `section`,
    /// mirroring `-[NSIndexSet(VLCAdditions) indexPathSetWithSection:]`.
    pub fn index_path_set_with_section(&self, section: isize) -> HashSet<IndexPath> {
        let mut index_path_set = HashSet::with_capacity(self.indexes.len());
        self.enumerate_indexes(|idx, _stop| {
            let index_path = IndexPath::for_item_in_section(idx, section);
            index_path_set.insert(index_path);
        });
        index_path_set
    }
}

impl FromIterator<usize> for IndexSet {
    fn from_iter<T: IntoIterator<Item = usize>>(iter: T) -> Self {
        Self::from_indexes(iter)
    }
}

impl<'a> IntoIterator for &'a IndexSet {
    type Item = usize;
    type IntoIter = std::iter::Copied<std::collections::btree_set::Iter<'a, usize>>;

    fn into_iter(self) -> Self::IntoIter {
        self.indexes.iter().copied()
    }
}

/// Extension trait mirroring the Objective-C `NSIndexSet (VLCAdditions)` category.
pub trait IndexSetVlcAdditions {
    /// Returns a `HashSet<IndexPath>` containing one `IndexPath` per index in `self`,
    /// all assigned to the provided `section`.
    fn index_path_set_with_section(&self, section: isize) -> HashSet<IndexPath>;
}

impl IndexSetVlcAdditions for IndexSet {
    fn index_path_set_with_section(&self, section: isize) -> HashSet<IndexPath> {
        IndexSet::index_path_set_with_section(self, section)
    }
}

impl IndexSetVlcAdditions for BTreeSet<usize> {
    fn index_path_set_with_section(&self, section: isize) -> HashSet<IndexPath> {
        self.iter()
            .map(|&idx| IndexPath::for_item_in_section(idx, section))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_index_set_produces_empty_index_path_set() {
        let set = IndexSet::new();
        let paths = set.index_path_set_with_section(0);
        assert!(paths.is_empty());
    }

    #[test]
    fn index_path_set_maps_all_indexes_to_given_section() {
        let set = IndexSet::from_indexes([0, 3, 7, 3, 42]);
        let paths = set.index_path_set_with_section(2);

        let expected: HashSet<IndexPath> = [
            IndexPath::for_item_in_section(0, 2),
            IndexPath::for_item_in_section(3, 2),
            IndexPath::for_item_in_section(7, 2),
            IndexPath::for_item_in_section(42, 2),
        ]
        .into_iter()
        .collect();

        assert_eq!(paths, expected);

        let negative_section_paths = set.index_path_set_with_section(-1);
        assert_eq!(negative_section_paths.len(), 4);
        assert!(negative_section_paths.contains(&IndexPath::for_item_in_section(7, -1)));
    }

    #[test]
    fn enumerate_indexes_honors_stop_flag_and_order() {
        let set = IndexSet::from_range(10..15);
        let mut visited = Vec::new();
        set.enumerate_indexes(|idx, stop| {
            visited.push(idx);
            if idx == 12 {
                *stop = true;
            }
        });
        assert_eq!(visited, vec![10, 11, 12]);
    }

    #[test]
    fn trait_implementation_works_for_index_set_and_btreeset() {
        let btree: BTreeSet<usize> = [1, 5, 9].into_iter().collect();
        let via_btree = IndexSetVlcAdditions::index_path_set_with_section(&btree, 4);

        let index_set = IndexSet::from_indexes([1, 5, 9]);
        let via_index_set = IndexSetVlcAdditions::index_path_set_with_section(&index_set, 4);

        assert_eq!(via_btree, via_index_set);
        assert_eq!(via_btree.len(), 3);
        assert!(via_btree.contains(&IndexPath::for_item_in_section(5, 4)));
    }
}
