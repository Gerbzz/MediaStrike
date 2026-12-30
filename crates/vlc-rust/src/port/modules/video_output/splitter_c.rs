//! Pure-Rust port of `videolan/vlc` `modules/video_output/splitter.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/splitter.c`
//! - Copyright © 2009 Laurent Aimar
//! - Copyright © 2009-2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the VLC `"splitter"` video output display plugin, which delegates
//! input frames to a `"video splitter"` module (`"video-splitter"` config var),
//! creates a decorated window and child `VoutDisplay` for each splitter output,
//! synchronizes `Prepare`/`Display` per output with window resize/close events,
//! and routes mouse and keyboard events back through the splitter to the parent
//! window.

use std::sync::{Arc, Condvar, Mutex, Weak};

use crate::prelude::{
    VLC_TICK_INVALID, VlcError, VlcFourcc, VlcFrame, VlcRational, VlcResult, VlcTick,
};

/// Module capability for video output display plugins.
pub const MODULE_CAPABILITY: &str = "vout display";
/// Module shortcut (`add_shortcut("splitter")`).
pub const MODULE_SHORTCUT: &str = "splitter";
/// Module short name (`set_shortname("Splitter")`).
pub const MODULE_SHORTNAME: &str = "Splitter";
/// Module description (`set_description("Video splitter display plugin")`).
pub const MODULE_DESCRIPTION: &str = "Video splitter display plugin";
/// Module priority score (`set_callback_display(vlc_vidsplit_Open, 0)`).
pub const MODULE_SCORE: i32 = 0;
/// Subcategory identifier (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 301;

/// Configuration variable name for the video splitter submodule.
pub const CFG_VIDEO_SPLITTER: &str = "video-splitter";
/// Capability name of the video splitter submodule.
pub const CFG_VIDEO_SPLITTER_CAPABILITY: &str = "video splitter";
/// Default value for `"video-splitter"`.
pub const CFG_VIDEO_SPLITTER_DEFAULT: &str = "none";
/// User-facing description for `"video-splitter"`.
pub const CFG_VIDEO_SPLITTER_TEXT: &str = "Video splitter module";

/// Static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub capability: &'static str,
    pub shortcut: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub score: i32,
    pub splitter_var: &'static str,
    pub splitter_default: &'static str,
}

/// Descriptor instance for the `"splitter"` display plugin.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    capability: MODULE_CAPABILITY,
    shortcut: MODULE_SHORTCUT,
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: SUBCAT_VIDEO_VOUT,
    score: MODULE_SCORE,
    splitter_var: CFG_VIDEO_SPLITTER,
    splitter_default: CFG_VIDEO_SPLITTER_DEFAULT,
};

/// Video frame orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    FlippedHoriz,
    Rotated180,
    FlippedVert,
    Rotated90,
    AntiTransposed,
    Rotated270,
    Transposed,
}

/// Display aspect-ratio fitting policy (`vlc_video_fitting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoFitting {
    None,
    #[default]
    Smaller,
    Larger,
    Width,
    Height,
}

/// Subpicture rendering area (`VLC_SUBPICTURE_AREA_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SubpictureArea {
    Video,
    #[default]
    Window,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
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
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(0, 1),
            orientation: VideoOrientation::Normal,
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl Picture {
    /// Creates a new picture with the given format and raw frame payload.
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        let mut frame = VlcFrame::new(data);
        frame.pts = VLC_TICK_INVALID;
        Self { format, frame }
    }
}

/// Opaque rendered subpicture passed to `prepare` (`vlc_render_subpicture`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderSubpicture {
    pub regions: usize,
}

/// Opaque hardware/video context (`vlc_video_context`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoContext {
    pub device_id: u32,
}

/// Window alignment (`vlc_vout_display_align`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowAlign {
    pub horizontal: i32,
    pub vertical: i32,
}

/// Display placement settings inside `vout_display_cfg_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutDisplayPlacement {
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub align: WindowAlign,
    pub fitting: VideoFitting,
    pub zoom: VlcRational,
    pub full_fill: SubpictureArea,
}

impl Default for VoutDisplayPlacement {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            sar: VlcRational::new(1, 1),
            align: WindowAlign {
                horizontal: 0,
                vertical: 0,
            },
            fitting: VideoFitting::Smaller,
            zoom: VlcRational::new(1, 1),
            full_fill: SubpictureArea::Window,
        }
    }
}

