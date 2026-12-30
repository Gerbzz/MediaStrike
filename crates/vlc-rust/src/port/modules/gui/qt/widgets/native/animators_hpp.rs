//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/animators.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/animators.hpp` (Object animators)
//! - Copyright (C) 2006-2014 the VideoLAN team
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides pure-Rust equivalents of `BasicAnimator`, `PixmapAnimator`, and
//! `DelegateAnimationHelper` without external GUI toolkit dependencies.

use crate::prelude::*;

/// Default frame rate (frames per second) for [`BasicAnimator`].
pub const DEFAULT_ANIMATOR_FPS: i32 = 15;

/// Default loop duration in milliseconds for [`BasicAnimator`].
pub const DEFAULT_ANIMATOR_DURATION_MS: i32 = 1000;

/// Infinite loop count sentinel matching `QAbstractAnimation::setLoopCount(-1)`.
pub const ANIMATOR_INFINITE_LOOPS: i32 = -1;

/// Execution state of an animation, mirroring `QAbstractAnimation::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AnimationState {
    #[default]
    Stopped,
    Paused,
    Running,
}

/// Common interface mirroring `QAbstractAnimation` used by VLC Qt animators.
pub trait AbstractAnimation {
    fn state(&self) -> AnimationState;
    fn loop_count(&self) -> i32;
    fn set_loop_count(&mut self, loop_count: i32);
    fn current_time(&self) -> i32;
    fn current_loop(&self) -> i32;
    fn duration(&self) -> i32;
    fn start(&mut self);
    fn stop(&mut self);
    fn pause(&mut self);
    fn resume(&mut self);
    fn set_current_time(&mut self, msecs: i32);
    fn update_current_time(&mut self, msecs: i32);
}

/// Pure-Rust representation of a loaded pixmap frame (`QPixmap`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pixmap {
    /// Resource path or name passed to the animator (e.g. SVG asset identifier).
    pub source: String,
    /// Target width in pixels.
    pub width: i32,
    /// Target height in pixels.
    pub height: i32,
    /// Zero-based index of this frame within the animation sequence.
    pub frame_index: usize,
}

impl Pixmap {
    /// Creates a new pixmap descriptor.
    pub fn new(source: impl Into<String>, width: i32, height: i32, frame_index: usize) -> Self {
        Self {
            source: source.into(),
            width,
            height,
            frame_index,
        }
    }

    /// Returns `true` if the pixmap has positive dimensions.
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0 && !self.source.is_empty()
    }
}

/// Model index value mirroring `QModelIndex`.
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
    /// Constructs an invalid model index (`QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            internal_id: 0,
            valid: false,
        }
    }

    /// Constructs a valid model index at `(row, column)`.
    pub const fn new(row: i32, column: i32, internal_id: u64) -> Self {
        let valid = row >= 0 && column >= 0;
        Self {
            row,
            column,
            internal_id,
            valid,
        }
    }

    /// Returns `true` if this index points to a valid model item.
    pub const fn is_valid(&self) -> bool {
        self.valid && self.row >= 0 && self.column >= 0
    }
}

/// Persistent model index mirroring `QPersistentModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PersistentModelIndex {
    inner: ModelIndex,
}

impl PersistentModelIndex {
    /// Constructs an invalid persistent model index.
    pub const fn invalid() -> Self {
        Self {
            inner: ModelIndex::invalid(),
        }
    }

    /// Creates a persistent index from a [`ModelIndex`].
    pub const fn from_index(index: ModelIndex) -> Self {
        Self { inner: index }
    }

    /// Returns `true` if the tracked index is still valid.
    pub const fn is_valid(&self) -> bool {
        self.inner.is_valid()
    }

    /// Invalidates the persistent index (e.g. when the row is removed from the model).
    pub fn invalidate(&mut self) {
        self.inner = ModelIndex::invalid();
    }

    /// Returns the underlying [`ModelIndex`].
    pub const fn as_index(&self) -> ModelIndex {
        self.inner
    }
}

