//! Pure-Rust port of `videolan/vlc` `modules/access/dshow/filter.h`.
//!
//! DirectShow access module declarations and state implementations:
//! `VLCMediaSample`, `FreeMediaType`, `CopyMediaType`, `GetFourCCFromMediaType`,
//! `CapturePin`, `CaptureFilter`, `CaptureEnumPins`, and `CaptureEnumMediaTypes`.
//!
//! Upstream provenance: `modules/access/dshow/filter.h`
//! Copyright (C) 2002-2004, 2008 VLC authors and VideoLAN
//! Author: Gildas Bazin <gbazin@videolan.org>
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Windows COM `HRESULT` return code.
pub type HResult = i32;

/// DirectShow `REFERENCE_TIME` (100-nanosecond units).
pub type ReferenceTime = i64;

pub const S_OK: HResult = 0;
pub const S_FALSE: HResult = 1;
pub const E_NOTIMPL: HResult = -2147467263; // 0x80004001
pub const E_NOINTERFACE: HResult = -2147467262; // 0x80004002
pub const E_POINTER: HResult = -2147467261; // 0x80004003
pub const E_FAIL: HResult = -2147467259; // 0x80004005
pub const E_INVALIDARG: HResult = -2147024809; // 0x80070057
pub const VFW_E_NOT_CONNECTED: HResult = -2147220983; // 0x80040209
pub const VFW_E_TYPE_NOT_ACCEPTED: HResult = -2147220950; // 0x8004022A
pub const VFW_E_NO_MORE_ITEMS: HResult = -2147220945; // 0x8004022F

/// DirectShow / COM globally unique identifier (`GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const ZERO: Self = Self {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };

    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Standard DirectShow base media subtype GUID (`{xxxxxxxx-0000-0010-8000-00AA00389B71}`).
    pub const fn from_fourcc(fourcc: VlcFourcc) -> Self {
        Self {
            data1: fourcc.0,
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        }
    }

    /// Returns `true` when this GUID matches `{xxxxxxxx-0000-0010-8000-00AA00389B71}`.
    pub const fn is_standard_multimedia_guid(&self) -> bool {
        self.data2 == 0x0000
            && self.data3 == 0x0010
            && self.data4[0] == 0x80
            && self.data4[1] == 0x00
            && self.data4[2] == 0x00
            && self.data4[3] == 0xAA
            && self.data4[4] == 0x00
            && self.data4[5] == 0x38
            && self.data4[6] == 0x9B
            && self.data4[7] == 0x71
    }
}

/// Well-known DirectShow `AM_MEDIA_TYPE` major types, subtypes, and format GUIDs.
pub mod media_guids {
    use super::Guid;

    pub const MEDIATYPE_VIDEO: Guid =
        Guid::new(0x7364_6976, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);
    pub const MEDIATYPE_AUDIO: Guid =
        Guid::new(0x7364_7561, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);
    pub const MEDIATYPE_STREAM: Guid =
        Guid::new(0xE436_EB83, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);

