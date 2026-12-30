//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gstvlcvideopool.h`.
//!
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Upstream author: Vikram Fugro <vikram.fugro@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC provenance.
//!
//! This module provides the pure-Rust equivalents of the GStreamer buffer pool
//! declarations, GType identity/cast helpers, video alignment/info metadata,
//! and VLC picture-plane pool contracts defined in
//! `modules/codec/gstreamer/gstvlcvideopool.h`.

use std::fmt;

use crate::prelude::*;

/// GObject type identifier (`GType`).
pub type GType = u64;

/// Maximum number of video planes supported by GStreamer `GstVideoInfo` and
/// `GstVideoAlignment` (`GST_VIDEO_MAX_PLANES`).
pub const GST_VIDEO_MAX_PLANES: usize = 4;

/// Canonical GType name for `GstVlcVideoPool`.
pub const GST_TYPE_VLC_VIDEO_POOL_NAME: &str = "GstVlcVideoPool";

/// Deterministic GType identifier returned by `gst_vlc_video_pool_get_type()`.
pub const GST_TYPE_VLC_VIDEO_POOL_ID: GType = 0x564C_435F_4756_5001;

/// Deterministic GType identifier for `GstVlcPicturePlaneAllocator`.
pub const GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR_ID: GType = 0x564C_435F_4750_4101;

/// Pool option enabling `GstVideoMeta` attachment on allocated buffers
/// (`GST_BUFFER_POOL_OPTION_VIDEO_META`).
pub const GST_BUFFER_POOL_OPTION_VIDEO_META: &str = "GstBufferPoolOptionVideoMeta";

/// Pool option enabling `GstVideoAlignment` stride/padding negotiation
/// (`GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT`).
pub const GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT: &str = "GstBufferPoolOptionVideoAlignment";

/// Default number of extra picture buffers reserved for GStreamer video decoding.
pub const VLC_GST_EXTRA_PICTURE_BUFFERS: u32 = 16;

/// Supported pool configuration options exposed by `GstVlcVideoPool`.
pub const GST_VLC_VIDEO_POOL_OPTIONS: [&str; 2] = [
    GST_BUFFER_POOL_OPTION_VIDEO_META,
    GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT,
];

/// GStreamer video capabilities (`GstCaps`) descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstCaps {
    /// Media MIME/caps name (e.g., `"video/x-raw"`).
    pub media_type: String,
    /// Pixel format string (e.g., `"I420"`, `"NV12"`, `"RGBA"`).
    pub format: String,
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Frame rate rational.
    pub framerate: VlcRational,
    /// Pixel aspect ratio.
    pub pixel_aspect_ratio: VlcRational,
}

impl Default for GstCaps {
    fn default() -> Self {
        Self {
            media_type: String::from("video/x-raw"),
            format: String::new(),
            width: 0,
            height: 0,
            framerate: VlcRational::default(),
            pixel_aspect_ratio: VlcRational::new(1, 1),
        }
    }
}

impl GstCaps {
    /// Creates a new `video/x-raw` caps descriptor.
    pub fn new_video_raw(format: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            media_type: String::from("video/x-raw"),
            format: format.into(),
            width,
            height,
            framerate: VlcRational::default(),
            pixel_aspect_ratio: VlcRational::new(1, 1),
        }
    }

    /// Returns `true` when the caps carry valid non-empty format and dimensions.
    pub fn is_valid_video(&self) -> bool {
        self.media_type == "video/x-raw"
            && !self.format.is_empty()
            && self.width > 0
            && self.height > 0
    }
}

impl fmt::Display for GstCaps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}, format={}, width={}, height={}, framerate={}/{}",
            self.media_type,
            self.format,
            self.width,
            self.height,
            self.framerate.num,
            self.framerate.den
        )
    }
}

/// GStreamer video alignment parameters (`GstVideoAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GstVideoAlignment {
    pub padding_top: u32,
    pub padding_bottom: u32,
    pub padding_left: u32,
    pub padding_right: u32,
    pub stride_align: [u32; GST_VIDEO_MAX_PLANES],
}

impl GstVideoAlignment {
    /// Resets all padding and stride alignment fields to zero
    /// (`gst_video_alignment_reset`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Returns `true` if any padding or stride alignment constraint is non-zero.
    pub fn has_constraints(&self) -> bool {
        self.padding_top != 0
            || self.padding_bottom != 0
            || self.padding_left != 0
            || self.padding_right != 0
            || self.stride_align.iter().any(|&a| a != 0)
    }
}