impl From<ModelIndex> for PersistentModelIndex {
    fn from(index: ModelIndex) -> Self {
        Self::from_index(index)
    }
}

/// Abstract item-view update sink mirroring `QAbstractItemView` viewport/index updates.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ItemViewTarget {
    /// Whether the view has an attached viewport widget (`view->viewport() != nullptr`).
    pub has_viewport: bool,
    /// Number of full viewport repaints requested.
    pub viewport_update_count: u64,
    /// Model indices explicitly requested for repaint via `view->update(index)`.
    pub updated_indices: Vec<PersistentModelIndex>,
}

impl ItemViewTarget {
    /// Creates a new item-view target.
    pub fn new(has_viewport: bool) -> Self {
        Self {
            has_viewport,
            viewport_update_count: 0,
            updated_indices: Vec::new(),
        }
    }

    /// Requests a repaint of the viewport or the specific `index`.
    pub fn request_update(&mut self, index: &PersistentModelIndex) {
        if self.has_viewport {
            self.viewport_update_count = self.viewport_update_count.saturating_add(1);
        } else {
            self.updated_indices.push(*index);
        }
    }
}

/// Fixed-rate frame-stepping animator mirroring upstream `BasicAnimator`.
///
/// Emits `frameChanged` (tracked via `frame_changed_count()` and `take_frame_changed()`)
/// whenever the computed frame index changes during time progression.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasicAnimator {
    fps: i32,
    interval: i32,
    current_frame: i32,
    state: AnimationState,
    loop_count: i32,
    current_time_ms: i32,
    current_loop: i32,
    frame_changed_count: u64,
    pending_frame_changed: bool,
}

impl Default for BasicAnimator {
    fn default() -> Self {
        Self::new()
    }
}

impl BasicAnimator {
    /// Creates a new `BasicAnimator` configured at 15 FPS with infinite looping,
    /// matching `BasicAnimator::BasicAnimator(QObject *parent)`.
    pub fn new() -> Self {
        let mut anim = Self {
            fps: 0,
            interval: 0,
            current_frame: 0,
            state: AnimationState::Stopped,
            loop_count: ANIMATOR_INFINITE_LOOPS,
            current_time_ms: 0,
            current_loop: 0,
            frame_changed_count: 0,
            pending_frame_changed: false,
        };
        anim.set_fps(DEFAULT_ANIMATOR_FPS);
        anim
    }

    /// Sets the target frames-per-second and recomputes `interval = 1000.0 / fps`.
    ///
    /// Non-positive values are clamped to `1` to avoid division by zero; use
    /// [`Self::try_set_fps`] when strict validation is required.
    pub fn set_fps(&mut self, fps: i32) {
        let safe_fps = if fps > 0 { fps } else { 1 };
        self.fps = safe_fps;
        self.interval = (1000.0_f64 / f64::from(safe_fps)) as i32;
    }

    /// Validated FPS setter returning [`VlcError::InvalidArg`] for `fps <= 0`.
    pub fn try_set_fps(&mut self, fps: i32) -> VlcResult<()> {
        if fps <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "BasicAnimator FPS must be positive, got {fps}"
            )));
        }
        self.set_fps(fps);
        Ok(())
    }

    /// Returns the configured FPS.
    pub const fn fps(&self) -> i32 {
        self.fps
    }

    /// Returns the frame interval in milliseconds (`1000.0 / fps` truncated).
    pub const fn interval(&self) -> i32 {
        self.interval
    }

    /// Returns the current frame index.
    pub const fn current_frame(&self) -> i32 {
        self.current_frame
    }

    /// Returns the total number of `frameChanged` emissions observed.
    pub const fn frame_changed_count(&self) -> u64 {
        self.frame_changed_count
    }

    /// Consumes and returns whether `frameChanged` was emitted since the last check.
    pub fn take_frame_changed(&mut self) -> bool {
        let changed = self.pending_frame_changed;
        self.pending_frame_changed = false;
        changed
    }

    /// Advances the running animation by `delta_ms` milliseconds.
    ///
    /// Does nothing if the animation is not [`AnimationState::Running`].
    pub fn advance_by(&mut self, delta_ms: i32) {
        let duration = self.duration();
        if advance_loop_state(self, duration, delta_ms) {
            self.update_current_time(self.current_time_ms);
        }
    }

    /// Advances the running animation using a VLC microsecond tick delta.
    pub fn advance_by_tick(&mut self, delta: VlcTick) {
        if delta <= 0 {
            return;
        }
        let delta_ms = ms_from_vlc_tick(delta).clamp(0, i64::from(i32::MAX)) as i32;
        self.advance_by(delta_ms);
    }
}

