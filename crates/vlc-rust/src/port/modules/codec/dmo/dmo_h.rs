//! Pure-Rust port of `videolan/vlc` `modules/codec/dmo/dmo.h`.
//!
//! DirectMedia Object (DMO) codec module interface declarations, COM/DMO GUID
//! identifiers, buffer flags, `DMO_MEDIA_TYPE`, `IWMCodecPrivateData`, and
//! `CMediaBuffer` implementation over `VlcFrame`.
//!
//! Upstream provenance:
//! - File: `modules/codec/dmo/dmo.h`
//! - Copyright (C) 2002, 2003 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// DMO buffer & processing flags and HRESULT constants
// ---------------------------------------------------------------------------

pub const DMO_INPUT_DATA_BUFFERF_SYNCPOINT: u32 = 1;
pub const DMO_INPUT_DATA_BUFFERF_TIME: u32 = 2;
pub const DMO_INPUT_DATA_BUFFERF_TIMELENGTH: u32 = 4;

pub const DMO_OUTPUT_DATA_BUFFERF_SYNCPOINT: u32 = 1;
pub const DMO_OUTPUT_DATA_BUFFERF_TIME: u32 = 2;
pub const DMO_OUTPUT_DATA_BUFFERF_TIMELENGTH: u32 = 4;

pub const DMO_PROCESS_OUTPUT_DISCARD_WHEN_NO_BUFFER: u32 = 1;

/// DMO HRESULT returned when a DMO cannot accept additional input (`0x80040204`).
pub const DMO_E_NOTACCEPTING: u32 = 0x8004_0204;

/// Standard COM HRESULT values used by `IMediaBuffer` and `IWMCodecPrivateData`.
pub const S_OK: u32 = 0x0000_0000;
pub const S_FALSE: u32 = 0x0000_0001;
pub const E_NOINTERFACE: u32 = 0x8000_4002;
pub const E_POINTER: u32 = 0x8000_4003;
pub const E_INVALIDARG: u32 = 0x8007_0057;

// ---------------------------------------------------------------------------
// GUID / UUID representation & DMO/COM constants
// ---------------------------------------------------------------------------

/// Windows/COM `GUID` structure (`Data1`, `Data2`, `Data3`, `Data4`).
#[repr(C)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Construct a `Guid` from its canonical COM components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Construct a standard DirectShow/DMO media subtype GUID from a FourCC:
    /// `<fourcc>-0000-0010-8000-00AA00389B71`.
    pub const fn from_fourcc_subtype(fourcc: VlcFourcc) -> Self {
        Self {
            data1: fourcc.0,
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        }
    }

    /// Encode the `Guid` in standard little-endian COM wire layout (16 bytes).
    pub const fn to_le_bytes(self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0], d1[1], d1[2], d1[3], d2[0], d2[1], d3[0], d3[1], self.data4[0],
            self.data4[1], self.data4[2], self.data4[3], self.data4[4], self.data4[5],
            self.data4[6], self.data4[7],
        ]
    }

    /// Decode a `Guid` from 16 little-endian COM wire bytes.
    pub const fn from_le_bytes(bytes: [u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        }
    }

    /// Return `true` when all fields equal `GUID_NULL`.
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
            self.data4[7],
        )
    }
}

pub const GUID_NULL: Guid = Guid::new(0x0000_0000, 0x0000, 0x0000, [0; 8]);

pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_ICLASS_FACTORY: Guid = Guid::new(
    0x0000_0001,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_IWMCODEC_PRIVATE_DATA: Guid = Guid::new(
    0x73F0_BE8E,
    0x57F7,
    0x4F01,
    [0xAA, 0x66, 0x9F, 0x57, 0x34, 0x0C, 0xFE, 0x0E],
);
pub const IID_IMEDIA_OBJECT: Guid = Guid::new(
    0xD8AD_0F58,
    0x5494,
    0x4102,
    [0x97, 0xC5, 0xEC, 0x79, 0x8E, 0x59, 0xBC, 0xF4],
);
pub const IID_IMEDIA_BUFFER: Guid = Guid::new(
    0x59EF_F8B9,
    0x938C,
    0x4A26,
    [0x82, 0xF2, 0x95, 0xCB, 0x84, 0xCD, 0xC8, 0x37],
);

pub const MEDIATYPE_VIDEO: Guid =
    Guid::from_fourcc_subtype(VlcFourcc::from_bytes(*b"vids"));
pub const MEDIATYPE_AUDIO: Guid =
    Guid::from_fourcc_subtype(VlcFourcc::from_bytes(*b"auds"));
pub const MEDIASUBTYPE_PCM: Guid = Guid::new(
    0x0000_0001,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
);
pub const FORMAT_VIDEO_INFO: Guid = Guid::new(
    0x0558_9F80,
    0xC356,
    0x11CE,
    [0xBF, 0x01, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A],
);
pub const FORMAT_WAVE_FORMAT_EX: Guid = Guid::new(
    0x0558_9F81,
    0xC356,
    0x11CE,
    [0xBF, 0x01, 0x00, 0xAA, 0x00, 0x55, 0x59, 0x5A],
);
pub const MEDIASUBTYPE_I420: Guid =
    Guid::from_fourcc_subtype(VlcFourcc::from_bytes(*b"I420"));
pub const MEDIASUBTYPE_YV12: Guid =
    Guid::from_fourcc_subtype(VlcFourcc::from_bytes(*b"YV12"));
pub const MEDIASUBTYPE_RGB24: Guid = Guid::new(
    0xE436_EB7D,
    0x524F,
    0x11CE,
    [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70],
);
pub const MEDIASUBTYPE_RGB565: Guid = Guid::new(
    0xE436_EB7B,
    0x524F,
    0x11CE,
    [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70],
);

// ---------------------------------------------------------------------------
// Non-Win32 COM task allocator helpers
// ---------------------------------------------------------------------------

/// Safe pure-Rust equivalent of `CoTaskMemAlloc` declared in `dmo.h`.
pub fn co_task_mem_alloc(cb: usize) -> VlcResult<Vec<u8>> {
    let mut buf = Vec::new();
    buf.try_reserve_exact(cb).map_err(|_| VlcError::NoMem)?;
    buf.resize(cb, 0);
    Ok(buf)
}

/// Safe pure-Rust equivalent of `CoTaskMemFree` declared in `dmo.h`.
pub fn co_task_mem_free(buf: Vec<u8>) {
    drop(buf);
}

// ---------------------------------------------------------------------------
// DMO_MEDIA_TYPE and IWMCodecPrivateData
// ---------------------------------------------------------------------------

/// Safe Rust representation of `DMO_MEDIA_TYPE` (`<mediaobj.h>`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DmoMediaType {
    pub major_type: Guid,
    pub sub_type: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub format_type: Guid,
    pub format_data: Vec<u8>,
}

impl DmoMediaType {
    /// Create a new `DmoMediaType` with empty format payload.
    pub fn new(major_type: Guid, sub_type: Guid, format_type: Guid) -> Self {
        Self {
            major_type,
            sub_type,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: 0,
            format_type,
            format_data: Vec::new(),
        }
    }

    /// Infer the VLC elementary stream category from `major_type`.
    pub fn es_category(&self) -> EsCategory {
        if self.major_type == MEDIATYPE_VIDEO {
            EsCategory::Video
        } else if self.major_type == MEDIATYPE_AUDIO {
            EsCategory::Audio
        } else {
            EsCategory::Unknown
        }
    }

    /// Clear `format_data` and reset `format_type` (`MoFreeMediaType` semantics).
    pub fn free_format(&mut self) {
        self.format_data.clear();
        self.format_type = GUID_NULL;
    }
}

/// Safe Rust trait mirroring the `IWMCodecPrivateData` COM interface.
pub trait IwmCodecPrivateData {
    /// Query whether the object supports `riid`.
    fn query_interface(&mut self, riid: &Guid) -> VlcResult<()>;

