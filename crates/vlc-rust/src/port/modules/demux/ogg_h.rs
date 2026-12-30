//! Ogg stream demux module definitions (`modules/demux/ogg.h`).
//!
//! Ported from `videolan/vlc` (`modules/demux/ogg.h`).
//!
//! Copyright (C) 2001-2010 VLC authors and VideoLAN
//!
//! Authors: Gildas Bazin <gbazin@netcourrier.com>
//!          Andre Pang <Andre.Pang@csiro.au> (Annodex support)
//!          Gabriel Finch <salsaman@gmail.com> (moved from ogg.c to ogg.h)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;

use crate::prelude::*;

/* Some defines from OggDS http://svn.xiph.org/trunk/oggds/ */

/// OggDS header packet flag (`PACKET_TYPE_HEADER`).
pub const PACKET_TYPE_HEADER: u8 = 0x01;
/// OggDS packet type bitmask (`PACKET_TYPE_BITS`).
pub const PACKET_TYPE_BITS: u8 = 0x07;
/// OggDS packet length low-two-bits mask (`PACKET_LEN_BITS01`).
pub const PACKET_LEN_BITS01: u8 = 0xc0;
/// OggDS packet length bit-2 mask (`PACKET_LEN_BITS2`).
pub const PACKET_LEN_BITS2: u8 = 0x02;
/// OggDS syncpoint / keyframe flag (`PACKET_IS_SYNCPOINT`).
pub const PACKET_IS_SYNCPOINT: u8 = 0x08;

/// OggDS timebase resolution in ticks per second (100 ns units, `OGGDS_RESOLUTION`).
pub const OGGDS_RESOLUTION: i64 = 10_000_000;

/// Keyframe seek index entry (`struct oggseek_index_entry` / `demux_index_entry_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DemuxIndexEntry {
    /// Highest granule timestamp for Theora or sync frame value for Dirac.
    pub value: VlcTick,
    /// Absolute byte offset of the Ogg page in the stream.
    pub pagepos: i64,
}

/// C-compatible alias for [`DemuxIndexEntry`].
pub type demux_index_entry_t = DemuxIndexEntry;

/// Queued backup frame entry (`struct backup_queue` / `backup_queue_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BackupQueue {
    pub block: Option<VlcFrame>,
    pub duration: VlcTick,
}

/// C-compatible alias for [`BackupQueue`].
pub type backup_queue_t = BackupQueue;

/// Opaque elementary stream output identifier (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Elementary stream format descriptor (`es_format_t` subset needed by Ogg demuxing).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub extra_languages: Vec<String>,
    pub frame_rate: VlcRational,
    pub audio_rate: u32,
    pub audio_channels: u8,
    pub audio_bitspersample: u32,
    pub video_width: u32,
    pub video_height: u32,
    pub video_visible_width: u32,
    pub video_visible_height: u32,
    pub video_sar: VlcRational,
}

impl EsFormat {
    /// Creates an initialized elementary stream format for the given category and codec.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            id: -1,
            profile: -1,
            level: -1,
            frame_rate: VlcRational::new(0, 1),
            video_sar: VlcRational::new(1, 1),
            ..Self::default()
        }
    }
}

/// Incremental rational timestamp accumulator (`date_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    /// Initializes a `DateState` with the given clock rate (`divider_num / divider_den`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the current tick timestamp and clears any fractional remainder (`date_Set`).
    pub fn set(&mut self, date: VlcTick) {
        self.date = date;
        self.remainder = 0;
    }

    /// Returns the current tick timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }
}

/// Seekpoint / chapter marker (`seekpoint_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Seekpoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

/// Embedded input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Raw Ogg page container (`ogg_page`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OggPage {
    pub header: Vec<u8>,
    pub body: Vec<u8>,
}

impl OggPage {
    /// Returns the Ogg stream structure version byte from the page header.
    pub fn version(&self) -> Option<u8> {
        self.header.get(4).copied()
    }

