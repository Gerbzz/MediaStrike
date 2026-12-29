//! Pure-Rust port of `videolan/vlc` `include/vlc_opengl_filter.h`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Copyright (C) 2020-2023 Videolabs
//! Original author: Alexandre Janniaux <ajanni@videolabs.io>
//!
//! Ported for MediaStrike under the upstream GNU Lesser General Public License
//! as published by the Free Software Foundation; either version 2.1 of the
//! License, or (at your option) any later version.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Picture orientation (`enum video_orientation_t` from `vlc_es.h`),
/// carried in [`VlcGlInputMeta`].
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

    /// Convert an EXIF orientation tag (1..=8) into `VideoOrientation`.
    pub const fn from_exif(exif: u32) -> Option<Self> {
        if exif < 1 || exif > 8 {
            return None;
        }
        let code = (0x5764_2310u32 >> (4 * (exif - 1))) & 7;
        Some(Self::from_raw(code as u8))
    }

    /// Convert `VideoOrientation` into an EXIF orientation tag (1..=8).
    pub const fn to_exif(self) -> u32 {
        (0x7685_3421u32 >> (4 * (self as u32))) & 15
    }

    /// Construct from raw 3-bit discriminant.
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 7 {
            0 => Self::TopLeft,
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::LeftTop,
            5 => Self::LeftBottom,
            6 => Self::RightTop,
            _ => Self::RightBottom,
        }
    }

    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Returns `true` if the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        ((self as u8).count_ones() & 1) != 0
    }

    /// Apply horizontal flip (`ORIENT_HFLIP`).
    pub const fn hflip(self) -> Self {
        Self::from_raw((self as u8) ^ 1)
    }

    /// Apply vertical flip (`ORIENT_VFLIP`).
    pub const fn vflip(self) -> Self {
        Self::from_raw((self as u8) ^ 2)
    }

    /// Apply 180-degree rotation (`ORIENT_ROTATE_180`).
    pub const fn rotate_180(self) -> Self {
        Self::from_raw((self as u8) ^ 3)
    }
}

/// Dolby Vision reshaping method (`enum vlc_dovi_reshape_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcDoviReshapeMethod {
    #[default]
    Polynomial = 0,
    Mmr = 1,
}

/// Dolby Vision NLQ method (`enum vlc_dovi_nlq_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i8)]
pub enum VlcDoviNlqMethod {
    #[default]
    None = -1,
    LinearDz = 0,
}

/// Dolby Vision reshaping curve (`struct vlc_dovi_reshape_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDoviReshape {
    pub num_pivots: u8,
    pub pivots: [u16; 9],
    pub mapping_idc: [VlcDoviReshapeMethod; 8],
    pub poly_order: [u8; 8],
    pub poly_coef: [[i64; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [i64; 8],
    pub mmr_coef: [[[i64; 7]; 3]; 8],
}

impl Default for VlcDoviReshape {
    fn default() -> Self {
        Self {
            num_pivots: 0,
            pivots: [0; 9],
            mapping_idc: [VlcDoviReshapeMethod::Polynomial; 8],
            poly_order: [0; 8],
            poly_coef: [[0; 3]; 8],
            mmr_order: [0; 8],
            mmr_constant: [0; 8],
            mmr_coef: [[[0; 7]; 3]; 8],
        }
    }
}

/// Dolby Vision non-linear quantization parameters (`struct vlc_dovi_nlq_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDoviNlq {
    pub offset_depth: u8,
    pub offset: u16,
    pub hdr_in_max: u64,
    pub dz_slope: u64,
    pub dz_threshold: u64,
}

/// Dolby Vision RPU metadata (`vlc_video_dovi_metadata_t` from `vlc_ancillary.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoDoviMetadata {
    pub coef_log2_denom: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub nlq_method_idc: VlcDoviNlqMethod,
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub curves: [VlcDoviReshape; 3],
    pub nlq: [VlcDoviNlq; 3],
}

/// OpenGL texture dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

