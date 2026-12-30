//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCSnowEffectView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCSnowEffectView.m` (and paired headers
//!   `VLCSnowEffectView.h`, `shaders/VLCShaderTypes.h`)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   matching upstream `modules/gui/macosx/views/VLCSnowEffectView.m`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Pipeline descriptor label (`pipelineDescriptor.label = @"Snow Pipeline"`).
pub const SNOW_PIPELINE_LABEL: &str = "Snow Pipeline";

/// Vertex shader function name (`newFunctionWithName:@"snowVertexShader"`).
pub const SNOW_VERTEX_SHADER_NAME: &str = "snowVertexShader";

/// Fragment shader function name (`newFunctionWithName:@"snowFragmentShader"`).
pub const SNOW_FRAGMENT_SHADER_NAME: &str = "snowFragmentShader";

/// Per-frame command buffer label (`@"Snow Frame Command Buffer"`).
pub const SNOW_COMMAND_BUFFER_LABEL: &str = "Snow Frame Command Buffer";

/// Render command encoder label (`@"Snow Render Encoder"`).
pub const SNOW_RENDER_ENCODER_LABEL: &str = "Snow Render Encoder";

/// Default number of snowflake instances (`_snowflakeCount = 200`).
pub const DEFAULT_SNOWFLAKE_COUNT: usize = 200;

/// Number of vertices in the instanced unit quad (`vertexCount:6`).
pub const QUAD_VERTEX_COUNT: usize = 6;

/// Vertex buffer index for quad corner vertices (`[[buffer(0)]]`).
pub const VERTEX_BUFFER_INDEX: usize = 0;

/// Vertex buffer index for per-instance snowflake data (`[[buffer(1)]]`).
pub const SNOWFLAKE_BUFFER_INDEX: usize = 1;

/// Vertex buffer index for global uniforms (`[[buffer(2)]]`).
pub const VERTEX_UNIFORM_BUFFER_INDEX: usize = 2;

/// Fragment buffer index for global uniforms (`[[buffer(0)]]`).
pub const FRAGMENT_UNIFORM_BUFFER_INDEX: usize = 0;

/// Shared `VertexIn` struct from `shaders/VLCShaderTypes.h`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VertexIn {
    pub position: [f32; 2],
}

impl VertexIn {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { position: [x, y] }
    }
}

/// Shared `Snowflake` struct from `shaders/VLCShaderTypes.h`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Snowflake {
    /// `x`, `y` (initial normalized screen position), `z` (depth/parallax factor `0.0..1.0`).
    pub initial_position: [f32; 3],
    /// Random seed in `[0.0, 1.0)`.
    pub random_seed: f32,
}

impl Snowflake {
    pub const fn new(x: f32, y: f32, z: f32, random_seed: f32) -> Self {
        Self {
            initial_position: [x, y, z],
            random_seed,
        }
    }
}

/// Shared `Uniforms` struct from `shaders/VLCShaderTypes.h`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Uniforms {
    /// Elapsed animation time in seconds.
    pub time: f32,
    /// Viewport drawable width and height in pixels.
    pub resolution: [f32; 2],
}

impl Uniforms {
    pub const fn new(time: f32, width: f32, height: f32) -> Self {
        Self {
            time,
            resolution: [width, height],
        }
    }
}

/// Unit quad vertices (`quadVertices` in `-[VLCSnowEffectView setup]`).
pub const QUAD_VERTICES: [VertexIn; QUAD_VERTEX_COUNT] = [
    // Triangle 1 (positions from -0.5 to 0.5 for a unit quad centered at origin)
    VertexIn::new(-0.5, 0.5),  // Top-left
    VertexIn::new(-0.5, -0.5), // Bottom-left
    VertexIn::new(0.5, -0.5),  // Bottom-right
    // Triangle 2
    VertexIn::new(0.5, -0.5),  // Bottom-right
    VertexIn::new(0.5, 0.5),   // Top-right
    VertexIn::new(-0.5, 0.5),  // Top-left
];

/// 2D point mirroring AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring AppKit `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0)
    }
}

/// RGBA color mirroring AppKit `NSColor` (`clearColor`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl NsColor {
    pub const fn rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub const fn clear_color() -> Self {
        Self::rgba(0.0, 0.0, 0.0, 0.0)
    }
}

