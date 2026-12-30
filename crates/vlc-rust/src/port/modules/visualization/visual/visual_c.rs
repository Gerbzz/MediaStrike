//! Pure-Rust port of `videolan/vlc` `modules/visualization/visual/visual.c`
//! (and descriptor/interface definitions from `visual.h` / `window_presets.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2002-2009 VLC authors and VideoLAN
//! Authors: Clément Stenac <zorglub@via.ecp.fr>
//!          Ronald Wright <logiconcepts819@gmail.com> (`window_presets.h`)
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::any::Any;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

// -----------------------------------------------------------------------------
// Module descriptor strings & constants (`visual.c`, `window_presets.h`)
// -----------------------------------------------------------------------------

pub const ELIST_TEXT: &str = "Effects list";
pub const ELIST_LONGTEXT: &str = "A list of visual effect, separated by commas.\n\
Current effects include: dummy, scope, spectrum, spectrometer and vuMeter.";

pub const WIDTH_TEXT: &str = "Video width";
pub const WIDTH_LONGTEXT: &str = "The width of the effects video window, in pixels.";

pub const HEIGHT_TEXT: &str = "Video height";
pub const HEIGHT_LONGTEXT: &str = "The height of the effects video window, in pixels.";

pub const FFT_WINDOW_TEXT: &str = "FFT window";
pub const FFT_WINDOW_LONGTEXT: &str =
    "The type of FFT window to use for spectrum-based visualizations.";

pub const KAISER_PARAMETER_TEXT: &str = "Kaiser window parameter";
pub const KAISER_PARAMETER_LONGTEXT: &str =
    "The parameter alpha for the Kaiser window. Increasing alpha \
increases the main-lobe width and decreases the side-lobe amplitude.";

pub const NBBANDS_TEXT: &str = "Show 80 bands instead of 20";
pub const SPNBBANDS_LONGTEXT: &str = "More bands for the spectrometer: 80 if enabled, else 20.";

pub const SEPAR_TEXT: &str = "Number of blank pixels between bands.";

pub const AMP_TEXT: &str = "Amplification";
pub const AMP_LONGTEXT: &str = "This is a coefficient that modifies the height of the bands.";

pub const PEAKS_TEXT: &str = "Draw peaks in the analyzer";

pub const ORIG_TEXT: &str = "Enable original graphic spectrum";
pub const ORIG_LONGTEXT: &str = "Enable the \"flat\" spectrum analyzer in the spectrometer.";

pub const BANDS_TEXT: &str = "Draw bands in the spectrometer";
pub const BASE_TEXT: &str = "Draw the base of the bands";

pub const RADIUS_TEXT: &str = "Base pixel radius";
pub const RADIUS_LONGTEXT: &str = "Defines radius size in pixels, of base of bands(beginning).";

pub const SSECT_TEXT: &str = "Spectral sections";
pub const SSECT_LONGTEXT: &str = "Determines how many sections of spectrum will exist.";

pub const PEAK_HEIGHT_TEXT: &str = "Peak height";
pub const PEAK_HEIGHT_LONGTEXT: &str = "Total pixel height of the peak items.";

pub const PEAK_WIDTH_TEXT: &str = "Peak extra width";
pub const PEAK_WIDTH_LONGTEXT: &str = "Additions or subtractions of pixels on the peak width.";

pub const COLOR1_TEXT: &str = "V-plane color";
pub const COLOR1_LONGTEXT: &str = "YUV-Color cube shifting across the V-plane ( 0 - 127 ).";

/// Default vout width (`VOUT_WIDTH`).
pub const VOUT_WIDTH: i32 = 800;
/// Default vout height (`VOUT_HEIGHT`).
pub const VOUT_HEIGHT: i32 = 500;
/// Minimum enforced vout width in `Open()`.
pub const MIN_VOUT_WIDTH: i32 = 532;
/// Minimum enforced vout height in `Open()`.
pub const MIN_VOUT_HEIGHT: i32 = 400;
/// Default number of pictures allocated in the output pool (`picture_pool_NewFromFormat(&fmt, 3)`).
pub const PICTURE_POOL_SIZE: usize = 3;

/// `VLC_CODEC_I420` (`'I','4','2','0'`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// `VLC_CODEC_FL32` (`VLC_CODEC_F32L` on little-endian targets: `'f','3','2','l'`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

pub const MODULE_SHORTNAME: &str = "Visualizer";
pub const MODULE_DESCRIPTION: &str = "Visualizer filter";
pub const MODULE_CAPABILITY: &str = "visualization";
pub const MODULE_PRIORITY: i32 = 0;
pub const MODULE_SHORTCUT: &str = "visualizer";

