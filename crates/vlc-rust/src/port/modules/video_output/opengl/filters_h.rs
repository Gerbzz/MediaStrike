//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/filters.h`
//! (OpenGL filter chain management interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/opengl/filters.h`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic failure status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Maximum number of picture planes (`PICTURE_PLANE_MAX` from `vlc_picture.h`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Default RGBA chroma fourcc (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// Video picture orientation (`enum video_orientation_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_TOP_LEFT` / `ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_TOP_RIGHT` / `ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_BOTTOM_LEFT` / `ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_BOTTOM_RIGHT` / `ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_LEFT_TOP` / `ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_LEFT_BOTTOM` / `ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_RIGHT_TOP` / `ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_RIGHT_BOTTOM` / `ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;

    /// Returns `true` when the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Returns `true` when the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        (self as u8).count_ones() % 2 == 1
    }

    /// Converts an EXIF orientation tag (1..=8) to [`VideoOrientation`].
    pub const fn from_exif(exif: u8) -> Option<Self> {
        match exif {
            1 => Some(Self::TopLeft),
            2 => Some(Self::TopRight),
            3 => Some(Self::BottomRight),
            4 => Some(Self::BottomLeft),
            5 => Some(Self::LeftTop),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            8 => Some(Self::LeftBottom),
            _ => None,
        }
    }
}

/// Texture dimensions in pixels (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

impl VlcGlTexSize {
    /// Creates a new texture size.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both dimensions are strictly positive.
    pub const fn is_non_zero(self) -> bool {
        self.width > 0 && self.height > 0
    }
}

/// Single option entry in a VLC module config chain (`config_chain_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Pure-Rust representation of `config_chain_t` passed to OpenGL filter modules.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ConfigChain {
    pub items: Vec<ConfigChainItem>,
}

impl ConfigChain {
    /// Creates an empty configuration chain.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a key-value option to the chain.
    pub fn push(&mut self, name: impl Into<String>, value: Option<String>) {
        self.items.push(ConfigChainItem {
            name: name.into(),
            value,
        });
    }

    /// Looks up the first matching option value by name.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|item| item.name == name)
            .and_then(|item| item.value.as_deref())
    }
}

/// Minimal OpenGL context descriptor (`struct vlc_gl_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlContext {
    pub name: String,
    pub version_major: u32,
    pub is_gles: bool,
    pub vars: HashMap<String, VlcValue>,
}

impl Default for VlcGlContext {
    fn default() -> Self {
        Self {
            name: String::from("opengl"),
            version_major: 3,
            is_gles: false,
            vars: HashMap::new(),
        }
    }
}

impl VlcGlContext {
    /// Creates a new OpenGL context descriptor.
    pub fn new(name: impl Into<String>, version_major: u32, is_gles: bool) -> Self {
        Self {
            name: name.into(),
            version_major,
            is_gles,
            vars: HashMap::new(),
        }
    }
}

/// OpenGL API capability descriptor (`struct vlc_gl_api`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlApi {
    /// Highest GLSL version supported by the API.
    pub glsl_version: i32,
    /// `true` if the current API is OpenGL ES.
    pub is_gles: bool,
    /// Multisampling support for anti-aliasing.
    pub supports_multisample: bool,
    /// `sampler3D` feature and syntax support.
    pub supports_sampler_3d: bool,
    /// Major GL/GLES version (used to determine `glBlitFramebuffer` support).
    pub version_major: u32,
}

impl Default for VlcGlApi {
    fn default() -> Self {
        Self {
            glsl_version: 330,
            is_gles: false,
            supports_multisample: true,
            supports_sampler_3d: true,
            version_major: 3,
        }
    }
}

/// OpenGL picture interop descriptor (`struct vlc_gl_interop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlInterop {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub plane_count: usize,
}

impl Default for VlcGlInterop {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_RGBA,
            visible_width: 1920,
            visible_height: 1080,
            plane_count: 1,
        }
    }
}

