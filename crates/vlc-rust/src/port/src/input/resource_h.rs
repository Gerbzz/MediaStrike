//! Pure-Rust port of `videolan/vlc` `src/input/resource.h`.
//!
//! Upstream provenance:
//! - File: `src/input/resource.h`
//! - Copyright (C) 2008 Laurent Aimar
//! - Authors: Laurent Aimar <fenrir@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module manages input playback resources shared across elementary stream
//! switches and playlist items: audio outputs (`aout`), video outputs (`vout` +
//! dummy parent vout), stream outputs (`sout`), and the currently bound input
//! thread.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

static NEXT_RESOURCE_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_RESOURCE_ID.fetch_add(1, Ordering::Relaxed)
}

/// State transition reported when requesting or releasing a video output.
///
/// Mirrors `enum input_resource_vout_state` in `src/input/resource.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputResourceVoutState {
    /// Video output running state did not change.
    #[default]
    NotChanged,
    /// Video output transitioned from stopped/idle to started.
    Started,
    /// Video output transitioned from started to stopped.
    Stopped,
}

impl fmt::Display for InputResourceVoutState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotChanged => write!(f, "not_changed"),
            Self::Started => write!(f, "started"),
            Self::Stopped => write!(f, "stopped"),
        }
    }
}

/// C-compatible alias for [`InputResourceVoutState`].
pub type input_resource_vout_state = InputResourceVoutState;
pub const INPUT_RESOURCE_VOUT_NOTCHANGED: InputResourceVoutState =
    InputResourceVoutState::NotChanged;
pub const INPUT_RESOURCE_VOUT_STARTED: InputResourceVoutState = InputResourceVoutState::Started;
pub const INPUT_RESOURCE_VOUT_STOPPED: InputResourceVoutState = InputResourceVoutState::Stopped;

/// Display priority order assigned to a video output (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    /// Primary video output (first vout created, inherits from the dummy vout).
    #[default]
    Primary,
    /// Secondary video output (additional concurrent vout).
    Secondary,
}

/// C-compatible alias for [`VlcVoutOrder`].
pub type vlc_vout_order = VlcVoutOrder;
pub const VLC_VOUT_ORDER_PRIMARY: VlcVoutOrder = VlcVoutOrder::Primary;
pub const VLC_VOUT_ORDER_SECONDARY: VlcVoutOrder = VlcVoutOrder::Secondary;

/// Lightweight descriptor for a video decoder hardware/software context
/// (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub id: u64,
    pub device_name: String,
    pub chroma: VlcFourcc,
}

impl VlcVideoContext {
    /// Creates a new video context descriptor.
    pub fn new(device_name: impl Into<String>, chroma: VlcFourcc) -> Self {
        Self {
            id: next_id(),
            device_name: device_name.into(),
            chroma,
        }
    }
}

/// C-compatible alias for [`VlcVideoContext`].
pub type vlc_video_context = VlcVideoContext;

/// Minimal video format descriptor passed inside [`VoutConfiguration`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub initial_viewpoint_yaw: f32,
    pub initial_viewpoint_pitch: f32,
    pub initial_viewpoint_roll: f32,
}

impl Default for VlcVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(25, 1),
            initial_viewpoint_yaw: 0.0,
            initial_viewpoint_pitch: 0.0,
            initial_viewpoint_roll: 0.0,
        }
    }
}

impl VlcVideoFormat {
    /// Creates a video format with explicit chroma and dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            ..Self::default()
        }
    }

    /// Returns `true` when the format has non-zero dimensions suitable for display.
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0
    }
}

/// Configuration passed to [`InputResource::request_vout`].
///
/// Mirrors `vout_configuration_t` referenced by `src/input/resource.h`.
#[derive(Debug, Clone, Default)]
pub struct VoutConfiguration {
    /// Existing video output to reconfigure/reuse, or `None` to allocate/reuse a free one.
    pub vout: Option<Arc<VoutThread>>,
    /// Optional identifier string for the video output window/stream.
    pub str_id: Option<String>,
    /// Video format to start display with. If `None`, only creates the vout without starting it.
    pub fmt: Option<VlcVideoFormat>,
    /// Optional fade-in duration.
    pub fade_in: VlcTick,
}

/// C-compatible alias for [`VoutConfiguration`].
pub type vout_configuration_t = VoutConfiguration;

