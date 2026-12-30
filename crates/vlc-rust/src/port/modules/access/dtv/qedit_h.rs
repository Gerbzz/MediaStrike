//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/qedit.h`.
//!
//! Original provenance:
//! - File: `modules/access/dtv/qedit.h` — DirectShow BDA SampleGrabber headers for VLC
//! - Copyright (C) 2007 the VideoLAN team (Author: Ken Self)
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   compatible with VLC's `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! This module provides safe, pure-Rust equivalents of the COM `GUID` identifiers,
//! `AM_MEDIA_TYPE` / `IMediaSample` metadata wrappers, `ISampleGrabberCB` callback
//! interface, and `ISampleGrabber` filter interface used by the Windows BDA DTV
//! capture module.

use std::fmt;

use crate::prelude::*;

/// Windows COM `HRESULT` status code wrapper.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HResult(pub i32);

impl HResult {
    /// Operation completed successfully (`S_OK`).
    pub const S_OK: Self = Self(0x0000_0000);
    /// Operation completed successfully with false/partial condition (`S_FALSE`).
    pub const S_FALSE: Self = Self(0x0000_0001);
    /// Method is not implemented (`E_NOTIMPL`).
    pub const E_NOTIMPL: Self = Self(0x8000_4001_u32 as i32);
    /// Interface is not supported (`E_NOINTERFACE`).
    pub const E_NOINTERFACE: Self = Self(0x8000_4002_u32 as i32);
    /// Invalid pointer argument (`E_POINTER`).
    pub const E_POINTER: Self = Self(0x8000_4003_u32 as i32);
    /// Unspecified failure (`E_FAIL`).
    pub const E_FAIL: Self = Self(0x8000_4005_u32 as i32);
    /// One or more arguments are invalid (`E_INVALIDARG`).
    pub const E_INVALIDARG: Self = Self(0x8007_0057_u32 as i32);
    /// Filter is in the wrong state for the requested operation (`VFW_E_WRONG_STATE`).
    pub const VFW_E_WRONG_STATE: Self = Self(0x8004_0227_u32 as i32);
    /// Sample buffer is not yet available (`VFW_E_NOT_CONNECTED`).
    pub const VFW_E_NOT_CONNECTED: Self = Self(0x8004_0209_u32 as i32);

    /// Returns `true` when the `HRESULT` indicates success (`>= 0`, matching `SUCCEEDED(hr)`).
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Returns `true` when the `HRESULT` indicates failure (`< 0`, matching `FAILED(hr)`).
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Converts this `HRESULT` into a `VlcResult<()>`.
    pub fn into_vlc_result(self) -> VlcResult<()> {
        if self.succeeded() {
            Ok(())
        } else if self == Self::E_INVALIDARG || self == Self::E_POINTER {
            Err(VlcError::InvalidArg(format!("{self}")))
        } else if self == Self::E_NOTIMPL || self == Self::E_NOINTERFACE {
            Err(VlcError::Unsupported(format!("{self}")))
        } else {
            Err(VlcError::Generic(format!("{self}")))
        }
    }
}

impl Default for HResult {
    fn default() -> Self {
        Self::S_OK
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08x})", self.0 as u32)
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08x}", self.0 as u32)
    }
}

/// COM / DirectShow 128-bit Globally Unique Identifier (`GUID` / `IID` / `REFIID`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Creates a `Guid` from the standard `DEFINE_GUID` fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Returns the canonical 16-byte mixed-endian Microsoft GUID representation.
    pub const fn to_bytes_le(self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0], d1[1], d1[2], d1[3], d2[0], d2[1], d3[0], d3[1], self.data4[0], self.data4[1],
            self.data4[2], self.data4[3], self.data4[4], self.data4[5], self.data4[6],
            self.data4[7],
        ]
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Guid({self})")
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7]
        )
    }
}