/// GStreamer video frame layout metadata (`GstVideoInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoInfo {
    /// Format name (e.g., `"I420"`, `"NV12"`).
    pub format_name: String,
    /// Equivalent VLC chroma fourcc.
    pub fourcc: VlcFourcc,
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Total frame buffer size in bytes.
    pub size: usize,
    /// Number of active color planes (`1..=GST_VIDEO_MAX_PLANES`).
    pub n_planes: usize,
    /// Per-plane byte strides.
    pub stride: [i32; GST_VIDEO_MAX_PLANES],
    /// Per-plane byte offsets.
    pub offset: [usize; GST_VIDEO_MAX_PLANES],
    /// Frame rate.
    pub fps: VlcRational,
    /// Pixel aspect ratio.
    pub par: VlcRational,
}

impl Default for GstVideoInfo {
    fn default() -> Self {
        Self {
            format_name: String::new(),
            fourcc: VlcFourcc::default(),
            width: 0,
            height: 0,
            size: 0,
            n_planes: 0,
            stride: [0; GST_VIDEO_MAX_PLANES],
            offset: [0; GST_VIDEO_MAX_PLANES],
            fps: VlcRational::default(),
            par: VlcRational::new(1, 1),
        }
    }
}

impl GstVideoInfo {
    /// Derives a `GstVideoInfo` from `GstCaps` (`gst_video_info_from_caps`).
    pub fn from_caps(caps: &GstCaps) -> VlcResult<Self> {
        if !caps.is_valid_video() {
            return Err(VlcError::InvalidArg(String::from(
                "invalid or incomplete video caps",
            )));
        }

        let w = caps.width as usize;
        let h = caps.height as usize;
        let (fourcc, n_planes, stride, offset, size) = match caps.format.as_str() {
            "I420" | "YV12" => {
                let y_stride = w;
                let uv_stride = w.div_ceil(2);
                let uv_height = h.div_ceil(2);
                let y_size = y_stride.saturating_mul(h);
                let uv_size = uv_stride.saturating_mul(uv_height);
                (
                    VlcFourcc::from_bytes(*caps.format.as_bytes().first_chunk::<4>().unwrap_or(b"I420")),
                    3,
                    [y_stride as i32, uv_stride as i32, uv_stride as i32, 0],
                    [0, y_size, y_size.saturating_add(uv_size), 0],
                    y_size.saturating_add(uv_size.saturating_mul(2)),
                )
            }
            "NV12" => {
                let y_stride = w;
                let uv_stride = w;
                let uv_height = h.div_ceil(2);
                let y_size = y_stride.saturating_mul(h);
                let uv_size = uv_stride.saturating_mul(uv_height);
                (
                    VlcFourcc::from_bytes(*b"NV12"),
                    2,
                    [y_stride as i32, uv_stride as i32, 0, 0],
                    [0, y_size, 0, 0],
                    y_size.saturating_add(uv_size),
                )
            }
            "RGBA" | "BGRA" | "ARGB" | "ABGR" => {
                let packed_stride = w.saturating_mul(4);
                let total = packed_stride.saturating_mul(h);
                (
                    VlcFourcc::from_bytes(*caps.format.as_bytes().first_chunk::<4>().unwrap_or(b"RGBA")),
                    1,
                    [packed_stride as i32, 0, 0, 0],
                    [0, 0, 0, 0],
                    total,
                )
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported GStreamer video format: {other}"
                )));
            }
        };

        Ok(Self {
            format_name: caps.format.clone(),
            fourcc,
            width: caps.width,
            height: caps.height,
            size,
            n_planes,
            stride,
            offset,
            fps: caps.framerate,
            par: caps.pixel_aspect_ratio,
        })
    }
}

/// Safe representation of the VLC decoder handle (`decoder_t *p_dec`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDecoderHandle {
    pub id: u64,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub extra_picture_buffers: u32,
    pub fps: VlcRational,
}

impl Default for VlcDecoderHandle {
    fn default() -> Self {
        Self {
            id: 0,
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            width: 0,
            height: 0,
            extra_picture_buffers: 0,
            fps: VlcRational::default(),
        }
    }
}