/// Input playback thread context associated with an [`InputResource`].
///
/// Mirrors `input_thread_t` metadata needed by resource management (title display
/// and initial viewpoint forwarding).
#[derive(Debug, Clone, Default)]
pub struct InputThread {
    pub id: u64,
    pub meta: VlcMeta,
    pub name: String,
    initial_viewpoint: Option<(f32, f32, f32)>,
}

impl InputThread {
    /// Creates a new input thread handle with a display name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            meta: VlcMeta::new(),
            name: name.into(),
            initial_viewpoint: None,
        }
    }

    /// Computes the display title following VLC's `DisplayVoutTitle` rules:
    /// `now_playing` takes precedence; otherwise `title` (falling back to `name`),
    /// formatted as `"<title> - <artist>"` if `artist` is non-empty.
    pub fn formatted_vout_title(&self) -> Option<String> {
        if let Some(now_playing) = self.meta.get("now_playing").filter(|s| !s.is_empty()) {
            return Some(now_playing.to_string());
        }

        let title = self
            .meta
            .get("title")
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.name.clone());

        if title.is_empty() {
            return None;
        }

        if let Some(artist) = self.meta.get("artist").filter(|s| !s.is_empty()) {
            Some(format!("{title} - {artist}"))
        } else {
            Some(title)
        }
    }

    /// Records the initial viewpoint pushed when a vout starts.
    pub fn initial_viewpoint(&self) -> Option<(f32, f32, f32)> {
        self.initial_viewpoint
    }
}

/// C-compatible alias for [`InputThread`].
pub type input_thread_t = InputThread;

/// Managed audio output instance (`audio_output_t`).
#[derive(Debug)]
pub struct AudioOutput {
    id: u64,
    released: AtomicBool,
}

impl AudioOutput {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            id: next_id(),
            released: AtomicBool::new(false),
        })
    }

    /// Unique instance identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns `true` once this audio output has been permanently released.
    pub fn is_released(&self) -> bool {
        self.released.load(Ordering::Acquire)
    }

    fn release(&self) {
        self.released.store(true, Ordering::Release);
    }
}

/// C-compatible alias for [`AudioOutput`].
pub type audio_output_t = AudioOutput;

/// Managed stream output pipeline (`sout_stream_t`).
#[derive(Debug)]
pub struct SoutStream {
    id: u64,
    chain: String,
    destroyed: AtomicBool,
}

impl SoutStream {
    fn new(chain: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            id: next_id(),
            chain: chain.into(),
            destroyed: AtomicBool::new(false),
        })
    }

    /// Unique instance identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Stream output chain specification string.
    pub fn chain(&self) -> &str {
        &self.chain
    }

    /// Returns `true` if this stream output chain has been deleted.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed.load(Ordering::Acquire)
    }

    fn destroy(&self) {
        self.destroyed.store(true, Ordering::Release);
    }
}

/// C-compatible alias for [`SoutStream`].
pub type sout_stream_t = SoutStream;

#[derive(Debug, Default)]
struct VoutThreadState {
    display_started: bool,
    stopped: bool,
    closed: bool,
    title: Option<String>,
    str_id: Option<String>,
    format: Option<VlcVideoFormat>,
    video_context: Option<VlcVideoContext>,
    fade_in: VlcTick,
}

/// Managed video output thread (`vout_thread_t`).
#[derive(Debug)]
pub struct VoutThread {
    id: u64,
    is_dummy: bool,
    parent_id: Option<u64>,
    state: Mutex<VoutThreadState>,
}

impl VoutThread {
    fn new_dummy() -> Arc<Self> {
        Arc::new(Self {
            id: next_id(),
            is_dummy: true,
            parent_id: None,
            state: Mutex::new(VoutThreadState::default()),
        })
    }

    fn new_with_parent(parent_id: Option<u64>) -> Arc<Self> {
        Arc::new(Self {
            id: next_id(),
            is_dummy: false,
            parent_id,
            state: Mutex::new(VoutThreadState::default()),
        })
    }

    /// Unique vout identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns `true` if this is the dummy parent vout.
    pub fn is_dummy(&self) -> bool {
        self.is_dummy
    }

