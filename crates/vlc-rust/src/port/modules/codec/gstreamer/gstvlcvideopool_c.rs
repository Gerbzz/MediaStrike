//! Port of `videolan/vlc` `modules/codec/gstreamer/gstvlcvideopool.c`
//! (and its companion header `modules/codec/gstreamer/gstvlcvideopool.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/gstreamer/gstvlcvideopool.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Author: Vikram Fugro <vikram.fugro@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Pure-Rust implementation of `GstVlcVideoPool`, managing VLC video picture
//! buffers via a GStreamer-style buffer pool lifecycle (`get_options`,
//! `set_config`, `start`, `alloc_buffer`, `acquire_buffer`, `release_buffer`,
//! `free_buffer`, and `finalize`).

use crate::prelude::*;

/// GStreamer buffer pool option enabling `GstVideoMeta` attachment on allocated buffers.
pub const GST_BUFFER_POOL_OPTION_VIDEO_META: &str = "GstBufferPoolOptionVideoMeta";

/// GStreamer buffer pool option enabling `GstVideoAlignment` negotiation.
pub const GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT: &str = "GstBufferPoolOptionVideoAlignment";

/// Supported pool options returned by `GstVlcVideoPool::get_options`.
pub const GST_VLC_VIDEO_POOL_OPTIONS: &[&str] = &[
    GST_BUFFER_POOL_OPTION_VIDEO_META,
    GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT,
];

/// Number of extra picture buffers requested from the VLC decoder (`i_extra_picture_buffers = 16`).
pub const GST_VLC_EXTRA_PICTURE_BUFFERS: usize = 16;

/// Default video frame flag (`GST_VIDEO_FRAME_FLAG_NONE`).
pub const GST_VIDEO_FRAME_FLAG_NONE: u32 = 0;

/// Maximum number of video planes supported in `GstVideoInfo` / `GstVideoAlignment`.
pub const GST_VIDEO_MAX_PLANES: usize = 4;

/// Canonical allocator type identifier matching `GST_IS_VLC_PICTURE_PLANE_ALLOCATOR`.
pub const GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME: &str = "GstVlcPicturePlaneAllocator";

/// GStreamer-style flow return status (`GstFlowReturn`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GstFlowReturn {
    Ok,
    Eos,
    Flushing,
    Error,
    NotNegotiated,
}

/// Video plane padding and stride alignment (`GstVideoAlignment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GstVideoAlignment {
    pub padding_top: u32,
    pub padding_bottom: u32,
    pub padding_left: u32,
    pub padding_right: u32,
    pub stride_align: [u32; GST_VIDEO_MAX_PLANES],
}

impl GstVideoAlignment {
    /// Resets all padding and stride alignment values to zero (`gst_video_alignment_reset`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Negotiated video frame layout metadata (`GstVideoInfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GstVideoInfo {
    pub format: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub size: usize,
    pub n_planes: usize,
    pub offset: [usize; GST_VIDEO_MAX_PLANES],
    pub stride: [i32; GST_VIDEO_MAX_PLANES],
}

/// Stream capabilities descriptor (`GstCaps`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstCaps {
    pub media_type: String,
    pub format: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub n_planes: usize,
    pub offset: [usize; GST_VIDEO_MAX_PLANES],
    pub stride: [i32; GST_VIDEO_MAX_PLANES],
    pub size: usize,
}

impl GstCaps {
    /// Creates a raw video `GstCaps` descriptor with default tight packing for planar or packed formats.
    pub fn new_video(format: VlcFourcc, width: u32, height: u32, n_planes: usize) -> Self {
        let clamped_planes = n_planes.min(GST_VIDEO_MAX_PLANES);
        let mut offset = [0usize; GST_VIDEO_MAX_PLANES];
        let mut stride = [0i32; GST_VIDEO_MAX_PLANES];
        let mut total = 0usize;

        for plane in 0..clamped_planes {
            offset[plane] = total;
            let plane_stride = if plane == 0 {
                width as i32
            } else {
                (width.div_ceil(2)) as i32
            };
            let plane_rows = if plane == 0 {
                height as usize
            } else {
                height.div_ceil(2) as usize
            };
            stride[plane] = plane_stride;
            total = total.saturating_add((plane_stride.max(0) as usize).saturating_mul(plane_rows));
        }

        Self {
            media_type: "video/x-raw".to_string(),
            format,
            width,
            height,
            n_planes: clamped_planes,
            offset,
            stride,
            size: total,
        }
    }

