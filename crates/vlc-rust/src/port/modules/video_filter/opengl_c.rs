//! Pure-Rust port of `videolan/vlc` `modules/video_filter/opengl.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_filter/opengl.c` (OpenGL video filter executor)
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), as distributed by VideoLAN.
//!
//! This module implements the VLC `filter_t` wrapper that hosts an offscreen OpenGL /
//! OpenGL ES 2 context, initializes `vlc_gl_api` and `vlc_gl_interop`, parses the
//! `opengl-filter` module chain (`config_ChainCreate` / `config_ChainParse`), appends
//! `draw{vflip}` when the offscreen surface reports `ORIENT_VFLIPPED`, initializes
//! framebuffers and viewport, and processes video frames through the OpenGL filter chain.

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration option prefix (`OPENGL_CFG_PREFIX`).
pub const OPENGL_CFG_PREFIX: &str = "opengl-";

/// Recognized chain options (`opengl_options[]`).
pub const OPENGL_OPTIONS: &[&str] = &["filter", "gl", "gles"];

/// Module descriptor constants from `vlc_module_begin()` / `vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "opengl";
pub const MODULE_DESCRIPTION: &str = "Opengl filter executor";
pub const MODULE_SHORTCUT: &str = "opengl";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

pub const FILTER_LIST_OPT: &str = "opengl-filter";
pub const FILTER_LIST_CAPABILITY: &str = "opengl filter";
pub const FILTER_LIST_TEXT: &str = "OpenGL filter";
pub const FILTER_LIST_LONGTEXT: &str = "List of OpenGL filters to execute";

pub const GL_PROVIDER_OPT: &str = "opengl-gl";
pub const GL_PROVIDER_CAPABILITY: &str = "opengl offscreen";
pub const GL_PROVIDER_TEXT: &str = "OpenGL provider";
pub const GL_PROVIDER_LONGTEXT: &str = "OpenGL provider to execute the filters with";

pub const GLES_PROVIDER_OPT: &str = "opengl-gles";
pub const GLES_PROVIDER_CAPABILITY: &str = "opengl es2 offscreen";
pub const GLES_PROVIDER_TEXT: &str = "OpenGL ES2 provider";
pub const GLES_PROVIDER_LONGTEXT: &str = "OpenGL ES2 provider to execute the filters with";

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Orientation {
    #[default]
    Normal,
    HFlipped,
    VFlipped,
    Rotated180,
    Rotated270,
    Rotated90,
    Transposed,
    AntiTransposed,
}

/// OpenGL context API flavor (`VLC_OPENGL` / `VLC_OPENGL_ES2`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GlApiType {
    OpenGl,
    OpenGlEs2,
}

/// Video format subset used by the OpenGL filter (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: Orientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
            orientation: Orientation::Normal,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Opaque video context identifier (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VideoContext {
    pub id: String,
}

impl VideoContext {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// Decoder device handle (`struct vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderDevice {
    pub id: String,
}

impl DecoderDevice {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub date: VlcTick,
    pub force: bool,
    pub still: bool,
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl Picture {
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            force: false,
            still: false,
            format,
            frame: VlcFrame::new(data),
        }
    }
}

/// Single option entry in a `config_chain_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Parsed module configuration chain (`config_chain_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ConfigChain {
    pub items: Vec<ConfigChainItem>,
}

impl ConfigChain {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, name: impl Into<String>, value: Option<String>) {
        self.items.push(ConfigChainItem {
            name: name.into(),
            value,
        });
    }

    pub fn get(&self, name: &str) -> Option<Option<&str>> {
        self.items
            .iter()
            .find(|item| item.name == name)
            .map(|item| item.value.as_deref())
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Parsed module entry returned by [`config_chain_create`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedChainModule<'a> {
    pub name: Option<String>,
    pub config: ConfigChain,
    pub leftover: Option<&'a str>,
}

fn unquote_or_trim(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        let first = bytes[0];
        let last = bytes[trimmed.len() - 1];
        if (first == b'\'' || first == b'"') && first == last {
            let inner = &trimmed[1..trimmed.len() - 1];
            let mut out = String::with_capacity(inner.len());
            let mut chars = inner.chars();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    }
                } else {
                    out.push(ch);
                }
            }
            return out;
        }
    }
    trimmed.to_string()
}

