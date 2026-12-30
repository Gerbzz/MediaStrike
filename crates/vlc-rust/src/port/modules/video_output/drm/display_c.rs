//! Pure-Rust port of `videolan/vlc` `modules/video_output/drm/display.c`.
//!
//! Upstream source: `modules/video_output/drm/display.c` ("kms_drm.c : Direct rendering management plugin for vlc").
//! Provenance: Copyright © 2018 Intel Corporation, © 2021 Videolabs, © 2022 Rémi Denis-Courmont
//! (upstream MIT license; redistributed under VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use crate::prelude::*;

/// Option short description for `"kms-drm-chroma"`.
pub const DRM_CHROMA_TEXT: &str = "Image format used by DRM";

/// Option long description for `"kms-drm-chroma"`.
pub const DRM_CHROMA_LONGTEXT: &str =
    "Chroma fourcc override for DRM framebuffer format selection";

/// Number of hardware dumb framebuffers allocated for page flipping.
///
/// Upstream comment: "3 is enough so we shouldn't get unexpected stall from kernel."
pub const MAXHWBUF: usize = 3;

/// DRM module descriptor metadata matching the `vlc_module_begin ()` block.
pub const MODULE_SHORTNAME: &str = "drm";
pub const MODULE_SHORTCUTS: [&str; 3] = ["drm", "kms_drm", "kms"];
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_OBSOLETE_CHROMA_OPT: &str = "kms-vlc-chroma";
pub const MODULE_CHROMA_OPT: &str = "kms-drm-chroma";
pub const MODULE_DESCRIPTION: &str = "Direct rendering management video output";
pub const MODULE_CAPABILITY_SCORE: i32 = 30;

/// DRM ioctl identifier constant corresponding to `DRM_IOCTL_MODE_SETPLANE`.
pub const DRM_IOCTL_MODE_SETPLANE: u32 = 0xC030_64B7;

/// Window provider type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Kms,
    Other,
}

/// KMS window handle and DRM file descriptor subset from `vlc_window_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DrmWindow {
    pub window_type: VlcWindowType,
    pub crtc_id: u32,
    pub drm_fd: i32,
}

/// Video orientation (`video_orientation_t`) used by `video_format_ApplyRotation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlip,
    VFlip,
    Transpose,
    AntiTranspose,
}

impl VideoOrientation {
    /// Returns `true` when width/height axes are swapped by the orientation transform.
    pub const fn swaps_axes(self) -> bool {
        matches!(
            self,
            Self::Rotated90 | Self::Rotated270 | Self::Transpose | Self::AntiTranspose
        )
    }
}

/// Subset of `video_format_t` needed by DRM display setup and plane placement.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            orientation: VideoOrientation::Normal,
        }
    }
}

impl VideoFormat {
    /// Mirrors `video_format_ApplyRotation(&fmt, vd->source)` by normalizing
    /// dimensions and visible crop rectangle according to orientation.
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        if self.orientation.swaps_axes() {
            out.width = self.height;
            out.height = self.width;
            out.visible_width = self.visible_height;
            out.visible_height = self.visible_width;
            out.x_offset = self.y_offset;
            out.y_offset = self.x_offset;
        }
        out.orientation = VideoOrientation::Normal;
        out
    }
}

/// Output placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// DRM dumb framebuffer picture (`picture_t` backed by a KMS framebuffer ID).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmPicture {
    pub fb_id: u32,
    pub format: VideoFormat,
    pub planes: Vec<u8>,
}

impl DrmPicture {
    /// Creates a framebuffer picture with preallocated plane storage.
    pub fn new(fb_id: u32, format: VideoFormat, planes: Vec<u8>) -> Self {
        Self {
            fb_id,
            format,
            planes,
        }
    }

    /// Mirrors `picture_Copy(dst, src)` by copying pixel payload and matching dimensions.
    pub fn copy_from(&mut self, src: &Self) {
        self.planes.clear();
        self.planes.extend_from_slice(&src.planes);
    }
}