    pub const MEDIASUBTYPE_RGB1: Guid =
        Guid::new(0xE436_EB78, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_RGB4: Guid =
        Guid::new(0xE436_EB79, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_RGB8: Guid =
        Guid::new(0xE436_EB7A, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_RGB555: Guid =
        Guid::new(0xE436_EB7C, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_RGB565: Guid =
        Guid::new(0xE436_EB7B, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_RGB24: Guid =
        Guid::new(0xE436_EB7D, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_RGB32: Guid =
        Guid::new(0xE436_EB7E, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const MEDIASUBTYPE_ARGB32: Guid =
        Guid::new(0x773C_9AC0, 0x3274, 0x11D0, [0xB7, 0x24, 0x00, 0xAA, 0x00, 0x6C, 0x1A, 0x01]);
    pub const MEDIASUBTYPE_PCM: Guid =
        Guid::new(0x0000_0001, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);
    pub const MEDIASUBTYPE_IEEE_FLOAT: Guid =
        Guid::new(0x0000_0003, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);
    pub const MEDIASUBTYPE_DOLBY_AC3_SPDIF: Guid =
        Guid::new(0x0000_0092, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);

    pub const FORMAT_VIDEOINFO: Guid =
        Guid::new(0x0558_9F80, 0xC356, 0x11CE, [0xBF, 0x01, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A]);
    pub const FORMAT_VIDEOINFO2: Guid =
        Guid::new(0xF72A_76A0, 0xEB0A, 0x11D0, [0xAC, 0xE4, 0x00, 0x00, 0xC0, 0xCC, 0x16, 0xBA]);
    pub const FORMAT_WAVEFORMATEX: Guid =
        Guid::new(0x0558_9F81, 0xC356, 0x11CE, [0xBF, 0x01, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A]);

    pub const IID_IUNKNOWN: Guid =
        Guid::new(0x0000_0000, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
    pub const IID_IPIN: Guid =
        Guid::new(0x56A8_6891, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const IID_IMEMINPUTPIN: Guid =
        Guid::new(0x56A8_689D, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const IID_IBASEFILTER: Guid =
        Guid::new(0x56A8_6895, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const IID_IENUMPINS: Guid =
        Guid::new(0x56A8_6892, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
    pub const IID_IENUMMEDIATYPES: Guid =
        Guid::new(0x89C3_1040, 0x846B, 0x11CE, [0x97, 0xD3, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A]);
}

/// Safe pure-Rust representation of DirectShow `AM_MEDIA_TYPE`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AmMediaType {
    pub major_type: Guid,
    pub subtype: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub format_type: Guid,
    pub pb_format: Vec<u8>,
}

impl AmMediaType {
    pub fn empty() -> Self {
        Self::default()
    }
}

/// Safe pure-Rust equivalent of `dshow::FreeMediaType(AM_MEDIA_TYPE&)`.
pub fn free_media_type(mt: &mut AmMediaType) {
    mt.pb_format.clear();
    mt.pb_format.shrink_to_fit();
    mt.format_type = Guid::ZERO;
    mt.sample_size = 0;
    mt.fixed_size_samples = false;
    mt.temporal_compression = false;
    mt.major_type = Guid::ZERO;
    mt.subtype = Guid::ZERO;
}

/// Safe pure-Rust equivalent of `dshow::CopyMediaType(AM_MEDIA_TYPE*, const AM_MEDIA_TYPE*)`.
pub fn copy_media_type(target: &mut AmMediaType, source: &AmMediaType) -> HResult {
    *target = source.clone();
    S_OK
}

/// Safe pure-Rust equivalent of `dshow::GetFourCCFromMediaType(const AM_MEDIA_TYPE&)`.
///
/// Maps DirectShow media `major_type` / `subtype` (and standard multimedia GUIDs)
/// to a VLC `VlcFourcc` codec/chroma code.
pub fn get_fourcc_from_media_type(media_type: &AmMediaType) -> VlcFourcc {
    if media_type.major_type == media_guids::MEDIATYPE_VIDEO {
        let sub = media_type.subtype;
        if sub == media_guids::MEDIASUBTYPE_RGB1 {
            return VlcFourcc::from_bytes(*b"RGB1");
        }
        if sub == media_guids::MEDIASUBTYPE_RGB4 {
            return VlcFourcc::from_bytes(*b"RGB4");
        }
        if sub == media_guids::MEDIASUBTYPE_RGB8 {
            return VlcFourcc::from_bytes(*b"RGB8");
        }
        if sub == media_guids::MEDIASUBTYPE_RGB555 {
            return VlcFourcc::from_bytes(*b"RV15");
        }
        if sub == media_guids::MEDIASUBTYPE_RGB565 {
            return VlcFourcc::from_bytes(*b"RV16");
        }
        if sub == media_guids::MEDIASUBTYPE_RGB24 {
            return VlcFourcc::from_bytes(*b"RV24");
        }
        if sub == media_guids::MEDIASUBTYPE_RGB32 {
            return VlcFourcc::from_bytes(*b"RV32");
        }
        if sub == media_guids::MEDIASUBTYPE_ARGB32 {
            return VlcFourcc::from_bytes(*b"RGBA");
        }
        if sub.is_standard_multimedia_guid() {
            return VlcFourcc(sub.data1);
        }
        return VlcFourcc(0);
    }

    if media_type.major_type == media_guids::MEDIATYPE_AUDIO {
        let sub = media_type.subtype;
        if sub == media_guids::MEDIASUBTYPE_PCM {
            return VlcFourcc::from_bytes(*b"araw");
        }
        if sub == media_guids::MEDIASUBTYPE_IEEE_FLOAT {
            return VlcFourcc::from_bytes(*b"fl32");
        }
        if sub == media_guids::MEDIASUBTYPE_DOLBY_AC3_SPDIF {
            return VlcFourcc::from_bytes(*b"spdi");
        }
        if sub.is_standard_multimedia_guid() {
            return VlcFourcc(sub.data1);
        }
        return VlcFourcc(0);
    }

    if media_type.major_type == media_guids::MEDIATYPE_STREAM {
        return VlcFourcc::from_bytes(*b"mp2t");
    }

    VlcFourcc(0)
}

/// DirectShow `PIN_DIRECTION`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PinDirection {
    Input,
    Output,
}

/// DirectShow `PIN_INFO`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PinInfo {
    pub dir: PinDirection,
    pub ach_name: String,
    pub has_filter: bool,
}

/// DirectShow `FILTER_STATE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FilterState {
    #[default]
    Stopped,
    Paused,
    Running,
}

/// DirectShow `FILTER_INFO`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FilterInfo {
    pub ach_name: String,
    pub has_graph: bool,
}

/// DirectShow `ALLOCATOR_PROPERTIES`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AllocatorProperties {
    pub c_buffers: i32,
    pub cb_buffer: i32,
    pub cb_align: i32,
    pub cb_prefix: i32,
}

/// Trait representing DirectShow `IMediaSample`.
pub trait MediaSample: Send + Sync {
    fn payload(&self) -> &[u8];
    fn actual_data_length(&self) -> usize;
    fn size(&self) -> usize;
    fn get_time(&self) -> Result<(ReferenceTime, ReferenceTime), HResult>;
    fn is_sync_point(&self) -> bool;
    fn is_preroll(&self) -> bool;
    fn is_discontinuity(&self) -> bool;
}

/// Concrete in-memory `IMediaSample` implementation for pure-Rust pipelines and tests.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MemoryMediaSample {
    pub data: Vec<u8>,
    pub start_time: ReferenceTime,
    pub end_time: ReferenceTime,
    pub has_time: bool,
    pub sync_point: bool,
    pub preroll: bool,
    pub discontinuity: bool,
}

impl MemoryMediaSample {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            start_time: 0,
            end_time: 0,
            has_time: false,
            sync_point: false,
            preroll: false,
            discontinuity: false,
        }
    }

    pub fn with_time(mut self, start_time: ReferenceTime, end_time: ReferenceTime) -> Self {
        self.start_time = start_time;
        self.end_time = end_time;
        self.has_time = true;
        self
    }
}

impl MediaSample for MemoryMediaSample {
    fn payload(&self) -> &[u8] {
        &self.data
    }

    fn actual_data_length(&self) -> usize {
        self.data.len()
    }

    fn size(&self) -> usize {
        self.data.len()
    }

    fn get_time(&self) -> Result<(ReferenceTime, ReferenceTime), HResult> {
        if self.has_time {
            Ok((self.start_time, self.end_time))
        } else {
            Err(E_FAIL)
        }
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
}

/// Pure-Rust port of `dshow::VLCMediaSample`.
#[derive(Clone)]
pub struct VlcMediaSample {
    pub p_sample: Arc<dyn MediaSample>,
    pub i_timestamp: VlcTick,
}

impl std::fmt::Debug for VlcMediaSample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcMediaSample")
            .field("len", &self.p_sample.actual_data_length())
            .field("i_timestamp", &self.i_timestamp)
            .finish()
    }
}

/// Trait representing DirectShow `IMemAllocator`.
pub trait MemAllocator: Send + Sync {
    fn get_properties(&self) -> Result<AllocatorProperties, HResult>;
    fn set_properties(&self, request: &AllocatorProperties) -> Result<AllocatorProperties, HResult>;
}

/// Trait representing DirectShow `IReferenceClock`.
pub trait ReferenceClock: Send + Sync {
    fn get_time(&self) -> Result<ReferenceTime, HResult>;
}

/// Trait representing DirectShow `IFilterGraph`.
pub trait FilterGraph: Send + Sync {
    fn name(&self) -> &str;
}

/// Trait representing DirectShow `IPin`.
pub trait Pin: Send + Sync {
    fn id(&self) -> Result<String, HResult>;
    fn direction(&self) -> PinDirection;
    fn query_accept(&self, mt: &AmMediaType) -> HResult;
}

/// Trait representing DirectShow `IEnumPins`.
pub trait EnumPins: Send + Sync {
    fn next(&self, count: usize) -> (Vec<Arc<dyn Pin>>, HResult);
    fn skip(&self, count: usize) -> HResult;
    fn reset(&self) -> HResult;
    fn clone_enum(&self) -> Result<Arc<dyn EnumPins>, HResult>;
}

/// Trait representing DirectShow `IEnumMediaTypes`.
pub trait EnumMediaTypes: Send + Sync {
    fn next(&self, count: usize) -> (Vec<AmMediaType>, HResult);
    fn skip(&self, count: usize) -> HResult;
    fn reset(&self) -> HResult;
    fn clone_enum(&self) -> Result<Arc<dyn EnumMediaTypes>, HResult>;
}

/// Mutable state owned by `CapturePin`.
struct CapturePinState {
    p_connected_pin: Option<Arc<dyn Pin>>,
    media_types: Vec<AmMediaType>,
    cx_media_type: AmMediaType,
    samples_queue: VecDeque<VlcMediaSample>,
    allocator: Option<Arc<dyn MemAllocator>>,
    allocator_readonly: bool,
    flushing: bool,
    end_of_stream: bool,
    segment: (ReferenceTime, ReferenceTime, f64),
    clock: Option<Arc<dyn ReferenceClock>>,
}

/// Pure-Rust port of `dshow::CapturePin` (`IPin` + `IMemInputPin`).
pub struct CapturePin {
    /// Weak reference to parent `CaptureFilter` to avoid circular `Arc` references
    /// (matching the C++ `CaptureFilter* p_filter` comment in `filter.h`).
    p_filter: Weak<CaptureFilter>,
    pin_id: String,
    state: Mutex<CapturePinState>,
    i_ref: AtomicI32,
}

impl CapturePin {
    /// Creates a new `CapturePin` attached weakly to `p_filter` with supported media types.
    pub fn new(p_filter: Weak<CaptureFilter>, media_types: Vec<AmMediaType>) -> Arc<Self> {
        let cx_media_type = media_types.first().cloned().unwrap_or_default();
        Arc::new(Self {
            p_filter,
            pin_id: "Capture".to_string(),
            state: Mutex::new(CapturePinState {
                p_connected_pin: None,
                media_types,
                cx_media_type,
                samples_queue: VecDeque::new(),
                allocator: None,
                allocator_readonly: false,
                flushing: false,
                end_of_stream: false,
                segment: (0, 0, 1.0),
                clock: None,
            }),
            i_ref: AtomicI32::new(1),
        })
    }

    pub(crate) fn set_clock(&self, clock: Option<Arc<dyn ReferenceClock>>) {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.clock = clock;
    }

    pub(crate) fn supported_media_types(&self) -> Vec<AmMediaType> {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.media_types.clone()
    }

    /* IUnknown methods */

    pub fn query_interface(&self, riid: &Guid) -> bool {
        *riid == media_guids::IID_IUNKNOWN
            || *riid == media_guids::IID_IPIN
            || *riid == media_guids::IID_IMEMINPUTPIN
    }

    pub fn add_ref(&self) -> u32 {
        (self.i_ref.fetch_add(1, Ordering::AcqRel) + 1).max(0) as u32
    }

    pub fn release(&self) -> u32 {
        let prev = self.i_ref.fetch_sub(1, Ordering::AcqRel);
        (prev - 1).max(0) as u32
    }

    pub fn ref_count(&self) -> i32 {
        self.i_ref.load(Ordering::Acquire)
    }

    /* IPin methods */

    pub fn connect(
        &self,
        p_receive_pin: Arc<dyn Pin>,
        pmt: Option<&AmMediaType>,
    ) -> HResult {
        if let Some(mt) = pmt {
            let accept = self.query_accept(mt);
            if accept != S_OK {
                return VFW_E_TYPE_NOT_ACCEPTED;
            }
            if p_receive_pin.query_accept(mt) != S_OK {
                return VFW_E_TYPE_NOT_ACCEPTED;
            }
            let mut st = self.state.lock().expect("CapturePin state poisoned");
            st.cx_media_type = mt.clone();
            st.p_connected_pin = Some(p_receive_pin);
            return S_OK;
        }

        let mut st = self.state.lock().expect("CapturePin state poisoned");
        let matched = st
            .media_types
            .iter()
            .find(|candidate| p_receive_pin.query_accept(candidate) == S_OK)
            .cloned();
        if let Some(mt) = matched {
            st.cx_media_type = mt;
            st.p_connected_pin = Some(p_receive_pin);
            return S_OK;
        }
        VFW_E_TYPE_NOT_ACCEPTED
    }

    pub fn receive_connection(
        &self,
        p_connector: Arc<dyn Pin>,
        pmt: &AmMediaType,
    ) -> HResult {
        if p_connector.direction() != PinDirection::Output {
            return E_INVALIDARG;
        }
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        if st.p_connected_pin.is_some() {
            return E_FAIL;
        }
        if !Self::accepts_media_type(&st.media_types, pmt) {
            return VFW_E_TYPE_NOT_ACCEPTED;
        }
        st.cx_media_type = pmt.clone();
        st.p_connected_pin = Some(p_connector);
        st.end_of_stream = false;
        S_OK
    }

    pub fn disconnect(&self) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        if st.p_connected_pin.is_none() {
            return S_FALSE;
        }
        st.p_connected_pin = None;
        free_media_type(&mut st.cx_media_type);
        S_OK
    }

    pub fn connected_to(&self) -> Result<Arc<dyn Pin>, HResult> {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.p_connected_pin.clone().ok_or(VFW_E_NOT_CONNECTED)
    }

    pub fn connection_media_type(&self, pmt: &mut AmMediaType) -> HResult {
        let st = self.state.lock().expect("CapturePin state poisoned");
        if st.p_connected_pin.is_none() {
            free_media_type(pmt);
            return VFW_E_NOT_CONNECTED;
        }
        copy_media_type(pmt, &st.cx_media_type)
    }

    pub fn query_pin_info(&self) -> Result<PinInfo, HResult> {
        Ok(PinInfo {
            dir: PinDirection::Input,
            ach_name: self.pin_id.clone(),
            has_filter: self.p_filter.upgrade().is_some(),
        })
    }

    pub fn query_direction(&self) -> PinDirection {
        PinDirection::Input
    }

    pub fn query_id(&self) -> Result<String, HResult> {
        Ok(self.pin_id.clone())
    }

    pub fn query_accept(&self, pmt: &AmMediaType) -> HResult {
        let st = self.state.lock().expect("CapturePin state poisoned");
        if Self::accepts_media_type(&st.media_types, pmt) {
            S_OK
        } else {
            S_FALSE
        }
    }

    pub fn enum_media_types(self: &Arc<Self>) -> Arc<CaptureEnumMediaTypes> {
        CaptureEnumMediaTypes::new(Arc::clone(self))
    }

    pub fn query_internal_connections(&self) -> HResult {
        E_NOTIMPL
    }

    pub fn end_of_stream(&self) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.end_of_stream = true;
        S_OK
    }

