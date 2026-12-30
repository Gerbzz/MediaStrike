//! Pure-Rust port of `videolan/vlc` `modules/codec/dmo/dmo.c` (DirectMedia Object codec module).
//!
//! Upstream source: `modules/codec/dmo/dmo.c` (and companion declarations in `modules/codec/dmo/dmo.h`).
//! Copyright (C) 2002, 2003 VLC authors and VideoLAN — Author: Gildas Bazin <gbazin@videolan.org>.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! This module provides pure-Rust representations of Windows DMO media types, GUIDs,
//! `WAVEFORMATEX` / `VIDEOINFOHEADER` / `BITMAPINFOHEADER` descriptors, decoder/encoder
//! codec tables, timestamp (`date_t`) interpolation, planar picture copying (`CopyPicture`),
//! and the `DmoDecoder` / `DmoEncoder` state machines driven over a safe `MediaObject` trait.

use std::fmt;

use crate::prelude::*;

/// Module identifier matching `add_shortcut("dmo")`.
pub const DMO_MODULE_NAME: &str = "dmo";
/// Decoder capability priority in VLC's module descriptor.
pub const DMO_DECODER_PRIORITY: i32 = 1;
/// Encoder capability priority in VLC's module descriptor.
pub const DMO_ENCODER_PRIORITY: i32 = 10;

/// Uncompressed RGB compression identifier (`BI_RGB`).
pub const BI_RGB: u32 = 0x0;

/// Standard Windows `WAVE_FORMAT_PCM` tag.
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
/// Standard Windows `WAVE_FORMAT_IEEE_FLOAT` tag.
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;

/// DMO input/output buffer flags from `dmo.h` / `mediaobj.h`.
pub const DMO_INPUT_DATA_BUFFERF_SYNCPOINT: u32 = 1;
pub const DMO_INPUT_DATA_BUFFERF_TIME: u32 = 2;
pub const DMO_INPUT_DATA_BUFFERF_TIMELENGTH: u32 = 4;

pub const DMO_OUTPUT_DATA_BUFFERF_SYNCPOINT: u32 = 1;
pub const DMO_OUTPUT_DATA_BUFFERF_TIME: u32 = 2;
pub const DMO_OUTPUT_DATA_BUFFERF_TIMELENGTH: u32 = 4;

pub const DMO_PROCESS_OUTPUT_DISCARD_WHEN_NO_BUFFER: u32 = 1;
pub const DMO_ENUMF_INCLUDE_KEYED: u32 = 1;

/// HRESULT codes used by `IMediaObject::ProcessInput` / `ProcessOutput`.
pub const S_OK: i32 = 0;
pub const S_FALSE: i32 = 1;
pub const DMO_E_NOTACCEPTING: i32 = 0x8004_0204_u32 as i32;

/// VLC frame flags for encoded keyframes (`BLOCK_FLAG_TYPE_I`) and predicted frames (`BLOCK_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;

/// Maximum number of planes in a `Picture` (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Default video frame rate assumed by upstream `dmo.c` (`FIXME` 25 fps).
pub const DMO_DEFAULT_VIDEO_FPS: u32 = 25;

/// 100-nanosecond Windows Media Foundation time unit (`10_000_000` ticks/sec).
pub const MSFTIME_PER_SEC: i64 = 10_000_000;

/// Converts a `VlcTick` (microseconds) to 100-ns `MSFTIME`.
#[inline]
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(MSFTIME_PER_SEC / CLOCK_FREQ)
}

/// Converts 100-ns `MSFTIME` to a `VlcTick` (microseconds).
#[inline]
pub const fn vlc_tick_from_msftime(msftime: i64) -> VlcTick {
    msftime / (MSFTIME_PER_SEC / CLOCK_FREQ)
}

// ---------------------------------------------------------------------------
// VLC FourCC constants referenced by `dmo.c`
// ---------------------------------------------------------------------------

pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_MSS2: VlcFourcc = VlcFourcc::from_bytes(*b"MSS2");
pub const VLC_CODEC_MSS1: VlcFourcc = VlcFourcc::from_bytes(*b"MSS1");
pub const VLC_CODEC_WMVA: VlcFourcc = VlcFourcc::from_bytes(*b"WMVA");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");

pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");

/// Channel layout bitmasks (`vlc_chan_maps` for 0..=8 channels).
pub const VLC_CHAN_MAPS: [u32; 9] = [
    0x0000, // 0
    0x0004, // 1: C
    0x0003, // 2: L | R
    0x0007, // 3: L | R | C
    0x0033, // 4: L | R | RL | RR
    0x0037, // 5: L | R | C | RL | RR
    0x003F, // 6: 5.1
    0x0637, // 7: 6.1
    0x063F, // 8: 7.1
];

/// Maps a VLC audio FourCC to a Windows `WAVEFORMATEX::wFormatTag`.
pub const fn fourcc_to_wf_tag(fourcc: VlcFourcc) -> Option<u16> {
    match fourcc.0 {
        x if x == VLC_CODEC_WMA2.0 => Some(0x0161),
        x if x == VLC_CODEC_WMAP.0 => Some(0x0162),
        x if x == VLC_CODEC_WMAL.0 => Some(0x0163),
        x if x == VLC_CODEC_WMAS.0 => Some(0x000A),
        _ => None,
    }
}

/// Returns bits-per-pixel for known chroma FourCCs (`vlc_fourcc_GetChromaBPP`).
pub const fn vlc_fourcc_get_chroma_bpp(fourcc: VlcFourcc) -> u16 {
    match fourcc.0 {
        x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_YV12.0 => 12,
        x if x == VLC_CODEC_YUYV.0 || x == VLC_CODEC_RGB565.0 => 16,
        x if x == VLC_CODEC_RGB24.0 || x == VLC_CODEC_BGR24.0 => 24,
        _ => 0,
    }
}

/// Plane scaling descriptor for planar/packed video chromas (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneScale {
    pub w_num: u32,
    pub w_den: u32,
    pub h_num: u32,
    pub h_den: u32,
}

/// Simplified chroma description matching `vlc_fourcc_GetChromaDescription`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_size: u32,
    pub planes: [ChromaPlaneScale; 3],
}

/// Returns chroma plane layout metadata for formats used by the DMO encoder/decoder.
pub const fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    const UNIT: ChromaPlaneScale = ChromaPlaneScale {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    };
    const HALF: ChromaPlaneScale = ChromaPlaneScale {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 2,
    };
    match fourcc.0 {
        x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_YV12.0 => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [UNIT, HALF, HALF],
        }),
        x if x == VLC_CODEC_YUYV.0 => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            planes: [UNIT, UNIT, UNIT],
        }),
        x if x == VLC_CODEC_RGB24.0 || x == VLC_CODEC_BGR24.0 => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            planes: [UNIT, UNIT, UNIT],
        }),
        x if x == VLC_CODEC_RGB565.0 => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            planes: [UNIT, UNIT, UNIT],
        }),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// COM GUID representation and constants from `dmo.c`
// ---------------------------------------------------------------------------