impl VlcGlInterop {
    /// Creates a new interop descriptor with validated plane count.
    pub fn new(chroma: VlcFourcc, visible_width: u32, visible_height: u32, plane_count: usize) -> Self {
        Self {
            chroma,
            visible_width,
            visible_height,
            plane_count: plane_count.clamp(1, PICTURE_PLANE_MAX),
        }
    }
}

/// Input picture uploaded to the filter chain (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub date: VlcTick,
    pub chroma: VlcFourcc,
    pub size: VlcGlTexSize,
    pub planes: Vec<Vec<u8>>,
    pub dovi_rpu: Option<Vec<u8>>,
}

impl VlcGlPicture {
    /// Creates a new input picture with the given timestamp and dimensions.
    pub fn new(date: VlcTick, chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            date,
            chroma,
            size: VlcGlTexSize::new(width, height),
            planes: Vec::new(),
            dovi_rpu: None,
        }
    }
}

/// Per-frame metadata passed to a filter's draw callback (`struct vlc_gl_input_meta`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub has_dovi: bool,
    pub orientation: VideoOrientation,
}

impl Default for VlcGlInputMeta {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            plane: 0,
            has_dovi: false,
            orientation: VideoOrientation::NORMAL,
        }
    }
}

/// Filter execution configuration (`struct vlc_gl_filter::config`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFilterConfig {
    /// Operates on individual input planes rather than converted RGBA.
    pub filter_planes: bool,
    /// Draws over the input picture without reading it.
    pub blend: bool,
    /// Requested MSAA sample level (0 disables multisampling).
    pub msaa_level: u32,
    /// Output is flattened to 2D.
    pub flat_output: bool,
}

/// Unique handle identifying an appended filter in [`VlcGlFilters`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcGlFilterId(pub u64);

/// Read-only snapshot of filter properties passed to [`VlcGlFilterOps`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlFilterInfo {
    pub id: VlcGlFilterId,
    pub name: String,
    pub config: VlcGlFilterConfig,
    pub size_in: VlcGlTexSize,
    pub size_out: VlcGlTexSize,
    pub size_default: VlcGlTexSize,
    pub plane_count: usize,
}

