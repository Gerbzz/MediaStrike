//! Pure-Rust port of `videolan/vlc` `modules/video_output/vmem.c`
//! (video memory output display module).
//!
//! Upstream provenance:
//! - File: `modules/video_output/vmem.c`
//! - Copyright (C) 2008 VLC authors and VideoLAN
//! - Copyright (C) 2010 Rémi Denis-Courmont
//! - Author: Sam Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum number of planes per picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Module option display strings (`T_*` / `LT_*`).
pub const T_WIDTH: &str = "Width";
pub const LT_WIDTH: &str = "Video memory buffer width.";

pub const T_HEIGHT: &str = "Height";
pub const LT_HEIGHT: &str = "Video memory buffer height.";

pub const T_PITCH: &str = "Pitch";
pub const LT_PITCH: &str = "Video memory buffer pitch in bytes.";

pub const T_CHROMA: &str = "Chroma";
pub const LT_CHROMA: &str =
    "Output chroma for the memory image as a 4-character string, eg. \"RV32\".";

/// Configuration option keys and defaults from `vlc_module_begin()`.
pub const CFG_VMEM_WIDTH: &str = "vmem-width";
pub const DEFAULT_VMEM_WIDTH: u32 = 320;

pub const CFG_VMEM_HEIGHT: &str = "vmem-height";
pub const DEFAULT_VMEM_HEIGHT: u32 = 200;

pub const CFG_VMEM_PITCH: &str = "vmem-pitch";
pub const DEFAULT_VMEM_PITCH: u32 = 640;

pub const CFG_VMEM_CHROMA: &str = "vmem-chroma";
pub const DEFAULT_VMEM_CHROMA: &str = "RV16";

/// Inherited callback / context variable names (`var_InheritAddress`).
pub const VAR_VMEM_SETUP: &str = "vmem-setup";
pub const VAR_VMEM_LOCK: &str = "vmem-lock";
pub const VAR_VMEM_UNLOCK: &str = "vmem-unlock";
pub const VAR_VMEM_DISPLAY: &str = "vmem-display";
pub const VAR_VMEM_CLEANUP: &str = "vmem-cleanup";
pub const VAR_VMEM_DATA: &str = "vmem-data";

/// Subcategory matching `SUBCAT_VIDEO_VOUT`.
pub const SUBCAT_VIDEO_VOUT: &str = "video-vout";

/// Static module descriptor mirroring `vlc_module_begin()` in `vmem.c`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VmemModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub priority: i32,
}

pub const VMEM_MODULE_DESCRIPTOR: VmemModuleDescriptor = VmemModuleDescriptor {
    description: "Video memory output",
    shortname: "Video memory",
    subcategory: SUBCAT_VIDEO_VOUT,
    capability: "vout display",
    priority: 0,
};

/// Picture orientation (`video_orientation_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;

    /// Returns `true` when the orientation swaps width and height (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// Video format description (`video_format_t` subset used by `vmem.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Normalizes orientation to `VideoOrientation::NORMAL`, swapping dimensions,
    /// visible dimensions, offsets, and sample aspect ratio when `orientation.is_swap()`.
    /// Mirrors `video_format_ApplyRotation(&fmt, vd->source)`.
    pub fn apply_rotation(&self) -> Self {
        let mut out = *self;
        if self.orientation.is_swap() {
            out.width = self.height;
            out.height = self.width;
            out.visible_width = self.visible_height;
            out.visible_height = self.visible_width;
            out.x_offset = self.y_offset;
            out.y_offset = self.x_offset;
            out.sar_num = self.sar_den;
            out.sar_den = self.sar_num;
        }
        out.orientation = VideoOrientation::NORMAL;
        out
    }
}

