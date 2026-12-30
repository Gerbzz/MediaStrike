//! MP4 demuxer core track, chunk, run, and ES setup definitions.
//!
//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/mp4.h`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2001-2004, 2010, 2014 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Number of inline `(count, delta/offset)` entries stored in `Mp4Chunk` before
/// spilling to heap vectors (`MP4_CHUNK_SMALLBUF_ENTRIES`).
pub const MP4_CHUNK_SMALLBUF_ENTRIES: usize = 2;

/// Maximum audio channel reordering entries (`AOUT_CHAN_MAX` in `vlc_aout.h`).
pub const AOUT_CHAN_MAX: usize = 9;

/// Signed track/movie timescale timestamp (`stime_t` in `libmp4.h`).
pub type Stime = i64;

/// Opaque elementary stream output handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct EsOutId(pub u64);

/// Track reference usage flags (`USEAS_*`).
pub const USEAS_NONE: u32 = 0;
pub const USEAS_CHAPTERS: u32 = 1 << 0;
pub const USEAS_TIMECODE: u32 = 1 << 1;

/// Minimal self-contained descriptor for a parsed MP4 box (`MP4_Box_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4BoxRef {
    pub box_type: VlcFourcc,
    pub offset: u64,
    pub size: u64,
}

impl Mp4BoxRef {
    pub const fn new(box_type: VlcFourcc, offset: u64, size: u64) -> Self {
        Self {
            box_type,
            offset,
            size,
        }
    }
}

/// Self-contained elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
    pub video_width: u32,
    pub video_height: u32,
    pub video_sar: VlcRational,
    pub video_frame_rate: VlcRational,
    pub audio_channels: u8,
    pub audio_rate: u32,
    pub audio_bitspersample: u32,
}

impl EsFormat {
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            video_sar: VlcRational::new(1, 1),
            ..Self::default()
        }
    }
}

/// Self-contained demuxer state context (`demux_t *`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DemuxContext {
    pub timescale: u32,
    pub duration: u64,
    pub fragmented: bool,
    pub track_count: u32,
}

/// Self-contained ASF-in-MP4 packet tracking state (`asf_track_info_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AsfTrackInfo {
    pub packet_number: u32,
    pub sequence_number: u32,
    pub stream_number: u8,
    pub replicated_data_length: u32,
}

/// Shared helper to retrieve `(count, value)` from an inline small-buffer or spilled vectors.
fn get_timing_entry(
    idx: usize,
    entry_count: u32,
    counts: &[u32],
    values: &[u32],
    small_buf: &[u32; MP4_CHUNK_SMALLBUF_ENTRIES * 2],
) -> Option<(u32, u32)> {
    if idx >= entry_count as usize {
        return None;
    }
    if counts.is_empty() && idx < MP4_CHUNK_SMALLBUF_ENTRIES {
        Some((small_buf[idx], small_buf[MP4_CHUNK_SMALLBUF_ENTRIES + idx]))
    } else {
        let count = *counts.get(idx)?;
        let val = *values.get(idx)?;
        Some((count, val))
    }
}

/// Shared helper to append `(count, value)` using the `MP4_CHUNK_SMALLBUF_ENTRIES` inline buffer
/// before spilling to heap vectors.
fn push_timing_entry(
    count: u32,
    value: u32,
    entry_count: &mut u32,
    counts: &mut Vec<u32>,
    values: &mut Vec<u32>,
    small_buf: &mut [u32; MP4_CHUNK_SMALLBUF_ENTRIES * 2],
) {
    let idx = *entry_count as usize;
    if counts.is_empty() && idx < MP4_CHUNK_SMALLBUF_ENTRIES {
        small_buf[idx] = count;
        small_buf[MP4_CHUNK_SMALLBUF_ENTRIES + idx] = value;
    } else {
        if counts.is_empty() && idx > 0 {
            let spill = idx.min(MP4_CHUNK_SMALLBUF_ENTRIES);
            counts.reserve(spill + 1);
            values.reserve(spill + 1);
            for i in 0..spill {
                counts.push(small_buf[i]);
                values.push(small_buf[MP4_CHUNK_SMALLBUF_ENTRIES + i]);
            }
        }
        counts.push(count);
        values.push(value);
    }
    *entry_count = entry_count.saturating_add(1);
}

