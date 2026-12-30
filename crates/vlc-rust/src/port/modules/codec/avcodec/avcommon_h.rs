//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/avcommon.h`.
//!
//! Common definitions, timestamp rescaling, channel-layout mapping, option
//! dictionary parsing, logging/init helpers, and video colorimetry conversion
//! between VLC formats and `libav*` (`AVCodecContext` / `AVRational` /
//! `AVDictionary`).
//!
//! Upstream provenance:
//! - File: `modules/codec/avcodec/avcommon.h`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - Authors: Rafaël Carré <funman@videolanorg>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::BTreeMap;

use crate::prelude::*;

/// FFmpeg internal timebase denominator (`AV_TIME_BASE`).
pub const AV_TIME_BASE: i32 = 1_000_000;

/// Sentinel for undefined FFmpeg timestamps (`AV_NOPTS_VALUE`).
pub const AV_NOPTS_VALUE: i64 = i64::MIN;

/// Maximum buffer size for FFmpeg error strings (`AV_ERROR_MAX_STRING_SIZE`).
pub const AV_ERROR_MAX_STRING_SIZE: usize = 64;

/// Rational number mirroring FFmpeg's `AVRational`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AvRational {
    pub num: i32,
    pub den: i32,
}

impl Default for AvRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

impl AvRational {
    /// Creates a new `AvRational`.
    pub const fn new(num: i32, den: i32) -> Self {
        Self { num, den }
    }
}

/// FFmpeg fractional timebase (`AV_TIME_BASE_Q = {1, AV_TIME_BASE}`).
pub const AV_TIME_BASE_Q: AvRational = AvRational {
    num: 1,
    den: AV_TIME_BASE,
};

/// VLC fractional timebase (`VLC_TIME_BASE_Q = {1, CLOCK_FREQ}`).
pub const VLC_TIME_BASE_Q: AvRational = AvRational {
    num: 1,
    den: CLOCK_FREQ as i32,
};

/// Advanced options label (`AV_OPTIONS_TEXT`).
pub const AV_OPTIONS_TEXT: &str = "Advanced options";

/// Advanced options long description (`AV_OPTIONS_LONGTEXT`).
pub const AV_OPTIONS_LONGTEXT: &str = "Advanced options, in the form {opt=val,opt2=val2}.";

/// Reset timestamps label (`AV_RESET_TS_TEXT`).
pub const AV_RESET_TS_TEXT: &str = "Reset timestamps";

/// Reset timestamps long description (`AV_RESET_TS_LONGTEXT`).
pub const AV_RESET_TS_LONGTEXT: &str = "The muxed content will start near a 0 timestamp.";

/// Rescales `a` from timebase `bq` to timebase `cq` (`av_rescale_q`),
/// rounding to nearest with ties away from zero (`AV_ROUND_NEAR_INF`).
pub const fn av_rescale_q(a: i64, bq: AvRational, cq: AvRational) -> i64 {
    if a == AV_NOPTS_VALUE {
        return AV_NOPTS_VALUE;
    }
    let num = (bq.num as i128) * (cq.den as i128);
    let den = (bq.den as i128) * (cq.num as i128);
    if den == 0 || num == 0 || a == 0 {
        return 0;
    }

    let prod = (a as i128) * num;
    let negative = (prod < 0) ^ (den < 0);
    let abs_prod = prod.unsigned_abs();
    let abs_den = den.unsigned_abs();

    let rounded = (abs_prod + (abs_den / 2)) / abs_den;
    if negative {
        if rounded >= (i64::MAX as u128) + 1 {
            i64::MIN
        } else {
            -(rounded as i64)
        }
    } else if rounded >= i64::MAX as u128 {
        i64::MAX
    } else {
        rounded as i64
    }
}

/// Converts a timestamp from `scale` to VLC clock ticks (`FROM_AVSCALE`).
pub const fn from_avscale(x: i64, scale: AvRational) -> i64 {
    av_rescale_q(x, scale, VLC_TIME_BASE_Q)
}

/// Converts a timestamp from VLC clock ticks to `scale` (`TO_AVSCALE`).
pub const fn to_avscale(x: i64, scale: AvRational) -> i64 {
    av_rescale_q(x, VLC_TIME_BASE_Q, scale)
}

