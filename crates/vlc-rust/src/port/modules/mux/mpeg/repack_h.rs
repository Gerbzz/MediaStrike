//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/repack.h`
//! (with Annex-B PES repacking logic matching `modules/mux/mpeg/repack.c`).
//!
//! Upstream provenance:
//! - File: `modules/mux/mpeg/repack.h`
//! - Copyright (C) 2011, 2021 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides codec-specific Annex-B Access Unit Delimiter (AUD) and decoder
//! configuration (`extra`) injection for MPEG Program/Transport Stream PES
//! multiplexers (`PES_Repack`).

#![allow(dead_code)]

use crate::prelude::*;

/// FourCC for MPEG-4 Part 2 Visual (`VLC_CODEC_MP4V`, `'mp4v'`).
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");

/// FourCC for H.264 / AVC (`VLC_CODEC_H264`, `'h264'`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

/// FourCC for H.265 / HEVC (`VLC_CODEC_HEVC`, `'hevc'`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// FourCC for H.266 / VVC (`VLC_CODEC_VVC`, `'h266'`).
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");

/// 4-byte Annex-B start code prefix (`0x00 0x00 0x00 0x01`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// 3-byte Annex-B start code prefix (`0x00 0x00 0x01`).
pub const ANNEXB_STARTCODE3: [u8; 3] = [0x00, 0x00, 0x01];

/// Default H.264 Access Unit Delimiter (AUD) Annex-B NAL unit (`primary_pic_type = 7`).
pub const H264_DEFAULT_AUD: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x09, 0xf0];

/// Default HEVC Access Unit Delimiter (AUD) Annex-B NAL unit (`pic_type = 0`).
pub const HEVC_DEFAULT_AUD: [u8; 6] = [0x00, 0x00, 0x00, 0x01, 0x46, 0x01];

/// Default VVC Access Unit Delimiter (AUD) Annex-B NAL unit template.
pub const VVC_DEFAULT_AUD: [u8; 7] = [0x00, 0x00, 0x00, 0x01, 0x00, 0xa1, 0x28];

// H.264 / AVC NAL unit types (`modules/packetizer/h264_nal.h`).
const H264_NAL_SEI: u8 = 6;
const H264_NAL_SPS: u8 = 7;
const H264_NAL_PPS: u8 = 8;
const H264_NAL_AU_DELIMITER: u8 = 9;

// H.265 / HEVC NAL unit types (`modules/packetizer/hevc_nal.h`).
const HEVC_NAL_VPS: u8 = 32;
const HEVC_NAL_SPS: u8 = 33;
const HEVC_NAL_PPS: u8 = 34;
const HEVC_NAL_AUD: u8 = 35;

// H.266 / VVC NAL unit types (`modules/packetizer/h266_nal.h`).
const H266_NAL_IDR_W_RADL: u8 = 7;
const H266_NAL_IDR_N_LP: u8 = 8;
const H266_NAL_CRA: u8 = 9;
const H266_NAL_GDR: u8 = 10;
const H266_NAL_RSV_IRAP_11: u8 = 11;
const H266_NAL_OPI: u8 = 12;
const H266_NAL_VPS: u8 = 14;
const H266_NAL_SPS: u8 = 15;
const H266_NAL_PPS: u8 = 16;
const H266_NAL_AUD: u8 = 20;

/// Supported Annex-B video codecs handled by [`pes_repack`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AnnexBCodec {
    /// H.266 / VVC (`'h266'`).
    Vvc,
    /// H.265 / HEVC (`'hevc'`).
    Hevc,
    /// H.264 / AVC (`'h264'`).
    H264,
    /// MPEG-4 Part 2 Visual (`'mp4v'`).
    Mp4v,
    /// Any other codec passed through unchanged.
    Other(VlcFourcc),
}

impl AnnexBCodec {
    /// Classifies a [`VlcFourcc`] into an [`AnnexBCodec`].
    pub const fn from_fourcc(codec: VlcFourcc) -> Self {
        match codec.0 {
            x if x == VLC_CODEC_VVC.0 => Self::Vvc,
            x if x == VLC_CODEC_HEVC.0 => Self::Hevc,
            x if x == VLC_CODEC_H264.0 => Self::H264,
            x if x == VLC_CODEC_MP4V.0 => Self::Mp4v,
            _ => Self::Other(codec),
        }
    }

    /// Returns the underlying [`VlcFourcc`].
    pub const fn to_fourcc(self) -> VlcFourcc {
        match self {
            Self::Vvc => VLC_CODEC_VVC,
            Self::Hevc => VLC_CODEC_HEVC,
            Self::H264 => VLC_CODEC_H264,
            Self::Mp4v => VLC_CODEC_MP4V,
            Self::Other(fourcc) => fourcc,
        }
    }
}

