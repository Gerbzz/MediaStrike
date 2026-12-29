//! Pure-Rust port of `videolan/vlc` `src/playlist/randomizer.h` (and its
//! companion state-machine specification from `src/playlist/randomizer.c`).
//!
//! Original C header:
//! Copyright (C) 2018 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later.
//!
//! Implements VLC's lazy Fisher-Yates playlist randomizer with:
//! - Cycle-unique random selection without repeats within a cycle
//! - Full previous-item navigation across history (including across loop cycles)
//! - Dynamic additions, removals, and forced item selection at any point
//! - Loop mode with `NOT_SAME_BEFORE` boundary avoidance across reshuffles

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Minimum number of distinct selections between the end of a previous cycle
/// and the start of the next cycle on auto-reshuffle (when enough items exist).
pub const NOT_SAME_BEFORE: usize = 1;

static SEED_COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

/// Opaque playlist item handle corresponding to `vlc_playlist_item_t`
/// forward-declared in `src/playlist/randomizer.h`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub title: String,
    pub uri: String,
    pub duration: VlcTick,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item descriptor.
    pub fn new(id: u64, title: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
        }
    }
}

/// C-compatible type alias for `vlc_playlist_item_t`.
pub type vlc_playlist_item_t = VlcPlaylistItem;

/// Playlist helper to manage random playback (`struct randomizer`).
///
/// The vector `items` is partitioned by three indices (`head`, `next`, `history`):
/// ```text
/// 0              next  head          history       len
/// |---------------|-----|.............|-------------|
///  <------------------->               <----------->
///   determined range                   history range
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Randomizer<T = VlcPlaylistItem> {
    pub items: Vec<T>,
    pub xsubi: [u16; 3],
    pub loop_mode: bool,
    pub head: usize,
    pub next: usize,
    pub history: usize,
}

/// C-compatible type alias for `struct randomizer`.
pub type randomizer = Randomizer<VlcPlaylistItem>;

impl<T> Default for Randomizer<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Randomizer<T> {
    /// Initialize an empty randomizer with a freshly generated 48-bit PRNG state
    /// (`randomizer_Init`).
    pub fn new() -> Self {
        Self::with_seed(Self::generate_seed())
    }

    /// Initialize an empty randomizer with an explicit 48-bit `nrand48` seed.
    pub fn with_seed(xsubi: [u16; 3]) -> Self {
        Self {
            items: Vec::new(),
            xsubi,
            loop_mode: false,
            head: 0,
            next: 0,
            history: 0,
        }
    }

    /// Generate a non-deterministic 48-bit seed suitable for `xsubi`.
    fn generate_seed() -> [u16; 3] {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let ctr = SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut z = nanos ^ ctr.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        [
            (z & 0xFFFF) as u16,
            ((z >> 16) & 0xFFFF) as u16,
            ((z >> 32) & 0xFFFF) as u16,
        ]
    }

    /// POSIX `nrand48` 48-bit linear congruential generator over `xsubi`.
    fn nrand48(xsubi: &mut [u16; 3]) -> u32 {
        let mut x = (u64::from(xsubi[2]) << 32)
            | (u64::from(xsubi[1]) << 16)
            | u64::from(xsubi[0]);
        x = (x.wrapping_mul(0x0005_DEEC_E66D).wrapping_add(0xB)) & 0xFFFF_FFFF_FFFF;
        xsubi[0] = (x & 0xFFFF) as u16;
        xsubi[1] = ((x >> 16) & 0xFFFF) as u16;
        xsubi[2] = ((x >> 32) & 0xFFFF) as u16;
        ((x >> 17) & 0x7FFF_FFFF) as u32
    }

    /// Destroy/release the randomizer contents (`randomizer_Destroy`).
    pub fn destroy(&mut self) {
        self.clear();
        self.items = Vec::new();
    }

    /// Enable or disable "loop" mode (`randomizer_SetLoop`).
    pub fn set_loop(&mut self, loop_mode: bool) {
        self.loop_mode = loop_mode;
    }

    /// Return the number of items in the randomizer (`randomizer_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Return the number of items in the randomizer.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Return `true` if the randomizer contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Start a new random cycle (`randomizer_Reshuffle`).
    ///
    /// The "history" is lost, and `next` can be called `n` times if the
    /// randomizer contains `n` items (when loop is disabled).
    pub fn reshuffle(&mut self) {
        self.head = 0;
        self.next = 0;
        self.history = self.items.len();
    }

    fn determine_one_with_avoid(&mut self, avoid_last_n: usize) {
        let len = self.items.len();
        debug_assert!(self.head < len);
        debug_assert!(len - self.head > avoid_last_n);
        let range_len = len - self.head - avoid_last_n;
        let selected = self.head + ((Self::nrand48(&mut self.xsubi) as usize) % range_len);
        self.items.swap(self.head, selected);

        if self.head == self.history {
            self.history += 1;
        }
        self.head += 1;
    }