    /// Parent vout id (the dummy vout id for the first primary vout).
    pub fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Returns `true` if display output is currently active.
    pub fn is_display_started(&self) -> bool {
        self.lock_state().display_started
    }

    /// Returns `true` if `vout_Stop` was called on this vout.
    pub fn is_stopped(&self) -> bool {
        self.lock_state().stopped
    }

    /// Returns `true` if this vout has been closed.
    pub fn is_closed(&self) -> bool {
        self.lock_state().closed
    }

    /// Current display title, if set.
    pub fn display_title(&self) -> Option<String> {
        self.lock_state().title.clone()
    }

    /// Current active video format, if configured.
    pub fn format(&self) -> Option<VlcVideoFormat> {
        self.lock_state().format.clone()
    }

    /// Current active video context, if any.
    pub fn video_context(&self) -> Option<VlcVideoContext> {
        self.lock_state().video_context.clone()
    }

    fn lock_state(&self) -> MutexGuard<'_, VoutThreadState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn request(
        &self,
        cfg: &VoutConfiguration,
        vctx: Option<VlcVideoContext>,
    ) -> VlcResult<()> {
        let fmt = cfg
            .fmt
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("vout request missing video format".into()))?;
        if !fmt.is_valid() {
            return Err(VlcError::InvalidArg(format!(
                "invalid video dimensions {}x{}",
                fmt.width, fmt.height
            )));
        }

        let mut st = self.lock_state();
        if st.closed {
            return Err(VlcError::NoObj);
        }
        st.display_started = true;
        st.stopped = false;
        st.str_id = cfg.str_id.clone();
        st.format = Some(fmt.clone());
        st.video_context = vctx;
        st.fade_in = cfg.fade_in;
        Ok(())
    }

    fn set_display_title(&self, title: String) {
        self.lock_state().title = Some(title);
    }

    fn stop_display(&self) {
        self.lock_state().display_started = false;
    }

    fn stop(&self) {
        let mut st = self.lock_state();
        st.display_started = false;
        st.stopped = true;
    }

    fn close(&self) {
        let mut st = self.lock_state();
        st.display_started = false;
        st.stopped = true;
        st.closed = true;
    }
}

/// C-compatible alias for [`VoutThread`].
pub type vout_thread_t = VoutThread;

/// Result returned by [`InputResource::request_vout`].
#[derive(Debug, Clone)]
pub struct RequestVoutResult {
    pub vout: Arc<VoutThread>,
    pub order: VlcVoutOrder,
    pub state: InputResourceVoutState,
}

#[derive(Debug)]
struct VoutResourceEntry {
    vout: Arc<VoutThread>,
    order: VlcVoutOrder,
    started: bool,
    prev_title: Option<String>,
}

#[derive(Debug, Default)]
struct MainResourceState {
    input: Option<Arc<InputThread>>,
    sout: Option<Arc<SoutStream>>,
    sout_desc: Option<String>,
    free_vout_id: Option<u64>,
}

#[derive(Debug, Default)]
struct HoldResourceState {
    vout_rscs: Vec<VoutResourceEntry>,
    aout_busy: bool,
    aout: Option<Arc<AudioOutput>>,
}

/// Shared media resource coordinator for an input thread (`input_resource_t`).
///
/// Preserves VLC's two-lock hierarchy: `lock` serializes resource requests and
/// protects `input`, `sout`, and `free_vout_id`; `lock_hold` protects `vout_rscs`
/// and `aout` so external UI/control threads can hold active outputs without
/// deadlocking against vout creation. Always acquire `lock` before `lock_hold`.
#[derive(Debug)]
pub struct InputResource {
    dummy_vout: Arc<VoutThread>,
    lock: Mutex<MainResourceState>,
    lock_hold: Mutex<HoldResourceState>,
}

/// C-compatible alias for [`InputResource`].
pub type input_resource_t = InputResource;