fn parse_chain_options(body: &str) -> ConfigChain {
    let mut chain = ConfigChain::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    let mut push_segment = |segment: &str| {
        let seg = segment.trim();
        if seg.is_empty() {
            return;
        }
        if let Some(eq_idx) = seg.find('=') {
            let key = seg[..eq_idx].trim();
            let val = unquote_or_trim(&seg[eq_idx + 1..]);
            if !key.is_empty() {
                chain.push(key, Some(val));
            }
        } else {
            chain.push(unquote_or_trim(seg), None);
        }
    };

    for (idx, ch) in body.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None => {
                if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                } else if ch == ',' {
                    push_segment(&body[start..idx]);
                    start = idx + 1;
                }
            }
        }
    }
    push_segment(&body[start..]);
    chain
}

/// Pure-Rust equivalent of VLC's `config_ChainCreate(&name, &cfg, string)`.
///
/// Parses the next `module{opt1=val1,flag}` entry from a colon-delimited chain string,
/// returning the parsed module name (if non-empty), its `ConfigChain`, and the leftover
/// slice after `:` if more modules remain.
pub fn config_chain_create(input: &str) -> ParsedChainModule<'_> {
    let s = input.trim_start();
    if s.is_empty() {
        return ParsedChainModule {
            name: None,
            config: ConfigChain::new(),
            leftover: None,
        };
    }

    let mut name_end = s.len();
    let mut brace_start: Option<usize> = None;
    let mut colon_pos: Option<usize> = None;

    for (idx, ch) in s.char_indices() {
        if ch == '{' {
            name_end = idx;
            brace_start = Some(idx);
            break;
        }
        if ch == ':' {
            name_end = idx;
            colon_pos = Some(idx);
            break;
        }
    }

    let raw_name = s[..name_end].trim();
    let name = if raw_name.is_empty() {
        None
    } else {
        Some(unquote_or_trim(raw_name))
    };

    let mut config = ConfigChain::new();
    let mut after_module_idx = name_end;

    if let Some(b_start) = brace_start {
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut b_end: Option<usize> = None;
        for (rel_idx, ch) in s[b_start + 1..].char_indices() {
            let abs_idx = b_start + 1 + rel_idx;
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' && quote.is_some() {
                escaped = true;
                continue;
            }
            match quote {
                Some(q) if ch == q => quote = None,
                Some(_) => {}
                None => {
                    if ch == '\'' || ch == '"' {
                        quote = Some(ch);
                    } else if ch == '}' {
                        b_end = Some(abs_idx);
                        break;
                    }
                }
            }
        }

        if let Some(end_idx) = b_end {
            config = parse_chain_options(&s[b_start + 1..end_idx]);
            after_module_idx = end_idx + 1;
            let rest = &s[after_module_idx..];
            if let Some(rel_colon) = rest.find(':') {
                colon_pos = Some(after_module_idx + rel_colon);
            }
        } else {
            config = parse_chain_options(&s[b_start + 1..]);
            after_module_idx = s.len();
        }
    }

    let leftover = colon_pos
        .map(|pos| &s[pos + 1..])
        .filter(|rest| !rest.is_empty())
        .or_else(|| {
            if brace_start.is_some() && colon_pos.is_none() && after_module_idx < s.len() {
                let tail = s[after_module_idx..].trim();
                if tail.is_empty() { None } else { Some(tail) }
            } else {
                None
            }
        });

    ParsedChainModule {
        name,
        config,
        leftover,
    }
}

/// Pure-Rust equivalent of VLC's `config_ChainParse(obj, prefix, options, cfg)`.
///
/// Copies recognized `options` from `cfg` into `vars` using `"{prefix}{opt}"` keys.
pub fn config_chain_parse(
    vars: &mut HashMap<String, String>,
    prefix: &str,
    options: &[&str],
    cfg: &ConfigChain,
) {
    for item in &cfg.items {
        if options.iter().any(|&opt| opt == item.name) {
            let key = format!("{prefix}{}", item.name);
            match &item.value {
                Some(val) => {
                    vars.insert(key, val.clone());
                }
                None => {
                    vars.insert(key, String::new());
                }
            }
        }
    }
}

/// OpenGL API capabilities descriptor (`struct vlc_gl_api`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlApi {
    pub api_type: GlApiType,
    pub supports_npot: bool,
    pub initialized: bool,
}

impl GlApi {
    /// Port of `vlc_gl_api_Init(api, sys->gl)`.
    pub fn init(gl: &dyn VlcGlOffscreen) -> VlcResult<Self> {
        if !gl.is_current() {
            return Err(VlcError::Generic(
                "GL context must be current before vlc_gl_api_Init".to_string(),
            ));
        }
        Ok(Self {
            api_type: gl.api_type(),
            supports_npot: true,
            initialized: true,
        })
    }
}

