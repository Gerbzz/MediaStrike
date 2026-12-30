//! Pure-Rust port of `videolan/vlc` `modules/stream_out/stats.c`.
//!
//! Original C header & provenance:
//! - File: `modules/stream_out/stats.c` ("Writes statistic info about stream")
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Author: Ilkka Ollakka `<ileoo at videolan dot org>`
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! The `stats` stream-output module computes per-frame and cumulative per-track
//! MD5 digests, segment counts, DTS deltas, and reduced average track duration
//! fractions (`total_duration / segments`), writing tab-separated statistics to
//! an optional output file or emitting structured log lines. It can operate as
//! either a terminal `sout output` sink or a pass-through `sout filter`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-stats-";

/// Short option name for the output file parameter.
pub const OUTPUT_OPTION: &str = "output";

/// Full VLC variable name for the output file (`SOUT_CFG_PREFIX "output"`).
pub const OUTPUT_VAR: &str = "sout-stats-output";

/// Short option name for the line prefix parameter.
pub const PREFIX_OPTION: &str = "prefix";

/// Full VLC variable name for the line prefix (`SOUT_CFG_PREFIX "prefix"`).
pub const PREFIX_VAR: &str = "sout-stats-prefix";

/// Default prefix string (`add_string(SOUT_CFG_PREFIX "prefix", "stats", ...)`).
pub const DEFAULT_PREFIX: &str = "stats";

/// Accepted `sout` option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[OUTPUT_OPTION, PREFIX_OPTION];

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Stats";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Writes statistic info about stream";

/// Primary module capability (`set_capability` for sink mode).
pub const OUTPUT_CAPABILITY: &str = "sout output";

/// Submodule capability (`set_capability` for filter mode).
pub const FILTER_CAPABILITY: &str = "sout filter";

/// Module capability score (`set_capability` priority).
pub const MODULE_SCORE: i32 = 0;

/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "stats";

/// Option label (`OUTPUT_TEXT`).
pub const OUTPUT_TEXT: &str = "Output file";

/// Option help description (`OUTPUT_LONGTEXT`).
pub const OUTPUT_LONGTEXT: &str = "Writes stats to file instead of stdout";

/// Option label (`PREFIX_TEXT`).
pub const PREFIX_TEXT: &str = "Prefix to show on output line";

/// Header written to the output file upon opening (`Open`).
pub const STATS_FILE_HEADER: &str =
    "#prefix\ttrack\ttype\tsegment_number\tdts_difference\tlength\tmd5\n";

/// MD5 digest output size in bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const VLC_HASH_MD5_DIGEST_SIZE: usize = 16;

/// MD5 digest hex string size including NUL terminator in C (`VLC_HASH_MD5_DIGEST_HEX_SIZE`).
pub const VLC_HASH_MD5_DIGEST_HEX_SIZE: usize = 33;

/// Elementary stream descriptor mirroring the `es_format_t` fields used by `stats.c`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    /// Stream identifier (`i_id`).
    pub id: i32,
    /// Elementary stream category (`i_cat`).
    pub cat: EsCategory,
    /// Codec fourcc (`i_codec`).
    pub codec: VlcFourcc,
}

impl EsFormat {
    /// Creates a minimal `EsFormat` with the given identifier, category, and codec.
    pub const fn new(id: i32, cat: EsCategory, codec: VlcFourcc) -> Self {
        Self { id, cat, codec }
    }

    /// Maps `i_cat` to the track type string used by `Add()` in `stats.c`.
    pub const fn track_type_name(&self) -> &'static str {
        match self.cat {
            EsCategory::Video => "Video",
            EsCategory::Audio => "Audio",
            EsCategory::Spu => "SPU",
            EsCategory::Data | EsCategory::Unknown => "Data",
        }
    }
}

/// Downstream `sout_stream_t` operations invoked by `stats.c` in filter mode
/// (`sout_StreamIdAdd`, `sout_StreamIdDel`, `sout_StreamIdSend`, `sout_StreamSetPCR`).
pub trait SoutStreamBackend {
    /// Downstream stream-ID handle type.
    type Id: Copy + Eq;

