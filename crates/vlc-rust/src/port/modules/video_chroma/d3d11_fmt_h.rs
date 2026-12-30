//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/d3d11_fmt.h` (D3D11 helper calls).
//!
//! Upstream provenance:
//! - Source: `modules/video_chroma/d3d11_fmt.h` (~239 LOC)
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs
//! - Author: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This file is 100% self-contained safe pure Rust using only `std` and `crate::prelude::*`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum number of shader resource views / texture planes per D3D11 picture
/// (`DXGI_MAX_SHADER_VIEW` from `dxgi_fmt.h`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Index to use for texture/resource entries that use a known DXGI format
/// (i.e. not `DXGI_FORMAT_UNKNOWN`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// FourCC for 4:2:0 8-bpc opaque D3D11 surface (`VLC_CODEC_D3D11_OPAQUE`).
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
/// FourCC for 4:2:0 10-bpc opaque D3D11 surface (`VLC_CODEC_D3D11_OPAQUE_10B`).
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
/// FourCC for RGBA opaque D3D11 surface (`VLC_CODEC_D3D11_OPAQUE_RGBA`).
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
/// FourCC for BGRA opaque D3D11 surface (`VLC_CODEC_D3D11_OPAQUE_BGRA`).
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
/// FourCC for 4:2:0 8-bpc opaque D3D11 surface with alpha plane (`VLC_CODEC_D3D11_OPAQUE_ALPHA`).
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");

/// Format family flags matching `DXGI_RGB_FORMAT` / `DXGI_YUV_FORMAT` in `dxgi_fmt.h`.
pub const DXGI_RGB_FORMAT: i32 = 1 << 0;
pub const DXGI_YUV_FORMAT: i32 = 1 << 1;

/// CPU/GPU chroma flags matching `DXGI_CHROMA_CPU` / `DXGI_CHROMA_GPU` in `dxgi_fmt.h`.
pub const DXGI_CHROMA_CPU: i32 = 1;
pub const DXGI_CHROMA_GPU: i32 = 2;

/// Pure-Rust representation of `DXGI_FORMAT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DxgiFormat(pub u32);

impl DxgiFormat {
    pub const UNKNOWN: Self = Self(0);
    pub const R16G16B16A16_UNORM: Self = Self(11);
    pub const R10G10B10A2_UNORM: Self = Self(24);
    pub const R8G8B8A8_UNORM: Self = Self(28);
    pub const R16G16_UNORM: Self = Self(35);
    pub const R8G8_UNORM: Self = Self(49);
    pub const R16_UNORM: Self = Self(56);
    pub const R8_UNORM: Self = Self(61);
    pub const B5G6R5_UNORM: Self = Self(85);
    pub const B8G8R8A8_UNORM: Self = Self(87);
    pub const B8G8R8X8_UNORM: Self = Self(88);
    pub const AYUV: Self = Self(100);
    pub const NV12: Self = Self(103);
    pub const P010: Self = Self(104);
    pub const P016: Self = Self(105);
    pub const OPAQUE_420: Self = Self(106);
    pub const YUY2: Self = Self(107);
    pub const Y210: Self = Self(108);
    pub const Y410: Self = Self(110);

    pub const fn is_unknown(self) -> bool {
        self.0 == Self::UNKNOWN.0
    }
}

/// Pure-Rust representation of `D3D_FEATURE_LEVEL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct D3dFeatureLevel(pub u32);

impl Default for D3dFeatureLevel {
    fn default() -> Self {
        Self::LEVEL_11_0
    }
}

impl D3dFeatureLevel {
    pub const LEVEL_9_1: Self = Self(0x9100);
    pub const LEVEL_9_2: Self = Self(0x9200);
    pub const LEVEL_9_3: Self = Self(0x9300);
    pub const LEVEL_10_0: Self = Self(0xa000);
    pub const LEVEL_10_1: Self = Self(0xa100);
    pub const LEVEL_11_0: Self = Self(0xb000);
    pub const LEVEL_11_1: Self = Self(0xb100);
    pub const LEVEL_12_0: Self = Self(0xc000);
    pub const LEVEL_12_1: Self = Self(0xc100);
}

/// WDDM driver version tuple (`struct wddm_version`).
///
/// See Microsoft WDDM 2.1+ driver versioning:
/// `wddm.d3d_features.revision.build`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct WddmVersion {
    pub wddm: i32,
    pub d3d_features: i32,
    pub revision: i32,
    pub build: i32,
}

impl WddmVersion {
    pub const fn new(wddm: i32, d3d_features: i32, revision: i32, build: i32) -> Self {
        Self {
            wddm,
            d3d_features,
            revision,
            build,
        }
    }
}

/// Adapter description mirroring `DXGI_ADAPTER_DESC`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterDesc {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
    pub dedicated_video_memory: usize,
    pub dedicated_system_memory: usize,
    pub shared_system_memory: usize,
    pub adapter_luid: u64,
}

/// Pixel format descriptor mirroring `d3d_format_t` from `dxgi_fmt.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: String,
    pub format_texture: DxgiFormat,
    pub alpha_texture: DxgiFormat,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [DxgiFormat; DXGI_MAX_SHADER_VIEW],
}

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: String::new(),
            format_texture: DxgiFormat::UNKNOWN,
            alpha_texture: DxgiFormat::UNKNOWN,
            fourcc: VlcFourcc::default(),
            bits_per_channel: 0,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DxgiFormat::UNKNOWN; DXGI_MAX_SHADER_VIEW],
        }
    }
}

