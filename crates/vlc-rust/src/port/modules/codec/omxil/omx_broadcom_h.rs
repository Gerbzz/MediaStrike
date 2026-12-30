//! Broadcom OpenMAX IL extension types, constants, and helpers.
//!
//! Ported from `videolan/vlc` upstream file:
//! `modules/codec/omxil/OMX_Broadcom.h`
//!
//! Upstream provenance:
//! - Copyright (c) 2012, Broadcom Europe Ltd (BSD-3-Clause)
//! - Distributed within `videolan/vlc` under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! This module is 100% safe, self-contained pure Rust (`edition = "2024"`) using
//! only `std` and `crate::prelude::*`. Variable-length C trailing `[1]` arrays are
//! represented safely as `Vec<T>`, opaque pointer/handle fields as `OmxPtr`, and
//! C function pointer tables as `Option<fn() -> OmxPtr>`.

use std::fmt;

use crate::prelude::*;

// ============================================================================
// Core OpenMAX IL Base Primitives (Self-Contained Subset)
// ============================================================================

/// OpenMAX IL boolean type (`OMX_BOOL`).
pub type OmxBool = bool;
pub const OMX_FALSE: OmxBool = false;
pub const OMX_TRUE: OmxBool = true;

/// Wildcard port/channel index (`OMX_ALL` in `OMX_Types.h`).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// Opaque handle/address placeholder replacing C `OMX_PTR` / `void*` in safe Rust.
pub type OmxPtr = usize;

/// Opaque handle for an allocated buffer address (`OMX_BUFFERADDRESSHANDLETYPE`).
pub type OmxBufferAddressHandle = usize;

/// Opaque handle for a Broadcom VideoCore image pool (`OMX_BRCM_POOL_T*`).
pub type OmxBrcmPoolHandle = usize;

/// Opaque handle for a Broadcom IL FIFO (`struct _IL_FIFO_T*`).
pub type OmxIlFifoHandle = usize;

/// OpenMAX IL timestamp type in microseconds (`OMX_TICKS`).
pub type OmxTicks = i64;

/// Number of OMX ticks per second (`OMX_TICKS_PER_SECOND`).
pub const OMX_TICKS_PER_SECOND: i64 = 1_000_000;

/// Reserved base index for Khronos Standard Extensions (`OMX_IndexKhronosExtensions`).
pub const OMX_INDEX_KHRONOS_EXTENSIONS: u32 = 0x6F00_0000;
/// Reserved base index for Vendor Extensions (`OMX_IndexVendorStartUnused`).
pub const OMX_INDEX_VENDOR_START_UNUSED: u32 = 0x7F00_0000;
/// Maximum index value (`OMX_IndexMax`).
pub const OMX_INDEX_MAX: u32 = 0x7FFF_FFFF;

/// Tunnel flag indicating read-only input buffers (`OMX_PORTTUNNELFLAG_READONLY`).
pub const OMX_PORTTUNNELFLAG_READONLY: u32 = 0x0000_0001;

/// OpenMAX IL parameter/config index identifier (`OMX_INDEXTYPE`).
pub type OmxIndexType = u32;

/// OpenMAX IL structure version (`OMX_VERSIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVersion {
    pub version_major: u8,
    pub version_minor: u8,
    pub revision: u8,
    pub step: u8,
}

impl OmxVersion {
    /// OpenMAX IL 1.1.2 standard structure version.
    pub const V1_1_2: Self = Self {
        version_major: 1,
        version_minor: 1,
        revision: 2,
        step: 0,
    };

    pub const fn new(version_major: u8, version_minor: u8, revision: u8, step: u8) -> Self {
        Self {
            version_major,
            version_minor,
            revision,
            step,
        }
    }

    pub const fn to_u32(self) -> u32 {
        u32::from_le_bytes([
            self.version_major,
            self.version_minor,
            self.revision,
            self.step,
        ])
    }

    pub const fn from_u32(raw: u32) -> Self {
        let [version_major, version_minor, revision, step] = raw.to_le_bytes();
        Self {
            version_major,
            version_minor,
            revision,
            step,
        }
    }
}

