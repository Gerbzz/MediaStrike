//! Pure-Rust port of `videolan/vlc` `modules/visualization/vsxu.cpp`.
//!
//! Visualization module wrapper for Vovoid VSXu.
//!
//! Upstream provenance:
//! - Original file: `modules/visualization/vsxu.cpp` (~339 LOC)
//! - Copyright © 2009-2012 the VideoLAN team, Vovoid Media Technologies
//! - Authors: Rémi Duraffort, Laurent Aimar, Jonatan "jaw" Wallmander
//! - License: GNU Lesser General Public License as published by the Free
//!   Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (LGPL-2.1-or-later).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Short module name (`set_shortname("VSXu")`).
pub const MODULE_SHORTNAME: &str = "VSXu";
/// Module description (`set_description("Vovoid VSXu visualization")`).
pub const MODULE_DESCRIPTION: &str = "Vovoid VSXu visualization";
/// Module capability (`set_capability("visualization", 0)`).
pub const MODULE_CAPABILITY: &str = "visualization";
/// Module priority score.
pub const MODULE_SCORE: i32 = 0;
/// Module shortcut (`add_shortcut("vsxu")`).
pub const MODULE_SHORTCUT: &str = "vsxu";

/// Option key for video width (`add_integer("vsxu-width", ...)`).
pub const OPT_VSXU_WIDTH: &str = "vsxu-width";
/// Option key for video height (`add_integer("vsxu-height", ...)`).
pub const OPT_VSXU_HEIGHT: &str = "vsxu-height";

/// Default visualization width in pixels.
pub const DEFAULT_WIDTH: i64 = 1280;
/// Default visualization height in pixels.
pub const DEFAULT_HEIGHT: i64 = 800;

/// Option UI label for width.
pub const WIDTH_TEXT: &str = "Video width";
/// Option UI long description for width.
pub const WIDTH_LONGTEXT: &str = "The width of the video window, in pixels.";
/// Option UI label for height.
pub const HEIGHT_TEXT: &str = "Video height";
/// Option UI long description for height.
pub const HEIGHT_LONGTEXT: &str = "The height of the video window, in pixels.";

/// Audio sample format negotiated by the filter (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Maximum samples read per `DoWork` call (`__MIN(1024, p_in_buf->i_nb_samples)`).
pub const MAX_INPUT_SAMPLES: usize = 1024;
/// Fixed VSXu waveform block size in samples.
pub const VSXU_SAMPLE_BLOCK_SIZE: usize = 512;
/// Presentation-timestamp offset (microseconds) applied to the second 512-sample chunk
/// within a 1024-sample input buffer (`p_in_buf->i_pts + 11609`, ~512 / 44100 s).
pub const VSXU_SECOND_CHUNK_PTS_OFFSET: VlcTick = 11_609;
/// Number of `BlockHolder` slots in the cyclic audio queue (`CYCLIC_BUFFER_SIZE`).
pub const VSXU_CYCLIC_BUFFER_SIZE: usize = 128;

/// Thread name set by the VSXu render thread (`vlc_thread_set_name("vlc-vsxu")`).
pub const VSXU_THREAD_NAME: &str = "vlc-vsxu";
/// Sound input type passed to `vsx_manager_abs::init(0, "media_player")`.
pub const VSXU_MANAGER_SOUND_INPUT_TYPE: &str = "media_player";

/// Tracks global first-run intro display (`static int i_iterations = 0` in `Thread`).
static GLOBAL_INTRO_ITERATIONS: AtomicUsize = AtomicUsize::new(0);

/// Claims the one-time logo intro slot across the process, matching
/// `if (i_iterations++ < 1)` in `vsxu.cpp`.
pub fn claim_global_intro_slot() -> bool {
    GLOBAL_INTRO_ITERATIONS.fetch_add(1, Ordering::Relaxed) == 0
}

