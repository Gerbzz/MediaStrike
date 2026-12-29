//! Pure-Rust port of `videolan/vlc` `include/vlc_codec.h`.
//!
//! Upstream provenance: `videolan/vlc` (`include/vlc_codec.h`), originally
//! Copyright (C) 1999-2003 VLC authors and VideoLAN, licensed under
//! GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).
//!
//! Defines the decoder, packetizer, encoder, and hardware decoder-device
//! interfaces, status codes, owner callback traits, and lifecycle helpers.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Decoder return status constants (from `struct decoder_t` union)
// ---------------------------------------------------------------------------

/// `VLCDEC_SUCCESS` (`VLC_SUCCESS`): `pf_decode` may be called again.
pub const VLCDEC_SUCCESS: i32 = 0;
/// `VLCDEC_ECRITICAL` (`VLC_EGENERIC`): critical error; `pf_decode` won't be called again.
pub const VLCDEC_ECRITICAL: i32 = -1;
/// `VLCDEC_RELOAD`: request that the decoder module be reloaded without releasing the input frame.
pub const VLCDEC_RELOAD: i32 = -100;

/// Typed representation of decoder `pf_decode` return statuses.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DecoderStatus {
    #[default]
    Success,
    CriticalError,
    Reload,
}

impl DecoderStatus {
    pub const fn to_code(self) -> i32 {
        match self {
            Self::Success => VLCDEC_SUCCESS,
            Self::CriticalError => VLCDEC_ECRITICAL,
            Self::Reload => VLCDEC_RELOAD,
        }
    }

    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            VLCDEC_SUCCESS => Some(Self::Success),
            VLCDEC_ECRITICAL => Some(Self::CriticalError),
            VLCDEC_RELOAD => Some(Self::Reload),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Self-contained supporting media / object types mirrored from sibling headers
// ---------------------------------------------------------------------------

/// Minimal `vlc_object_t` metadata representation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObject {
    pub name: String,
    pub warnings: Vec<String>,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            warnings: Vec::new(),
        }
    }

    /// Mirrors `msg_Warn(...)` diagnostic recording.
    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }
}

/// Minimal `module_t` descriptor for loaded decoder/packetizer/encoder modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecModule {
    pub name: String,
    pub capability: String,
    pub score: i32,
}

impl CodecModule {
    pub fn new(name: impl Into<String>, capability: impl Into<String>, score: i32) -> Self {
        Self {
            name: name.into(),
            capability: capability.into(),
            score,
        }
    }
}

/// Video format properties (`video_format_t`) embedded in `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
}

/// Audio format properties (`audio_format_t`) embedded in `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bitspersample: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl AudioFormat {
    /// Computes byte size for `nb_samples` PCM samples, if parameters are valid.
    pub fn byte_size_for_samples(&self, nb_samples: u32) -> VlcResult<usize> {
        if self.channels == 0 {
            return Err(VlcError::InvalidArg("audio format has zero channels".into()));
        }
        let sample_bytes = if self.bitspersample >= 8 {
            usize::from(self.bitspersample / 8)
        } else if self.bytes_per_frame > 0 && self.frame_length > 0 {
            let per_frame = usize::try_from(self.bytes_per_frame)
                .map_err(|_| VlcError::InvalidArg("bytes_per_frame overflow".into()))?;
            let frame_len = usize::try_from(self.frame_length)
                .map_err(|_| VlcError::InvalidArg("frame_length overflow".into()))?;
            let samples = usize::try_from(nb_samples)
                .map_err(|_| VlcError::InvalidArg("nb_samples overflow".into()))?;
            return samples
                .checked_mul(per_frame)
                .and_then(|v| v.checked_div(frame_len))
                .ok_or_else(|| VlcError::InvalidArg("audio buffer size overflow".into()));
        } else {
            return Err(VlcError::InvalidArg(
                "audio format missing bitspersample or frame geometry".into(),
            ));
        };

        let samples = usize::try_from(nb_samples)
            .map_err(|_| VlcError::InvalidArg("nb_samples overflow".into()))?;
        let ch = usize::from(self.channels);
        samples
            .checked_mul(ch)
            .and_then(|v| v.checked_mul(sample_bytes))
            .ok_or_else(|| VlcError::InvalidArg("audio buffer size overflow".into()))
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            id: -1,
            profile: -1,
            level: -1,
            ..Self::default()
        }
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u8,
    pub planes: Vec<Vec<u8>>,
    pub has_chained_pics: bool,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_progressive: true,
            b_top_field_first: true,
            i_nb_fields: 2,
            planes: Vec::new(),
            has_chained_pics: false,
        }
    }

    /// Mirrors `picture_HasChainedPics(p_pic)`.
    pub fn has_chained_pics(&self) -> bool {
        self.has_chained_pics
    }
}

/// Subpicture updater descriptor (`subpicture_updater_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubpictureUpdater {
    pub id: String,
}

/// Subtitle / OSD subpicture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
    pub b_fade: bool,
    pub b_subtitle: bool,
    pub i_original_picture_width: u32,
    pub i_original_picture_height: u32,
    pub payload: Vec<u8>,
    pub updater: Option<SubpictureUpdater>,
    pub has_next: bool,
}

impl Subpicture {
    pub fn new(updater: Option<SubpictureUpdater>) -> Self {
        Self {
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemer: false,
            b_fade: false,
            b_subtitle: false,
            i_original_picture_width: 0,
            i_original_picture_height: 0,
            payload: Vec::new(),
            updater,
            has_next: false,
        }
    }
}

/// Input stream attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Native window descriptor (`vlc_window_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcWindow {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

/// Video hardware context (`vlc_video_context`).
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    pub device: VlcDecoderDevice,
    pub private_tag: String,
}

/// Key-value encoder option chain (`config_chain_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigChain {
    pub entries: Vec<(String, Option<String>)>,
}

impl ConfigChain {
    pub fn push(&mut self, name: impl Into<String>, value: Option<impl Into<String>>) {
        self.entries.push((name.into(), value.map(Into::into)));
    }

    pub fn get(&self, name: &str) -> Option<Option<&str>> {
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_deref())
    }
}

// ---------------------------------------------------------------------------
// Closed caption descriptor (`decoder_cc_desc_t`)
// ---------------------------------------------------------------------------

/// Struct for packetizer `get_cc` polling / decoder `queue_cc`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DecoderCcDesc {
    /// CEA-608 channels bitmap.
    pub i_608_channels: u8,
    /// CEA-708 channels bitmap.
    pub i_708_channels: u64,
    /// Reorder depth: `-1` for no reorder, `0` for old P/B flag based.
    pub i_reorder_depth: i32,
}

impl Default for DecoderCcDesc {
    fn default() -> Self {
        Self {
            i_608_channels: 0,
            i_708_channels: 0,
            i_reorder_depth: -1,
        }
    }
}

impl DecoderCcDesc {
    pub const fn new(i_608_channels: u8, i_708_channels: u64, i_reorder_depth: i32) -> Self {
        Self {
            i_608_channels,
            i_708_channels,
            i_reorder_depth,
        }
    }

    pub const fn has_608_channel(self, channel: u8) -> bool {
        if channel >= 8 {
            false
        } else {
            (self.i_608_channels & (1u8 << channel)) != 0
        }
    }

    pub const fn has_708_channel(self, channel: u8) -> bool {
        if channel >= 64 {
            false
        } else {
            (self.i_708_channels & (1u64 << channel)) != 0
        }
    }
}

// ---------------------------------------------------------------------------
// Decoder hardware device (`vlc_decoder_device`)
// ---------------------------------------------------------------------------

/// Decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    VideoToolbox,
    AWindow,
    Nvdec,
    Mmal,
    GstDecode,
}

/// Operations table for a decoder device (`struct vlc_decoder_device_operations`).
pub trait VlcDecoderDeviceOperations: Send + Sync {
    fn close(&self, device: &VlcDecoderDeviceState);
}

