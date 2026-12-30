//! Pure-Rust port of `modules/codec/gstreamer/gstvlcvideosink.h` from `videolan/vlc`.
//!
//! Original C header:
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Author: Vikram Fugro <vikram.fugro@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), as distributed by VideoLAN.

use std::fmt;

use crate::prelude::{
    EsCategory, VLC_TICK_INVALID, VlcError, VlcFourcc, VlcFrame, VlcRational, VlcResult, VlcTick,
};

/// Canonical GType name for `GstVlcVideoSink`.
pub const GST_VLC_VIDEO_SINK_TYPE_NAME: &str = "GstVlcVideoSink";

/// Unique runtime type identifier corresponding to `GType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct GstType(pub u64);

/// Constant `GType` value returned by [`gst_vlc_video_sink_get_type`] (`GST_TYPE_VLC_VIDEO_SINK`).
pub const GST_TYPE_VLC_VIDEO_SINK: GstType = GstType(0x564C_435F_4753_5456);

/// Base element type identifier used when constructing generic `GstElement` / `GstBaseSink` values.
pub const GST_TYPE_BASE_SINK: GstType = GstType(0x4753_5442_4153_4553);

/// Returns the `GstType` corresponding to `gst_vlc_video_sink_get_type()`.
pub const fn gst_vlc_video_sink_get_type() -> GstType {
    GST_TYPE_VLC_VIDEO_SINK
}

/// Minimal safe representation of `GstElement` metadata referenced by `GstVlcVideoSink` callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstElement {
    pub name: String,
    pub type_id: GstType,
}

impl Default for GstElement {
    fn default() -> Self {
        Self {
            name: GST_VLC_VIDEO_SINK_TYPE_NAME.to_string(),
            type_id: GST_TYPE_VLC_VIDEO_SINK,
        }
    }
}

/// Minimal safe representation of GStreamer's `GstBaseSink` parent structure.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstBaseSink {
    pub element: GstElement,
    pub sync: bool,
    pub max_lateness: VlcTick,
    pub enable_last_sample: bool,
}

impl Default for GstBaseSink {
    fn default() -> Self {
        Self {
            element: GstElement::default(),
            sync: true,
            max_lateness: VLC_TICK_INVALID,
            enable_last_sample: false,
        }
    }
}

/// Minimal safe representation of GStreamer's `GstBaseSinkClass` parent class structure.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstBaseSinkClass {
    pub type_id: GstType,
    pub type_name: String,
}

impl Default for GstBaseSinkClass {
    fn default() -> Self {
        Self {
            type_id: GST_TYPE_VLC_VIDEO_SINK,
            type_name: GST_VLC_VIDEO_SINK_TYPE_NAME.to_string(),
        }
    }
}

/// Descriptor for a GStreamer buffer allocator (`GstAllocator`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstAllocator {
    pub name: String,
    pub memory_type: String,
    pub alignment: usize,
    pub prefix: usize,
}

impl Default for GstAllocator {
    fn default() -> Self {
        Self {
            name: "vlc-video-pool-allocator".to_string(),
            memory_type: "SystemMemory".to_string(),
            alignment: 16,
            prefix: 0,
        }
    }
}

/// Video pixel format description mapped from GStreamer video format to VLC fourcc.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GstVideoFormat {
    pub fourcc: VlcFourcc,
    pub bits_per_pixel: u8,
    pub planes: u8,
}

impl Default for GstVideoFormat {
    fn default() -> Self {
        Self {
            fourcc: VlcFourcc::from_bytes(*b"I420"),
            bits_per_pixel: 12,
            planes: 3,
        }
    }
}

/// Safe Rust equivalent of `GstVideoInfo` storing negotiated frame dimensions, strides, and rates.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstVideoInfo {
    pub format: GstVideoFormat,
    pub width: u32,
    pub height: u32,
    pub stride: [usize; 4],
    pub offset: [usize; 4],
    pub size: usize,
    pub fps: VlcRational,
    pub par: VlcRational,
    pub interlaced: bool,
}

