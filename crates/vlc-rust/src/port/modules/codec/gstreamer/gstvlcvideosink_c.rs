//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gstvlcvideosink.c`
//! (and its companion header `modules/codec/gstreamer/gstvlcvideosink.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/gstreamer/gstvlcvideosink.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Author: Vikram Fugro <vikram.fugro@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the VLC GStreamer video sink element (`GstVlcVideoSink`),
//! including its pad template, static metadata, GObject-style properties
//! (`use-pool`, `allocator`, `id`), `set_caps` negotiation, `propose_allocation`
//! buffer pool negotiation, `GST_QUERY_CAPS` filtering against supported VLC
//! chromas, `chain` / `render` buffer signal dispatch, and `finalize` cleanup.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::prelude::*;

/// Unknown / unmapped VLC codec fourcc (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);

/// Name of the VLC picture plane allocator (`GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME`).
pub const GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME: &str = "vlcpictureplane";

/// Allocation meta API identifier (`GST_VIDEO_META_API_TYPE`).
pub const GST_VIDEO_META_API_TYPE: &str = "GstVideoMetaAPI";

/// Minimum number of buffers requested when proposing a downstream pool
/// ("we need at least 2 buffer because we hold on to the last one").
pub const GST_VLC_VIDEO_SINK_MIN_POOL_BUFFERS: u32 = 2;

/// Static sink pad template caps string from `sink_template`.
pub const SINK_PAD_TEMPLATE_CAPS: &str =
    "video/x-raw, framerate = (fraction) [ 0, MAX ], width = (int) [ 1, MAX ], height = (int) [ 1, MAX ]";

/// GObject signal identifiers declared in `gstvlcvideosink.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum SignalId {
    /// `SIGNAL_NEW_CAPS` (kept for parity; disabled under `#if 0` in upstream C
    /// in favor of the direct `new_caps` callback).
    NewCaps = 0,
    /// `SIGNAL_NEW_BUFFER` (`"new-buffer"`).
    NewBuffer = 1,
    /// `LAST_SIGNAL`.
    LastSignal = 2,
}

/// GObject property identifiers declared in `gstvlcvideosink.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum PropertyId {
    /// `PROP_0`
    Prop0 = 0,
    /// `PROP_ALLOCATOR` (`"allocator"`)
    Allocator = 1,
    /// `PROP_ID` (`"id"`)
    Id = 2,
    /// `PROP_USE_POOL` (`"use-pool"`)
    UsePool = 3,
}

impl TryFrom<u32> for PropertyId {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Prop0),
            1 => Ok(Self::Allocator),
            2 => Ok(Self::Id),
            3 => Ok(Self::UsePool),
            other => Err(VlcError::InvalidArg(format!("unknown property id {other}"))),
        }
    }
}

/// Pad direction (`GstPadDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GstPadDirection {
    Unknown,
    Src,
    Sink,
}

/// Pad presence (`GstPadPresence`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GstPadPresence {
    Always,
    Sometimes,
    Request,
}

/// Static pad template descriptor (`GstStaticPadTemplate`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GstStaticPadTemplate {
    pub name_template: &'static str,
    pub direction: GstPadDirection,
    pub presence: GstPadPresence,
    pub static_caps: &'static str,
}

/// Element static metadata (`gst_element_class_set_static_metadata`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GstElementMetadata {
    pub longname: &'static str,
    pub classification: &'static str,
    pub description: &'static str,
    pub author: &'static str,
}

/// Parameter specification flags (`GParamFlags` / `GST_PARAM_MUTABLE_READY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GstParamFlags(pub u32);

impl GstParamFlags {
    pub const READABLE: Self = Self(1 << 0);
    pub const WRITABLE: Self = Self(1 << 1);
    pub const READWRITE: Self = Self(Self::READABLE.0 | Self::WRITABLE.0);
    pub const STATIC_STRINGS: Self = Self(1 << 5);
    pub const MUTABLE_READY: Self = Self(1 << 14);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Property value kind for installed GObject properties.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GstParamKind {
    Boolean { default_value: bool },
    Pointer,
}

/// Installed property specification (`GParamSpec` summary).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GstPropertySpec {
    pub id: PropertyId,
    pub name: &'static str,
    pub nick: &'static str,
    pub blurb: &'static str,
    pub kind: GstParamKind,
    pub flags: GstParamFlags,
}

/// Flow return status (`GstFlowReturn`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GstFlowReturn {
    Ok,
    Flushing,
    Eos,
    NotNegotiated,
    Error,
    NotSupported,
}

/// Returns the static sink pad template (`sink_template`).
pub const fn gst_vlc_video_sink_sink_template() -> GstStaticPadTemplate {
    GstStaticPadTemplate {
        name_template: "sink",
        direction: GstPadDirection::Sink,
        presence: GstPadPresence::Always,
        static_caps: SINK_PAD_TEMPLATE_CAPS,
    }
}

/// Returns the static element metadata registered in `gst_vlc_video_sink_class_init`.
pub const fn gst_vlc_video_sink_metadata() -> GstElementMetadata {
    GstElementMetadata {
        longname: "VLC Video Sink",
        classification: "Sink/Video",
        description: "Video Sink for VLC video decoders",
        author: "Vikram Fugro <vikram.fugro@gmail.com>",
    }
}

