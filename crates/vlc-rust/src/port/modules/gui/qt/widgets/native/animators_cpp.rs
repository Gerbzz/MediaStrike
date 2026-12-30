//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/animators.cpp`
//! (and its companion declarations in `modules/gui/qt/widgets/native/animators.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2006-2014 the VideoLAN team
//! - Upstream file license: GPL-2.0-or-later (videolan/vlc Qt interface; project
//!   provenance: LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Default frame rate for [`BasicAnimator`] and [`DelegateAnimationHelper`].
pub const DEFAULT_ANIMATOR_FPS: i32 = 15;

/// Infinite loop sentinel matching `QAbstractAnimation::setLoopCount(-1)`.
pub const ANIMATOR_LOOP_INFINITE: i32 = -1;

/// Default loop duration (in milliseconds) reported by [`BasicAnimator::duration`].
pub const BASIC_ANIMATOR_DURATION_MS: i32 = 1000;

/// Animation playback state matching `QAbstractAnimation::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnimationState {
    #[default]
    Stopped,
    Paused,
    Running,
}

/// Core frame-based animator ported from `BasicAnimator`.
///
/// Tracks FPS, per-frame millisecond interval, current frame index, loop count,
/// playback state, and monotonic change counters for `frameChanged` signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicAnimator {
    fps: i32,
    interval: i32,
    current_frame: i32,
    loop_count: i32,
    state: AnimationState,
    frame_change_count: u64,
}

impl Default for BasicAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl BasicAnimator {
    /// Creates a new [`BasicAnimator`] at 15 FPS with infinite looping (`-1`),
    /// matching `BasicAnimator::BasicAnimator`.
    pub fn new() -> Self {
        let mut anim = Self {
            fps: 0,
            interval: 0,
            current_frame: 0,
            loop_count: ANIMATOR_LOOP_INFINITE,
            state: AnimationState::Stopped,
            frame_change_count: 0,
        };
        anim.set_fps(DEFAULT_ANIMATOR_FPS);
        anim.set_loop_count(ANIMATOR_LOOP_INFINITE);
        anim
    }

    /// Sets the target frames per second and recomputes `interval = (1000.0 / fps) as i32`.
    pub fn set_fps(&mut self, fps: i32) {
        self.fps = fps;
        if fps > 0 {
            self.interval = (1000.0_f64 / f64::from(fps)) as i32;
        } else {
            self.interval = 0;
        }
    }

    /// Returns the configured FPS.
    pub const fn fps(&self) -> i32 {
        self.fps
    }

    /// Returns the frame interval in milliseconds.
    pub const fn interval(&self) -> i32 {
        self.interval
    }

    /// Returns the current frame index.
    pub const fn current_frame(&self) -> i32 {
        self.current_frame
    }

    /// Returns the loop count (`-1` means infinite).
    pub const fn loop_count(&self) -> i32 {
        self.loop_count
    }

    /// Sets the loop count (`-1` means infinite).
    pub fn set_loop_count(&mut self, loop_count: i32) {
        self.loop_count = loop_count;
    }

    /// Returns the animation duration in milliseconds (`1000`).
    pub const fn duration(&self) -> i32 {
        BASIC_ANIMATOR_DURATION_MS
    }

