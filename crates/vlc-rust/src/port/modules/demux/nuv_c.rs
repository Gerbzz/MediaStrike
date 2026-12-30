//! Pure-Rust port of `videolan/vlc` `modules/demux/nuv.c` (NuppelVideo / MythTV NUV demuxer).
//!
//! Upstream source: `modules/demux/nuv.c`
//! Copyright (C) 2005 VLC authors and VideoLAN
//! Authors: Laurent Aimar, Gertjan Van Droogenbroeck
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC provenance.

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Size in bytes of the fixed NUV main file header.
pub const NUV_HEADER_SIZE: usize = 72;

/// Size in bytes of a NUV frame header (`NUV_FH_SIZE`).
pub const NUV_FH_SIZE: usize = 12;

/// Size in bytes of the NUV extended header (`'X'` chunk payload).
pub const NUV_EXTENDED_HEADER_SIZE: usize = 512;

/// Base offset applied to NUV frame timecodes (`NUV_TIMECODE_BASE = CLOCK_FREQ`).
pub const NUV_TIMECODE_BASE: VlcTick = CLOCK_FREQ;

/// Maximum number of entries retained in [`DemuxIndex`] before downsampling.
pub const DEMUX_INDEX_SIZE_MAX: usize = 100_000;

/// Magic prefix for MythTV NUV streams (11 bytes in the 12-byte `id` field).
pub const NUV_MAGIC_MYTHTV: &[u8; 11] = b"MythTVVideo";

/// Magic prefix for original NuppelVideo streams (11 bytes in the 12-byte `id` field).
pub const NUV_MAGIC_NUPPEL: &[u8; 11] = b"NuppelVideo";

/// MPEG Audio codec FourCC (`VLC_CODEC_MPGA`) used for NUV audio elementary streams.
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

/// Filter flag: 5-pixel Gaussian filter `(8,2,2,2,2)/16`.
pub const NUV_FILTER_GAUSS_16: u8 = 0x01;
/// Filter flag: 5-pixel Gaussian filter `(8,1,1,1,1)/12`.
pub const NUV_FILTER_GAUSS_12: u8 = 0x02;
/// Filter flag: cartoon filter.
pub const NUV_FILTER_CARTOON: u8 = 0x04;

/// A single timestamp-to-byte-offset entry in [`DemuxIndex`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DemuxIndexEntry {
    pub time: VlcTick,
    pub offset: u64,
}

/// Monotonically increasing keyframe index supporting logarithmic time/offset lookup
/// and bounded memory compaction (`demux_index_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemuxIndex {
    entries: Vec<DemuxIndexEntry>,
}

impl DemuxIndex {
    /// Initializes an empty index (`demux_IndexInit`).
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Clears all index entries (`demux_IndexClean`).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the number of entries in the index.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the index contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns a read-only slice of all index entries.
    pub fn entries(&self) -> &[DemuxIndexEntry] {
        &self.entries
    }

    /// Appends a `(time, offset)` entry if `time` is strictly greater than the last entry,
    /// compacting by ~2x if [`DEMUX_INDEX_SIZE_MAX`] is reached (`demux_IndexAppend`).
    pub fn append(&mut self, time: VlcTick, offset: u64) {
        if let Some(last) = self.entries.last()
            && last.time >= time
        {
            return;
        }

        if self.entries.len() >= DEMUX_INDEX_SIZE_MAX {
            let first_time = self.entries[0].time;
            let last_time = self.entries[self.entries.len() - 1].time;
            let length = last_time.saturating_sub(first_time);
            let count = (DEMUX_INDEX_SIZE_MAX / 2) as i128;

            let mut j = 1usize;
            for i in 1..self.entries.len() {
                let threshold = ((j as i128) * (length as i128) / count) as VlcTick;
                if self.entries[i].time < threshold {
                    continue;
                }
                self.entries[j] = self.entries[i];
                j += 1;
            }
            self.entries.truncate(j);

            if self.entries.len() > 3 * DEMUX_INDEX_SIZE_MAX / 4 {
                let half = self.entries.len() / 2;
                for i in 0..half {
                    self.entries[i] = self.entries[2 * i];
                }
                self.entries.truncate(half);
            }
        }

        self.entries.push(DemuxIndexEntry { time, offset });
    }

    /// Converts a timestamp to the nearest indexed stream offset (`demux_IndexConvertTime`).
    pub fn convert_time(&self, time: VlcTick) -> Option<u64> {
        if self.entries.is_empty() {
            return None;
        }

        let mut min = 0usize;
        let mut max = self.entries.len() - 1;

        if time <= self.entries[0].time {
            return Some(self.entries[0].offset);
        }
        if time >= self.entries[max].time {
            return Some(self.entries[max].offset);
        }

        while max - min > 1 {
            let med = (min + max) / 2;
            if self.entries[med].time < time {
                min = med;
            } else if self.entries[med].time > time {
                max = med;
            } else {
                return Some(self.entries[med].offset);
            }
        }

        if time - self.entries[min].time < self.entries[max].time - time {
            Some(self.entries[min].offset)
        } else {
            Some(self.entries[max].offset)
        }
    }

    /// Finds the nearest indexed stream offset <= max indexed offset (`demux_IndexFindOffset`).
    pub fn find_offset(&self, offset: u64) -> Option<u64> {
        if self.entries.is_empty() {
            return None;
        }

        let mut min = 0usize;
        let mut max = self.entries.len() - 1;

        if offset <= self.entries[0].offset {
            return Some(self.entries[0].offset);
        }
        if offset == self.entries[max].offset {
            return Some(self.entries[max].offset);
        }
        if offset > self.entries[max].offset {
            return None;
        }

        while max - min > 1 {
            let med = (min + max) / 2;
            if self.entries[med].offset < offset {
                min = med;
            } else if self.entries[med].offset > offset {
                max = med;
            } else {
                return Some(self.entries[med].offset);
            }
        }

        if offset - self.entries[min].offset < self.entries[max].offset - offset {
            Some(self.entries[min].offset)
        } else {
            Some(self.entries[max].offset)
        }
    }
}

