//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/anim_bitmap.hpp`
//! (and its matching `anim_bitmap.cpp` contract).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/anim_bitmap.hpp`
//! - Copyright (C) 2005 the VideoLAN team (Authors: Cyril Deguet)
//! - License: GPL-2.0-or-later (with MediaStrike pure-Rust port provenance
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later headers).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Opaque interface handle mirroring VLC's `intf_thread_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinContext {
    pub intf_id: usize,
}

impl SkinContext {
    /// Creates a new `SkinContext` from a numeric interface identifier.
    pub const fn new(intf_id: usize) -> Self {
        Self { intf_id }
    }
}

/// Base trait mirroring `SkinObject` in `modules/gui/skins2/src/skin_common.hpp`.
pub trait SkinObject {
    /// Returns the skin interface context associated with this object.
    fn get_intf(&self) -> SkinContext;
}

/// Rectangular dimension trait mirroring `Box` in
/// `modules/gui/skins2/utils/position.hpp`.
pub trait SkinBox {
    /// Returns the width of the box in pixels.
    fn get_width(&self) -> i32;

    /// Returns the height of the box in pixels.
    fn get_height(&self) -> i32;
}

/// Unique identifier for a registered observer on a [`Subject`].
pub type ObserverId = u64;

/// Observer callback trait mirroring `Observer<S, void>` in
/// `modules/gui/skins2/utils/observer.hpp`.
pub trait Observer<S> {
    /// Invoked when the observed subject changes state.
    fn on_update(&mut self, subject: &S);
}

struct ObserverEntry<S> {
    id: ObserverId,
    observer: Arc<Mutex<dyn Observer<S> + Send>>,
}

/// Observable subject mirroring `Subject<S, void>` in
/// `modules/gui/skins2/utils/observer.hpp`.
pub struct Subject<S> {
    next_id: AtomicU64,
    observers: Mutex<BTreeMap<ObserverId, ObserverEntry<S>>>,
}

impl<S> Default for Subject<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> fmt::Debug for Subject<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subject")
            .field("observer_count", &self.observer_count())
            .finish()
    }
}

impl<S> Subject<S> {
    /// Creates a subject with no registered observers.
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            observers: Mutex::new(BTreeMap::new()),
        }
    }

    /// Registers an observer. Adding the same observer instance twice is
    /// idempotent (matching `std::set` semantics in upstream `observer.hpp`).
    pub fn add_observer(&self, observer: Arc<Mutex<dyn Observer<S> + Send>>) -> ObserverId {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for entry in guard.values() {
            if std::ptr::addr_eq(Arc::as_ptr(&entry.observer), Arc::as_ptr(&observer)) {
                return entry.id;
            }
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        guard.insert(id, ObserverEntry { id, observer });
        id
    }

    /// Removes an observer by its [`ObserverId`]. Returns `true` if removed.
    pub fn del_observer(&self, id: ObserverId) -> bool {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&id).is_some()
    }

    /// Removes an observer matching the given `Arc` pointer. Returns `true` if removed.
    pub fn del_observer_arc(&self, observer: &Arc<Mutex<dyn Observer<S> + Send>>) -> bool {
        let mut guard = self
            .observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let target_id = guard
            .values()
            .find(|entry| std::ptr::addr_eq(Arc::as_ptr(&entry.observer), Arc::as_ptr(observer)))
            .map(|entry| entry.id);
        match target_id {
            Some(id) => guard.remove(&id).is_some(),
            None => false,
        }
    }

    /// Returns the number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// Notifies all registered observers that `subject` has changed.
    pub fn notify(&self, subject: &S) {
        let snapshot: Vec<Arc<Mutex<dyn Observer<S> + Send>>> = {
            let guard = self
                .observers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.values().map(|e| Arc::clone(&e.observer)).collect()
        };
        for obs in snapshot {
            if let Ok(mut guard) = obs.lock() {
                guard.on_update(subject);
            }
        }
    }
}

/// Base trait for OS-specific graphics surfaces mirroring `OSGraphics` in
/// `modules/gui/skins2/src/os_graphics.hpp`.
pub trait OsGraphics: SkinObject + SkinBox + Send + Sync {
    /// Clears a rectangular region of the graphics buffer.
    fn clear(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32);

