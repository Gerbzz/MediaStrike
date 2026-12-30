//! DirectShow dummy capture filter and pin implementation.
//!
//! Pure-Rust port of `videolan/vlc` `modules/access/dshow/filter.cpp`
//! (and its companion header `modules/access/dshow/filter.h`).
//!
//! Original C++ work:
//! - Copyright (C) 2002-2010 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Display name reported by [`CaptureFilter::query_filter_info`].
pub const FILTER_NAME: &str = "VideoLAN Capture Filter";

/// Display name reported by [`CapturePin::query_pin_info`].
pub const PIN_NAME: &str = "Capture";

/// Pin identifier returned by [`CapturePin::query_id`].
pub const CAPTURE_PIN_ID: &str = "VLC Capture Pin";

/// Maximum number of queued samples retained in [`CapturePin`] before dropping the oldest.
pub const MAX_SAMPLE_QUEUE_LEN: usize = 10;

/// FourCC helpers matching `VLC_FOURCC` and `vlc_fourcc.h`.
pub const VLC_FOURCC_NONE: VlcFourcc = VlcFourcc(0);
pub const VLC_FOURCC_RGB1: VlcFourcc = VlcFourcc::from_bytes(*b"RGB1");
pub const VLC_FOURCC_RGB4: VlcFourcc = VlcFourcc::from_bytes(*b"RGB4");
pub const VLC_FOURCC_RGB8: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_FOURCC_I41N: VlcFourcc = VlcFourcc::from_bytes(*b"I41N");
pub const VLC_CODEC_Y211: VlcFourcc = VlcFourcc::from_bytes(*b"Y211");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");

pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_DV: VlcFourcc = VlcFourcc::from_bytes(*b"dv  ");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

pub const VLC_FOURCC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

pub const VLC_FOURCC_MP2P: VlcFourcc = VlcFourcc::from_bytes(*b"mp2p");
pub const VLC_FOURCC_MP2T: VlcFourcc = VlcFourcc::from_bytes(*b"mp2t");

/// COM/DirectShow 128-bit GUID (`GUID` / `IID` / `CLSID`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Constructs a [`Guid`] from standard Windows `DEFINE_GUID` components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self { data1, data2, data3, data4 }
    }

    /// Constructs a standard DirectShow multimedia GUID (`XXXXXXXX-0000-0010-8000-00AA00389B71`).
    pub const fn dshow_fourcc(fourcc: [u8; 4]) -> Self {
        Self {
            data1: u32::from_le_bytes(fourcc),
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        }
    }

    /// Returns `true` when this GUID is all zeroes (`GUID_NULL`).
    pub const fn is_null(&self) -> bool {
        self.data1 == 0
            && self.data2 == 0
            && self.data3 == 0
            && self.data4[0] == 0
            && self.data4[1] == 0
            && self.data4[2] == 0
            && self.data4[3] == 0
            && self.data4[4] == 0
            && self.data4[5] == 0
            && self.data4[6] == 0
            && self.data4[7] == 0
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
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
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
            self.data4[7],
        )
    }
}

pub const GUID_NULL: Guid = Guid::new(0, 0, 0, [0; 8]);

