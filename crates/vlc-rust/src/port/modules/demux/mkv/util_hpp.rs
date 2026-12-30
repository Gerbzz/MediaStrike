//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/util.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mkv/util.hpp`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Size in bytes of the fixed `real_audio_private` header prefix (`SIZEOF_REALAUDIO_PRIVATE`).
///
/// Layout: `fourcc(4) + version(2) + unknown1(2) + unknown2(12) + unknown3(2) + flavor(2)`
/// `+ coded_frame_size(4) + unknown4(3*4) + sub_packet_h(2) + frame_size(2)`
/// `+ sub_packet_size(2) + unknown5(2)` = 48 bytes.
pub const SIZEOF_REALAUDIO_PRIVATE: usize =
    4 + 2 + 2 + 12 + 2 + 2 + 4 + (3 * 4) + 2 + 2 + 2 + 2;

/// Bounds-checked big-endian sequential byte reader (`mkv::ByteReader`).
///
/// Once any read or skip exceeds the remaining buffer, the reader enters an
/// error state, clears remaining bytes, and returns `0` / `false` on all
/// subsequent operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteReader<'a> {
    reader: &'a [u8],
    error: bool,
}

impl<'a> ByteReader<'a> {
    /// Creates a new `ByteReader` over `data`.
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            reader: data,
            error: false,
        }
    }

    /// Returns the number of unread bytes remaining.
    pub const fn remaining(&self) -> usize {
        self.reader.len()
    }

    /// Returns `true` if any previous operation hit end-of-buffer (`ByteReader::hasErrors`).
    pub const fn has_errors(&self) -> bool {
        self.error
    }

    /// Upstream alias for [`ByteReader::has_errors`].
    #[allow(non_snake_case)]
    pub const fn hasErrors(&self) -> bool {
        self.has_errors()
    }

    /// Advances the cursor by `bytes`, returning `false` and latching error state on underflow.
    pub fn skip(&mut self, bytes: usize) -> bool {
        if self.error {
            return false;
        }
        if self.reader.len() < bytes {
            self.reader = &[];
            self.error = true;
            return false;
        }
        self.reader = &self.reader[bytes..];
        true
    }

    /// Reads a big-endian 16-bit unsigned integer (`ByteReader::GetBE16`).
    pub fn get_be16(&mut self) -> u16 {
        if self.error {
            return 0;
        }
        if self.reader.len() < 2 {
            self.reader = &[];
            self.error = true;
            return 0;
        }
        let v = u16::from_be_bytes([self.reader[0], self.reader[1]]);
        self.reader = &self.reader[2..];
        v
    }

    /// Upstream alias for [`ByteReader::get_be16`].
    #[allow(non_snake_case)]
    pub fn GetBE16(&mut self) -> u16 {
        self.get_be16()
    }

    /// Reads a big-endian 32-bit unsigned integer (`ByteReader::GetBE32`).
    ///
    /// Note: upstream `util.hpp` declared `uint16_t v = GetDWBE(reader);` inside
    /// `uint32_t GetBE32()` (an apparent truncation typo); this port returns the
    /// full 32-bit big-endian value.
    pub fn get_be32(&mut self) -> u32 {
        if self.error {
            return 0;
        }
        if self.reader.len() < 4 {
            self.reader = &[];
            self.error = true;
            return 0;
        }
        let v = u32::from_be_bytes([
            self.reader[0],
            self.reader[1],
            self.reader[2],
            self.reader[3],
        ]);
        self.reader = &self.reader[4..];
        v
    }

    /// Upstream alias for [`ByteReader::get_be32`].
    #[allow(non_snake_case)]
    pub fn GetBE32(&mut self) -> u32 {
        self.get_be32()
    }
}

/// Abstract track-private initializer interface (`mkv::PrivateTrackData`).
pub trait PrivateTrackData {
    /// Parses and initializes codec-specific private track data.
    fn init(&mut self) -> bool;
}

