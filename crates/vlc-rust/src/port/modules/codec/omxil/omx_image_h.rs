//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/OMX_Image.h` (OpenMAX IL v1.1.2).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/omxil/OMX_Image.h` in `videolan/vlc`
//! - Khronos OpenMAX IL 1.1.2 header copyright (c) 2008 The Khronos Group Inc. (MIT-style)
//! - VLC media player module tree license: LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Defines the structures, enumerations, and validation helpers needed by OpenMAX IL
//! Image domain components to exchange parameters and configuration data.

use std::fmt;

use crate::prelude::*;

/// OpenMAX IL 1.1 specification version (`1.1.0.0`) encoded as packed bytes.
pub const OMX_VERSION_1_1_0_0: u32 = u32::from_le_bytes([1, 1, 0, 0]);

/// OpenMAX IL 1.1.2 specification version (`1.1.2.0`) encoded as packed bytes.
pub const OMX_VERSION_1_1_2_0: u32 = u32::from_le_bytes([1, 1, 2, 0]);

/// Wildcard port index (`OMX_ALL` in `OMX_Types.h`).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// Default JPEG Q factor documented by `OMX_IMAGE_PARAM_QFACTORTYPE`.
pub const OMX_IMAGE_QFACTOR_DEFAULT: u32 = 75;
/// Minimum JPEG Q factor (`1` = smallest, lowest quality).
pub const OMX_IMAGE_QFACTOR_MIN: u32 = 1;
/// Maximum JPEG Q factor (`100` = largest, highest quality).
pub const OMX_IMAGE_QFACTOR_MAX: u32 = 100;

/// Number of entries in an 8x8 JPEG quantization matrix.
pub const OMX_IMAGE_QUANTIZATION_MATRIX_LEN: usize = 64;
/// Number of code-length buckets in a JPEG Huffman table (lengths 1..=16).
pub const OMX_IMAGE_HUFFMAN_CODE_LENGTHS_LEN: usize = 16;
/// Maximum capacity of the JPEG Huffman symbol table.
pub const OMX_IMAGE_HUFFMAN_TABLE_LEN: usize = 256;
/// Typical number of symbols used for DC Huffman tables.
pub const OMX_IMAGE_HUFFMAN_DC_USED_LEN: usize = 16;
/// Typical number of symbols used for AC Huffman tables.
pub const OMX_IMAGE_HUFFMAN_AC_USED_LEN: usize = 162;

/// Boolean representation matching `OMX_BOOL` (32-bit aligned enum in `OMX_Types.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxBool {
    #[default]
    False = 0,
    True = 1,
    Max = 0x7FFF_FFFF,
}

impl OmxBool {
    /// Converts a Rust `bool` into `OmxBool`.
    pub const fn from_bool(v: bool) -> Self {
        if v { Self::True } else { Self::False }
    }

    /// Returns `true` when the value represents `OMX_TRUE`.
    pub const fn is_true(self) -> bool {
        !matches!(self, Self::False)
    }

    /// Decodes a raw `u32` into `OmxBool` (any non-zero non-max value maps to `True`).
    pub const fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::False,
            0x7FFF_FFFF => Self::Max,
            _ => Self::True,
        }
    }
}

impl From<bool> for OmxBool {
    fn from(v: bool) -> Self {
        Self::from_bool(v)
    }
}

impl From<OmxBool> for bool {
    fn from(v: OmxBool) -> Self {
        v.is_true()
    }
}

/// Component / structure version information (`OMX_VERSIONTYPE` in `OMX_Types.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxVersionType {
    pub n_version_major: u8,
    pub n_version_minor: u8,
    pub n_revision: u8,
    pub n_step: u8,
}

impl Default for OmxVersionType {
    fn default() -> Self {
        Self::SPEC_1_1_0_0
    }
}

impl OmxVersionType {
    /// OpenMAX IL 1.1 structure version (`1.1.0.0`).
    pub const SPEC_1_1_0_0: Self = Self {
        n_version_major: 1,
        n_version_minor: 1,
        n_revision: 0,
        n_step: 0,
    };

    /// OpenMAX IL 1.1.2 structure version (`1.1.2.0`).
    pub const SPEC_1_1_2_0: Self = Self {
        n_version_major: 1,
        n_version_minor: 1,
        n_revision: 2,
        n_step: 0,
    };

    /// Constructs a version from individual components.
    pub const fn new(major: u8, minor: u8, revision: u8, step: u8) -> Self {
        Self {
            n_version_major: major,
            n_version_minor: minor,
            n_revision: revision,
            n_step: step,
        }
    }