/// `NB_WINDOWS` and `window_list` / `window_list_text` from `window_presets.h`.
pub const NB_WINDOWS: usize = 5;
pub const WINDOW_LIST: [&str; NB_WINDOWS] =
    ["none", "hann", "flattop", "blackmanharris", "kaiser"];
pub const WINDOW_LIST_TEXT: [&str; NB_WINDOWS] =
    ["None", "Hann", "Flat Top", "Blackman-Harris", "Kaiser"];

// -----------------------------------------------------------------------------
// Configuration & Window Presets
// -----------------------------------------------------------------------------

/// Supported FFT window presets for spectrum-based visualizations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FftWindow {
    #[default]
    None,
    Hann,
    FlatTop,
    BlackmanHarris,
    Kaiser,
}

impl FftWindow {
    pub fn parse(s: &str) -> Option<Self> {
        if s.eq_ignore_ascii_case("none") {
            Some(Self::None)
        } else if s.eq_ignore_ascii_case("hann") {
            Some(Self::Hann)
        } else if s.eq_ignore_ascii_case("flattop") {
            Some(Self::FlatTop)
        } else if s.eq_ignore_ascii_case("blackmanharris") {
            Some(Self::BlackmanHarris)
        } else if s.eq_ignore_ascii_case("kaiser") {
            Some(Self::Kaiser)
        } else {
            None
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Hann => "hann",
            Self::FlatTop => "flattop",
            Self::BlackmanHarris => "blackmanharris",
            Self::Kaiser => "kaiser",
        }
    }
}

/// All module variables declared by `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualConfig {
    // General
    pub effect_list: String,
    pub effect_width: i32,
    pub effect_height: i32,
    pub effect_fft_window: String,
    pub effect_kaiser_param: f32,
    // Spectrum analyser
    pub visual_80_bands: bool,
    pub visual_peaks: bool,
    // Spectrometer
    pub spect_show_original: bool,
    pub spect_show_base: bool,
    pub spect_radius: i32,
    pub spect_sections: i32,
    pub spect_color: i32,
    pub spect_show_bands: bool,
    pub spect_80_bands: bool,
    pub spect_separ: i32,
    pub spect_amp: i32,
    pub spect_show_peaks: bool,
    pub spect_peak_width: i32,
    pub spect_peak_height: i32,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            effect_list: "spectrum".to_owned(),
            effect_width: VOUT_WIDTH,
            effect_height: VOUT_HEIGHT,
            effect_fft_window: "none".to_owned(),
            effect_kaiser_param: 3.0,
            visual_80_bands: true,
            visual_peaks: true,
            spect_show_original: false,
            spect_show_base: true,
            spect_radius: 42,
            spect_sections: 3,
            spect_color: 80,
            spect_show_bands: true,
            spect_80_bands: true,
            spect_separ: 1,
            spect_amp: 8,
            spect_show_peaks: true,
            spect_peak_width: 61,
            spect_peak_height: 1,
        }
    }
}

impl VisualConfig {
    /// Populate configuration overrides from a VLC variable map.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::String(s)) = vars.get("effect-list") {
            cfg.effect_list = s.clone();
        }
        if let Some(VlcValue::Int(v)) = vars.get("effect-width") {
            cfg.effect_width = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Int(v)) = vars.get("effect-height") {
            cfg.effect_height = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::String(s)) = vars.get("effect-fft-window") {
            cfg.effect_fft_window = s.clone();
        }
        if let Some(VlcValue::Float(v)) = vars.get("effect-kaiser-param") {
            cfg.effect_kaiser_param = *v;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("visual-80-bands") {
            cfg.visual_80_bands = *b;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("visual-peaks") {
            cfg.visual_peaks = *b;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("spect-show-original") {
            cfg.spect_show_original = *b;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("spect-show-base") {
            cfg.spect_show_base = *b;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-radius") {
            cfg.spect_radius = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-sections") {
            cfg.spect_sections = (*v).clamp(1, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-color") {
            cfg.spect_color = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("spect-show-bands") {
            cfg.spect_show_bands = *b;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("spect-80-bands") {
            cfg.spect_80_bands = *b;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-separ") {
            cfg.spect_separ = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-amp") {
            cfg.spect_amp = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("spect-show-peaks") {
            cfg.spect_show_peaks = *b;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-peak-width") {
            cfg.spect_peak_width = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(VlcValue::Int(v)) = vars.get("spect-peak-height") {
            cfg.spect_peak_height = (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        cfg
    }
}

// -----------------------------------------------------------------------------
// Video/Audio Format & Picture Primitives
// -----------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Srgb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Srgb,
}

/// Mirror of `video_format_t` fields initialized in `Open()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
    pub space: ColorSpace,
}

impl VideoFormat {
    pub fn i420_srgb(width: u32, height: u32) -> Self {
        Self {
            chroma: VLC_CODEC_I420,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar_num: 1,
            sar_den: 1,
            transfer: TransferFunc::Srgb,
            primaries: ColorPrimaries::Srgb,
            space: ColorSpace::Srgb,
        }
    }
}

/// Mirror of `audio_format_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub nb_channels: usize,
    pub rate: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            nb_channels: 2,
            rate: 44_100,
        }
    }
}

/// Mirror of `es_format_t` (audio or video).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            audio: AudioFormat::default(),
        }
    }
}

/// Mirror of `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub visible_lines: usize,
    pub pitch: usize,
}