/// Behavioral callbacks for an OpenGL filter (`struct vlc_gl_filter_ops`).
pub trait VlcGlFilterOps: fmt::Debug {
    /// Draw the filter output for `pic` (or `None` for blend subfilters) with `meta`.
    fn draw(
        &mut self,
        filter: &VlcGlFilterInfo,
        pic: Option<&VlcGlPicture>,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()>;

    /// Adapt a responsive filter's output size (`request_output_size`).
    ///
    /// Returns `None` if the filter does not support dynamic output resizing,
    /// `Some(Ok(()))` if accepted, or `Some(Err(...))` if rejected.
    fn request_output_size(
        &mut self,
        _filter: &VlcGlFilterInfo,
        _size_out: &mut VlcGlTexSize,
        _optimal_in: &mut VlcGlTexSize,
    ) -> Option<VlcResult<()>> {
        None
    }

    /// Notify the filter that the upstream filter's output size changed.
    fn on_input_size_change(&mut self, _filter: &VlcGlFilterInfo, _size: VlcGlTexSize) {}
}

/// Default built-in OpenGL filter implementation used when loading standard filters.
#[derive(Debug, Default)]
pub struct DefaultGlFilterOps {
    pub responsive: bool,
    pub draw_calls: u64,
    pub last_meta: Option<VlcGlInputMeta>,
    pub input_size_notifications: Vec<VlcGlTexSize>,
}

impl DefaultGlFilterOps {
    pub fn new(responsive: bool) -> Self {
        Self {
            responsive,
            draw_calls: 0,
            last_meta: None,
            input_size_notifications: Vec::new(),
        }
    }
}

impl VlcGlFilterOps for DefaultGlFilterOps {
    fn draw(
        &mut self,
        _filter: &VlcGlFilterInfo,
        _pic: Option<&VlcGlPicture>,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()> {
        self.draw_calls += 1;
        self.last_meta = Some(meta.clone());
        Ok(())
    }

    fn request_output_size(
        &mut self,
        _filter: &VlcGlFilterInfo,
        size_out: &mut VlcGlTexSize,
        _optimal_in: &mut VlcGlTexSize,
    ) -> Option<VlcResult<()>> {
        if !self.responsive {
            return None;
        }
        if !size_out.is_non_zero() {
            return Some(Err(VlcError::InvalidArg(String::from(
                "output size must be non-zero",
            ))));
        }
        Some(Ok(()))
    }

    fn on_input_size_change(&mut self, _filter: &VlcGlFilterInfo, size: VlcGlTexSize) {
        self.input_size_notifications.push(size);
    }
}

/// An OpenGL filter instance (`struct vlc_gl_filter`).
#[derive(Debug)]
pub struct VlcGlFilter {
    pub id: VlcGlFilterId,
    pub name: String,
    pub config: VlcGlFilterConfig,
    pub size_in: VlcGlTexSize,
    pub size_out: VlcGlTexSize,
    pub size_default: VlcGlTexSize,
    pub plane_count: usize,
    pub has_picture: bool,
    pub has_output_framebuffer: bool,
    pub blend_subfilters: Vec<VlcGlFilter>,
    pub draw_count: u64,
    pub last_draw_meta: Option<VlcGlInputMeta>,
    pub ops: Box<dyn VlcGlFilterOps>,
}

impl VlcGlFilter {
    /// Returns a read-only [`VlcGlFilterInfo`] snapshot of this filter's state.
    pub fn info(&self) -> VlcGlFilterInfo {
        VlcGlFilterInfo {
            id: self.id,
            name: self.name.clone(),
            config: self.config,
            size_in: self.size_in,
            size_out: self.size_out,
            size_default: self.size_default,
            plane_count: self.plane_count,
        }
    }
}

/// Output viewport rectangle (`struct vlc_gl_filters_viewport`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlFiltersViewport {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Module specification produced by [`VlcGlFilterLoader`] when instantiating a filter.
#[derive(Debug)]
pub struct VlcGlFilterModuleSpec {
    pub config: VlcGlFilterConfig,
    pub size_out: VlcGlTexSize,
    pub ops: Box<dyn VlcGlFilterOps>,
}

/// Factory trait for loading OpenGL filter modules by name and configuration.
pub trait VlcGlFilterLoader: fmt::Debug {
    /// Loads a filter module with the given input format size and config chain.
    fn load(
        &self,
        name: &str,
        config: Option<&ConfigChain>,
        size_in: VlcGlTexSize,
    ) -> VlcResult<VlcGlFilterModuleSpec>;
}

/// Default module loader recognizing `"draw"`, `"renderer"`, and config-driven filters.
#[derive(Debug, Default, Copy, Clone)]
pub struct BuiltinGlFilterLoader;

impl VlcGlFilterLoader for BuiltinGlFilterLoader {
    fn load(
        &self,
        name: &str,
        config: Option<&ConfigChain>,
        size_in: VlcGlTexSize,
    ) -> VlcResult<VlcGlFilterModuleSpec> {
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg(String::from(
                "filter name must not be empty",
            )));
        }

        let parse_bool = |key: &str| -> bool {
            config
                .and_then(|c| c.get(key))
                .map(|v| matches!(v, "1" | "true" | "TRUE" | "yes"))
                .unwrap_or(false)
        };
        let parse_u32 = |key: &str| -> u32 {
            config
                .and_then(|c| c.get(key))
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0)
        };

        let blend = parse_bool("blend") || name == "logo" || name == "blend";
        let filter_planes = parse_bool("filter_planes") || name == "deinterlace";
        let msaa_level = parse_u32("msaa_level");
        let flat_output = parse_bool("flat_output") || name == "renderer";
        let responsive = parse_bool("responsive") || name == "renderer";

        Ok(VlcGlFilterModuleSpec {
            config: VlcGlFilterConfig {
                filter_planes,
                blend,
                msaa_level,
                flat_output,
            },
            size_out: size_in,
            ops: Box::new(DefaultGlFilterOps::new(responsive)),
        })
    }
}