/// Video output display configuration (`vout_display_cfg_t`).
#[derive(Clone, Default)]
pub struct VoutDisplayCfg {
    pub window: Option<Arc<dyn VlcWindow>>,
    pub is_windowed: bool,
    pub display: VoutDisplayPlacement,
}

impl VoutDisplayCfg {
    /// Creates the default splitter child display configuration matching `vlc_vidsplit_Open`.
    pub fn default_splitter() -> Self {
        Self {
            window: None,
            is_windowed: false,
            display: VoutDisplayPlacement::default(),
        }
    }

    /// Mirrors `vout_display_cfg_IsWindowed(vd->cfg)`.
    ///
    /// Note that a non-windowed display may still hold a dummy parent `window`
    /// for forwarding mouse and keyboard events.
    pub fn is_windowed(&self) -> bool {
        self.is_windowed
    }
}

/// Window creation configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowCfg {
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Mouse event type (`vlc_window_mouse_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowMouseEventType {
    #[default]
    Move,
    Press,
    Release,
    DoubleClick,
}

/// Window mouse event (`vlc_window_mouse_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowMouseEvent {
    pub event_type: WindowMouseEventType,
    pub x: i32,
    pub y: i32,
    pub button_mask: i32,
}

/// Window callbacks (`struct vlc_window_callbacks`).
pub trait WindowCallbacks: Send + Sync {
    /// Invoked when a child window is resized (`vlc_vidsplit_window_Resized`).
    fn resized(
        &self,
        width: u32,
        height: u32,
        ack: Option<&(dyn Fn(u32, u32) + Send + Sync)>,
    );

    /// Invoked when a child window is closed (`vlc_vidsplit_window_Closed`).
    fn closed(&self);

    /// Invoked when a child window receives a mouse event (`vlc_vidsplit_window_MouseEvent`).
    fn mouse_event(&self, event: &WindowMouseEvent);

    /// Invoked when a child window receives a key press (`vlc_vidsplit_window_KeyboardEvent`).
    fn keyboard_event(&self, key: u32);
}

/// Abstract VLC window (`vlc_window_t`).
pub trait VlcWindow: Send + Sync {
    /// Enables the window (`vlc_window_Enable`).
    fn enable(&self) -> VlcResult<()>;

    /// Disables the window (`vlc_window_Disable`).
    fn disable(&self);

    /// Sends a mouse event to the window (`vlc_window_SendMouseEvent`).
    fn send_mouse_event(&self, event: &WindowMouseEvent);

    /// Reports a key press to the window (`vlc_window_ReportKeyPress`).
    fn report_key_press(&self, key: u32);
}

/// Abstract video output display (`vout_display_t`).
pub trait VoutDisplay: Send + Sync {
    /// Prepares a picture for display (`vout_display_Prepare`).
    fn prepare(
        &mut self,
        pic: Arc<Picture>,
        subpic: Option<&RenderSubpicture>,
        date: VlcTick,
    ) -> Option<Arc<Picture>>;

    /// Displays a prepared picture (`vout_display_Display`).
    fn display(&mut self, pic: Arc<Picture>);

    /// Updates the display size (`vout_display_SetSize`).
    fn set_size(&mut self, width: u32, height: u32);
}

/// Single output description from a video splitter (`video_splitter_output_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoSplitterOutput {
    pub fmt: VideoFormat,
    pub module_name: Option<String>,
}

/// Abstract video splitter module (`video_splitter_t`).
pub trait VideoSplitter: Send + Sync {
    /// Returns the output descriptors (`p_output` / `i_output`).
    fn outputs(&self) -> &[VideoSplitterOutput];

    /// Splits `pic` into `pictures` (`video_splitter_Filter`).
    fn filter(&mut self, pictures: &mut [Option<Arc<Picture>>], pic: Arc<Picture>) -> VlcResult<()>;

    /// Translates a mouse event from output `output_idx` back to source coordinates (`video_splitter_Mouse`).
    fn mouse(&mut self, output_idx: usize, event: &mut WindowMouseEvent) -> VlcResult<()>;
}

/// Host environment providing module loading, window creation, and child display creation.
pub trait VidsplitHost: Send + Sync {
    /// Inherits the `"video-splitter"` module name (`var_InheritString(obj, "video-splitter")`).
    fn inherit_splitter_name(&self) -> Option<String>;