    /// Returns `true` if the page continues a packet from the previous page.
    pub fn continued(&self) -> bool {
        self.header.get(5).is_some_and(|&f| (f & 0x01) != 0)
    }

    /// Returns `true` if the Beginning-Of-Stream (BOS) flag is set.
    pub fn bos(&self) -> bool {
        self.header.get(5).is_some_and(|&f| (f & 0x02) != 0)
    }

    /// Returns `true` if the End-Of-Stream (EOS) flag is set.
    pub fn eos(&self) -> bool {
        self.header.get(5).is_some_and(|&f| (f & 0x04) != 0)
    }

    /// Reads the 64-bit little-endian granule position from the page header.
    pub fn granulepos(&self) -> Option<i64> {
        let bytes: [u8; 8] = self.header.get(6..14)?.try_into().ok()?;
        Some(i64::from_le_bytes(bytes))
    }

    /// Reads the 32-bit little-endian stream serial number from the page header.
    pub fn serialno(&self) -> Option<i32> {
        let bytes: [u8; 4] = self.header.get(14..18)?.try_into().ok()?;
        Some(i32::from_le_bytes(bytes))
    }

    /// Reads the 32-bit little-endian page sequence number from the page header.
    pub fn pageno(&self) -> Option<u32> {
        let bytes: [u8; 4] = self.header.get(18..22)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    }

    /// Total byte length of the Ogg page (`header.len() + body.len()`).
    pub fn len(&self) -> usize {
        self.header.len() + self.body.len()
    }

    /// Returns `true` if both header and body are empty.
    pub fn is_empty(&self) -> bool {
        self.header.is_empty() && self.body.is_empty()
    }
}

/// Logical bitstream packet reassembly state (`ogg_stream_state`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggStreamState {
    pub body_data: Vec<u8>,
    pub lacing_vals: Vec<i32>,
    pub granule_vals: Vec<i64>,
    pub lacing_packet: usize,
    pub lacing_returned: usize,
    pub header: [u8; 282],
    pub header_fill: usize,
    pub e_o_s: bool,
    pub b_o_s: bool,
    pub serialno: i32,
    pub pageno: i64,
    pub packetno: i64,
    pub granulepos: i64,
}

impl Default for OggStreamState {
    fn default() -> Self {
        Self {
            body_data: Vec::new(),
            lacing_vals: Vec::new(),
            granule_vals: Vec::new(),
            lacing_packet: 0,
            lacing_returned: 0,
            header: [0u8; 282],
            header_fill: 0,
            e_o_s: false,
            b_o_s: false,
            serialno: 0,
            pageno: 0,
            packetno: 0,
            granulepos: 0,
        }
    }
}

impl OggStreamState {
    /// Creates a new stream state bound to `serialno`.
    pub fn new(serialno: i32) -> Self {
        Self {
            serialno,
            ..Self::default()
        }
    }

    /// Resets stream buffers and sequence counters while preserving `serialno`.
    pub fn reset(&mut self) {
        self.body_data.clear();
        self.lacing_vals.clear();
        self.granule_vals.clear();
        self.lacing_packet = 0;
        self.lacing_returned = 0;
        self.header = [0u8; 282];
        self.header_fill = 0;
        self.e_o_s = false;
        self.b_o_s = false;
        self.pageno = 0;
        self.packetno = 0;
        self.granulepos = 0;
    }
}

/// Physical bitstream synchronization state (`ogg_sync_state`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggSyncState {
    pub data: Vec<u8>,
    pub returned: usize,
    pub unsynced: bool,
    pub headerbytes: usize,
    pub bodybytes: usize,
}

impl OggSyncState {
    /// Clears buffered bytes and resets synchronization state (`ogg_sync_reset`).
    pub fn reset(&mut self) {
        self.data.clear();
        self.returned = 0;
        self.unsynced = false;
        self.headerbytes = 0;
        self.bodybytes = 0;
    }
}

