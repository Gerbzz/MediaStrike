//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/anim_bitmap.cpp`
//! (with declarations from `modules/gui/skins2/src/anim_bitmap.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2005 the VideoLAN team
//! - Author: Cyril Deguet `<asmax@via.ecp.fr>`
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (`GPL-2.0-or-later`).
//!
//! `AnimBitmap` manages frame-by-frame vertical sprite-sheet animation over a
//! `GenericBitmap` and its backing `OsGraphics`, driven by an `OsTimer` and
//! notifying registered `AnimBitmapObserver`s on frame advances.

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Arc;

/// Interface for rectangular objects (`Box` in `utils/position.hpp`).
pub trait BoxBounds {
    /// Width in pixels.
    fn get_width(&self) -> i32;
    /// Height in pixels.
    fn get_height(&self) -> i32;
}

/// OS-specific timer abstraction (`OSTimer` in `src/os_timer.hpp`).
pub trait OsTimer {
    /// (Re)start the timer with the given delay in milliseconds.
    /// If `one_shot` is `true`, the timer stops after the first callback.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop the timer.
    fn stop(&mut self);
}

/// Factory interface for creating OS timers (`OSFactory::createOSTimer`).
pub trait OsTimerFactory {
    /// Create a new timer instance.
    fn create_os_timer(&mut self) -> Box<dyn OsTimer>;
}

/// OS-specific graphics surface abstraction (`OSGraphics` in `src/os_graphics.hpp`).
pub trait OsGraphics: BoxBounds {
    /// Render a region of `bitmap` onto this graphics surface.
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

    /// Tell whether the pixel at `(x, y)` is visible (non-transparent).
    fn hit(&self, x: i32, y: i32) -> bool;
}

/// Generic bitmap abstraction (`GenericBitmap` in `src/generic_bitmap.hpp`).
///
/// Pixel data in `get_data()` is laid out linearly in 4-byte `B, G, R, A` order,
/// with frames stacked vertically (`total_height = frame_height * nb_frames`).
pub trait GenericBitmap: BoxBounds {
    /// Linear buffer containing the image data in BGRA order.
    fn get_data(&self) -> &[u8];

    /// Graphics representation of the bitmap.
    fn get_graphics(&self) -> Option<Arc<dyn OsGraphics>>;

    /// Number of animation frames stacked vertically in the bitmap.
    fn get_nb_frames(&self) -> i32;

    /// Frame rate in frames per second (`0` if static).
    fn get_frame_rate(&self) -> i32;

    /// Number of animation loops (`0` for infinite looping).
    fn get_nb_loops(&self) -> i32;
}

/// Observer notified whenever `AnimBitmap` advances or stops on a frame
/// (`Observer<AnimBitmap>` in `utils/observer.hpp`).
pub trait AnimBitmapObserver {
    /// Called when the observed `AnimBitmap` updates its current frame.
    fn on_update(&self, subject: &AnimBitmap);
}

/// Animated bitmap controller (`AnimBitmap` in `anim_bitmap.hpp` / `anim_bitmap.cpp`).
pub struct AnimBitmap {
    /// Underlying bitmap source (`m_rBitmap`).
    bitmap: Arc<dyn GenericBitmap>,
    /// Graphics copy of the bitmap (`m_pImage`).
    image: Arc<dyn OsGraphics>,
    /// Number of frames (`m_nbFrames`).
    nb_frames: i32,
    /// Frame rate in fps (`m_frameRate`).
    frame_rate: i32,
    /// Number of loops (`m_nbLoops`; 0 = infinite).
    nb_loops: i32,
    /// Current 0-based frame index (`m_curFrame`).
    cur_frame: i32,
    /// Current completed loop count (`m_curLoop`).
    cur_loop: i32,
    /// Timer driving frame transitions (`m_pTimer`).
    timer: Box<dyn OsTimer>,
    /// Registered observers (`Subject<AnimBitmap>::m_observers`).
    observers: Vec<Arc<dyn AnimBitmapObserver>>,
}

