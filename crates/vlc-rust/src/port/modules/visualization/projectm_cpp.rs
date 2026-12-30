//! Pure-Rust port of `videolan/vlc` `modules/visualization/projectm.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/visualization/projectm.cpp` (Copyright © 2009-2011 VLC authors and VideoLAN)
//! - Authors: Rémi Duraffort, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the projectM audio visualization filter lifecycle (`Open`, `Close`,
//! `DoWork`, and the render `Thread` loop), module option descriptors, `projectM::Settings`
//! configuration, multi-channel `FL32` to mono PCM downmixing, resize handling, and preset
//! selection in 100% safe pure Rust.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin ()` in `modules/visualization/projectm.cpp`.
pub const MODULE_SHORTNAME: &str = "projectM";
pub const MODULE_DESCRIPTION: &str = "libprojectM effect";
pub const MODULE_CAPABILITY: &str = "visualization";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "projectm";
pub const THREAD_NAME: &str = "vlc-projectm";

/// Native 32-bit float little-endian audio fourcc (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Option names registered by the module descriptor.
pub const OPT_CONFIG: &str = "projectm-config";
pub const OPT_PRESET_PATH: &str = "projectm-preset-path";
pub const OPT_TITLE_FONT: &str = "projectm-title-font";
pub const OPT_MENU_FONT: &str = "projectm-menu-font";
pub const OPT_WIDTH: &str = "projectm-width";
pub const OPT_HEIGHT: &str = "projectm-height";
pub const OPT_MESHX: &str = "projectm-meshx";
pub const OPT_MESHY: &str = "projectm-meshy";
pub const OPT_TEXTURE_SIZE: &str = "projectm-texture-size";

/// Option UI strings matching upstream `N_(...)` macros.
pub const CONFIG_TEXT: &str = "projectM configuration file";
pub const CONFIG_LONGTEXT: &str = "File that will be used to configure the projectM module.";
pub const PRESET_PATH_TXT: &str = "projectM preset path";
pub const PRESET_PATH_LONGTXT: &str = "Path to the projectM preset directory";
pub const TITLE_FONT_TXT: &str = "Title font";
pub const TITLE_FONT_LONGTXT: &str = "Font used for the titles";
pub const MENU_FONT_TXT: &str = "Font menu";
pub const MENU_FONT_LONGTXT: &str = "Font used for the menus";
pub const WIDTH_TEXT: &str = "Video width";
pub const WIDTH_LONGTEXT: &str = "The width of the video window, in pixels.";
pub const HEIGHT_TEXT: &str = "Video height";
pub const HEIGHT_LONGTEXT: &str = "The height of the video window, in pixels.";
pub const MESHX_TEXT: &str = "Mesh width";
pub const MESHX_LONGTEXT: &str = "The width of the mesh, in pixels.";
pub const MESHY_TEXT: &str = "Mesh height";
pub const MESHY_LONGTEXT: &str = "The height of the mesh, in pixels.";
pub const TEXTURE_TEXT: &str = "Texture size";
pub const TEXTURE_LONGTEXT: &str = "The size of the texture, in pixels.";

/// Platform and default settings constants.
pub const DEFAULT_CONFIG_FILE: &str = "/usr/share/projectM/config.inp";
pub const DEFAULT_FONT_PATH_WIN: &str = "C:\\WINDOWS\\Fonts\\arial.ttf";
pub const DEFAULT_FONT_PATH_MENU_WIN: &str = "C:\\WINDOWS\\Fonts\\arial.ttf";
pub const DEFAULT_FONT_PATH_UNIX: &str =
    "/usr/share/fonts/truetype/ttf-dejavu/DejaVuSans.ttf";
pub const DEFAULT_FONT_PATH_MENU_UNIX: &str =
    "/usr/share/fonts/truetype/ttf-dejavu/DejaVuSansMono.ttf";
pub const DEFAULT_PRESET_PATH_UNIX: &str = "/usr/share/projectM/presets";

pub const DEFAULT_WIDTH: u32 = 800;
pub const DEFAULT_HEIGHT: u32 = 500;
pub const DEFAULT_MESH_X: u32 = 32;
pub const DEFAULT_MESH_Y: u32 = 24;
pub const DEFAULT_TEXTURE_SIZE: u32 = 1024;