    pub fn begin_flush(&self) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.flushing = true;
        st.samples_queue.clear();
        S_OK
    }

    pub fn end_flush(&self) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.flushing = false;
        S_OK
    }

    pub fn new_segment(
        &self,
        t_start: ReferenceTime,
        t_stop: ReferenceTime,
        d_rate: f64,
    ) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.segment = (t_start, t_stop, d_rate);
        S_OK
    }

    /* IMemInputPin methods */

    pub fn get_allocator(&self) -> Result<Arc<dyn MemAllocator>, HResult> {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.allocator.clone().ok_or(E_FAIL)
    }

    pub fn notify_allocator(
        &self,
        p_allocator: Arc<dyn MemAllocator>,
        b_read_only: bool,
    ) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.allocator = Some(p_allocator);
        st.allocator_readonly = b_read_only;
        S_OK
    }

    pub fn get_allocator_requirements(&self) -> Result<AllocatorProperties, HResult> {
        Err(E_NOTIMPL)
    }

    pub fn receive(&self, p_sample: Arc<dyn MediaSample>) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        if st.flushing {
            return S_FALSE;
        }
        let timestamp = match p_sample.get_time() {
            Ok((start, _end)) => start / 10, // 100ns DirectShow ticks -> 1us VLC ticks
            Err(_) => match &st.clock {
                Some(clk) => clk.get_time().map(|t| t / 10).unwrap_or(VLC_TICK_INVALID),
                None => VLC_TICK_INVALID,
            },
        };
        st.samples_queue.push_back(VlcMediaSample {
            p_sample,
            i_timestamp: timestamp,
        });
        S_OK
    }

    pub fn receive_multiple(&self, p_samples: &[Arc<dyn MediaSample>]) -> (usize, HResult) {
        let mut processed = 0;
        for sample in p_samples {
            let hr = self.receive(Arc::clone(sample));
            if hr != S_OK {
                return (processed, hr);
            }
            processed += 1;
        }
        (processed, S_OK)
    }

    pub fn receive_can_block(&self) -> HResult {
        S_FALSE
    }

    /* Custom methods */

    pub fn custom_get_sample(&self) -> Result<VlcMediaSample, HResult> {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        st.samples_queue.pop_front().ok_or(S_FALSE)
    }

    pub fn custom_get_samples(&self, external_queue: &mut VecDeque<VlcMediaSample>) -> HResult {
        let mut st = self.state.lock().expect("CapturePin state poisoned");
        if st.samples_queue.is_empty() {
            return S_FALSE;
        }
        while let Some(sample) = st.samples_queue.pop_front() {
            external_queue.push_back(sample);
        }
        S_OK
    }

    pub fn custom_get_media_type(&self) -> AmMediaType {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.cx_media_type.clone()
    }

    pub fn is_flushing(&self) -> bool {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.flushing
    }

    pub fn is_end_of_stream(&self) -> bool {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.end_of_stream
    }

    pub fn is_allocator_readonly(&self) -> bool {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.allocator_readonly
    }

    pub fn current_segment(&self) -> (ReferenceTime, ReferenceTime, f64) {
        let st = self.state.lock().expect("CapturePin state poisoned");
        st.segment
    }

    fn accepts_media_type(supported: &[AmMediaType], candidate: &AmMediaType) -> bool {
        if supported.is_empty() {
            return true;
        }
        supported.iter().any(|mt| {
            mt.major_type == candidate.major_type
                && (mt.subtype == Guid::ZERO || mt.subtype == candidate.subtype)
                && (mt.format_type == Guid::ZERO || mt.format_type == candidate.format_type)
        })
    }
}