impl Plane {
    pub fn new(pitch: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0; pitch.saturating_mul(visible_lines)],
            visible_lines,
            pitch,
        }
    }

    pub fn fill(&mut self, value: u8) {
        let len = self
            .visible_lines
            .saturating_mul(self.pitch)
            .min(self.pixels.len());
        self.pixels[..len].fill(value);
    }
}

/// Mirror of `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub progressive: bool,
    pub date: VlcTick,
}

impl Picture {
    /// Allocate an I420 picture (Y plane `w x h`, U/V planes `(w/2) x (h/2)`).
    pub fn new_i420(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        if w == 0 || h == 0 || (w & 1) != 0 || (h & 1) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "I420 picture dimensions must be positive even numbers, got {w}x{h}"
            )));
        }
        let planes = vec![
            Plane::new(w, h),
            Plane::new(w / 2, h / 2),
            Plane::new(w / 2, h / 2),
        ];
        Ok(Self {
            format,
            planes,
            progressive: false,
            date: VLC_TICK_INVALID,
        })
    }

    /// Blank the picture using VLC's YUV clear values (`0x00` for Y, `0x80` for U/V).
    pub fn blank_yuv(&mut self) {
        for (i, plane) in self.planes.iter_mut().enumerate() {
            plane.fill(if i > 0 { 0x80 } else { 0x00 });
        }
    }
}

// -----------------------------------------------------------------------------
// Picture Pool (`picture_pool_t`)
// -----------------------------------------------------------------------------

#[derive(Debug)]
struct PoolState {
    free: VecDeque<Picture>,
    closed: bool,
}

/// Thread-safe picture pool mirroring `picture_pool_NewFromFormat` / `picture_pool_Wait`.
#[derive(Debug)]
pub struct PicturePool {
    state: Mutex<PoolState>,
    cv: Condvar,
    capacity: usize,
}

impl PicturePool {
    pub fn new_from_format(fmt: &VideoFormat, count: usize) -> VlcResult<Arc<Self>> {
        if count == 0 {
            return Err(VlcError::InvalidArg("picture pool count must be > 0".into()));
        }
        let mut free = VecDeque::with_capacity(count);
        for _ in 0..count {
            free.push_back(Picture::new_i420(fmt.clone())?);
        }
        Ok(Arc::new(Self {
            state: Mutex::new(PoolState {
                free,
                closed: false,
            }),
            cv: Condvar::new(),
            capacity: count,
        }))
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Wait for a free picture (`picture_pool_Wait`), returning `None` if closed.
    pub fn wait(&self) -> Option<Picture> {
        let mut guard = self.state.lock().ok()?;
        loop {
            if guard.closed {
                return None;
            }
            if let Some(pic) = guard.free.pop_front() {
                return Some(pic);
            }
            guard = self.cv.wait(guard).ok()?;
        }
    }

    /// Bounded wait for a free picture, useful in deterministic tests.
    pub fn wait_timeout(&self, timeout: Duration) -> Option<Picture> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.state.lock().ok()?;
        loop {
            if guard.closed {
                return None;
            }
            if let Some(pic) = guard.free.pop_front() {
                return Some(pic);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let (next_guard, res) = self.cv.wait_timeout(guard, remaining).ok()?;
            guard = next_guard;
            if res.timed_out() && guard.free.is_empty() {
                return None;
            }
        }
    }

    /// Return a picture back into the pool.
    pub fn release_picture(&self, pic: Picture) {
        if let Ok(mut guard) = self.state.lock() {
            if !guard.closed && guard.free.len() < self.capacity {
                guard.free.push_back(pic);
                self.cv.notify_one();
            }
        }
    }

    /// Close the pool and wake all waiting threads (`picture_pool_Release`).
    pub fn close(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.closed = true;
            guard.free.clear();
            self.cv.notify_all();
        }
    }
}

// -----------------------------------------------------------------------------
// Killable FIFO Queue (`vlc_queue_t`)
// -----------------------------------------------------------------------------

#[derive(Debug)]
struct QueueState<T> {
    items: VecDeque<T>,
    dead: bool,
}

/// Thread-safe killable queue mirroring `vlc_queue_t`.
#[derive(Debug)]
pub struct VlcQueue<T> {
    state: Mutex<QueueState<T>>,
    cv: Condvar,
}