/// Page classification for a logical stream (`logical_stream_s::page_type`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub enum OggPageType {
    #[default]
    Header,
    First,
    Other,
}

/// Codec-specific state for a logical Ogg stream (`logical_stream_s::special`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LogicalStreamSpecial {
    #[default]
    None,
    Vorbis {
        has_info: bool,
        channels: u8,
        rate: u32,
        comments: Vec<String>,
        headers_flags: i32,
        prev_blocksize: i32,
    },
    Kate {
        /// Number of header packets advertised in the Kate ID header.
        num_headers: i32,
    },
    Dirac {
        interlaced: bool,
        old: bool,
    },
    Speex {
        framesize: i32,
        framesperpacket: i32,
    },
    Flac {
        old: bool,
    },
}

/// Ogg Skeleton stream metadata and keyframe index (`struct ogg_skeleton_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggSkeleton {
    pub messages: Vec<String>,
    pub index: Vec<u8>,
    /// Number of keyframe index entries encoded in `index`.
    pub i_index: u64,
    /// Time denominator (`i_indexstampden`).
    pub i_indexstampden: i64,
    /// First sample time numerator (`i_indexfirstnum`).
    pub i_indexfirstnum: i64,
    /// Last sample time numerator (`i_indexlastnum`).
    pub i_indexlastnum: i64,
}

/// C-compatible alias for [`OggSkeleton`].
pub type ogg_skeleton_t = OggSkeleton;

/// Logical elementary stream state inside an Ogg physical stream (`logical_stream_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LogicalStream {
    /// Logical stream of packets (`os`).
    pub os: OggStreamState,
    /// Current elementary stream format (`fmt`).
    pub fmt: EsFormat,
    /// Previous ES format kept for reuse across chained boundaries (`fmt_old`).
    pub fmt_old: EsFormat,
    /// Registered elementary stream output ID (`p_es`).
    pub p_es: Option<EsOutId>,
    /// Interpolated/derived DTS clock (`dts`).
    pub dts: DateState,
    /// `true` if granule position denotes the end of packet (`b_contiguous`).
    pub b_contiguous: bool,
    /// `true` if DTS interpolation failed (`b_interpolation_failed`).
    pub b_interpolation_failed: bool,

    pub i_serial_no: i32,

    /* Header backup for decoder re-initialization */
    pub b_force_backup: bool,
    pub i_packets_backup: i32,
    pub i_extra_headers_packets: i32,
    pub headers: Vec<u8>,
    /// First granule offset (`i_granulepos_offset`).
    pub i_granulepos_offset: i64,

    /// Program clock reference derived from the previous granulepos (`i_pcr`).
    pub i_pcr: VlcTick,

    /* Misc state */
    pub b_initializing: bool,
    pub b_finished: bool,
    pub b_oggds: bool,
    pub i_granule_shift: i32,
    pub i_next_block_flags: i32,

    /// Opus pre-skip sample count (`i_pre_skip`).
    pub i_pre_skip: usize,
    pub page_type: OggPageType,

    /// Offset of first keyframe for Theora (0 or 1 depending on version).
    pub i_first_frame_index: i8,

    /// Keyframe index for seeking, populated as keyframes are discovered (`idx`).
    pub idx: Vec<DemuxIndexEntry>,

    /// Associated Skeleton stream data (`p_skel`).
    pub p_skel: Option<OggSkeleton>,

    /// Number of frames to skip after a seek (`i_skip_frames`).
    pub i_skip_frames: u32,

    /// Data start offset (absolute) in bytes (`i_data_start`).
    pub i_data_start: i64,

    /// Annodex secondary header packet count (`i_secondary_header_packets`).
    pub i_secondary_header_packets: i32,

    /// Blocks queued while track PCR is not yet known (`queue`).
    pub queue: VecDeque<VlcFrame>,

    /// Codec-specific per-stream state (`special`).
    pub special: LogicalStreamSpecial,
}