/// 128-bit COM Globally Unique Identifier (`GUID`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    pub const fn with_data1(mut self, data1: u32) -> Self {
        self.data1 = data1;
        self
    }

    /// Exact equivalent of Windows `IsEqualGUID`.
    pub fn is_equal(&self, other: &Self) -> bool {
        self == other
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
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

pub const IID_IWM_CODEC_PRIVATE_DATA: Guid =
    Guid::new(0x73f0be8e, 0x57f7, 0x4f01, [0xaa, 0x66, 0x9f, 0x57, 0x34, 0x0c, 0xfe, 0x0e]);
pub const IID_IMEDIA_OBJECT: Guid =
    Guid::new(0xd8ad0f58, 0x5494, 0x4102, [0x97, 0xc5, 0xec, 0x79, 0x8e, 0x59, 0xbc, 0xf4]);
pub const IID_IMEDIA_BUFFER: Guid =
    Guid::new(0x59eff8b9, 0x938c, 0x4a26, [0x82, 0xf2, 0x95, 0xcb, 0x84, 0xcd, 0xc8, 0x37]);
pub const MEDIATYPE_VIDEO: Guid =
    Guid::new(0x73646976, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const MEDIATYPE_AUDIO: Guid =
    Guid::new(0x73647561, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const MEDIASUBTYPE_PCM: Guid =
    Guid::new(0x00000001, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const MEDIASUBTYPE_IEEE_FLOAT: Guid =
    Guid::new(0x00000003, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const FORMAT_VIDEO_INFO: Guid =
    Guid::new(0x05589f80, 0xc356, 0x11ce, [0xbf, 0x01, 0x00, 0xaa, 0x00, 0x55, 0x59, 0x5a]);
pub const FORMAT_WAVE_FORMAT_EX: Guid =
    Guid::new(0x05589f81, 0xc356, 0x11ce, [0xbf, 0x01, 0x00, 0xaa, 0x00, 0x55, 0x59, 0x5a]);
pub const GUID_NULL: Guid =
    Guid::new(0x00000000, 0x0000, 0x0000, [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
pub const MEDIASUBTYPE_I420: Guid =
    Guid::new(0x30323449, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const MEDIASUBTYPE_YV12: Guid =
    Guid::new(0x32315659, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const MEDIASUBTYPE_RGB24: Guid =
    Guid::new(0xe436eb7d, 0x524f, 0x11ce, [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70]);
pub const MEDIASUBTYPE_RGB565: Guid =
    Guid::new(0xe436eb7b, 0x524f, 0x11ce, [0x9f, 0x53, 0x00, 0x20, 0xaf, 0x0b, 0xa7, 0x70]);

pub const GUID_WVC1: Guid =
    Guid::new(0xc9bfbccf, 0xe60e, 0x4588, [0xa3, 0xdf, 0x5a, 0x03, 0xb1, 0xfd, 0x95, 0x85]);
pub const GUID_WMV9: Guid =
    Guid::new(0x724bb6a4, 0xe526, 0x450f, [0xaf, 0xfa, 0xab, 0x9b, 0x45, 0x12, 0x91, 0x11]);
pub const GUID_WMV: Guid =
    Guid::new(0x82d353df, 0x90bd, 0x4382, [0x8b, 0xc2, 0x3f, 0x61, 0x92, 0xb7, 0x6e, 0x34]);
pub const GUID_WMS: Guid =
    Guid::new(0x7bafb3b1, 0xd8f4, 0x4279, [0x92, 0x53, 0x27, 0xda, 0x42, 0x31, 0x08, 0xde]);
pub const GUID_WMVA: Guid =
    Guid::new(0x03be3ac4, 0x84b7, 0x4e0e, [0xa7, 0x8d, 0xd3, 0x52, 0x4e, 0x60, 0x39, 0x5a]);

pub const GUID_WMA: Guid =
    Guid::new(0x874131cb, 0x4ecc, 0x443b, [0x89, 0x48, 0x74, 0x6b, 0x89, 0x59, 0x5d, 0x20]);
pub const GUID_WMA9: Guid =
    Guid::new(0x27ca0808, 0x01f5, 0x4e7a, [0x8b, 0x05, 0x87, 0xf8, 0x07, 0xa2, 0x33, 0xd1]);

pub const GUID_WMV_ENC2: Guid =
    Guid::new(0x96b57cdd, 0x8966, 0x410c, [0xbb, 0x1f, 0xc9, 0x7e, 0xea, 0x76, 0x5c, 0x04]);
pub const GUID_WMA_ENC: Guid =
    Guid::new(0x70f598e9, 0xf4ab, 0x495a, [0x99, 0xe2, 0xa7, 0xc4, 0xd3, 0xd8, 0x9a, 0xbf]);
pub const GUID_WMV8_ENC: Guid =
    Guid::new(0x7e320092, 0x596a, 0x41b2, [0xbb, 0xeb, 0x17, 0x5d, 0x10, 0x50, 0x4e, 0xb6]);
pub const GUID_WMV9_ENC: Guid =
    Guid::new(0xd23b90d0, 0x144f, 0x46bd, [0x84, 0x1d, 0x59, 0xe4, 0xeb, 0x19, 0xdc, 0x59]);

// ---------------------------------------------------------------------------
// Codec DLL tables (`decoders_table` and `encoders_table`)
// ---------------------------------------------------------------------------

/// Entry mapping a VLC FourCC to its DMO DLL name and COM CLSID (`codec_dll`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CodecDll {
    pub fourcc: VlcFourcc,
    pub dll_name: &'static str,
    pub guid: Guid,
}

/// Supported DMO decoder DLLs and CLSIDs (`decoders_table`).
pub const DECODERS_TABLE: &[CodecDll] = &[
    CodecDll { fourcc: VLC_CODEC_VC1, dll_name: "wvc1dmod.dll", guid: GUID_WVC1 },
    CodecDll { fourcc: VLC_CODEC_WMV3, dll_name: "wmv9dmod.dll", guid: GUID_WMV9 },
    CodecDll { fourcc: VLC_CODEC_WMV2, dll_name: "wmvdmod.dll", guid: GUID_WMV },
    CodecDll { fourcc: VLC_CODEC_WMV1, dll_name: "wmvdmod.dll", guid: GUID_WMV },
    CodecDll { fourcc: VLC_CODEC_MSS2, dll_name: "WMVSDECD.DLL", guid: GUID_WMS },
    CodecDll { fourcc: VLC_CODEC_MSS2, dll_name: "wmsdmod.dll", guid: GUID_WMS },
    CodecDll { fourcc: VLC_CODEC_MSS1, dll_name: "WMVSDECD.DLL", guid: GUID_WMS },
    CodecDll { fourcc: VLC_CODEC_MSS1, dll_name: "wmsdmod.dll", guid: GUID_WMS },
    CodecDll { fourcc: VLC_CODEC_WMVA, dll_name: "wmvadvd.dll", guid: GUID_WMVA },
    CodecDll { fourcc: VLC_CODEC_WMAP, dll_name: "wma9dmod.dll", guid: GUID_WMA9 },
    CodecDll { fourcc: VLC_CODEC_WMAL, dll_name: "wma9dmod.dll", guid: GUID_WMA9 },
    CodecDll { fourcc: VLC_CODEC_WMA2, dll_name: "wma9dmod.dll", guid: GUID_WMA9 },
    CodecDll { fourcc: VLC_CODEC_WMAS, dll_name: "wmspdmod.dll", guid: GUID_WMA },
];

/// Supported DMO encoder DLLs and CLSIDs (`encoders_table`).
pub const ENCODERS_TABLE: &[CodecDll] = &[
    CodecDll { fourcc: VLC_CODEC_WMV3, dll_name: "wmvdmoe2.dll", guid: GUID_WMV_ENC2 },
    CodecDll { fourcc: VLC_CODEC_WMV2, dll_name: "wmvdmoe2.dll", guid: GUID_WMV_ENC2 },
    CodecDll { fourcc: VLC_CODEC_WMV1, dll_name: "wmvdmoe2.dll", guid: GUID_WMV_ENC2 },
    CodecDll { fourcc: VLC_CODEC_WMAP, dll_name: "wmadmoe.dll", guid: GUID_WMA_ENC },
    CodecDll { fourcc: VLC_CODEC_WMA2, dll_name: "wmadmoe.dll", guid: GUID_WMA_ENC },
    CodecDll { fourcc: VLC_CODEC_WMV3, dll_name: "wmvencod.dll", guid: GUID_WMV9_ENC },
    CodecDll { fourcc: VLC_CODEC_WMV2, dll_name: "wmvxencd.dll", guid: GUID_WMV8_ENC },
    CodecDll { fourcc: VLC_CODEC_WMV1, dll_name: "wmvxencd.dll", guid: GUID_WMV8_ENC },
];

/// Looks up the first matching entry in `DECODERS_TABLE` or `ENCODERS_TABLE`.
pub fn lookup_codec_dll(fourcc: VlcFourcc, is_encoder: bool) -> Option<&'static CodecDll> {
    let table = if is_encoder { ENCODERS_TABLE } else { DECODERS_TABLE };
    table.iter().find(|entry| entry.fourcc == fourcc)
}

/// Returns all candidate DLL entries for a given FourCC.
pub fn lookup_all_codec_dlls(fourcc: VlcFourcc, is_encoder: bool) -> Vec<&'static CodecDll> {
    let table = if is_encoder { ENCODERS_TABLE } else { DECODERS_TABLE };
    table.iter().filter(|entry| entry.fourcc == fourcc).collect()
}

// ---------------------------------------------------------------------------
// Timestamp state (`date_t`)
// ---------------------------------------------------------------------------

/// Rational sample-rate timestamp accumulator matching VLC's `date_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    /// Initializes a `DateState` (`date_Init`).
    pub fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the current tick (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Gets the current tick (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances by `nb_samples` ticks at `divider_num / divider_den` Hz (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = u64::from(nb_samples) * u64::from(self.divider_den) * (CLOCK_FREQ as u64)
            + u64::from(self.remainder);
        let div = u64::from(self.divider_num);
        self.date = self.date.saturating_add((num / div) as i64);
        self.remainder = (num % div) as u32;
        self.date
    }
}

// ---------------------------------------------------------------------------
// Format & Picture structures mirroring `es_format_t` / `picture_t`
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub block_align: u16,
    pub physical_channels: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub chroma: VlcFourcc,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: Option<VlcFourcc>,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Returns the effective FourCC (`i_original_fourcc ? i_original_fourcc : i_codec`).
    pub fn effective_fourcc(&self) -> VlcFourcc {
        self.original_fourcc.filter(|f| f.0 != 0).unwrap_or(self.codec)
    }
}

/// A single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(visible_lines: usize, visible_pitch: usize, pitch: usize) -> Self {
        let actual_pitch = pitch.max(visible_pitch);
        Self {
            pixels: vec![0u8; visible_lines * actual_pitch],
            lines: visible_lines,
            pitch: actual_pitch,
            visible_lines,
            visible_pitch,
        }
    }

    /// Copies visible lines into `self` from `src` (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Plane) {
        let copy_lines = self.visible_lines.min(src.visible_lines);
        let copy_width = self.visible_pitch.min(src.visible_pitch);
        for line in 0..copy_lines {
            let src_off = line * src.pitch;
            let dst_off = line * self.pitch;
            if src_off + copy_width <= src.pixels.len() && dst_off + copy_width <= self.pixels.len() {
                self.pixels[dst_off..dst_off + copy_width]
                    .copy_from_slice(&src.pixels[src_off..src_off + copy_width]);
            }
        }
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a packed picture for `I420`/`YV12` (3 planes) or single-plane packed formats.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> VlcResult<Self> {
        let dsc = vlc_fourcc_get_chroma_description(chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported picture chroma {chroma}"))
        })?;
        let mut planes = Vec::with_capacity(dsc.plane_count);
        for idx in 0..dsc.plane_count {
            let scale = dsc.planes[idx];
            let visible_pitch = ((width * dsc.pixel_size * scale.w_num) / scale.w_den) as usize;
            let visible_lines = ((height * scale.h_num) / scale.h_den) as usize;
            planes.push(Plane::new(visible_lines, visible_pitch, visible_pitch));
        }
        Ok(Self {
            chroma,
            width,
            height,
            planes,
            date: VLC_TICK_INVALID,
        })
    }

    /// Swaps U and V planes (indices 1 and 2) in place (`picture_SwapUV`).
    pub fn swap_uv(&mut self) {
        if self.planes.len() >= 3 {
            self.planes.swap(1, 2);
        }
    }
}

/// Ports `CopyPicture(picture_t *p_pic, uint8_t *p_in)` from `dmo.c`:
/// swaps U/V planes, copies tightly packed input rows into destination plane strides,
/// and swaps U/V back.
pub fn copy_picture(pic: &mut Picture, input: &[u8]) -> VlcResult<()> {
    pic.swap_uv();
    let mut src_offset = 0usize;
    let res = (|| {
        for plane in &mut pic.planes {
            let w = plane.visible_pitch;
            let dst_stride = plane.pitch;
            for line in 0..plane.visible_lines {
                let end = src_offset.checked_add(w).ok_or(VlcError::InvalidArg("overflow".into()))?;
                if end > input.len() {
                    return Err(VlcError::InvalidArg(format!(
                        "DMO output buffer too short: need {end}, got {}",
                        input.len()
                    )));
                }
                let dst_off = line * dst_stride;
                plane.pixels[dst_off..dst_off + w].copy_from_slice(&input[src_offset..end]);
                src_offset = end;
            }
        }
        Ok(())
    })();
    pic.swap_uv();
    res
}

// ---------------------------------------------------------------------------
// Windows Media Format structures (`WAVEFORMATEX`, `VIDEOINFOHEADER`, `DMO_MEDIA_TYPE`)
// ---------------------------------------------------------------------------

/// `WAVEFORMATEX` header + optional codec extradata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
    pub extra: Vec<u8>,
}

impl WaveFormatEx {
    /// Fixed byte size of `WAVEFORMATEX` (`18` bytes).
    pub const STRUCT_SIZE: usize = 18;

    /// Serializes `WAVEFORMATEX` + `extra` in little-endian Windows wire order.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(Self::STRUCT_SIZE + self.extra.len());
        out.extend_from_slice(&self.format_tag.to_le_bytes());
        out.extend_from_slice(&self.channels.to_le_bytes());
        out.extend_from_slice(&self.samples_per_sec.to_le_bytes());
        out.extend_from_slice(&self.avg_bytes_per_sec.to_le_bytes());
        out.extend_from_slice(&self.block_align.to_le_bytes());
        out.extend_from_slice(&self.bits_per_sample.to_le_bytes());
        out.extend_from_slice(&self.cb_size.to_le_bytes());
        out.extend_from_slice(&self.extra);
        out
    }

    /// Parses a `WAVEFORMATEX` (and trailing `cb_size` bytes of extradata) from bytes.
    pub fn from_bytes(bytes: &[u8]) -> VlcResult<Self> {
        if bytes.len() < Self::STRUCT_SIZE {
            return Err(VlcError::InvalidArg("WAVEFORMATEX truncated".into()));
        }
        let cb_size = u16::from_le_bytes([bytes[16], bytes[17]]);
        let extra_end = Self::STRUCT_SIZE + usize::from(cb_size);
        let extra = if extra_end <= bytes.len() {
            bytes[Self::STRUCT_SIZE..extra_end].to_vec()
        } else {
            bytes[Self::STRUCT_SIZE..].to_vec()
        };
        Ok(Self {
            format_tag: u16::from_le_bytes([bytes[0], bytes[1]]),
            channels: u16::from_le_bytes([bytes[2], bytes[3]]),
            samples_per_sec: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            avg_bytes_per_sec: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            block_align: u16::from_le_bytes([bytes[12], bytes[13]]),
            bits_per_sample: u16::from_le_bytes([bytes[14], bytes[15]]),
            cb_size,
            extra,
        })
    }
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct BitmapInfoHeader {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: u32,
    pub size_image: u32,
    pub x_pels_per_meter: i32,
    pub y_pels_per_meter: i32,
    pub clr_used: u32,
    pub clr_important: u32,
}

impl BitmapInfoHeader {
    /// Fixed size of `BITMAPINFOHEADER` (`40` bytes).
    pub const STRUCT_SIZE: usize = 40;
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoInfoHeader {
    pub rc_source: Rect,
    pub rc_target: Rect,
    pub dw_bit_rate: u32,
    pub dw_bit_error_rate: u32,
    pub avg_time_per_frame: i64,
    pub bmi_header: BitmapInfoHeader,
    pub extra: Vec<u8>,
}

impl VideoInfoHeader {
    /// Fixed size of `VIDEOINFOHEADER` (`88` bytes = 48 prefix + 40 `BITMAPINFOHEADER`).
    pub const STRUCT_SIZE: usize = 88;
}

/// Format payload inside `DMO_MEDIA_TYPE` (`pbFormat` / `cbFormat`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DmoFormatPayload {
    #[default]
    None,
    WaveFormat(WaveFormatEx),
    VideoInfo(VideoInfoHeader),
    Raw(Vec<u8>),
}

/// Safe Rust equivalent of `DMO_MEDIA_TYPE`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DmoMediaType {
    pub majortype: Guid,
    pub subtype: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub formattype: Guid,
    pub format: DmoFormatPayload,
}

impl DmoMediaType {
    /// Mirrors `DMOFreeMediaType`: releases the format payload.
    pub fn free_media_type(&mut self) {
        self.format = DmoFormatPayload::None;
    }

    /// Returns the total `cbFormat` byte size corresponding to `format`.
    pub fn format_byte_size(&self) -> usize {
        match &self.format {
            DmoFormatPayload::None => 0,
            DmoFormatPayload::WaveFormat(wf) => WaveFormatEx::STRUCT_SIZE + wf.extra.len(),
            DmoFormatPayload::VideoInfo(vih) => VideoInfoHeader::STRUCT_SIZE + vih.extra.len(),
            DmoFormatPayload::Raw(raw) => raw.len(),
        }
    }
}

/// Equivalent of `DMO_PARTIAL_MEDIATYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DmoPartialMediaType {
    pub media_type: Guid,
    pub subtype: Guid,
}