/// Internal state of a `vlc_decoder_device`.
pub struct VlcDecoderDeviceState {
    pub obj: VlcObject,
    pub device_type: VlcDecoderDeviceType,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    pub opaque: Option<Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for VlcDecoderDeviceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDecoderDeviceState")
            .field("obj", &self.obj)
            .field("device_type", &self.device_type)
            .field("has_sys", &self.sys.is_some())
            .field("has_opaque", &self.opaque.is_some())
            .finish()
    }
}

struct VlcDecoderDeviceInner {
    state: Mutex<VlcDecoderDeviceState>,
    ops: Option<Box<dyn VlcDecoderDeviceOperations>>,
    refcount: AtomicUsize,
    closed: AtomicBool,
}

impl Drop for VlcDecoderDeviceInner {
    fn drop(&mut self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            if let Some(ops) = &self.ops {
                if let Ok(guard) = self.state.lock() {
                    ops.close(&guard);
                }
            }
        }
    }
}

/// Reference-counted decoder hardware context (`vlc_decoder_device`).
#[derive(Clone)]
pub struct VlcDecoderDevice {
    inner: Arc<VlcDecoderDeviceInner>,
}

impl fmt::Debug for VlcDecoderDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.inner.state.lock().ok();
        f.debug_struct("VlcDecoderDevice")
            .field("device_type", &state.as_ref().map(|s| s.device_type))
            .field("refcount", &self.inner.refcount.load(Ordering::Relaxed))
            .finish()
    }
}

/// "decoder device" module open entry point (`vlc_decoder_device_Open`).
pub type VlcDecoderDeviceOpen =
    fn(device: &mut VlcDecoderDeviceState, window: Option<&VlcWindow>) -> VlcResult<Option<Box<dyn VlcDecoderDeviceOperations>>>;

impl VlcDecoderDevice {
    /// Creates a decoder device directly with a known type and optional ops.
    pub fn new(
        obj: VlcObject,
        device_type: VlcDecoderDeviceType,
        ops: Option<Box<dyn VlcDecoderDeviceOperations>>,
    ) -> Self {
        Self {
            inner: Arc::new(VlcDecoderDeviceInner {
                state: Mutex::new(VlcDecoderDeviceState {
                    obj,
                    device_type,
                    sys: None,
                    opaque: None,
                }),
                ops,
                refcount: AtomicUsize::new(1),
                closed: AtomicBool::new(false),
            }),
        }
    }

    pub fn device_type(&self) -> Option<VlcDecoderDeviceType> {
        self.inner.state.lock().ok().map(|s| s.device_type)
    }

    pub fn with_state<R>(&self, f: impl FnOnce(&VlcDecoderDeviceState) -> R) -> Option<R> {
        self.inner.state.lock().ok().map(|guard| f(&guard))
    }

    pub fn with_state_mut<R>(&self, f: impl FnOnce(&mut VlcDecoderDeviceState) -> R) -> Option<R> {
        self.inner.state.lock().ok().map(|mut guard| f(&mut guard))
    }

    pub fn strong_count(&self) -> usize {
        self.inner.refcount.load(Ordering::Acquire)
    }
}

/// Create a decoder device from a window (`vlc_decoder_device_Create`).
pub fn vlc_decoder_device_create(
    parent: &VlcObject,
    window: Option<&VlcWindow>,
    open: VlcDecoderDeviceOpen,
) -> VlcResult<VlcDecoderDevice> {
    let mut state = VlcDecoderDeviceState {
        obj: VlcObject::new(format!("{}:decoder-device", parent.name)),
        device_type: VlcDecoderDeviceType::Vaapi,
        sys: None,
        opaque: None,
    };
    let ops = open(&mut state, window)?;
    Ok(VlcDecoderDevice {
        inner: Arc::new(VlcDecoderDeviceInner {
            state: Mutex::new(state),
            ops,
            refcount: AtomicUsize::new(1),
            closed: AtomicBool::new(false),
        }),
    })
}

/// Hold a decoder device (`vlc_decoder_device_Hold`).
pub fn vlc_decoder_device_hold(device: &VlcDecoderDevice) -> VlcDecoderDevice {
    device.inner.refcount.fetch_add(1, Ordering::Relaxed);
    device.clone()
}

/// Release a decoder device (`vlc_decoder_device_Release`).
///
/// When the last logical hold is released, invokes `ops.close` once.
pub fn vlc_decoder_device_release(device: VlcDecoderDevice) {
    if device.inner.refcount.fetch_sub(1, Ordering::AcqRel) == 1
        && !device.inner.closed.swap(true, Ordering::SeqCst)
    {
        if let Some(ops) = &device.inner.ops {
            if let Ok(guard) = device.inner.state.lock() {
                ops.close(&guard);
            }
        }
    }
    drop(device);
}

// ---------------------------------------------------------------------------
// Decoder owner callbacks (`struct decoder_owner_callbacks`)
// ---------------------------------------------------------------------------

/// Read-only view of decoder state passed to owner callbacks.
pub struct DecoderOwnerView<'a> {
    pub fmt_in: &'a EsFormat,
    pub fmt_out: &'a EsFormat,
    pub b_frame_drop_allowed: bool,
    pub i_extra_picture_buffers: i32,
}

/// Video decoder owner callbacks (`decoder_owner_callbacks.video`).
pub trait DecoderVideoCallbacks: Send {
    fn get_device(&mut self, _dec: &DecoderOwnerView<'_>) -> Option<VlcDecoderDevice> {
        None
    }