    /// Copies a region from another graphics surface onto this one.
    #[allow(clippy::too_many_arguments)]
    fn draw_graphics(
        &mut self,
        graphics: &dyn OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    );

    /// Renders a region of a [`GenericBitmap`] onto this graphics surface.
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );

    /// Draws a filled rectangle (`color` in `#RRGGBB` format).
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Draws an outline rectangle (`color` in `#RRGGBB` format).
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);

    /// Returns `true` if the pixel at `(x, y)` is visible (non-transparent).
    fn hit(&self, x: i32, y: i32) -> bool;
}

/// Generic bitmap interface mirroring `GenericBitmap` in
/// `modules/gui/skins2/src/generic_bitmap.hpp`.
///
/// Pixels are stored linearly in 4-byte `B, G, R, A` order, with frames
/// stacked vertically inside the underlying image buffer.
pub trait GenericBitmap: SkinObject + SkinBox + Send + Sync {
    /// Returns the linear `BGRA` pixel buffer.
    fn get_data(&self) -> &[u8];

    /// Returns the graphics representation of this bitmap.
    fn get_graphics(&self) -> Arc<dyn OsGraphics>;

    /// Returns the total number of animation frames in the bitmap.
    fn get_nb_frames(&self) -> i32;

    /// Returns the animation frame rate in frames per second.
    fn get_frame_rate(&self) -> i32;

    /// Returns the number of animation loops (`0` means infinite looping).
    fn get_nb_loops(&self) -> i32;
}

/// Base trait for OS-specific timers mirroring `OSTimer` in
/// `modules/gui/skins2/src/os_timer.hpp`.
pub trait OsTimer: SkinObject + Send {
    /// (Re)starts the timer with `delay_ms` milliseconds. If `one_shot` is
    /// `true`, the timer stops after the first callback execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stops the timer.
    fn stop(&mut self);

    /// Returns `true` if the timer is currently active.
    fn is_running(&self) -> bool;

    /// Returns the configured delay in milliseconds, if started.
    fn delay_ms(&self) -> i32;

    /// Returns whether the timer was started in one-shot mode.
    fn is_one_shot(&self) -> bool;
}

/// Deterministic in-memory [`OsTimer`] implementation suitable for headless
/// animation scheduling and unit testing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HeadlessTimer {
    intf: SkinContext,
    running: bool,
    delay_ms: i32,
    one_shot: bool,
}

impl HeadlessTimer {
    /// Creates a stopped [`HeadlessTimer`].
    pub const fn new(intf: SkinContext) -> Self {
        Self {
            intf,
            running: false,
            delay_ms: 0,
            one_shot: false,
        }
    }
}

impl SkinObject for HeadlessTimer {
    fn get_intf(&self) -> SkinContext {
        self.intf
    }
}

impl OsTimer for HeadlessTimer {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.delay_ms = delay_ms;
        self.one_shot = one_shot;
        self.running = true;
    }

    fn stop(&mut self) {
        self.running = false;
    }

    fn is_running(&self) -> bool {
        self.running
    }

    fn delay_ms(&self) -> i32 {
        self.delay_ms
    }

    fn is_one_shot(&self) -> bool {
        self.one_shot
    }
}

/// Base command trait mirroring `CmdGeneric` in
/// `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait CmdGeneric: SkinObject {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the command type identifier.
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be coalesced/removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Animated bitmap mirroring `AnimBitmap` in
/// `modules/gui/skins2/src/anim_bitmap.hpp`.
///
/// Frames are laid out vertically in the source `GenericBitmap` graphics
/// surface (`frame_height = image.get_height() / nb_frames`).
pub struct AnimBitmap {
    intf: SkinContext,
    /// Bitmap stored (`m_rBitmap`).
    bitmap: Arc<dyn GenericBitmap>,
    /// Graphics representation of the bitmap (`m_pImage`).
    image: Arc<dyn OsGraphics>,
    /// Number of frames (`m_nbFrames`).
    nb_frames: i32,
    /// Frame rate in FPS (`m_frameRate`).
    frame_rate: i32,
    /// Number of loops; `0` means loop indefinitely (`m_nbLoops`).
    nb_loops: i32,
    /// Current frame index (`m_curFrame`).
    cur_frame: i32,
    /// Current completed loop count (`m_curLoop`).
    cur_loop: i32,
    /// Timer driving frame advances (`m_pTimer`).
    timer: Box<dyn OsTimer>,
    /// Observer subject (`Subject<AnimBitmap>`).
    subject: Subject<AnimBitmap>,
}