    /// Loads the `"video splitter"` module (`module_need`).
    fn load_splitter(&self, name: &str, fmt: &VideoFormat) -> VlcResult<Box<dyn VideoSplitter>>;

    /// Creates a new child window (`vlc_window_New`).
    fn create_window(
        &self,
        cfg: &WindowCfg,
        callbacks: Arc<dyn WindowCallbacks>,
    ) -> VlcResult<Arc<dyn VlcWindow>>;

    /// Creates a new child `VoutDisplay` (`vout_display_New`).
    fn create_display(
        &self,
        fmt: &VideoFormat,
        ctx: Option<&VideoContext>,
        cfg: &VoutDisplayCfg,
        module_name: Option<&str>,
    ) -> VlcResult<Box<dyn VoutDisplay>>;
}

/// Computes the default display dimensions (`vout_display_GetDefaultDisplaySize`).
pub fn default_display_size(source: &VideoFormat, cfg: &VoutDisplayPlacement) -> (u32, u32) {
    if cfg.width != 0 && cfg.height != 0 {
        return (cfg.width, cfg.height);
    }

    let src_w = if source.visible_width != 0 {
        source.visible_width
    } else {
        source.width
    };
    let src_h = if source.visible_height != 0 {
        source.visible_height
    } else {
        source.height
    };

    let src_sar_num = u64::from(source.sar.num.max(1));
    let src_sar_den = u64::from(source.sar.den.max(1));
    let cfg_sar_num = u64::from(cfg.sar.num.max(1));
    let cfg_sar_den = u64::from(cfg.sar.den.max(1));

    let num = src_sar_num.saturating_mul(cfg_sar_den);
    let den = src_sar_den.saturating_mul(cfg_sar_num);

    if cfg.width != 0 {
        let h = u64::from(cfg.width)
            .saturating_mul(u64::from(src_h))
            .saturating_mul(den)
            / (u64::from(src_w.max(1)).saturating_mul(num).max(1));
        return (cfg.width, (h as u32).max(1));
    }

    if cfg.height != 0 {
        let w = u64::from(cfg.height)
            .saturating_mul(u64::from(src_w))
            .saturating_mul(num)
            / (u64::from(src_h.max(1)).saturating_mul(den).max(1));
        return ((w as u32).max(1), cfg.height);
    }

    let mut width = (u64::from(src_w).saturating_mul(num) / den.max(1)) as u32;
    let mut height = src_h;

    if cfg.zoom.num != 0 && cfg.zoom.den != 0 {
        width = ((u64::from(width).saturating_mul(u64::from(cfg.zoom.num)))
            / u64::from(cfg.zoom.den)) as u32;
        height = ((u64::from(height).saturating_mul(u64::from(cfg.zoom.num)))
            / u64::from(cfg.zoom.den)) as u32;
    }

    (width, height)
}

/// Binary semaphore matching VLC's `vlc_sem_t` usage across `Prepare` and `Display`.
#[derive(Debug)]
pub struct BinarySemaphore {
    available: Mutex<bool>,
    cvar: Condvar,
}

impl BinarySemaphore {
    /// Creates a semaphore initialized to available (`1`) or unavailable (`0`).
    pub fn new(initially_available: bool) -> Self {
        Self {
            available: Mutex::new(initially_available),
            cvar: Condvar::new(),
        }
    }

    /// Acquires the semaphore (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut guard = self.available.lock().unwrap_or_else(|e| e.into_inner());
        while !*guard {
            guard = self.cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        *guard = false;
    }

    /// Releases the semaphore (`vlc_sem_post`).
    pub fn post(&self) {
        let mut guard = self.available.lock().unwrap_or_else(|e| e.into_inner());
        *guard = true;
        self.cvar.notify_one();
    }
}

struct PartInner {
    display: Option<Box<dyn VoutDisplay>>,
    width: u32,
    height: u32,
}

/// Per-output state (`struct vlc_vidsplit_part`).
pub struct VidsplitPart {
    window: Mutex<Option<Arc<dyn VlcWindow>>>,
    lock: BinarySemaphore,
    inner: Mutex<PartInner>,
}

impl VidsplitPart {
    fn new() -> Self {
        Self {
            window: Mutex::new(None),
            lock: BinarySemaphore::new(true),
            inner: Mutex::new(PartInner {
                display: None,
                width: 1,
                height: 1,
            }),
        }
    }