    /// Adds a new elementary stream to the next filter/muxer in the chain.
    fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<Self::Id>;

    /// Removes a previously added elementary stream from downstream.
    fn del_id(&mut self, id: Self::Id);

    /// Sends a frame/buffer to the downstream elementary stream.
    fn send(&mut self, id: Self::Id, frame: VlcFrame) -> VlcResult<()>;

    /// Forwards the current Program Clock Reference (PCR) downstream.
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// Operating mode of the `stats` module (`OutputOpen` vs `FilterOpen`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutMode {
    /// Terminal `sout output` sink (`stream->p_next == NULL`).
    Output,
    /// Pass-through `sout filter` (`stream->p_next != NULL`).
    Filter,
}

/// Log severity mirroring `msg_Dbg`, `msg_Info`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StatsLogLevel {
    Debug,
    Info,
    Err,
}

/// Captured log message emitted by `stats.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StatsLogEntry {
    pub level: StatsLogLevel,
    pub message: String,
}

/// Configuration for [`StatsStream`], matching `sout-stats-output` and `sout-stats-prefix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsConfig {
    /// Output file path (`sout-stats-output`). `None` or empty writes via VLC log instead.
    pub output: Option<String>,
    /// Prefix printed on each stats line (`sout-stats-prefix`, defaults to `"stats"`).
    pub prefix: String,
}

impl Default for StatsConfig {
    fn default() -> Self {
        Self {
            output: None,
            prefix: DEFAULT_PREFIX.to_owned(),
        }
    }
}

impl StatsConfig {
    /// Creates a new configuration with an optional output path and prefix.
    pub fn new(output: Option<impl Into<String>>, prefix: impl Into<String>) -> Self {
        let output = output.map(Into::into).filter(|s| !s.is_empty());
        Self {
            output,
            prefix: prefix.into(),
        }
    }

    /// Parses module options (`output`/`sout-stats-output` and `prefix`/`sout-stats-prefix`),
    /// mirroring `config_ChainParse` + `var_InheritString` in `Open()`.
    pub fn from_options<'a>(
        options: impl IntoIterator<Item = (&'a str, &'a VlcValue)>,
    ) -> VlcResult<Self> {
        let mut cfg = Self::default();
        for (key, value) in options {
            if key == OUTPUT_OPTION || key == OUTPUT_VAR {
                match value {
                    VlcValue::String(path) => {
                        cfg.output = if path.is_empty() {
                            None
                        } else {
                            Some(path.clone())
                        };
                    }
                    _ => return Err(VlcError::BadVar),
                }
            } else if key == PREFIX_OPTION || key == PREFIX_VAR {
                match value {
                    VlcValue::String(prefix) => cfg.prefix = prefix.clone(),
                    _ => return Err(VlcError::BadVar),
                }
            }
        }
        Ok(cfg)
    }
}

/// Opaque handle to a registered elementary stream track (`sout_stream_id_sys_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StatsTrackId(pub usize);

/// Read-only snapshot of a track's accumulated statistics (`sout_stream_id_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TrackStatsSnapshot {
    pub id: i32,
    pub track_type: &'static str,
    pub segment_number: u64,
    pub previous_dts: VlcTick,
    pub track_duration: VlcTick,
}