/// Returns the installed property specifications registered in `gst_vlc_video_sink_class_init`.
pub const fn gst_vlc_video_sink_property_specs() -> [GstPropertySpec; 3] {
    let rw_ready = GstParamFlags::READWRITE
        .union(GstParamFlags::MUTABLE_READY)
        .union(GstParamFlags::STATIC_STRINGS);
    let w_ready = GstParamFlags::WRITABLE
        .union(GstParamFlags::MUTABLE_READY)
        .union(GstParamFlags::STATIC_STRINGS);

    [
        GstPropertySpec {
            id: PropertyId::UsePool,
            name: "use-pool",
            nick: "Use-Pool",
            blurb: "Use downstream VLC video output pool",
            kind: GstParamKind::Boolean {
                default_value: false,
            },
            flags: rw_ready,
        },
        GstPropertySpec {
            id: PropertyId::Allocator,
            name: "allocator",
            nick: "Allocator",
            blurb: "VlcPictureAllocator",
            kind: GstParamKind::Pointer,
            flags: rw_ready,
        },
        GstPropertySpec {
            id: PropertyId::Id,
            name: "id",
            nick: "Id",
            blurb: "ID",
            kind: GstParamKind::Pointer,
            flags: w_ready,
        },
    ]
}

/// Maps a GStreamer raw video format string to its `VlcFourcc` equivalent,
/// mirroring `gst_vlc_to_map_format` (`gstvlcpictureplaneallocator.c` + `fourcc.c`).
pub fn gst_vlc_to_map_format(fourcc: &str) -> VlcFourcc {
    match fourcc {
        // Common 8-bit planar & packed formats
        "I420" => VlcFourcc::from_bytes(*b"I420"),
        "YV12" => VlcFourcc::from_bytes(*b"YV12"),
        "NV12" => VlcFourcc::from_bytes(*b"NV12"),
        "NV21" => VlcFourcc::from_bytes(*b"NV21"),
        "YUY2" => VlcFourcc::from_bytes(*b"YUY2"),
        "UYVY" => VlcFourcc::from_bytes(*b"UYVY"),
        "YVYU" => VlcFourcc::from_bytes(*b"YVYU"),
        "Y42B" | "Y422" => VlcFourcc::from_bytes(*b"I422"),
        "Y444" => VlcFourcc::from_bytes(*b"I444"),
        "Y41B" => VlcFourcc::from_bytes(*b"I411"),
        "GRAY8" => VlcFourcc::from_bytes(*b"GREY"),
        "RGB" => VlcFourcc::from_bytes(*b"RV24"),
        "BGR" => VlcFourcc::from_bytes(*b"RV24"),
        "RGBA" => VlcFourcc::from_bytes(*b"RGBA"),
        "BGRA" => VlcFourcc::from_bytes(*b"BGRA"),
        "ARGB" => VlcFourcc::from_bytes(*b"ARGB"),
        "ABGR" => VlcFourcc::from_bytes(*b"ABGR"),
        "RGBx" | "BGRx" | "xRGB" | "xBGR" => VlcFourcc::from_bytes(*b"RV32"),
        "RGB16" => VlcFourcc::from_bytes(*b"RV16"),
        "RGB15" => VlcFourcc::from_bytes(*b"RV15"),

        // High-bit-depth planar formats from modules/codec/gstreamer/fourcc.c
        "I420_10BE" => VlcFourcc::from_bytes(*b"I0AB"),
        "I420_10LE" => VlcFourcc::from_bytes(*b"I0AL"),
        "I420_12BE" => VlcFourcc::from_bytes(*b"I0CB"),
        "I420_12LE" => VlcFourcc::from_bytes(*b"I0CL"),
        "I420_16BE" => VlcFourcc::from_bytes(*b"I0FB"),
        "I420_16LE" => VlcFourcc::from_bytes(*b"I0FL"),
        "I420_9BE" => VlcFourcc::from_bytes(*b"I09B"),
        "I420_9LE" => VlcFourcc::from_bytes(*b"I09L"),
        "I422_10BE" => VlcFourcc::from_bytes(*b"I2AB"),
        "I422_10LE" => VlcFourcc::from_bytes(*b"I2AL"),
        "I422_12BE" => VlcFourcc::from_bytes(*b"I2CB"),
        "I422_12LE" => VlcFourcc::from_bytes(*b"I2CL"),
        "I422_16BE" => VlcFourcc::from_bytes(*b"I2FB"),
        "I422_16LE" => VlcFourcc::from_bytes(*b"I2FL"),
        "I422_9BE" => VlcFourcc::from_bytes(*b"I29B"),
        "I422_9LE" => VlcFourcc::from_bytes(*b"I29L"),
        "I444_10BE" => VlcFourcc::from_bytes(*b"I4AB"),
        "I444_10LE" => VlcFourcc::from_bytes(*b"I4AL"),
        "I444_12BE" => VlcFourcc::from_bytes(*b"I4CB"),
        "I444_12LE" => VlcFourcc::from_bytes(*b"I4CL"),
        "I444_16BE" => VlcFourcc::from_bytes(*b"I4FB"),
        "I444_16LE" => VlcFourcc::from_bytes(*b"I4FL"),
        "I444_9BE" => VlcFourcc::from_bytes(*b"I49B"),
        "I444_9LE" => VlcFourcc::from_bytes(*b"I49L"),
        "P010_10LE" => VlcFourcc::from_bytes(*b"P010"),
        "P010_10BE" => VlcFourcc::from_bytes(*b"P01B"),

        _ => VLC_CODEC_UNKNOWN,
    }
}

