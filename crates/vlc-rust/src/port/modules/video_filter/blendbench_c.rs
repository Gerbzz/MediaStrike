//! Pure-Rust port of `videolan/vlc` `modules/video_filter/blendbench.c`.
//!
//! Copyright (C) 2007 VLC authors and VideoLAN
//! Original author: Søren Bøg <avacore@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;
use std::time::Instant;

use crate::prelude::*;

/// Configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "blendbench-";

pub const MODULE_DESCRIPTION: &str = "Blending benchmark filter";
pub const MODULE_SHORTNAME: &str = "Blendbench";

pub const LOOPS_TEXT: &str = "Number of time to blend";
pub const LOOPS_LONGTEXT: &str = "The number of time the blend will be performed";

pub const ALPHA_TEXT: &str = "Alpha of the blended image";
pub const ALPHA_LONGTEXT: &str = "Alpha with which the blend image is blended";

pub const BASE_IMAGE_TEXT: &str = "Image to be blended onto";
pub const BASE_IMAGE_LONGTEXT: &str = "The image which will be used to blend onto";

pub const BASE_CHROMA_TEXT: &str = "Chroma for the base image";
pub const BASE_CHROMA_LONGTEXT: &str = "Chroma which the base image will be loaded in";

pub const BLEND_IMAGE_TEXT: &str = "Image which will be blended";
pub const BLEND_IMAGE_LONGTEXT: &str = "The image blended onto the base image";

pub const BLEND_CHROMA_TEXT: &str = "Chroma for the blend image";
pub const BLEND_CHROMA_LONGTEXT: &str = "Chroma which the blend image will be loaded in";

pub const DEFAULT_LOOPS: i32 = 1000;
pub const DEFAULT_ALPHA: i32 = 128;
pub const ALPHA_MIN: i32 = 0;
pub const ALPHA_MAX: i32 = 255;
pub const DEFAULT_BASE_CHROMA: &str = "I420";
pub const DEFAULT_BLEND_CHROMA: &str = "YUVA";

/// Supported filter option keys (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &[
    "loops",
    "alpha",
    "base-image",
    "base-chroma",
    "blend-image",
    "blend-chroma",
];

/// Primary luminance / first plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;

/// Single plane descriptor and pixel buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub visible_pitch: i32,
    pub visible_lines: i32,
    pub pitch: usize,
    pub lines: usize,
    pub pixels: Vec<u8>,
}

impl PicturePlane {
    /// Creates a zero-filled plane with the given dimensions.
    pub fn new(visible_pitch: i32, visible_lines: i32) -> Self {
        let vp = visible_pitch.max(0) as usize;
        let vl = visible_lines.max(0) as usize;
        Self {
            visible_pitch,
            visible_lines,
            pitch: vp,
            lines: vl,
            pixels: vec![0u8; vp.saturating_mul(vl)],
        }
    }
}

/// Video format subset used by `blendbench` (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Init(&fmt_out, i_chroma)`.
    pub const fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
        }
    }
}

/// Picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    /// Allocates a single-plane picture initialized to `fill` byte value.
    pub fn new_single_plane(chroma: VlcFourcc, width: u32, height: u32, fill: u8) -> Self {
        let mut fmt = VideoFormat::init(chroma);
        fmt.width = width;
        fmt.height = height;
        fmt.visible_width = width;
        fmt.visible_height = height;

        let mut plane = PicturePlane::new(width as i32, height as i32);
        plane.pixels.fill(fill);

        Self {
            format: fmt,
            planes: vec![plane],
        }
    }

    /// Returns the `Y_PLANE` if present.
    pub fn y_plane(&self) -> Option<&PicturePlane> {
        self.planes.get(Y_PLANE)
    }
}

/// Parsed configuration for `blendbench`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlendbenchConfig {
    pub loops: i32,
    pub alpha: i32,
    pub base_image: Option<String>,
    pub base_chroma: String,
    pub blend_image: Option<String>,
    pub blend_chroma: String,
}