/// Private track data and subpacket reorder state for RealAudio Cook/ATRAC3 streams
/// (`mkv::Cook_PrivateTrackData`).
#[derive(Debug, Clone, PartialEq)]
pub struct CookPrivateTrackData<'a> {
    pub coded_frame_size: u32,
    pub i_sub_packet_h: u16,
    pub i_frame_size: u16,
    pub i_subpacket_size: u16,
    pub i_rate: u16,
    pub i_bitspersample: u16,
    pub i_channels: u16,
    pub p_subpackets: Vec<Option<VlcFrame>>,
    pub i_subpacket: usize,
    bytes: ByteReader<'a>,
}

/// Upstream type name alias for [`CookPrivateTrackData`].
#[allow(non_camel_case_types)]
pub type Cook_PrivateTrackData<'a> = CookPrivateTrackData<'a>;

impl<'a> CookPrivateTrackData<'a> {
    /// Constructs a new `CookPrivateTrackData` from raw Matroska `CodecPrivate` bytes.
    pub const fn new(reader: &'a [u8]) -> Self {
        Self {
            coded_frame_size: 0,
            i_sub_packet_h: 0,
            i_frame_size: 0,
            i_subpacket_size: 0,
            i_rate: 0,
            i_bitspersample: 0,
            i_channels: 0,
            p_subpackets: Vec::new(),
            i_subpacket: 0,
            bytes: ByteReader::new(reader),
        }
    }

    /// Upstream alias for [`PrivateTrackData::init`].
    #[allow(non_snake_case)]
    pub fn Init(&mut self) -> bool {
        <Self as PrivateTrackData>::init(self)
    }

    /// Returns `true` if the underlying [`ByteReader`] encountered an underflow error.
    pub const fn has_errors(&self) -> bool {
        self.bytes.has_errors()
    }
}

impl<'a> PrivateTrackData for CookPrivateTrackData<'a> {
    fn init(&mut self) -> bool {
        // real_audio_private (48 bytes = SIZEOF_REALAUDIO_PRIVATE)
        self.bytes.skip(4); // fourcc
        let version = self.bytes.get_be16();
        self.bytes.skip(2); // unknown1
        self.bytes.skip(12); // unknown2
        self.bytes.skip(2); // unknown3
        self.bytes.skip(2); // flavor
        self.coded_frame_size = self.bytes.get_be32();
        self.bytes.skip(3 * 4); // unknown4
        self.i_sub_packet_h = self.bytes.get_be16();
        self.i_frame_size = self.bytes.get_be16();
        self.i_subpacket_size = self.bytes.get_be16();
        self.bytes.skip(2); // unknown5

        if self.i_subpacket_size == 0 {
            return false;
        }

        match version {
            4 => {
                // real_audio_private_v4
                self.i_rate = self.bytes.get_be16();
                self.bytes.skip(2); // unknown
                self.i_bitspersample = self.bytes.get_be16();
                self.i_channels = self.bytes.get_be16();
            }
            5 => {
                // real_audio_private_v5
                self.bytes.skip(4); // unknown1
                self.bytes.skip(2); // unknown2
                self.i_rate = self.bytes.get_be16();
                self.bytes.skip(2); // unknown3
                self.i_bitspersample = self.bytes.get_be16();
                self.i_channels = self.bytes.get_be16();
            }
            _ => return false,
        }

        if self.bytes.has_errors() {
            return false;
        }

        let Some(total_subpackets) = (self.i_sub_packet_h as usize)
            .checked_mul(self.i_frame_size as usize)
            .map(|n| n / (self.i_subpacket_size as usize))
        else {
            return false;
        };

        self.p_subpackets.clear();
        self.p_subpackets.resize(total_subpackets, None);
        self.i_subpacket = 0;
        true
    }
}

/// Allocates a [`VlcFrame`] of `offset + mem.len()` bytes with `offset` leading
/// zero bytes followed by a copy of `mem` (`mkv::MemToBlock`).
pub fn mem_to_block(mem: &[u8], offset: usize) -> VlcResult<VlcFrame> {
    let total = mem
        .len()
        .checked_add(offset)
        .ok_or_else(|| VlcError::InvalidArg("MemToBlock size overflow".to_string()))?;
    let mut data = vec![0u8; total];
    data[offset..].copy_from_slice(mem);
    Ok(VlcFrame::new(data))
}