/// Value stored in a `GstStructure` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GstFieldValue {
    String(String),
    StringList(Vec<String>),
    Int(i32),
    Fraction(VlcRational),
}

/// A single media capability structure (`GstStructure`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstStructure {
    pub name: String,
    pub fields: BTreeMap<String, GstFieldValue>,
}

impl GstStructure {
    /// Creates an empty `GstStructure` with the given media type name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fields: BTreeMap::new(),
        }
    }

    /// Creates a `video/x-raw` structure with format, width, height, and framerate.
    pub fn new_video_raw(
        format: impl Into<String>,
        width: i32,
        height: i32,
        framerate: VlcRational,
    ) -> Self {
        let mut s = Self::new("video/x-raw");
        s.set_string("format", format);
        s.set_int("width", width);
        s.set_int("height", height);
        s.set_fraction("framerate", framerate);
        s
    }

    pub fn set_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.fields
            .insert(key.into(), GstFieldValue::String(value.into()));
    }

    pub fn set_string_list(&mut self, key: impl Into<String>, values: Vec<String>) {
        self.fields
            .insert(key.into(), GstFieldValue::StringList(values));
    }

    pub fn set_int(&mut self, key: impl Into<String>, value: i32) {
        self.fields.insert(key.into(), GstFieldValue::Int(value));
    }

    pub fn set_fraction(&mut self, key: impl Into<String>, value: VlcRational) {
        self.fields
            .insert(key.into(), GstFieldValue::Fraction(value));
    }

    /// Mirrors `gst_structure_get_string`.
    pub fn get_string(&self, key: &str) -> Option<&str> {
        match self.fields.get(key) {
            Some(GstFieldValue::String(v)) => Some(v.as_str()),
            _ => None,
        }
    }

    pub fn get_int(&self, key: &str) -> Option<i32> {
        match self.fields.get(key) {
            Some(GstFieldValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_fraction(&self, key: &str) -> Option<VlcRational> {
        match self.fields.get(key) {
            Some(GstFieldValue::Fraction(v)) => Some(*v),
            _ => None,
        }
    }
}

/// Collection of `GstStructure` entries (`GstCaps`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GstCaps {
    structures: Vec<GstStructure>,
}

impl GstCaps {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_structure(structure: GstStructure) -> Self {
        Self {
            structures: vec![structure],
        }
    }

    pub fn from_structures(structures: Vec<GstStructure>) -> Self {
        Self { structures }
    }

    pub fn push(&mut self, structure: GstStructure) {
        self.structures.push(structure);
    }

    /// Mirrors `gst_caps_get_size`.
    pub fn get_size(&self) -> usize {
        self.structures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.structures.is_empty()
    }

    /// Mirrors `gst_caps_get_structure`.
    pub fn get_structure(&self, index: usize) -> Option<&GstStructure> {
        self.structures.get(index)
    }

    /// Mirrors `gst_caps_remove_structure`.
    pub fn remove_structure(&mut self, index: usize) -> Option<GstStructure> {
        if index < self.structures.len() {
            Some(self.structures.remove(index))
        } else {
            None
        }
    }

    /// Mirrors `gst_caps_normalize`: expands any `StringList` fields (such as a
    /// list of `"format"` values) into separate single-valued structures.
    pub fn normalize(&self) -> Self {
        let mut out = Vec::new();
        for structure in &self.structures {
            let list_key = structure
                .fields
                .iter()
                .find_map(|(k, v)| matches!(v, GstFieldValue::StringList(_)).then(|| k.clone()));

            if let Some(key) = list_key {
                if let Some(GstFieldValue::StringList(items)) = structure.fields.get(&key) {
                    for item in items {
                        let mut expanded = structure.clone();
                        expanded
                            .fields
                            .insert(key.clone(), GstFieldValue::String(item.clone()));
                        // Recursively normalize any remaining list fields.
                        out.extend(Self::from_structure(expanded).normalize().structures);
                    }
                }
            } else {
                out.push(structure.clone());
            }
        }
        Self { structures: out }
    }
}

/// Decoded raw video stream metadata (`GstVideoInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoInfo {
    pub format: String,
    pub vlc_fourcc: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub fps: VlcRational,
    pub par: VlcRational,
    pub planes: usize,
    pub stride: [usize; 4],
    pub offset: [usize; 4],
    pub size: usize,
}

impl Default for GstVideoInfo {
    fn default() -> Self {
        Self {
            format: String::new(),
            vlc_fourcc: VLC_CODEC_UNKNOWN,
            width: 0,
            height: 0,
            fps: VlcRational::default(),
            par: VlcRational::new(1, 1),
            planes: 0,
            stride: [0; 4],
            offset: [0; 4],
            size: 0,
        }
    }
}

