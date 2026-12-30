//! Pure-Rust port of `videolan/vlc` `modules/access/avaudiocapture.m`.
//!
//! Upstream file: `modules/access/avaudiocapture.m` (AVFoundation based audio capture module).
//! Copyright (C) 2018 VLC authors and VideoLAN.
//! Authors: Pierre d'Herbemont, Gustaf Neumann, Michael S. Feurstein, David Fuhrmann.
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module shortname from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "AVFoundation Audio Capture";
/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "AVFoundation audio capture module.";
/// Module capability string (`set_capability("access", 0)`).
pub const MODULE_CAPABILITY: &str = "access";
/// Module capability score (`0`).
pub const MODULE_SCORE: i32 = 0;
/// Module shortcut (`add_shortcut("qtsound")`).
pub const MODULE_SHORTCUT: &str = "qtsound";
/// Input access subcategory identifier (`SUBCAT_INPUT_ACCESS`).
pub const SUBCAT_INPUT_ACCESS: u32 = 202;

/// Default sample rate configured by `avaudiocapture` (44.1 kHz).
pub const DEFAULT_SAMPLE_RATE: u32 = 44_100;
/// Default channel count configured by `avaudiocapture` (stereo).
pub const DEFAULT_CHANNELS: u8 = 2;
/// Default PCM bits per sample configured by `avaudiocapture` (32-bit float).
pub const DEFAULT_BITS_PER_SAMPLE: u32 = 32;
/// Default `live-caching` fallback in milliseconds when not overridden.
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Little-endian 32-bit floating-point PCM fourcc (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Big-endian 32-bit floating-point PCM fourcc (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian 32-bit floating-point PCM fourcc (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit floating-point PCM fourcc (`VLC_CODEC_FL32`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Audio channel bitmask: front left (`AOUT_CHAN_LEFT`).
pub const AOUT_CHAN_LEFT: u64 = 1 << 1;
/// Audio channel bitmask: front right (`AOUT_CHAN_RIGHT`).
pub const AOUT_CHAN_RIGHT: u64 = 1 << 2;
/// Audio channel bitmask: stereo front pair (`AOUT_CHANS_STEREO`).
pub const AOUT_CHANS_STEREO: u64 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// CoreAudio `kAudioFormatLinearPCM` identifier (`'lpcm'`).
pub const K_AUDIO_FORMAT_LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
/// CoreMedia `kCMSampleBufferFlag_AudioBufferList_Assure16ByteAlignment`.
pub const K_CM_SAMPLE_BUFFER_FLAG_AUDIO_BUFFER_LIST_ASSURE_16_BYTE_ALIGNMENT: u32 = 1 << 0;

/// Static VLC module metadata corresponding to `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub shortcut: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Returns the static module descriptor for `avaudiocapture`.
pub const fn module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: SUBCAT_INPUT_ACCESS,
        shortcut: MODULE_SHORTCUT,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
    }
}

/// Elementary stream audio format (`es_format_t` with `AUDIO_ES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u64,
    pub bits_per_sample: u32,
    pub channels: u8,
    pub block_align: u32,
    pub bitrate: u32,
}

impl AudioEsFormat {
    /// Constructs the default `VLC_CODEC_FL32` 44.1 kHz stereo format used in `Open`.
    pub const fn default_avcapture() -> Self {
        Self::new_linear_pcm(
            VLC_CODEC_FL32,
            DEFAULT_SAMPLE_RATE,
            AOUT_CHANS_STEREO,
            DEFAULT_BITS_PER_SAMPLE,
            DEFAULT_CHANNELS,
        )
    }

    /// Initializes a linear PCM `AudioEsFormat`, computing `block_align` and `bitrate`.
    pub const fn new_linear_pcm(
        codec: VlcFourcc,
        rate: u32,
        physical_channels: u64,
        bits_per_sample: u32,
        channels: u8,
    ) -> Self {
        let ch = channels as u32;
        let block_align = ch * (bits_per_sample / 8);
        let bitrate = ch * rate * bits_per_sample;
        Self {
            category: EsCategory::Audio,
            codec,
            rate,
            physical_channels,
            bits_per_sample,
            channels,
            block_align,
            bitrate,
        }
    }
}

impl Default for AudioEsFormat {
    fn default() -> Self {
        Self::default_avcapture()
    }
}

/// AVFoundation `AVCaptureAudioDataOutput` decompression settings dictionary.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvAudioSettings {
    pub format_id: u32,
    pub linear_pcm_bit_depth: u32,
    pub linear_pcm_is_float: bool,
    pub linear_pcm_is_big_endian: bool,
    pub number_of_channels: u32,
    pub linear_pcm_is_non_interleaved: bool,
    pub sample_rate: f64,
}

