//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/mediacodec.h`.
//!
//! Video/audio decoder abstraction layer for the Android MediaCodec API.
//!
//! # Upstream Provenance
//! - Upstream file: `modules/codec/omxil/mediacodec.h`
//! - Copyright © 2015 VLC authors and VideoLAN, VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// Generic MediaCodec API error return code (`MC_API_ERROR`).
pub const MC_API_ERROR: i32 = -1;
/// No buffer was dequeued within the requested timeout (`MC_API_INFO_TRYAGAIN`).
pub const MC_API_INFO_TRYAGAIN: i32 = -11;
/// Output format changed (`MC_API_INFO_OUTPUT_FORMAT_CHANGED`).
pub const MC_API_INFO_OUTPUT_FORMAT_CHANGED: i32 = -12;
/// Output buffers changed (`MC_API_INFO_OUTPUT_BUFFERS_CHANGED`).
pub const MC_API_INFO_OUTPUT_BUFFERS_CHANGED: i32 = -13;

// In sync with OMXCODEC QUIRKS:
/// No decoder quirks (`MC_API_NO_QUIRKS`).
pub const MC_API_NO_QUIRKS: u32 = 0;
/// Decoder requires codec-specific data (`MC_API_QUIRKS_NEED_CSD`).
pub const MC_API_QUIRKS_NEED_CSD: u32 = 0x1;
/// Video decoder ignores slice/stride padding (`MC_API_VIDEO_QUIRKS_IGNORE_PADDING`).
pub const MC_API_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
/// Video decoder supports interlaced streams (`MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED`).
pub const MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
/// Audio decoder requires explicit channel configuration (`MC_API_AUDIO_QUIRKS_NEED_CHANNELS`).
pub const MC_API_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;

// MediaCodec-only QUIRKS:
/// Video decoder supports adaptive playback (`MC_API_VIDEO_QUIRKS_ADAPTIVE`).
pub const MC_API_VIDEO_QUIRKS_ADAPTIVE: u32 = 0x1000;
/// Video decoder ignores configured frame size (`MC_API_VIDEO_QUIRKS_IGNORE_SIZE`).
pub const MC_API_VIDEO_QUIRKS_IGNORE_SIZE: u32 = 0x2000;

/// Bitmask wrapper for MediaCodec decoder quirks (`MC_API_*_QUIRKS*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct McApiQuirks(pub u32);

impl McApiQuirks {
    pub const NONE: Self = Self(MC_API_NO_QUIRKS);
    pub const NEED_CSD: Self = Self(MC_API_QUIRKS_NEED_CSD);
    pub const VIDEO_IGNORE_PADDING: Self = Self(MC_API_VIDEO_QUIRKS_IGNORE_PADDING);
    pub const VIDEO_SUPPORT_INTERLACED: Self = Self(MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED);
    pub const AUDIO_NEED_CHANNELS: Self = Self(MC_API_AUDIO_QUIRKS_NEED_CHANNELS);
    pub const VIDEO_ADAPTIVE: Self = Self(MC_API_VIDEO_QUIRKS_ADAPTIVE);
    pub const VIDEO_IGNORE_SIZE: Self = Self(MC_API_VIDEO_QUIRKS_IGNORE_SIZE);

