//! Pure-Rust port of `videolan/vlc` `src/input/decoder.h` — Input decoder functions and contracts.
//!
//! Upstream source: `src/input/decoder.h` (~203 LOC)
//! Copyright (C) 1998-2008 VLC authors and VideoLAN
//! Copyright (C) 2008 Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// Video output ordering (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// Input session mode (`enum input_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparsing,
    Thumbnailing,
}

/// Opaque handle to a parent VLC object (`vlc_object_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcObjectHandle(pub u64);

/// Opaque handle to a video output thread (`vout_thread_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutHandle(pub u64);

/// Opaque handle to a VLC clock (`struct vlc_clock_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcClockHandle(pub u64);

/// Opaque handle to an input resource manager (`input_resource_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct InputResourceHandle(pub u64);

/// Opaque handle to a stream output chain (`sout_stream_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SoutStreamHandle(pub u64);

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub frame_rate: VlcRational,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Creates a new elementary stream format with the given category and codec FourCC.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: codec,
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            frame_rate: VlcRational::default(),
            language: None,
            description: None,
            extra: Vec::new(),
        }
    }

    /// Releases dynamic payload buffers (`es_format_Clean`).
    pub fn clean(&mut self) {
        self.language = None;
        self.description = None;
        self.extra.clear();
        *self = Self::default();
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub pts: VlcTick,
    pub data: Vec<u8>,
}

/// Subpicture overlay (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub fade: bool,
    pub subtitle: bool,
    pub channel: usize,
    pub text: Option<String>,
    pub data: Vec<u8>,
}

/// Input attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Mouse state passed to vout mouse callbacks (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcMouseState {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
    pub double_clicked: bool,
}

/// Mouse event callback signature (`vlc_mouse_event`).
pub type VlcMouseEventCallback =
    Box<dyn FnMut(Option<&VlcMouseState>, &VlcMouseState) + Send + Sync>;

/// Input decoder event and request callbacks (`struct vlc_input_decoder_callbacks`).
pub trait VlcInputDecoderCallbacks: Send + Sync {
    fn on_vout_started(&mut self, _decoder_id: u64, _vout: VoutHandle, _vout_order: VlcVoutOrder) {}
    fn on_vout_stopped(&mut self, _decoder_id: u64, _vout: VoutHandle) {}
    fn on_output_paused(&mut self, _decoder_id: u64, _paused: bool, _pause_date: VlcTick) {}
    fn on_thumbnail_ready(&mut self, _decoder_id: u64, _pic: &Picture) {}
    fn on_new_video_stats(
        &mut self,
        _decoder_id: u64,
        _decoded: u32,
        _lost: u32,
        _displayed: u32,
        _late: u32,
    ) {
    }
    fn on_new_audio_stats(&mut self, _decoder_id: u64, _decoded: u32, _lost: u32, _played: u32) {}
    fn frame_next_status(&mut self, _decoder_id: u64, _status: i32) {}
    fn frame_next_need_data(&mut self, _decoder_id: u64, _need_data: bool) {}
    fn frame_previous_status(&mut self, _decoder_id: u64, _status: i32) {}
    fn frame_previous_seek(
        &mut self,
        _decoder_id: u64,
        _pts: VlcTick,
        _frame_rate: u32,
        _frame_rate_base: u32,
        _steps: i32,
        _failed: bool,
    ) {
    }
    fn get_attachments(&mut self, _decoder_id: u64) -> VlcResult<Vec<InputAttachment>> {
        Ok(Vec::new())
    }
}

/// Default no-op callback sink for decoders created without custom callbacks.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopInputDecoderCallbacks;

impl VlcInputDecoderCallbacks for NoopInputDecoderCallbacks {}

/// Configuration for creating a new input decoder (`struct vlc_input_decoder_cfg`).
#[derive(Debug, Clone, Default)]
pub struct VlcInputDecoderCfg {
    pub fmt: EsFormat,
    pub str_id: Option<String>,
    pub clock: Option<VlcClockHandle>,
    pub resource: Option<InputResourceHandle>,
    pub sout: Option<SoutStreamHandle>,
    pub input_type: InputType,
    pub hw_dec: bool,
    pub video_fade_in: VlcTick,
    pub cc_decoder: u32,
}