    /// Formats caps as a human-readable diagnostic string (`gst_caps_to_string`).
    pub fn to_caps_string(&self) -> String {
        format!(
            "{}, format={}, width={}, height={}, planes={}",
            self.media_type, self.format, self.width, self.height, self.n_planes
        )
    }

    /// Parses `GstVideoInfo` from these caps (`gst_video_info_from_caps`).
    pub fn to_video_info(&self) -> VlcResult<GstVideoInfo> {
        if self.media_type.is_empty()
            || self.width == 0
            || self.height == 0
            || self.n_planes == 0
            || self.n_planes > GST_VIDEO_MAX_PLANES
            || self.size == 0
        {
            return Err(VlcError::InvalidArg("invalid video caps".to_string()));
        }

        Ok(GstVideoInfo {
            format: self.format,
            width: self.width,
            height: self.height,
            size: self.size,
            n_planes: self.n_planes,
            offset: self.offset,
            stride: self.stride,
        })
    }
}

/// Video buffer metadata attached via `gst_buffer_add_video_meta_full` (`GstVideoMeta`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstVideoMeta {
    pub flags: u32,
    pub format: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub n_planes: usize,
    pub offset: [usize; GST_VIDEO_MAX_PLANES],
    pub stride: [i32; GST_VIDEO_MAX_PLANES],
}

/// Managed video buffer (`GstBuffer`) backed by VLC picture plane storage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstBuffer {
    pub id: u64,
    pub planes: Vec<Vec<u8>>,
    pub video_meta: Option<GstVideoMeta>,
    pub held: bool,
}

impl GstBuffer {
    /// Allocates an empty buffer wrapper (`gst_buffer_new`).
    pub fn new(id: u64) -> Self {
        Self {
            id,
            planes: Vec::new(),
            video_meta: None,
            held: false,
        }
    }

    /// Attaches full video plane metadata (`gst_buffer_add_video_meta_full`).
    #[allow(clippy::too_many_arguments)]
    pub fn add_video_meta_full(
        &mut self,
        flags: u32,
        format: VlcFourcc,
        width: u32,
        height: u32,
        n_planes: usize,
        offset: [usize; GST_VIDEO_MAX_PLANES],
        stride: [i32; GST_VIDEO_MAX_PLANES],
    ) {
        self.video_meta = Some(GstVideoMeta {
            flags,
            format,
            width,
            height,
            n_planes,
            offset,
            stride,
        });
    }
}

/// Buffer allocation parameters (`GstAllocationParams`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct GstAllocationParams {
    pub flags: u32,
    pub align: usize,
    pub prefix: usize,
    pub padding: usize,
}

/// Buffer acquisition parameters (`GstBufferPoolAcquireParams`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct GstBufferPoolAcquireParams {
    pub format: VlcFourcc,
    pub start: u64,
    pub stop: u64,
    pub flags: u32,
}

/// Pool configuration structure (`GstStructure` for `GstBufferPool`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstBufferPoolConfig {
    pub caps: Option<GstCaps>,
    pub size: usize,
    pub min_buffers: u32,
    pub max_buffers: u32,
    pub allocator_name: Option<String>,
    pub allocation_params: GstAllocationParams,
    pub options: Vec<String>,
    pub alignment: GstVideoAlignment,
    pub valid: bool,
}

impl Default for GstBufferPoolConfig {
    fn default() -> Self {
        Self {
            caps: None,
            size: 0,
            min_buffers: 0,
            max_buffers: 0,
            allocator_name: None,
            allocation_params: GstAllocationParams::default(),
            options: Vec::new(),
            alignment: GstVideoAlignment::default(),
            valid: true,
        }
    }
}

impl GstBufferPoolConfig {
    /// Creates a valid pool configuration with the given caps and buffer bounds.
    pub fn new(caps: GstCaps, size: usize, min_buffers: u32, max_buffers: u32) -> Self {
        Self {
            caps: Some(caps),
            size,
            min_buffers,
            max_buffers,
            allocator_name: Some(GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME.to_string()),
            allocation_params: GstAllocationParams::default(),
            options: Vec::new(),
            alignment: GstVideoAlignment::default(),
            valid: true,
        }
    }

