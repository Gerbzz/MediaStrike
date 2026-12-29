//! Pure-Rust port of `videolan/vlc` `modules/video_filter/fps.c`.
//!
//! FPS conversion video filter (`fps`).
//!
//! Upstream provenance:
//! - File: `modules/video_filter/fps.c`
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Author: Ilkka Ollakka <ileoo at videolan dot org>
//! - License: GNU Lesser General Public License as published by the Free
//!   Software Foundation; either version 2.1 of the License, or (at your option)
//!   any later version.

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "fps-";

/// Option label for target frame rate (`FPS_TEXT`).
pub const FPS_TEXT: &str = "Frame rate";

/// Module shortcut (`add_shortcut("fps")`).
pub const FILTER_SHORTCUT: &str = "fps";

/// Module description (`set_description`).
pub const FILTER_DESCRIPTION: &str = "FPS conversion video filter";

/// Module short name (`set_shortname`).
pub const FILTER_SHORTNAME: &str = "FPS Converter";

/// Full option variable name (`CFG_PREFIX "fps"`).
pub const FPS_OPTION_NAME: &str = "fps-fps";

/// Accepted filter chain option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["fps"];

/// Opaque video context handle mirrored from `vlc_video_context`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoContext {
    pub id: u64,
    pub device_type: String,
}

impl VideoContext {
    /// Creates a new video context handle.
    pub fn new(id: u64, device_type: impl Into<String>) -> Self {
        Self {
            id,
            device_type: device_type.into(),
        }
    }
}

/// Video elementary stream format description (`video_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar: VlcRational,
    pub palette: Option<Vec<[u8; 4]>>,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            sar: VlcRational::new(1, 1),
            palette: None,
        }
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the specified chroma (`video_format_Init`).
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            ..Self::default()
        }
    }

    /// Checks whether two video formats share the same chroma (`video_format_IsSameChroma`).
    pub const fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma.0 == other.chroma.0
    }

    /// Returns the frame rate as a `VlcRational`.
    pub const fn frame_rate_rational(&self) -> VlcRational {
        VlcRational::new(self.frame_rate, self.frame_rate_base)
    }
}

/// Video picture buffer (`picture_t` equivalent).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
    pub frame: Option<VlcFrame>,
}

impl Picture {
    /// Creates a picture with the given format and invalid timestamp (`VLC_TICK_INVALID`).
    pub fn new_from_format(format: &VideoFormat) -> Self {
        Self {
            format: format.clone(),
            date: VLC_TICK_INVALID,
            data: Vec::new(),
            frame: None,
        }
    }

    /// Creates a picture with pixel payload and timestamp.
    pub fn with_data(format: VideoFormat, date: VlcTick, data: Vec<u8>) -> Self {
        Self {
            format,
            date,
            data,
            frame: None,
        }
    }

    /// Copies picture pixels and timing/metadata properties from `src` (`picture_Copy`).
    pub fn copy_from(&mut self, src: &Self) {
        self.date = src.date;
        self.data.clear();
        self.data.extend_from_slice(&src.data);
        self.frame = src.frame.clone();
    }
}