/// Builds the `DMO_PARTIAL_MEDIATYPE` used in `LoadDMO` to query `DMOEnum`.
pub fn build_partial_media_type(fmt: &EsFormat) -> DmoPartialMediaType {
    if fmt.cat == EsCategory::Audio {
        let mut subtype = MEDIATYPE_AUDIO.with_data1(fmt.effective_fourcc().0);
        if let Some(tag) = fourcc_to_wf_tag(fmt.codec) {
            subtype.data1 = u32::from(tag);
        }
        DmoPartialMediaType {
            media_type: MEDIATYPE_AUDIO,
            subtype,
        }
    } else {
        let subtype = MEDIATYPE_VIDEO.with_data1(fmt.effective_fourcc().0);
        DmoPartialMediaType {
            media_type: MEDIATYPE_VIDEO,
            subtype,
        }
    }
}

/// Output buffer descriptor returned by `MediaObject::process_output` (`DMO_OUTPUT_DATA_BUFFER`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DmoOutputDataBuffer {
    pub data: Vec<u8>,
    pub status: u32,
    pub timestamp: i64,
    pub timelength: i64,
}

/// Normalized status from `IMediaObject::ProcessInput` / `ProcessOutput`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DmoProcessStatus {
    Ok,
    NoOutput,
    NotAccepting,
    Failed(i32),
}

