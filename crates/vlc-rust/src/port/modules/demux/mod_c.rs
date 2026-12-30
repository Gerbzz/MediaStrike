//! Pure-Rust port of `videolan/vlc` `modules/demux/mod.c` — MOD tracker module demuxer.
//!
//! Upstream source: `modules/demux/mod.c` (~592 LOC)
//! Upstream copyright: Copyright (C) 2004-2009 VLC authors and VideoLAN
//! Upstream authors: Laurent Aimar, Konstanty Bialkowski
//! License: LGPL-2.1-or-later

use std::io::Read;
use std::sync::Mutex;

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MOD_MODULE_SHORTNAME: &str = "MOD";
pub const MOD_MODULE_DESCRIPTION: &str = "MOD demuxer (libmodplug)";
pub const MOD_MODULE_CAPABILITY: &str = "demux";
pub const MOD_MODULE_SCORE: i32 = 10;
pub const MOD_MODULE_SHORTCUT: &str = "mod";

/// Maximum file size accepted for in-memory loading (`MOD_MAX_FILE_SIZE`, 500 MB).
pub const MOD_MAX_FILE_SIZE: usize = 500 * 1000 * 1000;

/// Number of header bytes peeked during format validation.
pub const MOD_PEEK_SIZE: usize = 2048;

/// Maximum metadata list buffer size used for Instruments/Samples (`sizeof(psz_temp)`).
pub const MOD_META_TEMP_MAX: usize = 2048;

/// Module option keys and help strings.
pub const OPT_NOISE_REDUCTION: &str = "mod-noisereduction";
pub const NOISE_LONGTEXT: &str = "Enable noise reduction algorithm.";

pub const OPT_REVERB: &str = "mod-reverb";
pub const REVERB_LONGTEXT: &str = "Enable reverberation";

pub const OPT_REVERB_LEVEL: &str = "mod-reverb-level";
pub const REVERB_LEVEL_LONGTEXT: &str =
    "Reverberation level (from 0 to 100, default value is 0).";

pub const OPT_REVERB_DELAY: &str = "mod-reverb-delay";
pub const REVERB_DELAY_LONGTEXT: &str =
    "Reverberation delay, in ms. Usual values are from 40 to 200ms.";

pub const OPT_MEGABASS: &str = "mod-megabass";
pub const MEGABASS_LONGTEXT: &str = "Enable megabass mode";

pub const OPT_MEGABASS_LEVEL: &str = "mod-megabass-level";
pub const MEGABASS_LEVEL_LONGTEXT: &str =
    "Megabass mode level (from 0 to 100, default value is 0).";

pub const OPT_MEGABASS_RANGE: &str = "mod-megabass-range";
pub const MEGABASS_RANGE_LONGTEXT: &str =
    "Megabass mode cutoff frequency, in Hz. This is the maximum frequency for which the megabass effect applies. Valid values are from 10 to 100 Hz.";

pub const OPT_SURROUND: &str = "mod-surround";

pub const OPT_SURROUND_LEVEL: &str = "mod-surround-level";
pub const SURROUND_LEVEL_LONGTEXT: &str =
    "Surround effect level (from 0 to 100, default value is 0).";

pub const OPT_SURROUND_DELAY: &str = "mod-surround-delay";
pub const SURROUND_DELAY_LONGTEXT: &str =
    "Surround delay, in ms. Usual values are from 5 to 40 ms.";

/// `ModPlug_Settings::mFlags` bitmask constants.
pub const MODPLUG_ENABLE_OVERSAMPLING: u32 = 1 << 0;
pub const MODPLUG_ENABLE_NOISE_REDUCTION: u32 = 1 << 1;
pub const MODPLUG_ENABLE_REVERB: u32 = 1 << 2;
pub const MODPLUG_ENABLE_MEGABASS: u32 = 1 << 3;
pub const MODPLUG_ENABLE_SURROUND: u32 = 1 << 4;

/// `libmodplug` resampling modes (`MODPLUG_RESAMPLE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ModPlugResamplingMode {
    Nearest = 0,
    Linear = 1,
    Spline = 2,
    #[default]
    Fir = 3,
}

/// Global mutex mirroring `static vlc_mutex_t libmodplug_lock` guarding settings/load.
static LIBMODPLUG_LOCK: Mutex<()> = Mutex::new(());