    /// Creates a quirk mask from raw bitflags.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw bitflags.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if no quirks are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Inserts all bits from `other` into `self`.
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Clears all bits in `other` from `self`.
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for McApiQuirks {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for McApiQuirks {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for McApiQuirks {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for McApiQuirks {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// MediaFormat color range (`enum mc_media_format_color_range_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum McMediaFormatColorRange {
    #[default]
    Unspecified = 0x0,
    Full = 0x1,
    Limited = 0x2,
}

impl TryFrom<i32> for McMediaFormatColorRange {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0x0 => Ok(Self::Unspecified),
            0x1 => Ok(Self::Full),
            0x2 => Ok(Self::Limited),
            other => Err(VlcError::InvalidArg(format!(
                "unknown MediaFormat color range: {other}"
            ))),
        }
    }
}

/// MediaFormat color standard (`enum mc_media_format_color_standard_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum McMediaFormatColorStandard {
    #[default]
    Unspecified = 0x0,
    Bt709 = 0x1,
    Bt601_625 = 0x2,
    Bt601_625Unadjusted = 0x3,
    Bt601_525 = 0x4,
    Bt601_525_240M = 0x5,
    Bt2020Nc = 0x6,
    Bt2020 = 0x7,
    Bt470M = 0x8,
    Film = 0x9,
}

impl TryFrom<i32> for McMediaFormatColorStandard {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0x0 => Ok(Self::Unspecified),
            0x1 => Ok(Self::Bt709),
            0x2 => Ok(Self::Bt601_625),
            0x3 => Ok(Self::Bt601_625Unadjusted),
            0x4 => Ok(Self::Bt601_525),
            0x5 => Ok(Self::Bt601_525_240M),
            0x6 => Ok(Self::Bt2020Nc),
            0x7 => Ok(Self::Bt2020),
            0x8 => Ok(Self::Bt470M),
            0x9 => Ok(Self::Film),
            other => Err(VlcError::InvalidArg(format!(
                "unknown MediaFormat color standard: {other}"
            ))),
        }
    }
}

/// MediaFormat color transfer characteristics (`enum mc_media_format_color_transfer_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum McMediaFormatColorTransfer {
    #[default]
    Unspecified = 0x0,
    Linear = 0x1,
    Srgb = 0x2,
    Bt709 = 0x3,
    Gamma22 = 0x4,
    Gamma28 = 0x5,
    St2084 = 0x6,
    Hlg = 0x7,
}

impl TryFrom<i32> for McMediaFormatColorTransfer {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0x0 => Ok(Self::Unspecified),
            0x1 => Ok(Self::Linear),
            0x2 => Ok(Self::Srgb),
            0x3 => Ok(Self::Bt709),
            0x4 => Ok(Self::Gamma22),
            0x5 => Ok(Self::Gamma28),
            0x6 => Ok(Self::St2084),
            0x7 => Ok(Self::Hlg),
            other => Err(VlcError::InvalidArg(format!(
                "unknown MediaFormat color transfer: {other}"
            ))),
        }
    }
}

/// Video color metadata (`struct mc_video_color_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct McVideoColorInfo {
    pub range: McMediaFormatColorRange,
    pub standard: McMediaFormatColorStandard,
    pub transfer: McMediaFormatColorTransfer,
}

/// Discriminator tag for [`McApiOut`] (`MC_OUT_TYPE_BUF` / `MC_OUT_TYPE_CONF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum McOutType {
    Buf,
    Conf,
}

/// Decoded output buffer descriptor (`mc_api_out::buf`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct McApiOutBuf {
    pub i_index: i32,
    pub i_ts: VlcTick,
    pub data: Vec<u8>,
}

impl McApiOutBuf {
    /// Returns the buffer byte length (`i_size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

/// Video output configuration descriptor (`mc_api_out::conf::video`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiOutVideoConf {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub slice_height: u32,
    pub pixel_format: i32,
    pub crop_left: i32,
    pub crop_top: i32,
    pub crop_right: i32,
    pub crop_bottom: i32,
    pub color: McVideoColorInfo,
}

impl McApiOutVideoConf {
    /// Computes effective display `(width, height)` honoring inclusive crop bounds when valid.
    pub fn cropped_dimensions(&self) -> (u32, u32) {
        let cropped_w = if self.crop_left >= 0 && self.crop_right > self.crop_left {
            let span = (self.crop_right as i64 - self.crop_left as i64 + 1) as u64;
            u32::try_from(span).unwrap_or(self.width)
        } else {
            self.width
        };
        let cropped_h = if self.crop_top >= 0 && self.crop_bottom > self.crop_top {
            let span = (self.crop_bottom as i64 - self.crop_top as i64 + 1) as u64;
            u32::try_from(span).unwrap_or(self.height)
        } else {
            self.height
        };
        (cropped_w, cropped_h)
    }
}