impl<T> Default for VlcQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> VlcQueue<T> {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(QueueState {
                items: VecDeque::new(),
                dead: false,
            }),
            cv: Condvar::new(),
        }
    }

    /// Mirror of `vlc_queue_Enqueue`.
    pub fn enqueue(&self, item: T) {
        if let Ok(mut guard) = self.state.lock() {
            if !guard.dead {
                guard.items.push_back(item);
                self.cv.notify_one();
            }
        }
    }

    /// Mirror of `vlc_queue_DequeueKillable`.
    pub fn dequeue_killable(&self) -> Option<T> {
        let mut guard = self.state.lock().ok()?;
        loop {
            if let Some(item) = guard.items.pop_front() {
                return Some(item);
            }
            if guard.dead {
                return None;
            }
            guard = self.cv.wait(guard).ok()?;
        }
    }

    /// Mirror of `vlc_queue_Kill`.
    pub fn kill(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.dead = true;
            self.cv.notify_all();
        }
    }

    pub fn is_dead(&self) -> bool {
        self.state.lock().map(|g| g.dead).unwrap_or(true)
    }

    pub fn len(&self) -> usize {
        self.state.lock().map(|g| g.items.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// -----------------------------------------------------------------------------
// Video Output Sink (`vout_thread_t`)
// -----------------------------------------------------------------------------

/// Abstraction over VLC's `vout_thread_t` (`vout_PutPicture`, `vout_FlushAll`, `vout_Close`).
pub trait VoutSink: Send + Sync {
    fn put_picture(&self, pic: Picture);
    fn flush_all(&self);
    fn close(&self);
}

/// In-memory thread-safe `VoutSink` that records rendered pictures and optionally
/// returns flushed/popped pictures to an attached `PicturePool`.
#[derive(Debug)]
pub struct BufferedVout {
    inner: Mutex<BufferedVoutState>,
    cv: Condvar,
    pool: Mutex<Option<Arc<PicturePool>>>,
}

#[derive(Debug, Default)]
struct BufferedVoutState {
    pictures: VecDeque<Picture>,
    flush_count: usize,
    closed: bool,
}

impl Default for BufferedVout {
    fn default() -> Self {
        Self::new()
    }
}

impl BufferedVout {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(BufferedVoutState::default()),
            cv: Condvar::new(),
            pool: Mutex::new(None),
        }
    }

    pub fn attach_pool(&self, pool: Arc<PicturePool>) {
        if let Ok(mut g) = self.pool.lock() {
            *g = Some(pool);
        }
    }

    pub fn pop_picture(&self) -> Option<Picture> {
        let pic = self.inner.lock().ok()?.pictures.pop_front();
        pic
    }

    /// Pop a picture and immediately recycle a blank slot back to the attached pool.
    pub fn pop_and_recycle(&self) -> Option<Picture> {
        let pic = self.pop_picture()?;
        if let Ok(Some(pool)) = self.pool.lock().map(|g| g.clone()) {
            if let Ok(fresh) = Picture::new_i420(pic.format.clone()) {
                pool.release_picture(fresh);
            }
        }
        Some(pic)
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.pictures.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn flush_count(&self) -> usize {
        self.inner.lock().map(|g| g.flush_count).unwrap_or(0)
    }

    pub fn is_closed(&self) -> bool {
        self.inner.lock().map(|g| g.closed).unwrap_or(false)
    }

    /// Wait up to `timeout` until at least `target` pictures have been queued.
    pub fn wait_for_len(&self, target: usize, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        while guard.pictures.len() < target && !guard.closed {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            let Ok((next, res)) = self.cv.wait_timeout(guard, remaining) else {
                return false;
            };
            guard = next;
            if res.timed_out() {
                break;
            }
        }
        guard.pictures.len() >= target
    }
}

impl VoutSink for BufferedVout {
    fn put_picture(&self, pic: Picture) {
        if let Ok(mut guard) = self.inner.lock() {
            if !guard.closed {
                guard.pictures.push_back(pic);
                self.cv.notify_all();
            }
        }
    }

    fn flush_all(&self) {
        let drained: Vec<Picture> = if let Ok(mut guard) = self.inner.lock() {
            guard.flush_count += 1;
            guard.pictures.drain(..).collect()
        } else {
            Vec::new()
        };
        if let Ok(Some(pool)) = self.pool.lock().map(|g| g.clone()) {
            for pic in drained {
                pool.release_picture(pic);
            }
        }
        self.cv.notify_all();
    }

    fn close(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.closed = true;
            guard.pictures.clear();
            self.cv.notify_all();
        }
    }
}

// -----------------------------------------------------------------------------
// Effect Registry & Structures (`visual.h`)
// -----------------------------------------------------------------------------

