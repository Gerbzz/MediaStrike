//! Pure-Rust port of `videolan/vlc` `modules/codec/dmo/buffer.c`
//! (`CMediaBuffer` COM `IMediaBuffer` implementation for DirectMedia Object codecs).
//!
//! Upstream provenance:
//! - Source: `modules/codec/dmo/buffer.c` (with interface declarations from `modules/codec/dmo/dmo.h`)
//! - Copyright (C) 2002, 2003 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

#![allow(non_camel_case_types)]
#![allow(dead_code)]

use crate::prelude::*;

/// Windows/COM `GUID` representation (`GUID` / `IID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
}

/// COM `HRESULT` status code.
pub type HResult = i32;

/// COM success (`S_OK` / `NOERROR`).
pub const S_OK: HResult = 0;
pub const NOERROR: HResult = S_OK;

/// COM error codes returned by `IMediaBuffer` methods.
pub const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
pub const E_POINTER: HResult = 0x8000_4003_u32 as i32;
pub const E_INVALIDARG: HResult = 0x8007_0057_u32 as i32;

/// Returns `true` when `hr` represents COM success (`hr >= 0`).
#[inline]
pub const fn succeeded(hr: HResult) -> bool {
    hr >= 0
}

/// Returns `true` when `hr` represents COM failure (`hr < 0`).
#[inline]
pub const fn failed(hr: HResult) -> bool {
    hr < 0
}

/// `IID_IUnknown` (`{00000000-0000-0000-C000-000000000046}`).
pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `IID_IMediaBuffer` (`{59eff8b9-938c-4a26-82f2-95cb84cdc837}`).
pub const IID_IMEDIA_BUFFER: Guid = Guid::new(
    0x59ef_f8b9,
    0x938c,
    0x4a26,
    [0x82, 0xf2, 0x95, 0xcb, 0x84, 0xcd, 0xc8, 0x37],
);

/// Safe Rust equivalent of the DirectShow/DMO `IMediaBuffer` COM interface.
pub trait IMediaBuffer {
    fn query_interface(&mut self, riid: &Guid, ppv: Option<&mut Option<Guid>>) -> HResult;
    fn add_ref(&mut self) -> u32;
    fn release(&mut self) -> u32;
    fn set_length(&mut self, cb_length: u32) -> HResult;
    fn get_max_length(&self, pcb_max_length: Option<&mut u32>) -> HResult;
    fn get_buffer_and_length<'a>(
        &'a self,
        pp_buffer: Option<&mut &'a [u8]>,
        pcb_length: Option<&mut u32>,
    ) -> HResult;
}

/// Safe Rust implementation of VLC's `CMediaBuffer` wrapping a `VlcFrame` (`block_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct CMediaBuffer {
    i_ref: i32,
    p_block: Option<VlcFrame>,
    i_max_size: i32,
    b_own: bool,
    released: bool,
}

impl CMediaBuffer {
    /// Creates a new `CMediaBuffer` wrapping `p_block` with capacity limit `i_max_size`.
    ///
    /// Mirrors `CMediaBufferCreate(block_t *p_block, int i_max_size, bool b_own)`.
    pub fn create(p_block: VlcFrame, i_max_size: i32, b_own: bool) -> Self {
        Self {
            i_ref: 1,
            p_block: Some(p_block),
            i_max_size,
            b_own,
            released: false,
        }
    }

    /// Queries for a supported COM interface (`IID_IUnknown` or `IID_IMediaBuffer`).
    ///
    /// Mirrors `QueryInterface` in `modules/codec/dmo/buffer.c`.
    pub fn query_interface(&mut self, riid: &Guid, ppv: Option<&mut Option<Guid>>) -> HResult {
        let Some(out_iface) = ppv else {
            return E_POINTER;
        };
        if self.released {
            *out_iface = None;
            return E_NOINTERFACE;
        }

        if riid == &IID_IUNKNOWN || riid == &IID_IMEDIA_BUFFER {
            self.i_ref = self.i_ref.saturating_add(1);
            *out_iface = Some(*riid);
            NOERROR
        } else {
            *out_iface = None;
            E_NOINTERFACE
        }
    }