    fn format_update(
        &mut self,
        _dec: &DecoderOwnerView<'_>,
        _vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()>;

    fn buffer_new(&mut self, dec: &DecoderOwnerView<'_>) -> Option<Picture>;

    fn queue(&mut self, dec: &DecoderOwnerView<'_>, pic: Picture);

    fn queue_cc(
        &mut self,
        _dec: &DecoderOwnerView<'_>,
        _cc: VlcFrame,
        _desc: &DecoderCcDesc,
    ) -> bool {
        false
    }

    fn get_display_date(
        &self,
        _dec: &DecoderOwnerView<'_>,
        _system_now: VlcTick,
        _ts: VlcTick,
    ) -> Option<VlcTick> {
        None
    }

    fn get_display_rate(&self, _dec: &DecoderOwnerView<'_>) -> Option<f32> {
        None
    }
}

/// Audio decoder owner callbacks (`decoder_owner_callbacks.audio`).
pub trait DecoderAudioCallbacks: Send {
    fn format_update(&mut self, dec: &DecoderOwnerView<'_>) -> VlcResult<()>;
    fn queue(&mut self, dec: &DecoderOwnerView<'_>, frame: VlcFrame);
}

/// Subpicture decoder owner callbacks (`decoder_owner_callbacks.spu`).
pub trait DecoderSpuCallbacks: Send {
    fn buffer_new(
        &mut self,
        dec: &DecoderOwnerView<'_>,
        updater: Option<&SubpictureUpdater>,
    ) -> Option<Subpicture>;

    fn queue(&mut self, dec: &DecoderOwnerView<'_>, spu: Subpicture);
}

/// Attachment lookup callback (`decoder_owner_callbacks.get_attachments`).
pub trait DecoderAttachmentCallbacks: Send {
    fn get_attachments(&mut self, dec: &DecoderOwnerView<'_>) -> VlcResult<Vec<InputAttachment>>;
}

/// Media-specific union inside `struct decoder_owner_callbacks`.
pub enum DecoderOwnerMediaCallbacks {
    Video(Box<dyn DecoderVideoCallbacks>),
    Audio(Box<dyn DecoderAudioCallbacks>),
    Spu(Box<dyn DecoderSpuCallbacks>),
}

/// Private structure for the owner of the decoder (`struct decoder_owner_callbacks`).
pub struct DecoderOwnerCallbacks {
    pub media: DecoderOwnerMediaCallbacks,
    pub attachments: Option<Box<dyn DecoderAttachmentCallbacks>>,
}

impl DecoderOwnerCallbacks {
    pub fn video(cbs: impl DecoderVideoCallbacks + 'static) -> Self {
        Self {
            media: DecoderOwnerMediaCallbacks::Video(Box::new(cbs)),
            attachments: None,
        }
    }

    pub fn audio(cbs: impl DecoderAudioCallbacks + 'static) -> Self {
        Self {
            media: DecoderOwnerMediaCallbacks::Audio(Box::new(cbs)),
            attachments: None,
        }
    }

    pub fn spu(cbs: impl DecoderSpuCallbacks + 'static) -> Self {
        Self {
            media: DecoderOwnerMediaCallbacks::Spu(Box::new(cbs)),
            attachments: None,
        }
    }

    pub fn with_attachments(mut self, attachments: impl DecoderAttachmentCallbacks + 'static) -> Self {
        self.attachments = Some(Box::new(attachments));
        self
    }
}

// ---------------------------------------------------------------------------
// Decoder / Packetizer module operations (`pf_decode`, `pf_packetize`, `pf_flush`, `pf_get_cc`)
// ---------------------------------------------------------------------------

/// Context passed into decoder/packetizer module callbacks so they can update
/// `fmt_out`, `p_description`, or trigger owner callbacks without raw pointers.
pub struct DecoderModuleContext<'a> {
    pub obj: &'a mut VlcObject,
    pub fmt_in: &'a EsFormat,
    pub fmt_out: &'a mut EsFormat,
    pub b_frame_drop_allowed: bool,
    pub i_extra_picture_buffers: &'a mut i32,
    pub p_description: &'a mut Option<VlcMeta>,
    pub cbs: &'a mut Option<DecoderOwnerCallbacks>,
    pub video_output_ready: &'a mut bool,
}

impl<'a> DecoderModuleContext<'a> {
    fn owner_view_and_cbs(
        &mut self,
    ) -> (DecoderOwnerView<'_>, &mut Option<DecoderOwnerCallbacks>) {
        let view = DecoderOwnerView {
            fmt_in: self.fmt_in,
            fmt_out: self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: *self.i_extra_picture_buffers,
        };
        (view, self.cbs)
    }

    pub fn get_decoder_device(&mut self) -> Option<VlcDecoderDevice> {
        if self.fmt_in.cat != EsCategory::Video {
            return None;
        }
        let (view, cbs) = self.owner_view_and_cbs();
        match cbs.as_mut()? {
            DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            } => video.get_device(&view),
            _ => None,
        }
    }

    pub fn update_video_output(&mut self, vctx_out: Option<&VlcVideoContext>) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("decoder_UpdateVideoOutput requires video ES".into()));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        let res = match cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => video.format_update(&view, vctx_out),
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        };
        *self.video_output_ready = res.is_ok();
        res
    }

    pub fn update_video_format(&mut self) -> VlcResult<()> {
        self.update_video_output(None)
    }

    pub fn new_picture(&mut self) -> VlcResult<Picture> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("decoder_NewPicture requires video ES".into()));
        }
        if !*self.video_output_ready {
            return Err(VlcError::Generic(
                "decoder_UpdateVideoFormat/Output has not succeeded".into(),
            ));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        match cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => video
                .buffer_new(&view)
                .ok_or_else(|| VlcError::NoMem),
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        }
    }

    pub fn queue_video(&mut self, pic: Picture) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("decoder_QueueVideo requires video ES".into()));
        }
        if pic.has_chained_pics() {
            return Err(VlcError::InvalidArg("cannot queue chained pictures".into()));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        match cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => {
                video.queue(&view, pic);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        }
    }

    pub fn queue_cc(&mut self, cc: VlcFrame, desc: &DecoderCcDesc) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("decoder_QueueCc requires video ES".into()));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        if let Some(DecoderOwnerCallbacks {
            media: DecoderOwnerMediaCallbacks::Video(video),
            ..
        }) = cbs.as_mut()
        {
            let _handled = video.queue_cc(&view, cc, desc);
            Ok(())
        } else {
            Err(VlcError::InvalidArg("missing video owner callbacks".into()))
        }
    }

    pub fn update_audio_format(&mut self) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Audio {
            return Err(VlcError::InvalidArg("decoder_UpdateAudioFormat requires audio ES".into()));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        match cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Audio(audio),
                ..
            }) => audio.format_update(&view),
            _ => Err(VlcError::InvalidArg("missing audio owner callbacks".into())),
        }
    }

    pub fn queue_audio(&mut self, frame: VlcFrame) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Audio {
            return Err(VlcError::InvalidArg("decoder_QueueAudio requires audio ES".into()));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        match cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Audio(audio),
                ..
            }) => {
                audio.queue(&view, frame);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing audio owner callbacks".into())),
        }
    }

    pub fn queue_sub(&mut self, spu: Subpicture) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Spu {
            return Err(VlcError::InvalidArg("decoder_QueueSub requires SPU ES".into()));
        }
        if spu.has_next {
            return Err(VlcError::InvalidArg("cannot queue chained subpictures".into()));
        }
        let (view, cbs) = self.owner_view_and_cbs();
        match cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Spu(spu_cbs),
                ..
            }) => {
                spu_cbs.queue(&view, spu);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing SPU owner callbacks".into())),
        }
    }
}