/// Sub-decoder descriptor list (`struct vlc_subdec_desc`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSubdecDesc {
    pub fmt_array: Vec<EsFormat>,
}

impl VlcSubdecDesc {
    /// Returns the number of sub-decoder format entries (`fmt_count`).
    pub fn fmt_count(&self) -> usize {
        self.fmt_array.len()
    }

    /// Releases all sub-decoder format entries (`vlc_subdec_desc_Clean`).
    pub fn clean(&mut self) {
        for fmt in &mut self.fmt_array {
            fmt.clean();
        }
        self.fmt_array.clear();
    }
}

/// Format/metadata change portion of `struct vlc_input_decoder_status`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputDecoderFormatStatus {
    /// True if the ES format or metadata changed since the last status poll.
    pub changed: bool,
    /// Copy of the current `EsFormat` when `changed` is true.
    pub fmt: EsFormat,
    /// Optional copy of the current metadata when `changed` is true.
    pub meta: Option<VlcMeta>,
}

/// Status returned by `vlc_input_decoder_DecodeWithStatus` (`struct vlc_input_decoder_status`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputDecoderStatus {
    pub format: VlcInputDecoderFormatStatus,
    pub subdec_desc: VlcSubdecDesc,
}

/// Wait synchronization state for `StartWait` / `Wait` / `StopWait`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DecoderWaitState {
    #[default]
    Idle,
    Waiting,
    Ready,
}

/// Frame-stepping mode for `FrameNext` / `FramePrevious` / `StopFrameNext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FrameStepMode {
    #[default]
    Normal,
    Next,
    Previous,
}

/// Input decoder state machine (`vlc_input_decoder_t`).
pub struct VlcInputDecoder {
    id: u64,
    parent: VlcObjectHandle,
    cfg: VlcInputDecoderCfg,
    paused: bool,
    pause_date: VlcTick,
    rate: f32,
    wait_state: DecoderWaitState,
    fade_out_duration: VlcTick,
    frame_step: FrameStepMode,
    fifo: VecDeque<VlcFrame>,
    fifo_size_bytes: usize,
    format_changed: bool,
    current_meta: Option<VlcMeta>,
    pending_subdec_fmts: Vec<EsFormat>,
    vbi_page: u32,
    vbi_opaque: bool,
    vout: Option<VoutHandle>,
    overlays: BTreeMap<usize, Subpicture>,
    next_overlay_id: usize,
    mouse_cb: Option<VlcMouseEventCallback>,
    callbacks: Box<dyn VlcInputDecoderCallbacks>,
    sub_decoders_created: u64,
}

impl fmt::Debug for VlcInputDecoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcInputDecoder")
            .field("id", &self.id)
            .field("parent", &self.parent)
            .field("cfg", &self.cfg)
            .field("paused", &self.paused)
            .field("pause_date", &self.pause_date)
            .field("rate", &self.rate)
            .field("wait_state", &self.wait_state)
            .field("fade_out_duration", &self.fade_out_duration)
            .field("frame_step", &self.frame_step)
            .field("fifo_len", &self.fifo.len())
            .field("fifo_size_bytes", &self.fifo_size_bytes)
            .field("vbi_page", &self.vbi_page)
            .field("vbi_opaque", &self.vbi_opaque)
            .field("overlays_count", &self.overlays.len())
            .field("has_mouse_cb", &self.mouse_cb.is_some())
            .finish()
    }
}