/// Audio output configuration descriptor (`mc_api_out::conf::audio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiOutAudioConf {
    pub channel_count: i32,
    pub channel_mask: i32,
    pub sample_rate: i32,
}

/// Format-change configuration union (`mc_api_out::conf`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum McApiOutConf {
    Video(McApiOutVideoConf),
    Audio(McApiOutAudioConf),
}

/// Output payload union (`mc_api_out` anonymous union).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McApiOutPayload {
    Buf(McApiOutBuf),
    Conf(McApiOutConf),
}

/// Output event returned by `get_out` (`struct mc_api_out`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McApiOut {
    pub b_eos: bool,
    pub payload: McApiOutPayload,
}

impl McApiOut {
    /// Returns the output event type (`MC_OUT_TYPE_BUF` vs `MC_OUT_TYPE_CONF`).
    pub fn out_type(&self) -> McOutType {
        match self.payload {
            McApiOutPayload::Buf(_) => McOutType::Buf,
            McApiOutPayload::Conf(_) => McOutType::Conf,
        }
    }

    /// Creates a buffer output event.
    pub fn buffer(index: i32, ts: VlcTick, data: Vec<u8>, eos: bool) -> Self {
        Self {
            b_eos: eos,
            payload: McApiOutPayload::Buf(McApiOutBuf {
                i_index: index,
                i_ts: ts,
                data,
            }),
        }
    }

    /// Creates a video configuration output event.
    pub fn video_conf(conf: McApiOutVideoConf, eos: bool) -> Self {
        Self {
            b_eos: eos,
            payload: McApiOutPayload::Conf(McApiOutConf::Video(conf)),
        }
    }

    /// Creates an audio configuration output event.
    pub fn audio_conf(conf: McApiOutAudioConf, eos: bool) -> Self {
        Self {
            b_eos: eos,
            payload: McApiOutPayload::Conf(McApiOutConf::Audio(conf)),
        }
    }
}

/// Video decoder configuration arguments (`mc_api_args::video`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiVideoArgs {
    /// Opaque handle representing `void *p_surface` (Android surface/ANativeWindow identifier).
    pub surface_id: Option<u64>,
    pub i_width: i32,
    pub i_height: i32,
    pub i_angle: i32,
    pub b_tunneled_playback: bool,
    pub b_adaptive_playback: bool,
    pub b_low_latency: bool,
    pub color: McVideoColorInfo,
}

/// Audio decoder configuration arguments (`mc_api_args::audio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiAudioArgs {
    pub i_sample_rate: i32,
    pub i_channel_count: i32,
}

/// Decoder configuration arguments (`union mc_api_args`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum McApiArgs {
    Video(McApiVideoArgs),
    Audio(McApiAudioArgs),
}

/// Typed result of `dequeue_in` / `dequeue_out`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum McDequeueResult {
    /// Dequeued buffer index (`>= 0`).
    BufferIndex(u32),
    /// Timed out without a buffer (`MC_API_INFO_TRYAGAIN`).
    TryAgain,
    /// Output format changed (`MC_API_INFO_OUTPUT_FORMAT_CHANGED`).
    OutputFormatChanged,
    /// Output buffers changed (`MC_API_INFO_OUTPUT_BUFFERS_CHANGED`).
    OutputBuffersChanged,
}

impl McDequeueResult {
    /// Converts a raw C `dequeue_in` / `dequeue_out` integer return code.
    pub fn from_raw(code: i32) -> VlcResult<Self> {
        if code >= 0 {
            Ok(Self::BufferIndex(code as u32))
        } else {
            match code {
                MC_API_INFO_TRYAGAIN => Ok(Self::TryAgain),
                MC_API_INFO_OUTPUT_FORMAT_CHANGED => Ok(Self::OutputFormatChanged),
                MC_API_INFO_OUTPUT_BUFFERS_CHANGED => Ok(Self::OutputBuffersChanged),
                MC_API_ERROR => Err(VlcError::Generic("MediaCodec API error".into())),
                other => Err(VlcError::Generic(format!(
                    "unexpected MediaCodec dequeue status code: {other}"
                ))),
            }
        }
    }