/// Computes layout geometry for a raw format string and dimensions.
fn compute_raw_video_layout(
    format: &str,
    width: usize,
    height: usize,
) -> Option<(usize, [usize; 4], [usize; 4], usize)> {
    let mut stride = [0usize; 4];
    let mut offset = [0usize; 4];

    match format {
        "I420" | "YV12" => {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let y_size = width.checked_mul(height)?;
            let uv_size = cw.checked_mul(ch)?;
            stride[0] = width;
            stride[1] = cw;
            stride[2] = cw;
            offset[0] = 0;
            offset[1] = y_size;
            offset[2] = y_size.checked_add(uv_size)?;
            let total = offset[2].checked_add(uv_size)?;
            Some((3, stride, offset, total))
        }
        "NV12" | "NV21" => {
            let ch = height.div_ceil(2);
            let uv_stride = width.div_ceil(2).checked_mul(2)?;
            let y_size = width.checked_mul(height)?;
            let uv_size = uv_stride.checked_mul(ch)?;
            stride[0] = width;
            stride[1] = uv_stride;
            offset[0] = 0;
            offset[1] = y_size;
            let total = y_size.checked_add(uv_size)?;
            Some((2, stride, offset, total))
        }
        "YUY2" | "UYVY" | "YVYU" | "RGB16" | "RGB15" => {
            let line = width.checked_mul(2)?;
            let total = line.checked_mul(height)?;
            stride[0] = line;
            Some((1, stride, offset, total))
        }
        "RGB" | "BGR" => {
            let line = width.checked_mul(3)?;
            let total = line.checked_mul(height)?;
            stride[0] = line;
            Some((1, stride, offset, total))
        }
        "RGBA" | "BGRA" | "ARGB" | "ABGR" | "RGBx" | "BGRx" | "xRGB" | "xBGR" => {
            let line = width.checked_mul(4)?;
            let total = line.checked_mul(height)?;
            stride[0] = line;
            Some((1, stride, offset, total))
        }
        "GRAY8" => {
            let total = width.checked_mul(height)?;
            stride[0] = width;
            Some((1, stride, offset, total))
        }
        "Y42B" | "Y422" => {
            let cw = width.div_ceil(2);
            let y_size = width.checked_mul(height)?;
            let uv_size = cw.checked_mul(height)?;
            stride[0] = width;
            stride[1] = cw;
            stride[2] = cw;
            offset[0] = 0;
            offset[1] = y_size;
            offset[2] = y_size.checked_add(uv_size)?;
            let total = offset[2].checked_add(uv_size)?;
            Some((3, stride, offset, total))
        }
        "Y444" => {
            let plane_size = width.checked_mul(height)?;
            stride[0] = width;
            stride[1] = width;
            stride[2] = width;
            offset[0] = 0;
            offset[1] = plane_size;
            offset[2] = plane_size.checked_mul(2)?;
            let total = plane_size.checked_mul(3)?;
            Some((3, stride, offset, total))
        }
        "P010_10LE" | "P010_10BE" => {
            let ch = height.div_ceil(2);
            let y_stride = width.checked_mul(2)?;
            let uv_stride = width.div_ceil(2).checked_mul(4)?;
            let y_size = y_stride.checked_mul(height)?;
            let uv_size = uv_stride.checked_mul(ch)?;
            stride[0] = y_stride;
            stride[1] = uv_stride;
            offset[0] = 0;
            offset[1] = y_size;
            let total = y_size.checked_add(uv_size)?;
            Some((2, stride, offset, total))
        }
        f if f.starts_with("I420_") => {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let y_stride = width.checked_mul(2)?;
            let uv_stride = cw.checked_mul(2)?;
            let y_size = y_stride.checked_mul(height)?;
            let uv_size = uv_stride.checked_mul(ch)?;
            stride[0] = y_stride;
            stride[1] = uv_stride;
            stride[2] = uv_stride;
            offset[0] = 0;
            offset[1] = y_size;
            offset[2] = y_size.checked_add(uv_size)?;
            let total = offset[2].checked_add(uv_size)?;
            Some((3, stride, offset, total))
        }
        f if f.starts_with("I422_") => {
            let cw = width.div_ceil(2);
            let y_stride = width.checked_mul(2)?;
            let uv_stride = cw.checked_mul(2)?;
            let y_size = y_stride.checked_mul(height)?;
            let uv_size = uv_stride.checked_mul(height)?;
            stride[0] = y_stride;
            stride[1] = uv_stride;
            stride[2] = uv_stride;
            offset[0] = 0;
            offset[1] = y_size;
            offset[2] = y_size.checked_add(uv_size)?;
            let total = offset[2].checked_add(uv_size)?;
            Some((3, stride, offset, total))
        }
        f if f.starts_with("I444_") => {
            let y_stride = width.checked_mul(2)?;
            let plane_size = y_stride.checked_mul(height)?;
            stride[0] = y_stride;
            stride[1] = y_stride;
            stride[2] = y_stride;
            offset[0] = 0;
            offset[1] = plane_size;
            offset[2] = plane_size.checked_mul(2)?;
            let total = plane_size.checked_mul(3)?;
            Some((3, stride, offset, total))
        }
        _ => None,
    }
}