fn advance_loop_state(anim: &mut BasicAnimator, duration: i32, delta_ms: i32) -> bool {
    if anim.state != AnimationState::Running || delta_ms <= 0 || duration <= 0 {
        return false;
    }
    let msecs = anim.current_time_ms.saturating_add(delta_ms).max(0);
    if anim.loop_count < 0 {
        anim.current_loop = anim.current_loop.saturating_add(msecs / duration);
        anim.current_time_ms = msecs % duration;
    } else if anim.loop_count == 0 {
        anim.current_loop = 0;
        if msecs >= duration {
            anim.current_time_ms = duration;
            anim.state = AnimationState::Stopped;
        } else {
            anim.current_time_ms = msecs;
        }
    } else {
        let abs_ms = anim
            .current_loop
            .saturating_mul(duration)
            .saturating_add(msecs);
        let total_duration = duration.saturating_mul(anim.loop_count);
        if abs_ms >= total_duration {
            anim.current_loop = anim.loop_count.saturating_sub(1);
            anim.current_time_ms = duration;
            anim.state = AnimationState::Stopped;
        } else {
            anim.current_loop = abs_ms / duration;
            anim.current_time_ms = abs_ms % duration;
        }
    }
    true
}

fn seek_loop_state(anim: &mut BasicAnimator, duration: i32, msecs: i32) -> i32 {
    if duration <= 0 {
        anim.current_time_ms = 0;
        return 0;
    }
    let clamped = msecs.max(0);
    if anim.loop_count < 0 {
        anim.current_loop = clamped / duration;
        anim.current_time_ms = clamped % duration;
    } else {
        let loops = anim.loop_count.max(1);
        let total = duration.saturating_mul(loops);
        if clamped >= total {
            anim.current_loop = loops.saturating_sub(1);
            anim.current_time_ms = duration;
        } else {
            anim.current_loop = clamped / duration;
            anim.current_time_ms = clamped % duration;
        }
    }
    anim.current_time_ms
}

impl AbstractAnimation for BasicAnimator {
    fn state(&self) -> AnimationState {
        self.state
    }

    fn loop_count(&self) -> i32 {
        self.loop_count
    }

    fn set_loop_count(&mut self, loop_count: i32) {
        self.loop_count = loop_count;
    }

    fn current_time(&self) -> i32 {
        self.current_time_ms
    }

    fn current_loop(&self) -> i32 {
        self.current_loop
    }

    fn duration(&self) -> i32 {
        DEFAULT_ANIMATOR_DURATION_MS
    }

    fn start(&mut self) {
        if self.state == AnimationState::Stopped {
            self.current_time_ms = 0;
            self.current_loop = 0;
        }
        self.state = AnimationState::Running;
    }

    fn stop(&mut self) {
        self.state = AnimationState::Stopped;
        self.current_time_ms = 0;
        self.current_loop = 0;
        self.current_frame = 0;
    }

    fn pause(&mut self) {
        if self.state == AnimationState::Running {
            self.state = AnimationState::Paused;
        }
    }

    fn resume(&mut self) {
        if self.state == AnimationState::Paused {
            self.state = AnimationState::Running;
        }
    }

    fn set_current_time(&mut self, msecs: i32) {
        let duration = self.duration();
        let target_ms = seek_loop_state(self, duration, msecs);
        self.update_current_time(target_ms);
    }

