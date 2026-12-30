//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/list_selection_model.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/list_selection_model.hpp` (VLC Qt UI utility)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! `ListSelectionModel` specializes flat list item selection tracking, exposing
//! flattened range pairs, cached selected row indices, sorted selected row
//! indices, and keyboard-modifier range selection updates.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// Bitflags mirroring `QItemSelectionModel::SelectionFlag` / `SelectionFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SelectionFlags(pub u32);

impl SelectionFlags {
    pub const NO_UPDATE: Self = Self(0x0000);
    pub const CLEAR: Self = Self(0x0001);
    pub const SELECT: Self = Self(0x0002);
    pub const DESELECT: Self = Self(0x0004);
    pub const TOGGLE: Self = Self(0x0008);
    pub const CURRENT: Self = Self(0x0010);
    pub const ROWS: Self = Self(0x0020);
    pub const COLUMNS: Self = Self(0x0040);
    pub const SELECT_CURRENT: Self = Self(Self::SELECT.0 | Self::CURRENT.0);
    pub const TOGGLE_CURRENT: Self = Self(Self::TOGGLE.0 | Self::CURRENT.0);
    pub const CLEAR_AND_SELECT: Self = Self(Self::CLEAR.0 | Self::SELECT.0);

    pub const fn empty() -> Self {
        Self::NO_UPDATE
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl BitOr for SelectionFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for SelectionFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for SelectionFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for SelectionFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Bitflags mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0x0000_0000);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

impl BitOr for KeyboardModifiers {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for KeyboardModifiers {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Flat model index corresponding to `QModelIndex` in a 1D list model.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: i32,
    pub column: i32,
    pub valid: bool,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    pub const fn new(row: i32, column: i32) -> Self {
        let valid = row >= 0 && column >= 0;
        Self {
            row: if valid { row } else { -1 },
            column: if valid { column } else { -1 },
            valid,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.valid
    }
}

/// Contiguous inclusive row range corresponding to `QItemSelectionRange` in a flat list.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SelectionRange {
    pub top: i32,
    pub bottom: i32,
}

impl SelectionRange {
    /// Creates an inclusive row range `[min(first, last), max(first, last)]`.
    pub fn new(first: i32, last: i32) -> VlcResult<Self> {
        if first < 0 || last < 0 {
            return Err(VlcError::InvalidArg(format!(
                "selection range indices must be non-negative: ({first}, {last})"
            )));
        }
        Ok(Self {
            top: first.min(last),
            bottom: first.max(last),
        })
    }

    pub const fn contains(self, row: i32) -> bool {
        row >= self.top && row <= self.bottom
    }

    pub const fn len(self) -> i32 {
        if self.bottom >= self.top {
            self.bottom - self.top + 1
        } else {
            0
        }
    }

    pub const fn is_empty(self) -> bool {
        self.bottom < self.top
    }
}

/// Cache validity state corresponding to `ListSelectionModel::Cache::Status`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CacheStatus {
    #[default]
    Invalid,
    Unsorted,
    Sorted,
}

/// Internal selection index cache corresponding to `ListSelectionModel::Cache`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SelectionCache {
    pub status: CacheStatus,
    pub selected_indexes: Vec<i32>,
}

/// Flat list selection model corresponding to `ListSelectionModel`.
///
/// Tracks the current row index, selected row ranges, shift-anchor state for
/// range selection, optional index caching, and signal emission counters.
#[derive(Debug, Clone)]
pub struct ListSelectionModel {
    row_count: usize,
    current_index: i32,
    selected_rows: Vec<i32>,
    shift_index: i32,
    caching: bool,
    cache: RefCell<SelectionCache>,
    selection_changed_count: u64,
    current_changed_count: u64,
    cache_changed_count: u64,
}

impl Default for ListSelectionModel {
    fn default() -> Self {
        Self::new(0)
    }
}