/// Error-free Bresenham timestamp accumulator (`date_t` from `vlc_tick.h` / `mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl Date {
    /// Initializes a `Date` with rate `num / den` and `VLC_TICK_INVALID` (`date_Init`).
    pub const fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: num,
            i_divider_den: den,
            i_remainder: 0,
        }
    }

    /// Changes the divider rate while rescaling the Bresenham remainder (`date_Change`).
    pub fn change(&mut self, num: u32, den: u32) {
        if self.i_divider_num != 0 {
            let scaled = (self.i_remainder as u64) * (num as u64) / (self.i_divider_num as u64);
            self.i_remainder = scaled as u32;
        }
        self.i_divider_num = num;
        self.i_divider_den = den;
    }

    /// Sets the exact timestamp and resets the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.i_remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Moves the timestamp forward by `count` samples using Bresenham arithmetic (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.i_divider_num == 0 {
            return self.date;
        }

        let dividend = (count as u128) * (CLOCK_FREQ as u128) * (self.i_divider_den as u128);
        let div_num = self.i_divider_num as u128;
        let quot = (dividend / div_num) as i64;
        let rem = (dividend % div_num) as u128;

        self.date = self.date.saturating_add(quot);
        let mut remainder = (self.i_remainder as u128) + rem;
        if remainder >= div_num {
            self.date = self.date.saturating_add(1);
            remainder -= div_num;
        }
        self.i_remainder = remainder as u32;
        self.date
    }

    /// Moves the timestamp backward by `count` samples using Bresenham arithmetic (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.i_divider_num == 0 {
            return self.date;
        }

        let dividend = (count as u128) * (CLOCK_FREQ as u128) * (self.i_divider_den as u128);
        let div_num = self.i_divider_num as u128;
        let quot = (dividend / div_num) as i64;
        let rem_adjust = (dividend % div_num) as u32;

        self.date = self.date.saturating_sub(quot);
        if self.i_remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.i_remainder = self.i_remainder.saturating_add(self.i_divider_num);
        }
        self.i_remainder -= rem_adjust;
        self.date
    }
}

/// Converts a sample count and sample rate to VLC ticks (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128) * (samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Computes greatest common divisor for fraction reduction.
const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Reduces an unsigned rational fraction (`vlc_ureduce` with `i_max == 0`).
pub fn ureduce(num: u64, den: u64) -> VlcResult<VlcRational> {
    if num == 0 {
        return Ok(VlcRational::new(0, if den != 0 { 1 } else { 0 }));
    }
    if den == 0 {
        return Ok(VlcRational::new(1, 0));
    }
    let g = gcd_u64(num, den);
    let r_num = u32::try_from(num / g)
        .map_err(|_| VlcError::InvalidArg("rational numerator overflow".into()))?;
    let r_den = u32::try_from(den / g)
        .map_err(|_| VlcError::InvalidArg("rational denominator overflow".into()))?;
    Ok(VlcRational::new(r_num, r_den))
}

/// Parses an unsigned rational string matching VLC's `var_InheritURational`:
/// - Integer: `"30"` -> `30/1`
/// - Fraction: `"30000/1001"` or `"30000:1001"`
/// - Decimal: `"29.97"` -> `2997/100`
pub fn parse_urational(input: &str) -> VlcResult<VlcRational> {
    let s = input.trim();
    if s.is_empty() {
        return Err(VlcError::InvalidArg("empty rational string".into()));
    }

    if let Some((lhs, rhs)) = s.split_once('/').or_else(|| s.split_once(':')) {
        if lhs.is_empty() || rhs.is_empty() || !lhs.bytes().all(|b| b.is_ascii_digit()) || !rhs.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::InvalidArg(format!("invalid rational fraction: {input:?}")));
        }
        let n: u64 = lhs
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid numerator: {lhs:?}")))?;
        let d: u64 = rhs
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid denominator: {rhs:?}")))?;
        return ureduce(n, d);
    }

    if let Some((whole, frac)) = s.split_once('.') {
        if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::InvalidArg(format!("invalid decimal rational: {input:?}")));
        }
        let mut n: u64 = whole
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid integer part: {whole:?}")))?;
        let mut d: u64 = 1;
        for b in frac.bytes() {
            let digit = (b - b'0') as u64;
            n = n
                .checked_mul(10)
                .and_then(|v| v.checked_add(digit))
                .ok_or_else(|| VlcError::InvalidArg("decimal numerator overflow".into()))?;
            d = d
                .checked_mul(10)
                .ok_or_else(|| VlcError::InvalidArg("decimal denominator overflow".into()))?;
        }
        return ureduce(n, d);
    }

    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VlcError::InvalidArg(format!("invalid rational integer: {input:?}")));
    }
    let n: u64 = s
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid integer: {s:?}")))?;
    ureduce(n, 1)
}

