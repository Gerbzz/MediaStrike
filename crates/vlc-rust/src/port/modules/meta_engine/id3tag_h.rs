//! ID3v2 Tag Parsing Helper (`modules/meta_engine/ID3Tag.h`).
//!
//! Pure-Rust port of `videolan/vlc` `modules/meta_engine/ID3Tag.h`.
//!
//! # License / Provenance
//! Copyright (C) 2016 VLC authors and VideoLAN.
//! Ported from `videolan/vlc` under the GNU Lesser General Public License
//! version 2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Size in bytes of an ID3v2 header or footer.
pub const ID3_TAG_HEADER_SIZE: usize = 10;

/// Size in bytes of an ID3v2.3 / ID3v2.4 frame header.
pub const ID3_FRAME_HEADER_SIZE: usize = 10;

/// ID3v2 header flag indicating the presence of an extended header.
pub const ID3_FLAG_EXTENDED_HEADER: u8 = 0x40;

/// Reads a 32-bit ID3 size field from `buffer`.
///
/// Mirrors `ID3TAG_ReadSize` in `modules/meta_engine/ID3Tag.h`:
/// - When `syncsafe` is `false`, reads a standard big-endian 32-bit integer (`GetDWBE`).
/// - When `syncsafe` is `true`, reads a 28-bit synchsafe integer (7 bits per byte).
pub const fn id3tag_read_size(buffer: &[u8; 4], syncsafe: bool) -> u32 {
    if !syncsafe {
        return u32::from_be_bytes(*buffer);
    }
    ((buffer[3] as u32) & 0x7F)
        | (((buffer[2] as u32) & 0x7F) << 7)
        | (((buffer[1] as u32) & 0x7F) << 14)
        | (((buffer[0] as u32) & 0x7F) << 21)
}

/// Checks whether `buffer` starts with a valid ID3v2 header (`"ID3"`) or footer (`"3DI"`).
///
/// Mirrors `ID3TAG_IsTag` in `modules/meta_engine/ID3Tag.h`.
pub fn id3tag_is_tag(buffer: &[u8], footer: bool) -> bool {
    if buffer.len() < ID3_TAG_HEADER_SIZE {
        return false;
    }
    let magic = if footer { b"3DI" } else { b"ID3" };
    if &buffer[..3] != magic {
        return false;
    }
    if buffer[3] >= 0xFF || buffer[4] >= 0xFF {
        return false;
    }
    let raw_size = u32::from_be_bytes([buffer[6], buffer[7], buffer[8], buffer[9]]);
    (raw_size & 0x8080_8080) == 0
}