impl ListSelectionModel {
    /// Creates a new `ListSelectionModel` bound to a flat list of `row_count` items.
    pub fn new(row_count: usize) -> Self {
        Self {
            row_count,
            current_index: -1,
            selected_rows: Vec::new(),
            shift_index: -1,
            caching: true,
            cache: RefCell::new(SelectionCache::default()),
            selection_changed_count: 0,
            current_changed_count: 0,
            cache_changed_count: 0,
        }
    }

    /// Returns the number of rows in the underlying flat model.
    pub const fn row_count(&self) -> usize {
        self.row_count
    }

    /// Updates the row count of the flat model, pruning out-of-range selections and invalidating the cache.
    pub fn set_row_count(&mut self, row_count: usize) {
        self.row_count = row_count;
        let max_rows = i32::try_from(row_count).unwrap_or(i32::MAX);
        let old_len = self.selected_rows.len();
        self.selected_rows.retain(|&r| r >= 0 && r < max_rows);
        if self.current_index >= max_rows {
            self.current_index = -1;
            self.current_changed_count += 1;
        }
        if self.shift_index >= max_rows {
            self.shift_index = -1;
        }
        if self.selected_rows.len() != old_len {
            self.selection_changed_count += 1;
        }
        self.invalidate_cache();
    }

    /// Returns the current row index (`-1` when no current item is set).
    pub const fn current_index_int(&self) -> i32 {
        self.current_index
    }

    /// Returns the current `ModelIndex` (`row` in column 0, or invalid if unset).
    pub const fn current_index(&self) -> ModelIndex {
        if self.current_index >= 0 {
            ModelIndex::new(self.current_index, 0)
        } else {
            ModelIndex::invalid()
        }
    }

    /// Returns whether index caching (`m_caching`) is enabled.
    pub const fn is_caching(&self) -> bool {
        self.caching
    }

    /// Sets whether index caching (`m_caching`) is enabled, emitting `cacheChanged` on change.
    pub fn set_caching(&mut self, caching: bool) {
        if self.caching != caching {
            self.caching = caching;
            self.cache_changed_count += 1;
            if !caching {
                self.invalidate_cache();
            }
        }
    }

    /// Returns the current cache status.
    pub fn cache_status(&self) -> CacheStatus {
        self.cache.borrow().status
    }

    /// Returns the shift-anchor row index (`m_shiftIndex`, `-1` when unset).
    pub const fn shift_index(&self) -> i32 {
        self.shift_index
    }

    /// Returns the number of times `_selectionChanged` has fired.
    pub const fn selection_changed_count(&self) -> u64 {
        self.selection_changed_count
    }

    /// Returns the number of times `_currentChanged` has fired.
    pub const fn current_changed_count(&self) -> u64 {
        self.current_changed_count
    }

    /// Returns the number of times `cacheChanged` has fired.
    pub const fn cache_changed_count(&self) -> u64 {
        self.cache_changed_count
    }

    /// Returns contiguous selected row ranges flattened as `[first0, last0, first1, last1, ...]`.
    ///
    /// Mirrors `ListSelectionModel::selectionFlat() const` (uncached).
    pub fn selection_flat(&self) -> Vec<i32> {
        let mut sorted = self.selected_rows.clone();
        sorted.sort_unstable();
        sorted.dedup();

        if sorted.is_empty() {
            return Vec::new();
        }

        let mut flat = Vec::new();
        let mut start = sorted[0];
        let mut end = sorted[0];

        for &row in &sorted[1..] {
            if row == end + 1 {
                end = row;
            } else {
                flat.push(start);
                flat.push(end);
                start = row;
                end = row;
            }
        }
        flat.push(start);
        flat.push(end);
        flat
    }

    /// Returns all selected row indices, populating the unsorted cache when enabled.
    ///
    /// Mirrors `ListSelectionModel::selectedIndexesFlat() const`.
    pub fn selected_indexes_flat(&self) -> Vec<i32> {
        if !self.caching || self.cache.borrow().status == CacheStatus::Invalid {
            self.update_selected_indexes();
        }
        self.cache.borrow().selected_indexes.clone()
    }

