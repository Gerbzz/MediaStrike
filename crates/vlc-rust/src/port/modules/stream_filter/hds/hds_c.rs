//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/hds/hds.c`.
//!
//! HTTP Dynamic Streaming (HDS) stream filter:
//! - Detects Adobe F4M manifests (`<manifest`) in UTF-8 and UTF-16LE/BE.
//! - Parses F4M XML manifests, Base64-encoded bootstrap (`abst`) and AMF metadata.
//! - Parses Adobe Bootstrap (`abst`), Segment Run Table (`asrt`), and Fragment Run Table (`afrt`) boxes.
//! - Generates segment/fragment schedules for VOD and Live streams, extracts `mdat` payloads
//!   from MP4 fragment boxes, and synthesizes an FLV stream header + script metadata tag.
//!
//! Upstream provenance:
//! - Source: `modules/stream_filter/hds/hds.c`
//! - Original author: Jonathan Thambidurai (heavily inspired by Smooth module of Frédéric Yhuel)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (per VideoLAN VLC upstream).

use std::collections::VecDeque;

use crate::prelude::*;

/// Maximum number of server entries stored from an `abst` bootstrap box.
pub const MAX_HDS_SERVERS: usize = 10;
/// Maximum number of segment run entries stored from an `asrt` box.
pub const MAX_HDS_SEGMENT_RUNS: usize = 256;
/// Maximum number of fragment run entries stored from an `afrt` box.
pub const MAX_HDS_FRAGMENT_RUNS: usize = 10_000;

/// Sanity limit on a single fragment download size (50 MiB).
pub const MAX_REQUEST_SIZE: usize = 50 * 1024 * 1024;
/// Conversion factor from kbps to bytes per second (`1024 / 8`).
pub const BITRATE_AS_BYTES_PER_SECOND: u64 = 1024 / 8;

/// Maximum number of `<bootstrapInfo>` elements in a manifest.
pub const MAX_BOOTSTRAP_INFO: usize = 10;
/// Maximum number of `<media>` elements in a manifest.
pub const MAX_MEDIA_ELEMENTS: usize = 10;
/// Maximum XML element nesting depth during manifest parsing.
pub const MAX_XML_DEPTH: usize = 256;

/// Default VOD download leadtime in seconds.
pub const DEFAULT_DOWNLOAD_LEADTIME: u64 = 15;
/// Default manifest timescale (`10_000_000`).
pub const HDS_TIMESCALE: u32 = 10_000_000;
/// Module stream_filter capability priority.
pub const HDS_CAPABILITY_PRIORITY: i32 = 330;

/// Standard FLV file header bytes (audio + video flags, header length 9, prev tag size 0).
pub const FLV_HEADER_BYTES: [u8; 13] = [
    b'F', b'L', b'V', 0x01, // version
    0x05, // indicates audio and video
    0x00, 0x00, 0x00, 0x09, // length of header
    0x00, 0x00, 0x00, 0x00, // initial "trailer"
];

/// AMF0 object-end marker (`0x00, 0x00, 0x09`).
pub const AMF_OBJECT_END: [u8; 3] = [0x00, 0x00, 0x09];

/// Length of the FLV file header including the initial 4-byte PreviousTagSize0.
pub const FLV_FILE_HEADER_LEN: usize = FLV_HEADER_BYTES.len();
/// Length of an FLV script tag header (11 bytes) + trailing PreviousTagSize (4 bytes).
pub const FLV_TAG_HEADER_LEN: usize = 15;
/// FLV tag type byte for script data (`onMetaData`).
pub const SCRIPT_TAG: u8 = 0x12;

/// Minimum peek length required by `is_hds`.
pub const HDS_PEEK_MIN_LEN: usize = 200;

#[inline]
fn read_u32_be(buf: &[u8]) -> Option<u32> {
    let b: [u8; 4] = buf.get(..4)?.try_into().ok()?;
    Some(u32::from_be_bytes(b))
}

#[inline]
fn read_u64_be(buf: &[u8]) -> Option<u64> {
    let b: [u8; 8] = buf.get(..8)?.try_into().ok()?;
    Some(u64::from_be_bytes(b))
}

/// Read a NUL-terminated UTF-8 (lossy) string from `data`, returning `(text, bytes_consumed_including_nul)`.
fn read_cstr(data: &[u8]) -> Option<(String, usize)> {
    let nul_pos = data.iter().position(|&b| b == 0)?;
    let s = String::from_utf8_lossy(&data[..nul_pos]).into_owned();
    Some((s, nul_pos + 1))
}

/// Convert a duration in sample/timescale units to `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        0
    } else {
        ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
    }
}

/// A scheduled or downloaded HDS media fragment (`chunk_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chunk {
    /// Chunk duration in `afrt_timescale` units.
    pub duration: i64,
    /// Chunk timestamp in `afrt_timescale` units.
    pub timestamp: u64,
    /// Fragment number (`Frag<N>`).
    pub frag_num: u32,
    /// Segment number (`Seg<N>`).
    pub seg_num: u32,
    /// Index into `HdsStream::fragment_runs` used to accelerate VOD scheduling.
    pub frun_entry: u32,
    /// Total downloaded fragment size in bytes.
    pub data_len: u32,
    /// Current read cursor within `mdat`.
    pub mdat_pos: u32,
    /// Byte length of `mdat` payload.
    pub mdat_len: u32,
    /// Byte offset of `mdat` payload within `data`.
    pub mdat_offset: usize,
    /// Raw downloaded MP4 fragment buffer, if fetched.
    pub data: Option<Vec<u8>>,
    /// True if downloading or parsing this chunk failed.
    pub failed: bool,
    /// True if this chunk marks end-of-stream for VOD.
    pub eof: bool,
}

impl Chunk {
    /// Create a new zeroed chunk.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the readable `mdat` payload slice when `data` is present.
    pub fn mdat_slice(&self) -> Option<&[u8]> {
        let data = self.data.as_deref()?;
        let start = self.mdat_offset.min(data.len());
        let end = start.saturating_add(self.mdat_len as usize).min(data.len());
        Some(&data[start..end])
    }

    /// Attach downloaded fragment bytes and locate its `mdat` payload.
    pub fn set_downloaded_data(&mut self, data: Vec<u8>) -> VlcResult<()> {
        let (mdat_offset, mut mdat_len) = find_chunk_mdat(&data)?;
        if mdat_len == 0 {
            mdat_len = data.len().saturating_sub(mdat_offset);
        }
        self.data_len = data.len() as u32;
        self.mdat_offset = mdat_offset;
        self.mdat_len = mdat_len as u32;
        self.data = Some(data);
        self.failed = false;
        Ok(())
    }
}

/// Segment run table entry (`segment_run_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SegmentRun {
    pub first_segment: u32,
    pub fragments_per_segment: u32,
}

/// Fragment run table entry (`fragment_run_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct FragmentRun {
    pub fragment_number_start: u32,
    pub fragment_duration: u32,
    pub fragment_timestamp: u64,
    pub discont: u8,
}

/// Per-stream HDS state (`hds_stream_t`).
#[derive(Debug, Clone, Default)]
pub struct HdsStream {
    /// Queue of chunks (`chunks_head` in C).
    pub chunks: VecDeque<Chunk>,
    /// Index of the current live read position inside `chunks`.
    pub chunks_liveread_idx: usize,
    /// Index of the next chunk pending download inside `chunks`.
    pub chunks_download_idx: Option<usize>,

    pub quality_segment_modifier: Option<String>,
    /// Target buffered leadtime in seconds.
    pub download_leadtime: u64,
    /// Timescale from the `afrt` box.
    pub afrt_timescale: u32,
    /// Timescale from the `abst` box.
    pub timescale: u32,
    /// Current media time from the `abst` box.
    pub live_current_time: u64,
    /// Stream bitrate in kilobits per second.
    pub bitrate: u32,