/// Macro generating `TryFrom<u32>` and `From<Enum> for u32` for `#[repr(u32)]` enums.
macro_rules! omx_enum_u32 {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($(#[$vmeta:meta])* $variant:ident = $val:expr),+ $(,)? }) => {
        $(#[$meta])*
        #[repr(u32)]
        #[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
        $vis enum $name {
            $($(#[$vmeta])* $variant = $val),+
        }

        impl From<$name> for u32 {
            #[inline]
            fn from(value: $name) -> Self {
                value as u32
            }
        }

        impl TryFrom<u32> for $name {
            type Error = VlcError;

            fn try_from(value: u32) -> VlcResult<Self> {
                $(
                    if value == Self::$variant as u32 {
                        return Ok(Self::$variant);
                    }
                )+
                Err(VlcError::InvalidArg(format!(
                    "invalid {} value: 0x{:08x}",
                    stringify!($name),
                    value
                )))
            }
        }
    };
}

/// Uncompressed color format identifier (`OMX_COLOR_FORMATTYPE`).
///
/// Represented as a transparent `u32` wrapper so vendor-specific formats
/// (such as `OMX_COLOR_FormatBRCMEGL`) can be represented alongside standard
/// Khronos formats.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxColorFormat(pub u32);

impl OmxColorFormat {
    pub const UNUSED: Self = Self(0);
    pub const MONOCHROME: Self = Self(1);
    pub const RGB332_8BIT: Self = Self(2);
    pub const RGB444_12BIT: Self = Self(3);
    pub const ARGB4444_16BIT: Self = Self(4);
    pub const ARGB1555_16BIT: Self = Self(5);
    pub const RGB565_16BIT: Self = Self(6);
    pub const BGR565_16BIT: Self = Self(7);
    pub const RGB666_18BIT: Self = Self(8);
    pub const ARGB1665_18BIT: Self = Self(9);
    pub const ARGB1666_19BIT: Self = Self(10);
    pub const RGB888_24BIT: Self = Self(11);
    pub const BGR888_24BIT: Self = Self(12);
    pub const ARGB1887_24BIT: Self = Self(13);
    pub const ARGB1888_25BIT: Self = Self(14);
    pub const BGRA8888_32BIT: Self = Self(15);
    pub const ARGB8888_32BIT: Self = Self(16);
    pub const YUV411_PLANAR: Self = Self(17);
    pub const YUV411_PACKED_PLANAR: Self = Self(18);
    pub const YUV420_PLANAR: Self = Self(19);
    pub const YUV420_PACKED_PLANAR: Self = Self(20);
    pub const YUV420_SEMI_PLANAR: Self = Self(21);
    pub const YUV422_PLANAR: Self = Self(22);
    pub const YUV422_PACKED_PLANAR: Self = Self(23);
    pub const YUV422_SEMI_PLANAR: Self = Self(24);
    pub const Y_CB_Y_CR: Self = Self(25);
    pub const Y_CR_Y_CB: Self = Self(26);
    pub const CB_Y_CR_Y: Self = Self(27);
    pub const CR_Y_CB_Y: Self = Self(28);
    pub const YUV444_INTERLEAVED: Self = Self(29);
    pub const RAW_BAYER_8BIT: Self = Self(30);
    pub const RAW_BAYER_10BIT: Self = Self(31);
    pub const RAW_BAYER_8BIT_COMPRESSED: Self = Self(32);
    pub const L2: Self = Self(33);
    pub const L4: Self = Self(34);
    pub const L8: Self = Self(35);
    pub const L16: Self = Self(36);
    pub const L24: Self = Self(37);
    pub const L32: Self = Self(38);
    pub const YUV420_PACKED_SEMI_PLANAR: Self = Self(39);
    pub const YUV422_PACKED_SEMI_PLANAR: Self = Self(40);
    pub const BGR666_18BIT: Self = Self(41);
    pub const ARGB6666_24BIT: Self = Self(42);
    pub const ABGR6666_24BIT: Self = Self(43);
    pub const KHRONOS_EXTENSIONS: Self = Self(0x6F00_0000);
    pub const VENDOR_START_UNUSED: Self = Self(0x7F00_0000);
    pub const MAX: Self = Self(0x7FFF_FFFF);
}

/// Image filter identifier (`OMX_IMAGEFILTERTYPE`).
///
/// Represented as a transparent `u32` wrapper to accommodate both standard
/// Khronos filters and Broadcom vendor filter extensions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxImageFilter(pub u32);

impl OmxImageFilter {
    pub const NONE: Self = Self(0);
    pub const NOISE: Self = Self(1);
    pub const EMBOSS: Self = Self(2);
    pub const NEGATIVE: Self = Self(3);
    pub const SKETCH: Self = Self(4);
    pub const OIL_PAINT: Self = Self(5);
    pub const HATCH: Self = Self(6);
    pub const GPEN: Self = Self(7);
    pub const ANTIALIAS: Self = Self(8);
    pub const DE_RING: Self = Self(9);
    pub const SOLARIZE: Self = Self(10);
    pub const KHRONOS_EXTENSIONS: Self = Self(0x6F00_0000);
    pub const VENDOR_START_UNUSED: Self = Self(0x7F00_0000);
    pub const MAX: Self = Self(0x7FFF_FFFF);
}

omx_enum_u32! {
    /// Port buffer supplier preference (`OMX_BUFFERSUPPLIERTYPE`).
    pub enum OmxBufferSupplier {
        Unspecified = 0x0,
        Input = 0x1,
        Output = 0x2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxBufferSupplier {
    fn default() -> Self {
        Self::Unspecified
    }
}

/// Tunnel setup descriptor (`OMX_TUNNELSETUPTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxTunnelSetup {
    pub tunnel_flags: u32,
    pub supplier: OmxBufferSupplier,
}

omx_enum_u32! {
    /// H.264/AVC profile types (`OMX_VIDEO_AVCPROFILETYPE`).
    pub enum OmxVideoAvcProfile {
        Baseline = 0x01,
        Main = 0x02,
        Extended = 0x04,
        High = 0x08,
        High10 = 0x10,
        High422 = 0x20,
        High444 = 0x40,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxVideoAvcProfile {
    fn default() -> Self {
        Self::Baseline
    }
}

omx_enum_u32! {
    /// H.264/AVC level types (`OMX_VIDEO_AVCLEVELTYPE`).
    pub enum OmxVideoAvcLevel {
        Level1 = 0x01,
        Level1b = 0x02,
        Level11 = 0x04,
        Level12 = 0x08,
        Level13 = 0x10,
        Level2 = 0x20,
        Level21 = 0x40,
        Level22 = 0x80,
        Level3 = 0x100,
        Level31 = 0x200,
        Level32 = 0x400,
        Level4 = 0x800,
        Level41 = 0x1000,
        Level42 = 0x2000,
        Level5 = 0x4000,
        Level51 = 0x8000,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxVideoAvcLevel {
    fn default() -> Self {
        Self::Level1
    }
}

omx_enum_u32! {
    /// AVC loop filter modes (`OMX_VIDEO_AVCLOOPFILTERTYPE`).
    pub enum OmxVideoAvcLoopFilter {
        Enable = 0,
        Disable = 1,
        DisableSliceBoundary = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxVideoAvcLoopFilter {
    fn default() -> Self {
        Self::Enable
    }
}

/// AVC parameters (`OMX_VIDEO_PARAM_AVCTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVideoParamAvc {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub slice_header_spacing: u32,
    pub p_frames: u32,
    pub b_frames: u32,
    pub use_hadamard: OmxBool,
    pub ref_frames: u32,
    pub ref_idx_10_active_minus1: u32,
    pub ref_idx_11_active_minus1: u32,
    pub enable_uep: OmxBool,
    pub enable_fmo: OmxBool,
    pub enable_aso: OmxBool,
    pub enable_rs: OmxBool,
    pub profile: OmxVideoAvcProfile,
    pub level: OmxVideoAvcLevel,
    pub allowed_picture_types: u32,
    pub frame_mbs_only: OmxBool,
    pub mbaff: OmxBool,
    pub entropy_coding_cabac: OmxBool,
    pub weighted_p_prediction: OmxBool,
    pub weighted_biprediction_mode: u32,
    pub const_ipred: OmxBool,
    pub direct_8x8_inference: OmxBool,
    pub direct_spatial_temporal: OmxBool,
    pub cabac_init_idc: u32,
    pub loop_filter_mode: OmxVideoAvcLoopFilter,
}

// ============================================================================
// Broadcom Buffer Flags & Tick Helpers (`OMX_Broadcom.h`)
// ============================================================================

/// Marks the buffer timestamp as unknown (`OMX_BUFFERFLAG_TIME_UNKNOWN`).
pub const OMX_BUFFERFLAG_TIME_UNKNOWN: u32 = 0x0000_0100;

/// Marks the buffer as the snapshot preview image from a still capture (`OMX_BUFFERFLAG_CAPTURE_PREVIEW`).
pub const OMX_BUFFERFLAG_CAPTURE_PREVIEW: u32 = 0x0000_0200;

/// Marks the end of a NAL unit produced by a video encoder (`OMX_BUFFERFLAG_ENDOFNAL`).
pub const OMX_BUFFERFLAG_ENDOFNAL: u32 = 0x0000_0400;

/// Marks `pBuffer` as containing a fragment list instead of the actual buffer (`OMX_BUFFERFLAG_FRAGMENTLIST`).
pub const OMX_BUFFERFLAG_FRAGMENTLIST: u32 = 0x0000_0800;

/// Marks the start of a new sequence of data following any seek operation (`OMX_BUFFERFLAG_DISCONTINUITY`).
pub const OMX_BUFFERFLAG_DISCONTINUITY: u32 = 0x0000_1000;

/// Marks codec-specific side information (e.g., H.264 encoder distortion estimate) (`OMX_BUFFERFLAG_CODECSIDEINFO`).
pub const OMX_BUFFERFLAG_CODECSIDEINFO: u32 = 0x0000_2000;

/// Two-part 64-bit tick representation used when `OMX_SKIP64BIT` is defined.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxTicksSplit {
    pub low_part: u32,
    pub high_part: u32,
}

/// Convert a signed 64-bit integer to `OmxTicks` (`omx_ticks_from_s64`).
#[inline]
pub const fn omx_ticks_from_s64(s: i64) -> OmxTicks {
    s
}

/// Convert `OmxTicks` to a signed 64-bit integer (`omx_ticks_to_s64`).
#[inline]
pub const fn omx_ticks_to_s64(t: OmxTicks) -> i64 {
    t
}

/// Convert a signed 64-bit integer to `OmxTicksSplit` (`OMX_SKIP64BIT` variant).
#[inline]
pub const fn omx_ticks_split_from_s64(s: i64) -> OmxTicksSplit {
    OmxTicksSplit {
        low_part: s as u32,
        high_part: (s >> 32) as u32,
    }
}

/// Convert `OmxTicksSplit` back to a signed 64-bit integer (`OMX_SKIP64BIT` variant).
#[inline]
pub const fn omx_ticks_split_to_s64(t: OmxTicksSplit) -> i64 {
    ((t.low_part as u64) | ((t.high_part as u64) << 32)) as i64
}

/// Convert an `OmxTicks` microsecond timestamp into a VLC tick (`VLC_TICK_0 + t`).
#[inline]
pub const fn omx_ticks_to_vlc_tick(t: OmxTicks) -> VlcTick {
    VLC_TICK_0.saturating_add(t)
}

/// Convert a VLC tick back to `OmxTicks` (returns `None` for `VLC_TICK_INVALID`).
#[inline]
pub const fn vlc_tick_to_omx_ticks(tick: VlcTick) -> Option<OmxTicks> {
    if tick == VLC_TICK_INVALID {
        None
    } else {
        Some(tick.saturating_sub(VLC_TICK_0))
    }
}

// ============================================================================
// Fixed-Point & C-String Helpers
// ============================================================================

/// Convert an unsigned Q16.16 fixed-point number to `f64`.
#[inline]
pub fn q16_u32_to_f64(q16: u32) -> f64 {
    q16 as f64 / 65536.0
}

/// Convert a signed Q16.16 fixed-point number to `f64`.
#[inline]
pub fn q16_i32_to_f64(q16: i32) -> f64 {
    q16 as f64 / 65536.0
}

/// Convert a non-negative `f64` to unsigned Q16.16 fixed-point, clamping to `u32::MAX`.
#[inline]
pub fn f64_to_q16_u32(val: f64) -> u32 {
    if !val.is_finite() || val <= 0.0 {
        0
    } else {
        let scaled = (val * 65536.0).round();
        if scaled >= u32::MAX as f64 {
            u32::MAX
        } else {
            scaled as u32
        }
    }
}

/// Convert a Q16.16 framerate into a `VlcRational` (`q16 / 65536`).
#[inline]
pub const fn q16_framerate_to_rational(q16: u32) -> VlcRational {
    VlcRational::new(q16, 65536)
}

/// Extract a NUL-terminated UTF-8 string slice from a fixed-size C byte buffer.
pub fn read_c_str(buf: &[u8]) -> Result<&str, std::str::Utf8Error> {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    std::str::from_utf8(&buf[..end])
}

/// Copy a string into a fixed-size C byte buffer, NUL-terminating and zero-padding.
/// Returns `VlcError::InvalidArg` if `s` exceeds `buf.len() - 1` bytes.
pub fn write_c_str(buf: &mut [u8], s: &str) -> VlcResult<()> {
    if buf.is_empty() {
        return Err(VlcError::InvalidArg("target buffer is empty".into()));
    }
    let bytes = s.as_bytes();
    if bytes.len() >= buf.len() {
        return Err(VlcError::InvalidArg(format!(
            "string length {} does not fit in {}-byte NUL-terminated buffer",
            bytes.len(),
            buf.len()
        )));
    }
    buf.fill(0);
    buf[..bytes.len()].copy_from_slice(bytes);
    Ok(())
}

// ============================================================================
// Broadcom Buffer Fragment & JPEG Scaling
// ============================================================================

/// Buffer fragment descriptor (`OMX_BUFFERFRAGMENTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBufferFragment {
    pub buffer: OmxPtr,
    pub len: u32,
}

/// JPEG quality table setting (`OMX_PARAM_IJGSCALINGTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamIjgScaling {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enabled: OmxBool,
}

// ============================================================================
// Display Region Types (`OMX_IndexConfigDisplayRegion`)
// ============================================================================

omx_enum_u32! {
    /// Display rotation/mirroring transform (`OMX_DISPLAYTRANSFORMTYPE`).
    pub enum OmxDisplayTransform {
        Rot0 = 0,
        MirrorRot0 = 1,
        MirrorRot180 = 2,
        Rot180 = 3,
        MirrorRot90 = 4,
        Rot270 = 5,
        Rot90 = 6,
        MirrorRot270 = 7,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxDisplayTransform {
    fn default() -> Self {
        Self::Rot0
    }
}

/// Display rectangle (`OMX_DISPLAYRECTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxDisplayRect {
    pub x_offset: i16,
    pub y_offset: i16,
    pub width: i16,
    pub height: i16,
}

omx_enum_u32! {
    /// Display aspect scaling mode (`OMX_DISPLAYMODETYPE`).
    pub enum OmxDisplayMode {
        Fill = 0,
        Letterbox = 1,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxDisplayMode {
    fn default() -> Self {
        Self::Fill
    }
}

/// Bitfield specifying which fields in [`OmxConfigDisplayRegion`] are set (`OMX_DISPLAYSETTYPE`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxDisplaySet(pub u32);

impl OmxDisplaySet {
    pub const NONE: Self = Self(0);
    pub const NUM: Self = Self(1);
    pub const FULLSCREEN: Self = Self(2);
    pub const TRANSFORM: Self = Self(4);
    pub const DEST_RECT: Self = Self(8);
    pub const SRC_RECT: Self = Self(0x10);
    pub const MODE: Self = Self(0x20);
    pub const PIXEL: Self = Self(0x40);
    pub const NOASPECT: Self = Self(0x80);
    pub const LAYER: Self = Self(0x100);
    pub const COPYPROTECT: Self = Self(0x200);
    pub const ALPHA: Self = Self(0x400);
    pub const DUMMY: Self = Self(0x7FFF_FFFF);

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl fmt::Debug for OmxDisplaySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OmxDisplaySet(0x{:08x})", self.0)
    }
}

/// Output display device and region configuration (`OMX_CONFIG_DISPLAYREGIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigDisplayRegion {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub set: OmxDisplaySet,
    pub num: u32,
    pub fullscreen: OmxBool,
    pub transform: OmxDisplayTransform,
    pub dest_rect: OmxDisplayRect,
    pub src_rect: OmxDisplayRect,
    pub noaspect: OmxBool,
    pub mode: OmxDisplayMode,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub layer: i32,
    pub copyprotect_required: OmxBool,
    pub alpha: u32,
    pub wfc_context_width: u32,
    pub wfc_context_height: u32,
}

// ============================================================================
// Synthetic Source & Resize Types
// ============================================================================

omx_enum_u32! {
    /// Synthetic test image pattern (`OMX_SOURCETYPE`).
    pub enum OmxSourceType {
        White = 0,
        Black = 1,
        Diagonal = 2,
        Noise = 3,
        Random = 4,
        Colour = 5,
        Blocks = 6,
        Swirly = 7,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxSourceType {
    fn default() -> Self {
        Self::White
    }
}

/// Source image configuration (`OMX_PARAM_SOURCETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamSource {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub source_type: OmxSourceType,
    pub param: u32,
    pub frame_count: u32,
    /// Frame rate in Q16.16 fixed-point format.
    pub frame_rate_q16: u32,
}

/// Random number generator seed state for `OmxSourceType::Random` (`OMX_PARAM_SOURCESEEDTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamSourceSeed {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub data: [u16; 16],
}

omx_enum_u32! {
    /// Image resize mode (`OMX_RESIZEMODETYPE`).
    pub enum OmxResizeMode {
        None = 0,
        Crop = 1,
        Box = 2,
        Bytes = 3,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxResizeMode {
    fn default() -> Self {
        Self::None
    }
}

/// Resize control parameter (`OMX_PARAM_RESIZETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamResize {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxResizeMode,
    pub max_width: u32,
    pub max_height: u32,
    pub max_bytes: u32,
    pub preserve_aspect_ratio: OmxBool,
    pub allow_upscaling: OmxBool,
}

/// Test interface parameter (`OMX_PARAM_TESTINTERFACETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamTestInterface {
    pub size: u32,
    pub version: OmxVersion,
    pub test: OmxBool,
    pub set_extra: OmxBool,
    pub extra: u32,
    pub set_error: OmxBool,
    pub state_error: [OmxBool; 2],
}

// ============================================================================
// Visualisation, Audio, PlayMode, Delivery & Tunnel Types
// ============================================================================

/// Audio visualisation plug-in configuration (`OMX_CONFIG_VISUALISATIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct OmxConfigVisualisation {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub name: [u8; 16],
    pub property: [u8; 64],
}

impl Default for OmxConfigVisualisation {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::default(),
            port_index: 0,
            name: [0; 16],
            property: [0; 64],
        }
    }
}

/// Audio sink destination name (`OMX_CONFIG_BRCMAUDIODESTINATIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmAudioDestination {
    pub size: u32,
    pub version: OmxVersion,
    pub name: [u8; 16],
}

/// Audio capture source name (`OMX_CONFIG_BRCMAUDIOSOURCETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmAudioSource {
    pub size: u32,
    pub version: OmxVersion,
    pub name: [u8; 16],
}

/// Audio mixer downmixing coefficients in 16.16 fixed-point (`OMX_CONFIG_BRCMAUDIODOWNMIXCOEFFICIENTS`).
///
/// Even indices contribute to the left channel and odd indices to the right channel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmAudioDownmixCoefficients {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub coeff: [u32; 16],
}

impl OmxConfigBrcmAudioDownmixCoefficients {
    /// Compute downmixed `(left, right)` stereo samples from up to 8 input channel samples
    /// using the 16.16 fixed-point coefficients (`coeff[0..16]`).
    pub fn downmix_stereo(&self, samples: &[i32; 8]) -> (i32, i32) {
        let mut left_acc: i64 = 0;
        let mut right_acc: i64 = 0;
        for (i, &sample) in samples.iter().enumerate() {
            let l_coeff = self.coeff[i * 2] as i32 as i64;
            let r_coeff = self.coeff[i * 2 + 1] as i32 as i64;
            left_acc = left_acc.saturating_add(l_coeff.saturating_mul(sample as i64));
            right_acc = right_acc.saturating_add(r_coeff.saturating_mul(sample as i64));
        }
        (
            (left_acc >> 16).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            (right_acc >> 16).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        )
    }
}

omx_enum_u32! {
    /// Media extraction playback mode (`OMX_PLAYMODETYPE`).
    pub enum OmxPlayMode {
        Normal = 0,
        FastForward = 1,
        Rewind = 2,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxPlayMode {
    fn default() -> Self {
        Self::Normal
    }
}

/// Play mode configuration (`OMX_CONFIG_PLAYMODETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigPlayMode {
    pub size: u32,
    pub version: OmxVersion,
    pub mode: OmxPlayMode,
}

omx_enum_u32! {
    /// Packet delivery framing mode (`OMX_DELIVERYFORMATTYPE`).
    pub enum OmxDeliveryFormat {
        Stream = 0,
        SinglePacket = 1,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxDeliveryFormat {
    fn default() -> Self {
        Self::Stream
    }
}

/// Delivery format parameter (`OMX_PARAM_DELIVERYFORMATTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamDeliveryFormat {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub format: OmxDeliveryFormat,
}

/// Out-of-band codec configuration (`OMX_PARAM_CODECCONFIGTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCodecConfig {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub codec_config_is_complete: u32,
    pub data: Vec<u8>,
}

/// Safe callback signature for [`OmxParamStillsFunction`].
pub type OmxStillsCallback = fn() -> OmxPtr;

#[inline]
fn opt_stills_cb_eq(a: Option<OmxStillsCallback>, b: Option<OmxStillsCallback>) -> bool {
    match (a, b) {
        (Some(fa), Some(fb)) => std::ptr::fn_addr_eq(fa, fb),
        (None, None) => true,
        _ => false,
    }
}

/// Stills I/O function callbacks (`OMX_PARAM_STILLSFUNCTIONTYPE`).
#[derive(Debug, Copy, Clone, Hash, Default)]
pub struct OmxParamStillsFunction {
    pub size: u32,
    pub version: OmxVersion,
    pub buffer: OmxBool,
    pub open_func: Option<OmxStillsCallback>,
    pub close_func: Option<OmxStillsCallback>,
    pub read_func: Option<OmxStillsCallback>,
    pub seek_func: Option<OmxStillsCallback>,
    pub write_func: Option<OmxStillsCallback>,
}

impl PartialEq for OmxParamStillsFunction {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size
            && self.version == other.version
            && self.buffer == other.buffer
            && opt_stills_cb_eq(self.open_func, other.open_func)
            && opt_stills_cb_eq(self.close_func, other.close_func)
            && opt_stills_cb_eq(self.read_func, other.read_func)
            && opt_stills_cb_eq(self.seek_func, other.seek_func)
            && opt_stills_cb_eq(self.write_func, other.write_func)
    }
}

impl Eq for OmxParamStillsFunction {}

/// Buffer address parameter (`OMX_PARAM_BUFFERADDRESSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBufferAddress {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub alloc_len: u32,
    pub handle: OmxBufferAddressHandle,
}

/// Tunnel setup parameter (`OMX_PARAM_TUNNELSETUPTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamTunnelSetup {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub setup: OmxTunnelSetup,
}