// ---------------------------------------------------------------------------
// Safe Pure-Rust `MediaObject` and `DmoLoader` abstractions
// ---------------------------------------------------------------------------

/// Safe pure-Rust abstraction over Windows `IMediaObject` and `IWMCodecPrivateData`.
pub trait MediaObject: Send {
    fn get_input_type(&self, stream_index: u32, type_index: u32) -> Option<DmoMediaType>;
    fn get_output_type(&self, stream_index: u32, type_index: u32) -> Option<DmoMediaType>;
    fn set_input_type(
        &mut self,
        stream_index: u32,
        media_type: &DmoMediaType,
        flags: u32,
    ) -> VlcResult<()>;
    fn set_output_type(
        &mut self,
        stream_index: u32,
        media_type: &DmoMediaType,
        flags: u32,
    ) -> VlcResult<()>;
    fn get_input_size_info(&self, stream_index: u32) -> VlcResult<(u32, u32, u32)>;
    fn get_output_size_info(&self, stream_index: u32) -> VlcResult<(u32, u32)>;
    fn process_input(
        &mut self,
        stream_index: u32,
        data: &[u8],
        flags: u32,
        timestamp: i64,
        timelength: i64,
    ) -> DmoProcessStatus;
    fn process_output(
        &mut self,
        flags: u32,
        max_output_size: usize,
    ) -> (DmoProcessStatus, Option<DmoOutputDataBuffer>);

    /// Optional `IWMCodecPrivateData` query for encoder extradata.
    fn query_private_data(&mut self, _partial_output_type: &DmoMediaType) -> Option<Vec<u8>> {
        None
    }
}

/// Loader trait modeling `LoadDMO` (`DMOEnum` lookup with DLL/CLSID fallback).
pub trait DmoLoader {
    /// Enumerates registered DMOs matching `partial` (when `is_encoder` is false, input filter;
    /// when `is_encoder` is true, output filter) and returns a live `MediaObject`.
    fn enum_and_create(
        &self,
        partial: DmoPartialMediaType,
        is_encoder: bool,
    ) -> Option<Box<dyn MediaObject>>;

    /// Fallback loading directly via `(dll_name, clsid)` from `DECODERS_TABLE` / `ENCODERS_TABLE`.
    fn load_from_dll(&self, dll_entry: &CodecDll) -> VlcResult<Box<dyn MediaObject>>;
}

/// Pure-Rust port of `LoadDMO`: tries `DMOEnum` via `partial_media_type`, falling back to
/// `DECODERS_TABLE` / `ENCODERS_TABLE`.
pub fn load_dmo(
    loader: &dyn DmoLoader,
    fmt: &EsFormat,
    is_encoder: bool,
) -> VlcResult<Box<dyn MediaObject>> {
    let partial = build_partial_media_type(fmt);
    if let Some(dmo) = loader.enum_and_create(partial, is_encoder) {
        return Ok(dmo);
    }

    let entry = lookup_codec_dll(fmt.codec, is_encoder).ok_or_else(|| {
        VlcError::Unsupported(format!("no DMO codec table entry for {}", fmt.codec))
    })?;
    loader.load_from_dll(entry)
}

// ---------------------------------------------------------------------------
// Decoder implementation (`DecoderOpen`, `DecOpen`, `DecBlock`, `DecClose`)
// ---------------------------------------------------------------------------

/// Output item produced by `DmoDecoder::decode_block`.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedOutput {
    Video(Picture),
    Audio(VlcFrame),
}

/// Pure-Rust state machine for the DMO decoder (`decoder_sys_t`).
pub struct DmoDecoder {
    dmo: Box<dyn MediaObject>,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub min_output: usize,
    pub end_date: DateState,
}