impl Pin for CapturePin {
    fn id(&self) -> Result<String, HResult> {
        self.query_id()
    }

    fn direction(&self) -> PinDirection {
        self.query_direction()
    }

    fn query_accept(&self, mt: &AmMediaType) -> HResult {
        CapturePin::query_accept(self, mt)
    }
}

struct CaptureFilterState {
    p_graph: Option<Arc<dyn FilterGraph>>,
    state: FilterState,
    name: String,
    sync_source: Option<Arc<dyn ReferenceClock>>,
    start_time: ReferenceTime,
}

/// Pure-Rust port of `dshow::CaptureFilter` (`IBaseFilter`).
pub struct CaptureFilter {
    p_pin: Arc<CapturePin>,
    inner: Mutex<CaptureFilterState>,
    i_ref: AtomicI32,
}

impl CaptureFilter {
    /// Creates a new `CaptureFilter` owning a single `CapturePin`.
    pub fn new(media_types: Vec<AmMediaType>) -> Arc<Self> {
        Arc::new_cyclic(|weak_self| {
            let p_pin = CapturePin::new(weak_self.clone(), media_types);
            Self {
                p_pin,
                inner: Mutex::new(CaptureFilterState {
                    p_graph: None,
                    state: FilterState::Stopped,
                    name: String::new(),
                    sync_source: None,
                    start_time: 0,
                }),
                i_ref: AtomicI32::new(1),
            }
        })
    }

