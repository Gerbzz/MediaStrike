//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/list_selection_model.cpp`
//! (with class interface from `modules/gui/qt/util/list_selection_model.hpp`).
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream license: GPL-2.0-or-later (compatible with VLC / MediaStrike provenance).
//!
//! `ListSelectionModel` specializes a 1D flat item-selection model (equivalent to
//! `QItemSelectionModel` over a single-column `QAbstractItemModel` / `QAbstractListModel`),
//! providing cached flat selected index lists, sorted index lists, flat range pairs,
//! `select_all`, and legacy Shift/Ctrl keyboard modifier selection updates.

use std::cell::RefCell;
use std::ops::{BitAnd, BitOr, BitOrAssign};

use crate::prelude::*;

/// Bitmask flags mirroring `QItemSelectionModel::SelectionFlags`.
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

    #[inline]
    pub const fn empty() -> Self {
        Self::NO_UPDATE
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

impl BitOr for SelectionFlags {
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for SelectionFlags {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for SelectionFlags {
    type Output = Self;

    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Bitmask flags mirroring `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0x0000_0000);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);
    pub const KEYPAD: Self = Self(0x2000_0000);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for KeyboardModifiers {
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for KeyboardModifiers {
    type Output = Self;

    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Inclusive 1D row range `[top, bottom]` mirroring a column-0 `QItemSelectionRange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SelectionRange {
    pub top: i32,
    pub bottom: i32,
}

impl SelectionRange {
    /// Creates a normalized inclusive range `[min(a, b), max(a, b)]`.
    #[inline]
    pub const fn new(first: i32, last: i32) -> Self {
        if first <= last {
            Self {
                top: first,
                bottom: last,
            }
        } else {
            Self {
                top: last,
                bottom: first,
            }
        }
    }

    #[inline]
    pub const fn single(row: i32) -> Self {
        Self {
            top: row,
            bottom: row,
        }
    }

    #[inline]
    pub const fn contains_row(self, row: i32) -> bool {
        row >= self.top && row <= self.bottom
    }

    #[inline]
    pub const fn len(self) -> usize {
        if self.bottom >= self.top {
            (self.bottom as i64 - self.top as i64 + 1) as usize
        } else {
            0
        }
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.bottom < self.top
    }
}

/// Cache validity state matching `ListSelectionModel::Cache::status`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CacheStatus {
    #[default]
    Invalid,
    Unsorted,
    Sorted,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
struct SelectionCache {
    status: CacheStatus,
    selected_indexes: Vec<i32>,
}

/// Flat list selection model corresponding to `ListSelectionModel`.
///
/// Tracks an attached flat model (via `model_id` and `row_count`), current row index,
/// selected row ranges, Shift-selection anchor (`shift_index`), and a lazily populated
/// index cache (`caching` / `SelectionCache`).
#[derive(Debug, Clone)]
pub struct ListSelectionModel {
    model_id: Option<u64>,
    row_count: usize,
    current_index: i32,
    selection: Vec<SelectionRange>,
    shift_index: i32,
    caching: bool,
    cache: RefCell<SelectionCache>,
    selection_changed_count: u64,
    current_changed_count: u64,
    cache_changed_count: u64,
    model_changed_count: u64,
}

impl Default for ListSelectionModel {
    fn default() -> Self {
        Self::new(None, 0)
    }
}

impl ListSelectionModel {
    /// Constructs a `ListSelectionModel` optionally bound to a flat model with `row_count` rows.
    ///
    /// Mirrors `ListSelectionModel::ListSelectionModel(QAbstractItemModel *model, QObject *parent)`.
    pub fn new(model_id: Option<u64>, row_count: usize) -> Self {
        let model = Self {
            model_id,
            row_count,
            current_index: -1,
            selection: Vec::new(),
            shift_index: -1,
            caching: true,
            cache: RefCell::new(SelectionCache::default()),
            selection_changed_count: 0,
            current_changed_count: 0,
            cache_changed_count: 0,
            model_changed_count: 0,
        };
        model.invalidate_cache();
        model
    }

    /// Returns whether a backing model is currently attached (`model() != nullptr`).
    #[inline]
    pub const fn has_model(&self) -> bool {
        self.model_id.is_some()
    }

    /// Returns the attached model identifier, if any.
    #[inline]
    pub const fn model_id(&self) -> Option<u64> {
        self.model_id
    }

    /// Returns the current model row count.
    #[inline]
    pub const fn row_count(&self) -> usize {
        self.row_count
    }

    /// Replaces the attached model and invalidates the cache.
    ///
    /// Mirrors the `QItemSelectionModel::modelChanged` lambda in the constructor.
    pub fn set_model(&mut self, model_id: Option<u64>, row_count: usize) {
        self.model_id = model_id;
        self.row_count = row_count;
        self.current_index = -1;
        self.selection.clear();
        self.shift_index = -1;
        self.model_changed_count += 1;
        self.invalidate_cache();
    }

    /// Handles `QAbstractItemModel::rowsAboutToBeRemoved` by invalidating the cache.
    pub fn on_rows_about_to_be_removed(&mut self, first: i32, last: i32) {
        let range = SelectionRange::new(first, last);
        if range.top >= 0 {
            let remove_count = range.len().min(self.row_count.saturating_sub(range.top as usize));
            self.deselect_range(range);
            let shift = remove_count as i32;
            for r in &mut self.selection {
                if r.top > range.bottom {
                    r.top -= shift;
                    r.bottom -= shift;
                }
            }
            self.row_count = self.row_count.saturating_sub(remove_count);
            if self.current_index >= range.top {
                if self.current_index <= range.bottom {
                    self.current_index = -1;
                } else {
                    self.current_index -= shift;
                }
                self.current_changed_count += 1;
            }
        }
        self.invalidate_cache();
    }

    /// Handles `QAbstractItemModel::rowsAboutToBeInserted` by invalidating the cache.
    pub fn on_rows_about_to_be_inserted(&mut self, first: i32, last: i32) {
        let range = SelectionRange::new(first, last);
        if range.top >= 0 {
            let insert_count = range.len();
            self.row_count = self.row_count.saturating_add(insert_count);
            for r in &mut self.selection {
                if r.top >= range.top {
                    r.top += insert_count as i32;
                    r.bottom += insert_count as i32;
                }
            }
            if self.current_index >= range.top {
                self.current_index += insert_count as i32;
                self.current_changed_count += 1;
            }
        }
        self.invalidate_cache();
    }

    /// Handles `QAbstractItemModel::rowsAboutToBeMoved` by invalidating the cache.
    pub fn on_rows_about_to_be_moved(&self) {
        self.invalidate_cache();
    }

    /// Handles `QAbstractItemModel::layoutChanged` by invalidating the cache.
    pub fn on_layout_changed(&self) {
        self.invalidate_cache();
    }

    /// Handles `QAbstractItemModel::modelReset` by clearing selection and invalidating cache.
    pub fn on_model_reset(&mut self, new_row_count: usize) {
        self.row_count = new_row_count;
        let had_selection = !self.selection.is_empty();
        let had_current = self.current_index != -1;
        self.selection.clear();
        self.current_index = -1;
        self.shift_index = -1;
        if had_selection {
            self.selection_changed_count += 1;
        }
        if had_current {
            self.current_changed_count += 1;
        }
        self.invalidate_cache();
    }

    /// Returns whether caching is enabled (`m_caching`).
    #[inline]
    pub const fn caching(&self) -> bool {
        self.caching
    }

    /// Enables or disables index caching, emitting `cacheChanged` when toggled.
    pub fn set_caching(&mut self, caching: bool) {
        if self.caching != caching {
            self.caching = caching;
            self.cache_changed_count += 1;
        }
    }

    /// Returns the current cache status (`Invalid`, `Unsorted`, or `Sorted`).
    pub fn cache_status(&self) -> CacheStatus {
        self.cache.borrow().status
    }

    /// Number of `_selectionChanged` emissions observed.
    #[inline]
    pub const fn selection_changed_count(&self) -> u64 {
        self.selection_changed_count
    }

    /// Number of `_currentChanged` emissions observed.
    #[inline]
    pub const fn current_changed_count(&self) -> u64 {
        self.current_changed_count
    }

    /// Number of `cacheChanged` emissions observed.
    #[inline]
    pub const fn cache_changed_count(&self) -> u64 {
        self.cache_changed_count
    }

    /// Number of `modelChanged` emissions observed.
    #[inline]
    pub const fn model_changed_count(&self) -> u64 {
        self.model_changed_count
    }

    /// Returns the current row index (`-1` if invalid).
    ///
    /// Mirrors `int ListSelectionModel::currentIndexInt() const`.
    #[inline]
    pub const fn current_index_int(&self) -> i32 {
        self.current_index
    }

    /// Returns flattened `[top_0, bottom_0, top_1, bottom_1, ...]` pairs of the current selection.
    ///
    /// Mirrors `QVector<int> ListSelectionModel::selectionFlat() const`.
    pub fn selection_flat(&self) -> Vec<i32> {
        let mut flat = Vec::with_capacity(self.selection.len() * 2);
        for range in &self.selection {
            flat.push(range.top);
            flat.push(range.bottom);
        }
        flat
    }

    /// Returns all selected row indices (uncached or lazily cached as `Unsorted`).
    ///
    /// Mirrors `QVector<int> ListSelectionModel::selectedIndexesFlat() const`.
    pub fn selected_indexes_flat(&self) -> Vec<i32> {
        if !self.caching || self.cache.borrow().status == CacheStatus::Invalid {
            self.update_selected_indexes();
        }
        self.cache.borrow().selected_indexes.clone()
    }

    /// Returns all selected row indices sorted in ascending order.
    ///
    /// Mirrors `QVector<int> ListSelectionModel::sortedSelectedIndexesFlat() const`.
    pub fn sorted_selected_indexes_flat(&self) -> Vec<i32> {
        if !self.caching || self.cache.borrow().status != CacheStatus::Sorted {
            self.update_sorted_selected_indexes();
        }
        self.cache.borrow().selected_indexes.clone()
    }

    /// Checks whether `index` is currently selected, returning `Err(VlcError::NoObj)` if no model is attached.
    pub fn try_is_selected(&self, index: i32) -> VlcResult<bool> {
        if !self.has_model() {
            return Err(VlcError::NoObj);
        }
        if !self.is_valid_row(index) {
            return Ok(false);
        }
        Ok(self.selection.iter().any(|r| r.contains_row(index)))
    }

    /// Checks whether `index` is currently selected.
    ///
    /// Mirrors `bool ListSelectionModel::isSelected(int index) const`.
    pub fn is_selected(&self, index: i32) -> bool {
        self.try_is_selected(index).unwrap_or(false)
    }

    /// Fallible version of [`ListSelectionModel::set_current_index`].
    pub fn try_set_current_index(&mut self, index: i32, command: SelectionFlags) -> VlcResult<()> {
        if !self.has_model() {
            return Err(VlcError::NoObj);
        }
        self.set_current_index_inner(index, command);
        Ok(())
    }

    /// Sets the current row index and applies `command` to the selection.
    ///
    /// Mirrors `void ListSelectionModel::setCurrentIndex(int index, SelectionFlags command)`.
    pub fn set_current_index(&mut self, index: i32, command: SelectionFlags) {
        if self.has_model() {
            self.set_current_index_inner(index, command);
        }
    }

    /// Fallible version of [`ListSelectionModel::select_index`].
    pub fn try_select_index(&mut self, index: i32, command: SelectionFlags) -> VlcResult<()> {
        if !self.has_model() {
            return Err(VlcError::NoObj);
        }
        self.select_index_inner(index, command);
        Ok(())
    }

    /// Selects a single row index using `command`.
    ///
    /// Mirrors `void ListSelectionModel::select(int index, SelectionFlags command)`.
    pub fn select_index(&mut self, index: i32, command: SelectionFlags) {
        if self.has_model() {
            self.select_index_inner(index, command);
        }
    }

    /// Fallible version of [`ListSelectionModel::select_flat`], validating even pair count.
    pub fn try_select_flat(&mut self, selection: &[i32], command: SelectionFlags) -> VlcResult<()> {
        if !self.has_model() {
            return Err(VlcError::NoObj);
        }
        if selection.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "flat selection must contain even number of bounds, got {}",
                selection.len()
            )));
        }
        self.select_flat_inner(selection, command);
        Ok(())
    }

    /// Selects flattened `[first_0, last_0, ...]` row range pairs using `command`.
    ///
    /// Mirrors `void ListSelectionModel::select(const QVector<int> &selection, SelectionFlags command)`.
    pub fn select_flat(&mut self, selection: &[i32], command: SelectionFlags) {
        if self.has_model() && selection.len() % 2 == 0 {
            self.select_flat_inner(selection, command);
        }
    }

    /// Selects all rows in the model (`select(0, Columns | Select)`).
    ///
    /// Mirrors `void ListSelectionModel::selectAll()`.
    pub fn select_all(&mut self) {
        self.select_index(0, SelectionFlags::COLUMNS | SelectionFlags::SELECT);
    }

    /// Legacy selection update helper handling `Shift` and `Control` keyboard modifiers.
    ///
    /// Mirrors `void ListSelectionModel::updateSelection(Qt::KeyboardModifiers modifiers, int oldIndex, int newIndex)`.
    pub fn update_selection(
        &mut self,
        modifiers: KeyboardModifiers,
        old_index: i32,
        new_index: i32,
    ) {
        if modifiers.contains(KeyboardModifiers::SHIFT) {
            if self.shift_index == -1 {
                self.shift_index = old_index;
            }
            self.select_flat(&[self.shift_index, new_index], SelectionFlags::CLEAR_AND_SELECT);
        } else if modifiers.contains(KeyboardModifiers::CONTROL) {
            self.shift_index = -1;
            self.select_index(new_index, SelectionFlags::TOGGLE);
        } else {
            self.shift_index = -1;
            self.select_index(new_index, SelectionFlags::CLEAR_AND_SELECT);
        }
    }

    /// Invalidates the selected-index cache (`m_cache.status = Cache::Invalid`).
    ///
    /// Mirrors `void ListSelectionModel::invalidateCache() const`.
    pub fn invalidate_cache(&self) {
        self.cache.borrow_mut().status = CacheStatus::Invalid;
    }

    /// Expands current selection ranges into `m_cache.selected_indexes` and marks `CacheStatus::Unsorted`.
    ///
    /// Mirrors `void ListSelectionModel::updateSelectedIndexes() const`.
    fn update_selected_indexes(&self) {
        let total: usize = self.selection.iter().map(|r| r.len()).sum();
        let mut indexes = Vec::with_capacity(total);
        for range in &self.selection {
            for row in range.top..=range.bottom {
                indexes.push(row);
            }
        }
        let mut cache = self.cache.borrow_mut();
        cache.selected_indexes = indexes;
        cache.status = CacheStatus::Unsorted;
    }

    /// Ensures `m_cache.selected_indexes` is populated, sorts it ascending, and marks `CacheStatus::Sorted`.
    ///
    /// Mirrors `void ListSelectionModel::updateSortedSelectedIndexes() const`.
    fn update_sorted_selected_indexes(&self) {
        if self.cache.borrow().status == CacheStatus::Invalid {
            self.update_selected_indexes();
        }
        let mut cache = self.cache.borrow_mut();
        cache.selected_indexes.sort_unstable();
        cache.status = CacheStatus::Sorted;
    }

    #[inline]
    fn is_valid_row(&self, row: i32) -> bool {
        row >= 0 && (row as usize) < self.row_count
    }

    fn clamp_range(&self, range: SelectionRange) -> Option<SelectionRange> {
        if self.row_count == 0 {
            return None;
        }
        let max_row = (self.row_count - 1) as i32;
        if range.bottom < 0 || range.top > max_row {
            return None;
        }
        Some(SelectionRange {
            top: range.top.max(0),
            bottom: range.bottom.min(max_row),
        })
    }

    fn set_current_index_inner(&mut self, index: i32, command: SelectionFlags) {
        let new_current = if self.is_valid_row(index) { index } else { -1 };
        let current_changed = self.current_index != new_current;
        self.current_index = new_current;

        self.apply_selection_command(
            if new_current >= 0 {
                vec![SelectionRange::single(new_current)]
            } else {
                Vec::new()
            },
            command,
            false,
        );

        if current_changed {
            self.current_changed_count += 1;
        }
    }

    fn select_index_inner(&mut self, index: i32, command: SelectionFlags) {
        let ranges = if self.is_valid_row(index) {
            vec![SelectionRange::single(index)]
        } else {
            Vec::new()
        };
        self.apply_selection_command(ranges, command, true);
    }

    fn select_flat_inner(&mut self, selection: &[i32], command: SelectionFlags) {
        let mut ranges = Vec::with_capacity(selection.len() / 2);
        if selection.len() == 2 {
            if let Some(clamped) = self.clamp_range(SelectionRange::new(selection[0], selection[1])) {
                ranges.push(clamped);
            }
        } else if selection.len() > 2 {
            let mut i = 0;
            while i < selection.len() - 1 {
                if let Some(clamped) =
                    self.clamp_range(SelectionRange::new(selection[i], selection[i + 1]))
                {
                    ranges.push(clamped);
                }
                i += 2;
            }
        }
        self.apply_selection_command(ranges, command, true);
    }

    fn apply_selection_command(
        &mut self,
        input_ranges: Vec<SelectionRange>,
        command: SelectionFlags,
        allow_current_update: bool,
    ) {
        let prev_selection = self.selection.clone();
        let prev_current = self.current_index;

        let effective_ranges = if command.contains(SelectionFlags::COLUMNS)
            && !input_ranges.is_empty()
            && self.row_count > 0
        {
            vec![SelectionRange::new(0, (self.row_count - 1) as i32)]
        } else {
            input_ranges
        };

        if command.contains(SelectionFlags::CLEAR) {
            self.selection.clear();
        }

        if command.contains(SelectionFlags::SELECT) {
            for range in &effective_ranges {
                self.add_range_disjoint(*range);
            }
        } else if command.contains(SelectionFlags::DESELECT) {
            for range in &effective_ranges {
                self.deselect_range(*range);
            }
        } else if command.contains(SelectionFlags::TOGGLE) {
            for range in &effective_ranges {
                self.toggle_range(*range);
            }
        }

        if allow_current_update && command.contains(SelectionFlags::CURRENT) {
            if let Some(first) = effective_ranges.first() {
                self.current_index = first.top;
            }
        }

        if self.selection != prev_selection {
            self.invalidate_cache();
            self.selection_changed_count += 1;
        }

        if self.current_index != prev_current {
            self.current_changed_count += 1;
        }
    }

    /// Appends `range` without duplicating any already-selected rows, preserving selection order.
    fn add_range_disjoint(&mut self, range: SelectionRange) {
        let mut uncovered = vec![range];
        for existing in &self.selection {
            let mut next = Vec::new();
            for part in uncovered {
                subtract_range_into(part, *existing, &mut next);
            }
            uncovered = next;
            if uncovered.is_empty() {
                return;
            }
        }
        self.selection.extend(uncovered);
    }

    /// Removes `range` from existing selection ranges, splitting ranges if necessary.
    fn deselect_range(&mut self, range: SelectionRange) {
        let mut updated = Vec::with_capacity(self.selection.len());
        for existing in &self.selection {
            subtract_range_into(*existing, range, &mut updated);
        }
        self.selection = updated;
    }

    /// Toggles every subrange of `range` relative to current selection.
    fn toggle_range(&mut self, range: SelectionRange) {
        let mut row = range.top;
        while row <= range.bottom {
            // Find the next run of either selected or unselected rows inside `range`.
            if let Some(hit) = self.selection.iter().find(|r| r.contains_row(row)).copied() {
                let end = hit.bottom.min(range.bottom);
                self.deselect_range(SelectionRange::new(row, end));
                row = end + 1;
            } else {
                let next_selected_start = self
                    .selection
                    .iter()
                    .filter(|r| r.top > row && r.top <= range.bottom)
                    .map(|r| r.top)
                    .min();
                let end = match next_selected_start {
                    Some(s) => s - 1,
                    None => range.bottom,
                };
                self.add_range_disjoint(SelectionRange::new(row, end));
                row = end + 1;
            }
        }
    }
}