impl DmoDecoder {
    /// Probes whether `fmt_in.codec` is listed in `DECODERS_TABLE` (`DecoderOpen` probe).
    pub fn probe(fmt_in: &EsFormat) -> Option<&'static CodecDll> {
        lookup_codec_dll(fmt_in.codec, false)
    }

    /// Opens and configures a DMO decoder (`DecoderOpen` + `DecOpen`).
    pub fn open(fmt_in: &EsFormat, loader: &dyn DmoLoader) -> VlcResult<Self> {
        if Self::probe(fmt_in).is_none() {
            return Err(VlcError::Unsupported(format!(
                "DMO decoder does not support {}",
                fmt_in.codec
            )));
        }

        let mut dmo = load_dmo(loader, fmt_in, false)?;

        // Setup input format (`DecOpen` lines 321-407)
        let dmo_input_type = build_decoder_input_type(fmt_in)?;
        dmo.set_input_type(0, &dmo_input_type, 0)?;

        // Setup output format (`DecOpen` lines 409-537)
        let mut fmt_out = EsFormat {
            cat: fmt_in.cat,
            ..Default::default()
        };
        let dmo_output_type = build_decoder_output_type(dmo.as_ref(), fmt_in, &mut fmt_out)?;
        dmo.set_output_type(0, &dmo_output_type, 0)?;

        let (min_output, _align) = dmo.get_output_size_info(0)?;

        let mut end_date = if fmt_out.cat == EsCategory::Audio {
            DateState::init(fmt_in.audio.rate, 1)
        } else {
            DateState::init(DMO_DEFAULT_VIDEO_FPS, 1)
        };
        end_date.set(VLC_TICK_0);

        Ok(Self {
            dmo,
            fmt_in: fmt_in.clone(),
            fmt_out,
            min_output: min_output as usize,
            end_date,
        })
    }

    /// Feeds one input frame (`DecBlock`) and drains all currently available decoded outputs.
    pub fn decode_block(&mut self, mut input: Option<VlcFrame>) -> VlcResult<Vec<DecodedOutput>> {
        let mut outputs = Vec::new();

        if let Some(ref mut blk) = input {
            // Won't work with streams with B-frames, but matches dmo.c lines 779-787
            if blk.pts == VLC_TICK_INVALID {
                blk.pts = blk.dts;
            }
            if blk.pts != VLC_TICK_INVALID && blk.pts != self.end_date.get() {
                self.end_date.set(blk.pts);
            }

            if !blk.data.is_empty() {
                let status = self.dmo.process_input(
                    0,
                    &blk.data,
                    DMO_INPUT_DATA_BUFFERF_SYNCPOINT,
                    0,
                    0,
                );
                match status {
                    DmoProcessStatus::NoOutput => return Ok(outputs),
                    DmoProcessStatus::NotAccepting | DmoProcessStatus::Ok => {}
                    DmoProcessStatus::Failed(_) => return Ok(outputs),
                }
            }
        }

        // Loop `ProcessOutput` while DMO produces frames (matches `while (DecBlock(...) == 0)`)
        loop {
            let (status, maybe_buf) = self.dmo.process_output(
                DMO_PROCESS_OUTPUT_DISCARD_WHEN_NO_BUFFER,
                self.min_output,
            );
            if status != DmoProcessStatus::Ok {
                break;
            }
            let Some(buf) = maybe_buf else {
                break;
            };
            if buf.data.is_empty() {
                break;
            }

            if self.fmt_out.cat == EsCategory::Video {
                let mut pic = Picture::new(
                    self.fmt_out.codec,
                    self.fmt_out.video.width,
                    self.fmt_out.video.height,
                )?;
                copy_picture(&mut pic, &buf.data)?;
                pic.date = self.end_date.get();
                self.end_date.increment(1);
                outputs.push(DecodedOutput::Video(pic));
            } else {
                let bytes_per_sample = usize::from(self.fmt_out.audio.bits_per_sample)
                    * usize::from(self.fmt_out.audio.channels)
                    / 8;
                if bytes_per_sample == 0 {
                    break;
                }
                let samples = (buf.data.len() / bytes_per_sample) as u32;
                let pts = self.end_date.get();
                let next = self.end_date.increment(samples);
                let mut frame = VlcFrame::new(buf.data);
                frame.pts = pts;
                frame.length = next.saturating_sub(pts);
                frame.nb_samples = samples;
                outputs.push(DecodedOutput::Audio(frame));
            }
        }

        Ok(outputs)
    }
}

fn build_decoder_input_type(fmt_in: &EsFormat) -> VlcResult<DmoMediaType> {
    if fmt_in.cat == EsCategory::Audio {
        let mut subtype = MEDIATYPE_AUDIO.with_data1(fmt_in.effective_fourcc().0);
        if let Some(tag) = fourcc_to_wf_tag(fmt_in.codec) {
            subtype.data1 = u32::from(tag);
        }
        let wf = WaveFormatEx {
            format_tag: subtype.data1 as u16,
            channels: fmt_in.audio.channels,
            samples_per_sec: fmt_in.audio.rate,
            avg_bytes_per_sec: fmt_in.bitrate / 8,
            block_align: fmt_in.audio.block_align,
            bits_per_sample: fmt_in.audio.bits_per_sample,
            cb_size: fmt_in.extra.len() as u16,
            extra: fmt_in.extra.clone(),
        };
        let sample_size = u32::from(wf.block_align);
        Ok(DmoMediaType {
            majortype: MEDIATYPE_AUDIO,
            subtype,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size,
            formattype: FORMAT_WAVE_FORMAT_EX,
            format: DmoFormatPayload::WaveFormat(wf),
        })
    } else {
        let fcc = fmt_in.effective_fourcc();
        let mut bit_count = vlc_fourcc_get_chroma_bpp(fcc);
        if bit_count == 0 && fmt_in.profile == -1 && fmt_in.level != -1 {
            // Upstream HACK: bits per sample stored in i_level
            bit_count = fmt_in.level as u16;
        }
        let bi_size = (BitmapInfoHeader::STRUCT_SIZE + fmt_in.extra.len()) as u32;
        let rc = Rect {
            left: 0,
            top: 0,
            right: fmt_in.video.width as i32,
            bottom: fmt_in.video.height as i32,
        };
        let vih = VideoInfoHeader {
            rc_source: rc,
            rc_target: rc,
            bmi_header: BitmapInfoHeader {
                size: bi_size,
                width: fmt_in.video.width as i32,
                height: fmt_in.video.height as i32,
                planes: 1,
                bit_count,
                compression: fcc.0,
                ..Default::default()
            },
            extra: fmt_in.extra.clone(),
            ..Default::default()
        };
        Ok(DmoMediaType {
            majortype: MEDIATYPE_VIDEO,
            subtype: MEDIATYPE_VIDEO.with_data1(fcc.0),
            fixed_size_samples: false,
            temporal_compression: true,
            sample_size: 0,
            formattype: FORMAT_VIDEO_INFO,
            format: DmoFormatPayload::VideoInfo(vih),
        })
    }
}

