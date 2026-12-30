//! Pure-Rust port of `videolan/vlc` `modules/access/idummy.c`
//! (dummy input plugin, to manage `"vlc://"` special options).
//!
//! Upstream provenance:
//! - Source: `modules/access/idummy.c`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream module metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "Dummy";
pub const MODULE_DESCRIPTION: &str = "Dummy input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["dummy", "vlc"];

/// Default PTS delay returned by `DEMUX_GET_PTS_DELAY` (`DEFAULT_PTS_DELAY = VLC_TICK_FROM_MS(300)`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Hard minimum sleep interval used by `DemuxHold` / `DemuxPause` (`VLC_HARD_MIN_SLEEP = VLC_TICK_FROM_MS(10)`).
pub const VLC_HARD_MIN_SLEEP: VlcTick = vlc_tick_from_ms(10);

fn monotonic_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Returns a monotonic timestamp in VLC ticks (`vlc_tick_now()`), anchored at [`VLC_TICK_0`].
pub fn vlc_tick_now() -> VlcTick {
    let elapsed = monotonic_epoch().elapsed();
    let us = elapsed
        .as_micros()
        .min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0.saturating_add(us)
}

/// Sleeps for `delay` VLC ticks (`vlc_tick_sleep`). Non-positive durations return immediately.
pub fn vlc_tick_sleep(delay: VlcTick) {
    if delay > 0 {
        thread::sleep(Duration::from_micros(delay as u64));
    }
}

/// Converts floating-point seconds to VLC ticks (`vlc_tick_from_sec(double)` in `vlc_tick.h`).
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (CLOCK_FREQ as f64 * sec) as VlcTick
}

/// Parses a floating-point number in the `"C"` locale (`vlc_atof_c`),
/// stopping at the first unrecognized trailing character and returning `0.0` on invalid input.
pub fn vlc_atof_c(s: &str) -> f64 {
    let bytes = s.as_bytes();
    let mut i = 0;

    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    let start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }

    // Handle C-locale "inf" / "infinity" / "nan" prefixes.
    let rest_lower = s[i..].to_ascii_lowercase();
    if rest_lower.starts_with("infinity") {
        let sign = if bytes.get(start) == Some(&b'-') { -1.0 } else { 1.0 };
        return sign * f64::INFINITY;
    }
    if rest_lower.starts_with("inf") {
        let sign = if bytes.get(start) == Some(&b'-') { -1.0 } else { 1.0 };
        return sign * f64::INFINITY;
    }
    if rest_lower.starts_with("nan") {
        return f64::NAN;
    }

    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }

    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }

    if !has_digits {
        return 0.0;
    }

    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_digits_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_digits_start {
            // Roll back invalid/incomplete exponent suffix as C strtod does.
            i = exp_start;
        }
    }

    s[start..i].parse::<f64>().unwrap_or(0.0)
}

/// Return status of a demux iteration (`DemuxNoOp`, `DemuxHold`, `DemuxPause`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxResult {
    /// End of stream (`0` in C `pf_demux`).
    Eof,
    /// More data/iterations remain (`1` in C `pf_demux`).
    Success,
}

impl DemuxResult {
    /// Returns the upstream C `pf_demux` integer return code (`0` or `1`).
    pub const fn as_c_int(self) -> i32 {
        match self {
            Self::Eof => 0,
            Self::Success => 1,
        }
    }
}

/// Demux control queries handled by `DemuxControl` and `ControlPause`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    GetPtsDelay,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    CanSeek,
    Unsupported(i32),
}

/// Typed reply returned by [`DummyDemux::control`] / [`DummyDemux::control_at`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Tick(VlcTick),
    Position(f64),
    Bool(bool),
    Ack,
}

/// Timed pause state (`demux_sys_t` in `modules/access/idummy.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DemuxSys {
    pub end: VlcTick,
    pub length: VlcTick,
}

/// Active demux/control behavior selected in `OpenDemux`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DummyMode {
    /// `"vlc://nop"`, `"vlc://quit"`, or `"vlc://pause:0"` (`DemuxNoOp` + `DemuxControl`).
    NoOp,
    /// `"vlc://pause"` (`DemuxHold` + `DemuxControl`).
    Hold,
    /// `"vlc://pause:<seconds>"` with non-zero tick duration (`DemuxPause` + `ControlPause`).
    Pause(DemuxSys),
}

/// Parsed command corresponding to `p_demux->psz_location`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DummyCommand {
    Nop,
    Quit,
    Hold,
    PauseDuration { seconds: f64, length: VlcTick },
}

/// Dummy input demuxer state (`modules/access/idummy.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct DummyDemux {
    location: String,
    mode: DummyMode,
    command: DummyCommand,
    quit_requested: bool,
}

impl DummyDemux {
    /// Opens a dummy `"vlc://..."` location using the monotonic clock (`OpenDemux`).
    pub fn open(location: &str) -> VlcResult<Self> {
        Self::open_at(location, vlc_tick_now())
    }