    fn update_current_time(&mut self, msecs: i32) {
        if self.interval <= 0 {
            return;
        }
        let adjusted = msecs.saturating_add(self.interval / 2);
        let i = adjusted / self.interval;
        if i != self.current_frame {
            self.current_frame = i;
            self.frame_changed_count = self.frame_changed_count.saturating_add(1);
            self.pending_frame_changed = true;
        }
    }
}

/// Animated pixmap sequence mirroring upstream `PixmapAnimator`.
///
/// Stores a list of frames in memory and steps through them over a 1-second loop
/// (`interval * pixmaps.len()`), emitting `pixmapReady` when the active frame changes.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PixmapAnimator {
    base: BasicAnimator,
    pixmaps: Vec<Pixmap>,
    current_pixmap: Option<Pixmap>,
    pixmap_ready_count: u64,
}

impl PixmapAnimator {
    /// Creates a `PixmapAnimator` from frame names and target dimensions.
    ///
    /// Matches `PixmapAnimator::PixmapAnimator(QWidget *parent, QList<QString> frames, int width, int height)`.
    /// If `frames` is non-empty, initializes `current_pixmap` to frame 0 and sets FPS to `frames.len()`.
    pub fn new<I, S>(frames: I, width: i32, height: i32) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let pixmaps: Vec<Pixmap> = frames
            .into_iter()
            .enumerate()
            .map(|(idx, name)| Pixmap::new(name, width, height, idx))
            .collect();
        let current_pixmap = pixmaps.first().cloned();
        let mut base = BasicAnimator::new();
        if !pixmaps.is_empty() {
            base.set_fps(pixmaps.len() as i32);
        }
        Self {
            base,
            pixmaps,
            current_pixmap,
            pixmap_ready_count: 0,
        }
    }

    /// Validated constructor returning [`VlcError::InvalidArg`] when `frames` is empty
    /// or dimensions are non-positive.
    pub fn try_new<I, S>(frames: I, width: i32, height: i32) -> VlcResult<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "PixmapAnimator dimensions must be positive, got {width}x{height}"
            )));
        }
        let animator = Self::new(frames, width, height);
        if animator.pixmaps.is_empty() {
            return Err(VlcError::InvalidArg(
                "PixmapAnimator requires at least one frame".to_owned(),
            ));
        }
        Ok(animator)
    }

    /// Returns the currently selected pixmap (`PixmapAnimator::getPixmap()`).
    pub fn get_pixmap(&self) -> Option<&Pixmap> {
        self.current_pixmap.as_ref()
    }

    /// Returns all preloaded pixmap frames.
    pub fn pixmaps(&self) -> &[Pixmap] {
        &self.pixmaps
    }

    /// Returns how many times `pixmapReady` was emitted.
    pub const fn pixmap_ready_count(&self) -> u64 {
        self.pixmap_ready_count
    }

    /// Returns a shared reference to the underlying [`BasicAnimator`].
    pub const fn base(&self) -> &BasicAnimator {
        &self.base
    }

    /// Returns a mutable reference to the underlying [`BasicAnimator`].
    pub fn base_mut(&mut self) -> &mut BasicAnimator {
        &mut self.base
    }

    /// Advances the running pixmap animation by `delta_ms` milliseconds.
    pub fn advance_by(&mut self, delta_ms: i32) {
        let duration = self.duration();
        if advance_loop_state(&mut self.base, duration, delta_ms) {
            self.update_current_time(self.base.current_time_ms);
        }
    }
}

impl AbstractAnimation for PixmapAnimator {
    fn state(&self) -> AnimationState {
        self.base.state()
    }

    fn loop_count(&self) -> i32 {
        self.base.loop_count()
    }

    fn set_loop_count(&mut self, loop_count: i32) {
        self.base.set_loop_count(loop_count);
    }

    fn current_time(&self) -> i32 {
        self.base.current_time()
    }