    /// Packs the four version bytes into a single `u32` (little-endian layout).
    pub const fn to_u32(self) -> u32 {
        u32::from_le_bytes([
            self.n_version_major,
            self.n_version_minor,
            self.n_revision,
            self.n_step,
        ])
    }

    /// Unpacks a `u32` version word into `OmxVersionType`.
    pub const fn from_u32(word: u32) -> Self {
        let [major, minor, revision, step] = word.to_le_bytes();
        Self {
            n_version_major: major,
            n_version_minor: minor,
            n_revision: revision,
            n_step: step,
        }
    }
}

/// Uncompressed image/video pixel format (`OMX_COLOR_FORMATTYPE` in `OMX_IVCommon.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxColorFormatType {
    #[default]
    Unused = 0,
    Monochrome = 1,
    Format8bitRGB332 = 2,
    Format12bitRGB444 = 3,
    Format16bitARGB4444 = 4,
    Format16bitARGB1555 = 5,
    Format16bitRGB565 = 6,
    Format16bitBGR565 = 7,
    Format18bitRGB666 = 8,
    Format18bitARGB1665 = 9,
    Format19bitARGB1666 = 10,
    Format24bitRGB888 = 11,
    Format24bitBGR888 = 12,
    Format24bitARGB1887 = 13,
    Format25bitARGB1888 = 14,
    Format32bitBGRA8888 = 15,
    Format32bitARGB8888 = 16,
    FormatYUV411Planar = 17,
    FormatYUV411PackedPlanar = 18,
    FormatYUV420Planar = 19,
    FormatYUV420PackedPlanar = 20,
    FormatYUV420SemiPlanar = 21,
    FormatYUV422Planar = 22,
    FormatYUV422PackedPlanar = 23,
    FormatYUV422SemiPlanar = 24,
    FormatYCbYCr = 25,
    FormatYCrYCb = 26,
    FormatCbYCrY = 27,
    FormatCrYCbY = 28,
    FormatYUV444Interleaved = 29,
    FormatRawBayer8bit = 30,
    FormatRawBayer10bit = 31,
    FormatRawBayer8bitcompressed = 32,
    FormatL2 = 33,
    FormatL4 = 34,
    FormatL8 = 35,
    FormatL16 = 36,
    FormatL24 = 37,
    FormatL32 = 38,
    FormatYUV420PackedSemiPlanar = 39,
    FormatYUV422PackedSemiPlanar = 40,
    Format18BitBGR666 = 41,
    Format24BitARGB6666 = 42,
    Format24BitABGR6666 = 43,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxColorFormatType {
    /// Converts a raw OpenMAX color format discriminant into `OmxColorFormatType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unused),
            1 => Some(Self::Monochrome),
            2 => Some(Self::Format8bitRGB332),
            3 => Some(Self::Format12bitRGB444),
            4 => Some(Self::Format16bitARGB4444),
            5 => Some(Self::Format16bitARGB1555),
            6 => Some(Self::Format16bitRGB565),
            7 => Some(Self::Format16bitBGR565),
            8 => Some(Self::Format18bitRGB666),
            9 => Some(Self::Format18bitARGB1665),
            10 => Some(Self::Format19bitARGB1666),
            11 => Some(Self::Format24bitRGB888),
            12 => Some(Self::Format24bitBGR888),
            13 => Some(Self::Format24bitARGB1887),
            14 => Some(Self::Format25bitARGB1888),
            15 => Some(Self::Format32bitBGRA8888),
            16 => Some(Self::Format32bitARGB8888),
            17 => Some(Self::FormatYUV411Planar),
            18 => Some(Self::FormatYUV411PackedPlanar),
            19 => Some(Self::FormatYUV420Planar),
            20 => Some(Self::FormatYUV420PackedPlanar),
            21 => Some(Self::FormatYUV420SemiPlanar),
            22 => Some(Self::FormatYUV422Planar),
            23 => Some(Self::FormatYUV422PackedPlanar),
            24 => Some(Self::FormatYUV422SemiPlanar),
            25 => Some(Self::FormatYCbYCr),
            26 => Some(Self::FormatYCrYCb),
            27 => Some(Self::FormatCbYCrY),
            28 => Some(Self::FormatCrYCbY),
            29 => Some(Self::FormatYUV444Interleaved),
            30 => Some(Self::FormatRawBayer8bit),
            31 => Some(Self::FormatRawBayer10bit),
            32 => Some(Self::FormatRawBayer8bitcompressed),
            33 => Some(Self::FormatL2),
            34 => Some(Self::FormatL4),
            35 => Some(Self::FormatL8),
            36 => Some(Self::FormatL16),
            37 => Some(Self::FormatL24),
            38 => Some(Self::FormatL32),
            39 => Some(Self::FormatYUV420PackedSemiPlanar),
            40 => Some(Self::FormatYUV422PackedSemiPlanar),
            41 => Some(Self::Format18BitBGR666),
            42 => Some(Self::Format24BitARGB6666),
            43 => Some(Self::Format24BitABGR6666),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

/// Enumeration used to define the possible image compression coding (`OMX_IMAGE_CODINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxImageCodingType {
    /// Value when format is N/A.
    #[default]
    Unused = 0,
    /// Auto detection of image format.
    AutoDetect = 1,
    /// JPEG/JFIF image format.
    Jpeg = 2,
    /// JPEG 2000 image format.
    Jpeg2k = 3,
    /// EXIF image format.
    Exif = 4,
    /// TIFF image format.
    Tiff = 5,
    /// Graphics Interchange Format (GIF).
    Gif = 6,
    /// Portable Network Graphics (PNG).
    Png = 7,
    /// LZW image format.
    Lzw = 8,
    /// Windows Bitmap (BMP) format.
    Bmp = 9,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    /// Maximum enum sentinel (`0x7FFFFFFF`).
    Max = 0x7FFF_FFFF,
}