/// Native `ModPlug_Settings` configuration built in `Open()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModPlugSettings {
    pub flags: u32,
    pub channels: u32,
    pub bits: u32,
    pub frequency: u32,
    pub resampling_mode: ModPlugResamplingMode,
    pub reverb_depth: i32,
    pub reverb_delay: i32,
    pub bass_amount: i32,
    pub bass_range: i32,
    pub surround_depth: i32,
    pub surround_delay: i32,
}

impl Default for ModPlugSettings {
    fn default() -> Self {
        Self {
            flags: MODPLUG_ENABLE_OVERSAMPLING | MODPLUG_ENABLE_NOISE_REDUCTION,
            channels: 2,
            bits: 16,
            frequency: 44_100,
            resampling_mode: ModPlugResamplingMode::Fir,
            reverb_depth: 0,
            reverb_delay: 40,
            bass_amount: 0,
            bass_range: 10,
            surround_depth: 0,
            surround_delay: 5,
        }
    }
}

/// User-configurable VLC module parameters for the MOD demuxer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModConfig {
    pub noise_reduction: bool,
    pub reverb: bool,
    pub reverb_level: i32,
    pub reverb_delay: i32,
    pub megabass: bool,
    pub megabass_level: i32,
    pub megabass_range: i32,
    pub surround: bool,
    pub surround_level: i32,
    pub surround_delay: i32,
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            noise_reduction: true,
            reverb: false,
            reverb_level: 0,
            reverb_delay: 40,
            megabass: false,
            megabass_level: 0,
            megabass_range: 10,
            surround: false,
            surround_level: 0,
            surround_delay: 5,
        }
    }
}

impl ModConfig {
    /// Applies a VLC variable value by option name, clamping integer ranges to module bounds.
    pub fn apply_var(&mut self, name: &str, value: &VlcValue) -> VlcResult<()> {
        match (name, value) {
            (OPT_NOISE_REDUCTION, VlcValue::Bool(v)) => self.noise_reduction = *v,
            (OPT_REVERB, VlcValue::Bool(v)) => self.reverb = *v,
            (OPT_REVERB_LEVEL, VlcValue::Int(v)) => self.reverb_level = (*v).clamp(0, 100) as i32,
            (OPT_REVERB_DELAY, VlcValue::Int(v)) => self.reverb_delay = (*v).clamp(0, 1000) as i32,
            (OPT_MEGABASS, VlcValue::Bool(v)) => self.megabass = *v,
            (OPT_MEGABASS_LEVEL, VlcValue::Int(v)) => {
                self.megabass_level = (*v).clamp(0, 100) as i32;
            }
            (OPT_MEGABASS_RANGE, VlcValue::Int(v)) => {
                self.megabass_range = (*v).clamp(10, 100) as i32;
            }
            (OPT_SURROUND, VlcValue::Bool(v)) => self.surround = *v,
            (OPT_SURROUND_LEVEL, VlcValue::Int(v)) => {
                self.surround_level = (*v).clamp(0, 100) as i32;
            }
            (OPT_SURROUND_DELAY, VlcValue::Int(v)) => {
                self.surround_delay = (*v).clamp(0, 1000) as i32;
            }
            (
                OPT_NOISE_REDUCTION
                | OPT_REVERB
                | OPT_REVERB_LEVEL
                | OPT_REVERB_DELAY
                | OPT_MEGABASS
                | OPT_MEGABASS_LEVEL
                | OPT_MEGABASS_RANGE
                | OPT_SURROUND
                | OPT_SURROUND_LEVEL
                | OPT_SURROUND_DELAY,
                _,
            ) => return Err(VlcError::BadVar),
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }

    /// Converts VLC module options into `ModPlugSettings` identically to `Open()`.
    pub fn to_modplug_settings(&self) -> ModPlugSettings {
        let mut flags = MODPLUG_ENABLE_OVERSAMPLING;
        if self.noise_reduction {
            flags |= MODPLUG_ENABLE_NOISE_REDUCTION;
        }
        if self.reverb {
            flags |= MODPLUG_ENABLE_REVERB;
        }
        if self.megabass {
            flags |= MODPLUG_ENABLE_MEGABASS;
        }
        if self.surround {
            flags |= MODPLUG_ENABLE_SURROUND;
        }

        ModPlugSettings {
            flags,
            channels: 2,
            bits: 16,
            frequency: 44_100,
            resampling_mode: ModPlugResamplingMode::Fir,
            reverb_depth: self.reverb_level.clamp(0, 100),
            reverb_delay: self.reverb_delay.clamp(0, 1000),
            bass_amount: self.megabass_level.clamp(0, 100),
            bass_range: self.megabass_range.clamp(10, 100),
            surround_depth: self.surround_level.clamp(0, 100),
            surround_delay: self.surround_delay.clamp(0, 1000),
        }
    }
}

/// Elementary stream audio format (`es_format_t` audio fields).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
}