    /// Increments the COM reference count and returns the previous reference count,
    /// matching `return p_mb->i_ref++;` in `modules/codec/dmo/buffer.c`.
    pub fn add_ref(&mut self) -> u32 {
        let prev = self.i_ref.max(0) as u32;
        self.i_ref = self.i_ref.saturating_add(1);
        prev
    }

    /// Decrements the COM reference count. When it reaches 0, releases the owned
    /// `VlcFrame` if `b_own` is true and marks the buffer released.
    ///
    /// Mirrors `Release` in `modules/codec/dmo/buffer.c` (always returning `0`).
    pub fn release(&mut self) -> u32 {
        if self.i_ref > 0 {
            self.i_ref -= 1;
        }

        if self.i_ref == 0 {
            if self.b_own {
                self.p_block = None;
            }
            self.released = true;
        }

        0
    }

    /// Sets the valid byte length (`p_block->i_buffer`) up to `i_max_size`.
    ///
    /// Mirrors `SetLength` in `modules/codec/dmo/buffer.c`.
    pub fn set_length(&mut self, cb_length: u32) -> HResult {
        if self.released {
            return E_POINTER;
        }
        if self.i_max_size < 0 || cb_length > self.i_max_size as u32 {
            return E_INVALIDARG;
        }
        let Some(block) = self.p_block.as_mut() else {
            return E_POINTER;
        };
        block.data.resize(cb_length as usize, 0);
        S_OK
    }

    /// Retrieves the maximum byte length (`i_max_size`).
    ///
    /// Mirrors `GetMaxLength` in `modules/codec/dmo/buffer.c`.
    pub fn get_max_length(&self, pcb_max_length: Option<&mut u32>) -> HResult {
        let Some(out_max) = pcb_max_length else {
            return E_POINTER;
        };
        if self.released || self.p_block.is_none() {
            return E_POINTER;
        }
        *out_max = self.i_max_size.max(0) as u32;
        S_OK
    }

    /// Retrieves a slice of the underlying buffer and/or its current valid byte length.
    ///
    /// Mirrors `GetBufferAndLength` in `modules/codec/dmo/buffer.c`.
    pub fn get_buffer_and_length<'a>(
        &'a self,
        pp_buffer: Option<&mut &'a [u8]>,
        pcb_length: Option<&mut u32>,
    ) -> HResult {
        if pp_buffer.is_none() && pcb_length.is_none() {
            return E_POINTER;
        }
        if self.released {
            return E_POINTER;
        }
        let Some(block) = self.p_block.as_ref() else {
            return E_POINTER;
        };

        if let Some(out_buf) = pp_buffer {
            *out_buf = block.data.as_slice();
        }
        if let Some(out_len) = pcb_length {
            *out_len = u32::try_from(block.data.len()).unwrap_or(u32::MAX);
        }
        S_OK
    }

    /// Returns the current COM reference count.
    pub const fn ref_count(&self) -> i32 {
        self.i_ref
    }

    /// Returns the configured maximum buffer size.
    pub const fn max_size(&self) -> i32 {
        self.i_max_size
    }

    /// Returns whether this `CMediaBuffer` owns its `VlcFrame` (`b_own`).
    pub const fn owns_block(&self) -> bool {
        self.b_own
    }

    /// Returns whether the buffer has been released (`i_ref == 0`).
    pub const fn is_released(&self) -> bool {
        self.released
    }

    /// Borrows the wrapped `VlcFrame`, if still present.
    pub const fn block(&self) -> Option<&VlcFrame> {
        self.p_block.as_ref()
    }

    /// Mutably borrows the wrapped `VlcFrame`, if still present and not released.
    pub fn block_mut(&mut self) -> Option<&mut VlcFrame> {
        if self.released {
            None
        } else {
            self.p_block.as_mut()
        }
    }

    /// Takes ownership of the wrapped `VlcFrame` out of this `CMediaBuffer`.
    pub fn take_block(&mut self) -> Option<VlcFrame> {
        self.p_block.take()
    }
}

impl IMediaBuffer for CMediaBuffer {
    fn query_interface(&mut self, riid: &Guid, ppv: Option<&mut Option<Guid>>) -> HResult {
        CMediaBuffer::query_interface(self, riid, ppv)
    }