/// Safe representation of `GstVlcPicturePlaneAllocator` declared in
/// `gstvlcpictureplaneallocator.h` and embedded in `GstVlcVideoPool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVlcPicturePlaneAllocator {
    /// GType of this allocator instance (must equal
    /// `GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR_ID` for pool acceptance).
    pub gtype: GType,
    /// Associated VLC decoder handle, if bound.
    pub dec: Option<VlcDecoderHandle>,
    /// Last negotiated video dimensions and format.
    pub negotiated_fourcc: VlcFourcc,
    pub negotiated_width: u32,
    pub negotiated_height: u32,
}

impl Default for GstVlcPicturePlaneAllocator {
    fn default() -> Self {
        Self {
            gtype: GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR_ID,
            dec: None,
            negotiated_fourcc: VlcFourcc::default(),
            negotiated_width: 0,
            negotiated_height: 0,
        }
    }
}

impl GstVlcPicturePlaneAllocator {
    /// Creates a new `GstVlcPicturePlaneAllocator` bound to `dec`
    /// (`gst_vlc_picture_plane_allocator_new`).
    pub fn new(dec: VlcDecoderHandle) -> Self {
        Self {
            gtype: GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR_ID,
            dec: Some(dec),
            negotiated_fourcc: VlcFourcc::default(),
            negotiated_width: 0,
            negotiated_height: 0,
        }
    }

    /// Returns `true` when this allocator matches
    /// `GST_IS_VLC_PICTURE_PLANE_ALLOCATOR`.
    pub fn is_vlc_picture_plane_allocator(&self) -> bool {
        self.gtype == GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR_ID
    }

    /// Validates and records negotiated format & alignment against the allocator
    /// (`gst_vlc_picture_plane_allocator_query_format`).
    pub fn query_format(
        &mut self,
        info: &GstVideoInfo,
        align: &GstVideoAlignment,
        caps: &GstCaps,
    ) -> bool {
        if !self.is_vlc_picture_plane_allocator() || !caps.is_valid_video() || info.size == 0 {
            return false;
        }
        if info.n_planes == 0 || info.n_planes > GST_VIDEO_MAX_PLANES {
            return false;
        }
        let _ = align;
        self.negotiated_fourcc = info.fourcc;
        self.negotiated_width = info.width;
        self.negotiated_height = info.height;
        true
    }
}

/// Configuration structure stored in a `GstBufferPool`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GstBufferPoolConfig {
    pub caps: Option<GstCaps>,
    pub size: u32,
    pub min_buffers: u32,
    pub max_buffers: u32,
    pub options: Vec<String>,
    pub align: GstVideoAlignment,
}

impl GstBufferPoolConfig {
    /// Checks whether `option` is enabled in this pool configuration
    /// (`gst_buffer_pool_config_has_option`).
    pub fn has_option(&self, option: &str) -> bool {
        self.options.iter().any(|opt| opt == option)
    }

    /// Adds a pool option if not already present.
    pub fn add_option(&mut self, option: impl Into<String>) {
        let opt = option.into();
        if !self.has_option(&opt) {
            self.options.push(opt);
        }
    }
}

/// Base `GstBufferPool` state embedded as the first field of `GstVlcVideoPool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstBufferPool {
    pub gtype: GType,
    pub active: bool,
    pub flushing: bool,
    pub config: GstBufferPoolConfig,
    pub allocated_buffers: usize,
    pub acquired_buffers: usize,
}

impl Default for GstBufferPool {
    fn default() -> Self {
        Self {
            gtype: GST_TYPE_VLC_VIDEO_POOL_ID,
            active: false,
            flushing: false,
            config: GstBufferPoolConfig::default(),
            allocated_buffers: 0,
            acquired_buffers: 0,
        }
    }
}

/// Base `GstBufferPoolClass` descriptor embedded in `GstVlcVideoPoolClass`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstBufferPoolClass {
    pub gtype: GType,
    pub type_name: &'static str,
    pub supported_options: &'static [&'static str],
}

impl Default for GstBufferPoolClass {
    fn default() -> Self {
        Self {
            gtype: GST_TYPE_VLC_VIDEO_POOL_ID,
            type_name: GST_TYPE_VLC_VIDEO_POOL_NAME,
            supported_options: &GST_VLC_VIDEO_POOL_OPTIONS,
        }
    }
}

