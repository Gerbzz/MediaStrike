//! Pure-Rust port of `videolan/vlc` `modules/demux/mxpeg_helper.h`.
//!
//! Provenance: Ported from `videolan/vlc` (`modules/demux/mxpeg_helper.h`).
//! Original C code Copyright (C) 2012 VLC authors and VideoLAN (Sébastien Escudier),
//! licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`, compatible with `GPL-2.0-or-later`).

use crate::prelude::*;

/// Prefix byte introducing every JPEG marker.
pub const JPEG_MARKER_PREFIX: u8 = 0xff;
/// JPEG Start of Image (SOI) marker (`FF D8`).
pub const JPEG_MARKER_SOI: u8 = 0xd8;
/// JPEG Application Segment 0 (APP0) marker (`FF E0`).
pub const JPEG_MARKER_APP0: u8 = 0xe0;
/// JPEG Comment (COM) marker (`FF FE`), also used for Mobotix MxPEG `MXF\0` headers.
pub const JPEG_MARKER_COM: u8 = 0xfe;
/// Sentinel returned by [`find_jpeg_marker`] when no `FF XX` marker (`XX != 0xFF`) is found.
pub const JPEG_MARKER_NOT_FOUND: u8 = 0xff;

/// Initial number of bytes peeked by [`is_mxpeg`].
pub const MXPEG_INITIAL_PEEK_SIZE: usize = 256;
/// Minimum header bytes required to begin MxPEG probing.
pub const MXPEG_MIN_HEADER_SIZE: usize = 8;
/// Four-byte magic string identifying a Mobotix MxPEG frame header inside a `FF FE` segment.
pub const MXF_HEADER_MAGIC: &[u8; 4] = b"MXF\0";

/// Stream abstraction mirroring VLC's `vlc_stream_Peek` for MxPEG probing.
pub trait MxpegStream {
    /// Peeks up to `size` bytes from the current stream position without consuming them.
    ///
    /// Implementations should return fewer than `size` bytes only upon reaching EOF,
    /// or `Err(VlcError)` if peeking fails.
    fn peek(&mut self, size: usize) -> VlcResult<&[u8]>;
}

impl MxpegStream for &[u8] {
    fn peek(&mut self, size: usize) -> VlcResult<&[u8]> {
        Ok(&self[..self.len().min(size)])
    }
}

impl MxpegStream for Vec<u8> {
    fn peek(&mut self, size: usize) -> VlcResult<&[u8]> {
        Ok(&self[..self.len().min(size)])
    }
}

impl<const N: usize> MxpegStream for [u8; N] {
    fn peek(&mut self, size: usize) -> VlcResult<&[u8]> {
        Ok(&self[..N.min(size)])
    }
}

impl<T: AsRef<[u8]>> MxpegStream for std::io::Cursor<T> {
    fn peek(&mut self, size: usize) -> VlcResult<&[u8]> {
        let slice = self.get_ref().as_ref();
        let pos = usize::try_from(self.position()).unwrap_or(slice.len());
        let avail = slice.get(pos..).unwrap_or(&[]);
        Ok(&avail[..avail.len().min(size)])
    }
}

/// Finds the next `FF XX` JPEG marker (`XX != 0xFF`) in `data` starting at `*position`.
///
/// When found at index `i`, updates `*position` to `i + 2` (immediately after the marker)
/// and returns `XX`. Otherwise leaves `*position` unchanged and returns
/// [`JPEG_MARKER_NOT_FOUND`] (`0xff`).
pub fn find_jpeg_marker(position: &mut usize, data: &[u8]) -> u8 {
    let end = data.len().saturating_sub(1);
    for i in *position..end {
        if data[i] != JPEG_MARKER_PREFIX {
            continue;
        }
        if data[i + 1] != JPEG_MARKER_PREFIX {
            *position = i + 2;
            return data[i + 1];
        }
    }
    JPEG_MARKER_NOT_FOUND
}

#[inline]
fn read_be_u16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