impl AnimBitmap {
    /// Construct an `AnimBitmap` from a bitmap and pre-created timer,
    /// validating that the bitmap provides graphics and a positive frame count.
    pub fn try_new(
        bitmap: Arc<dyn GenericBitmap>,
        timer: Box<dyn OsTimer>,
    ) -> VlcResult<Self> {
        let nb_frames = bitmap.get_nb_frames();
        if nb_frames <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "AnimBitmap requires nb_frames > 0, got {nb_frames}"
            )));
        }
        let image = bitmap.get_graphics().ok_or_else(|| {
            VlcError::InvalidArg("GenericBitmap returned no OsGraphics".to_string())
        })?;
        Ok(Self {
            frame_rate: bitmap.get_frame_rate(),
            nb_loops: bitmap.get_nb_loops(),
            bitmap,
            image,
            nb_frames,
            cur_frame: 0,
            cur_loop: 0,
            timer,
            observers: Vec::new(),
        })
    }

    /// Construct an `AnimBitmap` using a `GenericBitmap` and `OsTimerFactory`,
    /// mirroring `AnimBitmap::AnimBitmap(pIntf, rBitmap)` in `anim_bitmap.cpp`.
    pub fn with_factory(
        bitmap: Arc<dyn GenericBitmap>,
        timer_factory: &mut dyn OsTimerFactory,
    ) -> VlcResult<Self> {
        let timer = timer_factory.create_os_timer();
        Self::try_new(bitmap, timer)
    }

    /// Start the animation if there are multiple frames and a positive frame rate.
    pub fn start_anim(&mut self) {
        if self.nb_frames > 1 && self.frame_rate > 0 {
            self.timer.start(1000 / self.frame_rate, false);
        }
    }

    /// Stop the animation and reset loop and frame counters to `0`.
    pub fn stop_anim(&mut self) {
        self.timer.stop();
        self.cur_loop = 0;
        self.cur_frame = 0;
    }

    /// Draw the current frame onto `target` graphics (`AnimBitmap::draw`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        target: &mut dyn OsGraphics,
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
        // Draw the current frame
        let height = self.image.get_height() / self.nb_frames;
        let y_src = height * self.cur_frame;

        target.draw_bitmap(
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

    /// Convenience wrapper for `draw` with zero source offset (`xOffset = 0, yOffset = 0`).
    pub fn draw_at(
        &self,
        target: &mut dyn OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        self.draw(target, x_dest, y_dest, w, h, 0, 0);
    }

    /// Tell whether the pixel at `(x, y)` in the current frame is visible.
    pub fn hit(&self, x: i32, y: i32) -> bool {
        if self.nb_frames <= 0 {
            return false;
        }
        let height = self.image.get_height() / self.nb_frames;
        y >= 0 && y < height && self.image.hit(x, self.cur_frame * height + y)
    }

    /// Execute the timer callback (`AnimBitmap::CmdNextFrame::execute`).
    ///
    /// Advances `cur_frame` modulo `nb_frames`. If `nb_loops > 0` and the
    /// animation wraps to frame `0`, increments `cur_loop`; once `cur_loop`
    /// reaches `nb_loops`, stops the animation and leaves `cur_frame` on the
    /// final frame (`nb_frames - 1`). Notifies all observers afterwards.
    pub fn execute_next_frame(&mut self) {
        if self.nb_frames <= 0 {
            return;
        }
        // Go to the next frame
        self.cur_frame = (self.cur_frame + 1) % self.nb_frames;

        if self.nb_loops > 0 && self.cur_frame == 0 {
            self.cur_loop += 1;

            if self.cur_loop == self.nb_loops {
                self.stop_anim();
                self.cur_frame = self.nb_frames - 1;
            }
        }

        // Notify the observer so that it can display the next frame
        self.notify();
    }

    /// Register an observer (`Subject::addObserver`). Duplicate pointers are ignored.
    pub fn add_observer(&mut self, observer: Arc<dyn AnimBitmapObserver>) {
        if !self
            .observers
            .iter()
            .any(|o| std::ptr::addr_eq(Arc::as_ptr(o), Arc::as_ptr(&observer)))
        {
            self.observers.push(observer);
        }
    }

    /// Unregister an observer (`Subject::delObserver`).
    pub fn del_observer(&mut self, observer: &Arc<dyn AnimBitmapObserver>) {
        self.observers
            .retain(|o| !std::ptr::addr_eq(Arc::as_ptr(o), Arc::as_ptr(observer)));
    }

    /// Notify all registered observers (`Subject::notify`).
    pub fn notify(&self) {
        for observer in &self.observers {
            observer.on_update(self);
        }
    }

    /// Current frame index (`0..nb_frames`).
    pub fn cur_frame(&self) -> i32 {
        self.cur_frame
    }

    /// Current completed loop count.
    pub fn cur_loop(&self) -> i32 {
        self.cur_loop
    }

    /// Total number of frames.
    pub fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    /// Configured frame rate (fps).
    pub fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    /// Configured loop count (`0` = infinite).
    pub fn nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Access the underlying `GenericBitmap`.
    pub fn bitmap(&self) -> &Arc<dyn GenericBitmap> {
        &self.bitmap
    }

    /// Width of a single frame (`AnimBitmap::getWidth`).
    pub fn get_width(&self) -> i32 {
        self.image.get_width()
    }

    /// Height of a single frame (`AnimBitmap::getHeight`).
    pub fn get_height(&self) -> i32 {
        if self.nb_frames <= 0 {
            0
        } else {
            self.image.get_height() / self.nb_frames
        }
    }

    /// Access the underlying `OsTimer`.
    pub fn timer(&self) -> &dyn OsTimer {
        self.timer.as_ref()
    }
}