/* COM / DirectShow Interface IIDs */
pub const IID_IUNKNOWN: Guid = Guid::new(0x0000_0000, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
pub const IID_IPERSIST: Guid = Guid::new(0x0000_010C, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);
pub const IID_IPIN: Guid = Guid::new(0x56A8_6891, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const IID_IENUM_PINS: Guid = Guid::new(0x56A8_6892, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const IID_IENUM_MEDIA_TYPES: Guid = Guid::new(0x89C3_1040, 0x846B, 0x11CE, [0x97, 0xD3, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A]);
pub const IID_IMEDIA_FILTER: Guid = Guid::new(0x56A8_6899, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const IID_IBASE_FILTER: Guid = Guid::new(0x56A8_6895, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const IID_IMEM_INPUT_PIN: Guid = Guid::new(0x56A8_689D, 0x0AD4, 0x11CE, [0xB0, 0x3A, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);

/* DirectShow Major Types */
pub const MEDIATYPE_VIDEO: Guid = Guid::dshow_fourcc(*b"vids");
pub const MEDIATYPE_AUDIO: Guid = Guid::dshow_fourcc(*b"auds");
pub const MEDIATYPE_STREAM: Guid = Guid::new(0xE436_EB83, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);

/* DirectShow Format Types */
pub const FORMAT_VIDEO_INFO: Guid = Guid::new(0x0558_9F80, 0xC356, 0x11CE, [0xBF, 0x01, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A]);
pub const FORMAT_WAVE_FORMAT_EX: Guid = Guid::new(0x0558_9F81, 0xC356, 0x11CE, [0xBF, 0x01, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A]);

/* DirectShow Video Subtypes */
pub const MEDIASUBTYPE_RGB1: Guid = Guid::new(0xE436_EB78, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_RGB4: Guid = Guid::new(0xE436_EB79, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_RGB8: Guid = Guid::new(0xE436_EB7A, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_RGB565: Guid = Guid::new(0xE436_EB7B, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_RGB555: Guid = Guid::new(0xE436_EB7C, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_RGB24: Guid = Guid::new(0xE436_EB7D, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_RGB32: Guid = Guid::new(0xE436_EB7E, 0x524F, 0x11CE, [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70]);
pub const MEDIASUBTYPE_ARGB32: Guid = Guid::new(0x773C_9AC0, 0x3274, 0x11D0, [0xB7, 0x24, 0x00, 0xAA, 0x00, 0x6C, 0x1A, 0x01]);

pub const MEDIASUBTYPE_I420: Guid = Guid::dshow_fourcc(*b"I420");
pub const MEDIASUBTYPE_Y41P: Guid = Guid::dshow_fourcc(*b"Y41P");
pub const MEDIASUBTYPE_YV12: Guid = Guid::dshow_fourcc(*b"YV12");
pub const MEDIASUBTYPE_IYUV: Guid = Guid::dshow_fourcc(*b"IYUV");
pub const MEDIASUBTYPE_YVU9: Guid = Guid::dshow_fourcc(*b"YVU9");
pub const MEDIASUBTYPE_NV12: Guid = Guid::dshow_fourcc(*b"NV12");

pub const MEDIASUBTYPE_YVYU: Guid = Guid::dshow_fourcc(*b"YVYU");
pub const MEDIASUBTYPE_YUYV: Guid = Guid::dshow_fourcc(*b"YUYV");
pub const MEDIASUBTYPE_Y411: Guid = Guid::dshow_fourcc(*b"Y411");
pub const MEDIASUBTYPE_Y211: Guid = Guid::dshow_fourcc(*b"Y211");
pub const MEDIASUBTYPE_YUY2: Guid = Guid::dshow_fourcc(*b"YUY2");
pub const MEDIASUBTYPE_UYVY: Guid = Guid::dshow_fourcc(*b"UYVY");
/// HDYC (`0x43594448`, CYDH) explicitly defined in `filter.cpp`.
pub const MEDIASUBTYPE_HDYC: Guid = Guid::new(0x4359_4448, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);

pub const MEDIASUBTYPE_MPEG2_VIDEO: Guid = Guid::new(0xE06D_8026, 0xDB46, 0x11CF, [0xB4, 0xD1, 0x00, 0x80, 0x5F, 0x6C, 0xBB, 0xEA]);
/// DIVX (`0x58564944`, XVID) explicitly defined in `filter.cpp`.
pub const MEDIASUBTYPE_DIVX: Guid = Guid::new(0x5856_4944, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);

pub const MEDIASUBTYPE_DVSL: Guid = Guid::dshow_fourcc(*b"dvsl");
pub const MEDIASUBTYPE_DVSD: Guid = Guid::dshow_fourcc(*b"dvsd");
pub const MEDIASUBTYPE_DVHD: Guid = Guid::dshow_fourcc(*b"dvhd");
pub const MEDIASUBTYPE_MJPG: Guid = Guid::dshow_fourcc(*b"MJPG");

pub const MEDIASUBTYPE_H264: Guid = Guid::dshow_fourcc(*b"H264");
pub const MEDIASUBTYPE_H264_LOWER: Guid = Guid::dshow_fourcc(*b"h264");
pub const MEDIASUBTYPE_X264_LOWER: Guid = Guid::dshow_fourcc(*b"x264");
pub const MEDIASUBTYPE_X264_UPPER: Guid = Guid::dshow_fourcc(*b"X264");

/* DirectShow Audio Subtypes */
pub const MEDIASUBTYPE_PCM: Guid = Guid::new(0x0000_0001, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);
pub const MEDIASUBTYPE_IEEE_FLOAT: Guid = Guid::new(0x0000_0003, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71]);

/* DirectShow Stream Subtypes */
pub const MEDIASUBTYPE_MPEG2_PROGRAM: Guid = Guid::new(0xE06D_8022, 0xDB46, 0x11CF, [0xB4, 0xD1, 0x00, 0x80, 0x5F, 0x6C, 0xBB, 0xEA]);
pub const MEDIASUBTYPE_MPEG2_TRANSPORT: Guid = Guid::new(0xE06D_8023, 0xDB46, 0x11CF, [0xB4, 0xD1, 0x00, 0x80, 0x5F, 0x6C, 0xBB, 0xEA]);

/// DirectShow / COM `HRESULT` status codes returned by filter, pin, and enumerator methods.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
#[repr(i32)]
pub enum HResult {
    SOk = 0,
    SFalse = 1,
    EOutOfMemory = -2147024882,        // 0x8007000E
    EPointer = -2147467261,            // 0x80004003
    ENoInterface = -2147467262,        // 0x80004002
    ENotImpl = -2147467263,            // 0x80004001
    VfwENotConnected = -2147220983,    // 0x80040209
    VfwEAlreadyConnected = -2147220988,// 0x80040204
    VfwETypeNotAccepted = -2147220950, // 0x8004022A
    VfwENotStopped = -2147220956,      // 0x80040224
    VfwENoAllocator = -2147220982,     // 0x8004020A
}

impl HResult {
    pub const S_OK: Self = Self::SOk;
    pub const S_FALSE: Self = Self::SFalse;
    pub const NOERROR: Self = Self::SOk;

    pub const fn is_ok(self) -> bool {
        (self as i32) >= 0
    }

    pub const fn is_succeeded(self) -> bool {
        matches!(self, Self::SOk)
    }

    pub fn into_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::SOk => Ok(()),
            Self::SFalse => Err(VlcError::Generic("S_FALSE".into())),
            Self::EOutOfMemory => Err(VlcError::NoMem),
            Self::EPointer => Err(VlcError::InvalidArg("null pointer".into())),
            Self::ENoInterface | Self::ENotImpl => Err(VlcError::Unsupported(format!("{self:?}"))),
            Self::VfwENotConnected
            | Self::VfwEAlreadyConnected
            | Self::VfwETypeNotAccepted
            | Self::VfwENotStopped
            | Self::VfwENoAllocator => Err(VlcError::Generic(format!("{self:?}"))),
        }
    }
}

/// DirectShow filter execution state (`FILTER_STATE`).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum FilterState {
    #[default]
    Stopped = 0,
    Paused = 1,
    Running = 2,
}

/// DirectShow pin direction (`PIN_DIRECTION`).
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum PinDirection {
    Input = 0,
    Output = 1,
}

/// Subset of `BITMAPINFOHEADER` inspected by `CapturePin::Connect` and `QueryAccept`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct BitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
}

/// Subset of `VIDEOINFOHEADER` inspected by `CapturePin`.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct VideoInfoHeader {
    pub avg_time_per_frame: i64,
    pub bmi_header: BitmapInfoHeader,
}

impl VideoInfoHeader {
    /// Computes frames per second using DirectShow's 100-ns `AvgTimePerFrame` unit.
    pub fn fps(&self) -> f64 {
        if self.avg_time_per_frame == 0 {
            0.0
        } else {
            10_000_000.0 / (self.avg_time_per_frame as f64)
        }
    }
}

/// Subset of `WAVEFORMATEX` inspected by `CapturePin::QueryAccept`.
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub extra_data: Vec<u8>,
}

/// Safe representation of `AM_MEDIA_TYPE::pbFormat` and `cbFormat`.
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub enum MediaFormat {
    #[default]
    None,
    VideoInfo(VideoInfoHeader),
    WaveFormatEx(WaveFormatEx),
    Raw(Vec<u8>),
}

/// Pure-Rust representation of DirectShow's `AM_MEDIA_TYPE`.
#[derive(Clone, Eq, PartialEq, Debug, Default)]
pub struct AmMediaType {
    pub majortype: Guid,
    pub subtype: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub formattype: Guid,
    pub format: MediaFormat,
}

impl AmMediaType {
    /// Constructs a blank media type with `GUID_NULL` fields.
    pub fn new(majortype: Guid, subtype: Guid, formattype: Guid) -> Self {
        Self {
            majortype,
            subtype,
            fixed_size_samples: false,
            temporal_compression: false,
            sample_size: 0,
            formattype,
            format: MediaFormat::None,
        }
    }

    /// Returns the video format header if present.
    pub fn video_info(&self) -> Option<&VideoInfoHeader> {
        match &self.format {
            MediaFormat::VideoInfo(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the wave format header if present.
    pub fn wave_format(&self) -> Option<&WaveFormatEx> {
        match &self.format {
            MediaFormat::WaveFormatEx(w) => Some(w),
            _ => None,
        }
    }
}

/// Releases format payload owned by `mt`, matching `FreeMediaType(AM_MEDIA_TYPE&)`.
pub fn free_media_type(mt: &mut AmMediaType) {
    mt.format = MediaFormat::None;
}

/// Deep-copies `source` into a newly owned [`AmMediaType`], matching `CopyMediaType`.
pub fn copy_media_type(source: &AmMediaType) -> Result<AmMediaType, HResult> {
    Ok(source.clone())
}

/// Maps a DirectShow `AM_MEDIA_TYPE` to its VLC FourCC (`GetFourCCFromMediaType`),
/// returning [`VLC_FOURCC_NONE`] (`0`) if unsupported.
pub fn get_fourcc_from_media_type(media_type: &AmMediaType) -> VlcFourcc {
    if media_type.majortype == MEDIATYPE_VIDEO {
        let s = media_type.subtype;
        /* Packed RGB formats */
        if s == MEDIASUBTYPE_RGB1 {
            VLC_FOURCC_RGB1
        } else if s == MEDIASUBTYPE_RGB4 {
            VLC_FOURCC_RGB4
        } else if s == MEDIASUBTYPE_RGB8 {
            VLC_FOURCC_RGB8
        } else if s == MEDIASUBTYPE_RGB555 {
            VLC_CODEC_RGB555LE
        } else if s == MEDIASUBTYPE_RGB565 {
            VLC_CODEC_RGB565LE
        } else if s == MEDIASUBTYPE_RGB24 {
            VLC_CODEC_BGR24
        } else if s == MEDIASUBTYPE_RGB32 {
            VLC_CODEC_BGRX
        } else if s == MEDIASUBTYPE_ARGB32 {
            VLC_CODEC_BGRA
        /* Planar YUV formats */
        } else if s == MEDIASUBTYPE_I420 {
            VLC_CODEC_I420
        } else if s == MEDIASUBTYPE_Y41P {
            VLC_CODEC_I411
        } else if s == MEDIASUBTYPE_YV12 || s == MEDIASUBTYPE_IYUV {
            VLC_CODEC_YV12
        } else if s == MEDIASUBTYPE_YVU9 {
            VLC_CODEC_I410
        /* Semi-planar YUV formats */
        } else if s == MEDIASUBTYPE_NV12 {
            VLC_CODEC_NV12
        /* Packed YUV formats */
        } else if s == MEDIASUBTYPE_YVYU {
            VLC_CODEC_YVYU
        } else if s == MEDIASUBTYPE_YUYV || s == MEDIASUBTYPE_YUY2 {
            VLC_CODEC_YUYV
        } else if s == MEDIASUBTYPE_Y411 {
            VLC_FOURCC_I41N
        } else if s == MEDIASUBTYPE_Y211 {
            VLC_CODEC_Y211
        } else if s == MEDIASUBTYPE_UYVY || s == MEDIASUBTYPE_HDYC {
            /* HDYC uses UYVY sample positions with Rec709 colorimetry */
            VLC_CODEC_UYVY
        /* MPEG2 video elementary stream */
        } else if s == MEDIASUBTYPE_MPEG2_VIDEO {
            VLC_CODEC_MPGV
        /* DivX video */
        } else if s == MEDIASUBTYPE_DIVX {
            VLC_CODEC_MP4V
        /* DV formats */
        } else if s == MEDIASUBTYPE_DVSL || s == MEDIASUBTYPE_DVSD || s == MEDIASUBTYPE_DVHD {
            VLC_CODEC_DV
        /* MJPEG format */
        } else if s == MEDIASUBTYPE_MJPG {
            VLC_CODEC_MJPG
        /* H.264 formats */
        } else if s == MEDIASUBTYPE_H264
            || s == MEDIASUBTYPE_H264_LOWER
            || s == MEDIASUBTYPE_X264_LOWER
            || s == MEDIASUBTYPE_X264_UPPER
        {
            VLC_CODEC_H264
        } else {
            VLC_FOURCC_NONE
        }
    } else if media_type.majortype == MEDIATYPE_AUDIO {
        if media_type.formattype == FORMAT_WAVE_FORMAT_EX {
            if media_type.subtype == MEDIASUBTYPE_PCM {
                VLC_FOURCC_ARAW
            } else if media_type.subtype == MEDIASUBTYPE_IEEE_FLOAT {
                VLC_CODEC_FL32
            } else {
                VLC_FOURCC_NONE
            }
        } else {
            VLC_FOURCC_NONE
        }
    } else if media_type.majortype == MEDIATYPE_STREAM {
        if media_type.subtype == MEDIASUBTYPE_MPEG2_PROGRAM {
            VLC_FOURCC_MP2P
        } else if media_type.subtype == MEDIASUBTYPE_MPEG2_TRANSPORT {
            VLC_FOURCC_MP2T
        } else {
            VLC_FOURCC_NONE
        }
    } else {
        VLC_FOURCC_NONE
    }
}

/// Captured DirectShow media sample paired with its VLC reception timestamp (`VLCMediaSample`).
#[derive(Clone, PartialEq, Debug)]
pub struct VlcMediaSample {
    pub frame: VlcFrame,
    pub timestamp: VlcTick,
}

impl VlcMediaSample {
    /// Creates a captured sample from frame bytes and reception timestamp.
    pub fn new(frame: VlcFrame, timestamp: VlcTick) -> Self {
        Self { frame, timestamp }
    }
}

/// Shared synchronization primitive replacing `access_sys_t::{lock, wait}` for sample queuing.
#[derive(Debug, Default)]
pub struct DshowSync {
    lock: Mutex<()>,
    wait: Condvar,
    epoch: Option<Instant>,
}

impl DshowSync {
    /// Creates a new synchronization context anchored at the current instant.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(()),
            wait: Condvar::new(),
            epoch: Some(Instant::now()),
        }
    }

    /// Monotonic VLC tick corresponding to `vlc_tick_now()`.
    pub fn now_tick(&self) -> VlcTick {
        match self.epoch {
            Some(origin) => {
                let elapsed = origin.elapsed().as_micros();
                let clamped = elapsed.min((i64::MAX - VLC_TICK_0) as u128) as i64;
                VLC_TICK_0 + clamped
            }
            None => VLC_TICK_INVALID,
        }
    }

    /// Acquires the queue lock, signals any waiter, and returns the lock guard cleanly.
    pub fn notify_one(&self) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.wait.notify_one();
    }

    /// Waits up to `timeout` for a sample notification while `predicate` stays true.
    pub fn wait_while_timeout<F>(&self, timeout: Duration, mut predicate: F) -> bool
    where
        F: FnMut() -> bool,
    {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let (_guard, timeout_res) = self
            .wait
            .wait_timeout_while(guard, timeout, |_| predicate())
            .unwrap_or_else(|e| e.into_inner());
        !timeout_res.timed_out()
    }
}

/// Pin metadata returned by [`CapturePin::query_pin_info`] (`PIN_INFO`).
#[derive(Clone, Debug)]
pub struct PinInfo {
    pub filter: Weak<CaptureFilter>,
    pub dir: PinDirection,
    pub name: String,
}

impl PartialEq for PinInfo {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.filter, &other.filter)
            && self.dir == other.dir
            && self.name == other.name
    }
}

impl Eq for PinInfo {}

/// Filter metadata returned by [`CaptureFilter::query_filter_info`] (`FILTER_INFO`).
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct FilterInfo {
    pub name: String,
    pub graph: Option<String>,
}

/// DirectShow allocator requirements (`ALLOCATOR_PROPERTIES`).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub struct AllocatorProperties {
    pub buffers: i32,
    pub buffer_size: i32,
    pub align: i32,
    pub prefix: i32,
}

/// Identifier of an upstream peer pin connected to [`CapturePin`].
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct ConnectedPin {
    pub id: String,
}

/// Interface handle returned by `QueryInterface` on [`CapturePin`] and [`CaptureFilter`].
#[derive(Clone, Debug)]
pub enum QueriedInterface {
    Pin(Arc<CapturePin>),
    MemInputPin(Arc<CapturePin>),
    Filter(Arc<CaptureFilter>),
    EnumPins(CaptureEnumPins),
    EnumMediaTypes(CaptureEnumMediaTypes),
}

#[derive(Debug)]
struct CapturePinState {
    connected_pin: Option<ConnectedPin>,
    media_types: Vec<AmMediaType>,
    cx_media_type: AmMediaType,
    samples_queue: VecDeque<VlcMediaSample>,
}

/// DirectShow dummy capture input pin (`CapturePin`).
#[derive(Debug)]
pub struct CapturePin {
    sync: Arc<DshowSync>,
    // Weak pointer prevents a reference cycle with parent `CaptureFilter`.
    filter: Weak<CaptureFilter>,
    state: Mutex<CapturePinState>,
    log: Mutex<Vec<String>>,
}

impl CapturePin {
    fn new(
        sync: Arc<DshowSync>,
        filter: Weak<CaptureFilter>,
        media_types: Vec<AmMediaType>,
    ) -> VlcResult<Arc<Self>> {
        if media_types.is_empty() {
            return Err(VlcError::InvalidArg(
                "CapturePin requires at least one AM_MEDIA_TYPE".into(),
            ));
        }

        let mut cx_media_type = AmMediaType::default();
        cx_media_type.majortype = media_types[0].majortype;

        Ok(Arc::new(Self {
            sync,
            filter,
            state: Mutex::new(CapturePinState {
                connected_pin: None,
                media_types,
                cx_media_type,
                samples_queue: VecDeque::new(),
            }),
            log: Mutex::new(Vec::new()),
        }))
    }

    fn record_dbg(&self, msg: impl Into<String>) {
        let mut logs = self.log.lock().unwrap_or_else(|e| e.into_inner());
        logs.push(msg.into());
    }

    /// Returns a snapshot of debug messages recorded by this pin.
    pub fn debug_log(&self) -> Vec<String> {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn filter_state(&self) -> FilterState {
        self.filter
            .upgrade()
            .map(|f| f.current_state())
            .unwrap_or(FilterState::Stopped)
    }

    /// Returns the complete queue of samples received so far (`CustomGetSamples`).
    pub fn custom_get_samples(&self, external_queue: &mut VecDeque<VlcMediaSample>) -> HResult {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !st.samples_queue.is_empty() {
            std::mem::swap(external_queue, &mut st.samples_queue);
            HResult::S_OK
        } else {
            HResult::S_FALSE
        }
    }

    /// Pops the oldest queued sample (`CustomGetSample`), or returns `None` (`S_FALSE`).
    pub fn custom_get_sample(&self) -> Result<VlcMediaSample, HResult> {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.samples_queue.pop_back().ok_or(HResult::S_FALSE)
    }

    /// Returns a clone of the negotiated connection media type (`CustomGetMediaType`).
    pub fn custom_get_media_type(&self) -> AmMediaType {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.cx_media_type.clone()
    }

    /// Returns the current number of buffered samples.
    pub fn queued_sample_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .samples_queue
            .len()
    }

    /* IUnknown */

    /// Queries supported interfaces (`IID_IUnknown`, `IID_IPin`, `IID_IMemInputPin`).
    pub fn query_interface(self: &Arc<Self>, riid: &Guid) -> Result<QueriedInterface, HResult> {
        if *riid == IID_IUNKNOWN || *riid == IID_IPIN {
            Ok(QueriedInterface::Pin(Arc::clone(self)))
        } else if *riid == IID_IMEM_INPUT_PIN {
            Ok(QueriedInterface::MemInputPin(Arc::clone(self)))
        } else {
            Err(HResult::ENoInterface)
        }
    }

    /* IPin methods */

    /// Validates an outbound connection attempt (`CapturePin::Connect`).
    pub fn connect(&self, pmt: Option<&AmMediaType>) -> HResult {
        if self.filter_state() == FilterState::Running {
            self.record_dbg("CapturePin::Connect [not stopped]");
            return HResult::VfwENotStopped;
        }

        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.connected_pin.is_some() {
            self.record_dbg("CapturePin::Connect [already connected]");
            return HResult::VfwEAlreadyConnected;
        }

        let Some(pmt) = pmt else {
            return HResult::S_OK;
        };

        if !pmt.majortype.is_null() && st.media_types[0].majortype != pmt.majortype {
            self.record_dbg("CapturePin::Connect [media major type mismatch]");
            return HResult::S_FALSE;
        }

        if !pmt.subtype.is_null() && get_fourcc_from_media_type(pmt) == VLC_FOURCC_NONE {
            self.record_dbg("CapturePin::Connect [media subtype type not supported]");
            return HResult::S_FALSE;
        }

        if pmt.majortype == MEDIATYPE_VIDEO {
            if let Some(vih) = pmt.video_info() {
                if vih.bmi_header.bi_height == 0 || vih.bmi_header.bi_width == 0 {
                    self.record_dbg("CapturePin::Connect [video width/height == 0]");
                    return HResult::S_FALSE;
                }
            }
        }

        self.record_dbg("CapturePin::Connect [OK]");
        HResult::S_OK
    }

    /// Accepts an incoming connection from an upstream output pin (`ReceiveConnection`).
    pub fn receive_connection(
        &self,
        connector: Option<ConnectedPin>,
        pmt: Option<&AmMediaType>,
    ) -> HResult {
        if self.filter_state() != FilterState::Stopped {
            self.record_dbg("CapturePin::ReceiveConnection [not stopped]");
            return HResult::VfwENotStopped;
        }

        let (Some(connector), Some(pmt)) = (connector, pmt) else {
            self.record_dbg("CapturePin::ReceiveConnection [null pointer]");
            return HResult::EPointer;
        };

        {
            let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.connected_pin.is_some() {
                self.record_dbg("CapturePin::ReceiveConnection [already connected]");
                return HResult::VfwEAlreadyConnected;
            }
        }

        if self.query_accept(pmt) != HResult::S_OK {
            self.record_dbg("CapturePin::ReceiveConnection [media type not accepted]");
            return HResult::VfwETypeNotAccepted;
        }

        self.record_dbg("CapturePin::ReceiveConnection [OK]");
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.connected_pin = Some(connector);
        free_media_type(&mut st.cx_media_type);
        match copy_media_type(pmt) {
            Ok(copied) => {
                st.cx_media_type = copied;
                HResult::S_OK
            }
            Err(hr) => hr,
        }
    }

    /// Disconnects the currently connected upstream pin (`CapturePin::Disconnect`).
    pub fn disconnect(&self) -> HResult {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.connected_pin.is_none() {
            self.record_dbg("CapturePin::Disconnect [not connected]");
            return HResult::S_FALSE;
        }

        self.record_dbg("CapturePin::Disconnect [OK]");
        st.connected_pin = None;
        HResult::S_OK
    }

    /// Returns the connected upstream pin identifier (`CapturePin::ConnectedTo`).
    pub fn connected_to(&self) -> Result<ConnectedPin, HResult> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        match &st.connected_pin {
            Some(pin) => {
                self.record_dbg("CapturePin::ConnectedTo [OK]");
                Ok(pin.clone())
            }
            None => {
                self.record_dbg("CapturePin::ConnectedTo [not connected]");
                Err(HResult::VfwENotConnected)
            }
        }
    }

    /// Returns a copy of the active connection media type (`ConnectionMediaType`).
    pub fn connection_media_type(&self) -> Result<AmMediaType, HResult> {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.connected_pin.is_none() {
            self.record_dbg("CapturePin::ConnectionMediaType [not connected]");
            return Err(HResult::VfwENotConnected);
        }
        copy_media_type(&st.cx_media_type)
    }

    /// Returns pin metadata (`CapturePin::QueryPinInfo`).
    pub fn query_pin_info(&self) -> PinInfo {
        self.record_dbg("CapturePin::QueryPinInfo");
        PinInfo {
            filter: Weak::clone(&self.filter),
            dir: PinDirection::Input,
            name: PIN_NAME.to_owned(),
        }
    }

    /// Returns `PinDirection::Input` (`CapturePin::QueryDirection`).
    pub fn query_direction(&self) -> PinDirection {
        self.record_dbg("CapturePin::QueryDirection");
        PinDirection::Input
    }

    /// Returns [`CAPTURE_PIN_ID`] (`CapturePin::QueryId`).
    pub fn query_id(&self) -> &'static str {
        self.record_dbg("CapturePin::QueryId");
        CAPTURE_PIN_ID
    }

    /// Checks whether `pmt` can be accepted by this capture pin (`QueryAccept`).
    pub fn query_accept(&self, pmt: &AmMediaType) -> HResult {
        if self.filter_state() != FilterState::Stopped {
            self.record_dbg("CapturePin::QueryAccept [not stopped]");
            return HResult::S_FALSE;
        }

        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.media_types[0].majortype != pmt.majortype {
            self.record_dbg("CapturePin::QueryAccept [media type mismatch]");
            return HResult::S_FALSE;
        }

        let fourcc = get_fourcc_from_media_type(pmt);
        if fourcc == VLC_FOURCC_NONE {
            self.record_dbg("CapturePin::QueryAccept [media type not supported]");
            return HResult::S_FALSE;
        }

        if pmt.majortype == MEDIATYPE_VIDEO {
            if let Some(vih) = pmt.video_info() {
                if vih.bmi_header.bi_height == 0 || vih.bmi_header.bi_width == 0 {
                    self.record_dbg("CapturePin::QueryAccept [video size wxh == 0]");
                    return HResult::S_FALSE;
                }
                self.record_dbg(format!(
                    "CapturePin::QueryAccept [OK] (width={}, height={}, chroma={}, fps={:.3})",
                    vih.bmi_header.bi_width,
                    vih.bmi_header.bi_height,
                    fourcc,
                    vih.fps()
                ));
            }
        } else if pmt.majortype == MEDIATYPE_AUDIO {
            if let Some(wf) = pmt.wave_format() {
                self.record_dbg(format!(
                    "CapturePin::QueryAccept [OK] (channels={}, samples/sec={}, bits/samples={}, format={})",
                    wf.channels, wf.samples_per_sec, wf.bits_per_sample, fourcc
                ));
            }
        } else {
            self.record_dbg(format!(
                "CapturePin::QueryAccept [OK] (stream format={})",
                fourcc
            ));
        }

        if st.connected_pin.is_some() {
            free_media_type(&mut st.cx_media_type);
            if let Ok(copied) = copy_media_type(pmt) {
                st.cx_media_type = copied;
            }
        }

        HResult::S_OK
    }

    /// Creates a new media-type enumerator (`CapturePin::EnumMediaTypes`).
    pub fn enum_media_types(self: &Arc<Self>) -> CaptureEnumMediaTypes {
        CaptureEnumMediaTypes::new(Arc::clone(self), None)
    }

    /// Not implemented on dummy input pin (`QueryInternalConnections`).
    pub fn query_internal_connections(&self) -> HResult {
        HResult::ENotImpl
    }

    /// End-of-stream notification (`EndOfStream`).
    pub fn end_of_stream(&self) -> HResult {
        self.record_dbg("CapturePin::EndOfStream");
        HResult::S_OK
    }

    /// Begins flushing (`BeginFlush`).
    pub fn begin_flush(&self) -> HResult {
        self.record_dbg("CapturePin::BeginFlush");
        HResult::S_OK
    }

    /// Ends flushing and drains any queued samples (`EndFlush`).
    pub fn end_flush(&self) -> HResult {
        self.record_dbg("CapturePin::EndFlush");
        let _sync_guard = self.sync.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.samples_queue.pop_back().is_some() {}
        HResult::S_OK
    }

    /// Segment boundary notification (`NewSegment`).
    pub fn new_segment(&self, _start: i64, _stop: i64, _rate: f64) -> HResult {
        self.record_dbg("CapturePin::NewSegment");
        HResult::S_OK
    }

    /* IMemInputPin methods */

    /// Rejects external allocator query (`VFW_E_NO_ALLOCATOR`).
    pub fn get_allocator(&self) -> HResult {
        self.record_dbg("CapturePin::GetAllocator");
        HResult::VfwENoAllocator
    }

    /// Accepts allocator notification (`NotifyAllocator`).
    pub fn notify_allocator(&self, _read_only: bool) -> HResult {
        self.record_dbg("CapturePin::NotifyAllocator");
        HResult::S_OK
    }

    /// Allocator requirements are not implemented (`E_NOTIMPL`).
    pub fn get_allocator_requirements(&self) -> Result<AllocatorProperties, HResult> {
        self.record_dbg("CapturePin::GetAllocatorRequirements");
        Err(HResult::ENotImpl)
    }

    /// Receives one DirectShow sample (`CapturePin::Receive`) using the current clock tick.
    pub fn receive(&self, frame: VlcFrame) -> HResult {
        self.receive_at(frame, self.sync.now_tick())
    }

    /// Receives one DirectShow sample with an explicit reception timestamp.
    pub fn receive_at(&self, frame: VlcFrame, timestamp: VlcTick) -> HResult {
        let vlc_sample = VlcMediaSample::new(frame, timestamp);

        let _sync_guard = self.sync.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.samples_queue.push_front(vlc_sample);

        /* Make sure we don't cache too many samples */
        if st.samples_queue.len() > MAX_SAMPLE_QUEUE_LEN {
            st.samples_queue.pop_back();
            self.record_dbg("CapturePin::Receive trashing late input sample");
        }

        self.sync.wait.notify_one();
        HResult::S_OK
    }

    /// Receives a batch of samples (`CapturePin::ReceiveMultiple`).
    pub fn receive_multiple(&self, frames: Vec<VlcFrame>) -> (HResult, usize) {
        let mut processed = 0usize;
        let mut hr = HResult::S_OK;
        for frame in frames {
            hr = self.receive(frame);
            if hr != HResult::S_OK {
                break;
            }
            processed += 1;
        }
        (hr, processed)
    }

    /// Reports that `Receive` never blocks (`S_FALSE`).
    pub fn receive_can_block(&self) -> HResult {
        self.record_dbg("CapturePin::ReceiveCanBlock");
        HResult::S_FALSE
    }
}