/// Query whether a port is an EGL port (`OMX_PARAM_BRCMPORTEGLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmPortEgl {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub port_is_egl: OmxBool,
}

/// Parameterized image filter settings (`OMX_CONFIG_IMAGEFILTERPARAMSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigImageFilterParams {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub image_filter: OmxImageFilter,
    pub num_params: u32,
    pub params: [u32; 5],
}

/// Video transition plug-in configuration (`OMX_CONFIG_TRANSITIONCONTROLTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct OmxConfigTransitionControl {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub pos_start: u32,
    pub pos_end: u32,
    pub pos_increment: i32,
    pub frame_increment: OmxTicks,
    pub swap_inputs: OmxBool,
    pub name: [u8; 16],
    pub property: [u8; 64],
}

impl Default for OmxConfigTransitionControl {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::default(),
            port_index: 0,
            pos_start: 0,
            pos_end: 0,
            pos_increment: 0,
            frame_increment: 0,
            swap_inputs: false,
            name: [0; 16],
            property: [0; 64],
        }
    }
}

omx_enum_u32! {
    /// Dual-mono channel routing operation (`OMX_AUDIOMONOTRACKOPERATIONSTYPE`).
    pub enum OmxAudioMonoTrackOperations {
        Nop = 0,
        LeftToRight = 1,
        RightToLeft = 2,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxAudioMonoTrackOperations {
    fn default() -> Self {
        Self::Nop
    }
}

/// Dual-mono audio track control (`OMX_CONFIG_AUDIOMONOTRACKCONTROLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigAudioMonoTrackControl {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxAudioMonoTrackOperations,
}

// ============================================================================
// Camera Pools, FIFO, Sensor Modes & Port Statistics
// ============================================================================

omx_enum_u32! {
    /// Camera image pool allocation mode (`OMX_CAMERAIMAGEPOOLINPUTMODETYPE`).
    pub enum OmxCameraImagePoolInputMode {
        OnePool = 0,
        TwoPools = 1,
    }
}

impl Default for OmxCameraImagePoolInputMode {
    fn default() -> Self {
        Self::OnePool
    }
}

/// Camera image pool configuration (`OMX_PARAM_CAMERAIMAGEPOOLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCameraImagePool {
    pub size: u32,
    pub version: OmxVersion,
    pub num_hi_res_video_frames: u32,
    pub hi_res_video_width: u32,
    pub hi_res_video_height: u32,
    pub hi_res_video_type: OmxColorFormat,
    pub num_hi_res_stills_frames: u32,
    pub hi_res_stills_width: u32,
    pub hi_res_stills_height: u32,
    pub hi_res_stills_type: OmxColorFormat,
    pub num_lo_res_frames: u32,
    pub lo_res_width: u32,
    pub lo_res_height: u32,
    pub lo_res_type: OmxColorFormat,
    pub num_snapshot_frames: u32,
    pub snapshot_type: OmxColorFormat,
    pub input_pool_mode: OmxCameraImagePoolInputMode,
    pub num_input_video_frames: u32,
    pub input_video_width: u32,
    pub input_video_height: u32,
    pub input_video_type: OmxColorFormat,
    pub num_input_stills_frames: u32,
    pub input_stills_width: u32,
    pub input_stills_height: u32,
    pub input_stills_type: OmxColorFormat,
}

