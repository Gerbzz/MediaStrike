//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/opensles.c`.
//!
//! Original C module: `opensles_android.c : audio output for android native code`
//! Copyright (C) 2011-2012 VideoLAN
//! Authors: Dominique Martinet, Hugo Beauzée-Luyssen, Rafaël Carré
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of OpenSL ES buffers queued concurrently.
pub const OPENSLES_BUFFERS: usize = 255;

/// Duration of each OpenSL ES buffer unit (10 ms).
///
/// 10 ms of precision when measuring latency is sufficient; with 255 buffers,
/// up to 2.55 s of audio can be buffered.
pub const OPENSLES_BUFLEN: VlcTick = vlc_tick_from_ms(10);

/// Minimum audio output preparation period (`AOUT_MIN_PREPARE_TIME`, 40 ms).
pub const AOUT_MIN_PREPARE_TIME: VlcTick = vlc_tick_from_ms(40);

/// Module metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "OpenSLES audio output";
pub const MODULE_SHORTNAME: &str = "OpenSLES";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 170;
pub const MODULE_SHORTCUTS: &[&str] = &["opensles", "android"];

/// OpenSL ES result code (`SLresult`).
pub type SlResult = u32;

pub const SL_RESULT_SUCCESS: SlResult = 0;
pub const SL_RESULT_PRECONDITIONS_VIOLATED: SlResult = 1;
pub const SL_RESULT_PARAMETER_INVALID: SlResult = 2;
pub const SL_RESULT_MEMORY_FAILURE: SlResult = 3;
pub const SL_RESULT_RESOURCE_ERROR: SlResult = 4;
pub const SL_RESULT_BUFFER_INSUFFICIENT: SlResult = 7;
pub const SL_RESULT_CONTENT_UNSUPPORTED: SlResult = 9;
pub const SL_RESULT_UNKNOWN_ERROR: SlResult = 13;

/// Minimum OpenSL ES volume attenuation in millibels (`SL_MILLIBEL_MIN`).
pub const SL_MILLIBEL_MIN: i32 = -32768;

/// OpenSL ES PCM / locator constants.
pub const SL_DATAFORMAT_PCM: u32 = 2;
pub const SL_PCMSAMPLEFORMAT_FIXED_16: u16 = 0x0010;
pub const SL_SPEAKER_FRONT_LEFT: u32 = 0x0000_0001;
pub const SL_SPEAKER_FRONT_RIGHT: u32 = 0x0000_0002;
pub const SL_BYTEORDER_LITTLEENDIAN: u32 = 2;
pub const SL_DATALOCATOR_ANDROIDSIMPLEBUFFERQUEUE: u32 = 0x8000_07BD;
pub const SL_DATALOCATOR_OUTPUTMIX: u32 = 4;

/// VLC audio channel mask constants (`vlc_aout.h`).
pub const AOUT_CHAN_LEFT: u16 = 0x0002;
pub const AOUT_CHAN_RIGHT: u16 = 0x0004;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// VLC linear PCM FourCC constants (`vlc_fourcc.h`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Mirror of `audio_sample_format_t` fields used by `opensles.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub channels: u8,
    pub channel_type: AudioChannelType,
    pub bitspersample: u8,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_S16N,
            rate: 44_100,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
            channel_type: AudioChannelType::Bitmap,
            bitspersample: 16,
            bytes_per_frame: 4,
            frame_length: 1,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of channels (`aout_FormatNbChannels`).
    pub fn nb_channels(&self) -> u8 {
        if self.physical_channels != 0 {
            self.physical_channels.count_ones() as u8
        } else {
            self.channels
        }
    }

    /// Returns `true` if the format is linear PCM (`AOUT_FMT_LINEAR`).
    pub fn is_linear(&self) -> bool {
        matches!(
            self.format,
            VLC_CODEC_U8
                | VLC_CODEC_S8
                | VLC_CODEC_U16L
                | VLC_CODEC_U16B
                | VLC_CODEC_S16L
                | VLC_CODEC_S16B
                | VLC_CODEC_S24L
                | VLC_CODEC_S24B
                | VLC_CODEC_S32L
                | VLC_CODEC_S32B
                | VLC_CODEC_FL32
                | VLC_CODEC_FL64
        )
    }

    /// Updates derived channel count and sample stride fields (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let nb = self.nb_channels();
        self.channels = nb;
        let bits = match self.format {
            VLC_CODEC_U8 | VLC_CODEC_S8 => 8,
            VLC_CODEC_U16L | VLC_CODEC_U16B | VLC_CODEC_S16L | VLC_CODEC_S16B => 16,
            VLC_CODEC_S24L | VLC_CODEC_S24B => 24,
            VLC_CODEC_S32L | VLC_CODEC_S32B | VLC_CODEC_FL32 => 32,
            VLC_CODEC_FL64 => 64,
            _ => self.bitspersample,
        };
        self.bitspersample = bits;
        self.frame_length = 1;
        self.bytes_per_frame = u32::from(nb) * (u32::from(bits) / 8);
    }
}