    /// Returns the animation duration as a [`VlcTick`].
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration() as i64)
    }

    /// Returns the current playback state.
    pub const fn state(&self) -> AnimationState {
        self.state
    }

    /// Transitions the animator into [`AnimationState::Running`].
    pub fn start(&mut self) {
        self.state = AnimationState::Running;
    }

    /// Transitions the animator into [`AnimationState::Stopped`].
    pub fn stop(&mut self) {
        self.state = AnimationState::Stopped;
    }

    /// Transitions the animator into [`AnimationState::Paused`] when running.
    pub fn pause(&mut self) {
        if self.state == AnimationState::Running {
            self.state = AnimationState::Paused;
        }
    }

    /// Resumes playback from [`AnimationState::Paused`] to [`AnimationState::Running`].
    pub fn resume(&mut self) {
        if self.state == AnimationState::Paused {
            self.state = AnimationState::Running;
        }
    }

    /// Returns how many times `frameChanged` has been emitted.
    pub const fn frame_change_count(&self) -> u64 {
        self.frame_change_count
    }

    /// Advances the animator to `msecs`, returning `true` when `frameChanged` is emitted.
    ///
    /// Matches `BasicAnimator::updateCurrentTime(int msecs)`:
    /// `msecs += interval / 2; i = msecs / interval`.
    pub fn update_current_time(&mut self, msecs: i32) -> bool {
        if self.interval <= 0 {
            return false;
        }
        let adjusted = msecs.saturating_add(self.interval / 2);
        let i = adjusted / self.interval;
        if i != self.current_frame {
            self.current_frame = i;
            self.frame_change_count = self.frame_change_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    /// Advances the animator using a [`VlcTick`] timestamp.
    pub fn update_current_tick(&mut self, tick: VlcTick) -> bool {
        let msecs = ms_from_vlc_tick(tick).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.update_current_time(msecs)
    }
}

/// Pure-Rust representation of a rendered SVG/pixmap frame (`QPixmap`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnimatorPixmap {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl AnimatorPixmap {
    /// Creates a pixmap descriptor for an SVG resource name at `(width, height)`.
    pub fn from_svg_name(name: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            name: name.into(),
            width,
            height,
            pixels: Vec::new(),
        }
    }

    /// Creates a pixmap with explicit RGBA/pixel payload bytes.
    pub fn with_pixels(
        name: impl Into<String>,
        width: i32,
        height: i32,
        pixels: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            width,
            height,
            pixels,
        }
    }
}

/// Animated pixmap sequence ported from `PixmapAnimator`.
///
/// Pre-loads a list of SVG/pixmap frames at a fixed `(width, height)`, defaults FPS
/// to the frame count (1-second loop), and emits `pixmapReady` when the active frame
/// index changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixmapAnimator {
    base: BasicAnimator,
    pixmaps: Vec<AnimatorPixmap>,
    current_pixmap: AnimatorPixmap,
    pixmap_ready_count: u64,
}

impl PixmapAnimator {
    /// Constructs a [`PixmapAnimator`] using the default SVG-descriptor loader.
    ///
    /// Returns [`VlcError::InvalidArg`] if `frames` is empty (mirroring C++'s
    /// requirement that `pixmaps.at(0)` exists).
    pub fn new<S: Into<String>>(frames: Vec<S>, width: i32, height: i32) -> VlcResult<Self> {
        Self::new_with_loader(frames, width, height, |name, w, h| {
            AnimatorPixmap::from_svg_name(name, w, h)
        })
    }

    /// Constructs a [`PixmapAnimator`] using a custom `loader` analogous to
    /// `ImageHelper::loadSvgToPixmap(name, width, height)`.
    pub fn new_with_loader<S, F>(
        frames: Vec<S>,
        width: i32,
        height: i32,
        mut loader: F,
    ) -> VlcResult<Self>
    where
        S: Into<String>,
        F: FnMut(String, i32, i32) -> AnimatorPixmap,
    {
        if frames.is_empty() {
            return Err(VlcError::InvalidArg(
                "PixmapAnimator requires at least one frame".to_owned(),
            ));
        }
        let pixmaps: Vec<AnimatorPixmap> = frames
            .into_iter()
            .map(|name| loader(name.into(), width, height))
            .collect();
        let current_pixmap = pixmaps[0].clone();
        let mut base = BasicAnimator::new();
        let count = i32::try_from(pixmaps.len()).unwrap_or(i32::MAX);
        base.set_fps(count);
        Ok(Self {
            base,
            pixmaps,
            current_pixmap,
            pixmap_ready_count: 0,
        })
    }

    /// Returns a reference to the underlying [`BasicAnimator`].
    pub const fn base(&self) -> &BasicAnimator {
        &self.base
    }

    /// Returns a mutable reference to the underlying [`BasicAnimator`].
    pub fn base_mut(&mut self) -> &mut BasicAnimator {
        &mut self.base
    }