/// OpenGL interop bridge (`struct vlc_gl_interop`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlInterop {
    pub input_chroma: VlcFourcc,
    pub vctx_in: Option<VideoContext>,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl GlInterop {
    /// Port of `vlc_gl_interop_New(sys->gl, filter->vctx_in, &filter->fmt_in.video)`.
    pub fn new(
        gl: &dyn VlcGlOffscreen,
        vctx_in: Option<VideoContext>,
        fmt_in: &VideoFormat,
    ) -> VlcResult<Self> {
        if !gl.is_current() {
            return Err(VlcError::Generic(
                "GL context must be current before vlc_gl_interop_New".to_string(),
            ));
        }
        if fmt_in.visible_width == 0 || fmt_in.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "input video dimensions must be non-zero for GL interop".to_string(),
            ));
        }
        Ok(Self {
            input_chroma: fmt_in.chroma,
            vctx_in,
            visible_width: fmt_in.visible_width,
            visible_height: fmt_in.visible_height,
        })
    }
}

/// Offscreen OpenGL context abstraction (`vlc_gl_t`).
pub trait VlcGlOffscreen {
    fn api_type(&self) -> GlApiType;
    fn module_name(&self) -> &str;
    fn orientation(&self) -> Orientation;
    fn offscreen_chroma_out(&self) -> VlcFourcc;
    fn offscreen_vctx_out(&self) -> Option<VideoContext>;
    fn is_current(&self) -> bool;
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self);
    fn swap_offscreen(&mut self) -> Option<Picture>;
}

/// Factory trait for creating offscreen GL contexts (`vlc_gl_CreateOffscreen`).
pub trait GlOffscreenFactory {
    fn create_offscreen(
        &mut self,
        device: Option<&DecoderDevice>,
        width: u32,
        height: u32,
        api_type: GlApiType,
        module_name: &str,
    ) -> VlcResult<Box<dyn VlcGlOffscreen>>;
}

/// Single instantiated OpenGL filter node in `vlc_gl_filters`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlFilterInstance {
    pub name: String,
    pub config: ConfigChain,
}

/// Filter loader / pipeline backend trait for `struct vlc_gl_filters`.
pub trait GlFilterBackend {
    fn load_gl_filter(&mut self, name: &str, config: &ConfigChain) -> VlcResult<GlFilterInstance>;
    fn init_framebuffers(&mut self, filters: &[GlFilterInstance]) -> VlcResult<()>;
    fn update_picture(&mut self, filters: &[GlFilterInstance], input: &Picture) -> VlcResult<()>;
    fn draw(&mut self, filters: &[GlFilterInstance], viewport: ViewportRect) -> VlcResult<()>;
}

/// Default in-memory `GlFilterBackend` supporting standard OpenGL filter chains and `"draw"`.
#[derive(Debug, Default)]
pub struct StandardGlFilterBackend {
    pub allowed_filters: Option<Vec<String>>,
    pub framebuffers_ready: bool,
    pub last_updated_pts: Option<VlcTick>,
    pub draw_count: u64,
}

impl StandardGlFilterBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_allowed_filters(names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            allowed_filters: Some(names.into_iter().map(Into::into).collect()),
            ..Self::default()
        }
    }
}

impl GlFilterBackend for StandardGlFilterBackend {
    fn load_gl_filter(&mut self, name: &str, config: &ConfigChain) -> VlcResult<GlFilterInstance> {
        if let Some(allowed) = &self.allowed_filters {
            if !allowed.iter().any(|candidate| candidate == name) {
                return Err(VlcError::NotFound(format!(
                    "Could not load GL filter: {name}"
                )));
            }
        }
        Ok(GlFilterInstance {
            name: name.to_string(),
            config: config.clone(),
        })
    }

    fn init_framebuffers(&mut self, filters: &[GlFilterInstance]) -> VlcResult<()> {
        if filters.is_empty() {
            return Err(VlcError::Generic(
                "cannot initialize framebuffers with empty GL filter chain".to_string(),
            ));
        }
        self.framebuffers_ready = true;
        Ok(())
    }

    fn update_picture(&mut self, _filters: &[GlFilterInstance], input: &Picture) -> VlcResult<()> {
        if !self.framebuffers_ready {
            return Err(VlcError::Generic(
                "GL filter framebuffers not initialized".to_string(),
            ));
        }
        self.last_updated_pts = Some(input.date);
        Ok(())
    }