/// OpenGL filter chain (`struct vlc_gl_filters`).
#[derive(Debug)]
pub struct VlcGlFilters {
    pub gl: VlcGlContext,
    pub api: VlcGlApi,
    pub interop: VlcGlInterop,
    pub orientation: VideoOrientation,
    pub viewport: VlcGlFiltersViewport,
    pub can_blit: bool,
    pub framebuffers_initialized: bool,
    pub last_pic: Option<VlcGlPicture>,
    pub filters: Vec<VlcGlFilter>,
    next_filter_id: u64,
    loader: Box<dyn VlcGlFilterLoader>,
}

impl VlcGlFilters {
    /// Creates a new OpenGL filter chain (`vlc_gl_filters_New`).
    pub fn new(
        gl: VlcGlContext,
        api: VlcGlApi,
        interop: VlcGlInterop,
        orientation: VideoOrientation,
    ) -> Self {
        Self::with_loader(gl, api, interop, orientation, Box::new(BuiltinGlFilterLoader))
    }

    /// Creates a new OpenGL filter chain with a custom module loader.
    pub fn with_loader(
        gl: VlcGlContext,
        api: VlcGlApi,
        interop: VlcGlInterop,
        orientation: VideoOrientation,
        loader: Box<dyn VlcGlFilterLoader>,
    ) -> Self {
        let can_blit = api.version_major.max(gl.version_major) >= 3;
        Self {
            gl,
            api,
            interop,
            orientation,
            viewport: VlcGlFiltersViewport::default(),
            can_blit,
            framebuffers_initialized: false,
            last_pic: None,
            filters: Vec::new(),
            next_filter_id: 1,
            loader,
        }
    }

    fn alloc_id(&mut self) -> VlcGlFilterId {
        let id = VlcGlFilterId(self.next_filter_id);
        self.next_filter_id += 1;
        id
    }

    fn create_filter(
        &mut self,
        prev_idx: Option<usize>,
        name: &str,
        config: Option<&ConfigChain>,
    ) -> VlcResult<VlcGlFilter> {
        let (size_in, plane_count) = match prev_idx {
            None => (
                VlcGlTexSize::new(self.interop.visible_width, self.interop.visible_height),
                self.interop.plane_count,
            ),
            Some(idx) => {
                let prev = &self.filters[idx];
                let planes = if prev.config.filter_planes {
                    prev.plane_count
                } else {
                    1
                };
                (prev.size_out, planes)
            }
        };

        let spec = self.loader.load(name, config, size_in)?;

        if spec.config.filter_planes && spec.config.blend {
            return Err(VlcError::InvalidArg(String::from(
                "a filter operating on planes may not blend",
            )));
        }
        if spec.config.filter_planes && spec.config.msaa_level > 0 {
            return Err(VlcError::InvalidArg(String::from(
                "a filter operating on planes may not use MSAA",
            )));
        }
        if spec.config.blend && spec.size_out != size_in {
            return Err(VlcError::InvalidArg(String::from(
                "a blend filter may not change its output size",
            )));
        }

        let id = self.alloc_id();
        Ok(VlcGlFilter {
            id,
            name: String::from(name),
            config: spec.config,
            size_in,
            size_out: spec.size_out,
            size_default: spec.size_out,
            plane_count: if spec.config.filter_planes {
                plane_count
            } else {
                1
            },
            has_picture: false,
            has_output_framebuffer: false,
            blend_subfilters: Vec::new(),
            draw_count: 0,
            last_draw_meta: None,
            ops: spec.ops,
        })
    }