/// Metal clear color mirroring `MTLClearColor`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MtlClearColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl MtlClearColor {
    pub const fn make(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

/// Autoresizing mask bitflags mirroring `NSViewAutoresizing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct NsAutoresizingMask(pub u32);

impl NsAutoresizingMask {
    pub const NONE: Self = Self(0);
    pub const WIDTH_SIZABLE: Self = Self(1 << 1);
    pub const HEIGHT_SIZABLE: Self = Self(1 << 4);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// CoreAnimation layer properties mirroring `CALayer` / `CAMetalLayer`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaLayer {
    pub opaque: bool,
    pub background_color: Option<NsColor>,
}

impl Default for CaLayer {
    fn default() -> Self {
        Self {
            opaque: true,
            background_color: None,
        }
    }
}

/// Metal pixel format mirroring `MTLPixelFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MtlPixelFormat {
    #[default]
    Bgra8Unorm,
}

/// Metal blend operation mirroring `MTLBlendOperation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MtlBlendOperation {
    #[default]
    Add,
}

/// Metal blend factor mirroring `MTLBlendFactor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MtlBlendFactor {
    #[default]
    One,
    SourceAlpha,
}

/// Metal resource storage mode mirroring `MTLResourceOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MtlResourceOptions {
    #[default]
    StorageModeShared,
}

/// Metal primitive topology mirroring `MTLPrimitiveType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MtlPrimitiveType {
    Point,
    #[default]
    Triangle,
}

/// Render pipeline color attachment configuration (`MTLRenderPipelineColorAttachmentDescriptor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MtlRenderPipelineColorAttachmentDescriptor {
    pub pixel_format: MtlPixelFormat,
    pub blending_enabled: bool,
    pub rgb_blend_operation: MtlBlendOperation,
    pub alpha_blend_operation: MtlBlendOperation,
    pub source_rgb_blend_factor: MtlBlendFactor,
    pub source_alpha_blend_factor: MtlBlendFactor,
    pub destination_rgb_blend_factor: MtlBlendFactor,
    pub destination_alpha_blend_factor: MtlBlendFactor,
}

/// Metal shader function handle mirroring `id<MTLFunction>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtlFunction {
    pub name: String,
}

/// Metal render pipeline descriptor mirroring `MTLRenderPipelineDescriptor`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MtlRenderPipelineDescriptor {
    pub label: String,
    pub vertex_function: Option<MtlFunction>,
    pub fragment_function: Option<MtlFunction>,
    pub color_attachments: [MtlRenderPipelineColorAttachmentDescriptor; 1],
}

/// Compiled Metal render pipeline state mirroring `id<MTLRenderPipelineState>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtlRenderPipelineState {
    pub label: String,
    pub vertex_function: MtlFunction,
    pub fragment_function: MtlFunction,
    pub color_attachment: MtlRenderPipelineColorAttachmentDescriptor,
}

/// Metal GPU buffer handle mirroring `id<MTLBuffer>`.
#[derive(Debug, Clone, PartialEq)]
pub struct MtlBuffer<T> {
    pub contents: Vec<T>,
    pub options: MtlResourceOptions,
}

impl<T: Clone> MtlBuffer<T> {
    pub fn with_items(items: Vec<T>, options: MtlResourceOptions) -> Self {
        Self {
            contents: items,
            options,
        }
    }

    pub fn byte_len(&self) -> usize {
        self.contents.len() * std::mem::size_of::<T>()
    }
}

/// Render pass descriptor mirroring `MTLRenderPassDescriptor`.
#[derive(Debug, Clone, PartialEq)]
pub struct MtlRenderPassDescriptor {
    pub clear_color: MtlClearColor,
    pub color_pixel_format: MtlPixelFormat,
}

impl Default for MtlRenderPassDescriptor {
    fn default() -> Self {
        Self {
            clear_color: MtlClearColor::make(0.0, 0.0, 0.0, 0.0),
            color_pixel_format: MtlPixelFormat::Bgra8Unorm,
        }
    }
}

/// Drawable handle mirroring `id<CAMetalDrawable>` / `view.currentDrawable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtlDrawable {
    pub id: u64,
}

/// Identifies a bound buffer slot on a render command encoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoundBufferTag {
    VertexQuad,
    Snowflakes,
    Uniforms,
}

/// Recorded buffer binding (`setVertexBuffer:offset:atIndex:` / `setFragmentBuffer:offset:atIndex:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferBinding {
    pub tag: BoundBufferTag,
    pub offset: usize,
    pub index: usize,
}

/// Recorded instanced primitive draw call (`drawPrimitives:vertexStart:vertexCount:instanceCount:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrawPrimitivesCall {
    pub primitive_type: MtlPrimitiveType,
    pub vertex_start: usize,
    pub vertex_count: usize,
    pub instance_count: usize,
}