impl InputResource {
    /// Creates a new [`InputResource`] wrapped in `Arc` with an initialized dummy vout.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            dummy_vout: VoutThread::new_dummy(),
            lock: Mutex::new(MainResourceState::default()),
            lock_hold: Mutex::new(HoldResourceState::default()),
        })
    }

    fn lock_main(&self) -> MutexGuard<'_, MainResourceState> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn lock_hold(&self) -> MutexGuard<'_, HoldResourceState> {
        self.lock_hold.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Retains an additional reference to this `InputResource`.
    ///
    /// Mirrors `input_resource_Hold`.
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Sets or clears the associated input thread.
    ///
    /// Mirrors `input_resource_SetInput`. When clearing the input (`None`), any
    /// remaining active vouts other than the saved free vout violate VLC's teardown
    /// invariant and yield [`VlcError::Generic`].
    pub fn set_input(&self, input: Option<Arc<InputThread>>) -> VlcResult<()> {
        let mut main = self.lock_main();
        if main.input.is_some() && input.is_none() {
            let hold = self.lock_hold();
            let valid = hold.vout_rscs.is_empty()
                || main.free_vout_id == hold.vout_rscs.first().map(|e| e.vout.id());
            if !valid {
                return Err(VlcError::Generic(
                    "cannot detach input while non-free vouts remain active".into(),
                ));
            }
        }
        main.input = input;
        Ok(())
    }

    /// Returns the currently associated input thread, if any.
    pub fn input(&self) -> Option<Arc<InputThread>> {
        self.lock_main().input.clone()
    }

    /// Returns a reference to the current audio output if one exists.
    ///
    /// Mirrors `input_resource_HoldAout`.
    pub fn hold_aout(&self) -> Option<Arc<AudioOutput>> {
        self.lock_hold().aout.clone()
    }

    /// Creates or recycles the cached audio output.
    ///
    /// Mirrors `input_resource_GetAout`: if no audio output exists or the cached
    /// one is currently busy, creates a new one; otherwise marks the cached one
    /// busy and returns it.
    pub fn get_aout(&self) -> Arc<AudioOutput> {
        let mut hold_guard = self.lock_hold();
        let hold = &mut *hold_guard;
        if let Some(ref existing) = hold.aout {
            if !hold.aout_busy {
                hold.aout_busy = true;
                return Arc::clone(existing);
            }
            // Cached aout is already busy; allocate an extra independent one.
            return AudioOutput::new();
        }

        let created = AudioOutput::new();
        hold.aout = Some(Arc::clone(&created));
        hold.aout_busy = true;
        created
    }

    /// Returns an audio output after use, keeping the cached primary instance for
    /// reuse or releasing extra instances.
    ///
    /// Mirrors `input_resource_PutAout`.
    pub fn put_aout(&self, aout: Arc<AudioOutput>) -> VlcResult<()> {
        let mut release_extra = false;
        {
            let mut hold = self.lock_hold();
            if hold
                .aout
                .as_ref()
                .is_some_and(|cached| Arc::ptr_eq(cached, &aout))
            {
                if !hold.aout_busy {
                    return Err(VlcError::Generic(
                        "put_aout called on non-busy cached audio output".into(),
                    ));
                }
                hold.aout_busy = false;
            } else {
                release_extra = true;
            }
        }

        if release_extra {
            aout.release();
        }
        Ok(())
    }

    /// Resets and releases the cached audio output if it is not currently busy.
    ///
    /// Mirrors `input_resource_ResetAout`.
    pub fn reset_aout(&self) {
        let to_release = {
            let mut hold = self.lock_hold();
            let idle_aout = if !hold.aout_busy {
                hold.aout.take()
            } else {
                hold.aout = None;
                None
            };
            hold.aout_busy = false;
            idle_aout
        };

        if let Some(aout) = to_release {
            aout.release();
        }
    }

    /// Requests a stream output matching `sout_chain`, reusing a previously
    /// returned instance when the chain string matches or recreating it otherwise.
    ///
    /// Mirrors `input_resource_RequestSout`.
    pub fn request_sout(&self, sout_chain: &str) -> Arc<SoutStream> {
        let mut main = self.lock_main();

        if main.sout.is_some() && main.sout_desc.as_deref() != Some(sout_chain) {
            Self::destroy_sout_locked(&mut main);
        }

        if let Some(reused) = main.sout.take() {
            reused
        } else {
            main.sout_desc = Some(sout_chain.to_string());
            SoutStream::new(sout_chain)
        }
    }

    /// Returns a stream output for future reuse, or terminates it if `None`.
    ///
    /// Mirrors `input_resource_PutSout`.
    pub fn put_sout(&self, sout: Option<Arc<SoutStream>>) -> VlcResult<()> {
        let Some(sout) = sout else {
            self.terminate_sout();
            return Ok(());
        };

        let mut main = self.lock_main();
        if main.sout.is_some() {
            return Err(VlcError::Generic(
                "put_sout called while another sout is already cached".into(),
            ));
        }
        main.sout_desc = Some(sout.chain().to_string());
        main.sout = Some(sout);
        Ok(())
    }

    /// Destroys any cached stream output.
    pub fn terminate_sout(&self) {
        let mut main = self.lock_main();
        Self::destroy_sout_locked(&mut main);
    }

    fn destroy_sout_locked(main: &mut MainResourceState) {
        if let Some(sout) = main.sout.take() {
            sout.destroy();
        }
        main.sout_desc = None;
    }

    /// Requests, creates, or reconfigures a video output.
    ///
    /// Mirrors `input_resource_RequestVout`.
    /// - If `cfg.vout` is `None`, reuses the saved free vout if available or creates a new one.
    /// - If `cfg.fmt` is `None`, returns the created/resolved vout without starting display.
    /// - If `cfg.fmt` is `Some(_)`, configures and starts display, updates its title
    ///   from the associated input thread if present, and returns the state transition.
    pub fn request_vout(
        &self,
        vctx: Option<VlcVideoContext>,
        cfg: &VoutConfiguration,
    ) -> VlcResult<RequestVoutResult> {
        let mut main = self.lock_main();

        let (vout, order) = match &cfg.vout {
            None => self.request_vout_rsc_locked(&mut main),
            Some(existing) => {
                let hold = self.lock_hold();
                let entry = hold
                    .vout_rscs
                    .iter()
                    .find(|e| Arc::ptr_eq(&e.vout, existing))
                    .ok_or(VlcError::NoObj)?;
                let order = entry.order;
                let vout = Arc::clone(&entry.vout);
                drop(hold);

                if main.free_vout_id == Some(vout.id()) {
                    main.free_vout_id = None;
                }
                (vout, order)
            }
        };

        if cfg.fmt.is_none() {
            return Ok(RequestVoutResult {
                vout,
                order,
                state: InputResourceVoutState::NotChanged,
            });
        }

        let mut dcfg = cfg.clone();
        dcfg.vout = Some(Arc::clone(&vout));

        if let Err(err) = vout.request(&dcfg, vctx) {
            let mut hold = self.lock_hold();
            if let Some(entry) = hold.vout_rscs.iter_mut().find(|e| e.vout.id() == vout.id()) {
                entry.started = false;
            }
            drop(hold);
            let _ = self.put_vout_locked(&mut main, &vout);
            return Err(err);
        }

        let mut state = InputResourceVoutState::NotChanged;
        let mut hold = self.lock_hold();
        if let Some(entry) = hold.vout_rscs.iter_mut().find(|e| e.vout.id() == vout.id()) {
            if !entry.started {
                entry.started = true;
                state = InputResourceVoutState::Started;

                if let Some(ref input) = main.input {
                    if let Some(title) = input.formatted_vout_title() {
                        if entry.prev_title.as_deref() != Some(title.as_str()) {
                            vout.set_display_title(title.clone());
                            entry.prev_title = Some(title);
                        }
                    }
                }
            }
        }

        Ok(RequestVoutResult { vout, order, state })
    }

    fn request_vout_rsc_locked(&self, main: &mut MainResourceState) -> (Arc<VoutThread>, VlcVoutOrder) {
        if let Some(free_id) = main.free_vout_id.take() {
            let hold = self.lock_hold();
            if let Some(entry) = hold.vout_rscs.iter().find(|e| e.vout.id() == free_id) {
                return (Arc::clone(&entry.vout), entry.order);
            }
        }

        let mut hold = self.lock_hold();
        let is_first = hold.vout_rscs.is_empty();
        let parent_id = if is_first {
            Some(self.dummy_vout.id())
        } else {
            None
        };
        let vout = VoutThread::new_with_parent(parent_id);
        let order = if is_first {
            VlcVoutOrder::Primary
        } else {
            VlcVoutOrder::Secondary
        };
        hold.vout_rscs.push(VoutResourceEntry {
            vout: Arc::clone(&vout),
            order,
            started: false,
            prev_title: None,
        });
        (vout, order)
    }

    /// Releases or parks a video output after display stops.
    ///
    /// Mirrors `input_resource_PutVout`: the primary (first) vout is saved as the
    /// free vout for future reuse, whereas any secondary vout is stopped and closed.
    pub fn put_vout(&self, vout: Arc<VoutThread>) -> VlcResult<InputResourceVoutState> {
        let mut main = self.lock_main();
        self.put_vout_locked(&mut main, &vout)
    }

    fn put_vout_locked(
        &self,
        main: &mut MainResourceState,
        vout: &Arc<VoutThread>,
    ) -> VlcResult<InputResourceVoutState> {
        let mut hold = self.lock_hold();
        let idx = hold
            .vout_rscs
            .iter()
            .position(|e| e.vout.id() == vout.id())
            .ok_or(VlcError::NoObj)?;

        let was_started = hold.vout_rscs[idx].started;
        let state = if was_started {
            vout.stop_display();
            hold.vout_rscs[idx].started = false;
            InputResourceVoutState::Stopped
        } else {
            InputResourceVoutState::NotChanged
        };

        if idx == 0 {
            main.free_vout_id = Some(vout.id());
        } else {
            let removed = hold.vout_rscs.remove(idx);
            drop(hold);
            removed.vout.stop();
            removed.vout.close();
        }

        Ok(state)
    }

    /// Returns the primary current video output, if any.
    ///
    /// Mirrors `input_resource_HoldVout`.
    pub fn hold_vout(&self) -> Option<Arc<VoutThread>> {
        self.lock_hold()
            .vout_rscs
            .first()
            .map(|e| Arc::clone(&e.vout))
    }

    /// Returns the dummy parent vout used to pre-configure the future main vout.
    ///
    /// Mirrors `input_resource_HoldDummyVout`.
    pub fn hold_dummy_vout(&self) -> Arc<VoutThread> {
        Arc::clone(&self.dummy_vout)
    }

    /// Returns all currently tracked video outputs.
    ///
    /// Mirrors `input_resource_HoldVouts`.
    pub fn hold_vouts(&self) -> Vec<Arc<VoutThread>> {
        self.lock_hold()
            .vout_rscs
            .iter()
            .map(|e| Arc::clone(&e.vout))
            .collect()
    }

    /// Stops the saved free video output, if one is currently parked.
    ///
    /// Mirrors `input_resource_StopFreeVout`.
    pub fn stop_free_vout(&self) {
        let main = self.lock_main();
        if let Some(free_id) = main.free_vout_id {
            let hold = self.lock_hold();
            if let Some(entry) = hold.vout_rscs.iter().find(|e| e.vout.id() == free_id) {
                entry.vout.stop();
            }
        }
    }
}

