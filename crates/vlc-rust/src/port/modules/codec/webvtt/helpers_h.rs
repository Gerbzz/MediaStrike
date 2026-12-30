//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/helpers.h`.
//!
//! Copyright (C) 2020 VideoLabs, VLC authors and VideoLAN
//! SPDX-License-Identifier: LGPL-2.1-or-later
//!
//! Provides ISO BMFF / MP4 (`vttc` / `iden` / `sttg` / `payl`) box-packing helpers
//! for WebVTT cue elements.

use crate::prelude::*;

/// Size in bytes of an ISO BMFF box header (4-byte big-endian size + 4-byte FourCC tag).
pub const BOX_HEADER_SIZE: usize = 8;

/// Root WebVTT cue container box type (`"vttc"`).
pub const BOX_VTTC: [u8; 4] = *b"vttc";
/// WebVTT cue identifier box type (`"iden"`).
pub const BOX_IDEN: [u8; 4] = *b"iden";
/// WebVTT cue settings box type (`"sttg"`).
pub const BOX_STTG: [u8; 4] = *b"sttg";
/// WebVTT cue payload box type (`"payl"`).
pub const BOX_PAYL: [u8; 4] = *b"payl";

/// Borrowed WebVTT cue elements (`struct webvtt_cueelements_s`).
///
/// Empty `iden` or `sttg` slices are omitted when packing into a `vttc` container,
/// whereas `payl` is always emitted as a `payl` child box (matching VLC upstream).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WebvttCueElements<'a> {
    /// Optional cue identifier bytes (`iden`).
    pub iden: &'a [u8],
    /// Optional cue settings bytes (`sttg`).
    pub sttg: &'a [u8],
    /// Cue payload text bytes (`payl`).
    pub payl: &'a [u8],
}

/// Alias matching the C struct name (`webvtt_cueelements_s`).
pub type WebvttCueElementsS<'a> = WebvttCueElements<'a>;

impl<'a> WebvttCueElements<'a> {
    /// Creates a new `WebvttCueElements` from `iden`, `sttg`, and `payl` slices.
    pub const fn new(iden: &'a [u8], sttg: &'a [u8], payl: &'a [u8]) -> Self {
        Self { iden, sttg, payl }
    }

    /// Creates a `WebvttCueElements` with only a payload (`iden` and `sttg` empty).
    pub const fn from_payload(payl: &'a [u8]) -> Self {
        Self {
            iden: &[],
            sttg: &[],
            payl,
        }
    }

    /// Computes the packed `vttc` box byte size (`WEBVTT_Pack_CueElementsGetNewSize`).
    pub const fn packed_size(&self) -> usize {
        webvtt_pack_cue_elements_get_new_size(self)
    }

    /// Computes the packed `vttc` box byte size with overflow checking.
    pub fn checked_packed_size(&self) -> VlcResult<usize> {
        let mut total = BOX_HEADER_SIZE;
        if !self.iden.is_empty() {
            total = total
                .checked_add(BOX_HEADER_SIZE)
                .and_then(|n| n.checked_add(self.iden.len()))
                .ok_or_else(|| VlcError::InvalidArg("WebVTT iden box size overflow".into()))?;
        }
        if !self.sttg.is_empty() {
            total = total
                .checked_add(BOX_HEADER_SIZE)
                .and_then(|n| n.checked_add(self.sttg.len()))
                .ok_or_else(|| VlcError::InvalidArg("WebVTT sttg box size overflow".into()))?;
        }
        total
            .checked_add(BOX_HEADER_SIZE)
            .and_then(|n| n.checked_add(self.payl.len()))
            .ok_or_else(|| VlcError::InvalidArg("WebVTT payl box size overflow".into()))
    }

    /// Packs the cue elements into `dst`, returning the number of bytes written.
    pub fn pack_into(&self, dst: &mut [u8]) -> VlcResult<usize> {
        webvtt_pack_cue_elements(self, dst)
    }

    /// Packs the cue elements into a newly allocated `Vec<u8>`.
    pub fn pack_to_vec(&self) -> VlcResult<Vec<u8>> {
        webvtt_pack_cue_elements_vec(self)
    }
}

/// Computes the byte size required to pack `els` into an ISO BMFF `vttc` container.
///
/// Mirrors `WEBVTT_Pack_CueElementsGetNewSize` in `modules/codec/webvtt/helpers.h`.
pub const fn webvtt_pack_cue_elements_get_new_size(els: &WebvttCueElements<'_>) -> usize {
    BOX_HEADER_SIZE
        + if !els.iden.is_empty() {
            els.iden.len() + BOX_HEADER_SIZE
        } else {
            0
        }
        + if !els.sttg.is_empty() {
            els.sttg.len() + BOX_HEADER_SIZE
        } else {
            0
        }
        + els.payl.len()
        + BOX_HEADER_SIZE
}

/// Writes a single ISO BMFF child box (`[be32 size][4-byte tag][payload]`) into `dst`.
fn write_box(dst: &mut [u8], tag: &[u8; 4], payload: &[u8]) -> VlcResult<usize> {
    let box_len = BOX_HEADER_SIZE
        .checked_add(payload.len())
        .ok_or_else(|| VlcError::InvalidArg("WebVTT child box size overflow".into()))?;
    let box_len_u32 = u32::try_from(box_len)
        .map_err(|_| VlcError::InvalidArg("WebVTT child box size exceeds u32::MAX".into()))?;
    if dst.len() < box_len {
        return Err(VlcError::InvalidArg(format!(
            "destination buffer too small for WebVTT child box: need {box_len}, got {}",
            dst.len()
        )));
    }
    dst[0..4].copy_from_slice(&box_len_u32.to_be_bytes());
    dst[4..8].copy_from_slice(tag);
    dst[8..box_len].copy_from_slice(payload);
    Ok(box_len)
}