/// Converts an `AV_TIME_BASE` timestamp to VLC ticks without `VLC_TICK_0` offset (`FROM_AV_TS_NZ`).
pub const fn from_av_ts_nz(x: i64) -> i64 {
    if CLOCK_FREQ == AV_TIME_BASE as i64 {
        x
    } else {
        from_avscale(x, AV_TIME_BASE_Q)
    }
}

/// Converts VLC ticks (without `VLC_TICK_0` offset) to `AV_TIME_BASE` (`TO_AV_TS_NZ`).
pub const fn to_av_ts_nz(x: i64) -> i64 {
    if CLOCK_FREQ == AV_TIME_BASE as i64 {
        x
    } else {
        to_avscale(x, AV_TIME_BASE_Q)
    }
}

/// Converts an `AV_TIME_BASE` timestamp to a VLC tick (`FROM_AV_TS`).
pub const fn from_av_ts(x: i64) -> VlcTick {
    from_av_ts_nz(x).saturating_add(VLC_TICK_0)
}

/// Converts a VLC tick to an `AV_TIME_BASE` timestamp (`TO_AV_TS`).
pub const fn to_av_ts(x: VlcTick) -> i64 {
    to_av_ts_nz(x.saturating_sub(VLC_TICK_0))
}

/// Converts an `AvRational` into `VlcRational` (`FromAVRational`).
///
/// Negative components are clamped to `0` since `VlcRational` stores `u32`.
pub const fn from_av_rational(rat: AvRational) -> VlcRational {
    let num = if rat.num < 0 { 0 } else { rat.num as u32 };
    let den = if rat.den < 0 { 0 } else { rat.den as u32 };
    VlcRational::new(num, den)
}

// ============================================================================
// Audio channel masks & mapping table (`pi_channels_map`)
// ============================================================================

/// VLC physical channel bitmask (`vlc_channel_mask` in `vlc_es.h`).
pub type VlcChannelMask = u16;

// FFmpeg `AV_CH_*` bitmask constants (`libavutil/channel_layout.h`).
pub const AV_CH_FRONT_LEFT: u64 = 0x0000_0001;
pub const AV_CH_FRONT_RIGHT: u64 = 0x0000_0002;
pub const AV_CH_FRONT_CENTER: u64 = 0x0000_0004;
pub const AV_CH_LOW_FREQUENCY: u64 = 0x0000_0008;
pub const AV_CH_BACK_LEFT: u64 = 0x0000_0010;
pub const AV_CH_BACK_RIGHT: u64 = 0x0000_0020;
pub const AV_CH_FRONT_LEFT_OF_CENTER: u64 = 0x0000_0040;
pub const AV_CH_FRONT_RIGHT_OF_CENTER: u64 = 0x0000_0080;
pub const AV_CH_BACK_CENTER: u64 = 0x0000_0100;
pub const AV_CH_SIDE_LEFT: u64 = 0x0000_0200;
pub const AV_CH_SIDE_RIGHT: u64 = 0x0000_0400;
pub const AV_CH_TOP_CENTER: u64 = 0x0000_0800;
pub const AV_CH_TOP_FRONT_LEFT: u64 = 0x0000_1000;
pub const AV_CH_TOP_FRONT_CENTER: u64 = 0x0000_2000;
pub const AV_CH_TOP_FRONT_RIGHT: u64 = 0x0000_4000;
pub const AV_CH_TOP_BACK_LEFT: u64 = 0x0000_8000;
pub const AV_CH_TOP_BACK_CENTER: u64 = 0x0001_0000;
pub const AV_CH_TOP_BACK_RIGHT: u64 = 0x0002_0000;
pub const AV_CH_STEREO_LEFT: u64 = 0x2000_0000;
pub const AV_CH_STEREO_RIGHT: u64 = 0x4000_0000;

// VLC `AOUT_CHAN_*` bitmask constants (`vlc_es.h`).
pub const AOUT_CHAN_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_LFE: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

/// Entry mapping a `libavcodec`/`libavutil` channel bit to a VLC channel bit.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ChannelMapEntry {
    pub lavc_channel: u64,
    pub vlc_channel: VlcChannelMask,
}

