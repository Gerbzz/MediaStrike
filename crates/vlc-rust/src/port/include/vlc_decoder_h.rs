//! Pure-Rust port of `videolan/vlc` header `include/vlc_decoder.h`.
//!
//! Upstream provenance:
//! - Source file: `include/vlc_decoder.h` (VLC decoder & input resource API)
//! - Copyright (C) 1999-2015 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default high-water FIFO depth for an input decoder instance.
pub const VLC_INPUT_DECODER_DEFAULT_FIFO_CAPACITY: usize = 1024;

/// Default pacing watermark above which `do_pace = true` records pacing pressure.
pub const VLC_INPUT_DECODER_PACE_WATERMARK: usize = 64;

/// Lightweight object descriptor mirroring opaque `vlc_object_t` references
/// used in `include/vlc_decoder.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct vlc_object_t {
    pub id: u64,
    pub name: String,
    pub object_type: String,
}

impl Default for vlc_object_t {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::from("vlc_object"),
            object_type: String::from("generic"),
        }
    }
}

impl vlc_object_t {
    pub fn new(id: u64, name: impl Into<String>, object_type: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            object_type: object_type.into(),
        }
    }
}

/// Idiomatic Rust alias for [`vlc_object_t`].
pub type VlcObject = vlc_object_t;

/// Elementary stream format descriptor mirroring `const es_format_t *`
/// passed to `vlc_input_decoder_Create`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct es_format_t {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub extra: Vec<u8>,
}

impl Default for es_format_t {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            id: -1,
            bitrate: 0,
            language: None,
            extra: Vec::new(),
        }
    }
}

impl es_format_t {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

/// Idiomatic Rust alias for [`es_format_t`].
pub type EsFormat = es_format_t;

/// Clock reference descriptor mirroring `struct vlc_clock_t` in `include/vlc_decoder.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct vlc_clock_t {
    pub id: u64,
    pub name: String,
    pub rate: f64,
    pub offset: VlcTick,
}

impl Default for vlc_clock_t {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::from("main_clock"),
            rate: 1.0,
            offset: 0,
        }
    }
}

impl vlc_clock_t {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Idiomatic Rust alias for [`vlc_clock_t`].
pub type VlcClock = vlc_clock_t;

/// SPU highlight region and palette (`vlc_spu_highlight_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlc_spu_highlight_t {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: Vec<[u8; 4]>,
}

impl vlc_spu_highlight_t {
    pub fn new(x_start: i32, x_end: i32, y_start: i32, y_end: i32) -> Self {
        Self {
            x_start,
            x_end,
            y_start,
            y_end,
            palette: Vec::new(),
        }
    }

    /// Validates that the highlight coordinates form a non-negative, non-inverted box.
    pub fn is_valid(&self) -> bool {
        self.x_start >= 0
            && self.y_start >= 0
            && self.x_start <= self.x_end
            && self.y_start <= self.y_end
    }
}

/// Idiomatic Rust alias for [`vlc_spu_highlight_t`].
pub type VlcSpuHighlight = vlc_spu_highlight_t;

/// Lifecycle state of a [`vlc_input_decoder_t`] instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DecoderState {
    #[default]
    Idle,
    Decoding,
    Draining,
    Drained,
    Flushed,
    Closed,
}

/// Shared input resource handler (`input_resource_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct input_resource_t {
    pub parent_id: Option<u64>,
    pub parent_name: String,
    pub active_decoders: usize,
    pub total_decoders_created: u64,
    pub vout_held: bool,
    pub aout_held: bool,
    pub released: bool,
}

impl Default for input_resource_t {
    fn default() -> Self {
        Self {
            parent_id: None,
            parent_name: String::from("root"),
            active_decoders: 0,
            total_decoders_created: 0,
            vout_held: false,
            aout_held: false,
            released: false,
        }
    }
}

impl input_resource_t {
    pub fn new(parent: Option<&vlc_object_t>) -> Self {
        match parent {
            Some(obj) => Self {
                parent_id: Some(obj.id),
                parent_name: obj.name.clone(),
                ..Self::default()
            },
            None => Self::default(),
        }
    }

