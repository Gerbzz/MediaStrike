//! Pure-Rust port of `videolan/vlc` `modules/access/avcapture.m`.
//!
//! AVFoundation (macOS) based video capture access/demux module.
//!
//! Upstream provenance: `modules/access/avcapture.m` (528 LOC), Copyright © 2008-2013 VLC authors
//! and VideoLAN, licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module metadata constants matching `vlc_module_begin ()` in `avcapture.m`.
pub const MODULE_SHORTNAME: &str = "AVFoundation Video Capture";
pub const MODULE_DESCRIPTION: &str = "AVFoundation video capture module.";
pub const MODULE_SHORTCUT: &str = "avcapture";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;

/// FourCC for 32-bit BGRA uncompressed video (`VLC_CODEC_BGRA`).
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

/// CoreVideo pixel format constant `kCVPixelFormatType_32BGRA` (`'BGRA'`).
pub const K_CV_PIXEL_FORMAT_TYPE_32_BGRA: u32 = u32::from_be_bytes(*b"BGRA");

/// Minimum sleep duration when no new captured frame is ready (`VLC_HARD_MIN_SLEEP`, 10 ms).
pub const VLC_HARD_MIN_SLEEP: VlcTick = vlc_tick_from_ms(10);

/// Default `live-caching` delay in milliseconds if not overridden by the caller.
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// CoreMedia `CMTimeFlags` bitmask values.
pub const K_CM_TIME_FLAGS_VALID: u32 = 1 << 0;
pub const K_CM_TIME_FLAGS_HAS_BEEN_ROUNDED: u32 = 1 << 1;
pub const K_CM_TIME_FLAGS_POSITIVE_INFINITY: u32 = 1 << 2;
pub const K_CM_TIME_FLAGS_NEGATIVE_INFINITY: u32 = 1 << 3;
pub const K_CM_TIME_FLAGS_INDEFINITE: u32 = 1 << 4;

/// CoreMedia `CMTime` representation (`value / timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CmTime {
    pub value: i64,
    pub timescale: i32,
    pub flags: u32,
    pub epoch: i64,
}

impl Default for CmTime {
    fn default() -> Self {
        Self {
            value: 0,
            timescale: 0,
            flags: 0,
            epoch: 0,
        }
    }
}

impl CmTime {
    /// Constructs a valid finite `CmTime` with the given `value` and `timescale`.
    pub const fn new(value: i64, timescale: i32) -> Self {
        Self {
            value,
            timescale,
            flags: K_CM_TIME_FLAGS_VALID,
            epoch: 0,
        }
    }

    /// Returns `true` if `K_CM_TIME_FLAGS_VALID` is set and the timestamp is finite.
    pub const fn is_numeric(self) -> bool {
        let invalid_mask = K_CM_TIME_FLAGS_POSITIVE_INFINITY
            | K_CM_TIME_FLAGS_NEGATIVE_INFINITY
            | K_CM_TIME_FLAGS_INDEFINITE;
        (self.flags & K_CM_TIME_FLAGS_VALID) != 0
            && (self.flags & invalid_mask) == 0
            && self.timescale > 0
    }
}

/// Converts a CoreMedia `CMTime` to a `VlcTick` at `CLOCK_FREQ` (1 MHz).
///
/// Mirrors `vlc_CMTime_to_tick(CMTime timestamp)` in `avcapture.m`, using
/// `kCMTimeRoundingMethod_Default` (round half away from zero) when scaling
/// to `CLOCK_FREQ`, then offsetting by `VLC_TICK_0`.
pub fn vlc_cmtime_to_tick(timestamp: CmTime) -> VlcTick {
    if !timestamp.is_numeric() {
        return VLC_TICK_INVALID;
    }

    let scale = timestamp.timescale as i128;
    let numer = (timestamp.value as i128) * (CLOCK_FREQ as i128);
    let half = scale / 2;

    let scaled = if numer >= 0 {
        (numer + half) / scale
    } else {
        (numer - half) / scale
    };

    let clamped = scaled.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

/// Video frame dimensions (`CMVideoDimensions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CmVideoDimensions {
    pub width: i32,
    pub height: i32,
}

/// Captured pixel buffer (`CVImageBufferRef` / `CVPixelBufferRef` snapshot).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CapturedImageBuffer {
    pub width: i32,
    pub height: i32,
    pub bytes_per_row: usize,
    pub pixel_format: u32,
    pub pixels: Vec<u8>,
}