impl AvAudioSettings {
    /// Returns the exact audio settings configured in `Open`:
    /// 44.1 kHz, 2-channel interleaved little-endian 32-bit float linear PCM.
    pub const fn default_avcapture() -> Self {
        Self {
            format_id: K_AUDIO_FORMAT_LINEAR_PCM,
            linear_pcm_bit_depth: DEFAULT_BITS_PER_SAMPLE,
            linear_pcm_is_float: true,
            linear_pcm_is_big_endian: false,
            number_of_channels: DEFAULT_CHANNELS as u32,
            linear_pcm_is_non_interleaved: false,
            sample_rate: DEFAULT_SAMPLE_RATE as f64,
        }
    }
}

impl Default for AvAudioSettings {
    fn default() -> Self {
        Self::default_avcapture()
    }
}

/// Drift-free Bresenham sample-to-tick clock mirroring VLC's `date_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateClock {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl DateClock {
    /// Mirrors `date_Init(date, num, den)`.
    pub fn init(num: u32, den: u32) -> VlcResult<Self> {
        if num == 0 || den == 0 {
            return Err(VlcError::InvalidArg(
                "DateClock divider numerator and denominator must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        })
    }

    /// Mirrors `date_Change(date, num, den)`.
    pub fn change(&mut self, num: u32, den: u32) -> VlcResult<()> {
        if num == 0 || den == 0 {
            return Err(VlcError::InvalidArg(
                "DateClock divider numerator and denominator must be non-zero".to_string(),
            ));
        }
        let scaled = (self.remainder as u64) * (num as u64) / (self.divider_num as u64);
        self.remainder = scaled as u32;
        self.divider_num = num;
        self.divider_den = den;
        Ok(())
    }

    /// Mirrors `date_Set(date, value)`.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(date)`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(date, count)` using Bresenham remainder accumulation.
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = dividend / div;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot as i64);
        self.remainder = self.remainder.saturating_add(rem);
        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }
        self.date
    }
}

/// Metadata describing an audio capture device discovered via `AVCaptureDevice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioCaptureDeviceInfo {
    pub unique_id: String,
    pub model_id: String,
    pub is_default: bool,
    pub is_in_use_by_another_app: bool,
}

/// Authorization status returned by `AVCaptureDevice requestAccessForMediaType:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioAccessPermission {
    Granted,
    Denied,
    NotDetermined,
}

/// Opaque session handle replacing `CFTypeRef session` (`AVCaptureSession`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AvSessionHandle(pub u64);

/// Abstraction over platform AVFoundation capture operations.
pub trait AvAudioCaptureBackend {
    /// Lists known audio capture devices (`[AVCaptureDevice devicesWithMediaType:AVMediaTypeAudio]`).
    fn known_audio_devices(&self) -> Vec<AudioCaptureDeviceInfo>;

    /// Returns the system default audio capture device (`[AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeAudio]`).
    fn default_audio_device(&self) -> Option<AudioCaptureDeviceInfo>;

    /// Requests microphone authorization (`requestAccessForMediaType:AVMediaTypeAudio`).
    fn request_audio_access(&mut self) -> AudioAccessPermission;

    /// Creates and configures an `AVCaptureSession` with the selected device and audio settings.
    fn create_session(
        &mut self,
        device: &AudioCaptureDeviceInfo,
        settings: &AvAudioSettings,
    ) -> VlcResult<AvSessionHandle>;

    /// Starts capture (`[session startRunning]`).
    fn start_running(&mut self, session: AvSessionHandle) -> VlcResult<()>;

    /// Stops capture (`[session stopRunning]`).
    fn stop_running(&mut self, session: AvSessionHandle) -> VlcResult<()>;
}

/// Single planar or interleaved audio buffer from CoreAudio `AudioBufferList`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBuffer<'a> {
    pub number_channels: u32,
    pub data: &'a [u8],
}

/// Borrowed view of `AudioBufferList` delivered by `CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBufferList<'a> {
    pub flags: u32,
    pub buffers: &'a [AudioBuffer<'a>],
}