    /// Converts back into the raw C integer return code.
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::BufferIndex(idx) => idx as i32,
            Self::TryAgain => MC_API_INFO_TRYAGAIN,
            Self::OutputFormatChanged => MC_API_INFO_OUTPUT_FORMAT_CHANGED,
            Self::OutputBuffersChanged => MC_API_INFO_OUTPUT_BUFFERS_CHANGED,
        }
    }
}

/// Typed result of `get_out` (`1` valid, `0` unchanged, `MC_API_ERROR` -> `Err`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McGetOutResult {
    /// Output descriptor is populated (`1`).
    Valid(McApiOut),
    /// Output state is unchanged (`0`).
    Unchanged,
}

/// Mutable state and metadata fields of `struct mc_api`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct McApiState {
    // Set before init:
    pub psz_mime: String,
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,

    // Set after prepare:
    pub i_quirks: McApiQuirks,
    pub psz_name: Option<String>,
    pub b_support_rotation: bool,

    pub b_started: bool,
    pub b_direct_rendering: bool,
}

impl McApiState {
    /// Initializes pre-prepare metadata for a stream category, MIME type, and codec fourcc.
    pub fn new(mime: impl Into<String>, category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            psz_mime: mime.into(),
            i_cat: category,
            i_codec: codec,
            i_quirks: McApiQuirks::NONE,
            psz_name: None,
            b_support_rotation: false,
            b_started: false,
            b_direct_rendering: false,
        }
    }
}

/// Backend operations table corresponding to `struct mc_api` function pointers and `mc_api_sys`.
pub trait McApiBackend: Send {
    /// Releases backend resources (`clean`).
    fn clean(&mut self, state: &mut McApiState);

    /// Probes and prepares a MediaCodec instance (`prepare`).
    fn prepare(
        &mut self,
        state: &mut McApiState,
        i_profile: i32,
        b_hardware_only: bool,
    ) -> VlcResult<()>;

    /// Configures the underlying decoder (`configure_decoder`).
    fn configure_decoder(&mut self, state: &mut McApiState, args: &McApiArgs) -> VlcResult<()>;

    /// Starts the codec (`start`).
    fn start(&mut self, state: &mut McApiState) -> VlcResult<()>;

    /// Stops the codec (`stop`).
    fn stop(&mut self, state: &mut McApiState) -> VlcResult<()>;

    /// Flushes queued input and output buffers (`flush`).
    fn flush(&mut self, state: &mut McApiState) -> VlcResult<()>;

    /// Dequeues an available input buffer index (`dequeue_in`).
    fn dequeue_in(&mut self, state: &McApiState, i_timeout: VlcTick) -> VlcResult<McDequeueResult>;

    /// Dequeues an available output buffer index or info status (`dequeue_out`).
    fn dequeue_out(&mut self, state: &McApiState, i_timeout: VlcTick) -> VlcResult<McDequeueResult>;

    /// Queues an input buffer or CSD config buffer (`queue_in`).
    fn queue_in(
        &mut self,
        state: &mut McApiState,
        i_index: usize,
        buf: &[u8],
        i_ts: VlcTick,
        b_config: bool,
    ) -> VlcResult<()>;

    /// Retrieves output buffer data or format change info (`get_out`).
    ///
    /// `i_index` must be `>= 0`, [`MC_API_INFO_OUTPUT_FORMAT_CHANGED`], or
    /// [`MC_API_INFO_OUTPUT_BUFFERS_CHANGED`].
    fn get_out(&mut self, state: &mut McApiState, i_index: i32) -> VlcResult<McGetOutResult>;

