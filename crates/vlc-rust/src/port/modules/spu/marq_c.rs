//! Pure-Rust port of `videolan/vlc` `modules/spu/marq.c` (and shared SPU defines
//! from `modules/spu/common.h`): marquee text subpicture source video filter.
//!
//! Upstream provenance:
//! - Source file: `modules/spu/marq.c` (and `modules/spu/common.h`)
//! - Copyright (C) 2003-2008, 2021 VLC authors and VideoLAN
//! - Authors: Mark Moriarty, Sigmund Augdal Helberg, Antoine Cellerier
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Configuration prefix for marquee module variables (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "marq-";

/// Module metadata strings.
pub const MARQUEE_SHORTNAME: &str = "Marquee";
pub const MARQUEE_DESCRIPTION: &str = "Marquee display";
pub const MARQUEE_HELP: &str = "Display text above the video";
pub const MARQUEE_SHORTCUT: &str = "time";

/// Option titles and long descriptions from `marq.c` and `common.h`.
pub const MSG_TEXT: &str = "Text";
pub const MSG_LONGTEXT: &str = "Marquee text to display. (Available format strings: %Y = year, %m = month, %d = day, %H = hour, %M = minute, %S = second, ...)";
pub const FILE_TEXT: &str = "Text file";
pub const FILE_LONGTEXT: &str = "File to read the marquee text from.";
pub const TIMEOUT_TEXT: &str = "Timeout";
pub const TIMEOUT_LONGTEXT: &str = "Number of milliseconds the marquee must remain displayed. Default value is 0 (remains forever).";
pub const REFRESH_TEXT: &str = "Refresh period in ms";
pub const REFRESH_LONGTEXT: &str = "Number of milliseconds between string updates. This is mainly useful when using meta data or time format string sequences.";
pub const SIZE_TEXT: &str = "Font size, pixels";
pub const SIZE_LONGTEXT: &str = "Font size, in pixels. Default is 0 (use default font size).";
pub const COLOR_TEXT: &str = "Color";
pub const COLOR_LONGTEXT: &str = "Color of the text that will be rendered on the video. This must be an hexadecimal (like HTML colors). The first two chars are for red, then green, then blue. #000000 = black, #FF0000 = red, #00FF00 = green, #FFFF00 = yellow (red + green), #FFFFFF = white";
pub const OPACITY_TEXT: &str = "Opacity";
pub const OPACITY_LONGTEXT: &str = "Opacity (inverse of transparency), from 0 for fully transparent to 255 for fully opaque.";
pub const POSX_TEXT: &str = "X offset";
pub const POSY_TEXT: &str = "Y offset";
pub const POSX_LONGTEXT: &str = "X offset, from top-left, or from relative position.";
pub const POSY_LONGTEXT: &str = "Y offset, from top-left, or from relative position.";
pub const POS_TEXT: &str = "Position";
pub const POS_LONGTEXT: &str = "Set the position on the video (-1=absolute, 0=center, 1=left, 2=right, 4=top, 8=bottom; you can also use combinations of these values, e.g. 6 = top-right).";

/// Subpicture region position alignment flags (`SUBPICTURE_ALIGN_*`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Text style feature flags (`STYLE_*` from `vlc_text_style.h`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;

/// Color option preset values (`pi_color_values`).
pub const PI_COLOR_VALUES: [u32; 17] = [
    0xf000_0000,
    0x0000_0000,
    0x0080_8080,
    0x00C0_C0C0,
    0x00FF_FFFF,
    0x0080_0000,
    0x00FF_0000,
    0x00FF_00FF,
    0x00FF_FF00,
    0x0080_8000,
    0x0000_8000,
    0x0000_8080,
    0x0000_FF00,
    0x0080_0080,
    0x0000_0080,
    0x0000_00FF,
    0x0000_FFFF,
];

/// Color option preset labels (`ppsz_color_descriptions`).
pub const PPSZ_COLOR_DESCRIPTIONS: [&str; 17] = [
    "Default", "Black", "Gray", "Silver", "White", "Maroon", "Red", "Fuchsia", "Yellow", "Olive",
    "Green", "Teal", "Lime", "Purple", "Navy", "Blue", "Aqua",
];

/// Position option preset values (`pi_pos_values` from `common.h`).
pub const PI_POS_VALUES: [i32; 10] = [
    -1,
    0,
    SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_TOP,
    SUBPICTURE_ALIGN_BOTTOM,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_RIGHT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_LEFT,
    SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT,
];

/// Position option preset labels (`ppsz_pos_descriptions` from `common.h`).
pub const PPSZ_POS_DESCRIPTIONS: [&str; 10] = [
    "Absolute",
    "Center",
    "Left",
    "Right",
    "Top",
    "Bottom",
    "Top-Left",
    "Top-Right",
    "Bottom-Left",
    "Bottom-Right",
];

/// Filter option names accepted by `config_ChainParse` (`ppsz_filter_options`).
pub const PPSZ_FILTER_OPTIONS: [&str; 10] = [
    "marquee", "x", "y", "position", "color", "size", "timeout", "refresh", "opacity", "file",
];

/// Default option values registered by `vlc_module_begin()`.
pub const DEFAULT_MARQUEE: &str = "VLC";
pub const DEFAULT_X: i32 = 0;
pub const DEFAULT_Y: i32 = 0;
pub const DEFAULT_POSITION: i32 = -1;
pub const DEFAULT_OPACITY: u8 = 255;
pub const MIN_OPACITY: i64 = 0;
pub const MAX_OPACITY: i64 = 255;
pub const DEFAULT_COLOR: u32 = 0x00FF_FFFF;
pub const DEFAULT_SIZE: i32 = 0;
pub const MIN_SIZE: i64 = 0;
pub const MAX_SIZE: i64 = 4096;
pub const DEFAULT_TIMEOUT_MS: i64 = 0;
pub const DEFAULT_REFRESH_MS: i64 = 1000;

/// Text style descriptor (`text_style_t` subset used by `marq.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextStyle {
    pub features: u16,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new(STYLE_NO_DEFAULTS)
    }
}

