//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gst_mem.h`.
//!
//! GStreamer Memory picture context for VLC (`struct gst_mem_pic_context`),
//! binding VLC's `picture_context_t` handle to shared GStreamer buffer
//! (`GstBuffer`) and video layout (`GstVideoInfo`) metadata.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/gstreamer/gst_mem.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN (Author: Yann Lochet)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of planes supported by `GstVideoInfo` (`GST_VIDEO_MAX_PLANES`).
pub const GST_VIDEO_MAX_PLANES: usize = 4;

/// Maximum number of components supported by `GstVideoInfo` (`GST_VIDEO_MAX_COMPONENTS`).
pub const GST_VIDEO_MAX_COMPONENTS: usize = 4;

/// Pure-Rust representation of VLC's `picture_context_t` base descriptor.
///
/// In upstream VLC (`include/vlc_picture.h`), `picture_context_t` carries
/// reference-counted video-context ownership and copy/destroy hooks. In safe
/// Rust, shared ownership is handled via `Arc` and `Clone`, while `vctx_id`
/// and `flags` preserve the lightweight context metadata.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureContext {
    /// Optional identifier of the associated `vlc_video_context`.
    pub vctx_id: Option<u64>,
    /// Context-specific flags.
    pub flags: u32,
}

impl PictureContext {
    /// Creates a new `PictureContext` with an optional video-context ID.
    pub const fn new(vctx_id: Option<u64>, flags: u32) -> Self {
        Self { vctx_id, flags }
    }

    /// Duplicates this picture context (`picture_context_t::copy` equivalent).
    pub fn copy(&self) -> Self {
        self.clone()
    }
}

/// Pure-Rust representation of a GStreamer `GstBuffer`.
///
/// Holds owned frame bytes together with VLC-compatible presentation/decoding
/// timestamps (`pts`, `dts`, `duration`), stream byte offsets, and flags.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstBuffer {
    /// Raw buffer payload bytes.
    pub data: Vec<u8>,
    /// Presentation timestamp (`GST_BUFFER_PTS`).
    pub pts: VlcTick,
    /// Decoding timestamp (`GST_BUFFER_DTS`).
    pub dts: VlcTick,
    /// Frame duration (`GST_BUFFER_DURATION`).
    pub duration: VlcTick,
    /// Start byte offset in stream (`GST_BUFFER_OFFSET`).
    pub offset: u64,
    /// End byte offset in stream (`GST_BUFFER_OFFSET_END`).
    pub offset_end: u64,
    /// Buffer flags (`GstBufferFlags`).
    pub flags: u32,
}

impl Default for GstBuffer {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            duration: VLC_TICK_INVALID,
            offset: u64::MAX,
            offset_end: u64::MAX,
            flags: 0,
        }
    }
}

impl GstBuffer {
    /// Creates a new `GstBuffer` wrapping `data` with unset timestamps/offsets.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }

    /// Creates a zero-initialized `GstBuffer` of `size` bytes.
    pub fn with_size(size: usize) -> Self {
        Self::new(vec![0u8; size])
    }

    /// Attaches presentation timestamp, decoding timestamp, and duration.
    pub fn with_timestamps(mut self, pts: VlcTick, dts: VlcTick, duration: VlcTick) -> Self {
        self.pts = pts;
        self.dts = dts;
        self.duration = duration;
        self
    }

    /// Returns the payload length in bytes (`gst_buffer_get_size`).
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the buffer has zero bytes.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns an immutable slice of the buffer payload.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Returns a mutable slice of the buffer payload.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.data
    }
}