impl CapturedImageBuffer {
    /// Creates a new captured BGRA buffer and validates its backing byte size.
    pub fn new(width: i32, height: i32, bytes_per_row: usize, pixels: Vec<u8>) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid image dimensions {width}x{height}"
            )));
        }
        let expected_min = (height as usize).saturating_mul(bytes_per_row);
        if pixels.len() < expected_min {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer too small: got {} bytes, expected at least {expected_min}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            bytes_per_row,
            pixel_format: K_CV_PIXEL_FORMAT_TYPE_32_BGRA,
            pixels,
        })
    }
}

/// Sample buffer delivered by AVFoundation (`CMSampleBufferRef`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CaptureSampleBuffer {
    pub presentation_timestamp: CmTime,
    pub image_buffer: CapturedImageBuffer,
}

/// AVFoundation media type (`AVMediaType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvMediaType {
    Video,
    Muxed,
}

impl AvMediaType {
    /// Returns the FourCC-like AVFoundation media type identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Video => "vide",
            Self::Muxed => "muxx",
        }
    }
}

/// Metadata describing an AVFoundation capture device (`AVCaptureDevice`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCaptureDeviceInfo {
    pub unique_id: String,
    pub model_id: String,
    pub media_type: AvMediaType,
    pub in_use_by_another_app: bool,
    pub is_default_video: bool,
}

/// Video elementary stream format fields populated by `avcapture.m`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub visible_width: i32,
    pub visible_height: i32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl VideoEsFormat {
    /// Initializes an elementary stream format mirroring `es_format_Init(&fmt, VIDEO_ES, chroma)`.
    pub fn new(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            chroma: codec,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 0,
        }
    }
}

/// Registered video elementary stream descriptor (`es_out_id_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsVideoTrack {
    pub id: u32,
    pub format: VideoEsFormat,
}

/// Abstraction over AVFoundation device discovery, authorization, and session lifecycle.
///
/// Allows `VlcAvCaptureDemux` to execute the exact `avcapture.m` initialization,
/// fallback, permission, and teardown state machine in pure safe Rust.
pub trait AvCaptureBackend {
    /// Lists devices matching `media_type` (`AVCaptureDevice devicesWithMediaType:`).
    fn devices_with_media_type(&self, media_type: AvMediaType) -> Vec<AvCaptureDeviceInfo>;

    /// Returns the default device for `media_type` (`AVCaptureDevice defaultDeviceWithMediaType:`).
    fn default_device_with_media_type(&self, media_type: AvMediaType) -> Option<AvCaptureDeviceInfo>;

    /// Requests OS camera permission (`requestAccessForMediaType:`).
    fn request_access(&mut self, media_type: AvMediaType) -> bool;

    /// Creates a device input and attaches it + output to a capture session (`startRunning`).
    fn start_capture_session(
        &mut self,
        device: &AvCaptureDeviceInfo,
        pixel_format: u32,
        output: Arc<VlcAvDecompressedVideoOutput>,
    ) -> VlcResult<()>;

    /// Stops a running capture session (`[_session stopRunning]`).
    fn stop_capture_session(&mut self);
}

#[derive(Debug, Default)]
struct VideoOutputInner {
    current_image_buffer: Option<CapturedImageBuffer>,
    current_pts: VlcTick,
    previous_pts: VlcTick,
    bytes_per_row: usize,
    time_scale: i64,
    video_dimensions: CmVideoDimensions,
    video_dimensions_ready: bool,
}

/// Thread-safe Rust equivalent of `VLCAVDecompressedVideoOutput`.
#[derive(Debug, Default)]
pub struct VlcAvDecompressedVideoOutput {
    inner: Mutex<VideoOutputInner>,
}

impl VlcAvDecompressedVideoOutput {
    /// Equivalent to `[[VLCAVDecompressedVideoOutput alloc] initWithDemux:p_demux]`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the presentation timescale of the most recent sample buffer.
    pub fn time_scale(&self) -> i64 {
        self.inner.lock().map(|g| g.time_scale).unwrap_or(0)
    }

    /// Returns the latched video width in pixels.
    pub fn width(&self) -> i32 {
        self.inner
            .lock()
            .map(|g| g.video_dimensions.width)
            .unwrap_or(0)
    }

    /// Returns the latched video height in pixels.
    pub fn height(&self) -> i32 {
        self.inner
            .lock()
            .map(|g| g.video_dimensions.height)
            .unwrap_or(0)
    }