impl TextStyle {
    /// Creates a new `TextStyle` mirroring `text_style_Create(features)`.
    pub const fn new(features: u16) -> Self {
        Self {
            features,
            font_size: 0,
            font_color: DEFAULT_COLOR,
            font_alpha: DEFAULT_OPACITY,
        }
    }
}

/// Text segment (`text_segment_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

impl TextSegment {
    /// Creates a new text segment (`text_segment_New`).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
        }
    }
}

/// Subpicture region (`subpicture_region_t` subset produced by `marq.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub sar_num: u32,
    pub sar_den: u32,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_x: i32,
    pub i_y: i32,
    pub i_align: i32,
    pub p_text: Option<TextSegment>,
}

/// Subpicture output (`subpicture_t` subset produced by `Filter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Subpicture {
    pub regions: Vec<SubpictureRegion>,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
}

/// Initial configuration for creating a [`MarqueeFilter`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MarqueeConfig {
    pub marquee: String,
    pub filepath: Option<String>,
    pub x: i32,
    pub y: i32,
    pub position: i32,
    pub opacity: u8,
    pub color: u32,
    pub size: i32,
    pub timeout_ms: i64,
    pub refresh_ms: i64,
}

impl Default for MarqueeConfig {
    fn default() -> Self {
        Self {
            marquee: DEFAULT_MARQUEE.to_owned(),
            filepath: None,
            x: DEFAULT_X,
            y: DEFAULT_Y,
            position: DEFAULT_POSITION,
            opacity: DEFAULT_OPACITY,
            color: DEFAULT_COLOR,
            size: DEFAULT_SIZE,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            refresh_ms: DEFAULT_REFRESH_MS,
        }
    }
}