    fn draw(&mut self, _filters: &[GlFilterInstance], _viewport: ViewportRect) -> VlcResult<()> {
        if !self.framebuffers_ready {
            return Err(VlcError::Generic(
                "GL filter framebuffers not initialized".to_string(),
            ));
        }
        self.draw_count += 1;
        Ok(())
    }
}

/// Viewport rectangle (`vlc_gl_filters_SetViewport`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ViewportRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// OpenGL filter chain container (`struct vlc_gl_filters`).
pub struct GlFilters {
    pub api: GlApi,
    pub interop: GlInterop,
    pub orientation: Orientation,
    pub viewport: ViewportRect,
    pub chain: Vec<GlFilterInstance>,
    backend: Box<dyn GlFilterBackend>,
}

impl GlFilters {
    /// Port of `vlc_gl_filters_New(gl, api, interop, ORIENT_NORMAL)`.
    pub fn new(
        api: GlApi,
        interop: GlInterop,
        orientation: Orientation,
        backend: Box<dyn GlFilterBackend>,
    ) -> Self {
        Self {
            api,
            interop,
            orientation,
            viewport: ViewportRect::default(),
            chain: Vec::new(),
            backend,
        }
    }

    /// Port of `vlc_gl_filters_Append(filters, name, config)`.
    pub fn append(&mut self, name: &str, config: &ConfigChain) -> VlcResult<()> {
        let instance = self.backend.load_gl_filter(name, config)?;
        self.chain.push(instance);
        Ok(())
    }

    /// Port of `AppendVFlip(struct vlc_gl_filters *filters)`.
    ///
    /// Parses `"draw{vflip}"` and appends the `"draw"` OpenGL filter to correct
    /// upside-down offscreen OpenGL rendering.
    pub fn append_vflip(&mut self) -> VlcResult<()> {
        let parsed = config_chain_create("draw{vflip}");
        let name = parsed.name.as_deref().unwrap_or("draw");
        self.append(name, &parsed.config)
    }

    /// Port of `vlc_gl_filters_InitFramebuffers(sys->filters)`.
    pub fn init_framebuffers(&mut self) -> VlcResult<()> {
        self.backend.init_framebuffers(&self.chain)
    }

    /// Port of `vlc_gl_filters_SetViewport(sys->filters, x, y, width, height)`.
    pub fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = ViewportRect {
            x,
            y,
            width,
            height,
        };
    }

    /// Port of `vlc_gl_filters_UpdatePicture(sys->filters, input)`.
    pub fn update_picture(&mut self, input: &Picture) -> VlcResult<()> {
        self.backend.update_picture(&self.chain, input)
    }

    /// Port of `vlc_gl_filters_Draw(sys->filters)`.
    pub fn draw(&mut self) -> VlcResult<()> {
        self.backend.draw(&self.chain, self.viewport)
    }
}

/// Filter host context passed to [`OpenGlVideoFilter::open`] (`filter_t`).
#[derive(Debug, Clone)]
pub struct FilterContext {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub vctx_in: Option<VideoContext>,
    pub vctx_out: Option<VideoContext>,
    pub decoder_device: Option<DecoderDevice>,
    pub p_cfg: ConfigChain,
    pub variables: HashMap<String, String>,
    pub use_gles2_only: bool,
}

impl FilterContext {
    pub fn new(fmt_in: EsFormat, fmt_out: EsFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            vctx_in: None,
            vctx_out: None,
            decoder_device: None,
            p_cfg: ConfigChain::new(),
            variables: HashMap::new(),
            use_gles2_only: false,
        }
    }

    /// Port of `var_InheritString(obj, name)`.
    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(|s| s.as_str())
    }

    /// Port of `filter_HoldDecoderDevice(filter)`.
    pub fn hold_decoder_device(&self) -> Option<DecoderDevice> {
        self.decoder_device.clone()
    }
}

/// Resolved module candidates for desktop OpenGL and OpenGL ES 2 (`CreateGL`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedGlModules<'a> {
    pub gl_module: Option<&'a str>,
    pub gles_module: Option<&'a str>,
}

fn is_empty_str(s: Option<&str>) -> bool {
    s.is_none_or(str::is_empty)
}