/// Standard `IUnknown` interface identifier (`00000000-0000-0000-c000-000000000046`).
pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `IID_ISampleGrabberCB` (`0579154a-2b53-4994-b0d0-e773148eff85`).
///
/// Matches `DEFINE_GUID(IID_ISampleGrabberCB, 0x0579154a, 0x2b53, 0x4994, 0xb0,0xd0, 0xe7,0x73,0x14,0x8e,0xff,0x85);`
pub const IID_ISAMPLE_GRABBER_CB: Guid = Guid::new(
    0x0579_154a,
    0x2b53,
    0x4994,
    [0xb0, 0xd0, 0xe7, 0x73, 0x14, 0x8e, 0xff, 0x85],
);

/// `IID_ISampleGrabber` (`6b652fff-11fe-4fce-92ad-0266b5d7c78f`).
///
/// Matches `DEFINE_GUID(IID_ISampleGrabber, 0x6b652fff, 0x11fe, 0x4fce, 0x92,0xad, 0x02,0x66,0xb5,0xd7,0xc7,0x8f);`
pub const IID_ISAMPLE_GRABBER: Guid = Guid::new(
    0x6b65_2fff,
    0x11fe,
    0x4fce,
    [0x92, 0xad, 0x02, 0x66, 0xb5, 0xd7, 0xc7, 0x8f],
);

/// DirectShow `AM_MEDIA_TYPE` descriptor passed to `ISampleGrabber::SetMediaType`
/// and retrieved via `ISampleGrabber::GetConnectedMediaType`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AmMediaType {
    pub majortype: Guid,
    pub subtype: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub formattype: Guid,
    pub format: Vec<u8>,
}

impl AmMediaType {
    /// Constructs a minimal `AmMediaType` from major type and subtype GUIDs.
    pub fn new(majortype: Guid, subtype: Guid) -> Self {
        Self {
            majortype,
            subtype,
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of DirectShow `IMediaSample` passed to
/// `ISampleGrabberCB::SampleCB` and returned by `ISampleGrabber::GetCurrentSample`.
pub trait IMediaSample {
    /// Returns the valid payload bytes (`GetPointer` + `GetActualDataLength`).
    fn data(&self) -> &[u8];

    /// Returns the total capacity of the sample buffer in bytes (`GetSize`).
    fn buffer_size(&self) -> usize;

    /// Returns the sample start and end timestamps in 100-nanosecond DirectShow
    /// reference-time units (`GetTime`), if present.
    fn time_100ns(&self) -> Option<(i64, i64)>;

    /// Returns `true` if this sample is a synchronization/keyframe point (`IsSyncPoint`).
    fn is_sync_point(&self) -> bool;

    /// Returns `true` if this sample is marked as preroll (`IsPreroll`).
    fn is_preroll(&self) -> bool;

    /// Returns `true` if this sample signals a stream discontinuity (`IsDiscontinuity`).
    fn is_discontinuity(&self) -> bool;

    /// Returns the attached `AM_MEDIA_TYPE` if the media type changed on this sample (`GetMediaType`).
    fn media_type(&self) -> Option<&AmMediaType>;
}

/// Owned safe implementation of `IMediaSample`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSample {
    pub payload: Vec<u8>,
    pub capacity: usize,
    pub time_range_100ns: Option<(i64, i64)>,
    pub sync_point: bool,
    pub preroll: bool,
    pub discontinuity: bool,
    pub media_type: Option<AmMediaType>,
}

impl MediaSample {
    /// Creates a new `MediaSample` wrapping `payload`.
    pub fn new(payload: Vec<u8>) -> Self {
        let capacity = payload.len();
        Self {
            payload,
            capacity,
            time_range_100ns: None,
            sync_point: false,
            preroll: false,
            discontinuity: false,
            media_type: None,
        }
    }

    /// Converts this `MediaSample` into a `VlcFrame` using `CLOCK_FREQ` scaling.
    pub fn to_vlc_frame(&self, sample_time_sec: Option<f64>) -> VlcFrame {
        let mut frame = VlcFrame::new(self.payload.clone());
        if let Some((start_100ns, end_100ns)) = self.time_range_100ns {
            // DirectShow reference time is in 100ns units (10_000_000 ticks/sec).
            frame.pts = VLC_TICK_0 + (start_100ns / 10);
            if end_100ns >= start_100ns {
                frame.length = (end_100ns - start_100ns) / 10;
            }
        } else if let Some(sec) = sample_time_sec {
            frame.pts = sample_time_to_vlc_tick(sec);
        }
        frame
    }
}

impl IMediaSample for MediaSample {
    fn data(&self) -> &[u8] {
        &self.payload
    }

    fn buffer_size(&self) -> usize {
        self.capacity.max(self.payload.len())
    }

    fn time_100ns(&self) -> Option<(i64, i64)> {
        self.time_range_100ns
    }

    fn is_sync_point(&self) -> bool {
        self.sync_point
    }

    fn is_preroll(&self) -> bool {
        self.preroll
    }

    fn is_discontinuity(&self) -> bool {
        self.discontinuity
    }

    fn media_type(&self) -> Option<&AmMediaType> {
        self.media_type.as_ref()
    }
}

/// Converts a DirectShow `SampleTime` (seconds as `f64`) to a `VlcTick`.
pub fn sample_time_to_vlc_tick(sample_time_sec: f64) -> VlcTick {
    if !sample_time_sec.is_finite() || sample_time_sec < 0.0 {
        return VLC_TICK_INVALID;
    }
    let ticks = (sample_time_sec * CLOCK_FREQ as f64).round();
    if ticks >= i64::MAX as f64 {
        i64::MAX
    } else {
        VLC_TICK_0.saturating_add(ticks as i64)
    }
}

/// Selects which `ISampleGrabberCB` method `ISampleGrabber` invokes on each sample.
///
/// Matches the `WhichMethodToCallback` `LONG` parameter of `ISampleGrabber::SetCallback`:
/// - `0` -> `SampleCB`
/// - `1` -> `BufferCB`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum CallbackMethod {
    #[default]
    SampleCb = 0,
    BufferCb = 1,
}

impl TryFrom<i32> for CallbackMethod {
    type Error = HResult;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::SampleCb),
            1 => Ok(Self::BufferCb),
            _ => Err(HResult::E_INVALIDARG),
        }
    }
}