/// C-compatible alias for [`LogicalStream`].
pub type logical_stream_t = LogicalStream;

impl Default for LogicalStream {
    fn default() -> Self {
        Self {
            os: OggStreamState::default(),
            fmt: EsFormat::default(),
            fmt_old: EsFormat::default(),
            p_es: None,
            dts: DateState::default(),
            b_contiguous: false,
            b_interpolation_failed: false,
            i_serial_no: 0,
            b_force_backup: false,
            i_packets_backup: 0,
            i_extra_headers_packets: 0,
            headers: Vec::new(),
            i_granulepos_offset: 0,
            i_pcr: VLC_TICK_INVALID,
            b_initializing: true,
            b_finished: false,
            b_oggds: false,
            i_granule_shift: 0,
            i_next_block_flags: 0,
            i_pre_skip: 0,
            page_type: OggPageType::Header,
            i_first_frame_index: 0,
            idx: Vec::new(),
            p_skel: None,
            i_skip_frames: 0,
            i_data_start: 0,
            i_secondary_header_packets: 0,
            queue: VecDeque::new(),
            special: LogicalStreamSpecial::None,
        }
    }
}

impl LogicalStream {
    /// Creates a new logical stream initialized with `serial_no`.
    pub fn new(serial_no: i32) -> Self {
        Self {
            os: OggStreamState::new(serial_no),
            i_serial_no: serial_no,
            ..Self::default()
        }
    }

    /// Queries Skeleton keyframe index bounds for `time`, returning [`SkeletonBounds`] if covered.
    pub fn skeleton_bounds(&self, time: VlcTick) -> Option<SkeletonBounds> {
        let mut lower = -1;
        let mut upper = -1;
        let exact = ogg_get_bounds_using_skeleton_index(self, time, &mut lower, &mut upper);
        if exact || lower >= 0 || upper >= 0 {
            Some(SkeletonBounds {
                lower,
                upper,
                exact_match: exact,
            })
        } else {
            None
        }
    }
}

/// Skeleton specification version (`demux_sys_t::skeleton`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SkeletonVersion {
    pub major: u16,
    pub minor: u16,
}

/// Top-level Ogg demuxer state (`demux_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxSys {
    /// Sync and verify incoming physical bitstream (`oy`).
    pub oy: OggSyncState,

    /// Total number of declared streams, including unsupported ones (`i_declared_streams`).
    pub i_declared_streams: i32,
    /// Effectively created logical streams with ES (`pp_stream`).
    pub streams: Vec<LogicalStream>,
    /// Index into `streams` for the Skeleton stream, if present (`p_skelstream`).
    pub skel_stream_idx: Option<usize>,
    /// Retained old logical stream to avoid recreation across chains (`p_old_stream`).
    pub p_old_stream: Option<Box<LogicalStream>>,

    /// Program clock reference derived from sub-streams (`i_pcr`).
    pub i_pcr: VlcTick,
    pub i_nzpcr_offset: VlcTick,

    /// New stream or starting from a chained boundary (`b_chained_boundary`).
    pub b_chained_boundary: bool,

    /* Bitrate */
    pub i_bitrate: i32,
    pub b_partial_bitrate: bool,

    /// After reading all headers, the first data page is buffered ready to use (`b_page_waiting`).
    pub b_page_waiting: bool,

    /// Total frames in video stream (`i_total_frames`).
    pub i_total_frames: i64,

    /// Total length of input in bytes (`i_total_bytes`).
    pub i_total_bytes: i64,

    /// Current read byte offset in input (`i_input_position`).
    pub i_input_position: i64,

    /// Current Ogg page being parsed (`current_page`).
    pub current_page: OggPage,

    /* Metadata & seekpoints */
    pub p_meta: Option<VlcMeta>,
    pub cur_seekpoint: i32,
    pub seekpoints: Vec<Seekpoint>,
    pub updates: u32,

    /// Skeleton stream version (`skeleton`).
    pub skeleton: SkeletonVersion,

    /// Embedded attachments (`attachments`).
    pub attachments: Vec<InputAttachment>,

    /* Preparsing state */
    pub b_preparsing_done: bool,
    pub b_es_created: bool,

    /// Total duration if known, `0` (`VLC_TICK_INVALID`) otherwise (`i_length`).
    pub i_length: VlcTick,

    pub b_slave: bool,
}