impl D3dFormat {
    /// Returns the number of active shader-view resource formats (`DxgiResourceCount`).
    pub fn resource_count(&self) -> usize {
        self.resource_format
            .iter()
            .take_while(|fmt| !fmt.is_unknown())
            .count()
    }

    /// Returns `true` if this format represents an RGB surface (`DxgiIsRGBFormat`).
    pub fn is_rgb(&self) -> bool {
        self.resource_format[0] != DxgiFormat::R8_UNORM
            && self.resource_format[0] != DxgiFormat::R16_UNORM
            && self.format_texture != DxgiFormat::YUY2
            && self.format_texture != DxgiFormat::AYUV
            && self.format_texture != DxgiFormat::Y210
            && self.format_texture != DxgiFormat::Y410
            && self.format_texture != DxgiFormat::OPAQUE_420
    }
}

/// Safe reference-counted handle modeling COM `AddRef`/`Release` semantics in pure Rust.
#[derive(Debug)]
pub struct ComRef<T> {
    inner: Arc<ComRefInner<T>>,
}

#[derive(Debug)]
struct ComRefInner<T> {
    ref_count: AtomicUsize,
    payload: T,
}

impl<T> ComRef<T> {
    pub fn new(payload: T) -> Self {
        Self {
            inner: Arc::new(ComRefInner {
                ref_count: AtomicUsize::new(1),
                payload,
            }),
        }
    }

    /// Increments the explicit COM-style reference count (`AddRef`).
    pub fn add_ref(&self) -> usize {
        self.inner.ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Decrements the explicit COM-style reference count (`Release`), saturating at 0.
    pub fn release(&self) -> usize {
        let prev = self
            .inner
            .ref_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
                Some(cur.saturating_sub(1))
            })
            .unwrap_or(0);
        prev.saturating_sub(1)
    }

    pub fn ref_count(&self) -> usize {
        self.inner.ref_count.load(Ordering::Acquire)
    }

    pub fn get(&self) -> &T {
        &self.inner.payload
    }
}

impl<T> Clone for ComRef<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T: PartialEq> PartialEq for ComRef<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner) || self.inner.payload == other.inner.payload
    }
}

impl<T: Eq> Eq for ComRef<T> {}

/// Texture2D descriptor mirroring `D3D11_TEXTURE2D_DESC` essentials.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: DxgiFormat,
    pub bind_flags: u32,
    pub usage: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

/// D3D11 bind flag for shader resource views (`D3D11_BIND_SHADER_RESOURCE`).
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x8;
/// D3D11 bind flag for decoder output (`D3D11_BIND_DECODER`).
pub const D3D11_BIND_DECODER: u32 = 0x200;

/// Safe handle for `ID3D11Texture2D` / `ID3D11Resource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2dData {
    pub id: u64,
    pub desc: D3d11Texture2dDesc,
}

pub type D3d11Texture2D = ComRef<D3d11Texture2dData>;
pub type D3d11Resource = D3d11Texture2D;

/// Shader resource view descriptor (`D3D11_SHADER_RESOURCE_VIEW_DESC` essentials).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11SrvData {
    pub texture_id: u64,
    pub format: DxgiFormat,
    pub slice_index: u32,
    pub array_size: u32,
}

pub type D3d11ShaderResourceView = ComRef<D3d11SrvData>;

/// Video processor input view handle (`ID3D11VideoProcessorInputView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorInputViewData {
    pub id: u64,
    pub slice_index: u32,
}

pub type D3d11VideoProcessorInputView = ComRef<D3d11VideoProcessorInputViewData>;

/// Video processor output view handle (`ID3D11VideoProcessorOutputView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorOutputViewData {
    pub id: u64,
    pub slice_index: u32,
}

pub type D3d11VideoProcessorOutputView = ComRef<D3d11VideoProcessorOutputViewData>;

/// Opaque device and device context handles (`ID3D11Device`, `ID3D11DeviceContext`, `IDXGIAdapter`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11DeviceObject {
    pub id: u64,
    pub creation_flags: u32,
    pub supported_formats: Vec<(DxgiFormat, u32)>,
}

pub type D3d11DeviceHandle = ComRef<D3d11DeviceObject>;

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11DeviceContextObject {
    pub id: u64,
}

pub type D3d11DeviceContextHandle = ComRef<D3d11DeviceContextObject>;

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterObject {
    pub desc: DxgiAdapterDesc,
}

pub type DxgiAdapterHandle = ComRef<DxgiAdapterObject>;

/// Reentrant safe context mutex replacing Windows `HANDLE context_mutex`.
#[derive(Debug, Default)]
pub struct D3d11ContextMutex {
    state: Mutex<LockState>,
    cv: Condvar,
}

#[derive(Debug, Default)]
struct LockState {
    owner: Option<ThreadId>,
    depth: usize,
}