/// Decoder module operations (`pf_decode` + `pf_flush`).
pub trait DecoderOps: Send {
    fn decode(&mut self, ctx: &mut DecoderModuleContext<'_>, frame: Option<VlcFrame>) -> DecoderStatus;
    fn flush(&mut self, _ctx: &mut DecoderModuleContext<'_>) {}
}

/// Packetizer module operations (`pf_packetize` + `pf_flush` + optional `pf_get_cc`).
pub trait PacketizerOps: Send {
    /// Mirrors `pf_packetize(decoder_t *, vlc_frame_t **ppframe)`:
    /// - `Some(&mut Some(frame))`: module consumes/partially consumes `frame` (set `*ppframe = None` when consumed).
    /// - `Some(&mut None)`: previous call consumed the input frame and more output blocks remain.
    /// - `None`: drain the packetizer.
    fn packetize(
        &mut self,
        ctx: &mut DecoderModuleContext<'_>,
        ppframe: Option<&mut Option<VlcFrame>>,
    ) -> Option<VlcFrame>;

    fn flush(&mut self, _ctx: &mut DecoderModuleContext<'_>) {}

    fn get_cc(&mut self, _ctx: &mut DecoderModuleContext<'_>) -> Option<(VlcFrame, DecoderCcDesc)> {
        None
    }
}

/// Loaded module role for `decoder_t` (replaces the C union of `pf_decode` / `pf_packetize`).
pub enum DecoderModuleRole {
    Unloaded,
    Decoder(Box<dyn DecoderOps>),
    Packetizer(Box<dyn PacketizerOps>),
}

// ---------------------------------------------------------------------------
// `struct decoder_t` and decoder_* API
// ---------------------------------------------------------------------------

/// Audio, video, or subtitle decoder / packetizer (`struct decoder_t`).
pub struct Decoder {
    pub obj: VlcObject,
    pub p_module: Option<CodecModule>,
    pub p_sys: Option<Box<dyn Any + Send>>,

    /// Input format from demuxer (`fmt_in`).
    pub fmt_in: EsFormat,
    /// Output format of decoder/packetizer (`fmt_out`).
    pub fmt_out: EsFormat,

    /// Whether the decoder is allowed to drop frames (`b_frame_drop_allowed`).
    pub b_frame_drop_allowed: bool,
    /// Number of extra picture buffers needed in addition to the DPB.
    pub i_extra_picture_buffers: i32,

    /// Active decoder or packetizer operations.
    pub role: DecoderModuleRole,

    /// Codec-level metadata (`p_description`), cleared by the decoder owner after reading.
    pub p_description: Option<VlcMeta>,

    /// Private callbacks for the owner of the decoder (`cbs`).
    pub cbs: Option<DecoderOwnerCallbacks>,

    video_output_ready: bool,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new("decoder")
    }
}

impl Decoder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            obj: VlcObject::new(name),
            p_module: None,
            p_sys: None,
            fmt_in: EsFormat::default(),
            fmt_out: EsFormat::default(),
            b_frame_drop_allowed: false,
            i_extra_picture_buffers: 0,
            role: DecoderModuleRole::Unloaded,
            p_description: None,
            cbs: None,
            video_output_ready: false,
        }
    }

    fn owner_view(&self) -> DecoderOwnerView<'_> {
        DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        }
    }

    /// Initialize a decoder structure before creating the decoder (`decoder_Init`).
    ///
    /// By default frame drop is not allowed.
    pub fn decoder_init(&mut self, fmt: &EsFormat) {
        self.fmt_in = fmt.clone();
        self.fmt_out = EsFormat::new(fmt.cat, VlcFourcc::default());
        self.b_frame_drop_allowed = false;
        self.i_extra_picture_buffers = 0;
        self.p_module = None;
        self.p_sys = None;
        self.role = DecoderModuleRole::Unloaded;
        self.p_description = None;
        self.video_output_ready = false;
    }

    /// Load a decoder or packetizer module (`decoder_LoadModule`).
    pub fn decoder_load_module(
        &mut self,
        module: CodecModule,
        role: DecoderModuleRole,
        packetizer: bool,
        _use_varoption: bool,
    ) -> VlcResult<()> {
        match (&role, packetizer) {
            (DecoderModuleRole::Packetizer(_), true) | (DecoderModuleRole::Decoder(_), false) => {
                self.p_module = Some(module);
                self.role = role;
                Ok(())
            }
            (DecoderModuleRole::Unloaded, _) => Err(VlcError::InvalidArg(
                "cannot load an unloaded decoder role".into(),
            )),
            _ => Err(VlcError::InvalidArg(
                "decoder_LoadModule role does not match packetizer flag".into(),
            )),
        }
    }

    /// Unload a decoder module and reset the input/output formats (`decoder_Clean`).
    pub fn decoder_clean(&mut self) {
        self.role = DecoderModuleRole::Unloaded;
        self.p_module = None;
        self.p_sys = None;
        self.fmt_in = EsFormat::default();
        self.fmt_out = EsFormat::default();
        self.p_description = None;
        self.video_output_ready = false;
    }

    /// Creates/Updates the output decoder device (`decoder_GetDecoderDevice`).
    pub fn decoder_get_decoder_device(&mut self) -> Option<VlcDecoderDevice> {
        if self.fmt_in.cat != EsCategory::Video {
            return None;
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut()? {
            DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            } => video.get_device(&view),
            _ => None,
        }
    }

    /// Creates/Updates the rest of the video output pipeline (`decoder_UpdateVideoOutput`).
    pub fn decoder_update_video_output(
        &mut self,
        vctx_out: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "decoder_UpdateVideoOutput requires video ES".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        let res = match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => video.format_update(&view, vctx_out),
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        };
        self.video_output_ready = res.is_ok();
        res
    }

    /// Updates the video output format (`decoder_UpdateVideoFormat`).
    pub fn decoder_update_video_format(&mut self) -> VlcResult<()> {
        self.decoder_update_video_output(None)
    }

    /// Allocates an output picture buffer (`decoder_NewPicture`).
    pub fn decoder_new_picture(&mut self) -> VlcResult<Picture> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "decoder_NewPicture requires video ES".into(),
            ));
        }
        if !self.video_output_ready {
            return Err(VlcError::Generic(
                "decoder_UpdateVideoFormat must succeed before decoder_NewPicture".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => video.buffer_new(&view).ok_or(VlcError::NoMem),
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        }
    }

    /// Queues a single picture to the video output (`decoder_QueueVideo`).
    pub fn decoder_queue_video(&mut self, pic: Picture) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "decoder_QueueVideo requires video ES".into(),
            ));
        }
        if pic.has_chained_pics() {
            return Err(VlcError::InvalidArg(
                "decoder_QueueVideo does not accept chained pictures".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => {
                video.queue(&view, pic);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        }
    }

    /// Queues Closed Captions (`decoder_QueueCc`).
    pub fn decoder_queue_cc(&mut self, cc: VlcFrame, desc: &DecoderCcDesc) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "decoder_QueueCc requires video ES".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => {
                let _handled = video.queue_cc(&view, cc, desc);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing video owner callbacks".into())),
        }
    }

    /// Queues a single audio block to the audio output (`decoder_QueueAudio`).
    pub fn decoder_queue_audio(&mut self, frame: VlcFrame) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Audio {
            return Err(VlcError::InvalidArg(
                "decoder_QueueAudio requires audio ES".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Audio(audio),
                ..
            }) => {
                audio.queue(&view, frame);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing audio owner callbacks".into())),
        }
    }

    /// Queues a single subtitle to the video output (`decoder_QueueSub`).
    pub fn decoder_queue_sub(&mut self, spu: Subpicture) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Spu {
            return Err(VlcError::InvalidArg(
                "decoder_QueueSub requires SPU ES".into(),
            ));
        }
        if spu.has_next {
            return Err(VlcError::InvalidArg(
                "decoder_QueueSub does not accept chained subpictures".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Spu(spu_cbs),
                ..
            }) => {
                spu_cbs.queue(&view, spu);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg("missing SPU owner callbacks".into())),
        }
    }

    /// Notifies the audio output pipeline of a new audio output format (`decoder_UpdateAudioFormat`).
    pub fn decoder_update_audio_format(&mut self) -> VlcResult<()> {
        if self.fmt_in.cat != EsCategory::Audio {
            return Err(VlcError::InvalidArg(
                "decoder_UpdateAudioFormat requires audio ES".into(),
            ));
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Audio(audio),
                ..
            }) => audio.format_update(&view),
            _ => Err(VlcError::InvalidArg("missing audio owner callbacks".into())),
        }
    }

    /// Allocates an output audio buffer for `i_nb_samples` samples (`decoder_NewAudioBuffer`).
    pub fn decoder_new_audio_buffer(&self, i_nb_samples: i32) -> VlcResult<VlcFrame> {
        if self.fmt_in.cat != EsCategory::Audio {
            return Err(VlcError::InvalidArg(
                "decoder_NewAudioBuffer requires audio ES".into(),
            ));
        }
        if i_nb_samples < 0 {
            return Err(VlcError::InvalidArg(
                "i_nb_samples cannot be negative".into(),
            ));
        }
        let nb_samples = i_nb_samples as u32;
        let byte_size = self.fmt_out.audio.byte_size_for_samples(nb_samples)?;
        let mut frame = VlcFrame::new(vec![0u8; byte_size]);
        frame.nb_samples = nb_samples;
        if self.fmt_out.audio.rate > 0 {
            frame.length = (i64::from(nb_samples) * CLOCK_FREQ) / i64::from(self.fmt_out.audio.rate);
        }
        Ok(frame)
    }

    /// Allocates a new subpicture usable by a decoder (`decoder_NewSubpicture`).
    pub fn decoder_new_subpicture(
        &mut self,
        p_dyn: Option<&SubpictureUpdater>,
    ) -> Option<Subpicture> {
        if self.fmt_in.cat != EsCategory::Spu {
            return None;
        }
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        let spu = match self.cbs.as_mut()? {
            DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Spu(spu_cbs),
                ..
            } => spu_cbs.buffer_new(&view, p_dyn),
            _ => None,
        };
        match spu {
            None => {
                self.obj.msg_warn("can't get output subpicture");
                None
            }
            Some(mut sub) => {
                sub.b_subtitle = true;
                Some(sub)
            }
        }
    }

    /// Gives all input attachments at once (`decoder_GetInputAttachments`).
    pub fn decoder_get_input_attachments(&mut self) -> VlcResult<Vec<InputAttachment>> {
        let view = DecoderOwnerView {
            fmt_in: &self.fmt_in,
            fmt_out: &self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: self.i_extra_picture_buffers,
        };
        match self.cbs.as_mut() {
            Some(cbs) => match cbs.attachments.as_mut() {
                Some(att) => att.get_attachments(&view),
                None => Err(VlcError::Generic("no get_attachments callback".into())),
            },
            None => Err(VlcError::InvalidArg("missing decoder owner callbacks".into())),
        }
    }

    /// Converts a decoder timestamp into a display date comparable to `vlc_tick_now()`
    /// (`decoder_GetDisplayDate`). For speed statistics only.
    pub fn decoder_get_display_date(&self, system_now: VlcTick, i_ts: VlcTick) -> VlcTick {
        if self.fmt_in.cat != EsCategory::Video {
            return VLC_TICK_INVALID;
        }
        let view = self.owner_view();
        match &self.cbs {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => video
                .get_display_date(&view, system_now, i_ts)
                .unwrap_or(VLC_TICK_INVALID),
            _ => VLC_TICK_INVALID,
        }
    }

    /// Returns the current input rate (`decoder_GetDisplayRate`). For speed statistics only.
    pub fn decoder_get_display_rate(&self) -> f32 {
        if self.fmt_in.cat != EsCategory::Video {
            return 1.0;
        }
        let view = self.owner_view();
        match &self.cbs {
            Some(DecoderOwnerCallbacks {
                media: DecoderOwnerMediaCallbacks::Video(video),
                ..
            }) => video.get_display_rate(&view).unwrap_or(1.0),
            _ => 1.0,
        }
    }

    /// Dispatches one frame (or `None` to drain) to the loaded decoder (`pf_decode`).
    pub fn decode(&mut self, frame: Option<VlcFrame>) -> VlcResult<DecoderStatus> {
        let mut role = std::mem::replace(&mut self.role, DecoderModuleRole::Unloaded);
        let res = match &mut role {
            DecoderModuleRole::Decoder(ops) => {
                let mut ctx = DecoderModuleContext {
                    obj: &mut self.obj,
                    fmt_in: &self.fmt_in,
                    fmt_out: &mut self.fmt_out,
                    b_frame_drop_allowed: self.b_frame_drop_allowed,
                    i_extra_picture_buffers: &mut self.i_extra_picture_buffers,
                    p_description: &mut self.p_description,
                    cbs: &mut self.cbs,
                    video_output_ready: &mut self.video_output_ready,
                };
                Ok(ops.decode(&mut ctx, frame))
            }
            DecoderModuleRole::Packetizer(_) => Err(VlcError::InvalidArg(
                "cannot call decode() on a packetizer module".into(),
            )),
            DecoderModuleRole::Unloaded => {
                Err(VlcError::NoObj)
            }
        };
        self.role = role;
        res
    }

    /// Drives the packetizer loop (`pf_packetize`) on a frame (or `None` to drain),
    /// collecting all emitted output blocks.
    pub fn packetize(&mut self, frame: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let mut role = std::mem::replace(&mut self.role, DecoderModuleRole::Unloaded);
        let res = match &mut role {
            DecoderModuleRole::Packetizer(ops) => {
                let mut ctx = DecoderModuleContext {
                    obj: &mut self.obj,
                    fmt_in: &self.fmt_in,
                    fmt_out: &mut self.fmt_out,
                    b_frame_drop_allowed: self.b_frame_drop_allowed,
                    i_extra_picture_buffers: &mut self.i_extra_picture_buffers,
                    p_description: &mut self.p_description,
                    cbs: &mut self.cbs,
                    video_output_ready: &mut self.video_output_ready,
                };
                let mut out = Vec::new();
                match frame {
                    Some(f) => {
                        let mut slot = Some(f);
                        while let Some(pkt) = ops.packetize(&mut ctx, Some(&mut slot)) {
                            out.push(pkt);
                        }
                    }
                    None => {
                        while let Some(pkt) = ops.packetize(&mut ctx, None) {
                            out.push(pkt);
                        }
                    }
                }
                Ok(out)
            }
            DecoderModuleRole::Decoder(_) => Err(VlcError::InvalidArg(
                "cannot call packetize() on a decoder module".into(),
            )),
            DecoderModuleRole::Unloaded => Err(VlcError::NoObj),
        };
        self.role = role;
        res
    }

    /// Flushes the active decoder or packetizer (`pf_flush`).
    pub fn flush(&mut self) {
        let mut role = std::mem::replace(&mut self.role, DecoderModuleRole::Unloaded);
        let mut ctx = DecoderModuleContext {
            obj: &mut self.obj,
            fmt_in: &self.fmt_in,
            fmt_out: &mut self.fmt_out,
            b_frame_drop_allowed: self.b_frame_drop_allowed,
            i_extra_picture_buffers: &mut self.i_extra_picture_buffers,
            p_description: &mut self.p_description,
            cbs: &mut self.cbs,
            video_output_ready: &mut self.video_output_ready,
        };
        match &mut role {
            DecoderModuleRole::Decoder(ops) => ops.flush(&mut ctx),
            DecoderModuleRole::Packetizer(ops) => ops.flush(&mut ctx),
            DecoderModuleRole::Unloaded => {}
        }
        self.role = role;
    }

    /// Extracts closed captions from a packetizer (`pf_get_cc`).
    pub fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        let mut role = std::mem::replace(&mut self.role, DecoderModuleRole::Unloaded);
        let out = match &mut role {
            DecoderModuleRole::Packetizer(ops) => {
                let mut ctx = DecoderModuleContext {
                    obj: &mut self.obj,
                    fmt_in: &self.fmt_in,
                    fmt_out: &mut self.fmt_out,
                    b_frame_drop_allowed: self.b_frame_drop_allowed,
                    i_extra_picture_buffers: &mut self.i_extra_picture_buffers,
                    p_description: &mut self.p_description,
                    cbs: &mut self.cbs,
                    video_output_ready: &mut self.video_output_ready,
                };
                ops.get_cc(&mut ctx)
            }
            _ => None,
        };
        self.role = role;
        out
    }
}