/// Sink for elementary stream registration, PCR updates, and captured audio frames.
pub trait DemuxOutput {
    /// Registers an audio elementary stream (`es_out_Add`) and returns its handle ID.
    fn add_es(&mut self, format: &AudioEsFormat) -> VlcResult<usize>;
    /// Updates the demuxer program clock reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()>;
    /// Sends a captured audio block (`es_out_Send`).
    fn send(&mut self, es_id: usize, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory `DemuxOutput` collector useful for deterministic capture verification.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct VecDemuxOutput {
    pub streams: Vec<AudioEsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub sent_frames: Vec<(usize, VlcFrame)>,
}

impl DemuxOutput for VecDemuxOutput {
    fn add_es(&mut self, format: &AudioEsFormat) -> VlcResult<usize> {
        let id = self.streams.len();
        self.streams.push(*format);
        Ok(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()> {
        self.pcrs.push(pcr);
        Ok(())
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) -> VlcResult<()> {
        if es_id >= self.streams.len() {
            return Err(VlcError::InvalidArg(format!("unknown es_id {es_id}")));
        }
        self.sent_frames.push((es_id, frame));
        Ok(())
    }
}

/// Port of `VLCAVDecompressedAudioOutput` sample buffer delegate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcAvDecompressedAudioOutput {
    date: DateClock,
}

impl VlcAvDecompressedAudioOutput {
    /// Mirrors `initWithDemux:` — initializes `date` at 44100/1 and sets it to `VLC_TICK_0`.
    pub fn new() -> Self {
        let mut date = DateClock::init(DEFAULT_SAMPLE_RATE, 1)
            .expect("DEFAULT_SAMPLE_RATE is non-zero");
        date.set(VLC_TICK_0);
        Self { date }
    }

    /// Returns the current presentation timestamp held by the delegate's `date_t`.
    pub const fn current_pts(&self) -> VlcTick {
        self.date.get()
    }

    /// Mirrors `captureOutput:didOutputSampleBuffer:fromConnection:`.
    ///
    /// Expects exactly 1 interleaved buffer in `buffer_list`, advances the
    /// Bresenham sample clock by `num_samples`, builds a `VlcFrame`, emits
    /// `es_out_SetPCR`, and forwards the frame via `es_out_Send`.
    pub fn capture_output(
        &mut self,
        num_samples: u32,
        buffer_list: &AudioBufferList<'_>,
        es_id: usize,
        out: &mut impl DemuxOutput,
    ) -> VlcResult<VlcTick> {
        if buffer_list.buffers.len() != 1 {
            return Err(VlcError::InvalidArg(format!(
                "This module expects 1 buffer only, got {}",
                buffer_list.buffers.len()
            )));
        }

        let buf = &buffer_list.buffers[0];
        let pts = self.date.increment(num_samples);

        let mut frame = VlcFrame::new(buf.data.to_vec());
        frame.pts = pts;
        frame.nb_samples = num_samples;

        out.set_pcr(pts)?;
        out.send(es_id, frame)?;
        Ok(pts)
    }
}

impl Default for VlcAvDecompressedAudioOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Control queries handled by `Control(demux_t *, int, va_list)` in `avaudiocapture.m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxQuery {
    CanPause,
    CanSeek,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    Unsupported(i32),
}

/// Typed control query result matching `avaudiocapture.m`'s `Control` output arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
}

/// Selects the target audio capture device matching `location` (trimmed `uniqueID`),
/// falling back to the default audio device if no explicit device matches.
pub fn select_audio_device(
    location: Option<&str>,
    backend: &impl AvAudioCaptureBackend,
) -> VlcResult<AudioCaptureDeviceInfo> {
    let current_device_id = location.unwrap_or("");
    let known = backend.known_audio_devices();

    let selected = known
        .into_iter()
        .find(|dev| dev.unique_id.trim() == current_device_id)
        .or_else(|| backend.default_audio_device());

    let device = selected.ok_or_else(|| {
        VlcError::NotFound(
            "No Audio Input device found: cannot find any Audio device".to_string(),
        )
    })?;

    if device.is_in_use_by_another_app {
        return Err(VlcError::Generic(
            "Capture device is exclusively in use by another application".to_string(),
        ));
    }

    Ok(device)
}

/// Active `avaudiocapture` access/demux instance (`demux_sys_t` + `VLCAVDecompressedAudioOutput`).
#[derive(Debug, Clone, PartialEq)]
pub struct AvAudioCaptureDemux {
    pub session: AvSessionHandle,
    pub es_audio_id: usize,
    pub device: AudioCaptureDeviceInfo,
    pub format: AudioEsFormat,
    pub settings: AvAudioSettings,
    pub audio_output: VlcAvDecompressedAudioOutput,
    pub running: bool,
    pub live_caching_ms: i64,
}

impl AvAudioCaptureDemux {
    /// Mirrors `Open(vlc_object_t *)` in `modules/access/avaudiocapture.m`.
    pub fn open(
        location: Option<&str>,
        live_caching_ms: Option<i64>,
        backend: &mut impl AvAudioCaptureBackend,
        out: &mut impl DemuxOutput,
    ) -> VlcResult<Self> {
        let device = select_audio_device(location, backend)?;

        if backend.request_audio_access() != AudioAccessPermission::Granted {
            return Err(VlcError::Generic(
                "Can't use the audio device as access has not been granted by the user"
                    .to_string(),
            ));
        }

        let format = AudioEsFormat::default_avcapture();
        let settings = AvAudioSettings::default_avcapture();
        let session = backend.create_session(&device, &settings)?;
        let es_audio_id = out.add_es(&format)?;
        backend.start_running(session)?;

        Ok(Self {
            session,
            es_audio_id,
            device,
            format,
            settings,
            audio_output: VlcAvDecompressedAudioOutput::new(),
            running: true,
            live_caching_ms: live_caching_ms.unwrap_or(DEFAULT_LIVE_CACHING_MS),
        })
    }

    /// Processes a captured `CMSampleBuffer` audio buffer list through `VlcAvDecompressedAudioOutput`.
    pub fn on_sample_buffer(
        &mut self,
        num_samples: u32,
        buffer_list: &AudioBufferList<'_>,
        out: &mut impl DemuxOutput,
    ) -> VlcResult<VlcTick> {
        if !self.running {
            return Err(VlcError::Generic(
                "AVCapture session is not running".to_string(),
            ));
        }
        self.audio_output
            .capture_output(num_samples, buffer_list, self.es_audio_id, out)
    }

    /// Mirrors `Control(demux_t *, int, va_list)` in `modules/access/avaudiocapture.m`.
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanPause
            | DemuxQuery::CanSeek
            | DemuxQuery::SetPauseState(_)
            | DemuxQuery::CanControlPace => Ok(DemuxControlValue::Bool(false)),
            DemuxQuery::GetPtsDelay => {
                Ok(DemuxControlValue::Tick(vlc_tick_from_ms(self.live_caching_ms)))
            }
            DemuxQuery::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "unsupported demux control query {code}"
            ))),
        }
    }

    /// Mirrors `Close(vlc_object_t *)` in `modules/access/avaudiocapture.m`.
    pub fn close(mut self, backend: &mut impl AvAudioCaptureBackend) -> VlcResult<()> {
        if self.running {
            backend.stop_running(self.session)?;
            self.running = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        devices: Vec<AudioCaptureDeviceInfo>,
        default_device: Option<AudioCaptureDeviceInfo>,
        permission: AudioAccessPermission,
        started: Vec<AvSessionHandle>,
        stopped: Vec<AvSessionHandle>,
        next_handle: u64,
    }

    impl MockBackend {
        fn with_default_mic() -> Self {
            let mic = AudioCaptureDeviceInfo {
                unique_id: "BuiltInMicrophoneDevice ".to_string(),
                model_id: "AppleHDA:1".to_string(),
                is_default: true,
                is_in_use_by_another_app: false,
            };
            Self {
                devices: vec![mic.clone()],
                default_device: Some(mic),
                permission: AudioAccessPermission::Granted,
                started: Vec::new(),
                stopped: Vec::new(),
                next_handle: 1,
            }
        }
    }

    impl AvAudioCaptureBackend for MockBackend {
        fn known_audio_devices(&self) -> Vec<AudioCaptureDeviceInfo> {
            self.devices.clone()
        }

        fn default_audio_device(&self) -> Option<AudioCaptureDeviceInfo> {
            self.default_device.clone()
        }

        fn request_audio_access(&mut self) -> AudioAccessPermission {
            self.permission
        }

        fn create_session(
            &mut self,
            _device: &AudioCaptureDeviceInfo,
            _settings: &AvAudioSettings,
        ) -> VlcResult<AvSessionHandle> {
            let handle = AvSessionHandle(self.next_handle);
            self.next_handle += 1;
            Ok(handle)
        }

        fn start_running(&mut self, session: AvSessionHandle) -> VlcResult<()> {
            self.started.push(session);
            Ok(())
        }

        fn stop_running(&mut self, session: AvSessionHandle) -> VlcResult<()> {
            self.stopped.push(session);
            Ok(())
        }
    }

    #[test]
    fn module_descriptor_and_audio_format_constants() {
        let desc = module_descriptor();
        assert_eq!(desc.shortname, "AVFoundation Audio Capture");
        assert_eq!(desc.shortcut, "qtsound");
        assert_eq!(desc.capability, "access");
        assert_eq!(desc.score, 0);

        let fmt = AudioEsFormat::default_avcapture();
        assert_eq!(fmt.category, EsCategory::Audio);
        assert_eq!(fmt.codec, VLC_CODEC_FL32);
        assert_eq!(fmt.rate, 44_100);
        assert_eq!(fmt.channels, 2);
        assert_eq!(fmt.bits_per_sample, 32);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(fmt.block_align, 8);
        assert_eq!(fmt.bitrate, 2_822_400);
    }

    #[test]
    fn open_capture_control_and_close_lifecycle() {
        let mut backend = MockBackend::with_default_mic();
        let mut out = VecDemuxOutput::default();

        let mut demux = AvAudioCaptureDemux::open(
            Some("BuiltInMicrophoneDevice"),
            Some(250),
            &mut backend,
            &mut out,
        )
        .expect("open should match trimmed device uniqueID");

        assert_eq!(demux.device.model_id, "AppleHDA:1");
        assert_eq!(out.streams.len(), 1);
        assert_eq!(backend.started, vec![AvSessionHandle(1)]);

        assert_eq!(
            demux.control(DemuxQuery::CanPause),
            Ok(DemuxControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek),
            Ok(DemuxControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(DemuxQuery::SetPauseState(true)),
            Ok(DemuxControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanControlPace),
            Ok(DemuxControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay),
            Ok(DemuxControlValue::Tick(vlc_tick_from_ms(250)))
        );
        assert!(matches!(
            demux.control(DemuxQuery::Unsupported(99)),
            Err(VlcError::Unsupported(_))
        ));

        let pcm = vec![0u8; 441 * 8];
        let buf = [AudioBuffer {
            number_channels: 2,
            data: &pcm,
        }];
        let list = AudioBufferList {
            flags: K_CM_SAMPLE_BUFFER_FLAG_AUDIO_BUFFER_LIST_ASSURE_16_BYTE_ALIGNMENT,
            buffers: &buf,
        };
        let pts = demux
            .on_sample_buffer(441, &list, &mut out)
            .expect("single-buffer capture should succeed");
        assert_eq!(pts, VLC_TICK_0 + vlc_tick_from_ms(10));
        assert_eq!(out.pcrs, vec![pts]);
        assert_eq!(out.sent_frames.len(), 1);
        assert_eq!(out.sent_frames[0].1.nb_samples, 441);
        assert_eq!(out.sent_frames[0].1.pts, pts);

        demux.close(&mut backend).expect("close should stop session");
        assert_eq!(backend.stopped, vec![AvSessionHandle(1)]);
    }

    #[test]
    fn open_rejects_in_use_or_denied_and_warns_on_multi_buffer() {
        let mut backend = MockBackend::with_default_mic();
        backend.devices[0].is_in_use_by_another_app = true;
        let mut out = VecDemuxOutput::default();
        assert!(AvAudioCaptureDemux::open(
            Some("BuiltInMicrophoneDevice"),
            None,
            &mut backend,
            &mut out,
        )
        .is_err());

        backend.devices[0].is_in_use_by_another_app = false;
        backend.permission = AudioAccessPermission::Denied;
        assert!(AvAudioCaptureDemux::open(None, None, &mut backend, &mut out).is_err());

        backend.permission = AudioAccessPermission::Granted;
        let mut demux = AvAudioCaptureDemux::open(None, None, &mut backend, &mut out)
            .expect("fallback to default device should succeed");

        let b0 = [0u8; 16];
        let b1 = [0u8; 16];
        let multi = [
            AudioBuffer {
                number_channels: 1,
                data: &b0,
            },
            AudioBuffer {
                number_channels: 1,
                data: &b1,
            },
        ];
        let list = AudioBufferList {
            flags: 0,
            buffers: &multi,
        };
        assert!(demux.on_sample_buffer(4, &list, &mut out).is_err());
        demux.close(&mut backend).expect("close succeeds");
    }

    #[test]
    fn date_clock_bresenham_avoids_44100hz_drift() {
        let mut clock = DateClock::init(44_100, 1).expect("valid rate");
        clock.set(VLC_TICK_0);
        // 100 buffers of 441 samples == exactly 44100 samples == 1_000_000 us (1 second).
        for _ in 0..100 {
            clock.increment(441);
        }
        assert_eq!(clock.get(), VLC_TICK_0 + CLOCK_FREQ);

        // Single-sample increments accumulate exact Bresenham remainders.
        let mut fine = DateClock::init(44_100, 1).expect("valid rate");
        fine.set(VLC_TICK_0);
        for _ in 0..44_100 {
            fine.increment(1);
        }
        assert_eq!(fine.get(), VLC_TICK_0 + CLOCK_FREQ);
    }
}
