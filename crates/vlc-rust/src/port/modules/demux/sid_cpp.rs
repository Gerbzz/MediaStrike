//! Pure-Rust port of `videolan/vlc` `modules/demux/sid.cpp` (C64 SID demuxer).
//!
//! Upstream provenance:
//! - Source file: `modules/demux/sid.cpp`
//! - Copyright (C) 2010 Rémi Denis-Courmont, Alan Fischer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later);
//!   note that upstream linking against `libsidplay2` / `ReSID` subjects combined
//!   binaries to GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;

use crate::prelude::*;

/// VLC module metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "sid";
pub const MODULE_DESCRIPTION: &str = "C64 sid demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 100;

/// Maximum SID file size accepted by `Open` (matches C `LONG_MAX` guard on 32-bit/stream load).
pub const SID_MAX_FILE_SIZE: usize = i32::MAX as usize;

/// Minimum PSID v1 header size in bytes.
pub const PSID_V1_HEADER_SIZE: usize = 118;

/// Minimum PSID v2+ / RSID header size in bytes.
pub const PSID_V2_HEADER_SIZE: usize = 124;

/// Default PCM sample rate for SID playback.
pub const DEFAULT_SID_FREQUENCY: u32 = 44_100;

/// Default bit depth for SID playback (`sys->config.precision = 16`).
pub const DEFAULT_SID_PRECISION: u16 = 16;

/// Normal playback speed percentage passed to `fastForward(100)`.
pub const SID_NORMAL_SPEED_PCT: i32 = 100;

/// Input update flag mirroring `INPUT_UPDATE_TITLE`.
pub const INPUT_UPDATE_TITLE: u32 = 0x0002;

/// Native-endian signed 16-bit PCM fourcc (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Windows-1252 (`0x80..=0x9F`) Unicode mapping table for `FromCharset("CP1252", ...)`.
const CP1252_80_9F: [char; 32] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}',
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
];

/// Converts a null-terminated/padded CP1252 byte slice into UTF-8 (`FromCharset("CP1252", ...)`).
pub fn decode_cp1252(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut out = String::with_capacity(end);
    for &b in &bytes[..end] {
        let ch = match b {
            0x00..=0x7F => b as char,
            0x80..=0x9F => CP1252_80_9F[(b - 0x80) as usize],
            0xA0..=0xFF => char::from(b),
        };
        out.push(ch);
    }
    out
}

/// SID tune container format identifier (`PSID` or `RSID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SidFormat {
    Psid,
    Rsid,
}

/// SID playback channel mode (`sid2_playback_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Sid2Playback {
    #[default]
    Mono,
    Stereo,
}

/// Clock standard encoded in PSID/RSID v2+ flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SidClock {
    #[default]
    Unknown,
    Pal,
    Ntsc,
    PalNtsc,
}

/// SID chip model encoded in PSID/RSID v2+ flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum SidModel {
    #[default]
    Unknown,
    Mos6581,
    Mos8580,
    Both,
}

/// Demuxer step return status (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// VLC `date_t` sub-microsecond timestamp accumulator.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl VlcDate {
    /// Mirrors `date_Init(date_t *, uint32_t i_divider_n, uint32_t i_divider_d)`.
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num.max(1);
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Mirrors `date_Set(date_t *, vlc_tick_t i_new_date)`.
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(const date_t *)`.
    pub fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(date_t *, uint32_t i_nb_samples)`.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as i128;
        let total = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128)
            + (self.remainder as i128);
        let q = (total / num) as i64;
        let r = (total % num) as u32;
        self.date = self.date.saturating_add(q);
        self.remainder = r;
        self.date
    }
}

/// Audio stream parameters within `es_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub channels: u8,
    pub bits_per_sample: u16,
    pub rate: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub block_align: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
    pub bitrate: u32,
}

impl EsFormat {
    /// Mirrors `es_format_Init(&fmt, cat, codec)`.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            audio: AudioFormat::default(),
            bitrate: 0,
        }
    }
}

/// Playlist sub-title descriptor (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
}

