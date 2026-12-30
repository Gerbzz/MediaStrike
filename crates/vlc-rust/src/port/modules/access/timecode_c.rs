//! Pure-Rust port of `videolan/vlc` `modules/access/timecode.c`.
//!
//! Time code sub-picture elementary stream generator for VLC media player.
//!
//! # Upstream Provenance
//! - Source: `modules/access/timecode.c`
//! - Copyright © 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Short name of the module (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Time code";
/// Human-readable description of the module (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Time code subpicture elementary stream generator";
/// Capability string registered by the module (`set_capability`).
pub const MODULE_CAPABILITY: &str = "access";
/// Capability priority (`set_capability`).
pub const MODULE_SCORE: i32 = 0;

/// Configuration option key for the timecode frame rate.
pub const TIMECODE_FPS_OPTION: &str = "timecode-fps";
/// Default value for `"timecode-fps"`.
pub const TIMECODE_FPS_DEFAULT: &str = "25/1";
/// Option label for `"timecode-fps"` (`FPS_TEXT`).
pub const TIMECODE_FPS_TEXT: &str = "Frame rate";
/// Configuration option key for live caching delay in milliseconds.
pub const LIVE_CACHING_OPTION: &str = "live-caching";

/// Allowed preset frame rate rational strings (`fps_values`).
pub const FPS_VALUES: [&str; 4] = ["24/1", "25/1", "30000/1001", "30/1"];
/// Display labels corresponding to [`FPS_VALUES`] (`fps_texts`).
pub const FPS_TEXTS: [&str; 4] = ["24", "25", "29.97", "30"];

/// FourCC for ITU-T T.140 text subtitle stream (`VLC_CODEC_ITU_T140`).
pub const VLC_CODEC_ITU_T140: VlcFourcc = VlcFourcc::from_bytes(*b"t140");

/// Elementary stream format descriptor passed to `es_out_Add`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
}

impl EsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub const fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self { category, codec }
    }
}

/// Opaque handle identifying a registered elementary stream in an ES output.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Elementary stream output sink (`es_out_t` operations used by `timecode.c`).
pub trait TimecodeEsOut {
    /// Registers a new elementary stream (`es_out_Add`).
    fn add(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId>;

    /// Sends a generated timecode frame/packet to the stream (`es_out_Send`).
    fn send(&mut self, es: EsOutId, frame: VlcFrame) -> VlcResult<()>;

    /// Updates the Program Clock Reference in master mode (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// In-memory [`TimecodeEsOut`] implementation for callers and tests.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RecordingEsOut {
    pub streams: Vec<EsFormat>,
    pub frames: Vec<(EsOutId, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl TimecodeEsOut for RecordingEsOut {
    fn add(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId> {
        let id = EsOutId(self.streams.len());
        self.streams.push(*fmt);
        Ok(id)
    }

    fn send(&mut self, es: EsOutId, frame: VlcFrame) -> VlcResult<()> {
        if es.0 >= self.streams.len() {
            return Err(VlcError::InvalidArg("unknown elementary stream id".to_owned()));
        }
        self.frames.push((es, frame));
        Ok(())
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }
}

/// Bresenham-style rational timestamp accumulator (`date_t` from `vlc_tick.h`).
///
/// Tracks timestamps at an exact rational rate without long-term rounding drift.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TimecodeDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl TimecodeDate {
    /// Initializes a `date_t` with `VLC_TICK_INVALID` (`date_Init`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Sets the exact timestamp and resets the sub-tick remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Moves the timestamp forward by `count` frames/samples (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as i128;
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let quot = (dividend / num) as i64;
        let rem = (dividend % num) as u32;

        self.date = self.date.saturating_add(quot);
        let total_rem = (self.remainder as u64) + (rem as u64);
        if total_rem >= self.divider_num as u64 {
            self.date = self.date.saturating_add(1);
            self.remainder = (total_rem - self.divider_num as u64) as u32;
        } else {
            self.remainder = total_rem as u32;
        }

        self.date
    }

    /// Moves the timestamp backward by `count` frames/samples (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as u128;
        let dividend = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128);
        let quot = (dividend / num) as i64;
        let rem_adjust = (dividend % num) as u32;

        self.date = self.date.saturating_sub(quot);
        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder = self.remainder.wrapping_add(self.divider_num);
        }
        self.remainder -= rem_adjust;

        self.date
    }
}

/// Demux control queries handled by `Control()` in `modules/access/timecode.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    GetPosition,
    GetLength,
    GetTime,
    SetTime(VlcTick),
    SetNextDemuxTime(VlcTick),
    GetPtsDelay,
    CanPause,
    CanControlPace,
    CanSeek,
    Other(i32),
}