impl OmxImageCodingType {
    /// Converts a raw `u32` discriminant to `OmxImageCodingType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unused),
            1 => Some(Self::AutoDetect),
            2 => Some(Self::Jpeg),
            3 => Some(Self::Jpeg2k),
            4 => Some(Self::Exif),
            5 => Some(Self::Tiff),
            6 => Some(Self::Gif),
            7 => Some(Self::Png),
            8 => Some(Self::Lzw),
            9 => Some(Self::Bmp),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns the raw OpenMAX integer discriminant.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Returns `true` if this coding type represents a compressed image format
    /// (i.e. not `Unused` and not `AutoDetect`).
    pub const fn is_compressed(self) -> bool {
        matches!(
            self,
            Self::Jpeg
                | Self::Jpeg2k
                | Self::Exif
                | Self::Tiff
                | Self::Gif
                | Self::Png
                | Self::Lzw
                | Self::Bmp
        )
    }

    /// Returns the canonical VLC `VlcFourcc` for known compressed image formats.
    pub const fn to_vlc_fourcc(self) -> Option<VlcFourcc> {
        match self {
            Self::Jpeg => Some(VlcFourcc::from_bytes(*b"jpeg")),
            Self::Jpeg2k => Some(VlcFourcc::from_bytes(*b"jp2k")),
            Self::Tiff => Some(VlcFourcc::from_bytes(*b"tiff")),
            Self::Gif => Some(VlcFourcc::from_bytes(*b"gif ")),
            Self::Png => Some(VlcFourcc::from_bytes(*b"png ")),
            Self::Bmp => Some(VlcFourcc::from_bytes(*b"bmp ")),
            _ => None,
        }
    }

    /// Maps a VLC `VlcFourcc` to the corresponding `OmxImageCodingType`, or `Unused`.
    pub const fn from_vlc_fourcc(fourcc: VlcFourcc) -> Self {
        match &fourcc.to_bytes() {
            b"jpeg" | b"JPEG" | b"mjpg" | b"MJPG" => Self::Jpeg,
            b"jp2k" | b"JP2K" | b"j2k " => Self::Jpeg2k,
            b"tiff" | b"TIFF" => Self::Tiff,
            b"gif " | b"GIF " => Self::Gif,
            b"png " | b"PNG " => Self::Png,
            b"bmp " | b"BMP " => Self::Bmp,
            _ => Self::Unused,
        }
    }

    /// Returns the standard MIME type string when defined for this image format.
    pub const fn mime_type(self) -> Option<&'static str> {
        match self {
            Self::Jpeg | Self::Exif => Some("image/jpeg"),
            Self::Jpeg2k => Some("image/jp2"),
            Self::Tiff => Some("image/tiff"),
            Self::Gif => Some("image/gif"),
            Self::Png => Some("image/png"),
            Self::Bmp => Some("image/bmp"),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OmxImageCodingType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_u32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown OMX_IMAGE_CODINGTYPE: 0x{value:08x}"))
        })
    }
}

