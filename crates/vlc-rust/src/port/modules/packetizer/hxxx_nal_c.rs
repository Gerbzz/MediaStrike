//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_nal.c`.
//!
//! Copyright © 2015 VideoLAN Authors (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Converts Annex B byte-stream NAL units (3-byte `00 00 01` or 4-byte
//! `00 00 00 01` startcodes) into length-prefixed xVC (AVC/HEVC) format
//! with 1-, 2-, or 4-byte big-endian NAL size prefixes.

use crate::prelude::*;

/// Recorded Annex B startcode location and cumulative buffer offset delta
/// (`struct nalmoves_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NalMove {
    /// Byte offset of the start of the Annex B startcode in the input buffer.
    pub pos: usize,
    /// Annex B startcode length in bytes (`3` or `4`).
    pub prefix: u8,
    /// Cumulative byte-offset delta after replacing startcodes up to this NAL
    /// with `nal_length_size`-byte prefixes.
    pub move_offset: isize,
}

/// Returns `true` if `frame` can accommodate `prebody` prepended bytes and
/// `body` payload bytes within its current buffer capacity without
/// reallocation (`block_WillRealloc`).
pub fn block_will_realloc(frame: &VlcFrame, prebody: isize, body: usize) -> bool {
    if prebody <= 0 && body <= prebody.unsigned_abs() {
        false
    } else if prebody < 0 {
        (body - prebody.unsigned_abs()) <= frame.data.capacity()
    } else {
        body.checked_add(prebody as usize)
            .is_some_and(|total| total <= frame.data.capacity())
    }
}

/// Writes a big-endian NAL unit length prefix of `nal_length_size` bytes
/// (`1`, `2`, or `4`) into `dest` (`hxxx_WritePrefix`).
pub fn hxxx_write_prefix(nal_length_size: u8, dest: &mut [u8], payload_len: u32) -> VlcResult<()> {
    match nal_length_size {
        4 => {
            if dest.len() < 4 {
                return Err(VlcError::InvalidArg(
                    "destination slice too small for 4-byte NAL length prefix".into(),
                ));
            }
            dest[..4].copy_from_slice(&payload_len.to_be_bytes());
        }
        2 => {
            if dest.len() < 2 {
                return Err(VlcError::InvalidArg(
                    "destination slice too small for 2-byte NAL length prefix".into(),
                ));
            }
            dest[..2].copy_from_slice(&(payload_len as u16).to_be_bytes());
        }
        1 => {
            if dest.is_empty() {
                return Err(VlcError::InvalidArg(
                    "destination slice too small for 1-byte NAL length prefix".into(),
                ));
            }
            dest[0] = payload_len as u8;
        }
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "invalid NAL length size {nal_length_size}: expected 1, 2, or 4"
            )));
        }
    }
    Ok(())
}

/// Scans `data` for all Annex B 3-byte (`00 00 01`) and 4-byte (`00 00 00 01`)
/// startcodes and computes cumulative move offsets for `nal_length_size`.
fn scan_annexb_nals(data: &[u8], nal_length_size: u8) -> VlcResult<Vec<NalMove>> {
    if !matches!(nal_length_size, 1 | 2 | 4) {
        return Err(VlcError::InvalidArg(format!(
            "invalid NAL length size {nal_length_size}: expected 1, 2, or 4"
        )));
    }
    if data.is_empty() || data[0] != 0 {
        return Err(VlcError::InvalidArg(
            "Annex B buffer must be non-empty and start with 0x00".into(),
        ));
    }

    let mut list = Vec::with_capacity(16);
    let mut bitflow: u32 = 0;
    let mut move_offset: isize = 0;

    for (idx, &byte) in data.iter().enumerate() {
        bitflow <<= 1;
        if byte == 0 {
            bitflow |= 1;
        } else if byte == 0x01 && (bitflow & 0x06) == 0x06 {
            let (pos, prefix) = if (bitflow & 0x08) != 0 {
                (idx - 3, 4u8)
            } else {
                (idx - 2, 3u8)
            };
            move_offset += (nal_length_size as isize) - (prefix as isize);
            list.push(NalMove {
                pos,
                prefix,
                move_offset,
            });
        }
    }

    if list.is_empty() {
        return Err(VlcError::InvalidArg(
            "no Annex B startcode found in buffer".into(),
        ));
    }

    Ok(list)
}