    fn attach_decoder(&mut self, cat: EsCategory) -> VlcResult<()> {
        if self.released {
            return Err(VlcError::InvalidArg(
                "input_resource_t has already been released".to_owned(),
            ));
        }
        self.active_decoders = self.active_decoders.saturating_add(1);
        self.total_decoders_created = self.total_decoders_created.saturating_add(1);
        match cat {
            EsCategory::Video => self.vout_held = true,
            EsCategory::Audio => self.aout_held = true,
            EsCategory::Unknown | EsCategory::Spu | EsCategory::Data => {}
        }
        Ok(())
    }

    fn detach_decoder(&mut self) {
        self.active_decoders = self.active_decoders.saturating_sub(1);
        if self.active_decoders == 0 {
            self.vout_held = false;
            self.aout_held = false;
        }
    }
}

/// Idiomatic Rust alias for [`input_resource_t`].
pub type InputResource = input_resource_t;

/// Thread-safe handle to a shared [`input_resource_t`].
pub type InputResourceHandle = Arc<Mutex<input_resource_t>>;

#[derive(Debug)]
struct DecoderInner {
    state: DecoderState,
    fifo: VecDeque<VlcFrame>,
    fifo_capacity: usize,
    delay: VlcTick,
    spu_highlight: Option<vlc_spu_highlight_t>,
    needs_drain_or_flush: bool,
    frames_submitted: u64,
    frames_decoded: u64,
    frames_flushed: u64,
    paced_events: u64,
    resource_attached: bool,
}

/// Input decoder thread/FIFO controller (`vlc_input_decoder_t`).
#[derive(Debug)]
pub struct vlc_input_decoder_t {
    pub parent_id: Option<u64>,
    pub es_id: String,
    pub fmt: es_format_t,
    pub clock: Option<vlc_clock_t>,
    resource: Option<InputResourceHandle>,
    inner: Mutex<DecoderInner>,
}

/// Idiomatic Rust alias for [`vlc_input_decoder_t`].
pub type VlcInputDecoder = vlc_input_decoder_t;

impl vlc_input_decoder_t {
    /// Creates a new decoder instance for the given elementary stream format and ID.
    pub fn create(
        parent: Option<&vlc_object_t>,
        fmt: &es_format_t,
        es_id: &str,
        clock: Option<vlc_clock_t>,
        resource: Option<InputResourceHandle>,
    ) -> VlcResult<Self> {
        let mut resource_attached = false;
        if let Some(res_handle) = &resource {
            let mut res = res_handle.lock().map_err(|_| {
                VlcError::Generic("input_resource_t mutex poisoned".to_owned())
            })?;
            res.attach_decoder(fmt.cat)?;
            resource_attached = true;
        }

        Ok(Self {
            parent_id: parent.map(|p| p.id),
            es_id: es_id.to_owned(),
            fmt: fmt.clone(),
            clock,
            resource,
            inner: Mutex::new(DecoderInner {
                state: DecoderState::Idle,
                fifo: VecDeque::new(),
                fifo_capacity: VLC_INPUT_DECODER_DEFAULT_FIFO_CAPACITY,
                delay: 0,
                spu_highlight: None,
                needs_drain_or_flush: false,
                frames_submitted: 0,
                frames_decoded: 0,
                frames_flushed: 0,
                paced_events: 0,
                resource_attached,
            }),
        })
    }

    /// Puts a [`VlcFrame`] into the decoder's FIFO.
    pub fn decode(&self, frame: VlcFrame, do_pace: bool) -> VlcResult<()> {
        let mut inner = self.inner.lock().map_err(|_| {
            VlcError::Generic("decoder mutex poisoned".to_owned())
        })?;

        if inner.state == DecoderState::Closed {
            return Err(VlcError::InvalidArg(
                "cannot decode on a closed vlc_input_decoder_t".to_owned(),
            ));
        }

        if inner.fifo.len() >= inner.fifo_capacity {
            if do_pace {
                inner.paced_events = inner.paced_events.saturating_add(1);
            }
            return Err(VlcError::Timeout);
        }

        if do_pace && inner.fifo.len() >= VLC_INPUT_DECODER_PACE_WATERMARK {
            inner.paced_events = inner.paced_events.saturating_add(1);
        }

        inner.fifo.push_back(frame);
        inner.state = DecoderState::Decoding;
        inner.needs_drain_or_flush = true;
        inner.frames_submitted = inner.frames_submitted.saturating_add(1);
        Ok(())
    }