/// Base COM `IUnknown` contract mirrored safely in pure Rust.
pub trait IUnknown {
    /// Checks whether the object supports the requested interface `riid`.
    fn query_interface(&self, riid: &Guid) -> HResult;

    /// Increments the COM reference count and returns the new count.
    fn add_ref(&mut self) -> u32;

    /// Decrements the COM reference count and returns the remaining count.
    fn release(&mut self) -> u32;
}

/// Callback interface mirrored from `ISampleGrabberCB` in `modules/access/dtv/qedit.h`.
pub trait ISampleGrabberCB: IUnknown {
    /// Invoked when `CallbackMethod::SampleCb` (`0`) is selected.
    fn sample_cb(&mut self, sample_time: f64, sample: &dyn IMediaSample) -> HResult;

    /// Invoked when `CallbackMethod::BufferCb` (`1`) is selected.
    fn buffer_cb(&mut self, sample_time: f64, buffer: &[u8]) -> HResult;
}

/// Filter interface mirrored from `ISampleGrabber` in `modules/access/dtv/qedit.h`.
pub trait ISampleGrabber: IUnknown {
    /// Configures whether the filter stops delivering after receiving one sample.
    fn set_one_shot(&mut self, one_shot: bool) -> HResult;

    /// Configures the desired input media type constraint.
    fn set_media_type(&mut self, media_type: &AmMediaType) -> HResult;

    /// Retrieves the currently connected media type.
    fn get_connected_media_type(&self, media_type: &mut AmMediaType) -> HResult;

    /// Enables or disables internal buffering of the most recent sample.
    fn set_buffer_samples(&mut self, buffer_them: bool) -> HResult;

    /// Retrieves the size or contents of the last buffered sample.
    ///
    /// When `buffer` is `None`, writes the required byte length into `buffer_size`.
    /// When `buffer` is `Some(dst)`, copies up to `dst.len()` bytes and writes
    /// the byte count into `buffer_size`.
    fn get_current_buffer(&self, buffer_size: &mut i32, buffer: Option<&mut [u8]>) -> HResult;

