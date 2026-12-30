//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/SmoothSegment.cpp`
//! (and its paired header `modules/demux/smooth/playlist/SmoothSegment.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/playlist/SmoothSegment.cpp`
//! - Copyright (C) 2015 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Frame/block header flag (`BLOCK_FLAG_HEADER` / `VLC_FRAME_FLAG_HEADER` in `vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Abstract chunk data source (`adaptive::http::AbstractChunkSource`).
pub trait AbstractChunkSource {
    /// Returns the canonical or resolved URL of this chunk source.
    fn url(&self) -> &str;
}

/// Concrete in-memory chunk source descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChunkSource {
    pub url: String,
}

impl ChunkSource {
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }
}

impl AbstractChunkSource for ChunkSource {
    fn url(&self) -> &str {
        &self.url
    }
}

/// Optional common-encryption session hook (`adaptive::encryption::CommonEncryptionSession`).
pub trait EncryptionSession {
    /// Decrypts `block` in place. Returns `true` if decryption succeeded or was not needed.
    fn decrypt(&mut self, block: &mut VlcFrame) -> bool;
}

/// Playback window returned by a representation (`getMediaPlaybackRange`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct MediaPlaybackRange {
    pub start: VlcTick,
    pub end: VlcTick,
    pub length: VlcTick,
}

/// Representation + playlist interface consumed by `SmoothSegmentChunk::onDownload`.
pub trait SmoothRepresentation {
    /// Returns the playlist's `timeShiftBufferDepth` (`0` if not configured).
    fn time_shift_buffer_depth(&self) -> VlcTick;

    /// Returns whether the parent playlist is a live stream.
    fn is_live(&self) -> bool;

    /// Queries the current media playback range `(start, end, length)`.
    fn get_media_playback_range(&self) -> Option<MediaPlaybackRange>;

    /// Expires segments earlier than `playback_time` (`pruneByPlaybackTime`).
    fn prune_by_playback_time(&mut self, playback_time: VlcTick);
}

/// Index-parser interface matching `smooth::mp4::SmoothIndexReader::parseIndex`.
pub trait SmoothIndexParser {
    /// Parses a Smooth Streaming header/fragment block and updates representation state.
    fn parse_index(
        &mut self,
        block: &mut VlcFrame,
        rep: &mut dyn SmoothRepresentation,
        sequence: u64,
    ) -> bool;
}

/// Pure-Rust `SmoothIndexReader` (`modules/demux/smooth/mp4/SmoothIndexReader.cpp`).
///
/// Performs ISO-BMFF `moof/mfhd` sequence number fixup and `moof/traf/tfhd` track ID (`0x01`)
/// fixup on Smooth Streaming fragment headers.
#[derive(Debug, Default, Clone)]
pub struct SmoothIndexReader;

impl SmoothIndexReader {
    pub fn new() -> Self {
        Self
    }
}

impl SmoothIndexParser for SmoothIndexReader {
    fn parse_index(
        &mut self,
        block: &mut VlcFrame,
        _rep: &mut dyn SmoothRepresentation,
        sequence: u64,
    ) -> bool {
        let Some((_moof_start, moof_payload, moof_end)) =
            find_mp4_box(&block.data, 0, block.data.len(), b"moof")
        else {
            return false;
        };

        // Fixup `moof/mfhd` sequence number (FullBox: 4-byte version/flags + 4-byte sequence_number).
        if let Some((_mfhd_start, mfhd_payload, mfhd_end)) =
            find_mp4_box(&block.data, moof_payload, moof_end, b"mfhd")
        {
            if mfhd_payload + 8 <= mfhd_end {
                let seq_bytes = (sequence as u32).to_be_bytes();
                block.data[mfhd_payload + 4..mfhd_payload + 8].copy_from_slice(&seq_bytes);
            }
        }

        // Fixup `moof/traf/tfhd` track ID to match track #1 (FullBox: 4-byte version/flags + 4-byte track_ID).
        if let Some((_traf_start, traf_payload, traf_end)) =
            find_mp4_box(&block.data, moof_payload, moof_end, b"traf")
        {
            if let Some((_tfhd_start, tfhd_payload, tfhd_end)) =
                find_mp4_box(&block.data, traf_payload, traf_end, b"tfhd")
            {
                if tfhd_payload + 8 <= tfhd_end {
                    block.data[tfhd_payload + 4..tfhd_payload + 8]
                        .copy_from_slice(&1u32.to_be_bytes());
                }
            }
        }

        true
    }
}