fn build_decoder_output_type(
    dmo: &dyn MediaObject,
    fmt_in: &EsFormat,
    fmt_out: &mut EsFormat,
) -> VlcResult<DmoMediaType> {
    if fmt_in.cat == EsCategory::Audio {
        let channels = fmt_in.audio.channels;
        if channels > 8 {
            return Err(VlcError::Unsupported(format!(
                "DMO audio channel count {channels} exceeds 8"
            )));
        }
        fmt_out.codec = VLC_CODEC_S16N;
        fmt_out.audio.rate = fmt_in.audio.rate;
        fmt_out.audio.channels = channels;
        fmt_out.audio.bits_per_sample = 16;
        fmt_out.audio.physical_channels = VLC_CHAN_MAPS[usize::from(channels)];

        let block_align = (fmt_out.audio.bits_per_sample / 8) * fmt_out.audio.channels;
        let wf = WaveFormatEx {
            format_tag: WAVE_FORMAT_PCM,
            channels: fmt_out.audio.channels,
            samples_per_sec: fmt_out.audio.rate,
            avg_bytes_per_sec: fmt_out.audio.rate * u32::from(block_align),
            block_align,
            bits_per_sample: fmt_out.audio.bits_per_sample,
            cb_size: 0,
            extra: Vec::new(),
        };
        Ok(DmoMediaType {
            majortype: MEDIATYPE_AUDIO,
            subtype: MEDIASUBTYPE_PCM,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: u32::from(block_align),
            formattype: FORMAT_WAVE_FORMAT_EX,
            format: DmoFormatPayload::WaveFormat(wf),
        })
    } else {
        let mut chroma = VLC_CODEC_YUYV;
        let mut idx = 0u32;
        while let Some(mt) = dmo.get_output_type(0, idx) {
            idx += 1;
            if mt.subtype.data1 == VLC_CODEC_YV12.0 {
                chroma = VLC_CODEC_YV12;
                break;
            } else if (fmt_in.codec == VLC_CODEC_MSS1 || fmt_in.codec == VLC_CODEC_MSS2)
                && mt.subtype.is_equal(&MEDIASUBTYPE_RGB24)
            {
                chroma = VLC_CODEC_BGR24;
            }
        }

        fmt_out.codec = if chroma == VLC_CODEC_YV12 {
            VLC_CODEC_I420
        } else {
            chroma
        };
        fmt_out.video.width = fmt_in.video.width;
        fmt_out.video.height = fmt_in.video.height;
        if fmt_in.video.sar_num > 0 && fmt_in.video.sar_den > 0 {
            fmt_out.video.sar_num = fmt_in.video.sar_num;
            fmt_out.video.sar_den = fmt_in.video.sar_den;
        } else {
            fmt_out.video.sar_num = 1;
            fmt_out.video.sar_den = 1;
        }

        let compression = if chroma == VLC_CODEC_RGB24 {
            BI_RGB
        } else {
            chroma.0
        };
        let bit_count = vlc_fourcc_get_chroma_bpp(chroma);
        let size_image =
            fmt_in.video.width * fmt_in.video.height * u32::from((bit_count + 7) / 8);

        let vih = VideoInfoHeader {
            bmi_header: BitmapInfoHeader {
                size: BitmapInfoHeader::STRUCT_SIZE as u32,
                width: fmt_in.video.width as i32,
                height: -(fmt_in.video.height as i32),
                planes: 1,
                bit_count,
                compression,
                size_image,
                ..Default::default()
            },
            ..Default::default()
        };

        let subtype = if chroma == VLC_CODEC_BGR24 {
            MEDIASUBTYPE_RGB24
        } else {
            MEDIATYPE_VIDEO.with_data1(compression)
        };

        Ok(DmoMediaType {
            majortype: MEDIATYPE_VIDEO,
            subtype,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: size_image,
            formattype: FORMAT_VIDEO_INFO,
            format: DmoFormatPayload::VideoInfo(vih),
        })
    }
}

// ---------------------------------------------------------------------------
// Encoder implementation (`EncOpen`, `EncoderSetVideoType`, `EncoderSetAudioType`, `EncodeBlock`)
// ---------------------------------------------------------------------------

/// Pure-Rust state machine for the DMO encoder (`encoder_sys_t`).
pub struct DmoEncoder {
    dmo: Box<dyn MediaObject>,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub min_output: usize,
    pub end_date: DateState,
}

impl DmoEncoder {
    /// Opens and configures a DMO encoder (`EncoderOpenAudio` / `EncoderOpenVideo` / `EncOpen`).
    pub fn open(
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        loader: &dyn DmoLoader,
    ) -> VlcResult<Self> {
        let mut dmo = load_dmo(loader, &fmt_out, true)?;

        if fmt_in.cat == EsCategory::Video {
            encoder_set_video_type(dmo.as_mut(), &mut fmt_in, &mut fmt_out)?;
        } else {
            encoder_set_audio_type(dmo.as_mut(), &mut fmt_in, &mut fmt_out)?;
        }

        let _ = dmo.get_input_size_info(0);
        let (min_output, _align) = dmo.get_output_size_info(0)?;

        fmt_out.cat = fmt_in.cat;
        let end_date = if fmt_out.cat == EsCategory::Audio {
            DateState::init(fmt_out.audio.rate, 1)
        } else {
            DateState::init(DMO_DEFAULT_VIDEO_FPS, 1)
        };

        Ok(Self {
            dmo,
            fmt_in,
            fmt_out,
            min_output: min_output as usize,
            end_date,
        })
    }

    /// Encodes a video picture (`EncodeVideo` -> `EncodeBlock`).
    pub fn encode_video(&mut self, pic: &Picture) -> VlcResult<Vec<VlcFrame>> {
        let dsc = vlc_fourcc_get_chroma_description(pic.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported encoder chroma {}", pic.chroma))
        })?;
        let vis_w = self.fmt_in.video.visible_width;
        let vis_h = self.fmt_in.video.visible_height;

        let mut dst_planes = Vec::with_capacity(dsc.plane_count);
        let mut total_bytes = 0usize;
        for idx in 0..dsc.plane_count {
            let scale = dsc.planes[idx];
            let pitch = ((vis_w * dsc.pixel_size * scale.w_num) / scale.w_den) as usize;
            let lines = ((vis_h * scale.h_num) / scale.h_den) as usize;
            total_bytes += pitch * lines;
            dst_planes.push((pitch, lines));
        }

        let mut packed = Vec::with_capacity(total_bytes);
        for (idx, src_plane) in pic.planes.iter().enumerate() {
            let (pitch, lines) = dst_planes
                .get(idx)
                .copied()
                .unwrap_or((src_plane.visible_pitch, src_plane.visible_lines));
            let mut dst = Plane::new(lines, pitch, pitch);
            dst.copy_pixels_from(src_plane);
            packed.extend_from_slice(&dst.pixels);
        }

        self.encode_raw_input(&packed, pic.date)
    }

    /// Encodes an audio sample frame (`EncodeAudio` -> `EncodeBlock`).
    pub fn encode_audio(&mut self, samples: &VlcFrame) -> VlcResult<Vec<VlcFrame>> {
        self.encode_raw_input(&samples.data, samples.pts)
    }

    fn encode_raw_input(&mut self, data: &[u8], initial_pts: VlcTick) -> VlcResult<Vec<VlcFrame>> {
        let mut pts = initial_pts;
        let status = self.dmo.process_input(
            0,
            data,
            DMO_INPUT_DATA_BUFFERF_TIME,
            msftime_from_vlc_tick(pts),
            0,
        );
        match status {
            DmoProcessStatus::NoOutput | DmoProcessStatus::Failed(_) => return Ok(Vec::new()),
            DmoProcessStatus::NotAccepting | DmoProcessStatus::Ok => {}
        }

        let mut chain = Vec::new();
        loop {
            let (out_status, maybe_buf) = self.dmo.process_output(0, self.min_output);
            if out_status != DmoProcessStatus::Ok {
                break;
            }
            let Some(buf) = maybe_buf else {
                break;
            };
            if buf.data.is_empty() {
                break;
            }

            if (buf.status & DMO_OUTPUT_DATA_BUFFERF_TIME) != 0 {
                pts = vlc_tick_from_msftime(buf.timestamp);
            }

            let mut frame = VlcFrame::new(buf.data);
            if (buf.status & DMO_OUTPUT_DATA_BUFFERF_TIMELENGTH) != 0 {
                frame.length = vlc_tick_from_msftime(buf.timelength);
            }
            if self.fmt_out.cat == EsCategory::Video {
                if (buf.status & DMO_OUTPUT_DATA_BUFFERF_SYNCPOINT) != 0 {
                    frame.flags |= BLOCK_FLAG_TYPE_I;
                } else {
                    frame.flags |= BLOCK_FLAG_TYPE_P;
                }
            }
            frame.dts = pts;
            frame.pts = pts;
            chain.push(frame);
        }

        Ok(chain)
    }
}