impl MarqueeConfig {
    /// Parses option values from a `config_ChainParse`-style key/value map.
    ///
    /// Keys may be passed either bare (e.g. `"marquee"`) or prefixed with
    /// `"marq-"` (e.g. `"marq-marquee"`).
    pub fn from_chain_options(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();
        for (k, v) in vars {
            let bare = k.strip_prefix(CFG_PREFIX).unwrap_or(k.as_str());
            if !PPSZ_FILTER_OPTIONS.contains(&bare) {
                continue;
            }
            match bare {
                "marquee" => {
                    if let VlcValue::String(s) = v {
                        cfg.marquee = s.clone();
                    } else {
                        return Err(VlcError::BadVar);
                    }
                }
                "file" => match v {
                    VlcValue::String(s) if !s.is_empty() => cfg.filepath = Some(s.clone()),
                    VlcValue::String(_) | VlcValue::Void => cfg.filepath = None,
                    _ => return Err(VlcError::BadVar),
                },
                "x" => cfg.x = as_i64(v)? as i32,
                "y" => cfg.y = as_i64(v)? as i32,
                "position" => cfg.position = as_i64(v)? as i32,
                "opacity" => cfg.opacity = as_i64(v)?.clamp(MIN_OPACITY, MAX_OPACITY) as u8,
                "color" => cfg.color = as_i64(v)? as u32,
                "size" => cfg.size = as_i64(v)?.clamp(MIN_SIZE, MAX_SIZE) as i32,
                "timeout" => cfg.timeout_ms = as_i64(v)?,
                "refresh" => cfg.refresh_ms = as_i64(v)?,
                _ => {}
            }
        }
        Ok(cfg)
    }
}

/// Internal marquee filter state (`filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MarqueeState {
    pub i_xoff: i32,
    pub i_yoff: i32,
    pub i_pos: i32,
    pub i_timeout: VlcTick,
    pub format: String,
    pub filepath: Option<String>,
    pub message: Option<String>,
    pub p_style: TextStyle,
    pub last_time: VlcTick,
    pub i_refresh: VlcTick,
}

/// Pure-Rust marquee subpicture source filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct MarqueeFilter {
    state: Mutex<MarqueeState>,
}

impl MarqueeFilter {
    /// Allocates and initializes a marquee filter (`CreateFilter`).
    pub fn create(config: MarqueeConfig) -> VlcResult<Self> {
        let mut style = TextStyle::new(STYLE_NO_DEFAULTS);
        style.font_alpha = config.opacity;
        style.features |= STYLE_HAS_FONT_ALPHA;
        style.font_color = config.color;
        style.features |= STYLE_HAS_FONT_COLOR;
        style.font_size = config.size.clamp(MIN_SIZE as i32, MAX_SIZE as i32);

        let state = MarqueeState {
            i_xoff: config.x,
            i_yoff: config.y,
            i_pos: config.position,
            i_timeout: vlc_tick_from_ms(config.timeout_ms),
            format: config.marquee,
            filepath: config.filepath,
            message: None,
            p_style: style,
            last_time: 0,
            i_refresh: vlc_tick_from_ms(config.refresh_ms),
        };

        Ok(Self {
            state: Mutex::new(state),
        })
    }

    /// Creates a marquee filter from a `config_ChainParse` variable map.
    pub fn create_from_options(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let cfg = MarqueeConfig::from_chain_options(vars)?;
        Self::create(cfg)
    }