    /// Bootstrap URL (for live polling).
    pub abst_url: Option<String>,
    /// Media URL or movie path component from manifest `<media>`.
    pub url: Option<String>,
    /// Decoded AMF `onMetaData` payload bytes.
    pub metadata: Option<Vec<u8>>,
    /// Movie identifier from `abst`.
    pub movie_id: Option<String>,

    /// Server base URLs from `abst` (up to `MAX_HDS_SERVERS`).
    pub server_entries: Vec<String>,
    /// Segment runs from `asrt` (up to `MAX_HDS_SEGMENT_RUNS`).
    pub segment_runs: Vec<SegmentRun>,
    /// Fragment runs from `afrt` (up to `MAX_HDS_FRAGMENT_RUNS`).
    pub fragment_runs: Vec<FragmentRun>,
}

impl HdsStream {
    /// Create a new empty `HdsStream`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pop the front chunk while updating download and live-read queue cursors.
    pub fn pop_front_chunk(&mut self) -> Option<Chunk> {
        let popped = self.chunks.pop_front()?;
        self.chunks_liveread_idx = self.chunks_liveread_idx.saturating_sub(1);
        self.chunks_download_idx = self.chunks_download_idx.and_then(|idx| idx.checked_sub(1));
        Some(popped)
    }

    /// Return the index of the first chunk that still needs downloading.
    pub fn next_download_index(&mut self) -> Option<usize> {
        if let Some(idx) = self.chunks_download_idx {
            if idx < self.chunks.len() {
                return Some(idx);
            }
        }
        let idx = self.chunks.iter().position(|c| c.data.is_none());
        self.chunks_download_idx = idx;
        idx
    }

    /// Build the download URL for `seg_num` and `frag_num` using `base_url`.
    pub fn fragment_url(&self, base_url: &str, seg_num: u32, frag_num: u32) -> String {
        build_fragment_url(base_url, self, seg_num, frag_num)
    }

    /// Build the bootstrap polling URL using `base_url`.
    pub fn resolved_abst_url(&self, base_url: &str) -> Option<String> {
        self.abst_url
            .as_deref()
            .map(|u| build_abst_url(base_url, u))
    }
}

/// Manifest `<bootstrapInfo>` element (`bootstrap_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BootstrapInfo {
    pub data: Option<Vec<u8>>,
    pub id: Option<String>,
    pub url: Option<String>,
    pub profile: Option<String>,
}

/// Manifest `<media>` element (`media_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaInfo {
    pub stream_id: Option<String>,
    pub media_url: Option<String>,
    pub bootstrap_id: Option<String>,
    pub metadata: Option<Vec<u8>>,
    pub bitrate: u32,
}

/// Parsed F4M manifest (`manifest_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub bootstraps: Vec<BootstrapInfo>,
    pub medias: Vec<MediaInfo>,
    pub duration_seconds: u64,
    pub media_id: Option<String>,
}

/// Control queries corresponding to `Control()` in `hds.c`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum HdsControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay { network_caching_ms: i64 },
    GetSize,
}

/// Response returned by `HdsStreamFilter::control`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum HdsControlReply {
    Bool(bool),
    Tick(VlcTick),
    Size(u64),
}

/// Top-level HDS stream filter state (`stream_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct HdsStreamFilter {
    pub base_url: String,
    pub chunk_count: u64,
    pub hds_streams: Vec<HdsStream>,
    pub flv_header: Vec<u8>,
    pub flv_header_bytes_sent: usize,
    pub duration_seconds: u64,
    pub live: bool,
    pub closed: bool,
}

impl HdsStreamFilter {
    /// Initialize an HDS stream filter from a stream URL, peek bytes, and manifest XML.
    pub fn open(url: &str, peek: &[u8], manifest_xml: &str) -> VlcResult<Self> {
        if !is_hds(peek) {
            return Err(VlcError::Generic("not an HDS manifest".into()));
        }
        let base_url = extract_base_url(url)?;
        let manifest = parse_manifest_xml(manifest_xml)?;
        Self::from_manifest(base_url, &manifest)
    }

    /// Construct an `HdsStreamFilter` directly from a parsed `Manifest` and `base_url`.
    pub fn from_manifest(base_url: String, manifest: &Manifest) -> VlcResult<Self> {
        let mut sys = Self {
            base_url,
            chunk_count: 0,
            hds_streams: Vec::new(),
            flv_header: Vec::new(),
            flv_header_bytes_sent: 0,
            duration_seconds: manifest.duration_seconds,
            live: manifest.duration_seconds == 0,
            closed: false,
        };

        let media_candidates: Vec<MediaInfo> = if manifest.medias.is_empty() {
            vec![MediaInfo::default()]
        } else {
            manifest.medias.clone()
        };

        for media in &media_candidates {
            for bootstrap in &manifest.bootstraps {
                let ids_match = match (&media.bootstrap_id, &bootstrap.id) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                };
                if !ids_match {
                    continue;
                }

                let mut stream = HdsStream::new();
                stream.url = media.media_url.clone();
                stream.metadata = media.metadata.clone();
                stream.bitrate = media.bitrate;

                if !sys.live {
                    if let Some(bs_data) = bootstrap.data.as_deref() {
                        parse_bootstrap_data(&mut stream, bs_data)?;
                        stream.download_leadtime = DEFAULT_DOWNLOAD_LEADTIME;

                        if let Some(first_chunk) =
                            generate_new_chunk(sys.live, sys.duration_seconds, None, &stream)
                        {
                            let mut total_duration = first_chunk.duration.max(0) as u64;
                            stream.chunks.push_back(first_chunk);

                            while stream.afrt_timescale > 0
                                && total_duration / (stream.afrt_timescale as u64)
                                    < stream.download_leadtime
                            {
                                let next_chunk = {
                                    let last = stream.chunks.back();
                                    generate_new_chunk(
                                        sys.live,
                                        sys.duration_seconds,
                                        last,
                                        &stream,
                                    )
                                };
                                match next_chunk {
                                    Some(c) => {
                                        total_duration =
                                            total_duration.saturating_add(c.duration.max(0) as u64);
                                        let is_eof = c.eof;
                                        stream.chunks.push_back(c);
                                        if is_eof {
                                            break;
                                        }
                                    }
                                    None => break,
                                }
                            }
                        }
                    }
                } else if let Some(bs_url) = &bootstrap.url {
                    stream.abst_url = Some(bs_url.clone());
                }

                sys.hds_streams.push(stream);
            }
        }