fn encoder_set_video_type(
    dmo: &mut dyn MediaObject,
    fmt_in: &mut EsFormat,
    fmt_out: &mut EsFormat,
) -> VlcResult<()> {
    let vis_w = fmt_in.video.visible_width;
    let vis_h = fmt_in.video.visible_height;
    let bit_count = vlc_fourcc_get_chroma_bpp(VLC_CODEC_I420);
    let size_image = vis_w * vis_h * u32::from((bit_count + 7) / 8);

    let rc = Rect {
        left: 0,
        top: 0,
        right: vis_w as i32,
        bottom: vis_h as i32,
    };
    let vih = VideoInfoHeader {
        rc_source: rc,
        rc_target: rc,
        avg_time_per_frame: MSFTIME_PER_SEC / i64::from(DMO_DEFAULT_VIDEO_FPS),
        bmi_header: BitmapInfoHeader {
            size: BitmapInfoHeader::STRUCT_SIZE as u32,
            width: vis_w as i32,
            height: vis_h as i32,
            planes: 3,
            bit_count,
            compression: VLC_CODEC_I420.0,
            size_image,
            ..Default::default()
        },
        ..Default::default()
    };

    let input_type = DmoMediaType {
        majortype: MEDIATYPE_VIDEO,
        subtype: MEDIASUBTYPE_I420,
        fixed_size_samples: true,
        temporal_compression: false,
        sample_size: size_image,
        formattype: FORMAT_VIDEO_INFO,
        format: DmoFormatPayload::VideoInfo(vih),
    };
    dmo.set_input_type(0, &input_type, 0)?;

    // Enumerate output types to select matching codec
    let mut selected_idx = None;
    let mut idx = 0u32;
    while let Some(mt) = dmo.get_output_type(0, idx) {
        if let DmoFormatPayload::VideoInfo(ref out_vih) = mt.format {
            if out_vih.bmi_header.compression == fmt_out.codec.0 {
                selected_idx = Some(idx);
            }
        }
        idx += 1;
    }

    let selected = selected_idx.ok_or_else(|| {
        VlcError::Unsupported(format!("couldn't find output codec {}", fmt_out.codec))
    })?;
    let mut output_type = dmo
        .get_output_type(0, selected)
        .ok_or_else(|| VlcError::Generic("disappeared DMO output type".into()))?;
    if let DmoFormatPayload::VideoInfo(ref mut out_vih) = output_type.format {
        out_vih.dw_bit_rate = fmt_out.bitrate;
    }

    if let Some(priv_data) = dmo.query_private_data(&output_type) {
        if let DmoFormatPayload::VideoInfo(ref mut out_vih) = output_type.format {
            out_vih.extra = priv_data.clone();
        }
        fmt_out.extra = priv_data;
    }

    dmo.set_output_type(0, &output_type, 0)?;
    fmt_in.video.chroma = VLC_CODEC_I420;
    fmt_in.codec = VLC_CODEC_I420;
    Ok(())
}