impl VlcGlTexSize {
    /// Construct a texture size with `width` and `height`.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Returns `true` if either dimension is zero.
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Total pixel count, using saturating multiplication.
    pub const fn pixel_count(self) -> u64 {
        (self.width as u64).saturating_mul(self.height as u64)
    }

    /// Return dimensions rotated/transposed according to `orientation`.
    pub const fn oriented(self, orientation: VideoOrientation) -> Self {
        if orientation.is_swap() {
            Self {
                width: self.height,
                height: self.width,
            }
        } else {
            self
        }
    }
}

/// Input picture metadata passed to an OpenGL filter draw call (`struct vlc_gl_input_meta`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub dovi_rpu: Option<VlcVideoDoviMetadata>,
    pub orientation: VideoOrientation,
}

impl Default for VlcGlInputMeta {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            plane: 0,
            dovi_rpu: None,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Lightweight OpenGL picture descriptor (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub size: VlcGlTexSize,
    pub textures: Vec<u32>,
    pub mtx: [f32; 6],
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            size: VlcGlTexSize::default(),
            textures: Vec::new(),
            mtx: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            mtx_has_changed: false,
        }
    }
}

/// OpenGL sampler state passed to filter open callbacks (`struct vlc_gl_sampler`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcGlSampler {
    pub input_size: VlcGlTexSize,
    pub chroma: VlcFourcc,
    pub plane_count: u32,
    pub shader_extensions: Vec<String>,
    pub shader_body: String,
}

/// OpenGL context descriptor (`struct vlc_gl_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcGl {
    pub api_name: String,
    pub max_msaa_level: u32,
    pub supports_multisampling: bool,
}

/// Module/object configuration chain (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConfigChain {
    pub options: BTreeMap<String, Option<String>>,
}

impl ConfigChain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, name: impl Into<String>, value: Option<String>) {
        self.options.insert(name.into(), value);
    }

    pub fn get(&self, name: &str) -> Option<Option<&str>> {
        self.options.get(name).map(|v| v.as_deref())
    }
}

/// Basic VLC object metadata corresponding to `vlc_object_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObject {
    pub name: String,
    pub vars: BTreeMap<String, String>,
}

/// Basic VLC module metadata corresponding to `module_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcModule {
    pub name: String,
    pub capability: String,
}

/// Module-configurable OpenGL filter flags (`vlc_gl_filter::config`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFilterConfig {
    /// An OpenGL filter may either operate on the input RGBA picture, or on
    /// individual input planes (without chroma conversion) separately.
    ///
    /// In practice, this is useful for deinterlace filters.
    ///
    /// This flag must be set by the filter module (default is `false`).
    pub filter_planes: bool,

    /// A blend filter draws over the input picture (without reading it).
    ///
    /// Meaningless if `filter_planes` is `true`.
    ///
    /// This flag must be set by the filter module (default is `false`).
    pub blend: bool,

    /// Request MSAA level.
    ///
    /// This value must be set by the filter module (default is `0`, which
    /// means disabled).
    ///
    /// Meaningless if `filter_planes` is `true`.
    ///
    /// The actual MSAA level may be overwritten to `0` if multisampling is
    /// not supported, or to a higher value if another filter rendering on
    /// the same framebuffer requested a higher MSAA level.
    pub msaa_level: u32,

    /// The filter draws the picture as it must be seen, like a renderer:
    /// the projection and the multiview layout of its input do not apply
    /// to its output.
    ///
    /// This flag must be set by the filter module (default is `false`).
    pub flat_output: bool,
}

impl VlcGlFilterConfig {
    /// Whether blending is active (`blend` is meaningless when `filter_planes` is `true`).
    pub const fn is_blend_active(self) -> bool {
        !self.filter_planes && self.blend
    }

    /// Resolve effective MSAA level given hardware support and a shared framebuffer's
    /// requested MSAA level.
    pub fn resolve_msaa_level(self, supports_multisampling: bool, max_supported: u32, shared_fb_msaa: u32) -> u32 {
        if self.filter_planes || !supports_multisampling {
            return 0;
        }
        let requested = self.msaa_level.max(shared_fb_msaa);
        requested.min(max_supported)
    }
}