/// Image pool dimensions (`OMX_PARAM_IMAGEPOOLSIZETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamImagePoolSize {
    pub size: u32,
    pub version: OmxVersion,
    pub width: u32,
    pub height: u32,
    pub num_pages: u32,
}

/// Pre-allocated external image pools (`OMX_PARAM_IMAGEPOOLEXTERNALTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamImagePoolExternal {
    pub size: u32,
    pub version: OmxVersion,
    pub image_pool: OmxBrcmPoolHandle,
    pub image_pool2: OmxBrcmPoolHandle,
    pub image_pool3: OmxBrcmPoolHandle,
    pub image_pool4: OmxBrcmPoolHandle,
    pub image_pool5: OmxBrcmPoolHandle,
}

/// RUTIL FIFO info parameter (`OMX_PARAM_RUTILFIFOINFOTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamRutilFifoInfo {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub il_fifo: OmxIlFifoHandle,
}

/// IL FIFO size configuration (`OMX_PARAM_ILFIFOCONFIG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamIlFifoConfig {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub data_size: u32,
    pub header_count: u32,
}

/// Camera sensor mode descriptor (`OMX_CONFIG_CAMERASENSORMODETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigCameraSensorMode {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode_index: u32,
    pub num_modes: u32,
    pub width: u32,
    pub height: u32,
    pub padding_right: u32,
    pub padding_down: u32,
    pub color_format: OmxColorFormat,
    pub frame_rate_max: u32,
    pub frame_rate_min: u32,
}

/// Buffer CRC representation for [`OmxBrcmBufferStats`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxBrcmBufferCrc {
    U32(u32),
    Image { y_part: u32, uv_part: u32 },
}

impl Default for OmxBrcmBufferCrc {
    fn default() -> Self {
        Self::U32(0)
    }
}

/// Per-buffer statistics entry (`OMX_BRCMBUFFERSTATSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBrcmBufferStats {
    pub ordinal: u32,
    pub time_stamp: OmxTicks,
    pub filled_len: u32,
    pub flags: u32,
    pub crc: OmxBrcmBufferCrc,
}

/// Port buffer statistics history (`OMX_CONFIG_BRCMPORTBUFFERSTATSTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmPortBufferStats {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub count: u32,
    pub data: Vec<OmxBrcmBufferStats>,
}

/// Port cumulative statistics (`OMX_CONFIG_BRCMPORTSTATSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmPortStats {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub image_count: u32,
    pub buffer_count: u32,
    pub frame_count: u32,
    pub frame_skips: u32,
    pub discards: u32,
    pub eos: u32,
    pub max_frame_size: u32,
    pub byte_count: OmxTicks,
    pub max_time_delta: OmxTicks,
    pub corrupt_mbs: u32,
}

/// Camera frame statistics (`OMX_CONFIG_BRCMCAMERASTATSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmCameraStats {
    pub size: u32,
    pub version: OmxVersion,
    pub out_frame_count: u32,
    pub dropped_frame_count: u32,
}

/// Backward-compatibility alias for [`OmxConfigBrcmCameraStats`] (`OMX_CONFIG_BRCMCAMERASTATS`).
pub type OmxConfigBrcmCameraStatsCompat = OmxConfigBrcmCameraStats;

/// Number of I/O performance bands (`OMX_BRCM_MAXIOPERFBANDS`).
pub const OMX_BRCM_MAXIOPERFBANDS: usize = 10;

/// I/O performance histogram (`OMX_BRCM_PERFSTATS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBrcmPerfStats {
    pub count: [u32; OMX_BRCM_MAXIOPERFBANDS],
    pub num: [u32; OMX_BRCM_MAXIOPERFBANDS],
}

/// I/O performance statistics config (`OMX_CONFIG_BRCMIOPERFSTATSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmIoPerfStats {
    pub size: u32,
    pub version: OmxVersion,
    pub enabled: OmxBool,
    pub write: OmxBrcmPerfStats,
    pub flush: OmxBrcmPerfStats,
    pub wait: OmxBrcmPerfStats,
}

// ============================================================================
// Camera Image Processing, Face Detection, Focus & Flash Types
// ============================================================================