/// Converts an Annex B `VlcFrame` into a length-prefixed xVC (AVC/HEVC)
/// `VlcFrame` (`hxxx_AnnexB_to_xVC`), preserving frame timestamps and metadata.
pub fn hxxx_annexb_to_xvc(mut frame: VlcFrame, nal_length_size: u8) -> VlcResult<VlcFrame> {
    let list = scan_annexb_nals(&frame.data, nal_length_size)?;
    let total_move = list[list.len() - 1].move_offset;
    let len_size = nal_length_size as usize;

    // Optimization for 1-NAL block when it fits in the existing buffer capacity.
    if list.len() == 1
        && list[0].pos == 0
        && block_will_realloc(&frame, total_move, frame.data.len())
    {
        let prefix = list[0].prefix as usize;
        let old_len = frame.data.len();
        let payload_len = old_len - prefix;
        let payload_u32 = u32::try_from(payload_len).map_err(|_| {
            VlcError::InvalidArg("NAL payload length exceeds u32::MAX".into())
        })?;
        let new_len = len_size + payload_len;
        if new_len > old_len {
            frame.data.resize(new_len, 0);
            frame.data.copy_within(prefix..old_len, len_size);
        } else if new_len < old_len {
            frame.data.copy_within(prefix..old_len, len_size);
            frame.data.truncate(new_len);
        }
        hxxx_write_prefix(nal_length_size, &mut frame.data[..len_size], payload_u32)?;
        return Ok(frame);
    }

    let dest_len = frame
        .data
        .len()
        .checked_add_signed(total_move)
        .ok_or_else(|| VlcError::InvalidArg("xVC output size overflow".into()))?;

    if total_move == 0 && nal_length_size == 4 {
        // Every startcode is already 4 bytes: overwrite prefixes in place.
        let mut source_end = frame.data.len();
        for item in list.iter().rev() {
            let prefix = item.prefix as usize;
            let payload_start = item.pos + prefix;
            let payload_len = source_end - payload_start;
            let payload_u32 = u32::try_from(payload_len).map_err(|_| {
                VlcError::InvalidArg("NAL payload length exceeds u32::MAX".into())
            })?;
            hxxx_write_prefix(
                nal_length_size,
                &mut frame.data[payload_start - len_size..payload_start],
                payload_u32,
            )?;
            source_end = item.pos;
        }
        return Ok(frame);
    }

    let mut dest = vec![0u8; dest_len];
    if list[0].pos > 0 {
        dest[..list[0].pos].copy_from_slice(&frame.data[..list[0].pos]);
    }

    let mut source_end = frame.data.len();
    for item in list.iter().rev() {
        let prefix = item.prefix as usize;
        let payload_start = item.pos + prefix;
        let payload_len = source_end - payload_start;
        let payload_u32 = u32::try_from(payload_len).map_err(|_| {
            VlcError::InvalidArg("NAL payload length exceeds u32::MAX".into())
        })?;
        let offset = payload_start
            .checked_add_signed(item.move_offset)
            .ok_or_else(|| VlcError::InvalidArg("xVC write offset underflow/overflow".into()))?;
        dest[offset..offset + payload_len]
            .copy_from_slice(&frame.data[payload_start..source_end]);
        hxxx_write_prefix(
            nal_length_size,
            &mut dest[offset - len_size..offset],
            payload_u32,
        )?;
        source_end = item.pos;
    }

    frame.data = dest;
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_single_3byte_startcode_to_4byte_xvc_preserving_metadata() {
        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1E]);
        frame.pts = vlc_tick_from_ms(40);
        frame.dts = vlc_tick_from_ms(20);
        frame.flags = 0x0002;
        frame.data.reserve(16);

        let out = hxxx_annexb_to_xvc(frame, 4).expect("single 3-byte NAL converts");
        assert_eq!(out.data, vec![0x00, 0x00, 0x00, 0x04, 0x67, 0x42, 0x00, 0x1E]);
        assert_eq!(out.pts, vlc_tick_from_ms(40));
        assert_eq!(out.dts, vlc_tick_from_ms(20));
        assert_eq!(out.flags, 0x0002);
    }

    #[test]
    fn converts_multiple_mixed_startcodes_with_4_2_and_1_byte_prefixes() {
        let annexb = vec![
            0x00, 0x00, 0x01, 0xAA, 0xBB, // NAL 0: 3-byte startcode, 2-byte payload
            0x00, 0x00, 0x00, 0x01, 0xCC, 0xDD, 0xEE, // NAL 1: 4-byte startcode, 3-byte payload
        ];

        let out4 = hxxx_annexb_to_xvc(VlcFrame::new(annexb.clone()), 4).unwrap();
        assert_eq!(
            out4.data,
            vec![
                0x00, 0x00, 0x00, 0x02, 0xAA, 0xBB, //
                0x00, 0x00, 0x00, 0x03, 0xCC, 0xDD, 0xEE,
            ]
        );

        let out2 = hxxx_annexb_to_xvc(VlcFrame::new(annexb.clone()), 2).unwrap();
        assert_eq!(
            out2.data,
            vec![
                0x00, 0x02, 0xAA, 0xBB, //
                0x00, 0x03, 0xCC, 0xDD, 0xEE,
            ]
        );

        let out1 = hxxx_annexb_to_xvc(VlcFrame::new(annexb), 1).unwrap();
        assert_eq!(
            out1.data,
            vec![
                0x02, 0xAA, 0xBB, //
                0x03, 0xCC, 0xDD, 0xEE,
            ]
        );
    }

    #[test]
    fn converts_in_place_when_all_startcodes_are_4_bytes() {
        let annexb = vec![
            0x00, 0x00, 0x00, 0x01, 0x65, 0x88, //
            0x00, 0x00, 0x00, 0x01, 0x41,
        ];
        let out = hxxx_annexb_to_xvc(VlcFrame::new(annexb), 4).unwrap();
        assert_eq!(
            out.data,
            vec![
                0x00, 0x00, 0x00, 0x02, 0x65, 0x88, //
                0x00, 0x00, 0x00, 0x01, 0x41,
            ]
        );
    }

    #[test]
    fn rejects_invalid_inputs_and_length_sizes() {
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![]), 4).is_err());
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![0x01, 0x00, 0x00, 0x01]), 4).is_err());
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![0x00, 0x00, 0x02, 0x65]), 4).is_err());
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]), 3).is_err());
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]), 0).is_err());
    }

    #[test]
    fn block_will_realloc_matches_vlc_semantics() {
        let mut frame = VlcFrame::new(Vec::with_capacity(16));
        frame.data.extend_from_slice(&[0u8; 10]);

        assert!(!block_will_realloc(&frame, 0, 0));
        assert!(!block_will_realloc(&frame, -2, 2));
        assert!(block_will_realloc(&frame, -2, 10));
        assert!(block_will_realloc(&frame, 1, 15));
        assert!(!block_will_realloc(&frame, 1, 16));
    }
}
