//! Pure-Rust port of `videolan/vlc` `modules/video_filter/scene.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/scene.c` (scene video filter, based on `modules/video_output/image.c`)
//! - Copyright (C) 2004-2008 VLC authors and VideoLAN
//! - Authors: Jean-Paul Saman <jpsaman@videolan.org>, Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Module option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "scene-";

/// Module metadata strings matching the upstream `vlc_module_begin()` descriptor.
pub const MODULE_SHORTNAME: &str = "Scene filter";
pub const MODULE_DESCRIPTION: &str = "Scene video filter";
pub const SCENE_HELP: &str = "Send your video to picture files";

pub const FORMAT_TEXT: &str = "Image format";
pub const FORMAT_LONGTEXT: &str = "Format of the output images (png, jpeg, ...).";

pub const WIDTH_TEXT: &str = "Image width";
pub const WIDTH_LONGTEXT: &str =
    "You can enforce the image width. By default (-1) VLC will adapt to the video characteristics.";

pub const HEIGHT_TEXT: &str = "Image height";
pub const HEIGHT_LONGTEXT: &str =
    "You can enforce the image height. By default (-1) VLC will adapt to the video characteristics.";

pub const RATIO_TEXT: &str = "Recording ratio";
pub const RATIO_LONGTEXT: &str =
    "Ratio of images to record. 3 means that one image out of three is recorded.";

pub const PREFIX_TEXT: &str = "Filename prefix";
pub const PREFIX_LONGTEXT: &str =
    "Prefix of the output images filenames. Output filenames will have the \"prefixNUMBER.format\" form if replace is not true.";

pub const PATH_TEXT: &str = "Directory path prefix";
pub const PATH_LONGTEXT: &str =
    "Directory path where images files should be saved. If not set, then images will be automatically saved in users homedir.";

pub const REPLACE_TEXT: &str = "Always write to the same file";
pub const REPLACE_LONGTEXT: &str =
    "Always write to the same file instead of creating one file per image. In this case, the number is not appended to the filename.";

/// Default configuration constants from `vlc_module_begin()`.
pub const DEFAULT_FORMAT: &str = "png";
pub const DEFAULT_WIDTH: i32 = -1;
pub const DEFAULT_HEIGHT: i32 = -1;
pub const DEFAULT_PREFIX: &str = "scene";
pub const DEFAULT_REPLACE: bool = false;
pub const DEFAULT_RATIO: i32 = 50;
pub const MIN_RATIO: i32 = 1;
pub const MAX_RATIO: i32 = i32::MAX;

/// Option names parsed by `config_ChainParse` (`ppsz_vfilter_options`).
pub const VFILTER_OPTIONS: [&str; 7] = [
    "format",
    "width",
    "height",
    "ratio",
    "prefix",
    "path",
    "replace",
];

/// Video format description corresponding to the fields of VLC's `video_format_t`
/// used by `scene.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub plane_count: u8,
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::init(VlcFourcc::default())
    }
}

impl VideoFormat {
    /// Mirrors `video_format_Init(&fmt, chroma)`.
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            plane_count: 0,
            width: 0,
            height: 0,
            sar_num: 0,
            sar_den: 0,
        }
    }

    /// Convenience constructor for a planar or packed video format with explicit dimensions.
    pub fn with_dimensions(chroma: VlcFourcc, plane_count: u8, width: u32, height: u32) -> Self {
        Self {
            chroma,
            plane_count,
            width,
            height,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

/// Picture frame representation mirroring `picture_t` as used by `scene.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub date: VlcTick,
}

impl Picture {
    /// Mirrors `picture_NewFromFormat(&fmt)`.
    pub fn new_from_format(format: &VideoFormat) -> Self {
        Self {
            format: format.clone(),
            planes: vec![Vec::new(); format.plane_count as usize],
            date: VLC_TICK_INVALID,
        }
    }

    /// Mirrors `picture_Copy(dst, src)` for safe pure-Rust picture cloning.
    pub fn copy_from(&mut self, src: &Picture) {
        self.format = src.format.clone();
        self.planes = src.planes.clone();
        self.date = src.date;
    }
}

/// Snapshot holder (`scene_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scene {
    pub pic: Option<Picture>,
    pub format: VideoFormat,
}

