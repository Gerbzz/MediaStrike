//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/repack.c` (and `repack.h`).
//!
//! Codec-specific Annex B access-unit delimiter (AUD) and parameter-set
//! repacking for MPEG-2 TS/PS PES multiplexers.
//!
//! # Upstream Provenance
//! - Source file: `modules/mux/mpeg/repack.c` (and `repack.h`)
//! - Copyright (C) 2021 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// FourCC for VVC / H.266 (`VLC_CODEC_VVC`).
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
/// FourCC for HEVC / H.265 (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
/// FourCC for H.264 / AVC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for MPEG-4 Part 2 Video (`VLC_CODEC_MP4V`).
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");

/// 4-byte Annex B start code (`0x00 0x00 0x00 0x01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];
/// 3-byte Annex B start code (`0x00 0x00 0x01`).
pub const ANNEXB_STARTCODE3: [u8; 3] = [0x00, 0x00, 0x01];

/// H.266 / VVC NAL unit types referenced by `PES_RepackVVC`.
pub const H266_NAL_IDR_W_RADL: u8 = 7;
pub const H266_NAL_IDR_N_LP: u8 = 8;
pub const H266_NAL_CRA: u8 = 9;
pub const H266_NAL_GDR: u8 = 10;
pub const H266_NAL_RSV_IRAP_11: u8 = 11;
pub const H266_NAL_OPI: u8 = 12;
pub const H266_NAL_VPS: u8 = 14;
pub const H266_NAL_SPS: u8 = 15;
pub const H266_NAL_PPS: u8 = 16;
pub const H266_NAL_AUD: u8 = 20;

/// HEVC / H.265 NAL unit types referenced by `PES_RepackHEVC`.
pub const HEVC_NAL_VPS: u8 = 32;
pub const HEVC_NAL_SPS: u8 = 33;
pub const HEVC_NAL_PPS: u8 = 34;
pub const HEVC_NAL_AUD: u8 = 35;

/// H.264 / AVC NAL unit types referenced by `PES_RepackH264`.
pub const H264_NAL_SEI: u8 = 6;
pub const H264_NAL_SPS: u8 = 7;
pub const H264_NAL_PPS: u8 = 8;
pub const H264_NAL_AU_DELIMITER: u8 = 9;

/// Extracts the 5-bit H.266 / VVC NAL unit type (`h266_getNALType`).
///
/// Caller must ensure `nal.len() >= 2`.
#[inline]
pub fn h266_get_nal_type(nal: &[u8]) -> u8 {
    nal[1] >> 3
}

/// Extracts the 6-bit HEVC NAL unit type (`hevc_getNALType`).
///
/// Caller must ensure `!nal.is_empty()`.
#[inline]
pub fn hevc_get_nal_type(nal: &[u8]) -> u8 {
    (nal[0] & 0x7e) >> 1
}

/// Extracts the 5-bit H.264 NAL unit type (`h264_getNALType`).
///
/// Caller must ensure `!nal.is_empty()`.
#[inline]
pub fn h264_get_nal_type(nal: &[u8]) -> u8 {
    nal[0] & 0x1f
}

/// Finds the byte offset of the first 3-byte Annex B start code (`0x00 0x00 0x01`)
/// in `data` (`startcode_FindAnnexB`).
pub fn startcode_find_annexb(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == ANNEXB_STARTCODE3)
}

/// Strips a leading Annex B start code (`[0x00...] 0x00 0x00 0x01`) from `data`
/// (`hxxx_strip_AnnexB_startcode`).
pub fn hxxx_strip_annexb_startcode(data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < data.len() && data[idx] <= 1 {
        bitflow = (bitflow << 1) | u32::from(data[idx] == 0);
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(&data[idx..]);
            }
            return None;
        }
    }
    None
}

/// Iterator over Annex B NAL units in a byte buffer (`hxxx_iterator_ctx_t` +
/// `hxxx_annexb_iterate_next`).
#[derive(Debug, Clone)]
pub struct HxxxAnnexBIterator<'a> {
    data: &'a [u8],
    head: usize,
}