    /// Returns the latched row stride in bytes.
    pub fn bytes_per_row(&self) -> usize {
        self.inner.lock().map(|g| g.bytes_per_row).unwrap_or(0)
    }

    /// Returns the latched `CmVideoDimensions`.
    pub fn video_dimensions(&self) -> CmVideoDimensions {
        self.inner
            .lock()
            .map(|g| g.video_dimensions)
            .unwrap_or_default()
    }

    /// Latches dimensions and `bytes_per_row` on the first received frame (`getVideoDimensions:`).
    pub fn get_video_dimensions(&self, width: i32, height: i32, bytes_per_row: usize) {
        if let Ok(mut guard) = self.inner.lock() {
            if !guard.video_dimensions_ready {
                guard.video_dimensions = CmVideoDimensions { width, height };
                guard.bytes_per_row = bytes_per_row;
                guard.video_dimensions_ready = true;
            }
        }
    }

    /// Returns the current unconsumed PTS or `VLC_TICK_INVALID`, advancing `previousPts`.
    pub fn current_pts(&self) -> VlcTick {
        let Ok(mut guard) = self.inner.lock() else {
            return VLC_TICK_INVALID;
        };
        if guard.current_image_buffer.is_none() || guard.current_pts == guard.previous_pts {
            return VLC_TICK_INVALID;
        }
        guard.previous_pts = guard.current_pts;
        guard.current_pts
    }

    /// Delivers a captured frame from AVFoundation (`captureOutput:didOutputSampleBuffer:fromConnection:`).
    pub fn capture_output(&self, sample: CaptureSampleBuffer) {
        let pts = vlc_cmtime_to_tick(sample.presentation_timestamp);
        let timescale = sample.presentation_timestamp.timescale as i64;
        let width = sample.image_buffer.width;
        let height = sample.image_buffer.height;
        let bytes_per_row = sample.image_buffer.bytes_per_row;

        self.get_video_dimensions(width, height, bytes_per_row);

        if let Ok(mut guard) = self.inner.lock() {
            guard.current_image_buffer = Some(sample.image_buffer);
            guard.current_pts = pts;
            guard.time_scale = timescale;
        }
    }

    /// Copies the latest unconsumed frame into `buffer` and returns its PTS, or `0` if none is ready.
    ///
    /// Mirrors `copyCurrentFrameToBuffer:` in `avcapture.m`.
    pub fn copy_current_frame_to_buffer(&self, buffer: &mut Vec<u8>) -> VlcTick {
        let Ok(mut guard) = self.inner.lock() else {
            return VLC_TICK_INVALID;
        };

        if guard.current_image_buffer.is_none() || guard.current_pts == guard.previous_pts {
            return VLC_TICK_INVALID;
        }

        let current_pts = guard.current_pts;
        let Some(ref img) = guard.current_image_buffer else {
            return VLC_TICK_INVALID;
        };
        let copy_len = (img.height.max(0) as usize).saturating_mul(img.bytes_per_row);
        if img.pixels.len() < copy_len {
            return VLC_TICK_INVALID;
        }

        buffer.clear();
        buffer.extend_from_slice(&img.pixels[..copy_len]);
        guard.previous_pts = current_pts;
        current_pts
    }

    /// Releases any retained image buffer and resets state (matching `dealloc`).
    pub fn reset(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.current_image_buffer = None;
            guard.bytes_per_row = 0;
            guard.video_dimensions_ready = false;
        }
    }
}

/// Control queries handled by `Control()` in `avcapture.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxControlQuery {
    CanPause,
    CanSeek,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    GetTime,
    Unsupported(i32),
}

/// Outcome of a single `VlcAvCaptureDemux::demux()` step.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxStep {
    /// A new video frame was copied, PCR was updated, and the packet was sent to ES output.
    Frame {
        pcr: VlcTick,
        frame: VlcFrame,
        newly_added_es: Option<EsVideoTrack>,
    },
    /// No fresh frame was available yet; caller should sleep `sleep_hint` (`VLC_HARD_MIN_SLEEP`).
    NoFrame { sleep_hint: VlcTick },
}

/// Pure-Rust equivalent of `VLCAVCaptureDemux` driving device selection, demuxing, and control.
pub struct VlcAvCaptureDemux<B: AvCaptureBackend> {
    backend: B,
    location: String,
    live_caching_ms: i64,
    device: AvCaptureDeviceInfo,
    output: Arc<VlcAvDecompressedVideoOutput>,
    es_video: Option<EsVideoTrack>,
    fmt: VideoEsFormat,
    width: i32,
    height: i32,
    session_running: bool,
}