    /// Returns a snapshot of the current filter state (for inspection/testing).
    pub fn state_snapshot(&self) -> MarqueeState {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Produces a subpicture if the refresh interval has elapsed and the
    /// formatted text changed since the previous emission (`Filter`).
    pub fn filter(&self, date: VlcTick) -> Option<Subpicture> {
        let unix_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.filter_at_unix_secs(date, unix_secs)
    }

    /// Deterministic variant of [`Self::filter`] taking an explicit UTC Unix
    /// timestamp in seconds for `vlc_strftime` expansion.
    pub fn filter_at_unix_secs(&self, date: VlcTick, unix_secs: i64) -> Option<Subpicture> {
        let mut sys = self.state.lock().unwrap_or_else(|e| e.into_inner());

        if sys.last_time.saturating_add(sys.i_refresh) > date {
            return None;
        }

        if let Some(path) = sys.filepath.as_deref() {
            if let Ok(fmt) = marquee_read_file(path) {
                sys.format = fmt;
            }
        }

        let msg = vlc_strftime(&sys.format, unix_secs);
        if sys.message.as_deref() == Some(msg.as_str()) {
            return None;
        }
        sys.message = Some(msg.clone());
        sys.last_time = date;

        let mut text_seg = TextSegment::new(msg);
        text_seg.style = Some(sys.p_style.clone());

        let (i_align, b_absolute) = if sys.i_pos < 0 {
            (SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP, true)
        } else {
            (sys.i_pos, false)
        };

        let region = SubpictureRegion {
            sar_num: 1,
            sar_den: 1,
            b_absolute,
            b_in_window: false,
            i_x: sys.i_xoff,
            i_y: sys.i_yoff,
            i_align,
            p_text: Some(text_seg),
        };

        let i_stop = if sys.i_timeout == 0 {
            VLC_TICK_INVALID
        } else {
            date.saturating_add(sys.i_timeout)
        };

        Some(Subpicture {
            regions: vec![region],
            i_start: date,
            i_stop,
            b_ephemer: true,
        })
    }

    /// Updates marquee parameters on the fly (`MarqueeCallback`).
    ///
    /// Clears cached `message` so the next `filter` call forces an update.
    pub fn var_callback(&self, psz_var: &str, newval: &VlcValue) -> VlcResult<()> {
        let mut sys = self.state.lock().unwrap_or_else(|e| e.into_inner());

        match psz_var {
            "marq-marquee" => match newval {
                VlcValue::String(s) => sys.format = s.clone(),
                _ => return Err(VlcError::BadVar),
            },
            "marq-x" => sys.i_xoff = as_i64(newval)? as i32,
            "marq-y" => sys.i_yoff = as_i64(newval)? as i32,
            "marq-color" => sys.p_style.font_color = as_i64(newval)? as u32,
            "marq-opacity" => {
                sys.p_style.font_alpha = as_i64(newval)?.clamp(MIN_OPACITY, MAX_OPACITY) as u8;
            }
            "marq-size" => {
                sys.p_style.font_size = as_i64(newval)?.clamp(MIN_SIZE, MAX_SIZE) as i32;
            }
            "marq-timeout" => sys.i_timeout = vlc_tick_from_ms(as_i64(newval)?),
            "marq-refresh" => sys.i_refresh = vlc_tick_from_ms(as_i64(newval)?),
            "marq-position" => sys.i_pos = as_i64(newval)? as i32,
            _ => {}
        }

        sys.message = None;
        Ok(())
    }
}

/// Reads the first line of `path` and strips a trailing `\n` (and `\r` if
/// present on CRLF files), mirroring `MarqueeReadFile`.
pub fn marquee_read_file(path: &str) -> VlcResult<String> {
    let file = File::open(path).map_err(|e| VlcError::Io(format!("cannot open {path}: {e}")))?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .map_err(|e| VlcError::Io(format!("cannot read {path}: {e}")))?;
    if n == 0 {
        return Err(VlcError::Eof);
    }
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    Ok(line)
}

fn as_i64(val: &VlcValue) -> VlcResult<i64> {
    match val {
        VlcValue::Int(i) => Ok(*i),
        _ => Err(VlcError::BadVar),
    }
}

/// Expands `strftime`-style format sequences against a UTC Unix timestamp
/// (`vlc_strftime` equivalent).
pub fn vlc_strftime(format: &str, unix_secs: i64) -> String {
    if !format.contains('%') {
        return format.to_owned();
    }

    let dt = UtcDateTime::from_unix_secs(unix_secs);
    let mut out = String::with_capacity(format.len() + 16);
    let mut chars = format.chars();

    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let Some(spec) = chars.next() else {
            out.push('%');
            break;
        };
        match spec {
            '%' => out.push('%'),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'Y' => out.push_str(&format!("{:04}", dt.year)),
            'y' => out.push_str(&format!("{:02}", dt.year.rem_euclid(100))),
            'm' => out.push_str(&format!("{:02}", dt.month)),
            'd' => out.push_str(&format!("{:02}", dt.day)),
            'e' => out.push_str(&format!("{:2}", dt.day)),
            'H' => out.push_str(&format!("{:02}", dt.hour)),
            'I' => {
                let h12 = match dt.hour % 12 {
                    0 => 12,
                    h => h,
                };
                out.push_str(&format!("{h12:02}"));
            }
            'M' => out.push_str(&format!("{:02}", dt.minute)),
            'S' => out.push_str(&format!("{:02}", dt.second)),
            'p' => out.push_str(if dt.hour < 12 { "AM" } else { "PM" }),
            'P' => out.push_str(if dt.hour < 12 { "am" } else { "pm" }),
            'w' => out.push_str(&dt.weekday.to_string()),
            'u' => out.push_str(&(if dt.weekday == 0 { 7 } else { dt.weekday }).to_string()),
            'j' => out.push_str(&format!("{:03}", dt.yearday)),
            'a' => out.push_str(SHORT_WEEKDAYS[dt.weekday as usize]),
            'A' => out.push_str(LONG_WEEKDAYS[dt.weekday as usize]),
            'b' | 'h' => out.push_str(SHORT_MONTHS[(dt.month - 1) as usize]),
            'B' => out.push_str(LONG_MONTHS[(dt.month - 1) as usize]),
            'F' => out.push_str(&format!("{:04}-{:02}-{:02}", dt.year, dt.month, dt.day)),
            'T' => out.push_str(&format!("{:02}:{:02}:{:02}", dt.hour, dt.minute, dt.second)),
            'R' => out.push_str(&format!("{:02}:{:02}", dt.hour, dt.minute)),
            'D' => out.push_str(&format!(
                "{:02}/{:02}/{:02}",
                dt.month,
                dt.day,
                dt.year.rem_euclid(100)
            )),
            's' => out.push_str(&unix_secs.to_string()),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }

    out
}

const SHORT_WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const LONG_WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct UtcDateTime {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    weekday: u32,
    yearday: u32,
}

impl UtcDateTime {
    fn from_unix_secs(unix_secs: i64) -> Self {
        let days = unix_secs.div_euclid(86_400);
        let secs_of_day = unix_secs.rem_euclid(86_400);

        let hour = (secs_of_day / 3600) as u32;
        let minute = ((secs_of_day % 3600) / 60) as u32;
        let second = (secs_of_day % 60) as u32;

        // Civil calendar conversion (Howard Hinnant's civil-from-days).
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
        let year = y + if month <= 2 { 1 } else { 0 };

        let weekday = (days + 4).rem_euclid(7) as u32;
        let yearday = day_of_year(year, month, day);

        Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            weekday,
            yearday,
        }
    }
}