/// Mirrors `gst_video_info_from_caps`.
pub fn gst_video_info_from_caps(caps: &GstCaps) -> Option<GstVideoInfo> {
    let s = caps.get_structure(0)?;
    if s.name != "video/x-raw" {
        return None;
    }

    let format = s.get_string("format")?;
    let vlc_fourcc = gst_vlc_to_map_format(format);
    if vlc_fourcc == VLC_CODEC_UNKNOWN {
        return None;
    }

    let w_i32 = s.get_int("width")?;
    let h_i32 = s.get_int("height")?;
    if w_i32 <= 0 || h_i32 <= 0 {
        return None;
    }
    let width = w_i32 as u32;
    let height = h_i32 as u32;

    let fps = s.get_fraction("framerate").unwrap_or_default();
    if fps.den == 0 {
        return None;
    }
    let par = s
        .get_fraction("pixel-aspect-ratio")
        .unwrap_or_else(|| VlcRational::new(1, 1));
    if par.den == 0 {
        return None;
    }

    let (planes, stride, offset, size) =
        compute_raw_video_layout(format, width as usize, height as usize)?;

    Some(GstVideoInfo {
        format: format.to_string(),
        vlc_fourcc,
        width,
        height,
        fps,
        par,
        planes,
        stride,
        offset,
        size,
    })
}

/// Opaque VLC picture-plane allocator handle (`GstVlcPicturePlaneAllocator`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVlcPicturePlaneAllocator {
    pub mem_type: String,
    pub decoder_id: Option<usize>,
}

impl GstVlcPicturePlaneAllocator {
    /// Creates a new `GstVlcPicturePlaneAllocator` bound to an optional decoder ID.
    pub fn new(decoder_id: Option<usize>) -> Self {
        Self {
            mem_type: GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME.to_string(),
            decoder_id,
        }
    }

    /// Mirrors `GST_IS_VLC_PICTURE_PLANE_ALLOCATOR`.
    pub fn is_vlc_picture_plane_allocator(&self) -> bool {
        self.mem_type == GST_VLC_PICTURE_PLANE_ALLOCATOR_NAME
    }
}

/// Video buffer pool (`GstVlcVideoPool`) wrapping downstream VLC pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVlcVideoPool {
    pub allocator: Option<Arc<GstVlcPicturePlaneAllocator>>,
    pub decoder_id: Option<usize>,
    pub caps: Option<GstCaps>,
    pub info: GstVideoInfo,
    pub size: usize,
    pub min_buffers: u32,
    pub max_buffers: u32,
    pub add_metavideo: bool,
    pub need_aligned: bool,
    pub configured: bool,
}

impl GstVlcVideoPool {
    /// Mirrors `gst_vlc_video_pool_new(p_vsink->p_allocator, p_vsink->p_dec)`.
    pub fn new(
        allocator: Option<Arc<GstVlcPicturePlaneAllocator>>,
        decoder_id: Option<usize>,
    ) -> Self {
        Self {
            allocator,
            decoder_id,
            caps: None,
            info: GstVideoInfo::default(),
            size: 0,
            min_buffers: 0,
            max_buffers: 0,
            add_metavideo: false,
            need_aligned: false,
            configured: false,
        }
    }

    /// Mirrors `gst_buffer_pool_config_set_params`.
    pub fn set_params(
        &mut self,
        caps: GstCaps,
        size: usize,
        min_buffers: u32,
        max_buffers: u32,
    ) {
        self.caps = Some(caps);
        self.size = size;
        self.min_buffers = min_buffers;
        self.max_buffers = max_buffers;
    }

    /// Mirrors `gst_buffer_pool_set_config` / `gst_vlc_video_pool_set_config`.
    pub fn set_config(&mut self) -> bool {
        let Some(caps) = self.caps.as_ref() else {
            return false;
        };
        if self
            .allocator
            .as_ref()
            .is_some_and(|alloc| !alloc.is_vlc_picture_plane_allocator())
        {
            return false;
        }
        let Some(info) = gst_video_info_from_caps(caps) else {
            return false;
        };
        if self.size < info.size {
            return false;
        }
        self.info = info;
        self.configured = true;
        true
    }
}

/// Allocation pool entry attached to a `GstQuery::Allocation`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstAllocationPoolEntry {
    pub pool: GstVlcVideoPool,
    pub size: usize,
    pub min_buffers: u32,
    pub max_buffers: u32,
}

/// GStreamer pad/element query (`GstQuery`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GstQuery {
    /// `GST_QUERY_CAPS`
    Caps {
        filter: Option<GstCaps>,
        result: Option<GstCaps>,
    },
    /// `GST_QUERY_ALLOCATION`
    Allocation {
        caps: Option<GstCaps>,
        need_pool: bool,
        pools: Vec<GstAllocationPoolEntry>,
        metas: Vec<String>,
    },
    /// Any other query passed up to `GstBaseSinkClass::query`.
    Other { name: String, handled: bool },
}

impl GstQuery {
    pub fn new_caps(filter: Option<GstCaps>) -> Self {
        Self::Caps {
            filter,
            result: None,
        }
    }

    pub fn new_allocation(caps: Option<GstCaps>, need_pool: bool) -> Self {
        Self::Allocation {
            caps,
            need_pool,
            pools: Vec::new(),
            metas: Vec::new(),
        }
    }
}

/// Video frame buffer delivered to the sink (`GstBuffer` wrapping a `VlcFrame`).
#[derive(Debug, Clone, PartialEq)]
pub struct GstBuffer {
    pub frame: VlcFrame,
    pub offset: u64,
}

impl GstBuffer {
    pub fn from_frame(frame: VlcFrame) -> Self {
        Self { frame, offset: 0 }
    }

    pub fn with_pts(data: Vec<u8>, pts: VlcTick) -> Self {
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        Self { frame, offset: 0 }
    }
}