/// Returns the fixed output bytes per sample for S16 stereo (`bytesPerSample()`).
#[inline]
pub const fn bytes_per_sample() -> usize {
    2 /* S16 */ * 2 /* stereo */
}

/// Converts a VLC tick duration to sample count at `rate` Hz (`samples_from_vlc_tick`).
#[inline]
pub fn samples_from_vlc_tick(tick: VlcTick, rate: u32) -> usize {
    if tick <= 0 || rate == 0 {
        return 0;
    }
    let num = (tick as i128) * (rate as i128);
    (num / (CLOCK_FREQ as i128)) as usize
}

/// Converts a sample count at `rate` Hz to a VLC tick duration (`vlc_tick_from_samples`).
#[inline]
pub fn vlc_tick_from_samples(samples: usize, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    let num = (samples as i128) * (CLOCK_FREQ as i128);
    (num / (rate as i128)) as VlcTick
}

/// Converts a linear UI volume `[0.0, ..]` into OpenSL ES millibels (`VolumeSet`).
///
/// Applies the cubic perception curve (`vol^3`) and converts linear amplitude
/// to millibels (`round(2000 * log10(vol))`), clamped to `[SL_MILLIBEL_MIN, 0]`.
pub fn volume_to_millibels(vol: f32) -> i16 {
    if !vol.is_finite() || vol <= 0.0 {
        return SL_MILLIBEL_MIN as i16;
    }
    let linear = vol * vol * vol;
    if linear <= 0.0 {
        return SL_MILLIBEL_MIN as i16;
    }
    let mb_f = 2000.0_f32 * linear.log10();
    let mb = if !mb_f.is_finite() {
        if mb_f.is_sign_negative() {
            SL_MILLIBEL_MIN
        } else {
            0
        }
    } else {
        mb_f.round() as i32
    };
    mb.clamp(SL_MILLIBEL_MIN, 0) as i16
}

/// OpenSL ES interface identifiers resolved via `dlsym` in `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SlInterfaceId {
    Engine,
    AndroidSimpleBufferQueue,
    Volume,
    Play,
}

/// OpenSL ES play state (`SL_PLAYSTATE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SlPlayState {
    #[default]
    Stopped = 1,
    Paused = 2,
    Playing = 3,
}

/// OpenSL ES buffer queue locator (`SLDataLocator_AndroidSimpleBufferQueue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SlDataLocatorAndroidSimpleBufferQueue {
    pub locator_type: u32,
    pub num_buffers: u32,
}

/// OpenSL ES output mix locator (`SLDataLocator_OutputMix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SlDataLocatorOutputMix {
    pub locator_type: u32,
}

/// OpenSL ES PCM format descriptor (`SLDataFormat_PCM`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SlDataFormatPcm {
    pub format_type: u32,
    pub num_channels: u32,
    /// Sampling rate in millihertz (`rate * 1000`).
    pub samples_per_sec: u32,
    pub bits_per_sample: u16,
    pub container_size: u16,
    pub channel_mask: u32,
    pub endianness: u32,
}

/// OpenSL ES buffer queue state (`SLAndroidSimpleBufferQueueState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SlAndroidSimpleBufferQueueState {
    pub count: u32,
    pub index: u32,
}