/// Locates the first ISO-BMFF box matching `fourcc` within `buf[start..end]`.
/// Returns `(box_start, payload_start, box_end)`.
fn find_mp4_box(
    buf: &[u8],
    start: usize,
    end: usize,
    fourcc: &[u8; 4],
) -> Option<(usize, usize, usize)> {
    let limit = end.min(buf.len());
    let mut cursor = start;
    while cursor.saturating_add(8) <= limit {
        let raw_size = u32::from_be_bytes([
            buf[cursor],
            buf[cursor + 1],
            buf[cursor + 2],
            buf[cursor + 3],
        ]);
        let box_type = &buf[cursor + 4..cursor + 8];

        let (header_len, box_end) = if raw_size == 0 {
            (8usize, limit)
        } else if raw_size == 1 {
            if cursor.saturating_add(16) > limit {
                break;
            }
            let large = u64::from_be_bytes([
                buf[cursor + 8],
                buf[cursor + 9],
                buf[cursor + 10],
                buf[cursor + 11],
                buf[cursor + 12],
                buf[cursor + 13],
                buf[cursor + 14],
                buf[cursor + 15],
            ]);
            if large < 16 {
                break;
            }
            let Ok(large_usize) = usize::try_from(large) else {
                break;
            };
            (16usize, cursor.saturating_add(large_usize).min(limit))
        } else if raw_size < 8 {
            break;
        } else {
            (8usize, cursor.saturating_add(raw_size as usize).min(limit))
        };

        if box_end <= cursor || cursor + header_len > box_end {
            break;
        }
        if box_type == fourcc {
            return Some((cursor, cursor + header_len, box_end));
        }
        cursor = box_end;
    }
    None
}

/// Smooth Streaming media segment chunk (`smooth::playlist::SmoothSegmentChunk`).
pub struct SmoothSegmentChunk {
    pub source: Option<Box<dyn AbstractChunkSource>>,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
    encryption_session: Option<Box<dyn EncryptionSession>>,
}

impl SmoothSegmentChunk {
    /// Constructs a new `SmoothSegmentChunk` (`SmoothSegmentChunk::SmoothSegmentChunk`).
    pub fn new(source: Option<Box<dyn AbstractChunkSource>>) -> Self {
        Self {
            source,
            discontinuity: false,
            discontinuity_sequence_number: 0,
            sequence: 0,
            encryption_session: None,
        }
    }

    /// Attaches or clears the encryption session used by `decrypt`.
    pub fn set_encryption_session(&mut self, session: Option<Box<dyn EncryptionSession>>) {
        self.encryption_session = session;
    }

    /// Decrypts the downloaded chunk block if an encryption session is attached.
    pub fn decrypt(&mut self, block: &mut VlcFrame) -> bool {
        match self.encryption_session.as_mut() {
            Some(session) => session.decrypt(block),
            None => true,
        }
    }

    /// Processes a downloaded chunk block using the default `SmoothIndexReader`
    /// (`SmoothSegmentChunk::onDownload`).
    pub fn on_download(
        &mut self,
        block: &mut VlcFrame,
        rep: Option<&mut dyn SmoothRepresentation>,
    ) {
        let mut reader = SmoothIndexReader::new();
        self.on_download_with_reader(block, rep, &mut reader);
    }

    /// Processes a downloaded chunk block with an explicit `SmoothIndexParser`.
    ///
    /// Mirrors `SmoothSegmentChunk::onDownload(block_t **pp_block)`:
    /// 1. Calls `decrypt(block)`.
    /// 2. Returns early if `rep` is `None` or `(block.flags & BLOCK_FLAG_HEADER) == 0`.
    /// 3. Parses the Smooth index (`SmoothIndexReader::parseIndex`).
    /// 4. If `timeShiftBufferDepth` is non-zero and `getMediaPlaybackRange` succeeds,
    ///    prunes segments older than `max(start, end - timeShiftBufferDepth)`.
    pub fn on_download_with_reader(
        &mut self,
        block: &mut VlcFrame,
        rep: Option<&mut dyn SmoothRepresentation>,
        reader: &mut dyn SmoothIndexParser,
    ) {
        self.decrypt(block);

        let Some(rep) = rep else {
            return;
        };
        if (block.flags & BLOCK_FLAG_HEADER) == 0 {
            return;
        }

        reader.parse_index(block, rep, self.sequence);

        // If timeshift depth is present, use it for expiring segments
        // as Smooth Streaming never updates the playlist itself.
        let depth = rep.time_shift_buffer_depth();
        if depth > 0 {
            if let Some(range) = rep.get_media_playback_range() {
                let prune_time = range.start.max(range.end.saturating_sub(depth));
                rep.prune_by_playback_time(prune_time);
            }
        }
    }
}