    /// Retrieves a clone of the most recently buffered `MediaSample`.
    fn get_current_sample(&self) -> Result<MediaSample, HResult>;

    /// Installs or clears (`None`) the `ISampleGrabberCB` callback and delivery mode.
    fn set_callback(
        &mut self,
        callback: Option<Box<dyn ISampleGrabberCB + Send>>,
        which_method_to_callback: CallbackMethod,
    ) -> HResult;
}

/// Pure-Rust stateful implementation of the DirectShow `SampleGrabber` filter.
pub struct SampleGrabber {
    ref_count: u32,
    one_shot: bool,
    one_shot_fired: bool,
    requested_media_type: Option<AmMediaType>,
    connected_media_type: Option<AmMediaType>,
    buffer_samples: bool,
    current_sample: Option<MediaSample>,
    callback: Option<Box<dyn ISampleGrabberCB + Send>>,
    callback_method: CallbackMethod,
}

impl Default for SampleGrabber {
    fn default() -> Self {
        Self::new()
    }
}

impl SampleGrabber {
    /// Creates a new `SampleGrabber` instance with initial COM reference count `1`.
    pub fn new() -> Self {
        Self {
            ref_count: 1,
            one_shot: false,
            one_shot_fired: false,
            requested_media_type: None,
            connected_media_type: None,
            buffer_samples: false,
            current_sample: None,
            callback: None,
            callback_method: CallbackMethod::SampleCb,
        }
    }

    /// Simulates pin connection with `media_type`, validating against `requested_media_type`
    /// if one was configured via `set_media_type`.
    pub fn connect(&mut self, media_type: AmMediaType) -> HResult {
        if let Some(req) = &self.requested_media_type {
            let zero = Guid::default();
            if req.majortype != zero && req.majortype != media_type.majortype {
                return HResult::E_INVALIDARG;
            }
            if req.subtype != zero && req.subtype != media_type.subtype {
                return HResult::E_INVALIDARG;
            }
        }
        self.connected_media_type = Some(media_type);
        self.one_shot_fired = false;
        HResult::S_OK
    }

    /// Resets the one-shot latched state so another single sample may be captured.
    pub fn reset_one_shot(&mut self) {
        self.one_shot_fired = false;
    }

    /// Delivers an incoming sample through the `SampleGrabber` filter, updating
    /// the buffered sample (if `buffer_samples` is enabled) and invoking the
    /// registered `ISampleGrabberCB` method.
    pub fn receive_sample(&mut self, sample_time: f64, sample: MediaSample) -> HResult {
        if self.one_shot && self.one_shot_fired {
            return HResult::S_FALSE;
        }

        if self.buffer_samples {
            self.current_sample = Some(sample.clone());
        }

        let hr = if let Some(cb) = self.callback.as_mut() {
            match self.callback_method {
                CallbackMethod::SampleCb => cb.sample_cb(sample_time, &sample),
                CallbackMethod::BufferCb => cb.buffer_cb(sample_time, sample.data()),
            }
        } else {
            HResult::S_OK
        };

        if self.one_shot {
            self.one_shot_fired = true;
        }
        hr
    }

    /// Returns whether `SetOneShot` is currently enabled.
    pub const fn is_one_shot(&self) -> bool {
        self.one_shot
    }

    /// Returns whether `SetBufferSamples` is currently enabled.
    pub const fn is_buffering_samples(&self) -> bool {
        self.buffer_samples
    }
}

impl IUnknown for SampleGrabber {
    fn query_interface(&self, riid: &Guid) -> HResult {
        if *riid == IID_IUNKNOWN || *riid == IID_ISAMPLE_GRABBER {
            HResult::S_OK
        } else {
            HResult::E_NOINTERFACE
        }
    }

    fn add_ref(&mut self) -> u32 {
        self.ref_count = self.ref_count.saturating_add(1);
        self.ref_count
    }

    fn release(&mut self) -> u32 {
        self.ref_count = self.ref_count.saturating_sub(1);
        self.ref_count
    }
}

