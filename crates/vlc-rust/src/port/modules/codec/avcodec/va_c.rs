//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/va.c` (and its
//! paired `va.h` interface contracts).
//!
//! Upstream provenance:
//! - File: `modules/codec/avcodec/va.c` ("hardware acceleration plugins for avcodec")
//! - Copyright (C) 2009 Laurent Aimar
//! - Copyright (C) 2012-2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// VLC module capability string queried by `vlc_va_New`.
pub const HW_DECODER_CAPABILITY: &str = "hw decoder";

/// Libavutil pixel format identifiers (`enum AVPixelFormat`) relevant to VA probing.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPixelFormat {
    #[default]
    None,
    Yuv420p,
    Nv12,
    P010,
    Vaapi,
    Dxva2Vld,
    D3d11vaVld,
    Vdpau,
    VideoToolbox,
    Cuda,
    Qsv,
    MediaCodec,
    Vulkan,
    Other(i32),
}

impl AvPixelFormat {
    /// Returns `true` if `vlc_va_MightDecode` recognizes this hardware pixel format.
    pub const fn might_decode(self) -> bool {
        vlc_va_might_decode(self)
    }
}

/// Determines whether the hardware acceleration pixel format can be used to
/// decode pixels (`vlc_va_MightDecode`).
pub const fn vlc_va_might_decode(hwfmt: AvPixelFormat) -> bool {
    matches!(
        hwfmt,
        AvPixelFormat::Vaapi
            | AvPixelFormat::Dxva2Vld
            | AvPixelFormat::D3d11vaVld
            | AvPixelFormat::Vdpau
    )
}

/// Hardware surface handle backing a decoded `AVFrame` / `picture_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HwSurface {
    D3d11VideoDecoderOutputView(u64),
    Direct3DSurface9(u64),
    VdpVideoSurface(u32),
    VaSurfaceId(u32),
    Generic(u64),
}

/// Description of a pixel format (`AVPixFmtDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvPixFmtDescriptor {
    pub name: String,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub is_hwaccel: bool,
}

impl Default for AvPixFmtDescriptor {
    fn default() -> Self {
        Self {
            name: String::new(),
            nb_components: 0,
            log2_chroma_w: 0,
            log2_chroma_h: 0,
            is_hwaccel: false,
        }
    }
}

/// Subset of `AVCodecContext` state relied upon by `vlc_va_*` backends.
#[derive(Debug, Clone, PartialEq)]
pub struct AvCodecContext {
    pub codec_id: u32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub active_thread_type: i32,
    pub thread_count: i32,
    pub framerate: VlcRational,
    pub profile: i32,
    pub refs: i32,
    pub hw_pix_fmt: AvPixelFormat,
    pub hwaccel_active: bool,
}

impl Default for AvCodecContext {
    fn default() -> Self {
        Self {
            codec_id: 0,
            coded_width: 0,
            coded_height: 0,
            active_thread_type: 0,
            thread_count: 1,
            framerate: VlcRational::default(),
            profile: -1,
            refs: 0,
            hw_pix_fmt: AvPixelFormat::None,
            hwaccel_active: false,
        }
    }
}

/// Decoded frame metadata passed to `vlc_va_Get` (`AVFrame`).
#[derive(Debug, Clone, PartialEq)]
pub struct AvFrame {
    pub width: u32,
    pub height: u32,
    pub format: AvPixelFormat,
    pub pts: VlcTick,
    pub surface: Option<HwSurface>,
}

impl Default for AvFrame {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            format: AvPixelFormat::None,
            pts: VLC_TICK_INVALID,
            surface: None,
        }
    }
}

/// VLC video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

/// VLC elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub video: Option<VlcVideoFormat>,
}

impl Default for VlcEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            profile: -1,
            level: -1,
            video: None,
        }
    }
}

/// Decoder hardware device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcDecoderDevice {
    pub device_type: String,
    pub opaque_id: u64,
}

/// Video context shared between decoder and display (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcVideoContext {
    pub device: VlcDecoderDevice,
    pub private_type: String,
    pub hw_format: AvPixelFormat,
    pub ref_count: usize,
}