/// Recorded Metal render command encoder mirroring `id<MTLRenderCommandEncoder>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtlRenderCommandEncoder {
    pub label: String,
    pub pipeline_state_label: Option<String>,
    pub vertex_buffers: Vec<BufferBinding>,
    pub fragment_buffers: Vec<BufferBinding>,
    pub draw_calls: Vec<DrawPrimitivesCall>,
    pub ended: bool,
}

impl MtlRenderCommandEncoder {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            pipeline_state_label: None,
            vertex_buffers: Vec::new(),
            fragment_buffers: Vec::new(),
            draw_calls: Vec::new(),
            ended: false,
        }
    }

    pub fn set_render_pipeline_state(&mut self, state: &MtlRenderPipelineState) {
        self.pipeline_state_label = Some(state.label.clone());
    }

    pub fn set_vertex_buffer(&mut self, tag: BoundBufferTag, offset: usize, index: usize) {
        self.vertex_buffers.push(BufferBinding { tag, offset, index });
    }

    pub fn set_fragment_buffer(&mut self, tag: BoundBufferTag, offset: usize, index: usize) {
        self.fragment_buffers.push(BufferBinding { tag, offset, index });
    }

    pub fn draw_primitives(
        &mut self,
        primitive_type: MtlPrimitiveType,
        vertex_start: usize,
        vertex_count: usize,
        instance_count: usize,
    ) {
        self.draw_calls.push(DrawPrimitivesCall {
            primitive_type,
            vertex_start,
            vertex_count,
            instance_count,
        });
    }

    pub fn end_encoding(&mut self) {
        self.ended = true;
    }
}

/// Recorded Metal command buffer mirroring `id<MTLCommandBuffer>`.
#[derive(Debug, Clone, PartialEq)]
pub struct MtlCommandBuffer {
    pub label: String,
    pub render_pass_descriptor: Option<MtlRenderPassDescriptor>,
    pub encoders: Vec<MtlRenderCommandEncoder>,
    pub presented_drawable: Option<MtlDrawable>,
    pub committed: bool,
    pub waited_until_completed: bool,
}

impl MtlCommandBuffer {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            render_pass_descriptor: None,
            encoders: Vec::new(),
            presented_drawable: None,
            committed: false,
            waited_until_completed: false,
        }
    }

    pub fn present_drawable(&mut self, drawable: MtlDrawable) {
        self.presented_drawable = Some(drawable);
    }

    pub fn commit(&mut self) {
        self.committed = true;
    }

    pub fn wait_until_completed(&mut self) {
        self.waited_until_completed = true;
    }
}

/// Metal shader library mirroring `id<MTLLibrary>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtlLibrary {
    pub functions: Vec<String>,
}

impl Default for MtlLibrary {
    fn default() -> Self {
        Self {
            functions: vec![
                SNOW_VERTEX_SHADER_NAME.to_owned(),
                SNOW_FRAGMENT_SHADER_NAME.to_owned(),
            ],
        }
    }
}

impl MtlLibrary {
    pub fn new_function_with_name(&self, name: &str) -> Option<MtlFunction> {
        self.functions
            .iter()
            .find(|f| f.as_str() == name)
            .map(|f| MtlFunction { name: f.clone() })
    }
}

/// Metal command queue mirroring `id<MTLCommandQueue>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MtlCommandQueue {
    pub device_name: String,
    pub submitted_count: u64,
}

/// Metal device mirroring `id<MTLDevice>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtlDevice {
    pub name: String,
}

impl Default for MtlDevice {
    fn default() -> Self {
        Self {
            name: "Default Metal GPU".to_owned(),
        }
    }
}

impl MtlDevice {
    pub fn new_command_queue(&self) -> MtlCommandQueue {
        MtlCommandQueue {
            device_name: self.name.clone(),
            submitted_count: 0,
        }
    }

    pub fn new_render_pipeline_state(
        &self,
        descriptor: &MtlRenderPipelineDescriptor,
    ) -> VlcResult<MtlRenderPipelineState> {
        let vertex_function = descriptor
            .vertex_function
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("missing vertexFunction".to_owned()))?;
        let fragment_function = descriptor
            .fragment_function
            .clone()
            .ok_or_else(|| VlcError::InvalidArg("missing fragmentFunction".to_owned()))?;
        Ok(MtlRenderPipelineState {
            label: descriptor.label.clone(),
            vertex_function,
            fragment_function,
            color_attachment: descriptor.color_attachments[0],
        })
    }
}