/// Subtracts `cut` from `target`, pushing 0, 1, or 2 remaining ranges into `out`.
fn subtract_range_into(
    target: SelectionRange,
    cut: SelectionRange,
    out: &mut Vec<SelectionRange>,
) {
    if cut.bottom < target.top || cut.top > target.bottom {
        out.push(target);
        return;
    }
    if cut.top > target.top {
        out.push(SelectionRange::new(target.top, cut.top - 1));
    }
    if cut.bottom < target.bottom {
        out.push(SelectionRange::new(cut.bottom + 1, target.bottom));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_index_and_select_all() {
        let mut model = ListSelectionModel::new(Some(1), 5);
        assert_eq!(model.current_index_int(), -1);
        assert!(!model.is_selected(0));

        model.set_current_index(2, SelectionFlags::CLEAR_AND_SELECT);
        assert_eq!(model.current_index_int(), 2);
        assert!(model.is_selected(2));
        assert_eq!(model.current_changed_count(), 1);
        assert_eq!(model.selection_changed_count(), 1);

        model.select_all();
        assert_eq!(model.sorted_selected_indexes_flat(), vec![0, 1, 2, 3, 4]);
        assert_eq!(model.selection_flat(), vec![2, 2, 0, 1, 3, 4]);
    }

    #[test]
    fn select_flat_and_validation() {
        let mut model = ListSelectionModel::new(Some(42), 10);
        assert_eq!(
            model.try_select_flat(&[1, 3, 5], SelectionFlags::SELECT),
            Err(VlcError::InvalidArg(
                "flat selection must contain even number of bounds, got 3".to_string()
            ))
        );

        model
            .try_select_flat(&[6, 8, 1, 2], SelectionFlags::CLEAR_AND_SELECT)
            .expect("even flat selection should succeed");
        assert_eq!(model.selection_flat(), vec![6, 8, 1, 2]);
        assert_eq!(model.selected_indexes_flat(), vec![6, 7, 8, 1, 2]);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 2, 6, 7, 8]);

        model.select_flat(&[], SelectionFlags::CLEAR);
        assert!(model.selection_flat().is_empty());
        assert!(model.sorted_selected_indexes_flat().is_empty());
    }

    #[test]
    fn cache_lifecycle_and_model_invalidation() {
        let mut model = ListSelectionModel::new(Some(7), 6);
        model.select_flat(&[4, 5, 0, 1], SelectionFlags::CLEAR_AND_SELECT);
        assert_eq!(model.cache_status(), CacheStatus::Invalid);

        assert_eq!(model.selected_indexes_flat(), vec![4, 5, 0, 1]);
        assert_eq!(model.cache_status(), CacheStatus::Unsorted);

        assert_eq!(model.sorted_selected_indexes_flat(), vec![0, 1, 4, 5]);
        assert_eq!(model.cache_status(), CacheStatus::Sorted);

        model.on_layout_changed();
        assert_eq!(model.cache_status(), CacheStatus::Invalid);

        model.set_caching(false);
        assert_eq!(model.cache_changed_count(), 1);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![0, 1, 4, 5]);

        model.on_model_reset(3);
        assert_eq!(model.row_count(), 3);
        assert_eq!(model.current_index_int(), -1);
        assert!(model.selected_indexes_flat().is_empty());
    }

    #[test]
    fn update_selection_modifiers_shift_ctrl_plain() {
        let mut model = ListSelectionModel::new(Some(9), 10);

        // Shift selection anchors at old_index (2) and extends forward then backward.
        model.update_selection(KeyboardModifiers::SHIFT, 2, 5);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![2, 3, 4, 5]);

        model.update_selection(KeyboardModifiers::SHIFT, 5, 1);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 2]);

        // Control toggles individual items and clears shift anchor.
        model.update_selection(KeyboardModifiers::CONTROL, 1, 7);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 2, 7]);
        model.update_selection(KeyboardModifiers::CONTROL, 7, 2);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![1, 7]);

        // Plain click clears selection and selects new_index only.
        model.update_selection(KeyboardModifiers::NONE, 7, 4);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![4]);
    }

    #[test]
    fn deselect_splits_range_and_no_model_errors() {
        let unattached = ListSelectionModel::default();
        assert_eq!(unattached.try_is_selected(0), Err(VlcError::NoObj));

        let mut model = ListSelectionModel::new(Some(3), 8);
        model.select_flat(&[0, 5], SelectionFlags::CLEAR_AND_SELECT);
        model.select_flat(&[2, 3], SelectionFlags::DESELECT);
        assert_eq!(model.selection_flat(), vec![0, 1, 4, 5]);
        assert_eq!(model.sorted_selected_indexes_flat(), vec![0, 1, 4, 5]);
    }
}
