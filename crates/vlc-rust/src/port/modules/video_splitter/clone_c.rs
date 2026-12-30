//! Pure-Rust port of `videolan/vlc` `modules/video_splitter/clone.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_splitter/clone.c`
//! - Copyright (C) 2002-2009 VLC authors and VideoLAN
//! - Author: Samuel Hocevar <sam@zoy.org>
//! - License: LGPL-2.1-or-later
//!
//! Duplicates an incoming video picture to multiple video output windows
//! and/or explicitly configured video output modules.

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration prefix used by the clone video splitter (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "clone-";

/// Separator character between module names in `clone-vout-list` (`VOUTSEPARATOR`).
pub const VOUT_SEPARATOR: char = ':';

/// Default number of cloned video outputs when `clone-count` is not overridden.
pub const DEFAULT_CLONE_COUNT: i32 = 2;

/// Module descriptor metadata constants mirroring `vlc_module_begin ()` in `clone.c`.
pub const MODULE_SHORTNAME: &str = "Clone";
pub const MODULE_DESCRIPTION: &str = "Clone video filter";
pub const MODULE_CAPABILITY: &str = "video splitter";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "clone";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_SPLITTER";

pub const COUNT_TEXT: &str = "Number of clones";
pub const COUNT_LONGTEXT: &str = "Number of video windows in which to clone the video.";

pub const VOUTLIST_TEXT: &str = "Video output modules";
pub const VOUTLIST_LONGTEXT: &str =
    "You can use specific video output modules for the clones. Use a comma-separated list of modules.";

pub const CLONE_HELP: &str =
    "Duplicate your video to multiple windows and/or video output modules";

/// Option names parsed by `config_ChainParse` (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 2] = ["count", "vout-list"];

/// Minimal video format descriptor mirroring `video_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
    pub orientation: u32,
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with default SAR (1:1) and visible dimensions
    /// matching the full coded dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
            orientation: 0,
        }
    }

    /// Deep-copies `src` into `self` (`video_format_Copy`).
    pub fn copy_from(&mut self, src: &Self) {
        *self = src.clone();
    }

    /// Releases/resets format resources (`video_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Minimal video picture buffer mirroring `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub pts: VlcTick,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub force: bool,
}

impl Picture {
    /// Allocates a picture with the given `format` and plane byte buffers.
    pub fn new(format: VideoFormat, planes: Vec<Vec<u8>>) -> Self {
        Self {
            format,
            planes,
            pts: VLC_TICK_INVALID,
            progressive: false,
            top_field_first: false,
            nb_fields: 2,
            force: false,
        }
    }

    /// Allocates a blank destination picture matching `format` and `plane_sizes`
    /// (analogous to `video_splitter_NewPicture` per-output allocation).
    pub fn new_for_format(format: &VideoFormat, plane_sizes: &[usize]) -> Self {
        let planes = plane_sizes.iter().map(|&sz| vec![0u8; sz]).collect();
        Self::new(format.clone(), planes)
    }

    /// Copies pixels and picture properties from `src` (`picture_Copy`).
    pub fn copy_from(&mut self, src: &Self) {
        self.format.copy_from(&src.format);
        self.planes = src.planes.clone();
        self.pts = src.pts;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
        self.force = src.force;
    }
}

/// Single output configuration of a video splitter (`video_splitter_output_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoSplitterOutput {
    pub fmt: VideoFormat,
    pub module: Option<String>,
}

/// Parsed configuration options for the clone video splitter.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CloneConfig {
    /// `clone-count` integer option (default `2`).
    pub count: i32,
    /// `clone-vout-list` string option (`:`-separated module names).
    pub vout_list: Option<String>,
}

impl Default for CloneConfig {
    fn default() -> Self {
        Self {
            count: DEFAULT_CLONE_COUNT,
            vout_list: None,
        }
    }
}