/// Contains all timing and offset information about an MP4 chunk (`mp4_chunk_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Chunk {
    /// Absolute byte position of this chunk in the file.
    pub offset: u64,
    /// Index for the SampleEntry (`stsd`) to use.
    pub sample_description_index: u32,
    /// Number of samples contained in this chunk.
    pub sample_count: u32,
    /// Zero-based index of the first sample in this chunk.
    pub sample_first: u32,
    /// Virtual run number for chunks interleaving sequence.
    pub virtual_run_number: u32,

    /// DTS of the first sample in this chunk (track timescale).
    pub first_dts: u64,
    /// Total duration of all samples in this chunk (track timescale).
    pub duration: u64,

    /// Number of DTS delta run-length entries.
    pub entries_dts: u32,
    pub sample_count_dts: Vec<u32>,
    pub sample_delta_dts: Vec<u32>,
    pub small_dts_buf: [u32; MP4_CHUNK_SMALLBUF_ENTRIES * 2],

    /// Number of PTS composition offset run-length entries.
    pub entries_pts: u32,
    pub sample_count_pts: Vec<u32>,
    pub sample_offset_pts: Vec<u32>,
    pub small_pts_buf: [u32; MP4_CHUNK_SMALLBUF_ENTRIES * 2],
}

impl Default for Mp4Chunk {
    fn default() -> Self {
        Self {
            offset: 0,
            sample_description_index: 0,
            sample_count: 0,
            sample_first: 0,
            virtual_run_number: 0,
            first_dts: 0,
            duration: 0,
            entries_dts: 0,
            sample_count_dts: Vec::new(),
            sample_delta_dts: Vec::new(),
            small_dts_buf: [0; MP4_CHUNK_SMALLBUF_ENTRIES * 2],
            entries_pts: 0,
            sample_count_pts: Vec::new(),
            sample_offset_pts: Vec::new(),
            small_pts_buf: [0; MP4_CHUNK_SMALLBUF_ENTRIES * 2],
        }
    }
}

impl Mp4Chunk {
    /// Appends a `(sample_count, sample_delta)` DTS entry using the inline small buffer first.
    pub fn push_dts_entry(&mut self, count: u32, delta: u32) {
        push_timing_entry(
            count,
            delta,
            &mut self.entries_dts,
            &mut self.sample_count_dts,
            &mut self.sample_delta_dts,
            &mut self.small_dts_buf,
        );
    }

    /// Appends a `(sample_count, sample_offset)` PTS offset entry using the inline small buffer first.
    pub fn push_pts_entry(&mut self, count: u32, offset: u32) {
        push_timing_entry(
            count,
            offset,
            &mut self.entries_pts,
            &mut self.sample_count_pts,
            &mut self.sample_offset_pts,
            &mut self.small_pts_buf,
        );
    }

    /// Returns the `(sample_count, sample_delta)` DTS entry at `idx`.
    pub fn dts_entry(&self, idx: usize) -> Option<(u32, u32)> {
        get_timing_entry(
            idx,
            self.entries_dts,
            &self.sample_count_dts,
            &self.sample_delta_dts,
            &self.small_dts_buf,
        )
    }

    /// Returns the `(sample_count, sample_offset)` PTS entry at `idx`.
    pub fn pts_entry(&self, idx: usize) -> Option<(u32, u32)> {
        get_timing_entry(
            idx,
            self.entries_pts,
            &self.sample_count_pts,
            &self.sample_offset_pts,
            &self.small_pts_buf,
        )
    }

    /// Computes total chunk duration in track timescale units by summing all DTS entries.
    pub fn compute_duration(&self) -> u64 {
        let mut total = 0u64;
        for idx in 0..self.entries_dts as usize {
            if let Some((count, delta)) = self.dts_entry(idx) {
                total = total.saturating_add((count as u64).saturating_mul(delta as u64));
            }
        }
        total
    }