impl Default for GstVideoInfo {
    fn default() -> Self {
        Self {
            format: GstVideoFormat::default(),
            width: 0,
            height: 0,
            stride: [0; 4],
            offset: [0; 4],
            size: 0,
            fps: VlcRational::new(0, 1),
            par: VlcRational::new(1, 1),
            interlaced: false,
        }
    }
}

/// A single media structure entry inside [`GstCaps`] (for example `video/x-raw` with format/size).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GstCapsStructure {
    pub media_type: String,
    pub formats: Vec<VlcFourcc>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub framerate: Option<VlcRational>,
}

impl GstCapsStructure {
    /// Creates a new raw video caps structure with the supplied list of supported fourcc formats.
    pub fn video_raw(formats: Vec<VlcFourcc>) -> Self {
        Self {
            media_type: "video/x-raw".to_string(),
            formats,
            width: None,
            height: None,
            framerate: None,
        }
    }

    /// Computes the intersection of two caps structures, returning `None` if incompatible.
    pub fn intersect(&self, other: &Self) -> Option<Self> {
        if self.media_type != other.media_type {
            return None;
        }

        let formats = if self.formats.is_empty() {
            other.formats.clone()
        } else if other.formats.is_empty() {
            self.formats.clone()
        } else {
            self.formats
                .iter()
                .copied()
                .filter(|f| other.formats.contains(f))
                .collect()
        };

        if !self.formats.is_empty() && !other.formats.is_empty() && formats.is_empty() {
            return None;
        }

        let width = match (self.width, other.width) {
            (Some(a), Some(b)) if a != b => return None,
            (Some(a), _) | (_, Some(a)) => Some(a),
            (None, None) => None,
        };

        let height = match (self.height, other.height) {
            (Some(a), Some(b)) if a != b => return None,
            (Some(a), _) | (_, Some(a)) => Some(a),
            (None, None) => None,
        };

        let framerate = match (self.framerate, other.framerate) {
            (Some(a), Some(b)) if a != b => return None,
            (Some(a), _) | (_, Some(a)) => Some(a),
            (None, None) => None,
        };

        Some(Self {
            media_type: self.media_type.clone(),
            formats,
            width,
            height,
            framerate,
        })
    }
}

/// Safe Rust representation of GStreamer `GstCaps`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GstCaps {
    pub structures: Vec<GstCapsStructure>,
}

impl GstCaps {
    /// Creates empty `GstCaps` (`EMPTY`).
    pub const fn empty() -> Self {
        Self {
            structures: Vec::new(),
        }
    }

    /// Creates `GstCaps` from a list of structures.
    pub fn from_structures(structures: Vec<GstCapsStructure>) -> Self {
        Self { structures }
    }

    /// Returns `true` if no capability structures are present.
    pub fn is_empty(&self) -> bool {
        self.structures.is_empty()
    }

    /// Computes the pairwise intersection of two `GstCaps`.
    pub fn intersect(&self, other: &Self) -> Self {
        let mut out = Vec::new();
        for lhs in &self.structures {
            for rhs in &other.structures {
                if let Some(merged) = lhs.intersect(rhs) {
                    out.push(merged);
                }
            }
        }
        Self { structures: out }
    }
}

/// Safe Rust representation of a GStreamer video `GstBuffer` backed by [`VlcFrame`].
#[derive(Debug, Clone, PartialEq)]
pub struct GstBuffer {
    pub frame: VlcFrame,
    pub width: u32,
    pub height: u32,
    pub stride: [usize; 4],
    pub offset: [usize; 4],
}

impl GstBuffer {
    /// Wraps raw payload bytes in a `GstBuffer` with invalidated timestamps.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            frame: VlcFrame::new(data),
            width: 0,
            height: 0,
            stride: [0; 4],
            offset: [0; 4],
        }
    }

    /// Wraps an existing [`VlcFrame`] alongside negotiated [`GstVideoInfo`].
    pub fn from_frame(frame: VlcFrame, info: &GstVideoInfo) -> Self {
        Self {
            frame,
            width: info.width,
            height: info.height,
            stride: info.stride,
            offset: info.offset,
        }
    }

    /// Returns the buffer PTS (`VLC_TICK_INVALID` if unset).
    pub fn pts(&self) -> VlcTick {
        self.frame.pts
    }
}