/// Encodes raw bytes into lowercase hexadecimal (`vlc_hex_encode_binary`).
pub fn vlc_hex_encode_binary(input: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(input.len() * 2);
    for &byte in input {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Reduces the fraction `nom / den` such that both terms fit within `max`
/// (`vlc_ureduce` from `src/extras/libc.c`).
///
/// Passing `max == 0` uses `u32::MAX` as the limit, matching `stats.c`.
/// Returns `(reduced_nom, reduced_den, exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    nom /= gcd;
    den /= gcd;

    if max == 0 || max > u32::MAX as u64 {
        max = u32::MAX as u64;
    }

    let mut exact = true;
    if nom > max || den > max {
        let (mut a0_num, mut a0_den) = (0_u64, 1_u64);
        let (mut a1_num, mut a1_den) = (1_u64, 0_u64);
        exact = false;

        loop {
            let x = nom / den;
            if x > max {
                break;
            }
            let Some(a2_num) = x.checked_mul(a1_num).and_then(|v| v.checked_add(a0_num)) else {
                break;
            };
            let Some(a2_den) = x.checked_mul(a1_den).and_then(|v| v.checked_add(a0_den)) else {
                break;
            };
            if a2_num > max || a2_den > max {
                break;
            }

            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2_num;
            a1_den = a2_den;
            if nom == 0 {
                break;
            }
            std::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    (nom as u32, den as u32, exact)
}

/// Pure-Rust RFC 1321 MD5 streaming hasher (`vlc_hash_md5_t`).
#[derive(Debug, Clone)]
pub struct VlcHashMd5 {
    state: [u32; 4],
    total_bytes: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Default for VlcHashMd5 {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHashMd5 {
    const INIT_STATE: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];

    const K: [u32; 64] = [
        0xd76a_a478, 0xe8c7_b756, 0x2420_70db, 0xc1bd_ceee, 0xf57c_0faf, 0x4787_c62a, 0xa830_4613,
        0xfd46_9501, 0x6980_98d8, 0x8b44_f7af, 0xffff_5bb1, 0x895c_d7be, 0x6b90_1122, 0xfd98_7193,
        0xa679_438e, 0x49b4_0821, 0xf61e_2562, 0xc040_b340, 0x265e_5a51, 0xe9b6_c7aa, 0xd62f_105d,
        0x0244_1453, 0xd8a1_e681, 0xe7d3_fbc8, 0x21e1_cde6, 0xc337_07d6, 0xf4d5_0d87, 0x455a_14ed,
        0xa9e3_e905, 0xfcef_a3f8, 0x676f_02d9, 0x8d2a_4c8a, 0xfffa_3942, 0x8771_f681, 0x6d9d_6122,
        0xfde5_380c, 0xa4be_ea44, 0x4bde_cfa9, 0xf6bb_4b60, 0xbebf_bc70, 0x289b_7ec6, 0xeaa1_27fa,
        0xd4ef_3085, 0x0488_1d05, 0xd9d4_d039, 0xe6db_99e5, 0x1fa2_7cf8, 0xc4ac_5665, 0xf429_2244,
        0x432a_ff97, 0xab94_23a7, 0xfc93_a039, 0x655b_59c3, 0x8f0c_cc92, 0xffef_f47d, 0x8584_5dd1,
        0x6fa8_7e4f, 0xfe2c_e6e0, 0xa301_4314, 0x4e08_11a1, 0xf753_7e82, 0xbd3a_f235, 0x2ad7_d2bb,
        0xeb86_d391,
    ];

    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];

    /// Initializes a new MD5 context (`vlc_hash_md5_Init`).
    pub const fn new() -> Self {
        Self {
            state: Self::INIT_STATE,
            total_bytes: 0,
            buf: [0; 64],
            buf_len: 0,
        }
    }

    /// Resets an existing MD5 context (`vlc_hash_md5_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Feeds `data` into the MD5 digest (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
        let mut offset = 0;

        if self.buf_len > 0 {
            let needed = 64 - self.buf_len;
            if data.len() < needed {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..needed]);
            let block = self.buf;
            self.transform(&block);
            self.buf_len = 0;
            offset = needed;
        }

        while offset + 64 <= data.len() {
            let block: [u8; 64] = data[offset..offset + 64]
                .try_into()
                .expect("slice length is 64");
            self.transform(&block);
            offset += 64;
        }

        let rem = data.len() - offset;
        if rem > 0 {
            self.buf[..rem].copy_from_slice(&data[offset..]);
            self.buf_len = rem;
        }
    }

    /// Finalizes the MD5 computation and returns the 16-byte digest (`vlc_hash_md5_Finish`).
    pub fn finish(mut self) -> [u8; VLC_HASH_MD5_DIGEST_SIZE] {
        let bit_len = self.total_bytes.wrapping_mul(8);

        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;

        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            self.transform(&block);
            self.buf_len = 0;
        }

        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_le_bytes());
        let block = self.buf;
        self.transform(&block);

        let mut digest = [0_u8; VLC_HASH_MD5_DIGEST_SIZE];
        for (i, word) in self.state.iter().enumerate() {
            digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        digest
    }

    /// Finalizes the MD5 computation and returns the 32-char lowercase hex string
    /// (`vlc_hash_FinishHex`).
    pub fn finish_hex(self) -> String {
        vlc_hex_encode_binary(&self.finish())
    }

    /// Convenience one-shot MD5 hex digest for a single slice.
    pub fn digest_hex(data: &[u8]) -> String {
        let mut h = Self::new();
        h.update(data);
        h.finish_hex()
    }

    fn transform(&mut self, block: &[u8; 64]) {
        let mut m = [0_u32; 16];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }

        let [mut a, mut b, mut c, mut d] = self.state;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = f
                .wrapping_add(a)
                .wrapping_add(Self::K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(temp.rotate_left(Self::SHIFTS[i]));
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }
}