    /// Computes the DTS (in track timescale) for the `sample_idx_in_chunk`-th sample.
    pub fn dts_for_sample(&self, sample_idx_in_chunk: u32) -> Option<u64> {
        if sample_idx_in_chunk >= self.sample_count {
            return None;
        }
        let mut remaining = sample_idx_in_chunk;
        let mut dts = self.first_dts;
        for idx in 0..self.entries_dts as usize {
            let (count, delta) = self.dts_entry(idx)?;
            if remaining < count {
                return Some(dts.saturating_add((remaining as u64).saturating_mul(delta as u64)));
            }
            remaining -= count;
            dts = dts.saturating_add((count as u64).saturating_mul(delta as u64));
        }
        None
    }

    /// Computes the signed PTS-minus-DTS composition offset (`ctts`) for `sample_idx_in_chunk`.
    pub fn pts_offset_for_sample(&self, sample_idx_in_chunk: u32) -> Option<i32> {
        if sample_idx_in_chunk >= self.sample_count {
            return None;
        }
        if self.entries_pts == 0 {
            return Some(0);
        }
        let mut remaining = sample_idx_in_chunk;
        for idx in 0..self.entries_pts as usize {
            let (count, offset) = self.pts_entry(idx)?;
            if remaining < count {
                return Some(offset as i32);
            }
            remaining -= count;
        }
        None
    }
}

/// Fragmented MP4 track run entry (`mp4_run_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4Run {
    pub offset: u64,
    pub first_dts: Stime,
    pub trun_box: Option<Mp4BoxRef>,
}

/// RTP timestamp synchronization mode (`RTP_timstamp_synchronization_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RtpTimestampSynchronization {
    #[default]
    UnknownSync = 0,
    Unsynchronized = 1,
    Synchronized = 2,
    Reserved = 3,
}

impl RtpTimestampSynchronization {
    /// Converts a 2-bit synchronization flag value into `RtpTimestampSynchronization`.
    pub const fn from_u8(val: u8) -> Self {
        match val & 0x03 {
            0 => Self::UnknownSync,
            1 => Self::Unsynchronized,
            2 => Self::Synchronized,
            _ => Self::Reserved,
        }
    }
}

/// Per-track overrides populated during ES setup (`track_config_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackConfig {
    pub timescale_override: u32,
    pub sample_size_override: u32,
    pub asf_box: Option<Mp4BoxRef>,
    pub chans_reordering: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,
    pub ignore_implicit_pts: bool,
    pub block_flags: u32,
}

/// Fragmented (`moof`) run cursor list inside `Mp4TrackContext`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4TrackRuns {
    pub array: Vec<Mp4Run>,
    pub current: u32,
    pub count: u32,
}

impl Mp4TrackRuns {
    /// Returns a reference to the currently active run, if any.
    pub fn current_run(&self) -> Option<&Mp4Run> {
        self.array.get(self.current as usize)
    }

    /// Advances to the next run if available.
    pub fn advance(&mut self) -> Option<&Mp4Run> {
        let next = self.current.checked_add(1)?;
        if (next as usize) < self.array.len() && next < self.count {
            self.current = next;
            self.array.get(next as usize)
        } else {
            None
        }
    }
}

/// Fragment parsing context embedded in `Mp4Track`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mp4TrackContext {
    pub resync_time_offset: bool,
    pub default_sample_size: u32,
    pub default_sample_duration: u32,
    pub runs: Mp4TrackRuns,
    pub trun_sample: u64,
    pub trun_sample_pos: u64,
    pub temp: i32,
}