    /// Creates and appends a filter to the filter chain (`vlc_gl_filters_Append`).
    ///
    /// Returns an error if [`Self::init_framebuffers`] has already been called.
    pub fn append(
        &mut self,
        name: &str,
        config: Option<&ConfigChain>,
    ) -> VlcResult<VlcGlFilterId> {
        if self.framebuffers_initialized {
            return Err(VlcError::Generic(String::from(
                "cannot append filter after framebuffers are initialized",
            )));
        }

        let prev_idx = self.filters.len().checked_sub(1);
        let candidate = self.create_filter(prev_idx, name, config)?;
        let id = candidate.id;

        if candidate.config.blend {
            let needs_draw = match self.filters.last() {
                None => true,
                Some(prev) => prev.config.filter_planes,
            };
            if needs_draw {
                self.append("draw", None)?;
                // Re-validate size_in against the newly inserted draw filter.
                let draw_out = self.filters.last().map(|f| f.size_out).unwrap_or(candidate.size_in);
                let mut adjusted = candidate;
                adjusted.size_in = draw_out;
                adjusted.size_out = draw_out;
                adjusted.size_default = draw_out;
                self.filters
                    .last_mut()
                    .ok_or_else(|| VlcError::Generic(String::from("missing draw filter")))?
                    .blend_subfilters
                    .push(adjusted);
            } else {
                self.filters
                    .last_mut()
                    .ok_or_else(|| VlcError::Generic(String::from("missing parent filter")))?
                    .blend_subfilters
                    .push(candidate);
            }
        } else {
            self.filters.push(candidate);
        }

        Ok(id)
    }

    /// Replaces an existing non-blend filter in place (`vlc_gl_filters_Replace`),
    /// preserving its attached blend subfilters.
    pub fn replace(
        &mut self,
        filter_id: VlcGlFilterId,
        name: &str,
        config: Option<&ConfigChain>,
    ) -> VlcResult<VlcGlFilterId> {
        let idx = self
            .filters
            .iter()
            .position(|f| f.id == filter_id)
            .ok_or(VlcError::NotFound(format!("filter id {}", filter_id.0)))?;

        if self.filters[idx].config.blend {
            return Err(VlcError::InvalidArg(String::from(
                "cannot replace a blend filter directly",
            )));
        }

        let prev_idx = idx.checked_sub(1);
        let mut new_filter = self.create_filter(prev_idx, name, config)?;
        if new_filter.config.blend {
            return Err(VlcError::InvalidArg(String::from(
                "cannot replace a non-blend filter with a blend filter",
            )));
        }

        new_filter.has_output_framebuffer = self.filters[idx].has_output_framebuffer;
        let old_subfilters = std::mem::take(&mut self.filters[idx].blend_subfilters);
        new_filter.blend_subfilters = old_subfilters;

        let new_id = new_filter.id;
        self.filters[idx] = new_filter;
        Ok(new_id)
    }

    /// Initializes framebuffers for all appended filters (`vlc_gl_filters_InitFramebuffers`).
    ///
    /// Resolves group MSAA levels, inserts a trailing `"draw"` filter if the last
    /// filter uses MSAA or operates on planes, and seals the chain against further
    /// `append` calls.
    pub fn init_framebuffers(&mut self) -> VlcResult<()> {
        if self.filters.is_empty() {
            return Err(VlcError::Generic(String::from(
                "filter chain must contain at least one filter",
            )));
        }
        if self.framebuffers_initialized {
            return Err(VlcError::Generic(String::from(
                "framebuffers already initialized",
            )));
        }

        let msaa_supported = self.can_blit && self.api.supports_multisample;
        for filter in &mut self.filters {
            let mut msaa_level = 0;
            if msaa_supported {
                msaa_level = filter.config.msaa_level;
                for sub in &filter.blend_subfilters {
                    if sub.config.msaa_level > msaa_level {
                        msaa_level = sub.config.msaa_level;
                    }
                }
            }
            filter.config.msaa_level = msaa_level;
            for sub in &mut filter.blend_subfilters {
                sub.config.msaa_level = msaa_level;
            }
        }

        let insert_draw = match self.filters.last() {
            Some(last) => last.config.msaa_level > 0 || last.config.filter_planes,
            None => false,
        };
        if insert_draw {
            self.append("draw", None)?;
        }

        let len = self.filters.len();
        for (idx, filter) in self.filters.iter_mut().enumerate() {
            let is_last = idx + 1 == len;
            filter.has_output_framebuffer = !is_last;
        }

        self.framebuffers_initialized = true;
        Ok(())
    }