#[derive(Debug)]
struct CaptureFilterState {
    graph: Option<String>,
    state: FilterState,
}

/// DirectShow dummy capture filter (`CaptureFilter`) implementing `IBaseFilter`.
#[derive(Debug)]
pub struct CaptureFilter {
    pin: Mutex<Option<Arc<CapturePin>>>,
    inner: Mutex<CaptureFilterState>,
    log: Mutex<Vec<String>>,
}

impl CaptureFilter {
    /// Constructs a new [`CaptureFilter`] and its single [`CapturePin`].
    pub fn new(sync: Arc<DshowSync>, media_types: Vec<AmMediaType>) -> VlcResult<Arc<Self>> {
        let filter = Arc::new(Self {
            pin: Mutex::new(None),
            inner: Mutex::new(CaptureFilterState {
                graph: None,
                state: FilterState::Stopped,
            }),
            log: Mutex::new(Vec::new()),
        });

        let pin = CapturePin::new(sync, Arc::downgrade(&filter), media_types)?;
        *filter.pin.lock().unwrap_or_else(|e| e.into_inner()) = Some(pin);
        Ok(filter)
    }

    fn record_dbg(&self, msg: impl Into<String>) {
        let mut logs = self.log.lock().unwrap_or_else(|e| e.into_inner());
        logs.push(msg.into());
    }