    fn current_loop(&self) -> i32 {
        self.base.current_loop()
    }

    /// Returns `interval * pixmaps.len()`, matching `PixmapAnimator::duration()`.
    fn duration(&self) -> i32 {
        self.base.interval().saturating_mul(self.pixmaps.len() as i32)
    }

    fn start(&mut self) {
        self.base.start();
    }

    fn stop(&mut self) {
        self.base.stop();
        self.current_pixmap = self.pixmaps.first().cloned();
    }

    fn pause(&mut self) {
        self.base.pause();
    }

    fn resume(&mut self) {
        self.base.resume();
    }

    fn set_current_time(&mut self, msecs: i32) {
        let duration = self.duration();
        let target_ms = seek_loop_state(&mut self.base, duration, msecs);
        self.update_current_time(target_ms);
    }

    fn update_current_time(&mut self, msecs: i32) {
        if self.pixmaps.is_empty() || self.base.interval() <= 0 {
            return;
        }
        let mut i = msecs.max(0) / self.base.interval();
        let max_idx = (self.pixmaps.len() - 1) as i32;
        if i > max_idx {
            i = max_idx;
        }
        if i != self.base.current_frame {
            self.base.current_frame = i;
            let frame = self.pixmaps[i as usize].clone();
            self.current_pixmap = Some(frame);
            self.pixmap_ready_count = self.pixmap_ready_count.saturating_add(1);
            self.base.frame_changed_count = self.base.frame_changed_count.saturating_add(1);
            self.base.pending_frame_changed = true;
        }
    }
}

/// Helper coordinating an item-view delegate's animation updates, mirroring
/// upstream `DelegateAnimationHelper`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DelegateAnimationHelper {
    view: ItemViewTarget,
    animator: BasicAnimator,
    index: PersistentModelIndex,
}

impl DelegateAnimationHelper {
    /// Creates a `DelegateAnimationHelper` for `view`, optionally adopting a
    /// custom [`BasicAnimator`]. When `animator` is `None`, creates a default
    /// `BasicAnimator` at 15 FPS with infinite looping (`loop_count = -1`).
    pub fn new(view: ItemViewTarget, animator: Option<BasicAnimator>) -> Self {
        let anim = animator.unwrap_or_else(|| {
            let mut a = BasicAnimator::new();
            a.set_fps(DEFAULT_ANIMATOR_FPS);
            a.set_loop_count(ANIMATOR_INFINITE_LOOPS);
            a
        });
        Self {
            view,
            animator: anim,
            index: PersistentModelIndex::invalid(),
        }
    }

    /// Sets the tracked model index (`DelegateAnimationHelper::setIndex`).
    pub fn set_index(&mut self, index: ModelIndex) {
        self.index = PersistentModelIndex::from_index(index);
    }

    /// Returns `true` if the underlying animator is currently running.
    pub fn is_running(&self) -> bool {
        self.animator.state() == AnimationState::Running
    }

    /// Returns a reference to the tracked [`PersistentModelIndex`].
    pub const fn get_index(&self) -> &PersistentModelIndex {
        &self.index
    }

    /// Returns a mutable reference to the tracked [`PersistentModelIndex`].
    pub fn get_index_mut(&mut self) -> &mut PersistentModelIndex {
        &mut self.index
    }

    /// Starts or stops the animator (`DelegateAnimationHelper::run`).
    pub fn run(&mut self, b_run: bool) {
        if b_run {
            if !self.is_running() {
                self.animator.start();
            }
        } else {
            self.animator.stop();
        }
    }

    /// Advances the attached animator and invokes [`Self::update_delegate`] whenever
    /// `frameChanged` fires (mirroring the `frameChanged -> updateDelegate` signal-slot link).
    pub fn advance_by(&mut self, delta_ms: i32) {
        self.animator.advance_by(delta_ms);
        if self.animator.take_frame_changed() {
            self.update_delegate();
        }
    }