/// Configuration parameters for opening the VSXu visualization filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VsxuConfig {
    /// Window width in pixels (`vsxu-width`).
    pub width: u32,
    /// Window height in pixels (`vsxu-height`).
    pub height: u32,
    /// Whether the OpenGL window has OS decorations (`cfg.is_decorated = true`).
    pub is_decorated: bool,
    /// Input audio channel count (`aout_FormatNbChannels(&fmt_in.audio)`).
    pub channels: usize,
    /// Input/output audio codec fourcc (forced to `VLC_CODEC_FL32` on open).
    pub audio_format: VlcFourcc,
}

impl Default for VsxuConfig {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH as u32,
            height: DEFAULT_HEIGHT as u32,
            is_decorated: true,
            channels: 2,
            audio_format: VLC_CODEC_FL32,
        }
    }
}

impl VsxuConfig {
    /// Builds a configuration from VLC option values, falling back to defaults.
    pub fn from_options(width: Option<i64>, height: Option<i64>, channels: usize) -> VlcResult<Self> {
        let w = width.unwrap_or(DEFAULT_WIDTH);
        let h = height.unwrap_or(DEFAULT_HEIGHT);
        if w <= 0 || h <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "vsxu dimensions must be positive, got {w}x{h}"
            )));
        }
        if channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be at least 1".to_string(),
            ));
        }
        let width_u32 = u32::try_from(w)
            .map_err(|_| VlcError::InvalidArg(format!("vsxu-width out of range: {w}")))?;
        let height_u32 = u32::try_from(h)
            .map_err(|_| VlcError::InvalidArg(format!("vsxu-height out of range: {h}")))?;
        Ok(Self {
            width: width_u32,
            height: height_u32,
            is_decorated: true,
            channels,
            audio_format: VLC_CODEC_FL32,
        })
    }
}

/// Single 512-sample mono waveform slot in the cyclic audio buffer (`block_holder`).
#[derive(Debug, Clone, PartialEq)]
pub struct BlockHolder {
    pub data: [f32; VSXU_SAMPLE_BLOCK_SIZE],
    pub pts: VlcTick,
}