/// Parameters for `DRM_IOCTL_MODE_SETPLANE` (`struct drm_mode_set_plane`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DrmModeSetPlane {
    pub plane_id: u32,
    pub crtc_id: u32,
    pub fb_id: u32,
    pub crtc_x: i32,
    pub crtc_y: i32,
    pub crtc_w: u32,
    pub crtc_h: u32,
    /// Source X offset in U16.16 fixed-point format (`i_x_offset << 16`).
    pub src_x: u32,
    /// Source Y offset in U16.16 fixed-point format (`i_y_offset << 16`).
    pub src_y: u32,
    /// Source visible width in U16.16 fixed-point format (`i_visible_width << 16`).
    pub src_w: u32,
    /// Source visible height in U16.16 fixed-point format (`i_visible_height << 16`).
    pub src_h: u32,
}

impl DrmModeSetPlane {
    /// Constructs a `drm_mode_set_plane` payload, converting source coordinates to U16.16 fixed point.
    pub const fn from_display_state(
        plane_id: u32,
        crtc_id: u32,
        fb_id: u32,
        place: &VoutPlace,
        fmt: &VideoFormat,
    ) -> Self {
        Self {
            plane_id,
            crtc_id,
            fb_id,
            crtc_x: place.x,
            crtc_y: place.y,
            crtc_w: place.width,
            crtc_h: place.height,
            src_x: fmt.x_offset << 16,
            src_y: fmt.y_offset << 16,
            src_w: fmt.visible_width << 16,
            src_h: fmt.visible_height << 16,
        }
    }
}

/// Abstract DRM/KMS kernel & dumb-buffer interface used by `Open`, `Display`, and `Close`.
pub trait DrmBackend {
    /// Mirrors `vlc_drm_get_crtc_index(fd, crtc_id)`.
    fn get_crtc_index(&self, drm_fd: i32, crtc_id: u32) -> VlcResult<usize>;

    /// Mirrors `vlc_drm_get_crtc_primary_plane(fd, crtc_index, &nfmt)` returning `(plane_id, nfmt)`.
    fn get_crtc_primary_plane(&self, drm_fd: i32, crtc_index: usize) -> VlcResult<(u32, usize)>;

    /// Mirrors `vlc_drm_find_best_format(fd, plane_id, nfmt, source_chroma)`.
    fn find_best_format(
        &self,
        drm_fd: i32,
        plane_id: u32,
        nfmt: usize,
        source_chroma: VlcFourcc,
    ) -> VlcResult<u32>;

    /// Mirrors `vlc_fourcc_drm(drm_fourcc)`.
    fn fourcc_from_drm(&self, drm_fourcc: u32) -> Option<VlcFourcc> {
        default_vlc_fourcc_from_drm(drm_fourcc)
    }

    /// Mirrors `vlc_drm_dumb_alloc_fb(logger, fd, &fmt)`.
    fn alloc_dumb_fb(&mut self, drm_fd: i32, fmt: &VideoFormat) -> VlcResult<DrmPicture>;

    /// Mirrors `picture_Release(pic)` on a DRM dumb framebuffer.
    fn release_dumb_fb(&mut self, drm_fd: i32, pic: DrmPicture);

    /// Mirrors `vlc_drm_ioctl(fd, DRM_IOCTL_MODE_SETPLANE, &sp)`.
    fn set_plane(&mut self, drm_fd: i32, sp: &DrmModeSetPlane) -> VlcResult<()>;
}

/// Standard DRM fourcc -> VLC fourcc mapping helper (mirrors common `vlc_fourcc_drm` cases).
pub const fn default_vlc_fourcc_from_drm(drm_fourcc: u32) -> Option<VlcFourcc> {
    let bytes = drm_fourcc.to_le_bytes();
    match &bytes {
        b"XR24" => Some(VlcFourcc::from_bytes(*b"RV32")),
        b"AR24" => Some(VlcFourcc::from_bytes(*b"BGRA")),
        b"XB24" => Some(VlcFourcc::from_bytes(*b"RGBX")),
        b"AB24" => Some(VlcFourcc::from_bytes(*b"RGBA")),
        b"RG24" => Some(VlcFourcc::from_bytes(*b"RV24")),
        b"RG16" => Some(VlcFourcc::from_bytes(*b"RV16")),
        b"NV12" => Some(VlcFourcc::from_bytes(*b"NV12")),
        b"NV21" => Some(VlcFourcc::from_bytes(*b"NV21")),
        b"YU12" => Some(VlcFourcc::from_bytes(*b"I420")),
        b"YV12" => Some(VlcFourcc::from_bytes(*b"YV12")),
        b"YUYV" => Some(VlcFourcc::from_bytes(*b"YUY2")),
        b"UYVY" => Some(VlcFourcc::from_bytes(*b"UYVY")),
        _ => None,
    }
}