/// Channel mapping table (`pi_channels_map` in `avcommon.h`).
pub const PI_CHANNELS_MAP: [ChannelMapEntry; 20] = [
    ChannelMapEntry {
        lavc_channel: AV_CH_FRONT_LEFT,
        vlc_channel: AOUT_CHAN_LEFT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_FRONT_RIGHT,
        vlc_channel: AOUT_CHAN_RIGHT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_FRONT_CENTER,
        vlc_channel: AOUT_CHAN_CENTER,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_LOW_FREQUENCY,
        vlc_channel: AOUT_CHAN_LFE,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_BACK_LEFT,
        vlc_channel: AOUT_CHAN_REARLEFT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_BACK_RIGHT,
        vlc_channel: AOUT_CHAN_REARRIGHT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_FRONT_LEFT_OF_CENTER,
        vlc_channel: AOUT_CHAN_FRONT_LEFT_CENTER,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_FRONT_RIGHT_OF_CENTER,
        vlc_channel: AOUT_CHAN_FRONT_RIGHT_CENTER,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_BACK_CENTER,
        vlc_channel: AOUT_CHAN_REARCENTER,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_SIDE_LEFT,
        vlc_channel: AOUT_CHAN_MIDDLELEFT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_SIDE_RIGHT,
        vlc_channel: AOUT_CHAN_MIDDLERIGHT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_CENTER,
        vlc_channel: AOUT_CHAN_TOP_CENTER,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_FRONT_LEFT,
        vlc_channel: AOUT_CHAN_TOP_FRONT_LEFT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_FRONT_CENTER,
        vlc_channel: AOUT_CHAN_TOP_FRONT_CENTER,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_FRONT_RIGHT,
        vlc_channel: AOUT_CHAN_TOP_FRONT_RIGHT,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_BACK_LEFT,
        vlc_channel: 0,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_BACK_CENTER,
        vlc_channel: 0,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_TOP_BACK_RIGHT,
        vlc_channel: 0,
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_STEREO_LEFT,
        vlc_channel: 0, // Left Total / Matrixed Stereo Left
    },
    ChannelMapEntry {
        lavc_channel: AV_CH_STEREO_RIGHT,
        vlc_channel: 0, // Right Total / Matrixed Stereo Right
    },
];

/// Translates a `libav*` channel bitmask into a VLC physical channel mask.
pub fn lavc_channel_mask_to_vlc(lavc_mask: u64) -> VlcChannelMask {
    let mut vlc_mask: VlcChannelMask = 0;
    for entry in &PI_CHANNELS_MAP {
        if entry.vlc_channel != 0 && (lavc_mask & entry.lavc_channel) != 0 {
            vlc_mask |= entry.vlc_channel;
        }
    }
    vlc_mask
}

/// Translates a VLC physical channel mask into a `libav*` channel bitmask.
pub fn vlc_channel_mask_to_lavc(vlc_mask: VlcChannelMask) -> u64 {
    let mut lavc_mask: u64 = 0;
    for entry in &PI_CHANNELS_MAP {
        if entry.vlc_channel != 0 && (vlc_mask & entry.vlc_channel) != 0 {
            lavc_mask |= entry.lavc_channel;
        }
    }
    lavc_mask
}

// ============================================================================
// AVDictionary & `vlc_av_get_options`
// ============================================================================

/// Pure-Rust representation of FFmpeg's `AVDictionary`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvDictionary {
    entries: BTreeMap<String, Option<String>>,
}

impl AvDictionary {
    /// Creates an empty `AvDictionary`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces an option (`av_dict_set`).
    pub fn set(&mut self, key: impl Into<String>, value: Option<String>) {
        self.entries.insert(key.into(), value);
    }

    /// Looks up an option value by key (`av_dict_get`).
    pub fn get(&self, key: &str) -> Option<Option<&str>> {
        self.entries.get(key).map(|v| v.as_deref())
    }

    /// Removes an option by key.
    pub fn remove(&mut self, key: &str) -> Option<Option<String>> {
        self.entries.remove(key)
    }

    /// Returns the number of entries in the dictionary.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the dictionary is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over `(key, value)` pairs in sorted key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_deref()))
    }
}

fn skip_space(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'\t') {
        idx += 1;
    }
    idx
}

fn is_escape(bytes: &[u8], idx: usize) -> bool {
    idx + 1 < bytes.len() && bytes[idx] == b'\\'
}

fn chain_get_end(bytes: &[u8], start: usize) -> usize {
    let mut p = skip_space(bytes, start);
    let open_char = loop {
        if p >= bytes.len() || bytes[p] == b',' || bytes[p] == b'}' {
            return p;
        }
        if bytes[p] == b'{' || bytes[p] == b'"' || bytes[p] == b'\'' {
            break bytes[p];
        }
        p += 1;
    };

    let close_char = if open_char == b'{' { b'}' } else { open_char };
    p += 1;

    while p < bytes.len() {
        if is_escape(bytes, p) {
            p += 2;
        } else if bytes[p] == close_char {
            return p + 1;
        } else if bytes[p] == b'{' && close_char == b'}' {
            p = chain_get_end(bytes, p);
        } else {
            p += 1;
        }
    }
    p
}