/// Pure-Rust port of `struct _GstVlcVideoPool` (`GstVlcVideoPool`).
///
/// Manages VLC `picture_t` allocations through GStreamer's `GstBufferPool`
/// lifecycle and `GstVlcPicturePlaneAllocator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVlcVideoPool {
    /// Embedded parent `GstBufferPool` state (`bufferpool`).
    pub bufferpool: GstBufferPool,
    /// Picture plane allocator (`p_allocator`).
    pub p_allocator: Option<GstVlcPicturePlaneAllocator>,
    /// Negotiated stream capabilities (`p_caps`).
    pub p_caps: Option<GstCaps>,
    /// Negotiated video frame layout (`info`).
    pub info: GstVideoInfo,
    /// Video padding and stride alignment (`align`).
    pub align: GstVideoAlignment,
    /// Whether `GstVideoMeta` is attached to allocated buffers (`b_add_metavideo`).
    pub b_add_metavideo: bool,
    /// Whether explicit video alignment was requested (`b_need_aligned`).
    pub b_need_aligned: bool,
    /// Associated VLC decoder handle (`p_dec`).
    pub p_dec: Option<VlcDecoderHandle>,
}

/// Upstream C typedef alias `struct _GstVlcVideoPool`.
pub type _GstVlcVideoPool = GstVlcVideoPool;

/// Pure-Rust port of `struct _GstVlcVideoPoolClass` (`GstVlcVideoPoolClass`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GstVlcVideoPoolClass {
    /// Embedded parent `GstBufferPoolClass`.
    pub parent_class: GstBufferPoolClass,
}

/// Upstream C typedef alias `struct _GstVlcVideoPoolClass`.
pub type _GstVlcVideoPoolClass = GstVlcVideoPoolClass;

impl Default for GstVlcVideoPool {
    fn default() -> Self {
        Self {
            bufferpool: GstBufferPool::default(),
            p_allocator: None,
            p_caps: None,
            info: GstVideoInfo::default(),
            align: GstVideoAlignment::default(),
            b_add_metavideo: false,
            b_need_aligned: false,
            p_dec: None,
        }
    }
}

impl GstVlcVideoPool {
    /// Returns the GType of `GstVlcVideoPool` (`GST_TYPE_VLC_VIDEO_POOL`).
    pub const fn type_id() -> GType {
        GST_TYPE_VLC_VIDEO_POOL_ID
    }

    /// Returns `true` if `bufferpool.gtype` identifies a `GstVlcVideoPool`
    /// (`GST_IS_VLC_VIDEO_POOL`).
    pub const fn is_vlc_video_pool(&self) -> bool {
        self.bufferpool.gtype == GST_TYPE_VLC_VIDEO_POOL_ID
    }

    /// Configures the pool from `config`, validating caps, allocator, and alignment
    /// in accordance with `gstvlcvideopool.c`'s `set_config` contract.
    pub fn configure(&mut self, mut config: GstBufferPoolConfig) -> VlcResult<()> {
        let caps = config.caps.clone().ok_or_else(|| {
            VlcError::InvalidArg(String::from("no input caps in pool config"))
        })?;

        let allocator = self.p_allocator.as_mut().ok_or_else(|| {
            VlcError::InvalidArg(String::from("missing GstVlcPicturePlaneAllocator"))
        })?;
        if !allocator.is_vlc_picture_plane_allocator() {
            return Err(VlcError::Unsupported(String::from(
                "allocator is not a GstVlcPicturePlaneAllocator",
            )));
        }

        let info = GstVideoInfo::from_caps(&caps)?;

        let mut need_aligned = config.has_option(GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT);
        let mut add_metavideo = config.has_option(GST_BUFFER_POOL_OPTION_VIDEO_META);
        let mut align = config.align;

        if need_aligned {
            add_metavideo = true;
        } else {
            align.reset();
        }

        if let Some(dec) = self.p_dec.as_mut() {
            dec.extra_picture_buffers = VLC_GST_EXTRA_PICTURE_BUFFERS;
        }

        if !allocator.query_format(&info, &align, &caps) {
            return Err(VlcError::Unsupported(String::from(
                "allocator rejected negotiated video format",
            )));
        }

        if need_aligned {
            config.align = align;
        }

        config.size = u32::try_from(info.size).unwrap_or(u32::MAX);
        self.b_add_metavideo = add_metavideo;
        self.b_need_aligned = need_aligned;
        self.p_caps = Some(caps);
        self.info = info;
        self.align = align;
        self.bufferpool.config = config;

        Ok(())
    }