/// C-compatible alias for [`DemuxSys`].
pub type demux_sys_t = DemuxSys;

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            oy: OggSyncState::default(),
            i_declared_streams: 0,
            streams: Vec::new(),
            skel_stream_idx: None,
            p_old_stream: None,
            i_pcr: VLC_TICK_INVALID,
            i_nzpcr_offset: VLC_TICK_INVALID,
            b_chained_boundary: false,
            i_bitrate: 0,
            b_partial_bitrate: false,
            b_page_waiting: false,
            i_total_frames: 0,
            i_total_bytes: 0,
            i_input_position: 0,
            current_page: OggPage::default(),
            p_meta: None,
            cur_seekpoint: 0,
            seekpoints: Vec::new(),
            updates: 0,
            skeleton: SkeletonVersion::default(),
            attachments: Vec::new(),
            b_preparsing_done: false,
            b_es_created: false,
            i_length: VLC_TICK_INVALID,
            b_slave: false,
        }
    }
}

impl DemuxSys {
    /// Creates a new zero/default-initialized Ogg demuxer state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of active logical streams (`i_streams`).
    pub fn i_streams(&self) -> usize {
        self.streams.len()
    }

    /// Finds a logical stream by its serial number.
    pub fn find_stream(&self, serial_no: i32) -> Option<&LogicalStream> {
        self.streams.iter().find(|s| s.i_serial_no == serial_no)
    }

    /// Finds a mutable logical stream by its serial number.
    pub fn find_stream_mut(&mut self, serial_no: i32) -> Option<&mut LogicalStream> {
        self.streams.iter_mut().find(|s| s.i_serial_no == serial_no)
    }
}

/// Result of querying Skeleton keyframe bounds (`Ogg_GetBoundsUsingSkeletonIndex`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SkeletonBounds {
    pub lower: i64,
    pub upper: i64,
    pub exact_match: bool,
}

/// Unpacks a 7-bit little-endian variable-length integer used in Ogg Skeleton indexes
/// (`Read7BitsVariableLE`).
///
/// Each byte contributes its lower 7 bits in little-endian order; the integer terminates on
/// the first byte whose high bit (`0x80`) is set (or at the end of `buf`). Returns the
/// decoded `u64` value and the remaining unread slice.
pub fn read_7bits_variable_le(buf: &[u8]) -> (u64, &[u8]) {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    let mut consumed: usize = 0;

    for &byte in buf {
        let low = u64::from(byte & 0x7F);
        if shift < 64 {
            value |= low << shift;
        }
        shift = shift.saturating_add(7);
        consumed += 1;
        if (byte & 0x80) == 0x80 {
            break;
        }
    }

    (value, &buf[consumed..])
}

/// C-name alias for [`read_7bits_variable_le`].
#[inline]
pub fn Read7BitsVariableLE(buf: &[u8]) -> (u64, &[u8]) {
    read_7bits_variable_le(buf)
}