// ---------------------------------------------------------------------------
// Encoder structures (`encoder_owner_callbacks`, `vlc_encoder_operations`, `encoder_t`)
// ---------------------------------------------------------------------------

/// Encoder owner callbacks (`struct encoder_owner_callbacks`).
pub trait EncoderVideoCallbacks: Send {
    fn get_device(&mut self, encoder: &EncoderOwnerView<'_>) -> Option<VlcDecoderDevice>;
}

/// Read-only view of encoder state passed to owner callbacks.
pub struct EncoderOwnerView<'a> {
    pub fmt_in: &'a EsFormat,
    pub vctx_in: Option<&'a VlcVideoContext>,
    pub fmt_out: &'a EsFormat,
}

/// Private structure for the owner of the encoder (`struct encoder_owner_callbacks`).
pub struct EncoderOwnerCallbacks {
    pub video_get_device: Option<Box<dyn EncoderVideoCallbacks>>,
}

impl EncoderOwnerCallbacks {
    pub fn with_video(cbs: impl EncoderVideoCallbacks + 'static) -> Self {
        Self {
            video_get_device: Some(Box::new(cbs)),
        }
    }
}

/// Video encoder operations (`encode_video`, `close`).
pub trait VideoEncoderOps: Send {
    fn encode_video(&mut self, enc: &mut EncoderContext<'_>, pic: &Picture) -> Option<VlcFrame>;
    fn close(&mut self, _enc: &mut EncoderContext<'_>) {}
}

/// Audio encoder operations (`encode_audio`, `close`).
pub trait AudioEncoderOps: Send {
    fn encode_audio(&mut self, enc: &mut EncoderContext<'_>, audio: &VlcFrame) -> Option<VlcFrame>;
    fn close(&mut self, _enc: &mut EncoderContext<'_>) {}
}

/// Subtitle encoder operations (`encode_sub`, `close`).
pub trait SubEncoderOps: Send {
    fn encode_sub(&mut self, enc: &mut EncoderContext<'_>, sub: &Subpicture) -> Option<VlcFrame>;
    fn close(&mut self, _enc: &mut EncoderContext<'_>) {}
}

/// Operations table (`struct vlc_encoder_operations`).
pub enum VlcEncoderOperations {
    Video(Box<dyn VideoEncoderOps>),
    Audio(Box<dyn AudioEncoderOps>),
    Sub(Box<dyn SubEncoderOps>),
}

/// Mutable encoder context passed to encoder operations.
pub struct EncoderContext<'a> {
    pub obj: &'a mut VlcObject,
    pub fmt_in: &'a EsFormat,
    pub vctx_in: &'a Option<VlcVideoContext>,
    pub fmt_out: &'a mut EsFormat,
    pub i_threads: i32,
    pub i_iframes: i32,
    pub i_bframes: i32,
    pub i_tolerance: i32,
    pub p_cfg: &'a ConfigChain,
}

/// Audio, video, or text encoder (`struct encoder_t`).
pub struct Encoder {
    pub obj: VlcObject,
    pub p_module: Option<CodecModule>,
    pub p_sys: Option<Box<dyn Any + Send>>,

    /// Properties of the input data fed to the encoder.
    pub fmt_in: EsFormat,
    /// Video context for video encoding.
    pub vctx_in: Option<VlcVideoContext>,

    /// Properties of the output of the encoder.
    pub fmt_out: EsFormat,

    /// Number of threads to use during encoding.
    pub i_threads: i32,
    /// One I frame per `i_iframes`.
    pub i_iframes: i32,
    /// One B frame per `i_bframes`.
    pub i_bframes: i32,
    /// Bitrate tolerance.
    pub i_tolerance: i32,

    /// Encoder config chain (`p_cfg`).
    pub p_cfg: ConfigChain,

    /// Encoder operations (`ops`).
    pub ops: Option<VlcEncoderOperations>,
    /// Owner callbacks (`cbs`).
    pub cbs: Option<EncoderOwnerCallbacks>,
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new("encoder")
    }
}

impl Encoder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            obj: VlcObject::new(name),
            p_module: None,
            p_sys: None,
            fmt_in: EsFormat::default(),
            vctx_in: None,
            fmt_out: EsFormat::default(),
            i_threads: 0,
            i_iframes: 0,
            i_bframes: 0,
            i_tolerance: 0,
            p_cfg: ConfigChain::default(),
            ops: None,
            cbs: None,
        }
    }

    /// Creates/Updates the output decoder device (`vlc_encoder_GetDecoderDevice`).
    pub fn vlc_encoder_get_decoder_device(&mut self) -> Option<VlcDecoderDevice> {
        let view = EncoderOwnerView {
            fmt_in: &self.fmt_in,
            vctx_in: self.vctx_in.as_ref(),
            fmt_out: &self.fmt_out,
        };
        self.cbs
            .as_mut()?
            .video_get_device
            .as_mut()?
            .get_device(&view)
    }

    /// Closes and destroys the encoder (`vlc_encoder_Destroy`).
    pub fn vlc_encoder_destroy(mut self) {
        if let Some(mut ops) = self.ops.take() {
            let mut ctx = EncoderContext {
                obj: &mut self.obj,
                fmt_in: &self.fmt_in,
                vctx_in: &self.vctx_in,
                fmt_out: &mut self.fmt_out,
                i_threads: self.i_threads,
                i_iframes: self.i_iframes,
                i_bframes: self.i_bframes,
                i_tolerance: self.i_tolerance,
                p_cfg: &self.p_cfg,
            };
            match &mut ops {
                VlcEncoderOperations::Video(v) => v.close(&mut ctx),
                VlcEncoderOperations::Audio(a) => a.close(&mut ctx),
                VlcEncoderOperations::Sub(s) => s.close(&mut ctx),
            }
        }
    }

    /// Encodes a video picture (`vlc_encoder_EncodeVideo`).
    pub fn vlc_encoder_encode_video(&mut self, pic: &Picture) -> VlcResult<Option<VlcFrame>> {
        if self.fmt_in.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg(
                "vlc_encoder_EncodeVideo requires video ES".into(),
            ));
        }
        let mut ops = self
            .ops
            .take()
            .ok_or_else(|| VlcError::NoObj)?;
        let res = match &mut ops {
            VlcEncoderOperations::Video(v) => {
                let mut ctx = EncoderContext {
                    obj: &mut self.obj,
                    fmt_in: &self.fmt_in,
                    vctx_in: &self.vctx_in,
                    fmt_out: &mut self.fmt_out,
                    i_threads: self.i_threads,
                    i_iframes: self.i_iframes,
                    i_bframes: self.i_bframes,
                    i_tolerance: self.i_tolerance,
                    p_cfg: &self.p_cfg,
                };
                Ok(v.encode_video(&mut ctx, pic))
            }
            _ => Err(VlcError::InvalidArg(
                "encoder ops mismatch for video encoding".into(),
            )),
        };
        self.ops = Some(ops);
        res
    }

    /// Encodes an audio block (`vlc_encoder_EncodeAudio`).
    pub fn vlc_encoder_encode_audio(&mut self, audio: &VlcFrame) -> VlcResult<Option<VlcFrame>> {
        if self.fmt_in.cat != EsCategory::Audio {
            return Err(VlcError::InvalidArg(
                "vlc_encoder_EncodeAudio requires audio ES".into(),
            ));
        }
        let mut ops = self
            .ops
            .take()
            .ok_or_else(|| VlcError::NoObj)?;
        let res = match &mut ops {
            VlcEncoderOperations::Audio(a) => {
                let mut ctx = EncoderContext {
                    obj: &mut self.obj,
                    fmt_in: &self.fmt_in,
                    vctx_in: &self.vctx_in,
                    fmt_out: &mut self.fmt_out,
                    i_threads: self.i_threads,
                    i_iframes: self.i_iframes,
                    i_bframes: self.i_bframes,
                    i_tolerance: self.i_tolerance,
                    p_cfg: &self.p_cfg,
                };
                Ok(a.encode_audio(&mut ctx, audio))
            }
            _ => Err(VlcError::InvalidArg(
                "encoder ops mismatch for audio encoding".into(),
            )),
        };
        self.ops = Some(ops);
        res
    }

    /// Encodes a subpicture (`vlc_encoder_EncodeSub`).
    pub fn vlc_encoder_encode_sub(&mut self, sub: &Subpicture) -> VlcResult<Option<VlcFrame>> {
        if self.fmt_in.cat != EsCategory::Spu {
            return Err(VlcError::InvalidArg(
                "vlc_encoder_EncodeSub requires SPU ES".into(),
            ));
        }
        let mut ops = self
            .ops
            .take()
            .ok_or_else(|| VlcError::NoObj)?;
        let res = match &mut ops {
            VlcEncoderOperations::Sub(s) => {
                let mut ctx = EncoderContext {
                    obj: &mut self.obj,
                    fmt_in: &self.fmt_in,
                    vctx_in: &self.vctx_in,
                    fmt_out: &mut self.fmt_out,
                    i_threads: self.i_threads,
                    i_iframes: self.i_iframes,
                    i_bframes: self.i_bframes,
                    i_tolerance: self.i_tolerance,
                    p_cfg: &self.p_cfg,
                };
                Ok(s.encode_sub(&mut ctx, sub))
            }
            _ => Err(VlcError::InvalidArg(
                "encoder ops mismatch for SPU encoding".into(),
            )),
        };
        self.ops = Some(ops);
        res
    }
}