    /// Returns a snapshot of debug messages recorded by this filter.
    pub fn debug_log(&self) -> Vec<String> {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Current filter state snapshot.
    pub fn current_state(&self) -> FilterState {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).state
    }

    /* IUnknown */

    /// Queries supported filter interfaces (`IUnknown`, `IPersist`, `IMediaFilter`, `IBaseFilter`).
    pub fn query_interface(self: &Arc<Self>, riid: &Guid) -> Result<QueriedInterface, HResult> {
        if *riid == IID_IUNKNOWN
            || *riid == IID_IPERSIST
            || *riid == IID_IMEDIA_FILTER
            || *riid == IID_IBASE_FILTER
        {
            Ok(QueriedInterface::Filter(Arc::clone(self)))
        } else {
            Err(HResult::ENoInterface)
        }
    }

    /* IPersist */

    /// Not implemented (`GetClassID`).
    pub fn get_class_id(&self) -> Result<Guid, HResult> {
        self.record_dbg("CaptureFilter::GetClassID");
        Err(HResult::ENotImpl)
    }

    /* IMediaFilter */

    /// Returns current filter state (`CaptureFilter::GetState`).
    pub fn get_state(&self, _timeout_ms: u32) -> (HResult, FilterState) {
        let state = self.current_state();
        self.record_dbg(format!("CaptureFilter::GetState {}", state as i32));
        (HResult::S_OK, state)
    }