    /// Releases an output buffer, optionally rendering it (`release_out`).
    fn release_out(
        &mut self,
        state: &mut McApiState,
        i_index: usize,
        b_render: bool,
    ) -> VlcResult<()>;

    /// Renders an output buffer at a specific presentation timestamp in nanoseconds (`release_out_ts`).
    fn release_out_ts(
        &mut self,
        state: &mut McApiState,
        i_index: usize,
        i_ts_ns: i64,
    ) -> VlcResult<()>;
}

/// Safe MediaCodec API handle (`struct mc_api`).
pub struct McApi {
    pub state: McApiState,
    backend: Option<Box<dyn McApiBackend>>,
}

/// Backend initializer callback signature (`typedef int (*pf_MediaCodecApi_init)(mc_api*);`).
pub type PfMediaCodecApiInit = fn(&mut McApi) -> VlcResult<()>;

impl McApi {
    /// Creates an uninitialized [`McApi`] handle with pre-init codec metadata.
    pub fn new(mime: impl Into<String>, category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            state: McApiState::new(mime, category, codec),
            backend: None,
        }
    }

    /// Runs a backend initializer (`pf_MediaCodecApi_init`, e.g. `MediaCodecNdk_Init`).
    pub fn init_with(&mut self, init_fn: PfMediaCodecApiInit) -> VlcResult<()> {
        init_fn(self)
    }

    /// Attaches a concrete [`McApiBackend`] implementation (equivalent to setting `p_sys` + vtable).
    pub fn attach_backend(&mut self, backend: Box<dyn McApiBackend>) {
        self.backend = Some(backend);
    }

    /// Returns `true` if a backend has been attached.
    pub fn has_backend(&self) -> bool {
        self.backend.is_some()
    }

    /// Releases and detaches the backend (`clean`).
    pub fn clean(&mut self) {
        if let Some(mut backend) = self.backend.take() {
            backend.clean(&mut self.state);
        }
        self.state.b_started = false;
    }

    /// Prepares the codec for the given profile and hardware preference (`prepare`).
    pub fn prepare(&mut self, profile: i32, hardware_only: bool) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.prepare(&mut self.state, profile, hardware_only)
    }

    /// Configures the decoder (`configure_decoder`), verifying category matches `args`.
    pub fn configure_decoder(&mut self, args: &McApiArgs) -> VlcResult<()> {
        match (self.state.i_cat, args) {
            (EsCategory::Video, McApiArgs::Video(_))
            | (EsCategory::Audio, McApiArgs::Audio(_)) => {}
            (cat, _) => {
                return Err(VlcError::InvalidArg(format!(
                    "decoder args do not match stream category {cat:?}"
                )));
            }
        }
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.configure_decoder(&mut self.state, args)
    }

    /// Starts the decoder (`start`).
    pub fn start(&mut self) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.start(&mut self.state)?;
        self.state.b_started = true;
        Ok(())
    }

    /// Stops the decoder (`stop`).
    pub fn stop(&mut self) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.stop(&mut self.state)?;
        self.state.b_started = false;
        Ok(())
    }

    /// Flushes the decoder (`flush`).
    pub fn flush(&mut self) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.flush(&mut self.state)
    }

    /// Dequeues an input buffer index (`dequeue_in`).
    pub fn dequeue_in(&mut self, timeout: VlcTick) -> VlcResult<McDequeueResult> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.dequeue_in(&self.state, timeout)
    }

    /// Dequeues an output buffer index or info code (`dequeue_out`).
    pub fn dequeue_out(&mut self, timeout: VlcTick) -> VlcResult<McDequeueResult> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.dequeue_out(&self.state, timeout)
    }

    /// Queues an input buffer (`queue_in`).
    pub fn queue_in(
        &mut self,
        index: usize,
        buf: &[u8],
        ts: VlcTick,
        is_config: bool,
    ) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.queue_in(&mut self.state, index, buf, ts, is_config)
    }

    /// Reads output buffer or format-change descriptor (`get_out`).
    pub fn get_out(&mut self, index: i32) -> VlcResult<McGetOutResult> {
        if index < 0
            && index != MC_API_INFO_OUTPUT_FORMAT_CHANGED
            && index != MC_API_INFO_OUTPUT_BUFFERS_CHANGED
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid get_out index: {index}"
            )));
        }
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.get_out(&mut self.state, index)
    }

    /// Releases an output buffer (`release_out`).
    pub fn release_out(&mut self, index: usize, render: bool) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.release_out(&mut self.state, index, render)
    }

    /// Releases and renders an output buffer at `ts_ns` nanoseconds (`release_out_ts`).
    pub fn release_out_ts(&mut self, index: usize, ts_ns: i64) -> VlcResult<()> {
        let backend = self
            .backend
            .as_mut()
            .ok_or_else(|| VlcError::Generic("MediaCodec backend not initialized".into()))?;
        backend.release_out_ts(&mut self.state, index, ts_ns)
    }
}

