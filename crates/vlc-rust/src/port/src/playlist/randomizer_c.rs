//! Pure-Rust port of `videolan/vlc` `src/playlist/randomizer.c`
//! (and matching declarations from `src/playlist/randomizer.h`).
//!
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Playlist helper to manage random playback with:
//! - On-demand step-by-step Fisher-Yates shuffling
//! - Full previous-item history navigation (including across loop cycles)
//! - Dynamic insertions, removals, and forced manual item selection
//! - `NOT_SAME_BEFORE` avoidance across auto-reshuffle boundaries

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// On auto-reshuffle, avoid selecting the same item before at least
/// `NOT_SAME_BEFORE` other items have been selected (between the end of the
/// previous shuffle and the start of the new shuffle).
pub const NOT_SAME_BEFORE: usize = 1;

/// POSIX `nrand48` multiplier (`a = 0x5DEECE66D`).
const NRAND48_MULT: u64 = 0x5DEE_CE66_D;
/// POSIX `nrand48` addend (`c = 0xB`).
const NRAND48_ADD: u64 = 0xB;
/// 48-bit state mask for `nrand48`.
const NRAND48_MASK: u64 = (1u64 << 48) - 1;

/// Generate a 48-bit initial PRNG seed using `std`'s OS-seeded `RandomState`.
fn seed_xsubi() -> [u16; 3] {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(seq);
    let h = hasher.finish();
    [
        (h & 0xFFFF) as u16,
        ((h >> 16) & 0xFFFF) as u16,
        ((h >> 32) & 0xFFFF) as u16,
    ]
}

/// Playlist helper to manage random playback (`struct randomizer`).
///
/// Stores a single vector containing all items along with 3 cursor indices:
///
/// ```text
/// 0              next  head          history       len
/// |---------------|-----|.............|-------------|
///  <------------------->               <----------->
///   determined range                   history range
/// ```
///
/// - `head`: end of the items already determined for the current cycle (`0 <= head <= len`).
/// - `next`: index of the item after the current one (`0 <= next <= head` or `history < next < len`).
/// - `history`: start of the ordered history from the previous cycle in loop mode.
#[derive(Debug, Clone)]
pub struct Randomizer<T> {
    items: Vec<T>,
    xsubi: [u16; 3],
    loop_mode: bool,
    head: usize,
    next: usize,
    history: usize,
}