/// Main 72-byte NUV container header (`header_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct NuvHeader {
    /// Stream identifier (`"NuppelVideo\0"` or `"MythTVVideo\0"`).
    pub id: [u8; 12],
    /// Format version string (`"x.xx\0"`).
    pub version: [u8; 5],
    pub width: i32,
    pub height: i32,
    pub width_desired: i32,
    pub height_desired: i32,
    /// Scan mode: `'P'` (progressive) or `'I'` (interlaced).
    pub mode: u8,
    /// Pixel/display aspect factor (`1.0` = square pixels).
    pub aspect: f64,
    pub fps: f64,
    /// Number of video blocks (`0` = no video, `-1` = unknown).
    pub video_blocks: i32,
    pub audio_blocks: i32,
    pub text_blocks: i32,
    pub keyframe_distance: i32,
}

impl NuvHeader {
    /// Returns `true` if the leading 12 bytes begin with `"MythTVVideo"` or `"NuppelVideo"`.
    pub fn is_valid_magic(peek: &[u8]) -> bool {
        peek.len() >= 12
            && (&peek[..11] == NUV_MAGIC_MYTHTV || &peek[..11] == NUV_MAGIC_NUPPEL)
    }

    /// Parses and validates a 72-byte NUV main header (`HeaderLoad`).
    pub fn parse(buffer: &[u8; NUV_HEADER_SIZE]) -> VlcResult<Self> {
        let mut id = [0u8; 12];
        id.copy_from_slice(&buffer[0..12]);

        let mut version = [0u8; 5];
        version.copy_from_slice(&buffer[12..17]);

        let width = read_i32_le(&buffer[20..24]);
        let height = read_i32_le(&buffer[24..28]);
        let width_desired = read_i32_le(&buffer[28..32]);
        let height_desired = read_i32_le(&buffer[32..36]);
        let mode = buffer[36];
        let aspect = read_f64_le(&buffer[40..48]);
        let fps = read_f64_le(&buffer[48..56]);
        let video_blocks = read_i32_le(&buffer[56..60]);
        let audio_blocks = read_i32_le(&buffer[60..64]);
        let text_blocks = read_i32_le(&buffer[64..68]);
        let keyframe_distance = read_i32_le(&buffer[68..72]);

        if !fps.is_finite()
            || fps <= 0.0
            || video_blocks < -1
            || audio_blocks < -1
            || text_blocks < -1
            || keyframe_distance < 0
        {
            return Err(VlcError::Generic("invalid NUV header parameters".into()));
        }

        if video_blocks != 0
            && (width <= 0
                || height <= 0
                || !aspect.is_finite()
                || aspect <= 0.0
                || aspect >= (u32::MAX as f64) / (height as f64))
        {
            return Err(VlcError::Generic(
                "invalid NUV video dimensions or aspect ratio".into(),
            ));
        }

        Ok(Self {
            id,
            version,
            width,
            height,
            width_desired,
            height_desired,
            mode,
            aspect,
            fps,
            video_blocks,
            audio_blocks,
            text_blocks,
            keyframe_distance,
        })
    }
}

/// 12-byte NUV frame header (`frame_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NuvFrameHeader {
    /// `'A'` audio, `'V'` video, `'S'` sync, `'T'` test/text, `'R'` seekpoint,
    /// `'D'` codec extra data, `'X'` extended header, `'Q'` seektable, `'K'` kfa table.
    pub frame_type: u8,
    /// Compression / subtype tag.
    pub compression: u8,
    /// `0` indicates a keyframe, non-zero indicates non-keyframe.
    pub keyframe: u8,
    /// Bitmask of post-processing filter flags (`NUV_FILTER_*`).
    pub filters: u8,
    /// Timestamp in milliseconds.
    pub timecode: i32,
    /// Payload length in bytes following this frame header.
    pub length: i32,
}

impl NuvFrameHeader {
    /// Parses a 12-byte frame header (`FrameHeaderLoad`).
    pub fn parse(buffer: &[u8; NUV_FH_SIZE]) -> Self {
        Self {
            frame_type: buffer[0],
            compression: buffer[1],
            keyframe: buffer[2],
            filters: buffer[3],
            timecode: read_i32_le(&buffer[4..8]),
            length: read_i32_le(&buffer[8..12]),
        }
    }
}

/// 512-byte MythTV extended header (`extended_header_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NuvExtendedHeader {
    pub version: i32,
    pub video_fcc: VlcFourcc,
    pub audio_fcc: VlcFourcc,
    pub audio_sample_rate: i32,
    pub audio_bits_per_sample: i32,
    pub audio_channels: i32,
    pub audio_compression_ratio: i32,
    pub audio_quality: i32,
    pub rtjpeg_quality: i32,
    pub rtjpeg_luma_filter: i32,
    pub rtjpeg_chroma_filter: i32,
    pub lavc_bitrate: i32,
    pub lavc_qmin: i32,
    pub lavc_qmax: i32,
    pub lavc_maxqdiff: i32,
    pub seektable_offset: i64,
    pub keyframe_adjust_offset: i64,
}