/// Utility queue for simple in-memory packetizer/decoder pipelines.
#[derive(Debug, Default)]
pub struct PacketQueue {
    frames: VecDeque<VlcFrame>,
}

impl PacketQueue {
    pub fn push(&mut self, frame: VlcFrame) {
        self.frames.push_back(frame);
    }

    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.frames.pop_front()
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct TestVideoOwner {
        pics: Arc<Mutex<Vec<Picture>>>,
        cc_frames: Arc<Mutex<Vec<(VlcFrame, DecoderCcDesc)>>>,
        format_ready: Arc<AtomicBool>,
    }

    impl DecoderVideoCallbacks for TestVideoOwner {
        fn format_update(
            &mut self,
            _dec: &DecoderOwnerView<'_>,
            _vctx: Option<&VlcVideoContext>,
        ) -> VlcResult<()> {
            self.format_ready.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn buffer_new(&mut self, dec: &DecoderOwnerView<'_>) -> Option<Picture> {
            Some(Picture::new(dec.fmt_out.video.clone()))
        }

        fn queue(&mut self, _dec: &DecoderOwnerView<'_>, pic: Picture) {
            self.pics.lock().unwrap().push(pic);
        }

        fn queue_cc(
            &mut self,
            _dec: &DecoderOwnerView<'_>,
            cc: VlcFrame,
            desc: &DecoderCcDesc,
        ) -> bool {
            self.cc_frames.lock().unwrap().push((cc, *desc));
            true
        }

        fn get_display_date(
            &self,
            _dec: &DecoderOwnerView<'_>,
            system_now: VlcTick,
            ts: VlcTick,
        ) -> Option<VlcTick> {
            Some(system_now + ts)
        }

        fn get_display_rate(&self, _dec: &DecoderOwnerView<'_>) -> Option<f32> {
            Some(1.5)
        }
    }