/// Resolves the `gl_module` and `gles_module` names following the exact rules in `CreateGL`.
pub fn resolve_gl_modules<'a>(
    opengl_name: Option<&'a str>,
    opengles_name: Option<&'a str>,
    use_gles2_only: bool,
) -> ResolvedGlModules<'a> {
    if use_gles2_only {
        return ResolvedGlModules {
            gl_module: None,
            gles_module: opengles_name,
        };
    }

    let gl_module = if is_empty_str(opengl_name) {
        if is_empty_str(opengles_name) || opengles_name == Some("none") {
            Some("any")
        } else {
            None
        }
    } else {
        opengl_name
    };

    let gles_module = if is_empty_str(opengles_name) {
        if is_empty_str(opengl_name) || opengl_name == Some("none") {
            Some("any")
        } else {
            None
        }
    } else {
        opengles_name
    };

    ResolvedGlModules {
        gl_module,
        gles_module,
    }
}

/// Port of `CreateGL(vlc_object_t *obj, struct vlc_decoder_device *device, unsigned width, unsigned height)`.
pub fn create_gl(
    ctx: &FilterContext,
    factory: &mut dyn GlOffscreenFactory,
    device: Option<&DecoderDevice>,
    width: u32,
    height: u32,
) -> VlcResult<Box<dyn VlcGlOffscreen>> {
    let opengl_name = ctx.inherit_string(GL_PROVIDER_OPT);
    let opengles_name = ctx.inherit_string(GLES_PROVIDER_OPT);

    if ctx.use_gles2_only {
        return factory.create_offscreen(
            device,
            width,
            height,
            GlApiType::OpenGlEs2,
            opengles_name.unwrap_or(""),
        );
    }

    let resolved = resolve_gl_modules(opengl_name, opengles_name, false);

    if let Some(gl_mod) = resolved.gl_module {
        if let Ok(gl) = factory.create_offscreen(device, width, height, GlApiType::OpenGl, gl_mod)
        {
            return Ok(gl);
        }
    }

    if resolved.gles_module.is_some() {
        return factory.create_offscreen(
            device,
            width,
            height,
            GlApiType::OpenGlEs2,
            opengles_name.unwrap_or(""),
        );
    }

    Err(VlcError::NotFound(
        "Failed to create opengl context".to_string(),
    ))
}

/// Port of `LoadFilters(filter_sys_t *sys, const char *glfilters_config)`.
pub fn load_filters(filters: &mut GlFilters, glfilters_config: &str) -> VlcResult<()> {
    let mut string = Some(glfilters_config);
    while let Some(current) = string {
        let parsed = config_chain_create(current);
        string = parsed.leftover;

        let Some(name) = parsed.name else {
            continue;
        };

        filters.append(&name, &parsed.config)?;
    }
    Ok(())
}

/// Internal filter state (`filter_sys_t`) plus cached output format fields needed by `Filter`.
pub struct OpenGlFilterSys {
    pub gl: Box<dyn VlcGlOffscreen>,
    pub filters: GlFilters,
}

/// Ported OpenGL video filter (`OpenOpenGL`, `Filter`, `Close`).
pub struct OpenGlVideoFilter {
    sys: Option<OpenGlFilterSys>,
    fmt_out_frame_rate: u32,
    fmt_out_frame_rate_base: u32,
}