impl fmt::Debug for AnimBitmap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnimBitmap")
            .field("intf", &self.intf)
            .field("width", &self.get_width())
            .field("height", &self.get_height())
            .field("nb_frames", &self.nb_frames)
            .field("frame_rate", &self.frame_rate)
            .field("nb_loops", &self.nb_loops)
            .field("cur_frame", &self.cur_frame)
            .field("cur_loop", &self.cur_loop)
            .field("timer_running", &self.timer.is_running())
            .field("subject", &self.subject)
            .finish()
    }
}

impl AnimBitmap {
    /// Creates a new `AnimBitmap` from a [`GenericBitmap`] and an [`OsTimer`].
    ///
    /// Mirrors `AnimBitmap::AnimBitmap(intf_thread_t *, const GenericBitmap &)`.
    pub fn new(
        intf: SkinContext,
        bitmap: Arc<dyn GenericBitmap>,
        timer: Box<dyn OsTimer>,
    ) -> Self {
        let image = bitmap.get_graphics();
        let nb_frames = bitmap.get_nb_frames();
        let frame_rate = bitmap.get_frame_rate();
        let nb_loops = bitmap.get_nb_loops();
        Self {
            intf,
            bitmap,
            image,
            nb_frames,
            frame_rate,
            nb_loops,
            cur_frame: 0,
            cur_loop: 0,
            timer,
            subject: Subject::new(),
        }
    }

    /// Creates a new `AnimBitmap` backed by a [`HeadlessTimer`].
    pub fn with_default_timer(intf: SkinContext, bitmap: Arc<dyn GenericBitmap>) -> Self {
        Self::new(intf, bitmap, Box::new(HeadlessTimer::new(intf)))
    }

    /// Validated constructor returning [`VlcError::InvalidArg`] when frame count
    /// is `< 1`, frame rate is `< 0`, or loop count is `< 0`.
    pub fn try_new(
        intf: SkinContext,
        bitmap: Arc<dyn GenericBitmap>,
        timer: Box<dyn OsTimer>,
    ) -> VlcResult<Self> {
        let nb_frames = bitmap.get_nb_frames();
        let frame_rate = bitmap.get_frame_rate();
        let nb_loops = bitmap.get_nb_loops();
        if nb_frames < 1 {
            return Err(VlcError::InvalidArg(format!(
                "AnimBitmap requires nb_frames >= 1, got {nb_frames}"
            )));
        }
        if frame_rate < 0 {
            return Err(VlcError::InvalidArg(format!(
                "AnimBitmap requires frame_rate >= 0, got {frame_rate}"
            )));
        }
        if nb_loops < 0 {
            return Err(VlcError::InvalidArg(format!(
                "AnimBitmap requires nb_loops >= 0, got {nb_loops}"
            )));
        }
        Ok(Self::new(intf, bitmap, timer))
    }

    /// Starts the animation timer when `nb_frames > 1 && frame_rate > 0`.
    ///
    /// Mirrors `AnimBitmap::startAnim()`.
    pub fn start_anim(&mut self) {
        if self.nb_frames > 1 && self.frame_rate > 0 {
            let delay_ms = 1000 / self.frame_rate;
            self.timer.start(delay_ms, false);
        }
    }

    /// Stops the animation timer and resets loop and frame counters to `0`.
    ///
    /// Mirrors `AnimBitmap::stopAnim()`.
    pub fn stop_anim(&mut self) {
        self.timer.stop();
        self.cur_loop = 0;
        self.cur_frame = 0;
    }