    /// Returns all preloaded pixmaps.
    pub fn pixmaps(&self) -> &[AnimatorPixmap] {
        &self.pixmaps
    }

    /// Returns the currently active pixmap (`PixmapAnimator::getPixmap`).
    pub const fn get_pixmap(&self) -> &AnimatorPixmap {
        &self.current_pixmap
    }

    /// Returns total animation duration in milliseconds (`interval * pixmaps.count()`).
    pub fn duration(&self) -> i32 {
        let count = i32::try_from(self.pixmaps.len()).unwrap_or(i32::MAX);
        self.base.interval().saturating_mul(count)
    }

    /// Returns how many times `pixmapReady` has been emitted.
    pub const fn pixmap_ready_count(&self) -> u64 {
        self.pixmap_ready_count
    }

    /// Advances the pixmap animation to `msecs`.
    ///
    /// Matches `PixmapAnimator::updateCurrentTime(int msecs)`:
    /// computes `i = msecs / interval`, clamps `i` to `pixmaps.len() - 1`, and
    /// emits `pixmapReady` (returning `Some(&AnimatorPixmap)`) when `i != current_frame`.
    pub fn update_current_time(&mut self, msecs: i32) -> Option<&AnimatorPixmap> {
        let interval = self.base.interval();
        if interval <= 0 || self.pixmaps.is_empty() {
            return None;
        }
        let mut i = msecs / interval;
        let max_idx = (self.pixmaps.len() - 1) as i32;
        if i >= self.pixmaps.len() as i32 {
            i = max_idx;
        }
        if i < 0 {
            i = 0;
        }
        if i != self.base.current_frame() {
            self.base.current_frame = i;
            self.current_pixmap = self.pixmaps[i as usize].clone();
            self.pixmap_ready_count = self.pixmap_ready_count.saturating_add(1);
            Some(&self.current_pixmap)
        } else {
            None
        }
    }

    /// Advances the pixmap animation using a [`VlcTick`] timestamp.
    pub fn update_current_tick(&mut self, tick: VlcTick) -> Option<&AnimatorPixmap> {
        let msecs = ms_from_vlc_tick(tick).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.update_current_time(msecs)
    }
}

/// Persistent model item index ported from `QModelIndex` / `QPersistentModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    pub row: i32,
    pub column: i32,
    pub internal_id: u64,
    valid: bool,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    /// Returns an invalid model index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            internal_id: 0,
            valid: false,
        }
    }

    /// Creates a model index for `(row, column)`; valid iff both are non-negative.
    pub const fn new(row: i32, column: i32) -> Self {
        Self {
            row,
            column,
            internal_id: 0,
            valid: row >= 0 && column >= 0,
        }
    }

    /// Creates a model index with an explicit `internal_id`.
    pub const fn with_id(row: i32, column: i32, internal_id: u64) -> Self {
        Self {
            row,
            column,
            internal_id,
            valid: row >= 0 && column >= 0,
        }
    }

    /// Returns `true` if this index points to a valid model item.
    pub const fn is_valid(&self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }

    /// Marks the persistent index as invalid (e.g., when removed from the model).
    pub fn invalidate(&mut self) {
        self.valid = false;
    }
}

/// Alias matching `QPersistentModelIndex` usage in `DelegateAnimationHelper`.
pub type PersistentModelIndex = ModelIndex;

/// Target view abstraction mirroring the `QAbstractItemView` methods used by
/// `DelegateAnimationHelper::updateDelegate`.
pub trait ItemViewTarget {
    /// Returns whether the view has an active viewport widget (`view->viewport() != nullptr`).
    fn has_viewport(&self) -> bool;

    /// Repaints the entire viewport (`view->viewport()->update()`).
    fn update_viewport(&mut self);

    /// Repaints a specific model index (`view->update(index)`).
    fn update_index(&mut self, index: ModelIndex);
}

/// Lightweight in-memory [`ItemViewTarget`] recording viewport and index repaint requests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecordedItemView {
    pub has_viewport: bool,
    pub viewport_updates: u64,
    pub updated_indices: Vec<ModelIndex>,
}