impl AudioEsFormat {
    /// Initializes PCM output format for MOD audio (`twos` on big-endian, `araw` on little-endian).
    pub fn from_settings(settings: &ModPlugSettings) -> Self {
        #[cfg(target_endian = "big")]
        let codec = VlcFourcc::from_bytes(*b"twos");
        #[cfg(not(target_endian = "big"))]
        let codec = VlcFourcc::from_bytes(*b"araw");

        Self {
            category: EsCategory::Audio,
            codec,
            rate: settings.frequency,
            channels: settings.channels,
            bits_per_sample: settings.bits,
        }
    }

    /// Bytes per multi-channel sample frame (`i_bk = (bits / 8) * channels`).
    pub fn bytes_per_sample_frame(&self) -> usize {
        (self.bits_per_sample as usize / 8).saturating_mul(self.channels as usize)
    }

    /// Byte size requested per `Demux()` call (`(i_rate / 10) * i_bk`).
    pub fn chunk_byte_size(&self) -> usize {
        (self.rate as usize / 10).saturating_mul(self.bytes_per_sample_frame())
    }
}

/// Sample-accurate PTS tracker mirroring VLC's `date_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ModDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl ModDate {
    pub const fn new() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 0,
            remainder: 0,
        }
    }

    /// `date_Init`: sets rational divider `(divider_num / divider_den)`.
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// `date_Set`: resets timestamp and fractional remainder.
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// `date_Get`: returns the current timestamp.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// `date_Increment`: advances the date by `nb_samples` without cumulative rounding drift.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.divider_num == 0 || self.date == VLC_TICK_INVALID {
            return self.date;
        }
        let num = self.divider_num as u128;
        let total = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(self.divider_den as u128)
            .saturating_add(self.remainder as u128);
        let delta = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Magic signature entry `(offset, marker_bytes)` from `Validate()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModMarker {
    pub offset: usize,
    pub marker: &'static [u8],
}

/// Complete signature table from `modules/demux/mod.c` lines 449-496.
pub const MOD_MARKERS: &[ModMarker] = &[
    ModMarker { offset: 0, marker: b"ziRCONia" },
    ModMarker { offset: 0, marker: b"Extended Module" },
    ModMarker { offset: 44, marker: b"SCRM" },
    ModMarker { offset: 0, marker: b"IMPM" },
    ModMarker { offset: 0, marker: b"GF1PATCH110" },
    ModMarker { offset: 20, marker: b"!SCREAM!" },
    ModMarker { offset: 20, marker: b"!Scream!" },
    ModMarker { offset: 20, marker: b"BMOD2STM" },
    ModMarker { offset: 0, marker: b"MMD0" },
    ModMarker { offset: 0, marker: b"MMD1" },
    ModMarker { offset: 0, marker: b"MMD2" },
    ModMarker { offset: 0, marker: b"MMD3" },
    ModMarker { offset: 0, marker: b"MTM" },
    ModMarker { offset: 0, marker: b"DMDL" },
    ModMarker { offset: 0, marker: b"DBM0" },
    ModMarker { offset: 0, marker: b"if" },
    ModMarker { offset: 0, marker: b"JN" },
    ModMarker { offset: 0, marker: b"FAR\xfe" },
    ModMarker { offset: 0, marker: b"Extreme" },
    ModMarker { offset: 0, marker: b"OKTASONGCMOD" },
    ModMarker { offset: 44, marker: b"PTMF" },
    ModMarker { offset: 0, marker: b"MAS_UTrack_V00" },
    ModMarker { offset: 0, marker: b"DDMF" },
    ModMarker { offset: 8, marker: b"DSMFSONG" },
    ModMarker { offset: 0, marker: b"\xc1\x83\x2a\x9e" },
    ModMarker { offset: 0, marker: b"ASYLUM Music Format V1.0" },
    ModMarker { offset: 0, marker: b"AMF" },
    ModMarker { offset: 0, marker: b"PSM\xfe" },
    ModMarker { offset: 0, marker: b"PSM " },
    ModMarker { offset: 0, marker: b"MT20" },
    ModMarker { offset: 1080, marker: b"M.K." },
    ModMarker { offset: 1080, marker: b"M!K!" },
    ModMarker { offset: 1080, marker: b"M&K!" },
    ModMarker { offset: 1080, marker: b"N.T." },
    ModMarker { offset: 1080, marker: b"CD81" },
    ModMarker { offset: 1080, marker: b"OKTA" },
    ModMarker { offset: 1080, marker: b"16CN" },
    ModMarker { offset: 1080, marker: b"32CN" },
    ModMarker { offset: 1080, marker: b"FLT4" },
    ModMarker { offset: 1080, marker: b"FLT8" },
    ModMarker { offset: 1080, marker: b"6CHN" },
    ModMarker { offset: 1080, marker: b"8CHN" },
    ModMarker { offset: 1080, marker: b"FLT" },
    ModMarker { offset: 1080, marker: b"TDZ" },
    ModMarker { offset: 1081, marker: b"CHN" },
    ModMarker { offset: 1082, marker: b"CH" },
];

/// Recognized MOD tracker file extensions (`ppsz_mod_ext`).
pub const MOD_EXTENSIONS: &[&str] = &[
    "mod", "s3m", "xm", "it", "669", "amf", "ams", "dbm", "dmf", "dsm", "far", "mdl", "med", "mtm",
    "okt", "ptm", "stm", "ult", "umx", "mt2", "psm", "abc",
];

/// Extracts the file extension without leading dot, mirroring `strrchr(filepath, '.') + 1`.
pub fn extract_extension(filepath: &str) -> Option<&str> {
    filepath.rsplit_once('.').map(|(_, ext)| ext)
}

/// Checks whether `ext` matches one of `MOD_EXTENSIONS` (ASCII case-insensitive).
pub fn is_valid_mod_extension(ext: &str) -> bool {
    MOD_EXTENSIONS.iter().any(|&known| ext.eq_ignore_ascii_case(known))
}

/// Checks that once a NUL byte appears in `slice`, all trailing bytes are also NUL.
fn is_null_padded(slice: &[u8]) -> bool {
    match slice.iter().position(|&b| b == 0) {
        Some(pos) => slice[pos..].iter().all(|&b| b == 0),
        None => true,
    }
}

/// Validates a peeked file header (`Validate()` in `modules/demux/mod.c`).
pub fn validate_mod_header(peek: &[u8], ext: Option<&str>) -> VlcResult<()> {
    if peek.len() < 4 {
        return Err(VlcError::Generic("MOD validation failed: peek < 4 bytes".into()));
    }

    let has_valid_extension = ext.is_some_and(is_valid_mod_extension);

    for entry in MOD_MARKERS {
        let end = match entry.offset.checked_add(entry.marker.len()) {
            Some(end) if peek.len() >= end => end,
            _ => continue,
        };

        if &peek[entry.offset..end] == entry.marker
            && (entry.marker.len() >= 4 || has_valid_extension)
        {
            return Ok(());
        }
    }

    // ABC notation heuristic
    if ext.is_some_and(|e| e.eq_ignore_ascii_case("abc")) {
        let mut has_k = false;
        let mut has_tx = false;
        for w in peek.windows(2) {
            if w[0] == b'K' && w[1] == b':' {
                has_k = true;
            }
            if (w[0] == b'X' || w[0] == b'T') && w[1] == b':' {
                has_tx = true;
            }
        }
        if has_k && has_tx {
            return Ok(());
        }
        return Err(VlcError::Generic("MOD validation failed: invalid ABC header".into()));
    }

    // Old 15-sample Soundtracker MOD heuristic (20-byte title + 15 * 30-byte sample headers)
    if ext.is_some_and(|e| e.eq_ignore_ascii_case("mod")) && peek.len() >= 20 + 15 * 30 {
        if !is_null_padded(&peek[..20]) {
            return Err(VlcError::Generic(
                "MOD validation failed: song title not null-padded".into(),
            ));
        }

        for i in 0..15 {
            let sample = &peek[20 + i * 30..20 + (i + 1) * 30];
            if !is_null_padded(&sample[..22]) {
                return Err(VlcError::Generic(
                    "MOD validation failed: sample name not null-padded".into(),
                ));
            }
            if sample[25] > 64 {
                return Err(VlcError::Generic(
                    "MOD validation failed: sample volume > 64".into(),
                ));
            }
        }
        return Ok(());
    }

    Err(VlcError::Generic("MOD validation failed".into()))
}

/// Validates a NUL-terminated byte slice as non-empty UTF-8 (mirrors `IsUTF8` + `*psz`).
pub fn non_empty_utf8_cstr(bytes: &[u8]) -> Option<&str> {
    let nul_pos = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    if nul_pos == 0 {
        return None;
    }
    std::str::from_utf8(&bytes[..nul_pos]).ok()
}

/// Trait representing an open `ModPlugFile` handle.
pub trait ModPlugDecoder: Send {
    fn length_ms(&self) -> i64;
    fn read_pcm(&mut self, out: &mut [u8]) -> usize;
    fn seek_ms(&mut self, ms: i64);
    fn name(&self) -> &str;
    fn message(&self) -> &str;
    fn num_samples(&self) -> u32;
    fn num_instruments(&self) -> u32;
    fn num_patterns(&self) -> u32;
    fn num_channels(&self) -> u32;
    fn instrument_name(&self, index: u32) -> Option<String>;
    fn sample_name(&self, index: u32) -> Option<String>;
}

/// Backend loader trait mirroring `ModPlug_SetSettings` + `ModPlug_Load`.
pub trait ModPlugBackend {
    fn load(&mut self, data: &[u8], settings: &ModPlugSettings) -> VlcResult<Box<dyn ModPlugDecoder>>;
}

/// Result of a single `ModDemuxer::demux()` step.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxStep {
    /// Produced an audio frame together with the updated PCR timestamp.
    Frame { pcr: VlcTick, frame: VlcFrame },
    /// End of stream reached (`VLC_DEMUXER_EOF`).
    Eof,
}

/// Control queries handled by `ModDemuxer::control()` (`DEMUX_*`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetTime,
    GetLength,
    SetTime(VlcTick),
    HasUnsupportedMeta,
    GetMeta,
    GetFps,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Typed reply returned by `ModDemuxer::control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Bool(bool),
    Position(f64),
    Time(VlcTick),
    Meta(VlcMeta),
}