/// Filter configuration matching `fps-fps` option parsed by `config_ChainParse`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FpsConfig {
    pub fps: Option<String>,
}

impl FpsConfig {
    /// Creates an empty configuration (falls back to `fmt_out` frame rate).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a configuration with an explicit `fps` string.
    pub fn with_fps(fps: impl Into<String>) -> Self {
        Self {
            fps: Some(fps.into()),
        }
    }

    /// Parses options from a key-value chain (`config_ChainParse` with `CFG_PREFIX` `"fps-"`).
    pub fn from_chain(chain: &HashMap<String, VlcValue>) -> Self {
        let val = chain.get(FPS_OPTION_NAME).or_else(|| chain.get("fps"));
        let fps = match val {
            Some(VlcValue::String(s)) => Some(s.clone()),
            Some(VlcValue::Int(i)) if *i >= 0 => Some(i.to_string()),
            Some(VlcValue::Float(f)) if *f >= 0.0 && f.is_finite() => Some(f.to_string()),
            _ => None,
        };
        Self { fps }
    }
}

/// Internal filter state (`filter_sys_t` in `modules/video_filter/fps.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct FpsFilterSys {
    /// Output calculated PTS (`next_output_pts`).
    pub next_output_pts: Date,
    /// Kept source picture used to produce filter output (`p_previous_pic`).
    pub previous_pic: Option<Picture>,
    /// Output frame interval in ticks (`i_output_frame_interval`).
    pub output_frame_interval: VlcTick,
}

/// FPS conversion video filter (`filter_t` + `filter_ops` in `modules/video_filter/fps.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct FpsFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vctx_out: Option<VideoContext>,
    pub sys: FpsFilterSys,
}