/// Typed result values returned by [`TimecodeDemux::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Position(f32),
    Length(VlcTick),
    Time(VlcTick),
    PtsDelay(VlcTick),
    Bool(bool),
    Unit,
}

/// Configuration parameters inherited on module `Open()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimecodeConfig {
    /// Value of `"timecode-fps"` (default `"25/1"`).
    pub fps: String,
    /// Value of `"live-caching"` in milliseconds.
    pub live_caching_ms: i64,
}

impl Default for TimecodeConfig {
    fn default() -> Self {
        Self {
            fps: TIMECODE_FPS_DEFAULT.to_owned(),
            live_caching_ms: 0,
        }
    }
}

impl TimecodeConfig {
    /// Builds configuration from a VLC-style variable map (`var_Inherit*`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let fps = match vars.get(TIMECODE_FPS_OPTION) {
            Some(VlcValue::String(s)) => s.clone(),
            _ => TIMECODE_FPS_DEFAULT.to_owned(),
        };
        let live_caching_ms = match vars.get(LIVE_CACHING_OPTION) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        };
        Self {
            fps,
            live_caching_ms,
        }
    }
}

/// Computes greatest common divisor for fraction reduction (`vlc_ureduce`).
const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Parses an unsigned rational string (`"25/1"`, `"30000:1001"`, `"29.97"`, `"24"`),
/// matching `var_InheritURational` + `vlc_ureduce` in VLC.
pub fn parse_urational(input: &str) -> VlcResult<VlcRational> {
    let s = input.trim();
    if s.is_empty() {
        return Err(VlcError::Generic("empty rational string".to_owned()));
    }

    let (num, den): (u64, u64) = if let Some((lhs, rhs)) = s.split_once('/').or_else(|| s.split_once(':')) {
        if lhs.is_empty() || rhs.is_empty() || !lhs.bytes().all(|b| b.is_ascii_digit()) || !rhs.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::Generic(format!("invalid rational fraction: {input}")));
        }
        let n = lhs
            .parse::<u64>()
            .map_err(|_| VlcError::Generic(format!("rational numerator overflow: {input}")))?;
        let d = rhs
            .parse::<u64>()
            .map_err(|_| VlcError::Generic(format!("rational denominator overflow: {input}")))?;
        (n, d)
    } else if let Some((int_part, frac_part)) = s.split_once('.') {
        if int_part.is_empty()
            || !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(VlcError::Generic(format!("invalid decimal rational: {input}")));
        }
        let mut n = int_part
            .parse::<u64>()
            .map_err(|_| VlcError::Generic(format!("rational integer overflow: {input}")))?;
        let mut d: u64 = 1;
        for b in frac_part.bytes() {
            let digit = (b - b'0') as u64;
            n = n
                .checked_mul(10)
                .and_then(|v| v.checked_add(digit))
                .ok_or_else(|| VlcError::Generic(format!("decimal rational overflow: {input}")))?;
            d = d
                .checked_mul(10)
                .ok_or_else(|| VlcError::Generic(format!("decimal denominator overflow: {input}")))?;
        }
        (n, d)
    } else {
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::Generic(format!("invalid integer rational: {input}")));
        }
        let n = s
            .parse::<u64>()
            .map_err(|_| VlcError::Generic(format!("rational integer overflow: {input}")))?;
        (n, 1)
    };

    if num == 0 {
        return Ok(VlcRational::new(0, if den != 0 { 1 } else { 0 }));
    }
    if den == 0 {
        return Ok(VlcRational::new(1, 0));
    }

    let g = gcd_u64(num, den);
    let r_num = u32::try_from(num / g)
        .map_err(|_| VlcError::Generic(format!("reduced numerator exceeds u32: {input}")))?;
    let r_den = u32::try_from(den / g)
        .map_err(|_| VlcError::Generic(format!("reduced denominator exceeds u32: {input}")))?;
    Ok(VlcRational::new(r_num, r_den))
}

/// Formats a VLC timestamp into `HH:MM:SS:FF` according to `DemuxOnce()` in `timecode.c`.
pub fn format_timecode(pts: VlcTick, divider_num: u32, divider_den: u32) -> VlcResult<String> {
    if divider_num == 0 || divider_den == 0 {
        return Err(VlcError::Generic("invalid frame rate".to_owned()));
    }

    let elapsed = (pts as i128) - (VLC_TICK_0 as i128);
    let clock = CLOCK_FREQ as i128;

    let quot_sec = elapsed / clock;
    let rem_ticks = elapsed % clock;

    let f = ((rem_ticks * (divider_num as i128)) / (divider_den as i128) / clock) as i64 as u32;
    let s = (quot_sec % 60) as i64 as u32;
    let quot_min = quot_sec / 60;
    let m = (quot_min % 60) as i64 as u32;
    let h = (quot_min / 60) as i64 as u32;

    Ok(format!("{h:02}:{m:02}:{s:02}:{f:02}"))
}