/// Per-track state corresponding to `sout_stream_id_sys_t`.
#[derive(Debug, Clone)]
struct TrackState<Id> {
    id: i32,
    segment_number: u64,
    next_id: Option<Id>,
    track_type: &'static str,
    previous_dts: VlcTick,
    track_duration: VlcTick,
    hash: VlcHashMd5,
}

impl<Id> TrackState<Id> {
    fn snapshot(&self) -> TrackStatsSnapshot {
        TrackStatsSnapshot {
            id: self.id,
            track_type: self.track_type,
            segment_number: self.segment_number,
            previous_dts: self.previous_dts,
            track_duration: self.track_duration,
        }
    }
}

/// Stream-output statistics state corresponding to `sout_stream_sys_t`.
pub struct StatsStream<Id = (), W: Write = BufWriter<File>> {
    mode: SoutMode,
    output: Option<W>,
    prefix: String,
    next_track_handle: usize,
    tracks: HashMap<usize, TrackState<Id>>,
    logs: Vec<StatsLogEntry>,
}

impl StatsStream<(), BufWriter<File>> {
    /// Opens the `stats` module in terminal `sout output` mode (`OutputOpen`),
    /// creating the output file if `config.output` is specified.
    pub fn open_output(config: StatsConfig) -> VlcResult<Self> {
        Self::open(SoutMode::Output, false, config)
    }
}

impl<Id: Copy + Eq> StatsStream<Id, BufWriter<File>> {
    /// Opens the `stats` module in pass-through `sout filter` mode (`FilterOpen`),
    /// creating the output file if `config.output` is specified.
    pub fn open_filter(config: StatsConfig) -> VlcResult<Self> {
        Self::open(SoutMode::Filter, true, config)
    }

    /// Opens the `stats` module in either `Output` or `Filter` mode (`OutputOpen` / `FilterOpen`),
    /// validating `has_next` against `mode`.
    pub fn open(mode: SoutMode, has_next: bool, config: StatsConfig) -> VlcResult<Self> {
        validate_open_mode(mode, has_next)?;
        let mut logs = Vec::new();
        let output = match config.output.as_deref().filter(|p| !p.is_empty()) {
            Some(path) => match File::create(path) {
                Ok(file) => Some(BufWriter::new(file)),
                Err(err) => {
                    let msg = format!("Unable to open file '{path}' for writing: {err}");
                    logs.push(StatsLogEntry {
                        level: StatsLogLevel::Err,
                        message: msg.clone(),
                    });
                    return Err(VlcError::Io(msg));
                }
            },
            None => None,
        };
        Self::finish_open(mode, output, config.prefix, logs)
    }
}

impl<Id: Copy + Eq, W: Write> StatsStream<Id, W> {
    /// Opens the `stats` module with an explicit writer (`Some(writer)` for file/buffer
    /// output, `None` for VLC log output), validating `has_next` against `mode`.
    pub fn open_with_writer(
        mode: SoutMode,
        has_next: bool,
        config: StatsConfig,
        writer: Option<W>,
    ) -> VlcResult<Self> {
        validate_open_mode(mode, has_next)?;
        Self::finish_open(mode, writer, config.prefix, Vec::new())
    }