    /// Signals that no further frames will arrive and requests draining all pending buffers.
    pub fn drain(&self) -> VlcResult<()> {
        let mut inner = self.inner.lock().map_err(|_| {
            VlcError::Generic("decoder mutex poisoned".to_owned())
        })?;

        if inner.state == DecoderState::Closed {
            return Err(VlcError::InvalidArg(
                "cannot drain a closed vlc_input_decoder_t".to_owned(),
            ));
        }

        inner.needs_drain_or_flush = false;
        if inner.fifo.is_empty() {
            inner.state = DecoderState::Drained;
        } else {
            inner.state = DecoderState::Draining;
        }
        Ok(())
    }

    /// Returns `true` when the decoder has finished draining all pending buffers.
    pub fn is_drained(&self) -> bool {
        match self.inner.lock() {
            Ok(inner) => inner.state == DecoderState::Drained,
            Err(_) => false,
        }
    }

    /// Immediately discards all pending frames in the FIFO.
    pub fn flush(&self) -> VlcResult<()> {
        let mut inner = self.inner.lock().map_err(|_| {
            VlcError::Generic("decoder mutex poisoned".to_owned())
        })?;

        if inner.state == DecoderState::Closed {
            return Err(VlcError::InvalidArg(
                "cannot flush a closed vlc_input_decoder_t".to_owned(),
            ));
        }

        let discarded = inner.fifo.len() as u64;
        inner.fifo.clear();
        inner.frames_flushed = inner.frames_flushed.saturating_add(discarded);
        inner.needs_drain_or_flush = false;
        inner.state = DecoderState::Flushed;
        Ok(())
    }

    /// Sets or clears the SPU highlight region (only valid for `EsCategory::Spu` decoders).
    pub fn set_spu_highlight(&self, highlight: Option<&vlc_spu_highlight_t>) -> VlcResult<()> {
        if self.fmt.cat != EsCategory::Spu {
            return Err(VlcError::Unsupported(
                "vlc_input_decoder_SetSpuHighlight is only valid for SPU decoders".to_owned(),
            ));
        }

        if let Some(hl) = highlight {
            if !hl.is_valid() {
                return Err(VlcError::InvalidArg(
                    "invalid SPU highlight coordinates".to_owned(),
                ));
            }
        }

        let mut inner = self.inner.lock().map_err(|_| {
            VlcError::Generic("decoder mutex poisoned".to_owned())
        })?;

        if inner.state == DecoderState::Closed {
            return Err(VlcError::InvalidArg(
                "cannot set SPU highlight on a closed decoder".to_owned(),
            ));
        }

        inner.spu_highlight = highlight.cloned();
        Ok(())
    }

    /// Updates the decoder playback delay in microsecond VLC ticks.
    pub fn change_delay(&self, delay: VlcTick) -> VlcResult<()> {
        let mut inner = self.inner.lock().map_err(|_| {
            VlcError::Generic("decoder mutex poisoned".to_owned())
        })?;

        if inner.state == DecoderState::Closed {
            return Err(VlcError::InvalidArg(
                "cannot change delay on a closed decoder".to_owned(),
            ));
        }

        inner.delay = delay;
        Ok(())
    }

    /// Pops and consumes one pending frame from the FIFO, advancing draining if active.
    pub fn step_decode(&self) -> Option<VlcFrame> {
        let mut inner = self.inner.lock().ok()?;
        let frame = inner.fifo.pop_front()?;
        inner.frames_decoded = inner.frames_decoded.saturating_add(1);
        if inner.state == DecoderState::Draining && inner.fifo.is_empty() {
            inner.state = DecoderState::Drained;
        }
        Some(frame)
    }

    /// Drains all currently queued frames from the FIFO in order and marks the decoder drained.
    pub fn drain_all(&self) -> VlcResult<Vec<VlcFrame>> {
        self.drain()?;
        let mut out = Vec::new();
        while let Some(frame) = self.step_decode() {
            out.push(frame);
        }
        Ok(out)
    }