/// Trait contract mirroring the `PES_Repack` API declared in `modules/mux/mpeg/repack.h`.
pub trait PesRepacker {
    /// Repacks a PES payload [`VlcFrame`] in place for Annex-B multiplexing by
    /// inspecting existing NAL units and prepending an Access Unit Delimiter
    /// and/or out-of-band `extra` parameter sets when absent.
    fn repack(&self, codec: VlcFourcc, extra: &[u8], pes: &mut VlcFrame) -> VlcResult<()>;
}

/// Default pure-Rust Annex-B PES repacker implementing `PES_Repack`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct AnnexBPesRepacker;

impl PesRepacker for AnnexBPesRepacker {
    fn repack(&self, codec: VlcFourcc, extra: &[u8], pes: &mut VlcFrame) -> VlcResult<()> {
        pes_repack(codec, extra, pes)
    }
}

/// Returns `true` if `extra` begins with a valid 3-byte or 4-byte Annex-B start code.
pub fn is_valid_annexb_extra(extra: &[u8]) -> bool {
    extra.len() >= 4
        && (extra[..4] == ANNEXB_STARTCODE4
            || extra[..3] == ANNEXB_STARTCODE3
            || extra[1..4] == ANNEXB_STARTCODE3)
}

/// Extracts the 5-bit H.266/VVC NAL unit type (`h266_getNALType`).
#[inline]
pub const fn h266_nal_type(nal_header: [u8; 2]) -> u8 {
    nal_header[1] >> 3
}

/// Extracts the 6-bit H.265/HEVC NAL unit type (`hevc_getNALType`).
#[inline]
pub const fn hevc_nal_type(nal_header: [u8; 2]) -> u8 {
    (nal_header[0] & 0x7e) >> 1
}

/// Extracts the 5-bit H.264/AVC NAL unit type (`p_nal[0] & 0x1f`).
#[inline]
pub const fn h264_nal_type(nal_header_byte0: u8) -> u8 {
    nal_header_byte0 & 0x1f
}

/// A single NAL unit yielded by [`AnnexBIterator`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct AnnexBNal<'a> {
    /// NAL payload slice (with start code and trailing zero padding stripped).
    payload: &'a [u8],
    /// Byte offset immediately after this NAL payload inside the original buffer.
    end_offset: usize,
}

/// Safe Annex-B NAL unit iterator matching `hxxx_annexb_iterate_next`.
struct AnnexBIterator<'a> {
    buf: &'a [u8],
    cursor: usize,
}

impl<'a> AnnexBIterator<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, cursor: 0 }
    }

    /// Finds the byte index of the next `[0x00, 0x00, 0x01]` sequence in `buf[from..]`.
    fn find_startcode(&self, from: usize) -> Option<usize> {
        if from + 3 > self.buf.len() {
            return None;
        }
        self.buf[from..]
            .windows(3)
            .position(|w| w == ANNEXB_STARTCODE3)
            .map(|rel| from + rel)
    }
}

impl<'a> Iterator for AnnexBIterator<'a> {
    type Item = AnnexBNal<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.find_startcode(self.cursor)?;

        // Match `startcode_FindAnnexB(p_head + 3, p_tail)` to locate the next start code.
        let mut end = self.find_startcode(start + 3).unwrap_or(self.buf.len());

        // Strip trailing zero bytes belonging to the next 4-byte start code or padding.
        while end > start && self.buf[end - 1] == 0 {
            end -= 1;
        }

        self.cursor = end;

        // Strip any `[0x00]* 0x00 0x00 0x01` Annex-B start code (`hxxx_strip_AnnexB_startcode`).
        let mut pos = start;
        let mut bitflow: u32 = 0;
        while pos < end && self.buf[pos] <= 1 {
            let b = self.buf[pos];
            bitflow = (bitflow << 1) | u32::from(b == 0);
            pos += 1;
            if (bitflow & 0x01) == 0 {
                if (bitflow & 0x06) == 0x06 {
                    return Some(AnnexBNal {
                        payload: &self.buf[pos..end],
                        end_offset: end,
                    });
                }
                return None;
            }
        }
        None
    }
}

/// Prepends `au` and `extra` to `pes.data` (`AnnexBInject`), optionally stripping
/// `strip_prefix_len` bytes from the front of the existing buffer first.
fn annexb_inject(pes: &mut VlcFrame, strip_prefix_len: usize, extra: &[u8], au: &[u8]) {
    if strip_prefix_len == 0 && extra.is_empty() && au.is_empty() {
        return;
    }

    let remaining = &pes.data[strip_prefix_len..];
    let mut rebuilt = Vec::with_capacity(au.len() + extra.len() + remaining.len());
    rebuilt.extend_from_slice(au);
    rebuilt.extend_from_slice(extra);
    rebuilt.extend_from_slice(remaining);
    pes.data = rebuilt;
}