fn config_string_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            } else {
                out.push('\\');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn chain_get_value(s: &str, pos: usize) -> (Option<String>, usize) {
    let bytes = s.as_bytes();
    let keep_brackets = pos < bytes.len() && bytes[pos] == b'{';
    let mut p = pos;
    if p < bytes.len() && bytes[p] == b'=' {
        p += 1;
    }

    let mut end = chain_get_end(bytes, p);
    if end <= p {
        return (None, end);
    }
    p = skip_space(bytes, p);
    if end <= p {
        return (None, end);
    }

    let value = if bytes[p] == b'\'' || bytes[p] == b'"' || (!keep_brackets && bytes[p] == b'{') {
        let was_dquote = bytes[p] == b'"' && end > 0 && bytes[end - 1] == b'"';
        let was_squote = bytes[p] == b'\'' && end > 0 && bytes[end - 1] == b'\'';
        p += 1;
        let mut inner_end = end.saturating_sub(1);
        if !was_squote && was_dquote {
            while inner_end > p && (bytes[inner_end - 1] == b' ' || bytes[inner_end - 1] == b'\t')
            {
                inner_end -= 1;
            }
        }
        if inner_end <= p {
            None
        } else {
            Some(config_string_unescape(&s[p..inner_end]))
        }
    } else {
        while end > p && (bytes[end - 1] == b' ' || bytes[end - 1] == b'\t') {
            end -= 1;
        }
        if end <= p {
            None
        } else {
            Some(config_string_unescape(&s[p..end]))
        }
    };

    // Note: original C returns *ppsz_string = end (before trailing space trim on unquoted).
    let next_pos = chain_get_end(bytes, if pos < bytes.len() && bytes[pos] == b'=' { pos + 1 } else { pos });
    (value, next_pos)
}

/// Parses a VLC option chain string (e.g. `"{opt=val,opt2=val2}"` or `"opt=val,opt2=val2"`)
/// and populates `dict` (`vlc_av_get_options` / `config_ChainParseOptions`).
pub fn vlc_av_get_options(opts: &str, dict: &mut AvDictionary) {
    let bytes = opts.as_bytes();
    let mut pos = 0;
    let mut first = true;

    loop {
        if !first {
            if pos < bytes.len() {
                pos += 1;
            } else {
                break;
            }
        }
        pos = skip_space(bytes, pos);
        first = false;

        if pos >= bytes.len() {
            break;
        }

        let start = pos;
        while pos < bytes.len() && !matches!(bytes[pos], b'=' | b',' | b'{' | b'}' | b' ' | b'\t')
        {
            pos += 1;
        }
        let name_len = pos - start;
        if name_len == 0 {
            if pos >= bytes.len() || bytes[pos] == b'}' {
                break;
            }
            continue;
        }

        let name = opts[start..pos].to_string();
        pos = skip_space(bytes, pos);

        let value = if pos < bytes.len() && (bytes[pos] == b'=' || bytes[pos] == b'{') {
            let (val, next_pos) = chain_get_value(opts, pos);
            pos = skip_space(bytes, next_pos);
            val
        } else {
            None
        };

        dict.set(name, value);

        if pos >= bytes.len() || bytes[pos] == b'}' {
            break;
        }
    }
}

// ============================================================================
// Logging & library initialization (`vlc_init_avutil` / `avformat` / `avcodec`)
// ============================================================================

// VLC log message types (`enum vlc_log_type` in `vlc_messages.h`).
pub const VLC_MSG_INFO: i64 = 0;
pub const VLC_MSG_ERR: i64 = 1;
pub const VLC_MSG_WARN: i64 = 2;
pub const VLC_MSG_DBG: i64 = 3;

// FFmpeg `AV_LOG_*` verbosity levels (`libavutil/log.h`).
pub const AV_LOG_QUIET: i32 = -8;
pub const AV_LOG_PANIC: i32 = 0;
pub const AV_LOG_FATAL: i32 = 8;
pub const AV_LOG_ERROR: i32 = 16;
pub const AV_LOG_WARNING: i32 = 24;
pub const AV_LOG_INFO: i32 = 32;
pub const AV_LOG_VERBOSE: i32 = 40;
pub const AV_LOG_DEBUG: i32 = 48;

/// Maps VLC's `"verbose"` integer setting to FFmpeg's `AV_LOG_*` level.
pub const fn vlc_verbose_to_av_log_level(verbose: i64) -> i32 {
    if verbose < 0 {
        return AV_LOG_QUIET;
    }
    match verbose.saturating_add(VLC_MSG_ERR) {
        VLC_MSG_ERR => AV_LOG_ERROR,
        VLC_MSG_WARN => AV_LOG_WARNING,
        VLC_MSG_INFO => AV_LOG_INFO,
        VLC_MSG_DBG => AV_LOG_VERBOSE,
        _ => AV_LOG_DEBUG,
    }
}

/// Pure-Rust representation of `vlc_object_t` state used during `libav*` initialization.
#[derive(Debug, Clone, PartialEq)]
pub struct AvObjectContext {
    pub vars: BTreeMap<String, VlcValue>,
    pub av_log_level: i32,
    pub cpu_flags: u32,
    pub avformat_network_initialized: bool,
    pub debug_logs: Vec<String>,
    lock_depth: usize,
}

impl Default for AvObjectContext {
    fn default() -> Self {
        Self {
            vars: BTreeMap::new(),
            av_log_level: AV_LOG_QUIET,
            cpu_flags: 0,
            avformat_network_initialized: false,
            debug_logs: Vec::new(),
            lock_depth: 0,
        }
    }
}

impl AvObjectContext {
    /// Creates a new `AvObjectContext` with default state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads an inherited integer variable (`var_InheritInteger`), returning `0` if absent.
    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// Records a debug log line (`msg_Dbg`).
    pub fn msg_dbg(&mut self, message: impl Into<String>) {
        self.debug_logs.push(message.into());
    }

    /// Acquires the `vlc_avcodec_lock` guard counter.
    pub fn avcodec_lock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_add(1);
    }

    /// Releases the `vlc_avcodec_lock` guard counter.
    pub fn avcodec_unlock(&mut self) {
        self.lock_depth = self.lock_depth.saturating_sub(1);
    }

    /// Returns the current lock nesting depth.
    pub fn lock_depth(&self) -> usize {
        self.lock_depth
    }
}