impl VlcVideoContext {
    pub fn new(
        device: VlcDecoderDevice,
        private_type: impl Into<String>,
        hw_format: AvPixelFormat,
    ) -> Self {
        Self {
            device,
            private_type: private_type.into(),
            hw_format,
            ref_count: 1,
        }
    }

    pub fn hold(&mut self) {
        self.ref_count = self.ref_count.saturating_add(1);
    }
}

/// Output VLC picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPicture {
    pub format: VlcVideoFormat,
    pub date: VlcTick,
    pub surface: Option<HwSurface>,
    pub context: Option<VlcVideoContext>,
}

/// Lightweight VLC object model tracking logger messages and child lifecycle
/// (`vlc_object_t`, `vlc_object_create`, `vlc_object_delete`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObject {
    pub name: String,
    pub children_created: usize,
    pub children_deleted: usize,
    pub logs: Vec<String>,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            children_created: 0,
            children_deleted: 0,
            logs: Vec::new(),
        }
    }

    pub fn create_child(&mut self, name: impl Into<String>) -> Self {
        self.children_created = self.children_created.saturating_add(1);
        Self::new(name)
    }

    pub fn delete_child(&mut self) {
        self.children_deleted = self.children_deleted.saturating_add(1);
    }

    pub fn active_children(&self) -> usize {
        self.children_created.saturating_sub(self.children_deleted)
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

/// Configuration passed into `vlc_va_New` (`struct vlc_va_cfg`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVaCfg {
    pub avctx: AvCodecContext,
    pub hwfmt: AvPixelFormat,
    pub desc: Option<AvPixFmtDescriptor>,
    pub fmt_in: VlcEsFormat,
    pub dec_device: Option<VlcDecoderDevice>,
    pub video_fmt_out: VlcVideoFormat,
    pub vctx_prev: Option<VlcVideoContext>,
    pub vctx_out: Option<VlcVideoContext>,
    pub use_hwframes: bool,
    pub extra_pictures: u32,
}

impl Default for VlcVaCfg {
    fn default() -> Self {
        Self {
            avctx: AvCodecContext::default(),
            hwfmt: AvPixelFormat::None,
            desc: None,
            fmt_in: VlcEsFormat::default(),
            dec_device: None,
            video_fmt_out: VlcVideoFormat::default(),
            vctx_prev: None,
            vctx_out: None,
            use_hwframes: false,
            extra_pictures: 0,
        }
    }
}

/// Operations implemented by a concrete hardware acceleration module
/// (`struct vlc_va_operations`).
pub trait VlcVaOps: Send + Sync {
    /// Obtain a hardware video surface for a libavcodec frame (`vlc_va_Get`).
    fn get(
        &mut self,
        pic: &mut VlcPicture,
        ctx: &mut AvCodecContext,
        frame: &mut AvFrame,
    ) -> VlcResult<()>;

    /// Release backend resources when deleting the VA instance (`ops->close`).
    fn close(&mut self, _ctx: Option<&mut AvCodecContext>) {}
}

/// Module activation callback (`vlc_va_open`).
pub type VlcVaOpenFn = Arc<dyn Fn(&mut VlcVaCfg) -> VlcResult<Box<dyn VlcVaOps>> + Send + Sync>;

/// Descriptor for a registered `"hw decoder"` module (`module_t`).
#[derive(Clone)]
pub struct VlcVaModule {
    pub name: String,
    pub capability: String,
    pub priority: i32,
    pub open: Option<VlcVaOpenFn>,
}

impl VlcVaModule {
    pub fn new(
        name: impl Into<String>,
        capability: impl Into<String>,
        priority: i32,
        open: VlcVaOpenFn,
    ) -> Self {
        Self {
            name: name.into(),
            capability: capability.into(),
            priority,
            open: Some(open),
        }
    }

    pub fn unmapped(
        name: impl Into<String>,
        capability: impl Into<String>,
        priority: i32,
    ) -> Self {
        Self {
            name: name.into(),
            capability: capability.into(),
            priority,
            open: None,
        }
    }
}