    /// Updates the input picture passed to the first filter (`vlc_gl_filters_UpdatePicture`).
    pub fn update_picture(&mut self, picture: VlcGlPicture) -> VlcResult<()> {
        let first = self.filters.first_mut().ok_or_else(|| {
            VlcError::Generic(String::from("cannot update picture on empty filter chain"))
        })?;
        first.has_picture = true;
        self.last_pic = Some(picture);
        Ok(())
    }

    /// Executes all filters in the chain (`vlc_gl_filters_Draw`).
    pub fn draw(&mut self) -> VlcResult<()> {
        if self.filters.is_empty() {
            return Err(VlcError::Generic(String::from(
                "cannot draw an empty filter chain",
            )));
        }
        if !self.framebuffers_initialized {
            return Err(VlcError::Generic(String::from(
                "framebuffers must be initialized before drawing",
            )));
        }

        let pts = self
            .last_pic
            .as_ref()
            .map(|p| p.date)
            .unwrap_or(VLC_TICK_INVALID);
        let has_dovi = self
            .last_pic
            .as_ref()
            .and_then(|p| p.dovi_rpu.as_ref())
            .is_some();

        let len = self.filters.len();
        let orientation = self.orientation;
        let first_pic = self.last_pic.clone();

        for idx in 0..len {
            let is_last = idx + 1 == len;
            let filter_info = self.filters[idx].info();
            let pic_arg = if idx == 0 { first_pic.as_ref() } else { None };
            if idx > 0 {
                self.filters[idx].has_picture = true;
            }

            if filter_info.config.filter_planes {
                for plane in 0..filter_info.plane_count {
                    let meta = VlcGlInputMeta {
                        pts,
                        plane: plane as u32,
                        has_dovi,
                        orientation: VideoOrientation::NORMAL,
                    };
                    let filter = &mut self.filters[idx];
                    filter.ops.draw(&filter_info, pic_arg, &meta)?;
                    filter.draw_count += 1;
                    filter.last_draw_meta = Some(meta);
                }
            } else {
                let meta = VlcGlInputMeta {
                    pts,
                    plane: 0,
                    has_dovi,
                    orientation: if is_last {
                        orientation
                    } else {
                        VideoOrientation::NORMAL
                    },
                };
                let filter = &mut self.filters[idx];
                filter.ops.draw(&filter_info, pic_arg, &meta)?;
                filter.draw_count += 1;
                filter.last_draw_meta = Some(meta.clone());

                for sub in &mut filter.blend_subfilters {
                    let sub_info = sub.info();
                    sub.ops.draw(&sub_info, None, &meta)?;
                    sub.draw_count += 1;
                    sub.last_draw_meta = Some(meta.clone());
                }
            }
        }

        Ok(())
    }

    /// Sets the output viewport rectangle (`vlc_gl_filters_SetViewport`).
    pub fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = VlcGlFiltersViewport {
            x,
            y,
            width,
            height,
        };
    }

    /// Propagates a requested output size backwards through responsive filters
    /// (`vlc_gl_filters_SetOutputSize`).
    pub fn set_output_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let mut resized = false;
        let mut req = VlcGlTexSize::new(width, height);
        let mut has_next = false;

        let len = self.filters.len();
        for idx in (0..len).rev() {
            let filter_info = self.filters[idx].info();
            let mut optimal_in = VlcGlTexSize::default();

            let res = self.filters[idx]
                .ops
                .request_output_size(&filter_info, &mut req, &mut optimal_in);
            match res {
                Some(Ok(())) => {}
                _ => break,
            }

            self.filters[idx].size_out = req;
            resized = true;

            if has_next {
                let next_idx = idx + 1;
                let next_info = self.filters[next_idx].info();
                self.filters[next_idx]
                    .ops
                    .on_input_size_change(&next_info, req);
            }

            if idx == 0 {
                break;
            }

            req = if optimal_in.is_non_zero() {
                optimal_in
            } else {
                self.filters[idx - 1].size_default
            };
            has_next = true;
        }

        if resized {
            Ok(())
        } else {
            Err(VlcError::Generic(String::from(
                "no filter accepted the output size change",
            )))
        }
    }

    /// Looks up a main or blend filter by its [`VlcGlFilterId`].
    pub fn get_filter(&self, id: VlcGlFilterId) -> Option<&VlcGlFilter> {
        for filter in &self.filters {
            if filter.id == id {
                return Some(filter);
            }
            if let Some(sub) = filter.blend_subfilters.iter().find(|s| s.id == id) {
                return Some(sub);
            }
        }
        None
    }
}