pub const DEFAULT_FPS: u32 = 35;
pub const DEFAULT_SMOOTH_PRESET_DURATION: u32 = 5;
pub const DEFAULT_PRESET_DURATION: u32 = 30;
pub const DEFAULT_BEAT_SENSITIVITY: f32 = 10.0;
pub const DEFAULT_ASPECT_CORRECTION: bool = true;
pub const DEFAULT_EASTER_EGG: f32 = 1.0;
pub const DEFAULT_SHUFFLE_ENABLED: bool = true;
pub const DEFAULT_SOFT_CUT_RATINGS_ENABLED: bool = false;

/// Render loop frame budget: 20 ms (`VLC_TICK_FROM_MS(20)`, 50 fps max).
pub const RENDER_FRAME_INTERVAL_MS: i64 = 20;
pub const RENDER_FRAME_INTERVAL: VlcTick = vlc_tick_from_ms(RENDER_FRAME_INTERVAL_MS);

/// Returns the platform default preset directory path (`PRESET_PATH`).
pub const fn default_preset_path() -> Option<&'static str> {
    if cfg!(windows) {
        None
    } else {
        Some(DEFAULT_PRESET_PATH_UNIX)
    }
}

/// Returns the platform default title font path (`FONT_PATH`).
pub const fn default_title_font() -> &'static str {
    if cfg!(windows) {
        DEFAULT_FONT_PATH_WIN
    } else {
        DEFAULT_FONT_PATH_UNIX
    }
}

/// Returns the platform default menu font path (`FONT_PATH_MENU`).
pub const fn default_menu_font() -> &'static str {
    if cfg!(windows) {
        DEFAULT_FONT_PATH_MENU_WIN
    } else {
        DEFAULT_FONT_PATH_MENU_UNIX
    }
}

/// Resolves the preset path, mirroring the Windows `config_GetSysPath(VLC_PKG_DATA_DIR, "visualization")`
/// fallback when `projectm-preset-path` is unset (`NULL`).
pub fn resolve_preset_path(
    configured: Option<&str>,
    pkg_data_dir: Option<&str>,
) -> Option<String> {
    if let Some(path) = configured.filter(|p| !p.is_empty()) {
        return Some(path.to_string());
    }
    if cfg!(windows) {
        pkg_data_dir
            .filter(|d| !d.is_empty())
            .map(|dir| format!("{}\\visualization", dir.trim_end_matches(['\\', '/'])))
    } else {
        default_preset_path().map(str::to_string)
    }
}

/// Supported libprojectM API generations reflected in `projectm.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectMBackendApi {
    /// Legacy libprojectM v1 (`projectM(const char *config_file)`).
    V1,
    /// libprojectM v2 (`projectM(projectM::Settings)`).
    #[default]
    V2,
    /// libprojectM v4 (`projectm_create()` C API).
    V4,
}

/// VLC module option type matching `add_loadfile`, `add_directory`, `add_integer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ProjectMOptionType {
    LoadFile,
    Directory,
    Integer,
}

/// Descriptor entry for one VLC configuration option.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectMOptionDesc {
    pub name: &'static str,
    pub kind: ProjectMOptionType,
    pub default_value: VlcValue,
    pub text: &'static str,
    pub longtext: &'static str,
}