/// Sharpness control (`OMX_CONFIG_SHARPNESSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigSharpness {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub sharpness: i32,
}

omx_enum_u32! {
    /// Flicker cancellation frequency mode (`OMX_COMMONFLICKERCANCELTYPE`).
    pub enum OmxCommonFlickerCancel {
        Off = 0,
        Auto = 1,
        Hz50 = 2,
        Hz60 = 3,
        Dummy = 0x7FFF_FFFF,
    }
}

impl Default for OmxCommonFlickerCancel {
    fn default() -> Self {
        Self::Off
    }
}

/// Flicker cancellation configuration (`OMX_CONFIG_FLICKERCANCELTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigFlickerCancel {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub flicker_cancel: OmxCommonFlickerCancel,
}

omx_enum_u32! {
    /// Red-eye removal mode (`OMX_REDEYEREMOVALTYPE`).
    pub enum OmxRedEyeRemoval {
        None = 0,
        On = 1,
        Auto = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Simple = 0x7F00_0001,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxRedEyeRemoval {
    fn default() -> Self {
        Self::None
    }
}

/// Red-eye removal configuration (`OMX_CONFIG_REDEYEREMOVALTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigRedEyeRemoval {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxRedEyeRemoval,
}

omx_enum_u32! {
    /// Face detection enable mode (`OMX_FACEDETECTIONCONTROLTYPE`).
    pub enum OmxFaceDetectionControl {
        None = 0,
        On = 1,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxFaceDetectionControl {
    fn default() -> Self {
        Self::None
    }
}

/// Face detection configuration (`OMX_CONFIG_FACEDETECTIONCONTROLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigFaceDetectionControl {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxFaceDetectionControl,
    pub frames: u32,
    pub max_regions: u32,
    pub quality: u32,
}

/// Face region attribute flags (`OMX_FACEREGIONFLAGSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxFaceRegionFlags(pub u32);

impl OmxFaceRegionFlags {
    pub const NONE: Self = Self(0);
    pub const BLINK: Self = Self(1);
    pub const SMILE: Self = Self(2);
    pub const KHRONOS_EXTENSIONS: Self = Self(0x6F00_0000);
    pub const VENDOR_START_UNUSED: Self = Self(0x7F00_0000);
    pub const MAX: Self = Self(0x7FFF_FFFF);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Detected face bounding region (`OMX_FACEREGIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxFaceRegion {
    pub left: i16,
    pub top: i16,
    pub width: u16,
    pub height: u16,
    pub flags: OmxFaceRegionFlags,
    pub face_recognition_id: u64,
}

/// Face detection results (`OMX_CONFIG_FACEDETECTIONREGIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigFaceDetectionRegion {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub index: u32,
    pub detected_regions: u32,
    pub valid_regions: i32,
    pub image_width: u32,
    pub image_height: u32,
    pub regions: Vec<OmxFaceRegion>,
}

omx_enum_u32! {
    /// Interlace scan order (`OMX_INTERLACETYPE`).
    pub enum OmxInterlace {
        Progressive = 0,
        FieldSingleUpperFirst = 1,
        FieldSingleLowerFirst = 2,
        FieldsInterleavedUpperFirst = 3,
        FieldsInterleavedLowerFirst = 4,
        Mixed = 5,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxInterlace {
    fn default() -> Self {
        Self::Progressive
    }
}

/// Interlace configuration (`OMX_CONFIG_INTERLACETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigInterlace {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxInterlace,
    pub repeat_first_field: OmxBool,
}

/// Custom ISP tuner selection (`OMX_PARAM_CAMERAISPTUNERTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct OmxParamCameraIspTuner {
    pub size: u32,
    pub version: OmxVersion,
    pub tuner_name: [u8; 64],
}

impl Default for OmxParamCameraIspTuner {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::default(),
            tuner_name: [0; 64],
        }
    }
}

/// Raw VideoCore image resource handle (`OMX_CONFIG_IMAGEPTRTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigImagePtr {
    pub size: u32,
    pub version: OmxVersion,
    pub image: OmxPtr,
}

omx_enum_u32! {
    /// Autofocus assist light mode (`OMX_AFASSISTTYPE`).
    pub enum OmxAfAssist {
        Auto = 0,
        On = 1,
        Off = 2,
        Torch = 3,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxAfAssist {
    fn default() -> Self {
        Self::Auto
    }
}

/// Autofocus assist light config (`OMX_CONFIG_AFASSISTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigAfAssist {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxAfAssist,
}

/// Input crop as 16p16 percentage fractions (`OMX_CONFIG_INPUTCROPTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigInputCrop {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub x_left: u32,
    pub x_top: u32,
    pub x_width: u32,
    pub x_height: u32,
}

/// Advanced codec requirements (`OMX_PARAM_CODECREQUIREMENTSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCodecRequirements {
    pub size: u32,
    pub version: OmxVersion,
    pub callback_id: u32,
    pub try_hw_codec: OmxBool,
}

/// EGLImage to VideoCore mem handle mapping (`OMX_CONFIG_BRCMEGLIMAGEMEMHANDLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmEglImageMemHandle {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub egl_image: OmxPtr,
    pub mem_handle: OmxPtr,
}

omx_enum_u32! {
    /// Camera privacy indicator mode (`OMX_PRIVACYINDICATORTYPE`).
    pub enum OmxPrivacyIndicator {
        Off = 0,
        On = 1,
        ForceOn = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxPrivacyIndicator {
    fn default() -> Self {
        Self::Off
    }
}

/// Privacy indicator config (`OMX_CONFIG_PRIVACYINDICATORTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigPrivacyIndicator {
    pub size: u32,
    pub version: OmxVersion,
    pub privacy_indicator_mode: OmxPrivacyIndicator,
}

omx_enum_u32! {
    /// Camera flash hardware type (`OMX_CAMERAFLASHTYPE`).
    pub enum OmxCameraFlash {
        Default = 0,
        Xenon = 1,
        Led = 2,
        None = 3,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxCameraFlash {
    fn default() -> Self {
        Self::Default
    }
}

/// Camera flash selection parameter (`OMX_PARAM_CAMERAFLASHTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCameraFlash {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub flash_type: OmxCameraFlash,
    pub red_eye_uses_torch_mode: OmxBool,
}

omx_enum_u32! {
    /// Flash shutter synchronization mode (`OMX_CAMERAFLASHCONFIGSYNCTYPE`).
    pub enum OmxCameraFlashConfigSync {
        FrontSlow = 0,
        RearSlow = 1,
        FrontFast = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxCameraFlashConfigSync {
    fn default() -> Self {
        Self::FrontSlow
    }
}

/// Camera flash cycle configuration (`OMX_CONFIG_CAMERAFLASHCONFIGTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigCameraFlashConfig {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub use_pre_flash: OmxBool,
    pub use_focus_distance_info: OmxBool,
    pub flash_sync: OmxCameraFlashConfigSync,
    pub ignore_charge_state: OmxBool,
}

// ============================================================================
// Gapless Audio, Pixel Value Range, Camera Algorithms & Audio Effects
// ============================================================================

/// Audio track gapless playback delay and padding (`OMX_CONFIG_BRCMAUDIOTRACKGAPLESSPLAYBACKTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmAudioTrackGaplessPlayback {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub delay: u32,
    pub padding: u32,
}

/// Gapless/crossfaded audio track change control (`OMX_CONFIG_BRCMAUDIOTRACKCHANGECONTROLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmAudioTrackChangeControl {
    pub size: u32,
    pub version: OmxVersion,
    pub src_port_index: u32,
    pub dst_port_index: u32,
    pub xfade_ms: u32,
}

omx_enum_u32! {
    /// Pixel value quantization range (`OMX_BRCMPIXELVALUERANGETYPE`).
    pub enum OmxBrcmPixelValueRange {
        Unspecified = 0,
        ItuRBt601 = 1,
        Full8Bit = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxBrcmPixelValueRange {
    fn default() -> Self {
        Self::Unspecified
    }
}

/// Pixel value range parameter (`OMX_PARAM_BRCMPIXELVALUERANGETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmPixelValueRange {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub pixel_value_range: OmxBrcmPixelValueRange,
}

omx_enum_u32! {
    /// Camera processing algorithms that can be disabled (`OMX_CAMERADISABLEALGORITHMTYPE`).
    pub enum OmxCameraDisableAlgorithm {
        Facetracking = 0,
        RedEyeReduction = 1,
        VideoStabilisation = 2,
        WriteRaw = 3,
        VideoDenoise = 4,
        StillsDenoise = 5,
        AntiShake = 6,
        ImageEffects = 7,
        DarkSubtract = 8,
        DynamicRangeExpansion = 9,
        FaceRecognition = 10,
        FaceBeautification = 11,
        SceneDetection = 12,
        HighDynamicRange = 13,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxCameraDisableAlgorithm {
    fn default() -> Self {
        Self::Facetracking
    }
}

/// Disable a camera processing stage (`OMX_PARAM_CAMERADISABLEALGORITHMTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCameraDisableAlgorithm {
    pub size: u32,
    pub version: OmxVersion,
    pub algorithm: OmxCameraDisableAlgorithm,
    pub disabled: OmxBool,
}

/// Loadable audio effect plug-in control (`OMX_CONFIG_BRCMAUDIOEFFECTCONTROLTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct OmxConfigBrcmAudioEffectControl {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enable: OmxBool,
    pub name: [u8; 16],
    pub property: [u8; 256],
}

impl Default for OmxConfigBrcmAudioEffectControl {
    fn default() -> Self {
        Self {
            size: 0,
            version: OmxVersion::default(),
            port_index: 0,
            enable: false,
            name: [0; 16],
            property: [0; 256],
        }
    }
}

/// Minimum processing latency bound (`OMX_CONFIG_BRCMMINIMUMPROCESSINGLATENCY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmMinimumProcessingLatency {
    pub size: u32,
    pub version: OmxVersion,
    pub offset: OmxTicks,
}

/// Enable/disable AVC SEI insertion (`OMX_PARAM_BRCMVIDEOAVCSEIENABLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmVideoAvcSeiEnable {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enable: OmxBool,
}