/// C-compatible alias for [`VlcGlFilters::new`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_New(
    gl: VlcGlContext,
    api: VlcGlApi,
    interop: VlcGlInterop,
    orientation: VideoOrientation,
) -> Box<VlcGlFilters> {
    Box::new(VlcGlFilters::new(gl, api, interop, orientation))
}

/// C-compatible alias deleting a heap-allocated [`VlcGlFilters`] chain.
#[allow(non_snake_case)]
pub fn vlc_gl_filters_Delete(filters: Box<VlcGlFilters>) {
    drop(filters);
}

/// C-compatible alias for [`VlcGlFilters::append`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_Append(
    filters: &mut VlcGlFilters,
    name: &str,
    config: Option<&ConfigChain>,
) -> VlcResult<VlcGlFilterId> {
    filters.append(name, config)
}

/// C-compatible alias for [`VlcGlFilters::replace`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_Replace(
    filters: &mut VlcGlFilters,
    filter: VlcGlFilterId,
    name: &str,
    config: Option<&ConfigChain>,
) -> VlcResult<VlcGlFilterId> {
    filters.replace(filter, name, config)
}

/// C-compatible alias for [`VlcGlFilters::init_framebuffers`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_InitFramebuffers(filters: &mut VlcGlFilters) -> i32 {
    match filters.init_framebuffers() {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

/// C-compatible alias for [`VlcGlFilters::update_picture`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_UpdatePicture(
    filters: &mut VlcGlFilters,
    picture: VlcGlPicture,
) -> i32 {
    match filters.update_picture(picture) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

/// C-compatible alias for [`VlcGlFilters::draw`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_Draw(filters: &mut VlcGlFilters) -> i32 {
    match filters.draw() {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

/// C-compatible alias for [`VlcGlFilters::set_viewport`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_SetViewport(
    filters: &mut VlcGlFilters,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    filters.set_viewport(x, y, width, height);
}

/// C-compatible alias for [`VlcGlFilters::set_output_size`].
#[allow(non_snake_case)]
pub fn vlc_gl_filters_SetOutputSize(
    filters: &mut VlcGlFilters,
    width: u32,
    height: u32,
) -> i32 {
    match filters.set_output_size(width, height) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_filters(orientation: VideoOrientation) -> Box<VlcGlFilters> {
        vlc_gl_filters_New(
            VlcGlContext::default(),
            VlcGlApi::default(),
            VlcGlInterop::new(VLC_CODEC_RGBA, 1280, 720, 1),
            orientation,
        )
    }

    #[test]
    fn blend_auto_inserts_draw_and_seals_on_init() {
        let mut filters = make_test_filters(VideoOrientation::NORMAL);
        let logo_id = vlc_gl_filters_Append(&mut filters, "logo", None).unwrap();

        // Blend-first chain must auto-insert a leading "draw" filter.
        assert_eq!(filters.filters.len(), 1);
        assert_eq!(filters.filters[0].name, "draw");
        assert_eq!(filters.filters[0].blend_subfilters.len(), 1);
        assert_eq!(filters.filters[0].blend_subfilters[0].id, logo_id);

        assert_eq!(vlc_gl_filters_InitFramebuffers(&mut filters), VLC_SUCCESS);
        assert!(filters.framebuffers_initialized);
        // Appending after InitFramebuffers must fail.
        assert!(vlc_gl_filters_Append(&mut filters, "renderer", None).is_err());
        vlc_gl_filters_Delete(filters);
    }

    #[test]
    fn msaa_trailing_filter_appends_resolve_draw() {
        let mut filters = make_test_filters(VideoOrientation::ROTATED_90);
        let mut cfg = ConfigChain::new();
        cfg.push("msaa_level", Some(String::from("4")));

        let main_id = vlc_gl_filters_Append(&mut filters, "draw", None).unwrap();
        let mut blend_cfg = cfg.clone();
        blend_cfg.push("blend", Some(String::from("true")));
        let sub_id = vlc_gl_filters_Append(&mut filters, "logo", Some(&blend_cfg)).unwrap();

        assert_eq!(vlc_gl_filters_InitFramebuffers(&mut filters), VLC_SUCCESS);
        // Trailing MSAA group causes an automatic msaa_level=0 "draw" pass at the end.
        assert_eq!(filters.filters.len(), 2);
        assert_eq!(filters.get_filter(main_id).unwrap().config.msaa_level, 4);
        assert_eq!(filters.get_filter(sub_id).unwrap().config.msaa_level, 4);
        assert!(filters.filters[0].has_output_framebuffer);
        assert!(!filters.filters[1].has_output_framebuffer);
        assert_eq!(filters.filters[1].config.msaa_level, 0);
    }

    #[test]
    fn update_picture_draw_viewport_and_replace() {
        let mut filters = make_test_filters(VideoOrientation::ROTATED_180);
        let draw_id = vlc_gl_filters_Append(&mut filters, "draw", None).unwrap();
        let _logo_id = vlc_gl_filters_Append(&mut filters, "logo", None).unwrap();
        let renderer_id = vlc_gl_filters_Append(&mut filters, "renderer", None).unwrap();

        // Replace first filter while preserving its blend subfilter.
        let replaced_id = vlc_gl_filters_Replace(&mut filters, draw_id, "draw", None).unwrap();
        assert_ne!(replaced_id, draw_id);
        assert_eq!(filters.filters[0].blend_subfilters.len(), 1);

        assert_eq!(vlc_gl_filters_InitFramebuffers(&mut filters), VLC_SUCCESS);
        vlc_gl_filters_SetViewport(&mut filters, 10, 20, 640, 360);
        assert_eq!(
            filters.viewport,
            VlcGlFiltersViewport {
                x: 10,
                y: 20,
                width: 640,
                height: 360,
            }
        );

        let mut pic = VlcGlPicture::new(vlc_tick_from_ms(42), VLC_CODEC_RGBA, 1280, 720);
        pic.dovi_rpu = Some(vec![0xDE, 0xAD]);
        assert_eq!(vlc_gl_filters_UpdatePicture(&mut filters, pic), VLC_SUCCESS);
        assert_eq!(vlc_gl_filters_Draw(&mut filters), VLC_SUCCESS);

        // Last filter receives the chain orientation; non-last receives NORMAL.
        let first_meta = filters.filters[0].last_draw_meta.as_ref().unwrap();
        let last_meta = filters.get_filter(renderer_id).unwrap().last_draw_meta.as_ref().unwrap();
        assert_eq!(first_meta.orientation, VideoOrientation::NORMAL);
        assert_eq!(last_meta.orientation, VideoOrientation::ROTATED_180);
        assert!(last_meta.has_dovi);
        assert_eq!(last_meta.pts, vlc_tick_from_ms(42));
    }

    #[test]
    fn set_output_size_propagates_to_responsive_filter() {
        let mut filters = make_test_filters(VideoOrientation::NORMAL);
        vlc_gl_filters_Append(&mut filters, "draw", None).unwrap();
        let renderer_id = vlc_gl_filters_Append(&mut filters, "renderer", None).unwrap();

        assert_eq!(
            vlc_gl_filters_SetOutputSize(&mut filters, 1920, 1080),
            VLC_SUCCESS
        );
        assert_eq!(
            filters.get_filter(renderer_id).unwrap().size_out,
            VlcGlTexSize::new(1920, 1080)
        );
        assert_eq!(
            vlc_gl_filters_SetOutputSize(&mut filters, 0, 1080),
            VLC_EGENERIC
        );
    }
}