    /// Returns the current tracked `(width, height)` for this part.
    pub fn size(&self) -> (u32, u32) {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (inner.width, inner.height)
    }

    /// Returns whether this part still holds an active child display.
    pub fn has_display(&self) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.display.is_some()
    }
}

struct SplitterShared {
    splitter: Mutex<Option<Box<dyn VideoSplitter>>>,
    parent_window: Option<Arc<dyn VlcWindow>>,
}

struct PartWindowCallbacks {
    index: usize,
    part: Weak<VidsplitPart>,
    shared: Weak<SplitterShared>,
}

impl WindowCallbacks for PartWindowCallbacks {
    fn resized(
        &self,
        width: u32,
        height: u32,
        ack: Option<&(dyn Fn(u32, u32) + Send + Sync)>,
    ) {
        let Some(part) = self.part.upgrade() else {
            return;
        };

        part.lock.wait();
        {
            let mut inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.width = width;
            inner.height = height;
            if let Some(display) = inner.display.as_mut() {
                display.set_size(width, height);
            }
        }
        if let Some(cb) = ack {
            cb(width, height);
        }
        part.lock.post();
    }

    fn closed(&self) {
        let Some(part) = self.part.upgrade() else {
            return;
        };

        part.lock.wait();
        let display = {
            let mut inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.display.take()
        };
        part.lock.post();

        drop(display);
    }

    fn mouse_event(&self, event: &WindowMouseEvent) {
        let Some(shared) = self.shared.upgrade() else {
            return;
        };
        let mut ev = *event;

        let mut guard = shared.splitter.lock().unwrap_or_else(|e| e.into_inner());
        let Some(splitter) = guard.as_mut() else {
            return;
        };
        if splitter.mouse(self.index, &mut ev).is_ok() {
            if let Some(parent_window) = shared.parent_window.as_ref() {
                parent_window.send_mouse_event(&ev);
            }
        }
    }

    fn keyboard_event(&self, key: u32) {
        let Some(shared) = self.shared.upgrade() else {
            return;
        };

        let _guard = shared.splitter.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(parent_window) = shared.parent_window.as_ref() {
            parent_window.report_key_press(key);
        }
    }
}

fn create_part_window(
    host: &dyn VidsplitHost,
    vdcfg: &VoutDisplayCfg,
    source: &VideoFormat,
    callbacks: Arc<dyn WindowCallbacks>,
) -> VlcResult<Arc<dyn VlcWindow>> {
    let (width, height) = default_display_size(source, &vdcfg.display);
    let cfg = WindowCfg {
        is_decorated: true,
        width,
        height,
    };

    let window = host.create_window(&cfg, callbacks)?;
    if let Err(err) = window.enable() {
        return Err(err);
    }
    Ok(window)
}

/// Active `"splitter"` video output display (`vout_display_sys_t`).
pub struct VidsplitDisplay {
    shared: Arc<SplitterShared>,
    splitter_fmt: VideoFormat,
    parts: Vec<Arc<VidsplitPart>>,
    pictures: Vec<Option<Arc<Picture>>>,
    sem_acquired: Vec<bool>,
    closed: bool,
}