impl D3d11ContextMutex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires the mutex (reentrantly on the owning thread), bounding wait duration
    /// so callers never hang indefinitely.
    pub fn lock(&self) -> VlcResult<()> {
        let tid = thread::current().id();
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("D3D11 context mutex poisoned".into()))?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Some(owner) = guard.owner {
            if owner == tid {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let (next_guard, wait_res) = self
                .cv
                .wait_timeout(guard, deadline.saturating_duration_since(now))
                .map_err(|_| VlcError::Generic("D3D11 context mutex poisoned".into()))?;
            guard = next_guard;
            if wait_res.timed_out() && guard.owner.is_some() && guard.owner != Some(tid) {
                return Err(VlcError::Timeout);
            }
        }
        guard.owner = Some(tid);
        guard.depth = guard.depth.saturating_add(1);
        Ok(())
    }

    /// Releases one level of lock ownership (`ReleaseMutex`).
    pub fn unlock(&self) -> VlcResult<()> {
        let tid = thread::current().id();
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("D3D11 context mutex poisoned".into()))?;
        if guard.owner != Some(tid) || guard.depth == 0 {
            return Err(VlcError::InvalidArg(
                "unlock called by non-owning thread or unlocked mutex".into(),
            ));
        }
        guard.depth -= 1;
        if guard.depth == 0 {
            guard.owner = None;
            self.cv.notify_one();
        }
        Ok(())
    }

    /// Returns `true` if currently locked by any thread.
    pub fn is_locked(&self) -> bool {
        self.state
            .lock()
            .map(|g| g.depth > 0)
            .unwrap_or(false)
    }
}

/// Pure-Rust representation of `d3d11_device_t`.
#[derive(Debug, Clone, Default)]
pub struct D3d11Device {
    pub d3ddevice: Option<D3d11DeviceHandle>,
    pub d3dcontext: Option<D3d11DeviceContextHandle>,
    pub mutex_owner: bool,
    pub context_mutex: Option<Arc<D3d11ContextMutex>>,
    pub wddm: WddmVersion,
    pub feature_level: D3dFeatureLevel,
    pub adapter_desc: DxgiAdapterDesc,
}

/// Pure-Rust representation of `picture_sys_d3d11_t` (owned by vout for `VLC_CODEC_D3D11_OPAQUE`).
///
/// In C, `texture` and `resource` form a union; in safe Rust, `texture` holds the
/// array and [`Self::resources`] / [`Self::resource`] expose the `ID3D11Resource` view.
#[derive(Debug, Clone, Default)]
pub struct PictureSysD3d11 {
    pub texture: [Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<D3d11VideoProcessorInputView>,
    pub processor_output: Option<D3d11VideoProcessorOutputView>,
    pub render_src: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle: Option<u64>,
    pub own_handle: bool,
}

impl PictureSysD3d11 {
    /// Returns the `resource` union view of `texture`.
    pub fn resources(&self) -> &[Option<D3d11Resource>; DXGI_MAX_SHADER_VIEW] {
        &self.texture
    }

    /// Returns a mutable reference to the `resource` union view of `texture`.
    pub fn resources_mut(&mut self) -> &mut [Option<D3d11Resource>; DXGI_MAX_SHADER_VIEW] {
        &mut self.texture
    }

    /// Returns a single resource entry from the `texture`/`resource` union.
    pub fn resource(&self, index: usize) -> Option<&D3d11Resource> {
        self.texture.get(index).and_then(|opt| opt.as_ref())
    }
}

/// Minimal pure-Rust representation of `picture_context_t`.
#[derive(Debug, Clone, Default)]
pub struct PictureContext {
    pub video_context: Option<Arc<VlcVideoContext>>,
}

/// Pure-Rust representation of `struct d3d11_pic_context`.
#[derive(Debug, Clone, Default)]
pub struct D3d11PicContext {
    pub s: PictureContext,
    pub picsys: PictureSysD3d11,
}

/// Pure-Rust representation of `plane_t` for texture allocation outputs.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub visible_lines: u32,
    pub visible_pitch: u32,
    pub pitch: u32,
    pub lines: u32,
    pub pixel_pitch: u32,
}

/// Minimal pure-Rust representation of `video_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Minimal pure-Rust representation of `picture_t`.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub context: Option<D3d11PicContext>,
    pub planes: Vec<Plane>,
}

/// Pure-Rust representation of `struct block_sys_d3d11_t` and `D3D11BLOCK_FROM_BLOCK`.
#[derive(Debug, Clone)]
pub struct BlockSysD3d11 {
    pub block: VlcFrame,
    pub d3d11_pic: Option<Picture>,
}

impl BlockSysD3d11 {
    pub fn new(block: VlcFrame, d3d11_pic: Option<Picture>) -> Self {
        Self { block, d3d11_pic }
    }
}

/// Safe equivalent of `D3D11BLOCK_FROM_BLOCK(block)`.
pub fn d3d11block_from_block(block: &BlockSysD3d11) -> &BlockSysD3d11 {
    block
}

/// Pure-Rust representation of `d3d11_decoder_device_t`.
#[derive(Debug, Clone, Default)]
pub struct D3d11DecoderDevice {
    pub d3d_dev: D3d11Device,
}

/// Pure-Rust representation of `d3d11_video_context_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// Decoder device kind (`VLC_DECODER_DEVICE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    None,
    D3d11va,
    Other(u32),
}

/// Pure-Rust representation of `vlc_decoder_device`.
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<Arc<D3d11DecoderDevice>>,
}

impl VlcDecoderDevice {
    pub fn new_d3d11va(opaque: D3d11DecoderDevice) -> Self {
        Self {
            device_type: VlcDecoderDeviceType::D3d11va,
            opaque: Some(Arc::new(opaque)),
        }
    }
}