/// Context passed into each effect's `run_cb`.
#[derive(Debug, Clone)]
pub struct VisualContext {
    pub config: VisualConfig,
    pub audio_format: AudioFormat,
}

pub type VisualRunFn =
    fn(&mut VisualEffect, &VisualContext, &VlcFrame, &mut Picture) -> VlcResult<()>;
pub type VisualFreeFn = fn(Box<dyn Any + Send>);

/// Mirror of `struct visual_cb_t` in `visual.h`.
#[derive(Copy, Clone)]
pub struct VisualCallback {
    pub name: &'static str,
    pub run_cb: VisualRunFn,
    pub free_cb: Option<VisualFreeFn>,
}

/// Mirror of `struct visual_effect_t` in `visual.h`.
pub struct VisualEffect {
    pub name: String,
    pub args: Option<String>,
    pub pf_run: VisualRunFn,
    pub pf_free: Option<VisualFreeFn>,
    pub p_data: Option<Box<dyn Any + Send>>,
    pub width: i32,
    pub height: i32,
    pub nb_chans: usize,
    pub idx_left: usize,
    pub idx_right: usize,
}

impl VisualEffect {
    pub fn run(
        &mut self,
        ctx: &VisualContext,
        in_buf: &VlcFrame,
        out_pic: &mut Picture,
    ) -> VlcResult<()> {
        (self.pf_run)(self, ctx, in_buf, out_pic)
    }

    fn release_data(&mut self) {
        if let (Some(free_fn), Some(data)) = (self.pf_free, self.p_data.take()) {
            free_fn(data);
        } else {
            self.p_data = None;
        }
    }
}

impl Drop for VisualEffect {
    fn drop(&mut self) {
        self.release_data();
    }
}

fn read_f32_le_sample(data: &[u8], idx: usize) -> Option<f32> {
    let start = idx.checked_mul(4)?;
    let bytes: [u8; 4] = data.get(start..start + 4)?.try_into().ok()?;
    Some(f32::from_le_bytes(bytes))
}

fn default_dummy_run(
    _effect: &mut VisualEffect,
    _ctx: &VisualContext,
    _in_buf: &VlcFrame,
    _out_pic: &mut Picture,
) -> VlcResult<()> {
    Ok(())
}

fn default_scope_run(
    effect: &mut VisualEffect,
    _ctx: &VisualContext,
    in_buf: &VlcFrame,
    out_pic: &mut Picture,
) -> VlcResult<()> {
    let Some(y_plane) = out_pic.planes.get_mut(0) else {
        return Ok(());
    };
    let w = (effect.width.max(0) as usize).min(y_plane.pitch);
    let h = (effect.height.max(0) as usize).min(y_plane.visible_lines);
    if w == 0 || h == 0 || effect.nb_chans == 0 {
        return Ok(());
    }
    let total_samples = in_buf.data.len() / (4 * effect.nb_chans);
    let mid_y = h / 2;
    for x in 0..w.min(total_samples) {
        let sample_idx = x * effect.nb_chans + effect.idx_left;
        let sample = read_f32_le_sample(&in_buf.data, sample_idx)
            .unwrap_or(0.0)
            .clamp(-1.0, 1.0);
        let y = ((mid_y as f32) - sample * ((h / 2) as f32 - 1.0))
            .round()
            .clamp(0.0, (h - 1) as f32) as usize;
        y_plane.pixels[y * y_plane.pitch + x] = 0xFF;
    }
    Ok(())
}

fn default_energy_bar_run(
    effect: &mut VisualEffect,
    _ctx: &VisualContext,
    in_buf: &VlcFrame,
    out_pic: &mut Picture,
) -> VlcResult<()> {
    let Some(y_plane) = out_pic.planes.get_mut(0) else {
        return Ok(());
    };
    let w = (effect.width.max(0) as usize).min(y_plane.pitch);
    let h = (effect.height.max(0) as usize).min(y_plane.visible_lines);
    if w == 0 || h == 0 || effect.nb_chans == 0 {
        return Ok(());
    }
    let total_frames = in_buf.data.len() / (4 * effect.nb_chans);
    if total_frames == 0 {
        return Ok(());
    }
    let mut peak = 0.0f32;
    for f in 0..total_frames {
        let s = read_f32_le_sample(&in_buf.data, f * effect.nb_chans + effect.idx_left)
            .unwrap_or(0.0)
            .abs();
        if s > peak {
            peak = s;
        }
    }
    let bar_h = ((peak.clamp(0.0, 1.0)) * (h as f32)).round() as usize;
    let bar_w = (w / 16).max(1);
    for y in (h.saturating_sub(bar_h))..h {
        for x in 0..bar_w {
            y_plane.pixels[y * y_plane.pitch + x] = 0xFF;
        }
    }
    Ok(())
}