impl Default for BlockHolder {
    fn default() -> Self {
        Self {
            data: [0.0; VSXU_SAMPLE_BLOCK_SIZE],
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Fixed-capacity ring buffer caching audio blocks for the VSXu render thread
/// (`cyclic_block_queue`).
#[derive(Debug, Clone)]
pub struct CyclicBlockQueue {
    cycl_buffer: Vec<BlockHolder>,
    consumer_pos: usize,
    insertion_pos: usize,
}

impl Default for CyclicBlockQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl CyclicBlockQueue {
    /// Creates a new zero-initialized 128-slot cyclic queue.
    pub fn new() -> Self {
        Self {
            cycl_buffer: vec![BlockHolder::default(); VSXU_CYCLIC_BUFFER_SIZE],
            consumer_pos: 0,
            insertion_pos: 0,
        }
    }

    /// Advances `consumer_pos` while slot `pts < cur_machine_time` (bounded by
    /// `VSXU_CYCLIC_BUFFER_SIZE` steps) and returns the selected slot.
    pub fn consume(&mut self, cur_machine_time: VlcTick) -> &BlockHolder {
        let mut steps = 0usize;
        while self.cycl_buffer[self.consumer_pos].pts < cur_machine_time
            && steps < VSXU_CYCLIC_BUFFER_SIZE
        {
            steps += 1;
            self.consumer_pos += 1;
            if self.consumer_pos == VSXU_CYCLIC_BUFFER_SIZE {
                self.consumer_pos = 0;
            }
        }
        &self.cycl_buffer[self.consumer_pos]
    }

    /// Advances `insertion_pos` and returns a mutable reference to the next write slot.
    pub fn get_insertion_object(&mut self) -> &mut BlockHolder {
        self.insertion_pos += 1;
        if self.insertion_pos == VSXU_CYCLIC_BUFFER_SIZE {
            self.insertion_pos = 0;
        }
        &mut self.cycl_buffer[self.insertion_pos]
    }

    /// Resets all slot PTS values to `0` and resets both ring indices.
    pub fn reset(&mut self) {
        for slot in &mut self.cycl_buffer {
            slot.pts = VLC_TICK_INVALID;
        }
        self.consumer_pos = 0;
        self.insertion_pos = 0;
    }

    /// Returns the current consumer ring index (diagnostic helper).
    pub fn consumer_pos(&self) -> usize {
        self.consumer_pos
    }

    /// Returns the current insertion ring index (diagnostic helper).
    pub fn insertion_pos(&self) -> usize {
        self.insertion_pos
    }
}

/// Abstract OpenGL surface provider (`vlc_gl_t`).
pub trait VsxuGlSurface: Send {
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self) -> VlcResult<()>;
    fn check_size(&mut self) -> Option<(u32, u32)>;
    fn swap_buffers(&mut self) -> VlcResult<()>;
}

/// Abstract VSXu engine manager (`vsx_manager_abs`).
pub trait VsxuManager: Send {
    fn init(&mut self, shared_path: Option<&str>, sound_input_type: &str);
    fn set_sound_wave(&mut self, samples: &[f32; VSXU_SAMPLE_BLOCK_SIZE]);
    fn render(&mut self);
    fn stop(&mut self);
}

/// Abstract VSXu startup logo intro (`vsx_logo_intro`).
pub trait VsxuLogoIntro: Send {
    fn set_destroy_textures(&mut self, destroy: bool);
    fn draw(&mut self);
}

/// Factory creating GL surfaces, VSXu managers, and logo intro objects.
pub trait VsxuBackendFactory: Send {
    type Gl: VsxuGlSurface + 'static;
    type Manager: VsxuManager + 'static;
    type Intro: VsxuLogoIntro + 'static;

    fn create_gl_surface(&mut self, cfg: &VsxuConfig) -> VlcResult<Self::Gl>;
    fn create_manager(&mut self) -> Self::Manager;
    fn create_intro(&mut self) -> Self::Intro;
}

/// Clock source supplying `vlc_tick_now()` to the cyclic consumer.
pub trait VsxuClock: Send {
    fn now(&self) -> VlcTick;
}

#[derive(Debug, Default)]
struct ControlState {
    b_quit: bool,
}

/// Shared synchronization state mirroring `filter_sys_t`.
#[derive(Debug)]
pub struct VsxuSharedState {
    control: Mutex<ControlState>,
    cyclic_buffer: Mutex<CyclicBlockQueue>,
    channels: usize,
}

impl VsxuSharedState {
    fn new(channels: usize) -> Self {
        Self {
            control: Mutex::new(ControlState { b_quit: false }),
            cyclic_buffer: Mutex::new(CyclicBlockQueue::new()),
            channels,
        }
    }

    /// Signals the render loop to terminate (`b_quit = true`).
    pub fn request_quit(&self) {
        if let Ok(mut guard) = self.control.lock() {
            guard.b_quit = true;
        }
    }

    /// Returns whether quit has been requested.
    pub fn is_quit_requested(&self) -> bool {
        self.control.lock().map(|g| g.b_quit).unwrap_or(true)
    }

    /// Executes a closure while holding `cyclic_block_mutex`.
    pub fn with_cyclic_buffer<R>(&self, f: impl FnOnce(&mut CyclicBlockQueue) -> R) -> VlcResult<R> {
        let mut guard = self
            .cyclic_buffer
            .lock()
            .map_err(|_| VlcError::Generic("cyclic_block_mutex poisoned".to_string()))?;
        Ok(f(&mut guard))
    }
}

/// Render-loop state machine implementing `Thread()` in `modules/visualization/vsxu.cpp`.
pub struct VsxuRenderSession<F: VsxuBackendFactory> {
    shared: Arc<VsxuSharedState>,
    gl: F::Gl,
    factory: F,
    manager: Option<F::Manager>,
    intro: Option<F::Intro>,
    sample_buf: [f32; VSXU_SAMPLE_BLOCK_SIZE],
    first: bool,
    run: bool,
    show_intro: bool,
    gl_attached: bool,
    current_size: (u32, u32),
}

impl<F: VsxuBackendFactory> VsxuRenderSession<F> {
    /// Creates a new render session with explicit intro-display control.
    pub fn new(
        shared: Arc<VsxuSharedState>,
        gl: F::Gl,
        factory: F,
        initial_size: (u32, u32),
        show_intro: bool,
    ) -> Self {
        Self {
            shared,
            gl,
            factory,
            manager: None,
            intro: None,
            sample_buf: [0.0; VSXU_SAMPLE_BLOCK_SIZE],
            first: true,
            run: true,
            show_intro,
            gl_attached: false,
            current_size: initial_size,
        }
    }

    /// Attaches the OpenGL context (`vlc_gl_MakeCurrent`).
    pub fn begin(&mut self) -> VlcResult<()> {
        self.gl.make_current()?;
        self.gl_attached = true;
        Ok(())
    }

    /// Executes one iteration of the `while (run)` render loop in `Thread()`.
    ///
    /// Returns `Ok(true)` if the loop should keep running, or `Ok(false)` once
    /// `b_quit` has been observed on this iteration.
    pub fn step(&mut self, cur_machine_time: VlcTick) -> VlcResult<bool> {
        if !self.gl_attached {
            return Err(VlcError::Generic("GL context is not attached".to_string()));
        }

        if let Some((width, height)) = self.gl.check_size() {
            self.current_size = (width, height);
        }

        if self.shared.is_quit_requested() {
            self.run = false;
        }

        if self.first {
            self.first = false;

            let mut mgr = self.factory.create_manager();
            mgr.init(None, VSXU_MANAGER_SOUND_INPUT_TYPE);
            self.manager = Some(mgr);

            if self.show_intro {
                let mut logo = self.factory.create_intro();
                logo.set_destroy_textures(false);
                self.intro = Some(logo);
            }
        }

        {
            let mut cyclic = self
                .shared
                .cyclic_buffer
                .lock()
                .map_err(|_| VlcError::Generic("cyclic_block_mutex poisoned".to_string()))?;
            let bh = cyclic.consume(cur_machine_time);
            self.sample_buf.copy_from_slice(&bh.data);
        }

        if let Some(mgr) = self.manager.as_mut() {
            mgr.set_sound_wave(&self.sample_buf);
            mgr.render();
        }

        if let Some(intro) = self.intro.as_mut() {
            intro.draw();
        }

        self.gl.swap_buffers()?;
        Ok(self.run)
    }

    /// Releases manager, intro, GL context, and resets the cyclic buffer.
    pub fn shutdown(&mut self) {
        if let Some(mut mgr) = self.manager.take() {
            mgr.stop();
        }
        self.intro = None;

        if self.gl_attached {
            let _ = self.gl.release_current();
            self.gl_attached = false;
        }

        if let Ok(mut cyclic) = self.shared.cyclic_buffer.lock() {
            cyclic.reset();
        }
    }

    /// Returns the most recently observed viewport dimensions `(width, height)`.
    pub fn current_size(&self) -> (u32, u32) {
        self.current_size
    }

    /// Returns a read-only view of the latest 512-sample audio buffer sent to VSXu.
    pub fn last_samples(&self) -> &[f32; VSXU_SAMPLE_BLOCK_SIZE] {
        &self.sample_buf
    }

    /// Immutable access to the underlying GL surface (useful for inspection).
    pub fn gl(&self) -> &F::Gl {
        &self.gl
    }

    /// Immutable access to the VSXu manager once initialized.
    pub fn manager(&self) -> Option<&F::Manager> {
        self.manager.as_ref()
    }

    /// Immutable access to the logo intro once initialized.
    pub fn intro(&self) -> Option<&F::Intro> {
        self.intro.as_ref()
    }
}

/// Active VSXu audio visualization filter instance (`filter_t` + `filter_sys_t`).
pub struct VsxuFilter {
    config: VsxuConfig,
    shared: Arc<VsxuSharedState>,
    thread: Option<JoinHandle<VlcResult<()>>>,
}

impl VsxuFilter {
    /// Opens the filter without spawning a background thread, returning both the
    /// filter handle and a steppable [`VsxuRenderSession`] (`Open` contract).
    pub fn open_session<F: VsxuBackendFactory>(
        mut config: VsxuConfig,
        mut factory: F,
        show_intro: bool,
    ) -> VlcResult<(Self, VsxuRenderSession<F>)> {
        if config.channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be at least 1".to_string(),
            ));
        }
        if config.width == 0 || config.height == 0 {
            return Err(VlcError::InvalidArg(
                "vsxu window width and height must be positive".to_string(),
            ));
        }