/// Parses a 4-character chroma string into a [`VlcFourcc`].
/// Mirrors `vlc_fourcc_GetCodecFromString(VIDEO_ES, chroma)` as used by `vmem.c`.
/// Returns `VlcFourcc(0)` if `chroma` is not exactly 4 ASCII bytes.
pub fn vlc_fourcc_get_codec_from_string(category: EsCategory, chroma: &str) -> VlcFourcc {
    if category != EsCategory::Video && category != EsCategory::Unknown {
        return VlcFourcc(0);
    }
    let bytes = chroma.as_bytes();
    if bytes.len() != 4 || !bytes.iter().all(|b| b.is_ascii()) {
        return VlcFourcc(0);
    }
    VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Planar graphic field (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Copies pixel rows from `self` into `dst_planes` according to `dst_lines` and
    /// `dst_pitches`, mirroring `picture_CopyPixels(locked, pic)`.
    pub fn copy_pixels_into(
        &self,
        dst_planes: &mut [Vec<u8>; PICTURE_PLANE_MAX],
        dst_pitches: &[u32; PICTURE_PLANE_MAX],
        dst_lines: &[u32; PICTURE_PLANE_MAX],
    ) {
        let plane_count = self.planes.len().min(PICTURE_PLANE_MAX);
        for (i, src) in self.planes.iter().take(plane_count).enumerate() {
            let dst = &mut dst_planes[i];
            let dst_pitch = dst_pitches[i] as usize;
            let dst_line_count = dst_lines[i] as usize;
            if dst.is_empty() || dst_pitch == 0 || dst_line_count == 0 {
                continue;
            }
            if src.pixels.is_empty() || src.pitch == 0 || src.lines == 0 {
                continue;
            }

            let copy_lines = src.lines.min(dst_line_count);
            let copy_bytes = src.pitch.min(dst_pitch);

            for row in 0..copy_lines {
                let src_start = row.saturating_mul(src.pitch);
                let dst_start = row.saturating_mul(dst_pitch);
                if src_start >= src.pixels.len() || dst_start >= dst.len() {
                    break;
                }
                let avail_src = src.pixels.len() - src_start;
                let avail_dst = dst.len() - dst_start;
                let len = copy_bytes.min(avail_src).min(avail_dst);
                if len == 0 {
                    continue;
                }
                dst[dst_start..dst_start + len]
                    .copy_from_slice(&src.pixels[src_start..src_start + len]);
            }
        }
    }
}

/// Optional subpicture render payload placeholder (`struct vlc_render_subpicture`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RenderSubpicture;

/// Optional video context placeholder (`vlc_video_context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoContext;

/// Opaque per-frame picture token returned by `lock` (`sys->pic_opaque`).
pub type PicOpaque = u64;

/// Fallback `vmem-*` configuration options used when no `vmem-setup` callback is supplied.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VmemOptions {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub chroma: String,
}

impl Default for VmemOptions {
    fn default() -> Self {
        Self {
            width: DEFAULT_VMEM_WIDTH,
            height: DEFAULT_VMEM_HEIGHT,
            pitch: DEFAULT_VMEM_PITCH,
            chroma: DEFAULT_VMEM_CHROMA.to_string(),
        }
    }
}

impl VmemOptions {
    /// Reads `vmem-width`, `vmem-height`, `vmem-pitch`, and `vmem-chroma` from a VLC
    /// variable map, falling back to `vlc_module_begin()` defaults.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut opts = Self::default();
        if let Some(VlcValue::Int(v)) = vars.get(CFG_VMEM_WIDTH)
            && *v >= 0
        {
            opts.width = u32::try_from(*v).unwrap_or(u32::MAX);
        }
        if let Some(VlcValue::Int(v)) = vars.get(CFG_VMEM_HEIGHT)
            && *v >= 0
        {
            opts.height = u32::try_from(*v).unwrap_or(u32::MAX);
        }
        if let Some(VlcValue::Int(v)) = vars.get(CFG_VMEM_PITCH)
            && *v >= 0
        {
            opts.pitch = u32::try_from(*v).unwrap_or(u32::MAX);
        }
        if let Some(VlcValue::String(s)) = vars.get(CFG_VMEM_CHROMA) {
            opts.chroma = s.clone();
        }
        opts
    }
}

/// LibVLC `vmem` callback contract corresponding to `vmem-setup`, `vmem-lock`,
/// `vmem-unlock`, `vmem-display`, and `vmem-cleanup`.
pub trait VmemCallbacks {
    /// Returns `true` if the `vmem-lock` callback is present.
    /// Mirrors `sys->lock != NULL` in `Open()`.
    fn has_lock(&self) -> bool {
        true
    }

    /// Returns `true` if the optional `vmem-setup` callback is present.
    fn has_setup(&self) -> bool {
        false
    }

    /// Format negotiation callback (`vlc_format_cb`).
    ///
    /// `widths` holds `[width, visible_width]`; `heights` holds `[height, visible_height]`.
    /// Returns the number of allocated picture buffers (`0` indicates setup failure).
    fn setup(
        &mut self,
        chroma: &mut [u8; 4],
        widths: &mut [u32; 2],
        heights: &mut [u32; 2],
        pitches: &mut [u32; PICTURE_PLANE_MAX],
        lines: &mut [u32; PICTURE_PLANE_MAX],
    ) -> u32 {
        let _ = (chroma, widths, heights, pitches, lines);
        0
    }