    /* IUnknown methods */

    pub fn query_interface(&self, riid: &Guid) -> bool {
        *riid == media_guids::IID_IUNKNOWN || *riid == media_guids::IID_IBASEFILTER
    }

    pub fn add_ref(&self) -> u32 {
        (self.i_ref.fetch_add(1, Ordering::AcqRel) + 1).max(0) as u32
    }

    pub fn release(&self) -> u32 {
        let prev = self.i_ref.fetch_sub(1, Ordering::AcqRel);
        (prev - 1).max(0) as u32
    }

    pub fn ref_count(&self) -> i32 {
        self.i_ref.load(Ordering::Acquire)
    }

    /* IPersist method */

    pub fn get_class_id(&self) -> Result<Guid, HResult> {
        Err(E_NOTIMPL)
    }

    /* IMediaFilter methods */

    pub fn get_state(&self, _dw_msecs: u32) -> (FilterState, HResult) {
        let st = self.inner.lock().expect("CaptureFilter state poisoned");
        (st.state, S_OK)
    }

    pub fn set_sync_source(&self, p_clock: Option<Arc<dyn ReferenceClock>>) -> HResult {
        {
            let mut st = self.inner.lock().expect("CaptureFilter state poisoned");
            st.sync_source = p_clock.clone();
        }
        self.p_pin.set_clock(p_clock);
        S_OK
    }

    pub fn get_sync_source(&self) -> Option<Arc<dyn ReferenceClock>> {
        let st = self.inner.lock().expect("CaptureFilter state poisoned");
        st.sync_source.clone()
    }