impl OpenGlVideoFilter {
    /// Port of `OpenOpenGL(filter_t *filter)`.
    pub fn open(
        ctx: &mut FilterContext,
        factory: &mut dyn GlOffscreenFactory,
        backend: Box<dyn GlFilterBackend>,
    ) -> VlcResult<Self> {
        config_chain_parse(
            &mut ctx.variables,
            OPENGL_CFG_PREFIX,
            OPENGL_OPTIONS,
            &ctx.p_cfg,
        );

        let width = ctx.fmt_out.video.visible_width;
        let height = ctx.fmt_out.video.visible_height;

        let device = ctx.hold_decoder_device();
        let mut gl = create_gl(ctx, factory, device.as_ref(), width, height)
            .map_err(|_| VlcError::Generic("Failed to create opengl context".to_string()))?;
        drop(device);

        gl.make_current()
            .map_err(|_| VlcError::Generic("Failed to gl make current".to_string()))?;

        let api = match GlApi::init(gl.as_ref()) {
            Ok(api) => api,
            Err(err) => {
                gl.release_current();
                return Err(err);
            }
        };

        let interop = match GlInterop::new(gl.as_ref(), ctx.vctx_in.clone(), &ctx.fmt_in.video) {
            Ok(interop) => interop,
            Err(err) => {
                gl.release_current();
                return Err(err);
            }
        };

        let Some(glfilters_config) = ctx.inherit_string(FILTER_LIST_OPT).map(str::to_owned) else {
            gl.release_current();
            return Err(VlcError::Generic("No filters requested".to_string()));
        };

        let mut filters = GlFilters::new(api, interop, Orientation::Normal, backend);

        if let Err(err) = load_filters(&mut filters, &glfilters_config) {
            gl.release_current();
            return Err(VlcError::Generic(format!(
                "Could not load filters: {glfilters_config} ({err})"
            )));
        }

        if gl.orientation() == Orientation::VFlipped {
            // OpenGL renders upside-down; append a vflip draw filter to normalize orientation.
            if let Err(err) = filters.append_vflip() {
                gl.release_current();
                return Err(err);
            }
        }

        if let Err(err) = filters.init_framebuffers() {
            gl.release_current();
            return Err(VlcError::Generic(format!(
                "Could not init filters framebuffers ({err})"
            )));
        }

        filters.set_viewport(
            0,
            0,
            ctx.fmt_out.video.visible_width,
            ctx.fmt_out.video.visible_height,
        );

        gl.release_current();

        ctx.fmt_out.video.orientation = Orientation::Normal;
        let offscreen_chroma = gl.offscreen_chroma_out();
        ctx.fmt_out.video.chroma = offscreen_chroma;
        ctx.fmt_out.codec = offscreen_chroma;
        ctx.vctx_out = gl.offscreen_vctx_out();

        let fmt_out_frame_rate = ctx.fmt_out.video.frame_rate;
        let fmt_out_frame_rate_base = ctx.fmt_out.video.frame_rate_base;

        Ok(Self {
            sys: Some(OpenGlFilterSys { gl, filters }),
            fmt_out_frame_rate,
            fmt_out_frame_rate_base,
        })
    }

    /// Accessor for the active filter state (if not yet closed).
    pub fn sys(&self) -> Option<&OpenGlFilterSys> {
        self.sys.as_ref()
    }

    /// Port of `Filter(filter_t *filter, picture_t *input)`.
    pub fn filter(&mut self, input: Picture) -> VlcResult<Option<Picture>> {
        let Some(sys) = self.sys.as_mut() else {
            return Err(VlcError::NoObj);
        };

        sys.gl.make_current()?;

        if let Err(err) = sys.filters.update_picture(&input) {
            sys.gl.release_current();
            return Err(err);
        }

        if let Err(err) = sys.filters.draw() {
            sys.gl.release_current();
            return Err(err);
        }

        let output = sys.gl.swap_offscreen();
        sys.gl.release_current();

        let Some(mut out_pic) = output else {
            return Ok(None);
        };

        out_pic.date = input.date;
        out_pic.force = input.force;
        out_pic.still = input.still;
        out_pic.format.frame_rate = self.fmt_out_frame_rate;
        out_pic.format.frame_rate_base = self.fmt_out_frame_rate_base;

        Ok(Some(out_pic))
    }

    /// Port of `Close(filter_t *filter)`.
    pub fn close(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            let _ = sys.gl.make_current();
            // Drop filters and interop while the GL context is current.
            drop(sys.filters);
            sys.gl.release_current();
            drop(sys.gl);
        }
    }
}

impl Drop for OpenGlVideoFilter {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockGlState {
        current_count: usize,
        make_current_calls: usize,
        release_current_calls: usize,
        fail_make_current: bool,
        swap_returns_none: bool,
        created_attempts: Vec<(GlApiType, String)>,
    }

    struct MockGl {
        api_type: GlApiType,
        module_name: String,
        orientation: Orientation,
        chroma_out: VlcFourcc,
        vctx_out: Option<VideoContext>,
        state: Rc<RefCell<MockGlState>>,
    }

    impl VlcGlOffscreen for MockGl {
        fn api_type(&self) -> GlApiType {
            self.api_type
        }

        fn module_name(&self) -> &str {
            &self.module_name
        }

        fn orientation(&self) -> Orientation {
            self.orientation
        }

        fn offscreen_chroma_out(&self) -> VlcFourcc {
            self.chroma_out
        }

        fn offscreen_vctx_out(&self) -> Option<VideoContext> {
            self.vctx_out.clone()
        }

        fn is_current(&self) -> bool {
            self.state.borrow().current_count > 0
        }

        fn make_current(&mut self) -> VlcResult<()> {
            let mut st = self.state.borrow_mut();
            st.make_current_calls += 1;
            if st.fail_make_current {
                return Err(VlcError::Generic("make_current failed".to_string()));
            }
            st.current_count += 1;
            Ok(())
        }