/// Safe Rust representation of a GStreamer `GstQuery`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum GstQuery {
    /// `GST_QUERY_CAPS`: queries supported capabilities, optionally constrained by `filter`.
    Caps {
        filter: Option<GstCaps>,
        result: Option<GstCaps>,
    },
    /// `GST_QUERY_ALLOCATION`: negotiates buffer pool usage and caps.
    Allocation {
        caps: Option<GstCaps>,
        need_pool: bool,
    },
    /// `GST_QUERY_DRAIN`: flushes pending downstream frames.
    Drain,
}

impl GstQuery {
    /// Creates a new `GST_QUERY_CAPS` query with an optional filter.
    pub fn new_caps(filter: Option<GstCaps>) -> Self {
        Self::Caps {
            filter,
            result: None,
        }
    }

    /// Returns the resolved caps if this is a completed `Caps` query.
    pub fn caps_result(&self) -> Option<&GstCaps> {
        match self {
            Self::Caps { result, .. } => result.as_ref(),
            _ => None,
        }
    }
}

/// Safe Rust representation of the VLC `decoder_t` context attached to `GstVlcVideoSink::p_dec`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderContext {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
}

impl Default for VlcDecoderContext {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"undf"),
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 0,
            height: 0,
            frame_rate: VlcRational::new(0, 1),
        }
    }
}

/// Callback invoked when new negotiated caps arrive (`GstVlcVideoSink::new_caps`).
pub type NewCapsCallback = Box<dyn FnMut(&GstElement, &GstCaps) -> bool + Send>;

/// Class-level callback invoked when a new decoded buffer is ready (`GstVlcVideoSinkClass::new_buffer`).
pub type NewBufferCallback = Box<dyn FnMut(&GstElement, &GstBuffer) + Send>;

/// Pure-Rust port of `struct _GstVlcVideoSink` (`GstVlcVideoSink`).
pub struct GstVlcVideoSink {
    pub parent: GstBaseSink,
    pub p_allocator: Option<GstAllocator>,
    pub vinfo: GstVideoInfo,
    pub b_use_pool: bool,
    pub p_dec: Option<VlcDecoderContext>,
    pub new_caps: Option<NewCapsCallback>,
}

impl Default for GstVlcVideoSink {
    fn default() -> Self {
        Self {
            parent: GstBaseSink::default(),
            p_allocator: None,
            vinfo: GstVideoInfo::default(),
            b_use_pool: false,
            p_dec: None,
            new_caps: None,
        }
    }
}

impl fmt::Debug for GstVlcVideoSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GstVlcVideoSink")
            .field("parent", &self.parent)
            .field("p_allocator", &self.p_allocator)
            .field("vinfo", &self.vinfo)
            .field("b_use_pool", &self.b_use_pool)
            .field("p_dec", &self.p_dec)
            .field("has_new_caps", &self.new_caps.is_some())
            .finish()
    }
}

impl GstVlcVideoSink {
    /// Creates a new `GstVlcVideoSink` instance initialized with default `GstBaseSink` metadata.
    pub fn new() -> Self {
        Self::default()
    }

    /// Invokes the `new_caps` callback if installed, returning an error if no handler is bound.
    pub fn emit_new_caps(&mut self, caps: &GstCaps) -> VlcResult<bool> {
        let cb = self
            .new_caps
            .as_mut()
            .ok_or_else(|| VlcError::NotFound("new_caps callback not set".to_string()))?;
        Ok(cb(&self.parent.element, caps))
    }
}

/// Pure-Rust port of `struct _GstVlcVideoSinkClass` (`GstVlcVideoSinkClass`).
#[derive(Default)]
pub struct GstVlcVideoSinkClass {
    pub parent_class: GstBaseSinkClass,
    pub new_buffer: Option<NewBufferCallback>,
}