impl RecordedItemView {
    pub fn new(has_viewport: bool) -> Self {
        Self {
            has_viewport,
            viewport_updates: 0,
            updated_indices: Vec::new(),
        }
    }
}

impl ItemViewTarget for RecordedItemView {
    fn has_viewport(&self) -> bool {
        self.has_viewport
    }

    fn update_viewport(&mut self) {
        self.viewport_updates = self.viewport_updates.saturating_add(1);
    }

    fn update_index(&mut self, index: ModelIndex) {
        self.updated_indices.push(index);
    }
}

/// Helper coordinating a [`BasicAnimator`] with an item view delegate,
/// ported from `DelegateAnimationHelper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegateAnimationHelper<V: ItemViewTarget> {
    view: V,
    animator: BasicAnimator,
    index: PersistentModelIndex,
}

impl<V: ItemViewTarget> DelegateAnimationHelper<V> {
    /// Creates a new [`DelegateAnimationHelper`].
    ///
    /// When `animator` is `None`, constructs a default [`BasicAnimator`] configured
    /// with 15 FPS and infinite looping (`-1`), matching C++.
    pub fn new(view: V, animator: Option<BasicAnimator>) -> Self {
        let animator = animator.unwrap_or_else(|| {
            let mut a = BasicAnimator::new();
            a.set_fps(DEFAULT_ANIMATOR_FPS);
            a.set_loop_count(ANIMATOR_LOOP_INFINITE);
            a
        });
        let mut helper = Self {
            view,
            animator,
            index: PersistentModelIndex::invalid(),
        };
        helper.set_index(ModelIndex::invalid());
        helper
    }

    /// Sets the tracked persistent model index.
    pub fn set_index(&mut self, index: ModelIndex) {
        self.index = index;
    }

    /// Starts or stops the underlying animator (`DelegateAnimationHelper::run`).
    pub fn run(&mut self, b_run: bool) {
        if b_run {
            if !self.is_running() {
                self.animator.start();
            }
        } else {
            self.animator.stop();
        }
    }

    /// Returns `true` when the underlying animator is in [`AnimationState::Running`].
    pub fn is_running(&self) -> bool {
        self.animator.state() == AnimationState::Running
    }

    /// Returns the tracked persistent model index.
    pub const fn get_index(&self) -> &PersistentModelIndex {
        &self.index
    }

    /// Returns a mutable reference to the tracked persistent model index.
    pub fn index_mut(&mut self) -> &mut PersistentModelIndex {
        &mut self.index
    }

    /// Returns a reference to the target view.
    pub const fn view(&self) -> &V {
        &self.view
    }

    /// Returns a mutable reference to the target view.
    pub fn view_mut(&mut self) -> &mut V {
        &mut self.view
    }

    /// Returns a reference to the underlying [`BasicAnimator`].
    pub const fn animator(&self) -> &BasicAnimator {
        &self.animator
    }

    /// Returns a mutable reference to the underlying [`BasicAnimator`].
    pub fn animator_mut(&mut self) -> &mut BasicAnimator {
        &mut self.animator
    }

    /// Slot invoked on `frameChanged` (`DelegateAnimationHelper::updateDelegate`).
    ///
    /// Stops the animation if `index` is no longer valid so it cannot run
    /// indefinitely after removal from the model; otherwise updates the viewport
    /// or the specific item index.
    pub fn update_delegate(&mut self) {
        if !self.index.is_valid() {
            self.run(false);
        } else if self.view.has_viewport() {
            self.view.update_viewport();
        } else {
            self.view.update_index(self.index);
        }
    }

    /// Drives the connected animator with `msecs` and triggers [`Self::update_delegate`]
    /// whenever `frameChanged` is emitted (emulating the Qt signal/slot connection).
    pub fn step_time(&mut self, msecs: i32) -> bool {
        if self.animator.state() != AnimationState::Running {
            return false;
        }
        let changed = self.animator.update_current_time(msecs);
        if changed {
            self.update_delegate();
        }
        changed
    }