    fn finish_open(
        mode: SoutMode,
        mut output: Option<W>,
        prefix: String,
        logs: Vec<StatsLogEntry>,
    ) -> VlcResult<Self> {
        if let Some(ref mut w) = output {
            w.write_all(STATS_FILE_HEADER.as_bytes())
                .map_err(|e| VlcError::Io(format!("failed to write stats header: {e}")))?;
        }
        Ok(Self {
            mode,
            output,
            prefix,
            next_track_handle: 1,
            tracks: HashMap::new(),
            logs,
        })
    }

    /// Returns the operating mode (`Output` or `Filter`).
    pub const fn mode(&self) -> SoutMode {
        self.mode
    }

    /// Returns the configured line prefix (`p_sys->prefix`).
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Returns `true` when writing tab-separated statistics to an output writer.
    pub const fn has_output_writer(&self) -> bool {
        self.output.is_some()
    }

    /// Returns all log entries recorded via `msg_Dbg`, `msg_Info`, and `msg_Err`.
    pub fn logs(&self) -> &[StatsLogEntry] {
        &self.logs
    }

    /// Returns a read-only snapshot of an active track's statistics.
    pub fn track_snapshot(&self, handle: StatsTrackId) -> Option<TrackStatsSnapshot> {
        self.tracks.get(&handle.0).map(TrackState::snapshot)
    }

    /// Returns the number of currently registered tracks.
    pub fn active_track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Registers a new elementary stream (`Add`) without forwarding downstream
    /// (terminal `sout output` mode).
    pub fn add(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> StatsTrackId {
        self.add_internal(fmt, es_id, None)
    }

    /// Registers a new elementary stream and forwards `Add` downstream (`FilterAdd`).
    pub fn filter_add<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        fmt: &EsFormat,
        es_id: Option<&str>,
    ) -> StatsTrackId {
        let next_id = downstream.add_id(fmt, es_id);
        self.add_internal(fmt, es_id, next_id)
    }

    fn add_internal(
        &mut self,
        fmt: &EsFormat,
        _es_id: Option<&str>,
        next_id: Option<Id>,
    ) -> StatsTrackId {
        let track_type = fmt.track_type_name();
        let handle = StatsTrackId(self.next_track_handle);
        self.next_track_handle += 1;

        self.logs.push(StatsLogEntry {
            level: StatsLogLevel::Debug,
            message: format!(
                "{}: Adding track type:{} id:{}",
                self.prefix, track_type, fmt.id
            ),
        });

        self.tracks.insert(
            handle.0,
            TrackState {
                id: fmt.id,
                segment_number: 0,
                next_id,
                track_type,
                previous_dts: VLC_TICK_INVALID,
                track_duration: 0,
                hash: VlcHashMd5::new(),
            },
        );
        handle
    }

    /// Removes a track and emits its final summary line (`Del`) in `sout output` mode.
    pub fn del(&mut self, handle: StatsTrackId) -> VlcResult<()> {
        if let Some(track) = self.tracks.remove(&handle.0) {
            self.finish_del(track)?;
        }
        Ok(())
    }