impl VidsplitDisplay {
    /// Opens the video splitter display (`vlc_vidsplit_Open`).
    ///
    /// Resets `splitter.fmt.orientation` and `fmtp.orientation` to `VideoOrientation::Normal`.
    pub fn open(
        host: &dyn VidsplitHost,
        cfg: &VoutDisplayCfg,
        source: &VideoFormat,
        fmtp: &mut VideoFormat,
        ctx: Option<&VideoContext>,
    ) -> VlcResult<Self> {
        if cfg.is_windowed() {
            return Err(VlcError::Generic(
                "splitter cannot open inside an existing window".to_string(),
            ));
        }

        let name = host.inherit_splitter_name().ok_or_else(|| {
            VlcError::Generic("missing video-splitter module name".to_string())
        })?;

        let mut splitter_fmt = source.clone();
        splitter_fmt.orientation = VideoOrientation::Normal;
        fmtp.orientation = VideoOrientation::Normal;

        let splitter = host.load_splitter(&name, &splitter_fmt)?;
        let outputs: Vec<VideoSplitterOutput> = splitter.outputs().to_vec();
        let n_outputs = outputs.len();

        let shared = Arc::new(SplitterShared {
            splitter: Mutex::new(Some(splitter)),
            parent_window: cfg.window.clone(),
        });

        let mut parts = Vec::with_capacity(n_outputs);
        let pictures = vec![None; n_outputs];
        let sem_acquired = vec![false; n_outputs];

        for (i, output) in outputs.iter().enumerate() {
            let mut vdcfg = VoutDisplayCfg::default_splitter();
            let part = Arc::new(VidsplitPart::new());
            let callbacks: Arc<dyn WindowCallbacks> = Arc::new(PartWindowCallbacks {
                index: i,
                part: Arc::downgrade(&part),
                shared: Arc::downgrade(&shared),
            });

            let window = match create_part_window(host, &vdcfg, &output.fmt, callbacks) {
                Ok(w) => w,
                Err(err) => {
                    Self::close_parts(&mut parts, &shared);
                    return Err(err);
                }
            };

            {
                let mut w_guard = part.window.lock().unwrap_or_else(|e| e.into_inner());
                *w_guard = Some(Arc::clone(&window));
            }
            vdcfg.window = Some(Arc::clone(&window));

            part.lock.wait();
            {
                let inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
                vdcfg.display.width = inner.width;
                vdcfg.display.height = inner.height;
            }

            let display = match host.create_display(
                &output.fmt,
                ctx,
                &vdcfg,
                output.module_name.as_deref(),
            ) {
                Ok(d) => d,
                Err(err) => {
                    part.lock.post();
                    window.disable();
                    {
                        let mut w_guard = part.window.lock().unwrap_or_else(|e| e.into_inner());
                        *w_guard = None;
                    }
                    Self::close_parts(&mut parts, &shared);
                    return Err(err);
                }
            };

            {
                let mut inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
                inner.display = Some(display);
            }
            part.lock.post();
            parts.push(part);
        }

        Ok(Self {
            shared,
            splitter_fmt,
            parts,
            pictures,
            sem_acquired,
            closed: false,
        })
    }

    /// Returns the number of splitter outputs / child parts.
    pub fn part_count(&self) -> usize {
        self.parts.len()
    }

    /// Returns the normalized splitter input format.
    pub fn splitter_format(&self) -> &VideoFormat {
        &self.splitter_fmt
    }

    /// Returns a reference to the child part at `index`, if in bounds.
    pub fn part(&self, index: usize) -> Option<&Arc<VidsplitPart>> {
        self.parts.get(index)
    }

    /// Prepares the frame across the splitter and all child displays (`vlc_vidsplit_Prepare`).
    pub fn prepare(
        &mut self,
        pic: Arc<Picture>,
        _subpic: Option<&RenderSubpicture>,
        date: VlcTick,
    ) {
        let filter_res = {
            let mut guard = self.shared.splitter.lock().unwrap_or_else(|e| e.into_inner());
            match guard.as_mut() {
                Some(splitter) => splitter.filter(&mut self.pictures, pic),
                None => Err(VlcError::Generic("splitter already closed".to_string())),
            }
        };

        if filter_res.is_err() {
            for slot in &mut self.pictures {
                *slot = None;
            }
            return;
        }

        for (i, part) in self.parts.iter().enumerate() {
            part.lock.wait();
            self.sem_acquired[i] = true;

            let input_pic = self.pictures[i].take();
            let prepared = if let Some(p) = input_pic {
                let mut inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
                inner
                    .display
                    .as_mut()
                    .and_then(|display| display.prepare(p, None, date))
            } else {
                None
            };
            self.pictures[i] = prepared;
        }
    }

    /// Displays prepared split frames on each child display (`vlc_vidsplit_Display`).
    pub fn display(&mut self, _picture: Option<&Picture>) {
        for (i, part) in self.parts.iter().enumerate() {
            if let Some(pic) = self.pictures[i].take() {
                let mut inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(display) = inner.display.as_mut() {
                    display.display(pic);
                }
            }
            if self.sem_acquired[i] {
                self.sem_acquired[i] = false;
                part.lock.post();
            }
        }
    }

    /// Closes all child displays, disables windows, and releases the splitter (`vlc_vidsplit_Close`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;

        for slot in &mut self.pictures {
            *slot = None;
        }
        for (i, acquired) in self.sem_acquired.iter_mut().enumerate() {
            if *acquired {
                *acquired = false;
                self.parts[i].lock.post();
            }
        }