/// Parses up to 4 bytes of `"kms-drm-chroma"` into a `u32` fourcc, matching
/// `memcpy(&drm_fourcc, chroma, strnlen(chroma, sizeof(drm_fourcc)))` in `Open()`.
pub fn parse_drm_chroma_override(chroma: Option<&str>) -> u32 {
    let Some(s) = chroma else {
        return 0;
    };
    let mut raw = [0u8; 4];
    let bytes = s.as_bytes();
    let len = bytes.len().min(4);
    raw[..len].copy_from_slice(&bytes[..len]);
    u32::from_le_bytes(raw)
}

/// Configuration passed into [`DrmDisplay::open`] (mirrors `vout_display_t` inputs).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmDisplayConfig {
    pub window: DrmWindow,
    pub source: VideoFormat,
    pub place: VoutPlace,
    pub kms_drm_chroma: Option<String>,
}

/// Port of `vout_display_sys_t` and `vout_display_t` state for the DRM KMS video output.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmDisplay {
    pub buffers: [Option<DrmPicture>; MAXHWBUF],
    pub front_buf: usize,
    pub plane_id: u32,
    pub drm_fd: i32,
    pub crtc_id: u32,
    pub fmt: VideoFormat,
    pub place: VoutPlace,
}

impl DrmDisplay {
    /// Allocates and initializes a KMS DRM video output (`Open` in `display.c`).
    ///
    /// Returns `(display, negotiated_format)` on success, mirroring `*fmtp = fmt`.
    pub fn open<B: DrmBackend>(
        backend: &mut B,
        cfg: &DrmDisplayConfig,
    ) -> VlcResult<(Self, VideoFormat)> {
        if cfg.window.window_type != VlcWindowType::Kms {
            return Err(VlcError::Generic(
                "window provider is not of type KMS".to_string(),
            ));
        }

        let mut drm_fourcc = parse_drm_chroma_override(cfg.kms_drm_chroma.as_deref());
        let fd = cfg.window.drm_fd;
        let crtc_id = cfg.window.crtc_id;

        let crtc_index = backend.get_crtc_index(fd, crtc_id)?;
        let (plane_id, nfmt) = backend.get_crtc_primary_plane(fd, crtc_index)?;
        if plane_id == 0 {
            return Err(VlcError::NotFound(
                "DRM primary plane not found".to_string(),
            ));
        }

        if drm_fourcc == 0 {
            drm_fourcc = backend.find_best_format(fd, plane_id, nfmt, cfg.source.chroma)?;
            if drm_fourcc == 0 {
                return Err(VlcError::NotFound(
                    "no compatible DRM plane format found".to_string(),
                ));
            }
        }

        let mut fmt = cfg.source.apply_rotation();
        let vlc_fourcc = backend.fourcc_from_drm(drm_fourcc).ok_or_else(|| {
            VlcError::Unsupported(format!("unknown DRM pixel format 0x{drm_fourcc:08X}"))
        })?;
        fmt.chroma = vlc_fourcc;

        let mut buffers: [Option<DrmPicture>; MAXHWBUF] = [None, None, None];
        for i in 0..MAXHWBUF {
            match backend.alloc_dumb_fb(fd, &fmt) {
                Ok(pic) => buffers[i] = Some(pic),
                Err(err) => {
                    for slot in buffers[..i].iter_mut().rev() {
                        if let Some(prev) = slot.take() {
                            backend.release_dumb_fb(fd, prev);
                        }
                    }
                    return Err(err);
                }
            }
        }

        let negotiated_fmt = fmt.clone();
        let display = Self {
            buffers,
            front_buf: 0,
            plane_id,
            drm_fd: fd,
            crtc_id,
            fmt,
            place: cfg.place,
        };
        Ok((display, negotiated_fmt))
    }

    /// Copies the incoming picture into the active front dumb buffer (`Prepare` in `display.c`).
    pub fn prepare(
        &mut self,
        pic: &DrmPicture,
        _subpic: Option<&()>,
        _date: VlcTick,
    ) -> VlcResult<()> {
        let slot = self
            .buffers
            .get_mut(self.front_buf)
            .and_then(|opt| opt.as_mut())
            .ok_or_else(|| VlcError::InvalidArg("front buffer not allocated".to_string()))?;
        slot.copy_from(pic);
        Ok(())
    }