fn is_leap_year(year: i64) -> bool {
    (year.rem_euclid(4) == 0 && year.rem_euclid(100) != 0) || year.rem_euclid(400) == 0
}

fn day_of_year(year: i64, month: u32, day: u32) -> u32 {
    const CUMULATIVE_DAYS: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let idx = (month.saturating_sub(1) as usize).min(11);
    let leap = if month > 2 && is_leap_year(year) { 1 } else { 0 };
    CUMULATIVE_DAYS[idx] + leap + day
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_upstream() {
        assert_eq!(PI_COLOR_VALUES.len(), PPSZ_COLOR_DESCRIPTIONS.len());
        assert_eq!(PI_POS_VALUES.len(), PPSZ_POS_DESCRIPTIONS.len());
        assert_eq!(PI_COLOR_VALUES[0], 0xf000_0000);
        assert_eq!(PI_POS_VALUES[0], -1);
        assert_eq!(
            PI_POS_VALUES[6],
            SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_LEFT
        );

        let cfg = MarqueeConfig::default();
        assert_eq!(cfg.marquee, "VLC");
        assert_eq!(cfg.position, -1);
        assert_eq!(cfg.opacity, 255);
        assert_eq!(cfg.color, 0x00FF_FFFF);
        assert_eq!(cfg.refresh_ms, 1000);
        assert_eq!(cfg.timeout_ms, 0);
    }

    #[test]
    fn filter_refresh_dedup_and_positioning() {
        let mut vars = HashMap::new();
        vars.insert("marq-marquee".into(), VlcValue::String("Hello".into()));
        vars.insert("marq-x".into(), VlcValue::Int(12));
        vars.insert("marq-y".into(), VlcValue::Int(34));
        vars.insert("marq-position".into(), VlcValue::Int(-1));
        vars.insert("marq-refresh".into(), VlcValue::Int(500));
        vars.insert("marq-timeout".into(), VlcValue::Int(200));

        let filter = MarqueeFilter::create_from_options(&vars).expect("create filter");

        // Before refresh period elapses (`0 + 500ms > 100ms`), no subpicture is emitted.
        assert!(filter.filter_at_unix_secs(vlc_tick_from_ms(100), 0).is_none());

        // At 500ms, subpicture is emitted with absolute top-left alignment.
        let spu = filter
            .filter_at_unix_secs(vlc_tick_from_ms(500), 0)
            .expect("first subpicture");
        assert_eq!(spu.i_start, vlc_tick_from_ms(500));
        assert_eq!(spu.i_stop, vlc_tick_from_ms(700));
        assert!(spu.b_ephemer);
        assert_eq!(spu.regions.len(), 1);
        let reg = &spu.regions[0];
        assert!(reg.b_absolute);
        assert!(!reg.b_in_window);
        assert_eq!(reg.i_align, SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP);
        assert_eq!(reg.i_x, 12);
        assert_eq!(reg.i_y, 34);
        assert_eq!(reg.sar_num, 1);
        assert_eq!(reg.sar_den, 1);
        assert_eq!(reg.p_text.as_ref().unwrap().text, "Hello");

        // Same text after refresh interval -> suppressed until text changes.
        assert!(filter.filter_at_unix_secs(vlc_tick_from_ms(1200), 1).is_none());

        // Callback changes position & text -> forces immediate update at next refresh.
        filter
            .var_callback(
                "marq-position",
                &VlcValue::Int((SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT) as i64),
            )
            .expect("pos callback");
        let spu2 = filter
            .filter_at_unix_secs(vlc_tick_from_ms(1200), 1)
            .expect("forced subpicture");
        let reg2 = &spu2.regions[0];
        assert!(!reg2.b_absolute);
        assert_eq!(reg2.i_align, SUBPICTURE_ALIGN_BOTTOM | SUBPICTURE_ALIGN_RIGHT);
    }

    #[test]
    fn strftime_formats_utc_timestamps() {
        assert_eq!(vlc_strftime("%Y-%m-%d %H:%M:%S", 0), "1970-01-01 00:00:00");
        assert_eq!(
            vlc_strftime("%a %b %d %T %Y %%", 1_700_000_000),
            "Tue Nov 14 22:13:20 2023 %"
        );
    }

    #[test]
    fn read_file_strips_trailing_newline() {
        let mut path = std::env::temp_dir();
        path.push(format!("vlc_rust_marq_c_test_{}.txt", std::process::id()));
        std::fs::write(&path, "Live Stream\nSecond Line\n").expect("write temp marquee file");

        let line = marquee_read_file(path.to_str().unwrap()).expect("read first line");
        assert_eq!(line, "Live Stream");

        let _ = std::fs::remove_file(&path);
    }
}