impl Default for BlendbenchConfig {
    fn default() -> Self {
        Self {
            loops: DEFAULT_LOOPS,
            alpha: DEFAULT_ALPHA,
            base_image: None,
            base_chroma: DEFAULT_BASE_CHROMA.to_string(),
            blend_image: None,
            blend_chroma: DEFAULT_BLEND_CHROMA.to_string(),
        }
    }
}

impl BlendbenchConfig {
    /// Parses configuration values from a VLC-style option map (`config_ChainParse` equivalent).
    /// Keys may appear with or without `CFG_PREFIX` (`"blendbench-"`).
    pub fn from_options(options: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();

        if let Some(val) = lookup_option(options, "loops") {
            match val {
                VlcValue::Int(v) => cfg.loops = (*v).clamp(0, i32::MAX as i64) as i32,
                _ => return Err(VlcError::BadVar),
            }
        }

        if let Some(val) = lookup_option(options, "alpha") {
            match val {
                VlcValue::Int(v) => cfg.alpha = (*v).clamp(ALPHA_MIN as i64, ALPHA_MAX as i64) as i32,
                _ => return Err(VlcError::BadVar),
            }
        }

        if let Some(val) = lookup_option(options, "base-image") {
            match val {
                VlcValue::String(s) if !s.is_empty() => cfg.base_image = Some(s.clone()),
                VlcValue::String(_) | VlcValue::Void => cfg.base_image = None,
                _ => return Err(VlcError::BadVar),
            }
        }

        if let Some(val) = lookup_option(options, "base-chroma") {
            match val {
                VlcValue::String(s) => cfg.base_chroma = s.clone(),
                _ => return Err(VlcError::BadVar),
            }
        }

        if let Some(val) = lookup_option(options, "blend-image") {
            match val {
                VlcValue::String(s) if !s.is_empty() => cfg.blend_image = Some(s.clone()),
                VlcValue::String(_) | VlcValue::Void => cfg.blend_image = None,
                _ => return Err(VlcError::BadVar),
            }
        }

        if let Some(val) = lookup_option(options, "blend-chroma") {
            match val {
                VlcValue::String(s) => cfg.blend_chroma = s.clone(),
                _ => return Err(VlcError::BadVar),
            }
        }

        Ok(cfg)
    }
}

fn lookup_option<'a>(options: &'a HashMap<String, VlcValue>, name: &str) -> Option<&'a VlcValue> {
    let prefixed = format!("{CFG_PREFIX}{name}");
    options.get(&prefixed).or_else(|| options.get(name))
}

/// Converts a 4-character chroma string into a `VlcFourcc`.
/// Mirrors `!psz_temp || strlen(psz_temp) != 4 ? 0 : VLC_FOURCC(psz_temp[0], ...)`.
pub fn parse_fourcc(chroma: Option<&str>) -> VlcFourcc {
    match chroma {
        Some(s) => {
            let bytes = s.as_bytes();
            if bytes.len() == 4 {
                VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
            } else {
                VlcFourcc(0)
            }
        }
        None => VlcFourcc(0),
    }
}

/// Abstraction over VLC's `image_HandlerCreate` / `image_ReadUrl`.
pub trait ImageLoader {
    fn load_image(&mut self, fmt_out: &VideoFormat, url: Option<&str>) -> VlcResult<Picture>;
}

/// Abstraction over VLC's `"video blending"` sub-filter (`filter_Blend`).
pub trait VideoBlender {
    fn blend(
        &mut self,
        dst: &mut Picture,
        x_offset: i32,
        y_offset: i32,
        src: &Picture,
        alpha: i32,
    ) -> VlcResult<()>;
}

/// Pure-Rust reference alpha blender operating on overlapping plane regions.
#[derive(Debug, Default, Clone, Copy)]
pub struct AlphaBlender;