/// Returns the VLC module option descriptors for the selected projectM API generation.
pub fn module_options(api: ProjectMBackendApi) -> Vec<ProjectMOptionDesc> {
    let mut opts = Vec::new();
    match api {
        ProjectMBackendApi::V1 => {
            opts.push(ProjectMOptionDesc {
                name: OPT_CONFIG,
                kind: ProjectMOptionType::LoadFile,
                default_value: VlcValue::String(DEFAULT_CONFIG_FILE.to_string()),
                text: CONFIG_TEXT,
                longtext: CONFIG_LONGTEXT,
            });
        }
        ProjectMBackendApi::V2 | ProjectMBackendApi::V4 => {
            opts.push(ProjectMOptionDesc {
                name: OPT_PRESET_PATH,
                kind: ProjectMOptionType::Directory,
                default_value: match default_preset_path() {
                    Some(p) => VlcValue::String(p.to_string()),
                    None => VlcValue::Void,
                },
                text: PRESET_PATH_TXT,
                longtext: PRESET_PATH_LONGTXT,
            });
            opts.push(ProjectMOptionDesc {
                name: OPT_TITLE_FONT,
                kind: ProjectMOptionType::LoadFile,
                default_value: VlcValue::String(default_title_font().to_string()),
                text: TITLE_FONT_TXT,
                longtext: TITLE_FONT_LONGTXT,
            });
            opts.push(ProjectMOptionDesc {
                name: OPT_MENU_FONT,
                kind: ProjectMOptionType::LoadFile,
                default_value: VlcValue::String(default_menu_font().to_string()),
                text: MENU_FONT_TXT,
                longtext: MENU_FONT_LONGTXT,
            });
        }
    }

    opts.extend([
        ProjectMOptionDesc {
            name: OPT_WIDTH,
            kind: ProjectMOptionType::Integer,
            default_value: VlcValue::Int(i64::from(DEFAULT_WIDTH)),
            text: WIDTH_TEXT,
            longtext: WIDTH_LONGTEXT,
        },
        ProjectMOptionDesc {
            name: OPT_HEIGHT,
            kind: ProjectMOptionType::Integer,
            default_value: VlcValue::Int(i64::from(DEFAULT_HEIGHT)),
            text: HEIGHT_TEXT,
            longtext: HEIGHT_LONGTEXT,
        },
        ProjectMOptionDesc {
            name: OPT_MESHX,
            kind: ProjectMOptionType::Integer,
            default_value: VlcValue::Int(i64::from(DEFAULT_MESH_X)),
            text: MESHX_TEXT,
            longtext: MESHX_LONGTEXT,
        },
        ProjectMOptionDesc {
            name: OPT_MESHY,
            kind: ProjectMOptionType::Integer,
            default_value: VlcValue::Int(i64::from(DEFAULT_MESH_Y)),
            text: MESHY_TEXT,
            longtext: MESHY_LONGTEXT,
        },
        ProjectMOptionDesc {
            name: OPT_TEXTURE_SIZE,
            kind: ProjectMOptionType::Integer,
            default_value: VlcValue::Int(i64::from(DEFAULT_TEXTURE_SIZE)),
            text: TEXTURE_TEXT,
            longtext: TEXTURE_LONGTEXT,
        },
    ]);
    opts
}

/// Parsed VLC filter variables for the `projectm` visualization module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMConfig {
    pub api: ProjectMBackendApi,
    pub config_file: String,
    pub preset_path: Option<String>,
    pub title_font: String,
    pub menu_font: String,
    pub width: u32,
    pub height: u32,
    pub mesh_x: u32,
    pub mesh_y: u32,
    pub texture_size: u32,
}

impl Default for ProjectMConfig {
    fn default() -> Self {
        Self {
            api: ProjectMBackendApi::V2,
            config_file: DEFAULT_CONFIG_FILE.to_string(),
            preset_path: default_preset_path().map(str::to_string),
            title_font: default_title_font().to_string(),
            menu_font: default_menu_font().to_string(),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            mesh_x: DEFAULT_MESH_X,
            mesh_y: DEFAULT_MESH_Y,
            texture_size: DEFAULT_TEXTURE_SIZE,
        }
    }
}

impl ProjectMConfig {
    /// Builds a configuration from VLC variable overrides (`var_Inherit*` / `var_CreateGet*`).
    pub fn from_vars(
        api: ProjectMBackendApi,
        vars: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        let mut cfg = Self {
            api,
            ..Self::default()
        };

        if let Some(val) = vars.get(OPT_CONFIG) {
            cfg.config_file = expect_string(OPT_CONFIG, val)?;
        }
        if let Some(val) = vars.get(OPT_PRESET_PATH) {
            cfg.preset_path = match val {
                VlcValue::Void => None,
                VlcValue::String(s) => Some(s.clone()),
                _ => return Err(VlcError::BadVar),
            };
        }
        if let Some(val) = vars.get(OPT_TITLE_FONT) {
            cfg.title_font = expect_string(OPT_TITLE_FONT, val)?;
        }
        if let Some(val) = vars.get(OPT_MENU_FONT) {
            cfg.menu_font = expect_string(OPT_MENU_FONT, val)?;
        }
        if let Some(val) = vars.get(OPT_WIDTH) {
            cfg.width = expect_positive_u32(OPT_WIDTH, val)?;
        }
        if let Some(val) = vars.get(OPT_HEIGHT) {
            cfg.height = expect_positive_u32(OPT_HEIGHT, val)?;
        }
        if let Some(val) = vars.get(OPT_MESHX) {
            cfg.mesh_x = expect_positive_u32(OPT_MESHX, val)?;
        }
        if let Some(val) = vars.get(OPT_MESHY) {
            cfg.mesh_y = expect_positive_u32(OPT_MESHY, val)?;
        }
        if let Some(val) = vars.get(OPT_TEXTURE_SIZE) {
            cfg.texture_size = expect_positive_u32(OPT_TEXTURE_SIZE, val)?;
        }

        Ok(cfg)
    }