/// Video context kind (`VLC_VIDEO_CONTEXT_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextType {
    None,
    D3d11va,
    Other(u32),
}

/// Video context operations descriptor (`d3d11_vctx_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcVideoContextOperations {
    pub name: &'static str,
}

/// Upstream `extern const struct vlc_video_context_operations d3d11_vctx_ops;`.
pub const D3D11_VCTX_OPS: VlcVideoContextOperations = VlcVideoContextOperations {
    name: "d3d11_vctx_ops",
};

/// Pure-Rust representation of `vlc_video_context`.
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub device: Option<Arc<VlcDecoderDevice>>,
    pub ops: VlcVideoContextOperations,
    pub private: D3d11VideoContext,
}

impl VlcVideoContext {
    pub fn hold_device(&self) -> Option<Arc<VlcDecoderDevice>> {
        self.device.as_ref().map(Arc::clone)
    }
}

/// Checks whether `chroma` is one of the 5 opaque D3D11 FourCC formats
/// (`is_d3d11_opaque` in `d3d11_fmt.h`).
pub const fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D11_OPAQUE.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_10B.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_RGBA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_BGRA.0
        || chroma.0 == VLC_CODEC_D3D11_OPAQUE_ALPHA.0
}

/// Extracts `ActiveD3D11PictureSys(picture_t *)`.
pub fn active_d3d11_picture_sys(pic: &Picture) -> Option<&PictureSysD3d11> {
    pic.context.as_ref().map(|ctx| &ctx.picsys)
}

/// Mutable variant of `ActiveD3D11PictureSys(picture_t *)`.
pub fn active_d3d11_picture_sys_mut(pic: &mut Picture) -> Option<&mut PictureSysD3d11> {
    pic.context.as_mut().map(|ctx| &mut ctx.picsys)
}

/// Returns the `D3d11DecoderDevice` if `device` is a valid `D3d11va` decoder device
/// (`GetD3D11OpaqueDevice`).
pub fn get_d3d11_opaque_device(device: Option<&VlcDecoderDevice>) -> Option<&D3d11DecoderDevice> {
    let dev = device?;
    if dev.device_type != VlcDecoderDeviceType::D3d11va {
        return None;
    }
    dev.opaque.as_deref()
}

/// Returns the `Arc<D3d11DecoderDevice>` held by `vctx` (`GetD3D11OpaqueContext`).
pub fn get_d3d11_opaque_context(vctx: Option<&VlcVideoContext>) -> Option<Arc<D3d11DecoderDevice>> {
    let device = vctx?.hold_device()?;
    if device.device_type != VlcDecoderDeviceType::D3d11va {
        return None;
    }
    device.opaque.as_ref().map(Arc::clone)
}

/// Returns the private `D3d11VideoContext` from `vctx` if its type is `D3d11va`
/// (`GetD3D11ContextPrivate`).
pub fn get_d3d11_context_private(vctx: Option<&VlcVideoContext>) -> Option<&D3d11VideoContext> {
    let vctx = vctx?;
    if vctx.context_type != VlcVideoContextType::D3d11va {
        return None;
    }
    Some(&vctx.private)
}

/// Creates a `VlcVideoContext` bound to a `D3d11va` decoder device (`D3D11CreateVideoContext`).
pub fn d3d11_create_video_context(
    device: &Arc<VlcDecoderDevice>,
    format: DxgiFormat,
    secondary: DxgiFormat,
) -> VlcResult<VlcVideoContext> {
    if device.device_type != VlcDecoderDeviceType::D3d11va {
        return Err(VlcError::InvalidArg(
            "decoder device is not VLC_DECODER_DEVICE_D3D11VA".into(),
        ));
    }
    Ok(VlcVideoContext {
        context_type: VlcVideoContextType::D3d11va,
        device: Some(Arc::clone(device)),
        ops: D3D11_VCTX_OPS,
        private: D3d11VideoContext { format, secondary },
    })
}

/// Increments COM-style reference counts on all populated handles inside `p_sys`
/// (`AcquireD3D11PictureSys`).
pub fn acquire_d3d11_picture_sys(p_sys: &PictureSysD3d11) {
    for i in 0..DXGI_MAX_SHADER_VIEW {
        if let Some(srv) = &p_sys.render_src[i] {
            srv.add_ref();
        }
        if let Some(tex) = &p_sys.texture[i] {
            tex.add_ref();
        }
    }
    if let Some(input) = &p_sys.processor_input {
        input.add_ref();
    }
    if let Some(output) = &p_sys.processor_output {
        output.add_ref();
    }
}

/// Decrements COM-style reference counts on all populated handles inside `p_sys`
/// (`ReleaseD3D11PictureSys`).
pub fn release_d3d11_picture_sys(p_sys: &PictureSysD3d11) {
    for i in 0..DXGI_MAX_SHADER_VIEW {
        if let Some(srv) = &p_sys.render_src[i] {
            srv.release();
        }
        if let Some(tex) = &p_sys.texture[i] {
            tex.release();
        }
    }
    if let Some(input) = &p_sys.processor_input {
        input.release();
    }
    if let Some(output) = &p_sys.processor_output {
        output.release();
    }
}