fn pes_repack_vvc(pes: &mut VlcFrame, mut extra: &[u8]) {
    let mut audata = VVC_DEFAULT_AUD;
    let mut inject_au = true;
    let mut au_current_end: usize = 0;
    let mut au_payload_byte: u8 = 0;

    for nal in AnnexBIterator::new(&pes.data) {
        if nal.payload.len() < 2 {
            return;
        }
        let nal_type = h266_nal_type([nal.payload[0], nal.payload[1]]);
        match nal_type {
            H266_NAL_IDR_W_RADL
            | H266_NAL_IDR_N_LP
            | H266_NAL_CRA
            | H266_NAL_GDR
            | H266_NAL_RSV_IRAP_11 => {
                if au_payload_byte == 0 {
                    au_payload_byte = 0x80 | 0x08;
                }
                break;
            }
            H266_NAL_AUD => {
                inject_au = false;
                au_current_end = nal.end_offset;
                if nal.payload.len() >= 3 {
                    au_payload_byte = nal.payload[2];
                }
            }
            H266_NAL_VPS | H266_NAL_PPS | H266_NAL_SPS => {
                extra = &[];
            }
            _ if nal_type < H266_NAL_OPI => {
                break;
            }
            _ => {}
        }
    }

    if au_payload_byte != 0 {
        audata[6] = au_payload_byte;
    }

    let mut strip_len = 0;
    if au_current_end > 0 && !extra.is_empty() {
        // Strip existing AUD so the freshly generated AUD precedes `extra`.
        strip_len = au_current_end;
        inject_au = true;
    }

    let au_slice: &[u8] = if inject_au { &audata } else { &[] };
    annexb_inject(pes, strip_len, extra, au_slice);
}

fn pes_repack_hevc(pes: &mut VlcFrame, mut extra: &[u8]) {
    let mut inject_au = true;
    let mut au_current_end: usize = 0;

    for nal in AnnexBIterator::new(&pes.data) {
        if nal.payload.len() < 2 {
            return;
        }
        let nal_type = hevc_nal_type([nal.payload[0], nal.payload[1]]);
        if nal_type < HEVC_NAL_VPS {
            break;
        }
        match nal_type {
            HEVC_NAL_AUD => {
                inject_au = false;
                au_current_end = nal.end_offset;
            }
            HEVC_NAL_VPS | HEVC_NAL_PPS | HEVC_NAL_SPS => {
                extra = &[];
            }
            _ => {}
        }
    }

    let mut strip_len = 0;
    if !extra.is_empty() && au_current_end > 0 {
        strip_len = au_current_end;
        inject_au = true;
    }

    let au_slice: &[u8] = if inject_au { &HEVC_DEFAULT_AUD } else { &[] };
    annexb_inject(pes, strip_len, extra, au_slice);
}

fn pes_repack_h264(pes: &mut VlcFrame, mut extra: &[u8]) {
    let mut inject_au = true;
    let mut au_current_end: usize = 0;

    for nal in AnnexBIterator::new(&pes.data) {
        if nal.payload.len() < 2 {
            return;
        }
        let nal_type = h264_nal_type(nal.payload[0]);
        if nal_type < H264_NAL_SEI {
            break;
        }
        match nal_type {
            H264_NAL_AU_DELIMITER => {
                inject_au = false;
                au_current_end = nal.end_offset;
            }
            H264_NAL_SPS | H264_NAL_PPS => {
                extra = &[];
            }
            _ => {}
        }
    }

    let mut strip_len = 0;
    if !extra.is_empty() && au_current_end > 0 {
        strip_len = au_current_end;
        inject_au = true;
    }

    let au_slice: &[u8] = if inject_au { &H264_DEFAULT_AUD } else { &[] };
    annexb_inject(pes, strip_len, extra, au_slice);
}

fn pes_repack_mp4v(pes: &mut VlcFrame, mut extra: &[u8]) {
    for nal in AnnexBIterator::new(&pes.data) {
        if nal.payload.len() < 2 {
            return;
        }
        if nal.payload[0] >= 0x30 {
            break;
        }
        if nal.payload[0] >= 0x20 && extra.get(3) == Some(&nal.payload[0]) {
            extra = &[];
        }
    }

    annexb_inject(pes, 0, extra, &[]);
}