/// Pure-Rust representation of GStreamer `GstVideoInfo`.
///
/// Describes pixel format, frame dimensions, frame rate, pixel aspect ratio,
/// total byte size, and per-plane byte offsets and strides.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstVideoInfo {
    /// Pixel format / chroma FourCC (`GST_VIDEO_INFO_FORMAT`).
    pub format: VlcFourcc,
    /// Frame width in pixels (`GST_VIDEO_INFO_WIDTH`).
    pub width: u32,
    /// Frame height in pixels (`GST_VIDEO_INFO_HEIGHT`).
    pub height: u32,
    /// Frame rate (`GST_VIDEO_INFO_FPS_N` / `GST_VIDEO_INFO_FPS_D`).
    pub fps: VlcRational,
    /// Pixel aspect ratio (`GST_VIDEO_INFO_PAR_N` / `GST_VIDEO_INFO_PAR_D`).
    pub par: VlcRational,
    /// Number of active video planes (`GST_VIDEO_INFO_N_PLANES`, `0..=4`).
    pub n_planes: usize,
    /// Byte offsets into `GstBuffer` for each plane (`GST_VIDEO_INFO_PLANE_OFFSET`).
    pub offset: [usize; GST_VIDEO_MAX_PLANES],
    /// Row strides in bytes for each plane (`GST_VIDEO_INFO_PLANE_STRIDE`).
    pub stride: [usize; GST_VIDEO_MAX_PLANES],
    /// Total frame size in bytes (`GST_VIDEO_INFO_SIZE`).
    pub size: usize,
    /// Multiview/stream view count (`GST_VIDEO_INFO_VIEWS`).
    pub views: u32,
}

impl Default for GstVideoInfo {
    fn default() -> Self {
        Self {
            format: VlcFourcc::default(),
            width: 0,
            height: 0,
            fps: VlcRational::default(),
            par: VlcRational::new(1, 1),
            n_planes: 0,
            offset: [0; GST_VIDEO_MAX_PLANES],
            stride: [0; GST_VIDEO_MAX_PLANES],
            size: 0,
            views: 1,
        }
    }
}

impl GstVideoInfo {
    /// Constructs a `GstVideoInfo` from explicit dimensions and planar layout.
    pub fn new(
        format: VlcFourcc,
        width: u32,
        height: u32,
        n_planes: usize,
        offset: [usize; GST_VIDEO_MAX_PLANES],
        stride: [usize; GST_VIDEO_MAX_PLANES],
        size: usize,
    ) -> VlcResult<Self> {
        let info = Self {
            format,
            width,
            height,
            n_planes,
            offset,
            stride,
            size,
            ..Self::default()
        };
        info.validate()?;
        Ok(info)
    }

    /// Validates plane count, dimensions, and plane offset/stride bounds.
    pub fn validate(&self) -> VlcResult<()> {
        if self.n_planes > GST_VIDEO_MAX_PLANES {
            return Err(VlcError::InvalidArg(format!(
                "n_planes {} exceeds GST_VIDEO_MAX_PLANES ({})",
                self.n_planes, GST_VIDEO_MAX_PLANES
            )));
        }
        if self.width == 0 || self.height == 0 {
            return Err(VlcError::InvalidArg(
                "video width and height must be non-zero".to_string(),
            ));
        }
        for plane in 0..self.n_planes {
            if self.offset[plane] > self.size {
                return Err(VlcError::InvalidArg(format!(
                    "plane {plane} offset {} exceeds frame size {}",
                    self.offset[plane], self.size
                )));
            }
            if self.stride[plane] == 0 {
                return Err(VlcError::InvalidArg(format!(
                    "plane {plane} stride must be non-zero"
                )));
            }
        }
        Ok(())
    }

    /// Returns the byte offset of `plane`, if `plane < n_planes`.
    pub fn plane_offset(&self, plane: usize) -> VlcResult<usize> {
        if plane >= self.n_planes || plane >= GST_VIDEO_MAX_PLANES {
            return Err(VlcError::InvalidArg(format!(
                "plane index {plane} out of range (n_planes = {})",
                self.n_planes
            )));
        }
        Ok(self.offset[plane])
    }