/// Matches the first `D3dFormat` in `render_formats` matching `opaque`, `alpha`,
/// and `gpu_based` (`D3D11_RenderFormat`).
pub fn d3d11_render_format<'a>(
    render_formats: &'a [D3dFormat],
    opaque: DxgiFormat,
    alpha: DxgiFormat,
    gpu_based: bool,
) -> Option<&'a D3dFormat> {
    render_formats.iter().find(|output_format| {
        !output_format.name.is_empty()
            && output_format.format_texture == opaque
            && output_format.alpha_texture == alpha
            && is_d3d11_opaque(output_format.fourcc) == gpu_based
    })
}

/// Maps texture planes to shader resource views (`D3D11_AllocateResourceView`).
pub fn d3d11_allocate_resource_view(
    format: &D3dFormat,
    textures: &[Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
    slice_index: u32,
) -> VlcResult<[Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW]> {
    let first_tex = textures[0].as_ref().ok_or_else(|| {
        VlcError::InvalidArg("missing primary texture[0] for D3D11_AllocateResourceView".into())
    })?;
    let tex_desc = &first_tex.get().desc;
    if (tex_desc.bind_flags & D3D11_BIND_SHADER_RESOURCE) == 0 {
        return Err(VlcError::InvalidArg(
            "texture[0] does not have D3D11_BIND_SHADER_RESOURCE".into(),
        ));
    }
    if tex_desc.array_size > 1 && slice_index >= tex_desc.array_size {
        return Err(VlcError::InvalidArg(format!(
            "slice_index {} out of range for array_size {}",
            slice_index, tex_desc.array_size
        )));
    }

    let mut output: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW] = Default::default();
    for i in 0..DXGI_MAX_SHADER_VIEW {
        let srv_fmt = format.resource_format[i];
        if srv_fmt.is_unknown() {
            output[i] = None;
        } else {
            let tex = textures[i].as_ref().ok_or_else(|| {
                VlcError::Generic(format!(
                    "Could not Create the Texture ResourceView {i} slice {slice_index}: missing texture"
                ))
            })?;
            output[i] = Some(ComRef::new(D3d11SrvData {
                texture_id: tex.get().id,
                format: srv_fmt,
                slice_index,
                array_size: tex_desc.array_size,
            }));
        }
    }
    Ok(output)
}

/// Checks whether the device adapter corresponds to Xbox UAP hardware (`isXboxHardware`).
pub fn is_xbox_hardware(d3d_dev: &D3d11Device) -> bool {
    d3d_dev.adapter_desc.vendor_id == 0
        && d3d_dev.adapter_desc.device_id == 0
        && d3d_dev.adapter_desc.description == "ROOT\\SraKmd\\0000"
}

/// Retrieves the adapter handle associated with a D3D11 device (`D3D11DeviceAdapter`).
pub fn d3d11_device_adapter(d3d_dev: &D3d11Device) -> Option<DxgiAdapterHandle> {
    d3d_dev.d3ddevice.as_ref()?;
    Some(ComRef::new(DxgiAdapterObject {
        desc: d3d_dev.adapter_desc.clone(),
    }))
}

/// Performs a check on each value of the WDDM version (`D3D11CheckDriverVersion`).
///
/// Matches upstream VLC semantics:
/// - If `vendor_id != 0` and `d3d_dev.adapter_desc.vendor_id != vendor_id`, returns `Ok(())`.
/// - Compares non-zero fields of `min_ver` in order (`wddm`, `d3d_features`, `revision`, `build`),
///   succeeding immediately if strictly greater, failing if strictly less, and continuing on equality.
pub fn d3d11_check_driver_version(
    d3d_dev: &D3d11Device,
    vendor_id: u32,
    min_ver: &WddmVersion,
) -> VlcResult<()> {
    if vendor_id != 0 && d3d_dev.adapter_desc.vendor_id != vendor_id {
        return Ok(());
    }

    let checks = [
        (min_ver.wddm, d3d_dev.wddm.wddm),
        (min_ver.d3d_features, d3d_dev.wddm.d3d_features),
        (min_ver.revision, d3d_dev.wddm.revision),
        (min_ver.build, d3d_dev.wddm.build),
    ];

    for (min_field, dev_field) in checks {
        if min_field != 0 {
            if dev_field > min_field {
                return Ok(());
            }
            if dev_field != min_field {
                return Err(VlcError::Generic("WDDM driver version below minimum".into()));
            }
        }
    }

    Ok(())
}

/// Checks whether `d3d_dev` supports `format` with all bits in `support_flags`
/// (`D3D11_DeviceSupportsFormat`).
pub fn d3d11_device_supports_format(
    d3d_dev: &D3d11Device,
    format: DxgiFormat,
    support_flags: u32,
) -> bool {
    let Some(dev) = &d3d_dev.d3ddevice else {
        return false;
    };
    dev.get()
        .supported_formats
        .iter()
        .any(|(fmt, flags)| *fmt == format && (*flags & support_flags) == support_flags)
}