/// Formats an Annex-B PES access unit for MPEG multiplexers (`PES_Repack`).
///
/// Validates `extra` as an Annex-B byte stream (requiring at least 4 bytes and a
/// leading 3- or 4-byte Annex-B start code), then dispatches by `codec` (`'h266'`,
/// `'hevc'`, `'h264'`, `'mp4v'`) to ensure an Access Unit Delimiter and
/// parameter sets (`extra`) are placed in canonical Annex-B order at the front
/// of `pes.data`. Unsupported codecs are returned unmodified.
pub fn pes_repack(codec: VlcFourcc, extra: &[u8], pes: &mut VlcFrame) -> VlcResult<()> {
    let valid_extra = if is_valid_annexb_extra(extra) {
        extra
    } else {
        &[]
    };

    match AnnexBCodec::from_fourcc(codec) {
        AnnexBCodec::Vvc => pes_repack_vvc(pes, valid_extra),
        AnnexBCodec::Hevc => pes_repack_hevc(pes, valid_extra),
        AnnexBCodec::H264 => pes_repack_h264(pes, valid_extra),
        AnnexBCodec::Mp4v => pes_repack_mp4v(pes, valid_extra),
        AnnexBCodec::Other(_) => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn h264_repack_prepends_aud_and_extra_when_absent() {
        // IDR slice NAL (type 5): 00 00 00 01 65 88
        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88]);
        let sps_pps = [0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e];

        pes_repack(VLC_CODEC_H264, &sps_pps, &mut frame).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&H264_DEFAULT_AUD);
        expected.extend_from_slice(&sps_pps);
        expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x65, 0x88]);
        assert_eq!(frame.data, expected);
    }

    #[test]
    fn h264_repack_replaces_existing_aud_when_extra_injected() {
        // Existing AUD followed by IDR slice (no inline SPS/PPS).
        let mut frame = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x09, 0x10, // existing AUD
            0x00, 0x00, 0x00, 0x01, 0x65, 0x88, // IDR slice
        ]);
        let sps = [0x00, 0x00, 0x01, 0x67, 0x42, 0x00];

        pes_repack(VLC_CODEC_H264, &sps, &mut frame).unwrap();

        let mut expected = Vec::new();
        expected.extend_from_slice(&H264_DEFAULT_AUD);
        expected.extend_from_slice(&sps);
        expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x65, 0x88]);
        assert_eq!(frame.data, expected);
    }

    #[test]
    fn hevc_repack_skips_extra_when_vps_already_present() {
        // Existing AUD + VPS + IDR slice: should neither duplicate AUD nor inject extra.
        let original = vec![
            0x00, 0x00, 0x00, 0x01, 0x46, 0x01, // HEVC AUD (type 35)
            0x00, 0x00, 0x00, 0x01, 0x40, 0x01, // HEVC VPS (type 32)
            0x00, 0x00, 0x00, 0x01, 0x26, 0x01, // HEVC IDR (type 19)
        ];
        let mut frame = VlcFrame::new(original.clone());
        let extra = [0x00, 0x00, 0x00, 0x01, 0x40, 0x01];

        pes_repack(VLC_CODEC_HEVC, &extra, &mut frame).unwrap();
        assert_eq!(frame.data, original);
    }

    #[test]
    fn vvc_repack_sets_irap_aud_payload_and_ignores_invalid_extra() {
        // VVC IDR_W_RADL NAL: byte0=0x00, byte1=(7<<3)|1 = 0x39
        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x00, 0x39, 0xaa]);
        // Non-Annex-B extra (< 4 bytes or wrong start code) must be ignored.
        pes_repack(VLC_CODEC_VVC, &[0xde, 0xad, 0xbe, 0xef], &mut frame).unwrap();

        let mut expected_aud = VVC_DEFAULT_AUD;
        expected_aud[6] = 0x88;
        let mut expected = expected_aud.to_vec();
        expected.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x00, 0x39, 0xaa]);
        assert_eq!(frame.data, expected);
    }

    #[test]
    fn mp4v_and_unknown_codecs_behave_faithfully() {
        let mut mp4v = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xb6, 0x10]); // VOP (0xb6 >= 0x30)
        let vol_extra = [0x00, 0x00, 0x01, 0x20, 0x00, 0x84];
        pes_repack(VLC_CODEC_MP4V, &vol_extra, &mut mp4v).unwrap();
        assert_eq!(
            mp4v.data,
            vec![0x00, 0x00, 0x01, 0x20, 0x00, 0x84, 0x00, 0x00, 0x01, 0xb6, 0x10]
        );

        let unknown = VlcFourcc::from_bytes(*b"mp4a");
        let raw = vec![0xff, 0xf1, 0x50, 0x80];
        let mut audio = VlcFrame::new(raw.clone());
        AnnexBPesRepacker.repack(unknown, &vol_extra, &mut audio).unwrap();
        assert_eq!(audio.data, raw);
    }
}