impl<B: AvCaptureBackend> VlcAvCaptureDemux<B> {
    /// Opens the AVFoundation capture session (`Open` / `-[VLCAVCaptureDemux init:]`).
    ///
    /// Performs:
    /// 1. Enumeration of `AvMediaType::Video` + `AvMediaType::Muxed` devices.
    /// 2. Matching `location` against trimmed `unique_id`, or fallback to default video device.
    /// 3. Exclusivity check (`in_use_by_another_app`).
    /// 4. Camera authorization check (`request_access`).
    /// 5. Format setup (`VLC_CODEC_BGRA`) and capture session start.
    pub fn open(mut backend: B, location: &str, live_caching_ms: Option<i64>) -> VlcResult<Self> {
        let mut my_video_devices = backend.devices_with_media_type(AvMediaType::Video);
        my_video_devices.extend(backend.devices_with_media_type(AvMediaType::Muxed));

        if my_video_devices.is_empty() {
            return Err(VlcError::NotFound(
                "No video devices found: cannot find any suitable video device".to_string(),
            ));
        }

        let target_uid = location;
        let selected = my_video_devices
            .iter()
            .find(|dev| dev.unique_id.trim() == target_uid)
            .cloned()
            .or_else(|| backend.default_device_with_media_type(AvMediaType::Video));

        let device = selected.ok_or_else(|| {
            VlcError::NotFound(
                "No video devices found: cannot find any suitable video device".to_string(),
            )
        })?;

        if device.in_use_by_another_app {
            return Err(VlcError::Generic(
                "default capture device is exclusively in use by another application".to_string(),
            ));
        }

        if !backend.request_access(AvMediaType::Video) {
            return Err(VlcError::Generic(
                "Can't use the video device as access has not been granted by the user"
                    .to_string(),
            ));
        }

        let fmt = VideoEsFormat::new(VLC_CODEC_BGRA);
        let output = Arc::new(VlcAvDecompressedVideoOutput::new());

        backend.start_capture_session(&device, K_CV_PIXEL_FORMAT_TYPE_32_BGRA, Arc::clone(&output))?;

        Ok(Self {
            backend,
            location: location.to_string(),
            live_caching_ms: live_caching_ms.unwrap_or(DEFAULT_LIVE_CACHING_MS),
            device,
            output,
            es_video: None,
            fmt,
            width: 0,
            height: 0,
            session_running: true,
        })
    }

    /// Returns a shared handle to the decompressed video output delegate.
    pub fn output(&self) -> Arc<VlcAvDecompressedVideoOutput> {
        Arc::clone(&self.output)
    }

    /// Returns the selected capture device metadata.
    pub fn device(&self) -> &AvCaptureDeviceInfo {
        &self.device
    }

    /// Returns the configured MRL/location UID string.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Returns the current video elementary stream format.
    pub fn format(&self) -> &VideoEsFormat {
        &self.fmt
    }

    /// Returns the registered video ES track if the first frame has been received.
    pub fn es_video(&self) -> Option<&EsVideoTrack> {
        self.es_video.as_ref()
    }