/// Finds a matching `D3dFormat` from `formats` (`FindD3D11Format`).
#[allow(clippy::too_many_arguments)]
pub fn find_d3d11_format<'a>(
    formats: &'a [D3dFormat],
    d3d_dev: &D3d11Device,
    src_chroma: VlcFourcc,
    rgb_yuv: i32,
    bits_per_channel: u8,
    width_denominator: u8,
    height_denominator: u8,
    alpha_bits: i32,
    cpu_gpu: i32,
    support_flags: u32,
) -> Option<&'a D3dFormat> {
    formats.iter().find(|fmt| {
        if fmt.name.is_empty() {
            return false;
        }
        if src_chroma.0 != 0 && fmt.fourcc != src_chroma {
            return false;
        }
        let is_rgb = fmt.is_rgb();
        if (rgb_yuv & DXGI_RGB_FORMAT) == 0 && is_rgb {
            return false;
        }
        if (rgb_yuv & DXGI_YUV_FORMAT) == 0 && !is_rgb {
            return false;
        }
        if bits_per_channel != 0 && fmt.bits_per_channel != bits_per_channel {
            return false;
        }
        if width_denominator != 0 && fmt.width_denominator != width_denominator {
            return false;
        }
        if height_denominator != 0 && fmt.height_denominator != height_denominator {
            return false;
        }
        if alpha_bits >= 0 && i32::from(fmt.bits_for_alpha) != alpha_bits {
            return false;
        }
        let is_gpu = is_d3d11_opaque(fmt.fourcc);
        if cpu_gpu == DXGI_CHROMA_CPU && is_gpu {
            return false;
        }
        if cpu_gpu == DXGI_CHROMA_GPU && !is_gpu {
            return false;
        }
        if support_flags != 0
            && !fmt.format_texture.is_unknown()
            && !d3d11_device_supports_format(d3d_dev, fmt.format_texture, support_flags)
        {
            return false;
        }
        true
    })
}

/// Allocates texture descriptors and plane layouts for a video format (`AllocateTextures`).
pub fn allocate_textures(
    d3d_dev: &D3d11Device,
    cfg: &D3dFormat,
    fmt: &VideoFormat,
    shared: bool,
) -> VlcResult<([Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW], Vec<Plane>)> {
    if d3d_dev.d3ddevice.is_none() {
        return Err(VlcError::NoObj);
    }
    if fmt.width == 0 || fmt.height == 0 {
        return Err(VlcError::InvalidArg("zero video dimensions".into()));
    }
    let width_den = u32::from(cfg.width_denominator.max(1));
    let height_den = u32::from(cfg.height_denominator.max(1));
    let aligned_w = fmt.width.div_ceil(width_den) * width_den;
    let aligned_h = fmt.height.div_ceil(height_den) * height_den;
    let bind_flags = if is_d3d11_opaque(cfg.fourcc) {
        D3D11_BIND_DECODER | D3D11_BIND_SHADER_RESOURCE
    } else {
        D3D11_BIND_SHADER_RESOURCE
    };
    let misc_flags = if shared { 0x2 } else { 0 };

    let mut textures: [Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW] = Default::default();
    let mut planes = Vec::new();
    let count = cfg.resource_count().max(1);
    for (idx, tex_slot) in textures.iter_mut().take(count).enumerate() {
        let tex_fmt = if !cfg.format_texture.is_unknown() {
            cfg.format_texture
        } else {
            cfg.resource_format[idx]
        };
        let desc = D3d11Texture2dDesc {
            width: aligned_w,
            height: aligned_h,
            mip_levels: 1,
            array_size: 1,
            format: tex_fmt,
            bind_flags,
            usage: 0,
            cpu_access_flags: 0,
            misc_flags,
        };
        *tex_slot = Some(ComRef::new(D3d11Texture2dData {
            id: (idx as u64) + 1,
            desc,
        }));
        let bytes_per_pixel = u32::from(cfg.bits_per_channel.max(8)).div_ceil(8);
        let plane_w = if idx == 0 { aligned_w } else { aligned_w / width_den };
        let plane_h = if idx == 0 { aligned_h } else { aligned_h / height_den };
        planes.push(Plane {
            visible_lines: plane_h,
            visible_pitch: plane_w * bytes_per_pixel,
            pitch: plane_w * bytes_per_pixel,
            lines: plane_h,
            pixel_pitch: bytes_per_pixel,
        });
    }
    Ok((textures, planes))
}

/// Acquires the D3D11 device context mutex if present (`d3d11_device_lock`).
pub fn d3d11_device_lock(d3d_dev: &D3d11Device) {
    if let Some(mtx) = &d3d_dev.context_mutex {
        let _ = mtx.lock();
    }
}

/// Releases the D3D11 device context mutex if present (`d3d11_device_unlock`).
pub fn d3d11_device_unlock(d3d_dev: &D3d11Device) {
    if let Some(mtx) = &d3d_dev.context_mutex {
        let _ = mtx.unlock();
    }
}

/// Copies a `D3d11PicContext` while incrementing COM reference counts (`d3d11_pic_context_copy`).
pub fn d3d11_pic_context_copy(ctx: &D3d11PicContext) -> D3d11PicContext {
    acquire_d3d11_picture_sys(&ctx.picsys);
    ctx.clone()
}

/// Destroys a `D3d11PicContext` and releases its COM reference counts (`d3d11_pic_context_destroy`).
pub fn d3d11_pic_context_destroy(ctx: D3d11PicContext) {
    release_d3d11_picture_sys(&ctx.picsys);
}