    /// Reads core pool parameters (`gst_buffer_pool_config_get_params`).
    pub fn get_params(&self) -> Option<(Option<&GstCaps>, usize, u32, u32)> {
        if !self.valid {
            return None;
        }
        Some((self.caps.as_ref(), self.size, self.min_buffers, self.max_buffers))
    }

    /// Updates core pool parameters (`gst_buffer_pool_config_set_params`).
    pub fn set_params(&mut self, caps: GstCaps, size: usize, min_buffers: u32, max_buffers: u32) {
        self.caps = Some(caps);
        self.size = size;
        self.min_buffers = min_buffers;
        self.max_buffers = max_buffers;
        self.valid = true;
    }

    /// Checks whether a pool option is enabled (`gst_buffer_pool_config_has_option`).
    pub fn has_option(&self, option: &str) -> bool {
        self.options.iter().any(|opt| opt == option)
    }

    /// Adds a pool option if not already present (`gst_buffer_pool_config_add_option`).
    pub fn add_option(&mut self, option: impl Into<String>) {
        let opt = option.into();
        if !self.has_option(&opt) {
            self.options.push(opt);
        }
    }

    /// Reads allocator name and params (`gst_buffer_pool_config_get_allocator`).
    pub fn get_allocator(&self) -> (Option<&str>, &GstAllocationParams) {
        (self.allocator_name.as_deref(), &self.allocation_params)
    }

    /// Reads the configured video alignment (`gst_buffer_pool_config_get_video_alignment`).
    pub fn get_video_alignment(&self) -> GstVideoAlignment {
        self.alignment
    }

    /// Stores the negotiated video alignment (`gst_buffer_pool_config_set_video_alignment`).
    pub fn set_video_alignment(&mut self, align: GstVideoAlignment) {
        self.alignment = align;
    }
}

/// Minimal VLC decoder state surfaced to `GstVlcVideoPool` (`decoder_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcDecoderState {
    pub i_extra_picture_buffers: usize,
    pub vout_format: Option<GstVideoInfo>,
    pub vout_align: Option<GstVideoAlignment>,
    pub logs: Vec<String>,
}

impl VlcDecoderState {
    /// Creates a new decoder state record.
    pub fn new() -> Self {
        Self::default()
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("DBG: {}", msg.into()));
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("ERR: {}", msg.into()));
    }
}

/// Contract matching `gstvlcpictureplaneallocator.h` functions invoked by `gstvlcvideopool.c`.
pub trait PicturePlaneAllocator {
    /// Type check matching `GST_IS_VLC_PICTURE_PLANE_ALLOCATOR`.
    fn is_vlc_picture_plane_allocator(&self) -> bool;

    /// Queries and optionally updates video info and alignment (`gst_vlc_picture_plane_allocator_query_format`).
    fn query_format(
        &mut self,
        info: &mut GstVideoInfo,
        align: &mut GstVideoAlignment,
        caps: &GstCaps,
    ) -> bool;

    /// Allocates picture planes into `buffer` (`gst_vlc_picture_plane_allocator_alloc`).
    fn alloc(&mut self, buffer: &mut GstBuffer) -> bool;

    /// Holds/pins underlying VLC picture before returning from `acquire_buffer`
    /// (`gst_vlc_picture_plane_allocator_hold`).
    fn hold(&mut self, buffer: &mut GstBuffer) -> bool;

    /// Releases underlying VLC picture (`gst_vlc_picture_plane_allocator_release`).
    fn release(&mut self, buffer: &mut GstBuffer);

    /// Updates VLC decoder video output format (`gst_vlc_set_vout_fmt`).
    fn set_vout_fmt(
        &mut self,
        info: &GstVideoInfo,
        align: &GstVideoAlignment,
        caps: &GstCaps,
        dec: &mut VlcDecoderState,
    ) -> bool;
}

/// Default pure-Rust `GstVlcPicturePlaneAllocator` implementation.
#[derive(Debug, Clone)]
pub struct GstVlcPicturePlaneAllocator {
    pub valid_allocator: bool,
    pub negotiated_info: Option<GstVideoInfo>,
    pub fail_query_format: bool,
    pub fail_alloc: bool,
    pub fail_hold: bool,
    pub fail_set_vout_fmt: bool,
    pub active_holds: usize,
    pub total_allocs: usize,
    pub total_releases: usize,
}

impl Default for GstVlcPicturePlaneAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl GstVlcPicturePlaneAllocator {
    /// Creates a healthy `GstVlcPicturePlaneAllocator`.
    pub fn new() -> Self {
        Self {
            valid_allocator: true,
            negotiated_info: None,
            fail_query_format: false,
            fail_alloc: false,
            fail_hold: false,
            fail_set_vout_fmt: false,
            active_holds: 0,
            total_allocs: 0,
            total_releases: 0,
        }
    }
}

impl PicturePlaneAllocator for GstVlcPicturePlaneAllocator {
    fn is_vlc_picture_plane_allocator(&self) -> bool {
        self.valid_allocator
    }

    fn query_format(
        &mut self,
        info: &mut GstVideoInfo,
        align: &mut GstVideoAlignment,
        _caps: &GstCaps,
    ) -> bool {
        if self.fail_query_format || info.width == 0 || info.height == 0 || info.n_planes == 0 {
            return false;
        }

        // Align each plane stride to at least stride_align[plane] if requested.
        let mut total_size = 0usize;
        for plane in 0..info.n_planes.min(GST_VIDEO_MAX_PLANES) {
            let align_mask = align.stride_align[plane];
            let base_stride = info.stride[plane].max(0) as u32;
            let aligned_stride = if align_mask > 0 {
                let step = align_mask + 1;
                base_stride.div_ceil(step).saturating_mul(step)
            } else {
                base_stride
            };
            info.stride[plane] = aligned_stride as i32;
            info.offset[plane] = total_size;
            let rows = if plane == 0 {
                info.height.saturating_add(align.padding_top).saturating_add(align.padding_bottom)
            } else {
                info.height.div_ceil(2)
            };
            total_size = total_size.saturating_add((aligned_stride as usize).saturating_mul(rows as usize));
        }

        if total_size > 0 {
            info.size = total_size;
        }
        self.negotiated_info = Some(info.clone());
        true
    }

    fn alloc(&mut self, buffer: &mut GstBuffer) -> bool {
        if self.fail_alloc {
            return false;
        }
        let Some(info) = &self.negotiated_info else {
            return false;
        };

        buffer.planes.clear();
        for plane in 0..info.n_planes.min(GST_VIDEO_MAX_PLANES) {
            let stride = info.stride[plane].max(0) as usize;
            let rows = if plane == 0 {
                info.height as usize
            } else {
                info.height.div_ceil(2) as usize
            };
            buffer.planes.push(vec![0u8; stride.saturating_mul(rows)]);
        }
        self.total_allocs += 1;
        true
    }

    fn hold(&mut self, buffer: &mut GstBuffer) -> bool {
        if self.fail_hold {
            return false;
        }
        if !buffer.held {
            buffer.held = true;
            self.active_holds += 1;
        }
        true
    }

    fn release(&mut self, buffer: &mut GstBuffer) {
        if buffer.held {
            buffer.held = false;
            self.active_holds = self.active_holds.saturating_sub(1);
        }
        self.total_releases += 1;
    }

    fn set_vout_fmt(
        &mut self,
        info: &GstVideoInfo,
        align: &GstVideoAlignment,
        _caps: &GstCaps,
        dec: &mut VlcDecoderState,
    ) -> bool {
        if self.fail_set_vout_fmt {
            return false;
        }
        dec.vout_format = Some(info.clone());
        dec.vout_align = Some(*align);
        true
    }
}

/// VLC pictures managed by a GStreamer-style buffer pool (`GstVlcVideoPool`).
#[derive(Debug)]
pub struct GstVlcVideoPool<A: PicturePlaneAllocator = GstVlcPicturePlaneAllocator> {
    pub allocator: A,
    pub caps: Option<GstCaps>,
    pub info: GstVideoInfo,
    pub align: GstVideoAlignment,
    pub add_metavideo: bool,
    pub need_aligned: bool,
    pub dec: VlcDecoderState,
    config: GstBufferPoolConfig,
    configured: bool,
    active: bool,
    free_list: Vec<GstBuffer>,
    allocated_count: usize,
    next_buffer_id: u64,
}