    /// Converts VLC configuration into `projectM::Settings` as done in `Thread()`.
    pub fn to_projectm_settings(&self, pkg_data_dir: Option<&str>) -> ProjectMSettings {
        ProjectMSettings {
            mesh_x: self.mesh_x,
            mesh_y: self.mesh_y,
            fps: DEFAULT_FPS,
            texture_size: self.texture_size,
            window_width: self.width,
            window_height: self.height,
            preset_url: resolve_preset_path(self.preset_path.as_deref(), pkg_data_dir),
            title_font_url: self.title_font.clone(),
            menu_font_url: self.menu_font.clone(),
            smooth_preset_duration: DEFAULT_SMOOTH_PRESET_DURATION,
            preset_duration: DEFAULT_PRESET_DURATION,
            beat_sensitivity: DEFAULT_BEAT_SENSITIVITY,
            aspect_correction: DEFAULT_ASPECT_CORRECTION,
            easter_egg: DEFAULT_EASTER_EGG,
            shuffle_enabled: DEFAULT_SHUFFLE_ENABLED,
            soft_cut_ratings_enabled: DEFAULT_SOFT_CUT_RATINGS_ENABLED,
        }
    }
}

fn expect_string(name: &str, val: &VlcValue) -> VlcResult<String> {
    match val {
        VlcValue::String(s) => Ok(s.clone()),
        _ => Err(VlcError::InvalidArg(format!(
            "variable '{name}' expected string"
        ))),
    }
}

fn expect_positive_u32(name: &str, val: &VlcValue) -> VlcResult<u32> {
    match val {
        VlcValue::Int(n) if *n > 0 && *n <= i64::from(u32::MAX) => Ok(*n as u32),
        VlcValue::Int(n) => Err(VlcError::InvalidArg(format!(
            "variable '{name}' out of range: {n}"
        ))),
        _ => Err(VlcError::InvalidArg(format!(
            "variable '{name}' expected integer"
        ))),
    }
}

/// Settings structure mirroring `projectM::Settings` initialized in `Thread()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectMSettings {
    pub mesh_x: u32,
    pub mesh_y: u32,
    pub fps: u32,
    pub texture_size: u32,
    pub window_width: u32,
    pub window_height: u32,
    pub preset_url: Option<String>,
    pub title_font_url: String,
    pub menu_font_url: String,
    pub smooth_preset_duration: u32,
    pub preset_duration: u32,
    pub beat_sensitivity: f32,
    pub aspect_correction: bool,
    pub easter_egg: f32,
    pub shuffle_enabled: bool,
    pub soft_cut_ratings_enabled: bool,
}

/// Audio stream format descriptor corresponding to `es_format_t::audio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub channels: u16,
    pub rate: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            channels: 2,
            rate: 44_100,
        }
    }
}

/// OpenGL window creation configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GlWindowConfig {
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Abstraction over `vlc_gl_t` surface lifecycle and buffer swap operations.
pub trait GlSurface: Send {
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self);
    fn check_size(&mut self) -> Option<(u32, u32)>;
    fn swap(&mut self);
}

/// Abstraction over the underlying libprojectM visualization engine.
pub trait ProjectMEngine: Send {
    fn max_pcm_samples(&self) -> usize;
    fn playlist_size(&self) -> usize;
    fn select_preset(&mut self, index: usize);
    fn set_window_size(&mut self, width: u32, height: u32);
    fn add_pcm_float(&mut self, mono_samples: &[f32]);
    fn render_frame(&mut self);
}