/// Complete state needed to demux an MP4 track (`mp4_track_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4Track {
    /// Unique track identifier (`tkhd` track_ID).
    pub track_id: u32,

    /// Track is valid and usable (`b_ok`).
    pub ok: bool,
    /// Track is enabled by default (`b_enable`).
    pub enable: bool,
    /// Track is currently selected for playback (`b_selected`).
    pub selected: bool,
    /// Non-zero when referenced by specific `tref` types (`USEAS_*`).
    pub use_flags: u32,
    pub switch_group: u32,

    pub mac_encoding: bool,
    pub ignore_implicit_pts: bool,

    pub fmt: EsFormat,
    pub block_flags: u32,
    pub next_block_flags: u32,
    pub chans_reordering: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,
    pub es: Option<EsOutId>,

    /* Display geometry */
    pub width: i32,
    pub height: i32,
    pub rotation: f32,
    pub flip: i32,

    /* Internal timing */
    /// Time scale for this track only (`mdhd` timescale).
    pub timescale: u32,

    /* Edit list (`elst`) state */
    pub elst: u32,
    /// Current `elst` start time in movie timescale.
    pub elst_time: i64,
    pub elst_box: Option<Mp4BoxRef>,

    pub start_delta: u32,
    pub next_delta: u32,
    pub start_dts: Stime,
    pub next_dts: Stime,
    pub cts_shift: i64,
    pub pts_offset: VlcTick,
    /// Decoder delay in track timescale.
    pub decoder_delay: Stime,

    /* Sample / chunk cursor */
    /// Next sample index to read.
    pub sample: u32,
    /// Chunk index where the next sample is stored.
    pub chunk_index: u32,
    pub chunk_count: u32,
    pub sample_count: u32,

    pub chunks: Vec<Mp4Chunk>,

    /// Constant sample size if non-zero; otherwise per-sample sizes live in `sample_sizes`.
    pub sample_size: u32,
    pub sample_sizes: Vec<u32>,

    pub track_box: Option<Mp4BoxRef>,
    pub stbl_box: Option<Mp4BoxRef>,
    pub stsd_box: Option<Mp4BoxRef>,
    pub sample_box: Option<Mp4BoxRef>,

    /// Current track-scaled time (`i_time`).
    pub time: Stime,

    /// Fragmented (`moof`/`traf`/`trun`) state.
    pub context: Mp4TrackContext,

    /* ASF packets handling */
    pub asf_box: Option<Mp4BoxRef>,
    pub dts_backup: VlcTick,
    pub pts_backup: VlcTick,
    pub asf_info: AsfTrackInfo,
}

impl Mp4Track {
    /// Creates a new `Mp4Track` initialized for `track_id`.
    pub fn new(track_id: u32) -> Self {
        Self {
            track_id,
            pts_offset: VLC_TICK_INVALID,
            dts_backup: VLC_TICK_INVALID,
            pts_backup: VLC_TICK_INVALID,
            ..Self::default()
        }
    }

    /// Returns whether this track is referenced as a chapter track.
    pub const fn is_chapter_track(&self) -> bool {
        (self.use_flags & USEAS_CHAPTERS) != 0
    }

    /// Returns whether this track is referenced as a timecode track.
    pub const fn is_timecode_track(&self) -> bool {
        (self.use_flags & USEAS_TIMECODE) != 0
    }

    /// Returns the byte size of `sample_idx`, honoring constant `sample_size` or `sample_sizes`.
    pub fn sample_byte_size(&self, sample_idx: u32) -> Option<u32> {
        if sample_idx >= self.sample_count {
            return None;
        }
        if self.sample_size != 0 {
            Some(self.sample_size)
        } else {
            self.sample_sizes.get(sample_idx as usize).copied()
        }
    }

    /// Converts a track-timescale timestamp into `VlcTick` (`CLOCK_FREQ` = 1_000_000).
    pub fn tick_from_track_time(&self, track_time: Stime) -> VlcTick {
        if self.timescale == 0 {
            return VLC_TICK_INVALID;
        }
        let scaled = (track_time as i128) * (CLOCK_FREQ as i128) / (self.timescale as i128);
        let clamped = scaled.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        VLC_TICK_0.saturating_add(clamped)
    }

    /// Applies `TrackConfig` overrides back onto the track after ES setup.
    pub fn apply_config(&mut self, cfg: &TrackConfig) {
        if cfg.timescale_override != 0 {
            self.timescale = cfg.timescale_override;
        }
        if cfg.sample_size_override != 0 {
            self.sample_size = cfg.sample_size_override;
        }
        if cfg.asf_box.is_some() {
            self.asf_box = cfg.asf_box.clone();
        }
        self.chans_reordering = cfg.chans_reordering;
        self.chans_to_reorder = cfg.chans_to_reorder;
        self.ignore_implicit_pts = cfg.ignore_implicit_pts;
        self.block_flags = cfg.block_flags;
    }
}