    /// Draws the current frame onto `image` at `(x_dest, y_dest)` with size `(w, h)`
    /// and source offsets `(x_offset, y_offset)`.
    ///
    /// Mirrors `AnimBitmap::draw(...)`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        image: &mut dyn OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        if self.nb_frames <= 0 {
            return;
        }
        let height = self.image.get_height() / self.nb_frames;
        let y_src = height * self.cur_frame;
        image.draw_bitmap(
            self.bitmap.as_ref(),
            x_offset,
            y_src + y_offset,
            x_dest,
            y_dest,
            w,
            h,
            true,
        );
    }

    /// Returns `true` if the pixel at `(x, y)` in the current frame is visible.
    ///
    /// Mirrors `AnimBitmap::hit(int x, int y) const`.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if self.nb_frames <= 0 {
            return false;
        }
        let height = self.image.get_height() / self.nb_frames;
        y >= 0 && y < height && self.image.hit(x, self.cur_frame * height + y)
    }

    /// Returns the width of a single frame in pixels.
    ///
    /// Mirrors `AnimBitmap::getWidth() const`.
    pub fn get_width(&self) -> i32 {
        self.image.get_width()
    }

    /// Returns the height of a single frame in pixels (`image.get_height() / nb_frames`).
    ///
    /// Mirrors `AnimBitmap::getHeight() const`.
    pub fn get_height(&self) -> i32 {
        if self.nb_frames <= 0 {
            0
        } else {
            self.image.get_height() / self.nb_frames
        }
    }

    /// Advances to the next animation frame, handles finite loop termination,
    /// and notifies registered observers.
    ///
    /// Mirrors `AnimBitmap::CmdNextFrame::execute()`.
    pub fn next_frame(&mut self) {
        if self.nb_frames <= 0 {
            return;
        }
        self.cur_frame = (self.cur_frame + 1) % self.nb_frames;

        if self.nb_loops > 0 && self.cur_frame == 0 {
            self.cur_loop += 1;
            if self.cur_loop == self.nb_loops {
                self.stop_anim();
                self.cur_frame = self.nb_frames - 1;
            }
        }

        self.subject.notify(self);
    }

    /// Registers an observer on this `AnimBitmap`.
    pub fn add_observer(&self, observer: Arc<Mutex<dyn Observer<AnimBitmap> + Send>>) -> ObserverId {
        self.subject.add_observer(observer)
    }

    /// Removes a previously registered observer by [`ObserverId`].
    pub fn del_observer(&self, id: ObserverId) -> bool {
        self.subject.del_observer(id)
    }

    /// Notifies all registered observers without advancing the frame.
    pub fn notify(&self) {
        self.subject.notify(self);
    }

    /// Returns a reference to the underlying [`Subject<AnimBitmap>`].
    pub fn subject(&self) -> &Subject<AnimBitmap> {
        &self.subject
    }

    /// Returns the underlying bitmap handle.
    pub fn bitmap(&self) -> &Arc<dyn GenericBitmap> {
        &self.bitmap
    }

    /// Returns the underlying graphics surface handle.
    pub fn graphics(&self) -> &Arc<dyn OsGraphics> {
        &self.image
    }

    /// Returns the total number of frames.
    pub const fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    /// Returns the configured frame rate in frames per second.
    pub const fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Returns the configured number of loops (`0` for infinite).
    pub const fn nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Returns the current frame index (`0..nb_frames`).
    pub const fn cur_frame(&self) -> i32 {
        self.cur_frame
    }

    /// Returns the current completed loop count.
    pub const fn cur_loop(&self) -> i32 {
        self.cur_loop
    }

    /// Returns a reference to the animation timer.
    pub fn timer(&self) -> &dyn OsTimer {
        self.timer.as_ref()
    }

    /// Returns the frame period in milliseconds (`1000 / frame_rate`), or `None`
    /// if `frame_rate <= 0`.
    pub const fn frame_interval_ms(&self) -> Option<i32> {
        if self.frame_rate > 0 {
            Some(1000 / self.frame_rate)
        } else {
            None
        }
    }

    /// Returns the frame period as a [`VlcTick`], or [`VLC_TICK_INVALID`] when
    /// `frame_rate <= 0`.
    pub const fn frame_interval_tick(&self) -> VlcTick {
        match self.frame_interval_ms() {
            Some(ms) => vlc_tick_from_ms(ms as i64),
            None => VLC_TICK_INVALID,
        }
    }
}

impl SkinObject for AnimBitmap {
    fn get_intf(&self) -> SkinContext {
        self.intf
    }
}

impl SkinBox for AnimBitmap {
    fn get_width(&self) -> i32 {
        AnimBitmap::get_width(self)
    }