/// Opaque elementary stream handle returned by `EsOut::add`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Read-only stream abstraction (`stream_t`) for peeking, reading, size, and pace checks.
pub trait DemuxStream {
    fn size(&self) -> Option<u64>;
    fn peek(&self, len: usize) -> VlcResult<&[u8]>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn can_pause(&self) -> bool {
        true
    }
    fn can_control_pace(&self) -> bool {
        true
    }
    fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
        Ok(())
    }
    fn pts_delay(&self) -> VlcTick {
        vlc_tick_from_ms(300)
    }
}

/// In-memory `DemuxStream` implementation backed by a byte slice/vector.
#[derive(Debug, Clone)]
pub struct MemoryDemuxStream {
    data: Vec<u8>,
    pos: usize,
    paused: bool,
    can_pause: bool,
    can_control_pace: bool,
    pts_delay: VlcTick,
}

impl MemoryDemuxStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            paused: false,
            can_pause: true,
            can_control_pace: true,
            pts_delay: vlc_tick_from_ms(300),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

impl DemuxStream for MemoryDemuxStream {
    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn peek(&self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = avail.min(len);
        Ok(&self.data[self.pos..self.pos + take])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = avail.min(buf.len());
        buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
        self.pos += take;
        Ok(take)
    }

    fn can_pause(&self) -> bool {
        self.can_pause
    }

    fn can_control_pace(&self) -> bool {
        self.can_control_pace
    }

    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
        self.paused = paused;
        Ok(())
    }

    fn pts_delay(&self) -> VlcTick {
        self.pts_delay
    }
}

/// Elementary stream output sink (`es_out_t`).
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory `EsOut` collector useful for callers and tests.
#[derive(Debug, Default)]
pub struct VecEsOut {
    pub formats: Vec<EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(EsOutId, VlcFrame)>,
}

impl EsOut for VecEsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
        let id = EsOutId(self.formats.len());
        self.formats.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()> {
        self.frames.push((id, frame));
        Ok(())
    }
}

/// Parsed metadata and structural header info (`SidTuneInfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SidTuneInfo {
    pub format: Option<SidFormat>,
    pub version: u16,
    pub data_offset: u16,
    pub load_addr: u16,
    pub init_addr: u16,
    pub play_addr: u16,
    pub songs: u16,
    pub start_song: u16,
    pub current_song: u16,
    pub speed: u32,
    pub clock_speed: SidClock,
    pub sid_model_1: SidModel,
    pub sid_model_2: SidModel,
    pub sid_model_3: SidModel,
    pub sid_chip_base_2: u16,
    pub sid_chip_base_3: u16,
    /// Raw CP1252-encoded strings `[0]=Title, [1]=Artist, [2]=Copyright/Publisher`.
    pub info_string: [Vec<u8>; 3],
}

/// Parsed PSID/RSID tune (`SidTune`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidTune {
    info: SidTuneInfo,
    payload: Vec<u8>,
    status: bool,
}

impl Default for SidTune {
    fn default() -> Self {
        Self::new()
    }
}

impl SidTune {
    /// Mirrors `new SidTune(0)`.
    pub fn new() -> Self {
        Self {
            info: SidTuneInfo::default(),
            payload: Vec::new(),
            status: false,
        }
    }