/// Time code demuxer state (`demux_sys_t` in `modules/access/timecode.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimecodeDemux {
    es: EsOutId,
    date: TimecodeDate,
    next_time: VlcTick,
    live_caching_ms: i64,
}

impl TimecodeDemux {
    /// Opens and initializes the timecode demuxer (`Open()`).
    pub fn open(config: &TimecodeConfig, out: &mut dyn TimecodeEsOut) -> VlcResult<Self> {
        let fps = parse_urational(&config.fps)?;
        if fps.num == 0 || fps.den == 0 {
            return Err(VlcError::Generic("invalid frame rate".to_owned()));
        }

        let fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_ITU_T140);
        let es = out.add(&fmt)?;

        let mut date = TimecodeDate::new(fps.num, fps.den);
        date.set(VLC_TICK_0);

        Ok(Self {
            es,
            date,
            next_time: VLC_TICK_INVALID,
            live_caching_ms: config.live_caching_ms,
        })
    }

    /// Opens the timecode demuxer from a dynamic VLC variable map.
    pub fn open_from_vars(
        vars: &HashMap<String, VlcValue>,
        out: &mut dyn TimecodeEsOut,
    ) -> VlcResult<Self> {
        let config = TimecodeConfig::from_vars(vars);
        Self::open(&config, out)
    }

    /// Returns the registered ES stream handle.
    pub const fn es_id(&self) -> EsOutId {
        self.es
    }

    /// Returns the internal rational timestamp accumulator.
    pub const fn date(&self) -> &TimecodeDate {
        &self.date
    }

    /// Returns the slave-mode target time, or [`VLC_TICK_INVALID`] in master mode.
    pub const fn next_time(&self) -> VlcTick {
        self.next_time
    }

    /// Returns the configured frame rate as a [`VlcRational`].
    pub const fn fps(&self) -> VlcRational {
        VlcRational::new(self.date.divider_num, self.date.divider_den)
    }

    /// Emits a single timecode subpicture packet (`DemuxOnce()`).
    pub fn demux_once(&mut self, out: &mut dyn TimecodeEsOut, master: bool) -> VlcResult<()> {
        let pts = self.date.get();
        let text = format_timecode(pts, self.date.divider_num, self.date.divider_den)?;

        let next_pts = self.date.increment(1);
        let mut frame = VlcFrame::new(text.into_bytes());
        frame.pts = pts;
        frame.dts = pts;
        frame.length = next_pts.saturating_sub(pts);

        out.send(self.es, frame)?;
        if master {
            out.set_pcr(pts);
        }
        Ok(())
    }

    /// Runs one demux iteration (`Demux()`).
    ///
    /// In master mode (`next_time == VLC_TICK_INVALID`), emits one frame and updates PCR.
    /// In slave mode, emits frames until `date >= next_time`.
    /// Returns `Ok(true)` corresponding to `VLC_DEMUXER_SUCCESS` (`1`).
    pub fn demux(&mut self, out: &mut dyn TimecodeEsOut) -> VlcResult<bool> {
        if self.next_time == VLC_TICK_INVALID {
            self.demux_once(out, true)?;
            return Ok(true);
        }

        while self.next_time > self.date.get() {
            self.demux_once(out, false)?;
        }
        Ok(true)
    }

    /// Handles demuxer control queries (`Control()`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxQuery::GetPosition => Ok(DemuxControlResult::Position(0.0)),
            DemuxQuery::GetLength => Ok(DemuxControlResult::Length(0)),
            DemuxQuery::GetTime => Ok(DemuxControlResult::Time(self.date.get())),
            DemuxQuery::SetTime(t) => {
                self.date.set(t);
                Ok(DemuxControlResult::Unit)
            }
            DemuxQuery::SetNextDemuxTime(pts) => {
                if self.next_time == VLC_TICK_INVALID {
                    self.date.set(pts);
                    self.date.decrement(1);
                }
                self.next_time = pts;
                Ok(DemuxControlResult::Unit)
            }
            DemuxQuery::GetPtsDelay => Ok(DemuxControlResult::PtsDelay(vlc_tick_from_ms(
                self.live_caching_ms,
            ))),
            DemuxQuery::CanPause | DemuxQuery::CanControlPace | DemuxQuery::CanSeek => {
                Ok(DemuxControlResult::Bool(true))
            }
            DemuxQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query: {code}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rationals_and_rejects_invalid_fps() {
        assert_eq!(parse_urational("25/1").unwrap(), VlcRational::new(25, 1));
        assert_eq!(
            parse_urational("30000/1001").unwrap(),
            VlcRational::new(30000, 1001)
        );
        assert_eq!(
            parse_urational("29.97").unwrap(),
            VlcRational::new(2997, 100)
        );
        assert_eq!(parse_urational("24").unwrap(), VlcRational::new(24, 1));
        assert_eq!(parse_urational("25.00").unwrap(), VlcRational::new(25, 1));
        assert!(parse_urational("invalid").is_err());

        let mut out = RecordingEsOut::new();
        let bad_cfg = TimecodeConfig {
            fps: "0/1".to_owned(),
            live_caching_ms: 0,
        };
        assert!(TimecodeDemux::open(&bad_cfg, &mut out).is_err());
        let bad_den = TimecodeConfig {
            fps: "25/0".to_owned(),
            live_caching_ms: 0,
        };
        assert!(TimecodeDemux::open(&bad_den, &mut out).is_err());
    }

    #[test]
    fn master_mode_emits_formatted_timecodes_and_pcrs() {
        let mut out = RecordingEsOut::new();
        let cfg = TimecodeConfig::default();
        let mut demux = TimecodeDemux::open(&cfg, &mut out).unwrap();

        assert_eq!(out.streams.len(), 1);
        assert_eq!(out.streams[0], EsFormat::new(EsCategory::Spu, VLC_CODEC_ITU_T140));

        // Emit 26 frames at 25 fps -> 00:00:00:00 .. 00:00:01:00
        for _ in 0..26 {
            assert!(demux.demux(&mut out).unwrap());
        }

        assert_eq!(out.frames.len(), 26);
        assert_eq!(out.pcrs.len(), 26);
        assert_eq!(out.frames[0].1.data, b"00:00:00:00");
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(out.frames[0].1.length, 40_000);
        assert_eq!(out.pcrs[0], VLC_TICK_0);

        assert_eq!(out.frames[24].1.data, b"00:00:00:24");
        assert_eq!(out.frames[25].1.data, b"00:00:01:00");
        assert_eq!(out.frames[25].1.pts, VLC_TICK_0 + CLOCK_FREQ);
    }

    #[test]
    fn slave_mode_and_control_queries() {
        let mut out = RecordingEsOut::new();
        let cfg = TimecodeConfig {
            fps: "25/1".to_owned(),
            live_caching_ms: 300,
        };
        let mut demux = TimecodeDemux::open(&cfg, &mut out).unwrap();

        assert_eq!(
            demux.control(DemuxQuery::GetPosition).unwrap(),
            DemuxControlResult::Position(0.0)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlResult::Length(0)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlResult::PtsDelay(vlc_tick_from_ms(300))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanPause).unwrap(),
            DemuxControlResult::Bool(true)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlResult::Bool(true)
        );
        assert!(demux.control(DemuxQuery::Other(999)).is_err());

        // First SetNextDemuxTime sets date = pts - 1 frame and enables slave mode.
        let target_0 = VLC_TICK_0 + vlc_tick_from_sec(3661); // 01:01:01:00
        demux
            .control(DemuxQuery::SetNextDemuxTime(target_0))
            .unwrap();
        assert!(demux.demux(&mut out).unwrap());

        // Slave mode emits 1 frame (at target_0 - 1 frame) and does NOT set PCR.
        assert_eq!(out.frames.len(), 1);
        assert!(out.pcrs.is_empty());
        assert_eq!(out.frames[0].1.data, b"01:01:00:24");

        // Advance next_time by 2 frames (80ms)
        demux
            .control(DemuxQuery::SetNextDemuxTime(target_0 + 80_000))
            .unwrap();
        assert!(demux.demux(&mut out).unwrap());
        assert_eq!(out.frames.len(), 3);
        assert_eq!(out.frames[1].1.data, b"01:01:01:00");
        assert_eq!(out.frames[2].1.data, b"01:01:01:01");
    }

    #[test]
    fn ntsc_2997_bresenham_drift_free() {
        let mut out = RecordingEsOut::new();
        let mut vars = HashMap::new();
        vars.insert(
            TIMECODE_FPS_OPTION.to_owned(),
            VlcValue::String("30000/1001".to_owned()),
        );
        let mut demux = TimecodeDemux::open_from_vars(&vars, &mut out).unwrap();

        // 30000 frames at 30000/1001 fps = exactly 1001 seconds.
        for _ in 0..30000 {
            demux.demux(&mut out).unwrap();
        }
        assert_eq!(demux.date().get(), VLC_TICK_0 + vlc_tick_from_sec(1001));
        assert_eq!(demux.date().remainder, 0);
    }
}