impl NuvExtendedHeader {
    /// Parses a 512-byte extended header (`ExtendedHeaderLoad`).
    pub fn parse(buffer: &[u8; NUV_EXTENDED_HEADER_SIZE]) -> Self {
        Self {
            version: read_i32_le(&buffer[0..4]),
            video_fcc: VlcFourcc::from_bytes([buffer[4], buffer[5], buffer[6], buffer[7]]),
            audio_fcc: VlcFourcc::from_bytes([buffer[8], buffer[9], buffer[10], buffer[11]]),
            audio_sample_rate: read_i32_le(&buffer[12..16]),
            audio_bits_per_sample: read_i32_le(&buffer[16..20]),
            audio_channels: read_i32_le(&buffer[20..24]),
            audio_compression_ratio: read_i32_le(&buffer[24..28]),
            audio_quality: read_i32_le(&buffer[28..32]),
            rtjpeg_quality: read_i32_le(&buffer[32..36]),
            rtjpeg_luma_filter: read_i32_le(&buffer[36..40]),
            rtjpeg_chroma_filter: read_i32_le(&buffer[40..44]),
            lavc_bitrate: read_i32_le(&buffer[44..48]),
            lavc_qmin: read_i32_le(&buffer[48..52]),
            // Upstream nuv.c has a typo assigning i_lavc_qmin twice at 48 and 52;
            // offset 52 is lavc_qmax per the MythTV NUV specification.
            lavc_qmax: read_i32_le(&buffer[52..56]),
            lavc_maxqdiff: read_i32_le(&buffer[56..60]),
            seektable_offset: read_i64_le(&buffer[60..68]),
            keyframe_adjust_offset: read_i64_le(&buffer[68..76]),
        }
    }
}

/// Elementary stream descriptor created when opening a NUV file.
#[derive(Debug, Clone, PartialEq)]
pub struct NuvEsTrack {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub visible_width: i32,
    pub visible_height: i32,
    pub sar: VlcRational,
    pub audio_rate: i32,
    pub audio_bits_per_sample: i32,
    pub extra: Vec<u8>,
}

/// Output packet yielded by [`NuvDemuxer::demux`].
#[derive(Debug, Clone, PartialEq)]
pub struct NuvPacket {
    pub es_id: i32,
    pub category: EsCategory,
    pub frame: VlcFrame,
}

/// Result of a single [`NuvDemuxer::demux`] call.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxStep {
    /// An elementary stream packet was demuxed and dispatched.
    Packet {
        packet: NuvPacket,
        /// Updated PCR (`VLC_TICK_0 + pcr`) if the demuxer advanced PCR on this packet.
        pcr_updated: Option<VlcTick>,
    },
    /// A valid A/V frame was read, indexed/PCR-tracked, and discarded (unsupported compression
    /// or disabled elementary stream), corresponding to `block_Release` + `VLC_DEMUXER_SUCCESS`.
    Dropped {
        pcr_updated: Option<VlcTick>,
    },
    /// End of stream reached (`VLC_DEMUXER_EOF`).
    Eof,
}

/// Control queries supported by [`NuvDemuxer::control`] (`Control`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum NuvControl {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetNormalTime,
    GetTime,
    SetTime(VlcTick),
    GetLength,
    GetFps,
    GetMeta,
}

/// Response returned by [`NuvDemuxer::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum NuvControlValue {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Fps(f64),
    Ack,
}

/// Converts a video frame index and framerate to a `VlcTick` duration (`FrameToTime`).
pub fn frame_to_time(frame: i64, fps: f64) -> Option<VlcTick> {
    let value = (frame as f64) * (CLOCK_FREQ as f64) / fps;
    if !value.is_finite()
        || value < 0.0
        || value >= (VlcTick::MAX as f64)
        || (frame > 0 && value < 1.0)
    {
        return None;
    }
    Some(value as VlcTick)
}

/// Stateful NuppelVideo / MythTV NUV demuxer (`demux_sys_t` + `Open`/`Demux`/`Control`).
#[derive(Debug)]
pub struct NuvDemuxer<R> {
    stream: R,
    pub hdr: NuvHeader,
    pub exh: NuvExtendedHeader,
    pcr: VlcTick,
    es_video: Option<NuvEsTrack>,
    es_audio: Option<NuvEsTrack>,
    extra_f: Vec<u8>,
    idx: DemuxIndex,
    has_seektable_index: bool,
    seekable: bool,
    fh_buffer: [u8; NUV_FH_SIZE],
    total_length: VlcTick,
    first_frame_offset: u64,
    stream_size: u64,
    warnings: Vec<String>,
}

impl<R: Read + Seek> NuvDemuxer<R> {
    /// Opens a seekable NUV stream (`Open`).
    pub fn open(stream: R) -> VlcResult<Self> {
        Self::open_with_seekable(stream, true)
    }