    /// Propagates a frame update to the target view, stopping the animation
    /// automatically if the tracked index is no longer valid.
    pub fn update_delegate(&mut self) {
        if !self.index.is_valid() {
            self.run(false);
        } else {
            self.view.request_update(&self.index);
        }
    }

    /// Returns a shared reference to the view target.
    pub const fn view(&self) -> &ItemViewTarget {
        &self.view
    }

    /// Returns a shared reference to the underlying [`BasicAnimator`].
    pub const fn animator(&self) -> &BasicAnimator {
        &self.animator
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_animator_defaults_and_frame_stepping() {
        let mut anim = BasicAnimator::new();
        assert_eq!(anim.fps(), 15);
        assert_eq!(anim.interval(), 66);
        assert_eq!(anim.duration(), 1000);
        assert_eq!(anim.loop_count(), ANIMATOR_INFINITE_LOOPS);
        assert_eq!(anim.state(), AnimationState::Stopped);
        assert!(anim.try_set_fps(0).is_err());

        anim.start();
        assert_eq!(anim.state(), AnimationState::Running);

        // At 20ms: (20 + 33) / 66 == 0 -> unchanged
        anim.advance_by(20);
        assert_eq!(anim.current_frame(), 0);
        assert_eq!(anim.frame_changed_count(), 0);

        // At 33ms: (33 + 33) / 66 == 1 -> frameChanged emitted
        anim.advance_by(13);
        assert_eq!(anim.current_frame(), 1);
        assert_eq!(anim.frame_changed_count(), 1);
        assert!(anim.take_frame_changed());
        assert!(!anim.take_frame_changed());
    }

    #[test]
    fn pixmap_animator_duration_and_clamping() {
        let frames = ["f0.svg", "f1.svg", "f2.svg", "f3.svg"];
        let mut anim = PixmapAnimator::try_new(frames, 16, 16).expect("valid pixmap frames");
        assert_eq!(anim.base().fps(), 4);
        assert_eq!(anim.base().interval(), 250);
        assert_eq!(anim.duration(), 1000);
        assert_eq!(anim.get_pixmap().map(|p| p.source.as_str()), Some("f0.svg"));

        anim.start();
        anim.set_current_time(500);
        assert_eq!(anim.base().current_frame(), 2);
        assert_eq!(anim.get_pixmap().map(|p| p.source.as_str()), Some("f2.svg"));
        assert_eq!(anim.pixmap_ready_count(), 1);

        // Direct update beyond last frame clamps to last index
        anim.update_current_time(1200);
        assert_eq!(anim.base().current_frame(), 3);
        assert_eq!(anim.get_pixmap().map(|p| p.source.as_str()), Some("f3.svg"));
        assert_eq!(anim.pixmap_ready_count(), 2);

        assert!(PixmapAnimator::try_new::<[&str; 0], &str>([], 16, 16).is_err());
    }

    #[test]
    fn delegate_animation_helper_stops_on_invalid_index() {
        let view = ItemViewTarget::new(false);
        let mut helper = DelegateAnimationHelper::new(view, None);
        let idx = ModelIndex::new(3, 1, 42);
        helper.set_index(idx);
        assert!(helper.get_index().is_valid());

        helper.run(true);
        assert!(helper.is_running());

        helper.advance_by(40);
        assert_eq!(helper.view().updated_indices.len(), 1);
        assert_eq!(helper.view().updated_indices[0].as_index(), idx);

        // Invalidate index -> next frame update stops the animation
        helper.get_index_mut().invalidate();
        helper.advance_by(70);
        assert!(!helper.is_running());
        assert_eq!(helper.view().updated_indices.len(), 1);
    }

    #[test]
    fn delegate_animation_helper_uses_viewport_when_present() {
        let view = ItemViewTarget::new(true);
        let mut helper = DelegateAnimationHelper::new(view, None);
        helper.set_index(ModelIndex::new(0, 0, 1));
        helper.run(true);
        helper.advance_by(40);
        assert_eq!(helper.view().viewport_update_count, 1);
        assert!(helper.view().updated_indices.is_empty());
    }
}