/// Validates and initializes a video `EsFormat` from track and sample entry box metadata (`SetupVideoES`).
pub fn setup_video_es(
    _demux: &DemuxContext,
    track: &Mp4Track,
    sample: &Mp4BoxRef,
    fmt: &mut EsFormat,
    cfg: &mut TrackConfig,
) -> VlcResult<()> {
    if sample.box_type.0 == 0 {
        return Err(VlcError::InvalidArg("missing video sample fourcc".into()));
    }
    fmt.category = EsCategory::Video;
    fmt.codec = sample.box_type;
    fmt.original_fourcc = sample.box_type;
    if track.width > 0 {
        fmt.video_width = track.width as u32;
    }
    if track.height > 0 {
        fmt.video_height = track.height as u32;
    }
    if fmt.video_sar.den == 0 {
        fmt.video_sar = VlcRational::new(1, 1);
    }
    cfg.block_flags = track.block_flags;
    Ok(())
}

/// Validates and initializes an audio `EsFormat` from track and sample entry box metadata (`SetupAudioES`).
pub fn setup_audio_es(
    _demux: &DemuxContext,
    track: &Mp4Track,
    sample: &Mp4BoxRef,
    fmt: &mut EsFormat,
    cfg: &mut TrackConfig,
) -> VlcResult<()> {
    if sample.box_type.0 == 0 {
        return Err(VlcError::InvalidArg("missing audio sample fourcc".into()));
    }
    fmt.category = EsCategory::Audio;
    fmt.codec = sample.box_type;
    fmt.original_fourcc = sample.box_type;
    cfg.chans_reordering = track.chans_reordering;
    cfg.chans_to_reorder = track.chans_to_reorder;
    cfg.ignore_implicit_pts = track.ignore_implicit_pts;
    cfg.block_flags = track.block_flags;
    Ok(())
}

/// Validates and initializes a subtitle/SPU `EsFormat` from track and sample entry box metadata (`SetupSpuES`).
pub fn setup_spu_es(
    _demux: &DemuxContext,
    track: &Mp4Track,
    sample: &Mp4BoxRef,
    fmt: &mut EsFormat,
    cfg: &mut TrackConfig,
) -> VlcResult<()> {
    if sample.box_type.0 == 0 {
        return Err(VlcError::InvalidArg("missing SPU sample fourcc".into()));
    }
    fmt.category = EsCategory::Spu;
    fmt.codec = sample.box_type;
    fmt.original_fourcc = sample.box_type;
    cfg.block_flags = track.block_flags;
    Ok(())
}

/// Format of an RTP reception hint track sample constructor (`mp4_rtpsampleconstructor_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Mp4RtpSampleConstructor {
    pub r#type: u8,
    pub track_ref_index: i8,
    pub length: u16,
    pub sample_number: u32,
    /// Offset where the payload is located within the referenced sample.
    pub sample_offset: u32,
    pub bytes_per_block: u16,
    pub samples_per_block: u16,
}

impl Mp4RtpSampleConstructor {
    /// Fixed wire size of a big-endian sample constructor in ISO BMFF RTP hint tracks.
    pub const ENCODED_SIZE: usize = 16;