impl<A: PicturePlaneAllocator> GstVlcVideoPool<A> {
    /// Creates a new `GstVlcVideoPool` (`gst_vlc_video_pool_new`).
    ///
    /// Returns `Err(VlcError::Unsupported)` if `allocator` is not a
    /// `GstVlcPicturePlaneAllocator`.
    pub fn new(allocator: A, mut dec: VlcDecoderState) -> VlcResult<Self> {
        if !allocator.is_vlc_picture_plane_allocator() {
            dec.log_err("unsupported allocator for pool");
            return Err(VlcError::Unsupported(
                "unsupported allocator for pool".to_string(),
            ));
        }

        Ok(Self {
            allocator,
            caps: None,
            info: GstVideoInfo::default(),
            align: GstVideoAlignment::default(),
            add_metavideo: false,
            need_aligned: false,
            dec,
            config: GstBufferPoolConfig::default(),
            configured: false,
            active: false,
            free_list: Vec::new(),
            allocated_count: 0,
            next_buffer_id: 1,
        })
    }

    /// Returns the supported pool options (`gst_vlc_video_pool_get_options`).
    pub fn get_options(&self) -> &'static [&'static str] {
        GST_VLC_VIDEO_POOL_OPTIONS
    }

    /// Validates and applies pool configuration (`gst_vlc_video_pool_set_config`).
    pub fn set_config(&mut self, config: &mut GstBufferPoolConfig) -> VlcResult<()> {
        let Some((maybe_caps, _size, min_buffers, max_buffers)) = config.get_params() else {
            self.dec.log_err("wrong pool config");
            return Err(VlcError::InvalidArg("wrong pool config".to_string()));
        };

        let Some(caps_ref) = maybe_caps else {
            self.dec.log_err("no input caps in config");
            return Err(VlcError::InvalidArg("no input caps in config".to_string()));
        };
        let caps = caps_ref.clone();

        if let (Some(alloc_name), _params) = config.get_allocator() {
            if alloc_name != GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME
                || !self.allocator.is_vlc_picture_plane_allocator()
            {
                self.dec.log_err("allocator unsupported");
                return Err(VlcError::Unsupported("allocator unsupported".to_string()));
            }
        }

        let mut info = match caps.to_video_info() {
            Ok(info) => info,
            Err(_) => {
                self.dec.log_err("invalid caps");
                return Err(VlcError::InvalidArg("invalid caps".to_string()));
            }
        };

        self.add_metavideo = config.has_option(GST_BUFFER_POOL_OPTION_VIDEO_META);
        self.need_aligned = config.has_option(GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT);

        let mut align = if self.need_aligned {
            self.add_metavideo = true;
            config.get_video_alignment()
        } else {
            let mut empty = GstVideoAlignment::default();
            empty.reset();
            empty
        };

        self.dec.i_extra_picture_buffers = GST_VLC_EXTRA_PICTURE_BUFFERS;

        if !self.allocator.query_format(&mut info, &mut align, &caps) {
            self.dec.log_err("format unsupported");
            return Err(VlcError::Unsupported("format unsupported".to_string()));
        }

        if self.need_aligned {
            config.set_video_alignment(align);
        }

        self.caps = Some(caps.clone());
        self.info = info.clone();
        self.align = align;

        self.dec.log_dbg(format!(
            "setting the following config on the pool: {}, size: {}, min buffers: {}, max buffers: {}",
            caps.to_caps_string(),
            info.size,
            min_buffers,
            max_buffers
        ));

        config.set_params(caps, info.size, min_buffers, max_buffers);
        self.config = config.clone();
        self.configured = true;
        Ok(())
    }

    /// Starts the pool and configures the VLC vout format (`gst_vlc_video_pool_start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if !self.configured {
            return Err(VlcError::InvalidArg("pool is not configured".to_string()));
        }
        let Some(caps) = self.caps.as_ref() else {
            return Err(VlcError::InvalidArg("no input caps in config".to_string()));
        };

        if !self
            .allocator
            .set_vout_fmt(&self.info, &self.align, caps, &mut self.dec)
        {
            return Err(VlcError::Generic(
                "failed to set VLC vout format".to_string(),
            ));
        }

        if self.active {
            return Ok(());
        }

        let target_min = self.config.min_buffers as usize;
        while self.allocated_count < target_min {
            match self.alloc_buffer(None) {
                Ok(buf) => self.free_list.push(buf),
                Err(_) => {
                    self.drain_free_list();
                    return Err(VlcError::NoMem);
                }
            }
        }

        self.active = true;
        Ok(())
    }

    /// Allocates a new `GstBuffer` backed by VLC picture planes (`gst_vlc_video_pool_alloc_buffer`).
    pub fn alloc_buffer(
        &mut self,
        _params: Option<&GstBufferPoolAcquireParams>,
    ) -> Result<GstBuffer, GstFlowReturn> {
        let buf_id = self.next_buffer_id;
        self.next_buffer_id = self.next_buffer_id.saturating_add(1);
        let mut buffer = GstBuffer::new(buf_id);

        if !self.allocator.alloc(&mut buffer) {
            self.dec.log_err("buffer allocation failed");
            return Err(GstFlowReturn::Eos);
        }

        if self.add_metavideo {
            self.dec.log_dbg("meta video enabled");
            buffer.add_video_meta_full(
                GST_VIDEO_FRAME_FLAG_NONE,
                self.info.format,
                self.info.width,
                self.info.height,
                self.info.n_planes,
                self.info.offset,
                self.info.stride,
            );
        }

        self.allocated_count += 1;
        self.dec.log_dbg(format!("allocated buffer {}", buffer.id));
        Ok(buffer)
    }

    /// Acquires a buffer from the pool and pins its VLC picture planes (`gst_vlc_video_pool_acquire_buffer`).
    pub fn acquire_buffer(
        &mut self,
        params: Option<&GstBufferPoolAcquireParams>,
    ) -> Result<GstBuffer, GstFlowReturn> {
        if !self.active {
            return Err(GstFlowReturn::Flushing);
        }

        let mut buffer = if let Some(buf) = self.free_list.pop() {
            buf
        } else {
            let max = self.config.max_buffers as usize;
            if max != 0 && self.allocated_count >= max {
                return Err(GstFlowReturn::Eos);
            }
            self.alloc_buffer(params)?
        };

        if !self.allocator.hold(&mut buffer) {
            self.free_list.push(buffer);
            return Err(GstFlowReturn::Eos);
        }

        Ok(buffer)
    }

    /// Releases an acquired buffer back to the pool (`gst_vlc_video_pool_release_buffer`).
    pub fn release_buffer(&mut self, mut buffer: GstBuffer) {
        self.allocator.release(&mut buffer);

        let max = self.config.max_buffers as usize;
        if self.active && (max == 0 || self.allocated_count <= max) {
            self.free_list.push(buffer);
        } else {
            self.free_buffer(buffer);
        }
    }

    /// Frees a buffer and releases its VLC picture plane backing (`gst_vlc_video_pool_free_buffer`).
    pub fn free_buffer(&mut self, mut buffer: GstBuffer) {
        self.allocator.release(&mut buffer);
        self.dec.log_dbg(format!("freed buffer {}", buffer.id));
        self.allocated_count = self.allocated_count.saturating_sub(1);
    }

    /// Stops and finalizes the pool, releasing all queued buffers (`gst_vlc_video_pool_finalize`).
    pub fn finalize(&mut self) {
        self.active = false;
        self.drain_free_list();
    }

    /// Returns whether the pool is currently active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the number of currently allocated buffers (idle + acquired).
    pub fn allocated_count(&self) -> usize {
        self.allocated_count
    }

    /// Returns the number of idle buffers currently sitting in the pool.
    pub fn idle_count(&self) -> usize {
        self.free_list.len()
    }

    fn drain_free_list(&mut self) {
        while let Some(buf) = self.free_list.pop() {
            self.free_buffer(buf);
        }
    }
}