        Self::close_parts(&mut self.parts, &self.shared);
    }

    fn close_parts(parts: &mut Vec<Arc<VidsplitPart>>, shared: &Arc<SplitterShared>) {
        for part in parts.drain(..) {
            part.lock.wait();
            let display = {
                let mut inner = part.inner.lock().unwrap_or_else(|e| e.into_inner());
                inner.display.take()
            };
            part.lock.post();

            drop(display);

            let window = {
                let mut w_guard = part.window.lock().unwrap_or_else(|e| e.into_inner());
                w_guard.take()
            };
            if let Some(w) = window {
                w.disable();
            }
        }

        let mut guard = shared.splitter.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
}

impl Drop for VidsplitDisplay {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[derive(Default)]
    struct MockState {
        displayed: Mutex<Vec<(usize, VlcTick, Vec<u8>)>>,
        resized_displays: Mutex<Vec<(usize, u32, u32)>>,
        disabled_windows: AtomicUsize,
        parent_mouse_events: Mutex<Vec<WindowMouseEvent>>,
        parent_keys: Mutex<Vec<u32>>,
        callbacks: Mutex<Vec<Arc<dyn WindowCallbacks>>>,
    }

    struct MockWindow {
        enabled: AtomicBool,
        fail_enable: bool,
        state: Arc<MockState>,
    }

    impl VlcWindow for MockWindow {
        fn enable(&self) -> VlcResult<()> {
            if self.fail_enable {
                return Err(VlcError::Generic("window enable failed".to_string()));
            }
            self.enabled.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn disable(&self) {
            if self.enabled.swap(false, Ordering::SeqCst) {
                self.state.disabled_windows.fetch_add(1, Ordering::SeqCst);
            }
        }

        fn send_mouse_event(&self, event: &WindowMouseEvent) {
            self.state.parent_mouse_events.lock().unwrap().push(*event);
        }

        fn report_key_press(&self, key: u32) {
            self.state.parent_keys.lock().unwrap().push(key);
        }
    }

    struct MockDisplay {
        index: usize,
        last_date: VlcTick,
        state: Arc<MockState>,
    }

    impl VoutDisplay for MockDisplay {
        fn prepare(
            &mut self,
            pic: Arc<Picture>,
            _subpic: Option<&RenderSubpicture>,
            date: VlcTick,
        ) -> Option<Arc<Picture>> {
            self.last_date = date;
            Some(pic)
        }

        fn display(&mut self, pic: Arc<Picture>) {
            self.state.displayed.lock().unwrap().push((
                self.index,
                self.last_date,
                pic.frame.data.clone(),
            ));
        }

        fn set_size(&mut self, width: u32, height: u32) {
            self.state
                .resized_displays
                .lock()
                .unwrap()
                .push((self.index, width, height));
        }
    }

    struct MockSplitter {
        outputs: Vec<VideoSplitterOutput>,
        fail_filter: bool,
    }

    impl VideoSplitter for MockSplitter {
        fn outputs(&self) -> &[VideoSplitterOutput] {
            &self.outputs
        }

        fn filter(
            &mut self,
            pictures: &mut [Option<Arc<Picture>>],
            pic: Arc<Picture>,
        ) -> VlcResult<()> {
            if self.fail_filter {
                return Err(VlcError::Generic("filter error".to_string()));
            }
            for (i, slot) in pictures.iter_mut().enumerate() {
                let mut out_pic = (*pic).clone();
                out_pic.frame.data.push(i as u8);
                *slot = Some(Arc::new(out_pic));
            }
            Ok(())
        }

        fn mouse(&mut self, output_idx: usize, event: &mut WindowMouseEvent) -> VlcResult<()> {
            event.x += (output_idx as i32) * 100;
            Ok(())
        }
    }

    struct MockHost {
        splitter_name: Option<String>,
        output_count: usize,
        fail_enable_at: Option<usize>,
        fail_display_at: Option<usize>,
        fail_filter: bool,
        next_window_idx: AtomicUsize,
        next_display_idx: AtomicUsize,
        state: Arc<MockState>,
    }