    /// Parses a 16-byte big-endian RTP sample constructor record.
    pub fn parse_be(bytes: &[u8]) -> VlcResult<Self> {
        if bytes.len() < Self::ENCODED_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "RTP sample constructor requires {} bytes, got {}",
                Self::ENCODED_SIZE,
                bytes.len()
            )));
        }
        Ok(Self {
            r#type: bytes[0],
            track_ref_index: bytes[1] as i8,
            length: u16::from_be_bytes([bytes[2], bytes[3]]),
            sample_number: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            sample_offset: u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
            bytes_per_block: u16::from_be_bytes([bytes[12], bytes[13]]),
            samples_per_block: u16::from_be_bytes([bytes[14], bytes[15]]),
        })
    }

    /// Serializes this sample constructor into a 16-byte big-endian buffer.
    pub fn to_be_bytes(&self) -> [u8; Self::ENCODED_SIZE] {
        let mut out = [0u8; Self::ENCODED_SIZE];
        out[0] = self.r#type;
        out[1] = self.track_ref_index as u8;
        out[2..4].copy_from_slice(&self.length.to_be_bytes());
        out[4..8].copy_from_slice(&self.sample_number.to_be_bytes());
        out[8..12].copy_from_slice(&self.sample_offset.to_be_bytes());
        out[12..14].copy_from_slice(&self.bytes_per_block.to_be_bytes());
        out[14..16].copy_from_slice(&self.samples_per_block.to_be_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_smallbuf_and_spill_timing() {
        let mut chunk = Mp4Chunk {
            sample_count: 5,
            first_dts: 1000,
            ..Mp4Chunk::default()
        };
        chunk.push_dts_entry(2, 100);
        chunk.push_dts_entry(1, 150);
        assert!(chunk.sample_count_dts.is_empty());
        assert_eq!(chunk.dts_entry(0), Some((2, 100)));
        assert_eq!(chunk.dts_entry(1), Some((1, 150)));

        // Third entry spills inline buffer into heap vectors.
        chunk.push_dts_entry(2, 200);
        assert_eq!(chunk.entries_dts, 3);
        assert_eq!(chunk.sample_count_dts, vec![2, 1, 2]);
        assert_eq!(chunk.sample_delta_dts, vec![100, 150, 200]);
        assert_eq!(chunk.compute_duration(), 750);
        assert_eq!(chunk.dts_for_sample(0), Some(1000));
        assert_eq!(chunk.dts_for_sample(2), Some(1200));
        assert_eq!(chunk.dts_for_sample(3), Some(1350));
        assert_eq!(chunk.dts_for_sample(4), Some(1550));
        assert_eq!(chunk.dts_for_sample(5), None);

        // Signed CTTS offset (v1 negative shift bitcast via u32).
        chunk.push_pts_entry(2, (-50i32) as u32);
        chunk.push_pts_entry(3, 120);
        assert_eq!(chunk.pts_offset_for_sample(1), Some(-50));
        assert_eq!(chunk.pts_offset_for_sample(2), Some(120));
    }

    #[test]
    fn track_helpers_and_es_setup() {
        let mut track = Mp4Track::new(1);
        track.use_flags = USEAS_CHAPTERS;
        track.timescale = 90_000;
        track.width = 1920;
        track.height = 1080;
        track.sample_count = 3;
        track.sample_size = 512;

        assert!(track.is_chapter_track());
        assert!(!track.is_timecode_track());
        assert_eq!(track.sample_byte_size(2), Some(512));
        assert_eq!(track.sample_byte_size(3), None);
        assert_eq!(track.tick_from_track_time(90_000), VLC_TICK_0 + CLOCK_FREQ);

        let demux = DemuxContext::default();
        let sample = Mp4BoxRef::new(VlcFourcc::from_bytes(*b"avc1"), 128, 86);
        let mut fmt = EsFormat::default();
        let mut cfg = TrackConfig::default();
        setup_video_es(&demux, &track, &sample, &mut fmt, &mut cfg).unwrap();
        assert_eq!(fmt.category, EsCategory::Video);
        assert_eq!(fmt.codec, VlcFourcc::from_bytes(*b"avc1"));
        assert_eq!(fmt.video_width, 1920);
        assert_eq!(fmt.video_height, 1080);

        cfg.timescale_override = 48_000;
        track.apply_config(&cfg);
        assert_eq!(track.timescale, 48_000);
    }

    #[test]
    fn rtp_sample_constructor_roundtrip_and_sync_enum() {
        assert_eq!(
            RtpTimestampSynchronization::from_u8(2),
            RtpTimestampSynchronization::Synchronized
        );
        assert_eq!(
            RtpTimestampSynchronization::from_u8(7),
            RtpTimestampSynchronization::Reserved
        );

        let orig = Mp4RtpSampleConstructor {
            r#type: 2,
            track_ref_index: -1,
            length: 1400,
            sample_number: 42,
            sample_offset: 64,
            bytes_per_block: 1,
            samples_per_block: 1,
        };
        let encoded = orig.to_be_bytes();
        let decoded = Mp4RtpSampleConstructor::parse_be(&encoded).unwrap();
        assert_eq!(decoded, orig);
        assert!(Mp4RtpSampleConstructor::parse_be(&encoded[..8]).is_err());
    }
}