/// Allow memory allocation changes on state transition (`OMX_PARAM_BRCMALLOWMEMCHANGETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmAllowMemChange {
    pub size: u32,
    pub version: OmxVersion,
    pub enable: OmxBool,
}

omx_enum_u32! {
    /// Camera pipeline use case (`OMX_CONFIG_CAMERAUSECASE`).
    pub enum OmxCameraUseCase {
        Auto = 0,
        Video = 1,
        Stills = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxCameraUseCase {
    fn default() -> Self {
        Self::Auto
    }
}

/// Camera use case config (`OMX_CONFIG_CAMERAUSECASETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigCameraUseCase {
    pub size: u32,
    pub version: OmxVersion,
    pub use_case: OmxCameraUseCase,
}

/// Disable proprietary tunneling (`OMX_PARAM_BRCMDISABLEPROPRIETARYTUNNELSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmDisableProprietaryTunnels {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub use_buffers: OmxBool,
}

/// Retain memory across `IDLE -> LOADED` (`OMX_PARAM_BRCMRETAINMEMORYTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmRetainMemory {
    pub size: u32,
    pub version: OmxVersion,
    pub enable: OmxBool,
}

/// Output write buffer size hint (`OMX_PARAM_BRCMOUTPUTBUFFERSIZETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmOutputBufferSize {
    pub size: u32,
    pub version: OmxVersion,
    pub buffer_size: u32,
}

// ============================================================================
// Camera Info, Features, Request Callback, Focus Regions & Draw Box Params
// ============================================================================

pub const OMX_CONFIG_CAMERAINFOTYPE_NAME_LEN: usize = 16;
pub const OMX_CONFIG_CAMERAINFOTYPE_SERIALNUM_LEN: usize = 20;
pub const OMX_CONFIG_CAMERAINFOTYPE_EPROMVER_LEN: usize = 8;

/// Camera lens calibration values (`OMX_CONFIG_LENSCALIBRATIONVALUETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigLensCalibrationValue {
    pub shutter_delay_time: u16,
    pub nd_transparency: u16,
    pub pwm_pulse_near_end: u16,
    pub pwm_pulse_far_end: u16,
    pub voltage_pi_out_near_end: [u16; 3],
    pub voltage_pi_out_10cm: [u16; 3],
    pub voltage_pi_out_infinity: [u16; 3],
    pub voltage_pi_out_far_end: [u16; 3],
    pub adc_conversion_near_end: u32,
    pub adc_conversion_far_end: u32,
}

/// Camera device driver information (`OMX_CONFIG_CAMERAINFOTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigCameraInfo {
    pub size: u32,
    pub version: OmxVersion,
    pub camera_name: [u8; OMX_CONFIG_CAMERAINFOTYPE_NAME_LEN],
    pub lens_name: [u8; OMX_CONFIG_CAMERAINFOTYPE_NAME_LEN],
    pub model_id: u16,
    pub manufacturer_id: u8,
    pub rev_num: u8,
    pub serial_number: [u8; OMX_CONFIG_CAMERAINFOTYPE_SERIALNUM_LEN],
    pub eprom_version: [u8; OMX_CONFIG_CAMERAINFOTYPE_EPROMVER_LEN],
    pub lens_calibration: OmxConfigLensCalibrationValue,
    pub f_number_q16: u32,
    pub focal_length_q16: u32,
}

omx_enum_u32! {
    /// Mechanical shutter presence (`OMX_CONFIG_CAMERAFEATURESSHUTTER`).
    pub enum OmxCameraFeaturesShutter {
        Unknown = 0,
        NotPresent = 1,
        Present = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxCameraFeaturesShutter {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Camera hardware features (`OMX_CONFIG_CAMERAFEATURESTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigCameraFeatures {
    pub size: u32,
    pub version: OmxVersion,
    pub has_mechanical_shutter: OmxCameraFeaturesShutter,
    pub has_lens: OmxBool,
}

/// Enable config/parameter change callback notifications (`OMX_CONFIG_REQUESTCALLBACKTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigRequestCallback {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub index: OmxIndexType,
    pub enable: OmxBool,
}

omx_enum_u32! {
    /// Focus region classification (`OMX_FOCUSREGIONTYPE`).
    pub enum OmxFocusRegionType {
        Normal = 0,
        Face = 1,
        Max = 2,
    }
}

impl Default for OmxFocusRegionType {
    fn default() -> Self {
        Self::Normal
    }
}

/// Single focus region rectangle (`OMX_FOCUSREGIONXY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxFocusRegionXy {
    pub x_left: u32,
    pub x_top: u32,
    pub x_width: u32,
    pub x_height: u32,
    pub weight: u32,
    pub mask: u32,
    pub region_type: OmxFocusRegionType,
}

/// Focus region set (`OMX_CONFIG_FOCUSREGIONXYTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigFocusRegionXy {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub index: u32,
    pub total_regions: u32,
    pub valid_regions: i32,
    pub lock_to_faces: OmxBool,
    pub x_face_tolerance: u32,
    pub regions: Vec<OmxFocusRegionXy>,
}

/// Unsigned 8-bit port parameter (`OMX_PARAM_U8TYPE` / `OMX_CONFIG_U8TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamU8 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub value: u8,
}

/// Camera exposure and gain settings (`OMX_CONFIG_CAMERASETTINGSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigCameraSettings {
    pub size: u32,
    pub version: OmxVersion,
    pub exposure: u32,
    pub analog_gain: u32,
    pub digital_gain: u32,
    pub lux: u32,
    pub red_gain: u32,
    pub blue_gain: u32,
    pub focus_position: u32,
}

/// YUV triple (`OMX_YUVCOLOUR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxYuvColour {
    pub y: u8,
    pub u: u8,
    pub v: u8,
}

/// Viewfinder face/focus box drawing parameters (`OMX_CONFIG_DRAWBOXLINEPARAMS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigDrawBoxLineParams {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub x_corner_size: u32,
    pub primary_face_line_width: u32,
    pub other_face_line_width: u32,
    pub focus_region_line_width: u32,
    pub primary_face_colour: OmxYuvColour,
    pub primary_face_smile_colour: OmxYuvColour,
    pub primary_face_blink_colour: OmxYuvColour,
    pub other_face_colour: OmxYuvColour,
    pub other_face_smile_colour: OmxYuvColour,
    pub other_face_blink_colour: OmxYuvColour,
    pub show_focus_regions_when_idle: OmxBool,
    pub focus_region_colour: OmxYuvColour,
    pub show_af_state: OmxBool,
    pub show_only_primary_af_state: OmxBool,
    pub combine_non_face_regions: OmxBool,
    pub af_lock_primary_face_colour: OmxYuvColour,
    pub af_lock_other_face_colour: OmxYuvColour,
    pub af_lock_focus_region_colour: OmxYuvColour,
    pub af_fail_primary_face_colour: OmxYuvColour,
    pub af_fail_other_face_colour: OmxYuvColour,
    pub af_fail_focus_region_colour: OmxYuvColour,
}

pub const OMX_PARAM_CAMERARMITYPE_RMINAME_LEN: usize = 16;

/// Camera RMI stage control (`OMX_PARAM_CAMERARMITYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCameraRmi {
    pub size: u32,
    pub version: OmxVersion,
    pub enabled: OmxBool,
    pub rmi_name: [u8; OMX_PARAM_CAMERARMITYPE_RMINAME_LEN],
    pub input_buffer_height: u32,
    pub rmi_buffer_size: u32,
    pub image_pool: OmxBrcmPoolHandle,
}