/// Default built-in VLC visualization effect table (`dummy`, `scope`, `spectrum`,
/// `spectrometer`, `vuMeter`) matching the names documented in `ELIST_LONGTEXT`.
pub fn default_effects() -> &'static [VisualCallback] {
    static EFFECTS: [VisualCallback; 5] = [
        VisualCallback {
            name: "dummy",
            run_cb: default_dummy_run,
            free_cb: None,
        },
        VisualCallback {
            name: "scope",
            run_cb: default_scope_run,
            free_cb: None,
        },
        VisualCallback {
            name: "spectrum",
            run_cb: default_energy_bar_run,
            free_cb: None,
        },
        VisualCallback {
            name: "spectrometer",
            run_cb: default_energy_bar_run,
            free_cb: None,
        },
        VisualCallback {
            name: "vuMeter",
            run_cb: default_energy_bar_run,
            free_cb: None,
        },
    ];
    &EFFECTS
}

// -----------------------------------------------------------------------------
// Dimension Clamping & Effect List Parsing (`Open()` helpers)
// -----------------------------------------------------------------------------

/// Enforce minimum resolution (`532x400`) and even dimensions (`&= ~1`) as in `Open()`.
pub const fn clamp_dimensions(width: i32, height: i32) -> (i32, i32) {
    let w = if width < MIN_VOUT_WIDTH {
        MIN_VOUT_WIDTH
    } else {
        width
    } & !1;
    let h = if height < MIN_VOUT_HEIGHT {
        MIN_VOUT_HEIGHT
    } else {
        height
    } & !1;
    (w, h)
}

/// Parse `"effect-list"` according to `visual.c` lines 224–289.
///
/// Returns `(parsed_effects, diagnostic_errors)`.
pub fn parse_effect_list(
    effect_list: &str,
    width: i32,
    height: i32,
    nb_chans: usize,
    registry: &[VisualCallback],
) -> (Vec<VisualEffect>, Vec<String>) {
    let mut effects = Vec::new();
    let mut errors = Vec::new();
    let idx_left = 0;
    let idx_right = usize::min(1, nb_chans.saturating_sub(1));

    let mut rest = effect_list;
    while !rest.is_empty() {
        let mut matched: Option<&VisualCallback> = None;
        for cb in registry {
            let n = cb.name.len();
            if rest.len() >= n && rest.is_char_boundary(n) && rest[..n].eq_ignore_ascii_case(cb.name)
            {
                matched = Some(cb);
                rest = &rest[n..];
                break;
            }
        }

        if let Some(cb) = matched {
            let mut args = None;
            if let Some(after_brace) = rest.strip_prefix('{') {
                if let Some(end_brace) = after_brace.find('}') {
                    args = Some(after_brace[..end_brace].to_owned());
                    rest = &after_brace[end_brace + 1..];
                } else {
                    errors.push("unable to parse effect list. Aborting".to_owned());
                    break;
                }
            }

            effects.push(VisualEffect {
                name: cb.name.to_owned(),
                args,
                pf_run: cb.run_cb,
                pf_free: cb.free_cb,
                p_data: None,
                width,
                height,
                nb_chans,
                idx_left,
                idx_right,
            });
        } else {
            errors.push(format!("unknown visual effect: {rest}"));
        }

        if let Some(idx) = rest.find(',') {
            rest = &rest[idx + 1..];
        } else if let Some(idx) = rest.find(':') {
            rest = &rest[idx + 1..];
        } else {
            break;
        }
    }

    (effects, errors)
}

// -----------------------------------------------------------------------------
// Filter State, Worker Thread, and Operations (`filter_sys_t`, `DoWork`, `Close`)
// -----------------------------------------------------------------------------

struct WorkerShared {
    queue: VlcQueue<VlcFrame>,
    pool: Arc<PicturePool>,
    vout: Arc<dyn VoutSink>,
    effects: Mutex<Vec<VisualEffect>>,
    ctx: VisualContext,
    dead: AtomicBool,
}

impl WorkerShared {
    /// Mirror of `DoRealWork(filter_t *, block_t *)`.
    fn do_real_work(&self, in_buf: &VlcFrame) {
        let Some(mut outpic) = self.pool.wait() else {
            return;
        };
        outpic.progressive = true;

        // Blank the picture (0x00 for Y, 0x80 for U/V)
        outpic.blank_yuv();

        // Run each configured visualization effect
        if let Ok(mut effects) = self.effects.lock() {
            for effect in effects.iter_mut() {
                let _ = effect.run(&self.ctx, in_buf, &mut outpic);
            }
        }

        outpic.date = in_buf.pts.saturating_add(in_buf.length / 2);
        self.vout.put_picture(outpic);
    }
}