impl BoxBounds for AnimBitmap {
    fn get_width(&self) -> i32 {
        AnimBitmap::get_width(self)
    }

    fn get_height(&self) -> i32 {
        AnimBitmap::get_height(self)
    }
}

impl std::fmt::Debug for AnimBitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnimBitmap")
            .field("nb_frames", &self.nb_frames)
            .field("frame_rate", &self.frame_rate)
            .field("nb_loops", &self.nb_loops)
            .field("cur_frame", &self.cur_frame)
            .field("cur_loop", &self.cur_loop)
            .field("observers_len", &self.observers.len())
            .finish()
    }
}

impl Drop for AnimBitmap {
    fn drop(&mut self) {
        self.timer.stop();
    }
}

impl PartialEq for AnimBitmap {
    /// Compare two animated bitmaps (`AnimBitmap::operator==`).
    ///
    /// Matches upstream semantics: checks underlying bitmap identity together
    /// with `nb_frames`, `frame_rate`, and `nb_loops` (ignoring transient
    /// `cur_frame` / `cur_loop` playback state).
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.bitmap), Arc::as_ptr(&other.bitmap))
            && self.nb_frames == other.nb_frames
            && self.frame_rate == other.frame_rate
            && self.nb_loops == other.nb_loops
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::Mutex;

    #[derive(Debug, Clone, PartialEq, Eq)]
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
        width: i32,
        height: i32,
        hit_pixels: Vec<(i32, i32)>,
        draws: Vec<DrawCall>,
    }

    impl MockGraphics {
        fn new(width: i32, height: i32, hit_pixels: Vec<(i32, i32)>) -> Self {
            Self {
                width,
                height,
                hit_pixels,
                draws: Vec::new(),
            }
        }
    }

    impl BoxBounds for MockGraphics {
        fn get_width(&self) -> i32 {
            self.width
        }

        fn get_height(&self) -> i32 {
            self.height
        }
    }

    impl OsGraphics for MockGraphics {
        fn draw_bitmap(
            &mut self,
            _bitmap: &dyn GenericBitmap,
            x_src: i32,
            y_src: i32,
            x_dest: i32,
            y_dest: i32,
            width: i32,
            height: i32,
            blend: bool,
        ) {
            self.draws.push(DrawCall {
                x_src,
                y_src,
                x_dest,
                y_dest,
                w: width,
                h: height,
                blend,
            });
        }

        fn hit(&self, x: i32, y: i32) -> bool {
            self.hit_pixels.contains(&(x, y))
        }
    }

    struct MockBitmap {
        width: i32,
        height: i32,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
        data: Vec<u8>,
        graphics: Option<Arc<dyn OsGraphics>>,
    }

    impl MockBitmap {
        fn new(
            width: i32,
            frame_height: i32,
            nb_frames: i32,
            frame_rate: i32,
            nb_loops: i32,
            hit_pixels: Vec<(i32, i32)>,
        ) -> Self {
            let total_height = frame_height * nb_frames;
            let gfx = Arc::new(MockGraphics::new(width, total_height, hit_pixels));
            Self {
                width,
                height: total_height,
                nb_frames,
                frame_rate,
                nb_loops,
                data: Vec::new(),
                graphics: Some(gfx),
            }
        }
    }

    impl BoxBounds for MockBitmap {
        fn get_width(&self) -> i32 {
            self.width
        }

        fn get_height(&self) -> i32 {
            self.height
        }
    }

    impl GenericBitmap for MockBitmap {
        fn get_data(&self) -> &[u8] {
            &self.data
        }

        fn get_graphics(&self) -> Option<Arc<dyn OsGraphics>> {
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

    #[derive(Default)]
    struct TimerState {
        running: bool,
        delay_ms: Option<i32>,
        one_shot: Option<bool>,
        starts: usize,
        stops: usize,
    }

    struct MockTimer {
        state: Arc<Mutex<TimerState>>,
    }

    impl MockTimer {
        fn new() -> (Self, Arc<Mutex<TimerState>>) {
            let state = Arc::new(Mutex::new(TimerState::default()));
            (
                Self {
                    state: Arc::clone(&state),
                },
                state,
            )
        }
    }

    impl OsTimer for MockTimer {
        fn start(&mut self, delay_ms: i32, one_shot: bool) {
            let mut s = self.state.lock().expect("timer mutex poisoned");
            s.running = true;
            s.delay_ms = Some(delay_ms);
            s.one_shot = Some(one_shot);
            s.starts += 1;
        }

        fn stop(&mut self) {
            let mut s = self.state.lock().expect("timer mutex poisoned");
            s.running = false;
            s.stops += 1;
        }
    }

    struct RecordingObserver {
        notifications: AtomicI32,
        last_frame: AtomicI32,
    }

    impl RecordingObserver {
        fn new() -> Self {
            Self {
                notifications: AtomicI32::new(0),
                last_frame: AtomicI32::new(-1),
            }
        }
    }

    impl AnimBitmapObserver for RecordingObserver {
        fn on_update(&self, subject: &AnimBitmap) {
            self.notifications.fetch_add(1, Ordering::SeqCst);
            self.last_frame.store(subject.cur_frame(), Ordering::SeqCst);
        }
    }

    #[test]
    fn start_and_stop_timer_respects_frame_count_and_rate() {
        let bmp = Arc::new(MockBitmap::new(32, 16, 4, 25, 0, vec![]));
        let (timer, timer_state) = MockTimer::new();
        let mut anim = AnimBitmap::try_new(bmp, Box::new(timer)).unwrap();

        anim.start_anim();
        {
            let s = timer_state.lock().unwrap();
            assert!(s.running);
            assert_eq!(s.delay_ms, Some(40)); // 1000 / 25
            assert_eq!(s.one_shot, Some(false));
            assert_eq!(s.starts, 1);
        }

        anim.execute_next_frame();
        assert_eq!(anim.cur_frame(), 1);

        anim.stop_anim();
        assert_eq!(anim.cur_frame(), 0);
        assert_eq!(anim.cur_loop(), 0);
        assert!(!timer_state.lock().unwrap().running);

        // Single-frame or zero-fps bitmaps must not start the timer.
        let static_bmp = Arc::new(MockBitmap::new(32, 16, 1, 25, 0, vec![]));
        let (static_timer, static_state) = MockTimer::new();
        let mut static_anim = AnimBitmap::try_new(static_bmp, Box::new(static_timer)).unwrap();
        static_anim.start_anim();
        assert!(!static_state.lock().unwrap().running);
        assert_eq!(static_state.lock().unwrap().starts, 0);
    }

    #[test]
    fn finite_loops_stop_and_park_on_last_frame_and_notify_observers() {
        // 3 frames, 10 fps, 2 loops
        let bmp = Arc::new(MockBitmap::new(20, 10, 3, 10, 2, vec![]));
        let (timer, timer_state) = MockTimer::new();
        let mut anim = AnimBitmap::try_new(bmp, Box::new(timer)).unwrap();

        let obs = Arc::new(RecordingObserver::new());
        let obs_dyn: Arc<dyn AnimBitmapObserver> = obs.clone();
        anim.add_observer(obs_dyn.clone());
        // Adding duplicate observer must be ignored.
        anim.add_observer(obs_dyn.clone());

        anim.start_anim();
        assert!(timer_state.lock().unwrap().running);

        // Frame sequence across 2 loops of 3 frames:
        // start at 0 -> 1 -> 2 -> 0 (loop 1) -> 1 -> 2 -> wrap (loop 2 == nb_loops -> stop & stay on frame 2)
        let expected_frames = [1, 2, 0, 1, 2, 2];
        for (idx, &expected) in expected_frames.iter().enumerate() {
            anim.execute_next_frame();
            assert_eq!(anim.cur_frame(), expected, "step {idx}");
        }

        assert!(!timer_state.lock().unwrap().running);
        assert_eq!(anim.cur_loop(), 0);
        assert_eq!(obs.notifications.load(Ordering::SeqCst), 6);
        assert_eq!(obs.last_frame.load(Ordering::SeqCst), 2);

        anim.del_observer(&obs_dyn);
        anim.execute_next_frame();
        assert_eq!(obs.notifications.load(Ordering::SeqCst), 6);
    }

    #[test]
    fn draw_hit_and_dimensions_use_active_frame_slice() {
        // Frame height = 12, 3 frames => total height 36.
        // Hit pixel only at (5, 12 * 1 + 4) = (5, 16) in frame 1.
        let bmp = Arc::new(MockBitmap::new(24, 12, 3, 10, 0, vec![(5, 16)]));
        let (timer, _) = MockTimer::new();
        let mut anim = AnimBitmap::try_new(bmp, Box::new(timer)).unwrap();

        assert_eq!(anim.get_width(), 24);
        assert_eq!(anim.get_height(), 12);

        // Frame 0: not hit, out-of-bounds y rejected.
        assert!(!anim.hit(5, 4));
        assert!(!anim.hit(5, -1));
        assert!(!anim.hit(5, 12));

        // Advance to frame 1.
        anim.execute_next_frame();
        assert!(anim.hit(5, 4));
        assert!(!anim.hit(5, 16));

        let mut target = MockGraphics::new(100, 100, vec![]);
        anim.draw(&mut target, 10, 20, 24, 12, 2, 3);
        assert_eq!(
            target.draws,
            vec![DrawCall {
                x_src: 2,
                y_src: 12 + 3,
                x_dest: 10,
                y_dest: 20,
                w: 24,
                h: 12,
                blend: true,
            }]
        );
    }

    #[test]
    fn equality_checks_bitmap_identity_and_ignores_playback_cursor() {
        let bmp1: Arc<dyn GenericBitmap> =
            Arc::new(MockBitmap::new(16, 16, 4, 12, 0, vec![]));
        let bmp2: Arc<dyn GenericBitmap> =
            Arc::new(MockBitmap::new(16, 16, 4, 12, 0, vec![]));

        let (t1, _) = MockTimer::new();
        let (t2, _) = MockTimer::new();
        let (t3, _) = MockTimer::new();

        let mut a = AnimBitmap::try_new(Arc::clone(&bmp1), Box::new(t1)).unwrap();
        let b = AnimBitmap::try_new(Arc::clone(&bmp1), Box::new(t2)).unwrap();
        let c = AnimBitmap::try_new(bmp2, Box::new(t3)).unwrap();

        a.execute_next_frame();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn try_new_rejects_non_positive_frame_count() {
        let invalid_bmp = Arc::new(MockBitmap::new(16, 16, 0, 10, 0, vec![]));
        let (timer, _) = MockTimer::new();
        let err = AnimBitmap::try_new(invalid_bmp, Box::new(timer))
            .err()
            .expect("zero frames must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