fn encoder_set_audio_type(
    dmo: &mut dyn MediaObject,
    fmt_in: &mut EsFormat,
    fmt_out: &mut EsFormat,
) -> VlcResult<()> {
    let tag = fourcc_to_wf_tag(fmt_out.codec).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported audio encoder codec {}", fmt_out.codec))
    })?;

    fmt_in.codec = VLC_CODEC_S16N;
    fmt_in.audio.bits_per_sample = 16;

    let mut selected_idx = None;
    let mut last_byterate = 0u32;
    let max_byterate = (u64::from(fmt_out.bitrate) * 110) / 800; // +10% headroom

    let mut idx = 0u32;
    while let Some(mt) = dmo.get_output_type(0, idx) {
        if let DmoFormatPayload::WaveFormat(ref wf) = mt.format {
            if wf.format_tag == tag
                && wf.samples_per_sec == fmt_in.audio.rate
                && wf.channels == fmt_in.audio.channels
                && wf.bits_per_sample == fmt_in.audio.bits_per_sample
                && u64::from(wf.avg_bytes_per_sec) < max_byterate
                && wf.avg_bytes_per_sec > last_byterate
            {
                selected_idx = Some(idx);
                last_byterate = wf.avg_bytes_per_sec;
            }
        }
        idx += 1;
    }

    let selected_out = selected_idx
        .ok_or_else(|| VlcError::Unsupported("couldn't find matching audio DMO output".into()))?;
    let output_type = dmo
        .get_output_type(0, selected_out)
        .ok_or_else(|| VlcError::Generic("missing selected audio output type".into()))?;

    if let DmoFormatPayload::WaveFormat(ref wf) = output_type.format {
        fmt_out.audio.rate = wf.samples_per_sec;
        fmt_out.audio.channels = wf.channels;
        fmt_out.audio.bits_per_sample = wf.bits_per_sample;
        fmt_out.audio.block_align = wf.block_align;
        fmt_out.bitrate = wf.avg_bytes_per_sec * 8;
        if wf.cb_size > 0 && !wf.extra.is_empty() {
            fmt_out.extra = wf.extra.clone();
        }
    }
    dmo.set_output_type(0, &output_type, 0)?;

    // Setup matching PCM input type
    let mut selected_in = None;
    let mut in_idx = 0u32;
    while let Some(mt) = dmo.get_input_type(0, in_idx) {
        if let DmoFormatPayload::WaveFormat(ref wf) = mt.format {
            if wf.format_tag == WAVE_FORMAT_PCM
                && wf.samples_per_sec == fmt_in.audio.rate
                && wf.channels == fmt_in.audio.channels
                && wf.bits_per_sample == fmt_in.audio.bits_per_sample
            {
                selected_in = Some(in_idx);
            }
        }
        in_idx += 1;
    }

    let selected_in = selected_in
        .ok_or_else(|| VlcError::Unsupported("couldn't find matching audio DMO input".into()))?;
    let input_type = dmo
        .get_input_type(0, selected_in)
        .ok_or_else(|| VlcError::Generic("missing selected audio input type".into()))?;
    dmo.set_input_type(0, &input_type, 0)?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Fast deterministic unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockDmo {
        input_types: Vec<DmoMediaType>,
        output_types: Vec<DmoMediaType>,
        chosen_input: Option<DmoMediaType>,
        chosen_output: Option<DmoMediaType>,
        queued_outputs: VecDeque<DmoOutputDataBuffer>,
        min_output_size: u32,
        private_data: Option<Vec<u8>>,
    }

    impl MediaObject for MockDmo {
        fn get_input_type(&self, _stream_index: u32, type_index: u32) -> Option<DmoMediaType> {
            self.input_types.get(type_index as usize).cloned()
        }

        fn get_output_type(&self, _stream_index: u32, type_index: u32) -> Option<DmoMediaType> {
            self.output_types.get(type_index as usize).cloned()
        }

        fn set_input_type(
            &mut self,
            _stream_index: u32,
            media_type: &DmoMediaType,
            _flags: u32,
        ) -> VlcResult<()> {
            self.chosen_input = Some(media_type.clone());
            Ok(())
        }

        fn set_output_type(
            &mut self,
            _stream_index: u32,
            media_type: &DmoMediaType,
            _flags: u32,
        ) -> VlcResult<()> {
            self.chosen_output = Some(media_type.clone());
            Ok(())
        }

        fn get_input_size_info(&self, _stream_index: u32) -> VlcResult<(u32, u32, u32)> {
            Ok((4096, 1, 0))
        }

        fn get_output_size_info(&self, _stream_index: u32) -> VlcResult<(u32, u32)> {
            Ok((self.min_output_size, 1))
        }

        fn process_input(
            &mut self,
            _stream_index: u32,
            _data: &[u8],
            _flags: u32,
            _timestamp: i64,
            _timelength: i64,
        ) -> DmoProcessStatus {
            DmoProcessStatus::Ok
        }

        fn process_output(
            &mut self,
            _flags: u32,
            _max_output_size: usize,
        ) -> (DmoProcessStatus, Option<DmoOutputDataBuffer>) {
            match self.queued_outputs.pop_front() {
                Some(buf) => (DmoProcessStatus::Ok, Some(buf)),
                None => (DmoProcessStatus::NoOutput, None),
            }
        }

        fn query_private_data(&mut self, _partial_output_type: &DmoMediaType) -> Option<Vec<u8>> {
            self.private_data.clone()
        }
    }

    struct MockLoader {
        make_dmo: fn() -> Box<dyn MediaObject>,
    }

    impl DmoLoader for MockLoader {
        fn enum_and_create(
            &self,
            _partial: DmoPartialMediaType,
            _is_encoder: bool,
        ) -> Option<Box<dyn MediaObject>> {
            Some((self.make_dmo)())
        }

        fn load_from_dll(&self, _dll_entry: &CodecDll) -> VlcResult<Box<dyn MediaObject>> {
            Ok((self.make_dmo)())
        }
    }

    #[test]
    fn codec_tables_and_time_conversions() {
        let vc1 = lookup_codec_dll(VLC_CODEC_VC1, false).expect("VC1 decoder entry");
        assert_eq!(vc1.dll_name, "wvc1dmod.dll");
        assert_eq!(vc1.guid, GUID_WVC1);

        let wmv3_enc = lookup_codec_dll(VLC_CODEC_WMV3, true).expect("WMV3 encoder entry");
        assert_eq!(wmv3_enc.dll_name, "wmvdmoe2.dll");
        assert_eq!(fourcc_to_wf_tag(VLC_CODEC_WMA2), Some(0x0161));

        let tick = vlc_tick_from_ms(250);
        let msft = msftime_from_vlc_tick(tick);
        assert_eq!(msft, 2_500_000);
        assert_eq!(vlc_tick_from_msftime(msft), tick);
    }

    #[test]
    fn copy_picture_swaps_uv_and_copies_yv12_to_i420() {
        // 4x4 YV12 packed input: Y (16 bytes of 1), V (4 bytes of 2), U (4 bytes of 3)
        let mut raw = Vec::new();
        raw.extend_from_slice(&[1u8; 16]);
        raw.extend_from_slice(&[2u8; 4]);
        raw.extend_from_slice(&[3u8; 4]);

        let mut pic = Picture::new(VLC_CODEC_I420, 4, 4).unwrap();
        copy_picture(&mut pic, &raw).unwrap();

        assert_eq!(pic.planes[0].pixels, vec![1u8; 16]);
        // Plane 1 is U, Plane 2 is V after UV swap-back
        assert_eq!(pic.planes[1].pixels, vec![3u8; 4]);
        assert_eq!(pic.planes[2].pixels, vec![2u8; 4]);
    }

    #[test]
    fn decoder_audio_open_and_decode_advances_timestamps() {
        fn build_audio_dmo() -> Box<dyn MediaObject> {
            // 2 samples of stereo 16-bit PCM = 8 bytes
            let pcm = vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
            let mut q = VecDeque::new();
            q.push_back(DmoOutputDataBuffer {
                data: pcm,
                status: 0,
                timestamp: 0,
                timelength: 0,
            });
            Box::new(MockDmo {
                input_types: Vec::new(),
                output_types: Vec::new(),
                chosen_input: None,
                chosen_output: None,
                queued_outputs: q,
                min_output_size: 1024,
                private_data: None,
            })
        }

        let fmt_in = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_WMA2,
            bitrate: 128_000,
            audio: AudioFormat {
                rate: 48_000,
                channels: 2,
                bits_per_sample: 16,
                block_align: 4,
                physical_channels: 0,
            },
            ..Default::default()
        };

        let loader = MockLoader {
            make_dmo: build_audio_dmo,
        };
        let mut dec = DmoDecoder::open(&fmt_in, &loader).unwrap();
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_S16N);
        assert_eq!(dec.fmt_out.audio.physical_channels, VLC_CHAN_MAPS[2]);

        let mut pkt = VlcFrame::new(vec![0xAA, 0xBB]);
        pkt.dts = vlc_tick_from_ms(100);
        let outs = dec.decode_block(Some(pkt)).unwrap();
        assert_eq!(outs.len(), 1);
        match &outs[0] {
            DecodedOutput::Audio(f) => {
                assert_eq!(f.nb_samples, 2);
                assert_eq!(f.pts, vlc_tick_from_ms(100));
                assert!(f.length > 0);
            }
            DecodedOutput::Video(_) => panic!("expected audio output"),
        }
    }

    #[test]
    fn encoder_video_open_and_encode_attaches_extradata_and_keyframe_flag() {
        fn build_video_enc_dmo() -> Box<dyn MediaObject> {
            let out_mt = DmoMediaType {
                majortype: MEDIATYPE_VIDEO,
                subtype: MEDIATYPE_VIDEO.with_data1(VLC_CODEC_WMV3.0),
                formattype: FORMAT_VIDEO_INFO,
                format: DmoFormatPayload::VideoInfo(VideoInfoHeader {
                    bmi_header: BitmapInfoHeader {
                        compression: VLC_CODEC_WMV3.0,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                ..Default::default()
            };
            let mut q = VecDeque::new();
            q.push_back(DmoOutputDataBuffer {
                data: vec![0xDE, 0xAD, 0xBE, 0xEF],
                status: DMO_OUTPUT_DATA_BUFFERF_SYNCPOINT
                    | DMO_OUTPUT_DATA_BUFFERF_TIME
                    | DMO_OUTPUT_DATA_BUFFERF_TIMELENGTH,
                timestamp: 500_000,
                timelength: 400_000,
            });
            Box::new(MockDmo {
                input_types: Vec::new(),
                output_types: vec![out_mt],
                chosen_input: None,
                chosen_output: None,
                queued_outputs: q,
                min_output_size: 4096,
                private_data: Some(vec![0x42, 0x43, 0x44, 0x45]),
            })
        }

        let fmt_in = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_I420,
            video: VideoFormat {
                width: 4,
                height: 4,
                visible_width: 4,
                visible_height: 4,
                ..Default::default()
            },
            ..Default::default()
        };
        let fmt_out = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_WMV3,
            bitrate: 500_000,
            ..Default::default()
        };

        let loader = MockLoader {
            make_dmo: build_video_enc_dmo,
        };
        let mut enc = DmoEncoder::open(fmt_in, fmt_out, &loader).unwrap();
        assert_eq!(enc.fmt_out.extra, vec![0x42, 0x43, 0x44, 0x45]);

        let mut pic = Picture::new(VLC_CODEC_I420, 4, 4).unwrap();
        pic.date = vlc_tick_from_ms(10);
        let frames = enc.encode_video(&pic).unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(frames[0].pts, 50_000);
        assert_eq!(frames[0].length, 40_000);
    }
}