impl<'a> HxxxAnnexBIterator<'a> {
    /// Initializes an Annex B NAL iterator over `data` (`hxxx_iterator_init(..., 0)`).
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, head: 0 }
    }

    /// Returns the next `(nal_offset, nal_payload)` pair, where `nal_offset` is
    /// the byte offset of `nal_payload` within the original `data` slice.
    pub fn next_nal(&mut self) -> Option<(usize, &'a [u8])> {
        if self.head >= self.data.len() {
            return None;
        }

        let sc_rel = match startcode_find_annexb(&self.data[self.head..]) {
            Some(pos) => pos,
            None => {
                self.head = self.data.len();
                return None;
            }
        };
        let start = self.head + sc_rel;

        let mut end = if start + 3 < self.data.len() {
            match startcode_find_annexb(&self.data[start + 3..]) {
                Some(rel) => start + 3 + rel,
                None => self.data.len(),
            }
        } else {
            self.data.len()
        };

        // Fix 3-to-4-byte startcode offset and strip any trailing zeros.
        while end > start && self.data[end - 1] == 0 {
            end -= 1;
        }

        self.head = end;
        let nal = hxxx_strip_annexb_startcode(&self.data[start..end])?;
        let nal_offset = end - nal.len();
        Some((nal_offset, nal))
    }
}

/// Prepends `au` followed by `extra` in front of `pes.data` (`AnnexBInject`).
fn annexb_inject(pes: &mut VlcFrame, extra: &[u8], au: &[u8]) {
    if extra.is_empty() && au.is_empty() {
        return;
    }

    let mut new_data = Vec::with_capacity(au.len() + extra.len() + pes.data.len());
    new_data.extend_from_slice(au);
    new_data.extend_from_slice(extra);
    new_data.extend_from_slice(&pes.data);
    pes.data = new_data;
}