impl Drop for InputResource {
    fn drop(&mut self) {
        if let Some(sout) = self.lock.get_mut().unwrap_or_else(|e| e.into_inner()).sout.take() {
            sout.destroy();
        }
        let hold = self.lock_hold.get_mut().unwrap_or_else(|e| e.into_inner());
        for entry in hold.vout_rscs.drain(..) {
            entry.vout.close();
        }
        if let Some(aout) = hold.aout.take() {
            aout.release();
        }
        self.dummy_vout.close();
    }
}

// ---------------------------------------------------------------------------
// C-API-named free-function wrappers matching `src/input/resource.h`
// ---------------------------------------------------------------------------

/// Free-function wrapper for [`InputResource::set_input`].
pub fn input_resource_SetInput(
    resource: &InputResource,
    input: Option<Arc<InputThread>>,
) -> VlcResult<()> {
    resource.set_input(input)
}

/// Free-function wrapper for [`InputResource::hold_aout`].
pub fn input_resource_HoldAout(resource: &InputResource) -> Option<Arc<AudioOutput>> {
    resource.hold_aout()
}

/// Free-function wrapper for [`InputResource::get_aout`].
pub fn input_resource_GetAout(resource: &InputResource) -> Arc<AudioOutput> {
    resource.get_aout()
}