    /// Opens a dummy `"vlc://..."` location using an explicit timestamp `now` (`OpenDemux`).
    pub fn open_at(location: &str, now: VlcTick) -> VlcResult<Self> {
        if location.eq_ignore_ascii_case("nop") {
            return Ok(Self {
                location: location.to_owned(),
                mode: DummyMode::NoOp,
                command: DummyCommand::Nop,
                quit_requested: false,
            });
        }

        if location.eq_ignore_ascii_case("quit") {
            return Ok(Self {
                location: location.to_owned(),
                mode: DummyMode::NoOp,
                command: DummyCommand::Quit,
                quit_requested: true,
            });
        }

        if location.eq_ignore_ascii_case("pause") {
            return Ok(Self {
                location: location.to_owned(),
                mode: DummyMode::Hold,
                command: DummyCommand::Hold,
                quit_requested: false,
            });
        }

        if location.len() >= 6 && location[..6].eq_ignore_ascii_case("pause:") {
            let f = vlc_atof_c(&location[6..]);
            let length = vlc_tick_from_sec_f64(f);

            if length == 0 {
                // Avoid division by zero; mirrors `goto nop;` in `OpenDemux`.
                return Ok(Self {
                    location: location.to_owned(),
                    mode: DummyMode::NoOp,
                    command: DummyCommand::Nop,
                    quit_requested: false,
                });
            }

            let sys = DemuxSys {
                end: now.saturating_add(length),
                length,
            };
            return Ok(Self {
                location: location.to_owned(),
                mode: DummyMode::Pause(sys),
                command: DummyCommand::PauseDuration { seconds: f, length },
                quit_requested: false,
            });
        }

        Err(VlcError::Generic(format!("unknown command `{location}'")))
    }

    /// Returns the original location string passed to [`Self::open`].
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Returns the active [`DummyMode`].
    pub fn mode(&self) -> DummyMode {
        self.mode
    }

    /// Returns the parsed [`DummyCommand`].
    pub fn command(&self) -> DummyCommand {
        self.command
    }

    /// Returns whether `"vlc://quit"` triggered `libvlc_Quit`.
    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    /// Returns the timed pause state (`p_sys`), if active.
    pub fn sys(&self) -> Option<&DemuxSys> {
        match &self.mode {
            DummyMode::Pause(sys) => Some(sys),
            DummyMode::NoOp | DummyMode::Hold => None,
        }
    }

    /// Executes one demux step against the monotonic clock (`DemuxNoOp` / `DemuxHold` / `DemuxPause`),
    /// sleeping [`VLC_HARD_MIN_SLEEP`] while holding or waiting.
    pub fn demux(&mut self) -> DemuxResult {
        let res = self.demux_at(vlc_tick_now());
        if res == DemuxResult::Success {
            vlc_tick_sleep(VLC_HARD_MIN_SLEEP);
        }
        res
    }

    /// Executes one non-sleeping demux step at timestamp `now` (`DemuxNoOp` / `DemuxHold` / `DemuxPause`).
    pub fn demux_at(&mut self, now: VlcTick) -> DemuxResult {
        match self.mode {
            DummyMode::NoOp => DemuxResult::Eof,
            DummyMode::Hold => DemuxResult::Success,
            DummyMode::Pause(sys) => {
                if now >= sys.end {
                    DemuxResult::Eof
                } else {
                    DemuxResult::Success
                }
            }
        }
    }