/// Pure-Rust representation of the `visual` audio visualization filter (`filter_sys_t`).
pub struct VisualFilter {
    shared: Arc<WorkerShared>,
    thread: Option<JoinHandle<()>>,
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    video_fmt: VideoFormat,
    errors: Vec<String>,
}

impl VisualFilter {
    /// Open the visualizer filter using the default built-in effect table.
    pub fn open(
        config: VisualConfig,
        fmt_in: EsFormat,
        vout: Arc<dyn VoutSink>,
    ) -> VlcResult<Self> {
        Self::open_with_effects(config, fmt_in, default_effects(), vout)
    }

    /// Open the visualizer filter with a custom effect callback registry (`Open()`).
    pub fn open_with_effects(
        config: VisualConfig,
        mut fmt_in: EsFormat,
        registry: &[VisualCallback],
        vout: Arc<dyn VoutSink>,
    ) -> VlcResult<Self> {
        let (width, height) = clamp_dimensions(config.effect_width, config.effect_height);
        let nb_chans = fmt_in.audio.nb_channels;

        let (effects, errors) =
            parse_effect_list(&config.effect_list, width, height, nb_chans, registry);
        if effects.is_empty() {
            return Err(VlcError::NotFound("no effects found".to_owned()));
        }

        let video_fmt = VideoFormat::i420_srgb(width as u32, height as u32);
        let pool = PicturePool::new_from_format(&video_fmt, PICTURE_POOL_SIZE)?;

        fmt_in.audio.format = VLC_CODEC_FL32;
        let fmt_out = fmt_in.clone();

        let ctx = VisualContext {
            config,
            audio_format: fmt_in.audio.clone(),
        };

        let shared = Arc::new(WorkerShared {
            queue: VlcQueue::new(),
            pool,
            vout,
            effects: Mutex::new(effects),
            ctx,
            dead: AtomicBool::new(false),
        });

        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("vlc-visual".to_owned())
            .spawn(move || {
                while let Some(block) = thread_shared.queue.dequeue_killable() {
                    if thread_shared.dead.load(Ordering::Acquire) {
                        break;
                    }
                    thread_shared.do_real_work(&block);
                }
            })
            .map_err(|e| {
                shared.vout.close();
                shared.pool.close();
                VlcError::Io(format!("failed to spawn vlc-visual thread: {e}"))
            })?;

        Ok(Self {
            shared,
            thread: Some(thread),
            fmt_in,
            fmt_out,
            video_fmt,
            errors,
        })
    }

    /// Mirror of `DoWork(filter_t *, block_t *)`: duplicates frame into worker queue
    /// and passes the original audio frame downstream unchanged.
    pub fn do_work(&self, in_buf: VlcFrame) -> VlcFrame {
        self.shared.queue.enqueue(in_buf.clone());
        in_buf
    }

    /// Mirror of `Flush(filter_t *)`.
    pub fn flush(&self) {
        self.shared.vout.flush_all();
    }

    pub fn pool(&self) -> &Arc<PicturePool> {
        &self.shared.pool
    }

    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    pub fn video_format(&self) -> &VideoFormat {
        &self.video_fmt
    }

    pub fn effect_count(&self) -> usize {
        self.shared.effects.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn parse_errors(&self) -> &[String] {
        &self.errors
    }

    fn shutdown(&mut self) {
        self.shared.dead.store(true, Ordering::Release);
        self.shared.queue.kill();
        self.shared.pool.close();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut effects) = self.shared.effects.lock() {
            for effect in effects.iter_mut() {
                effect.release_data();
            }
            effects.clear();
        }
    }

    /// Mirror of `Close(filter_t *)`.
    pub fn close(mut self) {
        self.shutdown();
    }
}

impl Drop for VisualFilter {
    fn drop(&mut self) {
        self.shutdown();
    }
}