impl fmt::Display for OmxImageCodingType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Unused => "Unused",
            Self::AutoDetect => "AutoDetect",
            Self::Jpeg => "JPEG",
            Self::Jpeg2k => "JPEG2K",
            Self::Exif => "EXIF",
            Self::Tiff => "TIFF",
            Self::Gif => "GIF",
            Self::Png => "PNG",
            Self::Lzw => "LZW",
            Self::Bmp => "BMP",
            Self::KhronosExtensions => "KhronosExtensions",
            Self::VendorStartUnused => "VendorStartUnused",
            Self::Max => "Max",
        };
        f.write_str(name)
    }
}

/// Data structure used to define an image path (`OMX_IMAGE_PORTDEFINITIONTYPE`).
///
/// Used by OpenMAX IL image components (Input/Source, Splitter, Processing Element,
/// Mixer, Output/Sink) to configure input or output image port parameters.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxImagePortDefinitionType {
    /// MIME type of data for the port (`cMIMEType`).
    pub c_mime_type: Option<String>,
    /// Platform-specific reference for a display if a sink, otherwise `None` (`pNativeRender`).
    pub p_native_render: Option<usize>,
    /// Width of frame to be used on port if uncompressed format is used (`0` = unknown/variable).
    pub n_frame_width: u32,
    /// Height of frame to be used on port if uncompressed format is used (`0` = unknown/variable).
    pub n_frame_height: u32,
    /// Number of bytes per span of an image; negative stride indicates bottom-up image.
    pub n_stride: i32,
    /// Height used when encoding in slices.
    pub n_slice_height: u32,
    /// Turns on error concealment if supported by the OMX component.
    pub b_flag_error_concealment: OmxBool,
    /// Compression format used; when `Unused`, `e_color_format` is valid.
    pub e_compression_format: OmxImageCodingType,
    /// Decompressed pixel format used by this component.
    pub e_color_format: OmxColorFormatType,
    /// Platform-specific reference for a window object if a display sink, otherwise `None`.
    pub p_native_window: Option<usize>,
}

impl OmxImagePortDefinitionType {
    /// Returns `true` when the port carries uncompressed pixel data (`e_compression_format == Unused`).
    pub const fn is_uncompressed(&self) -> bool {
        matches!(self.e_compression_format, OmxImageCodingType::Unused)
    }

    /// Returns `true` when the image buffer layout is bottom-up (`n_stride < 0`).
    pub const fn is_bottom_up(&self) -> bool {
        self.n_stride < 0
    }

    /// Validates consistency between compression format, color format, and dimensions.
    pub fn validate(&self) -> VlcResult<()> {
        if self.is_uncompressed()
            && matches!(self.e_color_format, OmxColorFormatType::Unused)
            && (self.n_frame_width > 0 || self.n_frame_height > 0)
        {
            return Err(VlcError::InvalidArg(
                "uncompressed image port with dimensions requires a color format".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Port format parameter (`OMX_IMAGE_PARAM_PORTFORMATTYPE`), used to enumerate
/// the data input/output formats supported by an image port (`0..N-1`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxImageParamPortFormatType {
    /// Size of the structure in bytes.
    pub n_size: u32,
    /// OMX specification version information.
    pub n_version: OmxVersionType,
    /// Indicates which port to set.
    pub n_port_index: u32,
    /// Enumeration index for the format from `0` to `N - 1`.
    pub n_index: u32,
    /// Compression format used; when `Unused`, `e_color_format` is valid.
    pub e_compression_format: OmxImageCodingType,
    /// Decompressed format used by this component.
    pub e_color_format: OmxColorFormatType,
}

impl Default for OmxImageParamPortFormatType {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl OmxImageParamPortFormatType {
    /// Creates a new port format descriptor initialized with struct size and OMX 1.1 version.
    pub const fn new(port_index: u32, index: u32) -> Self {
        Self {
            n_size: std::mem::size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: port_index,
            n_index: index,
            e_compression_format: OmxImageCodingType::Unused,
            e_color_format: OmxColorFormatType::Unused,
        }
    }
}

/// Flash control type (`OMX_IMAGE_FLASHCONTROLTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxImageFlashControlType {
    #[default]
    On = 0,
    Off = 1,
    Auto = 2,
    RedEyeReduction = 3,
    Fillin = 4,
    /// Flash forced constantly on.
    Torch = 5,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxImageFlashControlType {
    /// Converts a raw `u32` discriminant to `OmxImageFlashControlType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::On),
            1 => Some(Self::Off),
            2 => Some(Self::Auto),
            3 => Some(Self::RedEyeReduction),
            4 => Some(Self::Fillin),
            5 => Some(Self::Torch),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OmxImageFlashControlType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_u32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown OMX_IMAGE_FLASHCONTROLTYPE: 0x{value:08x}"))
        })
    }
}

/// Flash control configuration (`OMX_IMAGE_PARAM_FLASHCONTROLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxImageParamFlashControlType {
    /// Size of the structure in bytes.
    pub n_size: u32,
    /// OMX specification version information.
    pub n_version: OmxVersionType,
    /// Port that this structure applies to.
    pub n_port_index: u32,
    /// Flash control mode.
    pub e_flash_control: OmxImageFlashControlType,
}

impl Default for OmxImageParamFlashControlType {
    fn default() -> Self {
        Self::new(0, OmxImageFlashControlType::Off)
    }
}

impl OmxImageParamFlashControlType {
    /// Creates a flash control parameter for `port_index`.
    pub const fn new(port_index: u32, flash_control: OmxImageFlashControlType) -> Self {
        Self {
            n_size: std::mem::size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: port_index,
            e_flash_control: flash_control,
        }
    }
}

/// Focus control type (`OMX_IMAGE_FOCUSCONTROLTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxImageFocusControlType {
    #[default]
    On = 0,
    Off = 1,
    Auto = 2,
    AutoLock = 3,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxImageFocusControlType {
    /// Converts a raw `u32` discriminant to `OmxImageFocusControlType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::On),
            1 => Some(Self::Off),
            2 => Some(Self::Auto),
            3 => Some(Self::AutoLock),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OmxImageFocusControlType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_u32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown OMX_IMAGE_FOCUSCONTROLTYPE: 0x{value:08x}"))
        })
    }
}