/// Allocates a new `Picture` backed by D3D11 textures (`D3D11_AllocPicture`).
pub fn d3d11_alloc_picture(
    fmt: &VideoFormat,
    vctx: &Arc<VlcVideoContext>,
    shared: bool,
    cfg: &D3dFormat,
) -> VlcResult<Picture> {
    let mut pic = Picture {
        format: fmt.clone(),
        context: None,
        planes: Vec::new(),
    };
    d3d11_picture_fill(&mut pic, vctx, shared, cfg)?;
    Ok(pic)
}

/// Fills an existing `Picture` with D3D11 textures and a `D3d11PicContext` (`D3D11_PictureFill`).
pub fn d3d11_picture_fill(
    pic: &mut Picture,
    vctx: &Arc<VlcVideoContext>,
    shared: bool,
    cfg: &D3dFormat,
) -> VlcResult<()> {
    let dec_dev = get_d3d11_opaque_context(Some(vctx)).ok_or(VlcError::NoObj)?;
    let (textures, planes) = allocate_textures(&dec_dev.d3d_dev, cfg, &pic.format, shared)?;
    let render_src = d3d11_allocate_resource_view(cfg, &textures, 0)?;
    pic.planes = planes;
    pic.context = Some(D3d11PicContext {
        s: PictureContext {
            video_context: Some(Arc::clone(vctx)),
        },
        picsys: PictureSysD3d11 {
            texture: textures,
            slice_index: 0,
            processor_input: None,
            processor_output: None,
            render_src,
            shared_handle: None,
            own_handle: false,
        },
    });
    Ok(())
}