/// Repacks an H.266 / VVC Annex B PES packet (`PES_RepackVVC`).
fn pes_repack_vvc(pes: &mut VlcFrame, extra: &[u8]) {
    let mut audata: [u8; 7] = [0x00, 0x00, 0x00, 0x01, 0x00, 0xa1, 0x28];
    let mut i_au = audata.len();
    let mut i_aucurrent: usize = 0;
    let mut au_payload_byte: u8 = 0;
    let mut extra = extra;

    let mut iter = HxxxAnnexBIterator::new(&pes.data);
    while let Some((nal_offset, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        let nal_type = h266_get_nal_type(nal);
        match nal_type {
            H266_NAL_IDR_W_RADL
            | H266_NAL_IDR_N_LP
            | H266_NAL_CRA
            | H266_NAL_GDR
            | H266_NAL_RSV_IRAP_11 => {
                if au_payload_byte == 0 {
                    au_payload_byte = 0x80 | (0x00 << 5) | 0x08;
                }
                break;
            }
            H266_NAL_AUD => {
                i_au = 0;
                i_aucurrent = nal_offset + nal.len();
                if nal.len() >= 3 {
                    au_payload_byte = nal[2];
                }
            }
            H266_NAL_VPS | H266_NAL_PPS | H266_NAL_SPS => {
                extra = &[];
            }
            _ => {
                if nal_type < H266_NAL_OPI {
                    break;
                }
            }
        }
    }

    if au_payload_byte != 0 {
        audata[6] = au_payload_byte;
    }

    if i_aucurrent != 0 && !extra.is_empty() {
        // Strip existing AU for now.
        pes.data.drain(..i_aucurrent);
        i_au = audata.len();
    }

    annexb_inject(pes, extra, &audata[..i_au]);
}

/// Repacks an HEVC / H.265 Annex B PES packet (`PES_RepackHEVC`).
fn pes_repack_hevc(pes: &mut VlcFrame, extra: &[u8]) {
    const AUDATA: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x46, 0x01];
    let mut i_au = AUDATA.len();
    let mut i_aucurrent: usize = 0;
    let mut extra = extra;

    let mut iter = HxxxAnnexBIterator::new(&pes.data);
    while let Some((nal_offset, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        let nal_type = hevc_get_nal_type(nal);
        if nal_type < HEVC_NAL_VPS {
            break;
        }
        match nal_type {
            HEVC_NAL_AUD => {
                i_au = 0;
                i_aucurrent = nal_offset + nal.len();
            }
            HEVC_NAL_VPS | HEVC_NAL_PPS | HEVC_NAL_SPS => {
                extra = &[];
            }
            _ => {}
        }
    }

    if !extra.is_empty() && i_aucurrent != 0 {
        // Strip existing AU for now.
        pes.data.drain(..i_aucurrent);
        i_au = AUDATA.len();
    }

    annexb_inject(pes, extra, &AUDATA[..i_au]);
}

/// Repacks an H.264 / AVC Annex B PES packet (`PES_RepackH264`).
fn pes_repack_h264(pes: &mut VlcFrame, extra: &[u8]) {
    const AUDATA: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x09, 0xf0];
    let mut i_au = AUDATA.len();
    let mut i_aucurrent: usize = 0;
    let mut extra = extra;

    let mut iter = HxxxAnnexBIterator::new(&pes.data);
    while let Some((nal_offset, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        let nal_type = h264_get_nal_type(nal);
        if nal_type < H264_NAL_SEI {
            break;
        }
        match nal_type {
            H264_NAL_AU_DELIMITER => {
                i_au = 0;
                i_aucurrent = nal_offset + nal.len();
            }
            H264_NAL_SPS | H264_NAL_PPS => {
                extra = &[];
            }
            _ => {}
        }
    }

    if !extra.is_empty() && i_aucurrent != 0 {
        // Strip existing AU for now.
        pes.data.drain(..i_aucurrent);
        i_au = AUDATA.len();
    }

    annexb_inject(pes, extra, &AUDATA[..i_au]);
}

/// Repacks an MPEG-4 Part 2 Video Annex B PES packet (`PES_RepackMP4V`).
fn pes_repack_mp4v(pes: &mut VlcFrame, extra: &[u8]) {
    let mut extra = extra;

    let mut iter = HxxxAnnexBIterator::new(&pes.data);
    while let Some((_nal_offset, nal)) = iter.next_nal() {
        if nal.len() < 2 {
            return;
        }
        if nal[0] >= 0x30 {
            // > VOLS
            break;
        }
        if nal[0] >= 0x20 && extra.len() >= 4 && nal[0] == extra[3] {
            // Same VOL
            extra = &[];
        }
    }

    annexb_inject(pes, extra, &[]);
}

/// Performs codec-specific Annex B AUD and extradata injection on `pes` (`PES_Repack`).
///
/// Safety check mirrors upstream `repack.c`: `extra` is only injected if it is
/// at least 4 bytes long and begins with an Annex B start code (`annexb_startcode4`
/// at offset 0 or `annexb_startcode3` at offset 1).
pub fn pes_repack<'a>(
    codec: VlcFourcc,
    extra: &[u8],
    pes: &'a mut VlcFrame,
) -> &'a mut VlcFrame {
    let valid_extra = if extra.len() < 4
        || (extra[..4] != ANNEXB_STARTCODE4 && extra[1..4] != ANNEXB_STARTCODE3)
    {
        &[]
    } else {
        extra
    };

    if codec == VLC_CODEC_VVC {
        pes_repack_vvc(pes, valid_extra);
    } else if codec == VLC_CODEC_HEVC {
        pes_repack_hevc(pes, valid_extra);
    } else if codec == VLC_CODEC_H264 {
        pes_repack_h264(pes, valid_extra);
    } else if codec == VLC_CODEC_MP4V {
        pes_repack_mp4v(pes, valid_extra);
    }

    pes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_h264_repack_prepends_aud_and_extra() {
        let extra = [0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e];
        let payload = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84];
        let mut frame = VlcFrame::new(payload.clone());

        pes_repack(VLC_CODEC_H264, &extra, &mut frame);

        let mut expected = vec![0x00, 0x00, 0x00, 0x01, 0x09, 0xf0];
        expected.extend_from_slice(&extra);
        expected.extend_from_slice(&payload);
        assert_eq!(frame.data, expected);
    }

    #[test]
    fn test_h264_repack_strips_existing_aud_and_avoids_duplicate_sps() {
        let extra = [0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e];

        // Existing AUD followed by IDR: existing AUD is stripped, then AUD + extra prepended.
        let mut frame_with_aud = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x09, 0xf0,
            0x00, 0x00, 0x00, 0x01, 0x65, 0x88,
        ]);
        pes_repack(VLC_CODEC_H264, &extra, &mut frame_with_aud);
        assert_eq!(
            frame_with_aud.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x09, 0xf0,
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e,
                0x00, 0x00, 0x00, 0x01, 0x65, 0x88,
            ]
        );

        // Existing SPS in frame suppresses duplicate extra; only AUD is prepended.
        let mut frame_with_sps = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42,
            0x00, 0x00, 0x00, 0x01, 0x65, 0x88,
        ]);
        pes_repack(VLC_CODEC_H264, &extra, &mut frame_with_sps);
        assert_eq!(
            frame_with_sps.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x09, 0xf0,
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42,
                0x00, 0x00, 0x00, 0x01, 0x65, 0x88,
            ]
        );
    }

    #[test]
    fn test_hevc_repack_aud_and_vps_suppression() {
        let extra = [0x00, 0x00, 0x00, 0x01, 0x40, 0x01, 0x0c];
        // VPS NAL (type 32 => nal[0] = 0x40) suppresses extra.
        let mut frame_with_vps = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x40, 0x01,
            0x00, 0x00, 0x00, 0x01, 0x26, 0x01,
        ]);
        pes_repack(VLC_CODEC_HEVC, &extra, &mut frame_with_vps);
        assert_eq!(
            frame_with_vps.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x46, 0x01,
                0x00, 0x00, 0x00, 0x01, 0x40, 0x01,
                0x00, 0x00, 0x00, 0x01, 0x26, 0x01,
            ]
        );
    }

    #[test]
    fn test_vvc_repack_irap_and_existing_aud() {
        let extra = [0x00, 0x00, 0x00, 0x01, 0x00, 0x78, 0xaa];
        // VVC IDR_W_RADL: type 7 => nal[1] = 7 << 3 = 0x38.
        let mut frame_irap = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x00, 0x38, 0x11]);
        pes_repack(VLC_CODEC_VVC, &extra, &mut frame_irap);
        assert_eq!(
            frame_irap.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x00, 0xa1, 0x88,
                0x00, 0x00, 0x00, 0x01, 0x00, 0x78, 0xaa,
                0x00, 0x00, 0x00, 0x01, 0x00, 0x38, 0x11,
            ]
        );

        // Existing VVC AUD (type 20 => nal[1] = 20 << 3 = 0xa0) with payload byte 0x55.
        let mut frame_aud = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x00, 0xa0, 0x55,
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x22,
        ]);
        pes_repack(VLC_CODEC_VVC, &extra, &mut frame_aud);
        assert_eq!(
            frame_aud.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x00, 0xa1, 0x55,
                0x00, 0x00, 0x00, 0x01, 0x00, 0x78, 0xaa,
                0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x22,
            ]
        );
    }

    #[test]
    fn test_mp4v_repack_and_safety_checks() {
        let extra_annexb4 = [0x00, 0x00, 0x00, 0x01, 0x20, 0x00];

        // Different start code (>= 0x30 VOP) injects extra_annexb4.
        let mut frame_vop = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0xb6, 0x10]);
        pes_repack(VLC_CODEC_MP4V, &extra_annexb4, &mut frame_vop);
        assert_eq!(
            frame_vop.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x20, 0x00,
                0x00, 0x00, 0x00, 0x01, 0xb6, 0x10,
            ]
        );

        // Non-AnnexB4/offset-1-AnnexB3 extra is rejected by the safety check.
        let bad_extra = [0x00, 0x00, 0x01, 0x20, 0x00, 0x84];
        let mut frame_unchanged = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0xb6, 0x10]);
        pes_repack(VLC_CODEC_MP4V, &bad_extra, &mut frame_unchanged);
        assert_eq!(frame_unchanged.data, vec![0x00, 0x00, 0x00, 0x01, 0xb6, 0x10]);

        // Short NAL (< 2 bytes) causes early return without injection.
        let mut short_nal = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x65]);
        pes_repack(VLC_CODEC_H264, &extra_annexb4, &mut short_nal);
        assert_eq!(short_nal.data, vec![0x00, 0x00, 0x00, 0x01, 0x65]);
    }
}