    /// Drives the connected animator using a [`VlcTick`] timestamp.
    pub fn step_tick(&mut self, tick: VlcTick) -> bool {
        let msecs = ms_from_vlc_tick(tick).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.step_time(msecs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_animator_defaults_and_frame_rounding() {
        let mut anim = BasicAnimator::new();
        assert_eq!(anim.fps(), 15);
        assert_eq!(anim.interval(), 66);
        assert_eq!(anim.loop_count(), -1);
        assert_eq!(anim.duration(), 1000);
        assert_eq!(anim.current_frame(), 0);
        assert_eq!(anim.state(), AnimationState::Stopped);

        // msecs = 32 -> (32 + 33) / 66 = 0 -> unchanged
        assert!(!anim.update_current_time(32));
        assert_eq!(anim.current_frame(), 0);
        assert_eq!(anim.frame_change_count(), 0);

        // msecs = 33 -> (33 + 33) / 66 = 1 -> frameChanged emitted
        assert!(anim.update_current_time(33));
        assert_eq!(anim.current_frame(), 1);
        assert_eq!(anim.frame_change_count(), 1);

        // VlcTick conversion path: 100ms -> (100 + 33) / 66 = 2
        assert!(anim.update_current_tick(vlc_tick_from_ms(100)));
        assert_eq!(anim.current_frame(), 2);
        assert_eq!(anim.frame_change_count(), 2);
    }

    #[test]
    fn pixmap_animator_sequence_and_clamping() {
        let err = PixmapAnimator::new(Vec::<String>::new(), 16, 16).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let frames = vec!["spinner_0.svg", "spinner_1.svg", "spinner_2.svg", "spinner_3.svg"];
        let mut pa = PixmapAnimator::new(frames, 24, 24).expect("non-empty frames");
        assert_eq!(pa.base().fps(), 4);
        assert_eq!(pa.base().interval(), 250);
        assert_eq!(pa.duration(), 1000);
        assert_eq!(pa.get_pixmap().name, "spinner_0.svg");
        assert_eq!(pa.get_pixmap().width, 24);
        assert_eq!(pa.get_pixmap().height, 24);

        // Frame 0 -> no change
        assert!(pa.update_current_time(200).is_none());
        // Frame 2
        let pix = pa.update_current_time(550).expect("should advance to frame 2");
        assert_eq!(pix.name, "spinner_2.svg");
        assert_eq!(pa.pixmap_ready_count(), 1);

        // Overshoot msecs clamps to last frame (index 3)
        let last = pa.update_current_time(5000).expect("should clamp to frame 3");
        assert_eq!(last.name, "spinner_3.svg");
        assert_eq!(pa.base().current_frame(), 3);
        assert_eq!(pa.pixmap_ready_count(), 2);
    }

    #[test]
    fn delegate_helper_viewport_and_invalid_index_stop() {
        let view = RecordedItemView::new(true);
        let mut helper = DelegateAnimationHelper::new(view, None);
        assert!(!helper.is_running());
        assert!(!helper.get_index().is_valid());

        // Set valid index and run
        helper.set_index(ModelIndex::new(2, 0));
        helper.run(true);
        assert!(helper.is_running());

        assert!(helper.step_time(66));
        assert_eq!(helper.view().viewport_updates, 1);
        assert!(helper.view().updated_indices.is_empty());

        // Invalidate index -> next frameChanged stops the animation automatically
        helper.index_mut().invalidate();
        assert!(helper.step_time(132));
        assert!(!helper.is_running());
        assert_eq!(helper.view().viewport_updates, 1);
    }

    #[test]
    fn delegate_helper_without_viewport_updates_specific_index() {
        let view = RecordedItemView::new(false);
        let mut helper = DelegateAnimationHelper::new(view, None);
        let idx = ModelIndex::with_id(4, 1, 99);
        helper.set_index(idx);
        helper.run(true);

        assert!(helper.step_time(66));
        assert_eq!(helper.view().viewport_updates, 0);
        assert_eq!(helper.view().updated_indices, vec![idx]);
    }
}