/// Registry modeling `vlc_module_match` and `vlc_module_map` for VA modules.
#[derive(Clone, Default)]
pub struct VlcVaModuleRegistry {
    modules: Vec<VlcVaModule>,
}

impl VlcVaModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a hardware acceleration module.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        priority: i32,
        open: VlcVaOpenFn,
    ) {
        self.modules.push(VlcVaModule::new(
            name,
            HW_DECODER_CAPABILITY,
            priority,
            open,
        ));
    }

    /// Registers a module with an explicit capability string (useful for filtering tests).
    pub fn register_with_capability(
        &mut self,
        name: impl Into<String>,
        capability: impl Into<String>,
        priority: i32,
        open: Option<VlcVaOpenFn>,
    ) {
        self.modules.push(VlcVaModule {
            name: name.into(),
            capability: capability.into(),
            priority,
            open,
        });
    }

    /// Matches modules by capability (and optional name), sorted by descending priority
    /// just like `vlc_module_match`.
    pub fn match_modules<'a>(
        &'a self,
        capability: &str,
        name: Option<&str>,
        strict: bool,
    ) -> Vec<&'a VlcVaModule> {
        let mut matched: Vec<(usize, &'a VlcVaModule)> = self
            .modules
            .iter()
            .enumerate()
            .filter(|(_, m)| m.capability == capability)
            .filter(|(_, m)| match name {
                Some(target) if strict => m.name == target,
                Some(target) => m.name == target || m.name.contains(target),
                None => true,
            })
            .filter(|(_, m)| m.priority > 0 || name.is_some())
            .collect();

        matched.sort_by(|(idx_a, a), (idx_b, b)| {
            b.priority.cmp(&a.priority).then_with(|| idx_a.cmp(idx_b))
        });

        matched.into_iter().map(|(_, m)| m).collect()
    }
}

/// Active hardware-accelerated video decoder instance (`vlc_va_t`).
pub struct VlcVa {
    pub obj: VlcObject,
    pub module_name: String,
    ops: Option<Box<dyn VlcVaOps>>,
}

impl VlcVa {
    /// Returns the name of the module that successfully opened this VA instance.
    pub fn module_name(&self) -> &str {
        &self.module_name
    }

    /// Acquires a hardware video surface for `frame` (`vlc_va_Get`).
    pub fn get(
        &mut self,
        pic: &mut VlcPicture,
        ctx: &mut AvCodecContext,
        frame: &mut AvFrame,
    ) -> VlcResult<()> {
        let ops = self
            .ops
            .as_mut()
            .ok_or_else(|| VlcError::Generic("VA backend already closed".to_owned()))?;
        ops.get(pic, ctx, frame)
    }

    /// Closes and consumes this VA instance (`vlc_va_Delete`).
    pub fn delete(
        mut self,
        parent: Option<&mut VlcObject>,
        avctx: Option<&mut AvCodecContext>,
    ) {
        if let Some(mut ops) = self.ops.take() {
            ops.close(avctx);
        }
        if let Some(parent_obj) = parent {
            parent_obj.delete_child();
        }
    }
}

impl Drop for VlcVa {
    fn drop(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close(None);
        }
    }
}

/// Creates an accelerated video decoding back-end for libavcodec (`vlc_va_New`).
///
/// Mirrors `modules/codec/avcodec/va.c`:
/// 1. Allocates a child `vlc_va_t` object on `obj`.
/// 2. Queries `vlc_module_match("hw decoder", NULL, false, ...)`.
/// 3. Iterates matching modules, maps their `vlc_va_open` entrypoint, and returns
///    the first module whose `open(va, cfg)` returns `Ok`.
/// 4. Deletes the child object and returns an error if no module succeeds.
pub fn vlc_va_new(
    obj: &mut VlcObject,
    registry: &VlcVaModuleRegistry,
    cfg: &mut VlcVaCfg,
) -> VlcResult<VlcVa> {
    let mut va_obj = obj.create_child("va");
    let mods = registry.match_modules(HW_DECODER_CAPABILITY, None, false);

    for module in mods {
        let Some(open) = &module.open else {
            va_obj.log(format!("failed to map hw decoder module '{}'", module.name));
            continue;
        };

        match open(cfg) {
            Ok(ops) => {
                va_obj.log(format!("using hw decoder module '{}'", module.name));
                return Ok(VlcVa {
                    obj: va_obj,
                    module_name: module.name.clone(),
                    ops: Some(ops),
                });
            }
            Err(err) => {
                va_obj.log(format!(
                    "hw decoder module '{}' declined: {err}",
                    module.name
                ));
            }
        }
    }

    obj.delete_child();
    Err(VlcError::Unsupported(format!(
        "no '{}' module matched {:?}",
        HW_DECODER_CAPABILITY, cfg.hwfmt
    )))
}