/// Force filesystem write sync (`OMX_CONFIG_BRCMSYNCOUTPUTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmSyncOutput {
    pub size: u32,
    pub version: OmxVersion,
}

/// DRM rental file view counts (`OMX_CONFIG_DRMVIEWTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigDrmView {
    pub size: u32,
    pub version: OmxVersion,
    pub current_view: u32,
    pub max_view: u32,
}

/// Unsigned 64-bit split port parameter (`OMX_PARAM_BRCMU64TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmU64 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub low_part: u32,
    pub high_part: u32,
}

impl OmxParamBrcmU64 {
    #[inline]
    pub const fn to_u64(self) -> u64 {
        (self.low_part as u64) | ((self.high_part as u64) << 32)
    }

    #[inline]
    pub const fn from_u64(port_index: u32, value: u64) -> Self {
        Self {
            size: 0,
            version: OmxVersion::V1_1_2,
            port_index,
            low_part: value as u32,
            high_part: (value >> 32) as u32,
        }
    }
}

/// JPEG thumbnail generation control (`OMX_PARAM_BRCMTHUMBNAILTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmThumbnail {
    pub size: u32,
    pub version: OmxVersion,
    pub enable: OmxBool,
    pub use_preview: OmxBool,
    pub width: u32,
    pub height: u32,
}

/// Aspect ratio parameter (`OMX_PARAM_BRCMASPECTRATIOTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmAspectRatio {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub width: u32,
    pub height: u32,
}

/// Video decode error concealment control (`OMX_PARAM_BRCMVIDEODECODEERRORCONCEALMENTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmVideoDecodeErrorConcealment {
    pub size: u32,
    pub version: OmxVersion,
    pub start_with_valid_frame: OmxBool,
}

pub const OMX_CONFIG_FLASHINFOTYPE_NAME_LEN: usize = 16;

/// Flash hardware identity (`OMX_CONFIG_FLASHINFOTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigFlashInfo {
    pub size: u32,
    pub version: OmxVersion,
    pub flash_name: [u8; OMX_CONFIG_FLASHINFOTYPE_NAME_LEN],
    pub flash_type: OmxCameraFlash,
    pub device_id: u8,
    pub device_version: u8,
}

// ============================================================================
// Dynamic Range Expansion, Thread Affinity, Scene Detect, NAL Stream & MVC
// ============================================================================

omx_enum_u32! {
    /// Dynamic range expansion intensity (`OMX_DYNAMICRANGEEXPANSIONMODETYPE`).
    pub enum OmxDynamicRangeExpansionMode {
        Off = 0,
        Low = 1,
        Medium = 2,
        High = 3,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxDynamicRangeExpansionMode {
    fn default() -> Self {
        Self::Off
    }
}

/// Dynamic range expansion config (`OMX_CONFIG_DYNAMICRANGEEXPANSIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigDynamicRangeExpansion {
    pub size: u32,
    pub version: OmxVersion,
    pub mode: OmxDynamicRangeExpansionMode,
}

omx_enum_u32! {
    /// Component worker thread CPU affinity (`OMX_BRCMTHREADAFFINITYTYPE`).
    pub enum OmxBrcmThreadAffinity {
        Cpu0 = 0,
        Cpu1 = 1,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxBrcmThreadAffinity {
    fn default() -> Self {
        Self::Cpu0
    }
}

/// Thread affinity parameter (`OMX_PARAM_BRCMTHREADAFFINITYTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmThreadAffinity {
    pub size: u32,
    pub version: OmxVersion,
    pub affinity: OmxBrcmThreadAffinity,
}

omx_enum_u32! {
    /// Detected photographic scene category (`OMX_SCENEDETECTTYPE`).
    pub enum OmxSceneDetect {
        Unknown = 0,
        Landscape = 1,
        Portrait = 2,
        Macro = 3,
        Night = 4,
        PortraitNight = 5,
        Backlit = 6,
        PortraitBacklit = 7,
        Sunset = 8,
        Beach = 9,
        Snow = 10,
        Fireworks = 11,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxSceneDetect {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Scene detection result (`OMX_CONFIG_SCENEDETECTTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigSceneDetect {
    pub size: u32,
    pub version: OmxVersion,
    pub scene: OmxSceneDetect,
}

omx_enum_u32! {
    /// Khronos extension parameter/config indices (`OMX_INDEXEXTTYPE`).
    pub enum OmxIndexExt {
        VideoStartUnused = OMX_INDEX_KHRONOS_EXTENSIONS + 0x0060_0000,
        ParamNalStreamFormatSupported = OMX_INDEX_KHRONOS_EXTENSIONS + 0x0060_0001,
        ParamNalStreamFormat = OMX_INDEX_KHRONOS_EXTENSIONS + 0x0060_0002,
        ParamNalStreamFormatSelect = OMX_INDEX_KHRONOS_EXTENSIONS + 0x0060_0003,
        Max = 0x7FFF_FFFF,
    }
}

omx_enum_u32! {
    /// H.264 NAL unit packaging format (`OMX_NALUFORMATSTYPE`).
    pub enum OmxNaluFormat {
        StartCodes = 1,
        OneNaluPerBuffer = 2,
        OneByteInterleaveLength = 4,
        TwoByteInterleaveLength = 8,
        FourByteInterleaveLength = 16,
        CodingMax = 0x7FFF_FFFF,
    }
}

impl Default for OmxNaluFormat {
    fn default() -> Self {
        Self::StartCodes
    }
}

/// NAL stream format parameter (`OMX_NALSTREAMFORMATTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxNalStreamFormat {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub nalu_format: OmxNaluFormat,
}

/// MVC codec parameters (`OMX_VIDEO_PARAM_MVCTYPE`), identical to [`OmxVideoParamAvc`].
pub type OmxVideoParamMvc = OmxVideoParamAvc;

// ============================================================================
// Static Boxes, Port Capture, DRM, Latency, Timestamps, EGL & Remaining Configs
// ============================================================================

omx_enum_u32! {
    /// Static overlay box category (`OMX_STATICBOXTYPE`).
    pub enum OmxStaticBoxType {
        Normal = 0,
        PrimaryFaceAfIdle = 1,
        NonPrimaryFaceAfIdle = 2,
        FocusRegionAfIdle = 3,
        PrimaryFaceAfSuccess = 4,
        NonPrimaryFaceAfSuccess = 5,
        FocusRegionAfSuccess = 6,
        PrimaryFaceAfFail = 7,
        NonPrimaryFaceAfFail = 8,
        FocusRegionAfFail = 9,
        Max = 10,
    }
}

impl Default for OmxStaticBoxType {
    fn default() -> Self {
        Self::Normal
    }
}

/// Single static viewfinder overlay box (`OMX_STATICBOX`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxStaticBox {
    pub x_left: u32,
    pub x_top: u32,
    pub x_width: u32,
    pub x_height: u32,
    pub box_type: OmxStaticBoxType,
}

/// Static overlay box configuration (`OMX_CONFIG_STATICBOXTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigStaticBox {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub index: u32,
    pub total_boxes: u32,
    pub valid_boxes: i32,
    pub draw_other_boxes: OmxBool,
    pub boxes: Vec<OmxStaticBox>,
}

/// Per-port boolean config (`OMX_CONFIG_PORTBOOLEANTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigPortBoolean {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enabled: OmxBool,
}

omx_enum_u32! {
    /// Still-image capture behavior mode (`OMX_CAMERACAPTUREMODETYPE`).
    pub enum OmxCameraCaptureMode {
        WaitForCaptureEnd = 0,
        WaitForCaptureEndAndUsePreviousInputImage = 1,
        ResumeViewfinderImmediately = 2,
        Max = 3,
    }
}

impl Default for OmxCameraCaptureMode {
    fn default() -> Self {
        Self::WaitForCaptureEnd
    }
}

/// Still-image capture mode parameter (`OMX_PARAM_CAMERACAPTUREMODETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCameraCaptureMode {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub mode: OmxCameraCaptureMode,
}

omx_enum_u32! {
    /// Broadcom DRM encryption scheme (`OMX_BRCMDRMENCRYPTIONTYPE`).
    pub enum OmxBrcmDrmEncryption {
        None = 0,
        Hdcp2 = 1,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        RangeMax = 0x7FFF_FFFF,
    }
}

impl Default for OmxBrcmDrmEncryption {
    fn default() -> Self {
        Self::None
    }
}

/// DRM encryption parameter (`OMX_PARAM_BRCMDRMENCRYPTIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmDrmEncryption {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub encryption: OmxBrcmDrmEncryption,
    pub config_data_len: u32,
    pub config_data: Vec<u8>,
}

/// Buffer stall state/threshold (`OMX_CONFIG_BUFFERSTALLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBufferStall {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub stalled: OmxBool,
    pub delay_us: u32,
}