/// Configuration for the scene filter, mirroring `scene-*` variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneConfig {
    pub format: String,
    pub width: i32,
    pub height: i32,
    pub ratio: i32,
    pub prefix: String,
    pub path: Option<String>,
    pub replace: bool,
}

impl Default for SceneConfig {
    fn default() -> Self {
        Self {
            format: DEFAULT_FORMAT.to_string(),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            ratio: DEFAULT_RATIO,
            prefix: DEFAULT_PREFIX.to_string(),
            path: None,
            replace: DEFAULT_REPLACE,
        }
    }
}

impl SceneConfig {
    /// Parses configuration overrides from a map of `scene-*` or bare option keys
    /// using `VlcValue`, mirroring `config_ChainParse` + `var_CreateGet*`.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        for key in VFILTER_OPTIONS {
            let prefixed = format!("{CFG_PREFIX}{key}");
            let val = vars.get(&prefixed).or_else(|| vars.get(key));
            let Some(val) = val else {
                continue;
            };
            match (key, val) {
                ("format", VlcValue::String(s)) => cfg.format = s.clone(),
                ("width", VlcValue::Int(v)) => cfg.width = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                ("height", VlcValue::Int(v)) => cfg.height = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                ("ratio", VlcValue::Int(v)) => cfg.ratio = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                ("prefix", VlcValue::String(s)) => cfg.prefix = s.clone(),
                ("path", VlcValue::String(s)) => {
                    cfg.path = if s.is_empty() { None } else { Some(s.clone()) };
                }
                ("replace", VlcValue::Bool(b)) => cfg.replace = *b,
                _ => {}
            }
        }
        cfg
    }
}

/// Maps an image type name or extension to its VLC FourCC (`image_Type2Fourcc`).
///
/// Returns `None` (`0` in C) when the image type is empty or unrecognized.
pub fn image_type_to_fourcc(image_type: &str) -> Option<VlcFourcc> {
    let normalized = image_type.trim().to_ascii_lowercase();
    let code: [u8; 4] = match normalized.as_str() {
        "png" => *b"png ",
        "jpeg" | "jpg" | "jpe" => *b"jpeg",
        "bmp" => *b"bmp ",
        "tiff" | "tif" => *b"tiff",
        "tga" => *b"tga ",
        "gif" => *b"gif ",
        "webp" => *b"webp",
        "pnm" => *b"pnm ",
        "ppm" => *b"ppm ",
        "pgm" => *b"pgm ",
        "pbm" => *b"pbm ",
        "pam" => *b"pam ",
        "xpm" => *b"xpm ",
        "pcx" => *b"pcx ",
        "svg" => *b"svg ",
        _ => return None,
    };
    Some(VlcFourcc::from_bytes(code))
}