/// Attaches existing texture planes to a `Picture` (`D3D11_PictureAttach`).
pub fn d3d11_picture_attach(
    pic: &mut Picture,
    textures: [Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
    cfg: &D3dFormat,
) {
    let mut picsys = PictureSysD3d11::default();
    for i in 0..DXGI_MAX_SHADER_VIEW {
        if let Some(tex) = &textures[i] {
            tex.add_ref();
            picsys.texture[i] = Some(tex.clone());
        } else if !cfg.resource_format[i].is_unknown() && textures[KNOWN_DXGI_INDEX].is_some() {
            if let Some(primary) = &textures[KNOWN_DXGI_INDEX] {
                primary.add_ref();
                picsys.texture[i] = Some(primary.clone());
            }
        }
    }
    pic.context = Some(D3d11PicContext {
        s: PictureContext {
            video_context: pic
                .context
                .as_ref()
                .and_then(|c| c.s.video_context.as_ref().map(Arc::clone)),
        },
        picsys,
    });
}

/// Releases resources held by a `D3d11DecoderDevice` (`D3D11_ReleaseDevice`).
pub fn d3d11_release_device(dec_dev: &mut D3d11DecoderDevice) {
    if let Some(ctx) = dec_dev.d3d_dev.d3dcontext.take() {
        ctx.release();
    }
    if let Some(dev) = dec_dev.d3d_dev.d3ddevice.take() {
        dev.release();
    }
    if dec_dev.d3d_dev.mutex_owner {
        dec_dev.d3d_dev.context_mutex = None;
    }
}

/// Trait representing the full `d3d11_fmt.h` D3D11 device & picture operations contract.
pub trait D3d11FormatOps {
    fn create_device(
        &self,
        adapter: Option<&DxgiAdapterHandle>,
        hw_decoding: bool,
        forced: bool,
    ) -> VlcResult<D3d11DecoderDevice>;

    fn release_device(&self, dec_dev: &mut D3d11DecoderDevice) {
        d3d11_release_device(dec_dev);
    }

    fn log_resources(&self, _dec_dev: &D3d11DecoderDevice) -> usize {
        0
    }

    fn allocate_resource_view(
        &self,
        format: &D3dFormat,
        textures: &[Option<D3d11Texture2D>; DXGI_MAX_SHADER_VIEW],
        slice_index: u32,
    ) -> VlcResult<[Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW]> {
        d3d11_allocate_resource_view(format, textures, slice_index)
    }

    fn device_supports_format(
        &self,
        d3d_dev: &D3d11Device,
        format: DxgiFormat,
        support_flags: u32,
    ) -> bool {
        d3d11_device_supports_format(d3d_dev, format, support_flags)
    }

    fn alloc_picture(
        &self,
        fmt: &VideoFormat,
        vctx: &Arc<VlcVideoContext>,
        shared: bool,
        cfg: &D3dFormat,
    ) -> VlcResult<Picture> {
        d3d11_alloc_picture(fmt, vctx, shared, cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_nv12_formats() -> Vec<D3dFormat> {
        vec![
            D3dFormat {
                name: "NV12".into(),
                format_texture: DxgiFormat::NV12,
                alpha_texture: DxgiFormat::UNKNOWN,
                fourcc: VlcFourcc::from_bytes(*b"NV12"),
                bits_per_channel: 8,
                width_denominator: 2,
                height_denominator: 2,
                bits_for_alpha: 0,
                resource_factor: 1,
                resource_format: [
                    DxgiFormat::R8_UNORM,
                    DxgiFormat::R8G8_UNORM,
                    DxgiFormat::UNKNOWN,
                    DxgiFormat::UNKNOWN,
                ],
            },
            D3dFormat {
                name: "VA_NV12".into(),
                format_texture: DxgiFormat::NV12,
                alpha_texture: DxgiFormat::UNKNOWN,
                fourcc: VLC_CODEC_D3D11_OPAQUE,
                bits_per_channel: 8,
                width_denominator: 2,
                height_denominator: 2,
                bits_for_alpha: 0,
                resource_factor: 1,
                resource_format: [
                    DxgiFormat::R8_UNORM,
                    DxgiFormat::R8G8_UNORM,
                    DxgiFormat::UNKNOWN,
                    DxgiFormat::UNKNOWN,
                ],
            },
        ]
    }

    #[test]
    fn opaque_fourcc_and_render_format_lookup() {
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_10B));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_RGBA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_BGRA));
        assert!(is_d3d11_opaque(VLC_CODEC_D3D11_OPAQUE_ALPHA));
        assert!(!is_d3d11_opaque(VlcFourcc::from_bytes(*b"NV12")));

        let list = sample_nv12_formats();
        let gpu = d3d11_render_format(&list, DxgiFormat::NV12, DxgiFormat::UNKNOWN, true)
            .expect("expected GPU VA_NV12 format");
        assert_eq!(gpu.name, "VA_NV12");
        assert_eq!(gpu.resource_count(), 2);

        let cpu = d3d11_render_format(&list, DxgiFormat::NV12, DxgiFormat::UNKNOWN, false)
            .expect("expected CPU NV12 format");
        assert_eq!(cpu.name, "NV12");
    }

    #[test]
    fn wddm_driver_version_check_matches_vlc_semantics() {
        let mut dev = D3d11Device::default();
        dev.adapter_desc.vendor_id = 0x8086;
        dev.wddm = WddmVersion::new(27, 20, 100, 8476);

        // Unmatched vendor always passes.
        assert!(d3d11_check_driver_version(&dev, 0x10DE, &WddmVersion::new(30, 0, 0, 0)).is_ok());
        // Lower min passes.
        assert!(
            d3d11_check_driver_version(&dev, 0x8086, &WddmVersion::new(27, 20, 100, 8000)).is_ok()
        );
        // Exact min passes.
        assert!(
            d3d11_check_driver_version(&dev, 0x8086, &WddmVersion::new(27, 20, 100, 8476)).is_ok()
        );
        // Higher min fails.
        assert!(
            d3d11_check_driver_version(&dev, 0x8086, &WddmVersion::new(27, 20, 100, 9000)).is_err()
        );
    }

    #[test]
    fn opaque_context_and_picture_refcounting() {
        let mut dev = D3d11Device::default();
        dev.d3ddevice = Some(ComRef::new(D3d11DeviceObject {
            id: 1,
            creation_flags: 0,
            supported_formats: vec![(DxgiFormat::NV12, D3D11_BIND_SHADER_RESOURCE)],
        }));
        dev.context_mutex = Some(Arc::new(D3d11ContextMutex::new()));
        dev.mutex_owner = true;

        d3d11_device_lock(&dev);
        assert!(dev.context_mutex.as_ref().unwrap().is_locked());
        d3d11_device_unlock(&dev);
        assert!(!dev.context_mutex.as_ref().unwrap().is_locked());

        let dec_dev = Arc::new(VlcDecoderDevice::new_d3d11va(D3d11DecoderDevice {
            d3d_dev: dev,
        }));
        assert!(get_d3d11_opaque_device(Some(&dec_dev)).is_some());

        let vctx = Arc::new(
            d3d11_create_video_context(&dec_dev, DxgiFormat::NV12, DxgiFormat::UNKNOWN)
                .expect("video context creation should succeed"),
        );
        assert!(get_d3d11_opaque_context(Some(&vctx)).is_some());
        assert_eq!(
            get_d3d11_context_private(Some(&vctx)).unwrap().format,
            DxgiFormat::NV12
        );

        let list = sample_nv12_formats();
        let fmt = VideoFormat {
            chroma: VLC_CODEC_D3D11_OPAQUE,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
        };
        let pic = d3d11_alloc_picture(&fmt, &vctx, false, &list[1])
            .expect("D3D11_AllocPicture should succeed");
        let picsys = active_d3d11_picture_sys(&pic).expect("active picsys expected");
        assert_eq!(picsys.texture[0].as_ref().unwrap().ref_count(), 1);

        let copied = d3d11_pic_context_copy(pic.context.as_ref().unwrap());
        assert_eq!(copied.picsys.texture[0].as_ref().unwrap().ref_count(), 2);
        d3d11_pic_context_destroy(copied);
        assert_eq!(picsys.texture[0].as_ref().unwrap().ref_count(), 1);
    }

    #[test]
    fn xbox_hardware_and_find_format() {
        let mut dev = D3d11Device::default();
        assert!(!is_xbox_hardware(&dev));
        dev.adapter_desc.description = "ROOT\\SraKmd\\0000".into();
        assert!(is_xbox_hardware(&dev));

        dev.d3ddevice = Some(ComRef::new(D3d11DeviceObject {
            id: 42,
            creation_flags: 0,
            supported_formats: vec![(DxgiFormat::NV12, D3D11_BIND_SHADER_RESOURCE)],
        }));
        let list = sample_nv12_formats();
        let found = find_d3d11_format(
            &list,
            &dev,
            VlcFourcc::default(),
            DXGI_YUV_FORMAT,
            8,
            2,
            2,
            0,
            DXGI_CHROMA_GPU,
            D3D11_BIND_SHADER_RESOURCE,
        )
        .expect("should find GPU NV12 format");
        assert_eq!(found.fourcc, VLC_CODEC_D3D11_OPAQUE);
    }
}