    pub fn stop(&self) -> HResult {
        let mut st = self.inner.lock().expect("CaptureFilter state poisoned");
        st.state = FilterState::Stopped;
        S_OK
    }

    pub fn pause(&self) -> HResult {
        let mut st = self.inner.lock().expect("CaptureFilter state poisoned");
        st.state = FilterState::Paused;
        S_OK
    }

    pub fn run(&self, t_start: ReferenceTime) -> HResult {
        let mut st = self.inner.lock().expect("CaptureFilter state poisoned");
        st.start_time = t_start;
        st.state = FilterState::Running;
        S_OK
    }

    /* IBaseFilter methods */

    pub fn enum_pins(self: &Arc<Self>) -> Arc<CaptureEnumPins> {
        CaptureEnumPins::new(Arc::clone(self))
    }

    pub fn find_pin(&self, id: &str) -> Result<Arc<CapturePin>, HResult> {
        if matches!(self.p_pin.query_id(), Ok(ref pin_id) if pin_id == id) {
            Ok(Arc::clone(&self.p_pin))
        } else {
            Err(VFW_E_NOT_CONNECTED)
        }
    }

    pub fn query_filter_info(&self) -> Result<FilterInfo, HResult> {
        let st = self.inner.lock().expect("CaptureFilter state poisoned");
        Ok(FilterInfo {
            ach_name: st.name.clone(),
            has_graph: st.p_graph.is_some(),
        })
    }

    pub fn join_filter_graph(
        &self,
        p_graph: Option<Arc<dyn FilterGraph>>,
        p_name: Option<&str>,
    ) -> HResult {
        let mut st = self.inner.lock().expect("CaptureFilter state poisoned");
        st.p_graph = p_graph;
        st.name = p_name.unwrap_or_default().to_string();
        S_OK
    }

    pub fn query_vendor_info(&self) -> Result<String, HResult> {
        Err(E_NOTIMPL)
    }

    /* Custom methods */

    pub fn custom_get_pin(&self) -> &Arc<CapturePin> {
        &self.p_pin
    }

    pub fn start_time(&self) -> ReferenceTime {
        let st = self.inner.lock().expect("CaptureFilter state poisoned");
        st.start_time
    }
}

/// Pure-Rust port of `dshow::CaptureEnumPins` (`IEnumPins`).
pub struct CaptureEnumPins {
    p_filter: Arc<CaptureFilter>,
    i_position: Mutex<usize>,
    i_ref: AtomicI32,
}

impl CaptureEnumPins {
    pub fn new(p_filter: Arc<CaptureFilter>) -> Arc<Self> {
        Arc::new(Self {
            p_filter,
            i_position: Mutex::new(0),
            i_ref: AtomicI32::new(1),
        })
    }

    pub fn clone_from(other: &CaptureEnumPins) -> Arc<Self> {
        let pos = *other.i_position.lock().expect("CaptureEnumPins pos poisoned");
        Arc::new(Self {
            p_filter: Arc::clone(&other.p_filter),
            i_position: Mutex::new(pos),
            i_ref: AtomicI32::new(1),
        })
    }

    pub fn query_interface(&self, riid: &Guid) -> bool {
        *riid == media_guids::IID_IUNKNOWN || *riid == media_guids::IID_IENUMPINS
    }

    pub fn add_ref(&self) -> u32 {
        (self.i_ref.fetch_add(1, Ordering::AcqRel) + 1).max(0) as u32
    }

    pub fn release(&self) -> u32 {
        let prev = self.i_ref.fetch_sub(1, Ordering::AcqRel);
        (prev - 1).max(0) as u32
    }

    pub fn next(&self, c_pins: usize) -> (Vec<Arc<dyn Pin>>, HResult) {
        let mut pos = self.i_position.lock().expect("CaptureEnumPins pos poisoned");
        let mut out: Vec<Arc<dyn Pin>> = Vec::new();
        while out.len() < c_pins && *pos < 1 {
            let pin: Arc<dyn Pin> = Arc::<CapturePin>::clone(self.p_filter.custom_get_pin());
            out.push(pin);
            *pos += 1;
        }
        let hr = if out.len() == c_pins { S_OK } else { S_FALSE };
        (out, hr)
    }

    pub fn skip(&self, c_pins: usize) -> HResult {
        let mut pos = self.i_position.lock().expect("CaptureEnumPins pos poisoned");
        let remaining = 1usize.saturating_sub(*pos);
        *pos = (*pos + c_pins).min(1);
        if c_pins <= remaining { S_OK } else { S_FALSE }
    }

    pub fn reset(&self) -> HResult {
        let mut pos = self.i_position.lock().expect("CaptureEnumPins pos poisoned");
        *pos = 0;
        S_OK
    }

    pub fn clone_enum(&self) -> Result<Arc<CaptureEnumPins>, HResult> {
        Ok(Self::clone_from(self))
    }
}

impl EnumPins for CaptureEnumPins {
    fn next(&self, count: usize) -> (Vec<Arc<dyn Pin>>, HResult) {
        CaptureEnumPins::next(self, count)
    }

    fn skip(&self, count: usize) -> HResult {
        CaptureEnumPins::skip(self, count)
    }

    fn reset(&self) -> HResult {
        CaptureEnumPins::reset(self)
    }