        Ok(sys)
    }

    /// Estimated total stream size in bytes (`get_stream_size`), or `0` for live/unknown.
    pub fn get_stream_size(&self) -> u64 {
        if self.live || self.hds_streams.is_empty() {
            return 0;
        }
        let hds_stream = &self.hds_streams[0];
        if hds_stream.bitrate == 0 {
            return 0;
        }
        (self.flv_header.len() as u64).saturating_add(
            self.duration_seconds
                .saturating_mul(hds_stream.bitrate as u64)
                .saturating_mul(BITRATE_AS_BYTES_PER_SECOND),
        )
    }

    /// Return true if the synthesized FLV header + metadata still has unsent bytes.
    pub fn header_unfinished(&self) -> bool {
        if self.flv_header.is_empty() {
            // Mirror C: `flv_header_len` is 0 until `send_flv_header` initializes it,
            // except `Read()` checks `header_unfinished` first. If `flv_header` has not
            // been built yet for stream 0, `send_flv_header` builds it on first read.
            return false;
        }
        self.flv_header_bytes_sent < self.flv_header.len()
    }

    /// Initialize `flv_header` from stream 0's metadata if not already initialized.
    pub fn initialize_header_and_metadata(&mut self) {
        if self.flv_header.is_empty() {
            if let Some(stream) = self.hds_streams.first() {
                self.flv_header = write_flv_header_and_metadata(stream.metadata.as_deref());
            }
        }
    }

    /// Copy up to `out.len()` bytes of the FLV header + script metadata tag (`send_flv_header`).
    pub fn send_flv_header(&mut self, out: &mut [u8]) -> usize {
        self.initialize_header_and_metadata();
        let remaining = self
            .flv_header
            .len()
            .saturating_sub(self.flv_header_bytes_sent);
        let to_copy = out.len().min(remaining);
        if to_copy > 0 {
            let start = self.flv_header_bytes_sent;
            out[..to_copy].copy_from_slice(&self.flv_header[start..start + to_copy]);
            self.flv_header_bytes_sent += to_copy;
        }
        to_copy
    }

    /// Read FLV stream bytes (`Read` in `hds.c`).
    ///
    /// Lazily builds the FLV header + metadata on the first read (matching VLC's behavior when
    /// `initialize_header_and_metadata` has been invoked or header bytes remain), then reads
    /// `mdat` bytes from ready chunks.
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        if self.hds_streams.is_empty() || out.is_empty() {
            return 0;
        }
        if self.flv_header.is_empty() && self.flv_header_bytes_sent == 0 {
            self.initialize_header_and_metadata();
        }
        if self.header_unfinished() {
            return self.send_flv_header(out);
        }
        read_chunk_data(self.live, self.duration_seconds, &mut self.hds_streams[0], out).0
    }

    /// Handle stream control queries (`Control` in `hds.c`).
    pub fn control(&self, query: HdsControlQuery) -> VlcResult<HdsControlReply> {
        match query {
            HdsControlQuery::CanSeek => Ok(HdsControlReply::Bool(false)),
            HdsControlQuery::CanFastSeek | HdsControlQuery::CanPause => {
                Ok(HdsControlReply::Bool(false))
            }
            HdsControlQuery::CanControlPace => Ok(HdsControlReply::Bool(true)),
            HdsControlQuery::GetPtsDelay { network_caching_ms } => {
                Ok(HdsControlReply::Tick(vlc_tick_from_ms(network_caching_ms)))
            }
            HdsControlQuery::GetSize => Ok(HdsControlReply::Size(self.get_stream_size())),
        }
    }

    /// Mark the stream filter closed.
    pub fn close(&mut self) {
        self.closed = true;
    }
}

/// Extract base URL by stripping `?query` and trailing `/filename` as `Open()` does.
pub fn extract_base_url(url: &str) -> VlcResult<String> {
    let without_query = match url.find('?') {
        Some(idx) => &url[..idx],
        None => url,
    };
    let slash_pos = without_query
        .rfind('/')
        .ok_or_else(|| VlcError::Generic("URL missing '/' separator".into()))?;
    Ok(without_query[..slash_pos].to_string())
}

/// Return true if `url` starts with `http://` or `https://` (ASCII case-insensitive).
#[inline]
pub fn is_fq_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("https://") || lower.contains("http://")
}

/// Probe the first 200+ bytes of a stream to detect an F4M `<manifest` document (`isHDS`).
pub fn is_hds(peek: &[u8]) -> bool {
    if peek.len() < HDS_PEEK_MIN_LEN {
        return false;
    }

    let decoded = if peek.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = peek[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else if peek.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = peek[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(peek).into_owned()
    };

    decoded.contains("<manifest")
}

/// Parse an Adobe Segment Run Table (`asrt`) box, returning the remaining slice after the box.
pub fn parse_asrt<'a>(s: &mut HdsStream, data: &'a [u8]) -> VlcResult<&'a [u8]> {
    if data.len() < 14 {
        return Err(VlcError::Generic("not enough asrt data".into()));
    }
    let asrt_len = read_u32_be(data).ok_or_else(|| VlcError::Generic("truncated asrt".into()))?;
    if (asrt_len as usize) > data.len() {
        return Err(VlcError::Generic(format!(
            "not enough asrt data ({asrt_len}, {})",
            data.len()
        )));
    }
    if &data[4..8] != b"asrt" {
        return Err(VlcError::Generic("can't find asrt in bootstrap".into()));
    }

    // 4 bytes size + 4 bytes 'asrt' + 4 bytes version/flags
    let mut pos = 12usize;
    let mut quality_entry_count = data[pos];
    pos += 1;

    let mut quality_found = s.quality_segment_modifier.is_none();

    while quality_entry_count > 0 {
        quality_entry_count -= 1;
        let (entry, consumed) = read_cstr(&data[pos..])
            .ok_or_else(|| VlcError::Generic("couldn't find quality entry string in asrt".into()))?;
        pos += consumed;

        if !quality_found {
            if let Some(modifier) = s.quality_segment_modifier.as_deref() {
                if entry.starts_with(modifier) {
                    quality_found = true;
                }
            }
        }

        if pos >= data.len() {
            return Err(VlcError::Generic(
                "premature end of asrt in quality entries".into(),
            ));
        }
    }

    if data.len().saturating_sub(pos) < 4 {
        return Err(VlcError::Generic(
            "premature end of asrt after quality entries".into(),
        ));
    }

    let segment_run_entry_count =
        read_u32_be(&data[pos..]).ok_or_else(|| VlcError::Generic("missing segment count".into()))?;
    pos += 4;

    let needed_bytes = (segment_run_entry_count as usize)
        .checked_mul(8)
        .ok_or_else(|| VlcError::Generic("segment run count overflow".into()))?;
    if data.len().saturating_sub(pos) < needed_bytes {
        return Err(VlcError::Generic(
            "not enough data in asrt for segment run entries".into(),
        ));
    }

    if segment_run_entry_count as usize >= MAX_HDS_SEGMENT_RUNS
        || s.segment_runs.len().saturating_add(segment_run_entry_count as usize)
            >= MAX_HDS_SEGMENT_RUNS
    {
        return Err(VlcError::Generic("too many segment runs".into()));
    }

    for _ in 0..segment_run_entry_count {
        let first_segment = read_u32_be(&data[pos..]).unwrap_or(0);
        let fragments_per_segment = read_u32_be(&data[pos + 4..]).unwrap_or(0);
        pos += 8;
        if quality_found {
            s.segment_runs.push(SegmentRun {
                first_segment,
                fragments_per_segment,
            });
        } else {
            s.segment_runs.push(SegmentRun::default());
        }
    }

    Ok(&data[pos..])
}