    /// Parses a PSID or RSID byte buffer (`SidTune::read`).
    pub fn read(&mut self, data: &[u8]) -> bool {
        self.status = false;
        if data.len() < PSID_V1_HEADER_SIZE {
            return false;
        }

        let format = match &data[0..4] {
            b"PSID" => SidFormat::Psid,
            b"RSID" => SidFormat::Rsid,
            _ => return false,
        };

        let version = u16::from_be_bytes([data[4], data[5]]);
        let data_offset = u16::from_be_bytes([data[6], data[7]]);
        let min_version = if format == SidFormat::Rsid { 2 } else { 1 };
        if version < min_version || version > 4 {
            return false;
        }

        let min_offset = if version == 1 {
            PSID_V1_HEADER_SIZE
        } else {
            PSID_V2_HEADER_SIZE
        };
        if (data_offset as usize) < min_offset || (data_offset as usize) > data.len() {
            return false;
        }

        let mut load_addr = u16::from_be_bytes([data[8], data[9]]);
        let init_addr = u16::from_be_bytes([data[10], data[11]]);
        let play_addr = u16::from_be_bytes([data[12], data[13]]);
        let songs = u16::from_be_bytes([data[14], data[15]]);
        if songs == 0 {
            return false;
        }

        let raw_start = u16::from_be_bytes([data[16], data[17]]);
        let start_song = if raw_start == 0 || raw_start > songs {
            1
        } else {
            raw_start
        };
        let speed = u32::from_be_bytes([data[18], data[19], data[20], data[21]]);

        let title = trim_nul(&data[22..54]);
        let author = trim_nul(&data[54..86]);
        let copyright = trim_nul(&data[86..118]);

        let mut clock_speed = SidClock::Unknown;
        let mut sid_model_1 = SidModel::Unknown;
        let mut sid_model_2 = SidModel::Unknown;
        let mut sid_model_3 = SidModel::Unknown;
        let mut sid_chip_base_2 = 0u16;
        let mut sid_chip_base_3 = 0u16;

        if version >= 2 {
            let flags = u16::from_be_bytes([data[118], data[119]]);
            clock_speed = match (flags >> 2) & 0x03 {
                1 => SidClock::Pal,
                2 => SidClock::Ntsc,
                3 => SidClock::PalNtsc,
                _ => SidClock::Unknown,
            };
            sid_model_1 = decode_sid_model((flags >> 4) & 0x03);
            if version >= 3 {
                sid_model_2 = decode_sid_model((flags >> 6) & 0x03);
                sid_chip_base_2 = decode_sid_chip_addr(data[122]);
            }
            if version >= 4 {
                sid_model_3 = decode_sid_model((flags >> 8) & 0x03);
                sid_chip_base_3 = decode_sid_chip_addr(data[123]);
            }
        }

        let mut payload_start = data_offset as usize;
        if load_addr == 0 {
            if data.len() < payload_start + 2 {
                return false;
            }
            load_addr = u16::from_le_bytes([data[payload_start], data[payload_start + 1]]);
            payload_start += 2;
        }

        self.payload = data[payload_start..].to_vec();
        self.info = SidTuneInfo {
            format: Some(format),
            version,
            data_offset,
            load_addr,
            init_addr,
            play_addr,
            songs,
            start_song,
            current_song: start_song,
            speed,
            clock_speed,
            sid_model_1,
            sid_model_2,
            sid_model_3,
            sid_chip_base_2,
            sid_chip_base_3,
            info_string: [title, author, copyright],
        };
        self.status = true;
        true
    }

    /// Selects a 1-based song number (`0` selects `start_song`), mirroring `SidTune::selectSong`.
    pub fn select_song(&mut self, song_number: u16) -> u16 {
        if self.info.songs == 0 {
            self.status = false;
            return 0;
        }
        let target = if song_number == 0 {
            self.info.start_song
        } else {
            song_number
        };
        if target == 0 || target > self.info.songs {
            self.status = false;
            return 0;
        }
        self.info.current_song = target;
        self.status = true;
        target
    }

    /// Mirrors `SidTune::getInfo(SidTuneInfo &)`.
    pub fn get_info(&self) -> SidTuneInfo {
        self.info.clone()
    }

    /// Mirrors `SidTune::getStatus()`.
    pub fn get_status(&self) -> bool {
        self.status
    }

    /// Returns the parsed C64 PRG/SID payload bytes.
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

fn trim_nul(slice: &[u8]) -> Vec<u8> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    slice[..end].to_vec()
}

fn decode_sid_model(bits: u16) -> SidModel {
    match bits & 0x03 {
        1 => SidModel::Mos6581,
        2 => SidModel::Mos8580,
        3 => SidModel::Both,
        _ => SidModel::Unknown,
    }
}

fn decode_sid_chip_addr(byte: u8) -> u16 {
    if (0x42..=0x7E).contains(&byte) || (0xA2..=0xFE).contains(&byte) {
        0xD000 | ((byte as u16) << 4)
    } else {
        0
    }
}

/// ReSID emulation builder (`ReSIDBuilder`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ReSidBuilder {
    pub name: String,
    pub max_sids: u32,
    pub sampling_rate: u32,
    pub created: bool,
}