/// Focus control configuration (`OMX_IMAGE_CONFIG_FOCUSCONTROLTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxImageConfigFocusControlType {
    /// Size of the structure in bytes.
    pub n_size: u32,
    /// OMX specification version information.
    pub n_version: OmxVersionType,
    /// Port that this structure applies to.
    pub n_port_index: u32,
    /// Focus control mode.
    pub e_focus_control: OmxImageFocusControlType,
    /// Number of discrete focus steps from 0 mm to infinity.
    pub n_focus_steps: u32,
    /// Current focus step index.
    pub n_focus_step_index: u32,
}

impl Default for OmxImageConfigFocusControlType {
    fn default() -> Self {
        Self::new(0, OmxImageFocusControlType::Off, 0, 0)
    }
}

impl OmxImageConfigFocusControlType {
    /// Creates a focus control configuration for `port_index`.
    pub const fn new(
        port_index: u32,
        focus_control: OmxImageFocusControlType,
        focus_steps: u32,
        focus_step_index: u32,
    ) -> Self {
        Self {
            n_size: std::mem::size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: port_index,
            e_focus_control: focus_control,
            n_focus_steps: focus_steps,
            n_focus_step_index: focus_step_index,
        }
    }

    /// Validates that `n_focus_step_index` is within `0..n_focus_steps` when `n_focus_steps > 0`.
    pub fn validate(&self) -> VlcResult<()> {
        if self.n_focus_steps > 0 && self.n_focus_step_index >= self.n_focus_steps {
            return Err(VlcError::InvalidArg(format!(
                "focus step index {} out of range for {} steps",
                self.n_focus_step_index, self.n_focus_steps
            )));
        }
        Ok(())
    }
}

/// Q Factor for JPEG compression (`OMX_IMAGE_PARAM_QFACTORTYPE`).
///
/// Controls the tradeoff between image quality and size (`1..=100`, typical default `75`)
/// without directly programming quantization tables.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxImageParamQFactorType {
    /// Size of the structure in bytes.
    pub n_size: u32,
    /// OMX specification version information.
    pub n_version: OmxVersionType,
    /// Port that this structure applies to.
    pub n_port_index: u32,
    /// JPEG Q factor value in the range `1..=100` (default `75`).
    pub n_q_factor: u32,
}

impl Default for OmxImageParamQFactorType {
    fn default() -> Self {
        Self::new(0, OMX_IMAGE_QFACTOR_DEFAULT)
    }
}

impl OmxImageParamQFactorType {
    /// Creates a Q factor parameter for `port_index`.
    pub const fn new(port_index: u32, q_factor: u32) -> Self {
        Self {
            n_size: std::mem::size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: port_index,
            n_q_factor: q_factor,
        }
    }