/// Builds `VlcMeta` from an active `ModPlugDecoder`, matching `DEMUX_GET_META` in `mod.c`.
pub fn build_mod_meta(decoder: &dyn ModPlugDecoder) -> VlcMeta {
    let mut meta = VlcMeta::new();

    let name = decoder.name();
    if !name.is_empty() {
        meta.set("title", name);
    }

    let message = decoder.message();
    if !message.is_empty() {
        meta.set("description", message);
    }

    let num_samples = decoder.num_samples();
    let num_instruments = decoder.num_instruments();
    let num_patterns = decoder.num_patterns();
    let num_channels = decoder.num_channels();

    let instrument_info = if num_instruments > 0 {
        format!(", {num_instruments} Instruments")
    } else {
        String::new()
    };
    let module_info = format!(
        "{num_channels} Channels, {num_patterns} Patterns\n{num_samples} Samples{instrument_info}\n"
    );
    meta.set("Module Information", module_info);

    if num_instruments > 0 {
        let mut instruments = String::new();
        for i in 0..num_instruments {
            if let Some(inst_name) = decoder.instrument_name(i) {
                if inst_name.is_empty() {
                    continue;
                }
                let addition_len = inst_name.len() + 1;
                if instruments.len() + addition_len >= MOD_META_TEMP_MAX {
                    break;
                }
                instruments.push_str(&inst_name);
                instruments.push('\n');
            }
        }
        meta.set("Instruments", instruments);
    }

    let mut samples = String::new();
    for i in 0..num_samples {
        if let Some(sample_name) = decoder.sample_name(i) {
            if sample_name.is_empty() {
                continue;
            }
            let addition_len = sample_name.len() + 1;
            if samples.len() + addition_len >= MOD_META_TEMP_MAX {
                break;
            }
            samples.push_str(&sample_name);
            samples.push('\n');
        }
    }
    meta.set("Samples", samples);

    meta
}