/// Looks up lower and upper byte offsets for `time` using the stream's Ogg Skeleton index
/// (`Ogg_GetBoundsUsingSkeletonIndex`).
///
/// Writes the bracketing byte positions into `lower` and `upper` when `time` falls within
/// the indexed range and an entry with `entry_time >= time` is found. Returns `true` if
/// `time` matches a Skeleton keyframe timestamp exactly, and `false` otherwise.
pub fn ogg_get_bounds_using_skeleton_index(
    stream: &LogicalStream,
    time: VlcTick,
    lower: &mut i64,
    upper: &mut i64,
) -> bool {
    let Some(skel) = stream.p_skel.as_ref() else {
        return false;
    };
    if skel.index.is_empty() || time == VLC_TICK_INVALID {
        return false;
    }

    let rel_time = i128::from(time.saturating_sub(VLC_TICK_0));
    let den = i128::from(skel.i_indexstampden);
    let first_time = i128::from(skel.i_indexfirstnum) * den;
    let last_time = i128::from(skel.i_indexlastnum) * den;

    /* Validate range */
    if rel_time < first_time || rel_time > last_time {
        return false;
    }

    /* Then lookup its index */
    let mut cursor: &[u8] = &skel.index;
    let mut cur_pos: i64 = 0;
    let mut cur_time: VlcTick = 0;
    let mut prev_pos: i64 = -1;
    let mut keypoints_found: u64 = 0;

    while !cursor.is_empty() && keypoints_found < skel.i_index {
        let (pos_delta, after_pos) = read_7bits_variable_le(cursor);
        cursor = after_pos;
        let Ok(pos_delta_i64) = i64::try_from(pos_delta) else {
            break;
        };
        let Some(next_pos) = cur_pos.checked_add(pos_delta_i64) else {
            break;
        };
        cur_pos = next_pos;

        let (time_delta, after_time) = read_7bits_variable_le(cursor);
        cursor = after_time;
        let Ok(time_delta_i64) = i64::try_from(time_delta) else {
            break;
        };
        let Some(time_inc) = time_delta_i64.checked_mul(skel.i_indexstampden) else {
            break;
        };
        let Some(next_time) = cur_time.checked_add(time_inc) else {
            break;
        };
        cur_time = next_time;

        if cur_pos < 0 || cur_time < 0 {
            break;
        }

        keypoints_found += 1;

        if rel_time <= i128::from(cur_time) {
            *lower = prev_pos;
            *upper = cur_pos;
            return rel_time == i128::from(cur_time);
        }
        prev_pos = cur_pos;
    }

    false
}