/// Acquires a hardware video surface for a libavcodec frame (`vlc_va_Get`).
pub fn vlc_va_get(
    va: &mut VlcVa,
    pic: &mut VlcPicture,
    ctx: &mut AvCodecContext,
    frame: &mut AvFrame,
) -> VlcResult<()> {
    va.get(pic, ctx, frame)
}

/// Destroys a libavcodec hardware acceleration back-end (`vlc_va_Delete`).
pub fn vlc_va_delete(
    va: VlcVa,
    parent: Option<&mut VlcObject>,
    avctx: Option<&mut AvCodecContext>,
) {
    va.delete(parent, avctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockVaBackend {
        surface: HwSurface,
        close_count: Arc<AtomicUsize>,
    }

    impl VlcVaOps for MockVaBackend {
        fn get(
            &mut self,
            pic: &mut VlcPicture,
            ctx: &mut AvCodecContext,
            frame: &mut AvFrame,
        ) -> VlcResult<()> {
            pic.surface = Some(self.surface);
            pic.date = frame.pts;
            frame.surface = Some(self.surface);
            ctx.hwaccel_active = true;
            Ok(())
        }

        fn close(&mut self, ctx: Option<&mut AvCodecContext>) {
            self.close_count.fetch_add(1, Ordering::SeqCst);
            if let Some(avctx) = ctx {
                avctx.hwaccel_active = false;
            }
        }
    }

    #[test]
    fn might_decode_matches_supported_hw_formats() {
        assert!(vlc_va_might_decode(AvPixelFormat::Vaapi));
        assert!(vlc_va_might_decode(AvPixelFormat::Dxva2Vld));
        assert!(vlc_va_might_decode(AvPixelFormat::D3d11vaVld));
        assert!(vlc_va_might_decode(AvPixelFormat::Vdpau));

        assert!(!vlc_va_might_decode(AvPixelFormat::None));
        assert!(!vlc_va_might_decode(AvPixelFormat::Yuv420p));
        assert!(!vlc_va_might_decode(AvPixelFormat::Nv12));
        assert!(!vlc_va_might_decode(AvPixelFormat::VideoToolbox));
        assert!(!AvPixelFormat::Other(999).might_decode());
    }

    #[test]
    fn vlc_va_new_probes_priority_and_skips_unmapped_or_failing_modules() {
        let mut parent = VlcObject::new("avcodec");
        let mut registry = VlcVaModuleRegistry::new();
        let close_count = Arc::new(AtomicUsize::new(0));

        // Wrong capability should be ignored regardless of high priority.
        registry.register_with_capability(
            "swscale",
            "video converter",
            500,
            Some(Arc::new(|_| Err(VlcError::Generic("wrong cap".into())))),
        );
        // Unmapped hw decoder (simulating vlc_module_map returning NULL) is skipped.
        registry.register_with_capability("broken_map", HW_DECODER_CAPABILITY, 200, None);
        // Failing hw decoder falls through to the next candidate.
        registry.register(
            "vdpau",
            100,
            Arc::new(|_| Err(VlcError::Unsupported("no vdpau device".into()))),
        );
        // Succeeding hw decoder configures hwframes and vctx_out.
        let close_count_clone = Arc::clone(&close_count);
        registry.register(
            "vaapi",
            50,
            Arc::new(move |cfg| {
                if cfg.hwfmt != AvPixelFormat::Vaapi {
                    return Err(VlcError::Unsupported("not vaapi".into()));
                }
                cfg.use_hwframes = true;
                cfg.extra_pictures = 3;
                let dev = cfg.dec_device.clone().unwrap_or_default();
                cfg.vctx_out = Some(VlcVideoContext::new(dev, "vaapi", cfg.hwfmt));
                Ok(Box::new(MockVaBackend {
                    surface: HwSurface::VaSurfaceId(42),
                    close_count: Arc::clone(&close_count_clone),
                }))
            }),
        );

        let mut cfg = VlcVaCfg {
            hwfmt: AvPixelFormat::Vaapi,
            dec_device: Some(VlcDecoderDevice {
                device_type: "vaapi".into(),
                opaque_id: 7,
            }),
            ..VlcVaCfg::default()
        };

        let mut va = vlc_va_new(&mut parent, &registry, &mut cfg).expect("vaapi should open");
        assert_eq!(va.module_name(), "vaapi");
        assert!(cfg.use_hwframes);
        assert_eq!(cfg.extra_pictures, 3);
        assert_eq!(
            cfg.vctx_out.as_ref().map(|c| c.private_type.as_str()),
            Some("vaapi")
        );
        assert_eq!(parent.active_children(), 1);

        let mut pic = VlcPicture::default();
        let mut frame = AvFrame {
            width: 1920,
            height: 1080,
            format: AvPixelFormat::Vaapi,
            pts: vlc_tick_from_ms(40),
            surface: None,
        };
        vlc_va_get(&mut va, &mut pic, &mut cfg.avctx, &mut frame).expect("get surface");
        assert_eq!(pic.surface, Some(HwSurface::VaSurfaceId(42)));
        assert_eq!(pic.date, vlc_tick_from_ms(40));
        assert_eq!(frame.surface, Some(HwSurface::VaSurfaceId(42)));
        assert!(cfg.avctx.hwaccel_active);

        vlc_va_delete(va, Some(&mut parent), Some(&mut cfg.avctx));
        assert!(!cfg.avctx.hwaccel_active);
        assert_eq!(close_count.load(Ordering::SeqCst), 1);
        assert_eq!(parent.active_children(), 0);
    }

    #[test]
    fn vlc_va_new_deletes_object_on_failure() {
        let mut parent = VlcObject::new("avcodec");
        let mut registry = VlcVaModuleRegistry::new();
        registry.register(
            "d3d11va",
            100,
            Arc::new(|_| Err(VlcError::NotFound("no d3d11 adapter".into()))),
        );

        let mut cfg = VlcVaCfg {
            hwfmt: AvPixelFormat::D3d11vaVld,
            ..VlcVaCfg::default()
        };

        let res = vlc_va_new(&mut parent, &registry, &mut cfg);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert_eq!(parent.children_created, 1);
        assert_eq!(parent.children_deleted, 1);
        assert_eq!(parent.active_children(), 0);
    }

    #[test]
    fn vlc_va_delete_closes_once_even_when_avctx_is_none() {
        let mut parent = VlcObject::new("avcodec");
        let mut registry = VlcVaModuleRegistry::new();
        let close_count = Arc::new(AtomicUsize::new(0));
        let close_count_clone = Arc::clone(&close_count);

        registry.register(
            "dxva2",
            80,
            Arc::new(move |_| {
                Ok(Box::new(MockVaBackend {
                    surface: HwSurface::Direct3DSurface9(0x1234),
                    close_count: Arc::clone(&close_count_clone),
                }))
            }),
        );

        let mut cfg = VlcVaCfg {
            hwfmt: AvPixelFormat::Dxva2Vld,
            ..VlcVaCfg::default()
        };
        let va = vlc_va_new(&mut parent, &registry, &mut cfg).expect("dxva2 opens");
        vlc_va_delete(va, Some(&mut parent), None);
        assert_eq!(close_count.load(Ordering::SeqCst), 1);
        assert_eq!(parent.active_children(), 0);
    }
}