/// Parses an ID3v2 tag from `peek` and invokes `callback` for each non-empty frame.
///
/// Mirrors `ID3TAG_Parse` in `modules/meta_engine/ID3Tag.h`:
/// - Validates the 10-byte ID3v2 header and checks that the full tag payload fits in `peek`.
/// - Accounts for an optional 10-byte ID3v2.4 footer (`"3DI"`) in the returned total size.
/// - Skips an ID3v2.3 or ID3v2.4 extended header when flag `0x40` is set.
/// - Iterates over frames and calls `callback(tag_fourcc, payload)` for each frame with
///   non-zero size. Returning `Err(_)` from `callback` stops iteration early (matching
///   returning non-`VLC_SUCCESS` in C).
///
/// Returns the total byte size of the ID3v2 tag (header + payload + optional footer),
/// or `0` if `peek` does not contain a complete, valid ID3v2 tag.
pub fn id3tag_parse<F>(peek: &[u8], mut callback: F) -> usize
where
    F: FnMut(VlcFourcc, &[u8]) -> VlcResult<()>,
{
    if !id3tag_is_tag(peek, false) {
        return 0;
    }

    let id3_size_u32 = id3tag_read_size(&[peek[6], peek[7], peek[8], peek[9]], true);
    let Ok(id3_size) = usize::try_from(id3_size_u32) else {
        return 0;
    };

    if id3_size > peek.len() - ID3_TAG_HEADER_SIZE {
        return 0;
    }

    let Some(mut total_size) = id3_size.checked_add(ID3_TAG_HEADER_SIZE) else {
        return 0;
    };

    // Count footer if any
    if peek.len() > total_size && id3tag_is_tag(&peek[total_size..], true) {
        total_size += ID3_TAG_HEADER_SIZE;
    }

    let id3_major = peek[3];
    let id3_flags = peek[5];
    let mut frames = &peek[ID3_TAG_HEADER_SIZE..ID3_TAG_HEADER_SIZE + id3_size];

    if (id3_major == 3 || id3_major == 4) && (id3_flags & ID3_FLAG_EXTENDED_HEADER) != 0 {
        if frames.len() < 6 {
            return 0;
        }
        let exthdr_u32 = id3tag_read_size(&[frames[0], frames[1], frames[2], frames[3]], true);
        let Ok(mut exthdr) = usize::try_from(exthdr_u32) else {
            return 0;
        };
        if id3_major == 3 {
            // 6 or 10 bytes not including size storage
            if exthdr != 6 && exthdr != 10 {
                return 0;
            }
            exthdr += 4;
        }
        if frames.len() < exthdr {
            return 0;
        }
        frames = &frames[exthdr..];
    }

    // Tags
    while frames.len() > ID3_FRAME_HEADER_SIZE {
        let tag_name = VlcFourcc::from_bytes([frames[0], frames[1], frames[2], frames[3]]);
        let frame_size_u32 =
            id3tag_read_size(&[frames[4], frames[5], frames[6], frames[7]], id3_major != 3);
        let Ok(frame_size) = usize::try_from(frame_size_u32) else {
            break;
        };
        if frame_size > frames.len() - ID3_FRAME_HEADER_SIZE {
            break;
        }

        if frame_size != 0 {
            let payload = &frames[ID3_FRAME_HEADER_SIZE..ID3_FRAME_HEADER_SIZE + frame_size];
            if callback(tag_name, payload).is_err() {
                break;
            }
        }

        frames = &frames[ID3_FRAME_HEADER_SIZE + frame_size..];
    }

    total_size
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_syncsafe(val: u32) -> [u8; 4] {
        [
            ((val >> 21) & 0x7F) as u8,
            ((val >> 14) & 0x7F) as u8,
            ((val >> 7) & 0x7F) as u8,
            (val & 0x7F) as u8,
        ]
    }

    #[test]
    fn read_size_syncsafe_and_big_endian() {
        assert_eq!(id3tag_read_size(&[0x00, 0x00, 0x02, 0x01], true), 257);
        assert_eq!(id3tag_read_size(&[0x7F, 0x7F, 0x7F, 0x7F], true), 0x0FFF_FFFF);
        assert_eq!(id3tag_read_size(&[0x00, 0x01, 0x02, 0x03], false), 0x0001_0203);
        // Syncsafe masks out MSB of each byte just like C's & 0x7F
        assert_eq!(id3tag_read_size(&[0x80, 0x80, 0x81, 0x81], true), 129);
    }

    #[test]
    fn is_tag_header_and_footer_validation() {
        let valid_hdr = [b'I', b'D', b'3', 4, 0, 0, 0, 0, 0, 10];
        assert!(id3tag_is_tag(&valid_hdr, false));
        assert!(!id3tag_is_tag(&valid_hdr, true));

        let valid_ftr = [b'3', b'D', b'I', 4, 0, 0x10, 0, 0, 0, 10];
        assert!(id3tag_is_tag(&valid_ftr, true));
        assert!(!id3tag_is_tag(&valid_ftr, false));

        // Too short
        assert!(!id3tag_is_tag(&valid_hdr[..9], false));
        // Invalid version 0xFF
        let mut bad_ver = valid_hdr;
        bad_ver[3] = 0xFF;
        assert!(!id3tag_is_tag(&bad_ver, false));
        bad_ver[3] = 4;
        bad_ver[4] = 0xFF;
        assert!(!id3tag_is_tag(&bad_ver, false));
        // High bit set in size field
        let mut bad_size = valid_hdr;
        bad_size[7] = 0x80;
        assert!(!id3tag_is_tag(&bad_size, false));
    }

    #[test]
    fn parse_v24_frames_with_footer_and_early_stop() {
        let mut buf = Vec::new();
        // Frame 1: TIT2 ("Hello") -> 10 + 5 = 15 bytes
        buf.extend_from_slice(b"TIT2");
        buf.extend_from_slice(&encode_syncsafe(5));
        buf.extend_from_slice(&[0, 0]);
        buf.extend_from_slice(b"Hello");
        // Frame 2: TPE1 ("World!") -> 10 + 6 = 16 bytes
        buf.extend_from_slice(b"TPE1");
        buf.extend_from_slice(&encode_syncsafe(6));
        buf.extend_from_slice(&[0, 0]);
        buf.extend_from_slice(b"World!");

        let payload_size = buf.len() as u32;
        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[4, 0, 0x10]);
        tag.extend_from_slice(&encode_syncsafe(payload_size));
        tag.extend_from_slice(&buf);
        // Append 10-byte footer
        tag.extend_from_slice(b"3DI");
        tag.extend_from_slice(&[4, 0, 0x10]);
        tag.extend_from_slice(&encode_syncsafe(payload_size));

        let mut seen = Vec::new();
        let total = id3tag_parse(&tag, |fourcc, payload| {
            seen.push((fourcc, payload.to_vec()));
            Ok(())
        });
        assert_eq!(total, 10 + payload_size as usize + 10);
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].0, VlcFourcc::from_bytes(*b"TIT2"));
        assert_eq!(seen[0].1, b"Hello");
        assert_eq!(seen[1].0, VlcFourcc::from_bytes(*b"TPE1"));
        assert_eq!(seen[1].1, b"World!");

        // Early break on error returns total size but stops invoking callback
        let mut count = 0usize;
        let total_early = id3tag_parse(&tag, |_, _| {
            count += 1;
            Err(VlcError::Generic("stop".into()))
        });
        assert_eq!(total_early, total);
        assert_eq!(count, 1);
    }

    #[test]
    fn parse_v23_extended_header_and_big_endian_frame_size() {
        let mut body = Vec::new();
        // v2.3 extended header: size = 6 (plus 4 bytes for size field = 10 bytes total)
        body.extend_from_slice(&[0, 0, 0, 6]);
        body.extend_from_slice(&[0u8; 6]);
        // Frame: TALB with non-syncsafe big-endian size 0x81 (129 bytes)
        let album = vec![b'A'; 129];
        body.extend_from_slice(b"TALB");
        body.extend_from_slice(&129u32.to_be_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&album);

        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[3, 0, ID3_FLAG_EXTENDED_HEADER]);
        tag.extend_from_slice(&encode_syncsafe(body.len() as u32));
        tag.extend_from_slice(&body);

        let mut captured = Vec::new();
        let total = id3tag_parse(&tag, |fourcc, payload| {
            captured.push((fourcc, payload.len()));
            Ok(())
        });
        assert_eq!(total, 10 + body.len());
        assert_eq!(captured, vec![(VlcFourcc::from_bytes(*b"TALB"), 129)]);

        // Invalid v2.3 extended header size (e.g. 8) must fail with 0
        tag[13] = 8;
        assert_eq!(id3tag_parse(&tag, |_, _| Ok(())), 0);
    }

    #[test]
    fn parse_rejects_truncated_peek_and_skips_zero_size_padding() {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[4, 0, 0]);
        tag.extend_from_slice(&encode_syncsafe(25));
        // Frame 1: 10 + 4 = 14 bytes
        tag.extend_from_slice(b"TCON");
        tag.extend_from_slice(&encode_syncsafe(4));
        tag.extend_from_slice(&[0, 0]);
        tag.extend_from_slice(b"Jazz");
        // 11 bytes of zero padding (zero-size frame header + 1 byte)
        tag.extend_from_slice(&[0u8; 11]);

        // Truncated peek
        assert_eq!(id3tag_parse(&tag[..20], |_, _| Ok(())), 0);

        let mut frames = Vec::new();
        let total = id3tag_parse(&tag, |fourcc, payload| {
            frames.push((fourcc, payload.to_vec()));
            Ok(())
        });
        assert_eq!(total, 35);
        assert_eq!(frames, vec![(VlcFourcc::from_bytes(*b"TCON"), b"Jazz".to_vec())]);
    }
}