/// Packs `els` into `dst` as a `vttc` root box containing optional `iden`/`sttg`
/// boxes and a required `payl` box. Returns the total bytes written.
///
/// Mirrors `WEBVTT_Pack_CueElements` in `modules/codec/webvtt/helpers.h`.
pub fn webvtt_pack_cue_elements(
    els: &WebvttCueElements<'_>,
    dst: &mut [u8],
) -> VlcResult<usize> {
    let total = els.checked_packed_size()?;
    let total_u32 = u32::try_from(total)
        .map_err(|_| VlcError::InvalidArg("WebVTT vttc box size exceeds u32::MAX".into()))?;
    if dst.len() < total {
        return Err(VlcError::InvalidArg(format!(
            "destination buffer too small for vttc box: need {total}, got {}",
            dst.len()
        )));
    }

    // Root container (`vttc`).
    dst[0..4].copy_from_slice(&total_u32.to_be_bytes());
    dst[4..8].copy_from_slice(&BOX_VTTC);
    let mut offset = BOX_HEADER_SIZE;

    // Optional cue identifier child (`iden`).
    if !els.iden.is_empty() {
        offset += write_box(&mut dst[offset..], &BOX_IDEN, els.iden)?;
    }

    // Optional cue settings child (`sttg`).
    if !els.sttg.is_empty() {
        offset += write_box(&mut dst[offset..], &BOX_STTG, els.sttg)?;
    }

    // Cue payload text child (`payl`).
    offset += write_box(&mut dst[offset..], &BOX_PAYL, els.payl)?;

    debug_assert_eq!(offset, total);
    Ok(offset)
}

/// Convenience helper that allocates a `Vec<u8>` of the exact required size and
/// packs `els` into it.
pub fn webvtt_pack_cue_elements_vec(els: &WebvttCueElements<'_>) -> VlcResult<Vec<u8>> {
    let total = els.checked_packed_size()?;
    let mut out = vec![0u8; total];
    let written = webvtt_pack_cue_elements(els, &mut out)?;
    out.truncate(written);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_and_pack_all_elements() {
        let els = WebvttCueElements::new(b"cue-1", b"align:middle", b"Hello WebVTT!");
        // 8 (vttc) + (8+5 iden) + (8+12 sttg) + (8+13 payl) = 62
        assert_eq!(webvtt_pack_cue_elements_get_new_size(&els), 62);
        assert_eq!(els.packed_size(), 62);

        let packed = els.pack_to_vec().expect("packing should succeed");
        assert_eq!(packed.len(), 62);

        // Verify root vttc header
        assert_eq!(&packed[0..4], &62u32.to_be_bytes());
        assert_eq!(&packed[4..8], b"vttc");

        // Verify iden child
        assert_eq!(&packed[8..12], &13u32.to_be_bytes());
        assert_eq!(&packed[12..16], b"iden");
        assert_eq!(&packed[16..21], b"cue-1");

        // Verify sttg child
        assert_eq!(&packed[21..25], &20u32.to_be_bytes());
        assert_eq!(&packed[25..29], b"sttg");
        assert_eq!(&packed[29..41], b"align:middle");

        // Verify payl child
        assert_eq!(&packed[41..45], &21u32.to_be_bytes());
        assert_eq!(&packed[45..49], b"payl");
        assert_eq!(&packed[49..62], b"Hello WebVTT!");
    }

    #[test]
    fn omits_empty_optional_boxes_and_keeps_empty_payload() {
        let els = WebvttCueElements::from_payload(b"");
        // 8 (vttc) + 8 (empty payl) = 16
        assert_eq!(els.packed_size(), 16);

        let packed = els.pack_to_vec().expect("packing empty payload should succeed");
        assert_eq!(
            packed,
            [
                0, 0, 0, 16, b'v', b't', b't', b'c', // vttc
                0, 0, 0, 8, b'p', b'a', b'y', b'l',  // payl
            ]
        );
    }

    #[test]
    fn partial_optional_box_and_buffer_too_small_error() {
        let els = WebvttCueElements::new(b"", b"line:90%", b"Subtitle");
        // 8 (vttc) + (8+8 sttg) + (8+8 payl) = 40
        assert_eq!(els.packed_size(), 40);

        let mut short_buf = [0u8; 39];
        assert!(matches!(
            webvtt_pack_cue_elements(&els, &mut short_buf),
            Err(VlcError::InvalidArg(_))
        ));

        let mut exact_buf = [0u8; 40];
        let written = webvtt_pack_cue_elements(&els, &mut exact_buf).unwrap();
        assert_eq!(written, 40);
        assert_eq!(&exact_buf[8..16], &[0, 0, 0, 16, b's', b't', b't', b'g']);
        assert_eq!(&exact_buf[16..24], b"line:90%");
        assert_eq!(&exact_buf[24..32], &[0, 0, 0, 16, b'p', b'a', b'y', b'l']);
        assert_eq!(&exact_buf[32..40], b"Subtitle");
    }
}