    /// Removes a track from downstream (`sout_StreamIdDel`) and emits its final summary (`FilterDel`).
    pub fn filter_del<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        handle: StatsTrackId,
    ) -> VlcResult<()> {
        if let Some(track) = self.tracks.remove(&handle.0) {
            if let Some(next_id) = track.next_id {
                downstream.del_id(next_id);
            }
            self.finish_del(track)?;
        }
        Ok(())
    }

    fn finish_del(&mut self, track: TrackState<Id>) -> VlcResult<()> {
        let outputhash = track.hash.finish_hex();
        let (num, den, _) = vlc_ureduce(track.track_duration as u64, track.segment_number, 0);

        self.logs.push(StatsLogEntry {
            level: StatsLogLevel::Debug,
            message: format!(
                "{}: Removing track type:{} id:{}",
                self.prefix, track.track_type, track.id
            ),
        });

        let summary = format!(
            "{}: final type:{} id:{} segments:{} total_duration:{} avg_track:{}/{} md5:{}",
            self.prefix,
            track.track_type,
            track.id,
            track.segment_number,
            track.track_duration,
            num,
            den,
            outputhash
        );

        if let Some(ref mut w) = self.output {
            writeln!(w, "#{summary}")
                .map_err(|e| VlcError::Io(format!("failed to write stats summary: {e}")))?;
        } else {
            self.logs.push(StatsLogEntry {
                level: StatsLogLevel::Info,
                message: summary,
            });
        }
        Ok(())
    }

    /// Records statistics for a single frame in terminal `sout output` mode (`OutputSend`).
    pub fn send(&mut self, handle: StatsTrackId, frame: VlcFrame) -> VlcResult<()> {
        self.record_frame(handle, &frame)
    }

    /// Records statistics for every frame in a chain in terminal `sout output` mode (`OutputSend`).
    pub fn send_chain(&mut self, handle: StatsTrackId, chain: Vec<VlcFrame>) -> VlcResult<()> {
        for frame in &chain {
            self.record_frame(handle, frame)?;
        }
        Ok(())
    }

    /// Records statistics for a single frame and forwards it downstream (`FilterSend`).
    pub fn filter_send<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        handle: StatsTrackId,
        frame: VlcFrame,
    ) -> VlcResult<()> {
        self.record_frame(handle, &frame)?;
        let next_id = self
            .tracks
            .get(&handle.0)
            .and_then(|t| t.next_id)
            .ok_or_else(|| VlcError::InvalidArg("missing downstream track id".to_owned()))?;
        downstream.send(next_id, frame)
    }

    /// Records statistics for every frame in a chain and forwards each downstream (`FilterSend`).
    pub fn filter_send_chain<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        handle: StatsTrackId,
        chain: Vec<VlcFrame>,
    ) -> VlcResult<()> {
        for frame in &chain {
            self.record_frame(handle, frame)?;
        }
        let next_id = self
            .tracks
            .get(&handle.0)
            .and_then(|t| t.next_id)
            .ok_or_else(|| VlcError::InvalidArg("missing downstream track id".to_owned()))?;
        for frame in chain {
            downstream.send(next_id, frame)?;
        }
        Ok(())
    }

    fn record_frame(&mut self, handle: StatsTrackId, frame: &VlcFrame) -> VlcResult<()> {
        let track = self
            .tracks
            .get_mut(&handle.0)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown track handle {}", handle.0)))?;

        let outputhash = VlcHashMd5::digest_hex(&frame.data);
        track.hash.update(&frame.data);

        let dts_difference = if track.previous_dts != VLC_TICK_INVALID {
            frame.dts - track.previous_dts
        } else {
            VLC_TICK_INVALID
        };

        track.track_duration += if frame.length != 0 {
            frame.length
        } else {
            dts_difference
        };
        track.previous_dts = frame.dts;
        track.segment_number += 1;

        if let Some(ref mut w) = self.output {
            writeln!(
                w,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                self.prefix,
                track.id,
                track.track_type,
                track.segment_number,
                dts_difference,
                frame.length,
                outputhash
            )
            .map_err(|e| VlcError::Io(format!("failed to write stats line: {e}")))?;
        } else {
            self.logs.push(StatsLogEntry {
                level: StatsLogLevel::Debug,
                message: format!(
                    "{}: track:{} type:{} segment_number:{} dts_difference:{} length:{} dts:{} pts:{} current_duration:{} md5:{}",
                    self.prefix,
                    track.id,
                    track.track_type,
                    track.segment_number,
                    dts_difference,
                    frame.length,
                    frame.dts,
                    frame.pts,
                    track.track_duration,
                    outputhash
                ),
            });
        }
        Ok(())
    }

    /// Forwards the Program Clock Reference downstream (`SetPCR`).
    ///
    /// Matches upstream `stats.c`: PCR is not traced so it does not diverge from
    /// the tracing scheme used in `Send()`.
    pub fn set_pcr<B: SoutStreamBackend<Id = Id>>(&self, downstream: &mut B, pcr: VlcTick) {
        downstream.set_pcr(pcr);
    }

    /// Flushes any output writer and releases stream state (`Close`).
    pub fn close(mut self) -> VlcResult<()> {
        if let Some(ref mut w) = self.output {
            w.flush()
                .map_err(|e| VlcError::Io(format!("failed to flush stats output: {e}")))?;
        }
        Ok(())
    }

    /// Consumes the stream, flushes the output writer if present, and returns it.
    pub fn into_writer(mut self) -> VlcResult<Option<W>> {
        if let Some(ref mut w) = self.output {
            w.flush()
                .map_err(|e| VlcError::Io(format!("failed to flush stats output: {e}")))?;
        }
        Ok(self.output.take())
    }
}