    /// Increment reference count and return the previous/new count per COM contract.
    fn add_ref(&mut self) -> u32;

    /// Decrement reference count and return the remaining count.
    fn release(&mut self) -> u32;

    /// Configure the partial output media type prior to extracting private data.
    fn set_partial_output_type(&mut self, mt: &DmoMediaType) -> VlcResult<()>;

    /// Retrieve codec private data bytes (`GetPrivateData`).
    fn get_private_data(&self) -> VlcResult<Vec<u8>>;
}

// ---------------------------------------------------------------------------
// IMediaBuffer and CMediaBuffer
// ---------------------------------------------------------------------------

/// Safe Rust trait mirroring the `IMediaBuffer` COM interface.
pub trait MediaBuffer {
    fn query_interface(&mut self, riid: &Guid) -> VlcResult<()>;
    fn add_ref(&mut self) -> u32;
    fn release(&mut self) -> u32;
    fn set_length(&mut self, cb_length: usize) -> VlcResult<()>;
    fn get_max_length(&self) -> VlcResult<usize>;
    fn get_buffer_and_length(&self) -> VlcResult<(&[u8], usize)>;
}

/// Pure-Rust implementation of `CMediaBuffer` from `dmo.h` / `buffer.c`.
///
/// Wraps a `VlcFrame` (`block_t`) with reference counting, maximum capacity
/// enforcement, and optional ownership release when the reference count drops
/// to zero.
#[derive(Debug, Clone, PartialEq)]
pub struct CMediaBuffer {
    pub i_ref: i32,
    pub block: Option<VlcFrame>,
    pub i_max_size: usize,
    pub b_own: bool,
}

impl CMediaBuffer {
    /// Create a new `CMediaBuffer` (`CMediaBufferCreate` in `dmo.h`).
    pub fn create(block: VlcFrame, max_size: usize, own: bool) -> Self {
        Self {
            i_ref: 1,
            block: Some(block),
            i_max_size: max_size,
            b_own: own,
        }
    }

    /// Extract the underlying `VlcFrame`, if still attached.
    pub fn into_block(self) -> Option<VlcFrame> {
        self.block
    }

    /// Borrow the underlying `VlcFrame`, if still attached.
    pub fn block(&self) -> Option<&VlcFrame> {
        self.block.as_ref()
    }

    /// Mutably borrow the underlying `VlcFrame`, if still attached.
    pub fn block_mut(&mut self) -> Option<&mut VlcFrame> {
        self.block.as_mut()
    }

    /// Mutable view over the valid payload bytes in the underlying frame.
    pub fn buffer_mut(&mut self) -> VlcResult<&mut [u8]> {
        let block = self
            .block
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("media buffer has been released".into()))?;
        Ok(block.data.as_mut_slice())
    }
}

impl MediaBuffer for CMediaBuffer {
    fn query_interface(&mut self, riid: &Guid) -> VlcResult<()> {
        if *riid == IID_IUNKNOWN || *riid == IID_IMEDIA_BUFFER {
            self.i_ref = self.i_ref.saturating_add(1);
            Ok(())
        } else {
            Err(VlcError::Unsupported(format!(
                "unsupported interface GUID {riid}"
            )))
        }
    }

    fn add_ref(&mut self) -> u32 {
        let prev = self.i_ref.max(0) as u32;
        self.i_ref = self.i_ref.saturating_add(1);
        prev
    }

    fn release(&mut self) -> u32 {
        self.i_ref = self.i_ref.saturating_sub(1);
        if self.i_ref <= 0 {
            self.i_ref = 0;
            if self.b_own {
                self.block = None;
            }
        }
        0
    }