impl FpsFilter {
    /// Opens and initializes the FPS conversion filter (`Open`).
    ///
    /// - Rejects chroma mismatches (`video_format_IsSameChroma`).
    /// - Preserves `fmt_in` properties in `fmt_out`, overriding frame rate from `fps-fps` if valid,
    ///   or falling back to `fmt_out`'s requested frame rate.
    /// - Rejects `fmt_out.frame_rate == 0`.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out_req: VideoFormat,
        config: &FpsConfig,
        vctx_in: Option<VideoContext>,
    ) -> VlcResult<Self> {
        if !fmt_in.is_same_chroma(&fmt_out_req) {
            return Err(VlcError::Generic(
                "FPS filter cannot change video chroma".into(),
            ));
        }

        let out_frame_rate = fmt_out_req.frame_rate;
        let out_frame_rate_base = fmt_out_req.frame_rate_base;

        let mut fmt_out = fmt_in.clone();
        match config.fps.as_deref().map(parse_urational) {
            Some(Ok(rate)) => {
                fmt_out.frame_rate = rate.num;
                fmt_out.frame_rate_base = rate.den;
            }
            _ => {
                fmt_out.frame_rate = out_frame_rate;
                fmt_out.frame_rate_base = out_frame_rate_base;
            }
        }

        if fmt_out.frame_rate == 0 {
            return Err(VlcError::Generic("Invalid output frame rate".into()));
        }

        let output_frame_interval =
            vlc_tick_from_samples(fmt_out.frame_rate_base as i64, fmt_out.frame_rate);
        let next_output_pts = Date::init(fmt_out.frame_rate, fmt_out.frame_rate_base);

        Ok(Self {
            fmt_in,
            fmt_out,
            vctx_out: vctx_in,
            sys: FpsFilterSys {
                next_output_pts,
                previous_pic: None,
                output_frame_interval,
            },
        })
    }

    /// Assigns `next_output_pts` to `pic.date` and increments the output clock (`SetOutputDate`).
    fn set_output_date(sys: &mut FpsFilterSys, pic: &mut Picture) {
        pic.date = sys.next_output_pts.get();
        sys.next_output_pts.increment(1);
    }

    /// Processes a single input picture and returns zero, one, or more output pictures (`Filter`).
    pub fn filter(&mut self, mut picture: Picture) -> Vec<Picture> {
        let src_date = picture.date;
        if src_date == VLC_TICK_INVALID {
            return Vec::new();
        }

        picture.format.frame_rate = self.fmt_out.frame_rate;
        picture.format.frame_rate_base = self.fmt_out.frame_rate_base;

        let next_pts = self.sys.next_output_pts.get();
        if next_pts == VLC_TICK_INVALID
            || src_date > next_pts.saturating_add(self.sys.output_frame_interval)
        {
            self.sys.next_output_pts.set(src_date);
            self.sys.previous_pic = Some(picture.clone());
            Self::set_output_date(&mut self.sys, &mut picture);
            return vec![picture];
        }

        if src_date < next_pts.saturating_sub(self.sys.output_frame_interval) {
            self.sys.previous_pic = Some(picture);
            return Vec::new();
        }

        let mut out = Vec::new();
        if let Some(mut prev_pic) = self.sys.previous_pic.take() {
            Self::set_output_date(&mut self.sys, &mut prev_pic);
            let template_pic = prev_pic.clone();
            out.push(prev_pic);

            while self
                .sys
                .next_output_pts
                .get()
                .saturating_add(self.sys.output_frame_interval)
                < src_date
            {
                let mut tmp = Picture::new_from_format(&self.fmt_out);
                tmp.copy_from(&template_pic);
                Self::set_output_date(&mut self.sys, &mut tmp);
                out.push(tmp);
            }
        }

        self.sys.previous_pic = Some(picture);
        out
    }

    /// Resets output PTS tracking and drops any buffered previous picture (`Flush`).
    pub fn flush(&mut self) {
        self.sys.next_output_pts =
            Date::init(self.fmt_out.frame_rate, self.fmt_out.frame_rate_base);
        self.sys.previous_pic = None;
    }

    /// Flushes the filter and releases the output video context (`Close`).
    pub fn close(mut self) {
        self.flush();
        self.vctx_out = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_bresenham_increment_decrement() {
        let mut d = Date::init(30000, 1001);
        assert_eq!(d.get(), VLC_TICK_INVALID);
        assert_eq!(d.increment(1), VLC_TICK_INVALID);

        d.set(VLC_TICK_0);
        for _ in 0..30 {
            d.increment(1);
        }
        // 30 frames at 30000/1001 fps = exactly 1_001_000 ticks (1.001 s)
        assert_eq!(d.get(), VLC_TICK_0 + 1_001_000);
        assert_eq!(d.i_remainder, 0);

        for _ in 0..30 {
            d.decrement(1);
        }
        assert_eq!(d.get(), VLC_TICK_0);
        assert_eq!(d.i_remainder, 0);
    }

    #[test]
    fn test_parse_urational_variants() {
        assert_eq!(parse_urational("30").unwrap(), VlcRational::new(30, 1));
        assert_eq!(
            parse_urational("30000/1001").unwrap(),
            VlcRational::new(30000, 1001)
        );
        assert_eq!(parse_urational("60:2").unwrap(), VlcRational::new(30, 1));
        assert_eq!(
            parse_urational("29.97").unwrap(),
            VlcRational::new(2997, 100)
        );
        assert_eq!(parse_urational("25.0").unwrap(), VlcRational::new(25, 1));
        assert_eq!(parse_urational("0").unwrap(), VlcRational::new(0, 1));

        assert!(parse_urational("").is_err());
        assert!(parse_urational("-24").is_err());
        assert!(parse_urational("30/abc").is_err());
    }

    #[test]
    fn test_open_validation_and_config_override() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let nv12 = VlcFourcc::from_bytes(*b"NV12");

        let mut fmt_in = VideoFormat::new(i420);
        fmt_in.width = 1920;
        fmt_in.height = 1080;
        fmt_in.frame_rate = 60;
        fmt_in.frame_rate_base = 1;

        let mut bad_chroma = VideoFormat::new(nv12);
        bad_chroma.frame_rate = 30;
        bad_chroma.frame_rate_base = 1;
        assert!(FpsFilter::open(fmt_in.clone(), bad_chroma, &FpsConfig::new(), None).is_err());

        let fmt_out_zero = VideoFormat::new(i420);
        assert!(FpsFilter::open(fmt_in.clone(), fmt_out_zero.clone(), &FpsConfig::new(), None).is_err());

        let mut chain = HashMap::new();
        chain.insert("fps".to_string(), VlcValue::String("24000/1001".to_string()));
        let cfg = FpsConfig::from_chain(&chain);
        let vctx = VideoContext::new(42, "d3d11");
        let filter = FpsFilter::open(fmt_in, fmt_out_zero, &cfg, Some(vctx.clone())).unwrap();
        assert_eq!(filter.fmt_out.frame_rate, 24000);
        assert_eq!(filter.fmt_out.frame_rate_base, 1001);
        assert_eq!(filter.vctx_out, Some(vctx));
        assert_eq!(
            filter.sys.output_frame_interval,
            vlc_tick_from_samples(1001, 24000)
        );
        filter.close();
    }

    #[test]
    fn test_filter_drops_invalid_and_downconverts_60_to_30() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let mut fmt_in = VideoFormat::new(i420);
        fmt_in.frame_rate = 60;
        fmt_in.frame_rate_base = 1;

        let mut fmt_out = VideoFormat::new(i420);
        fmt_out.frame_rate = 30;
        fmt_out.frame_rate_base = 1;

        let mut filter = FpsFilter::open(fmt_in.clone(), fmt_out, &FpsConfig::new(), None).unwrap();

        // Invalid date picture is dropped.
        let invalid = Picture::with_data(fmt_in.clone(), VLC_TICK_INVALID, vec![0]);
        assert!(filter.filter(invalid).is_empty());

        // 60fps input timestamps (16_667 us step) -> 30fps output (33_333 us step).
        let mut emitted_dates = Vec::new();
        for idx in 0..6i64 {
            let pts = VLC_TICK_0 + (idx * CLOCK_FREQ) / 60;
            let pic = Picture::with_data(fmt_in.clone(), pts, vec![idx as u8]);
            for out in filter.filter(pic) {
                assert_eq!(out.format.frame_rate, 30);
                assert_eq!(out.format.frame_rate_base, 1);
                emitted_dates.push(out.date);
            }
        }

        // First frame resets clock to VLC_TICK_0; subsequent frames emit at 30fps intervals,
        // dropping excess intermediate input frames.
        assert_eq!(emitted_dates[0], VLC_TICK_0);
        assert!(emitted_dates.len() < 6);
        for w in emitted_dates.windows(2) {
            let delta = w[1] - w[0];
            assert!(delta == 33_333 || delta == 33_334);
        }
    }

    #[test]
    fn test_filter_flush_and_timestamp_jump_reset() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let mut fmt_in = VideoFormat::new(i420);
        fmt_in.frame_rate = 30;
        fmt_in.frame_rate_base = 1;

        let mut filter =
            FpsFilter::open(fmt_in.clone(), fmt_in.clone(), &FpsConfig::with_fps("30"), None)
                .unwrap();

        let p0 = Picture::with_data(fmt_in.clone(), 1_000_000, vec![1]);
        let out0 = filter.filter(p0);
        assert_eq!(out0.len(), 1);
        assert_eq!(out0[0].date, 1_000_000);

        // Large forward timestamp jump triggers reset.
        let p_jump = Picture::with_data(fmt_in.clone(), 5_000_000, vec![2]);
        let out_jump = filter.filter(p_jump);
        assert_eq!(out_jump.len(), 1);
        assert_eq!(out_jump[0].date, 5_000_000);

        filter.flush();
        assert_eq!(filter.sys.next_output_pts.get(), VLC_TICK_INVALID);
        assert!(filter.sys.previous_pic.is_none());
    }
}