impl CloneConfig {
    /// Parses `clone-count` / `clone-vout-list` (or unprefixed `count` / `vout-list`
    /// from a filter option map) matching `config_ChainParse` with `CFG_PREFIX`.
    pub fn from_options(options: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        for opt in FILTER_OPTIONS {
            let prefixed = format!("{CFG_PREFIX}{opt}");
            let value = options.get(&prefixed).or_else(|| options.get(opt));
            match (opt, value) {
                ("count", Some(VlcValue::Int(n))) => {
                    cfg.count = (*n).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                }
                ("vout-list", Some(VlcValue::String(s))) => {
                    if s.is_empty() {
                        cfg.vout_list = None;
                    } else {
                        cfg.vout_list = Some(s.clone());
                    }
                }
                _ => {}
            }
        }

        cfg
    }
}

/// Tokenizes a non-empty `clone-vout-list` string on `VOUT_SEPARATOR` (`':'`),
/// matching the exact C loop in `Open()` (`clone.c`).
pub fn parse_vout_list(vout_list: &str) -> Vec<Option<String>> {
    let count = 1 + vout_list
        .bytes()
        .filter(|&b| b == VOUT_SEPARATOR as u8)
        .count();
    let mut modules = vec![None; count];

    let mut rest = Some(vout_list);
    let mut idx = 0;
    while let Some(tmp) = rest {
        if tmp.is_empty() {
            break;
        }
        if let Some(pos) = tmp.find(VOUT_SEPARATOR) {
            modules[idx] = Some(tmp[..pos].to_string());
            rest = Some(&tmp[pos + 1..]);
        } else {
            modules[idx] = Some(tmp.to_string());
            rest = None;
        }
        idx += 1;
    }

    modules
}

/// Clone video splitter state (`video_splitter_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CloneSplitter {
    pub fmt: VideoFormat,
    pub outputs: Vec<VideoSplitterOutput>,
    /// Mirrors `p_splitter->mouse = NULL` (no mouse coordinate remapping).
    pub has_mouse_handler: bool,
}

impl CloneSplitter {
    /// Allocates and initializes a Clone splitter module (`Open` in `clone.c`).
    pub fn open(fmt: VideoFormat, config: &CloneConfig) -> VlcResult<Self> {
        let non_empty_list = config.vout_list.as_deref().filter(|s| !s.is_empty());

        let mut outputs = if let Some(list) = non_empty_list {
            parse_vout_list(list)
                .into_iter()
                .map(|module| VideoSplitterOutput {
                    fmt: VideoFormat::default(),
                    module,
                })
                .collect::<Vec<_>>()
        } else {
            let count = if config.count <= 0 { 1 } else { config.count } as usize;
            vec![
                VideoSplitterOutput {
                    fmt: VideoFormat::default(),
                    module: None,
                };
                count
            ]
        };

        for cfg in &mut outputs {
            cfg.fmt.copy_from(&fmt);
        }

        Ok(Self {
            fmt,
            outputs,
            has_mouse_handler: false,
        })
    }

    /// Number of configured clone outputs (`i_output`).
    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    /// Duplicates `src` into newly allocated output pictures (`Filter` in `clone.c`),
    /// releasing/consuming `src`.
    pub fn filter(&self, src: Picture) -> VlcResult<Vec<Picture>> {
        let plane_sizes: Vec<usize> = src.planes.iter().map(Vec::len).collect();
        let mut dst = Vec::with_capacity(self.outputs.len());
        for out in &self.outputs {
            dst.push(Picture::new_for_format(&out.fmt, &plane_sizes));
        }

        self.filter_into(&mut dst, src)?;
        Ok(dst)
    }