impl<A: PicturePlaneAllocator> Drop for GstVlcVideoPool<A> {
    fn drop(&mut self) {
        self.finalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i420_fourcc() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"I420")
    }

    #[test]
    fn test_pool_new_rejects_unsupported_allocator_and_reports_options() {
        let mut bad_alloc = GstVlcPicturePlaneAllocator::new();
        bad_alloc.valid_allocator = false;
        let err = GstVlcVideoPool::new(bad_alloc, VlcDecoderState::new()).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let good_pool =
            GstVlcVideoPool::new(GstVlcPicturePlaneAllocator::new(), VlcDecoderState::new())
                .expect("valid allocator should construct pool");
        assert_eq!(
            good_pool.get_options(),
            &[
                GST_BUFFER_POOL_OPTION_VIDEO_META,
                GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT
            ]
        );
    }

    #[test]
    fn test_set_config_validation_and_alignment_enables_metavideo() {
        let mut pool =
            GstVlcVideoPool::new(GstVlcPicturePlaneAllocator::new(), VlcDecoderState::new())
                .unwrap();

        let mut invalid_cfg = GstBufferPoolConfig {
            valid: false,
            ..Default::default()
        };
        assert!(pool.set_config(&mut invalid_cfg).is_err());

        let mut no_caps_cfg = GstBufferPoolConfig::default();
        assert!(pool.set_config(&mut no_caps_cfg).is_err());

        let caps = GstCaps::new_video(i420_fourcc(), 1280, 720, 3);
        let mut cfg = GstBufferPoolConfig::new(caps, 1, 2, 4);
        cfg.add_option(GST_BUFFER_POOL_OPTION_VIDEO_ALIGNMENT);
        cfg.set_video_alignment(GstVideoAlignment {
            padding_top: 2,
            padding_bottom: 2,
            padding_left: 0,
            padding_right: 0,
            stride_align: [31, 15, 15, 0],
        });

        pool.set_config(&mut cfg).expect("valid config should succeed");
        assert!(pool.need_aligned);
        assert!(pool.add_metavideo);
        assert_eq!(pool.dec.i_extra_picture_buffers, GST_VLC_EXTRA_PICTURE_BUFFERS);
        assert!(cfg.size > 1);
    }

    #[test]
    fn test_pool_start_alloc_acquire_release_cycle() {
        let mut pool =
            GstVlcVideoPool::new(GstVlcPicturePlaneAllocator::new(), VlcDecoderState::new())
                .unwrap();
        let caps = GstCaps::new_video(i420_fourcc(), 64, 64, 3);
        let mut cfg = GstBufferPoolConfig::new(caps, 1, 2, 3);
        cfg.add_option(GST_BUFFER_POOL_OPTION_VIDEO_META);

        pool.set_config(&mut cfg).unwrap();
        pool.start().unwrap();

        assert!(pool.is_active());
        assert_eq!(pool.allocated_count(), 2);
        assert_eq!(pool.idle_count(), 2);
        assert!(pool.dec.vout_format.is_some());

        let buf = pool.acquire_buffer(None).expect("first acquire succeeds");
        assert!(buf.held);
        assert!(buf.video_meta.is_some());
        assert_eq!(pool.allocator.active_holds, 1);
        assert_eq!(pool.idle_count(), 1);

        pool.release_buffer(buf);
        assert_eq!(pool.allocator.active_holds, 0);
        assert_eq!(pool.idle_count(), 2);
        assert_eq!(pool.allocated_count(), 2);
    }

    #[test]
    fn test_acquire_fails_eos_when_hold_fails_or_pool_exhausted() {
        let mut pool =
            GstVlcVideoPool::new(GstVlcPicturePlaneAllocator::new(), VlcDecoderState::new())
                .unwrap();
        let caps = GstCaps::new_video(i420_fourcc(), 32, 32, 3);
        let mut cfg = GstBufferPoolConfig::new(caps, 1, 1, 1);
        pool.set_config(&mut cfg).unwrap();
        pool.start().unwrap();

        let held_buf = pool.acquire_buffer(None).unwrap();
        assert_eq!(pool.acquire_buffer(None), Err(GstFlowReturn::Eos));

        pool.release_buffer(held_buf);
        pool.allocator.fail_hold = true;
        assert_eq!(pool.acquire_buffer(None), Err(GstFlowReturn::Eos));
    }

    #[test]
    fn test_free_buffer_and_finalize_cleanup() {
        let mut pool =
            GstVlcVideoPool::new(GstVlcPicturePlaneAllocator::new(), VlcDecoderState::new())
                .unwrap();
        let caps = GstCaps::new_video(i420_fourcc(), 16, 16, 3);
        let mut cfg = GstBufferPoolConfig::new(caps, 1, 2, 4);
        pool.set_config(&mut cfg).unwrap();
        pool.start().unwrap();

        let b1 = pool.acquire_buffer(None).unwrap();
        pool.free_buffer(b1);
        assert_eq!(pool.allocated_count(), 1);
        assert_eq!(pool.allocator.active_holds, 0);

        pool.finalize();
        assert!(!pool.is_active());
        assert_eq!(pool.allocated_count(), 0);
        assert_eq!(pool.idle_count(), 0);
    }
}