/// Initializes `libavutil` logging level and emits CPU flags (`vlc_init_avutil`).
pub fn vlc_init_avutil(obj: &mut AvObjectContext) {
    let verbose = obj.var_inherit_integer("verbose");
    let level = vlc_verbose_to_av_log_level(verbose);
    obj.av_log_level = level;
    let flags = obj.cpu_flags;
    obj.msg_dbg(format!("CPU flags: 0x{flags:08x}"));
}

/// Initializes `libavformat` under the `avcodec` lock (`vlc_init_avformat`).
pub fn vlc_init_avformat(obj: &mut AvObjectContext) {
    obj.avcodec_lock();
    vlc_init_avutil(obj);
    obj.avformat_network_initialized = true;
    obj.avcodec_unlock();
}

/// Initializes `libavcodec` under the `avcodec` lock (`vlc_init_avcodec`).
pub fn vlc_init_avcodec(obj: &mut AvObjectContext) {
    obj.avcodec_lock();
    vlc_init_avutil(obj);
    obj.avcodec_unlock();
}

// ============================================================================
// Video colorimetry & chroma location conversion
// ============================================================================

/// VLC video color range (`video_color_range_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// VLC video color space (`video_color_space_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// VLC video transfer function (`video_transfer_func_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Alias matching `#define TRANSFER_FUNC_BT2020 TRANSFER_FUNC_BT709` in `vlc_es.h`.
pub const TRANSFER_FUNC_BT2020: VideoTransferFunc = VideoTransferFunc::Bt709;

/// Alias matching `#define TRANSFER_FUNC_ARIB_B67 TRANSFER_FUNC_HLG` in `vlc_es.h`.
pub const TRANSFER_FUNC_ARIB_B67: VideoTransferFunc = VideoTransferFunc::Hlg;

/// VLC video color primaries (`video_color_primaries_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

/// VLC video chroma sample location (`video_chroma_location_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoChromaLocation {
    #[default]
    Undef,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