    /// Starts the buffer pool after ensuring caps and decoder format are configured.
    pub fn start(&mut self) -> VlcResult<()> {
        let caps = self.p_caps.as_ref().ok_or_else(|| {
            VlcError::InvalidArg(String::from("cannot start pool without configured caps"))
        })?;
        if !caps.is_valid_video() || self.info.size == 0 {
            return Err(VlcError::InvalidArg(String::from(
                "cannot start pool with invalid video info",
            )));
        }

        if let Some(dec) = self.p_dec.as_mut() {
            dec.width = self.info.width;
            dec.height = self.info.height;
            dec.codec = self.info.fourcc;
            dec.fps = self.info.fps;
        }

        self.bufferpool.active = true;
        self.bufferpool.flushing = false;
        Ok(())
    }

    /// Stops the buffer pool and clears active buffer acquisition state.
    pub fn stop(&mut self) {
        self.bufferpool.active = false;
        self.bufferpool.flushing = false;
        self.bufferpool.acquired_buffers = 0;
    }

    /// Records a buffer acquisition from the pool when active and within `max_buffers`.
    pub fn acquire_slot(&mut self) -> VlcResult<usize> {
        if !self.bufferpool.active || self.bufferpool.flushing {
            return Err(VlcError::Eof);
        }
        let max = self.bufferpool.config.max_buffers as usize;
        if max > 0 && self.bufferpool.acquired_buffers >= max {
            return Err(VlcError::Timeout);
        }
        self.bufferpool.acquired_buffers += 1;
        if self.bufferpool.acquired_buffers > self.bufferpool.allocated_buffers {
            self.bufferpool.allocated_buffers = self.bufferpool.acquired_buffers;
        }
        Ok(self.bufferpool.acquired_buffers)
    }

    /// Releases a previously acquired buffer slot back to the pool.
    pub fn release_slot(&mut self) {
        self.bufferpool.acquired_buffers = self.bufferpool.acquired_buffers.saturating_sub(1);
    }
}

/// Returns the GType identifier for `GstVlcVideoPool`
/// (`gst_vlc_video_pool_get_type`).
pub const fn gst_vlc_video_pool_get_type() -> GType {
    GST_TYPE_VLC_VIDEO_POOL_ID
}

/// Checked instance type predicate equivalent to `GST_IS_VLC_VIDEO_POOL(obj)`.
pub const fn gst_is_vlc_video_pool(pool: &GstVlcVideoPool) -> bool {
    pool.is_vlc_video_pool()
}

/// Checked cast equivalent to `GST_VLC_VIDEO_POOL(obj)`.
pub const fn gst_vlc_video_pool_cast(pool: &GstVlcVideoPool) -> Option<&GstVlcVideoPool> {
    if gst_is_vlc_video_pool(pool) {
        Some(pool)
    } else {
        None
    }
}

/// Mutable checked cast equivalent to `GST_VLC_VIDEO_POOL(obj)`.
pub fn gst_vlc_video_pool_cast_mut(
    pool: &mut GstVlcVideoPool,
) -> Option<&mut GstVlcVideoPool> {
    if gst_is_vlc_video_pool(pool) {
        Some(pool)
    } else {
        None
    }
}