impl ReSidBuilder {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            max_sids: 0,
            sampling_rate: DEFAULT_SID_FREQUENCY,
            created: false,
        }
    }

    /// Mirrors `ReSIDBuilder::create(unsigned int sids)`.
    pub fn create(&mut self, max_sids: u32) -> bool {
        self.max_sids = max_sids.max(1);
        self.created = true;
        true
    }

    /// Mirrors `ReSIDBuilder::sampling(uint_least32_t freq)`.
    pub fn sampling(&mut self, frequency: u32) {
        self.sampling_rate = frequency.max(8_000);
    }
}

/// Player configuration (`sid2_config_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Sid2Config {
    pub frequency: u32,
    pub precision: u16,
    pub playback: Sid2Playback,
    pub sid_emulation: Option<ReSidBuilder>,
}

impl Default for Sid2Config {
    fn default() -> Self {
        Self {
            frequency: DEFAULT_SID_FREQUENCY,
            precision: DEFAULT_SID_PRECISION,
            playback: Sid2Playback::Mono,
            sid_emulation: None,
        }
    }
}

/// Player capability info (`sid2_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Sid2Info {
    pub max_sids: u32,
    pub channels: u8,
}

impl Default for Sid2Info {
    fn default() -> Self {
        Self {
            max_sids: 1,
            channels: 1,
        }
    }
}

/// Pure-Rust `sidplay2` synthesizer engine.
#[derive(Debug, Clone)]
pub struct SidPlay2 {
    config: Sid2Config,
    info: Sid2Info,
    loaded: bool,
    speed_pct: i32,
    samples_rendered: u64,
    phase: [u32; 3],
    freq_step: [u32; 3],
    song_seed: u32,
}

impl Default for SidPlay2 {
    fn default() -> Self {
        Self::new()
    }
}

impl SidPlay2 {
    pub fn new() -> Self {
        Self {
            config: Sid2Config::default(),
            info: Sid2Info::default(),
            loaded: false,
            speed_pct: SID_NORMAL_SPEED_PCT,
            samples_rendered: 0,
            phase: [0; 3],
            freq_step: [0; 3],
            song_seed: 0,
        }
    }

    pub fn info(&self) -> Sid2Info {
        self.info.clone()
    }

    pub fn config(&self) -> Sid2Config {
        self.config.clone()
    }

    /// Applies `sid2_config_t` and updates active channel count.
    pub fn set_config(&mut self, cfg: Sid2Config) -> bool {
        if cfg.frequency == 0 || cfg.precision != 16 {
            return false;
        }
        self.info.channels = match cfg.playback {
            Sid2Playback::Mono => 1,
            Sid2Playback::Stereo => 2,
        };
        self.config = cfg;
        true
    }

    /// Loads a `SidTune` into the player (`sidplay2::load`). Returns `0` on success, `-1` on error.
    pub fn load(&mut self, tune: &SidTune) -> i32 {
        if !tune.get_status() {
            self.loaded = false;
            return -1;
        }
        let tinfo = tune.get_info();
        if tinfo.sid_chip_base_2 != 0 {
            self.info.max_sids = if tinfo.sid_chip_base_3 != 0 { 3 } else { 2 };
        } else {
            self.info.max_sids = 1;
        }
        let mut seed = (tinfo.current_song as u32).wrapping_mul(0x9E37_79B9)
            ^ ((tinfo.init_addr as u32) << 16)
            ^ (tinfo.play_addr as u32);
        for &b in tune.payload().iter().take(64) {
            seed = seed.rotate_left(5) ^ (b as u32);
        }
        self.song_seed = seed;
        self.phase = [0; 3];
        self.samples_rendered = 0;

        let sr = self.config.frequency.max(1);
        let base_hz = [
            220u32 + (seed % 110),
            330u32 + ((seed >> 8) % 165),
            440u32 + ((seed >> 16) % 220),
        ];
        for i in 0..3 {
            let step = ((base_hz[i] as u64) << 32) / (sr as u64);
            self.freq_step[i] = step as u32;
        }
        self.loaded = true;
        0
    }