/// Parse an Adobe Fragment Run Table (`afrt`) box, returning the remaining slice after the box.
pub fn parse_afrt<'a>(s: &mut HdsStream, data: &'a [u8]) -> VlcResult<&'a [u8]> {
    if data.len() < 9 {
        return Err(VlcError::Generic("not enough afrt data".into()));
    }
    let afrt_len = read_u32_be(data).ok_or_else(|| VlcError::Generic("truncated afrt".into()))?;
    if (afrt_len as usize) > data.len() {
        return Err(VlcError::Generic(format!(
            "not enough afrt data ({afrt_len}, {})",
            data.len()
        )));
    }
    if &data[4..8] != b"afrt" {
        return Err(VlcError::Generic("can't find afrt in bootstrap".into()));
    }

    // 4 bytes size + 4 bytes 'afrt' + 4 bytes version/flags
    let mut pos = 12usize;
    if data.len().saturating_sub(pos) < 9 {
        return Err(VlcError::Generic("afrt is too short".into()));
    }

    s.afrt_timescale = read_u32_be(&data[pos..])
        .ok_or_else(|| VlcError::Generic("missing afrt timescale".into()))?;
    pos += 4;

    let mut quality_found = s.quality_segment_modifier.is_none();
    let mut quality_entry_count = data[pos];
    pos += 1;

    while quality_entry_count > 0 {
        quality_entry_count -= 1;
        let (entry, consumed) = read_cstr(&data[pos..])
            .ok_or_else(|| VlcError::Generic("couldn't find quality entry string in afrt".into()))?;
        pos += consumed;

        if !quality_found {
            if let Some(modifier) = s.quality_segment_modifier.as_deref() {
                if entry.starts_with(modifier) {
                    quality_found = true;
                }
            }
        }
    }

    if data.len().saturating_sub(pos) < 5 {
        return Err(VlcError::Generic(
            "no more space in afrt after quality entries".into(),
        ));
    }

    let fragment_run_entry_count = read_u32_be(&data[pos..])
        .ok_or_else(|| VlcError::Generic("missing fragment run entry count".into()))?;
    pos += 4;

    for _ in 0..fragment_run_entry_count {
        if data.len().saturating_sub(pos) < 16 {
            return Err(VlcError::Generic("not enough data in afrt".into()));
        }
        if s.fragment_runs.len() >= MAX_HDS_FRAGMENT_RUNS {
            return Err(VlcError::Generic("too many fragment runs".into()));
        }

        let fragment_number_start = read_u32_be(&data[pos..]).unwrap_or(0);
        let fragment_timestamp = read_u64_be(&data[pos + 4..]).unwrap_or(0);
        let fragment_duration = read_u32_be(&data[pos + 12..]).unwrap_or(0);
        pos += 16;

        let discont = if fragment_duration == 0 {
            let d = *data
                .get(pos)
                .ok_or_else(|| VlcError::Generic("missing discontinuity byte in afrt".into()))?;
            pos += 1;
            d
        } else {
            0
        };

        s.fragment_runs.push(FragmentRun {
            fragment_number_start,
            fragment_duration,
            fragment_timestamp,
            discont,
        });
    }

    if let Some(last) = s.fragment_runs.last() {
        if last.fragment_number_start == 0
            && last.fragment_timestamp == 0
            && last.fragment_duration == 0
            && last.discont == 0
        {
            // Ignore trailing sentinel entry.
            s.fragment_runs.pop();
        }
    }

    Ok(&data[pos..])
}

/// Parse an Adobe Bootstrap (`abst`) box into `s` (`parse_BootstrapData`).
pub fn parse_bootstrap_data(s: &mut HdsStream, data: &[u8]) -> VlcResult<()> {
    if data.len() < 29 {
        return Err(VlcError::Generic("not enough bootstrap data".into()));
    }
    let abst_len = read_u32_be(data).ok_or_else(|| VlcError::Generic("truncated abst".into()))?;
    if (abst_len as usize) > data.len() {
        return Err(VlcError::Generic("not enough bootstrap data".into()));
    }
    if &data[4..8] != b"abst" {
        return Err(VlcError::Generic("can't find abst in bootstrap".into()));
    }

    // 4 (size) + 4 ('abst') + 4 (version/flags) + 4 (bootstrapinfoVersion) + 1 (profile/live/update) = 17
    let mut pos = 17usize;
    if data.len().saturating_sub(pos) < 20 {
        return Err(VlcError::Generic("bootstrap header too short".into()));
    }

    s.timescale = read_u32_be(&data[pos..]).unwrap_or(0);
    pos += 4;
    s.live_current_time = read_u64_be(&data[pos..]).unwrap_or(0);
    pos += 8;
    // Skip SMPTE time code offset (8 bytes)
    pos += 8;

    let (movie_id, consumed) = read_cstr(&data[pos..])
        .ok_or_else(|| VlcError::Generic("missing movie identifier in abst".into()))?;
    s.movie_id = Some(movie_id);
    pos += consumed;

    if data.len().saturating_sub(pos) < 4 {
        return Err(VlcError::Generic(
            "not enough bootstrap after movie identifier".into(),
        ));
    }

    let server_entry_count = data[pos];
    pos += 1;
    s.server_entries.clear();

    for _ in 0..server_entry_count {
        let (entry, c) = read_cstr(&data[pos..])
            .ok_or_else(|| VlcError::Generic("couldn't find server entry".into()))?;
        pos += c;
        if s.server_entries.len() < MAX_HDS_SERVERS {
            s.server_entries.push(entry);
        }
        if pos >= data.len() {
            return Err(VlcError::Generic(
                "premature end of bootstrap info while reading servers".into(),
            ));
        }
    }

    if data.len().saturating_sub(pos) < 3 {
        return Err(VlcError::Generic("not enough bootstrap after servers".into()));
    }

    s.quality_segment_modifier = None;
    let quality_entry_count = data[pos];
    pos += 1;
    if quality_entry_count > 1 {
        return Err(VlcError::Generic(
            "multiple quality levels in bootstrap are unsupported".into(),
        ));
    }

    for _ in 0..quality_entry_count {
        let (_, c) = read_cstr(&data[pos..])
            .ok_or_else(|| VlcError::Generic("unterminated quality entry".into()))?;
        pos += c;
    }

    if data.len().saturating_sub(pos) < 2 {
        return Err(VlcError::Generic(
            "not enough bootstrap after quality entries".into(),
        ));
    }

    // Ignore DrmData
    let (_, c) =
        read_cstr(&data[pos..]).ok_or_else(|| VlcError::Generic("couldn't find DRM data".into()))?;
    pos += c;

    if data.len().saturating_sub(pos) < 2 {
        return Err(VlcError::Generic(
            "not enough bootstrap after DRM data".into(),
        ));
    }

    // Ignore metadata
    let (_, c) =
        read_cstr(&data[pos..]).ok_or_else(|| VlcError::Generic("couldn't find metadata".into()))?;
    pos += c;

    if data.len().saturating_sub(pos) < 2 {
        return Err(VlcError::Generic(
            "not enough bootstrap after metadata".into(),
        ));
    }

    let asrt_count = data[pos];
    pos += 1;

    s.segment_runs.clear();
    let mut rem = &data[pos..];
    for _ in 0..asrt_count {
        if rem.is_empty() {
            break;
        }
        rem = parse_asrt(s, rem)?;
    }

    if rem.is_empty() {
        return Err(VlcError::Generic("couldn't find afrt data".into()));
    }

    let afrt_count = rem[0];
    rem = &rem[1..];
    s.fragment_runs.clear();
    for _ in 0..afrt_count {
        if rem.is_empty() {
            break;
        }
        rem = parse_afrt(s, rem)?;
    }

    Ok(())
}