/// Upstream-compatible helper returning `Option<VlcFrame>` (`mkv::MemToBlock`).
#[allow(non_snake_case)]
pub fn MemToBlock(mem: &[u8], offset: usize) -> Option<VlcFrame> {
    mem_to_block(mem, offset).ok()
}

/// Formats an MKV parse-tree diagnostic line (`MkvTree_va` / `MkvTree` / `MkvTreeInfo`).
///
/// Indents with `log_depth` copies of `"|   "`, followed by `"- "` when `info`
/// is `true` or `"+ "` otherwise, followed by `message`.
pub fn format_mkv_tree_line(log_depth: usize, info: bool, message: &str) -> String {
    const INDENT: &str = "|   ";
    const PREFIX_CHILD: &str = "+ ";
    const PREFIX_INFO: &str = "- ";

    let prefix = if info { PREFIX_INFO } else { PREFIX_CHILD };
    let cap = log_depth
        .saturating_mul(INDENT.len())
        .saturating_add(prefix.len())
        .saturating_add(message.len());
    let mut out = String::with_capacity(cap);
    for _ in 0..log_depth {
        out.push_str(INDENT);
    }
    out.push_str(prefix);
    out.push_str(message);
    out
}

/// Verbosity / node kind for MKV parse tree logging (`MkvTree` vs `MkvTreeInfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MkvTreeKind {
    Child,
    Info,
}

/// Interface contract corresponding to the Matroska demuxer utility functions
/// declared in `modules/demux/mkv/util.hpp`.
pub trait MkvDemuxUtils {
    type Demux;
    type Track;
    type Logger;

    fn zlib_decompress_extra(demux: &mut Self::Demux, track: &mut Self::Track) -> VlcResult<()>;
    fn block_zlib_decompress(in_block: VlcFrame) -> VlcResult<VlcFrame>;

    fn lzo1x_decompress_extra(demux: &mut Self::Demux, track: &mut Self::Track) -> bool;
    fn block_lzo1x_decompress(in_block: VlcFrame) -> VlcResult<VlcFrame>;

    fn handle_real_audio(
        demux: &mut Self::Demux,
        track: &mut Self::Track,
        block: VlcFrame,
        pts: VlcTick,
    );

    fn webvtt_repack_sample(
        block: VlcFrame,
        is_webm: bool,
        additional: &[u8],
    ) -> Option<VlcFrame>;

    fn send_block(
        demux: &mut Self::Demux,
        track: &mut Self::Track,
        block: VlcFrame,
        number_frames: u32,
        duration: u64,
    );

    fn update_pcr(demux: &mut Self::Demux) -> VlcResult<()>;

    fn packetize_wavpack(track: &Self::Track, data: &[u8]) -> Option<VlcFrame>;

    fn mkv_tree_log(logger: &mut Self::Logger, log_depth: usize, kind: MkvTreeKind, message: &str);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_realaudio_header(
        version: u16,
        coded_frame_size: u32,
        sub_packet_h: u16,
        frame_size: u16,
        subpacket_size: u16,
        rate: u16,
        bits_per_sample: u16,
        channels: u16,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(SIZEOF_REALAUDIO_PRIVATE + 14);
        buf.extend_from_slice(b".ra\xfd"); // fourcc (4)
        buf.extend_from_slice(&version.to_be_bytes()); // version (2)
        buf.extend_from_slice(&[0u8; 2]); // unknown1 (2)
        buf.extend_from_slice(&[0u8; 12]); // unknown2 (12)
        buf.extend_from_slice(&[0u8; 2]); // unknown3 (2)
        buf.extend_from_slice(&[0u8; 2]); // flavor (2)
        buf.extend_from_slice(&coded_frame_size.to_be_bytes()); // coded_frame_size (4)
        buf.extend_from_slice(&[0u8; 12]); // unknown4 (3*4)
        buf.extend_from_slice(&sub_packet_h.to_be_bytes()); // sub_packet_h (2)
        buf.extend_from_slice(&frame_size.to_be_bytes()); // frame_size (2)
        buf.extend_from_slice(&subpacket_size.to_be_bytes()); // sub_packet_size (2)
        buf.extend_from_slice(&[0u8; 2]); // unknown5 (2)
        assert_eq!(buf.len(), SIZEOF_REALAUDIO_PRIVATE);

        if version == 5 {
            buf.extend_from_slice(&[0u8; 4]); // unknown1 (4)
            buf.extend_from_slice(&[0u8; 2]); // unknown2 (2)
        }
        buf.extend_from_slice(&rate.to_be_bytes());
        buf.extend_from_slice(&[0u8; 2]); // unknown
        buf.extend_from_slice(&bits_per_sample.to_be_bytes());
        buf.extend_from_slice(&channels.to_be_bytes());
        buf
    }