/// Safe abstraction over the OpenSL ES native API (`libOpenSLES.so`).
pub trait OpenSlEsBackend {
    /// Creates and realizes the OpenSL ES engine and obtains `SLEngineItf`.
    fn create_and_realize_engine(&mut self) -> SlResult;
    /// Creates and realizes the output mix object.
    fn create_and_realize_output_mix(&mut self, interfaces: &[(SlInterfaceId, bool)]) -> SlResult;
    /// Creates, realizes, and fetches interfaces for an audio player.
    fn create_audio_player(
        &mut self,
        loc_bufq: &SlDataLocatorAndroidSimpleBufferQueue,
        format_pcm: &SlDataFormatPcm,
        loc_outmix: &SlDataLocatorOutputMix,
        interfaces: &[(SlInterfaceId, bool)],
    ) -> SlResult;
    /// Destroys the audio player object and releases player interfaces.
    fn destroy_audio_player(&mut self);
    /// Destroys the output mix object.
    fn destroy_output_mix(&mut self);
    /// Destroys the OpenSL ES engine object.
    fn destroy_engine(&mut self);
    /// Sets the audio player play state (`SetPlayState`).
    fn set_play_state(&mut self, state: SlPlayState) -> SlResult;
    /// Sets the position update period in milliseconds (`SetPositionUpdatePeriod`).
    fn set_position_update_period(&mut self, period_ms: u32) -> SlResult;
    /// Sets the volume level in millibels (`SetVolumeLevel`).
    fn set_volume_level(&mut self, millibels: i16) -> SlResult;
    /// Sets mute state (`SetMute`).
    fn set_mute(&mut self, mute: bool) -> SlResult;
    /// Enqueues a PCM buffer onto the Android simple buffer queue (`Enqueue`).
    fn enqueue(&mut self, buffer: &[u8]) -> SlResult;
    /// Clears all pending buffers from the buffer queue (`Clear`).
    fn clear_buffer_queue(&mut self) -> SlResult;
    /// Queries the current buffer queue state (`GetState`).
    fn get_buffer_queue_state(&self) -> Result<SlAndroidSimpleBufferQueueState, SlResult>;
}

/// Pure-Rust stateful OpenSL ES device simulation for deterministic execution & testing.
#[derive(Debug, Clone)]
pub struct SimulatedOpenSlEsBackend {
    pub engine_created: bool,
    pub output_mix_created: bool,
    pub player_created: bool,
    pub play_state: SlPlayState,
    pub position_update_period_ms: u32,
    pub volume_millibels: i16,
    pub muted: bool,
    pub pcm_format: Option<SlDataFormatPcm>,
    pub max_buffers: u32,
    pub queue: VecDeque<Vec<u8>>,
    pub queue_index: u32,
    /// Optional whitelist of sample rates in Hz; empty means accept any positive rate.
    pub supported_rates_hz: Vec<u32>,
    /// Optional forced error for `enqueue` testing.
    pub next_enqueue_error: Option<SlResult>,
}

impl Default for SimulatedOpenSlEsBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedOpenSlEsBackend {
    pub fn new() -> Self {
        Self {
            engine_created: false,
            output_mix_created: false,
            player_created: false,
            play_state: SlPlayState::Stopped,
            position_update_period_ms: 0,
            volume_millibels: 0,
            muted: false,
            pcm_format: None,
            max_buffers: OPENSLES_BUFFERS as u32,
            queue: VecDeque::new(),
            queue_index: 0,
            supported_rates_hz: Vec::new(),
            next_enqueue_error: None,
        }
    }

    /// Simulates OpenSL ES consuming one queued buffer (invoking the played callback).
    pub fn consume_one_buffer(&mut self) -> Option<Vec<u8>> {
        let popped = self.queue.pop_front()?;
        self.queue_index = self.queue_index.wrapping_add(1);
        Some(popped)
    }
}

impl OpenSlEsBackend for SimulatedOpenSlEsBackend {
    fn create_and_realize_engine(&mut self) -> SlResult {
        self.engine_created = true;
        SL_RESULT_SUCCESS
    }

    fn create_and_realize_output_mix(&mut self, _interfaces: &[(SlInterfaceId, bool)]) -> SlResult {
        if !self.engine_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        self.output_mix_created = true;
        SL_RESULT_SUCCESS
    }

    fn create_audio_player(
        &mut self,
        loc_bufq: &SlDataLocatorAndroidSimpleBufferQueue,
        format_pcm: &SlDataFormatPcm,
        _loc_outmix: &SlDataLocatorOutputMix,
        _interfaces: &[(SlInterfaceId, bool)],
    ) -> SlResult {
        if !self.engine_created || !self.output_mix_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        let rate_hz = format_pcm.samples_per_sec / 1000;
        if rate_hz == 0 {
            return SL_RESULT_PARAMETER_INVALID;
        }
        if !self.supported_rates_hz.is_empty() && !self.supported_rates_hz.contains(&rate_hz) {
            return SL_RESULT_CONTENT_UNSUPPORTED;
        }
        self.max_buffers = loc_bufq.num_buffers;
        self.pcm_format = Some(*format_pcm);
        self.player_created = true;
        self.play_state = SlPlayState::Stopped;
        self.queue.clear();
        self.queue_index = 0;
        SL_RESULT_SUCCESS
    }