/// Property value passed to `set_property` / returned by `get_property`.
#[derive(Debug, Clone, PartialEq)]
pub enum GstPropertyValue {
    Bool(bool),
    Allocator(Option<Arc<GstVlcPicturePlaneAllocator>>),
    InvalidAllocator(String),
    DecoderId(Option<usize>),
    Vlc(VlcValue),
}

/// Callback invoked when caps are negotiated in `set_caps`.
pub type NewCapsCallback = Box<dyn FnMut(&GstCaps, &GstVideoInfo, Option<usize>) -> bool + Send>;

/// Callback invoked for `"new-buffer"` signal in `chain` (`render`).
pub type NewBufferCallback = Box<dyn FnMut(&GstBuffer) + Send>;

/// Pure-Rust representation of `GstVlcVideoSink` (`struct _GstVlcVideoSink`).
pub struct GstVlcVideoSink {
    sync: bool,
    b_use_pool: bool,
    p_allocator: Option<Arc<GstVlcPicturePlaneAllocator>>,
    vinfo: GstVideoInfo,
    p_dec: Option<usize>,
    new_caps: Option<NewCapsCallback>,
    new_buffer: Option<NewBufferCallback>,
    errors: Vec<String>,
    finalized: bool,
}

impl Default for GstVlcVideoSink {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for GstVlcVideoSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GstVlcVideoSink")
            .field("sync", &self.sync)
            .field("b_use_pool", &self.b_use_pool)
            .field("p_allocator", &self.p_allocator)
            .field("vinfo", &self.vinfo)
            .field("p_dec", &self.p_dec)
            .field("has_new_caps", &self.new_caps.is_some())
            .field("has_new_buffer", &self.new_buffer.is_some())
            .field("errors", &self.errors)
            .field("finalized", &self.finalized)
            .finish()
    }
}

impl GstVlcVideoSink {
    /// Initializes a new sink matching `gst_vlc_video_sink_init`:
    /// `b_use_pool = false` and `gst_base_sink_set_sync(..., false)`.
    pub fn new() -> Self {
        Self {
            sync: false,
            b_use_pool: false,
            p_allocator: None,
            vinfo: GstVideoInfo::default(),
            p_dec: None,
            new_caps: None,
            new_buffer: None,
            errors: Vec::new(),
            finalized: false,
        }
    }

    /// Returns whether base-sink clock sync is enabled.
    pub fn sync(&self) -> bool {
        self.sync
    }

    /// Mirrors `gst_base_sink_set_sync`.
    pub fn set_sync(&mut self, sync: bool) {
        self.sync = sync;
    }

    /// Returns whether downstream VLC video pool allocation is enabled.
    pub fn use_pool(&self) -> bool {
        self.b_use_pool
    }

    /// Returns the attached `GstVlcPicturePlaneAllocator`, if any.
    pub fn allocator(&self) -> Option<&Arc<GstVlcPicturePlaneAllocator>> {
        self.p_allocator.as_ref()
    }

    /// Returns the most recently negotiated `GstVideoInfo`.
    pub fn video_info(&self) -> &GstVideoInfo {
        &self.vinfo
    }

    /// Returns the opaque VLC `decoder_t*` handle (`p_dec`).
    pub fn decoder_id(&self) -> Option<usize> {
        self.p_dec
    }

    /// Returns recorded `msg_Err` diagnostics.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Returns `true` if `finalize` has been called.
    pub fn is_finalized(&self) -> bool {
        self.finalized
    }

    /// Installs the native `new_caps` callback used in `gst_vlc_video_sink_setcaps`.
    pub fn set_new_caps_callback<F>(&mut self, callback: F)
    where
        F: FnMut(&GstCaps, &GstVideoInfo, Option<usize>) -> bool + Send + 'static,
    {
        self.new_caps = Some(Box::new(callback));
    }

    /// Installs the `"new-buffer"` signal handler invoked in `gst_vlc_video_sink_chain`.
    pub fn set_new_buffer_callback<F>(&mut self, callback: F)
    where
        F: FnMut(&GstBuffer) + Send + 'static,
    {
        self.new_buffer = Some(Box::new(callback));
    }

    /// Mirrors `gst_vlc_video_sink_setcaps`:
    /// parses `GstVideoInfo` from `caps`, updates `self.vinfo`, and invokes
    /// the registered `new_caps` callback.
    pub fn set_caps(&mut self, caps: &GstCaps) -> bool {
        let Some(info) = gst_video_info_from_caps(caps) else {
            return false;
        };

        self.vinfo = info;

        let mut cb = self.new_caps.take();
        let ret = match cb.as_mut() {
            Some(f) => f(caps, &self.vinfo, self.p_dec),
            None => false,
        };
        self.new_caps = cb;
        ret
    }

    /// Mirrors `gst_vlc_video_sink_create_pool`.
    pub fn create_pool(
        &self,
        caps: &GstCaps,
        size: usize,
        min_buffers: u32,
    ) -> Option<GstVlcVideoPool> {
        let mut pool = GstVlcVideoPool::new(self.p_allocator.clone(), self.p_dec);
        pool.set_params(caps.clone(), size, min_buffers, 0);
        if !pool.set_config() {
            return None;
        }
        Some(pool)
    }