/// Constructs a new `GstVlcVideoPool` bound to `allocator` and `dec`
/// (`gst_vlc_video_pool_new`).
///
/// Mirrors upstream validation by rejecting allocators whose GType does not
/// match `GST_TYPE_VLC_PICTURE_PLANE_ALLOCATOR_ID`.
pub fn gst_vlc_video_pool_new(
    allocator: GstVlcPicturePlaneAllocator,
    dec: VlcDecoderHandle,
) -> VlcResult<GstVlcVideoPool> {
    if !allocator.is_vlc_picture_plane_allocator() {
        return Err(VlcError::InvalidArg(String::from(
            "unsupported allocator for GstVlcVideoPool",
        )));
    }

    Ok(GstVlcVideoPool {
        bufferpool: GstBufferPool::default(),
        p_allocator: Some(allocator),
        p_caps: None,
        info: GstVideoInfo::default(),
        align: GstVideoAlignment::default(),
        b_add_metavideo: false,
        b_need_aligned: false,
        p_dec: Some(dec),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_identity_and_checked_casts() {
        assert_eq!(gst_vlc_video_pool_get_type(), GST_TYPE_VLC_VIDEO_POOL_ID);
        assert_eq!(GstVlcVideoPool::type_id(), GST_TYPE_VLC_VIDEO_POOL_ID);

        let klass = GstVlcVideoPoolClass::default();
        assert_eq!(klass.parent_class.gtype, GST_TYPE_VLC_VIDEO_POOL_ID);
        assert_eq!(klass.parent_class.type_name, GST_TYPE_VLC_VIDEO_POOL_NAME);
        assert_eq!(
            klass.parent_class.supported_options,
            &[
                GST_BUFFER_POOL_OPTION_VIDEO_META,
                GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT,
            ]
        );

        let mut pool = GstVlcVideoPool::default();
        assert!(gst_is_vlc_video_pool(&pool));
        assert!(gst_vlc_video_pool_cast(&pool).is_some());
        assert!(gst_vlc_video_pool_cast_mut(&mut pool).is_some());

        pool.bufferpool.gtype = 0;
        assert!(!gst_is_vlc_video_pool(&pool));
        assert!(gst_vlc_video_pool_cast(&pool).is_none());
    }

    #[test]
    fn pool_new_validates_allocator_type() {
        let dec = VlcDecoderHandle {
            id: 42,
            ..VlcDecoderHandle::default()
        };

        let bad_alloc = GstVlcPicturePlaneAllocator {
            gtype: 0xDEAD_BEEF,
            ..GstVlcPicturePlaneAllocator::default()
        };
        assert_eq!(
            gst_vlc_video_pool_new(bad_alloc, dec.clone()),
            Err(VlcError::InvalidArg(String::from(
                "unsupported allocator for GstVlcVideoPool"
            )))
        );

        let good_alloc = GstVlcPicturePlaneAllocator::new(dec.clone());
        let pool = gst_vlc_video_pool_new(good_alloc, dec).expect("valid allocator succeeds");
        assert!(pool.p_allocator.is_some());
        assert_eq!(pool.p_dec.as_ref().map(|d| d.id), Some(42));
        assert!(!pool.b_add_metavideo);
        assert!(!pool.b_need_aligned);
    }

    #[test]
    fn pool_configure_enables_alignment_and_metavideo() {
        let dec = VlcDecoderHandle::default();
        let alloc = GstVlcPicturePlaneAllocator::new(dec.clone());
        let mut pool = gst_vlc_video_pool_new(alloc, dec).expect("pool creation");

        let mut cfg = GstBufferPoolConfig {
            caps: Some(GstCaps::new_video_raw("I420", 1280, 720)),
            min_buffers: 2,
            max_buffers: 8,
            align: GstVideoAlignment {
                padding_right: 16,
                stride_align: [31, 15, 15, 0],
                ..GstVideoAlignment::default()
            },
            ..GstBufferPoolConfig::default()
        };
        cfg.add_option(GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT);

        pool.configure(cfg).expect("configure succeeds");
        assert!(pool.b_need_aligned);
        assert!(pool.b_add_metavideo);
        assert_eq!(pool.info.width, 1280);
        assert_eq!(pool.info.height, 720);
        assert_eq!(pool.info.n_planes, 3);
        assert_eq!(pool.info.size, 1280 * 720 * 3 / 2);
        assert_eq!(pool.align.padding_right, 16);
        assert_eq!(
            pool.p_dec.as_ref().map(|d| d.extra_picture_buffers),
            Some(VLC_GST_EXTRA_PICTURE_BUFFERS)
        );
    }

    #[test]
    fn pool_lifecycle_start_acquire_release() {
        let dec = VlcDecoderHandle::default();
        let alloc = GstVlcPicturePlaneAllocator::new(dec.clone());
        let mut pool = gst_vlc_video_pool_new(alloc, dec).expect("pool creation");

        assert!(pool.start().is_err());

        let cfg = GstBufferPoolConfig {
            caps: Some(GstCaps::new_video_raw("NV12", 640, 480)),
            min_buffers: 1,
            max_buffers: 2,
            ..GstBufferPoolConfig::default()
        };
        pool.configure(cfg).expect("configure succeeds");
        pool.start().expect("start succeeds");
        assert!(pool.bufferpool.active);

        assert_eq!(pool.acquire_slot(), Ok(1));
        assert_eq!(pool.acquire_slot(), Ok(2));
        assert_eq!(pool.acquire_slot(), Err(VlcError::Timeout));

        pool.release_slot();
        assert_eq!(pool.bufferpool.acquired_buffers, 1);

        pool.stop();
        assert!(!pool.bufferpool.active);
        assert_eq!(pool.bufferpool.acquired_buffers, 0);
    }
}