fn validate_open_mode(mode: SoutMode, has_next: bool) -> VlcResult<()> {
    match (mode, has_next) {
        (SoutMode::Output, true) => Err(VlcError::Generic(
            "stats sout output cannot have a downstream module".to_owned(),
        )),
        (SoutMode::Filter, false) => Err(VlcError::Generic(
            "stats sout filter requires a downstream module".to_owned(),
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockBackend {
        next_id: usize,
        added: Vec<(usize, i32, Option<String>)>,
        deleted: Vec<usize>,
        sent: Vec<(usize, Vec<u8>, VlcTick)>,
        pcrs: Vec<VlcTick>,
    }

    impl SoutStreamBackend for MockBackend {
        type Id = usize;

        fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<Self::Id> {
            self.next_id += 1;
            let id = self.next_id;
            self.added.push((id, fmt.id, es_id.map(str::to_owned)));
            Some(id)
        }

        fn del_id(&mut self, id: Self::Id) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: Self::Id, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, frame.data, frame.dts));
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
    }

    #[test]
    fn md5_matches_rfc1321_test_vectors() {
        assert_eq!(
            VlcHashMd5::digest_hex(b""),
            "d41d8cd98f00b204e9800998ecf8427e"
        );
        assert_eq!(
            VlcHashMd5::digest_hex(b"abc"),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            VlcHashMd5::digest_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );

        let mut streaming = VlcHashMd5::new();
        streaming.update(b"message ");
        streaming.update(b"digest");
        assert_eq!(streaming.finish_hex(), "f96b697d7cb7938d525a2f31aaf161d0");
    }

    #[test]
    fn ureduce_matches_vlc_fraction_reduction() {
        assert_eq!(vlc_ureduce(100, 0, 0), (0, 1, true));
        assert_eq!(vlc_ureduce(60_000, 3, 0), (20_000, 1, true));
        assert_eq!(vlc_ureduce(1920, 1080, 0), (16, 9, true));

        // Forces continued-fraction approximation when exceeding max.
        let (num, den, exact) = vlc_ureduce(1_000_003, 999_983, 100);
        assert!(!exact);
        assert!(num <= 100 && den <= 100);
    }

    #[test]
    fn output_mode_writes_tsv_lines_and_final_summary() {
        let cfg = StatsConfig::from_options([
            (PREFIX_VAR, &VlcValue::String("bench".to_owned())),
            (OUTPUT_VAR, &VlcValue::String("out.tsv".to_owned())),
        ])
        .unwrap();

        let mut stream =
            StatsStream::<(), Vec<u8>>::open_with_writer(SoutMode::Output, false, cfg, Some(Vec::new()))
                .unwrap();

        let track = stream.add(
            &EsFormat::new(7, EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
            Some("video/0"),
        );

        let mut f1 = VlcFrame::new(b"abc".to_vec());
        f1.dts = VLC_TICK_0 + vlc_tick_from_ms(100);
        f1.pts = f1.dts;
        f1.length = vlc_tick_from_ms(40);

        let mut f2 = VlcFrame::new(b"def".to_vec());
        f2.dts = VLC_TICK_0 + vlc_tick_from_ms(140);
        f2.pts = f2.dts;
        f2.length = 0; // falls back to dts_difference (40 ms)

        stream.send(track, f1).unwrap();
        stream.send(track, f2).unwrap();

        let snap = stream.track_snapshot(track).unwrap();
        assert_eq!(snap.segment_number, 2);
        assert_eq!(snap.track_duration, vlc_tick_from_ms(80));

        stream.del(track).unwrap();
        let buf = stream.into_writer().unwrap().unwrap();
        let text = String::from_utf8(buf).unwrap();
        let lines: Vec<&str> = text.lines().collect();

        assert_eq!(lines.len(), 4);
        assert_eq!(
            lines[0],
            "#prefix\ttrack\ttype\tsegment_number\tdts_difference\tlength\tmd5"
        );
        assert_eq!(
            lines[1],
            format!(
                "bench\t7\tVideo\t1\t0\t{}\t900150983cd24fb0d6963f7d28e17f72",
                vlc_tick_from_ms(40)
            )
        );
        assert_eq!(
            lines[2],
            format!(
                "bench\t7\tVideo\t2\t{}\t0\t4ed9407630eb1000c0f6b63842defa7d",
                vlc_tick_from_ms(40)
            )
        );
        let cumulative_md5 = VlcHashMd5::digest_hex(b"abcdef");
        assert_eq!(
            lines[3],
            format!(
                "#bench: final type:Video id:7 segments:2 total_duration:{} avg_track:{}/1 md5:{}",
                vlc_tick_from_ms(80),
                vlc_tick_from_ms(40),
                cumulative_md5
            )
        );
    }

    #[test]
    fn filter_mode_validates_downstream_and_forwards_frames_and_pcr() {
        assert!(StatsStream::<usize, Vec<u8>>::open_with_writer(
            SoutMode::Output,
            true,
            StatsConfig::default(),
            None,
        )
        .is_err());
        assert!(StatsStream::<usize, Vec<u8>>::open_with_writer(
            SoutMode::Filter,
            false,
            StatsConfig::default(),
            None,
        )
        .is_err());

        let mut backend = MockBackend::default();
        let mut stream = StatsStream::<usize, Vec<u8>>::open_with_writer(
            SoutMode::Filter,
            true,
            StatsConfig::default(),
            None,
        )
        .unwrap();

        let fmt = EsFormat::new(3, EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        let track = stream.filter_add(&mut backend, &fmt, Some("audio/0"));

        let pcr = VLC_TICK_0 + vlc_tick_from_sec(1);
        stream.set_pcr(&mut backend, pcr);

        let mut f = VlcFrame::new(vec![1, 2, 3, 4]);
        f.dts = pcr;
        f.pts = pcr;
        f.length = vlc_tick_from_ms(20);
        stream.filter_send(&mut backend, track, f).unwrap();
        stream.filter_del(&mut backend, track).unwrap();

        assert_eq!(backend.added, vec![(1, 3, Some("audio/0".to_owned()))]);
        assert_eq!(backend.pcrs, vec![pcr]);
        assert_eq!(backend.sent, vec![(1, vec![1, 2, 3, 4], pcr)]);
        assert_eq!(backend.deleted, vec![1]);

        let info_logs: Vec<&str> = stream
            .logs()
            .iter()
            .filter(|e| e.level == StatsLogLevel::Info)
            .map(|e| e.message.as_str())
            .collect();
        assert_eq!(info_logs.len(), 1);
        assert!(info_logs[0].starts_with("stats: final type:Audio id:3 segments:1 "));
    }

    #[test]
    fn config_rejects_invalid_option_types() {
        let bad_output = StatsConfig::from_options([(OUTPUT_OPTION, &VlcValue::Int(42))]);
        assert_eq!(bad_output, Err(VlcError::BadVar));

        let bad_prefix = StatsConfig::from_options([(PREFIX_VAR, &VlcValue::Bool(false))]);
        assert_eq!(bad_prefix, Err(VlcError::BadVar));
    }
}