impl VlcInputDecoder {
    /// Creates a new input decoder (`vlc_input_decoder_New`).
    pub fn new(
        parent: VlcObjectHandle,
        cfg: VlcInputDecoderCfg,
        callbacks: Option<Box<dyn VlcInputDecoderCallbacks>>,
    ) -> VlcResult<Self> {
        let cb = callbacks.unwrap_or_else(|| Box::new(NoopInputDecoderCallbacks));
        Ok(Self {
            id: 1,
            parent,
            cfg,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            rate: 1.0,
            wait_state: DecoderWaitState::Idle,
            fade_out_duration: 0,
            frame_step: FrameStepMode::Normal,
            fifo: VecDeque::new(),
            fifo_size_bytes: 0,
            format_changed: false,
            current_meta: None,
            pending_subdec_fmts: Vec::new(),
            vbi_page: 100,
            vbi_opaque: false,
            vout: None,
            overlays: BTreeMap::new(),
            next_overlay_id: 1,
            mouse_cb: None,
            callbacks: cb,
            sub_decoders_created: 0,
        })
    }

    /// Returns the decoder instance identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the parent VLC object handle.
    pub fn parent(&self) -> VlcObjectHandle {
        self.parent
    }

    /// Returns the active decoder configuration.
    pub fn config(&self) -> &VlcInputDecoderCfg {
        &self.cfg
    }

    /// Returns whether the decoder is currently paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Returns the exact tick at which pause state last changed.
    pub fn pause_date(&self) -> VlcTick {
        self.pause_date
    }

    /// Returns the current playback rate.
    pub fn rate(&self) -> f32 {
        self.rate
    }

    /// Returns the current wait synchronization state.
    pub fn wait_state(&self) -> DecoderWaitState {
        self.wait_state
    }

    /// Returns the current frame-stepping mode.
    pub fn frame_step_mode(&self) -> FrameStepMode {
        self.frame_step
    }