/// Subset of VLC's `video_format_t` colorimetry fields used by `avcommon.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub color_range: VideoColorRange,
    pub space: VideoColorSpace,
    pub transfer: VideoTransferFunc,
    pub primaries: VideoColorPrimaries,
    pub chroma_location: VideoChromaLocation,
}

/// FFmpeg `enum AVColorRange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorRange {
    #[default]
    Unspecified = 0,
    Mpeg = 1,
    Jpeg = 2,
}

/// FFmpeg `enum AVColorSpace`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorSpace {
    Rgb = 0,
    Bt709 = 1,
    #[default]
    Unspecified = 2,
    Fcc = 4,
    Bt470Bg = 5,
    Smpte170M = 6,
    Smpte240M = 7,
    Ycgco = 8,
    Bt2020Ncl = 9,
    Bt2020Cl = 10,
}

/// FFmpeg `enum AVColorTransferCharacteristic`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorTransferCharacteristic {
    Reserved0 = 0,
    Bt709 = 1,
    #[default]
    Unspecified = 2,
    Gamma22 = 4,
    Gamma28 = 5,
    Smpte170M = 6,
    Smpte240M = 7,
    Linear = 8,
    Iec61966_2_1 = 13,
    Bt2020_10 = 14,
    Bt2020_12 = 15,
    SmpteSt2084 = 16,
    AribStdB67 = 18,
}

/// FFmpeg `enum AVColorPrimaries`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorPrimaries {
    Reserved0 = 0,
    Bt709 = 1,
    #[default]
    Unspecified = 2,
    Bt470M = 4,
    Bt470Bg = 5,
    Smpte170M = 6,
    Smpte240M = 7,
    Bt2020 = 9,
}

/// FFmpeg `enum AVChromaLocation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvChromaLocation {
    #[default]
    Unspecified = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    Top = 4,
    BottomLeft = 5,
    Bottom = 6,
}

/// Subset of FFmpeg's `AVCodecContext` colorimetry fields used by `avcommon.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AvCodecContextColor {
    pub color_range: AvColorRange,
    pub colorspace: AvColorSpace,
    pub color_trc: AvColorTransferCharacteristic,
    pub color_primaries: AvColorPrimaries,
    pub chroma_sample_location: AvChromaLocation,
}

/// Copies VLC `VideoFormat` colorimetry into an `AVCodecContext` (`set_video_color_settings`).
pub fn set_video_color_settings(fmt: &VideoFormat, ctx: &mut AvCodecContextColor) {
    match fmt.color_range {
        VideoColorRange::Full => ctx.color_range = AvColorRange::Jpeg,
        VideoColorRange::Limited => ctx.color_range = AvColorRange::Mpeg,
        VideoColorRange::Undef => {}
    }

    ctx.colorspace = match fmt.space {
        VideoColorSpace::Bt709 => AvColorSpace::Bt709,
        VideoColorSpace::Bt601 => AvColorSpace::Bt470Bg,
        VideoColorSpace::Bt2020 => AvColorSpace::Bt2020Cl,
        VideoColorSpace::Undef => AvColorSpace::Unspecified,
    };

    ctx.color_trc = match fmt.transfer {
        VideoTransferFunc::Linear => AvColorTransferCharacteristic::Linear,
        VideoTransferFunc::Srgb => AvColorTransferCharacteristic::Gamma22,
        VideoTransferFunc::Bt470Bg => AvColorTransferCharacteristic::Gamma28,
        VideoTransferFunc::Bt470M => AvColorTransferCharacteristic::Gamma22,
        VideoTransferFunc::Bt709 => AvColorTransferCharacteristic::Bt709,
        VideoTransferFunc::SmpteSt2084 => AvColorTransferCharacteristic::SmpteSt2084,
        VideoTransferFunc::Smpte240 => AvColorTransferCharacteristic::Smpte240M,
        VideoTransferFunc::Undef | VideoTransferFunc::Hlg => {
            AvColorTransferCharacteristic::Unspecified
        }
    };

    ctx.color_primaries = match fmt.primaries {
        VideoColorPrimaries::Bt601_525 => AvColorPrimaries::Smpte170M,
        VideoColorPrimaries::Bt601_625 => AvColorPrimaries::Bt470Bg,
        VideoColorPrimaries::Bt709 => AvColorPrimaries::Bt709,
        VideoColorPrimaries::Bt2020 => AvColorPrimaries::Bt2020,
        VideoColorPrimaries::Fcc1953 => AvColorPrimaries::Bt470M,
        VideoColorPrimaries::Undef | VideoColorPrimaries::DciP3 => AvColorPrimaries::Unspecified,
    };

    ctx.chroma_sample_location = match fmt.chroma_location {
        VideoChromaLocation::Left => AvChromaLocation::Left,
        VideoChromaLocation::Center => AvChromaLocation::Center,
        VideoChromaLocation::TopLeft => AvChromaLocation::TopLeft,
        VideoChromaLocation::TopCenter => AvChromaLocation::Top,
        VideoChromaLocation::BottomLeft => AvChromaLocation::BottomLeft,
        VideoChromaLocation::BottomCenter => AvChromaLocation::Bottom,
        VideoChromaLocation::Undef => AvChromaLocation::Unspecified,
    };
}