        let gl = factory.create_gl_surface(&config)?;
        config.audio_format = VLC_CODEC_FL32;

        let shared = Arc::new(VsxuSharedState::new(config.channels));
        let session = VsxuRenderSession::new(
            Arc::clone(&shared),
            gl,
            factory,
            (config.width, config.height),
            show_intro,
        );
        let filter = Self {
            config,
            shared,
            thread: None,
        };
        Ok((filter, session))
    }

    /// Opens the filter and spawns the dedicated `"vlc-vsxu"` render thread (`Open`).
    pub fn open_threaded<F, C>(
        config: VsxuConfig,
        factory: F,
        clock: C,
    ) -> VlcResult<Self>
    where
        F: VsxuBackendFactory + 'static,
        C: VsxuClock + 'static,
    {
        let show_intro = claim_global_intro_slot();
        let (mut filter, mut session) = Self::open_session(config, factory, show_intro)?;

        let handle = thread::Builder::new()
            .name(VSXU_THREAD_NAME.to_string())
            .spawn(move || -> VlcResult<()> {
                if let Err(err) = session.begin() {
                    session.shutdown();
                    return Err(err);
                }
                while session.step(clock.now())? {}
                session.shutdown();
                Ok(())
            })
            .map_err(|err| {
                VlcError::Generic(format!("failed to spawn {VSXU_THREAD_NAME} thread: {err}"))
            })?;

        filter.thread = Some(handle);
        Ok(filter)
    }

    /// Returns the negotiated filter configuration (`fmt_in.audio` / `fmt_out.audio`).
    pub fn config(&self) -> &VsxuConfig {
        &self.config
    }

    /// Returns shared state handle for inspection or coordination.
    pub fn shared(&self) -> &Arc<VsxuSharedState> {
        &self.shared
    }

    /// Processes an incoming `VLC_CODEC_FL32` audio frame and caches up to two
    /// 512-sample mono chunks in the cyclic buffer (`DoWork`), returning the
    /// unmodified passthrough frame.
    pub fn do_work(&self, in_buf: VlcFrame) -> VlcResult<VlcFrame> {
        let channels = self.shared.channels;
        if channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be at least 1".to_string(),
            ));
        }

        // Preserve exact lock acquisition order from C: lock -> cyclic_block_mutex.
        let _control_guard = self
            .shared
            .control
            .lock()
            .map_err(|_| VlcError::Generic("filter lock poisoned".to_string()))?;
        let mut cyclic = self
            .shared
            .cyclic_buffer
            .lock()
            .map_err(|_| VlcError::Generic("cyclic_block_mutex poisoned".to_string()))?;

        let bytes_per_frame = channels
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or_else(|| VlcError::InvalidArg("channel frame byte size overflow".to_string()))?;
        let available_samples = in_buf.data.len() / bytes_per_frame;
        let nb_samples = MAX_INPUT_SAMPLES
            .min(in_buf.nb_samples as usize)
            .min(available_samples);

        let num_samples = nb_samples - (nb_samples % VSXU_SAMPLE_BLOCK_SIZE);
        let one_div_channels = 1.0f32 / (channels as f32);

        let mut bh_data_iter = 0usize;
        let mut block_holder = cyclic.get_insertion_object();
        block_holder.pts = in_buf.pts;

        for i in 0..num_samples {
            let mut sum = 0.0f32;
            let base = i * bytes_per_frame;
            for ch in 0..channels {
                let offset = base + ch * 4;
                let sample = f32::from_le_bytes([
                    in_buf.data[offset],
                    in_buf.data[offset + 1],
                    in_buf.data[offset + 2],
                    in_buf.data[offset + 3],
                ]);
                sum += sample;
            }

            block_holder.data[bh_data_iter] = sum * one_div_channels;
            bh_data_iter += 1;

            if bh_data_iter == VSXU_SAMPLE_BLOCK_SIZE
                && i < num_samples.saturating_sub(VSXU_SAMPLE_BLOCK_SIZE / 2)
            {
                block_holder = cyclic.get_insertion_object();
                block_holder.pts = in_buf.pts.saturating_add(VSXU_SECOND_CHUNK_PTS_OFFSET);
                bh_data_iter = 0;
            }
        }

        Ok(in_buf)
    }

    /// Signals quit and joins the render thread if running (`Close`).
    pub fn close(mut self) -> VlcResult<()> {
        self.shared.request_quit();
        if let Some(handle) = self.thread.take() {
            match handle.join() {
                Ok(res) => res?,
                Err(_) => {
                    return Err(VlcError::Generic(
                        "vsxu render thread panicked".to_string(),
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Drop for VsxuFilter {
    fn drop(&mut self) {
        self.shared.request_quit();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockGl {
        make_current_ok: bool,
        make_current_calls: usize,
        release_current_calls: usize,
        swap_calls: usize,
        pending_resize: Option<(u32, u32)>,
    }

    impl MockGl {
        fn new(make_current_ok: bool) -> Self {
            Self {
                make_current_ok,
                make_current_calls: 0,
                release_current_calls: 0,
                swap_calls: 0,
                pending_resize: None,
            }
        }
    }

    impl VsxuGlSurface for MockGl {
        fn make_current(&mut self) -> VlcResult<()> {
            self.make_current_calls += 1;
            if self.make_current_ok {
                Ok(())
            } else {
                Err(VlcError::Generic("Can't attach gl context".to_string()))
            }
        }

        fn release_current(&mut self) -> VlcResult<()> {
            self.release_current_calls += 1;
            Ok(())
        }

        fn check_size(&mut self) -> Option<(u32, u32)> {
            self.pending_resize.take()
        }

        fn swap_buffers(&mut self) -> VlcResult<()> {
            self.swap_calls += 1;
            Ok(())
        }
    }

    struct MockManager {
        init_type: Option<String>,
        waves: Vec<[f32; VSXU_SAMPLE_BLOCK_SIZE]>,
        render_calls: usize,
        stop_calls: Arc<AtomicUsize>,
    }

    impl VsxuManager for MockManager {
        fn init(&mut self, _shared_path: Option<&str>, sound_input_type: &str) {
            self.init_type = Some(sound_input_type.to_string());
        }

        fn set_sound_wave(&mut self, samples: &[f32; VSXU_SAMPLE_BLOCK_SIZE]) {
            self.waves.push(*samples);
        }

        fn render(&mut self) {
            self.render_calls += 1;
        }

        fn stop(&mut self) {
            self.stop_calls.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[derive(Default)]
    struct MockIntro {
        destroy_textures: Option<bool>,
        draw_calls: usize,
    }

    impl VsxuLogoIntro for MockIntro {
        fn set_destroy_textures(&mut self, destroy: bool) {
            self.destroy_textures = Some(destroy);
        }

        fn draw(&mut self) {
            self.draw_calls += 1;
        }
    }

    struct MockFactory {
        gl_should_fail: bool,
        gl_make_current_ok: bool,
        pending_resize: Option<(u32, u32)>,
        manager_stops: Arc<AtomicUsize>,
    }

    impl MockFactory {
        fn ok() -> Self {
            Self {
                gl_should_fail: false,
                gl_make_current_ok: true,
                pending_resize: None,
                manager_stops: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    impl VsxuBackendFactory for MockFactory {
        type Gl = MockGl;
        type Manager = MockManager;
        type Intro = MockIntro;

        fn create_gl_surface(&mut self, _cfg: &VsxuConfig) -> VlcResult<Self::Gl> {
            if self.gl_should_fail {
                Err(VlcError::Generic("gl surface creation failed".to_string()))
            } else {
                let mut gl = MockGl::new(self.gl_make_current_ok);
                gl.pending_resize = self.pending_resize;
                Ok(gl)
            }
        }

        fn create_manager(&mut self) -> Self::Manager {
            MockManager {
                init_type: None,
                waves: Vec::new(),
                render_calls: 0,
                stop_calls: Arc::clone(&self.manager_stops),
            }
        }

        fn create_intro(&mut self) -> Self::Intro {
            MockIntro::default()
        }
    }

    fn make_interleaved_frame(samples_per_ch: usize, channels: usize, pts: VlcTick) -> VlcFrame {
        let mut data = Vec::with_capacity(samples_per_ch * channels * 4);
        for i in 0..samples_per_ch {
            for ch in 0..channels {
                let val = (i as f32) + (ch as f32) * 2.0;
                data.extend_from_slice(&val.to_le_bytes());
            }
        }
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.nb_samples = samples_per_ch as u32;
        frame
    }

    #[test]
    fn descriptor_constants_and_config_validation() {
        assert_eq!(MODULE_SHORTNAME, "VSXu");
        assert_eq!(MODULE_CAPABILITY, "visualization");
        assert_eq!(MODULE_SHORTCUT, "vsxu");
        assert_eq!(DEFAULT_WIDTH, 1280);
        assert_eq!(DEFAULT_HEIGHT, 800);
        assert_eq!(VLC_CODEC_FL32, VlcFourcc::from_bytes(*b"f32l"));

        let cfg = VsxuConfig::from_options(None, None, 2).expect("default config");
        assert_eq!(cfg.width, 1280);
        assert_eq!(cfg.height, 800);
        assert!(cfg.is_decorated);
        assert_eq!(cfg.channels, 2);

        assert!(VsxuConfig::from_options(Some(0), Some(800), 2).is_err());
        assert!(VsxuConfig::from_options(Some(1280), Some(800), 0).is_err());

        let mut fail_factory = MockFactory::ok();
        fail_factory.gl_should_fail = true;
        assert!(VsxuFilter::open_session(cfg, fail_factory, false).is_err());
    }

    #[test]
    fn cyclic_queue_consume_wrap_and_reset() {
        let mut q = CyclicBlockQueue::new();
        {
            let s1 = q.get_insertion_object();
            s1.pts = 1_000;
            s1.data[0] = 0.25;
        }
        {
            let s2 = q.get_insertion_object();
            s2.pts = 2_000;
            s2.data[0] = 0.75;
        }

        // At t = 1_500, slot 0 (pts=0) and slot 1 (pts=1_000) are < 1_500, so consumer lands on slot 2.
        let picked = q.consume(1_500);
        assert_eq!(picked.pts, 2_000);
        assert!((picked.data[0] - 0.75).abs() < 1e-6);

        // Wrap insertion pointer past 128 slots cleanly.
        for i in 0..(VSXU_CYCLIC_BUFFER_SIZE + 5) {
            let slot = q.get_insertion_object();
            slot.pts = (i as VlcTick) + 10_000;
        }
        assert_eq!(q.insertion_pos(), (2 + VSXU_CYCLIC_BUFFER_SIZE + 5) % VSXU_CYCLIC_BUFFER_SIZE);

        q.reset();
        assert_eq!(q.consumer_pos(), 0);
        assert_eq!(q.insertion_pos(), 0);
        assert_eq!(q.consume(0).pts, VLC_TICK_INVALID);
    }

    #[test]
    fn do_work_downmixes_and_splits_1024_samples_into_two_blocks() {
        let cfg = VsxuConfig::from_options(Some(640), Some(480), 2).unwrap();
        let (filter, _session) = VsxuFilter::open_session(cfg, MockFactory::ok(), false).unwrap();

        // Stereo frame with 1024 samples: channel 0 = i, channel 1 = i + 2 => avg = i + 1.
        let frame = make_interleaved_frame(1024, 2, 50_000);
        let returned = filter.do_work(frame).expect("do_work should succeed");
        assert_eq!(returned.pts, 50_000);
        assert_eq!(returned.nb_samples, 1024);

        filter
            .shared()
            .with_cyclic_buffer(|q| {
                assert_eq!(q.insertion_pos(), 2);
                let first = q.consume(49_999);
                assert_eq!(first.pts, 50_000);
                assert!((first.data[0] - 1.0).abs() < 1e-5);
                assert!((first.data[511] - 512.0).abs() < 1e-5);

                let second = q.consume(50_001);
                assert_eq!(second.pts, 50_000 + VSXU_SECOND_CHUNK_PTS_OFFSET);
                assert!((second.data[0] - 513.0).abs() < 1e-5);
                assert!((second.data[511] - 1024.0).abs() < 1e-5);
            })
            .unwrap();
    }

    #[test]
    fn do_work_handles_short_frame_without_underflow() {
        let cfg = VsxuConfig::from_options(None, None, 2).unwrap();
        let (filter, _session) = VsxuFilter::open_session(cfg, MockFactory::ok(), false).unwrap();

        // Fewer than 512 samples -> num_samples == 0, still allocates insertion slot with PTS safely.
        let short_frame = make_interleaved_frame(300, 2, 12_345);
        let out = filter.do_work(short_frame).expect("short frame");
        assert_eq!(out.nb_samples, 300);

        filter
            .shared()
            .with_cyclic_buffer(|q| {
                assert_eq!(q.insertion_pos(), 1);
                let slot = q.consume(12_000);
                assert_eq!(slot.pts, 12_345);
                assert_eq!(slot.data[0], 0.0);
            })
            .unwrap();
    }

    #[test]
    fn render_session_lifecycle_initializes_renders_and_cleans_up() {
        let cfg = VsxuConfig::from_options(Some(1280), Some(800), 1).unwrap();
        let mut factory = MockFactory::ok();
        factory.pending_resize = Some((1920, 1080));
        let stops = Arc::clone(&factory.manager_stops);

        let (filter, mut session) = VsxuFilter::open_session(cfg, factory, true).unwrap();
        session.begin().expect("gl make_current");
        assert_eq!(session.gl().make_current_calls, 1);

        // Feed one 512-sample mono block.
        let frame = make_interleaved_frame(512, 1, 10_000);
        filter.do_work(frame).unwrap();

        // Step 1: initializes manager & intro, picks up resize, renders & swaps.
        assert!(session.step(9_000).unwrap());
        assert_eq!(session.current_size(), (1920, 1080));
        assert_eq!(
            session.manager().unwrap().init_type.as_deref(),
            Some(VSXU_MANAGER_SOUND_INPUT_TYPE)
        );
        assert_eq!(session.manager().unwrap().render_calls, 1);
        assert_eq!(session.manager().unwrap().waves.len(), 1);
        assert_eq!(session.intro().unwrap().destroy_textures, Some(false));
        assert_eq!(session.intro().unwrap().draw_calls, 1);
        assert_eq!(session.gl().swap_calls, 1);
        assert!((session.last_samples()[10] - 10.0).abs() < 1e-6);

        // Request quit and execute final step -> returns false, then shutdown resets queue.
        filter.shared().request_quit();
        assert!(!session.step(9_500).unwrap());
        assert_eq!(session.manager().unwrap().render_calls, 2);
        assert_eq!(session.manager().unwrap().waves.len(), 2);
        assert_eq!(session.gl().swap_calls, 2);

        session.shutdown();
        assert!(session.manager().is_none());
        assert!(session.intro().is_none());
        assert_eq!(stops.load(Ordering::Relaxed), 1);
        assert_eq!(session.gl().release_current_calls, 1);

        filter
            .shared()
            .with_cyclic_buffer(|q| {
                assert_eq!(q.consumer_pos(), 0);
                assert_eq!(q.insertion_pos(), 0);
            })
            .unwrap();
        filter.close().unwrap();
    }
}