    /// Returns latched `(width, height)` after the first frame is emitted.
    pub fn dimensions(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// Returns `true` if the capture session is still running.
    pub fn is_running(&self) -> bool {
        self.session_running
    }

    /// Executes one demux cycle (`Demux()` / `-[VLCAVCaptureDemux demux]`).
    pub fn demux(&mut self) -> VlcResult<DemuxStep> {
        let mut buffer = Vec::new();
        let alloc_size = (self.output.width().max(0) as usize)
            .saturating_mul(self.output.bytes_per_row());
        if alloc_size > 0 {
            buffer.reserve(alloc_size);
        }

        let pts = self.output.copy_current_frame_to_buffer(&mut buffer);
        if pts == VLC_TICK_INVALID {
            return Ok(DemuxStep::NoFrame {
                sleep_hint: VLC_HARD_MIN_SLEEP,
            });
        }

        let mut newly_added_es = None;
        if self.es_video.is_none() {
            let width = self.output.width();
            let height = self.output.height();
            let time_scale = u32::try_from(self.output.time_scale().max(0)).unwrap_or(0);

            self.fmt.frame_rate = 1;
            self.fmt.frame_rate_base = time_scale;
            self.width = width;
            self.height = height;
            self.fmt.width = width;
            self.fmt.visible_width = width;
            self.fmt.height = height;
            self.fmt.visible_height = height;
            self.fmt.chroma = self.fmt.codec;

            let track = EsVideoTrack {
                id: 1,
                format: self.fmt.clone(),
            };
            newly_added_es = Some(track.clone());
            self.es_video = Some(track);
        }

        let mut frame = VlcFrame::new(buffer);
        frame.pts = pts;

        Ok(DemuxStep::Frame {
            pcr: pts,
            frame,
            newly_added_es,
        })
    }

    /// Returns the current unconsumed PTS (`-[VLCAVCaptureDemux pts]`).
    pub fn pts(&self) -> VlcTick {
        self.output.current_pts()
    }

    /// Handles demuxer control queries (`Control()`).
    pub fn control(&self, query: DemuxControlQuery) -> VlcResult<VlcValue> {
        match query {
            DemuxControlQuery::CanPause
            | DemuxControlQuery::CanSeek
            | DemuxControlQuery::SetPauseState(_)
            | DemuxControlQuery::CanControlPace => Ok(VlcValue::Bool(false)),
            DemuxControlQuery::GetPtsDelay => {
                Ok(VlcValue::Int(vlc_tick_from_ms(self.live_caching_ms)))
            }
            DemuxControlQuery::GetTime => Ok(VlcValue::Int(self.pts())),
            DemuxControlQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query: {code}"
            ))),
        }
    }

    /// Stops the capture session and releases output buffers (`Close()` / `dealloc`).
    pub fn close(&mut self) {
        if self.session_running {
            self.backend.stop_capture_session();
            self.output.reset();
            self.session_running = false;
        }
    }
}