/// Borrowed filter context passed into [`VlcGlFilterOps`] callbacks so callbacks
/// can inspect and update filter state without re-borrowing `ops`.
pub struct VlcGlFilterContext<'a> {
    pub obj: &'a mut VlcObject,
    pub module: Option<&'a mut VlcModule>,
    pub gl: Option<&'a mut VlcGl>,
    pub sampler: Option<&'a mut VlcGlSampler>,
    pub config: &'a mut VlcGlFilterConfig,
}

/// Operations implemented by an OpenGL filter (`struct vlc_gl_filter_ops`).
pub trait VlcGlFilterOps {
    /// Draw the result of the filter to the current framebuffer.
    fn draw(
        &mut self,
        filter: &mut VlcGlFilterContext<'_>,
        pic: &VlcGlPicture,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()>;

    /// Free filter resources.
    fn close(&mut self, _filter: &mut VlcGlFilterContext<'_>) {}

    /// Request a (responsive) filter to adapt its output size (optional).
    ///
    /// A responsive filter is a filter for which the size of the produced
    /// pictures depends on the output (e.g. display) size rather than the
    /// input. This is for example the case for a renderer.
    ///
    /// A new output size is requested (`size_out`). The filter is authorized to
    /// change `size_out` to enforce its own constraints.
    ///
    /// In addition, it may request to the previous filter (if any) an optimal
    /// size it wants to receive (`optimal_in`). If set to a non-zero value,
    /// the previous filter will receive this size as its requested size (and so on).
    /// Otherwise, it will receive the size that it chose when it was opened.
    ///
    /// Returns `true` if the resize is accepted (possibly with a modified
    /// `size_out`), or `false` if the resize is rejected (including on error).
    fn request_output_size(
        &mut self,
        _filter: &mut VlcGlFilterContext<'_>,
        _size_out: &mut VlcGlTexSize,
        _optimal_in: &mut VlcGlTexSize,
    ) -> bool {
        false
    }

    /// Callback to notify input size changes.
    ///
    /// When a filter changes its output size as a result of
    /// `request_output_size`, the next filter is notified by this callback.
    fn on_input_size_change(
        &mut self,
        _filter: &mut VlcGlFilterContext<'_>,
        _size: &VlcGlTexSize,
    ) {
    }
}

/// Filter module entry-point signature (`vlc_gl_filter_open_fn`).
pub type VlcGlFilterOpenFn = fn(
    filter: &mut VlcGlFilter,
    config: &ConfigChain,
    sampler: &mut VlcGlSampler,
    size_out: &mut VlcGlTexSize,
) -> VlcResult<()>;

/// Compile-time callback type check corresponding to `set_callback_opengl_filter(open)`.
pub const fn set_callback_opengl_filter(open: VlcGlFilterOpenFn) -> VlcGlFilterOpenFn {
    open
}

/// OpenGL filter, in charge of a rendering pass (`struct vlc_gl_filter`).
pub struct VlcGlFilter {
    pub obj: VlcObject,
    pub module: Option<VlcModule>,
    pub gl: Option<VlcGl>,
    pub sampler: Option<VlcGlSampler>,
    pub config: VlcGlFilterConfig,
    pub ops: Option<Box<dyn VlcGlFilterOps>>,
}

impl Default for VlcGlFilter {
    fn default() -> Self {
        Self {
            obj: VlcObject::default(),
            module: None,
            gl: None,
            sampler: None,
            config: VlcGlFilterConfig::default(),
            ops: None,
        }
    }
}

impl VlcGlFilter {
    /// Create a new uninitialized filter instance.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            obj: VlcObject {
                name: name.into(),
                vars: BTreeMap::new(),
            },
            module: None,
            gl: None,
            sampler: None,
            config: VlcGlFilterConfig::default(),
            ops: None,
        }
    }

    /// Open and initialize this filter using a [`VlcGlFilterOpenFn`] callback.
    pub fn open(
        &mut self,
        open_fn: VlcGlFilterOpenFn,
        config: &ConfigChain,
        sampler: &mut VlcGlSampler,
        size_out: &mut VlcGlTexSize,
    ) -> VlcResult<()> {
        open_fn(self, config, sampler, size_out)?;
        if self.ops.is_none() {
            return Err(VlcError::Generic(
                "opengl filter open callback did not register ops".to_string(),
            ));
        }
        Ok(())
    }

    /// Execute the filter's `draw` operation.
    pub fn draw(&mut self, pic: &VlcGlPicture, meta: &VlcGlInputMeta) -> VlcResult<()> {
        let Some(mut ops) = self.ops.take() else {
            return Err(VlcError::NoObj);
        };
        let mut ctx = VlcGlFilterContext {
            obj: &mut self.obj,
            module: self.module.as_mut(),
            gl: self.gl.as_mut(),
            sampler: self.sampler.as_mut(),
            config: &mut self.config,
        };
        let res = ops.draw(&mut ctx, pic, meta);
        self.ops = Some(ops);
        res
    }

    /// Request the filter to adapt its output size.
    pub fn request_output_size(
        &mut self,
        size_out: &mut VlcGlTexSize,
        optimal_in: &mut VlcGlTexSize,
    ) -> bool {
        let Some(mut ops) = self.ops.take() else {
            return false;
        };
        let mut ctx = VlcGlFilterContext {
            obj: &mut self.obj,
            module: self.module.as_mut(),
            gl: self.gl.as_mut(),
            sampler: self.sampler.as_mut(),
            config: &mut self.config,
        };
        let accepted = ops.request_output_size(&mut ctx, size_out, optimal_in);
        self.ops = Some(ops);
        accepted
    }

    /// Notify the filter that its input texture size has changed.
    pub fn on_input_size_change(&mut self, size: &VlcGlTexSize) {
        let Some(mut ops) = self.ops.take() else {
            return;
        };
        let mut ctx = VlcGlFilterContext {
            obj: &mut self.obj,
            module: self.module.as_mut(),
            gl: self.gl.as_mut(),
            sampler: self.sampler.as_mut(),
            config: &mut self.config,
        };
        ops.on_input_size_change(&mut ctx, size);
        self.ops = Some(ops);
    }

    /// Close the filter and release its operations/state (idempotent).
    pub fn close(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            let mut ctx = VlcGlFilterContext {
                obj: &mut self.obj,
                module: self.module.as_mut(),
                gl: self.gl.as_mut(),
                sampler: self.sampler.as_mut(),
                config: &mut self.config,
            };
            ops.close(&mut ctx);
        }
    }
}