    /// Returns the number of frames currently queued in the decoder FIFO.
    pub fn pending_frames(&self) -> usize {
        self.inner.lock().map(|i| i.fifo.len()).unwrap_or(0)
    }

    /// Returns the current [`DecoderState`].
    pub fn state(&self) -> DecoderState {
        self.inner
            .lock()
            .map(|i| i.state)
            .unwrap_or(DecoderState::Closed)
    }

    /// Returns the configured delay in VLC ticks.
    pub fn delay(&self) -> VlcTick {
        self.inner.lock().map(|i| i.delay).unwrap_or(0)
    }

    /// Returns the currently active SPU highlight, if any.
    pub fn spu_highlight(&self) -> Option<vlc_spu_highlight_t> {
        self.inner
            .lock()
            .ok()
            .and_then(|i| i.spu_highlight.clone())
    }

    /// Returns `(frames_submitted, frames_decoded, frames_flushed, paced_events)`.
    pub fn stats(&self) -> (u64, u64, u64, u64) {
        self.inner
            .lock()
            .map(|i| {
                (
                    i.frames_submitted,
                    i.frames_decoded,
                    i.frames_flushed,
                    i.paced_events,
                )
            })
            .unwrap_or((0, 0, 0, 0))
    }

    fn detach_resource(&self, inner: &mut DecoderInner) {
        if inner.resource_attached {
            if let Some(res_handle) = &self.resource {
                if let Ok(mut res) = res_handle.lock() {
                    res.detach_decoder();
                }
            }
            inner.resource_attached = false;
        }
    }

    /// Closes and destroys the decoder instance.
    ///
    /// Mirrors the upstream contract: the decoder must have been drained or flushed
    /// after any previous call to `vlc_input_decoder_Decode()` before deletion.
    pub fn delete(self) -> VlcResult<()> {
        let mut inner = self.inner.lock().map_err(|_| {
            VlcError::Generic("decoder mutex poisoned".to_owned())
        })?;

        if inner.needs_drain_or_flush {
            inner.state = DecoderState::Closed;
            self.detach_resource(&mut inner);
            return Err(VlcError::InvalidArg(
                "vlc_input_decoder_Delete called after Decode without Drain or Flush".to_owned(),
            ));
        }

        inner.fifo.clear();
        inner.state = DecoderState::Closed;
        self.detach_resource(&mut inner);
        Ok(())
    }
}

impl Drop for vlc_input_decoder_t {
    fn drop(&mut self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.state = DecoderState::Closed;
            self.detach_resource(&mut inner);
        }
    }
}

/// Spawns an input decoder instance (`vlc_input_decoder_Create`).
pub fn vlc_input_decoder_Create(
    parent: Option<&vlc_object_t>,
    fmt: &es_format_t,
    es_id: &str,
    clock: Option<vlc_clock_t>,
    resource: Option<InputResourceHandle>,
) -> VlcResult<vlc_input_decoder_t> {
    vlc_input_decoder_t::create(parent, fmt, es_id, clock, resource)
}

/// Closes and deletes an existing [`vlc_input_decoder_t`] (`vlc_input_decoder_Delete`).
pub fn vlc_input_decoder_Delete(decoder: vlc_input_decoder_t) -> VlcResult<()> {
    decoder.delete()
}

/// Puts a frame into the decoder's FIFO (`vlc_input_decoder_Decode`).
pub fn vlc_input_decoder_Decode(
    p_dec: &vlc_input_decoder_t,
    frame: VlcFrame,
    do_pace: bool,
) -> VlcResult<()> {
    p_dec.decode(frame, do_pace)
}

/// Signals that no further frames will be submitted and requests draining (`vlc_input_decoder_Drain`).
pub fn vlc_input_decoder_Drain(p_dec: &vlc_input_decoder_t) -> VlcResult<()> {
    p_dec.drain()
}

/// Returns `true` when the decoder has finished draining (`vlc_input_decoder_IsDrained`).
pub fn vlc_input_decoder_IsDrained(p_dec: &vlc_input_decoder_t) -> bool {
    p_dec.is_drained()
}