    fn destroy_audio_player(&mut self) {
        self.player_created = false;
        self.pcm_format = None;
        self.play_state = SlPlayState::Stopped;
        self.queue.clear();
    }

    fn destroy_output_mix(&mut self) {
        self.output_mix_created = false;
    }

    fn destroy_engine(&mut self) {
        self.engine_created = false;
    }

    fn set_play_state(&mut self, state: SlPlayState) -> SlResult {
        if !self.player_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        self.play_state = state;
        SL_RESULT_SUCCESS
    }

    fn set_position_update_period(&mut self, period_ms: u32) -> SlResult {
        if !self.player_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        self.position_update_period_ms = period_ms;
        SL_RESULT_SUCCESS
    }

    fn set_volume_level(&mut self, millibels: i16) -> SlResult {
        if !self.player_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        self.volume_millibels = millibels;
        SL_RESULT_SUCCESS
    }

    fn set_mute(&mut self, mute: bool) -> SlResult {
        if !self.player_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        self.muted = mute;
        SL_RESULT_SUCCESS
    }

    fn enqueue(&mut self, buffer: &[u8]) -> SlResult {
        if !self.player_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        if let Some(err) = self.next_enqueue_error.take() {
            return err;
        }
        if self.queue.len() >= self.max_buffers as usize {
            return SL_RESULT_BUFFER_INSUFFICIENT;
        }
        self.queue.push_back(buffer.to_vec());
        SL_RESULT_SUCCESS
    }

    fn clear_buffer_queue(&mut self) -> SlResult {
        if !self.player_created {
            return SL_RESULT_PRECONDITIONS_VIOLATED;
        }
        self.queue.clear();
        SL_RESULT_SUCCESS
    }

    fn get_buffer_queue_state(&self) -> Result<SlAndroidSimpleBufferQueueState, SlResult> {
        if !self.player_created {
            return Err(SL_RESULT_PRECONDITIONS_VIOLATED);
        }
        Ok(SlAndroidSimpleBufferQueueState {
            count: self.queue.len() as u32,
            index: self.queue_index,
        })
    }
}

/// Internal mutex-protected state mirroring `aout_sys_t`.
#[derive(Debug)]
struct OpenSlEsState<B: OpenSlEsBackend> {
    backend: B,
    has_volume_itf: bool,
    has_player: bool,
    buf: Vec<u8>,
    samples_per_buf: usize,
    next_buf: usize,
    rate: u32,
    started: bool,
    muted: Option<bool>,
    buffer_chain: VecDeque<VlcFrame>,
    head_offset: usize,
    samples: usize,
    last_error: Option<String>,
}

/// Pure-Rust OpenSL ES audio output module (`aout_sys_t` + `audio_output_t` callbacks).
#[derive(Debug)]
pub struct OpenSlEsAout<B: OpenSlEsBackend = SimulatedOpenSlEsBackend> {
    state: Arc<Mutex<OpenSlEsState<B>>>,
}

impl<B: OpenSlEsBackend> OpenSlEsAout<B> {
    /// Opens the OpenSL ES audio output (`Open(vlc_object_t *)`).
    ///
    /// Creates and realizes the OpenSL ES engine and output mix.
    pub fn open(mut backend: B) -> VlcResult<Self> {
        let res = backend.create_and_realize_engine();
        if res != SL_RESULT_SUCCESS {
            backend.destroy_engine();
            return Err(VlcError::Generic(format!(
                "Failed to create/realize OpenSL ES engine ({res})"
            )));
        }

        let ids1 = [(SlInterfaceId::Volume, false)];
        let res = backend.create_and_realize_output_mix(&ids1);
        if res != SL_RESULT_SUCCESS {
            backend.destroy_output_mix();
            backend.destroy_engine();
            return Err(VlcError::Generic(format!(
                "Failed to create/realize OpenSL ES output mix ({res})"
            )));
        }

        Ok(Self {
            state: Arc::new(Mutex::new(OpenSlEsState {
                backend,
                has_volume_itf: false,
                has_player: false,
                buf: Vec::new(),
                samples_per_buf: 0,
                next_buf: 0,
                rate: 0,
                started: false,
                muted: None,
                buffer_chain: VecDeque::new(),
                head_offset: 0,
                samples: 0,
                last_error: None,
            })),
        })
    }