/// Pure-Rust software surface implementing `GlSurface` for headless / offscreen verification.
#[derive(Debug, Clone)]
pub struct HeadlessGlSurface {
    pub window_cfg: GlWindowConfig,
    pub is_current: bool,
    pub pending_resize: Option<(u32, u32)>,
    pub swap_count: u64,
    pub fail_make_current: bool,
}

impl HeadlessGlSurface {
    pub fn new(window_cfg: GlWindowConfig) -> Self {
        Self {
            window_cfg,
            is_current: false,
            pending_resize: None,
            swap_count: 0,
            fail_make_current: false,
        }
    }

    pub fn queue_resize(&mut self, width: u32, height: u32) {
        self.pending_resize = Some((width, height));
    }
}

impl GlSurface for HeadlessGlSurface {
    fn make_current(&mut self) -> VlcResult<()> {
        if self.fail_make_current {
            return Err(VlcError::Generic("Can't attach gl context".to_string()));
        }
        self.is_current = true;
        Ok(())
    }

    fn release_current(&mut self) {
        self.is_current = false;
    }

    fn check_size(&mut self) -> Option<(u32, u32)> {
        let size = self.pending_resize.take();
        if let Some((w, h)) = size {
            self.window_cfg.width = w;
            self.window_cfg.height = h;
        }
        size
    }

    fn swap(&mut self) {
        self.swap_count += 1;
    }
}

/// Pure-Rust deterministic projectM state engine tracking PCM, presets, size, and frames.
#[derive(Debug, Clone)]
pub struct SoftwareProjectMEngine {
    pub settings: ProjectMSettings,
    pub max_samples: usize,
    pub presets: Vec<String>,
    pub active_preset: usize,
    pub pcm_history: Vec<f32>,
    pub rendered_frames: u64,
    pub last_rms: f32,
}

impl SoftwareProjectMEngine {
    pub const DEFAULT_MAX_PCM_SAMPLES: usize = 512;

    pub fn new(settings: ProjectMSettings) -> Self {
        Self {
            settings,
            max_samples: Self::DEFAULT_MAX_PCM_SAMPLES,
            presets: vec!["default".to_string()],
            active_preset: 0,
            pcm_history: Vec::with_capacity(Self::DEFAULT_MAX_PCM_SAMPLES),
            rendered_frames: 0,
            last_rms: 0.0,
        }
    }
}

impl ProjectMEngine for SoftwareProjectMEngine {
    fn max_pcm_samples(&self) -> usize {
        self.max_samples
    }

    fn playlist_size(&self) -> usize {
        self.presets.len()
    }

    fn select_preset(&mut self, index: usize) {
        if !self.presets.is_empty() {
            self.active_preset = index % self.presets.len();
        }
    }

    fn set_window_size(&mut self, width: u32, height: u32) {
        self.settings.window_width = width;
        self.settings.window_height = height;
    }

    fn add_pcm_float(&mut self, mono_samples: &[f32]) {
        self.pcm_history.clear();
        let take = mono_samples.len().min(self.max_samples);
        self.pcm_history.extend_from_slice(&mono_samples[..take]);
        if take > 0 {
            let energy: f32 = self.pcm_history.iter().map(|&s| s * s).sum();
            self.last_rms = (energy / (take as f32)).sqrt();
        } else {
            self.last_rms = 0.0;
        }
    }

    fn render_frame(&mut self) {
        self.rendered_frames += 1;
    }
}

/// Shared state protected by `filter_sys_t::lock`.
#[derive(Debug, Clone, Default)]
pub struct SharedBufferState {
    pub quit: bool,
    pub buffer: Vec<f32>,
    pub buffer_size: usize,
    pub nb_samples: usize,
}

/// Outcome of a single render thread iteration.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RenderStepOutcome {
    Rendered,
    Quit,
}

/// Selects the initial preset index matching `(unsigned)vlc_mrand48() % getPlaylistSize()`.
pub fn select_initial_preset_index(random_value: u64, playlist_size: usize) -> Option<usize> {
    if playlist_size == 0 {
        None
    } else {
        Some((random_value as usize) % playlist_size)
    }
}