impl fmt::Debug for GstVlcVideoSinkClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GstVlcVideoSinkClass")
            .field("parent_class", &self.parent_class)
            .field("has_new_buffer", &self.new_buffer.is_some())
            .finish()
    }
}

impl GstVlcVideoSinkClass {
    /// Creates a new `GstVlcVideoSinkClass` descriptor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Dispatches the `new_buffer` class callback when registered.
    pub fn emit_new_buffer(&mut self, element: &GstElement, buffer: &GstBuffer) {
        if let Some(cb) = self.new_buffer.as_mut() {
            cb(element, buffer);
        }
    }
}

/// Equivalent to `GST_IS_VLC_VIDEO_SINK(obj)` on a [`GstVlcVideoSink`] instance.
pub fn gst_is_vlc_video_sink(sink: &GstVlcVideoSink) -> bool {
    sink.parent.element.type_id == GST_TYPE_VLC_VIDEO_SINK
}

/// Equivalent to `GST_IS_VLC_VIDEO_SINK(obj)` given a runtime [`GstType`].
pub const fn gst_is_vlc_video_sink_type(type_id: GstType) -> bool {
    type_id.0 == GST_TYPE_VLC_VIDEO_SINK.0
}

/// Equivalent to `GST_IS_VLC_VIDEO_SINK_CLASS(klass)`.
pub fn gst_is_vlc_video_sink_class(klass: &GstVlcVideoSinkClass) -> bool {
    klass.parent_class.type_id == GST_TYPE_VLC_VIDEO_SINK
}

/// Safe checked equivalent of `GST_VLC_VIDEO_SINK(obj)`.
pub fn gst_vlc_video_sink_cast(sink: &mut GstVlcVideoSink) -> VlcResult<&mut GstVlcVideoSink> {
    if gst_is_vlc_video_sink(sink) {
        Ok(sink)
    } else {
        Err(VlcError::InvalidArg(format!(
            "expected {}, got {:?}",
            GST_VLC_VIDEO_SINK_TYPE_NAME, sink.parent.element.type_id
        )))
    }
}

/// Safe checked equivalent of `GST_VLC_VIDEO_SINK_CLASS(klass)`.
pub fn gst_vlc_video_sink_class_cast(
    klass: &GstVlcVideoSinkClass,
) -> VlcResult<&GstVlcVideoSinkClass> {
    if gst_is_vlc_video_sink_class(klass) {
        Ok(klass)
    } else {
        Err(VlcError::InvalidArg(format!(
            "expected {} class, got {:?}",
            GST_VLC_VIDEO_SINK_TYPE_NAME, klass.parent_class.type_id
        )))
    }
}

/// Returns the default raw video sink template caps supported by the VLC GStreamer video sink.
pub fn default_video_sink_caps() -> GstCaps {
    let formats = vec![
        VlcFourcc::from_bytes(*b"I420"),
        VlcFourcc::from_bytes(*b"YV12"),
        VlcFourcc::from_bytes(*b"NV12"),
        VlcFourcc::from_bytes(*b"NV21"),
        VlcFourcc::from_bytes(*b"YUY2"),
        VlcFourcc::from_bytes(*b"UYVY"),
        VlcFourcc::from_bytes(*b"BGRA"),
        VlcFourcc::from_bytes(*b"RGBA"),
        VlcFourcc::from_bytes(*b"RGB "),
    ];
    GstCaps::from_structures(vec![GstCapsStructure::video_raw(formats)])
}