    #[test]
    fn byte_reader_reads_and_latches_errors() {
        let data = [0x12, 0x34, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE];
        let mut reader = ByteReader::new(&data);

        assert_eq!(reader.remaining(), 7);
        assert!(!reader.has_errors());
        assert_eq!(reader.get_be16(), 0x1234);
        assert_eq!(reader.get_be32(), 0xAABB_CCDD);
        assert_eq!(reader.remaining(), 1);
        assert!(!reader.has_errors());

        // Reading 2 bytes with only 1 remaining latches the error state.
        assert_eq!(reader.get_be16(), 0);
        assert!(reader.has_errors());
        assert_eq!(reader.remaining(), 0);
        assert!(!reader.skip(0));
        assert_eq!(reader.get_be32(), 0);
    }

    #[test]
    fn cook_private_track_data_parses_v4_and_v5() {
        assert_eq!(SIZEOF_REALAUDIO_PRIVATE, 48);

        let v4 = build_realaudio_header(4, 1024, 16, 186, 93, 44_100, 16, 2);
        let mut cook_v4 = CookPrivateTrackData::new(&v4);
        assert!(cook_v4.init());
        assert_eq!(cook_v4.coded_frame_size, 1024);
        assert_eq!(cook_v4.i_sub_packet_h, 16);
        assert_eq!(cook_v4.i_frame_size, 186);
        assert_eq!(cook_v4.i_subpacket_size, 93);
        assert_eq!(cook_v4.i_rate, 44_100);
        assert_eq!(cook_v4.i_bitspersample, 16);
        assert_eq!(cook_v4.i_channels, 2);
        assert_eq!(cook_v4.p_subpackets.len(), 32);

        let v5 = build_realaudio_header(5, 70_000, 8, 93, 93, 22_050, 16, 1);
        let mut cook_v5 = Cook_PrivateTrackData::new(&v5);
        assert!(cook_v5.Init());
        assert_eq!(cook_v5.coded_frame_size, 70_000);
        assert_eq!(cook_v5.i_rate, 22_050);
        assert_eq!(cook_v5.i_channels, 1);
        assert_eq!(cook_v5.p_subpackets.len(), 8);
    }

    #[test]
    fn cook_private_track_data_rejects_invalid_headers() {
        let zero_subpacket = build_realaudio_header(4, 1024, 8, 93, 0, 44_100, 16, 2);
        let mut cook_zero = CookPrivateTrackData::new(&zero_subpacket);
        assert!(!cook_zero.init());

        let bad_version = build_realaudio_header(3, 1024, 8, 93, 93, 44_100, 16, 2);
        let mut cook_bad_ver = CookPrivateTrackData::new(&bad_version);
        assert!(!cook_bad_ver.init());

        let truncated = &zero_subpacket[..20];
        let mut cook_short = CookPrivateTrackData::new(truncated);
        assert!(!cook_short.init());
    }

    #[test]
    fn mem_to_block_and_mkv_tree_format() {
        let frame = MemToBlock(&[0xDE, 0xAD, 0xBE, 0xEF], 3).expect("allocation succeeds");
        assert_eq!(frame.data, vec![0, 0, 0, 0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(frame.pts, VLC_TICK_INVALID);

        assert!(matches!(
            mem_to_block(&[1], usize::MAX),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(
            format_mkv_tree_line(0, false, "Segment"),
            "+ Segment"
        );
        assert_eq!(
            format_mkv_tree_line(2, true, "TrackUID=1"),
            "|   |   - TrackUID=1"
        );
    }
}