/// Free-function wrapper for [`InputResource::put_aout`].
pub fn input_resource_PutAout(resource: &InputResource, aout: Arc<AudioOutput>) -> VlcResult<()> {
    resource.put_aout(aout)
}

/// Free-function wrapper for [`InputResource::request_sout`].
pub fn input_resource_RequestSout(
    resource: &InputResource,
    sout_chain: &str,
) -> Arc<SoutStream> {
    resource.request_sout(sout_chain)
}

/// Free-function wrapper for [`InputResource::put_sout`].
pub fn input_resource_PutSout(
    resource: &InputResource,
    sout: Option<Arc<SoutStream>>,
) -> VlcResult<()> {
    resource.put_sout(sout)
}

/// Free-function wrapper for [`InputResource::request_vout`].
pub fn input_resource_RequestVout(
    resource: &InputResource,
    vctx: Option<VlcVideoContext>,
    cfg: &VoutConfiguration,
) -> VlcResult<RequestVoutResult> {
    resource.request_vout(vctx, cfg)
}

/// Free-function wrapper for [`InputResource::put_vout`].
pub fn input_resource_PutVout(
    resource: &InputResource,
    vout: Arc<VoutThread>,
) -> VlcResult<InputResourceVoutState> {
    resource.put_vout(vout)
}