    /// Copies `src` into preallocated `dst` slice (length must be `>= output_count()`),
    /// consuming `src` on both success and error (`Filter` in `clone.c`).
    pub fn filter_into(&self, dst: &mut [Picture], src: Picture) -> VlcResult<()> {
        if dst.len() < self.outputs.len() {
            drop(src);
            return Err(VlcError::Generic(format!(
                "clone splitter requires {} destination pictures, got {}",
                self.outputs.len(),
                dst.len()
            )));
        }

        for item in dst.iter_mut().take(self.outputs.len()) {
            item.copy_from(&src);
        }

        drop(src);
        Ok(())
    }

    /// Closes the clone video splitter and cleans each output (`Close` in `clone.c`).
    pub fn close(mut self) {
        for cfg in &mut self.outputs {
            cfg.module.take();
            cfg.fmt.clean();
        }
        self.outputs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_format() -> VideoFormat {
        VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1280, 720)
    }

    #[test]
    fn open_defaults_and_non_positive_count_clamp() {
        let fmt = sample_format();
        let splitter = CloneSplitter::open(fmt.clone(), &CloneConfig::default()).unwrap();
        assert_eq!(splitter.output_count(), 2);
        assert!(!splitter.has_mouse_handler);
        for out in &splitter.outputs {
            assert_eq!(out.module, None);
            assert_eq!(out.fmt, fmt);
        }

        let clamped = CloneSplitter::open(
            fmt.clone(),
            &CloneConfig {
                count: 0,
                vout_list: None,
            },
        )
        .unwrap();
        assert_eq!(clamped.output_count(), 1);
        assert_eq!(clamped.outputs[0].fmt, fmt);

        let negative = CloneSplitter::open(
            fmt,
            &CloneConfig {
                count: -5,
                vout_list: None,
            },
        )
        .unwrap();
        assert_eq!(negative.output_count(), 1);
    }

    #[test]
    fn open_parses_vout_list_matching_c_tokenizer() {
        let fmt = sample_format();
        let cfg = CloneConfig {
            count: 99,
            vout_list: Some("gl:xcb_x11:dummy".to_string()),
        };
        let splitter = CloneSplitter::open(fmt, &cfg).unwrap();
        assert_eq!(splitter.output_count(), 3);
        assert_eq!(splitter.outputs[0].module.as_deref(), Some("gl"));
        assert_eq!(splitter.outputs[1].module.as_deref(), Some("xcb_x11"));
        assert_eq!(splitter.outputs[2].module.as_deref(), Some("dummy"));

        // Trailing separator leaves last slot as None (matching C calloc + *psz_tmp check).
        let trailing = parse_vout_list("gl:x11:");
        assert_eq!(
            trailing,
            vec![Some("gl".to_string()), Some("x11".to_string()), None]
        );
    }

    #[test]
    fn filter_clones_picture_to_all_outputs_and_validates_dst_len() {
        let fmt = sample_format();
        let splitter = CloneSplitter::open(
            fmt.clone(),
            &CloneConfig {
                count: 3,
                vout_list: None,
            },
        )
        .unwrap();

        let mut src = Picture::new(fmt, vec![vec![1, 2, 3, 4], vec![5, 6]]);
        src.pts = vlc_tick_from_ms(42);
        src.progressive = true;

        let cloned = splitter.filter(src.clone()).unwrap();
        assert_eq!(cloned.len(), 3);
        for pic in &cloned {
            assert_eq!(pic, &src);
        }

        let mut too_short = vec![Picture::new_for_format(&splitter.fmt, &[4, 2]); 2];
        let err = splitter.filter_into(&mut too_short, src).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn config_from_options_and_close() {
        let mut opts = HashMap::new();
        opts.insert("clone-count".to_string(), VlcValue::Int(4));
        opts.insert("clone-vout-list".to_string(), VlcValue::String(String::new()));

        let cfg = CloneConfig::from_options(&opts);
        assert_eq!(cfg.count, 4);
        assert_eq!(cfg.vout_list, None);

        let splitter = CloneSplitter::open(sample_format(), &cfg).unwrap();
        assert_eq!(splitter.output_count(), 4);
        splitter.close();
    }
}