    fn determine_one(&mut self) {
        self.determine_one_with_avoid(0);
    }

    fn auto_reshuffle(&mut self) {
        let len = self.items.len();
        if len == 0 {
            return;
        }
        self.head = 0;
        self.next = 0;
        self.history = 0;
        let mut avoid_last_n = NOT_SAME_BEFORE.min(len - 1);
        while avoid_last_n > 0 {
            self.determine_one_with_avoid(avoid_last_n);
            avoid_last_n -= 1;
        }
    }

    /// Indicate whether there is a previous item (`randomizer_HasPrev`).
    pub fn has_prev(&self) -> bool {
        if !self.loop_mode {
            return self.next > 1;
        }
        let len = self.items.len();
        if len == 0 {
            return false;
        }
        (self.next + (len - self.history)) % len != 1
    }

    /// Indicate whether there is a next item (`randomizer_HasNext`).
    pub fn has_next(&self) -> bool {
        self.loop_mode || self.next < self.items.len()
    }

    /// Peek the previous item without changing the current one (`randomizer_PeekPrev`).
    pub fn peek_prev(&self) -> Option<&T> {
        if !self.has_prev() || self.items.is_empty() {
            return None;
        }
        let len = self.items.len();
        let index = (self.next + len - (2 % len)) % len;
        self.items.get(index)
    }

    fn prepare_next(&mut self) -> Option<usize> {
        if !self.has_next() || self.items.is_empty() {
            return None;
        }

        if self.next == self.items.len() && self.next == self.history {
            debug_assert!(self.loop_mode);
            self.auto_reshuffle();
        }

        if self.next == self.head {
            self.determine_one();
        }

        Some(self.next)
    }

    /// Peek the next item without changing the current one (`randomizer_PeekNext`).
    pub fn peek_next(&mut self) -> Option<&T> {
        let idx = self.prepare_next()?;
        self.items.get(idx)
    }

    /// Go back to the previous item (`randomizer_Prev`).
    pub fn prev(&mut self) -> Option<&T> {
        if !self.has_prev() || self.items.is_empty() {
            return None;
        }
        let len = self.items.len();
        let index = (self.next + len - (2 % len)) % len;
        self.next = if self.next > 0 {
            self.next - 1
        } else {
            len - 1
        };
        self.items.get(index)
    }

    /// Advance to the next item (`randomizer_Next`).
    pub fn next(&mut self) -> Option<&T> {
        let idx = self.prepare_next()?;
        self.next += 1;
        if self.next == self.items.len() && self.next != self.head {
            self.next = 0;
        }
        self.items.get(idx)
    }

    /// Add items from an iterator at the current `history` boundary.
    pub fn add<I>(&mut self, items: I) -> bool
    where
        I: IntoIterator<Item = T>,
    {
        let before = self.items.len();
        let insert_at = self.history;
        self.items.splice(insert_at..insert_at, items);
        let added = self.items.len() - before;
        if self.next > self.history {
            self.next += added;
        }
        self.history += added;
        true
    }

    /// Add items from a slice (`randomizer_Add`).
    pub fn add_slice(&mut self, items: &[T]) -> bool
    where
        T: Clone,
    {
        self.add(items.iter().cloned())
    }

    /// Clear all items and reset cursors (`randomizer_Clear`).
    pub fn clear(&mut self) {
        self.items.clear();
        self.head = 0;
        self.next = 0;
        self.history = 0;
    }

    fn select_index(&mut self, mut index: usize) {
        if self.history > 0 && index >= self.history {
            if index > self.history {
                self.items[self.history..=index].rotate_right(1);
                index = self.history;
            }
            self.history = (self.history + 1) % self.items.len();
        }

        if index >= self.head {
            self.items.swap(index, self.head);
            self.head += 1;
        } else if index < self.items.len() - 1 {
            self.items[index..self.head].rotate_left(1);
        }

        self.next = self.head;
    }

    fn remove_at(&mut self, mut index: usize) {
        if index < self.next {
            self.next -= 1;
        }

        if index < self.head {
            self.items[index..self.head].rotate_left(1);
            self.head -= 1;
            index = self.head;
        }

        if index < self.history {
            self.history -= 1;
            self.items.swap(index, self.history);
            index = self.history;
        }

        self.items.remove(index);
    }

    fn autoshrink(&mut self) {
        if self.items.capacity() > 16 && self.items.len().saturating_mul(4) <= self.items.capacity()
        {
            let target = self.items.len().saturating_mul(2).max(16);
            self.items.shrink_to(target);
        }
    }
}