    /// Starts playback for `fmt` (`Start(audio_output_t *, audio_sample_format_t *)`).
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if fmt.nb_channels() == 0 || !fmt.is_linear() {
            return Err(VlcError::Generic(
                "OpenSL ES requires linear PCM format with at least one channel".into(),
            ));
        }

        let mut st = self.lock_state()?;

        let loc_bufq = SlDataLocatorAndroidSimpleBufferQueue {
            locator_type: SL_DATALOCATOR_ANDROIDSIMPLEBUFFERQUEUE,
            num_buffers: OPENSLES_BUFFERS as u32,
        };
        let mut format_pcm = SlDataFormatPcm {
            format_type: SL_DATAFORMAT_PCM,
            num_channels: 2,
            samples_per_sec: fmt.rate.saturating_mul(1000),
            bits_per_sample: SL_PCMSAMPLEFORMAT_FIXED_16,
            container_size: SL_PCMSAMPLEFORMAT_FIXED_16,
            channel_mask: SL_SPEAKER_FRONT_LEFT | SL_SPEAKER_FRONT_RIGHT,
            endianness: SL_BYTEORDER_LITTLEENDIAN,
        };
        let loc_outmix = SlDataLocatorOutputMix {
            locator_type: SL_DATALOCATOR_OUTPUTMIX,
        };
        let ids2 = [
            (SlInterfaceId::AndroidSimpleBufferQueue, true),
            (SlInterfaceId::Volume, true),
        ];

        let mut result = st
            .backend
            .create_audio_player(&loc_bufq, &format_pcm, &loc_outmix, &ids2);
        if result != SL_RESULT_SUCCESS {
            // Try again with a more sensible samplerate (44.1 kHz).
            fmt.rate = 44_100;
            format_pcm.samples_per_sec = 44_100 * 1000;
            result = st
                .backend
                .create_audio_player(&loc_bufq, &format_pcm, &loc_outmix, &ids2);
        }
        if result != SL_RESULT_SUCCESS {
            st.backend.destroy_audio_player();
            return Err(VlcError::Generic(format!(
                "Failed to create audio player ({result})"
            )));
        }

        st.has_player = true;
        st.has_volume_itf = true;

        let result = st.backend.set_play_state(SlPlayState::Playing);
        if result != SL_RESULT_SUCCESS {
            st.backend.destroy_audio_player();
            st.has_player = false;
            st.has_volume_itf = false;
            return Err(VlcError::Generic(format!(
                "Failed to switch to playing state ({result})"
            )));
        }

        st.rate = fmt.rate;
        st.samples_per_buf = samples_from_vlc_tick(OPENSLES_BUFLEN, fmt.rate);
        let total_bytes = st
            .samples_per_buf
            .checked_mul(bytes_per_sample())
            .and_then(|unit| unit.checked_mul(OPENSLES_BUFFERS))
            .ok_or(VlcError::NoMem)?;
        st.buf = vec![0u8; total_bytes];
        st.started = false;
        st.next_buf = 0;
        st.buffer_chain.clear();
        st.head_offset = 0;
        st.samples = 0;
        st.last_error = None;

        // We want 16-bit signed data native endian, stereo bitmap.
        fmt.format = VLC_CODEC_S16N;
        fmt.physical_channels = AOUT_CHANS_STEREO;
        fmt.channel_type = AudioChannelType::Bitmap;

        let period_ms = ms_from_vlc_tick(AOUT_MIN_PREPARE_TIME).max(0) as u32;
        let _ = st.backend.set_position_update_period(period_ms);