    /// Acquires writable plane buffers for the next frame and returns an opaque token.
    fn lock(&mut self, planes: &mut [Vec<u8>; PICTURE_PLANE_MAX]) -> Option<PicOpaque>;

    /// Releases the locked plane buffers after pixel copy completes.
    fn unlock(&mut self, pic_opaque: Option<PicOpaque>, planes: &[Vec<u8>; PICTURE_PLANE_MAX]) {
        let _ = (pic_opaque, planes);
    }

    /// Displays the previously unlocked picture (`Display`).
    fn display(&mut self, pic_opaque: Option<PicOpaque>) {
        let _ = pic_opaque;
    }

    /// Cleans up format resources allocated by `setup` (`Close`).
    /// Only invoked when `has_setup()` was `true`, matching `vmem.c`.
    fn cleanup(&mut self) {}
}

/// Internal driver state (`vout_display_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplaySys {
    pub pic_opaque: Option<PicOpaque>,
    pub pitches: [u32; PICTURE_PLANE_MAX],
    pub lines: [u32; PICTURE_PLANE_MAX],
    pub cleanup_enabled: bool,
}

/// Video display operations vtable metadata (`struct vlc_display_operations ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDisplayOperations {
    pub has_close: bool,
    pub has_prepare: bool,
    pub has_display: bool,
}

pub const VMEM_DISPLAY_OPS: VlcDisplayOperations = VlcDisplayOperations {
    has_close: true,
    has_prepare: true,
    has_display: true,
};

/// Active `vmem` video output display instance (`vout_display_t` + `vout_display_sys_t`).
pub struct VmemDisplay<C: VmemCallbacks> {
    format: VideoFormat,
    sys: VoutDisplaySys,
    callbacks: C,
    closed: bool,
}

impl<C: VmemCallbacks + fmt::Debug> fmt::Debug for VmemDisplay<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VmemDisplay")
            .field("format", &self.format)
            .field("sys", &self.sys)
            .field("callbacks", &self.callbacks)
            .field("closed", &self.closed)
            .finish()
    }
}

impl<C: VmemCallbacks> VmemDisplay<C> {
    /// Opens and initializes the `vmem` video output display (`Open()` in `vmem.c`).
    ///
    /// Returns the initialized [`VmemDisplay`] and negotiated output [`VideoFormat`] (`*fmtp`).
    pub fn open(
        source: &VideoFormat,
        options: &VmemOptions,
        _context: Option<&VideoContext>,
        mut callbacks: C,
    ) -> VlcResult<(Self, VideoFormat)> {
        if !callbacks.has_lock() {
            return Err(VlcError::Generic("missing lock callback".to_string()));
        }

        let mut fmt = source.apply_rotation();
        let mut sys = VoutDisplaySys::default();

        if callbacks.has_setup() {
            let mut chroma = fmt.chroma.to_bytes();
            let mut widths = [fmt.width, fmt.visible_width];
            let mut heights = [fmt.height, fmt.visible_height];

            let nb_pics = callbacks.setup(
                &mut chroma,
                &mut widths,
                &mut heights,
                &mut sys.pitches,
                &mut sys.lines,
            );
            if nb_pics == 0 {
                return Err(VlcError::Generic(
                    "video format setup failure (no pictures)".to_string(),
                ));
            }

            let chroma_str = std::str::from_utf8(&chroma).unwrap_or("");
            fmt.chroma = vlc_fourcc_get_codec_from_string(EsCategory::Video, chroma_str);
            fmt.width = widths[0];
            fmt.height = heights[0];
            sys.cleanup_enabled = true;
        } else {
            fmt.chroma = vlc_fourcc_get_codec_from_string(EsCategory::Video, &options.chroma);
            fmt.width = options.width;
            fmt.height = options.height;
            sys.pitches[0] = options.pitch;
            sys.lines[0] = fmt.height;
            for i in 1..PICTURE_PLANE_MAX {
                sys.pitches[i] = sys.pitches[0];
                sys.lines[i] = sys.lines[0];
            }
            sys.cleanup_enabled = false;
        }

        fmt.x_offset = 0;
        fmt.y_offset = 0;
        fmt.visible_width = fmt.width;
        fmt.visible_height = fmt.height;

        if fmt.chroma.0 == 0 {
            return Err(VlcError::Generic(
                "vmem-chroma should be 4 characters long".to_string(),
            ));
        }

        let negotiated = fmt;
        Ok((
            Self {
                format: fmt,
                sys,
                callbacks,
                closed: false,
            },
            negotiated,
        ))
    }