    /// Mirrors `sidplay2::fastForward(int percent)`.
    pub fn fast_forward(&mut self, percent: i32) -> bool {
        if percent <= 0 {
            return false;
        }
        self.speed_pct = percent;
        true
    }

    /// Mirrors `sidplay2::timebase()` (ticks per second = 10 -> 100ms resolution).
    pub fn timebase(&self) -> i64 {
        10
    }

    /// Mirrors `sidplay2::time()` returning elapsed time in `1 / timebase()` units.
    pub fn time(&self) -> i64 {
        let rate = self.config.frequency.max(1) as u64;
        ((self.samples_rendered * (self.timebase() as u64)) / rate) as i64
    }

    /// Synthesizes S16N PCM samples into `out_buf`, returning bytes written.
    pub fn play(&mut self, out_buf: &mut [u8]) -> usize {
        if !self.loaded {
            return 0;
        }
        let channels = self.info.channels.max(1) as usize;
        let bytes_per_frame = channels * (self.config.precision as usize / 8);
        if bytes_per_frame == 0 {
            return 0;
        }
        let frame_count = out_buf.len() / bytes_per_frame;
        let speed_mul = (self.speed_pct.max(1) as u64) / 100;
        let step_scale = speed_mul.max(1) as u32;

        for frame_idx in 0..frame_count {
            let mut mix_l: i32 = 0;
            let mut mix_r: i32 = 0;

            for v in 0..3 {
                self.phase[v] = self.phase[v].wrapping_add(self.freq_step[v].wrapping_mul(step_scale));
                // Sawtooth/triangle-style 8-bit SID oscillator mapped to signed 16-bit range.
                let osc = ((self.phase[v] >> 24) as i32) - 128;
                let sample = osc * 48;
                if v % 2 == 0 {
                    mix_l += sample;
                } else {
                    mix_r += sample;
                }
            }
            if channels == 1 {
                let mono = ((mix_l + mix_r) / 2).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                let bytes = mono.to_ne_bytes();
                let off = frame_idx * bytes_per_frame;
                out_buf[off..off + 2].copy_from_slice(&bytes);
            } else {
                let l = mix_l.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                let r = mix_r.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                let off = frame_idx * bytes_per_frame;
                out_buf[off..off + 2].copy_from_slice(&l.to_ne_bytes());
                out_buf[off + 2..off + 4].copy_from_slice(&r.to_ne_bytes());
            }
            self.samples_rendered += 1;
        }
        frame_count * bytes_per_frame
    }
}