/// Parameters for resolving a MediaCodec implementation name (`MediaCodec_GetName`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaCodecNameQuery<'a> {
    pub codec: VlcFourcc,
    pub mime: &'a str,
    pub profile: i32,
    pub hardware_only: bool,
}

/// Resolved codec name and associated quirks returned by [`MediaCodecPlatform::get_name`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaCodecNameMatch {
    pub name: String,
    pub quirks: McApiQuirks,
}

/// Platform service contract covering `MediaCodecNdk_Init` and `MediaCodec_GetName`.
pub trait MediaCodecPlatform {
    /// Initializes an [`McApi`] handle using the NDK backend (`MediaCodecNdk_Init`).
    fn ndk_init(&self, api: &mut McApi) -> VlcResult<()>;

    /// Resolves a matching MediaCodec component name and quirks (`MediaCodec_GetName`).
    fn get_name(&self, query: &MediaCodecNameQuery<'_>) -> VlcResult<MediaCodecNameMatch>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        queued: Vec<(usize, Vec<u8>, VlcTick, bool)>,
        released: Vec<(usize, bool, Option<i64>)>,
        next_out: Option<McApiOut>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                queued: Vec::new(),
                released: Vec::new(),
                next_out: None,
            }
        }
    }

    impl McApiBackend for MockBackend {
        fn clean(&mut self, state: &mut McApiState) {
            state.psz_name = None;
        }

        fn prepare(
            &mut self,
            state: &mut McApiState,
            _i_profile: i32,
            _b_hardware_only: bool,
        ) -> VlcResult<()> {
            state.psz_name = Some("OMX.google.h264.decoder".into());
            state.i_quirks = McApiQuirks::VIDEO_ADAPTIVE | McApiQuirks::NEED_CSD;
            state.b_support_rotation = true;
            Ok(())
        }

        fn configure_decoder(
            &mut self,
            state: &mut McApiState,
            args: &McApiArgs,
        ) -> VlcResult<()> {
            if let McApiArgs::Video(v) = args {
                state.b_direct_rendering = v.surface_id.is_some();
            }
            Ok(())
        }

        fn start(&mut self, _state: &mut McApiState) -> VlcResult<()> {
            Ok(())
        }

        fn stop(&mut self, _state: &mut McApiState) -> VlcResult<()> {
            Ok(())
        }

        fn flush(&mut self, _state: &mut McApiState) -> VlcResult<()> {
            self.queued.clear();
            Ok(())
        }

        fn dequeue_in(
            &mut self,
            _state: &McApiState,
            _i_timeout: VlcTick,
        ) -> VlcResult<McDequeueResult> {
            Ok(McDequeueResult::BufferIndex(0))
        }

        fn dequeue_out(
            &mut self,
            _state: &McApiState,
            _i_timeout: VlcTick,
        ) -> VlcResult<McDequeueResult> {
            if self.next_out.is_some() {
                Ok(McDequeueResult::BufferIndex(2))
            } else {
                Ok(McDequeueResult::TryAgain)
            }
        }

        fn queue_in(
            &mut self,
            _state: &mut McApiState,
            i_index: usize,
            buf: &[u8],
            i_ts: VlcTick,
            b_config: bool,
        ) -> VlcResult<()> {
            self.queued.push((i_index, buf.to_vec(), i_ts, b_config));
            Ok(())
        }

        fn get_out(&mut self, _state: &mut McApiState, i_index: i32) -> VlcResult<McGetOutResult> {
            if i_index == MC_API_INFO_OUTPUT_FORMAT_CHANGED {
                return Ok(McGetOutResult::Valid(McApiOut::video_conf(
                    McApiOutVideoConf {
                        width: 1920,
                        height: 1088,
                        stride: 1920,
                        slice_height: 1088,
                        pixel_format: 0x15,
                        crop_left: 0,
                        crop_top: 0,
                        crop_right: 1919,
                        crop_bottom: 1079,
                        color: McVideoColorInfo {
                            range: McMediaFormatColorRange::Limited,
                            standard: McMediaFormatColorStandard::Bt709,
                            transfer: McMediaFormatColorTransfer::Bt709,
                        },
                    },
                    false,
                )));
            }
            match self.next_out.take() {
                Some(out) => Ok(McGetOutResult::Valid(out)),
                None => Ok(McGetOutResult::Unchanged),
            }
        }

        fn release_out(
            &mut self,
            _state: &mut McApiState,
            i_index: usize,
            b_render: bool,
        ) -> VlcResult<()> {
            self.released.push((i_index, b_render, None));
            Ok(())
        }

        fn release_out_ts(
            &mut self,
            _state: &mut McApiState,
            i_index: usize,
            i_ts_ns: i64,
        ) -> VlcResult<()> {
            self.released.push((i_index, true, Some(i_ts_ns)));
            Ok(())
        }
    }

    fn init_mock(api: &mut McApi) -> VlcResult<()> {
        api.attach_backend(Box::new(MockBackend::new()));
        Ok(())
    }

    #[test]
    fn quirks_and_status_codes_match_upstream_constants() {
        let mut quirks = McApiQuirks::NONE;
        assert!(quirks.is_empty());
        quirks |= McApiQuirks::NEED_CSD | McApiQuirks::VIDEO_ADAPTIVE;
        assert_eq!(
            quirks.bits(),
            MC_API_QUIRKS_NEED_CSD | MC_API_VIDEO_QUIRKS_ADAPTIVE
        );
        assert!(quirks.contains(McApiQuirks::NEED_CSD));
        assert!(!quirks.contains(McApiQuirks::VIDEO_IGNORE_SIZE));
        quirks.remove(McApiQuirks::NEED_CSD);
        assert_eq!(quirks, McApiQuirks::VIDEO_ADAPTIVE);

        assert_eq!(
            McDequeueResult::from_raw(MC_API_INFO_TRYAGAIN).unwrap(),
            McDequeueResult::TryAgain
        );
        assert_eq!(
            McDequeueResult::from_raw(MC_API_INFO_OUTPUT_FORMAT_CHANGED).unwrap(),
            McDequeueResult::OutputFormatChanged
        );
        assert_eq!(
            McDequeueResult::from_raw(MC_API_INFO_OUTPUT_BUFFERS_CHANGED).unwrap(),
            McDequeueResult::OutputBuffersChanged
        );
        assert_eq!(
            McDequeueResult::from_raw(7).unwrap(),
            McDequeueResult::BufferIndex(7)
        );
        assert_eq!(
            McDequeueResult::OutputFormatChanged.to_raw(),
            MC_API_INFO_OUTPUT_FORMAT_CHANGED
        );
        assert!(McDequeueResult::from_raw(MC_API_ERROR).is_err());
    }

    #[test]
    fn color_enums_roundtrip_and_reject_invalid_values() {
        assert_eq!(
            McMediaFormatColorRange::try_from(0x2).unwrap(),
            McMediaFormatColorRange::Limited
        );
        assert_eq!(
            McMediaFormatColorStandard::try_from(0x6).unwrap(),
            McMediaFormatColorStandard::Bt2020Nc
        );
        assert_eq!(
            McMediaFormatColorTransfer::try_from(0x7).unwrap(),
            McMediaFormatColorTransfer::Hlg
        );
        assert!(McMediaFormatColorRange::try_from(99).is_err());
        assert!(McMediaFormatColorStandard::try_from(-1).is_err());
        assert!(McMediaFormatColorTransfer::try_from(8).is_err());
    }

    #[test]
    fn api_lifecycle_and_crop_calculation_work() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let mut api = McApi::new("video/avc", EsCategory::Video, h264);
        assert!(!api.has_backend());
        assert!(api.start().is_err());

        api.init_with(init_mock).unwrap();
        assert!(api.has_backend());
        api.prepare(0, true).unwrap();
        assert_eq!(
            api.state.psz_name.as_deref(),
            Some("OMX.google.h264.decoder")
        );

        let bad_args = McApiArgs::Audio(McApiAudioArgs {
            i_sample_rate: 48_000,
            i_channel_count: 2,
        });
        assert!(api.configure_decoder(&bad_args).is_err());

        let video_args = McApiArgs::Video(McApiVideoArgs {
            surface_id: Some(0xDEAD_BEEF),
            i_width: 1920,
            i_height: 1080,
            i_angle: 0,
            b_tunneled_playback: false,
            b_adaptive_playback: true,
            b_low_latency: true,
            color: McVideoColorInfo::default(),
        });
        api.configure_decoder(&video_args).unwrap();
        assert!(api.state.b_direct_rendering);

        api.start().unwrap();
        assert!(api.state.b_started);

        let idx = match api.dequeue_in(vlc_tick_from_ms(10)).unwrap() {
            McDequeueResult::BufferIndex(i) => i as usize,
            other => panic!("unexpected dequeue_in result: {other:?}"),
        };
        api.queue_in(idx, &[0x00, 0x00, 0x00, 0x01, 0x67], VLC_TICK_0, true)
            .unwrap();

        match api.get_out(MC_API_INFO_OUTPUT_FORMAT_CHANGED).unwrap() {
            McGetOutResult::Valid(out) => {
                assert_eq!(out.out_type(), McOutType::Conf);
                if let McApiOutPayload::Conf(McApiOutConf::Video(conf)) = out.payload {
                    assert_eq!(conf.cropped_dimensions(), (1920, 1080));
                } else {
                    panic!("expected video conf");
                }
            }
            McGetOutResult::Unchanged => panic!("expected format change output"),
        }

        assert!(api.get_out(-99).is_err());

        api.release_out_ts(0, 1_000_000).unwrap();
        api.flush().unwrap();
        api.stop().unwrap();
        assert!(!api.state.b_started);
        api.clean();
        assert!(!api.has_backend());
    }

    #[test]
    fn output_descriptors_and_audio_conf_work() {
        let buf_out = McApiOut::buffer(3, VLC_TICK_0, vec![1, 2, 3, 4], true);
        assert_eq!(buf_out.out_type(), McOutType::Buf);
        assert!(buf_out.b_eos);
        match &buf_out.payload {
            McApiOutPayload::Buf(buf) => {
                assert_eq!(buf.i_index, 3);
                assert_eq!(buf.i_ts, VLC_TICK_0);
                assert_eq!(buf.size(), 4);
            }
            McApiOutPayload::Conf(_) => panic!("expected buffer output"),
        }

        let audio_out = McApiOut::audio_conf(
            McApiOutAudioConf {
                channel_count: 2,
                channel_mask: 0x3,
                sample_rate: 48_000,
            },
            false,
        );
        assert_eq!(audio_out.out_type(), McOutType::Conf);
        assert!(!audio_out.b_eos);
    }
}