/// Discards all pending frames in the decoder's FIFO (`vlc_input_decoder_Flush`).
pub fn vlc_input_decoder_Flush(p_dec: &vlc_input_decoder_t) -> VlcResult<()> {
    p_dec.flush()
}

/// Sets or clears the SPU highlight region (`vlc_input_decoder_SetSpuHighlight`).
pub fn vlc_input_decoder_SetSpuHighlight(
    p_dec: &vlc_input_decoder_t,
    highlight: Option<&vlc_spu_highlight_t>,
) -> VlcResult<()> {
    p_dec.set_spu_highlight(highlight)
}

/// Changes the decoder output delay (`vlc_input_decoder_ChangeDelay`).
pub fn vlc_input_decoder_ChangeDelay(
    p_dec: &vlc_input_decoder_t,
    i_delay: VlcTick,
) -> VlcResult<()> {
    p_dec.change_delay(i_delay)
}

/// Creates a new empty input resource handler (`input_resource_New`).
pub fn input_resource_New(parent: Option<&vlc_object_t>) -> InputResourceHandle {
    Arc::new(Mutex::new(input_resource_t::new(parent)))
}

/// Releases an input resource handler (`input_resource_Release`).
pub fn input_resource_Release(resource: InputResourceHandle) -> VlcResult<()> {
    let mut res = resource.lock().map_err(|_| {
        VlcError::Generic("input_resource_t mutex poisoned".to_owned())
    })?;

    if res.released {
        return Err(VlcError::InvalidArg(
            "input_resource_t was already released".to_owned(),
        ));
    }
    if res.active_decoders > 0 {
        return Err(VlcError::Generic(format!(
            "cannot release input_resource_t with {} active decoder(s)",
            res.active_decoders
        )));
    }

    res.released = true;
    res.vout_held = false;
    res.aout_held = false;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_decode_drain_and_delete_lifecycle() {
        let obj = vlc_object_t::new(1, "input_thread", "input");
        let resource = input_resource_New(Some(&obj));
        let fmt = es_format_t::new(EsCategory::Video, VlcFourcc::from_bytes(*b"H264"));
        let clock = vlc_clock_t::new(7, "video_clock");

        let dec = vlc_input_decoder_Create(
            Some(&obj),
            &fmt,
            "video/0",
            Some(clock),
            Some(Arc::clone(&resource)),
        )
        .expect("decoder should be created");

        {
            let guard = resource.lock().unwrap();
            assert_eq!(guard.active_decoders, 1);
            assert!(guard.vout_held);
        }

        let mut f1 = VlcFrame::new(vec![0, 0, 1, 0x65]);
        f1.pts = vlc_tick_from_ms(10);
        let mut f2 = VlcFrame::new(vec![0, 0, 1, 0x41]);
        f2.pts = vlc_tick_from_ms(43);

        vlc_input_decoder_Decode(&dec, f1, true).unwrap();
        vlc_input_decoder_Decode(&dec, f2, false).unwrap();
        assert_eq!(dec.pending_frames(), 2);
        assert_eq!(dec.state(), DecoderState::Decoding);

        vlc_input_decoder_Drain(&dec).unwrap();
        assert_eq!(dec.state(), DecoderState::Draining);
        assert!(!vlc_input_decoder_IsDrained(&dec));

        let popped1 = dec.step_decode().unwrap();
        assert_eq!(popped1.pts, vlc_tick_from_ms(10));
        assert!(!vlc_input_decoder_IsDrained(&dec));

        let popped2 = dec.step_decode().unwrap();
        assert_eq!(popped2.pts, vlc_tick_from_ms(43));
        assert!(vlc_input_decoder_IsDrained(&dec));
        assert_eq!(dec.stats(), (2, 2, 0, 0));

        vlc_input_decoder_Delete(dec).expect("drained decoder deletes cleanly");
        input_resource_Release(resource).expect("resource releases after decoder deletion");
    }

    #[test]
    fn decoder_flush_and_delete_contract_enforcement() {
        let fmt = es_format_t::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));

        // Flushing discards queued frames and satisfies the delete contract.
        let dec = vlc_input_decoder_Create(None, &fmt, "audio/0", None, None).unwrap();
        vlc_input_decoder_Decode(&dec, VlcFrame::new(vec![0xFF, 0xF1]), false).unwrap();
        vlc_input_decoder_Flush(&dec).unwrap();
        assert_eq!(dec.pending_frames(), 0);
        assert_eq!(dec.state(), DecoderState::Flushed);
        assert_eq!(dec.stats(), (1, 0, 1, 0));
        vlc_input_decoder_Delete(dec).unwrap();

        // Deleting after Decode without Drain or Flush reports an error.
        let unclosed = vlc_input_decoder_Create(None, &fmt, "audio/1", None, None).unwrap();
        vlc_input_decoder_Decode(&unclosed, VlcFrame::new(vec![1, 2, 3]), false).unwrap();
        let err = vlc_input_decoder_Delete(unclosed).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn spu_highlight_and_delay_controls() {
        let spu_fmt = es_format_t::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu "));
        let spu_dec = vlc_input_decoder_Create(None, &spu_fmt, "spu/0", None, None).unwrap();

        let mut hl = vlc_spu_highlight_t::new(100, 320, 40, 96);
        hl.palette.push([255, 255, 0, 200]);
        vlc_input_decoder_SetSpuHighlight(&spu_dec, Some(&hl)).unwrap();
        assert_eq!(spu_dec.spu_highlight(), Some(hl));

        let invalid_hl = vlc_spu_highlight_t::new(200, 100, 10, 20);
        assert!(matches!(
            vlc_input_decoder_SetSpuHighlight(&spu_dec, Some(&invalid_hl)),
            Err(VlcError::InvalidArg(_))
        ));

        vlc_input_decoder_SetSpuHighlight(&spu_dec, None).unwrap();
        assert_eq!(spu_dec.spu_highlight(), None);

        let delay = vlc_tick_from_ms(-125);
        vlc_input_decoder_ChangeDelay(&spu_dec, delay).unwrap();
        assert_eq!(spu_dec.delay(), -125_000);

        // Non-SPU decoder rejects SPU highlight updates.
        let vid_fmt = es_format_t::new(EsCategory::Video, VlcFourcc::from_bytes(*b"av01"));
        let vid_dec = vlc_input_decoder_Create(None, &vid_fmt, "video/0", None, None).unwrap();
        assert!(matches!(
            vlc_input_decoder_SetSpuHighlight(&vid_dec, None),
            Err(VlcError::Unsupported(_))
        ));

        vlc_input_decoder_Delete(spu_dec).unwrap();
        vlc_input_decoder_Delete(vid_dec).unwrap();
    }

    #[test]
    fn resource_rejects_early_release_and_tracks_multiple_decoders() {
        let resource = input_resource_New(None);
        let fmt_a = es_format_t::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"opus"));
        let fmt_v = es_format_t::new(EsCategory::Video, VlcFourcc::from_bytes(*b"HEVC"));

        let dec_a =
            vlc_input_decoder_Create(None, &fmt_a, "audio/0", None, Some(Arc::clone(&resource)))
                .unwrap();
        let dec_v =
            vlc_input_decoder_Create(None, &fmt_v, "video/0", None, Some(Arc::clone(&resource)))
                .unwrap();

        {
            let guard = resource.lock().unwrap();
            assert_eq!(guard.active_decoders, 2);
            assert_eq!(guard.total_decoders_created, 2);
            assert!(guard.aout_held && guard.vout_held);
        }

        assert!(input_resource_Release(Arc::clone(&resource)).is_err());

        vlc_input_decoder_Drain(&dec_a).unwrap();
        assert!(vlc_input_decoder_IsDrained(&dec_a));
        vlc_input_decoder_Delete(dec_a).unwrap();

        vlc_input_decoder_Drain(&dec_v).unwrap();
        vlc_input_decoder_Delete(dec_v).unwrap();

        input_resource_Release(Arc::clone(&resource)).unwrap();
        assert!(resource.lock().unwrap().released);
        assert!(matches!(
            vlc_input_decoder_Create(None, &fmt_a, "audio/1", None, Some(resource)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