/// Downmixes interleaved `FL32` (`f32` little-endian) PCM bytes into mono samples in `dst`.
///
/// Mirrors the inner loop of `DoWork`:
/// `p_sys->i_nb_samples = __MIN(p_sys->i_buffer_size, p_in_buf->i_nb_samples)`
/// followed by averaging across `channels`.
pub fn downmix_interleaved_fl32(
    src_bytes: &[u8],
    channels: usize,
    requested_samples: usize,
    dst: &mut [f32],
) -> usize {
    if channels == 0 || dst.is_empty() || requested_samples == 0 {
        return 0;
    }
    let bytes_per_frame = channels.saturating_mul(4);
    if bytes_per_frame == 0 {
        return 0;
    }
    let available_frames = src_bytes.len() / bytes_per_frame;
    let count = dst.len().min(requested_samples).min(available_frames);
    let inv_channels = 1.0 / (channels as f32);

    for (i, out) in dst[..count].iter_mut().enumerate() {
        let frame_offset = i * bytes_per_frame;
        let mut sum = 0.0f32;
        for ch in 0..channels {
            let off = frame_offset + ch * 4;
            let sample = f32::from_le_bytes([
                src_bytes[off],
                src_bytes[off + 1],
                src_bytes[off + 2],
                src_bytes[off + 3],
            ]);
            sum += sample;
        }
        *out = sum * inv_channels;
    }
    count
}

/// Executes one iteration of the render loop (`Thread()`), minus the frame pacing wait.
///
/// Pure Rust note: libprojectM < 4 required `uselocale(newlocale(LC_NUMERIC_MASK, "C", NULL))`
/// in C++; Rust numeric formatting/parsing is always locale-independent.
pub fn render_step<G: GlSurface, E: ProjectMEngine>(
    gl: &mut G,
    engine: &mut E,
    shared: &Mutex<SharedBufferState>,
) -> VlcResult<RenderStepOutcome> {
    if let Some((width, height)) = gl.check_size() {
        engine.set_window_size(width, height);
    }

    let quit = {
        let mut guard = shared
            .lock()
            .map_err(|_| VlcError::Generic("projectM mutex poisoned".to_string()))?;
        if guard.nb_samples > 0 {
            let count = guard.nb_samples.min(guard.buffer.len());
            engine.add_pcm_float(&guard.buffer[..count]);
            guard.nb_samples = 0;
        }
        guard.quit
    };

    if quit {
        return Ok(RenderStepOutcome::Quit);
    }

    engine.render_frame();
    gl.swap();
    Ok(RenderStepOutcome::Rendered)
}

/// Ported `filter_t` + `filter_sys_t` state for the projectM visualization filter.
pub struct ProjectMFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    channels: usize,
    shared: Arc<Mutex<SharedBufferState>>,
    thread: Option<JoinHandle<VlcResult<()>>>,
}

impl ProjectMFilter {
    /// Opens the visualization filter (`Open()`), creates the GL surface, and spawns `"vlc-projectm"`.
    pub fn open<G, E>(
        config: ProjectMConfig,
        fmt_in: AudioFormat,
        gl_surface: G,
        engine: E,
    ) -> VlcResult<Self>
    where
        G: GlSurface + 'static,
        E: ProjectMEngine + 'static,
    {
        Self::open_with_interval(config, fmt_in, gl_surface, engine, RENDER_FRAME_INTERVAL)
    }