    /// Mirrors `gst_vlc_video_sink_propose_allocation`.
    pub fn propose_allocation(&mut self, query: &mut GstQuery) -> bool {
        let GstQuery::Allocation {
            caps,
            need_pool,
            pools,
            metas,
        } = query
        else {
            return false;
        };

        let Some(caps_ref) = caps.as_ref() else {
            self.errors.push("no caps in allocation query".to_string());
            return false;
        };

        if self.b_use_pool && *need_pool {
            let Some(info) = gst_video_info_from_caps(caps_ref) else {
                self.errors
                    .push("invalid caps in allocation query".to_string());
                return false;
            };

            let Some(pool) =
                self.create_pool(caps_ref, info.size, GST_VLC_VIDEO_SINK_MIN_POOL_BUFFERS)
            else {
                self.errors.push("failed to create the pool".to_string());
                return false;
            };

            let pool_size = pool.info.size;
            pools.push(GstAllocationPoolEntry {
                pool,
                size: pool_size,
                min_buffers: GST_VLC_VIDEO_SINK_MIN_POOL_BUFFERS,
                max_buffers: 0,
            });
        }

        metas.push(GST_VIDEO_META_API_TYPE.to_string());
        true
    }

    /// Mirrors `gst_vlc_video_sink_query`.
    pub fn query(&self, query: &mut GstQuery) -> bool {
        match query {
            GstQuery::Caps { .. } => gst_vlc_video_sink_query_caps(query),
            GstQuery::Allocation { .. } => false,
            GstQuery::Other { handled, .. } => *handled,
        }
    }

    /// Mirrors `gst_vlc_video_sink_chain` (`render`): emits `"new-buffer"`.
    pub fn chain(&mut self, buffer: &GstBuffer) -> GstFlowReturn {
        let mut cb = self.new_buffer.take();
        if let Some(f) = cb.as_mut() {
            f(buffer);
        }
        self.new_buffer = cb;
        GstFlowReturn::Ok
    }

    /// Mirrors `gst_vlc_video_sink_set_property`.
    pub fn set_property(&mut self, prop_id: PropertyId, value: GstPropertyValue) {
        match prop_id {
            PropertyId::Allocator => match value {
                GstPropertyValue::Allocator(Some(alloc))
                    if alloc.is_vlc_picture_plane_allocator() =>
                {
                    self.p_allocator = Some(alloc);
                }
                GstPropertyValue::Allocator(_) | GstPropertyValue::InvalidAllocator(_) => {
                    self.errors.push("Invalid Allocator set".to_string());
                }
                _ => {
                    self.errors.push("Invalid Allocator set".to_string());
                }
            },
            PropertyId::Id => match value {
                GstPropertyValue::DecoderId(id) => self.p_dec = id,
                GstPropertyValue::Vlc(VlcValue::Int(id)) if id >= 0 => {
                    self.p_dec = Some(id as usize);
                }
                _ => {}
            },
            PropertyId::UsePool => match value {
                GstPropertyValue::Bool(b) | GstPropertyValue::Vlc(VlcValue::Bool(b)) => {
                    self.b_use_pool = b;
                }
                _ => {}
            },
            PropertyId::Prop0 => {}
        }
    }

    /// Mirrors `gst_vlc_video_sink_get_property`.
    /// Note: `PROP_ID` is write-only in `gstvlcvideosink.c`, so querying it
    /// returns `None` (matching the C `switch` fallthrough to `default: break;`).
    pub fn get_property(&self, prop_id: PropertyId) -> Option<GstPropertyValue> {
        match prop_id {
            PropertyId::Allocator => Some(GstPropertyValue::Allocator(self.p_allocator.clone())),
            PropertyId::UsePool => Some(GstPropertyValue::Bool(self.b_use_pool)),
            PropertyId::Id | PropertyId::Prop0 => None,
        }
    }

    /// Mirrors `gst_vlc_video_sink_finalize`: releases `p_allocator`.
    pub fn finalize(&mut self) {
        self.p_allocator = None;
        self.finalized = true;
    }
}