        fmt.prepare();
        Ok(())
    }

    /// Stops playback and frees player resources (`Stop(audio_output_t *)`).
    pub fn stop(&mut self) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        if st.has_player {
            let _ = st.backend.set_play_state(SlPlayState::Stopped);
            let _ = st.backend.clear_buffer_queue();
            st.backend.destroy_audio_player();
        }
        st.buf.clear();
        st.buffer_chain.clear();
        st.head_offset = 0;
        st.samples = 0;
        st.started = false;
        st.has_player = false;
        st.has_volume_itf = false;
        Ok(())
    }

    /// Queues an audio frame and pushes full 10 ms units into OpenSL ES (`Play`).
    pub fn play(&mut self, frame: VlcFrame, _date: VlcTick) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        st.samples += frame.data.len() / bytes_per_sample();
        st.buffer_chain.push_back(frame);
        while Self::write_buffer_locked(&mut st) {}
        Ok(())
    }

    /// Pauses or resumes playback (`Pause`).
    pub fn pause(&mut self, pause: bool, _date: VlcTick) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        let target = if pause {
            SlPlayState::Paused
        } else {
            SlPlayState::Playing
        };
        let res = st.backend.set_play_state(target);
        if res == SL_RESULT_SUCCESS {
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "Failed to change play state ({res})"
            )))
        }
    }

    /// Stops, clears queued OpenSL ES and pending buffers, and resumes playing (`Flush`).
    pub fn flush(&mut self) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        let _ = st.backend.set_play_state(SlPlayState::Stopped);
        let _ = st.backend.clear_buffer_queue();
        let _ = st.backend.set_play_state(SlPlayState::Playing);

        st.buffer_chain.clear();
        st.head_offset = 0;
        st.samples = 0;
        st.started = false;
        Ok(())
    }

    /// Sets the linear UI volume `[0.0, ..]` (`VolumeSet`).
    pub fn volume_set(&mut self, vol: f32) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        if !st.has_volume_itf {
            return Err(VlcError::Generic("Volume interface unavailable".into()));
        }
        let mb = volume_to_millibels(vol);
        let res = st.backend.set_volume_level(mb);
        if res == SL_RESULT_SUCCESS {
            Ok(())
        } else {
            Err(VlcError::Generic(format!(
                "SetVolumeLevel failed ({res})"
            )))
        }
    }

    /// Sets mute state and updates the reported mute flag (`MuteSet`).
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        if !st.has_volume_itf {
            return Err(VlcError::Generic("Volume interface unavailable".into()));
        }
        let res = st.backend.set_mute(mute);
        if res == SL_RESULT_SUCCESS {
            st.muted = Some(mute);
            Ok(())
        } else {
            Err(VlcError::Generic(format!("SetMute failed ({res})")))
        }
    }

    /// Buffer-queue completion callback (`PlayedCallback`).
    pub fn played_callback(&mut self) -> VlcResult<()> {
        let mut st = self.lock_state()?;
        st.started = true;
        Ok(())
    }

    /// Estimates output latency / drift in VLC ticks (`TimeGet`).
    pub fn time_get(&self) -> VlcResult<VlcTick> {
        let st = self.lock_state()?;
        let qstate = st.backend.get_buffer_queue_state().map_err(|res| {
            VlcError::Generic(format!(
                "Could not query buffer queue state in TimeGet ({res})"
            ))
        })?;
        if !st.started {
            return Err(VlcError::Generic("Playback not yet started".into()));
        }
        Ok(OPENSLES_BUFLEN * i64::from(qstate.count)
            + vlc_tick_from_samples(st.samples, st.rate))
    }

    /// Closes the OpenSL ES module and destroys the output mix and engine (`Close`).
    pub fn close(mut self) -> VlcResult<()> {
        let _ = self.stop();
        let mut st = self.lock_state()?;
        st.backend.destroy_output_mix();
        st.backend.destroy_engine();
        Ok(())
    }

    /// Runs a closure with read access to the underlying backend (useful for diagnostics/tests).
    pub fn with_backend<R>(&self, f: impl FnOnce(&B) -> R) -> VlcResult<R> {
        let st = self.lock_state()?;
        Ok(f(&st.backend))
    }

    /// Runs a closure with mutable access to the underlying backend (useful for simulation/tests).
    pub fn with_backend_mut<R>(&mut self, f: impl FnOnce(&mut B) -> R) -> VlcResult<R> {
        let mut st = self.lock_state()?;
        Ok(f(&mut st.backend))
    }

    /// Returns the number of un-enqueued samples remaining in `buffer_chain`.
    pub fn pending_samples(&self) -> VlcResult<usize> {
        let st = self.lock_state()?;
        Ok(st.samples)
    }

    /// Returns whether `PlayedCallback` has fired since start/flush.
    pub fn is_started(&self) -> VlcResult<bool> {
        let st = self.lock_state()?;
        Ok(st.started)
    }

    /// Returns the last reported mute state, if any.
    pub fn reported_mute(&self) -> VlcResult<Option<bool>> {
        let st = self.lock_state()?;
        Ok(st.muted)
    }

    /// Returns the configured sample rate in Hz.
    pub fn rate(&self) -> VlcResult<u32> {
        let st = self.lock_state()?;
        Ok(st.rate)
    }

    /// Returns the number of samples per 10 ms buffer unit.
    pub fn samples_per_buf(&self) -> VlcResult<usize> {
        let st = self.lock_state()?;
        Ok(st.samples_per_buf)
    }

    /// Returns the last buffer enqueue error message, if any.
    pub fn last_error(&self) -> VlcResult<Option<String>> {
        let st = self.lock_state()?;
        Ok(st.last_error.clone())
    }

    fn lock_state(&self) -> VlcResult<std::sync::MutexGuard<'_, OpenSlEsState<B>>> {
        self.state
            .lock()
            .map_err(|_| VlcError::Generic("OpenSL ES mutex poisoned".into()))
    }

    /// Writes a single `unit_size` buffer from `buffer_chain` into OpenSL ES (`WriteBuffer`).
    fn write_buffer_locked(st: &mut OpenSlEsState<B>) -> bool {
        let unit_size = st.samples_per_buf * bytes_per_sample();
        if unit_size == 0 || st.buffer_chain.is_empty() {
            return false;
        }

        // Check if we can fill at least one buffer unit by chaining blocks.
        let mut available: usize = 0;
        for (idx, frame) in st.buffer_chain.iter().enumerate() {
            let offset = if idx == 0 { st.head_offset } else { 0 };
            available = available.saturating_add(frame.data.len().saturating_sub(offset));
            if available >= unit_size {
                break;
            }
        }
        if available < unit_size {
            return false;
        }

        let qstate = match st.backend.get_buffer_queue_state() {
            Ok(q) => q,
            Err(res) => {
                st.last_error = Some(format!(
                    "Could not query buffer queue state in WriteBuffer ({res})"
                ));
                return false;
            }
        };

        if qstate.count as usize == OPENSLES_BUFFERS {
            return false;
        }

        let slot_start = unit_size * st.next_buf;
        let slot_end = slot_start + unit_size;
        if slot_end > st.buf.len() {
            return false;
        }

        let mut done = 0usize;
        while done < unit_size {
            let Some(front) = st.buffer_chain.front() else {
                break;
            };
            let remaining_in_front = front.data.len().saturating_sub(st.head_offset);
            let cur = remaining_in_front.min(unit_size - done);
            let src_start = st.head_offset;
            let src_end = src_start + cur;

            st.buf[slot_start + done..slot_start + done + cur]
                .copy_from_slice(&front.data[src_start..src_end]);

            st.head_offset += cur;
            done += cur;

            if st.head_offset >= front.data.len() {
                st.buffer_chain.pop_front();
                st.head_offset = 0;
            }
        }

        // Enqueue the filled slot; use a local split borrow via raw slice copy avoided by index.
        let result = {
            let slice = &st.buf[slot_start..slot_end];
            st.backend.enqueue(slice)
        };

        st.samples = st.samples.saturating_sub(st.samples_per_buf);

        if result == SL_RESULT_SUCCESS {
            st.next_buf += 1;
            if st.next_buf == OPENSLES_BUFFERS {
                st.next_buf = 0;
            }
            true
        } else {
            let suffix = if result == SL_RESULT_BUFFER_INSUFFICIENT {
                " (buffer insufficient)"
            } else {
                ""
            };
            st.last_error = Some(format!(
                "error {result} when writing {unit_size} bytes{suffix}"
            ));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_and_tick_conversions_match_opensles_c() {
        assert_eq!(bytes_per_sample(), 4);
        assert_eq!(OPENSLES_BUFFERS, 255);
        assert_eq!(OPENSLES_BUFLEN, 10_000);

        // 10 ms at 48 kHz = 480 samples.
        assert_eq!(samples_from_vlc_tick(OPENSLES_BUFLEN, 48_000), 480);
        // 10 ms at 44.1 kHz = 441 samples.
        assert_eq!(samples_from_vlc_tick(OPENSLES_BUFLEN, 44_100), 441);
        assert_eq!(vlc_tick_from_samples(480, 48_000), 10_000);

        // Volume curve: cube + 2000 * log10, clamped to [SL_MILLIBEL_MIN, 0].
        assert_eq!(volume_to_millibels(1.0), 0);
        assert_eq!(volume_to_millibels(2.0), 0);
        assert_eq!(volume_to_millibels(0.0), SL_MILLIBEL_MIN as i16);
        assert_eq!(volume_to_millibels(-0.5), SL_MILLIBEL_MIN as i16);
        assert_eq!(volume_to_millibels(0.5), -1806);
    }

    #[test]
    fn start_falls_back_to_44100_and_negotiates_s16n_stereo() {
        let mut backend = SimulatedOpenSlEsBackend::new();
        backend.supported_rates_hz = vec![44_100];

        let mut aout = OpenSlEsAout::open(backend).expect("open succeeds");
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 96_000,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
            channel_type: AudioChannelType::Bitmap,
            ..Default::default()
        };

        aout.start(&mut fmt).expect("start falls back to 44100 Hz");
        assert_eq!(fmt.rate, 44_100);
        assert_eq!(fmt.format, VLC_CODEC_S16N);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(fmt.bitspersample, 16);
        assert_eq!(fmt.bytes_per_frame, 4);
        assert_eq!(aout.rate().unwrap(), 44_100);
        assert_eq!(aout.samples_per_buf().unwrap(), 441);

        aout.with_backend(|b| {
            assert_eq!(b.play_state, SlPlayState::Playing);
            assert_eq!(b.position_update_period_ms, 40);
        })
        .unwrap();

        aout.close().expect("close succeeds");
    }

    #[test]
    fn play_chains_partial_frames_and_flush_resets_state() {
        let backend = SimulatedOpenSlEsBackend::new();
        let mut aout = OpenSlEsAout::open(backend).unwrap();
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            ..Default::default()
        };
        aout.start(&mut fmt).unwrap();

        // unit_size = 480 samples * 4 bytes = 1920 bytes.
        // Feed 1000 + 1000 = 2000 bytes -> 1 buffer enqueued (1920 bytes), 80 bytes (20 samples) left.
        let f1 = VlcFrame::new(vec![0x11u8; 1000]);
        let f2 = VlcFrame::new(vec![0x22u8; 1000]);
        aout.play(f1, 0).unwrap();
        assert_eq!(aout.with_backend(|b| b.queue.len()).unwrap(), 0);
        assert_eq!(aout.pending_samples().unwrap(), 250);

        aout.play(f2, 0).unwrap();
        aout.with_backend(|b| {
            assert_eq!(b.queue.len(), 1);
            assert_eq!(b.queue[0].len(), 1920);
            assert!(b.queue[0][..1000].iter().all(|&x| x == 0x11));
            assert!(b.queue[0][1000..].iter().all(|&x| x == 0x22));
        })
        .unwrap();
        assert_eq!(aout.pending_samples().unwrap(), 20);

        // TimeGet fails until PlayedCallback sets started = true.
        assert!(aout.time_get().is_err());
        aout.played_callback().unwrap();
        // 1 queued buffer (10_000) + 20 samples @ 48 kHz (416 ticks).
        assert_eq!(aout.time_get().unwrap(), 10_416);

        // Flush clears queued & pending buffers and resets started flag.
        aout.flush().unwrap();
        assert!(!aout.is_started().unwrap());
        assert_eq!(aout.pending_samples().unwrap(), 0);
        aout.with_backend(|b| {
            assert!(b.queue.is_empty());
            assert_eq!(b.play_state, SlPlayState::Playing);
        })
        .unwrap();
    }

    #[test]
    fn pause_volume_and_mute_control_backend() {
        let backend = SimulatedOpenSlEsBackend::new();
        let mut aout = OpenSlEsAout::open(backend).unwrap();
        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt).unwrap();

        aout.pause(true, 0).unwrap();
        assert_eq!(
            aout.with_backend(|b| b.play_state).unwrap(),
            SlPlayState::Paused
        );
        aout.pause(false, 0).unwrap();
        assert_eq!(
            aout.with_backend(|b| b.play_state).unwrap(),
            SlPlayState::Playing
        );

        aout.volume_set(0.5).unwrap();
        assert_eq!(aout.with_backend(|b| b.volume_millibels).unwrap(), -1806);

        aout.mute_set(true).unwrap();
        assert_eq!(aout.reported_mute().unwrap(), Some(true));
        assert!(aout.with_backend(|b| b.muted).unwrap());
    }
}