    /// Changes the pause state (`vlc_input_decoder_ChangePause`).
    ///
    /// `date` holds the exact date at which the change was performed for vout/aout pausing.
    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        if self.paused == paused && self.pause_date == date {
            return;
        }
        self.paused = paused;
        self.pause_date = date;
        self.callbacks.on_output_paused(self.id, paused, date);
    }

    /// Changes the intended playback rate (`vlc_input_decoder_ChangeRate`).
    ///
    /// Ignores non-finite or non-positive rates, keeping the nominal default of `1.0`.
    pub fn change_rate(&mut self, rate: f32) {
        if rate.is_finite() && rate > 0.0 {
            self.rate = rate;
        }
    }

    /// Makes the decoder enter waiting mode for a valid data block (`vlc_input_decoder_StartWait`).
    pub fn start_wait(&mut self) {
        self.wait_state = if self.fifo.is_empty() {
            DecoderWaitState::Waiting
        } else {
            DecoderWaitState::Ready
        };
    }

    /// Checks/waits for the decoder to have received data (`vlc_input_decoder_Wait`).
    ///
    /// Returns `Ok(())` when data has arrived or waiting is not active, or `Err(VlcError::Timeout)`
    /// if the decoder is still waiting with an empty FIFO.
    pub fn wait(&self) -> VlcResult<()> {
        match self.wait_state {
            DecoderWaitState::Waiting if self.fifo.is_empty() => Err(VlcError::Timeout),
            DecoderWaitState::Idle | DecoderWaitState::Waiting | DecoderWaitState::Ready => Ok(()),
        }
    }

    /// Exits waiting mode (`vlc_input_decoder_StopWait`).
    pub fn stop_wait(&mut self) {
        self.wait_state = DecoderWaitState::Idle;
    }

    /// Returns `true` if the decoder FIFO is empty and no fade-out is active (`vlc_input_decoder_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.fifo.is_empty() && self.fade_out_duration <= 0
    }

    /// Fades out the last picture of a drained video decoder (`vlc_input_decoder_FadeOut`).
    ///
    /// The decoder reports non-empty until the fade duration is cleared or flushed.
    pub fn fade_out(&mut self, duration: VlcTick) {
        if duration > 0 {
            self.fade_out_duration = duration;
        } else {
            self.fade_out_duration = 0;
        }
    }

    /// Advances a pending fade-out by `elapsed` ticks, returning `true` if fade-out completed.
    pub fn advance_fade_out(&mut self, elapsed: VlcTick) -> bool {
        if self.fade_out_duration <= 0 {
            return true;
        }
        if elapsed > 0 {
            self.fade_out_duration = self.fade_out_duration.saturating_sub(elapsed);
        }
        self.fade_out_duration == 0
    }

    /// Flushes queued frames and cancels any pending fade-out.
    pub fn flush(&mut self) {
        self.fifo.clear();
        self.fifo_size_bytes = 0;
        self.fade_out_duration = 0;
        if self.wait_state == DecoderWaitState::Ready {
            self.wait_state = DecoderWaitState::Waiting;
        }
    }

    /// Forces display of the next picture (`vlc_input_decoder_FrameNext`).
    pub fn frame_next(&mut self) {
        self.frame_step = FrameStepMode::Next;
        let need_data = self.fifo.is_empty();
        self.callbacks.frame_next_need_data(self.id, need_data);
        self.callbacks.frame_next_status(self.id, 0);
    }

    /// Forces display of the previous picture (`vlc_input_decoder_FramePrevious`).
    pub fn frame_previous(&mut self) {
        self.frame_step = FrameStepMode::Previous;
        self.callbacks.frame_previous_status(self.id, 0);
    }

    /// Resets the decoder for normal playback after frame stepping (`vlc_input_decoder_StopFrameNext`).
    pub fn stop_frame_next(&mut self) {
        self.frame_step = FrameStepMode::Normal;
    }

    /// Creates and registers a sub-decoder (`vlc_input_decoder_CreateSubDec`).
    ///
    /// Note: The returned sub-decoder must be dropped/deleted before the parent decoder.
    pub fn create_sub_dec(
        &mut self,
        cfg: VlcInputDecoderCfg,
        callbacks: Option<Box<dyn VlcInputDecoderCallbacks>>,
    ) -> VlcResult<Self> {
        self.sub_decoders_created = self.sub_decoders_created.saturating_add(1);
        let sub_id = self
            .id
            .saturating_mul(1_000)
            .saturating_add(self.sub_decoders_created);
        self.pending_subdec_fmts.push(cfg.fmt.clone());
        let mut sub = Self::new(self.parent, cfg, callbacks)?;
        sub.id = sub_id;
        Ok(sub)
    }

    /// Updates the decoder elementary format and/or metadata, marking status as changed.
    pub fn update_format(&mut self, fmt: EsFormat, meta: Option<VlcMeta>) {
        self.cfg.fmt = fmt;
        if let Some(m) = meta {
            self.current_meta = Some(m);
        }
        self.format_changed = true;
    }

    /// Feeds an optional frame for decoding and retrieves the latest decoder status
    /// (`vlc_input_decoder_DecodeWithStatus`).
    pub fn decode_with_status(
        &mut self,
        frame: Option<VlcFrame>,
        _do_pace: bool,
    ) -> VlcResult<VlcInputDecoderStatus> {
        if let Some(f) = frame {
            let len = f.data.len();
            self.fifo_size_bytes = self.fifo_size_bytes.saturating_add(len);
            self.fifo.push_back(f);
            if self.wait_state == DecoderWaitState::Waiting {
                self.wait_state = DecoderWaitState::Ready;
            }
            if self.frame_step == FrameStepMode::Next {
                self.callbacks.frame_next_need_data(self.id, false);
            }
        }

        let format = if self.format_changed {
            self.format_changed = false;
            VlcInputDecoderFormatStatus {
                changed: true,
                fmt: self.cfg.fmt.clone(),
                meta: self.current_meta.clone(),
            }
        } else {
            VlcInputDecoderFormatStatus::default()
        };

        let subdec_desc = VlcSubdecDesc {
            fmt_array: std::mem::take(&mut self.pending_subdec_fmts),
        };

        Ok(VlcInputDecoderStatus {
            format,
            subdec_desc,
        })
    }

    /// Consumes the oldest frame from the decoder FIFO, updating byte accounting.
    pub fn pop_frame(&mut self) -> Option<VlcFrame> {
        let frame = self.fifo.pop_front()?;
        self.fifo_size_bytes = self.fifo_size_bytes.saturating_sub(frame.data.len());
        Some(frame)
    }

    /// Returns the current size in bytes of the decoder FIFO (`vlc_input_decoder_GetFifoSize`).
    pub fn get_fifo_size(&self) -> usize {
        self.fifo_size_bytes
    }

    /// Gets the current VBI teletext page and opacity (`vlc_input_decoder_GetVbiPage`).
    pub fn get_vbi_page(&self) -> VlcResult<(u32, bool)> {
        if !matches!(self.cfg.fmt.cat, EsCategory::Spu | EsCategory::Data) {
            return Err(VlcError::Unsupported(
                "VBI page is only available on SPU/data decoders".into(),
            ));
        }
        Ok((self.vbi_page, self.vbi_opaque))
    }

    /// Sets the VBI teletext page (`vlc_input_decoder_SetVbiPage`).
    pub fn set_vbi_page(&mut self, page: u32) -> VlcResult<()> {
        if !matches!(self.cfg.fmt.cat, EsCategory::Spu | EsCategory::Data) {
            return Err(VlcError::Unsupported(
                "VBI page is only available on SPU/data decoders".into(),
            ));
        }
        if page == 0 || page > 899 {
            return Err(VlcError::InvalidArg(format!(
                "VBI teletext page {page} out of valid range 1..=899"
            )));
        }
        self.vbi_page = page;
        Ok(())
    }

    /// Sets VBI teletext opacity (`vlc_input_decoder_SetVbiOpaque`).
    pub fn set_vbi_opaque(&mut self, opaque: bool) -> VlcResult<()> {
        if !matches!(self.cfg.fmt.cat, EsCategory::Spu | EsCategory::Data) {
            return Err(VlcError::Unsupported(
                "VBI opacity is only available on SPU/data decoders".into(),
            ));
        }
        self.vbi_opaque = opaque;
        Ok(())
    }

    /// Attaches a video output handle and notifies `on_vout_started`.
    pub fn attach_vout(&mut self, vout: VoutHandle, order: VlcVoutOrder) {
        self.vout = Some(vout);
        self.callbacks.on_vout_started(self.id, vout, order);
    }

    /// Detaches the active video output handle and notifies `on_vout_stopped`.
    pub fn detach_vout(&mut self) {
        if let Some(vout) = self.vout.take() {
            self.callbacks.on_vout_stopped(self.id, vout);
        }
    }

    /// Sets the vout mouse event callback (`vlc_input_decoder_SetVoutMouseEvent`).
    pub fn set_vout_mouse_event(&mut self, cb: Option<VlcMouseEventCallback>) {
        self.mouse_cb = cb;
    }

    /// Dispatches a mouse state update to the registered vout mouse callback, if any.
    pub fn dispatch_mouse_event(&mut self, old: Option<&VlcMouseState>, new: &VlcMouseState) {
        if let Some(cb) = self.mouse_cb.as_mut() {
            cb(old, new);
        }
    }

    /// Adds a subpicture overlay onto the vout (`vlc_input_decoder_AddVoutOverlay`).
    pub fn add_vout_overlay(&mut self, mut subpic: Subpicture) -> VlcResult<usize> {
        let id = self.next_overlay_id;
        self.next_overlay_id = self
            .next_overlay_id
            .checked_add(1)
            .ok_or(VlcError::Generic("overlay id overflow".into()))?;
        subpic.channel = id;
        self.overlays.insert(id, subpic);
        Ok(id)
    }

    /// Removes a subpicture overlay by handle (`vlc_input_decoder_DelVoutOverlay`).
    pub fn del_vout_overlay(&mut self, overlay_id: usize) -> VlcResult<()> {
        self.overlays
            .remove(&overlay_id)
            .map(|_| ())
            .ok_or_else(|| VlcError::NotFound(format!("vout overlay {overlay_id}")))
    }

    /// Returns a reference to an active overlay by ID.
    pub fn get_vout_overlay(&self, overlay_id: usize) -> Option<&Subpicture> {
        self.overlays.get(&overlay_id)
    }

    /// Requests attachments via the registered decoder callbacks.
    pub fn request_attachments(&mut self) -> VlcResult<Vec<InputAttachment>> {
        self.callbacks.get_attachments(self.id)
    }
}