    /// Validates that `n_q_factor` is in `1..=100`.
    pub fn validate(&self) -> VlcResult<()> {
        if !(OMX_IMAGE_QFACTOR_MIN..=OMX_IMAGE_QFACTOR_MAX).contains(&self.n_q_factor) {
            return Err(VlcError::InvalidArg(format!(
                "JPEG Q factor {} must be in {}..={}",
                self.n_q_factor, OMX_IMAGE_QFACTOR_MIN, OMX_IMAGE_QFACTOR_MAX
            )));
        }
        Ok(())
    }

    /// Sets `n_q_factor` after verifying it lies within `1..=100`.
    pub fn set_q_factor(&mut self, q_factor: u32) -> VlcResult<()> {
        if !(OMX_IMAGE_QFACTOR_MIN..=OMX_IMAGE_QFACTOR_MAX).contains(&q_factor) {
            return Err(VlcError::InvalidArg(format!(
                "JPEG Q factor {q_factor} must be in {OMX_IMAGE_QFACTOR_MIN}..={OMX_IMAGE_QFACTOR_MAX}"
            )));
        }
        self.n_q_factor = q_factor;
        Ok(())
    }
}

/// Quantization table type (`OMX_IMAGE_QUANTIZATIONTABLETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxImageQuantizationTableType {
    #[default]
    Luma = 0,
    Chroma = 1,
    ChromaCb = 2,
    ChromaCr = 3,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxImageQuantizationTableType {
    /// Converts a raw `u32` discriminant to `OmxImageQuantizationTableType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Luma),
            1 => Some(Self::Chroma),
            2 => Some(Self::ChromaCb),
            3 => Some(Self::ChromaCr),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OmxImageQuantizationTableType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_u32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "unknown OMX_IMAGE_QUANTIZATIONTABLETYPE: 0x{value:08x}"
            ))
        })
    }
}

/// JPEG quantization table parameter (`OMX_IMAGE_PARAM_QUANTIZATIONTABLETYPE`).
///
/// Coefficients are stored in linear row-major order (`row 1 .. row 8`, 64 bytes in `0..=255`).
/// The component applies zig-zag reordering internally if required.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxImageParamQuantizationTableType {
    /// Size of the structure in bytes.
    pub n_size: u32,
    /// OMX specification version information.
    pub n_version: OmxVersionType,
    /// Port that this structure applies to.
    pub n_port_index: u32,
    /// Quantization table type.
    pub e_quantization_table: OmxImageQuantizationTableType,
    /// 8x8 quantization coefficients stored in row-major linear order (`0..=255`).
    pub n_quantization_matrix: [u8; OMX_IMAGE_QUANTIZATION_MATRIX_LEN],
}

impl Default for OmxImageParamQuantizationTableType {
    fn default() -> Self {
        Self::new(
            0,
            OmxImageQuantizationTableType::Luma,
            [0u8; OMX_IMAGE_QUANTIZATION_MATRIX_LEN],
        )
    }
}

impl OmxImageParamQuantizationTableType {
    /// Creates a quantization table parameter for `port_index`.
    pub const fn new(
        port_index: u32,
        table_type: OmxImageQuantizationTableType,
        matrix: [u8; OMX_IMAGE_QUANTIZATION_MATRIX_LEN],
    ) -> Self {
        Self {
            n_size: std::mem::size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: port_index,
            e_quantization_table: table_type,
            n_quantization_matrix: matrix,
        }
    }
}

/// Huffman table type (`OMX_IMAGE_HUFFMANTABLETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxImageHuffmanTableType {
    #[default]
    Ac = 0,
    Dc = 1,
    AcLuma = 2,
    AcChroma = 3,
    DcLuma = 4,
    DcChroma = 5,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxImageHuffmanTableType {
    /// Converts a raw `u32` discriminant to `OmxImageHuffmanTableType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Ac),
            1 => Some(Self::Dc),
            2 => Some(Self::AcLuma),
            3 => Some(Self::AcChroma),
            4 => Some(Self::DcLuma),
            5 => Some(Self::DcChroma),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns the documented symbol table limit (`16` for DC tables, `162` for AC tables,
    /// `256` for extension values).
    pub const fn max_symbols(self) -> usize {
        match self {
            Self::Dc | Self::DcLuma | Self::DcChroma => OMX_IMAGE_HUFFMAN_DC_USED_LEN,
            Self::Ac | Self::AcLuma | Self::AcChroma => OMX_IMAGE_HUFFMAN_AC_USED_LEN,
            Self::KhronosExtensions | Self::VendorStartUnused | Self::Max => {
                OMX_IMAGE_HUFFMAN_TABLE_LEN
            }
        }
    }
}

impl TryFrom<u32> for OmxImageHuffmanTableType {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_u32(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown OMX_IMAGE_HUFFMANTABLETYPE: 0x{value:08x}"))
        })
    }
}