impl<B: AvCaptureBackend> Drop for VlcAvCaptureDemux<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        video_devices: Vec<AvCaptureDeviceInfo>,
        muxed_devices: Vec<AvCaptureDeviceInfo>,
        default_device: Option<AvCaptureDeviceInfo>,
        access_granted: bool,
        started: bool,
        stopped: bool,
    }

    impl MockBackend {
        fn with_single_camera(unique_id: &str) -> Self {
            let dev = AvCaptureDeviceInfo {
                unique_id: unique_id.to_string(),
                model_id: "FaceTime HD Camera".to_string(),
                media_type: AvMediaType::Video,
                in_use_by_another_app: false,
                is_default_video: true,
            };
            Self {
                video_devices: vec![dev.clone()],
                muxed_devices: Vec::new(),
                default_device: Some(dev),
                access_granted: true,
                started: false,
                stopped: false,
            }
        }
    }

    impl AvCaptureBackend for MockBackend {
        fn devices_with_media_type(&self, media_type: AvMediaType) -> Vec<AvCaptureDeviceInfo> {
            match media_type {
                AvMediaType::Video => self.video_devices.clone(),
                AvMediaType::Muxed => self.muxed_devices.clone(),
            }
        }

        fn default_device_with_media_type(
            &self,
            media_type: AvMediaType,
        ) -> Option<AvCaptureDeviceInfo> {
            match media_type {
                AvMediaType::Video => self.default_device.clone(),
                AvMediaType::Muxed => None,
            }
        }

        fn request_access(&mut self, _media_type: AvMediaType) -> bool {
            self.access_granted
        }

        fn start_capture_session(
            &mut self,
            _device: &AvCaptureDeviceInfo,
            _pixel_format: u32,
            _output: Arc<VlcAvDecompressedVideoOutput>,
        ) -> VlcResult<()> {
            self.started = true;
            Ok(())
        }

        fn stop_capture_session(&mut self) {
            self.stopped = true;
        }
    }

    #[test]
    fn cmtime_scales_to_vlc_tick_accurately() {
        // 1.5 seconds at 600 timescale -> 900 / 600 = 1.5 s = 1_500_000 + VLC_TICK_0
        let t = CmTime::new(900, 600);
        assert_eq!(vlc_cmtime_to_tick(t), VLC_TICK_0 + 1_500_000);

        // Rounding half away from zero: 1 / 3_000_000 -> rounds to 0, 2 / 3_000_000 -> 1
        assert_eq!(vlc_cmtime_to_tick(CmTime::new(1, 3_000_000)), VLC_TICK_0);
        assert_eq!(vlc_cmtime_to_tick(CmTime::new(2, 3_000_000)), VLC_TICK_0 + 1);

        // Invalid CMTime returns VLC_TICK_INVALID
        assert_eq!(vlc_cmtime_to_tick(CmTime::default()), VLC_TICK_INVALID);
    }

    #[test]
    fn open_selects_trimmed_uid_or_falls_back_and_enforces_guards() {
        let mut backend = MockBackend::with_single_camera("  cam-01  ");
        backend.video_devices.push(AvCaptureDeviceInfo {
            unique_id: "cam-02".to_string(),
            model_id: "External USB".to_string(),
            media_type: AvMediaType::Video,
            in_use_by_another_app: false,
            is_default_video: false,
        });

        // Trimmed UID match selects cam-01
        let demux = VlcAvCaptureDemux::open(backend, "cam-01", Some(250)).unwrap();
        assert_eq!(demux.device().model_id, "FaceTime HD Camera");
        assert_eq!(
            demux.control(DemuxControlQuery::GetPtsDelay).unwrap(),
            VlcValue::Int(vlc_tick_from_ms(250))
        );
        assert_eq!(
            demux.control(DemuxControlQuery::CanPause).unwrap(),
            VlcValue::Bool(false)
        );

        // Permission denied fails cleanly
        let mut denied = MockBackend::with_single_camera("cam-01");
        denied.access_granted = false;
        assert!(VlcAvCaptureDemux::open(denied, "cam-01", None).is_err());

        // Exclusive lock fails cleanly
        let mut busy = MockBackend::with_single_camera("cam-01");
        busy.video_devices[0].in_use_by_another_app = true;
        assert!(VlcAvCaptureDemux::open(busy, "cam-01", None).is_err());
    }

    #[test]
    fn demux_emits_es_on_first_frame_and_deduplicates_duplicate_pts() {
        let backend = MockBackend::with_single_camera("cam-01");
        let mut demux = VlcAvCaptureDemux::open(backend, "cam-01", None).unwrap();

        // Initially no frame is available
        assert_eq!(
            demux.demux().unwrap(),
            DemuxStep::NoFrame {
                sleep_hint: VLC_HARD_MIN_SLEEP
            }
        );

        // Deliver a 2x2 BGRA frame (4 bytes/pixel * 2 = 8 bytesPerRow, 16 bytes total)
        let pixels = vec![0x11u8; 16];
        let img = CapturedImageBuffer::new(2, 2, 8, pixels.clone()).unwrap();
        demux.output().capture_output(CaptureSampleBuffer {
            presentation_timestamp: CmTime::new(30, 30),
            image_buffer: img,
        });

        let step = demux.demux().unwrap();
        match step {
            DemuxStep::Frame {
                pcr,
                frame,
                newly_added_es,
            } => {
                assert_eq!(pcr, VLC_TICK_0 + CLOCK_FREQ);
                assert_eq!(frame.pts, VLC_TICK_0 + CLOCK_FREQ);
                assert_eq!(frame.data, pixels);
                let es = newly_added_es.expect("first frame must register ES");
                assert_eq!(es.format.codec, VLC_CODEC_BGRA);
                assert_eq!(es.format.width, 2);
                assert_eq!(es.format.height, 2);
                assert_eq!(es.format.frame_rate, 1);
                assert_eq!(es.format.frame_rate_base, 30);
            }
            other => panic!("expected Frame, got {other:?}"),
        }

        // Calling demux again without a new frame returns NoFrame because previousPts == currentPts
        assert_eq!(
            demux.demux().unwrap(),
            DemuxStep::NoFrame {
                sleep_hint: VLC_HARD_MIN_SLEEP
            }
        );

        // Subsequent frame does not re-create ES
        let pixels2 = vec![0x22u8; 16];
        let img2 = CapturedImageBuffer::new(2, 2, 8, pixels2.clone()).unwrap();
        demux.output().capture_output(CaptureSampleBuffer {
            presentation_timestamp: CmTime::new(31, 30),
            image_buffer: img2,
        });
        match demux.demux().unwrap() {
            DemuxStep::Frame {
                frame,
                newly_added_es,
                ..
            } => {
                assert!(newly_added_es.is_none());
                assert_eq!(frame.data, pixels2);
            }
            other => panic!("expected Frame, got {other:?}"),
        }

        demux.close();
        assert!(!demux.is_running());
    }
}