// ---------------------------------------------------------------------------
// C-style free-function wrappers matching `src/input/decoder.h` symbols
// ---------------------------------------------------------------------------

pub fn vlc_input_decoder_new(
    parent: VlcObjectHandle,
    cfg: VlcInputDecoderCfg,
    callbacks: Option<Box<dyn VlcInputDecoderCallbacks>>,
) -> VlcResult<VlcInputDecoder> {
    VlcInputDecoder::new(parent, cfg, callbacks)
}

pub fn vlc_input_decoder_change_pause(
    dec: &mut VlcInputDecoder,
    paused: bool,
    date: VlcTick,
) {
    dec.change_pause(paused, date);
}

pub fn vlc_input_decoder_change_rate(dec: &mut VlcInputDecoder, rate: f32) {
    dec.change_rate(rate);
}

pub fn vlc_input_decoder_start_wait(dec: &mut VlcInputDecoder) {
    dec.start_wait();
}

pub fn vlc_input_decoder_wait(dec: &VlcInputDecoder) -> VlcResult<()> {
    dec.wait()
}

pub fn vlc_input_decoder_stop_wait(dec: &mut VlcInputDecoder) {
    dec.stop_wait();
}

pub fn vlc_input_decoder_is_empty(dec: &VlcInputDecoder) -> bool {
    dec.is_empty()
}