impl ISampleGrabber for SampleGrabber {
    fn set_one_shot(&mut self, one_shot: bool) -> HResult {
        self.one_shot = one_shot;
        if !one_shot {
            self.one_shot_fired = false;
        }
        HResult::S_OK
    }

    fn set_media_type(&mut self, media_type: &AmMediaType) -> HResult {
        self.requested_media_type = Some(media_type.clone());
        HResult::S_OK
    }

    fn get_connected_media_type(&self, media_type: &mut AmMediaType) -> HResult {
        match &self.connected_media_type {
            Some(connected) => {
                *media_type = connected.clone();
                HResult::S_OK
            }
            None => HResult::VFW_E_NOT_CONNECTED,
        }
    }

    fn set_buffer_samples(&mut self, buffer_them: bool) -> HResult {
        self.buffer_samples = buffer_them;
        if !buffer_them {
            self.current_sample = None;
        }
        HResult::S_OK
    }

    fn get_current_buffer(&self, buffer_size: &mut i32, buffer: Option<&mut [u8]>) -> HResult {
        if !self.buffer_samples {
            return HResult::VFW_E_WRONG_STATE;
        }
        let Some(sample) = &self.current_sample else {
            return HResult::VFW_E_WRONG_STATE;
        };
        let data = sample.data();
        let Ok(data_len_i32) = i32::try_from(data.len()) else {
            return HResult::E_FAIL;
        };

        match buffer {
            None => {
                *buffer_size = data_len_i32;
                HResult::S_OK
            }
            Some(dst) => {
                let copy_len = dst.len().min(data.len());
                dst[..copy_len].copy_from_slice(&data[..copy_len]);
                *buffer_size = copy_len as i32;
                if copy_len < data.len() {
                    HResult::S_FALSE
                } else {
                    HResult::S_OK
                }
            }
        }
    }

    fn get_current_sample(&self) -> Result<MediaSample, HResult> {
        if !self.buffer_samples {
            return Err(HResult::VFW_E_WRONG_STATE);
        }
        self.current_sample
            .clone()
            .ok_or(HResult::VFW_E_WRONG_STATE)
    }