/// Smooth Streaming template segment factory (`smooth::playlist::SmoothSegmentTemplateSegment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmoothSegmentTemplateSegment {
    pub parent_url: Option<String>,
    pub source_url: String,
}

impl SmoothSegmentTemplateSegment {
    /// Constructs a new `SmoothSegmentTemplateSegment`
    /// (`SmoothSegmentTemplateSegment::SmoothSegmentTemplateSegment`).
    pub fn new(parent_url: Option<String>) -> Self {
        Self {
            parent_url,
            source_url: String::new(),
        }
    }

    /// Sets the template source URL (`setSourceUrl`).
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Factory method creating a `SmoothSegmentChunk` (`SmoothSegmentTemplateSegment::createChunk`).
    pub fn create_chunk(
        &self,
        source: Option<Box<dyn AbstractChunkSource>>,
        sequence: u64,
    ) -> SmoothSegmentChunk {
        let mut chunk = SmoothSegmentChunk::new(source);
        chunk.sequence = sequence;
        chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockRep {
        depth: VlcTick,
        live: bool,
        range: Option<MediaPlaybackRange>,
        pruned_at: Vec<VlcTick>,
    }

    impl SmoothRepresentation for MockRep {
        fn time_shift_buffer_depth(&self) -> VlcTick {
            self.depth
        }

        fn is_live(&self) -> bool {
            self.live
        }

        fn get_media_playback_range(&self) -> Option<MediaPlaybackRange> {
            self.range
        }

        fn prune_by_playback_time(&mut self, playback_time: VlcTick) {
            self.pruned_at.push(playback_time);
        }
    }

    struct MockDecrypt {
        xor_mask: u8,
        calls: usize,
    }

    impl EncryptionSession for MockDecrypt {
        fn decrypt(&mut self, block: &mut VlcFrame) -> bool {
            self.calls += 1;
            for byte in &mut block.data {
                *byte ^= self.xor_mask;
            }
            true
        }
    }

    struct RecordingParser {
        sequences: Vec<u64>,
    }

    impl SmoothIndexParser for RecordingParser {
        fn parse_index(
            &mut self,
            _block: &mut VlcFrame,
            _rep: &mut dyn SmoothRepresentation,
            sequence: u64,
        ) -> bool {
            self.sequences.push(sequence);
            true
        }
    }

    fn build_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(fourcc);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn on_download_decrypts_and_skips_index_without_header_flag() {
        let mut chunk = SmoothSegmentChunk::new(None);
        chunk.sequence = 42;
        chunk.set_encryption_session(Some(Box::new(MockDecrypt {
            xor_mask: 0xAA,
            calls: 0,
        })));

        let mut frame = VlcFrame::new(vec![0xAA ^ 0x11, 0xAA ^ 0x22]);
        let mut rep = MockRep {
            depth: vlc_tick_from_sec(30),
            live: true,
            range: Some(MediaPlaybackRange {
                start: vlc_tick_from_sec(10),
                end: vlc_tick_from_sec(100),
                length: vlc_tick_from_sec(90),
            }),
            pruned_at: Vec::new(),
        };
        let mut parser = RecordingParser {
            sequences: Vec::new(),
        };

        chunk.on_download_with_reader(&mut frame, Some(&mut rep), &mut parser);

        assert_eq!(frame.data, vec![0x11, 0x22]);
        assert!(parser.sequences.is_empty());
        assert!(rep.pruned_at.is_empty());
    }

    #[test]
    fn on_download_parses_header_and_prunes_timeshift_window() {
        let mut chunk = SmoothSegmentChunk::new(Some(Box::new(ChunkSource::new(
            "https://example.invalid/frag(10)",
        ))));
        chunk.sequence = 10;

        let mut frame = VlcFrame::new(Vec::new());
        frame.flags = BLOCK_FLAG_HEADER;

        let mut rep = MockRep {
            depth: vlc_tick_from_sec(30),
            live: true,
            range: Some(MediaPlaybackRange {
                start: vlc_tick_from_sec(10),
                end: vlc_tick_from_sec(100),
                length: vlc_tick_from_sec(90),
            }),
            pruned_at: Vec::new(),
        };
        let mut parser = RecordingParser {
            sequences: Vec::new(),
        };

        chunk.on_download_with_reader(&mut frame, Some(&mut rep), &mut parser);

        assert_eq!(parser.sequences, vec![10]);
        // max(10s, 100s - 30s) == 70s
        assert_eq!(rep.pruned_at, vec![vlc_tick_from_sec(70)]);
    }

    #[test]
    fn on_download_preserves_start_when_beyond_timeshift_and_skips_zero_depth() {
        let mut chunk = SmoothSegmentChunk::new(None);
        chunk.sequence = 7;

        let mut frame = VlcFrame::new(Vec::new());
        frame.flags = BLOCK_FLAG_HEADER;

        let mut rep_larger_start = MockRep {
            depth: vlc_tick_from_sec(60),
            live: true,
            range: Some(MediaPlaybackRange {
                start: vlc_tick_from_sec(50),
                end: vlc_tick_from_sec(80),
                length: vlc_tick_from_sec(30),
            }),
            pruned_at: Vec::new(),
        };
        chunk.on_download(&mut frame, Some(&mut rep_larger_start));
        // max(50s, 80s - 60s) == 50s
        assert_eq!(rep_larger_start.pruned_at, vec![vlc_tick_from_sec(50)]);

        let mut rep_zero_depth = MockRep {
            depth: 0,
            live: false,
            range: Some(MediaPlaybackRange {
                start: vlc_tick_from_sec(0),
                end: vlc_tick_from_sec(80),
                length: vlc_tick_from_sec(80),
            }),
            pruned_at: Vec::new(),
        };
        chunk.on_download(&mut frame, Some(&mut rep_zero_depth));
        assert!(rep_zero_depth.pruned_at.is_empty());
    }

    #[test]
    fn template_create_chunk_and_index_reader_patch_moof_boxes() {
        let mut tmpl = SmoothSegmentTemplateSegment::new(Some("https://example.invalid/".into()));
        tmpl.set_source_url("QualityLevels({bitrate})/Fragments(video={start time})");
        let mut chunk = tmpl.create_chunk(
            Some(Box::new(ChunkSource::new("https://example.invalid/frag(99)"))),
            99,
        );
        assert_eq!(chunk.sequence, 99);
        assert_eq!(
            chunk.source.as_deref().map(AbstractChunkSource::url),
            Some("https://example.invalid/frag(99)")
        );

        let mfhd = build_box(b"mfhd", &[0, 0, 0, 0, 0, 0, 0, 1]);
        let tfhd = build_box(b"tfhd", &[0, 0, 0, 0, 0, 0, 0, 7]);
        let traf = build_box(b"traf", &tfhd);
        let mut moof_payload = Vec::new();
        moof_payload.extend_from_slice(&mfhd);
        moof_payload.extend_from_slice(&traf);
        let moof = build_box(b"moof", &moof_payload);

        let mut frame = VlcFrame::new(moof);
        frame.flags = BLOCK_FLAG_HEADER;

        let mut rep = MockRep {
            depth: 0,
            live: false,
            range: None,
            pruned_at: Vec::new(),
        };
        chunk.on_download(&mut frame, Some(&mut rep));

        // Verify mfhd sequence patched to 99 and tfhd track_ID patched to 1.
        let (_, mfhd_p, _) = find_mp4_box(&frame.data, 8, frame.data.len(), b"mfhd").unwrap();
        assert_eq!(
            u32::from_be_bytes(frame.data[mfhd_p + 4..mfhd_p + 8].try_into().unwrap()),
            99
        );
        let (_, traf_p, traf_e) =
            find_mp4_box(&frame.data, 8, frame.data.len(), b"traf").unwrap();
        let (_, tfhd_p, _) = find_mp4_box(&frame.data, traf_p, traf_e, b"tfhd").unwrap();
        assert_eq!(
            u32::from_be_bytes(frame.data[tfhd_p + 4..tfhd_p + 8].try_into().unwrap()),
            1
        );
    }
}