pub fn vlc_input_decoder_fade_out(dec: &mut VlcInputDecoder, duration: VlcTick) {
    dec.fade_out(duration);
}

pub fn vlc_input_decoder_frame_next(dec: &mut VlcInputDecoder) {
    dec.frame_next();
}

pub fn vlc_input_decoder_frame_previous(dec: &mut VlcInputDecoder) {
    dec.frame_previous();
}

pub fn vlc_input_decoder_stop_frame_next(dec: &mut VlcInputDecoder) {
    dec.stop_frame_next();
}

pub fn vlc_input_decoder_create_sub_dec(
    dec: &mut VlcInputDecoder,
    cfg: VlcInputDecoderCfg,
    callbacks: Option<Box<dyn VlcInputDecoderCallbacks>>,
) -> VlcResult<VlcInputDecoder> {
    dec.create_sub_dec(cfg, callbacks)
}

pub fn vlc_subdec_desc_clean(desc: &mut VlcSubdecDesc) {
    desc.clean();
}

pub fn vlc_input_decoder_decode_with_status(
    dec: &mut VlcInputDecoder,
    frame: Option<VlcFrame>,
    do_pace: bool,
) -> VlcResult<VlcInputDecoderStatus> {
    dec.decode_with_status(frame, do_pace)
}

pub fn vlc_input_decoder_get_fifo_size(dec: &VlcInputDecoder) -> usize {
    dec.get_fifo_size()
}

pub fn vlc_input_decoder_get_vbi_page(dec: &VlcInputDecoder) -> VlcResult<(u32, bool)> {
    dec.get_vbi_page()
}

pub fn vlc_input_decoder_set_vbi_page(dec: &mut VlcInputDecoder, page: u32) -> VlcResult<()> {
    dec.set_vbi_page(page)
}

pub fn vlc_input_decoder_set_vbi_opaque(
    dec: &mut VlcInputDecoder,
    opaque: bool,
) -> VlcResult<()> {
    dec.set_vbi_opaque(opaque)
}