impl<T> Default for Randomizer<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Randomizer<T> {
    /// Initialize an empty randomizer (`randomizer_Init`).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            xsubi: seed_xsubi(),
            loop_mode: false,
            head: 0,
            next: 0,
            history: 0,
        }
    }

    /// Initialize an empty randomizer with an explicit 48-bit PRNG seed.
    pub const fn with_seed(xsubi: [u16; 3]) -> Self {
        Self {
            items: Vec::new(),
            xsubi,
            loop_mode: false,
            head: 0,
            next: 0,
            history: 0,
        }
    }

    /// Re-initialize the randomizer to an empty, freshly seeded state (`randomizer_Init`).
    pub fn init(&mut self) {
        self.items.clear();
        self.xsubi = seed_xsubi();
        self.loop_mode = false;
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }

    /// Enable or disable "loop" mode (`randomizer_SetLoop`).
    pub fn set_loop(&mut self, loop_mode: bool) {
        self.loop_mode = loop_mode;
    }

    /// Return whether "loop" mode is currently enabled.
    pub const fn loop_enabled(&self) -> bool {
        self.loop_mode
    }

    /// Return the number of items in the randomizer (`randomizer_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Return `true` if the randomizer contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Read-only view of the underlying item vector.
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Current `head` boundary index (end of determined range).
    pub const fn head(&self) -> usize {
        self.head
    }

    /// Current `next` cursor index.
    pub const fn next_index(&self) -> usize {
        self.next
    }

    /// Current `history` boundary index (start of previous-cycle history).
    pub const fn history(&self) -> usize {
        self.history
    }

    /// Start a new random cycle (`randomizer_Reshuffle`).
    ///
    /// The previous history is discarded and `next` can be called `n` times
    /// when loop is disabled.
    pub fn reshuffle(&mut self) {
        self.head = 0;
        self.next = 0;
        self.history = self.items.len();
    }

    /// Advance the 48-bit `nrand48` LCG state and return a 31-bit non-negative value.
    fn next_rand(&mut self) -> u32 {
        let x = ((self.xsubi[2] as u64) << 32)
            | ((self.xsubi[1] as u64) << 16)
            | (self.xsubi[0] as u64);
        let next = (x.wrapping_mul(NRAND48_MULT).wrapping_add(NRAND48_ADD)) & NRAND48_MASK;
        self.xsubi[0] = (next & 0xFFFF) as u16;
        self.xsubi[1] = ((next >> 16) & 0xFFFF) as u16;
        self.xsubi[2] = ((next >> 32) & 0xFFFF) as u16;
        (next >> 17) as u32
    }

    /// Determine one Fisher-Yates step while excluding the last `avoid_last_n` items.
    fn determine_one_avoid(&mut self, avoid_last_n: usize) {
        let len = self.items.len();
        debug_assert!(self.head < len);
        debug_assert!(len - self.head > avoid_last_n);

        let range_len = len - self.head - avoid_last_n;
        let selected = self.head + (self.next_rand() as u64 % range_len as u64) as usize;
        if selected >= self.history {
            // The selected item is part of the ordered history; rotate it to `history`
            // so the remaining history items stay in their exact relative order.
            self.items[self.history..=selected].rotate_right(1);
            self.items.swap(self.head, self.history);
            self.history += 1;
        } else {
            self.items.swap(self.head, selected);
        }
        self.head += 1;
    }

    /// Determine the next Fisher-Yates item (`randomizer_DetermineOne`).
    fn determine_one(&mut self) {
        self.determine_one_avoid(0);
    }

    /// Auto-reshuffle when loop is enabled and all items in the cycle were played.
    fn auto_reshuffle(&mut self) {
        let len = self.items.len();
        debug_assert!(len > 0);

        self.head = 0;
        self.next = 0;
        self.history = 0; // the whole content is history

        let mut avoid_last_n = NOT_SAME_BEFORE;
        if avoid_last_n > len - 1 {
            // cannot ignore all
            avoid_last_n = len - 1;
        }
        while avoid_last_n > 0 {
            self.determine_one_avoid(avoid_last_n);
            avoid_last_n -= 1;
        }
    }

    /// Indicate whether there is a previous item (`randomizer_HasPrev`).
    pub fn has_prev(&self) -> bool {
        if !self.loop_mode {
            // a previous exists if the current is > 0, i.e. next > 1
            return self.next > 1;
        }

        let len = self.items.len();
        if len == 0 {
            // avoid modulo 0
            return false;
        }

        // there is no previous only if (current - history) == 0 (modulo len),
        // i.e. (next - history) == 1 (modulo len)
        (self.next + (len - self.history)) % len != 1
    }

    /// Indicate whether there is a next item (`randomizer_HasNext`).
    pub fn has_next(&self) -> bool {
        self.loop_mode || self.next < self.items.len()
    }

    /// Compute the index of the previous item without mutating state.
    fn peek_prev_index(&self) -> usize {
        let len = self.items.len();
        if len <= 1 {
            0
        } else {
            (self.next + len - 2) % len
        }
    }

    /// Peek the previous item without changing the current one (`randomizer_PeekPrev`).
    ///
    /// Returns `None` if `has_prev()` is `false`.
    pub fn peek_prev(&self) -> Option<&T> {
        if !self.has_prev() {
            return None;
        }
        let index = self.peek_prev_index();
        self.items.get(index)
    }

    /// Ensure the item at `self.next` is determined (auto-reshuffling if needed).
    fn prepare_next(&mut self) -> bool {
        if !self.has_next() || self.items.is_empty() {
            return false;
        }

        if self.next == self.items.len() && self.next == self.history {
            debug_assert!(self.loop_mode);
            self.auto_reshuffle();
        }

        if self.next == self.head {
            // execute 1 step of the Fisher-Yates shuffle
            self.determine_one();
        }

        true
    }

    /// Peek the next item without advancing the cursor (`randomizer_PeekNext`).
    ///
    /// Returns `None` if `has_next()` is `false` or the randomizer is empty.
    pub fn peek_next(&mut self) -> Option<&T> {
        if !self.prepare_next() {
            return None;
        }
        self.items.get(self.next)
    }

    /// Go back to the previous item (`randomizer_Prev`).
    ///
    /// Returns `None` if `has_prev()` is `false`.
    pub fn prev(&mut self) -> Option<&T> {
        if !self.has_prev() {
            return None;
        }
        let index = self.peek_prev_index();
        self.next = if self.next > 0 {
            self.next - 1
        } else {
            self.items.len() - 1
        };
        self.items.get(index)
    }

    /// Advance to and return the next item (`randomizer_Next`).
    ///
    /// Returns `None` if `has_next()` is `false` or the randomizer is empty.
    pub fn next(&mut self) -> Option<&T> {
        if !self.prepare_next() {
            return None;
        }
        let index = self.next;
        self.next += 1;
        if self.next == self.items.len() && self.next != self.head {
            self.next = 0;
        }
        self.items.get(index)
    }

    /// Add items to the randomizer at the `history` boundary (`randomizer_Add`).
    pub fn add(&mut self, items: impl IntoIterator<Item = T>) -> bool {
        let old_len = self.items.len();
        self.items.splice(self.history..self.history, items);
        let count = self.items.len() - old_len;
        // the insertion shifted history (and possibly next)
        if self.next > self.history {
            self.next += count;
        }
        self.history += count;
        true
    }

    /// Force selection of the item at `index` (`randomizer_SelectIndex`).
    pub fn select_index(&mut self, mut index: usize) -> VlcResult<()> {
        let len = self.items.len();
        if index >= len {
            return Err(VlcError::InvalidArg(format!(
                "randomizer_SelectIndex: index {index} out of bounds (len {len})"
            )));
        }

        if self.history > 0 && index >= self.history {
            if index > self.history {
                self.items[self.history..=index].rotate_right(1);
                index = self.history;
            }
            self.history = (self.history + 1) % len;
        }

        if index >= self.head {
            self.items.swap(index, self.head);
            self.head += 1;
        } else if index < len - 1 {
            self.items[index..self.head].rotate_left(1);
        }

        self.next = self.head;
        Ok(())
    }

    /// Force the selection of a specific item (`randomizer_Select`).
    pub fn select(&mut self, item: &T) -> VlcResult<()>
    where
        T: PartialEq,
    {
        let index = self
            .items
            .iter()
            .position(|x| x == item)
            .ok_or_else(|| VlcError::NotFound("item not found in randomizer".to_string()))?;
        self.select_index(index)
    }

    /// Remove the item at `index` while preserving determined and history ordering.
    fn remove_at(&mut self, mut index: usize) {
        // 0          head                                history   next  size
        // |-----------|...................................|---------|-----|
        // |<--------->|                                   |<------------->|
        //    ordered            order irrelevant               ordered

        // update next before index may be updated
        if index < self.next {
            self.next -= 1;
        }

        if index < self.head {
            // item was selected, keep the selected part ordered
            self.items[index..self.head].rotate_left(1);
            self.head -= 1;
            index = self.head; // the new index to remove
        }

        if index < self.history {
            // this part is unordered, no need to shift all items
            self.items.swap(index, self.history - 1);
            index = self.history - 1;
            self.history -= 1;
        }

        // shift the ordered history part by one and shrink len
        self.items.remove(index);
    }

    /// Remove items from the randomizer (`randomizer_Remove`).
    pub fn remove(&mut self, items: &[T]) -> VlcResult<()>
    where
        T: PartialEq,
    {
        for item in items {
            let index = self
                .items
                .iter()
                .position(|x| x == item)
                .ok_or_else(|| VlcError::NotFound("item not found in randomizer".to_string()))?;
            self.remove_at(index);
        }

        // Mirror vlc_vector_autoshrink
        if self.items.capacity() > 16 && self.items.len() * 4 <= self.items.capacity() {
            self.items.shrink_to(self.items.len().saturating_mul(2));
        }
        Ok(())
    }

    /// Clear all items and reset cursors (`randomizer_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_items_selected_once_and_with_additions_removals() {
        // Basic full pass
        let mut r = Randomizer::with_seed([0x1234, 0x5678, 0x9abc]);
        assert!(r.add(0..100usize));
        assert_eq!(r.count(), 100);

        let mut seen = [false; 100];
        for _ in 0..100 {
            assert!(r.has_next());
            let item = *r.next().expect("expected next item");
            assert!(!seen[item], "item {item} selected twice");
            seen[item] = true;
        }
        assert!(!r.has_next());
        assert!(r.next().is_none());
        assert!(seen.iter().all(|&s| s));

        // Dynamic additions mid-cycle
        r.clear();
        assert_eq!(r.count(), 0);
        assert!(r.add(0..75usize));
        let mut seen = [false; 100];
        for _ in 0..50 {
            let item = *r.next().unwrap();
            assert!(!seen[item]);
            seen[item] = true;
        }
        assert!(r.add(75..100usize));
        for _ in 50..100 {
            let item = *r.next().unwrap();
            assert!(!seen[item]);
            seen[item] = true;
        }
        assert!(!r.has_next());
        assert!(seen.iter().all(|&s| s));

        // Dynamic removals (both already-selected and not-yet-selected)
        r.clear();
        assert!(r.add(0..100usize));
        let mut seen = [false; 100];
        for _ in 0..50 {
            let item = *r.next().unwrap();
            seen[item] = true;
        }
        let mut to_remove = Vec::with_capacity(20);
        to_remove.extend_from_slice(&r.items()[20..30]);
        to_remove.extend_from_slice(&r.items()[70..80]);
        r.remove(&to_remove).unwrap();

        for _ in 50..90 {
            assert!(r.has_next());
            let item = *r.next().unwrap();
            assert!(!seen[item]);
            seen[item] = true;
        }
        assert!(!r.has_next());
        assert_eq!(seen.iter().filter(|&&s| s).count(), 90);
    }

    #[test]
    fn loop_cycles_and_not_same_before() {
        // 4 full cycles with loop enabled
        let mut r = Randomizer::with_seed([0x2222, 0x3333, 0x4444]);
        r.set_loop(true);
        assert!(r.loop_enabled());
        assert!(r.add(0..100usize));

        for _cycle in 0..4 {
            let mut seen = [false; 100];
            for _ in 0..100 {
                assert!(r.has_next());
                let item = *r.next().unwrap();
                assert!(!seen[item]);
                seen[item] = true;
            }
            assert!(r.has_next());
            assert!(seen.iter().all(|&s| s));
        }

        // Respect NOT_SAME_BEFORE across cycle boundaries
        let mut r2 = Randomizer::with_seed([0xdead, 0xbeef, 0xcafe]);
        r2.set_loop(true);
        const SIZE: usize = NOT_SAME_BEFORE + 2;
        assert!(r2.add(0..SIZE));

        let mut actual = [0usize; SIZE];
        for slot in &mut actual {
            *slot = *r2.next().unwrap();
        }
        for _cycle in 0..20 {
            for i in 0..NOT_SAME_BEFORE {
                let prev_last = actual[(i + SIZE - NOT_SAME_BEFORE) % SIZE];
                actual[i] = *r2.next().unwrap();
                assert_ne!(actual[i], prev_last);
            }
            for item in actual.iter_mut().skip(NOT_SAME_BEFORE) {
                *item = *r2.next().unwrap();
            }
        }

        // Impossible case: size == NOT_SAME_BEFORE still works without panic
        let mut r3 = Randomizer::new();
        r3.set_loop(true);
        assert!(r3.add(0..NOT_SAME_BEFORE));
        for _ in 0..(10 * NOT_SAME_BEFORE) {
            assert!(r3.has_next());
            assert!(r3.next().is_some());
        }
    }

    #[test]
    fn cycle_with_additions_and_removals_preserves_history_order() {
        let mut r = Randomizer::with_seed([0x1111, 0x7777, 0x9999]);
        r.set_loop(true);
        assert!(r.add(0..80usize));

        for _ in 0..30 {
            assert!(r.has_next());
            assert!(r.next().is_some());
        }

        let mut to_remove = Vec::with_capacity(20);
        to_remove.extend_from_slice(&r.items()[15..25]);
        to_remove.extend_from_slice(&r.items()[60..70]);
        r.remove(&to_remove).unwrap();

        for _ in 0..40 {
            assert!(r.has_next());
            assert!(r.next().is_some());
        }

        assert!(r.has_next());
        assert!(r.peek_next().is_some());

        assert_eq!(r.count(), 60);
        assert_eq!(r.history(), 1);

        let history = r.items()[1..60].to_vec();
        assert!(r.add(80..100usize));
        assert_eq!(r.count(), 80);
        assert_eq!(r.history(), 21);
        assert_eq!(&r.items()[21..80], history.as_slice());

        let remove_hist = r.items()[30..40].to_vec();
        r.remove(&remove_hist).unwrap();

        assert_eq!(r.count(), 70);
        assert_eq!(r.history(), 21);
        assert_eq!(&r.items()[21..30], &history[0..9]);
        assert_eq!(&r.items()[30..70], &history[19..59]);
    }

    #[test]
    fn force_select_new_and_already_selected() {
        // Force select an unselected item
        let mut r = Randomizer::with_seed([0xaaaa, 0xbbbb, 0xcccc]);
        assert!(r.add(0..100usize));

        let mut seen = [false; 100];
        for i in 0..100 {
            let item = if i != 50 {
                *r.next().unwrap()
            } else {
                let target = r.items()[62];
                r.select(&target).unwrap();
                assert_eq!(r.items()[r.next_index() - 1], target);
                target
            };
            assert!(!seen[item]);
            seen[item] = true;
        }
        assert!(!r.has_next());
        assert!(seen.iter().all(|&s| s));

        // Force select an already selected item
        r.clear();
        assert!(r.add(0..100usize));
        let mut seen = [false; 100];
        for i in 0..=100 {
            let item = if i != 50 {
                *r.next().unwrap()
            } else {
                let target = r.items()[42];
                r.select(&target).unwrap();
                assert_eq!(r.items()[r.next_index() - 1], target);
                target
            };
            assert_eq!(seen[item], i == 50);
            seen[item] = true;
        }
        assert!(!r.has_next());
        assert!(seen.iter().all(|&s| s));

        // Error handling for missing item or out-of-bounds index
        assert!(matches!(r.select(&9999), Err(VlcError::NotFound(_))));
        assert!(matches!(r.select_index(9999), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn prev_navigation_select_reshuffle_loops_and_empty() {
        // Empty state checks
        let mut empty: Randomizer<usize> = Randomizer::new();
        assert!(!empty.has_prev());
        assert!(!empty.has_next());
        assert!(empty.peek_prev().is_none());
        assert!(empty.prev().is_none());
        empty.set_loop(true);
        assert!(!empty.has_prev());
        assert!(empty.has_next());
        assert!(empty.next().is_none());

        // Basic prev and forward replay
        let mut r = Randomizer::with_seed([0x1357, 0x2468, 0xace0]);
        assert!(r.add(0..10usize));
        assert!(!r.has_prev());

        let mut actual = Vec::with_capacity(10);
        for _ in 0..10 {
            actual.push(*r.next().unwrap());
        }
        assert!(!r.has_next());

        for i in (0..9).rev() {
            assert!(r.has_prev());
            assert_eq!(*r.peek_prev().unwrap(), actual[i]);
            assert_eq!(*r.prev().unwrap(), actual[i]);
        }
        assert!(!r.has_prev());

        for i in 1..10 {
            assert_eq!(*r.next().unwrap(), actual[i]);
        }

        // Prev with manual selection
        let mut r_sel = Randomizer::with_seed([0x5555, 0x6666, 0x7777]);
        assert!(r_sel.add(0..10usize));
        let mut first_five = Vec::with_capacity(5);
        for _ in 0..5 {
            first_five.push(*r_sel.next().unwrap());
        }
        r_sel.select(&first_five[2]).unwrap();
        assert_eq!(*r_sel.prev().unwrap(), first_five[4]);
        assert_eq!(*r_sel.prev().unwrap(), first_five[3]);
        assert_eq!(*r_sel.prev().unwrap(), first_five[1]);
        assert_eq!(*r_sel.prev().unwrap(), first_five[0]);
        assert!(!r_sel.has_prev());

        // Prev across reshuffle loops
        r.set_loop(true);
        assert!(r.has_next());
        let mut actual_new = Vec::with_capacity(4);
        for _ in 0..4 {
            actual_new.push(*r.next().unwrap());
        }
        for i in (0..3).rev() {
            assert!(r.has_prev());
            assert_eq!(*r.prev().unwrap(), actual_new[i]);
        }
        assert_eq!(actual_new[0], r.items()[0]);

        let expected_hist_rev: Vec<usize> = actual
            .iter()
            .copied()
            .filter(|x| !actual_new.contains(x))
            .rev()
            .collect();
        assert_eq!(expected_hist_rev.len(), 6);
        for expected in expected_hist_rev {
            assert!(r.has_prev());
            assert_eq!(*r.prev().unwrap(), expected);
        }
        assert!(!r.has_prev());

        // Reshuffle resets cycle
        r.set_loop(false);
        r.reshuffle();
        assert!(!r.has_prev());
        assert!(r.has_next());
    }
}