    /// Returns the negotiated output format (`vd->fmt`).
    pub fn format(&self) -> &VideoFormat {
        &self.format
    }

    /// Returns the internal driver state (`vd->sys`).
    pub fn sys(&self) -> &VoutDisplaySys {
        &self.sys
    }

    /// Returns the module display operations descriptor.
    pub const fn ops(&self) -> VlcDisplayOperations {
        VMEM_DISPLAY_OPS
    }

    /// Provides read-only access to the underlying callbacks.
    pub fn callbacks(&self) -> &C {
        &self.callbacks
    }

    /// Prepares a picture for display by locking memory planes, copying pixels,
    /// and unlocking the planes (`Prepare()` in `vmem.c`).
    pub fn prepare(
        &mut self,
        pic: &Picture,
        _subpic: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) {
        if self.closed {
            return;
        }
        let mut planes: [Vec<u8>; PICTURE_PLANE_MAX] = Default::default();
        self.sys.pic_opaque = self.callbacks.lock(&mut planes);

        pic.copy_pixels_into(&mut planes, &self.sys.pitches, &self.sys.lines);

        self.callbacks.unlock(self.sys.pic_opaque, &planes);
    }

    /// Signals the host application to display the most recently prepared picture
    /// (`Display()` in `vmem.c`).
    pub fn display(&mut self, _pic: &Picture) {
        if self.closed {
            return;
        }
        self.callbacks.display(self.sys.pic_opaque);
    }

    /// Closes the display and invokes `cleanup` if `setup` was used (`Close()` in `vmem.c`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if self.sys.cleanup_enabled {
            self.callbacks.cleanup();
            self.sys.cleanup_enabled = false;
        }
    }
}