/// C-name alias for [`ogg_get_bounds_using_skeleton_index`].
#[inline]
pub fn Ogg_GetBoundsUsingSkeletonIndex(
    stream: &LogicalStream,
    time: VlcTick,
    lower: &mut i64,
    upper: &mut i64,
) -> bool {
    ogg_get_bounds_using_skeleton_index(stream, time, lower, upper)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_7bits_le(mut val: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let mut b = (val & 0x7F) as u8;
            val >>= 7;
            if val == 0 {
                b |= 0x80;
                out.push(b);
                break;
            }
            out.push(b);
        }
        out
    }

    #[test]
    fn oggds_constants_and_defaults() {
        assert_eq!(PACKET_TYPE_HEADER, 0x01);
        assert_eq!(PACKET_TYPE_BITS, 0x07);
        assert_eq!(PACKET_LEN_BITS01, 0xc0);
        assert_eq!(PACKET_LEN_BITS2, 0x02);
        assert_eq!(PACKET_IS_SYNCPOINT, 0x08);
        assert_eq!(OGGDS_RESOLUTION, 10_000_000);

        let stream = LogicalStream::new(42);
        assert_eq!(stream.i_serial_no, 42);
        assert_eq!(stream.os.serialno, 42);
        assert_eq!(stream.page_type, OggPageType::Header);
        assert!(stream.b_initializing);
        assert_eq!(stream.i_pcr, VLC_TICK_INVALID);
    }

    #[test]
    fn read_7bits_variable_le_decodes_single_and_multi_byte() {
        assert_eq!(read_7bits_variable_le(&[]), (0, &[][..]));
        assert_eq!(read_7bits_variable_le(&[0x85, 0xFF]), (5, &[0xFF][..]));

        // (2 << 7) | 1 = 257
        let (v, rest) = read_7bits_variable_le(&[0x01, 0x82, 0xAA]);
        assert_eq!(v, 257);
        assert_eq!(rest, &[0xAA]);

        // Round-trip larger value
        let mut encoded = encode_7bits_le(1_048_579);
        encoded.push(0x11);
        let (decoded, tail) = read_7bits_variable_le(&encoded);
        assert_eq!(decoded, 1_048_579);
        assert_eq!(tail, &[0x11]);
    }

    #[test]
    fn skeleton_index_bounds_exact_and_bracketed() {
        // Build 3 keypoints with timebase denominator = 1000 ticks/unit:
        // Keypoint 1: pos=100,  time=10  (10_000 ticks)
        // Keypoint 2: pos=350,  time=30  (30_000 ticks)  (deltas: +250, +20)
        // Keypoint 3: pos=1000, time=60  (60_000 ticks)  (deltas: +650, +30)
        let mut index = Vec::new();
        index.extend(encode_7bits_le(100));
        index.extend(encode_7bits_le(10));
        index.extend(encode_7bits_le(250));
        index.extend(encode_7bits_le(20));
        index.extend(encode_7bits_le(650));
        index.extend(encode_7bits_le(30));

        let mut stream = LogicalStream::new(1);
        stream.p_skel = Some(OggSkeleton {
            messages: vec!["Name: video".to_string()],
            index,
            i_index: 3,
            i_indexstampden: 1000,
            i_indexfirstnum: 10,
            i_indexlastnum: 60,
        });

        let mut lower = 0;
        let mut upper = 0;

        // Invalid tick and out-of-range checks
        assert!(!ogg_get_bounds_using_skeleton_index(
            &stream,
            VLC_TICK_INVALID,
            &mut lower,
            &mut upper
        ));
        assert!(!ogg_get_bounds_using_skeleton_index(
            &stream,
            VLC_TICK_0 + 5_000,
            &mut lower,
            &mut upper
        ));
        assert!(!ogg_get_bounds_using_skeleton_index(
            &stream,
            VLC_TICK_0 + 70_000,
            &mut lower,
            &mut upper
        ));

        // Exact match on keypoint 2
        assert!(ogg_get_bounds_using_skeleton_index(
            &stream,
            VLC_TICK_0 + 30_000,
            &mut lower,
            &mut upper
        ));
        assert_eq!((lower, upper), (100, 350));

        // Bracketed between keypoint 2 and keypoint 3
        assert!(!ogg_get_bounds_using_skeleton_index(
            &stream,
            VLC_TICK_0 + 45_000,
            &mut lower,
            &mut upper
        ));
        assert_eq!((lower, upper), (350, 1000));
    }

    #[test]
    fn ogg_page_header_parsers_and_demux_sys_lookup() {
        let mut header = vec![0u8; 27];
        header[0..4].copy_from_slice(b"OggS");
        header[4] = 0; // version
        header[5] = 0x02; // BOS
        header[6..14].copy_from_slice(&12345i64.to_le_bytes());
        header[14..18].copy_from_slice(&77i32.to_le_bytes());
        header[18..22].copy_from_slice(&3u32.to_le_bytes());

        let page = OggPage {
            header,
            body: vec![1, 2, 3],
        };
        assert_eq!(page.version(), Some(0));
        assert!(page.bos());
        assert!(!page.eos());
        assert!(!page.continued());
        assert_eq!(page.granulepos(), Some(12345));
        assert_eq!(page.serialno(), Some(77));
        assert_eq!(page.pageno(), Some(3));
        assert_eq!(page.len(), 30);

        let mut sys = DemuxSys::new();
        sys.streams.push(LogicalStream::new(77));
        assert_eq!(sys.i_streams(), 1);
        assert!(sys.find_stream(77).is_some());
        assert!(sys.find_stream(99).is_none());
    }
}