    /// Returns the row stride in bytes of `plane`, if `plane < n_planes`.
    pub fn plane_stride(&self, plane: usize) -> VlcResult<usize> {
        if plane >= self.n_planes || plane >= GST_VIDEO_MAX_PLANES {
            return Err(VlcError::InvalidArg(format!(
                "plane index {plane} out of range (n_planes = {})",
                self.n_planes
            )));
        }
        Ok(self.stride[plane])
    }
}

/// Pure-Rust equivalent of C `struct gst_mem_pic_context` from
/// `modules/codec/gstreamer/gst_mem.h`.
///
/// ```c
/// struct gst_mem_pic_context
/// {
///     picture_context_t s;
///     GstBuffer *p_buf;
///     GstVideoInfo *p_vinfo;
/// };
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GstMemPicContext {
    /// Base VLC picture context (`s`).
    pub s: PictureContext,
    /// Shared reference to the backing GStreamer buffer (`p_buf`).
    pub p_buf: Option<Arc<GstBuffer>>,
    /// Shared reference to the GStreamer video layout info (`p_vinfo`).
    pub p_vinfo: Option<Arc<GstVideoInfo>>,
}

impl GstMemPicContext {
    /// Creates a `GstMemPicContext` directly from its constituent fields.
    pub fn new(
        s: PictureContext,
        p_buf: Option<Arc<GstBuffer>>,
        p_vinfo: Option<Arc<GstVideoInfo>>,
    ) -> Self {
        Self { s, p_buf, p_vinfo }
    }

    /// Creates a validated `GstMemPicContext` ensuring `p_vinfo` is valid and
    /// `p_buf` is large enough to cover `p_vinfo.size`.
    pub fn from_buffer_and_info(
        s: PictureContext,
        p_buf: Arc<GstBuffer>,
        p_vinfo: Arc<GstVideoInfo>,
    ) -> VlcResult<Self> {
        p_vinfo.validate()?;
        if p_buf.size() < p_vinfo.size {
            return Err(VlcError::InvalidArg(format!(
                "GstBuffer size {} is smaller than GstVideoInfo size {}",
                p_buf.size(),
                p_vinfo.size
            )));
        }
        Ok(Self {
            s,
            p_buf: Some(p_buf),
            p_vinfo: Some(p_vinfo),
        })
    }

    /// Clones the picture context, sharing `p_buf` and `p_vinfo` via `Arc`
    /// (analogous to `gst_buffer_ref` + `picture_context_t::copy`).
    pub fn copy(&self) -> Self {
        Self {
            s: self.s.copy(),
            p_buf: self.p_buf.clone(),
            p_vinfo: self.p_vinfo.clone(),
        }
    }

    /// Returns a reference to the backing `GstBuffer`, if present.
    pub fn buffer(&self) -> Option<&GstBuffer> {
        self.p_buf.as_deref()
    }

    /// Returns a reference to the associated `GstVideoInfo`, if present.
    pub fn video_info(&self) -> Option<&GstVideoInfo> {
        self.p_vinfo.as_deref()
    }

    /// Returns `true` when both `p_buf` and `p_vinfo` are attached and the
    /// buffer covers `p_vinfo.size`.
    pub fn has_valid_buffer(&self) -> bool {
        match (&self.p_buf, &self.p_vinfo) {
            (Some(buf), Some(vinfo)) => vinfo.validate().is_ok() && buf.size() >= vinfo.size,
            _ => false,
        }
    }

    /// Returns the byte slice covering `plane` from the start of that plane up
    /// to the next plane's offset (or `vinfo.size` for the last plane).
    pub fn plane_slice(&self, plane: usize) -> VlcResult<&[u8]> {
        let buf = self
            .p_buf
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("missing GstBuffer in GstMemPicContext".into()))?;
        let vinfo = self.p_vinfo.as_deref().ok_or_else(|| {
            VlcError::InvalidArg("missing GstVideoInfo in GstMemPicContext".into())
        })?;
        vinfo.validate()?;