    /// Returns all selected row indices sorted ascending, populating the sorted cache when enabled.
    ///
    /// Mirrors `ListSelectionModel::sortedSelectedIndexesFlat() const`.
    pub fn sorted_selected_indexes_flat(&self) -> Vec<i32> {
        if !self.caching || self.cache.borrow().status != CacheStatus::Sorted {
            self.update_sorted_selected_indexes();
        }
        self.cache.borrow().selected_indexes.clone()
    }

    /// Returns `true` if `index` is currently selected and within model bounds.
    pub fn is_selected(&self, index: i32) -> bool {
        if index < 0 || !self.in_bounds(index) {
            return false;
        }
        self.selected_rows.contains(&index)
    }

    /// Sets the current index using a `ModelIndex` and selection command flags.
    pub fn set_current_model_index(
        &mut self,
        index: ModelIndex,
        command: SelectionFlags,
    ) -> VlcResult<()> {
        if !index.is_valid() {
            if self.current_index != -1 {
                self.current_index = -1;
                self.current_changed_count += 1;
            }
            if command.contains(SelectionFlags::CLEAR) {
                self.apply_ranges(&[], command)?;
            }
            return Ok(());
        }
        self.set_current_index(index.row, command)
    }

    /// Sets the current row index and applies the selection `command`.
    pub fn set_current_index(&mut self, index: i32, command: SelectionFlags) -> VlcResult<()> {
        self.validate_row(index)?;
        if self.current_index != index {
            self.current_index = index;
            self.current_changed_count += 1;
        }
        if !command.is_empty() && command != SelectionFlags::CURRENT {
            self.select_index(index, command)?;
        }
        Ok(())
    }

    /// Selects using a `ModelIndex` and selection command flags.
    pub fn select_model_index(
        &mut self,
        index: ModelIndex,
        command: SelectionFlags,
    ) -> VlcResult<()> {
        if !index.is_valid() {
            if command.contains(SelectionFlags::CLEAR) {
                return self.apply_ranges(&[], command);
            }
            return Ok(());
        }
        self.select_index(index.row, command)
    }

    /// Selects a single row `index` with the given `SelectionFlags`.
    pub fn select_index(&mut self, index: i32, command: SelectionFlags) -> VlcResult<()> {
        self.validate_row(index)?;
        let range = SelectionRange::new(index, index)?;
        self.apply_ranges(&[range], command)
    }