/// Pure-Rust declaration & caps-query implementation for `gst_vlc_video_sink_query_caps`.
///
/// Mirrors `gboolean gst_vlc_video_sink_query_caps(GstQuery *p_query)` from
/// `modules/codec/gstreamer/gstvlcvideosink.h`.
pub fn gst_vlc_video_sink_query_caps(query: &mut GstQuery) -> bool {
    match query {
        GstQuery::Caps { filter, result } => {
            let template = default_video_sink_caps();
            let resolved = match filter {
                Some(f) => template.intersect(f),
                None => template,
            };
            *result = Some(resolved);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_identity_and_checked_casts() {
        assert_eq!(gst_vlc_video_sink_get_type(), GST_TYPE_VLC_VIDEO_SINK);
        assert!(gst_is_vlc_video_sink_type(gst_vlc_video_sink_get_type()));
        assert!(!gst_is_vlc_video_sink_type(GST_TYPE_BASE_SINK));

        let mut sink = GstVlcVideoSink::new();
        assert!(gst_is_vlc_video_sink(&sink));
        assert!(gst_vlc_video_sink_cast(&mut sink).is_ok());

        sink.parent.element.type_id = GST_TYPE_BASE_SINK;
        assert!(!gst_is_vlc_video_sink(&sink));
        assert!(gst_vlc_video_sink_cast(&mut sink).is_err());

        let mut klass = GstVlcVideoSinkClass::new();
        assert!(gst_is_vlc_video_sink_class(&klass));
        assert!(gst_vlc_video_sink_class_cast(&klass).is_ok());

        klass.parent_class.type_id = GST_TYPE_BASE_SINK;
        assert!(!gst_is_vlc_video_sink_class(&klass));
        assert!(gst_vlc_video_sink_class_cast(&klass).is_err());
    }

    #[test]
    fn query_caps_intersects_filter_and_rejects_non_caps() {
        let mut q = GstQuery::new_caps(None);
        assert!(gst_vlc_video_sink_query_caps(&mut q));
        let all_caps = q.caps_result().expect("caps result populated");
        assert!(!all_caps.is_empty());
        assert!(all_caps.structures[0].formats.contains(&VlcFourcc::from_bytes(*b"I420")));

        let filter = GstCaps::from_structures(vec![GstCapsStructure {
            media_type: "video/x-raw".to_string(),
            formats: vec![
                VlcFourcc::from_bytes(*b"NV12"),
                VlcFourcc::from_bytes(*b"XXXX"),
            ],
            width: Some(1920),
            height: Some(1080),
            framerate: Some(VlcRational::new(60, 1)),
        }]);
        let mut filtered_q = GstQuery::new_caps(Some(filter));
        assert!(gst_vlc_video_sink_query_caps(&mut filtered_q));
        let intersected = filtered_q.caps_result().expect("intersected caps populated");
        assert_eq!(intersected.structures.len(), 1);
        assert_eq!(
            intersected.structures[0].formats,
            vec![VlcFourcc::from_bytes(*b"NV12")]
        );
        assert_eq!(intersected.structures[0].width, Some(1920));
        assert_eq!(intersected.structures[0].height, Some(1080));

        let mut drain_q = GstQuery::Drain;
        assert!(!gst_vlc_video_sink_query_caps(&mut drain_q));
    }

    #[test]
    fn sink_and_class_callbacks_dispatch_cleanly() {
        let mut sink = GstVlcVideoSink::new();
        sink.b_use_pool = true;
        sink.p_allocator = Some(GstAllocator::default());
        sink.p_dec = Some(VlcDecoderContext {
            width: 1280,
            height: 720,
            frame_rate: VlcRational::new(30, 1),
            ..Default::default()
        });

        let caps = default_video_sink_caps();
        assert!(sink.emit_new_caps(&caps).is_err());

        sink.new_caps = Some(Box::new(|ele, c| {
            ele.name == GST_VLC_VIDEO_SINK_TYPE_NAME && !c.is_empty()
        }));
        assert_eq!(sink.emit_new_caps(&caps), Ok(true));

        let info = GstVideoInfo {
            width: 1280,
            height: 720,
            ..Default::default()
        };
        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = 42_000;
        let buf = GstBuffer::from_frame(frame, &info);

        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log_clone = std::sync::Arc::clone(&log);
        let mut klass = GstVlcVideoSinkClass::new();
        klass.new_buffer = Some(Box::new(move |_ele, b| {
            if let Ok(mut guard) = log_clone.lock() {
                guard.push((b.width, b.height, b.pts()));
            }
        }));
        klass.emit_new_buffer(&sink.parent.element, &buf);
        let recorded = log.lock().expect("lock succeeded");
        assert_eq!(*recorded, vec![(1280, 720, 42_000)]);
    }
}