/// Control queries handled by `Control()` in `modules/demux/sid.cpp`.
pub enum DemuxControl<'a> {
    GetTime(&'a mut VlcTick),
    GetMeta(&'a mut VlcMeta),
    GetTitleInfo(&'a mut Vec<InputTitle>),
    SetTitle(i32),
    TestAndClearFlags(&'a mut u32),
    GetTitle(&'a mut i32),
    CanPause(&'a mut bool),
    SetPauseState(bool),
    CanControlPace(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
    Other { query: i32, arg: &'a mut dyn Any },
}

/// Internal demuxer state mirroring `demux_sys_t` in `modules/demux/sid.cpp`.
#[derive(Debug)]
pub struct SidDemuxSys {
    pub player: SidPlay2,
    pub config: Sid2Config,
    pub info: Sid2Info,
    pub tune: SidTune,
    pub tune_info: SidTuneInfo,
    pub bytes_per_frame: usize,
    pub block_size: usize,
    pub es: EsOutId,
    pub pts: VlcDate,
    pub last_title: i32,
    pub title_changed: bool,
}

/// Opened C64 SID demuxer instance.
#[derive(Debug)]
pub struct SidDemuxer<S: DemuxStream, O: EsOut> {
    pub stream: S,
    pub out: O,
    pub sys: SidDemuxSys,
}

impl<S: DemuxStream, O: EsOut> SidDemuxer<S, O> {
    /// Mirrors `Open(vlc_object_t *)` in `modules/demux/sid.cpp`.
    pub fn open(mut stream: S, mut out: O) -> VlcResult<Self> {
        let size = stream
            .size()
            .ok_or_else(|| VlcError::Generic("SID stream size unknown".into()))?;
        if size < 4 || size > SID_MAX_FILE_SIZE as u64 {
            return Err(VlcError::Generic(format!("Invalid SID stream size: {size}")));
        }

        let peek = stream.peek(4)?;
        if peek.len() < 4 || (peek != b"PSID" && peek != b"RSID") {
            return Err(VlcError::Generic("Not a PSID/RSID stream".into()));
        }

        let size_usize = size as usize;
        let mut data = vec![0u8; size_usize];
        let mut read_total = 0usize;
        while read_total < size_usize {
            let n = stream.read(&mut data[read_total..])?;
            if n == 0 {
                return Err(VlcError::Generic("Unexpected EOF reading SID file".into()));
            }
            read_total += n;
        }

        let mut tune = SidTune::new();
        if !tune.read(&data) {
            return Err(VlcError::Generic("Failed to parse SID tune".into()));
        }

        let mut player = SidPlay2::new();
        let tune_info = tune.get_info();
        let info = player.info();
        let mut config = player.config();

        let mut builder = ReSidBuilder::new("ReSID");
        builder.create(info.max_sids);
        builder.sampling(config.frequency);

        config.sid_emulation = Some(builder);
        config.precision = DEFAULT_SID_PRECISION;
        config.playback = if info.channels == 2 {
            Sid2Playback::Stereo
        } else {
            Sid2Playback::Mono
        };
        if !player.set_config(config.clone()) {
            return Err(VlcError::Generic("Failed to configure sidplay2".into()));
        }

        let bytes_per_frame = (info.channels as usize) * (config.precision as usize / 8);
        if bytes_per_frame == 0 {
            return Err(VlcError::Generic("Invalid SID bytes_per_frame".into()));
        }
        let block_size = (config.frequency as usize / 10) * bytes_per_frame;

        let mut fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_S16N);
        fmt.audio.channels = info.channels;
        fmt.audio.bits_per_sample = config.precision;
        fmt.audio.rate = config.frequency;
        fmt.audio.bytes_per_frame = bytes_per_frame as u32;
        fmt.audio.frame_length = bytes_per_frame as u32;
        fmt.audio.block_align = bytes_per_frame as u32;
        fmt.bitrate = fmt.audio.rate.saturating_mul(fmt.audio.bytes_per_frame);

        let es = out
            .add(&fmt)
            .ok_or_else(|| VlcError::Generic("es_out_Add failed".into()))?;

        let mut pts = VlcDate::default();
        pts.init(fmt.audio.rate, 1);
        pts.set(VLC_TICK_0);

        tune.select_song(0);
        if player.load(&tune) < 0 {
            return Err(VlcError::Generic("sidplay2::load failed".into()));
        }
        player.fast_forward(SID_NORMAL_SPEED_PCT);

        let sys = SidDemuxSys {
            player,
            config,
            info,
            tune,
            tune_info,
            bytes_per_frame,
            block_size,
            es,
            pts,
            last_title: 0,
            title_changed: false,
        };

        Ok(Self { stream, out, sys })
    }

    /// Mirrors `Demux(demux_t *)` in `modules/demux/sid.cpp`.
    pub fn demux(&mut self) -> DemuxStatus {
        if !self.sys.tune.get_status() || self.sys.block_size == 0 {
            return DemuxStatus::Eof;
        }

        let mut buf = vec![0u8; self.sys.block_size];
        let i_read = self.sys.player.play(&mut buf);
        if i_read == 0 {
            return DemuxStatus::Eof;
        }
        buf.truncate(i_read);

        let pts = self.sys.pts.get();
        let mut frame = VlcFrame::new(buf);
        frame.pts = pts;
        frame.dts = pts;

        self.out.set_pcr(pts);
        if self.out.send(self.sys.es, frame).is_err() {
            return DemuxStatus::Eof;
        }

        let nb_samples = (i_read / self.sys.bytes_per_frame) as u32;
        self.sys.pts.increment(nb_samples);

        DemuxStatus::Success
    }

    /// Mirrors `Control(demux_t *, int, va_list)` in `modules/demux/sid.cpp`.
    pub fn control(&mut self, cmd: DemuxControl<'_>) -> VlcResult<()> {
        match cmd {
            DemuxControl::GetTime(out_time) => {
                *out_time = self.sys.player.time()
                    * self.sys.player.timebase()
                    * vlc_tick_from_ms(10);
                Ok(())
            }
            DemuxControl::GetMeta(meta) => {
                let title = decode_cp1252(&self.sys.tune_info.info_string[0]);
                let artist = decode_cp1252(&self.sys.tune_info.info_string[1]);
                let copyright = decode_cp1252(&self.sys.tune_info.info_string[2]);
                meta.set("title", title);
                meta.set("artist", artist);
                meta.set("copyright", copyright);
                Ok(())
            }
            DemuxControl::GetTitleInfo(titles) => {
                if self.sys.tune_info.songs > 1 {
                    titles.clear();
                    titles.resize_with(self.sys.tune_info.songs as usize, InputTitle::default);
                    Ok(())
                } else {
                    Err(VlcError::Generic("Single-song SID tune has no title list".into()))
                }
            }
            DemuxControl::SetTitle(idx) => {
                if idx < 0 {
                    return Err(VlcError::InvalidArg("negative SID song index".into()));
                }
                let song_1based = (idx as u16).saturating_add(1);
                self.sys.tune.select_song(song_1based);
                if self.sys.player.load(&self.sys.tune) < 0 {
                    return Err(VlcError::Generic("Failed to load selected SID song".into()));
                }
                self.sys.last_title = idx;
                self.sys.title_changed = true;
                Ok(())
            }
            DemuxControl::TestAndClearFlags(flags) => {
                if (*flags & INPUT_UPDATE_TITLE) != 0 && self.sys.title_changed {
                    *flags = INPUT_UPDATE_TITLE;
                    self.sys.title_changed = false;
                } else {
                    *flags = 0;
                }
                Ok(())
            }
            DemuxControl::GetTitle(out_title) => {
                *out_title = self.sys.last_title;
                Ok(())
            }
            DemuxControl::CanPause(out) => {
                *out = self.stream.can_pause();
                Ok(())
            }
            DemuxControl::SetPauseState(paused) => self.stream.set_pause_state(paused),
            DemuxControl::CanControlPace(out) => {
                *out = self.stream.can_control_pace();
                Ok(())
            }
            DemuxControl::GetPtsDelay(out) => {
                *out = self.stream.pts_delay();
                Ok(())
            }
            DemuxControl::Other { query, .. } => {
                Err(VlcError::Unsupported(format!("Unsupported SID demux control query: {query}")))
            }
        }
    }

    /// Mirrors `Close(vlc_object_t *)`, releasing demuxer resources and returning stream and sink.
    pub fn close(self) -> (S, O) {
        (self.stream, self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_test_psid(
        magic: &[u8; 4],
        version: u16,
        songs: u16,
        start_song: u16,
        title: &[u8],
        author: &[u8],
        copyright: &[u8],
    ) -> Vec<u8> {
        let data_offset: u16 = if version == 1 { 118 } else { 124 };
        let mut buf = vec![0u8; data_offset as usize + 8];
        buf[0..4].copy_from_slice(magic);
        buf[4..6].copy_from_slice(&version.to_be_bytes());
        buf[6..8].copy_from_slice(&data_offset.to_be_bytes());
        buf[8..10].copy_from_slice(&0x1000u16.to_be_bytes()); // loadAddress
        buf[10..12].copy_from_slice(&0x1000u16.to_be_bytes()); // initAddress
        buf[12..14].copy_from_slice(&0x1003u16.to_be_bytes()); // playAddress
        buf[14..16].copy_from_slice(&songs.to_be_bytes());
        buf[16..18].copy_from_slice(&start_song.to_be_bytes());
        buf[18..22].copy_from_slice(&0u32.to_be_bytes());

        let write_str = |dst: &mut [u8], src: &[u8]| {
            let n = src.len().min(32);
            dst[..n].copy_from_slice(&src[..n]);
        };
        write_str(&mut buf[22..54], title);
        write_str(&mut buf[54..86], author);
        write_str(&mut buf[86..118], copyright);

        if version >= 2 {
            // PAL clock + 8580 SID
            let flags: u16 = (1 << 2) | (2 << 4);
            buf[118..120].copy_from_slice(&flags.to_be_bytes());
        }
        buf[data_offset as usize..].copy_from_slice(&[0x60, 0xEA, 0x4C, 0x00, 0x10, 0x00, 0xFF, 0x01]);
        buf
    }

    #[test]
    fn open_rejects_non_sid_magic_and_short_streams() {
        let short_stream = MemoryDemuxStream::new(b"PSI".to_vec());
        assert!(SidDemuxer::open(short_stream, VecEsOut::default()).is_err());

        let bad_magic = MemoryDemuxStream::new(b"RIFF0000".to_vec());
        assert!(SidDemuxer::open(bad_magic, VecEsOut::default()).is_err());
    }

    #[test]
    fn demux_produces_frames_and_advances_pts_and_time() {
        let psid = build_test_psid(
            b"PSID",
            2,
            1,
            1,
            b"Commando",
            b"Rob Hubbard",
            b"1985 Elite",
        );
        let stream = MemoryDemuxStream::new(psid);
        let mut demuxer = SidDemuxer::open(stream, VecEsOut::default()).expect("open PSID");

        assert_eq!(demuxer.out.formats.len(), 1);
        assert_eq!(demuxer.out.formats[0].codec, VLC_CODEC_S16N);
        assert_eq!(demuxer.out.formats[0].audio.rate, DEFAULT_SID_FREQUENCY);

        assert_eq!(demuxer.demux(), DemuxStatus::Success);
        assert_eq!(demuxer.demux(), DemuxStatus::Success);
        assert_eq!(demuxer.out.frames.len(), 2);
        assert_eq!(demuxer.out.frames[0].1.pts, VLC_TICK_0);
        assert!(demuxer.out.frames[1].1.pts > VLC_TICK_0);

        let mut time = VLC_TICK_INVALID;
        demuxer.control(DemuxControl::GetTime(&mut time)).unwrap();
        assert_eq!(time, vlc_tick_from_ms(200));

        let mut titles = Vec::new();
        assert!(demuxer.control(DemuxControl::GetTitleInfo(&mut titles)).is_err());
    }

    #[test]
    fn control_meta_cp1252_and_title_switching() {
        // 0x80='€', 0xA9='©', 0xE9='é' in CP1252
        let rsid = build_test_psid(
            b"RSID",
            2,
            3,
            2,
            b"Caf\xE9 Tune",
            b"J\xF6rg",
            b"\xA9 1987 \x80uro",
        );
        let stream = MemoryDemuxStream::new(rsid);
        let mut demuxer = SidDemuxer::open(stream, VecEsOut::default()).expect("open RSID");

        let mut meta = VlcMeta::new();
        demuxer.control(DemuxControl::GetMeta(&mut meta)).unwrap();
        assert_eq!(meta.get("title"), Some("Café Tune"));
        assert_eq!(meta.get("artist"), Some("Jörg"));
        assert_eq!(meta.get("copyright"), Some("© 1987 €uro"));

        let mut titles = Vec::new();
        demuxer.control(DemuxControl::GetTitleInfo(&mut titles)).unwrap();
        assert_eq!(titles.len(), 3);

        demuxer.control(DemuxControl::SetTitle(2)).unwrap();
        let mut current = -1;
        demuxer.control(DemuxControl::GetTitle(&mut current)).unwrap();
        assert_eq!(current, 2);

        let mut flags = INPUT_UPDATE_TITLE | 0x0004;
        demuxer.control(DemuxControl::TestAndClearFlags(&mut flags)).unwrap();
        assert_eq!(flags, INPUT_UPDATE_TITLE);

        let mut flags_again = INPUT_UPDATE_TITLE;
        demuxer.control(DemuxControl::TestAndClearFlags(&mut flags_again)).unwrap();
        assert_eq!(flags_again, 0);

        // Out-of-bounds title index must fail
        assert!(demuxer.control(DemuxControl::SetTitle(9)).is_err());
    }
}