    fn clone_enum(&self) -> Result<Arc<dyn EnumPins>, HResult> {
        let cloned: Arc<dyn EnumPins> = Self::clone_from(self);
        Ok(cloned)
    }
}

/// Pure-Rust port of `dshow::CaptureEnumMediaTypes` (`IEnumMediaTypes`).
pub struct CaptureEnumMediaTypes {
    p_pin: Arc<CapturePin>,
    cx_media_type: AmMediaType,
    i_position: Mutex<usize>,
    i_ref: AtomicI32,
}

impl CaptureEnumMediaTypes {
    pub fn new(p_pin: Arc<CapturePin>) -> Arc<Self> {
        let cx_media_type = p_pin.custom_get_media_type();
        Arc::new(Self {
            p_pin,
            cx_media_type,
            i_position: Mutex::new(0),
            i_ref: AtomicI32::new(1),
        })
    }

    pub fn clone_from(other: &CaptureEnumMediaTypes) -> Arc<Self> {
        let pos = *other
            .i_position
            .lock()
            .expect("CaptureEnumMediaTypes pos poisoned");
        Arc::new(Self {
            p_pin: Arc::clone(&other.p_pin),
            cx_media_type: other.cx_media_type.clone(),
            i_position: Mutex::new(pos),
            i_ref: AtomicI32::new(1),
        })
    }

    pub fn query_interface(&self, riid: &Guid) -> bool {
        *riid == media_guids::IID_IUNKNOWN || *riid == media_guids::IID_IENUMMEDIATYPES
    }

    pub fn add_ref(&self) -> u32 {
        (self.i_ref.fetch_add(1, Ordering::AcqRel) + 1).max(0) as u32
    }

    pub fn release(&self) -> u32 {
        let prev = self.i_ref.fetch_sub(1, Ordering::AcqRel);
        (prev - 1).max(0) as u32
    }

    pub fn next(&self, c_media_types: usize) -> (Vec<AmMediaType>, HResult) {
        let types = self.p_pin.supported_media_types();
        let mut pos = self
            .i_position
            .lock()
            .expect("CaptureEnumMediaTypes pos poisoned");
        let mut out = Vec::new();
        while out.len() < c_media_types && *pos < types.len() {
            out.push(types[*pos].clone());
            *pos += 1;
        }
        let hr = if out.len() == c_media_types {
            S_OK
        } else {
            S_FALSE
        };
        (out, hr)
    }

    pub fn skip(&self, c_media_types: usize) -> HResult {
        let total = self.p_pin.supported_media_types().len();
        let mut pos = self
            .i_position
            .lock()
            .expect("CaptureEnumMediaTypes pos poisoned");
        let remaining = total.saturating_sub(*pos);
        *pos = (*pos + c_media_types).min(total);
        if c_media_types <= remaining {
            S_OK
        } else {
            S_FALSE
        }
    }

    pub fn reset(&self) -> HResult {
        let mut pos = self
            .i_position
            .lock()
            .expect("CaptureEnumMediaTypes pos poisoned");
        *pos = 0;
        S_OK
    }

    pub fn clone_enum(&self) -> Result<Arc<CaptureEnumMediaTypes>, HResult> {
        Ok(Self::clone_from(self))
    }

    pub fn connection_media_type(&self) -> &AmMediaType {
        &self.cx_media_type
    }
}

impl EnumMediaTypes for CaptureEnumMediaTypes {
    fn next(&self, count: usize) -> (Vec<AmMediaType>, HResult) {
        CaptureEnumMediaTypes::next(self, count)
    }

    fn skip(&self, count: usize) -> HResult {
        CaptureEnumMediaTypes::skip(self, count)
    }

    fn reset(&self) -> HResult {
        CaptureEnumMediaTypes::reset(self)
    }