    impl MockHost {
        fn new(splitter_name: Option<&str>, output_count: usize) -> Self {
            Self {
                splitter_name: splitter_name.map(str::to_string),
                output_count,
                fail_enable_at: None,
                fail_display_at: None,
                fail_filter: false,
                next_window_idx: AtomicUsize::new(0),
                next_display_idx: AtomicUsize::new(0),
                state: Arc::new(MockState::default()),
            }
        }
    }

    impl VidsplitHost for MockHost {
        fn inherit_splitter_name(&self) -> Option<String> {
            self.splitter_name.clone()
        }

        fn load_splitter(&self, name: &str, fmt: &VideoFormat) -> VlcResult<Box<dyn VideoSplitter>> {
            if name == "bad" {
                return Err(VlcError::NotFound(name.to_string()));
            }
            let outputs = (0..self.output_count)
                .map(|i| {
                    let mut out_fmt = fmt.clone();
                    out_fmt.width /= 2;
                    VideoSplitterOutput {
                        fmt: out_fmt,
                        module_name: Some(format!("out{i}")),
                    }
                })
                .collect();
            Ok(Box::new(MockSplitter {
                outputs,
                fail_filter: self.fail_filter,
            }))
        }

        fn create_window(
            &self,
            _cfg: &WindowCfg,
            callbacks: Arc<dyn WindowCallbacks>,
        ) -> VlcResult<Arc<dyn VlcWindow>> {
            let idx = self.next_window_idx.fetch_add(1, Ordering::SeqCst);
            self.state.callbacks.lock().unwrap().push(callbacks);
            Ok(Arc::new(MockWindow {
                enabled: AtomicBool::new(false),
                fail_enable: self.fail_enable_at == Some(idx),
                state: Arc::clone(&self.state),
            }))
        }

        fn create_display(
            &self,
            _fmt: &VideoFormat,
            _ctx: Option<&VideoContext>,
            _cfg: &VoutDisplayCfg,
            _module_name: Option<&str>,
        ) -> VlcResult<Box<dyn VoutDisplay>> {
            let idx = self.next_display_idx.fetch_add(1, Ordering::SeqCst);
            if self.fail_display_at == Some(idx) {
                return Err(VlcError::Generic("display create failed".to_string()));
            }
            Ok(Box::new(MockDisplay {
                index: idx,
                last_date: VLC_TICK_INVALID,
                state: Arc::clone(&self.state),
            }))
        }
    }

    fn sample_format() -> VideoFormat {
        VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar: VlcRational::new(1, 1),
            orientation: VideoOrientation::Rotated90,
            ..VideoFormat::default()
        }
    }

    #[test]
    fn test_module_descriptor_and_default_size() {
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "splitter");
        assert_eq!(MODULE_DESCRIPTOR.splitter_var, "video-splitter");
        assert_eq!(MODULE_DESCRIPTOR.splitter_default, "none");

        let mut fmt = sample_format();
        fmt.sar = VlcRational::new(4, 3);
        let placement = VoutDisplayPlacement::default();
        assert_eq!(default_display_size(&fmt, &placement), (2560, 1080));