    /// Handles a demux control query using the monotonic clock (`DemuxControl` / `ControlPause`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        self.control_at(query, vlc_tick_now())
    }

    /// Handles a demux control query at timestamp `now` (`DemuxControl` / `ControlPause`).
    pub fn control_at(&mut self, query: DemuxQuery, now: VlcTick) -> VlcResult<DemuxControlValue> {
        match &mut self.mode {
            DummyMode::NoOp | DummyMode::Hold => Self::demux_control(query),
            DummyMode::Pause(sys) => match query {
                DemuxQuery::GetPosition => {
                    let delta = (now as i128 - sys.end as i128) as f64;
                    let pos = 1.0 + (delta / sys.length as f64);
                    Ok(DemuxControlValue::Position(if pos <= 1.0 { pos } else { 1.0 }))
                }
                DemuxQuery::SetPosition(pos) => {
                    let remaining = (sys.length as f64 * (1.0 - pos)) as VlcTick;
                    sys.end = now.saturating_add(remaining);
                    Ok(DemuxControlValue::Ack)
                }
                DemuxQuery::GetLength => Ok(DemuxControlValue::Tick(sys.length)),
                DemuxQuery::GetTime => {
                    let elapsed = (now as i128 + sys.length as i128 - sys.end as i128)
                        .clamp(i64::MIN as i128, i64::MAX as i128)
                        as VlcTick;
                    Ok(DemuxControlValue::Tick(elapsed))
                }
                DemuxQuery::SetTime(pos) => {
                    let end = (now as i128 + sys.length as i128 - pos as i128)
                        .clamp(i64::MIN as i128, i64::MAX as i128)
                        as VlcTick;
                    sys.end = end;
                    Ok(DemuxControlValue::Ack)
                }
                DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(true)),
                other => Self::demux_control(other),
            },
        }
    }

    fn demux_control(query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(DEFAULT_PTS_DELAY)),
            _ => Err(VlcError::Generic("unsupported demux control query".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_nop_quit_hold_and_unknown() {
        let mut nop = DummyDemux::open_at("NOP", 1_000).unwrap();
        assert_eq!(nop.mode(), DummyMode::NoOp);
        assert!(!nop.quit_requested());
        assert_eq!(nop.demux_at(1_000).as_c_int(), 0);
        assert_eq!(
            nop.control_at(DemuxQuery::GetPtsDelay, 1_000),
            Ok(DemuxControlValue::Tick(DEFAULT_PTS_DELAY))
        );
        assert!(nop.control_at(DemuxQuery::CanSeek, 1_000).is_err());

        let mut quit = DummyDemux::open_at("QuIt", 1_000).unwrap();
        assert_eq!(quit.mode(), DummyMode::NoOp);
        assert!(quit.quit_requested());
        assert_eq!(quit.demux_at(1_000), DemuxResult::Eof);

        let mut hold = DummyDemux::open_at("pause", 1_000).unwrap();
        assert_eq!(hold.mode(), DummyMode::Hold);
        assert_eq!(hold.demux_at(1_000).as_c_int(), 1);
        assert_eq!(hold.demux_at(999_999_999), DemuxResult::Success);

        assert!(DummyDemux::open_at("bogus", 1_000).is_err());
    }

    #[test]
    fn pause_zero_falls_back_to_nop() {
        let zero = DummyDemux::open_at("PAUSE:0", 5_000).unwrap();
        assert_eq!(zero.mode(), DummyMode::NoOp);
        assert_eq!(zero.command(), DummyCommand::Nop);

        let bad = DummyDemux::open_at("pause:notanumber", 5_000).unwrap();
        assert_eq!(bad.mode(), DummyMode::NoOp);
    }

    #[test]
    fn timed_pause_demux_and_control() {
        let t0 = 10_000_000;
        let mut demux = DummyDemux::open_at("Pause:2.5s", t0).unwrap();
        assert_eq!(
            demux.sys(),
            Some(&DemuxSys {
                end: t0 + 2_500_000,
                length: 2_500_000,
            })
        );

        assert_eq!(
            demux.control_at(DemuxQuery::CanSeek, t0),
            Ok(DemuxControlValue::Bool(true))
        );
        assert_eq!(
            demux.control_at(DemuxQuery::GetLength, t0),
            Ok(DemuxControlValue::Tick(2_500_000))
        );
        assert_eq!(
            demux.control_at(DemuxQuery::GetPtsDelay, t0),
            Ok(DemuxControlValue::Tick(DEFAULT_PTS_DELAY))
        );

        // Halfway through 2.5s pause:
        let t_mid = t0 + 1_250_000;
        assert_eq!(demux.demux_at(t_mid), DemuxResult::Success);
        assert_eq!(
            demux.control_at(DemuxQuery::GetPosition, t_mid),
            Ok(DemuxControlValue::Position(0.5))
        );
        assert_eq!(
            demux.control_at(DemuxQuery::GetTime, t_mid),
            Ok(DemuxControlValue::Tick(1_250_000))
        );

        // Past end: clamped position 1.0 and EOF on demux step.
        let t_after = t0 + 3_000_000;
        assert_eq!(
            demux.control_at(DemuxQuery::GetPosition, t_after),
            Ok(DemuxControlValue::Position(1.0))
        );
        assert_eq!(demux.demux_at(t_after), DemuxResult::Eof);

        // Seek back via SetPosition / SetTime.
        assert_eq!(
            demux.control_at(DemuxQuery::SetPosition(0.2), t_after),
            Ok(DemuxControlValue::Ack)
        );
        assert_eq!(
            demux.control_at(DemuxQuery::GetTime, t_after),
            Ok(DemuxControlValue::Tick(500_000))
        );
        assert_eq!(demux.demux_at(t_after), DemuxResult::Success);

        assert_eq!(
            demux.control_at(DemuxQuery::SetTime(2_000_000), t_after),
            Ok(DemuxControlValue::Ack)
        );
        assert_eq!(
            demux.control_at(DemuxQuery::GetTime, t_after),
            Ok(DemuxControlValue::Tick(2_000_000))
        );
    }

    #[test]
    fn atof_c_parsing_edges() {
        assert_eq!(vlc_atof_c("  -12.5ms"), -12.5);
        assert_eq!(vlc_atof_c(".25"), 0.25);
        assert_eq!(vlc_atof_c("1.5e2abc"), 150.0);
        assert_eq!(vlc_atof_c("3e+bad"), 3.0);
        assert_eq!(vlc_atof_c("."), 0.0);
        assert_eq!(vlc_atof_c(""), 0.0);
    }
}
