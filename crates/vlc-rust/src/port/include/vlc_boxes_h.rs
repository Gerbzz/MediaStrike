//! Pure-Rust port of `videolan/vlc` `include/vlc_boxes.h` (Boxes/Atoms handling helpers).
//!
//! Upstream provenance:
//! - File: `include/vlc_boxes.h`
//! - Copyright (C) 2001, 2002, 2003, 2006, 2015 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Gildas Bazin, Rafaël Carré
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Growable big-/little-endian byte buffer for building ISO BMFF / QuickTime boxes/atoms (`bo_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bo {
    pub b: Option<VlcFrame>,
    pub basesize: usize,
}

/// C-compatible type alias for [`Bo`] (`bo_t`).
#[allow(non_camel_case_types)]
pub type bo_t = Bo;

impl Bo {
    /// Creates and initializes a new [`Bo`] with initial capacity `size`.
    pub fn new(size: usize) -> Option<Self> {
        let mut bo = Self::default();
        if bo.init(size) {
            Some(bo)
        } else {
            None
        }
    }

    /// Initializes `self` with an empty [`VlcFrame`] preallocated to `size` bytes (`bo_init`).
    pub fn init(&mut self, size: usize) -> bool {
        let mut data = Vec::new();
        if size > 0 && data.try_reserve(size).is_err() {
            self.b = None;
            return false;
        }
        self.b = Some(VlcFrame::new(data));
        self.basesize = size;
        true
    }

    /// Releases the underlying buffer (`bo_deinit`).
    pub fn deinit(&mut self) {
        self.b = None;
    }

    /// Ensures capacity is strictly greater than `total`, growing in increments of `basesize` (`bo_extend`).
    pub fn extend(&mut self, total: usize) -> bool {
        let Some(frame) = self.b.as_mut() else {
            return false;
        };
        let current_cap = frame.data.capacity();
        if total >= current_cap {
            let step = self.basesize.max(1);
            let Some(needed) = total.checked_add(1) else {
                return false;
            };
            let extra_needed = needed.saturating_sub(current_cap);
            let chunks = extra_needed.div_ceil(step);
            let Some(growth) = chunks.checked_mul(step) else {
                return false;
            };
            let Some(target_cap) = current_cap.checked_add(growth) else {
                return false;
            };
            let additional = target_cap.saturating_sub(frame.data.len());
            if frame.data.try_reserve(additional).is_err() {
                return false;
            }
        }
        true
    }

    fn write_at(&mut self, offset: usize, bytes: &[u8]) -> bool {
        let Some(end) = offset.checked_add(bytes.len()) else {
            return false;
        };
        if !self.extend(end) {
            return false;
        }
        let Some(frame) = self.b.as_mut() else {
            return false;
        };
        if end > frame.data.len() {
            frame.data.resize(end, 0);
        }
        frame.data[offset..end].copy_from_slice(bytes);
        true
    }

    fn append_bytes(&mut self, bytes: &[u8]) -> bool {
        let Some(offset) = self.b.as_ref().map(|f| f.data.len()) else {
            return false;
        };
        self.write_at(offset, bytes)
    }

    /// Writes an 8-bit unsigned integer at `offset` (`bo_set_8`).
    pub fn set_8(&mut self, offset: usize, val: u8) -> bool {
        self.write_at(offset, &[val])
    }

    /// Appends an 8-bit unsigned integer (`bo_add_8`).
    pub fn add_8(&mut self, val: u8) -> bool {
        self.append_bytes(&[val])
    }

    /// Writes a big-endian 16-bit unsigned integer at `offset` (`bo_set_16be`).
    pub fn set_16be(&mut self, offset: usize, val: u16) -> bool {
        self.write_at(offset, &val.to_be_bytes())
    }

    /// Writes a little-endian 16-bit unsigned integer at `offset` (`bo_set_16le`).
    pub fn set_16le(&mut self, offset: usize, val: u16) -> bool {
        self.write_at(offset, &val.to_le_bytes())
    }

    /// Appends a big-endian 16-bit unsigned integer (`bo_add_16be`).
    pub fn add_16be(&mut self, val: u16) -> bool {
        self.append_bytes(&val.to_be_bytes())
    }

    /// Appends a little-endian 16-bit unsigned integer (`bo_add_16le`).
    pub fn add_16le(&mut self, val: u16) -> bool {
        self.append_bytes(&val.to_le_bytes())
    }

    /// Writes a big-endian 32-bit unsigned integer at `offset` (`bo_set_32be`).
    pub fn set_32be(&mut self, offset: usize, val: u32) -> bool {
        self.write_at(offset, &val.to_be_bytes())
    }

    /// Writes a little-endian 32-bit unsigned integer at `offset` (`bo_set_32le`).
    pub fn set_32le(&mut self, offset: usize, val: u32) -> bool {
        self.write_at(offset, &val.to_le_bytes())
    }

    /// Appends a big-endian 32-bit unsigned integer (`bo_add_32be`).
    pub fn add_32be(&mut self, val: u32) -> bool {
        self.append_bytes(&val.to_be_bytes())
    }

    /// Appends a little-endian 32-bit unsigned integer (`bo_add_32le`).
    pub fn add_32le(&mut self, val: u32) -> bool {
        self.append_bytes(&val.to_le_bytes())
    }

    /// Writes a big-endian 64-bit unsigned integer at `offset` (`bo_set_64be`).
    pub fn set_64be(&mut self, offset: usize, val: u64) -> bool {
        self.write_at(offset, &val.to_be_bytes())
    }

    /// Writes a little-endian 64-bit unsigned integer at `offset` (`bo_set_64le`).
    pub fn set_64le(&mut self, offset: usize, val: u64) -> bool {
        self.write_at(offset, &val.to_le_bytes())
    }

    /// Appends a big-endian 64-bit unsigned integer (`bo_add_64be`).
    pub fn add_64be(&mut self, val: u64) -> bool {
        self.append_bytes(&val.to_be_bytes())
    }

    /// Appends a little-endian 64-bit unsigned integer (`bo_add_64le`).
    pub fn add_64le(&mut self, val: u64) -> bool {
        self.append_bytes(&val.to_le_bytes())
    }

    /// Appends the lower 24 bits of `val` in big-endian byte order (`bo_add_24be`).
    pub fn add_24be(&mut self, val: u32) -> bool {
        let bytes = [
            ((val >> 16) & 0xff) as u8,
            ((val >> 8) & 0xff) as u8,
            (val & 0xff) as u8,
        ];
        self.append_bytes(&bytes)
    }

    /// Overwrites a 32-bit big-endian value at `pos` if `pos + 4 <= self.size()` (`bo_swap_32be`).
    pub fn swap_32be(&mut self, pos: usize, val: u32) {
        let Some(end) = pos.checked_add(4) else {
            return;
        };
        if let Some(frame) = self.b.as_mut() {
            if frame.data.len() >= end {
                frame.data[pos..end].copy_from_slice(&val.to_be_bytes());
            }
        }
    }

    /// Appends a raw byte slice (`bo_add_mem`).
    pub fn add_mem(&mut self, mem: &[u8]) -> bool {
        self.append_bytes(mem)
    }

    /// Appends the first 4 bytes of `fcc` (`bo_add_fourcc`).
    pub fn add_fourcc(&mut self, fcc: impl AsRef<[u8]>) -> bool {
        let bytes = fcc.as_ref();
        if bytes.len() < 4 {
            return false;
        }
        self.add_mem(&bytes[..4])
    }

    /// Appends a [`VlcFourcc`] in wire order.
    pub fn add_vlc_fourcc(&mut self, fcc: VlcFourcc) -> bool {
        self.add_mem(&fcc.to_bytes())
    }

    /// Returns the number of payload bytes currently written (`bo_size`).
    pub fn size(&self) -> usize {
        self.b.as_ref().map_or(0, |f| f.data.len())
    }

    /// Returns the written payload bytes as a slice.
    pub fn as_slice(&self) -> &[u8] {
        self.b.as_ref().map_or(&[], |f| f.data.as_slice())
    }

    /// Consumes `self` and returns the inner [`VlcFrame`], if initialized.
    pub fn into_frame(self) -> Option<VlcFrame> {
        self.b
    }
}

/// Initializes `p_bo` with initial capacity `i_size` (`bo_init`).
pub fn bo_init(p_bo: &mut Bo, i_size: usize) -> bool {
    p_bo.init(i_size)
}

/// Releases the buffer owned by `p_bo` (`bo_deinit`).
pub fn bo_deinit(p_bo: &mut Bo) {
    p_bo.deinit();
}

/// Deinitializes and frees a heap-allocated `Bo` (`bo_free`).
pub fn bo_free(p_bo: Option<Box<Bo>>) {
    if let Some(mut bo) = p_bo {
        bo_deinit(&mut bo);
    }
}

/// Ensures `p_bo` has capacity strictly greater than `i_total` (`bo_extend`).
pub fn bo_extend(p_bo: &mut Bo, i_total: usize) -> bool {
    p_bo.extend(i_total)
}

/// Writes an 8-bit unsigned integer at `i_offset` (`bo_set_8`).
pub fn bo_set_8(p_bo: &mut Bo, i_offset: usize, i: u8) -> bool {
    p_bo.set_8(i_offset, i)
}

/// Appends an 8-bit unsigned integer (`bo_add_8`).
pub fn bo_add_8(p_bo: &mut Bo, i: u8) -> bool {
    p_bo.add_8(i)
}

/// Writes a big-endian 16-bit unsigned integer at `i_offset` (`bo_set_16be`).
pub fn bo_set_16be(p_bo: &mut Bo, i_offset: usize, val: u16) -> bool {
    p_bo.set_16be(i_offset, val)
}

/// Writes a little-endian 16-bit unsigned integer at `i_offset` (`bo_set_16le`).
pub fn bo_set_16le(p_bo: &mut Bo, i_offset: usize, val: u16) -> bool {
    p_bo.set_16le(i_offset, val)
}

/// Appends a big-endian 16-bit unsigned integer (`bo_add_16be`).
pub fn bo_add_16be(p_bo: &mut Bo, val: u16) -> bool {
    p_bo.add_16be(val)
}

/// Appends a little-endian 16-bit unsigned integer (`bo_add_16le`).
pub fn bo_add_16le(p_bo: &mut Bo, val: u16) -> bool {
    p_bo.add_16le(val)
}

/// Writes a big-endian 32-bit unsigned integer at `i_offset` (`bo_set_32be`).
pub fn bo_set_32be(p_bo: &mut Bo, i_offset: usize, val: u32) -> bool {
    p_bo.set_32be(i_offset, val)
}

/// Writes a little-endian 32-bit unsigned integer at `i_offset` (`bo_set_32le`).
pub fn bo_set_32le(p_bo: &mut Bo, i_offset: usize, val: u32) -> bool {
    p_bo.set_32le(i_offset, val)
}

/// Appends a big-endian 32-bit unsigned integer (`bo_add_32be`).
pub fn bo_add_32be(p_bo: &mut Bo, val: u32) -> bool {
    p_bo.add_32be(val)
}

/// Appends a little-endian 32-bit unsigned integer (`bo_add_32le`).
pub fn bo_add_32le(p_bo: &mut Bo, val: u32) -> bool {
    p_bo.add_32le(val)
}

/// Writes a big-endian 64-bit unsigned integer at `i_offset` (`bo_set_64be`).
pub fn bo_set_64be(p_bo: &mut Bo, i_offset: usize, val: u64) -> bool {
    p_bo.set_64be(i_offset, val)
}

/// Writes a little-endian 64-bit unsigned integer at `i_offset` (`bo_set_64le`).
pub fn bo_set_64le(p_bo: &mut Bo, i_offset: usize, val: u64) -> bool {
    p_bo.set_64le(i_offset, val)
}

/// Appends a big-endian 64-bit unsigned integer (`bo_add_64be`).
pub fn bo_add_64be(p_bo: &mut Bo, val: u64) -> bool {
    p_bo.add_64be(val)
}

/// Appends a little-endian 64-bit unsigned integer (`bo_add_64le`).
pub fn bo_add_64le(p_bo: &mut Bo, val: u64) -> bool {
    p_bo.add_64le(val)
}

/// Appends the lower 24 bits of `i` in big-endian byte order (`bo_add_24be`).
pub fn bo_add_24be(p_bo: &mut Bo, i: u32) -> bool {
    p_bo.add_24be(i)
}

/// Overwrites a 32-bit big-endian value at `i_pos` if already written (`bo_swap_32be`).
pub fn bo_swap_32be(p_bo: &mut Bo, i_pos: usize, i: u32) {
    p_bo.swap_32be(i_pos, i);
}

/// Appends raw bytes to `p_bo` (`bo_add_mem`).
pub fn bo_add_mem(p_bo: &mut Bo, p_mem: &[u8]) -> bool {
    p_bo.add_mem(p_mem)
}

/// Returns the written byte count in `p_bo` (`bo_size`).
pub fn bo_size(p_bo: &Bo) -> usize {
    p_bo.size()
}

/// Appends a 4-byte FourCC code to `p_bo` (`bo_add_fourcc`).
pub fn bo_add_fourcc(p_bo: &mut Bo, fcc: impl AsRef<[u8]>) -> bool {
    p_bo.add_fourcc(fcc)
}

/// Appends a [`VlcFourcc`] to `p_bo`.
pub fn bo_add_vlc_fourcc(p_bo: &mut Bo, fcc: VlcFourcc) -> bool {
    p_bo.add_vlc_fourcc(fcc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_mp4_ftyp_box_and_patch_size() {
        let mut bo = Bo::default();
        assert!(bo_init(&mut bo, 8));
        assert_eq!(bo_size(&bo), 0);

        assert!(bo_add_32be(&mut bo, 0)); // placeholder size
        assert!(bo_add_fourcc(&mut bo, b"ftyp"));
        assert!(bo_add_vlc_fourcc(&mut bo, VlcFourcc::from_bytes(*b"isom")));
        assert!(bo_add_32be(&mut bo, 0x0000_0200));
        assert!(bo_add_mem(&mut bo, b"isomiso2"));

        let total_size = bo_size(&bo) as u32;
        assert_eq!(total_size, 24);
        bo_swap_32be(&mut bo, 0, total_size);

        assert_eq!(
            bo.as_slice(),
            &[
                0, 0, 0, 24,
                b'f', b't', b'y', b'p',
                b'i', b's', b'o', b'm',
                0, 0, 2, 0,
                b'i', b's', b'o', b'm',
                b'i', b's', b'o', b'2',
            ]
        );
    }

    #[test]
    fn endian_widths_and_24be_roundtrip() {
        let mut bo = Bo::new(4).expect("bo_init should succeed");
        assert!(bo_add_8(&mut bo, 0xAB));
        assert!(bo_add_16be(&mut bo, 0x1234));
        assert!(bo_add_16le(&mut bo, 0x5678));
        assert!(bo_add_24be(&mut bo, 0xFF9A_BCDE));
        assert!(bo_add_32le(&mut bo, 0x0102_0304));
        assert!(bo_add_64be(&mut bo, 0x1122_3344_5566_7788));
        assert!(bo_add_64le(&mut bo, 0xAABB_CCDD_EEFF_0011));

        assert_eq!(bo_size(&bo), 1 + 2 + 2 + 3 + 4 + 8 + 8);
        assert_eq!(
            bo.as_slice(),
            &[
                0xAB,
                0x12, 0x34,
                0x78, 0x56,
                0x9A, 0xBC, 0xDE,
                0x04, 0x03, 0x02, 0x01,
                0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88,
                0x11, 0x00, 0xFF, 0xEE, 0xDD, 0xCC, 0xBB, 0xAA,
            ]
        );
    }

    #[test]
    fn set_offsets_and_swap_bounds() {
        let mut bo = Bo::new(16).expect("bo_init should succeed");
        assert!(bo_add_32be(&mut bo, 0xFFFF_FFFF));
        assert!(bo_add_32be(&mut bo, 0xFFFF_FFFF));
        assert!(bo_set_8(&mut bo, 1, 0x42));
        assert!(bo_set_16le(&mut bo, 2, 0xCAFE));
        assert!(bo_set_64be(&mut bo, 8, 0x0102_0304_0506_0708));

        // Out-of-bounds swap_32be is a no-op
        bo_swap_32be(&mut bo, 14, 0xDEAD_BEEF);
        assert_eq!(bo_size(&bo), 16);
        assert_eq!(&bo.as_slice()[0..4], &[0xFF, 0x42, 0xFE, 0xCA]);
        assert_eq!(
            &bo.as_slice()[8..16],
            &[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        );
    }

    #[test]
    fn uninitialized_deinit_and_edge_cases() {
        let mut bo = Bo::default();
        assert_eq!(bo_size(&bo), 0);
        assert!(!bo_extend(&mut bo, 4));
        assert!(!bo_add_8(&mut bo, 1));
        assert!(!bo_add_32be(&mut bo, 1));
        bo_swap_32be(&mut bo, 0, 1);

        assert!(bo_init(&mut bo, 0));
        assert!(!bo_add_fourcc(&mut bo, b"abc"));
        assert!(bo_add_fourcc(&mut bo, b"moov"));
        assert_eq!(bo_size(&bo), 4);

        bo_deinit(&mut bo);
        assert_eq!(bo_size(&bo), 0);
        assert!(bo.b.is_none());

        let boxed = Box::new(Bo::new(8).expect("bo_init should succeed"));
        bo_free(Some(boxed));
        bo_free(None);
    }
}