    /// Accepts reference clock assignment (`SetSyncSource`).
    pub fn set_sync_source(&self) -> HResult {
        self.record_dbg("CaptureFilter::SetSyncSource");
        HResult::S_OK
    }

    /// Returns no sync clock (`GetSyncSource`).
    pub fn get_sync_source(&self) -> HResult {
        self.record_dbg("CaptureFilter::GetSyncSource");
        HResult::S_OK
    }

    /// Flushes the capture pin and transitions to `FilterState::Stopped` (`Stop`).
    pub fn stop(&self) -> HResult {
        self.record_dbg("CaptureFilter::Stop");
        if let Some(pin) = self.custom_get_pin() {
            pin.end_flush();
        }
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).state = FilterState::Stopped;
        HResult::S_OK
    }

    /// Transitions to `FilterState::Paused` (`Pause`).
    pub fn pause(&self) -> HResult {
        self.record_dbg("CaptureFilter::Pause");
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).state = FilterState::Paused;
        HResult::S_OK
    }

    /// Transitions to `FilterState::Running` (`Run`).
    pub fn run(&self, _start_ref_time: i64) -> HResult {
        self.record_dbg("CaptureFilter::Run");
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).state = FilterState::Running;
        HResult::S_OK
    }

    /* IBaseFilter */

    /// Returns a pin enumerator for this filter (`CaptureFilter::EnumPins`).
    pub fn enum_pins(self: &Arc<Self>) -> CaptureEnumPins {
        self.record_dbg("CaptureFilter::EnumPins");
        CaptureEnumPins::new(Arc::clone(self), None)
    }

    /// Pin lookup by ID is not implemented (`FindPin`).
    pub fn find_pin(&self, _id: &str) -> Result<Arc<CapturePin>, HResult> {
        self.record_dbg("CaptureFilter::FindPin");
        Err(HResult::ENotImpl)
    }

    /// Returns filter metadata (`CaptureFilter::QueryFilterInfo`).
    pub fn query_filter_info(&self) -> FilterInfo {
        self.record_dbg("CaptureFilter::QueryFilterInfo");
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        FilterInfo {
            name: FILTER_NAME.to_owned(),
            graph: inner.graph.clone(),
        }
    }

    /// Records membership in a filter graph (`CaptureFilter::JoinFilterGraph`).
    pub fn join_filter_graph(&self, graph: Option<String>, _name: Option<&str>) -> HResult {
        self.record_dbg("CaptureFilter::JoinFilterGraph");
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).graph = graph;
        HResult::S_OK
    }

    /// Vendor info is not implemented (`QueryVendorInfo`).
    pub fn query_vendor_info(&self) -> Result<String, HResult> {
        self.record_dbg("CaptureFilter::QueryVendorInfo");
        Err(HResult::ENotImpl)
    }

    /* Custom methods */

    /// Returns a handle to the filter's capture pin (`CustomGetPin`).
    pub fn custom_get_pin(&self) -> Option<Arc<CapturePin>> {
        self.pin.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// DirectShow pin enumerator (`CaptureEnumPins`) for [`CaptureFilter`].
#[derive(Clone, Debug)]
pub struct CaptureEnumPins {
    filter: Arc<CaptureFilter>,
    position: usize,
}

impl CaptureEnumPins {
    /// Creates a new enumerator or clones position state from `other`.
    pub fn new(filter: Arc<CaptureFilter>, other: Option<&Self>) -> Self {
        let position = other.map(|e| e.position).unwrap_or(0);
        Self { filter, position }
    }

    /// Queries supported interfaces (`IID_IUnknown`, `IID_IEnumPins`).
    pub fn query_interface(&self, riid: &Guid) -> Result<QueriedInterface, HResult> {
        if *riid == IID_IUNKNOWN || *riid == IID_IENUM_PINS {
            Ok(QueriedInterface::EnumPins(self.clone()))
        } else {
            Err(HResult::ENoInterface)
        }
    }

    /// Fetches up to `count` pins (`CaptureEnumPins::Next`).
    pub fn next(&mut self, count: usize) -> (HResult, Vec<Arc<CapturePin>>) {
        let mut pins = Vec::new();
        if self.position < 1 && count > 0 {
            if let Some(pin) = self.filter.custom_get_pin() {
                pins.push(pin);
                self.position += 1;
            }
        }
        let hr = if pins.len() == count {
            HResult::S_OK
        } else {
            HResult::S_FALSE
        };
        (hr, pins)
    }

    /// Skips `count` pins (`CaptureEnumPins::Skip`).
    pub fn skip(&mut self, count: usize) -> HResult {
        self.position = self.position.saturating_add(count);
        if self.position > 1 {
            HResult::S_FALSE
        } else {
            HResult::S_OK
        }
    }

    /// Resets the enumerator position to `0` (`CaptureEnumPins::Reset`).
    pub fn reset(&mut self) -> HResult {
        self.position = 0;
        HResult::S_OK
    }

    /// Clones this enumerator preserving its current position (`CaptureEnumPins::Clone`).
    pub fn clone_enumerator(&self) -> Self {
        Self::new(Arc::clone(&self.filter), Some(self))
    }
}

/// DirectShow media-type enumerator (`CaptureEnumMediaTypes`) for [`CapturePin`].
#[derive(Clone, Debug)]
pub struct CaptureEnumMediaTypes {
    pin: Arc<CapturePin>,
    cx_media_type: AmMediaType,
    position: usize,
}

impl CaptureEnumMediaTypes {
    /// Creates a new enumerator snapshotting the pin's connection media type or cloning `other`.
    pub fn new(pin: Arc<CapturePin>, other: Option<&Self>) -> Self {
        match other {
            None => {
                let cx_media_type = pin.custom_get_media_type();
                Self {
                    pin,
                    cx_media_type,
                    position: 0,
                }
            }
            Some(prev) => Self {
                pin,
                cx_media_type: prev.cx_media_type.clone(),
                position: prev.position,
            },
        }
    }

    /// Queries supported interfaces (`IID_IUnknown`, `IID_IEnumMediaTypes`).
    pub fn query_interface(&self, riid: &Guid) -> Result<QueriedInterface, HResult> {
        if *riid == IID_IUNKNOWN || *riid == IID_IENUM_MEDIA_TYPES {
            Ok(QueriedInterface::EnumMediaTypes(self.clone()))
        } else {
            Err(HResult::ENoInterface)
        }
    }

    /// Fetches up to `count` media types (`CaptureEnumMediaTypes::Next`).
    ///
    /// When the pin already has a connection media type (`subtype != GUID_NULL`),
    /// it is yielded first at position `0`, followed safely by the pin's supported
    /// `media_types` at logical offset `1` (fixing an out-of-bounds index bug in
    /// the original C++ `offset` variable).
    pub fn next(&mut self, count: usize) -> (HResult, Vec<AmMediaType>) {
        let st = self.pin.state.lock().unwrap_or_else(|e| e.into_inner());
        let has_cx = self.cx_media_type.subtype != GUID_NULL;
        let offset = usize::from(has_cx);
        let max = st.media_types.len() + offset;

        let mut out = Vec::with_capacity(count.min(max.saturating_sub(self.position)));

        if has_cx && self.position == 0 && out.len() < count {
            if let Ok(mt) = copy_media_type(&self.cx_media_type) {
                out.push(mt);
            }
            self.position += 1;
        }

        while out.len() < count && self.position < max {
            let idx = self.position - offset;
            if let Some(src) = st.media_types.get(idx) {
                if let Ok(mt) = copy_media_type(src) {
                    out.push(mt);
                }
            }
            self.position += 1;
        }

        let hr = if out.len() == count {
            HResult::S_OK
        } else {
            HResult::S_FALSE
        };
        (hr, out)
    }

    /// Skips `count` media types (`CaptureEnumMediaTypes::Skip`).
    pub fn skip(&mut self, count: usize) -> HResult {
        let st = self.pin.state.lock().unwrap_or_else(|e| e.into_inner());
        let max = if self.cx_media_type.subtype != GUID_NULL {
            1 + st.media_types.len()
        } else {
            st.media_types.len()
        };
        self.position = self.position.saturating_add(count);
        if self.position < max {
            HResult::S_OK
        } else {
            HResult::S_FALSE
        }
    }

    /// Resets the enumerator to position `0` and refreshes `cx_media_type` (`Reset`).
    pub fn reset(&mut self) -> HResult {
        free_media_type(&mut self.cx_media_type);
        self.cx_media_type = self.pin.custom_get_media_type();
        self.position = 0;
        HResult::S_OK
    }

    /// Clones this enumerator preserving its current position (`Clone`).
    pub fn clone_enumerator(&self) -> Self {
        Self::new(Arc::clone(&self.pin), Some(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_media_type(subtype: Guid, width: i32, height: i32) -> AmMediaType {
        let mut mt = AmMediaType::new(MEDIATYPE_VIDEO, subtype, FORMAT_VIDEO_INFO);
        mt.format = MediaFormat::VideoInfo(VideoInfoHeader {
            avg_time_per_frame: 333_333,
            bmi_header: BitmapInfoHeader {
                bi_width: width,
                bi_height: height,
                ..Default::default()
            },
        });
        mt
    }

    fn audio_media_type(subtype: Guid, channels: u16, sample_rate: u32, bits: u16) -> AmMediaType {
        let mut mt = AmMediaType::new(MEDIATYPE_AUDIO, subtype, FORMAT_WAVE_FORMAT_EX);
        mt.format = MediaFormat::WaveFormatEx(WaveFormatEx {
            channels,
            samples_per_sec: sample_rate,
            bits_per_sample: bits,
            ..Default::default()
        });
        mt
    }

    #[test]
    fn fourcc_mapping_covers_video_audio_and_stream() {
        assert_eq!(
            get_fourcc_from_media_type(&video_media_type(MEDIASUBTYPE_RGB24, 640, 480)),
            VLC_CODEC_BGR24
        );
        assert_eq!(
            get_fourcc_from_media_type(&video_media_type(MEDIASUBTYPE_HDYC, 1920, 1080)),
            VLC_CODEC_UYVY
        );
        assert_eq!(
            get_fourcc_from_media_type(&video_media_type(MEDIASUBTYPE_DIVX, 720, 480)),
            VLC_CODEC_MP4V
        );
        assert_eq!(
            get_fourcc_from_media_type(&video_media_type(MEDIASUBTYPE_X264_LOWER, 1280, 720)),
            VLC_CODEC_H264
        );
        assert_eq!(
            get_fourcc_from_media_type(&audio_media_type(MEDIASUBTYPE_PCM, 2, 48_000, 16)),
            VLC_FOURCC_ARAW
        );
        assert_eq!(
            get_fourcc_from_media_type(&audio_media_type(MEDIASUBTYPE_IEEE_FLOAT, 2, 48_000, 32)),
            VLC_CODEC_FL32
        );
        assert_eq!(
            get_fourcc_from_media_type(&AmMediaType::new(
                MEDIATYPE_STREAM,
                MEDIASUBTYPE_MPEG2_TRANSPORT,
                GUID_NULL
            )),
            VLC_FOURCC_MP2T
        );
        assert_eq!(
            get_fourcc_from_media_type(&AmMediaType::new(MEDIATYPE_VIDEO, GUID_NULL, GUID_NULL)),
            VLC_FOURCC_NONE
        );
    }

    #[test]
    fn pin_connection_and_filter_state_lifecycle() {
        let sync = Arc::new(DshowSync::new());
        let supported = video_media_type(MEDIASUBTYPE_YUY2, 1280, 720);
        let filter = CaptureFilter::new(sync, vec![supported.clone()]).expect("filter creation");
        let pin = filter.custom_get_pin().expect("capture pin");

        // Zero-sized video frame is rejected.
        let zero_mt = video_media_type(MEDIASUBTYPE_YUY2, 0, 720);
        assert_eq!(pin.query_accept(&zero_mt), HResult::S_FALSE);
        assert_eq!(pin.connect(Some(&zero_mt)), HResult::S_FALSE);

        // Valid connection while stopped succeeds.
        assert_eq!(
            pin.receive_connection(
                Some(ConnectedPin {
                    id: "UpstreamOut".into(),
                }),
                Some(&supported),
            ),
            HResult::S_OK
        );
        assert_eq!(
            pin.connection_media_type().expect("connected mt").subtype,
            MEDIASUBTYPE_YUY2
        );

        // Running filter rejects QueryAccept and Connect.
        assert_eq!(filter.run(0), HResult::S_OK);
        assert_eq!(filter.current_state(), FilterState::Running);
        assert_eq!(pin.query_accept(&supported), HResult::S_FALSE);
        assert_eq!(pin.connect(Some(&supported)), HResult::VfwENotStopped);

        // Stop flushes samples and allows disconnect.
        assert_eq!(filter.stop(), HResult::S_OK);
        assert_eq!(filter.current_state(), FilterState::Stopped);
        assert_eq!(pin.disconnect(), HResult::S_OK);
        assert_eq!(pin.connected_to(), Err(HResult::VfwENotConnected));
    }

    #[test]
    fn sample_queue_fifo_and_max_cache_cap() {
        let sync = Arc::new(DshowSync::new());
        let filter = CaptureFilter::new(
            sync,
            vec![video_media_type(MEDIASUBTYPE_NV12, 640, 480)],
        )
        .expect("filter creation");
        let pin = filter.custom_get_pin().expect("capture pin");

        // Push 12 samples; queue caps at 10 by dropping the oldest (0 and 1).
        for i in 0..12u8 {
            let mut frame = VlcFrame::new(vec![i]);
            frame.pts = VLC_TICK_0 + i as i64;
            assert_eq!(pin.receive_at(frame, VLC_TICK_0 + i as i64), HResult::S_OK);
        }
        assert_eq!(pin.queued_sample_count(), MAX_SAMPLE_QUEUE_LEN);

        // Oldest surviving sample is index 2.
        let oldest = pin.custom_get_sample().expect("sample 2");
        assert_eq!(oldest.frame.data, vec![2]);

        let mut drained = VecDeque::new();
        assert_eq!(pin.custom_get_samples(&mut drained), HResult::S_OK);
        assert_eq!(drained.len(), 9);
        assert_eq!(pin.queued_sample_count(), 0);
        assert_eq!(pin.custom_get_sample().err(), Some(HResult::S_FALSE));
    }

    #[test]
    fn enum_pins_and_enum_media_types_behave_consistently() {
        let sync = Arc::new(DshowSync::new());
        let mt1 = video_media_type(MEDIASUBTYPE_I420, 640, 480);
        let mt2 = video_media_type(MEDIASUBTYPE_RGB32, 640, 480);
        let filter = CaptureFilter::new(sync, vec![mt1.clone(), mt2.clone()]).expect("filter");
        let pin = filter.custom_get_pin().expect("pin");

        let mut enum_pins = filter.enum_pins();
        let (hr1, batch1) = enum_pins.next(1);
        assert_eq!(hr1, HResult::S_OK);
        assert_eq!(batch1.len(), 1);
        let (hr2, batch2) = enum_pins.next(1);
        assert_eq!(hr2, HResult::S_FALSE);
        assert!(batch2.is_empty());
        assert_eq!(enum_pins.reset(), HResult::S_OK);
        assert_eq!(enum_pins.skip(1), HResult::S_OK);
        assert_eq!(enum_pins.skip(1), HResult::S_FALSE);

        // Connect with mt2 so cx_media_type is yielded first, then mt1 and mt2.
        assert_eq!(
            pin.receive_connection(
                Some(ConnectedPin {
                    id: "Out".into(),
                }),
                Some(&mt2),
            ),
            HResult::S_OK
        );
        let mut enum_mts = pin.enum_media_types();
        let (hr_m, mts) = enum_mts.next(3);
        assert_eq!(hr_m, HResult::S_OK);
        assert_eq!(mts.len(), 3);
        assert_eq!(mts[0].subtype, MEDIASUBTYPE_RGB32);
        assert_eq!(mts[1].subtype, MEDIASUBTYPE_I420);
        assert_eq!(mts[2].subtype, MEDIASUBTYPE_RGB32);

        let (hr_end, end_mts) = enum_mts.next(1);
        assert_eq!(hr_end, HResult::S_FALSE);
        assert!(end_mts.is_empty());
    }

    #[test]
    fn pin_info_equality_uses_filter_identity() {
        let sync = Arc::new(DshowSync::new());
        let mt = video_media_type(MEDIASUBTYPE_YUY2, 640, 480);
        let filter_a = CaptureFilter::new(Arc::clone(&sync), vec![mt.clone()]).expect("filter a");
        let filter_b = CaptureFilter::new(sync, vec![mt]).expect("filter b");

        let pin_a = filter_a.custom_get_pin().expect("pin a");
        let pin_b = filter_b.custom_get_pin().expect("pin b");

        let info_a1 = pin_a.query_pin_info();
        let info_a2 = pin_a.query_pin_info();
        let info_b = pin_b.query_pin_info();

        assert_eq!(info_a1, info_a2);
        assert_ne!(info_a1, info_b);
        assert_eq!(info_a1.dir, PinDirection::Input);
        assert_eq!(info_a1.name, PIN_NAME);
        assert!(Arc::ptr_eq(
            &info_a1.filter.upgrade().expect("live filter"),
            &filter_a
        ));
    }
}