/// Copies `AVCodecContext` colorimetry into a VLC `VideoFormat` (`get_video_color_settings`).
pub fn get_video_color_settings(ctx: &AvCodecContextColor, fmt: &mut VideoFormat) {
    match ctx.color_range {
        AvColorRange::Jpeg => fmt.color_range = VideoColorRange::Full,
        AvColorRange::Mpeg => fmt.color_range = VideoColorRange::Limited,
        AvColorRange::Unspecified => {}
    }

    match ctx.colorspace {
        AvColorSpace::Bt709 => fmt.space = VideoColorSpace::Bt709,
        AvColorSpace::Smpte170M | AvColorSpace::Bt470Bg => fmt.space = VideoColorSpace::Bt601,
        AvColorSpace::Bt2020Ncl | AvColorSpace::Bt2020Cl => fmt.space = VideoColorSpace::Bt2020,
        _ => {}
    }

    match ctx.color_trc {
        AvColorTransferCharacteristic::Linear => fmt.transfer = VideoTransferFunc::Linear,
        AvColorTransferCharacteristic::Gamma22 => fmt.transfer = VideoTransferFunc::Srgb,
        AvColorTransferCharacteristic::Bt709 => fmt.transfer = VideoTransferFunc::Bt709,
        AvColorTransferCharacteristic::Smpte170M
        | AvColorTransferCharacteristic::Bt2020_10
        | AvColorTransferCharacteristic::Bt2020_12 => fmt.transfer = TRANSFER_FUNC_BT2020,
        AvColorTransferCharacteristic::AribStdB67 => fmt.transfer = TRANSFER_FUNC_ARIB_B67,
        AvColorTransferCharacteristic::SmpteSt2084 => {
            fmt.transfer = VideoTransferFunc::SmpteSt2084
        }
        AvColorTransferCharacteristic::Smpte240M => fmt.transfer = VideoTransferFunc::Smpte240,
        AvColorTransferCharacteristic::Gamma28 => fmt.transfer = VideoTransferFunc::Bt470Bg,
        _ => {}
    }

    match ctx.color_primaries {
        AvColorPrimaries::Bt709 => fmt.primaries = VideoColorPrimaries::Bt709,
        AvColorPrimaries::Bt470Bg => fmt.primaries = VideoColorPrimaries::Bt601_625,
        AvColorPrimaries::Smpte170M | AvColorPrimaries::Smpte240M => {
            fmt.primaries = VideoColorPrimaries::Bt601_525
        }
        AvColorPrimaries::Bt2020 => fmt.primaries = VideoColorPrimaries::Bt2020,
        _ => {}
    }

    match ctx.chroma_sample_location {
        AvChromaLocation::Left => fmt.chroma_location = VideoChromaLocation::Left,
        AvChromaLocation::Center => fmt.chroma_location = VideoChromaLocation::Center,
        AvChromaLocation::TopLeft => fmt.chroma_location = VideoChromaLocation::TopLeft,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_rescaling_and_offsets() {
        assert_eq!(from_av_ts(0), VLC_TICK_0);
        assert_eq!(to_av_ts(VLC_TICK_0), 0);
        assert_eq!(from_av_ts(2_500_000), 2_500_000 + VLC_TICK_0);
        assert_eq!(to_av_ts(2_500_000 + VLC_TICK_0), 2_500_000);

        let scale_90khz = AvRational::new(1, 90_000);
        assert_eq!(from_avscale(90_000, scale_90khz), CLOCK_FREQ);
        assert_eq!(to_avscale(CLOCK_FREQ, scale_90khz), 90_000);
        assert_eq!(av_rescale_q(AV_NOPTS_VALUE, scale_90khz, VLC_TIME_BASE_Q), AV_NOPTS_VALUE);
        assert_eq!(from_av_rational(AvRational::new(24000, 1001)), VlcRational::new(24000, 1001));
    }

    #[test]
    fn channel_map_table_and_bitmask_roundtrip() {
        assert_eq!(PI_CHANNELS_MAP.len(), 20);
        let lavc_5_1 = AV_CH_FRONT_LEFT
            | AV_CH_FRONT_RIGHT
            | AV_CH_FRONT_CENTER
            | AV_CH_LOW_FREQUENCY
            | AV_CH_BACK_LEFT
            | AV_CH_BACK_RIGHT;
        let vlc_5_1 = lavc_channel_mask_to_vlc(lavc_5_1);
        assert_eq!(
            vlc_5_1,
            AOUT_CHAN_LEFT
                | AOUT_CHAN_RIGHT
                | AOUT_CHAN_CENTER
                | AOUT_CHAN_LFE
                | AOUT_CHAN_REARLEFT
                | AOUT_CHAN_REARRIGHT
        );
        assert_eq!(vlc_channel_mask_to_lavc(vlc_5_1), lavc_5_1);
        // Matrixed stereo channels map to 0 in VLC.
        assert_eq!(lavc_channel_mask_to_vlc(AV_CH_STEREO_LEFT | AV_CH_STEREO_RIGHT), 0);
    }

    #[test]
    fn parse_av_options_chain() {
        let mut dict = AvDictionary::new();
        vlc_av_get_options(r#"{preset=fast,tune="film",crf=18,flag}"#, &mut dict);
        assert_eq!(dict.get("preset"), Some(Some("fast")));
        assert_eq!(dict.get("tune"), Some(Some("film")));
        assert_eq!(dict.get("crf"), Some(Some("18")));
        assert_eq!(dict.get("flag"), Some(None));
        assert_eq!(dict.len(), 4);
    }

    #[test]
    fn init_avutil_avformat_avcodec_levels() {
        let mut obj = AvObjectContext::new();
        obj.cpu_flags = 0x1234_abcd;
        obj.vars.insert("verbose".into(), VlcValue::Int(-1));
        vlc_init_avutil(&mut obj);
        assert_eq!(obj.av_log_level, AV_LOG_QUIET);
        assert_eq!(obj.debug_logs.last().map(String::as_str), Some("CPU flags: 0x1234abcd"));

        obj.vars.insert("verbose".into(), VlcValue::Int(0));
        vlc_init_avcodec(&mut obj);
        assert_eq!(obj.av_log_level, AV_LOG_ERROR);
        assert_eq!(obj.lock_depth(), 0);

        obj.vars.insert("verbose".into(), VlcValue::Int(2));
        vlc_init_avformat(&mut obj);
        assert_eq!(obj.av_log_level, AV_LOG_VERBOSE);
        assert!(obj.avformat_network_initialized);
        assert_eq!(obj.lock_depth(), 0);
    }

    #[test]
    fn video_color_settings_roundtrip() {
        let src_fmt = VideoFormat {
            color_range: VideoColorRange::Full,
            space: VideoColorSpace::Bt2020,
            transfer: VideoTransferFunc::SmpteSt2084,
            primaries: VideoColorPrimaries::Bt2020,
            chroma_location: VideoChromaLocation::TopLeft,
        };
        let mut ctx = AvCodecContextColor::default();
        set_video_color_settings(&src_fmt, &mut ctx);
        assert_eq!(ctx.color_range, AvColorRange::Jpeg);
        assert_eq!(ctx.colorspace, AvColorSpace::Bt2020Cl);
        assert_eq!(ctx.color_trc, AvColorTransferCharacteristic::SmpteSt2084);
        assert_eq!(ctx.color_primaries, AvColorPrimaries::Bt2020);
        assert_eq!(ctx.chroma_sample_location, AvChromaLocation::TopLeft);

        let mut dst_fmt = VideoFormat::default();
        get_video_color_settings(&ctx, &mut dst_fmt);
        assert_eq!(dst_fmt, src_fmt);

        // Unspecified fields in AVCodecContext leave existing VideoFormat fields untouched.
        let undef_ctx = AvCodecContextColor::default();
        get_video_color_settings(&undef_ctx, &mut dst_fmt);
        assert_eq!(dst_fmt, src_fmt);
    }
}