    fn set_callback(
        &mut self,
        callback: Option<Box<dyn ISampleGrabberCB + Send>>,
        which_method_to_callback: CallbackMethod,
    ) -> HResult {
        self.callback = callback;
        self.callback_method = which_method_to_callback;
        HResult::S_OK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct RecordingCb {
        ref_count: u32,
        events: Arc<Mutex<Vec<(String, f64, Vec<u8>)>>>,
    }

    impl RecordingCb {
        fn new(events: Arc<Mutex<Vec<(String, f64, Vec<u8>)>>>) -> Self {
            Self {
                ref_count: 1,
                events,
            }
        }
    }

    impl IUnknown for RecordingCb {
        fn query_interface(&self, riid: &Guid) -> HResult {
            if *riid == IID_IUNKNOWN || *riid == IID_ISAMPLE_GRABBER_CB {
                HResult::S_OK
            } else {
                HResult::E_NOINTERFACE
            }
        }

        fn add_ref(&mut self) -> u32 {
            self.ref_count += 1;
            self.ref_count
        }

        fn release(&mut self) -> u32 {
            self.ref_count = self.ref_count.saturating_sub(1);
            self.ref_count
        }
    }

    impl ISampleGrabberCB for RecordingCb {
        fn sample_cb(&mut self, sample_time: f64, sample: &dyn IMediaSample) -> HResult {
            self.events
                .lock()
                .unwrap()
                .push(("sample_cb".to_string(), sample_time, sample.data().to_vec()));
            HResult::S_OK
        }

        fn buffer_cb(&mut self, sample_time: f64, buffer: &[u8]) -> HResult {
            self.events
                .lock()
                .unwrap()
                .push(("buffer_cb".to_string(), sample_time, buffer.to_vec()));
            HResult::S_OK
        }
    }

    #[test]
    fn guids_match_upstream_definitions() {
        assert_eq!(
            IID_ISAMPLE_GRABBER_CB.to_string(),
            "0579154a-2b53-4994-b0d0-e773148eff85"
        );
        assert_eq!(
            IID_ISAMPLE_GRABBER.to_string(),
            "6b652fff-11fe-4fce-92ad-0266b5d7c78f"
        );

        let grabber = SampleGrabber::new();
        assert_eq!(grabber.query_interface(&IID_ISAMPLE_GRABBER), HResult::S_OK);
        assert_eq!(
            grabber.query_interface(&IID_ISAMPLE_GRABBER_CB),
            HResult::E_NOINTERFACE
        );
    }

    #[test]
    fn buffer_samples_and_one_shot_behavior() {
        let mut grabber = SampleGrabber::new();
        let mut size = 0;
        assert_eq!(
            grabber.get_current_buffer(&mut size, None),
            HResult::VFW_E_WRONG_STATE
        );

        assert_eq!(grabber.set_buffer_samples(true), HResult::S_OK);
        assert_eq!(grabber.set_one_shot(true), HResult::S_OK);

        let ts_packet = vec![0x47, 0x40, 0x00, 0x10];
        assert_eq!(
            grabber.receive_sample(1.5, MediaSample::new(ts_packet.clone())),
            HResult::S_OK
        );
        // Second sample is ignored while one-shot is latched.
        assert_eq!(
            grabber.receive_sample(2.0, MediaSample::new(vec![0x47, 0x00, 0x00, 0x11])),
            HResult::S_FALSE
        );

        assert_eq!(grabber.get_current_buffer(&mut size, None), HResult::S_OK);
        assert_eq!(size, 4);

        let mut out = vec![0u8; 4];
        assert_eq!(
            grabber.get_current_buffer(&mut size, Some(&mut out)),
            HResult::S_OK
        );
        assert_eq!(out, ts_packet);
        assert_eq!(grabber.get_current_sample().unwrap().data(), ts_packet.as_slice());
    }

    #[test]
    fn callback_dispatch_and_media_type_connection() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut grabber = SampleGrabber::new();

        let major = Guid::new(0x7364_7561, 0x0000, 0x0010, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
        let sub = Guid::new(0x0000_0001, 0x0000, 0x0010, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
        assert_eq!(
            grabber.set_media_type(&AmMediaType::new(major, sub)),
            HResult::S_OK
        );
        assert_eq!(grabber.connect(AmMediaType::new(major, sub)), HResult::S_OK);

        let mut connected = AmMediaType::default();
        assert_eq!(
            grabber.get_connected_media_type(&mut connected),
            HResult::S_OK
        );
        assert_eq!(connected.majortype, major);
        assert_eq!(connected.subtype, sub);

        assert_eq!(
            grabber.set_callback(
                Some(Box::new(RecordingCb::new(Arc::clone(&events)))),
                CallbackMethod::BufferCb
            ),
            HResult::S_OK
        );
        assert_eq!(
            grabber.receive_sample(0.25, MediaSample::new(vec![1, 2, 3])),
            HResult::S_OK
        );

        let guard = events.lock().unwrap();
        assert_eq!(guard.len(), 1);
        assert_eq!(guard[0].0, "buffer_cb");
        assert_eq!(guard[0].1, 0.25);
        assert_eq!(guard[0].2, vec![1, 2, 3]);
    }

    #[test]
    fn sample_time_and_hresult_conversions() {
        assert_eq!(sample_time_to_vlc_tick(1.0), vlc_tick_from_sec(1) + VLC_TICK_0);
        assert_eq!(sample_time_to_vlc_tick(-1.0), VLC_TICK_INVALID);
        assert!(HResult::S_OK.into_vlc_result().is_ok());
        assert!(HResult::E_INVALIDARG.into_vlc_result().is_err());

        let mut sample = MediaSample::new(vec![0x47; 188]);
        sample.time_range_100ns = Some((10_000_000, 15_000_000));
        let frame = sample.to_vlc_frame(None);
        assert_eq!(frame.pts, vlc_tick_from_sec(1) + VLC_TICK_0);
        assert_eq!(frame.length, vlc_tick_from_ms(500));
    }
}