        fn release_current(&mut self) {
            let mut st = self.state.borrow_mut();
            st.release_current_calls += 1;
            st.current_count = st.current_count.saturating_sub(1);
        }

        fn swap_offscreen(&mut self) -> Option<Picture> {
            if self.state.borrow().swap_returns_none {
                return None;
            }
            Some(Picture::new(
                VideoFormat {
                    chroma: self.chroma_out,
                    visible_width: 1280,
                    visible_height: 720,
                    ..VideoFormat::default()
                },
                vec![1, 2, 3, 4],
            ))
        }
    }

    struct MockGlFactory {
        state: Rc<RefCell<MockGlState>>,
        orientation: Orientation,
        succeed_on_gles_only: bool,
    }

    impl GlOffscreenFactory for MockGlFactory {
        fn create_offscreen(
            &mut self,
            _device: Option<&DecoderDevice>,
            _width: u32,
            _height: u32,
            api_type: GlApiType,
            module_name: &str,
        ) -> VlcResult<Box<dyn VlcGlOffscreen>> {
            self.state
                .borrow_mut()
                .created_attempts
                .push((api_type, module_name.to_string()));
            if self.succeed_on_gles_only && api_type != GlApiType::OpenGlEs2 {
                return Err(VlcError::NotFound("desktop GL unavailable".to_string()));
            }
            Ok(Box::new(MockGl {
                api_type,
                module_name: module_name.to_string(),
                orientation: self.orientation,
                chroma_out: VlcFourcc::from_bytes(*b"RGBA"),
                vctx_out: Some(VideoContext::new("gl-offscreen-ctx")),
                state: Rc::clone(&self.state),
            }))
        }
    }