    fn clone_enum(&self) -> Result<Arc<dyn EnumMediaTypes>, HResult> {
        let cloned: Arc<dyn EnumMediaTypes> = Self::clone_from(self);
        Ok(cloned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyOutputPin {
        id: String,
        accepted_subtype: Guid,
    }

    impl Pin for DummyOutputPin {
        fn id(&self) -> Result<String, HResult> {
            Ok(self.id.clone())
        }

        fn direction(&self) -> PinDirection {
            PinDirection::Output
        }

        fn query_accept(&self, mt: &AmMediaType) -> HResult {
            if mt.subtype == self.accepted_subtype {
                S_OK
            } else {
                S_FALSE
            }
        }
    }

    #[test]
    fn media_type_copy_free_and_fourcc_mapping() {
        let mut src = AmMediaType {
            major_type: media_guids::MEDIATYPE_VIDEO,
            subtype: Guid::from_fourcc(VlcFourcc::from_bytes(*b"YUY2")),
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: 614_400,
            format_type: media_guids::FORMAT_VIDEOINFO,
            pb_format: vec![1, 2, 3, 4],
        };
        assert_eq!(
            get_fourcc_from_media_type(&src),
            VlcFourcc::from_bytes(*b"YUY2")
        );

        let mut dst = AmMediaType::empty();
        assert_eq!(copy_media_type(&mut dst, &src), S_OK);
        assert_eq!(dst, src);

        free_media_type(&mut src);
        assert!(src.pb_format.is_empty());
        assert_eq!(src.sample_size, 0);

        let rgb24 = AmMediaType {
            major_type: media_guids::MEDIATYPE_VIDEO,
            subtype: media_guids::MEDIASUBTYPE_RGB24,
            ..AmMediaType::empty()
        };
        assert_eq!(
            get_fourcc_from_media_type(&rgb24),
            VlcFourcc::from_bytes(*b"RV24")
        );

        let pcm = AmMediaType {
            major_type: media_guids::MEDIATYPE_AUDIO,
            subtype: media_guids::MEDIASUBTYPE_PCM,
            ..AmMediaType::empty()
        };
        assert_eq!(
            get_fourcc_from_media_type(&pcm),
            VlcFourcc::from_bytes(*b"araw")
        );
    }

    #[test]
    fn capture_filter_state_and_pin_lifecycle() {
        let mt = AmMediaType {
            major_type: media_guids::MEDIATYPE_VIDEO,
            subtype: media_guids::MEDIASUBTYPE_RGB32,
            format_type: media_guids::FORMAT_VIDEOINFO,
            ..AmMediaType::empty()
        };
        let filter = CaptureFilter::new(vec![mt.clone()]);
        assert_eq!(filter.get_state(0), (FilterState::Stopped, S_OK));
        assert_eq!(filter.pause(), S_OK);
        assert_eq!(filter.get_state(0), (FilterState::Paused, S_OK));
        assert_eq!(filter.run(10_000), S_OK);
        assert_eq!(filter.get_state(0), (FilterState::Running, S_OK));
        assert_eq!(filter.stop(), S_OK);
        assert_eq!(filter.get_state(0), (FilterState::Stopped, S_OK));

        let pin = filter.custom_get_pin();
        let info = pin.query_pin_info().expect("pin info");
        assert!(info.has_filter);
        assert_eq!(info.dir, PinDirection::Input);

        let upstream: Arc<dyn Pin> = Arc::new(DummyOutputPin {
            id: "Out".to_string(),
            accepted_subtype: media_guids::MEDIASUBTYPE_RGB32,
        });
        assert_eq!(pin.receive_connection(upstream, &mt), S_OK);
        assert_eq!(pin.connected_to().unwrap().id().unwrap(), "Out");
        assert_eq!(pin.disconnect(), S_OK);
        assert_eq!(pin.connected_to().err(), Some(VFW_E_NOT_CONNECTED));
    }

    #[test]
    fn capture_pin_sample_queue_and_flush() {
        let filter = CaptureFilter::new(vec![]);
        let pin = filter.custom_get_pin();

        let s1: Arc<dyn MediaSample> =
            Arc::new(MemoryMediaSample::new(vec![10, 20]).with_time(25_000, 50_000));
        let s2: Arc<dyn MediaSample> =
            Arc::new(MemoryMediaSample::new(vec![30, 40, 50]).with_time(50_000, 75_000));
        let (processed, hr) = pin.receive_multiple(&[s1, s2]);
        assert_eq!((processed, hr), (2, S_OK));

        let first = pin.custom_get_sample().expect("first sample");
        assert_eq!(first.i_timestamp, 2_500);
        assert_eq!(first.p_sample.payload(), &[10, 20]);

        let mut drained = VecDeque::new();
        assert_eq!(pin.custom_get_samples(&mut drained), S_OK);
        assert_eq!(drained.len(), 1);
        assert_eq!(pin.custom_get_samples(&mut drained), S_FALSE);

        assert_eq!(pin.begin_flush(), S_OK);
        assert!(pin.is_flushing());
        let rejected: Arc<dyn MediaSample> = Arc::new(MemoryMediaSample::new(vec![99]));
        assert_eq!(pin.receive(rejected), S_FALSE);
        assert_eq!(pin.end_flush(), S_OK);
        assert!(!pin.is_flushing());
    }

    #[test]
    fn enumerators_iterate_skip_reset_and_clone() {
        let mt1 = AmMediaType {
            major_type: media_guids::MEDIATYPE_VIDEO,
            subtype: media_guids::MEDIASUBTYPE_RGB24,
            ..AmMediaType::empty()
        };
        let mt2 = AmMediaType {
            major_type: media_guids::MEDIATYPE_VIDEO,
            subtype: media_guids::MEDIASUBTYPE_RGB32,
            ..AmMediaType::empty()
        };
        let filter = CaptureFilter::new(vec![mt1, mt2]);

        let enum_pins = filter.enum_pins();
        let (pins, hr) = enum_pins.next(2);
        assert_eq!(pins.len(), 1);
        assert_eq!(hr, S_FALSE);
        assert_eq!(enum_pins.reset(), S_OK);
        let cloned_pins = enum_pins.clone_enum().unwrap();
        let (pins2, hr2) = cloned_pins.next(1);
        assert_eq!(pins2.len(), 1);
        assert_eq!(hr2, S_OK);

        let enum_mt = filter.custom_get_pin().enum_media_types();
        assert_eq!(enum_mt.skip(1), S_OK);
        let (mts, hr) = enum_mt.next(1);
        assert_eq!(hr, S_OK);
        assert_eq!(mts[0].subtype, media_guids::MEDIASUBTYPE_RGB32);
        assert_eq!(enum_mt.reset(), S_OK);
        let (all_mts, hr_all) = enum_mt.next(2);
        assert_eq!(hr_all, S_OK);
        assert_eq!(all_mts.len(), 2);
    }
}