impl Drop for VlcGlFilter {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct MockResponsiveFilter {
        draw_count: u32,
        last_input_size: VlcGlTexSize,
        closed_flag: Rc<Cell<bool>>,
    }

    impl VlcGlFilterOps for MockResponsiveFilter {
        fn draw(
            &mut self,
            _filter: &mut VlcGlFilterContext<'_>,
            pic: &VlcGlPicture,
            meta: &VlcGlInputMeta,
        ) -> VlcResult<()> {
            if pic.size.is_empty() {
                return Err(VlcError::InvalidArg("empty picture".to_string()));
            }
            if meta.pts == VLC_TICK_INVALID {
                return Err(VlcError::InvalidArg("invalid pts".to_string()));
            }
            self.draw_count += 1;
            Ok(())
        }

        fn close(&mut self, _filter: &mut VlcGlFilterContext<'_>) {
            self.closed_flag.set(true);
        }

        fn request_output_size(
            &mut self,
            _filter: &mut VlcGlFilterContext<'_>,
            size_out: &mut VlcGlTexSize,
            optimal_in: &mut VlcGlTexSize,
        ) -> bool {
            if size_out.is_empty() {
                return false;
            }
            // Clamp output width to even pixels and ask upstream for half-scale input.
            size_out.width &= !1;
            *optimal_in = VlcGlTexSize::new(size_out.width / 2, size_out.height / 2);
            true
        }

        fn on_input_size_change(
            &mut self,
            _filter: &mut VlcGlFilterContext<'_>,
            size: &VlcGlTexSize,
        ) {
            self.last_input_size = *size;
        }
    }