impl VideoBlender for AlphaBlender {
    fn blend(
        &mut self,
        dst: &mut Picture,
        x_offset: i32,
        y_offset: i32,
        src: &Picture,
        alpha: i32,
    ) -> VlcResult<()> {
        let alpha = alpha.clamp(ALPHA_MIN, ALPHA_MAX) as u16;
        let inv_alpha = 255u16 - alpha;

        let plane_count = dst.planes.len().min(src.planes.len());
        for p_idx in 0..plane_count {
            let dst_plane = &mut dst.planes[p_idx];
            let src_plane = &src.planes[p_idx];

            let start_x = x_offset.max(0) as usize;
            let start_y = y_offset.max(0) as usize;
            let dst_w = dst_plane.visible_pitch.max(0) as usize;
            let dst_h = dst_plane.visible_lines.max(0) as usize;
            let src_w = src_plane.visible_pitch.max(0) as usize;
            let src_h = src_plane.visible_lines.max(0) as usize;

            if start_x >= dst_w || start_y >= dst_h {
                continue;
            }

            let copy_w = src_w.min(dst_w - start_x);
            let copy_h = src_h.min(dst_h - start_y);

            for y in 0..copy_h {
                let dst_row = (start_y + y) * dst_plane.pitch;
                let src_row = y * src_plane.pitch;
                if dst_row + start_x + copy_w > dst_plane.pixels.len()
                    || src_row + copy_w > src_plane.pixels.len()
                {
                    return Err(VlcError::InvalidArg(
                        "plane buffer smaller than visible dimensions".to_string(),
                    ));
                }
                for x in 0..copy_w {
                    let d = dst_plane.pixels[dst_row + start_x + x] as u16;
                    let s = src_plane.pixels[src_row + x] as u16;
                    let blended = (s * alpha + d * inv_alpha + 127) / 255;
                    dst_plane.pixels[dst_row + start_x + x] = blended as u8;
                }
            }
        }

        Ok(())
    }
}

/// Benchmark metrics produced by `Filter`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BenchmarkStats {
    pub loops: i32,
    pub elapsed: VlcTick,
    pub elapsed_secs: f64,
    pub images_per_sec: f64,
    pub pixels_per_sec: f64,
}

/// Computes benchmark statistics from loop count, elapsed `VlcTick`, and blend Y-plane dimensions.
pub fn compute_benchmark_stats(
    loops: i32,
    elapsed: VlcTick,
    visible_pitch: i32,
    visible_lines: i32,
) -> BenchmarkStats {
    let elapsed_secs = elapsed as f64 / CLOCK_FREQ as f64;
    if elapsed <= 0 || loops <= 0 {
        return BenchmarkStats {
            loops,
            elapsed,
            elapsed_secs,
            images_per_sec: 0.0,
            pixels_per_sec: 0.0,
        };
    }

    let images_per_sec = (loops as f64) / (elapsed as f64) * (CLOCK_FREQ as f64);
    let pixels_per_image = (visible_pitch.max(0) as f64) * (visible_lines.max(0) as f64);
    let pixels_per_sec = images_per_sec * pixels_per_image;

    BenchmarkStats {
        loops,
        elapsed,
        elapsed_secs,
        images_per_sec,
        pixels_per_sec,
    }
}