/// Clock speed latency target control (`OMX_CONFIG_LATENCYTARGETTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigLatencyTarget {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enabled: OmxBool,
    pub filter: u32,
    pub target_us: u32,
    pub shift: u32,
    /// Speed change multiplier in 24.8 fixed-point format.
    pub speed_factor: i32,
    pub inter_factor: i32,
    pub adj_cap: i32,
}

/// Proprietary callback control (`OMX_CONFIG_BRCMUSEPROPRIETARYCALLBACKTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmUseProprietaryCallback {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enable: OmxBool,
}

omx_enum_u32! {
    /// Timestamp source when no clock component is attached (`OMX_TIMESTAMPMODETYPE`).
    pub enum OmxTimestampMode {
        Zero = 0,
        RawStc = 1,
        ResetStc = 2,
        KhronosExtensions = 0x6F00_0000,
        VendorStartUnused = 0x7F00_0000,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxTimestampMode {
    fn default() -> Self {
        Self::Zero
    }
}

/// Timestamp mode parameter (`OMX_PARAM_TIMESTAMPMODETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamTimestampMode {
    pub size: u32,
    pub version: OmxVersion,
    pub timestamp_mode: OmxTimestampMode,
}

/// VideoCore EGL image buffer descriptor (`OMX_BRCMVEGLIMAGETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxBrcmVEglImage {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub umem_handle: u32,
    pub umem_offset: u32,
    pub flipped: u32,
}

/// Camera field-of-view in degrees, 16p16 fixed-point (`OMX_CONFIG_BRCMFOVTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigBrcmFov {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub field_of_view_horizontal_q16: u32,
    pub field_of_view_vertical_q16: u32,
}

/// AVC encode level override (`OMX_VIDEO_CONFIG_LEVEL_EXTEND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVideoConfigLevelExtend {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub custom_max_mbps: u32,
    pub custom_max_fs: u32,
    pub custom_max_br_and_cpb: u32,
}

/// Enable/disable end-to-end distortion estimation (`OMX_VIDEO_EEDE_ENABLE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVideoEedeEnable {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub enable: u32,
}

/// Packet loss rate (%) for end-to-end distortion estimation (`OMX_VIDEO_EEDE_LOSSRATE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxVideoEedeLossRate {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub loss_rate: u32,
}

omx_enum_u32! {
    /// Image/video color space (`OMX_COLORSPACETYPE`).
    pub enum OmxColorSpace {
        Unknown = 0,
        JpegJfif = 1,
        ItuRBt601 = 2,
        ItuRBt709 = 3,
        Fcc = 4,
        Smpte240M = 5,
        Bt470_2M = 6,
        Bt470_2Bg = 7,
        JfifY16_255 = 8,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxColorSpace {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Color space parameter (`OMX_PARAM_COLORSPACETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamColorSpace {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub color_space: OmxColorSpace,
}

omx_enum_u32! {
    /// Camera capture state (`OMX_CAPTURESTATETYPE`).
    pub enum OmxCaptureState {
        NotCapturing = 0,
        CaptureStarted = 1,
        CaptureComplete = 2,
        Max = 0x7FFF_FFFF,
    }
}

impl Default for OmxCaptureState {
    fn default() -> Self {
        Self::NotCapturing
    }
}

/// Capture state parameter (`OMX_PARAM_CAPTURESTATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamCaptureState {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub capture_state: OmxCaptureState,
}

/// Configuration file header (`OMX_PARAM_BRCMCONFIGFILETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmConfigFile {
    pub size: u32,
    pub version: OmxVersion,
    pub file_size: u32,
}

/// Configuration file transfer chunk (`OMX_PARAM_BRCMCONFIGFILECHUNKTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmConfigFileChunk {
    pub size: u32,
    pub version: OmxVersion,
    pub chunk_size: u32,
    pub offset: u32,
    pub data: Vec<u8>,
}

/// Frame rate range in Q16 format (`OMX_PARAM_BRCMFRAMERATERANGETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmFrameRateRange {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub framerate_low_q16: u32,
    pub framerate_high_q16: u32,
}

/// Signed 32-bit port parameter (`OMX_PARAM_S32TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamS32 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub s32: i32,
}

/// Video DRM buffer protection parameter (`OMX_PARAM_BRCMVIDEODRMPROTECTBUFFERTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmVideoDrmProtectBuffer {
    pub size: u32,
    pub version: OmxVersion,
    pub size_wanted: u32,
    pub protect: u32,
    pub mem_handle: u32,
    pub phys_addr: OmxPtr,
}

/// Zero shutter lag camera configuration (`OMX_CONFIG_ZEROSHUTTERLAGTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxConfigZeroShutterLag {
    pub size: u32,
    pub version: OmxVersion,
    pub zero_shutter_mode: u32,
    pub concurrent_capture: u32,
}

/// VideoCore VD3 decoder configuration (`OMX_PARAM_BRCMVIDEODECODECONFIGVD3TYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct OmxParamBrcmVideoDecodeConfigVd3 {
    pub size: u32,
    pub version: OmxVersion,
    pub config: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_and_buffer_flag_conversions() {
        assert_eq!(OMX_BUFFERFLAG_TIME_UNKNOWN, 0x0000_0100);
        assert_eq!(OMX_BUFFERFLAG_CODECSIDEINFO, 0x0000_2000);

        let samples = [0i64, 1, -1, 1_500_000, -42_000_000, i64::MAX / 2];
        for s in samples {
            assert_eq!(omx_ticks_to_s64(omx_ticks_from_s64(s)), s);
            let split = omx_ticks_split_from_s64(s);
            assert_eq!(omx_ticks_split_to_s64(split), s);
        }

        let vlc_t = omx_ticks_to_vlc_tick(OMX_TICKS_PER_SECOND);
        assert_eq!(vlc_tick_to_omx_ticks(vlc_t), Some(OMX_TICKS_PER_SECOND));
        assert_eq!(vlc_tick_to_omx_ticks(VLC_TICK_INVALID), None);
    }

    #[test]
    fn enum_discriminants_and_try_from_roundtrip() {
        assert_eq!(
            OmxRedEyeRemoval::try_from(0x7F00_0001),
            Ok(OmxRedEyeRemoval::Simple)
        );
        assert_eq!(
            OmxIndexExt::try_from(0x6F60_0002),
            Ok(OmxIndexExt::ParamNalStreamFormat)
        );
        assert_eq!(u32::from(OmxIndexExt::ParamNalStreamFormat), 0x6F60_0002);
        assert_eq!(
            OmxNaluFormat::try_from(16),
            Ok(OmxNaluFormat::FourByteInterleaveLength)
        );
        assert_eq!(
            OmxColorSpace::try_from(3),
            Ok(OmxColorSpace::ItuRBt709)
        );
        assert!(OmxDisplayTransform::try_from(99).is_err());

        fn dummy_cb() -> OmxPtr {
            0
        }
        let mut s1 = OmxParamStillsFunction::default();
        let mut s2 = OmxParamStillsFunction::default();
        assert_eq!(s1, s2);
        s1.open_func = Some(dummy_cb);
        assert_ne!(s1, s2);
        s2.open_func = Some(dummy_cb);
        assert_eq!(s1, s2);
    }

    #[test]
    fn display_set_bitflags_and_q16_helpers() {
        let mut set = OmxDisplaySet::FULLSCREEN.union(OmxDisplaySet::LAYER);
        set.insert(OmxDisplaySet::ALPHA);
        assert!(set.contains(OmxDisplaySet::FULLSCREEN));
        assert!(set.contains(OmxDisplaySet::LAYER));
        assert!(set.contains(OmxDisplaySet::ALPHA));
        assert!(!set.contains(OmxDisplaySet::SRC_RECT));

        let fps_30 = f64_to_q16_u32(30.0);
        assert_eq!(fps_30, 30 * 65536);
        assert!((q16_u32_to_f64(fps_30) - 30.0).abs() < 1e-9);
        assert!((q16_framerate_to_rational(fps_30).as_f64() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn audio_downmix_and_c_str_helpers() {
        let mut dm = OmxConfigBrcmAudioDownmixCoefficients::default();
        // Left = 0.5 * ch0 + 0.5 * ch1; Right = 1.0 * ch1
        dm.coeff[0] = 0x0000_8000;
        dm.coeff[2] = 0x0000_8000;
        dm.coeff[3] = 0x0001_0000;
        let (l, r) = dm.downmix_stereo(&[1000, 2000, 0, 0, 0, 0, 0, 0]);
        assert_eq!((l, r), (1500, 2000));

        let mut dst = OmxConfigBrcmAudioDestination::default();
        write_c_str(&mut dst.name, "hdmi").unwrap();
        assert_eq!(read_c_str(&dst.name).unwrap(), "hdmi");
        assert!(write_c_str(&mut dst.name, "0123456789abcdef").is_err());
    }
}