    fn get_height(&self) -> i32 {
        AnimBitmap::get_height(self)
    }
}

impl PartialEq for AnimBitmap {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.bitmap), Arc::as_ptr(&other.bitmap))
            && self.nb_frames == other.nb_frames
            && self.frame_rate == other.frame_rate
            && self.nb_loops == other.nb_loops
    }
}

impl Drop for AnimBitmap {
    fn drop(&mut self) {
        self.timer.stop();
    }
}

/// Callback command mirroring `DEFINE_CALLBACK(AnimBitmap, NextFrame)` in
/// `modules/gui/skins2/src/anim_bitmap.hpp`.
#[derive(Clone)]
pub struct CmdNextFrame {
    intf: SkinContext,
    parent: Weak<Mutex<AnimBitmap>>,
}

impl fmt::Debug for CmdNextFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CmdNextFrame")
            .field("intf", &self.intf)
            .field("alive", &(self.parent.strong_count() > 0))
            .finish()
    }
}

impl CmdNextFrame {
    /// Creates a `CmdNextFrame` bound to a shared [`AnimBitmap`].
    pub fn new(intf: SkinContext, parent: Weak<Mutex<AnimBitmap>>) -> Self {
        Self { intf, parent }
    }
}

impl SkinObject for CmdNextFrame {
    fn get_intf(&self) -> SkinContext {
        self.intf
    }
}

impl CmdGeneric for CmdNextFrame {
    fn execute(&mut self) {
        if let Some(anim) = self.parent.upgrade() {
            if let Ok(mut guard) = anim.lock() {
                guard.next_frame();
            }
        }
    }