/// JPEG Huffman table (`OMX_IMAGE_PARAM_HUFFMANTTABLETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxImageParamHuffmanTableType {
    /// Size of the structure in bytes.
    pub n_size: u32,
    /// OMX specification version information.
    pub n_version: OmxVersionType,
    /// Port that this structure applies to.
    pub n_port_index: u32,
    /// Huffman table type.
    pub e_huffman_table: OmxImageHuffmanTableType,
    /// Number of Huffman codes of each possible bit length (`1..=16`).
    pub n_number_of_huffman_code_of_length: [u8; OMX_IMAGE_HUFFMAN_CODE_LENGTHS_LEN],
    /// Huffman symbol values (`0..=255`); DC uses up to 16 entries and AC uses up to 162 entries.
    pub n_huffman_table: [u8; OMX_IMAGE_HUFFMAN_TABLE_LEN],
}

impl Default for OmxImageParamHuffmanTableType {
    fn default() -> Self {
        Self::new(
            0,
            OmxImageHuffmanTableType::Ac,
            [0u8; OMX_IMAGE_HUFFMAN_CODE_LENGTHS_LEN],
            [0u8; OMX_IMAGE_HUFFMAN_TABLE_LEN],
        )
    }
}

impl OmxImageParamHuffmanTableType {
    /// Creates a Huffman table parameter for `port_index`.
    pub const fn new(
        port_index: u32,
        table_type: OmxImageHuffmanTableType,
        code_lengths: [u8; OMX_IMAGE_HUFFMAN_CODE_LENGTHS_LEN],
        table: [u8; OMX_IMAGE_HUFFMAN_TABLE_LEN],
    ) -> Self {
        Self {
            n_size: std::mem::size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: port_index,
            e_huffman_table: table_type,
            n_number_of_huffman_code_of_length: code_lengths,
            n_huffman_table: table,
        }
    }

    /// Returns the total number of Huffman codes across all 16 bit-length buckets.
    pub fn total_code_count(&self) -> usize {
        self.n_number_of_huffman_code_of_length
            .iter()
            .map(|&count| count as usize)
            .sum()
    }