/// Mirrors `gst_vlc_video_sink_query_caps`:
/// normalizes query caps and strips any structure whose `"format"` string is
/// unknown to VLC (`gst_vlc_to_map_format(psz_fourcc) == VLC_CODEC_UNKNOWN`).
/// Structures without a `"format"` field are preserved.
pub fn gst_vlc_video_sink_query_caps(query: &mut GstQuery) -> bool {
    let GstQuery::Caps { filter, result } = query else {
        return false;
    };

    let Some(query_caps) = filter.as_ref() else {
        return false;
    };

    let mut normalized = query_caps.normalize();
    let mut i = 0;
    while i < normalized.get_size() {
        let should_remove = normalized
            .get_structure(i)
            .and_then(|s| s.get_string("format"))
            .is_some_and(|fourcc| gst_vlc_to_map_format(fourcc) == VLC_CODEC_UNKNOWN);

        if should_remove {
            normalized.remove_structure(i);
        } else {
            i += 1;
        }
    }

    *result = Some(normalized);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_template_and_init_defaults() {
        let tmpl = gst_vlc_video_sink_sink_template();
        assert_eq!(tmpl.name_template, "sink");
        assert_eq!(tmpl.direction, GstPadDirection::Sink);
        assert_eq!(tmpl.presence, GstPadPresence::Always);
        assert!(tmpl.static_caps.contains("video/x-raw"));

        let meta = gst_vlc_video_sink_metadata();
        assert_eq!(meta.longname, "VLC Video Sink");
        assert_eq!(meta.classification, "Sink/Video");

        let specs = gst_vlc_video_sink_property_specs();
        assert_eq!(specs[0].name, "use-pool");
        assert!(specs[2].flags.contains(GstParamFlags::WRITABLE));
        assert!(!specs[2].flags.contains(GstParamFlags::READABLE));

        let sink = GstVlcVideoSink::new();
        assert!(!sink.sync());
        assert!(!sink.use_pool());
        assert!(sink.allocator().is_none());
    }

    #[test]
    fn query_caps_filters_unsupported_formats_and_keeps_untagged() {
        let mut s_list = GstStructure::new("video/x-raw");
        s_list.set_string_list(
            "format",
            vec![
                "I420".to_string(),
                "UNKNOWN_FMT".to_string(),
                "I420_10LE".to_string(),
            ],
        );
        let s_no_fmt = GstStructure::new("video/x-raw");
        let mut query = GstQuery::new_caps(Some(GstCaps::from_structures(vec![s_list, s_no_fmt])));

        assert!(gst_vlc_video_sink_query_caps(&mut query));
        let GstQuery::Caps { result: Some(res), .. } = query else {
            panic!("expected caps result");
        };
        assert_eq!(res.get_size(), 3);
        assert_eq!(
            res.get_structure(0).and_then(|s| s.get_string("format")),
            Some("I420")
        );
        assert_eq!(
            res.get_structure(1).and_then(|s| s.get_string("format")),
            Some("I420_10LE")
        );
        assert_eq!(
            res.get_structure(2).and_then(|s| s.get_string("format")),
            None
        );

        let mut empty_query = GstQuery::new_caps(None);
        assert!(!gst_vlc_video_sink_query_caps(&mut empty_query));
    }

    #[test]
    fn properties_setcaps_and_propose_allocation_lifecycle() {
        let mut sink = GstVlcVideoSink::new();
        sink.set_property(PropertyId::Id, GstPropertyValue::DecoderId(Some(42)));
        assert_eq!(sink.decoder_id(), Some(42));
        assert!(sink.get_property(PropertyId::Id).is_none());

        sink.set_property(
            PropertyId::Allocator,
            GstPropertyValue::InvalidAllocator("bad".to_string()),
        );
        assert_eq!(sink.errors(), &["Invalid Allocator set"]);

        let alloc = Arc::new(GstVlcPicturePlaneAllocator::new(Some(42)));
        sink.set_property(PropertyId::Allocator, GstPropertyValue::Allocator(Some(alloc)));
        sink.set_property(PropertyId::UsePool, GstPropertyValue::Bool(true));
        assert_eq!(
            sink.get_property(PropertyId::UsePool),
            Some(GstPropertyValue::Bool(true))
        );

        let caps = GstCaps::from_structure(GstStructure::new_video_raw(
            "I420",
            640,
            480,
            VlcRational::new(30, 1),
        ));

        sink.set_new_caps_callback(|_caps, info, dec| {
            info.width == 640 && info.height == 480 && dec == Some(42)
        });
        assert!(sink.set_caps(&caps));
        assert_eq!(sink.video_info().size, 640 * 480 * 3 / 2);

        let mut alloc_query = GstQuery::new_allocation(Some(caps), true);
        assert!(sink.propose_allocation(&mut alloc_query));
        let GstQuery::Allocation { pools, metas, .. } = alloc_query else {
            panic!("expected allocation query");
        };
        assert_eq!(pools.len(), 1);
        assert_eq!(pools[0].min_buffers, GST_VLC_VIDEO_SINK_MIN_POOL_BUFFERS);
        assert_eq!(pools[0].size, 640 * 480 * 3 / 2);
        assert_eq!(metas, vec![GST_VIDEO_META_API_TYPE.to_string()]);

        sink.finalize();
        assert!(sink.is_finalized());
        assert!(sink.allocator().is_none());
    }

    #[test]
    fn chain_emits_new_buffer_and_allocation_errors_are_recorded() {
        let mut sink = GstVlcVideoSink::new();
        let seen_pts = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_clone = Arc::clone(&seen_pts);
        sink.set_new_buffer_callback(move |buf| {
            seen_clone.lock().expect("lock").push(buf.frame.pts);
        });

        let expected_pts = vlc_tick_from_ms(120);
        let buf = GstBuffer::with_pts(vec![1, 2, 3, 4], expected_pts);
        assert_eq!(sink.chain(&buf), GstFlowReturn::Ok);
        assert_eq!(&*seen_pts.lock().expect("lock"), &[expected_pts]);

        let mut no_caps_query = GstQuery::new_allocation(None, true);
        assert!(!sink.propose_allocation(&mut no_caps_query));
        assert_eq!(sink.errors().last().map(String::as_str), Some("no caps in allocation query"));

        sink.set_property(PropertyId::UsePool, GstPropertyValue::Bool(true));
        let bad_caps = GstCaps::from_structure(GstStructure::new_video_raw(
            "NOT_A_FORMAT",
            640,
            480,
            VlcRational::new(30, 1),
        ));
        let mut bad_caps_query = GstQuery::new_allocation(Some(bad_caps), true);
        assert!(!sink.propose_allocation(&mut bad_caps_query));
        assert_eq!(
            sink.errors().last().map(String::as_str),
            Some("invalid caps in allocation query")
        );
    }
}