/// ASCII whitespace predicate matching `is_whitespace` in `hds.c`.
#[inline]
pub fn is_whitespace(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// Trim leading and trailing ASCII whitespace matching `whitespace_substr`.
pub fn whitespace_substr(input: &str) -> &str {
    let bytes = input.as_bytes();
    let mut start = 0usize;
    let mut end = bytes.len();
    while start < end && is_whitespace(bytes[start]) {
        start += 1;
    }
    while end > start && is_whitespace(bytes[end - 1]) {
        end -= 1;
    }
    &input[start..end]
}

/// Locate the `mdat` box in an MP4 fragment, returning `(payload_offset, payload_len)`.
pub fn find_chunk_mdat(chunk_data: &[u8]) -> VlcResult<(usize, usize)> {
    let mut offset = 0usize;

    loop {
        if chunk_data.len().saturating_sub(offset) < 8 {
            return Err(VlcError::Generic("couldn't find mdat in box 1".into()));
        }

        let mut boxsize = read_u32_be(&chunk_data[offset..]).unwrap_or(0) as u64;
        let boxname = &chunk_data[offset + 4..offset + 8];
        let (boxdata_offset, next_offset) = if boxsize == 1 {
            if chunk_data.len().saturating_sub(offset + 8) < 12 {
                return Err(VlcError::Generic("couldn't find mdat in box 2".into()));
            }
            boxsize = read_u64_be(&chunk_data[offset + 8..]).unwrap_or(0);
            if boxsize < 16 {
                return Err(VlcError::Generic("invalid extended box size".into()));
            }
            let box_len = usize::try_from(boxsize)
                .map_err(|_| VlcError::Generic("box size overflow".into()))?;
            let data_off = offset + 16;
            let next = offset
                .checked_add(box_len)
                .ok_or_else(|| VlcError::Generic("box offset overflow".into()))?;
            (data_off, next)
        } else {
            if boxsize < 8 {
                return Err(VlcError::Generic("invalid box size".into()));
            }
            let data_off = offset + 8;
            let next = offset
                .checked_add(boxsize as usize)
                .ok_or_else(|| VlcError::Generic("box offset overflow".into()))?;
            (data_off, next)
        };

        if boxname == b"mdat" {
            let mdat_len = chunk_data.len().saturating_sub(boxdata_offset);
            return Ok((boxdata_offset, mdat_len));
        }

        if next_offset <= offset || next_offset > chunk_data.len() {
            return Err(VlcError::Generic("couldn't find mdat box".into()));
        }
        offset = next_offset;
    }
}

/// Construct the fragment URL matching `download_chunk` in `hds.c`.
pub fn build_fragment_url(
    sys_base_url: &str,
    stream: &HdsStream,
    seg_num: u32,
    frag_num: u32,
) -> String {
    let mut server_base = sys_base_url;
    if let Some(first_server) = stream.server_entries.first() {
        if !first_server.is_empty() {
            server_base = first_server.as_str();
        }
    }

    let quality = stream.quality_segment_modifier.as_deref().unwrap_or("");
    let mut movie_id = "";
    if let Some(url) = stream.url.as_deref() {
        if !url.is_empty() {
            if is_fq_url(url) {
                server_base = url;
            } else {
                movie_id = url;
            }
        }
    }

    format!("{server_base}/{movie_id}{quality}Seg{seg_num}-Frag{frag_num}")
}

/// Resolve bootstrap URL for live polling matching `live_thread` in `hds.c`.
pub fn build_abst_url(sys_base_url: &str, abst_url: &str) -> String {
    if is_fq_url(abst_url) {
        abst_url.to_string()
    } else {
        format!("{sys_base_url}/{abst_url}")
    }
}

/// Generate the next `Chunk` from fragment/segment run tables (`generate_new_chunk`).
pub fn generate_new_chunk(
    live: bool,
    duration_seconds: u64,
    last_chunk: Option<&Chunk>,
    hds_stream: &HdsStream,
) -> Option<Chunk> {
    if hds_stream.fragment_runs.is_empty() || hds_stream.segment_runs.is_empty() {
        return None;
    }

    let mut chunk = Chunk::new();
    let mut frun_entry: usize = 0;

    if let Some(last) = last_chunk {
        chunk.timestamp = last
            .timestamp
            .saturating_add(last.duration.max(0) as u64);
        chunk.frag_num = last.frag_num.saturating_add(1);
        if !live {
            frun_entry = last.frun_entry as usize;
        }
    } else {
        let first_frun = &hds_stream.fragment_runs[0];
        if live {
            if hds_stream.timescale == 0 {
                return None;
            }
            chunk.timestamp = (hds_stream.live_current_time as u128
                * hds_stream.afrt_timescale as u128
                / hds_stream.timescale as u128) as u64;
        } else {
            chunk.timestamp = first_frun.fragment_timestamp;
            chunk.frag_num = first_frun.fragment_number_start;
        }
    }

    let mut found_frun = false;
    while frun_entry < hds_stream.fragment_runs.len() {
        let frun = &hds_stream.fragment_runs[frun_entry];

        // Check for discontinuity first.
        if frun.fragment_duration == 0 {
            if frun_entry + 1 >= hds_stream.fragment_runs.len() {
                return None;
            }
            let next_frun = &hds_stream.fragment_runs[frun_entry + 1];
            chunk.frag_num = next_frun.fragment_number_start;
            chunk.duration = next_frun.fragment_duration as i64;
            chunk.timestamp = next_frun.fragment_timestamp;
            frun_entry += 1;
            found_frun = true;
            break;
        }

        if chunk.frag_num == 0 {
            let in_range = frun_entry == hds_stream.fragment_runs.len() - 1
                || (chunk.timestamp >= frun.fragment_timestamp
                    && chunk.timestamp < hds_stream.fragment_runs[frun_entry + 1].fragment_timestamp);
            if in_range {
                let offset = chunk.timestamp.saturating_sub(frun.fragment_timestamp);
                chunk.frag_num = frun
                    .fragment_number_start
                    .saturating_add((offset / frun.fragment_duration as u64) as u32);
                chunk.duration = frun.fragment_duration as i64;
            }
        }

        let next_starts_after = frun_entry == hds_stream.fragment_runs.len() - 1
            || hds_stream.fragment_runs[frun_entry + 1].fragment_number_start > chunk.frag_num;
        if frun.fragment_number_start <= chunk.frag_num && next_starts_after {
            chunk.duration = frun.fragment_duration as i64;
            chunk.timestamp = frun.fragment_timestamp.saturating_add(
                (chunk.duration.max(0) as u64)
                    .saturating_mul((chunk.frag_num - frun.fragment_number_start) as u64),
            );
            found_frun = true;
            break;
        }

        frun_entry += 1;
    }

    if !found_frun {
        return None;
    }

    let mut segment: u32 = 0;
    let mut fragments_accum: u64 = chunk.frag_num as u64;
    for srun_entry in 0..hds_stream.segment_runs.len() {
        let srun = &hds_stream.segment_runs[srun_entry];
        if srun.fragments_per_segment == 0 {
            return None;
        }
        let delta_frags = (chunk.frag_num as u64).saturating_sub(fragments_accum);
        segment = srun
            .first_segment
            .saturating_add((delta_frags / srun.fragments_per_segment as u64) as u32);

        if srun_entry + 1 == hds_stream.segment_runs.len()
            || hds_stream.segment_runs[srun_entry + 1].first_segment > segment
        {
            break;
        }

        let seg_delta = hds_stream.segment_runs[srun_entry + 1]
            .first_segment
            .saturating_sub(srun.first_segment) as u64;
        fragments_accum =
            fragments_accum.saturating_add(seg_delta.saturating_mul(srun.fragments_per_segment as u64));
    }

    chunk.seg_num = segment;
    chunk.frun_entry = frun_entry as u32;

    if !live && hds_stream.afrt_timescale > 0 {
        let end_seconds = chunk
            .timestamp
            .saturating_add(chunk.duration.max(0) as u64)
            / (hds_stream.afrt_timescale as u64);
        if end_seconds >= duration_seconds {
            chunk.eof = true;
        }
    }

    Some(chunk)
}

/// Maintain live chunk queue against `live_current_time`, returning `true` if new chunks were queued.
pub fn maintain_live_chunks(hds_stream: &mut HdsStream) -> bool {
    if hds_stream.chunks.is_empty() {
        if let Some(first) = generate_new_chunk(true, 0, None, hds_stream) {
            hds_stream.chunks.push_back(first);
            hds_stream.chunks_liveread_idx = 0;
        }
    }

    let mut dl = false;
    if hds_stream.afrt_timescale > 0 {
        let mut idx = 0usize;
        while idx < hds_stream.chunks.len() {
            let scaled_ts = (hds_stream.chunks[idx].timestamp as u128
                * hds_stream.timescale as u128
                / hds_stream.afrt_timescale as u128) as u64;
            if scaled_ts > hds_stream.live_current_time {
                break;
            }
            if idx + 1 < hds_stream.chunks.len() {
                idx += 1;
            } else if let Some(next_chunk) =
                generate_new_chunk(true, 0, Some(&hds_stream.chunks[idx]), hds_stream)
            {
                hds_stream.chunks.push_back(next_chunk);
                idx += 1;
                dl = true;
            } else {
                break;
            }
        }
    }

    while hds_stream.chunks.len() > 1 {
        let should_prune = {
            let front = &hds_stream.chunks[0];
            front.data.is_some() && front.mdat_pos >= front.mdat_len
        };
        if !should_prune {
            break;
        }
        hds_stream.pop_front_chunk();
    }

    dl
}

/// Read `mdat` payload bytes from `stream`'s chunks into `out` (`read_chunk_data`).
///
/// Returns `(bytes_copied, should_signal_downloader)`.
pub fn read_chunk_data(
    live: bool,
    duration_seconds: u64,
    stream: &mut HdsStream,
    out: &mut [u8],
) -> (usize, bool) {
    let mut written = 0usize;
    let mut dl = false;

    if let Some(front) = stream.chunks.front() {
        if front.eof && front.mdat_pos >= front.mdat_len {
            return (0, false);
        }
    }

    let mut idx = if live {
        stream.chunks_liveread_idx.min(stream.chunks.len())
    } else {
        0
    };

    while idx < stream.chunks.len() && written < out.len() {
        let (has_data, is_eof, is_failed, mdat_pos, mdat_len, mdat_offset) = {
            let c = &stream.chunks[idx];
            (
                c.data.is_some(),
                c.eof,
                c.failed,
                c.mdat_pos,
                c.mdat_len,
                c.mdat_offset,
            )
        };

        if !has_data || (is_eof && mdat_pos >= mdat_len) {
            break;
        }

        if mdat_pos < mdat_len {
            let remaining_in_chunk = (mdat_len - mdat_pos) as usize;
            let remaining_out = out.len() - written;
            let cp_len = remaining_in_chunk.min(remaining_out);

            if let Some(data) = stream.chunks[idx].data.as_deref() {
                let src_start = mdat_offset.saturating_add(mdat_pos as usize);
                let src_end = src_start.saturating_add(cp_len).min(data.len());
                let actual_cp = src_end.saturating_sub(src_start);
                out[written..written + actual_cp].copy_from_slice(&data[src_start..src_end]);
                written += actual_cp;
                stream.chunks[idx].mdat_pos += actual_cp as u32;
            }
        }

        let finished_or_failed =
            stream.chunks[idx].mdat_pos >= stream.chunks[idx].mdat_len || is_failed;

        if !live && finished_or_failed {
            if idx + 1 >= stream.chunks.len() && !is_eof {
                let next_chunk =
                    generate_new_chunk(live, duration_seconds, Some(&stream.chunks[idx]), stream);
                if let Some(c) = next_chunk {
                    stream.chunks.push_back(c);
                    dl = true;
                }
            }
            if !is_eof {
                if idx == 0 {
                    stream.pop_front_chunk();
                } else {
                    stream.chunks.remove(idx);
                }
                continue;
            }
        } else if live && finished_or_failed {
            idx += 1;
            continue;
        }
    }

    if live {
        stream.chunks_liveread_idx = idx;
    } else if !stream.chunks.is_empty() && stream.afrt_timescale > 0 {
        let mut total_duration = stream.chunks[0].duration.max(0) as u64;
        let mut i = 0usize;
        while i < stream.chunks.len()
            && total_duration / (stream.afrt_timescale as u64) < stream.download_leadtime
            && !stream.chunks[i].eof
        {
            if i + 1 >= stream.chunks.len() {
                let next_chunk =
                    generate_new_chunk(live, duration_seconds, Some(&stream.chunks[i]), stream);
                if let Some(c) = next_chunk {
                    stream.chunks.push_back(c);
                    dl = true;
                } else {
                    break;
                }
            }
            if !stream.chunks[i].eof {
                i += 1;
                if i < stream.chunks.len() {
                    total_duration =
                        total_duration.saturating_add(stream.chunks[i].duration.max(0) as u64);
                }
            }
        }
    }

    (written, dl)
}

#[inline]
fn write_int_24(p: &mut [u8], val: u32) {
    p[0] = ((val & 0x00FF_0000) >> 16) as u8;
    p[1] = ((val & 0x0000_FF00) >> 8) as u8;
    p[2] = (val & 0x0000_00FF) as u8;
}

#[inline]
fn write_int_32(p: &mut [u8], val: u32) {
    p[0] = ((val & 0xFF00_0000) >> 24) as u8;
    p[1] = ((val & 0x00FF_0000) >> 16) as u8;
    p[2] = ((val & 0x0000_FF00) >> 8) as u8;
    p[3] = (val & 0x0000_00FF) as u8;
}

/// Build the initial FLV header and optional AMF script metadata tag (`write_flv_header_and_metadata`).
pub fn write_flv_header_and_metadata(metadata_payload: Option<&[u8]>) -> Vec<u8> {
    let payload = match metadata_payload {
        Some(p) if !p.is_empty() => p,
        _ => return FLV_HEADER_BYTES.to_vec(),
    };

    let metadata_packet_len = FLV_TAG_HEADER_LEN + payload.len();
    let total_len = FLV_FILE_HEADER_LEN + metadata_packet_len;
    let mut buf = vec![0u8; total_len];

    buf[..FLV_FILE_HEADER_LEN].copy_from_slice(&FLV_HEADER_BYTES);

    let mut pos = FLV_FILE_HEADER_LEN;
    buf[pos] = SCRIPT_TAG;
    pos += 1;

    write_int_24(&mut buf[pos..pos + 3], payload.len() as u32);
    pos += 3;

    // 7 zero bytes for timestamp (3) + timestamp extended (1) + stream ID (3)
    pos += 7;

    buf[pos..pos + payload.len()].copy_from_slice(payload);
    pos += payload.len();

    write_int_32(&mut buf[pos..pos + 4], metadata_packet_len as u32);

    buf
}

/// Decode Base64 bytes (ignoring ASCII whitespace), matching `vlc_b64_decode_binary`.
pub fn b64_decode(input: &str) -> VlcResult<Vec<u8>> {
    fn decode_char(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut quartet = [0u8; 4];
    let mut q_len = 0usize;
    let mut pad = 0usize;

    for b in input.bytes() {
        if is_whitespace(b) {
            continue;
        }
        if b == b'=' {
            if q_len < 2 {
                return Err(VlcError::InvalidArg("invalid base64 padding".into()));
            }
            quartet[q_len] = 0;
            q_len += 1;
            pad += 1;
        } else {
            if pad > 0 {
                return Err(VlcError::InvalidArg("data after base64 padding".into()));
            }
            let val = decode_char(b)
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 character".into()))?;
            quartet[q_len] = val;
            q_len += 1;
        }

        if q_len == 4 {
            out.push((quartet[0] << 2) | (quartet[1] >> 4));
            if pad < 2 {
                out.push((quartet[1] << 4) | (quartet[2] >> 2));
            }
            if pad == 0 {
                out.push((quartet[2] << 6) | quartet[3]);
            }
            q_len = 0;
            pad = 0;
        }
    }

    if q_len != 0 {
        return Err(VlcError::InvalidArg("truncated base64 input".into()));
    }

    Ok(out)
}

fn unescape_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn parse_xml_attributes(raw: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && is_whitespace(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && !is_whitespace(bytes[i]) && bytes[i] != b'=' {
            i += 1;
        }
        let name = &raw[name_start..i];
        while i < bytes.len() && is_whitespace(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && is_whitespace(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote == b'"' || quote == b'\'' {
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            let val = unescape_xml_entities(&raw[val_start..i]);
            if i < bytes.len() {
                i += 1;
            }
            attrs.push((name.to_string(), val));
        } else {
            let val_start = i;
            while i < bytes.len() && !is_whitespace(bytes[i]) {
                i += 1;
            }
            attrs.push((name.to_string(), unescape_xml_entities(&raw[val_start..i])));
        }
    }
    attrs
}

/// Parse an F4M XML manifest string (`parse_Manifest`).
pub fn parse_manifest_xml(xml: &str) -> VlcResult<Manifest> {
    let mut manifest = Manifest::default();
    let mut element_stack: Vec<String> = Vec::new();
    let mut bootstrap_idx: usize = 0;

    let bytes = xml.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if xml[i..].starts_with("<!--") {
                if let Some(end_rel) = xml[i + 4..].find("-->") {
                    i += 4 + end_rel + 3;
                    continue;
                } else {
                    return Err(VlcError::Generic("unterminated XML comment".into()));
                }
            }
            if xml[i..].starts_with("<?") {
                if let Some(end_rel) = xml[i + 2..].find("?>") {
                    i += 2 + end_rel + 2;
                    continue;
                } else {
                    return Err(VlcError::Generic("unterminated XML processing instruction".into()));
                }
            }
            if xml[i..].starts_with("<![CDATA[") {
                if let Some(end_rel) = xml[i + 9..].find("]]>") {
                    let cdata = &xml[i + 9..i + 9 + end_rel];
                    handle_xml_text(
                        cdata,
                        &element_stack,
                        bootstrap_idx,
                        &mut manifest,
                    )?;
                    i += 9 + end_rel + 3;
                    continue;
                } else {
                    return Err(VlcError::Generic("unterminated CDATA section".into()));
                }
            }

            let tag_end_rel = xml[i + 1..]
                .find('>')
                .ok_or_else(|| VlcError::Generic("unterminated XML tag".into()))?;
            let tag_inner = xml[i + 1..i + 1 + tag_end_rel].trim();
            i += 1 + tag_end_rel + 1;

            if let Some(closing_name) = tag_inner.strip_prefix('/') {
                let name = closing_name.trim();
                if element_stack.last().map(String::as_str) == Some("bootstrapInfo") {
                    if bootstrap_idx + 1 < MAX_BOOTSTRAP_INFO {
                        bootstrap_idx += 1;
                    }
                }
                if let Some(top) = element_stack.pop() {
                    if top != name {
                        return Err(VlcError::Generic(format!(
                            "mismatched XML end tag </{name}> for <{top}>"
                        )));
                    }
                }
                continue;
            }

            let (body, self_closing) = match tag_inner.strip_suffix('/') {
                Some(stripped) => (stripped.trim_end(), true),
                None => (tag_inner, false),
            };

            let (tag_name, attr_str) = match body.find(|c: char| c.is_ascii_whitespace()) {
                Some(ws) => (&body[..ws], &body[ws..]),
                None => (body, ""),
            };
            // Strip optional namespace prefix when matching element names.
            let local_name = tag_name.rsplit(':').next().unwrap_or(tag_name);

            if element_stack.len() >= MAX_XML_DEPTH {
                return Err(VlcError::Generic("too many XML elements".into()));
            }
            element_stack.push(local_name.to_string());

            let attrs = parse_xml_attributes(attr_str);
            if local_name == "media" {
                if manifest.medias.len() >= MAX_MEDIA_ELEMENTS {
                    return Err(VlcError::Generic("too many media elements".into()));
                }
                let mut media = MediaInfo::default();
                for (k, v) in attrs {
                    match k.as_str() {
                        "streamId" => media.stream_id = Some(v),
                        "url" => media.media_url = Some(v),
                        "bootstrapInfoId" => media.bootstrap_id = Some(v),
                        "bitrate" => {
                            media.bitrate = v.trim().parse::<u32>().unwrap_or(0);
                        }
                        _ => {}
                    }
                }
                manifest.medias.push(media);
            } else if local_name == "bootstrapInfo" && bootstrap_idx < MAX_BOOTSTRAP_INFO {
                while manifest.bootstraps.len() <= bootstrap_idx {
                    manifest.bootstraps.push(BootstrapInfo::default());
                }
                let bs = &mut manifest.bootstraps[bootstrap_idx];
                for (k, v) in attrs {
                    match k.as_str() {
                        "url" => bs.url = Some(v),
                        "id" => bs.id = Some(v),
                        "profile" => bs.profile = Some(v),
                        _ => {}
                    }
                }
            }

            if self_closing {
                if local_name == "bootstrapInfo" && bootstrap_idx + 1 < MAX_BOOTSTRAP_INFO {
                    bootstrap_idx += 1;
                }
                element_stack.pop();
            }
        } else {
            let next_tag = xml[i..].find('<').map(|rel| i + rel).unwrap_or(xml.len());
            let text = &xml[i..next_tag];
            handle_xml_text(text, &element_stack, bootstrap_idx, &mut manifest)?;
            i = next_tag;
        }
    }

    Ok(manifest)
}

fn handle_xml_text(
    text: &str,
    element_stack: &[String],
    bootstrap_idx: usize,
    manifest: &mut Manifest,
) -> VlcResult<()> {
    let Some(current_element) = element_stack.last().map(String::as_str) else {
        return Ok(());
    };
    let trimmed = whitespace_substr(text);
    if trimmed.is_empty() {
        return Ok(());
    }

    match current_element {
        "bootstrapInfo" => {
            if bootstrap_idx < MAX_BOOTSTRAP_INFO {
                while manifest.bootstraps.len() <= bootstrap_idx {
                    manifest.bootstraps.push(BootstrapInfo::default());
                }
                if let Ok(decoded) = b64_decode(trimmed) {
                    manifest.bootstraps[bootstrap_idx].data = Some(decoded);
                }
            }
        }
        "duration" => {
            if let Ok(val) = trimmed.parse::<f64>() {
                if val.is_finite() && val >= 0.0 {
                    manifest.duration_seconds = val as u64;
                }
            }
        }
        "id" => {
            if element_stack.len() >= 2
                && element_stack[element_stack.len() - 2] == "manifest"
            {
                manifest.media_id = Some(unescape_xml_entities(trimmed));
            }
        }
        "metadata" => {
            if element_stack.len() >= 2 && element_stack[element_stack.len() - 2] == "media" {
                if let Some(media) = manifest.medias.last_mut() {
                    if media.metadata.is_none() {
                        if let Ok(decoded) = b64_decode(trimmed) {
                            if decoded.len() >= AMF_OBJECT_END.len()
                                && decoded[decoded.len() - AMF_OBJECT_END.len()..]
                                    == AMF_OBJECT_END
                            {
                                media.metadata = Some(decoded);
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_be_u32(out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    fn push_be_u64(out: &mut Vec<u8>, v: u64) {
        out.extend_from_slice(&v.to_be_bytes());
    }

    fn b64_encode(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((n >> 6) & 0x3F) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(n & 0x3F) as usize] as char
            } else {
                '='
            });
        }
        out
    }

    fn build_sample_abst(timescale: u32, live_current_time: u64) -> Vec<u8> {
        let mut asrt = Vec::new();
        push_be_u32(&mut asrt, 0); // size placeholder
        asrt.extend_from_slice(b"asrt");
        push_be_u32(&mut asrt, 0); // version/flags
        asrt.push(0); // quality_entry_count
        push_be_u32(&mut asrt, 1); // segment_run_entry_count
        push_be_u32(&mut asrt, 1); // first_segment
        push_be_u32(&mut asrt, 2); // fragments_per_segment
        let asrt_len = asrt.len() as u32;
        asrt[..4].copy_from_slice(&asrt_len.to_be_bytes());

        let mut afrt = Vec::new();
        push_be_u32(&mut afrt, 0); // size placeholder
        afrt.extend_from_slice(b"afrt");
        push_be_u32(&mut afrt, 0); // version/flags
        push_be_u32(&mut afrt, timescale);
        afrt.push(0); // quality_entry_count
        push_be_u32(&mut afrt, 2); // fragment_run_entry_count (1 real + 1 sentinel)
        push_be_u32(&mut afrt, 1); // fragment_number_start
        push_be_u64(&mut afrt, 0); // fragment_timestamp
        push_be_u32(&mut afrt, 2000); // fragment_duration
        // trailing sentinel (all zeros)
        push_be_u32(&mut afrt, 0);
        push_be_u64(&mut afrt, 0);
        push_be_u32(&mut afrt, 0);
        afrt.push(0); // discont byte because duration == 0
        let afrt_len = afrt.len() as u32;
        afrt[..4].copy_from_slice(&afrt_len.to_be_bytes());

        let mut abst = Vec::new();
        push_be_u32(&mut abst, 0); // size placeholder
        abst.extend_from_slice(b"abst");
        push_be_u32(&mut abst, 0); // version/flags
        push_be_u32(&mut abst, 1); // bootstrapinfoVersion
        abst.push(0); // profile/live/update
        push_be_u32(&mut abst, timescale);
        push_be_u64(&mut abst, live_current_time);
        push_be_u64(&mut abst, 0); // smpte offset
        abst.extend_from_slice(b"movie42\0");
        abst.push(1); // server_entry_count
        abst.extend_from_slice(b"https://cdn.example.com/hds\0");
        abst.push(0); // quality_entry_count
        abst.push(0); // drmData ""
        abst.push(0); // metadata ""
        abst.push(1); // asrt_count
        abst.extend_from_slice(&asrt);
        abst.push(1); // afrt_count
        abst.extend_from_slice(&afrt);
        let abst_len = abst.len() as u32;
        abst[..4].copy_from_slice(&abst_len.to_be_bytes());
        abst
    }

    #[test]
    fn test_is_hds_and_url_helpers() {
        let mut utf8_peek = b"<?xml version=\"1.0\"?><manifest xmlns=\"http://ns.adobe.com/f4m/1.0\">".to_vec();
        utf8_peek.resize(HDS_PEEK_MIN_LEN, b' ');
        assert!(is_hds(&utf8_peek));
        assert!(!is_hds(&utf8_peek[..199]));

        let mut utf16_le = vec![0xFFu8, 0xFE];
        for ch in "<manifest>".encode_utf16() {
            utf16_le.extend_from_slice(&ch.to_le_bytes());
        }
        utf16_le.resize(HDS_PEEK_MIN_LEN, 0);
        assert!(is_hds(&utf16_le));

        assert!(is_fq_url("HTTPS://example.com/a.f4m"));
        assert!(!is_fq_url("rel/stream.f4m"));
        assert_eq!(
            extract_base_url("https://host.test/live/manifest.f4m?token=1").unwrap(),
            "https://host.test/live"
        );
    }

    #[test]
    fn test_parse_bootstrap_and_chunk_scheduling() {
        let abst = build_sample_abst(1000, 6000);
        let mut stream = HdsStream::new();
        parse_bootstrap_data(&mut stream, &abst).unwrap();

        assert_eq!(stream.timescale, 1000);
        assert_eq!(stream.afrt_timescale, 1000);
        assert_eq!(stream.live_current_time, 6000);
        assert_eq!(stream.movie_id.as_deref(), Some("movie42"));
        assert_eq!(stream.server_entries, vec!["https://cdn.example.com/hds"]);
        assert_eq!(stream.segment_runs.len(), 1);
        // Trailing sentinel entry in afrt must have been stripped.
        assert_eq!(stream.fragment_runs.len(), 1);

        let c1 = generate_new_chunk(false, 4, None, &stream).unwrap();
        assert_eq!(c1.seg_num, 1);
        assert_eq!(c1.frag_num, 1);
        assert!(!c1.eof);

        let c2 = generate_new_chunk(false, 4, Some(&c1), &stream).unwrap();
        assert_eq!(c2.seg_num, 1);
        assert_eq!(c2.frag_num, 2);
        assert!(c2.eof);

        let c3 = generate_new_chunk(false, 10, Some(&c2), &stream).unwrap();
        assert_eq!(c3.seg_num, 1);
        assert_eq!(c3.frag_num, 3);
        assert!(!c3.eof);
    }

    #[test]
    fn test_flv_header_and_mdat_boxes() {
        let meta = [0x02u8, 0x00, 0x03, b'a', b'm', b'f', 0x00, 0x00, 0x09];
        let hdr = write_flv_header_and_metadata(Some(&meta));
        assert_eq!(&hdr[..FLV_FILE_HEADER_LEN], &FLV_HEADER_BYTES);
        assert_eq!(hdr[FLV_FILE_HEADER_LEN], SCRIPT_TAG);
        assert_eq!(hdr.len(), FLV_FILE_HEADER_LEN + FLV_TAG_HEADER_LEN + meta.len());

        // Box 1: 'afra' (12 bytes), Box 2: extended 64-bit 'mdat' box.
        let mut frag = Vec::new();
        push_be_u32(&mut frag, 12);
        frag.extend_from_slice(b"afra");
        push_be_u32(&mut frag, 0);
        push_be_u32(&mut frag, 1); // extended size marker
        frag.extend_from_slice(b"mdat");
        push_be_u64(&mut frag, 16 + 5);
        frag.extend_from_slice(b"HELLO");

        let (off, len) = find_chunk_mdat(&frag).unwrap();
        assert_eq!(&frag[off..off + len], b"HELLO");
    }

    #[test]
    fn test_manifest_parse_and_vod_read() {
        let abst = build_sample_abst(1000, 0);
        let abst_b64 = b64_encode(&abst);
        let amf_meta = [0x02u8, 0x00, 0x02, b'h', b'i', 0x00, 0x00, 0x09];
        let meta_b64 = b64_encode(&amf_meta);

        let xml = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
            <manifest xmlns="http://ns.adobe.com/f4m/1.0">
              <id>testStream</id>
              <duration>2</duration>
              <bootstrapInfo id="boot0" profile="named">{abst_b64}</bootstrapInfo>
              <media streamId="hd" url="media/" bootstrapInfoId="boot0" bitrate="800">
                <metadata>{meta_b64}</metadata>
              </media>
            </manifest>"#
        );

        let mut peek = xml.as_bytes().to_vec();
        if peek.len() < HDS_PEEK_MIN_LEN {
            peek.resize(HDS_PEEK_MIN_LEN, b' ');
        }

        let mut filter =
            HdsStreamFilter::open("https://cdn.example.com/vod/main.f4m", &peek, &xml).unwrap();
        assert!(!filter.live);
        assert_eq!(filter.hds_streams.len(), 1);
        assert_eq!(
            filter.hds_streams[0].fragment_url(&filter.base_url, 1, 1),
            "https://cdn.example.com/hds/media/Seg1-Frag1"
        );

        // Attach a fragment with an mdat payload to chunk 0.
        let mut frag = Vec::new();
        push_be_u32(&mut frag, 12);
        frag.extend_from_slice(b"mdat");
        frag.extend_from_slice(b"DATA");
        filter.hds_streams[0].chunks[0]
            .set_downloaded_data(frag)
            .unwrap();

        let mut out = [0u8; 64];
        let n_hdr = filter.read(&mut out);
        assert_eq!(n_hdr, FLV_FILE_HEADER_LEN + FLV_TAG_HEADER_LEN + amf_meta.len());
        assert_eq!(&out[..3], b"FLV");

        let n_body = filter.read(&mut out);
        assert_eq!(n_body, 4);
        assert_eq!(&out[..4], b"DATA");
        assert_eq!(filter.read(&mut out), 0);

        assert_eq!(
            filter.control(HdsControlQuery::CanSeek).unwrap(),
            HdsControlReply::Bool(false)
        );
        assert_eq!(
            filter.control(HdsControlQuery::GetSize).unwrap(),
            HdsControlReply::Size(filter.get_stream_size())
        );
    }
}