    #[test]
    fn tex_size_and_orientation_helpers() {
        let size = VlcGlTexSize::new(1920, 1080);
        assert!(!size.is_empty());
        assert_eq!(size.pixel_count(), 2_073_600);
        assert_eq!(size.oriented(VideoOrientation::TopLeft), size);
        assert_eq!(
            size.oriented(VideoOrientation::ROTATED_90),
            VlcGlTexSize::new(1080, 1920)
        );
        assert_eq!(VideoOrientation::from_exif(6), Some(VideoOrientation::ROTATED_90));
        assert_eq!(VideoOrientation::ROTATED_90.to_exif(), 6);
        assert!(VideoOrientation::ROTATED_90.is_swap());
        assert!(!VideoOrientation::ROTATED_90.is_mirror());
        assert_eq!(VideoOrientation::TopLeft.hflip(), VideoOrientation::TopRight);
        assert_eq!(VideoOrientation::TopLeft.rotate_180(), VideoOrientation::BottomRight);
    }

    #[test]
    fn filter_config_msaa_and_blend_semantics() {
        let mut cfg = VlcGlFilterConfig::default();
        assert!(!cfg.filter_planes);
        assert!(!cfg.blend);
        assert_eq!(cfg.msaa_level, 0);
        assert!(!cfg.flat_output);

        cfg.blend = true;
        cfg.msaa_level = 4;
        assert!(cfg.is_blend_active());
        assert_eq!(cfg.resolve_msaa_level(true, 8, 2), 4);
        assert_eq!(cfg.resolve_msaa_level(true, 8, 6), 6);
        assert_eq!(cfg.resolve_msaa_level(true, 2, 6), 2);
        assert_eq!(cfg.resolve_msaa_level(false, 8, 6), 0);

        cfg.filter_planes = true;
        assert!(!cfg.is_blend_active());
        assert_eq!(cfg.resolve_msaa_level(true, 8, 4), 0);
    }

    #[test]
    fn filter_lifecycle_draw_resize_and_close() {
        let closed = Rc::new(Cell::new(false));
        let mut filter = VlcGlFilter::new("mock-gl-filter");
        filter.config.flat_output = true;
        filter.ops = Some(Box::new(MockResponsiveFilter {
            draw_count: 0,
            last_input_size: VlcGlTexSize::default(),
            closed_flag: Rc::clone(&closed),
        }));

        let pic = VlcGlPicture {
            size: VlcGlTexSize::new(1280, 720),
            textures: vec![1],
            ..VlcGlPicture::default()
        };
        let meta = VlcGlInputMeta {
            pts: vlc_tick_from_ms(42),
            plane: 0,
            dovi_rpu: None,
            orientation: VideoOrientation::NORMAL,
        };
        assert!(filter.draw(&pic, &meta).is_ok());

        let mut out_size = VlcGlTexSize::new(1921, 1080);
        let mut optimal_in = VlcGlTexSize::default();
        assert!(filter.request_output_size(&mut out_size, &mut optimal_in));
        assert_eq!(out_size, VlcGlTexSize::new(1920, 1080));
        assert_eq!(optimal_in, VlcGlTexSize::new(960, 540));

        filter.on_input_size_change(&optimal_in);
        assert!(!closed.get());

        filter.close();
        assert!(closed.get());
        assert_eq!(filter.draw(&pic, &meta), Err(VlcError::NoObj));
    }

    #[test]
    fn open_fn_validation_and_missing_ops_error() {
        fn empty_open(
            _filter: &mut VlcGlFilter,
            _config: &ConfigChain,
            _sampler: &mut VlcGlSampler,
            _size_out: &mut VlcGlTexSize,
        ) -> VlcResult<()> {
            Ok(())
        }

        let checked = set_callback_opengl_filter(empty_open);
        let mut filter = VlcGlFilter::new("empty");
        let cfg = ConfigChain::new();
        let mut sampler = VlcGlSampler::default();
        let mut size_out = VlcGlTexSize::default();

        let err = filter.open(checked, &cfg, &mut sampler, &mut size_out);
        assert!(matches!(err, Err(VlcError::Generic(_))));
    }
}