    fn set_length(&mut self, cb_length: usize) -> VlcResult<()> {
        if cb_length > self.i_max_size {
            return Err(VlcError::InvalidArg(format!(
                "length {cb_length} exceeds max_size {}",
                self.i_max_size
            )));
        }
        let block = self
            .block
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("media buffer has been released".into()))?;
        block.data.resize(cb_length, 0);
        Ok(())
    }

    fn get_max_length(&self) -> VlcResult<usize> {
        if self.block.is_none() {
            return Err(VlcError::InvalidArg(
                "media buffer has been released".into(),
            ));
        }
        Ok(self.i_max_size)
    }

    fn get_buffer_and_length(&self) -> VlcResult<(&[u8], usize)> {
        let block = self
            .block
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("media buffer has been released".into()))?;
        Ok((block.data.as_slice(), block.data.len()))
    }
}

/// C-style constructor alias matching `CMediaBufferCreate(p_block, i_max_size, b_own)`.
pub fn c_media_buffer_create(block: VlcFrame, max_size: usize, own: bool) -> CMediaBuffer {
    CMediaBuffer::create(block, max_size, own)
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_constants_and_roundtrip() {
        assert!(GUID_NULL.is_null());
        assert!(!IID_IMEDIA_BUFFER.is_null());
        assert_eq!(
            MEDIATYPE_VIDEO,
            Guid::new(
                0x7364_6976,
                0x0000,
                0x0010,
                [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
            )
        );
        assert_eq!(
            MEDIASUBTYPE_I420,
            Guid::new(
                0x3032_3449,
                0x0000,
                0x0010,
                [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
            )
        );

        let raw = IID_IMEDIA_OBJECT.to_le_bytes();
        assert_eq!(Guid::from_le_bytes(raw), IID_IMEDIA_OBJECT);
        assert_eq!(
            IID_IWMCODEC_PRIVATE_DATA.to_string(),
            "73f0be8e-57f7-4f01-aa66-9f57340cfe0e"
        );
    }

    #[test]
    fn c_media_buffer_length_and_refcount_lifecycle() {
        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        let mut mb = c_media_buffer_create(frame, 16, true);

        assert_eq!(mb.get_max_length().unwrap(), 16);
        assert_eq!(mb.get_buffer_and_length().unwrap(), (&[1, 2, 3, 4][..], 4));

        assert!(mb.set_length(8).is_ok());
        assert_eq!(mb.get_buffer_and_length().unwrap().1, 8);
        assert!(mb.set_length(17).is_err());

        assert!(mb.query_interface(&IID_IMEDIA_BUFFER).is_ok());
        assert_eq!(mb.i_ref, 2);
        assert!(mb.query_interface(&GUID_NULL).is_err());

        mb.release();
        assert_eq!(mb.i_ref, 1);
        assert!(mb.block().is_some());

        mb.release();
        assert_eq!(mb.i_ref, 0);
        assert!(mb.block().is_none());
        assert!(mb.get_buffer_and_length().is_err());
    }

    #[test]
    fn c_media_buffer_non_owning_preserves_frame_and_media_type() {
        let frame = VlcFrame::new(vec![0xAA, 0xBB]);
        let mut mb = CMediaBuffer::create(frame, 4, false);
        mb.release();
        assert_eq!(mb.i_ref, 0);
        assert_eq!(mb.into_block().unwrap().data, vec![0xAA, 0xBB]);

        let mut mt = DmoMediaType::new(MEDIATYPE_VIDEO, MEDIASUBTYPE_YV12, FORMAT_VIDEO_INFO);
        assert_eq!(mt.es_category(), EsCategory::Video);
        mt.format_data = vec![1, 2, 3];
        mt.free_format();
        assert!(mt.format_data.is_empty());
        assert_eq!(mt.format_type, GUID_NULL);
    }

    #[test]
    fn co_task_mem_and_dmo_flags() {
        let mem = co_task_mem_alloc(32).unwrap();
        assert_eq!(mem.len(), 32);
        assert!(mem.iter().all(|&b| b == 0));
        co_task_mem_free(mem);

        assert_eq!(DMO_E_NOTACCEPTING, 0x8004_0204);
        assert_eq!(
            DMO_INPUT_DATA_BUFFERF_SYNCPOINT
                | DMO_INPUT_DATA_BUFFERF_TIME
                | DMO_INPUT_DATA_BUFFERF_TIMELENGTH,
            7
        );
    }
}