    /// Submits the current front buffer to the DRM plane and advances the ring (`Display` in `display.c`).
    ///
    /// Matching upstream behavior, `front_buf` is NOT rotated if `set_plane` returns an error.
    pub fn display<B: DrmBackend>(
        &mut self,
        backend: &mut B,
        _picture: Option<&DrmPicture>,
    ) -> VlcResult<()> {
        let fb_id = self
            .buffers
            .get(self.front_buf)
            .and_then(|opt| opt.as_ref())
            .map(|p| p.fb_id)
            .ok_or_else(|| VlcError::InvalidArg("front buffer not allocated".to_string()))?;

        let sp = DrmModeSetPlane::from_display_state(
            self.plane_id,
            self.crtc_id,
            fb_id,
            &self.place,
            &self.fmt,
        );

        backend.set_plane(self.drm_fd, &sp)?;

        self.front_buf += 1;
        if self.front_buf == MAXHWBUF {
            self.front_buf = 0;
        }
        Ok(())
    }

    /// Releases all allocated dumb buffers (`Close` in `display.c`).
    pub fn close<B: DrmBackend>(mut self, backend: &mut B) {
        for slot in &mut self.buffers {
            if let Some(pic) = slot.take() {
                backend.release_dumb_fb(self.drm_fd, pic);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDrmBackend {
        crtc_index: usize,
        plane_id: u32,
        nfmt: usize,
        best_drm_fourcc: u32,
        fail_alloc_at: Option<usize>,
        fail_set_plane: bool,
        next_fb_id: u32,
        allocated_fb_ids: Vec<u32>,
        released_fb_ids: Vec<u32>,
        set_plane_calls: Vec<DrmModeSetPlane>,
    }

    impl Default for MockDrmBackend {
        fn default() -> Self {
            Self {
                crtc_index: 0,
                plane_id: 42,
                nfmt: 4,
                best_drm_fourcc: u32::from_le_bytes(*b"XR24"),
                fail_alloc_at: None,
                fail_set_plane: false,
                next_fb_id: 100,
                allocated_fb_ids: Vec::new(),
                released_fb_ids: Vec::new(),
                set_plane_calls: Vec::new(),
            }
        }
    }

    impl DrmBackend for MockDrmBackend {
        fn get_crtc_index(&self, _drm_fd: i32, _crtc_id: u32) -> VlcResult<usize> {
            Ok(self.crtc_index)
        }

        fn get_crtc_primary_plane(
            &self,
            _drm_fd: i32,
            _crtc_index: usize,
        ) -> VlcResult<(u32, usize)> {
            Ok((self.plane_id, self.nfmt))
        }

        fn find_best_format(
            &self,
            _drm_fd: i32,
            _plane_id: u32,
            _nfmt: usize,
            _source_chroma: VlcFourcc,
        ) -> VlcResult<u32> {
            Ok(self.best_drm_fourcc)
        }

        fn alloc_dumb_fb(&mut self, _drm_fd: i32, fmt: &VideoFormat) -> VlcResult<DrmPicture> {
            let idx = self.allocated_fb_ids.len();
            if self.fail_alloc_at == Some(idx) {
                return Err(VlcError::NoMem);
            }
            let fb_id = self.next_fb_id;
            self.next_fb_id += 1;
            self.allocated_fb_ids.push(fb_id);
            Ok(DrmPicture::new(fb_id, fmt.clone(), Vec::new()))
        }

        fn release_dumb_fb(&mut self, _drm_fd: i32, pic: DrmPicture) {
            self.released_fb_ids.push(pic.fb_id);
        }

        fn set_plane(&mut self, _drm_fd: i32, sp: &DrmModeSetPlane) -> VlcResult<()> {
            if self.fail_set_plane {
                return Err(VlcError::Io("EBUSY".to_string()));
            }
            self.set_plane_calls.push(*sp);
            Ok(())
        }
    }

    fn sample_cfg() -> DrmDisplayConfig {
        DrmDisplayConfig {
            window: DrmWindow {
                window_type: VlcWindowType::Kms,
                crtc_id: 77,
                drm_fd: 5,
            },
            source: VideoFormat {
                chroma: VlcFourcc::from_bytes(*b"I420"),
                width: 1920,
                height: 1080,
                x_offset: 8,
                y_offset: 4,
                visible_width: 1900,
                visible_height: 1060,
                orientation: VideoOrientation::Rotated90,
            },
            place: VoutPlace {
                x: 10,
                y: 20,
                width: 1080,
                height: 1920,
            },
            kms_drm_chroma: None,
        }
    }

    #[test]
    fn open_prepare_display_wraparound_and_close() {
        let mut backend = MockDrmBackend::default();
        let cfg = sample_cfg();
        let (mut disp, fmt) = DrmDisplay::open(&mut backend, &cfg).expect("open succeeds");

        // Rotated90 swaps source axes and sets chroma from XR24 -> RV32
        assert_eq!(fmt.chroma, VlcFourcc::from_bytes(*b"RV32"));
        assert_eq!(fmt.visible_width, 1060);
        assert_eq!(fmt.visible_height, 1900);
        assert_eq!(fmt.x_offset, 4);
        assert_eq!(fmt.y_offset, 8);
        assert_eq!(backend.allocated_fb_ids, vec![100, 101, 102]);

        let src_pic = DrmPicture::new(999, fmt.clone(), vec![1, 2, 3, 4]);
        for expected_fb in [100, 101, 102, 100] {
            disp.prepare(&src_pic, None, VLC_TICK_0).unwrap();
            disp.display(&mut backend, None).unwrap();
            let last = backend.set_plane_calls.last().unwrap();
            assert_eq!(last.fb_id, expected_fb);
            assert_eq!(last.plane_id, 42);
            assert_eq!(last.crtc_id, 77);
            assert_eq!(last.src_x, 4 << 16);
            assert_eq!(last.src_y, 8 << 16);
            assert_eq!(last.src_w, 1060 << 16);
            assert_eq!(last.src_h, 1900 << 16);
        }

        disp.close(&mut backend);
        assert_eq!(backend.released_fb_ids, vec![100, 101, 102]);
    }

    #[test]
    fn partial_fb_alloc_failure_releases_previous_buffers() {
        let mut backend = MockDrmBackend {
            fail_alloc_at: Some(2),
            ..Default::default()
        };
        let cfg = sample_cfg();
        let err = DrmDisplay::open(&mut backend, &cfg).unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(backend.allocated_fb_ids, vec![100, 101]);
        // Released in reverse order (101, 100), matching `while (i > 0) picture_Release(--i)`
        assert_eq!(backend.released_fb_ids, vec![101, 100]);
    }

    #[test]
    fn non_kms_window_and_unknown_chroma_rejected() {
        let mut backend = MockDrmBackend::default();
        let mut cfg = sample_cfg();
        cfg.window.window_type = VlcWindowType::Other;
        assert!(matches!(
            DrmDisplay::open(&mut backend, &cfg),
            Err(VlcError::Generic(_))
        ));

        cfg.window.window_type = VlcWindowType::Kms;
        cfg.kms_drm_chroma = Some("ZZZZ".to_string());
        assert!(matches!(
            DrmDisplay::open(&mut backend, &cfg),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn set_plane_error_does_not_advance_front_buf() {
        let mut backend = MockDrmBackend::default();
        let cfg = sample_cfg();
        let (mut disp, _) = DrmDisplay::open(&mut backend, &cfg).unwrap();

        assert_eq!(disp.front_buf, 0);
        backend.fail_set_plane = true;
        assert!(disp.display(&mut backend, None).is_err());
        assert_eq!(disp.front_buf, 0);

        backend.fail_set_plane = false;
        disp.display(&mut backend, None).unwrap();
        assert_eq!(disp.front_buf, 1);
        disp.close(&mut backend);
    }

    #[test]
    fn parse_chroma_override_truncates_and_pads() {
        assert_eq!(parse_drm_chroma_override(None), 0);
        assert_eq!(
            parse_drm_chroma_override(Some("NV12")),
            u32::from_le_bytes(*b"NV12")
        );
        assert_eq!(
            parse_drm_chroma_override(Some("NV12EXTRA")),
            u32::from_le_bytes(*b"NV12")
        );
        assert_eq!(
            parse_drm_chroma_override(Some("AB")),
            u32::from_le_bytes([b'A', b'B', 0, 0])
        );
    }
}