pub fn vlc_input_decoder_set_vout_mouse_event(
    dec: &mut VlcInputDecoder,
    cb: Option<VlcMouseEventCallback>,
) {
    dec.set_vout_mouse_event(cb);
}

pub fn vlc_input_decoder_add_vout_overlay(
    dec: &mut VlcInputDecoder,
    subpic: Subpicture,
) -> VlcResult<usize> {
    dec.add_vout_overlay(subpic)
}

pub fn vlc_input_decoder_del_vout_overlay(
    dec: &mut VlcInputDecoder,
    overlay_id: usize,
) -> VlcResult<()> {
    dec.del_vout_overlay(overlay_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingCallbacks {
        events: Arc<Mutex<Vec<String>>>,
    }

    impl VlcInputDecoderCallbacks for RecordingCallbacks {
        fn on_output_paused(&mut self, decoder_id: u64, paused: bool, pause_date: VlcTick) {
            self.events
                .lock()
                .unwrap()
                .push(format!("paused:{decoder_id}:{paused}:{pause_date}"));
        }

        fn frame_next_status(&mut self, decoder_id: u64, status: i32) {
            self.events
                .lock()
                .unwrap()
                .push(format!("next:{decoder_id}:{status}"));
        }

        fn frame_next_need_data(&mut self, decoder_id: u64, need_data: bool) {
            self.events
                .lock()
                .unwrap()
                .push(format!("need_data:{decoder_id}:{need_data}"));
        }
    }

    fn video_cfg() -> VlcInputDecoderCfg {
        VlcInputDecoderCfg {
            fmt: EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
            str_id: Some("video/0".into()),
            hw_dec: true,
            ..Default::default()
        }
    }

    #[test]
    fn fifo_wait_and_fade_out_state_machine() {
        let mut dec = vlc_input_decoder_new(VlcObjectHandle(1), video_cfg(), None).unwrap();
        assert!(vlc_input_decoder_is_empty(&dec));
        assert_eq!(vlc_input_decoder_get_fifo_size(&dec), 0);

        vlc_input_decoder_start_wait(&mut dec);
        assert_eq!(dec.wait_state(), DecoderWaitState::Waiting);
        assert_eq!(vlc_input_decoder_wait(&dec), Err(VlcError::Timeout));

        let status = vlc_input_decoder_decode_with_status(
            &mut dec,
            Some(VlcFrame::new(vec![1, 2, 3, 4])),
            true,
        )
        .unwrap();
        assert!(!status.format.changed);
        assert_eq!(dec.wait_state(), DecoderWaitState::Ready);
        assert_eq!(vlc_input_decoder_wait(&dec), Ok(()));
        assert!(!vlc_input_decoder_is_empty(&dec));
        assert_eq!(vlc_input_decoder_get_fifo_size(&dec), 4);

        assert!(dec.pop_frame().is_some());
        assert!(vlc_input_decoder_is_empty(&dec));

        vlc_input_decoder_fade_out(&mut dec, vlc_tick_from_ms(200));
        assert!(!vlc_input_decoder_is_empty(&dec));
        dec.flush();
        assert!(vlc_input_decoder_is_empty(&dec));
        vlc_input_decoder_stop_wait(&mut dec);
        assert_eq!(dec.wait_state(), DecoderWaitState::Idle);
    }

    #[test]
    fn pause_rate_and_frame_stepping_callbacks() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let cb = RecordingCallbacks {
            events: Arc::clone(&events),
        };
        let mut dec =
            vlc_input_decoder_new(VlcObjectHandle(7), video_cfg(), Some(Box::new(cb))).unwrap();

        vlc_input_decoder_change_pause(&mut dec, true, vlc_tick_from_sec(10));
        assert!(dec.is_paused());
        assert_eq!(dec.pause_date(), vlc_tick_from_sec(10));

        vlc_input_decoder_change_rate(&mut dec, 1.5);
        assert_eq!(dec.rate(), 1.5);
        vlc_input_decoder_change_rate(&mut dec, -2.0);
        assert_eq!(dec.rate(), 1.5);

        vlc_input_decoder_frame_next(&mut dec);
        assert_eq!(dec.frame_step_mode(), FrameStepMode::Next);
        vlc_input_decoder_stop_frame_next(&mut dec);
        assert_eq!(dec.frame_step_mode(), FrameStepMode::Normal);

        let recorded = events.lock().unwrap();
        assert_eq!(
            recorded.as_slice(),
            &[
                format!("paused:1:true:{}", vlc_tick_from_sec(10)),
                "need_data:1:true".to_string(),
                "next:1:0".to_string(),
            ]
        );
    }

    #[test]
    fn format_change_and_subdec_status_clean() {
        let mut dec = vlc_input_decoder_new(VlcObjectHandle(2), video_cfg(), None).unwrap();
        let sub_cfg = VlcInputDecoderCfg {
            fmt: EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt")),
            cc_decoder: 1,
            ..Default::default()
        };
        let sub = vlc_input_decoder_create_sub_dec(&mut dec, sub_cfg, None).unwrap();
        assert_eq!(sub.config().fmt.cat, EsCategory::Spu);

        let mut new_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"hevc"));
        new_fmt.bitrate = 8_000_000;
        let mut meta = VlcMeta::new();
        meta.set("Title", "Sample Stream");
        dec.update_format(new_fmt, Some(meta));

        let mut status = vlc_input_decoder_decode_with_status(&mut dec, None, false).unwrap();
        assert!(status.format.changed);
        assert_eq!(status.format.fmt.codec, VlcFourcc::from_bytes(*b"hevc"));
        assert_eq!(
            status.format.meta.as_ref().and_then(|m| m.get("Title")),
            Some("Sample Stream")
        );
        assert_eq!(status.subdec_desc.fmt_count(), 1);

        vlc_subdec_desc_clean(&mut status.subdec_desc);
        assert_eq!(status.subdec_desc.fmt_count(), 0);

        let second = vlc_input_decoder_decode_with_status(&mut dec, None, false).unwrap();
        assert!(!second.format.changed);
        assert_eq!(second.subdec_desc.fmt_count(), 0);
    }

    #[test]
    fn vbi_and_vout_overlays_and_mouse_events() {
        let spu_cfg = VlcInputDecoderCfg {
            fmt: EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"telx")),
            ..Default::default()
        };
        let mut dec = vlc_input_decoder_new(VlcObjectHandle(3), spu_cfg, None).unwrap();

        assert_eq!(vlc_input_decoder_get_vbi_page(&dec), Ok((100, false)));
        vlc_input_decoder_set_vbi_page(&mut dec, 888).unwrap();
        vlc_input_decoder_set_vbi_opaque(&mut dec, true).unwrap();
        assert_eq!(vlc_input_decoder_get_vbi_page(&dec), Ok((888, true)));
        assert!(vlc_input_decoder_set_vbi_page(&mut dec, 999).is_err());

        let overlay_id = vlc_input_decoder_add_vout_overlay(
            &mut dec,
            Subpicture {
                subtitle: true,
                text: Some("Caption".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            dec.get_vout_overlay(overlay_id)
                .and_then(|s| s.text.as_deref()),
            Some("Caption")
        );
        vlc_input_decoder_del_vout_overlay(&mut dec, overlay_id).unwrap();
        assert!(vlc_input_decoder_del_vout_overlay(&mut dec, overlay_id).is_err());

        let last_pos = Arc::new(Mutex::new((0, 0)));
        let last_pos_clone = Arc::clone(&last_pos);
        vlc_input_decoder_set_vout_mouse_event(
            &mut dec,
            Some(Box::new(move |_old, new_state| {
                *last_pos_clone.lock().unwrap() = (new_state.x, new_state.y);
            })),
        );
        let state = VlcMouseState {
            x: 320,
            y: 240,
            pressed: 1,
            double_clicked: false,
        };
        dec.dispatch_mouse_event(None, &state);
        assert_eq!(*last_pos.lock().unwrap(), (320, 240));
    }
}