/// Active MOD demuxer instance (`demux_t` + `demux_sys_t`).
pub struct ModDemuxer {
    pub fmt: AudioEsFormat,
    pts: ModDate,
    length: VlcTick,
    data: Vec<u8>,
    decoder: Box<dyn ModPlugDecoder>,
    pub stream_can_pause: bool,
    pub stream_can_control_pace: bool,
    pub pts_delay: VlcTick,
    pub paused: bool,
}

impl ModDemuxer {
    /// Opens a MOD stream (`Open()` in `modules/demux/mod.c`).
    pub fn open<R: Read>(
        stream: &mut R,
        stream_size: i64,
        filepath: Option<&str>,
        force: bool,
        config: &ModConfig,
        backend: &mut dyn ModPlugBackend,
    ) -> VlcResult<Self> {
        let mut peek_prefix = Vec::new();
        if !force {
            let mut buf = [0u8; MOD_PEEK_SIZE];
            let mut filled = 0;
            while filled < MOD_PEEK_SIZE {
                let n = stream
                    .read(&mut buf[filled..])
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                filled += n;
            }
            peek_prefix.extend_from_slice(&buf[..filled]);
            let ext = filepath.and_then(extract_extension);
            validate_mod_header(&peek_prefix, ext)?;
        }

        if stream_size <= 0 || stream_size >= MOD_MAX_FILE_SIZE as i64 {
            return Err(VlcError::Generic("invalid MOD stream size".into()));
        }

        let target_size = stream_size as usize;
        let mut data = Vec::with_capacity(target_size);
        data.extend_from_slice(&peek_prefix);
        if data.len() > target_size {
            data.truncate(target_size);
        } else if data.len() < target_size {
            let remaining = target_size - data.len();
            let mut rest = vec![0u8; remaining];
            let mut read_total = 0;
            while read_total < remaining {
                let n = stream
                    .read(&mut rest[read_total..])
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                read_total += n;
            }
            data.extend_from_slice(&rest[..read_total]);
        }

        if data.is_empty() {
            return Err(VlcError::Generic("failed to read the complete file".into()));
        }

        let settings = config.to_modplug_settings();
        let decoder = {
            let _guard = LIBMODPLUG_LOCK
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            backend.load(&data, &settings)?
        };

        let mut pts = ModDate::new();
        pts.init(settings.frequency, 1);
        pts.set(VLC_TICK_0);

        let length = vlc_tick_from_ms(decoder.length_ms());
        let fmt = AudioEsFormat::from_settings(&settings);

        Ok(Self {
            fmt,
            pts,
            length,
            data,
            decoder,
            stream_can_pause: true,
            stream_can_control_pace: true,
            pts_delay: 0,
            paused: false,
        })
    }