    /// Opens the filter with a custom frame pacing interval (useful for deterministic tests).
    pub fn open_with_interval<G, E>(
        config: ProjectMConfig,
        mut fmt_in: AudioFormat,
        mut gl_surface: G,
        mut engine: E,
        frame_interval: VlcTick,
    ) -> VlcResult<Self>
    where
        G: GlSurface + 'static,
        E: ProjectMEngine + 'static,
    {
        if fmt_in.channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be non-zero".to_string(),
            ));
        }
        if config.width == 0 || config.height == 0 {
            return Err(VlcError::InvalidArg(
                "video width and height must be non-zero".to_string(),
            ));
        }

        let channels = usize::from(fmt_in.channels);
        fmt_in.format = VLC_CODEC_FL32;
        let fmt_out = fmt_in;

        let shared = Arc::new(Mutex::new(SharedBufferState::default()));
        let thread_shared = Arc::clone(&shared);

        let handle = thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || -> VlcResult<()> {
                gl_surface.make_current()?;

                if config.api == ProjectMBackendApi::V4 {
                    engine.set_window_size(config.width, config.height);
                }

                let max_samples = engine.max_pcm_samples();
                {
                    let mut guard = thread_shared
                        .lock()
                        .map_err(|_| VlcError::Generic("projectM mutex poisoned".to_string()))?;
                    guard.buffer_size = max_samples;
                    guard.buffer.resize(max_samples, 0.0);
                    guard.nb_samples = 0;
                }

                let playlist_len = engine.playlist_size();
                if let Some(idx) = select_initial_preset_index(
                    u64::from(config.width) ^ (u64::from(config.height) << 16),
                    playlist_len,
                ) {
                    engine.select_preset(idx);
                }

                let pace_ms = ms_from_vlc_tick(frame_interval).max(0) as u64;
                let pace = Duration::from_millis(pace_ms);

                let loop_result = loop {
                    let deadline = Instant::now() + pace;
                    match render_step(&mut gl_surface, &mut engine, &thread_shared) {
                        Ok(RenderStepOutcome::Rendered) => {
                            if !pace.is_zero() {
                                let now = Instant::now();
                                if deadline > now {
                                    thread::sleep(deadline - now);
                                }
                            } else {
                                thread::yield_now();
                            }
                        }
                        Ok(RenderStepOutcome::Quit) => break Ok(()),
                        Err(e) => break Err(e),
                    }
                };

                gl_surface.release_current();
                loop_result
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn {THREAD_NAME}: {e}")))?;

        Ok(Self {
            fmt_in,
            fmt_out,
            channels,
            shared,
            thread: Some(handle),
        })
    }

    /// Processes an incoming audio block (`DoWork()`), downmixing `FL32` samples to mono
    /// for the render thread and returning the input frame untouched.
    pub fn do_work(&mut self, in_buf: VlcFrame) -> VlcResult<VlcFrame> {
        {
            let mut guard = self
                .shared
                .lock()
                .map_err(|_| VlcError::Generic("projectM mutex poisoned".to_string()))?;
            let cap = guard.buffer_size.min(guard.buffer.len());
            if cap > 0 {
                let requested = cap.min(in_buf.nb_samples as usize);
                let copied = downmix_interleaved_fl32(
                    &in_buf.data,
                    self.channels,
                    requested,
                    &mut guard.buffer[..cap],
                );
                guard.nb_samples = copied;
            }
        }
        Ok(in_buf)
    }

    /// Returns a clone of the shared buffer state for diagnostics or tests.
    pub fn shared_state_snapshot(&self) -> VlcResult<SharedBufferState> {
        self.shared
            .lock()
            .map(|g| g.clone())
            .map_err(|_| VlcError::Generic("projectM mutex poisoned".to_string()))
    }

    /// Signals the render thread to quit and joins it (`Close()`).
    pub fn close(mut self) -> VlcResult<()> {
        self.shutdown_inner()
    }

    fn shutdown_inner(&mut self) -> VlcResult<()> {
        if let Ok(mut guard) = self.shared.lock() {
            guard.quit = true;
        }
        if let Some(handle) = self.thread.take() {
            return handle
                .join()
                .map_err(|_| VlcError::Generic("projectM render thread panicked".to_string()))?;
        }
        Ok(())
    }
}