/// Port of `blendbench_LoadImage`.
pub fn blendbench_load_image(
    loader: &mut dyn ImageLoader,
    chroma: VlcFourcc,
    file: Option<&str>,
    name: &str,
    logs: &mut Vec<String>,
) -> VlcResult<Picture> {
    let fmt_out = VideoFormat::init(chroma);
    let pic = match loader.load_image(&fmt_out, file) {
        Ok(p) => p,
        Err(err) => {
            logs.push(format!("Unable to load {name} image: {err}"));
            return Err(VlcError::Generic(format!("Unable to load {name} image")));
        }
    };

    let (vp, vl) = pic
        .y_plane()
        .map(|y| (y.visible_pitch, y.visible_lines))
        .unwrap_or((0, 0));
    logs.push(format!("{name} image has dim {vp} x {vl} (Y plane)"));
    Ok(pic)
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct BlendbenchSys {
    pub done: bool,
    pub loops: i32,
    pub alpha: i32,
    pub base_image: Picture,
    pub blend_image: Picture,
    pub base_chroma: VlcFourcc,
    pub blend_chroma: VlcFourcc,
    pub last_stats: Option<BenchmarkStats>,
    pub logs: Vec<String>,
}

/// Blending benchmark video filter (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone)]
pub struct BlendbenchFilter {
    pub sys: BlendbenchSys,
}

impl BlendbenchFilter {
    /// Port of `Create( filter_t * )`.
    pub fn create(config: &BlendbenchConfig, loader: &mut dyn ImageLoader) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let loops = config.loops.max(0);
        let alpha = config.alpha.clamp(ALPHA_MIN, ALPHA_MAX);

        let base_chroma = parse_fourcc(Some(config.base_chroma.as_str()));
        let base_image = blendbench_load_image(
            loader,
            base_chroma,
            config.base_image.as_deref(),
            "Base",
            &mut logs,
        )?;

        let blend_chroma = parse_fourcc(Some(config.blend_chroma.as_str()));
        let blend_image = blendbench_load_image(
            loader,
            blend_chroma,
            config.blend_image.as_deref(),
            "Blend",
            &mut logs,
        )?;

        Ok(Self {
            sys: BlendbenchSys {
                done: false,
                loops,
                alpha,
                base_image,
                blend_image,
                base_chroma,
                blend_chroma,
                last_stats: None,
                logs,
            },
        })
    }

    /// Port of `Filter( filter_t *, picture_t * )`.
    /// Runs the blending benchmark once (`!b_done`), records timing statistics, and
    /// passes through `pic` unmodified.
    pub fn filter(&mut self, pic: Picture, blender: &mut dyn VideoBlender) -> VlcResult<Picture> {
        if self.sys.done {
            return Ok(pic);
        }

        let start = Instant::now();
        for _ in 0..self.sys.loops {
            blender.blend(
                &mut self.sys.base_image,
                0,
                0,
                &self.sys.blend_image,
                self.sys.alpha,
            )?;
        }
        let elapsed_us = start.elapsed().as_micros();
        let elapsed_ticks: VlcTick = elapsed_us.min(i64::MAX as u128) as VlcTick;

        let (vp, vl) = self
            .sys
            .blend_image
            .y_plane()
            .map(|y| (y.visible_pitch, y.visible_lines))
            .unwrap_or((0, 0));

        let stats = compute_benchmark_stats(self.sys.loops, elapsed_ticks, vp, vl);
        self.sys.logs.push(format!(
            "Blended {} images in {:.6} sec",
            stats.loops, stats.elapsed_secs
        ));
        self.sys.logs.push(format!(
            "Speed is: {:.6} images/second, {:.6} pixels/second",
            stats.images_per_sec, stats.pixels_per_sec
        ));
        self.sys.last_stats = Some(stats);
        self.sys.done = true;

        Ok(pic)
    }

    /// Port of `Destroy( filter_t * )`.
    pub fn destroy(self) {
        // Base and blend pictures are dropped automatically in pure Rust.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockLoader {
        fail_on: Option<&'static str>,
    }

    impl ImageLoader for MockLoader {
        fn load_image(&mut self, fmt_out: &VideoFormat, url: Option<&str>) -> VlcResult<Picture> {
            let path = url.ok_or_else(|| VlcError::InvalidArg("missing image url".to_string()))?;
            if self
                .fail_on
                .is_some_and(|fail_key| path.contains(fail_key))
            {
                return Err(VlcError::NotFound(path.to_string()));
            }
            let fill = if path.contains("base") { 20 } else { 200 };
            Ok(Picture::new_single_plane(fmt_out.chroma, 8, 4, fill))
        }
    }

    #[test]
    fn fourcc_and_config_parsing() {
        assert_eq!(parse_fourcc(Some("I420")), VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(parse_fourcc(Some("YUVA")), VlcFourcc::from_bytes(*b"YUVA"));
        assert_eq!(parse_fourcc(Some("BAD")), VlcFourcc(0));
        assert_eq!(parse_fourcc(None), VlcFourcc(0));

        let mut opts = HashMap::new();
        opts.insert("blendbench-loops".to_string(), VlcValue::Int(25));
        opts.insert("blendbench-alpha".to_string(), VlcValue::Int(300));
        opts.insert(
            "blendbench-base-image".to_string(),
            VlcValue::String("base.png".to_string()),
        );
        opts.insert(
            "blend-image".to_string(),
            VlcValue::String("blend.png".to_string()),
        );

        let cfg = BlendbenchConfig::from_options(&opts).expect("valid config");
        assert_eq!(cfg.loops, 25);
        assert_eq!(cfg.alpha, 255);
        assert_eq!(cfg.base_image.as_deref(), Some("base.png"));
        assert_eq!(cfg.blend_image.as_deref(), Some("blend.png"));
        assert_eq!(cfg.base_chroma, "I420");
        assert_eq!(cfg.blend_chroma, "YUVA");
    }

    #[test]
    fn create_load_failure_and_success() {
        let cfg = BlendbenchConfig {
            base_image: Some("base.png".to_string()),
            blend_image: Some("missing_blend.png".to_string()),
            ..Default::default()
        };
        let mut failing_loader = MockLoader {
            fail_on: Some("missing"),
        };
        let err = BlendbenchFilter::create(&cfg, &mut failing_loader).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut ok_loader = MockLoader { fail_on: None };
        let filter = BlendbenchFilter::create(&cfg, &mut ok_loader).expect("filter created");
        assert!(!filter.sys.done);
        assert_eq!(filter.sys.base_chroma, VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(filter.sys.blend_chroma, VlcFourcc::from_bytes(*b"YUVA"));
        assert_eq!(filter.sys.logs.len(), 2);
        filter.destroy();
    }

    #[test]
    fn filter_runs_once_and_blends_deterministically() {
        let cfg = BlendbenchConfig {
            loops: 10,
            alpha: 128,
            base_image: Some("base.png".to_string()),
            blend_image: Some("blend.png".to_string()),
            ..Default::default()
        };
        let mut loader = MockLoader { fail_on: None };
        let mut filter = BlendbenchFilter::create(&cfg, &mut loader).expect("create");
        let mut blender = AlphaBlender;

        let input_pic = Picture::new_single_plane(VlcFourcc::from_bytes(*b"I420"), 4, 4, 99);
        let out_pic = filter
            .filter(input_pic.clone(), &mut blender)
            .expect("first filter pass");
        assert_eq!(out_pic, input_pic);
        assert!(filter.sys.done);
        assert!(filter.sys.last_stats.is_some());
        // Base started at 20 and blended toward 200 over 10 loops; pixels must approach 200.
        let y_val = filter.sys.base_image.y_plane().unwrap().pixels[0];
        assert!(y_val > 190);

        let log_count = filter.sys.logs.len();
        let second_pic = Picture::new_single_plane(VlcFourcc::from_bytes(*b"I420"), 4, 4, 77);
        let out_second = filter
            .filter(second_pic.clone(), &mut blender)
            .expect("second pass is no-op");
        assert_eq!(out_second, second_pic);
        assert_eq!(filter.sys.logs.len(), log_count);
    }

    #[test]
    fn benchmark_stats_calculation() {
        let stats = compute_benchmark_stats(1000, CLOCK_FREQ * 2, 1920, 1080);
        assert!((stats.elapsed_secs - 2.0).abs() < 1e-9);
        assert!((stats.images_per_sec - 500.0).abs() < 1e-9);
        assert!((stats.pixels_per_sec - (500.0 * 1920.0 * 1080.0)).abs() < 1e-3);

        let zero = compute_benchmark_stats(100, 0, 100, 100);
        assert_eq!(zero.images_per_sec, 0.0);
        assert_eq!(zero.pixels_per_sec, 0.0);
    }
}