    fn get_type(&self) -> &str {
        "CmdAnimBitmapNextFrame"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Eq, PartialEq)]
    struct DrawCall {
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        blend: bool,
    }

    struct MockGraphics {
        intf: SkinContext,
        width: i32,
        height: i32,
        pixels_bgra: Vec<u8>,
        draws: Vec<DrawCall>,
    }

    impl MockGraphics {
        fn new(intf: SkinContext, width: i32, height: i32) -> Self {
            let len = (width.max(0) as usize) * (height.max(0) as usize) * 4;
            Self {
                intf,
                width,
                height,
                pixels_bgra: vec![0; len],
                draws: Vec::new(),
            }
        }

        fn set_opaque(&mut self, x: i32, y: i32) {
            if x >= 0 && y >= 0 && x < self.width && y < self.height {
                let idx = ((y * self.width + x) as usize) * 4;
                self.pixels_bgra[idx + 3] = 255;
            }
        }
    }

    impl SkinObject for MockGraphics {
        fn get_intf(&self) -> SkinContext {
            self.intf
        }
    }

    impl SkinBox for MockGraphics {
        fn get_width(&self) -> i32 {
            self.width
        }

        fn get_height(&self) -> i32 {
            self.height
        }
    }

    impl OsGraphics for MockGraphics {
        fn clear(&mut self, _x_dest: i32, _y_dest: i32, _width: i32, _height: i32) {
            self.pixels_bgra.fill(0);
        }

        fn draw_graphics(
            &mut self,
            _graphics: &dyn OsGraphics,
            _x_src: i32,
            _y_src: i32,
            _x_dest: i32,
            _y_dest: i32,
            _width: i32,
            _height: i32,
        ) {
        }

        fn draw_bitmap(
            &mut self,
            _bitmap: &dyn GenericBitmap,
            x_src: i32,
            y_src: i32,
            x_dest: i32,
            y_dest: i32,
            w: i32,
            h: i32,
            blend: bool,
        ) {
            self.draws.push(DrawCall {
                x_src,
                y_src,
                x_dest,
                y_dest,
                w,
                h,
                blend,
            });
        }

        fn fill_rect(&mut self, _left: i32, _top: i32, _width: i32, _height: i32, _color: u32) {}

        fn draw_rect(&mut self, _left: i32, _top: i32, _width: i32, _height: i32, _color: u32) {}

        fn hit(&self, x: i32, y: i32) -> bool {
            if x < 0 || y < 0 || x >= self.width || y >= self.height {
                return false;
            }
            let idx = ((y * self.width + x) as usize) * 4;
            self.pixels_bgra[idx + 3] != 0
        }
    }

    struct MockBitmap {
        intf: SkinContext,
        graphics: Arc<MockGraphics>,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
    }

    impl SkinObject for MockBitmap {
        fn get_intf(&self) -> SkinContext {
            self.intf
        }
    }

    impl SkinBox for MockBitmap {
        fn get_width(&self) -> i32 {
            self.graphics.get_width()
        }

        fn get_height(&self) -> i32 {
            self.graphics.get_height()
        }
    }

    impl GenericBitmap for MockBitmap {
        fn get_data(&self) -> &[u8] {
            &self.graphics.pixels_bgra
        }

        fn get_graphics(&self) -> Arc<dyn OsGraphics> {
            self.graphics.clone()
        }

        fn get_nb_frames(&self) -> i32 {
            self.nb_frames
        }

        fn get_frame_rate(&self) -> i32 {
            self.frame_rate
        }

        fn get_nb_loops(&self) -> i32 {
            self.nb_loops
        }
    }

    struct RecordingObserver {
        observed_frames: Vec<i32>,
    }

    impl Observer<AnimBitmap> for RecordingObserver {
        fn on_update(&mut self, subject: &AnimBitmap) {
            self.observed_frames.push(subject.cur_frame());
        }
    }

    #[test]
    fn test_dimensions_and_hit_testing() {
        let intf = SkinContext::new(1);
        let mut gfx = MockGraphics::new(intf, 10, 20);
        // Frame 0 covers y = 0..10; frame 1 covers y = 10..20.
        gfx.set_opaque(2, 3);
        gfx.set_opaque(4, 15);

        let bmp = Arc::new(MockBitmap {
            intf,
            graphics: Arc::new(gfx),
            nb_frames: 2,
            frame_rate: 10,
            nb_loops: 0,
        });

        let mut anim = AnimBitmap::with_default_timer(intf, bmp);
        assert_eq!(anim.get_width(), 10);
        assert_eq!(anim.get_height(), 10);
        assert_eq!(SkinBox::get_width(&anim), 10);
        assert_eq!(SkinBox::get_height(&anim), 10);

        assert!(anim.hit(2, 3));
        assert!(!anim.hit(4, 5));
        assert!(!anim.hit(4, 15));
        assert!(!anim.hit(2, -1));

        anim.next_frame();
        assert_eq!(anim.cur_frame(), 1);
        assert!(!anim.hit(2, 3));
        assert!(anim.hit(4, 5));
    }

    #[test]
    fn test_draw_slices_current_frame_with_offsets() {
        let intf = SkinContext::new(2);
        let gfx = Arc::new(MockGraphics::new(intf, 16, 48));
        let bmp = Arc::new(MockBitmap {
            intf,
            graphics: gfx,
            nb_frames: 3,
            frame_rate: 20,
            nb_loops: 0,
        });

        let mut anim = AnimBitmap::with_default_timer(intf, bmp);
        let mut target = MockGraphics::new(intf, 64, 64);

        anim.draw(&mut target, 5, 7, 12, 14, 1, 2);
        anim.next_frame();
        anim.draw(&mut target, 5, 7, 12, 14, 1, 2);

        assert_eq!(
            target.draws,
            vec![
                DrawCall {
                    x_src: 1,
                    y_src: 2,
                    x_dest: 5,
                    y_dest: 7,
                    w: 12,
                    h: 14,
                    blend: true,
                },
                DrawCall {
                    x_src: 1,
                    y_src: 18,
                    x_dest: 5,
                    y_dest: 7,
                    w: 12,
                    h: 14,
                    blend: true,
                },
            ]
        );
    }

    #[test]
    fn test_start_stop_and_finite_loop_lifecycle() {
        let intf = SkinContext::new(3);
        let gfx = Arc::new(MockGraphics::new(intf, 8, 24));
        let bmp = Arc::new(MockBitmap {
            intf,
            graphics: gfx,
            nb_frames: 3,
            frame_rate: 25,
            nb_loops: 2,
        });

        let mut anim = AnimBitmap::with_default_timer(intf, bmp);
        anim.start_anim();
        assert!(anim.timer().is_running());
        assert_eq!(anim.timer().delay_ms(), 40);
        assert!(!anim.timer().is_one_shot());
        assert_eq!(anim.frame_interval_tick(), vlc_tick_from_ms(40));

        // Loop 1: 0 -> 1 -> 2 -> 0 (cur_loop = 1)
        anim.next_frame();
        assert_eq!(anim.cur_frame(), 1);
        anim.next_frame();
        assert_eq!(anim.cur_frame(), 2);
        anim.next_frame();
        assert_eq!(anim.cur_frame(), 0);
        assert_eq!(anim.cur_loop(), 1);
        assert!(anim.timer().is_running());

        // Loop 2: 0 -> 1 -> 2 -> wrap stops timer and pins on last frame (2)
        anim.next_frame();
        anim.next_frame();
        anim.next_frame();
        assert!(!anim.timer().is_running());
        assert_eq!(anim.cur_loop(), 0);
        assert_eq!(anim.cur_frame(), 2);

        anim.stop_anim();
        assert_eq!(anim.cur_frame(), 0);
        assert_eq!(anim.cur_loop(), 0);
    }

    #[test]
    fn test_static_or_zero_fps_bitmap_does_not_start_timer() {
        let intf = SkinContext::new(4);
        let gfx = Arc::new(MockGraphics::new(intf, 8, 8));
        let single_frame = Arc::new(MockBitmap {
            intf,
            graphics: Arc::clone(&gfx),
            nb_frames: 1,
            frame_rate: 30,
            nb_loops: 0,
        });
        let mut anim_single = AnimBitmap::with_default_timer(intf, single_frame);
        anim_single.start_anim();
        assert!(!anim_single.timer().is_running());

        let zero_fps = Arc::new(MockBitmap {
            intf,
            graphics: gfx,
            nb_frames: 4,
            frame_rate: 0,
            nb_loops: 0,
        });
        let mut anim_zero = AnimBitmap::with_default_timer(intf, zero_fps);
        anim_zero.start_anim();
        assert!(!anim_zero.timer().is_running());
        assert_eq!(anim_zero.frame_interval_tick(), VLC_TICK_INVALID);
    }

    #[test]
    fn test_observer_notifications_cmd_next_frame_and_equality() {
        let intf = SkinContext::new(5);
        let gfx = Arc::new(MockGraphics::new(intf, 8, 16));
        let bmp_a = Arc::new(MockBitmap {
            intf,
            graphics: Arc::clone(&gfx),
            nb_frames: 2,
            frame_rate: 10,
            nb_loops: 0,
        });
        let bmp_b = Arc::new(MockBitmap {
            intf,
            graphics: gfx,
            nb_frames: 2,
            frame_rate: 10,
            nb_loops: 0,
        });

        let anim1 = Arc::new(Mutex::new(AnimBitmap::with_default_timer(
            intf,
            Arc::clone(&bmp_a) as Arc<dyn GenericBitmap>,
        )));
        let anim1_clone = AnimBitmap::with_default_timer(intf, bmp_a);
        let anim2 = AnimBitmap::with_default_timer(intf, bmp_b);

        {
            let guard = anim1.lock().unwrap();
            assert_eq!(*guard, anim1_clone);
            assert_ne!(*guard, anim2);
        }

        let obs = Arc::new(Mutex::new(RecordingObserver {
            observed_frames: Vec::new(),
        }));
        let obs_dyn: Arc<Mutex<dyn Observer<AnimBitmap> + Send>> = obs.clone();
        let obs_id = {
            let guard = anim1.lock().unwrap();
            let id1 = guard.add_observer(Arc::clone(&obs_dyn));
            let id2 = guard.add_observer(Arc::clone(&obs_dyn));
            assert_eq!(id1, id2);
            assert_eq!(guard.subject().observer_count(), 1);
            id1
        };

        let mut cmd = CmdNextFrame::new(intf, Arc::downgrade(&anim1));
        assert_eq!(cmd.get_type(), "CmdAnimBitmapNextFrame");
        cmd.execute();

        {
            let guard = anim1.lock().unwrap();
            assert!(guard.del_observer(obs_id));
            assert!(!guard.del_observer(obs_id));
            assert_eq!(guard.subject().observer_count(), 0);
        }

        cmd.execute();
        assert_eq!(obs.lock().unwrap().observed_frames, vec![1]);
    }
}