impl Drop for ProjectMFilter {
    fn drop(&mut self) {
        let _ = self.shutdown_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_options_and_config_defaults_match_upstream() {
        let v2_opts = module_options(ProjectMBackendApi::V2);
        assert_eq!(v2_opts.len(), 8);
        assert_eq!(v2_opts[0].name, OPT_PRESET_PATH);
        assert_eq!(v2_opts[3].default_value, VlcValue::Int(800));
        assert_eq!(v2_opts[4].default_value, VlcValue::Int(500));

        let v1_opts = module_options(ProjectMBackendApi::V1);
        assert_eq!(v1_opts.len(), 6);
        assert_eq!(v1_opts[0].name, OPT_CONFIG);

        let mut vars = HashMap::new();
        vars.insert(OPT_WIDTH.to_string(), VlcValue::Int(1280));
        vars.insert(OPT_HEIGHT.to_string(), VlcValue::Int(720));
        vars.insert(OPT_MESHX.to_string(), VlcValue::Int(64));
        vars.insert(OPT_TEXTURE_SIZE.to_string(), VlcValue::Int(2048));
        vars.insert(OPT_PRESET_PATH.to_string(), VlcValue::Void);

        let cfg = ProjectMConfig::from_vars(ProjectMBackendApi::V2, &vars).unwrap();
        let settings = cfg.to_projectm_settings(Some("C:\\VLC\\data"));
        assert_eq!(settings.window_width, 1280);
        assert_eq!(settings.window_height, 720);
        assert_eq!(settings.mesh_x, 64);
        assert_eq!(settings.mesh_y, DEFAULT_MESH_Y);
        assert_eq!(settings.texture_size, 2048);
        assert_eq!(settings.fps, 35);
        assert_eq!(settings.preset_duration, 30);
        assert_eq!(settings.smooth_preset_duration, 5);
        assert_eq!(RENDER_FRAME_INTERVAL, 20_000);
    }

    #[test]
    fn downmix_interleaved_fl32_averages_channels_and_bounds_samples() {
        // 3 stereo frames: (1.0, -1.0) -> 0.0, (0.5, 1.5) -> 1.0, (-0.4, -0.8) -> -0.6
        let samples = [1.0f32, -1.0, 0.5, 1.5, -0.4, -0.8];
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }

        let mut dst = vec![0.0f32; 2];
        let count = downmix_interleaved_fl32(&bytes, 2, 3, &mut dst);
        assert_eq!(count, 2);
        assert!((dst[0] - 0.0).abs() < 1e-6);
        assert!((dst[1] - 1.0).abs() < 1e-6);

        assert_eq!(downmix_interleaved_fl32(&bytes, 0, 3, &mut dst), 0);
    }

    #[test]
    fn render_step_handles_resize_pcm_consumption_and_quit() {
        let cfg = ProjectMConfig::default();
        let mut surface = HeadlessGlSurface::new(GlWindowConfig {
            is_decorated: true,
            width: cfg.width,
            height: cfg.height,
        });
        surface.make_current().unwrap();
        surface.queue_resize(1024, 768);

        let mut engine = SoftwareProjectMEngine::new(cfg.to_projectm_settings(None));
        engine.presets.push("aurora".to_string());
        assert_eq!(select_initial_preset_index(5, engine.playlist_size()), Some(1));
        assert_eq!(select_initial_preset_index(5, 0), None);

        let shared = Mutex::new(SharedBufferState {
            quit: false,
            buffer: vec![0.25, -0.25, 0.5, -0.5],
            buffer_size: 4,
            nb_samples: 4,
        });

        let outcome = render_step(&mut surface, &mut engine, &shared).unwrap();
        assert_eq!(outcome, RenderStepOutcome::Rendered);
        assert_eq!(engine.settings.window_width, 1024);
        assert_eq!(engine.settings.window_height, 768);
        assert_eq!(engine.rendered_frames, 1);
        assert_eq!(engine.pcm_history, vec![0.25, -0.25, 0.5, -0.5]);
        assert_eq!(surface.swap_count, 1);
        assert_eq!(shared.lock().unwrap().nb_samples, 0);

        shared.lock().unwrap().quit = true;
        let outcome = render_step(&mut surface, &mut engine, &shared).unwrap();
        assert_eq!(outcome, RenderStepOutcome::Quit);
        assert_eq!(engine.rendered_frames, 1);
    }

    #[test]
    fn open_do_work_and_close_lifecycle() {
        let cfg = ProjectMConfig::default();
        let surface = HeadlessGlSurface::new(GlWindowConfig {
            is_decorated: true,
            width: cfg.width,
            height: cfg.height,
        });
        let engine = SoftwareProjectMEngine::new(cfg.to_projectm_settings(None));

        let fmt_in = AudioFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            channels: 2,
            rate: 48_000,
        };

        let mut filter =
            ProjectMFilter::open_with_interval(cfg, fmt_in, surface, engine, 0).unwrap();
        assert_eq!(filter.fmt_in.format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out, filter.fmt_in);

        let mut frame = VlcFrame::new(Vec::new());
        for s in [0.5f32, 0.5, -0.25, -0.75] {
            frame.data.extend_from_slice(&s.to_le_bytes());
        }
        frame.nb_samples = 2;

        let out = filter.do_work(frame.clone()).unwrap();
        assert_eq!(out, frame);
        filter.close().unwrap();
    }
}