    fn add_ref(&mut self) -> u32 {
        CMediaBuffer::add_ref(self)
    }

    fn release(&mut self) -> u32 {
        CMediaBuffer::release(self)
    }

    fn set_length(&mut self, cb_length: u32) -> HResult {
        CMediaBuffer::set_length(self, cb_length)
    }

    fn get_max_length(&self, pcb_max_length: Option<&mut u32>) -> HResult {
        CMediaBuffer::get_max_length(self, pcb_max_length)
    }

    fn get_buffer_and_length<'a>(
        &'a self,
        pp_buffer: Option<&mut &'a [u8]>,
        pcb_length: Option<&mut u32>,
    ) -> HResult {
        CMediaBuffer::get_buffer_and_length(self, pp_buffer, pcb_length)
    }
}

/// Free-function constructor matching upstream `CMediaBufferCreate`.
pub fn c_media_buffer_create(p_block: VlcFrame, i_max_size: i32, b_own: bool) -> CMediaBuffer {
    CMediaBuffer::create(p_block, i_max_size, b_own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_interface_and_refcounting() {
        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        let mut mb = c_media_buffer_create(frame, 16, true);
        assert_eq!(mb.ref_count(), 1);

        let mut iface = None;
        assert_eq!(mb.query_interface(&IID_IMEDIA_BUFFER, Some(&mut iface)), NOERROR);
        assert_eq!(iface, Some(IID_IMEDIA_BUFFER));
        assert_eq!(mb.ref_count(), 2);

        assert_eq!(mb.query_interface(&IID_IUNKNOWN, Some(&mut iface)), NOERROR);
        assert_eq!(iface, Some(IID_IUNKNOWN));
        assert_eq!(mb.ref_count(), 3);

        let bogus = Guid::new(0x1234_5678, 0, 0, [0; 8]);
        assert_eq!(mb.query_interface(&bogus, Some(&mut iface)), E_NOINTERFACE);
        assert_eq!(iface, None);
        assert_eq!(mb.ref_count(), 3);

        assert_eq!(mb.add_ref(), 3);
        assert_eq!(mb.ref_count(), 4);

        for _ in 0..3 {
            assert_eq!(mb.release(), 0);
            assert!(!mb.is_released());
            assert!(mb.block().is_some());
        }
        assert_eq!(mb.release(), 0);
        assert!(mb.is_released());
        assert!(mb.block().is_none());
    }

    #[test]
    fn release_non_owned_preserves_block() {
        let frame = VlcFrame::new(vec![0xAA, 0xBB]);
        let mut mb = CMediaBuffer::create(frame, 8, false);
        assert!(!mb.owns_block());

        assert_eq!(mb.release(), 0);
        assert!(mb.is_released());
        let recovered = mb.take_block().expect("non-owned block should remain accessible");
        assert_eq!(recovered.data, vec![0xAA, 0xBB]);
    }

    #[test]
    fn set_and_get_length_and_buffer() {
        let frame = VlcFrame::new(vec![10, 20, 30, 40]);
        let mut mb = CMediaBuffer::create(frame, 6, true);

        let mut max_len = 0;
        assert_eq!(mb.get_max_length(Some(&mut max_len)), S_OK);
        assert_eq!(max_len, 6);
        assert_eq!(mb.get_max_length(None), E_POINTER);

        assert_eq!(mb.set_length(7), E_INVALIDARG);
        assert_eq!(mb.set_length(2), S_OK);

        let mut slice: &[u8] = &[];
        let mut len = 0;
        assert_eq!(
            mb.get_buffer_and_length(Some(&mut slice), Some(&mut len)),
            S_OK
        );
        assert_eq!(len, 2);
        assert_eq!(slice, &[10, 20]);

        assert_eq!(mb.get_buffer_and_length(None, None), E_POINTER);
    }

    #[test]
    fn negative_max_size_rejected_by_set_length() {
        let frame = VlcFrame::new(vec![1, 2, 3]);
        let mut mb = CMediaBuffer::create(frame, -1, true);
        assert_eq!(mb.set_length(1), E_INVALIDARG);
    }
}