    /// Validates that the total code count fits within the table capacity and the
    /// documented AC (`162`) / DC (`16`) bounds.
    pub fn validate(&self) -> VlcResult<()> {
        let total = self.total_code_count();
        let max_allowed = self.e_huffman_table.max_symbols();
        if total > max_allowed {
            return Err(VlcError::InvalidArg(format!(
                "Huffman code count {total} exceeds max {max_allowed} for {:?}",
                self.e_huffman_table
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Upstream C-identifier type aliases for cross-file OMX port compatibility
// ---------------------------------------------------------------------------

#[allow(non_camel_case_types)]
pub type OMX_U8 = u8;
#[allow(non_camel_case_types)]
pub type OMX_S8 = i8;
#[allow(non_camel_case_types)]
pub type OMX_U16 = u16;
#[allow(non_camel_case_types)]
pub type OMX_S16 = i16;
#[allow(non_camel_case_types)]
pub type OMX_U32 = u32;
#[allow(non_camel_case_types)]
pub type OMX_S32 = i32;
#[allow(non_camel_case_types)]
pub type OMX_BOOL = OmxBool;
#[allow(non_camel_case_types)]
pub type OMX_VERSIONTYPE = OmxVersionType;
#[allow(non_camel_case_types)]
pub type OMX_COLOR_FORMATTYPE = OmxColorFormatType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_CODINGTYPE = OmxImageCodingType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_PORTDEFINITIONTYPE = OmxImagePortDefinitionType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_PARAM_PORTFORMATTYPE = OmxImageParamPortFormatType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_FLASHCONTROLTYPE = OmxImageFlashControlType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_PARAM_FLASHCONTROLTYPE = OmxImageParamFlashControlType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_FOCUSCONTROLTYPE = OmxImageFocusControlType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_CONFIG_FOCUSCONTROLTYPE = OmxImageConfigFocusControlType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_PARAM_QFACTORTYPE = OmxImageParamQFactorType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_QUANTIZATIONTABLETYPE = OmxImageQuantizationTableType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_PARAM_QUANTIZATIONTABLETYPE = OmxImageParamQuantizationTableType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_HUFFMANTABLETYPE = OmxImageHuffmanTableType;
#[allow(non_camel_case_types)]
pub type OMX_IMAGE_PARAM_HUFFMANTTABLETYPE = OmxImageParamHuffmanTableType;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_coding_discriminants_and_fourcc_mapping() {
        assert_eq!(OmxImageCodingType::Unused.as_u32(), 0);
        assert_eq!(OmxImageCodingType::AutoDetect.as_u32(), 1);
        assert_eq!(OmxImageCodingType::Jpeg.as_u32(), 2);
        assert_eq!(OmxImageCodingType::Bmp.as_u32(), 9);
        assert_eq!(OmxImageCodingType::KhronosExtensions.as_u32(), 0x6F00_0000);
        assert_eq!(OmxImageCodingType::VendorStartUnused.as_u32(), 0x7F00_0000);
        assert_eq!(OmxImageCodingType::Max.as_u32(), 0x7FFF_FFFF);

        assert_eq!(OmxImageCodingType::try_from(7), Ok(OmxImageCodingType::Png));
        assert!(OmxImageCodingType::try_from(42).is_err());

        let jpeg_fourcc = OmxImageCodingType::Jpeg.to_vlc_fourcc().unwrap();
        assert_eq!(OmxImageCodingType::from_vlc_fourcc(jpeg_fourcc), OmxImageCodingType::Jpeg);
        assert_eq!(OmxImageCodingType::Png.mime_type(), Some("image/png"));
        assert!(!OmxImageCodingType::Unused.is_compressed());
        assert!(OmxImageCodingType::Jpeg2k.is_compressed());
    }

    #[test]
    fn version_packing_and_q_factor_validation() {
        let ver = OmxVersionType::SPEC_1_1_2_0;
        let word = ver.to_u32();
        assert_eq!(word, OMX_VERSION_1_1_2_0);
        assert_eq!(OmxVersionType::from_u32(word), ver);

        let mut qf = OmxImageParamQFactorType::default();
        assert_eq!(qf.n_q_factor, 75);
        assert!(qf.validate().is_ok());
        assert!(qf.set_q_factor(1).is_ok());
        assert!(qf.set_q_factor(100).is_ok());
        assert!(qf.set_q_factor(0).is_err());
        assert!(qf.set_q_factor(101).is_err());
        assert_eq!(qf.n_q_factor, 100);
    }

    #[test]
    fn port_definition_and_focus_validation() {
        let mut port = OmxImagePortDefinitionType {
            n_frame_width: 1920,
            n_frame_height: 1080,
            n_stride: -1920 * 4,
            e_compression_format: OmxImageCodingType::Unused,
            e_color_format: OmxColorFormatType::Format32bitARGB8888,
            ..Default::default()
        };
        assert!(port.is_uncompressed());
        assert!(port.is_bottom_up());
        assert!(port.validate().is_ok());

        port.e_color_format = OmxColorFormatType::Unused;
        assert!(port.validate().is_err());

        let mut focus = OmxImageConfigFocusControlType::new(
            0,
            OmxImageFocusControlType::Auto,
            10,
            9,
        );
        assert!(focus.validate().is_ok());
        focus.n_focus_step_index = 10;
        assert!(focus.validate().is_err());
    }

    #[test]
    fn huffman_and_quantization_tables_validate_bounds() {
        let qtable = OmxImageParamQuantizationTableType::default();
        assert_eq!(qtable.e_quantization_table, OmxImageQuantizationTableType::Luma);
        assert_eq!(qtable.n_quantization_matrix.len(), 64);

        let mut dc = OmxImageParamHuffmanTableType {
            e_huffman_table: OmxImageHuffmanTableType::DcLuma,
            ..Default::default()
        };
        dc.n_number_of_huffman_code_of_length[1] = 12;
        assert_eq!(dc.total_code_count(), 12);
        assert!(dc.validate().is_ok());

        dc.n_number_of_huffman_code_of_length[2] = 5;
        assert_eq!(dc.total_code_count(), 17);
        assert!(dc.validate().is_err());

        let mut ac = OmxImageParamHuffmanTableType {
            e_huffman_table: OmxImageHuffmanTableType::AcChroma,
            ..Default::default()
        };
        ac.n_number_of_huffman_code_of_length[15] = 162;
        assert!(ac.validate().is_ok());
    }
}