        let fixed = VoutDisplayPlacement {
            width: 800,
            height: 600,
            ..VoutDisplayPlacement::default()
        };
        assert_eq!(default_display_size(&fmt, &fixed), (800, 600));
    }

    #[test]
    fn test_open_rejects_windowed_or_missing_splitter() {
        let host = MockHost::new(Some("wall"), 2);
        let source = sample_format();
        let mut fmtp = source.clone();

        let windowed_cfg = VoutDisplayCfg {
            is_windowed: true,
            ..VoutDisplayCfg::default()
        };
        assert!(VidsplitDisplay::open(&host, &windowed_cfg, &source, &mut fmtp, None).is_err());

        let no_name_host = MockHost::new(None, 2);
        let cfg = VoutDisplayCfg::default_splitter();
        assert!(VidsplitDisplay::open(&no_name_host, &cfg, &source, &mut fmtp, None).is_err());
    }

    #[test]
    fn test_open_prepare_display_and_close_two_parts() {
        let host = MockHost::new(Some("wall"), 2);
        let source = sample_format();
        let mut fmtp = source.clone();
        let cfg = VoutDisplayCfg::default_splitter();

        let mut vd = VidsplitDisplay::open(&host, &cfg, &source, &mut fmtp, None).unwrap();
        assert_eq!(vd.part_count(), 2);
        assert_eq!(fmtp.orientation, VideoOrientation::Normal);
        assert_eq!(vd.splitter_format().orientation, VideoOrientation::Normal);

        let pic = Arc::new(Picture::new(source, vec![42]));
        vd.prepare(Arc::clone(&pic), None, 123_456);
        vd.display(Some(&pic));

        let displayed = host.state.displayed.lock().unwrap();
        assert_eq!(displayed.len(), 2);
        assert_eq!(displayed[0], (0, 123_456, vec![42, 0]));
        assert_eq!(displayed[1], (1, 123_456, vec![42, 1]));
        drop(displayed);

        vd.close();
        assert_eq!(host.state.disabled_windows.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn test_window_callbacks_resize_mouse_keyboard_and_close() {
        let host = MockHost::new(Some("clone"), 2);
        let parent_win = Arc::new(MockWindow {
            enabled: AtomicBool::new(true),
            fail_enable: false,
            state: Arc::clone(&host.state),
        });
        let source = sample_format();
        let mut fmtp = source.clone();
        let cfg = VoutDisplayCfg {
            window: Some(parent_win),
            is_windowed: false,
            display: VoutDisplayPlacement::default(),
        };

        let mut vd = VidsplitDisplay::open(&host, &cfg, &source, &mut fmtp, None).unwrap();
        let cbs = host.state.callbacks.lock().unwrap().clone();
        assert_eq!(cbs.len(), 2);

        let acked = Arc::new(Mutex::new(None));
        let acked_clone = Arc::clone(&acked);
        cbs[1].resized(
            640,
            480,
            Some(&move |w, h| {
                *acked_clone.lock().unwrap() = Some((w, h));
            }),
        );
        assert_eq!(vd.part(1).unwrap().size(), (640, 480));
        assert_eq!(*acked.lock().unwrap(), Some((640, 480)));
        assert_eq!(*host.state.resized_displays.lock().unwrap(), vec![(1, 640, 480)]);

        cbs[1].mouse_event(&WindowMouseEvent {
            event_type: WindowMouseEventType::Press,
            x: 15,
            y: 25,
            button_mask: 1,
        });
        let mouse_events = host.state.parent_mouse_events.lock().unwrap();
        assert_eq!(mouse_events.len(), 1);
        assert_eq!(mouse_events[0].x, 115);
        assert_eq!(mouse_events[0].y, 25);
        drop(mouse_events);

        cbs[0].keyboard_event(0x20);
        assert_eq!(*host.state.parent_keys.lock().unwrap(), vec![0x20]);

        cbs[0].closed();
        assert!(!vd.part(0).unwrap().has_display());
        assert!(vd.part(1).unwrap().has_display());

        let pic = Arc::new(Picture::new(source, vec![9]));
        vd.prepare(Arc::clone(&pic), None, 500);
        vd.display(Some(&pic));
        let displayed = host.state.displayed.lock().unwrap();
        assert_eq!(displayed.len(), 1);
        assert_eq!(displayed[0].0, 1);
    }

    #[test]
    fn test_open_rollback_on_failure_and_filter_error() {
        let mut host = MockHost::new(Some("wall"), 2);
        host.fail_display_at = Some(1);
        let source = sample_format();
        let mut fmtp = source.clone();
        let cfg = VoutDisplayCfg::default_splitter();

        let err = VidsplitDisplay::open(&host, &cfg, &source, &mut fmtp, None);
        assert!(err.is_err());
        assert_eq!(host.state.disabled_windows.load(Ordering::SeqCst), 2);

        let mut win_fail_host = MockHost::new(Some("wall"), 2);
        win_fail_host.fail_enable_at = Some(1);
        assert!(VidsplitDisplay::open(&win_fail_host, &cfg, &source, &mut fmtp, None).is_err());
        assert_eq!(win_fail_host.state.disabled_windows.load(Ordering::SeqCst), 1);

        let mut filter_fail_host = MockHost::new(Some("wall"), 2);
        filter_fail_host.fail_filter = true;
        let mut vd = VidsplitDisplay::open(&filter_fail_host, &cfg, &source, &mut fmtp, None).unwrap();
        let pic = Arc::new(Picture::new(source, vec![1, 2, 3]));
        vd.prepare(Arc::clone(&pic), None, 777);
        vd.display(Some(&pic));
        assert!(filter_fail_host.state.displayed.lock().unwrap().is_empty());
        vd.close();
    }
}