    struct PassThroughDecoder;

    impl DecoderOps for PassThroughDecoder {
        fn decode(
            &mut self,
            ctx: &mut DecoderModuleContext<'_>,
            frame: Option<VlcFrame>,
        ) -> DecoderStatus {
            let Some(frame) = frame else {
                return DecoderStatus::Success;
            };
            if ctx.update_video_format().is_err() {
                return DecoderStatus::CriticalError;
            }
            let Ok(mut pic) = ctx.new_picture() else {
                return DecoderStatus::CriticalError;
            };
            pic.date = frame.pts;
            if ctx.queue_video(pic).is_err() {
                return DecoderStatus::CriticalError;
            }
            DecoderStatus::Success
        }
    }

    struct SplitPacketizer {
        pending: PacketQueue,
    }

    impl PacketizerOps for SplitPacketizer {
        fn packetize(
            &mut self,
            _ctx: &mut DecoderModuleContext<'_>,
            ppframe: Option<&mut Option<VlcFrame>>,
        ) -> Option<VlcFrame> {
            if let Some(slot) = ppframe {
                if let Some(input) = slot.take() {
                    for chunk in input.data.chunks(2) {
                        let mut out = VlcFrame::new(chunk.to_vec());
                        out.pts = input.pts;
                        self.pending.push(out);
                    }
                }
            }
            self.pending.pop()
        }

        fn flush(&mut self, _ctx: &mut DecoderModuleContext<'_>) {
            self.pending.clear();
        }
    }

    struct FlagDeviceOps {
        closed: Arc<AtomicBool>,
    }

    impl VlcDecoderDeviceOperations for FlagDeviceOps {
        fn close(&self, _device: &VlcDecoderDeviceState) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    struct MockVideoEncoder {
        closed: Arc<AtomicBool>,
    }

    impl VideoEncoderOps for MockVideoEncoder {
        fn encode_video(
            &mut self,
            _enc: &mut EncoderContext<'_>,
            pic: &Picture,
        ) -> Option<VlcFrame> {
            let mut f = VlcFrame::new(vec![0xAA, 0xBB]);
            f.pts = pic.date;
            Some(f)
        }

        fn close(&mut self, _enc: &mut EncoderContext<'_>) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn status_codes_and_cc_desc_bitmaps() {
        assert_eq!(DecoderStatus::Success.to_code(), VLCDEC_SUCCESS);
        assert_eq!(DecoderStatus::CriticalError.to_code(), VLCDEC_ECRITICAL);
        assert_eq!(DecoderStatus::Reload.to_code(), VLCDEC_RELOAD);
        assert_eq!(DecoderStatus::from_code(-100), Some(DecoderStatus::Reload));
        assert_eq!(DecoderStatus::from_code(42), None);

        let desc = DecoderCcDesc::new(0b0000_0101, 1u64 << 12, -1);
        assert!(desc.has_608_channel(0));
        assert!(!desc.has_608_channel(1));
        assert!(desc.has_608_channel(2));
        assert!(!desc.has_608_channel(8));
        assert!(desc.has_708_channel(12));
        assert!(!desc.has_708_channel(64));
    }

    #[test]
    fn video_decoder_lifecycle_and_callbacks() {
        let pics = Arc::new(Mutex::new(Vec::new()));
        let cc_frames = Arc::new(Mutex::new(Vec::new()));
        let format_ready = Arc::new(AtomicBool::new(false));

        let mut dec = Decoder::new("h264-test");
        let mut fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        fmt.video.width = 1920;
        fmt.video.height = 1080;
        dec.decoder_init(&fmt);
        assert!(!dec.b_frame_drop_allowed);

        // Cannot allocate a picture before decoder_UpdateVideoFormat succeeds.
        dec.cbs = Some(DecoderOwnerCallbacks::video(TestVideoOwner {
            pics: Arc::clone(&pics),
            cc_frames: Arc::clone(&cc_frames),
            format_ready: Arc::clone(&format_ready),
        }));
        assert!(dec.decoder_new_picture().is_err());

        dec.decoder_load_module(
            CodecModule::new("mock_h264", "video decoder", 100),
            DecoderModuleRole::Decoder(Box::new(PassThroughDecoder)),
            false,
            false,
        )
        .unwrap();

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = vlc_tick_from_sec(2);
        let status = dec.decode(Some(frame)).unwrap();
        assert_eq!(status, DecoderStatus::Success);
        assert!(format_ready.load(Ordering::SeqCst));
        assert_eq!(pics.lock().unwrap().len(), 1);
        assert_eq!(pics.lock().unwrap()[0].date, vlc_tick_from_sec(2));

        // Chained pictures must be rejected.
        let mut chained = Picture::new(fmt.video.clone());
        chained.has_chained_pics = true;
        assert!(dec.decoder_queue_video(chained).is_err());

        // Speed statistics defaults/overrides.
        assert_eq!(dec.decoder_get_display_date(100, 50), 150);
        assert_eq!(dec.decoder_get_display_rate(), 1.5);

        // Closed captions queuing.
        dec.decoder_queue_cc(VlcFrame::new(vec![0x80, 0x80]), &DecoderCcDesc::default())
            .unwrap();
        assert_eq!(cc_frames.lock().unwrap().len(), 1);

        dec.decoder_clean();
        assert_eq!(dec.fmt_in.cat, EsCategory::Unknown);
    }

    #[test]
    fn audio_buffer_allocation_and_packetizer_loop() {
        let mut dec = Decoder::new("audio-test");
        let mut fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        fmt.audio.rate = 48_000;
        fmt.audio.channels = 2;
        fmt.audio.bitspersample = 16;
        dec.decoder_init(&fmt);
        dec.fmt_out = fmt.clone();

        let buf = dec.decoder_new_audio_buffer(480).unwrap();
        assert_eq!(buf.nb_samples, 480);
        assert_eq!(buf.data.len(), 480 * 2 * 2);
        assert_eq!(buf.length, vlc_tick_from_ms(10));
        assert!(dec.decoder_new_audio_buffer(-1).is_err());

        dec.decoder_load_module(
            CodecModule::new("split_pkt", "packetizer", 50),
            DecoderModuleRole::Packetizer(Box::new(SplitPacketizer {
                pending: PacketQueue::default(),
            })),
            true,
            false,
        )
        .unwrap();

        let mut pkt_in = VlcFrame::new(vec![10, 20, 30, 40, 50]);
        pkt_in.pts = VLC_TICK_0;
        let packets = dec.packetize(Some(pkt_in)).unwrap();
        assert_eq!(packets.len(), 3);
        assert_eq!(packets[0].data, vec![10, 20]);
        assert_eq!(packets[2].data, vec![50]);
    }