/// Probes whether `stream` begins with a Mobotix MxPEG frame header.
///
/// Port of `IsMxpeg(stream_t *s)` from `modules/demux/mxpeg_helper.h`.
/// Checks for JPEG SOI (`FF D8`) followed immediately by APP0 (`FF E0`), skips the
/// APP0 segment, and verifies that either the next `FF FE` segment or the `FF FE`
/// segment following a single JPEG comment contains the `"MXF\0"` signature.
pub fn is_mxpeg<S: MxpegStream + ?Sized>(stream: &mut S) -> bool {
    let Ok(mut header) = stream.peek(MXPEG_INITIAL_PEEK_SIZE) else {
        return false;
    };
    let mut size = header.len();
    if size < MXPEG_MIN_HEADER_SIZE {
        return false;
    }

    let mut position = 0usize;

    if find_jpeg_marker(&mut position, &header[..size]) != JPEG_MARKER_SOI
        || position > size - 2
    {
        return false;
    }
    let app0_end = position + 2;
    if find_jpeg_marker(&mut position, &header[..app0_end]) != JPEG_MARKER_APP0 {
        return false;
    }

    if position > size - 2 {
        return false;
    }

    // Skip this JPEG APP0 header.
    let mut header_size = usize::from(read_be_u16(&header[position..position + 2]));
    position += header_size;

    // Get enough data to analyse the next header.
    if position + 8 > size {
        size = position + 8;
        header = match stream.peek(size) {
            Ok(buf) if buf.len() >= size => buf,
            _ => return false,
        };
    }

    if !(header[position] == JPEG_MARKER_PREFIX && header[position + 1] == JPEG_MARKER_COM) {
        return false;
    }

    header_size = usize::from(read_be_u16(&header[position + 2..position + 4]));

    // Check if this is an MXF header. We may have a JPEG comment first.
    if &header[position + 4..position + 8] == MXF_HEADER_MAGIC {
        return true;
    }

    // Skip the JPEG comment and find the MXF header after that.
    // 8 = FF FE 00 00 M X F 00
    let Some(next_position) = position.checked_add(2).and_then(|p| p.checked_add(header_size)) else {
        return false;
    };
    let Some(needed) = next_position.checked_add(8) else {
        return false;
    };

    header = match stream.peek(needed) {
        Ok(buf) if buf.len() >= needed => buf,
        _ => return false,
    };

    position = next_position;
    if !(header[position] == JPEG_MARKER_PREFIX && header[position + 1] == JPEG_MARKER_COM) {
        return false;
    }

    &header[position + 4..position + 8] == MXF_HEADER_MAGIC
}

/// Convenience wrapper around [`is_mxpeg`] for an in-memory byte slice.
pub fn is_mxpeg_bytes(data: &[u8]) -> bool {
    let mut slice = data;
    is_mxpeg(&mut slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_app0_segment(payload_len: usize) -> Vec<u8> {
        let seg_len = u16::try_from(payload_len + 2).expect("APP0 payload fits u16");
        let mut out = vec![JPEG_MARKER_PREFIX, JPEG_MARKER_SOI, JPEG_MARKER_PREFIX, JPEG_MARKER_APP0];
        out.extend_from_slice(&seg_len.to_be_bytes());
        out.resize(out.len() + payload_len, 0x00);
        out
    }

    #[test]
    fn find_jpeg_marker_skips_fill_bytes_and_handles_missing() {
        let data = [0x01, 0xff, 0xff, 0xd8, 0xff, 0xe0];
        let mut pos = 0;
        assert_eq!(find_jpeg_marker(&mut pos, &data), JPEG_MARKER_SOI);
        assert_eq!(pos, 4);
        assert_eq!(find_jpeg_marker(&mut pos, &data), JPEG_MARKER_APP0);
        assert_eq!(pos, 6);
        assert_eq!(find_jpeg_marker(&mut pos, &data), JPEG_MARKER_NOT_FOUND);
        assert_eq!(pos, 6);
    }

    #[test]
    fn detects_direct_mxf_header_and_large_app0_repeek() {
        let mut frame = build_app0_segment(12);
        frame.extend_from_slice(&[0xff, 0xfe, 0x00, 0x06]);
        frame.extend_from_slice(b"MXF\0");
        assert!(is_mxpeg_bytes(&frame));

        // Force position + 8 > 256 so a second peek is required.
        let mut large_frame = build_app0_segment(300);
        large_frame.extend_from_slice(&[0xff, 0xfe, 0x00, 0x06]);
        large_frame.extend_from_slice(b"MXF\0");
        let mut cursor = std::io::Cursor::new(large_frame);
        assert!(is_mxpeg(&mut cursor));
    }

    #[test]
    fn detects_mxf_header_after_jpeg_comment() {
        let mut frame = build_app0_segment(12);
        // First FF FE is a 6-byte JPEG comment (2-byte length + "test").
        frame.extend_from_slice(&[0xff, 0xfe, 0x00, 0x06]);
        frame.extend_from_slice(b"test");
        // Second FF FE is the MXF header.
        frame.extend_from_slice(&[0xff, 0xfe, 0x00, 0x06]);
        frame.extend_from_slice(b"MXF\0");
        assert!(is_mxpeg_bytes(&frame));
    }

    #[test]
    fn rejects_non_mxpeg_and_erroring_streams() {
        assert!(!is_mxpeg_bytes(&[]));
        assert!(!is_mxpeg_bytes(&[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x02, 0xff]));

        // Plain JPEG without MXF\0 header.
        let mut plain_jpeg = build_app0_segment(12);
        plain_jpeg.extend_from_slice(&[0xff, 0xfe, 0x00, 0x06]);
        plain_jpeg.extend_from_slice(b"note");
        plain_jpeg.extend_from_slice(&[0xff, 0xdb, 0x00, 0x04, 0x00, 0x00]);
        assert!(!is_mxpeg_bytes(&plain_jpeg));

        struct FailingStream;
        impl MxpegStream for FailingStream {
            fn peek(&mut self, _size: usize) -> VlcResult<&[u8]> {
                Err(VlcError::Eof)
            }
        }
        assert!(!is_mxpeg(&mut FailingStream));
    }
}