/// Resolves the default snapshots directory (`config_GetUserDir(VLC_SNAPSHOTS_DIR)`).
pub fn default_snapshots_dir() -> Option<String> {
    for var in ["XDG_PICTURES_DIR", "HOME", "USERPROFILE"] {
        if let Some(val) = std::env::var_os(var) {
            let s = val.to_string_lossy().into_owned();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// Builds the target snapshot filename according to `b_replace` and `i_frames`:
/// - `replace == true`: `<path><sep><prefix>.<format>`
/// - `replace == false`: `<path><sep><prefix><frames:05>.<format>`
pub fn build_snapshot_filename(
    dir_path: &str,
    prefix: &str,
    format: &str,
    replace: bool,
    frames: i32,
) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let trimmed_dir = dir_path.trim_end_matches(['/', '\\']);
    if replace {
        format!("{trimmed_dir}{sep}{prefix}.{format}")
    } else {
        format!("{trimmed_dir}{sep}{prefix}{frames:05}.{format}")
    }
}

/// Abstraction over VLC's `image_handler_t` (`image_WriteUrl`) and atomic file rename
/// (`vlc_unlink` + `vlc_rename`) used by `SavePicture`.
pub trait SceneImageBackend {
    /// Writes `pic` (converted from `fmt_in` to `target_fourcc` / `fmt_out`) to `temp_path`.
    fn write_url(
        &mut self,
        pic: &Picture,
        fmt_in: &VideoFormat,
        target_fourcc: VlcFourcc,
        fmt_out: &VideoFormat,
        temp_path: &str,
    ) -> VlcResult<()>;

    /// Atomically promotes `temp_path` to `final_path` (unlinking pre-existing destination
    /// on Windows/OS2 before renaming, mirroring `scene.c`).
    fn rename_into_place(&mut self, temp_path: &str, final_path: &str) -> VlcResult<()>;
}

/// Filesystem-backed `SceneImageBackend` writing encoded metadata/payload to disk and
/// performing atomic `.swp` -> final path replacement.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsSceneImageBackend;

impl SceneImageBackend for FsSceneImageBackend {
    fn write_url(
        &mut self,
        pic: &Picture,
        _fmt_in: &VideoFormat,
        target_fourcc: VlcFourcc,
        fmt_out: &VideoFormat,
        temp_path: &str,
    ) -> VlcResult<()> {
        let mut out = Vec::new();
        out.extend_from_slice(&target_fourcc.to_bytes());
        out.extend_from_slice(&fmt_out.width.to_le_bytes());
        out.extend_from_slice(&fmt_out.height.to_le_bytes());
        for plane in &pic.planes {
            out.extend_from_slice(plane);
        }
        std::fs::write(temp_path, out)
            .map_err(|e| VlcError::Io(format!("could not write snapshot {temp_path}: {e}")))
    }

    fn rename_into_place(&mut self, temp_path: &str, final_path: &str) -> VlcResult<()> {
        #[cfg(target_os = "windows")]
        if std::path::Path::new(final_path).exists() {
            let _ = std::fs::remove_file(final_path);
        }
        std::fs::rename(temp_path, final_path)
            .map_err(|e| VlcError::Io(format!("could not rename snapshot {final_path}: {e}")))
    }
}

/// Private state of the scene video filter (`filter_sys_t`).
#[derive(Debug)]
pub struct SceneFilter<B: SceneImageBackend = FsSceneImageBackend> {
    pub backend: B,
    pub scene: Scene,
    pub path: String,
    pub prefix: String,
    pub format_name: String,
    pub format_fourcc: VlcFourcc,
    pub width: i32,
    pub height: i32,
    /// Save every n-th frame (`i_ratio`).
    pub ratio: i32,
    /// Processed frames count (`i_frames`).
    pub frames: i32,
    pub replace: bool,
    pub last_error: Option<String>,
}

impl<B: SceneImageBackend> SceneFilter<B> {
    /// Initializes the scene video filter (`Create`).
    ///
    /// Mirrors upstream validation:
    /// - `fmt_in.plane_count == 0` -> `Err(VlcError::Generic(...))`
    /// - unknown `format` (`image_Type2Fourcc == 0`) -> `Err(VlcError::Generic(...))`
    /// - `ratio <= 0` -> clamped to `1`
    /// - empty/unset `path` falls back to `default_snapshots_dir()`; if still `None`, fails.
    pub fn create(fmt_in: &VideoFormat, cfg: SceneConfig, backend: B) -> VlcResult<Self> {
        Self::create_with_fallback(fmt_in, cfg, backend, default_snapshots_dir())
    }

    /// Deterministic constructor variant allowing an explicit fallback snapshots directory
    /// (useful when environment variables are absent or in isolated tests).
    pub fn create_with_fallback(
        fmt_in: &VideoFormat,
        cfg: SceneConfig,
        backend: B,
        fallback_dir: Option<String>,
    ) -> VlcResult<Self> {
        if fmt_in.plane_count == 0 {
            return Err(VlcError::Generic(
                "input chroma has zero planes".to_string(),
            ));
        }

        let Some(format_fourcc) = image_type_to_fourcc(&cfg.format) else {
            return Err(VlcError::Generic(format!(
                "Could not find FOURCC for image type '{}'",
                cfg.format
            )));
        };

        let ratio = if cfg.ratio <= 0 { 1 } else { cfg.ratio };

        let resolved_path = match cfg.path {
            Some(p) if !p.is_empty() => Some(p),
            _ => fallback_dir.filter(|p| !p.is_empty()),
        };

        let Some(path) = resolved_path else {
            return Err(VlcError::Generic(
                "could not create snapshot: no directory".to_string(),
            ));
        };

        Ok(Self {
            backend,
            scene: Scene::default(),
            path,
            prefix: cfg.prefix,
            format_name: cfg.format,
            format_fourcc,
            width: cfg.width,
            height: cfg.height,
            ratio,
            frames: 0,
            replace: cfg.replace,
            last_error: None,
        })
    }

    /// Applies the scene video filter to a picture (`Filter`), passing the input picture
    /// through unchanged after running `SnapshotRatio`.
    pub fn filter(&mut self, pic: Option<Picture>) -> Option<Picture> {
        self.snapshot_ratio(pic.as_ref());
        pic
    }

    /// Evaluates frame decimation, computes adaptive output dimensions, copies the picture
    /// into `scene.pic`, and triggers `save_picture` (`SnapshotRatio`).
    pub fn snapshot_ratio(&mut self, pic: Option<&Picture>) {
        let Some(pic) = pic else {
            return;
        };

        if self.frames % self.ratio != 0 {
            self.frames = self.frames.wrapping_add(1);
            return;
        }
        self.frames = self.frames.wrapping_add(1);

        // Release previous cached scene picture before replacing.
        self.scene.pic = None;

        let src_w = pic.format.width as i64;
        let src_h = pic.format.height as i64;

        if self.width <= 0 && self.height > 0 {
            self.width = if src_h > 0 {
                ((src_w * self.height as i64) / src_h) as i32
            } else {
                0
            };
        } else if self.height <= 0 && self.width > 0 {
            self.height = if src_w > 0 {
                ((src_h * self.width as i64) / src_w) as i32
            } else {
                0
            };
        } else if self.width <= 0 && self.height <= 0 {
            self.width = src_w.clamp(0, i32::MAX as i64) as i32;
            self.height = src_h.clamp(0, i32::MAX as i64) as i32;
        }

        let mut copied = Picture::new_from_format(&pic.format);
        copied.copy_from(pic);
        self.scene.format = pic.format.clone();
        self.scene.pic = Some(copied);

        if let Some(ref scene_pic) = self.scene.pic {
            let pic_clone = scene_pic.clone();
            self.save_picture(&pic_clone);
        }
    }

    /// Saves a snapshot to `<filename>.swp` and atomically renames it to `<filename>`
    /// (`SavePicture`).
    pub fn save_picture(&mut self, pic: &Picture) {
        let fmt_in = pic.format.clone();
        let mut fmt_out = VideoFormat::init(VlcFourcc::default());
        fmt_out.sar_num = 1;
        fmt_out.sar_den = 1;
        fmt_out.width = self.width.max(0) as u32;
        fmt_out.height = self.height.max(0) as u32;

        let filename = build_snapshot_filename(
            &self.path,
            &self.prefix,
            &self.format_name,
            self.replace,
            self.frames,
        );
        let temp_path = format!("{filename}.swp");

        if let Err(err) =
            self.backend
                .write_url(pic, &fmt_in, self.format_fourcc, &fmt_out, &temp_path)
        {
            self.last_error = Some(format!("could not create snapshot {temp_path}: {err}"));
            return;
        }

        if let Err(err) = self.backend.rename_into_place(&temp_path, &filename) {
            self.last_error = Some(format!("could not rename snapshot {filename}: {err}"));
            return;
        }

        self.last_error = None;
    }

    /// Releases cached scene picture state and consumes the filter (`Destroy`).
    pub fn destroy(mut self) -> B {
        self.scene.pic = None;
        self.backend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockImageBackend {
        written: Vec<(String, VlcFourcc, u32, u32)>,
        renamed: Vec<(String, String)>,
        fail_write: bool,
        fail_rename: bool,
    }

    impl SceneImageBackend for MockImageBackend {
        fn write_url(
            &mut self,
            _pic: &Picture,
            _fmt_in: &VideoFormat,
            target_fourcc: VlcFourcc,
            fmt_out: &VideoFormat,
            temp_path: &str,
        ) -> VlcResult<()> {
            if self.fail_write {
                return Err(VlcError::Io("mock write error".to_string()));
            }
            self.written.push((
                temp_path.to_string(),
                target_fourcc,
                fmt_out.width,
                fmt_out.height,
            ));
            Ok(())
        }

        fn rename_into_place(&mut self, temp_path: &str, final_path: &str) -> VlcResult<()> {
            if self.fail_rename {
                return Err(VlcError::Io("mock rename error".to_string()));
            }
            self.renamed
                .push((temp_path.to_string(), final_path.to_string()));
            Ok(())
        }
    }

    #[test]
    fn create_validates_chroma_format_ratio_and_directory() {
        let zero_plane_fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        let err = SceneFilter::create_with_fallback(
            &zero_plane_fmt,
            SceneConfig::default(),
            MockImageBackend::default(),
            Some("/tmp/snaps".to_string()),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let valid_fmt = VideoFormat::with_dimensions(VlcFourcc::from_bytes(*b"I420"), 3, 1920, 1080);

        let bad_fmt_cfg = SceneConfig {
            format: "unknown_xyz".to_string(),
            ..SceneConfig::default()
        };
        assert!(SceneFilter::create_with_fallback(
            &valid_fmt,
            bad_fmt_cfg,
            MockImageBackend::default(),
            Some("/tmp/snaps".to_string()),
        )
        .is_err());

        let no_dir_cfg = SceneConfig::default();
        assert!(SceneFilter::create_with_fallback(
            &valid_fmt,
            no_dir_cfg,
            MockImageBackend::default(),
            None,
        )
        .is_err());

        let nonpositive_ratio_cfg = SceneConfig {
            ratio: 0,
            path: Some("/tmp/snaps".to_string()),
            ..SceneConfig::default()
        };
        let filter = SceneFilter::create_with_fallback(
            &valid_fmt,
            nonpositive_ratio_cfg,
            MockImageBackend::default(),
            None,
        )
        .expect("valid filter should initialize");
        assert_eq!(filter.ratio, 1);
        assert_eq!(filter.format_fourcc, VlcFourcc::from_bytes(*b"png "));
    }

    #[test]
    fn snapshot_ratio_decimates_frames_and_formats_names() {
        let fmt = VideoFormat::with_dimensions(VlcFourcc::from_bytes(*b"I420"), 3, 1920, 1080);
        let cfg = SceneConfig {
            format: "jpeg".to_string(),
            ratio: 3,
            prefix: "shot".to_string(),
            path: Some("/var/tmp/out".to_string()),
            replace: false,
            ..SceneConfig::default()
        };

        let mut filter =
            SceneFilter::create_with_fallback(&fmt, cfg, MockImageBackend::default(), None)
                .unwrap();

        let mut pic = Picture::new_from_format(&fmt);
        pic.planes[0] = vec![1, 2, 3, 4];

        // Frame indices 0, 1, 2, 3 -> saves on 0 (named 00001) and 3 (named 00004).
        for _ in 0..4 {
            let out = filter.filter(Some(pic.clone())).unwrap();
            assert_eq!(out.planes[0], vec![1, 2, 3, 4]);
        }

        let sep = std::path::MAIN_SEPARATOR;
        let expected_first = format!("/var/tmp/out{sep}shot00001.jpeg");
        let expected_second = format!("/var/tmp/out{sep}shot00004.jpeg");
        assert_eq!(filter.frames, 4);
        assert_eq!(filter.backend.written.len(), 2);
        assert_eq!(filter.backend.renamed.len(), 2);
        assert_eq!(
            filter.backend.renamed[0],
            (format!("{expected_first}.swp"), expected_first)
        );
        assert_eq!(
            filter.backend.renamed[1],
            (format!("{expected_second}.swp"), expected_second)
        );
        assert_eq!(filter.backend.written[0].2, 1920);
        assert_eq!(filter.backend.written[0].3, 1080);
    }

    #[test]
    fn adaptive_dimensions_and_replace_mode() {
        let fmt = VideoFormat::with_dimensions(VlcFourcc::from_bytes(*b"RV32"), 1, 1920, 1080);
        let cfg = SceneConfig {
            width: -1,
            height: 540,
            ratio: 1,
            prefix: "live".to_string(),
            path: Some("snapshots".to_string()),
            replace: true,
            ..SceneConfig::default()
        };

        let mut filter =
            SceneFilter::create_with_fallback(&fmt, cfg, MockImageBackend::default(), None)
                .unwrap();

        let pic = Picture::new_from_format(&fmt);
        let _ = filter.filter(Some(pic));

        let sep = std::path::MAIN_SEPARATOR;
        let expected = format!("snapshots{sep}live.png");
        assert_eq!(filter.width, 960);
        assert_eq!(filter.height, 540);
        assert_eq!(filter.backend.written[0].2, 960);
        assert_eq!(filter.backend.written[0].3, 540);
        assert_eq!(
            filter.backend.renamed[0],
            (format!("{expected}.swp"), expected)
        );
    }

    #[test]
    fn config_parsing_and_error_recording() {
        let mut vars = HashMap::new();
        vars.insert("scene-format".to_string(), VlcValue::String("bmp".to_string()));
        vars.insert("scene-width".to_string(), VlcValue::Int(640));
        vars.insert("scene-height".to_string(), VlcValue::Int(-1));
        vars.insert("scene-ratio".to_string(), VlcValue::Int(10));
        vars.insert("scene-prefix".to_string(), VlcValue::String("cap".to_string()));
        vars.insert("scene-path".to_string(), VlcValue::String("out".to_string()));
        vars.insert("scene-replace".to_string(), VlcValue::Bool(true));

        let cfg = SceneConfig::from_vars(&vars);
        assert_eq!(cfg.format, "bmp");
        assert_eq!(cfg.width, 640);
        assert_eq!(cfg.height, -1);
        assert_eq!(cfg.ratio, 10);
        assert_eq!(cfg.prefix, "cap");
        assert_eq!(cfg.path.as_deref(), Some("out"));
        assert!(cfg.replace);

        let fmt = VideoFormat::with_dimensions(VlcFourcc::from_bytes(*b"I420"), 3, 640, 480);
        let backend = MockImageBackend {
            fail_write: true,
            ..MockImageBackend::default()
        };
        let mut filter = SceneFilter::create_with_fallback(&fmt, cfg, backend, None).unwrap();
        let pic = Picture::new_from_format(&fmt);
        let _ = filter.filter(Some(pic));

        assert!(filter.last_error.is_some());
        assert!(filter.backend.renamed.is_empty());
        let _returned_backend = filter.destroy();
    }
}