    /// Opens a NUV stream with explicit `seekable` capability (`STREAM_CAN_SEEK`).
    pub fn open_with_seekable(mut stream: R, seekable: bool) -> VlcResult<Self> {
        let mut warnings = Vec::new();

        let stream_size = if seekable {
            let cur = stream
                .stream_position()
                .map_err(|e| VlcError::Io(e.to_string()))?;
            let end = stream
                .seek(SeekFrom::End(0))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            stream
                .seek(SeekFrom::Start(cur))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            end
        } else {
            0
        };

        // Check magic without advancing past the 72-byte main header.
        let mut peek = [0u8; 12];
        read_exact_checked(&mut stream, &mut peek)?;
        if !NuvHeader::is_valid_magic(&peek) {
            return Err(VlcError::Generic("not a NUV stream".into()));
        }

        // Reconstruct full 72-byte header starting with the 12 peeked bytes.
        let mut hdr_buf = [0u8; NUV_HEADER_SIZE];
        hdr_buf[..12].copy_from_slice(&peek);
        read_exact_checked(&mut stream, &mut hdr_buf[12..])?;
        let hdr = NuvHeader::parse(&hdr_buf)?;

        // Load 'D' codec extra-data frame.
        let mut fh_buffer = [0u8; NUV_FH_SIZE];
        let fh_d = read_frame_header(&mut stream, &mut fh_buffer)?;
        if fh_d.frame_type != b'D' {
            return Err(VlcError::Generic("expected 'D' frame after NUV header".into()));
        }

        let mut extra_f = Vec::new();
        if fh_d.length > 0 {
            let len = fh_d.length as usize;
            if fh_d.compression == b'F' || fh_d.compression == b'R' {
                extra_f.resize(len, 0);
                read_exact_checked(&mut stream, &mut extra_f)?;
            } else {
                warnings.push(format!(
                    "unsupported 'D' frame (c={})",
                    fh_d.compression as char
                ));
                skip_bytes(&mut stream, len)?;
            }
        }

        // Peek 1 byte for 'X' extended header.
        let mut x_peek = [0u8; 1];
        read_exact_checked(&mut stream, &mut x_peek)?;
        if x_peek[0] != b'X' {
            return Err(VlcError::Unsupported(
                "NUV without extended chunks is not supported".into(),
            ));
        }

        fh_buffer[0] = x_peek[0];
        read_exact_checked(&mut stream, &mut fh_buffer[1..])?;
        let fh_x = NuvFrameHeader::parse(&fh_buffer);
        if fh_x.length != NUV_EXTENDED_HEADER_SIZE as i32 {
            return Err(VlcError::Generic("invalid extended header length".into()));
        }

        let mut exh_buf = [0u8; NUV_EXTENDED_HEADER_SIZE];
        read_exact_checked(&mut stream, &mut exh_buf)?;
        let exh = NuvExtendedHeader::parse(&exh_buf);

        let mut idx = DemuxIndex::new();
        let mut has_seektable_index = false;
        let mut total_length: VlcTick = -1;

        if !seekable {
            warnings.push("stream is not seekable, skipping seektable".into());
        } else if let Err(err) = load_seektable(
            &mut stream,
            &hdr,
            &exh,
            &mut fh_buffer,
            &mut idx,
            &mut has_seektable_index,
            &mut total_length,
            &mut warnings,
        ) {
            has_seektable_index = false;
            warnings.push(format!("Seektable is broken, seek won't be accurate ({err})"));
        }

        let mut next_id = 0i32;
        let es_video = if hdr.video_blocks != 0 {
            let sar_num = (hdr.aspect * (hdr.height as f64)) as u32;
            let sar_den = hdr.width as u32;
            let track = NuvEsTrack {
                id: next_id,
                category: EsCategory::Video,
                codec: exh.video_fcc,
                width: hdr.width,
                height: hdr.height,
                visible_width: hdr.width,
                visible_height: hdr.height,
                sar: VlcRational::new(sar_num, sar_den),
                audio_rate: 0,
                audio_bits_per_sample: 0,
                extra: extra_f.clone(),
            };
            next_id += 1;
            Some(track)
        } else {
            None
        };

        let es_audio = if hdr.audio_blocks != 0 {
            let track = NuvEsTrack {
                id: next_id,
                category: EsCategory::Audio,
                codec: VLC_CODEC_MPGA,
                width: 0,
                height: 0,
                visible_width: 0,
                visible_height: 0,
                sar: VlcRational::default(),
                audio_rate: exh.audio_sample_rate,
                audio_bits_per_sample: exh.audio_bits_per_sample,
                extra: Vec::new(),
            };
            Some(track)
        } else {
            None
        };

        if hdr.text_blocks != 0 {
            warnings.push("text not yet supported".into());
        }

        let first_frame_offset = stream
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;

        Ok(Self {
            stream,
            hdr,
            exh,
            pcr: -1,
            es_video,
            es_audio,
            extra_f,
            idx,
            has_seektable_index,
            seekable,
            fh_buffer,
            total_length,
            first_frame_offset,
            stream_size,
            warnings,
        })
    }

    /// Returns the video elementary stream descriptor, if present.
    pub fn video_track(&self) -> Option<&NuvEsTrack> {
        self.es_video.as_ref()
    }

    /// Returns the audio elementary stream descriptor, if present.
    pub fn audio_track(&self) -> Option<&NuvEsTrack> {
        self.es_audio.as_ref()
    }

    /// Returns the codec extra data loaded from the `'D'` chunk, if any.
    pub fn extra_data(&self) -> &[u8] {
        &self.extra_f
    }

    /// Returns the current keyframe index.
    pub fn index(&self) -> &DemuxIndex {
        &self.idx
    }

    /// Returns `true` if the seektable index was loaded from the file.
    pub fn has_seektable_index(&self) -> bool {
        self.has_seektable_index
    }

    /// Returns non-fatal warnings collected during open/seektable parsing.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Returns the current PCR (`VLC_TICK_0 + pcr`) or `None` if unset.
    pub fn current_pcr(&self) -> Option<VlcTick> {
        if self.pcr < 0 {
            None
        } else {
            Some(VLC_TICK_0 + self.pcr)
        }
    }