    fn make_filter_context() -> FilterContext {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VlcFourcc::from_bytes(*b"I420");
        fmt_in.video = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            visible_width: 1280,
            visible_height: 720,
            frame_rate: 30,
            frame_rate_base: 1,
            orientation: Orientation::Normal,
        };
        let mut fmt_out = fmt_in.clone();
        fmt_out.video.frame_rate = 60000;
        fmt_out.video.frame_rate_base = 1001;
        FilterContext::new(fmt_in, fmt_out)
    }

    #[test]
    fn config_chain_parses_single_and_chained_filters() {
        let single = config_chain_create("draw{vflip}");
        assert_eq!(single.name.as_deref(), Some("draw"));
        assert_eq!(single.config.get("vflip"), Some(None));
        assert_eq!(single.leftover, None);

        let chain = " : rotate{angle=\"90\",dir='cw'}:blur{radius=3,fast}: ";
        let first = config_chain_create(chain);
        assert_eq!(first.name, None);
        let second = config_chain_create(first.leftover.unwrap());
        assert_eq!(second.name.as_deref(), Some("rotate"));
        assert_eq!(second.config.get("angle"), Some(Some("90")));
        assert_eq!(second.config.get("dir"), Some(Some("cw")));
        let third = config_chain_create(second.leftover.unwrap());
        assert_eq!(third.name.as_deref(), Some("blur"));
        assert_eq!(third.config.get("radius"), Some(Some("3")));
        assert_eq!(third.config.get("fast"), Some(None));
    }

    #[test]
    fn gl_module_resolution_matches_upstream_rules() {
        assert_eq!(
            resolve_gl_modules(None, None, false),
            ResolvedGlModules {
                gl_module: Some("any"),
                gles_module: Some("any"),
            }
        );
        assert_eq!(
            resolve_gl_modules(Some("glx"), None, false),
            ResolvedGlModules {
                gl_module: Some("glx"),
                gles_module: None,
            }
        );
        assert_eq!(
            resolve_gl_modules(None, Some("egl"), false),
            ResolvedGlModules {
                gl_module: None,
                gles_module: Some("egl"),
            }
        );
        assert_eq!(
            resolve_gl_modules(Some("none"), Some(""), false),
            ResolvedGlModules {
                gl_module: Some("none"),
                gles_module: Some("any"),
            }
        );
        assert_eq!(
            resolve_gl_modules(Some("glx"), Some("egl"), true),
            ResolvedGlModules {
                gl_module: None,
                gles_module: Some("egl"),
            }
        );
    }

    #[test]
    fn open_vflipped_appends_draw_vflip_and_sets_output_format() {
        let mut ctx = make_filter_context();
        ctx.p_cfg.push("filter", Some("mock_fx{strength=2}".to_string()));
        ctx.decoder_device = Some(DecoderDevice::new("vaapi0"));

        let state = Rc::new(RefCell::new(MockGlState::default()));
        let mut factory = MockGlFactory {
            state: Rc::clone(&state),
            orientation: Orientation::VFlipped,
            succeed_on_gles_only: true,
        };
        let backend = Box::new(StandardGlFilterBackend::with_allowed_filters([
            "mock_fx",
            "draw",
        ]));

        let mut filter = OpenGlVideoFilter::open(&mut ctx, &mut factory, backend).unwrap();
        let sys = filter.sys().unwrap();
        assert_eq!(sys.filters.chain.len(), 2);
        assert_eq!(sys.filters.chain[0].name, "mock_fx");
        assert_eq!(sys.filters.chain[1].name, "draw");
        assert_eq!(sys.filters.chain[1].config.get("vflip"), Some(None));
        assert_eq!(
            sys.filters.viewport,
            ViewportRect {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
            }
        );
        assert_eq!(ctx.fmt_out.video.orientation, Orientation::Normal);
        assert_eq!(ctx.fmt_out.video.chroma, VlcFourcc::from_bytes(*b"RGBA"));
        assert_eq!(ctx.fmt_out.codec, VlcFourcc::from_bytes(*b"RGBA"));
        assert_eq!(
            ctx.vctx_out,
            Some(VideoContext::new("gl-offscreen-ctx"))
        );

        let st = state.borrow();
        assert_eq!(
            st.created_attempts,
            vec![
                (GlApiType::OpenGl, "any".to_string()),
                (GlApiType::OpenGlEs2, "".to_string()),
            ]
        );
        assert_eq!(st.make_current_calls, 1);
        assert_eq!(st.release_current_calls, 1);
        assert_eq!(st.current_count, 0);
        drop(st);

        filter.close();
        assert!(filter.sys().is_none());
        let st = state.borrow();
        assert_eq!(st.make_current_calls, 2);
        assert_eq!(st.release_current_calls, 2);
    }

    #[test]
    fn filter_propagates_timestamps_flags_and_frame_rate() {
        let mut ctx = make_filter_context();
        ctx.variables
            .insert("opengl-filter".to_string(), "draw".to_string());

        let state = Rc::new(RefCell::new(MockGlState::default()));
        let mut factory = MockGlFactory {
            state: Rc::clone(&state),
            orientation: Orientation::Normal,
            succeed_on_gles_only: false,
        };
        let backend = Box::new(StandardGlFilterBackend::with_allowed_filters(["draw"]));
        let mut filter = OpenGlVideoFilter::open(&mut ctx, &mut factory, backend).unwrap();

        let mut input = Picture::new(ctx.fmt_in.video.clone(), vec![0u8; 16]);
        input.date = vlc_tick_from_ms(1234);
        input.force = true;
        input.still = true;

        let output = filter.filter(input).unwrap().unwrap();
        assert_eq!(output.date, vlc_tick_from_ms(1234));
        assert!(output.force);
        assert!(output.still);
        assert_eq!(output.format.frame_rate, 60000);
        assert_eq!(output.format.frame_rate_base, 1001);

        state.borrow_mut().swap_returns_none = true;
        let input2 = Picture::new(ctx.fmt_in.video.clone(), vec![0u8; 16]);
        assert!(filter.filter(input2).unwrap().is_none());
        assert_eq!(state.borrow().current_count, 0);
    }

    #[test]
    fn open_fails_cleanly_on_missing_or_unknown_filters() {
        let mut ctx_missing = make_filter_context();
        let state = Rc::new(RefCell::new(MockGlState::default()));
        let mut factory = MockGlFactory {
            state: Rc::clone(&state),
            orientation: Orientation::Normal,
            succeed_on_gles_only: false,
        };
        let err = OpenGlVideoFilter::open(
            &mut ctx_missing,
            &mut factory,
            Box::new(StandardGlFilterBackend::new()),
        )
        .err()
        .unwrap();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(state.borrow().current_count, 0);

        let mut ctx_unknown = make_filter_context();
        ctx_unknown
            .variables
            .insert("opengl-filter".to_string(), "nonexistent".to_string());
        let err2 = OpenGlVideoFilter::open(
            &mut ctx_unknown,
            &mut factory,
            Box::new(StandardGlFilterBackend::with_allowed_filters(["draw"])),
        )
        .err()
        .unwrap();
        assert!(matches!(err2, VlcError::Generic(_)));
        assert_eq!(state.borrow().current_count, 0);
    }
}