    #[test]
    fn decoder_device_refcount_and_encoder_destroy() {
        let dev_closed = Arc::new(AtomicBool::new(false));
        let dev_closed_clone = Arc::clone(&dev_closed);
        let parent = VlcObject::new("vout");
        let dev = vlc_decoder_device_create(&parent, None, |state, _win| {
            state.device_type = VlcDecoderDeviceType::D3d11va;
            Ok(None)
        })
        .unwrap();
        assert_eq!(dev.device_type(), Some(VlcDecoderDeviceType::D3d11va));
        vlc_decoder_device_release(dev);

        let dev2 = VlcDecoderDevice::new(
            VlcObject::new("vaapi"),
            VlcDecoderDeviceType::Vaapi,
            Some(Box::new(FlagDeviceOps {
                closed: dev_closed_clone,
            })),
        );
        let held = vlc_decoder_device_hold(&dev2);
        assert_eq!(dev2.strong_count(), 2);
        vlc_decoder_device_release(held);
        assert!(!dev_closed.load(Ordering::SeqCst));
        vlc_decoder_device_release(dev2);
        assert!(dev_closed.load(Ordering::SeqCst));

        let enc_closed = Arc::new(AtomicBool::new(false));
        let mut enc = Encoder::new("mock-x264");
        enc.fmt_in = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"I420"));
        enc.fmt_out = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        enc.ops = Some(VlcEncoderOperations::Video(Box::new(MockVideoEncoder {
            closed: Arc::clone(&enc_closed),
        })));

        let mut pic = Picture::new(VideoFormat::default());
        pic.date = 123_456;
        let encoded = enc.vlc_encoder_encode_video(&pic).unwrap().unwrap();
        assert_eq!(encoded.pts, 123_456);
        assert_eq!(encoded.data, vec![0xAA, 0xBB]);
        // Wrong ES category for audio encode must fail cleanly.
        assert!(enc.vlc_encoder_encode_audio(&encoded).is_err());

        enc.vlc_encoder_destroy();
        assert!(enc_closed.load(Ordering::SeqCst));
    }

    struct TestAudioOwner {
        format_updated: Arc<AtomicBool>,
        frames: Arc<Mutex<Vec<VlcFrame>>>,
    }

    impl DecoderAudioCallbacks for TestAudioOwner {
        fn format_update(&mut self, _dec: &DecoderOwnerView<'_>) -> VlcResult<()> {
            self.format_updated.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn queue(&mut self, _dec: &DecoderOwnerView<'_>, frame: VlcFrame) {
            self.frames.lock().unwrap().push(frame);
        }
    }

    struct TestSpuOwner {
        spus: Arc<Mutex<Vec<Subpicture>>>,
    }

    impl DecoderSpuCallbacks for TestSpuOwner {
        fn buffer_new(
            &mut self,
            _dec: &DecoderOwnerView<'_>,
            updater: Option<&SubpictureUpdater>,
        ) -> Option<Subpicture> {
            Some(Subpicture::new(updater.cloned()))
        }

        fn queue(&mut self, _dec: &DecoderOwnerView<'_>, spu: Subpicture) {
            self.spus.lock().unwrap().push(spu);
        }
    }

    struct AudioPassThroughDecoder;

    impl DecoderOps for AudioPassThroughDecoder {
        fn decode(
            &mut self,
            ctx: &mut DecoderModuleContext<'_>,
            frame: Option<VlcFrame>,
        ) -> DecoderStatus {
            let Some(frame) = frame else {
                return DecoderStatus::Success;
            };
            if ctx.update_audio_format().is_err() {
                return DecoderStatus::CriticalError;
            }
            if ctx.queue_audio(frame).is_err() {
                return DecoderStatus::CriticalError;
            }
            DecoderStatus::Success
        }
    }

    struct SpuPassThroughDecoder;

    impl DecoderOps for SpuPassThroughDecoder {
        fn decode(
            &mut self,
            ctx: &mut DecoderModuleContext<'_>,
            frame: Option<VlcFrame>,
        ) -> DecoderStatus {
            let Some(frame) = frame else {
                return DecoderStatus::Success;
            };
            let mut spu = Subpicture::new(None);
            spu.i_start = frame.pts;
            spu.payload = frame.data;
            if ctx.queue_sub(spu).is_err() {
                return DecoderStatus::CriticalError;
            }
            DecoderStatus::Success
        }
    }

    struct VideoCcDecoder;

    impl DecoderOps for VideoCcDecoder {
        fn decode(
            &mut self,
            ctx: &mut DecoderModuleContext<'_>,
            frame: Option<VlcFrame>,
        ) -> DecoderStatus {
            let Some(frame) = frame else {
                return DecoderStatus::Success;
            };
            if ctx
                .queue_cc(frame, &DecoderCcDesc::new(0b1, 0, -1))
                .is_err()
            {
                return DecoderStatus::CriticalError;
            }
            DecoderStatus::Success
        }
    }

    #[test]
    fn decoder_module_context_audio_spu_and_cc_callbacks() {
        // Audio DecoderModuleContext: update_audio_format + queue_audio
        let audio_ready = Arc::new(AtomicBool::new(false));
        let audio_frames = Arc::new(Mutex::new(Vec::new()));
        let mut audio_dec = Decoder::new("pcm-test");
        audio_dec.decoder_init(&EsFormat::new(
            EsCategory::Audio,
            VlcFourcc::from_bytes(*b"s16l"),
        ));
        audio_dec.cbs = Some(DecoderOwnerCallbacks::audio(TestAudioOwner {
            format_updated: Arc::clone(&audio_ready),
            frames: Arc::clone(&audio_frames),
        }));
        audio_dec
            .decoder_load_module(
                CodecModule::new("mock_audio", "audio decoder", 100),
                DecoderModuleRole::Decoder(Box::new(AudioPassThroughDecoder)),
                false,
                false,
            )
            .unwrap();
        assert_eq!(
            audio_dec.decode(Some(VlcFrame::new(vec![1, 2, 3, 4]))).unwrap(),
            DecoderStatus::Success
        );
        assert!(audio_ready.load(Ordering::SeqCst));
        assert_eq!(audio_frames.lock().unwrap().len(), 1);

        // SPU DecoderModuleContext: queue_sub
        let spus = Arc::new(Mutex::new(Vec::new()));
        let mut spu_dec = Decoder::new("sub-test");
        spu_dec.decoder_init(&EsFormat::new(
            EsCategory::Spu,
            VlcFourcc::from_bytes(*b"subt"),
        ));
        spu_dec.cbs = Some(DecoderOwnerCallbacks::spu(TestSpuOwner {
            spus: Arc::clone(&spus),
        }));
        spu_dec
            .decoder_load_module(
                CodecModule::new("mock_spu", "spu decoder", 100),
                DecoderModuleRole::Decoder(Box::new(SpuPassThroughDecoder)),
                false,
                false,
            )
            .unwrap();
        let mut sub_in = VlcFrame::new(b"hello".to_vec());
        sub_in.pts = vlc_tick_from_sec(3);
        assert_eq!(
            spu_dec.decode(Some(sub_in)).unwrap(),
            DecoderStatus::Success
        );
        assert_eq!(spus.lock().unwrap().len(), 1);
        assert_eq!(spus.lock().unwrap()[0].payload, b"hello");

        // Video DecoderModuleContext: queue_cc
        let pics = Arc::new(Mutex::new(Vec::new()));
        let cc_frames = Arc::new(Mutex::new(Vec::new()));
        let format_ready = Arc::new(AtomicBool::new(false));
        let mut vid_dec = Decoder::new("cc-test");
        vid_dec.decoder_init(&EsFormat::new(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
        ));
        vid_dec.cbs = Some(DecoderOwnerCallbacks::video(TestVideoOwner {
            pics,
            cc_frames: Arc::clone(&cc_frames),
            format_ready,
        }));
        vid_dec
            .decoder_load_module(
                CodecModule::new("mock_cc", "video decoder", 100),
                DecoderModuleRole::Decoder(Box::new(VideoCcDecoder)),
                false,
                false,
            )
            .unwrap();
        assert_eq!(
            vid_dec.decode(Some(VlcFrame::new(vec![0x94, 0x20]))).unwrap(),
            DecoderStatus::Success
        );
        assert_eq!(cc_frames.lock().unwrap().len(), 1);
        assert!(cc_frames.lock().unwrap()[0].1.has_608_channel(0));
    }
}