/// Free-function wrapper for [`InputResource::hold_vout`].
pub fn input_resource_HoldVout(resource: &InputResource) -> Option<Arc<VoutThread>> {
    resource.hold_vout()
}

/// Free-function wrapper for [`InputResource::hold_dummy_vout`].
pub fn input_resource_HoldDummyVout(resource: &InputResource) -> Arc<VoutThread> {
    resource.hold_dummy_vout()
}

/// Free-function wrapper for [`InputResource::hold_vouts`].
pub fn input_resource_HoldVouts(resource: &InputResource) -> Vec<Arc<VoutThread>> {
    resource.hold_vouts()
}

/// Free-function wrapper for [`InputResource::stop_free_vout`].
pub fn input_resource_StopFreeVout(resource: &InputResource) {
    resource.stop_free_vout()
}

/// Free-function wrapper for [`InputResource::hold`].
pub fn input_resource_Hold(resource: &Arc<InputResource>) -> Arc<InputResource> {
    resource.hold()
}

/// Free-function wrapper for [`InputResource::reset_aout`].
pub fn input_resource_ResetAout(resource: &InputResource) {
    resource.reset_aout()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aout_reuse_concurrent_extra_and_reset() {
        let rsc = InputResource::new();
        assert!(input_resource_HoldAout(&rsc).is_none());

        let aout1 = input_resource_GetAout(&rsc);
        assert_eq!(
            input_resource_HoldAout(&rsc).as_ref().map(|a| a.id()),
            Some(aout1.id())
        );

        // Second concurrent GetAout while busy creates an independent extra aout.
        let extra = input_resource_GetAout(&rsc);
        assert_ne!(extra.id(), aout1.id());

        // Returning the extra aout releases it; returning aout1 keeps it cached.
        input_resource_PutAout(&rsc, Arc::clone(&extra)).unwrap();
        assert!(extra.is_released());

        input_resource_PutAout(&rsc, Arc::clone(&aout1)).unwrap();
        assert!(!aout1.is_released());

        // Reusing cached aout yields the same instance.
        let reused = input_resource_GetAout(&rsc);
        assert_eq!(reused.id(), aout1.id());
        input_resource_PutAout(&rsc, reused).unwrap();

        // Reset releases the idle cached aout.
        input_resource_ResetAout(&rsc);
        assert!(aout1.is_released());
        assert!(input_resource_HoldAout(&rsc).is_none());
    }

    #[test]
    fn sout_reuse_mismatch_replacement_and_terminate() {
        let rsc = InputResource::new();

        let s1 = input_resource_RequestSout(&rsc, "#transcode{vcodec=h264}:std{access=file}");
        let s1_id = s1.id();
        input_resource_PutSout(&rsc, Some(s1)).unwrap();

        // Same chain reuses the parked sout.
        let s1_reused =
            input_resource_RequestSout(&rsc, "#transcode{vcodec=h264}:std{access=file}");
        assert_eq!(s1_reused.id(), s1_id);
        assert!(!s1_reused.is_destroyed());
        input_resource_PutSout(&rsc, Some(Arc::clone(&s1_reused))).unwrap();

        // Different chain destroys the parked sout and creates a new one.
        let s2 = input_resource_RequestSout(&rsc, "#display");
        assert_ne!(s2.id(), s1_id);
        assert!(s1_reused.is_destroyed());

        // PutSout(None) terminates any parked sout.
        input_resource_PutSout(&rsc, Some(Arc::clone(&s2))).unwrap();
        input_resource_PutSout(&rsc, None).unwrap();
        assert!(s2.is_destroyed());
    }

    #[test]
    fn vout_lifecycle_dummy_primary_secondary_and_free_reuse() {
        let rsc = InputResource::new();
        let dummy = input_resource_HoldDummyVout(&rsc);
        assert!(dummy.is_dummy());
        assert!(input_resource_HoldVout(&rsc).is_none());

        let mut input = InputThread::new("fallback_name");
        input.meta.set("title", "Big Buck Bunny");
        input.meta.set("artist", "Blender");
        input_resource_SetInput(&rsc, Some(Arc::new(input))).unwrap();

        // Create primary vout without format (fmt = None -> NotChanged, not started).
        let create_only = input_resource_RequestVout(
            &rsc,
            None,
            &VoutConfiguration {
                vout: None,
                fmt: None,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(create_only.order, VlcVoutOrder::Primary);
        assert_eq!(create_only.state, InputResourceVoutState::NotChanged);
        assert_eq!(create_only.vout.parent_id(), Some(dummy.id()));
        assert!(!create_only.vout.is_display_started());

        // Start primary vout with a valid format and context.
        let vctx = VlcVideoContext::new("d3d11", VlcFourcc::from_bytes(*b"NV12"));
        let started = input_resource_RequestVout(
            &rsc,
            Some(vctx.clone()),
            &VoutConfiguration {
                vout: Some(Arc::clone(&create_only.vout)),
                str_id: Some("video-1".into()),
                fmt: Some(VlcVideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 1920, 1080)),
                fade_in: vlc_tick_from_ms(150),
            },
        )
        .unwrap();
        assert_eq!(started.state, InputResourceVoutState::Started);
        assert!(started.vout.is_display_started());
        assert_eq!(
            started.vout.display_title().as_deref(),
            Some("Big Buck Bunny - Blender")
        );
        assert_eq!(started.vout.video_context(), Some(vctx));

        // Second active vout receives Secondary order and is closed on PutVout.
        let second = input_resource_RequestVout(
            &rsc,
            None,
            &VoutConfiguration {
                vout: None,
                fmt: Some(VlcVideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 640, 360)),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(second.order, VlcVoutOrder::Secondary);
        assert_eq!(input_resource_HoldVouts(&rsc).len(), 2);

        let put_second = input_resource_PutVout(&rsc, Arc::clone(&second.vout)).unwrap();
        assert_eq!(put_second, InputResourceVoutState::Stopped);
        assert!(second.vout.is_closed());
        assert_eq!(input_resource_HoldVouts(&rsc).len(), 1);

        // Putting primary parks it as free vout; StopFreeVout stops it without closing.
        let put_first = input_resource_PutVout(&rsc, Arc::clone(&started.vout)).unwrap();
        assert_eq!(put_first, InputResourceVoutState::Stopped);
        assert!(!started.vout.is_closed());
        input_resource_StopFreeVout(&rsc);
        assert!(started.vout.is_stopped());

        // Detaching input now succeeds because only the free vout remains.
        input_resource_SetInput(&rsc, None).unwrap();

        // Subsequent request reuses the parked primary vout.
        let reused = input_resource_RequestVout(
            &rsc,
            None,
            &VoutConfiguration {
                vout: None,
                fmt: Some(VlcVideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1280, 720)),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(reused.vout.id(), started.vout.id());
        assert_eq!(reused.state, InputResourceVoutState::Started);
    }

    #[test]
    fn hold_and_invalid_vout_request_errors() {
        let rsc = InputResource::new();
        let held = input_resource_Hold(&rsc);
        assert_eq!(Arc::strong_count(&rsc), 2);
        drop(held);

        // Invalid video dimensions (0x0) must fail and park/leave clean state.
        let err = input_resource_RequestVout(
            &rsc,
            None,
            &VoutConfiguration {
                vout: None,
                fmt: Some(VlcVideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 0, 0)),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Putting an unknown dummy vout returns NoObj.
        let dummy = input_resource_HoldDummyVout(&rsc);
        assert_eq!(
            input_resource_PutVout(&rsc, dummy),
            Err(VlcError::NoObj)
        );
    }
}