impl<T: PartialEq> Randomizer<T> {
    /// Force the selection of a specific item (`randomizer_Select`).
    ///
    /// Returns `true` if `item` was present and selected, or `false` if not found.
    pub fn select(&mut self, item: &T) -> bool {
        if let Some(index) = self.items.iter().position(|x| x == item) {
            self.select_index(index);
            true
        } else {
            false
        }
    }

    /// Remove a single item if present.
    pub fn remove_one(&mut self, item: &T) -> bool {
        if let Some(index) = self.items.iter().position(|x| x == item) {
            self.remove_at(index);
            true
        } else {
            false
        }
    }

    /// Remove multiple items from the randomizer (`randomizer_Remove`).
    pub fn remove(&mut self, items: &[T]) {
        for item in items {
            let _ = self.remove_one(item);
        }
        self.autoshrink();
    }
}

/// Initialize an empty randomizer (`randomizer_Init`).
pub fn randomizer_Init<T>(randomizer: &mut Randomizer<T>) {
    *randomizer = Randomizer::new();
}

/// Destroy a randomizer (`randomizer_Destroy`).
pub fn randomizer_Destroy<T>(randomizer: &mut Randomizer<T>) {
    randomizer.destroy();
}

/// Enable or disable "loop" mode (`randomizer_SetLoop`).
pub fn randomizer_SetLoop<T>(randomizer: &mut Randomizer<T>, loop_mode: bool) {
    randomizer.set_loop(loop_mode);
}

/// Return the number of items in the randomizer (`randomizer_Count`).
///
/// Note: upstream `src/playlist/randomizer.h` declares a `bool` return type as
/// a C header typo while returning `items.size` (`== 0` in `control.c`); this
/// Rust port returns the exact `usize` item count.
pub fn randomizer_Count<T>(randomizer: &Randomizer<T>) -> usize {
    randomizer.count()
}

/// Start a new random cycle (`randomizer_Reshuffle`).
pub fn randomizer_Reshuffle<T>(randomizer: &mut Randomizer<T>) {
    randomizer.reshuffle();
}

/// Indicate whether there is a previous item (`randomizer_HasPrev`).
pub fn randomizer_HasPrev<T>(randomizer: &Randomizer<T>) -> bool {
    randomizer.has_prev()
}

/// Indicate whether there is a next item (`randomizer_HasNext`).
pub fn randomizer_HasNext<T>(randomizer: &Randomizer<T>) -> bool {
    randomizer.has_next()
}

/// Peek the previous item without changing the current one (`randomizer_PeekPrev`).
pub fn randomizer_PeekPrev<T>(randomizer: &Randomizer<T>) -> Option<&T> {
    randomizer.peek_prev()
}

/// Peek the next item without changing the current one (`randomizer_PeekNext`).
pub fn randomizer_PeekNext<T>(randomizer: &mut Randomizer<T>) -> Option<&T> {
    randomizer.peek_next()
}

/// Go back to the previous item (`randomizer_Prev`).
pub fn randomizer_Prev<T>(randomizer: &mut Randomizer<T>) -> Option<&T> {
    randomizer.prev()
}

/// Advance to the next item (`randomizer_Next`).
pub fn randomizer_Next<T>(randomizer: &mut Randomizer<T>) -> Option<&T> {
    randomizer.next()
}

/// Force the selection of a specific item (`randomizer_Select`).
pub fn randomizer_Select<T: PartialEq>(randomizer: &mut Randomizer<T>, item: &T) -> bool {
    randomizer.select(item)
}

/// Add items to the randomizer (`randomizer_Add`).
pub fn randomizer_Add<T: Clone>(randomizer: &mut Randomizer<T>, items: &[T]) -> bool {
    randomizer.add_slice(items)
}

/// Remove items from the randomizer (`randomizer_Remove`).
pub fn randomizer_Remove<T: PartialEq>(randomizer: &mut Randomizer<T>, items: &[T]) {
    randomizer.remove(items);
}