        let start = vinfo.plane_offset(plane)?;
        let end = if plane + 1 < vinfo.n_planes {
            vinfo.offset[plane + 1]
        } else {
            vinfo.size
        };

        if end < start || end > buf.size() {
            return Err(VlcError::InvalidArg(format!(
                "invalid plane {plane} range {start}..{end} for buffer size {}",
                buf.size()
            )));
        }
        Ok(&buf.as_slice()[start..end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_i420_info(width: u32, height: u32) -> GstVideoInfo {
        let w = width as usize;
        let h = height as usize;
        let y_size = w * h;
        let uv_stride = w / 2;
        let uv_size = uv_stride * (h / 2);
        GstVideoInfo::new(
            VlcFourcc::from_bytes(*b"I420"),
            width,
            height,
            3,
            [0, y_size, y_size + uv_size, 0],
            [w, uv_stride, uv_stride, 0],
            y_size + 2 * uv_size,
        )
        .expect("valid I420 video info")
    }

    #[test]
    fn construct_and_slice_planes() {
        let vinfo = Arc::new(sample_i420_info(4, 4));
        // 4x4 I420: Y=16 bytes, U=4 bytes, V=4 bytes -> total 24 bytes
        assert_eq!(vinfo.size, 24);

        let mut raw = vec![0x10u8; 16];
        raw.extend(vec![0x80u8; 4]);
        raw.extend(vec![0x90u8; 4]);

        let buf = Arc::new(
            GstBuffer::new(raw).with_timestamps(
                vlc_tick_from_ms(33),
                vlc_tick_from_ms(33),
                vlc_tick_from_ms(33),
            ),
        );
        let ctx = GstMemPicContext::from_buffer_and_info(
            PictureContext::new(Some(42), 1),
            buf,
            vinfo,
        )
        .expect("valid gst_mem_pic_context");

        assert!(ctx.has_valid_buffer());
        assert_eq!(ctx.s.vctx_id, Some(42));
        assert_eq!(ctx.plane_slice(0).unwrap(), &[0x10u8; 16]);
        assert_eq!(ctx.plane_slice(1).unwrap(), &[0x80u8; 4]);
        assert_eq!(ctx.plane_slice(2).unwrap(), &[0x90u8; 4]);
        assert!(ctx.plane_slice(3).is_err());
    }

    #[test]
    fn copy_shares_arc_buffer_and_vinfo() {
        let vinfo = Arc::new(sample_i420_info(2, 2));
        let buf = Arc::new(GstBuffer::with_size(vinfo.size));
        let ctx = GstMemPicContext::from_buffer_and_info(
            PictureContext::default(),
            Arc::clone(&buf),
            Arc::clone(&vinfo),
        )
        .unwrap();

        let cloned = ctx.copy();
        assert_eq!(cloned, ctx);
        assert_eq!(Arc::strong_count(ctx.p_buf.as_ref().unwrap()), 3);
        assert_eq!(Arc::strong_count(ctx.p_vinfo.as_ref().unwrap()), 3);
    }

    #[test]
    fn rejects_undersized_buffer_and_invalid_video_info() {
        let vinfo = Arc::new(sample_i420_info(4, 4));
        let short_buf = Arc::new(GstBuffer::with_size(8));
        assert!(GstMemPicContext::from_buffer_and_info(
            PictureContext::default(),
            short_buf,
            vinfo,
        )
        .is_err());

        let zero_dim = GstVideoInfo::new(
            VlcFourcc::from_bytes(*b"NV12"),
            0,
            4,
            2,
            [0, 0, 0, 0],
            [4, 4, 0, 0],
            16,
        );
        assert!(zero_dim.is_err());

        let bad_planes = GstVideoInfo::new(
            VlcFourcc::from_bytes(*b"NV12"),
            4,
            4,
            GST_VIDEO_MAX_PLANES + 1,
            [0; 4],
            [4, 4, 0, 0],
            24,
        );
        assert!(bad_planes.is_err());
    }
}