/// Metal resources obtained from `VLCMain.sharedInstance`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMainMetalContext {
    pub metal_device: Option<MtlDevice>,
    pub metal_library: Option<MtlLibrary>,
}

impl VlcMainMetalContext {
    pub fn shared_default() -> Self {
        Self {
            metal_device: Some(MtlDevice::default()),
            metal_library: Some(MtlLibrary::default()),
        }
    }
}

/// MetalKit view mirroring `MTKView`.
#[derive(Debug, Clone, PartialEq)]
pub struct MtkView {
    pub frame: NsRect,
    pub drawable_size: NsSize,
    pub device: Option<MtlDevice>,
    pub autoresizing_mask: NsAutoresizingMask,
    pub color_pixel_format: MtlPixelFormat,
    pub clear_color: MtlClearColor,
    pub layer: CaLayer,
    pub paused: bool,
    pub enable_set_needs_display: bool,
    pub current_render_pass_descriptor: Option<MtlRenderPassDescriptor>,
    pub current_drawable: Option<MtlDrawable>,
}

impl MtkView {
    /// Mirrors `[[MTKView alloc] initWithFrame:frame device:device]`.
    pub fn init_with_frame(frame: NsRect, device: MtlDevice) -> Self {
        Self {
            frame,
            drawable_size: frame.size,
            device: Some(device),
            autoresizing_mask: NsAutoresizingMask::NONE,
            color_pixel_format: MtlPixelFormat::Bgra8Unorm,
            clear_color: MtlClearColor::make(0.0, 0.0, 0.0, 0.0),
            layer: CaLayer::default(),
            paused: true,
            enable_set_needs_display: true,
            current_render_pass_descriptor: Some(MtlRenderPassDescriptor::default()),
            current_drawable: Some(MtlDrawable { id: 1 }),
        }
    }
}

/// Minimal archive coder placeholder mirroring `NSCoder` for `initWithCoder:` / `encodeWithCoder:`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsCoder {
    pub allows_keyed_coding: bool,
    pub encoded_super: bool,
}

impl NsCoder {
    pub const fn new(allows_keyed_coding: bool) -> Self {
        Self {
            allows_keyed_coding,
            encoded_super: false,
        }
    }
}

/// Deterministic PRNG matching `arc4random_uniform(upper_bound)` semantics for snowflake seeding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub const DEFAULT_SEED: u64 = 0x564C_4353_4E4F_5731; // "VLCSNOW1"

    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { Self::DEFAULT_SEED } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Returns a value uniformly distributed in `0..upper_bound` (0 when `upper_bound == 0`).
    pub fn uniform_u32(&mut self, upper_bound: u32) -> u32 {
        if upper_bound == 0 {
            return 0;
        }
        (self.next_u64() >> 32) as u32 % upper_bound
    }
}

impl Default for DeterministicRng {
    fn default() -> Self {
        Self::new(Self::DEFAULT_SEED)
    }
}

/// Generates `count` snowflakes matching the exact distribution of `-[VLCSnowEffectView setup]`.
pub fn generate_snowflakes(count: usize, rng: &mut DeterministicRng) -> Vec<Snowflake> {
    let mut snowflakes = Vec::with_capacity(count);
    for _ in 0..count {
        let x = (rng.uniform_u32(2000) as f32 / 1000.0) - 1.0;
        let y = (rng.uniform_u32(2000) as f32 / 1000.0) - 1.0;
        let z = rng.uniform_u32(1000) as f32 / 1000.0;
        let random_seed = rng.uniform_u32(1000) as f32 / 1000.0;
        snowflakes.push(Snowflake::new(x, y, z, random_seed));
    }
    snowflakes
}

/// Subview slot owned by [`VlcSnowEffectView`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnowEffectSubview {
    MtkView,
}

/// Metal-backed snow particle overlay view.
///
/// Pure-Rust port of `VLCSnowEffectView : NSView<MTKViewDelegate>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcSnowEffectView {
    pub frame: NsRect,
    pub wants_layer: bool,
    pub layer: CaLayer,
    pub subviews: Vec<SnowEffectSubview>,
    mtk_view: Option<MtkView>,
    start_time: f64,
    command_queue: Option<MtlCommandQueue>,
    vertex_function: Option<MtlFunction>,
    fragment_function: Option<MtlFunction>,
    pipeline_state: Option<MtlRenderPipelineState>,
    vertex_buffer: Option<MtlBuffer<VertexIn>>,
    uniform_buffer: Option<MtlBuffer<Uniforms>>,
    snowflake_data_buffer: Option<MtlBuffer<Snowflake>>,
    snowflake_count: usize,
}