impl<C: VmemCallbacks> Drop for VmemDisplay<C> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockCallbacks {
        has_lock: bool,
        has_setup: bool,
        setup_result: u32,
        setup_chroma: [u8; 4],
        setup_dims: (u32, u32),
        setup_pitch: u32,
        setup_lines: u32,
        next_opaque: PicOpaque,
        unlocked_frames: Vec<(Option<PicOpaque>, Vec<u8>)>,
        displayed: Vec<Option<PicOpaque>>,
        cleanup_calls: usize,
    }

    impl MockCallbacks {
        fn without_lock() -> Self {
            Self {
                has_lock: false,
                ..Self::default()
            }
        }

        fn static_mode() -> Self {
            Self {
                has_lock: true,
                has_setup: false,
                next_opaque: 42,
                ..Self::default()
            }
        }

        fn setup_mode(chroma: [u8; 4], width: u32, height: u32, pitch: u32, lines: u32) -> Self {
            Self {
                has_lock: true,
                has_setup: true,
                setup_result: 1,
                setup_chroma: chroma,
                setup_dims: (width, height),
                setup_pitch: pitch,
                setup_lines: lines,
                next_opaque: 7,
                ..Self::default()
            }
        }
    }

    impl VmemCallbacks for MockCallbacks {
        fn has_lock(&self) -> bool {
            self.has_lock
        }

        fn has_setup(&self) -> bool {
            self.has_setup
        }

        fn setup(
            &mut self,
            chroma: &mut [u8; 4],
            widths: &mut [u32; 2],
            heights: &mut [u32; 2],
            pitches: &mut [u32; PICTURE_PLANE_MAX],
            lines: &mut [u32; PICTURE_PLANE_MAX],
        ) -> u32 {
            if self.setup_result == 0 {
                return 0;
            }
            *chroma = self.setup_chroma;
            widths[0] = self.setup_dims.0;
            heights[0] = self.setup_dims.1;
            pitches[0] = self.setup_pitch;
            lines[0] = self.setup_lines;
            self.setup_result
        }

        fn lock(&mut self, planes: &mut [Vec<u8>; PICTURE_PLANE_MAX]) -> Option<PicOpaque> {
            let size = (self.setup_pitch.max(16) as usize) * (self.setup_lines.max(4) as usize);
            planes[0] = vec![0u8; size];
            Some(self.next_opaque)
        }

        fn unlock(
            &mut self,
            pic_opaque: Option<PicOpaque>,
            planes: &[Vec<u8>; PICTURE_PLANE_MAX],
        ) {
            self.unlocked_frames.push((pic_opaque, planes[0].clone()));
        }

        fn display(&mut self, pic_opaque: Option<PicOpaque>) {
            self.displayed.push(pic_opaque);
        }

        fn cleanup(&mut self) {
            self.cleanup_calls += 1;
        }
    }

    #[test]
    fn open_fails_on_missing_lock_or_invalid_chroma() {
        let src = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"RV32"),
            width: 640,
            height: 480,
            ..VideoFormat::default()
        };

        let err_lock =
            VmemDisplay::open(&src, &VmemOptions::default(), None, MockCallbacks::without_lock())
                .unwrap_err();
        assert_eq!(
            err_lock,
            VlcError::Generic("missing lock callback".to_string())
        );

        let bad_opts = VmemOptions {
            chroma: "RV3".to_string(),
            ..VmemOptions::default()
        };
        let err_chroma =
            VmemDisplay::open(&src, &bad_opts, None, MockCallbacks::static_mode()).unwrap_err();
        assert_eq!(
            err_chroma,
            VlcError::Generic("vmem-chroma should be 4 characters long".to_string())
        );
    }

    #[test]
    fn static_options_and_rotation_configure_planes_without_cleanup() {
        let src = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar_num: 16,
            sar_den: 9,
            orientation: VideoOrientation::RightTop,
            ..VideoFormat::default()
        };
        let rotated = src.apply_rotation();
        assert_eq!((rotated.width, rotated.height), (1080, 1920));
        assert_eq!((rotated.sar_num, rotated.sar_den), (9, 16));
        assert_eq!(rotated.orientation, VideoOrientation::NORMAL);

        let mut vars = HashMap::new();
        vars.insert(CFG_VMEM_WIDTH.to_string(), VlcValue::Int(4));
        vars.insert(CFG_VMEM_HEIGHT.to_string(), VlcValue::Int(2));
        vars.insert(CFG_VMEM_PITCH.to_string(), VlcValue::Int(8));
        vars.insert(
            CFG_VMEM_CHROMA.to_string(),
            VlcValue::String("RV16".to_string()),
        );
        let opts = VmemOptions::from_vars(&vars);

        let (mut disp, fmt) =
            VmemDisplay::open(&src, &opts, None, MockCallbacks::static_mode()).unwrap();
        assert_eq!(fmt.chroma, VlcFourcc::from_bytes(*b"RV16"));
        assert_eq!((fmt.width, fmt.height), (4, 2));
        assert_eq!(disp.sys().pitches, [8; PICTURE_PLANE_MAX]);
        assert_eq!(disp.sys().lines, [2; PICTURE_PLANE_MAX]);
        assert!(!disp.sys().cleanup_enabled);

        disp.close();
        assert_eq!(disp.callbacks().cleanup_calls, 0);
    }

    #[test]
    fn setup_prepare_display_and_cleanup_lifecycle() {
        let src = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 4,
            height: 2,
            visible_width: 4,
            visible_height: 2,
            ..VideoFormat::default()
        };

        // Failure when setup returns 0 pictures.
        let mut failing = MockCallbacks::setup_mode(*b"RV32", 4, 2, 16, 2);
        failing.setup_result = 0;
        let err = VmemDisplay::open(&src, &VmemOptions::default(), None, failing).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("video format setup failure (no pictures)".to_string())
        );

        let cb = MockCallbacks::setup_mode(*b"RV32", 4, 2, 16, 2);
        let (mut disp, fmt) = VmemDisplay::open(&src, &VmemOptions::default(), None, cb).unwrap();
        assert_eq!(fmt.chroma, VlcFourcc::from_bytes(*b"RV32"));
        assert!(disp.sys().cleanup_enabled);

        let mut src_plane = Plane::new(2, 16);
        src_plane.pixels[0..4].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
        src_plane.pixels[16..20].copy_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        let pic = Picture {
            format: fmt,
            planes: vec![src_plane],
            date: VLC_TICK_0,
        };

        disp.prepare(&pic, None, VLC_TICK_0);
        disp.display(&pic);

        assert_eq!(disp.callbacks().unlocked_frames.len(), 1);
        let (token, buf) = &disp.callbacks().unlocked_frames[0];
        assert_eq!(*token, Some(7));
        assert_eq!(&buf[0..4], &[0x11, 0x22, 0x33, 0x44]);
        assert_eq!(&buf[16..20], &[0xAA, 0xBB, 0xCC, 0xDD]);
        assert_eq!(disp.callbacks().displayed, vec![Some(7)]);

        disp.close();
        disp.close();
        assert_eq!(disp.callbacks().cleanup_calls, 1);
    }
}