/// Clear the randomizer (`randomizer_Clear`).
pub fn randomizer_Clear<T>(randomizer: &mut Randomizer<T>) {
    randomizer.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_items_selected_exactly_once() {
        let mut r = Randomizer::with_seed([0x1234, 0x5678, 0x9ABC]);
        let items: Vec<usize> = (0..64).collect();
        assert!(randomizer_Add(&mut r, &items));
        assert_eq!(randomizer_Count(&r), 64);

        let mut seen = [false; 64];
        for _ in 0..64 {
            assert!(randomizer_HasNext(&r));
            let item = *randomizer_Next(&mut r).expect("expected next item");
            assert!(!seen[item], "item {item} selected twice");
            seen[item] = true;
        }
        assert!(!randomizer_HasNext(&r));
        assert!(randomizer_Next(&mut r).is_none());
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn loop_cycle_avoids_immediate_repeat() {
        let mut r = Randomizer::with_seed([0xCAFE, 0xBABE, 0x0001]);
        randomizer_SetLoop(&mut r, true);
        let items: Vec<usize> = (0..5).collect();
        assert!(randomizer_Add(&mut r, &items));

        let mut prev_last = None;
        for _cycle in 0..10 {
            let mut seen = [false; 5];
            let mut first = None;
            let mut last = 0;
            for i in 0..5 {
                assert!(randomizer_HasNext(&r));
                let item = *randomizer_Next(&mut r).expect("loop item");
                if i == 0 {
                    first = Some(item);
                }
                last = item;
                assert!(!seen[item]);
                seen[item] = true;
            }
            if let Some(pl) = prev_last {
                assert_ne!(first, Some(pl), "repeated last item across loop boundary");
            }
            prev_last = Some(last);
        }
    }

    #[test]
    fn prev_peek_and_empty_loop_behavior() {
        let mut r: Randomizer<usize> = Randomizer::with_seed([1, 2, 3]);
        assert!(!randomizer_HasPrev(&r));
        assert!(!randomizer_HasNext(&r));

        randomizer_SetLoop(&mut r, true);
        assert!(!randomizer_HasPrev(&r));
        assert!(randomizer_HasNext(&r));
        assert!(randomizer_Next(&mut r).is_none());

        randomizer_SetLoop(&mut r, false);
        assert!(randomizer_Add(&mut r, &[10, 20, 30, 40]));

        let mut order = Vec::new();
        for _ in 0..4 {
            let peeked = *randomizer_PeekNext(&mut r).expect("peek next");
            let next = *randomizer_Next(&mut r).expect("next");
            assert_eq!(peeked, next);
            order.push(next);
        }
        assert!(!randomizer_HasNext(&r));

        for &expected in order[..3].iter().rev() {
            assert!(randomizer_HasPrev(&r));
            let peeked = *randomizer_PeekPrev(&r).expect("peek prev");
            let prev = *randomizer_Prev(&mut r).expect("prev");
            assert_eq!(peeked, expected);
            assert_eq!(prev, expected);
        }
        assert!(!randomizer_HasPrev(&r));
    }

    #[test]
    fn dynamic_add_select_and_remove_preserve_cycle() {
        let mut r = Randomizer::with_seed([0xAAAA, 0xBBBB, 0xCCCC]);
        let initial: Vec<usize> = (0..10).collect();
        assert!(randomizer_Add(&mut r, &initial));

        let mut picked = Vec::new();
        for _ in 0..4 {
            picked.push(*randomizer_Next(&mut r).unwrap());
        }

        // Force-select an already picked item and verify history prev ordering
        let reselect = picked[1];
        assert!(randomizer_Select(&mut r, &reselect));
        assert_eq!(randomizer_Prev(&mut r), Some(&picked[3]));
        assert_eq!(randomizer_Next(&mut r), Some(&reselect));

        // Remove 2 already-picked and 2 unpicked items, and add 2 new items
        let to_remove = [picked[0], picked[2], r.items[8], r.items[9]];
        randomizer_Remove(&mut r, &to_remove);
        assert!(randomizer_Add(&mut r, &[100, 101]));

        let mut remaining = Vec::new();
        while let Some(&item) = randomizer_Next(&mut r) {
            assert!(!to_remove.contains(&item));
            remaining.push(item);
        }
        // Remaining should contain the 2 newly added items and all unpicked non-removed items
        assert!(remaining.contains(&100));
        assert!(remaining.contains(&101));
        assert_eq!(randomizer_Count(&r), 8);
    }

    #[test]
    fn reshuffle_clear_and_destroy() {
        let mut r = Randomizer::new();
        let items = [
            VlcPlaylistItem::new(1, "Track 1", "file:///1.flac"),
            VlcPlaylistItem::new(2, "Track 2", "file:///2.flac"),
        ];
        assert!(randomizer_Add(&mut r, &items));
        assert_eq!(randomizer_Count(&r), 2);

        let _ = randomizer_Next(&mut r).unwrap();
        randomizer_Reshuffle(&mut r);
        assert_eq!(r.head, 0);
        assert_eq!(r.next, 0);
        assert_eq!(r.history, 2);
        assert!(!randomizer_HasPrev(&r));

        randomizer_Clear(&mut r);
        assert_eq!(randomizer_Count(&r), 0);
        assert!(r.is_empty());

        randomizer_Destroy(&mut r);
        assert_eq!(randomizer_Count(&r), 0);
    }
}