impl VlcSnowEffectView {
    /// Equivalent to `-[VLCSnowEffectView init]`.
    pub fn init() -> VlcResult<Self> {
        Self::init_with_frame(NsRect::zero())
    }

    /// Equivalent to `-[VLCSnowEffectView initWithCoder:]`.
    pub fn init_with_coder(_coder: &NsCoder) -> VlcResult<Self> {
        Self::init_with_frame(NsRect::zero())
    }

    /// Equivalent to `-[VLCSnowEffectView encodeWithCoder:]`.
    pub fn encode_with_coder(&self, coder: &mut NsCoder) {
        coder.encoded_super = true;
    }

    /// Equivalent to `-[VLCSnowEffectView initWithFrame:]`.
    pub fn init_with_frame(frame_rect: NsRect) -> VlcResult<Self> {
        Self::init_with_frame_and_context(
            frame_rect,
            &VlcMainMetalContext::shared_default(),
            0.0,
            DeterministicRng::default(),
        )
    }

    /// Constructs `VlcSnowEffectView` with explicit Metal context, start timestamp, and RNG.
    pub fn init_with_frame_and_context(
        frame_rect: NsRect,
        main_context: &VlcMainMetalContext,
        start_time_secs: f64,
        mut rng: DeterministicRng,
    ) -> VlcResult<Self> {
        let mut view = Self {
            frame: frame_rect,
            wants_layer: false,
            layer: CaLayer::default(),
            subviews: Vec::new(),
            mtk_view: None,
            start_time: 0.0,
            command_queue: None,
            vertex_function: None,
            fragment_function: None,
            pipeline_state: None,
            vertex_buffer: None,
            uniform_buffer: None,
            snowflake_data_buffer: None,
            snowflake_count: 0,
        };
        view.setup_with_context(main_context, start_time_secs, &mut rng)?;
        Ok(view)
    }

    /// Equivalent to `-[VLCSnowEffectView setup]` using default Metal context and RNG.
    pub fn setup(&mut self) -> VlcResult<()> {
        let mut rng = DeterministicRng::default();
        self.setup_with_context(&VlcMainMetalContext::shared_default(), 0.0, &mut rng)
    }