// -----------------------------------------------------------------------------
// Unit Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn test_clamp_dimensions_and_defaults() {
        let cfg = VisualConfig::default();
        assert_eq!(cfg.effect_list, "spectrum");
        assert_eq!(cfg.effect_width, 800);
        assert_eq!(cfg.effect_height, 500);
        assert_eq!(cfg.spect_sections, 3);
        assert_eq!(FftWindow::parse("blackmanharris"), Some(FftWindow::BlackmanHarris));

        assert_eq!(clamp_dimensions(100, 100), (532, 400));
        assert_eq!(clamp_dimensions(533, 401), (532, 400));
        assert_eq!(clamp_dimensions(801, 501), (800, 500));
        assert_eq!(clamp_dimensions(1280, 720), (1280, 720));
    }

    #[test]
    fn test_parse_effect_list_variants() {
        let reg = default_effects();

        let (effs, errs) = parse_effect_list("SCOPE,spectrum:vuMeter", 800, 500, 2, reg);
        assert!(errs.is_empty());
        assert_eq!(effs.len(), 3);
        assert_eq!(effs[0].idx_left, 0);
        assert_eq!(effs[0].idx_right, 1);

        // Mono channel sets idx_right = 0
        let (mono, errs) = parse_effect_list("dummy{k=1},spectrometer", 532, 400, 1, reg);
        assert!(errs.is_empty());
        assert_eq!(mono.len(), 2);
        assert_eq!(mono[0].args.as_deref(), Some("k=1"));
        assert_eq!(mono[0].idx_right, 0);

        // Unclosed brace aborts remaining parsing
        let (aborted, errs) = parse_effect_list("scope{unclosed,spectrum", 800, 500, 2, reg);
        assert!(aborted.is_empty());
        assert_eq!(errs, vec!["unable to parse effect list. Aborting"]);

        // Unknown effect logs diagnostic and continues after separator
        let (partial, errs) = parse_effect_list("bogus,spectrum", 800, 500, 2, reg);
        assert_eq!(partial.len(), 1);
        assert_eq!(partial[0].name, "spectrum");
        assert_eq!(errs.len(), 1);
    }

    #[test]
    fn test_filter_lifecycle_do_work_flush_close() {
        struct RunCounter {
            runs: Arc<AtomicUsize>,
            frees: Arc<AtomicUsize>,
        }

        fn custom_run(
            effect: &mut VisualEffect,
            _ctx: &VisualContext,
            _in_buf: &VlcFrame,
            out_pic: &mut Picture,
        ) -> VlcResult<()> {
            if let Some(state) = effect.p_data.as_ref().and_then(|d| d.downcast_ref::<RunCounter>())
            {
                state.runs.fetch_add(1, Ordering::SeqCst);
            }
            // Mark first luma pixel to confirm run occurred after YUV blanking.
            out_pic.planes[0].pixels[0] = 0xAB;
            Ok(())
        }

        fn custom_free(data: Box<dyn Any + Send>) {
            if let Ok(state) = data.downcast::<RunCounter>() {
                state.frees.fetch_add(1, Ordering::SeqCst);
            }
        }

        let runs = Arc::new(AtomicUsize::new(0));
        let frees = Arc::new(AtomicUsize::new(0));
        let reg = [VisualCallback {
            name: "testfx",
            run_cb: custom_run,
            free_cb: Some(custom_free),
        }];

        let vout = Arc::new(BufferedVout::new());
        let vout_dyn: Arc<dyn VoutSink> = vout.clone();
        let cfg = VisualConfig {
            effect_list: "testfx".to_owned(),
            effect_width: 640,
            effect_height: 480,
            ..VisualConfig::default()
        };
        let fmt_in = EsFormat {
            category: EsCategory::Audio,
            audio: AudioFormat {
                format: VlcFourcc::from_bytes(*b"s16l"),
                nb_channels: 2,
                rate: 48_000,
            },
        };

        let filter = VisualFilter::open_with_effects(cfg, fmt_in, &reg, vout_dyn)
            .expect("open_with_effects should succeed");
        vout.attach_pool(Arc::clone(filter.pool()));

        assert_eq!(filter.fmt_in().audio.format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out().audio.format, VLC_CODEC_FL32);
        assert_eq!(filter.video_format().chroma, VLC_CODEC_I420);
        assert_eq!(filter.effect_count(), 1);

        // Attach state to the effect inside filter
        {
            let mut effects = filter.shared.effects.lock().unwrap();
            effects[0].p_data = Some(Box::new(RunCounter {
                runs: Arc::clone(&runs),
                frees: Arc::clone(&frees),
            }));
        }

        let mut frame = VlcFrame::new(vec![0u8; 32]);
        frame.pts = 1_000;
        frame.length = 400;
        let passthrough = filter.do_work(frame.clone());
        assert_eq!(passthrough, frame);

        assert!(vout.wait_for_len(1, Duration::from_millis(200)));
        let pic = vout.pop_and_recycle().expect("expected output picture");
        assert!(pic.progressive);
        assert_eq!(pic.date, 1_200);
        assert_eq!(pic.planes.len(), 3);
        assert_eq!(pic.planes[0].pixels[0], 0xAB);
        assert_eq!(pic.planes[0].pixels[1], 0x00);
        assert_eq!(pic.planes[1].pixels[0], 0x80);
        assert_eq!(pic.planes[2].pixels[0], 0x80);
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        filter.flush();
        assert_eq!(vout.flush_count(), 1);

        filter.close();
        assert_eq!(frees.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_open_fails_when_no_effects_found() {
        let vout = Arc::new(BufferedVout::new());
        let cfg = VisualConfig {
            effect_list: "nonexistent".to_owned(),
            ..VisualConfig::default()
        };
        let res = VisualFilter::open(cfg, EsFormat::default(), vout);
        assert!(matches!(res, Err(VlcError::NotFound(_))));
    }
}