    /// Selects pairs of row indices `[first0, last0, first1, last1, ...]` with `command`.
    ///
    /// Mirrors `ListSelectionModel::select(const QVector<int> &selection, SelectionFlags command)`.
    pub fn select_flat(&mut self, selection: &[i32], command: SelectionFlags) -> VlcResult<()> {
        if selection.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "flat selection must contain an even number of indices, got {}",
                selection.len()
            )));
        }
        let mut ranges = Vec::with_capacity(selection.len() / 2);
        for pair in selection.chunks_exact(2) {
            self.validate_row(pair[0])?;
            self.validate_row(pair[1])?;
            ranges.push(SelectionRange::new(pair[0], pair[1])?);
        }
        self.apply_ranges(&ranges, command)
    }

    /// Selects explicit `SelectionRange` spans with the given `SelectionFlags`.
    pub fn select_ranges(
        &mut self,
        ranges: &[SelectionRange],
        command: SelectionFlags,
    ) -> VlcResult<()> {
        for r in ranges {
            self.validate_row(r.top)?;
            self.validate_row(r.bottom)?;
        }
        self.apply_ranges(ranges, command)
    }

    /// Selects all rows in the model.
    ///
    /// Mirrors `ListSelectionModel::selectAll()`.
    pub fn select_all(&mut self) -> VlcResult<()> {
        if self.row_count == 0 {
            return Ok(());
        }
        let last = i32::try_from(self.row_count - 1)
            .map_err(|_| VlcError::InvalidArg("row_count exceeds i32::MAX".to_owned()))?;
        let range = SelectionRange::new(0, last)?;
        self.apply_ranges(&[range], SelectionFlags::COLUMNS | SelectionFlags::SELECT)
    }

    /// Clears all selected rows.
    pub fn clear_selection(&mut self) {
        if !self.selected_rows.is_empty() {
            self.selected_rows.clear();
            self.selection_changed_count += 1;
            self.invalidate_cache();
        }
    }

    /// Deprecated compatibility helper mirroring `ListSelectionModel::updateSelection`.
    ///
    /// Updates selection from `old_index` to `new_index` according to `Shift`/`Control` modifiers.
    pub fn update_selection(
        &mut self,
        modifiers: KeyboardModifiers,
        old_index: i32,
        new_index: i32,
    ) -> VlcResult<()> {
        self.validate_row(new_index)?;
        if modifiers.intersects(KeyboardModifiers::SHIFT) {
            if self.shift_index == -1 {
                self.validate_row(old_index)?;
                self.shift_index = old_index;
            }
            self.select_flat(&[self.shift_index, new_index], SelectionFlags::CLEAR_AND_SELECT)
        } else if modifiers.intersects(KeyboardModifiers::CONTROL) {
            self.shift_index = -1;
            self.select_index(new_index, SelectionFlags::TOGGLE)
        } else {
            self.shift_index = -1;
            self.select_index(new_index, SelectionFlags::CLEAR_AND_SELECT)
        }
    }

    /// Invalidates the internal selection cache (`Cache::Invalid`).
    pub fn invalidate_cache(&self) {
        self.cache.borrow_mut().status = CacheStatus::Invalid;
    }

    fn update_selected_indexes(&self) {
        let mut cache = self.cache.borrow_mut();
        cache.selected_indexes = self.selected_rows.clone();
        cache.status = CacheStatus::Unsorted;
    }

    fn update_sorted_selected_indexes(&self) {
        if self.cache.borrow().status == CacheStatus::Invalid {
            self.update_selected_indexes();
        }
        let mut cache = self.cache.borrow_mut();
        cache.selected_indexes.sort_unstable();
        cache.status = CacheStatus::Sorted;
    }

    fn in_bounds(&self, row: i32) -> bool {
        row >= 0 && (row as usize) < self.row_count
    }

    fn validate_row(&self, row: i32) -> VlcResult<()> {
        if !self.in_bounds(row) {
            return Err(VlcError::InvalidArg(format!(
                "row index {row} out of bounds for row_count {}",
                self.row_count
            )));
        }
        Ok(())
    }

    fn apply_ranges(
        &mut self,
        ranges: &[SelectionRange],
        command: SelectionFlags,
    ) -> VlcResult<()> {
        if command.contains(SelectionFlags::CURRENT) {
            if let Some(first_range) = ranges.first() {
                if self.current_index != first_range.top {
                    self.current_index = first_range.top;
                    self.current_changed_count += 1;
                }
            }
        }

        if command.is_empty() || command == SelectionFlags::CURRENT {
            return Ok(());
        }

        let before = self.selected_rows.clone();
        let mut next: BTreeSet<i32> = if command.contains(SelectionFlags::CLEAR) {
            BTreeSet::new()
        } else {
            self.selected_rows.iter().copied().collect()
        };

        for r in ranges {
            for row in r.top..=r.bottom {
                if command.contains(SelectionFlags::TOGGLE) {
                    if !next.remove(&row) {
                        next.insert(row);
                    }
                } else if command.contains(SelectionFlags::DESELECT) {
                    next.remove(&row);
                } else if command.contains(SelectionFlags::SELECT) {
                    next.insert(row);
                }
            }
        }

        let next_vec: Vec<i32> = next.into_iter().collect();
        if next_vec != before {
            self.selected_rows = next_vec;
            self.selection_changed_count += 1;
            self.invalidate_cache();
        } else if command.contains(SelectionFlags::CLEAR) && !before.is_empty() {
            self.selected_rows.clear();
            self.selection_changed_count += 1;
            self.invalidate_cache();
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_flat_and_sorted_cache_lifecycle() {
        let mut model = ListSelectionModel::new(10);
        assert_eq!(model.current_index_int(), -1);
        assert_eq!(model.cache_status(), CacheStatus::Invalid);

        model
            .select_flat(&[4, 5, 1, 2, 8, 8], SelectionFlags::CLEAR_AND_SELECT)
            .expect("valid ranges");
        assert_eq!(model.selection_flat(), vec![1, 2, 4, 5, 8, 8]);
        assert!(model.is_selected(2));
        assert!(!model.is_selected(3));

        let unsorted = model.selected_indexes_flat();
        assert_eq!(unsorted, vec![1, 2, 4, 5, 8]);
        assert_eq!(model.cache_status(), CacheStatus::Unsorted);

        let sorted = model.sorted_selected_indexes_flat();
        assert_eq!(sorted, vec![1, 2, 4, 5, 8]);
        assert_eq!(model.cache_status(), CacheStatus::Sorted);

        model.invalidate_cache();
        assert_eq!(model.cache_status(), CacheStatus::Invalid);
    }

    #[test]
    fn update_selection_modifiers_shift_and_ctrl() {
        let mut model = ListSelectionModel::new(8);

        // Plain click selects single item and clears shift anchor
        model
            .update_selection(KeyboardModifiers::NONE, 0, 2)
            .expect("plain select");
        assert_eq!(model.sorted_selected_indexes_flat(), vec![2]);
        assert_eq!(model.shift_index(), -1);

        // Shift+click anchors at old_index=2 and selects [2..=5]
        model
            .update_selection(KeyboardModifiers::SHIFT, 2, 5)
            .expect("shift select");
        assert_eq!(model.shift_index(), 2);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![2, 3, 4, 5]);

        // Extending Shift+click keeps anchor at 2 and reverses range to [1..=2]
        model
            .update_selection(KeyboardModifiers::SHIFT, 5, 1)
            .expect("shift reverse");
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 2]);

        // Control+click resets shift anchor and toggles row 4
        model
            .update_selection(KeyboardModifiers::CONTROL, 1, 4)
            .expect("ctrl toggle on");
        assert_eq!(model.shift_index(), -1);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 2, 4]);

        model
            .update_selection(KeyboardModifiers::CONTROL, 4, 2)
            .expect("ctrl toggle off");
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 4]);
    }

    #[test]
    fn select_all_current_index_and_bounds_validation() {
        let mut model = ListSelectionModel::new(4);
        model
            .set_current_index(2, SelectionFlags::SELECT_CURRENT)
            .expect("set current");
        assert_eq!(model.current_index_int(), 2);
        assert!(model.is_selected(2));
        assert_eq!(model.current_changed_count(), 1);

        model.select_all().expect("select all");
        assert_eq!(model.selection_flat(), vec![0, 3]);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![0, 1, 2, 3]);

        // Odd flat slice length and out-of-bounds indices return InvalidArg
        assert!(matches!(
            model.select_flat(&[0, 1, 2], SelectionFlags::SELECT),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            model.select_index(4, SelectionFlags::SELECT),
            Err(VlcError::InvalidArg(_))
        ));

        model.set_row_count(2);
        assert_eq!(model.current_index_int(), -1);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![0, 1]);
    }

    #[test]
    fn disabling_caching_bypasses_cache_retention() {
        let mut model = ListSelectionModel::new(5);
        model.set_caching(false);
        assert!(!model.is_caching());
        assert_eq!(model.cache_changed_count(), 1);

        model
            .select_index(3, SelectionFlags::SELECT)
            .expect("select 3");
        assert_eq!(model.selected_indexes_flat(), vec![3]);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![3]);
    }
}