    /// Reads and timestamps the next PCM block (`Demux()` in `modules/demux/mod.c`).
    pub fn demux(&mut self) -> VlcResult<DemuxStep> {
        let bk = self.fmt.bytes_per_sample_frame();
        let buf_len = self.fmt.chunk_byte_size();
        if bk == 0 || buf_len == 0 {
            return Err(VlcError::Generic("invalid PCM frame geometry".into()));
        }

        let mut buffer = vec![0u8; buf_len];
        let read = self.decoder.read_pcm(&mut buffer);
        if read == 0 {
            return Ok(DemuxStep::Eof);
        }
        buffer.truncate(read);

        let pts = self.pts.get();
        let nb_samples = (read / bk) as u32;
        let mut frame = VlcFrame::new(buffer);
        frame.dts = pts;
        frame.pts = pts;
        frame.nb_samples = nb_samples;

        self.pts.increment(nb_samples);

        Ok(DemuxStep::Frame { pcr: pts, frame })
    }

    /// Handles demuxer control queries (`Control()` in `modules/demux/mod.c`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlReply::Bool(true)),
            DemuxQuery::GetPosition => {
                if self.length > 0 {
                    let current = (self.pts.get() - VLC_TICK_0) as f64;
                    let length = self.length as f64;
                    Ok(DemuxControlReply::Position(current / length))
                } else {
                    Err(VlcError::Generic("unknown MOD length".into()))
                }
            }
            DemuxQuery::SetPosition(f) => {
                if !f.is_finite() {
                    return Err(VlcError::Generic("non-finite seek position".into()));
                }
                let target = (f * self.length as f64) as VlcTick;
                if target >= 0 && target <= self.length {
                    self.decoder.seek_ms(ms_from_vlc_tick(target));
                    self.pts.set(VLC_TICK_0 + target);
                    Ok(DemuxControlReply::Ack)
                } else {
                    Err(VlcError::Generic("seek position out of bounds".into()))
                }
            }
            DemuxQuery::GetTime => Ok(DemuxControlReply::Time(self.pts.get())),
            DemuxQuery::GetLength => Ok(DemuxControlReply::Time(self.length)),
            DemuxQuery::SetTime(time) => {
                if time >= 0 && time <= self.length {
                    self.decoder.seek_ms(ms_from_vlc_tick(time));
                    self.pts.set(VLC_TICK_0 + time);
                    Ok(DemuxControlReply::Ack)
                } else {
                    Err(VlcError::Generic("seek time out of bounds".into()))
                }
            }
            DemuxQuery::HasUnsupportedMeta => Ok(DemuxControlReply::Bool(false)),
            DemuxQuery::GetMeta => Ok(DemuxControlReply::Meta(build_mod_meta(
                self.decoder.as_ref(),
            ))),
            DemuxQuery::GetFps => Err(VlcError::Generic("FPS is meaningless for MOD".into())),
            DemuxQuery::CanPause => Ok(DemuxControlReply::Bool(self.stream_can_pause)),
            DemuxQuery::CanControlPace => {
                Ok(DemuxControlReply::Bool(self.stream_can_control_pace))
            }
            DemuxQuery::GetPtsDelay => Ok(DemuxControlReply::Time(self.pts_delay)),
            DemuxQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(DemuxControlReply::Ack)
            }
        }
    }

    /// Returns the loaded raw module file bytes.
    pub fn raw_data(&self) -> &[u8] {
        &self.data
    }

    /// Closes the demuxer and releases the underlying decoder (`Close()`).
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct MockModDecoder {
        name: String,
        message: String,
        length_ms: i64,
        total_bytes: usize,
        cursor: usize,
    }

    impl MockModDecoder {
        fn new(length_ms: i64, total_bytes: usize) -> Self {
            Self {
                name: "Test Track".to_string(),
                message: "Tracker comment".to_string(),
                length_ms,
                total_bytes,
                cursor: 0,
            }
        }
    }

    impl ModPlugDecoder for MockModDecoder {
        fn length_ms(&self) -> i64 {
            self.length_ms
        }

        fn read_pcm(&mut self, out: &mut [u8]) -> usize {
            if self.cursor >= self.total_bytes {
                return 0;
            }
            let avail = (self.total_bytes - self.cursor).min(out.len());
            for (i, b) in out[..avail].iter_mut().enumerate() {
                *b = ((self.cursor + i) & 0xff) as u8;
            }
            self.cursor += avail;
            avail
        }

        fn seek_ms(&mut self, ms: i64) {
            let byte_pos = ((ms.max(0) as usize) * 44_100 * 4) / 1000;
            self.cursor = byte_pos.min(self.total_bytes);
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn message(&self) -> &str {
            &self.message
        }

        fn num_samples(&self) -> u32 {
            2
        }

        fn num_instruments(&self) -> u32 {
            1
        }

        fn num_patterns(&self) -> u32 {
            4
        }

        fn num_channels(&self) -> u32 {
            8
        }

        fn instrument_name(&self, index: u32) -> Option<String> {
            (index == 0).then(|| "Lead Synth".to_string())
        }

        fn sample_name(&self, index: u32) -> Option<String> {
            match index {
                0 => Some("Kick".to_string()),
                1 => Some("Snare".to_string()),
                _ => None,
            }
        }
    }

    struct MockBackend {
        last_settings: Option<ModPlugSettings>,
    }

    impl ModPlugBackend for MockBackend {
        fn load(
            &mut self,
            data: &[u8],
            settings: &ModPlugSettings,
        ) -> VlcResult<Box<dyn ModPlugDecoder>> {
            self.last_settings = Some(settings.clone());
            if data.starts_with(b"Extended Module") {
                Ok(Box::new(MockModDecoder::new(2_000, 17_640 * 2)))
            } else {
                Err(VlcError::Generic("failed to understand the file".into()))
            }
        }
    }

    #[test]
    fn validate_magic_markers_and_heuristics() {
        let mut xm = vec![0u8; 64];
        xm[..15].copy_from_slice(b"Extended Module");
        assert!(validate_mod_header(&xm, Some("bin")).is_ok());

        let mut mod_1080 = vec![0u8; 1084];
        mod_1080[1080..1084].copy_from_slice(b"M.K.");
        assert!(validate_mod_header(&mod_1080, None).is_ok());

        // Short 2-byte marker requires valid extension
        let mut s669 = vec![0u8; 16];
        s669[..2].copy_from_slice(b"if");
        assert!(validate_mod_header(&s669, Some("bin")).is_err());
        assert!(validate_mod_header(&s669, Some("669")).is_ok());

        // ABC heuristic
        let abc = b"X:1\nT:Test Jig\nK:G\nGAB|\n";
        assert!(validate_mod_header(abc, Some("ABC")).is_ok());
        assert!(validate_mod_header(b"X:1\nT:NoKey\n", Some("abc")).is_err());

        // Old 15-sample MOD heuristic
        let mut old_mod = vec![0u8; 20 + 15 * 30];
        old_mod[..4].copy_from_slice(b"SONG");
        old_mod[20 + 25] = 64;
        assert!(validate_mod_header(&old_mod, Some("mod")).is_ok());
        old_mod[20 + 25] = 65;
        assert!(validate_mod_header(&old_mod, Some("mod")).is_err());
    }

    #[test]
    fn config_to_settings_clamps_ranges() {
        let mut cfg = ModConfig::default();
        cfg.apply_var(OPT_REVERB, &VlcValue::Bool(true)).unwrap();
        cfg.apply_var(OPT_REVERB_LEVEL, &VlcValue::Int(150)).unwrap();
        cfg.apply_var(OPT_MEGABASS_RANGE, &VlcValue::Int(2)).unwrap();
        cfg.apply_var(OPT_SURROUND, &VlcValue::Bool(true)).unwrap();

        let settings = cfg.to_modplug_settings();
        assert_eq!(
            settings.flags,
            MODPLUG_ENABLE_OVERSAMPLING
                | MODPLUG_ENABLE_NOISE_REDUCTION
                | MODPLUG_ENABLE_REVERB
                | MODPLUG_ENABLE_SURROUND
        );
        assert_eq!(settings.reverb_depth, 100);
        assert_eq!(settings.bass_range, 10);
        assert_eq!(settings.frequency, 44_100);
        assert_eq!(settings.channels, 2);
        assert_eq!(settings.bits, 16);
    }

    #[test]
    fn demux_pts_progression_seek_and_meta() {
        let mut payload = vec![0u8; 128];
        payload[..15].copy_from_slice(b"Extended Module");
        let len = payload.len() as i64;
        let mut cursor = Cursor::new(payload);

        let mut backend = MockBackend {
            last_settings: None,
        };
        let cfg = ModConfig::default();
        let mut demuxer =
            ModDemuxer::open(&mut cursor, len, Some("demo.xm"), false, &cfg, &mut backend)
                .expect("open should succeed");

        assert_eq!(
            demuxer.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlReply::Time(vlc_tick_from_ms(2_000))
        );
        assert_eq!(
            demuxer.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlReply::Bool(true)
        );

        let step1 = demuxer.demux().unwrap();
        match step1 {
            DemuxStep::Frame { pcr, frame } => {
                assert_eq!(pcr, VLC_TICK_0);
                assert_eq!(frame.pts, VLC_TICK_0);
                assert_eq!(frame.data.len(), 17_640);
                assert_eq!(frame.nb_samples, 4_410);
            }
            DemuxStep::Eof => panic!("expected frame 1"),
        }

        // After 4410 samples at 44100 Hz, PTS should have advanced by 100ms = 100_000 ticks.
        assert_eq!(
            demuxer.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlReply::Time(VLC_TICK_0 + vlc_tick_from_ms(100))
        );

        let step2 = demuxer.demux().unwrap();
        assert!(matches!(step2, DemuxStep::Frame { .. }));
        assert_eq!(demuxer.demux().unwrap(), DemuxStep::Eof);

        // Seek to 50% (1000ms) and verify position & time.
        demuxer.control(DemuxQuery::SetPosition(0.5)).unwrap();
        assert_eq!(
            demuxer.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlReply::Time(VLC_TICK_0 + vlc_tick_from_ms(1_000))
        );

        if let DemuxControlReply::Meta(meta) = demuxer.control(DemuxQuery::GetMeta).unwrap() {
            assert_eq!(meta.get("title"), Some("Test Track"));
            assert_eq!(meta.get("description"), Some("Tracker comment"));
            assert_eq!(
                meta.get("Module Information"),
                Some("8 Channels, 4 Patterns\n2 Samples, 1 Instruments\n")
            );
            assert_eq!(meta.get("Instruments"), Some("Lead Synth\n"));
            assert_eq!(meta.get("Samples"), Some("Kick\nSnare\n"));
        } else {
            panic!("expected Meta reply");
        }

        assert!(demuxer.control(DemuxQuery::GetFps).is_err());
        demuxer.close();
    }

    #[test]
    fn open_rejects_invalid_stream_size() {
        let mut payload = vec![0u8; 64];
        payload[..15].copy_from_slice(b"Extended Module");
        let mut cursor = Cursor::new(payload);
        let mut backend = MockBackend {
            last_settings: None,
        };
        let err = ModDemuxer::open(
            &mut cursor,
            MOD_MAX_FILE_SIZE as i64,
            Some("big.xm"),
            true,
            &ModConfig::default(),
            &mut backend,
        )
        .err()
        .expect("oversized file should fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