    /// Reads and demuxes the next A/V packet (`Demux`).
    pub fn demux(&mut self) -> VlcResult<DemuxStep> {
        let fh = loop {
            let Ok(fh) = read_frame_header(&mut self.stream, &mut self.fh_buffer) else {
                return Ok(DemuxStep::Eof);
            };

            if fh.frame_type == b'A' || fh.frame_type == b'V' {
                break fh;
            }

            if fh.frame_type != b'R' && fh.length > 0 {
                skip_bytes(&mut self.stream, fh.length as usize)?;
            }
        };

        if fh.length < 0 {
            return Ok(DemuxStep::Eof);
        }

        let payload_len = fh.length as usize;
        let mut payload = vec![0u8; payload_len];
        if read_exact_checked(&mut self.stream, &mut payload).is_err() {
            return Ok(DemuxStep::Eof);
        }

        let dts = VLC_TICK_0 + NUV_TIMECODE_BASE + (fh.timecode as i64) * 1000;
        let pts = if fh.frame_type == b'V' {
            VLC_TICK_INVALID
        } else {
            dts
        };

        if fh.keyframe == 0 && !self.has_seektable_index {
            let tell = self
                .stream
                .stream_position()
                .map_err(|e| VlcError::Io(e.to_string()))?;
            self.idx.append(
                (fh.timecode as i64) * 1000,
                tell.saturating_sub(NUV_FH_SIZE as u64),
            );
        }

        let pcr_updated = if self.pcr < 0 || self.pcr < dts - VLC_TICK_0 {
            self.pcr = dts - VLC_TICK_0;
            Some(VLC_TICK_0 + self.pcr)
        } else {
            None
        };

        if fh.frame_type == b'A'
            && let Some(ref audio) = self.es_audio
        {
            if fh.compression == b'3' {
                let mut frame = VlcFrame::new(payload);
                frame.dts = dts;
                frame.pts = pts;
                return Ok(DemuxStep::Packet {
                    packet: NuvPacket {
                        es_id: audio.id,
                        category: EsCategory::Audio,
                        frame,
                    },
                    pcr_updated,
                });
            }
            return Ok(DemuxStep::Dropped { pcr_updated });
        }

        if fh.frame_type == b'V'
            && let Some(ref video) = self.es_video
        {
            if (b'0'..=b'3').contains(&fh.compression) {
                let mut with_fh = Vec::with_capacity(NUV_FH_SIZE + payload.len());
                with_fh.extend_from_slice(&self.fh_buffer);
                with_fh.extend_from_slice(&payload);
                payload = with_fh;
            }
            if fh.compression >= b'0' {
                let mut frame = VlcFrame::new(payload);
                frame.dts = dts;
                frame.pts = pts;
                return Ok(DemuxStep::Packet {
                    packet: NuvPacket {
                        es_id: video.id,
                        category: EsCategory::Video,
                        frame,
                    },
                    pcr_updated,
                });
            }
            return Ok(DemuxStep::Dropped { pcr_updated });
        }

        Ok(DemuxStep::Dropped { pcr_updated })
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control(&mut self, query: NuvControl) -> VlcResult<NuvControlValue> {
        match query {
            NuvControl::CanSeek => Ok(NuvControlValue::Bool(self.seekable)),
            NuvControl::GetPosition => {
                let pos = if self.total_length > 0 && self.pcr >= 0 {
                    let time = (self.pcr - NUV_TIMECODE_BASE).max(0);
                    ((time as f64) / (self.total_length as f64)).min(1.0)
                } else if self.stream_size > 0 {
                    let current = self.tell()? as f64;
                    current / (self.stream_size as f64)
                } else {
                    0.0
                };
                Ok(NuvControlValue::Position(pos))
            }
            NuvControl::SetPosition(f) => {
                self.pcr = -1;

                if self.total_length > 0 {
                    let t = ((self.total_length as f64) * f).round() as VlcTick;
                    if let Some(offset) = self.idx.convert_time(t) {
                        self.control_set_position(offset, false)?;
                        return Ok(NuvControlValue::Ack);
                    }
                }

                let approx_offset = ((self.stream_size as f64) * f).max(0.0) as u64;
                if let Some(offset) = self.idx.find_offset(approx_offset) {
                    self.control_set_position(offset, false)?;
                    return Ok(NuvControlValue::Ack);
                }

                let span = self.stream_size.saturating_sub(self.first_frame_offset) as f64;
                let offset = self.first_frame_offset + (span * f).max(0.0) as u64;
                self.control_set_position(offset, true)?;
                Ok(NuvControlValue::Ack)
            }
            NuvControl::GetNormalTime => {
                Ok(NuvControlValue::Tick(VLC_TICK_0 + NUV_TIMECODE_BASE))
            }
            NuvControl::GetTime => {
                let time = (self.pcr - NUV_TIMECODE_BASE).max(0);
                Ok(NuvControlValue::Tick(time))
            }
            NuvControl::SetTime(time) => {
                self.pcr = -1;
                if let Some(pos) = self.idx.convert_time(time) {
                    self.control_set_position(pos, false)?;
                    Ok(NuvControlValue::Ack)
                } else {
                    Err(VlcError::Generic("time position not found in index".into()))
                }
            }
            NuvControl::GetLength => {
                if self.total_length >= 0 {
                    return Ok(NuvControlValue::Tick(self.total_length));
                }
                let current = self.tell()?;
                if current > self.first_frame_offset {
                    let est = if self.pcr <= NUV_TIMECODE_BASE {
                        0
                    } else {
                        (((self.pcr - NUV_TIMECODE_BASE) as f64)
                            * ((self.stream_size.saturating_sub(self.first_frame_offset)) as f64)
                            / ((current - self.first_frame_offset) as f64))
                            as VlcTick
                    };
                    Ok(NuvControlValue::Tick(est))
                } else {
                    Err(VlcError::Generic("stream length unavailable".into()))
                }
            }
            NuvControl::GetFps => Ok(NuvControlValue::Fps(self.hdr.fps)),
            NuvControl::GetMeta => Err(VlcError::Unsupported("NUV metadata not supported".into())),
        }
    }

    fn tell(&mut self) -> VlcResult<u64> {
        self.stream
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn control_set_position(&mut self, offset: u64, guess: bool) -> VlcResult<()> {
        if self.seekable && !guess {
            self.stream
                .seek(SeekFrom::Start(offset))
                .map_err(|e| VlcError::Io(e.to_string()))?;
        } else {
            let current = self.tell()?;
            if offset <= current {
                return Err(VlcError::Generic(
                    "unable to seek, only forward seeking is possible".into(),
                ));
            }
        }

        loop {
            let tell = self.tell()?;
            if tell >= offset {
                break;
            }

            let fh = read_frame_header(&mut self.stream, &mut self.fh_buffer)?;

            if (fh.frame_type == b'A' || fh.frame_type == b'V')
                && fh.keyframe == 0
                && !self.has_seektable_index
            {
                self.idx.append((fh.timecode as i64) * 1000, tell);
            }

            if fh.frame_type != b'R' && fh.length > 0 {
                skip_bytes(&mut self.stream, fh.length as usize)?;
            }
        }

        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn load_seektable<R: Read + Seek>(
    stream: &mut R,
    hdr: &NuvHeader,
    exh: &NuvExtendedHeader,
    fh_buffer: &mut [u8; NUV_FH_SIZE],
    idx: &mut DemuxIndex,
    has_index: &mut bool,
    total_length: &mut VlcTick,
    warnings: &mut Vec<String>,
) -> VlcResult<()> {
    if exh.seektable_offset <= 0 {
        return Ok(());
    }

    let original_pos = stream
        .stream_position()
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let result = (|| -> VlcResult<()> {
        stream
            .seek(SeekFrom::Start(exh.seektable_offset as u64))
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let fh = read_frame_header(stream, fh_buffer)?;
        if fh.frame_type != b'Q' || fh.length < 12 {
            return Err(VlcError::Generic(format!(
                "invalid seektable, frame type={}",
                fh.frame_type as char
            )));
        }

        let mut seek_table = vec![0u8; fh.length as usize];
        read_exact_checked(stream, &mut seek_table)?;
        let seek_elements = fh.length / 12;

        let mut kfa_elements = 0i32;
        let mut kfa_table = Vec::new();
        if exh.keyframe_adjust_offset > 0 {
            stream
                .seek(SeekFrom::Start(exh.keyframe_adjust_offset as u64))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            let fh_k = read_frame_header(stream, fh_buffer)?;
            if fh_k.frame_type == b'K' && fh_k.length >= 8 {
                kfa_table.resize(fh_k.length as usize, 0);
                read_exact_checked(stream, &mut kfa_table)?;
                kfa_elements = fh_k.length / 8;
            }
        }

        if kfa_elements > 0 {
            warnings.push("untested keyframe adjust support".into());
        }

        let mut last_keyframe = 0i32;
        let mut frame = 0i32;
        let mut kfa_entry_id = 0i32;

        for j in 0..seek_elements {
            let base = (j as usize) * 12;
            let entry = &seek_table[base..base + 12];
            let keyframe = read_i32_le(&entry[8..12]);

            if keyframe < 0 || keyframe < last_keyframe {
                return Err(VlcError::Generic(format!(
                    "broken index with keyframe value {keyframe}"
                )));
            }

            let keyframe_delta = keyframe
                .checked_sub(last_keyframe)
                .ok_or_else(|| VlcError::Generic("keyframe delta overflow".into()))?;
            let frame_delta = keyframe_delta
                .checked_mul(hdr.keyframe_distance)
                .ok_or_else(|| VlcError::Generic("frame delta overflow".into()))?;
            frame = frame
                .checked_add(frame_delta)
                .ok_or_else(|| VlcError::Generic("frame number overflow".into()))?;

            if kfa_entry_id < kfa_elements {
                let kbase = (kfa_entry_id as usize) * 8;
                let kfa_adjust = read_i32_le(&kfa_table[kbase..kbase + 4]);
                let kfa_keyframe = read_i32_le(&kfa_table[kbase + 4..kbase + 8]);
                if kfa_keyframe == j {
                    if kfa_adjust < frame {
                        frame = frame.checked_sub(kfa_adjust).ok_or_else(|| {
                            VlcError::Generic("broken keyframe adjustment".into())
                        })?;
                    } else {
                        frame = 0;
                    }
                    kfa_entry_id += 1;
                }
            }

            let offset = read_i64_le(&entry[0..8]);
            if !((offset == 0 && frame != 0) || offset < 0) {
                let time = frame_to_time(frame as i64, hdr.fps).ok_or_else(|| {
                    VlcError::Generic("index timestamp is out of range".into())
                })?;
                idx.append(time, offset as u64);
            }

            last_keyframe = keyframe;
        }

        *has_index = !idx.is_empty();

        match frame_to_time((frame as i64) + 1, hdr.fps) {
            Some(len) => *total_length = len,
            None => {
                *total_length = -1;
                return Err(VlcError::Generic("total time is out of range".into()));
            }
        }

        Ok(())
    })();

    // Always restore original stream position even when seektable load fails.
    stream
        .seek(SeekFrom::Start(original_pos))
        .map_err(|e| VlcError::Io(e.to_string()))?;

    result
}

fn read_frame_header<R: Read>(
    stream: &mut R,
    fh_buffer: &mut [u8; NUV_FH_SIZE],
) -> VlcResult<NuvFrameHeader> {
    read_exact_checked(stream, fh_buffer)?;
    Ok(NuvFrameHeader::parse(fh_buffer))
}

fn read_exact_checked<R: Read>(stream: &mut R, buf: &mut [u8]) -> VlcResult<()> {
    stream.read_exact(buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            VlcError::Eof
        } else {
            VlcError::Io(e.to_string())
        }
    })
}

fn skip_bytes<R: Read>(stream: &mut R, mut len: usize) -> VlcResult<()> {
    let mut scratch = [0u8; 4096];
    while len > 0 {
        let chunk = len.min(scratch.len());
        read_exact_checked(stream, &mut scratch[..chunk])?;
        len -= chunk;
    }
    Ok(())
}

#[inline]
fn read_i32_le(b: &[u8]) -> i32 {
    i32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

#[inline]
fn read_i64_le(b: &[u8]) -> i64 {
    i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

#[inline]
fn read_f64_le(b: &[u8]) -> f64 {
    f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn push_frame_header(
        out: &mut Vec<u8>,
        frame_type: u8,
        compression: u8,
        keyframe: u8,
        filters: u8,
        timecode: i32,
        length: i32,
    ) {
        out.push(frame_type);
        out.push(compression);
        out.push(keyframe);
        out.push(filters);
        out.extend_from_slice(&timecode.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
    }

    fn build_synthetic_nuv(with_seektable: bool) -> Vec<u8> {
        let mut data = Vec::new();

        // 72-byte main header
        let mut hdr = [0u8; NUV_HEADER_SIZE];
        hdr[..12].copy_from_slice(b"MythTVVideo\0");
        hdr[12..17].copy_from_slice(b"0.07\0");
        hdr[20..24].copy_from_slice(&640i32.to_le_bytes());
        hdr[24..28].copy_from_slice(&480i32.to_le_bytes());
        hdr[28..32].copy_from_slice(&640i32.to_le_bytes());
        hdr[32..36].copy_from_slice(&480i32.to_le_bytes());
        hdr[36] = b'P';
        hdr[40..48].copy_from_slice(&1.0f64.to_le_bytes());
        hdr[48..56].copy_from_slice(&25.0f64.to_le_bytes());
        hdr[56..60].copy_from_slice(&1i32.to_le_bytes()); // video_blocks
        hdr[60..64].copy_from_slice(&1i32.to_le_bytes()); // audio_blocks
        hdr[64..68].copy_from_slice(&0i32.to_le_bytes()); // text_blocks
        hdr[68..72].copy_from_slice(&30i32.to_le_bytes()); // keyframe_distance
        data.extend_from_slice(&hdr);

        // 'D' frame with libavcodec extra data ('F')
        let extra = [0xDE, 0xAD, 0xBE, 0xEF];
        push_frame_header(&mut data, b'D', b'F', 0, 0, 0, extra.len() as i32);
        data.extend_from_slice(&extra);

        // 'X' extended header frame (512 bytes)
        push_frame_header(
            &mut data,
            b'X',
            0,
            0,
            0,
            0,
            NUV_EXTENDED_HEADER_SIZE as i32,
        );
        let exh_pos = data.len();
        let mut exh = [0u8; NUV_EXTENDED_HEADER_SIZE];
        exh[0..4].copy_from_slice(&1i32.to_le_bytes());
        exh[4..8].copy_from_slice(b"DIVX");
        exh[8..12].copy_from_slice(b"LAME");
        exh[12..16].copy_from_slice(&48_000i32.to_le_bytes());
        exh[16..20].copy_from_slice(&16i32.to_le_bytes());
        exh[20..24].copy_from_slice(&2i32.to_le_bytes());
        data.extend_from_slice(&exh);

        // First media offset
        let frame0_offset = data.len() as i64;
        // 'R' seekpoint (zero-length payload skipped in Demux)
        push_frame_header(&mut data, b'R', 0, 0, 0, 0, 99);
        // 'V' RTJPEG frame ('1') keyframe at 40ms
        let v_payload = [1u8, 2, 3, 4, 5];
        push_frame_header(
            &mut data,
            b'V',
            b'1',
            0,
            NUV_FILTER_GAUSS_16,
            40,
            v_payload.len() as i32,
        );
        data.extend_from_slice(&v_payload);

        // 'A' MP3 frame ('3') at 60ms
        let frame1_offset = data.len() as i64;
        let a_payload = [0xAAu8, 0xBB, 0xCC];
        push_frame_header(&mut data, b'A', b'3', 0, 0, 60, a_payload.len() as i32);
        data.extend_from_slice(&a_payload);

        if with_seektable {
            let seektable_offset = data.len() as i64;
            // 2 seektable entries (24 bytes)
            push_frame_header(&mut data, b'Q', 0, 0, 0, 0, 24);
            data.extend_from_slice(&frame0_offset.to_le_bytes());
            data.extend_from_slice(&0i32.to_le_bytes());
            data.extend_from_slice(&frame1_offset.to_le_bytes());
            data.extend_from_slice(&1i32.to_le_bytes());

            let kfa_offset = data.len() as i64;
            // 1 keyframe adjust entry: adjust 5 frames on seek entry 1
            push_frame_header(&mut data, b'K', 0, 0, 0, 0, 8);
            data.extend_from_slice(&5i32.to_le_bytes());
            data.extend_from_slice(&1i32.to_le_bytes());

            // Patch seektable_offset & keyframe_adjust_offset into 'X' header
            data[exh_pos + 60..exh_pos + 68].copy_from_slice(&seektable_offset.to_le_bytes());
            data[exh_pos + 68..exh_pos + 76].copy_from_slice(&kfa_offset.to_le_bytes());
        }

        data
    }

    #[test]
    fn header_validation_and_frame_to_time() {
        assert!(NuvHeader::is_valid_magic(b"MythTVVideo\0"));
        assert!(NuvHeader::is_valid_magic(b"NuppelVideo\0"));
        assert!(!NuvHeader::is_valid_magic(b"InvalidHdr0\0"));

        let mut bad = [0u8; NUV_HEADER_SIZE];
        bad[..12].copy_from_slice(b"NuppelVideo\0");
        bad[48..56].copy_from_slice(&0.0f64.to_le_bytes()); // fps == 0 invalid
        assert!(NuvHeader::parse(&bad).is_err());

        assert_eq!(frame_to_time(0, 25.0), Some(0));
        assert_eq!(frame_to_time(25, 25.0), Some(CLOCK_FREQ));
        assert_eq!(frame_to_time(1, f64::INFINITY), None);
        assert_eq!(frame_to_time(-1, 25.0), None);
    }

    #[test]
    fn demux_index_lookup_and_nearest() {
        let mut idx = DemuxIndex::new();
        assert_eq!(idx.convert_time(100), None);
        assert_eq!(idx.find_offset(100), None);

        idx.append(1_000_000, 100);
        idx.append(2_000_000, 500);
        idx.append(2_000_000, 600); // duplicate time ignored
        idx.append(3_000_000, 900);
        assert_eq!(idx.len(), 3);

        assert_eq!(idx.convert_time(500_000), Some(100));
        assert_eq!(idx.convert_time(1_400_000), Some(100));
        assert_eq!(idx.convert_time(1_600_000), Some(500));
        assert_eq!(idx.convert_time(4_000_000), Some(900));

        assert_eq!(idx.find_offset(50), Some(100));
        assert_eq!(idx.find_offset(650), Some(500));
        assert_eq!(idx.find_offset(800), Some(900));
        assert_eq!(idx.find_offset(901), None);
    }

    #[test]
    fn open_demux_seektable_and_controls() {
        let bytes = build_synthetic_nuv(true);
        let mut demux = NuvDemuxer::open(Cursor::new(bytes)).expect("open synthetic NUV");

        assert!(demux.has_seektable_index());
        // Seektable had frame 0 and frame 30 adjusted by -5 => frame 25; total_length = frame 26 @ 25fps
        assert_eq!(
            demux.control(NuvControl::GetLength).unwrap(),
            NuvControlValue::Tick(frame_to_time(26, 25.0).unwrap())
        );
        assert_eq!(
            demux.control(NuvControl::GetFps).unwrap(),
            NuvControlValue::Fps(25.0)
        );
        assert_eq!(
            demux.control(NuvControl::GetNormalTime).unwrap(),
            NuvControlValue::Tick(VLC_TICK_0 + NUV_TIMECODE_BASE)
        );

        let vtrack = demux.video_track().unwrap();
        assert_eq!(vtrack.codec, VlcFourcc::from_bytes(*b"DIVX"));
        assert_eq!(vtrack.extra, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        let atrack = demux.audio_track().unwrap();
        assert_eq!(atrack.codec, VLC_CODEC_MPGA);
        assert_eq!(atrack.audio_rate, 48_000);

        // First packet should skip 'R' and yield RTJPEG 'V' with 12-byte fh_buffer prepended
        match demux.demux().unwrap() {
            DemuxStep::Packet { packet, pcr_updated } => {
                assert_eq!(packet.category, EsCategory::Video);
                assert_eq!(packet.frame.pts, VLC_TICK_INVALID);
                assert_eq!(packet.frame.dts, VLC_TICK_0 + NUV_TIMECODE_BASE + 40_000);
                assert_eq!(packet.frame.data.len(), NUV_FH_SIZE + 5);
                assert_eq!(packet.frame.data[0], b'V');
                assert_eq!(&packet.frame.data[NUV_FH_SIZE..], &[1, 2, 3, 4, 5]);
                assert_eq!(pcr_updated, Some(VLC_TICK_0 + NUV_TIMECODE_BASE + 40_000));
            }
            other => panic!("expected video packet, got {other:?}"),
        }

        // Second packet yields MP3 'A'
        match demux.demux().unwrap() {
            DemuxStep::Packet { packet, .. } => {
                assert_eq!(packet.category, EsCategory::Audio);
                assert_eq!(packet.frame.pts, packet.frame.dts);
                assert_eq!(packet.frame.data, vec![0xAA, 0xBB, 0xCC]);
            }
            other => panic!("expected audio packet, got {other:?}"),
        }

        assert_eq!(
            demux.control(NuvControl::GetTime).unwrap(),
            NuvControlValue::Tick(60_000)
        );

        // Seek back to time 0 via index and verify we receive the video frame again
        demux.control(NuvControl::SetTime(0)).unwrap();
        match demux.demux().unwrap() {
            DemuxStep::Packet { packet, .. } => {
                assert_eq!(packet.category, EsCategory::Video);
            }
            other => panic!("expected video packet after seek, got {other:?}"),
        }
    }

    #[test]
    fn non_seekable_forward_seek_only() {
        let bytes = build_synthetic_nuv(false);
        let mut demux = NuvDemuxer::open_with_seekable(Cursor::new(bytes), false)
            .expect("open non-seekable NUV");

        assert_eq!(
            demux.control(NuvControl::CanSeek).unwrap(),
            NuvControlValue::Bool(false)
        );
        assert!(!demux.has_seektable_index());

        // Demux first packet, then verify backward SetTime fails
        assert!(matches!(demux.demux().unwrap(), DemuxStep::Packet { .. }));
        assert!(demux.control(NuvControl::SetTime(0)).is_err());
    }
}