    /// Configurable `-[VLCSnowEffectView setup]` body.
    pub fn setup_with_context(
        &mut self,
        main_context: &VlcMainMetalContext,
        start_time_secs: f64,
        rng: &mut DeterministicRng,
    ) -> VlcResult<()> {
        self.wants_layer = true;
        self.layer.background_color = Some(NsColor::clear_color());

        let metal_device = main_context
            .metal_device
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("main.metalDevice must not be nil".to_owned()))?
            .clone();
        let metal_library = main_context
            .metal_library
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("main.metalLibrary must not be nil".to_owned()))?;

        let mut mtk_view = MtkView::init_with_frame(self.frame, metal_device.clone());
        mtk_view.autoresizing_mask =
            NsAutoresizingMask::WIDTH_SIZABLE.union(NsAutoresizingMask::HEIGHT_SIZABLE);
        mtk_view.color_pixel_format = MtlPixelFormat::Bgra8Unorm;
        mtk_view.clear_color = MtlClearColor::make(0.0, 0.0, 0.0, 0.0);
        mtk_view.layer.opaque = false;
        mtk_view.layer.background_color = Some(NsColor::clear_color());

        self.subviews.clear();
        self.subviews.push(SnowEffectSubview::MtkView);

        let command_queue = metal_device.new_command_queue();
        let vertex_function = metal_library
            .new_function_with_name(SNOW_VERTEX_SHADER_NAME)
            .ok_or_else(|| VlcError::NotFound(SNOW_VERTEX_SHADER_NAME.to_owned()))?;
        let fragment_function = metal_library
            .new_function_with_name(SNOW_FRAGMENT_SHADER_NAME)
            .ok_or_else(|| VlcError::NotFound(SNOW_FRAGMENT_SHADER_NAME.to_owned()))?;

        let pipeline_descriptor = MtlRenderPipelineDescriptor {
            label: SNOW_PIPELINE_LABEL.to_owned(),
            vertex_function: Some(vertex_function.clone()),
            fragment_function: Some(fragment_function.clone()),
            color_attachments: [MtlRenderPipelineColorAttachmentDescriptor {
                pixel_format: mtk_view.color_pixel_format,
                blending_enabled: true,
                rgb_blend_operation: MtlBlendOperation::Add,
                alpha_blend_operation: MtlBlendOperation::Add,
                source_rgb_blend_factor: MtlBlendFactor::SourceAlpha,
                source_alpha_blend_factor: MtlBlendFactor::SourceAlpha,
                destination_rgb_blend_factor: MtlBlendFactor::One,
                destination_alpha_blend_factor: MtlBlendFactor::One,
            }],
        };

        let pipeline_state = metal_device.new_render_pipeline_state(&pipeline_descriptor)?;

        let vertex_buffer =
            MtlBuffer::with_items(QUAD_VERTICES.to_vec(), MtlResourceOptions::StorageModeShared);

        let initial_uniforms = Uniforms::new(
            0.0,
            mtk_view.drawable_size.width as f32,
            mtk_view.drawable_size.height as f32,
        );
        let uniform_buffer =
            MtlBuffer::with_items(vec![initial_uniforms], MtlResourceOptions::StorageModeShared);

        self.snowflake_count = DEFAULT_SNOWFLAKE_COUNT;
        let snowflakes = generate_snowflakes(self.snowflake_count, rng);
        let snowflake_data_buffer =
            MtlBuffer::with_items(snowflakes, MtlResourceOptions::StorageModeShared);

        mtk_view.paused = false;
        mtk_view.enable_set_needs_display = false;

        self.mtk_view = Some(mtk_view);
        self.command_queue = Some(command_queue);
        self.vertex_function = Some(vertex_function);
        self.fragment_function = Some(fragment_function);
        self.pipeline_state = Some(pipeline_state);
        self.vertex_buffer = Some(vertex_buffer);
        self.uniform_buffer = Some(uniform_buffer);
        self.snowflake_data_buffer = Some(snowflake_data_buffer);
        self.start_time = start_time_secs;

        Ok(())
    }

    /// Mirrors `-[VLCSnowEffectView isOpaque]` (always returns `NO`).
    pub const fn is_opaque(&self) -> bool {
        false
    }

    /// Read-only access to `@property MTKView *mtkView`.
    pub fn mtk_view(&self) -> Option<&MtkView> {
        self.mtk_view.as_ref()
    }

    /// Mutable access to `@property MTKView *mtkView`.
    pub fn mtk_view_mut(&mut self) -> Option<&mut MtkView> {
        self.mtk_view.as_mut()
    }

    pub fn start_time(&self) -> f64 {
        self.start_time
    }

    pub fn snowflake_count(&self) -> usize {
        self.snowflake_count
    }

    pub fn pipeline_state(&self) -> Option<&MtlRenderPipelineState> {
        self.pipeline_state.as_ref()
    }

    pub fn uniforms(&self) -> Option<&Uniforms> {
        self.uniform_buffer
            .as_ref()
            .and_then(|buf| buf.contents.first())
    }

    pub fn snowflakes(&self) -> Option<&[Snowflake]> {
        self.snowflake_data_buffer
            .as_ref()
            .map(|buf| buf.contents.as_slice())
    }

    pub fn quad_vertices(&self) -> Option<&[VertexIn]> {
        self.vertex_buffer
            .as_ref()
            .map(|buf| buf.contents.as_slice())
    }

    /// Mirrors `-[VLCSnowEffectView mtkView:drawableSizeWillChange:]`.
    pub fn mtk_view_drawable_size_will_change(&mut self, size: NsSize) -> VlcResult<()> {
        if let Some(mtk_view) = self.mtk_view.as_mut() {
            mtk_view.drawable_size = size;
        }
        let uniform_buffer = self
            .uniform_buffer
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        if let Some(uniforms) = uniform_buffer.contents.first_mut() {
            uniforms.resolution = [size.width as f32, size.height as f32];
        }
        Ok(())
    }

    /// Mirrors `-[VLCSnowEffectView drawInMTKView:]` at timestamp `current_time_secs`.
    ///
    /// Returns `Ok(None)` when `mtkView.currentRenderPassDescriptor` is `None`
    /// (view not yet ready, matching upstream early return).
    pub fn draw_in_mtk_view(
        &mut self,
        current_time_secs: f64,
    ) -> VlcResult<Option<MtlCommandBuffer>> {
        let mtk_view = self.mtk_view.as_ref().ok_or(VlcError::NoObj)?;
        let pipeline_state = self.pipeline_state.as_ref().ok_or(VlcError::NoObj)?;
        let command_queue = self.command_queue.as_mut().ok_or(VlcError::NoObj)?;

        let mut command_buffer = MtlCommandBuffer::new(SNOW_COMMAND_BUFFER_LABEL);

        let Some(render_pass_descriptor) = mtk_view.current_render_pass_descriptor.clone() else {
            return Ok(None);
        };
        command_buffer.render_pass_descriptor = Some(render_pass_descriptor);

        let mut encoder = MtlRenderCommandEncoder::new(SNOW_RENDER_ENCODER_LABEL);
        encoder.set_render_pipeline_state(pipeline_state);

        let drawable_size = mtk_view.drawable_size;
        let current_drawable = mtk_view.current_drawable.clone();

        let uniform_buffer = self.uniform_buffer.as_mut().ok_or(VlcError::NoObj)?;
        if let Some(uniforms) = uniform_buffer.contents.first_mut() {
            uniforms.time = (current_time_secs - self.start_time) as f32;
            uniforms.resolution = [drawable_size.width as f32, drawable_size.height as f32];
        }

        encoder.set_vertex_buffer(BoundBufferTag::Uniforms, 0, VERTEX_UNIFORM_BUFFER_INDEX);
        encoder.set_vertex_buffer(BoundBufferTag::Snowflakes, 0, SNOWFLAKE_BUFFER_INDEX);
        encoder.set_vertex_buffer(BoundBufferTag::VertexQuad, 0, VERTEX_BUFFER_INDEX);
        encoder.set_fragment_buffer(BoundBufferTag::Uniforms, 0, FRAGMENT_UNIFORM_BUFFER_INDEX);

        encoder.draw_primitives(
            MtlPrimitiveType::Triangle,
            0,
            QUAD_VERTEX_COUNT,
            self.snowflake_count,
        );
        encoder.end_encoding();

        command_buffer.encoders.push(encoder);
        if let Some(drawable) = current_drawable {
            command_buffer.present_drawable(drawable);
        }
        command_buffer.commit();
        command_buffer.wait_until_completed();
        command_queue.submitted_count = command_queue.submitted_count.saturating_add(1);

        Ok(Some(command_buffer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_configures_pipeline_buffers_and_snowflakes() {
        let frame = NsRect::new(0.0, 0.0, 1280.0, 720.0);
        let view = VlcSnowEffectView::init_with_frame(frame).expect("setup should succeed");

        assert!(view.wants_layer);
        assert!(!view.is_opaque());
        assert_eq!(view.layer.background_color, Some(NsColor::clear_color()));
        assert_eq!(view.subviews, vec![SnowEffectSubview::MtkView]);
        assert_eq!(view.snowflake_count(), DEFAULT_SNOWFLAKE_COUNT);

        let mtk = view.mtk_view().expect("mtkView should exist");
        assert!(!mtk.paused);
        assert!(!mtk.enable_set_needs_display);
        assert!(!mtk.layer.opaque);
        assert_eq!(mtk.color_pixel_format, MtlPixelFormat::Bgra8Unorm);
        assert!(
            mtk.autoresizing_mask
                .contains(NsAutoresizingMask::WIDTH_SIZABLE.union(NsAutoresizingMask::HEIGHT_SIZABLE))
        );

        let pipeline = view.pipeline_state().expect("pipeline state should exist");
        assert_eq!(pipeline.label, SNOW_PIPELINE_LABEL);
        assert_eq!(pipeline.vertex_function.name, SNOW_VERTEX_SHADER_NAME);
        assert_eq!(pipeline.fragment_function.name, SNOW_FRAGMENT_SHADER_NAME);
        assert!(pipeline.color_attachment.blending_enabled);
        assert_eq!(
            pipeline.color_attachment.source_rgb_blend_factor,
            MtlBlendFactor::SourceAlpha
        );
        assert_eq!(
            pipeline.color_attachment.destination_rgb_blend_factor,
            MtlBlendFactor::One
        );

        let quad = view.quad_vertices().expect("quad vertices should exist");
        assert_eq!(quad.len(), QUAD_VERTEX_COUNT);
        assert_eq!(quad, &QUAD_VERTICES);

        let flakes = view.snowflakes().expect("snowflakes should exist");
        assert_eq!(flakes.len(), DEFAULT_SNOWFLAKE_COUNT);
        for flake in flakes {
            assert!((-1.0..1.0).contains(&flake.initial_position[0]));
            assert!((-1.0..1.0).contains(&flake.initial_position[1]));
            assert!((0.0..1.0).contains(&flake.initial_position[2]));
            assert!((0.0..1.0).contains(&flake.random_seed));
        }
    }

    #[test]
    fn drawable_size_change_and_draw_encode_expected_commands() {
        let mut view = VlcSnowEffectView::init_with_frame_and_context(
            NsRect::new(0.0, 0.0, 800.0, 600.0),
            &VlcMainMetalContext::shared_default(),
            10.0,
            DeterministicRng::default(),
        )
        .expect("init should succeed");

        view.mtk_view_drawable_size_will_change(NsSize::new(1920.0, 1080.0))
            .expect("resize should update uniforms");
        assert_eq!(view.uniforms().unwrap().resolution, [1920.0, 1080.0]);

        let cmd = view
            .draw_in_mtk_view(12.5)
            .expect("draw should succeed")
            .expect("render pass descriptor is present");

        assert_eq!(cmd.label, SNOW_COMMAND_BUFFER_LABEL);
        assert!(cmd.committed);
        assert!(cmd.waited_until_completed);
        assert_eq!(cmd.presented_drawable, Some(MtlDrawable { id: 1 }));
        assert_eq!(view.uniforms().unwrap().time, 2.5);
        assert_eq!(view.uniforms().unwrap().resolution, [1920.0, 1080.0]);

        assert_eq!(cmd.encoders.len(), 1);
        let enc = &cmd.encoders[0];
        assert_eq!(enc.label, SNOW_RENDER_ENCODER_LABEL);
        assert_eq!(enc.pipeline_state_label.as_deref(), Some(SNOW_PIPELINE_LABEL));
        assert!(enc.ended);
        assert_eq!(
            enc.vertex_buffers,
            vec![
                BufferBinding {
                    tag: BoundBufferTag::Uniforms,
                    offset: 0,
                    index: 2,
                },
                BufferBinding {
                    tag: BoundBufferTag::Snowflakes,
                    offset: 0,
                    index: 1,
                },
                BufferBinding {
                    tag: BoundBufferTag::VertexQuad,
                    offset: 0,
                    index: 0,
                },
            ]
        );
        assert_eq!(
            enc.fragment_buffers,
            vec![BufferBinding {
                tag: BoundBufferTag::Uniforms,
                offset: 0,
                index: 0,
            }]
        );
        assert_eq!(
            enc.draw_calls,
            vec![DrawPrimitivesCall {
                primitive_type: MtlPrimitiveType::Triangle,
                vertex_start: 0,
                vertex_count: QUAD_VERTEX_COUNT,
                instance_count: DEFAULT_SNOWFLAKE_COUNT,
            }]
        );
    }

    #[test]
    fn draw_skips_frame_when_render_pass_descriptor_missing() {
        let mut view = VlcSnowEffectView::init().expect("init should succeed");
        view.mtk_view_mut().unwrap().current_render_pass_descriptor = None;
        let result = view.draw_in_mtk_view(1.0).expect("missing descriptor is non-fatal");
        assert!(result.is_none());
    }

    #[test]
    fn init_with_missing_metal_device_or_shader_returns_error() {
        let missing_device = VlcMainMetalContext {
            metal_device: None,
            metal_library: Some(MtlLibrary::default()),
        };
        let err = VlcSnowEffectView::init_with_frame_and_context(
            NsRect::zero(),
            &missing_device,
            0.0,
            DeterministicRng::default(),
        )
        .expect_err("missing metal device should error");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let missing_shader = VlcMainMetalContext {
            metal_device: Some(MtlDevice::default()),
            metal_library: Some(MtlLibrary {
                functions: vec![SNOW_VERTEX_SHADER_NAME.to_owned()],
            }),
        };
        let err = VlcSnowEffectView::init_with_frame_and_context(
            NsRect::zero(),
            &missing_shader,
            0.0,
            DeterministicRng::default(),
        )
        .expect_err("missing fragment shader should error");
        assert_eq!(err, VlcError::NotFound(SNOW_FRAGMENT_SHADER_NAME.to_owned()));
    }

    #[test]
    fn coder_roundtrip_and_idempotent_setup() {
        let mut coder = NsCoder::new(true);
        let mut view = VlcSnowEffectView::init_with_coder(&coder).expect("init_with_coder");
        view.encode_with_coder(&mut coder);
        assert!(coder.encoded_super);

        view.setup().expect("second setup succeeds");
        assert_eq!(view.subviews, vec![SnowEffectSubview::MtkView]);
        assert_eq!(view.snowflake_count(), DEFAULT_SNOWFLAKE_COUNT);
    }
}
