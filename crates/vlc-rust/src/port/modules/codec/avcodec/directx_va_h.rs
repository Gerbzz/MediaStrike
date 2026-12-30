//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/directx_va.h`:
//! DirectX Generic Video Acceleration (`DXVA2` / `D3D11VA`) header contracts,
//! decoder mode descriptors, surface limits, and DXVA/D3D11 profile GUID aliases.
//!
//! Upstream source: `modules/codec/avcodec/directx_va.h`
//! Copyright (C) 2009 Geoffroy Couprie, 2009 Laurent Aimar, 2015 Steve Lhomme
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use std::fmt;

use crate::prelude::*;

/// Upstream compile-time flag indicating legacy libavcodec DXVA2 workarounds
/// (such as `FF_DXVA2_WORKAROUND_INTEL_CLEARVIDEO`) are absent.
pub const FF_DXVA_WORKAROUND_GONE: bool = true;

/// Maximum number of hardware decoder surfaces managed by DirectX VA (`MAX_SURFACE_COUNT`).
pub const MAX_SURFACE_COUNT: usize = 64;

/// Windows COM / DXVA 128-bit Globally Unique Identifier (`GUID`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Constructs a [`Guid`] from standard `DEFINE_GUID` components.
    pub const fn new(
        data1: u32,
        data2: u16,
        data3: u16,
        d0: u8,
        d1: u8,
        d2: u8,
        d3: u8,
        d4: u8,
        d5: u8,
        d6: u8,
        d7: u8,
    ) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4: [d0, d1, d2, d3, d4, d5, d6, d7],
        }
    }

    /// Encodes the GUID into canonical Windows mixed-endian 16-byte layout.
    pub const fn to_bytes_le(self) -> [u8; 16] {
        let b1 = self.data1.to_le_bytes();
        let b2 = self.data2.to_le_bytes();
        let b3 = self.data3.to_le_bytes();
        [
            b1[0], b1[1], b1[2], b1[3], b2[0], b2[1], b3[0], b3[1], self.data4[0], self.data4[1],
            self.data4[2], self.data4[3], self.data4[4], self.data4[5], self.data4[6],
            self.data4[7],
        ]
    }

    /// Decodes a GUID from canonical Windows mixed-endian 16-byte layout.
    pub const fn from_bytes_le(b: [u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            data2: u16::from_le_bytes([b[4], b[5]]),
            data3: u16::from_le_bytes([b[6], b[7]]),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        }
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Guid({self})")
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

/// Owned list of decoder input profile GUIDs (`input_list_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputList {
    pub list: Vec<Guid>,
}

impl InputList {
    /// Creates an empty [`InputList`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Wraps a vector of GUIDs as an [`InputList`].
    pub fn from_vec(list: Vec<Guid>) -> Self {
        Self { list }
    }

    /// Number of GUIDs in the list (`input_list_t::count`).
    pub fn count(&self) -> usize {
        self.list.len()
    }

    /// Returns `true` if no input GUIDs are present.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Returns a slice of the contained GUIDs.
    pub fn as_slice(&self) -> &[Guid] {
        &self.list
    }

    /// Returns `true` if `guid` is present in the list.
    pub fn contains(&self, guid: &Guid) -> bool {
        self.list.contains(guid)
    }

    /// Releases the list storage (`input_list_t::pf_release`).
    pub fn release(&mut self) {
        self.list.clear();
    }
}

/// FFmpeg / libavcodec codec identifier (`enum AVCodecID`) relevant to DirectX VA.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    Mpeg1Video,
    Mpeg2Video,
    Mpeg4,
    Wmv3,
    Vc1,
    H264,
    Hevc,
    Vp8,
    Vp9,
    Av1,
    Other(i32),
}

impl AvCodecId {
    /// Numeric representation matching `AV_CODEC_ID_*` sentinel `0` for `None`.
    pub const fn as_raw(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Mpeg1Video => 1,
            Self::Mpeg2Video => 2,
            Self::Mpeg4 => 12,
            Self::Wmv3 => 71,
            Self::Vc1 => 70,
            Self::H264 => 27,
            Self::Hevc => 173,
            Self::Vp8 => 139,
            Self::Vp9 => 167,
            Self::Av1 => 226,
            Self::Other(id) => id,
        }
    }

    /// Constructs an [`AvCodecId`] from a raw `AVCodecID` integer.
    pub const fn from_raw(id: i32) -> Self {
        match id {
            0 => Self::None,
            1 => Self::Mpeg1Video,
            2 => Self::Mpeg2Video,
            12 => Self::Mpeg4,
            27 => Self::H264,
            70 => Self::Vc1,
            71 => Self::Wmv3,
            139 => Self::Vp8,
            167 => Self::Vp9,
            173 => Self::Hevc,
            226 => Self::Av1,
            other => Self::Other(other),
        }
    }
}

/// Chroma subsampling shifts corresponding to the anonymous struct in `directx_va_mode_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ChromaSubsampling {
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
}

/// DirectX VA decoder mode description (`directx_va_mode_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirectxVaMode {
    pub name: &'static str,
    pub guid: Guid,
    pub bit_depth: i32,
    /// `1` for monochrome, `3` for YUV.
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub codec: AvCodecId,
    /// Supported codec profiles (empty means unrestricted / `NULL` in C;
    /// `0` or `-99` terminates C-style arrays if present).
    pub profiles: &'static [i32],
}

impl DirectxVaMode {
    /// Returns the chroma subsampling pair `(log2_chroma_w, log2_chroma_h)`.
    pub const fn chroma_subsampling(&self) -> ChromaSubsampling {
        ChromaSubsampling {
            log2_chroma_w: self.log2_chroma_w,
            log2_chroma_h: self.log2_chroma_h,
        }
    }

    /// Returns `true` when this mode targets a supported codec (`codec != AvCodecId::None`).
    pub const fn is_supported(&self) -> bool {
        !matches!(self.codec, AvCodecId::None)
    }

    /// Checks whether `profile` is accepted by this mode (`profiles` empty means any profile).
    pub fn supports_profile(&self, profile: i32) -> bool {
        if self.profiles.is_empty() {
            return true;
        }
        for &p in self.profiles {
            if p == 0 || p == -99 {
                break;
            }
            if p == profile {
                return true;
            }
        }
        false
    }

    /// Checks whether this mode matches the pixel format geometry and bit depth.
    pub fn matches_pixel_format(&self, desc: &AvPixFmtDescriptor) -> bool {
        self.bit_depth == i32::from(desc.bit_depth)
            && self.nb_components == desc.nb_components
            && self.log2_chroma_w == desc.log2_chroma_w
            && self.log2_chroma_h == desc.log2_chroma_h
    }
}

/// Video format parameters used by DirectX VA setup (`video_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

/// Elementary stream descriptor (`es_format_t` subset) passed to `directx_va_Setup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub video: VideoFormat,
}

/// Libavcodec decoder context subset (`AVCodecContext`) passed to `directx_va_Setup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub profile: i32,
    pub coded_width: i32,
    pub coded_height: i32,
    pub width: i32,
    pub height: i32,
    pub refs: i32,
    pub thread_count: i32,
}

/// Libavcodec pixel format descriptor subset (`AVPixFmtDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvPixFmtDescriptor {
    pub name: &'static str,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub bit_depth: u8,
}

/// Result returned by [`directx_va_setup_with_modes`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirectxSetupResult<'a> {
    pub mode: &'a DirectxVaMode,
    pub fmt_out: VideoFormat,
    pub surface_count: usize,
}

/// DirectX VA backend interface (`directx_sys_t`).
pub trait DirectxVaBackend {
    /// Read the list of possible input GUIDs (`pf_get_input_list`).
    fn get_input_list(&mut self) -> VlcResult<InputList>;

    /// Find a suitable decoder configuration for the input and set the
    /// internal state to use that output (`pf_setup_output`).
    fn setup_output(&mut self, mode: &DirectxVaMode, fmt: &VideoFormat) -> VlcResult<()>;
}

/// Parameters for adapter compatibility checking (`directx_va_canUseDecoder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DecoderCapabilityQuery {
    pub vendor_id: u32,
    pub device_id: u32,
    pub codec: Guid,
    pub driver_build: u32,
}

/// Computes the surface count required for a codec context, clamped to [`MAX_SURFACE_COUNT`].
pub fn compute_surface_count(avctx: &AvCodecContext) -> usize {
    let base = match avctx.codec_id {
        AvCodecId::H264 | AvCodecId::Hevc => {
            let refs = avctx.refs.max(16) as usize;
            refs + 2
        }
        AvCodecId::Vp9 | AvCodecId::Av1 => 10,
        _ => 4,
    };
    let threads = avctx.thread_count.max(1) as usize;
    base.saturating_add(threads).min(MAX_SURFACE_COUNT)
}

/// Pure-Rust implementation of the `directx_va_Setup` header contract against a caller-supplied
/// mode table and [`DirectxVaBackend`].
pub fn directx_va_setup_with_modes<'a, B: DirectxVaBackend>(
    backend: &mut B,
    modes: &'a [DirectxVaMode],
    avctx: &AvCodecContext,
    desc: &AvPixFmtDescriptor,
    es_fmt: &EsFormat,
    _flag_xbox: i32,
) -> VlcResult<DirectxSetupResult<'a>> {
    if es_fmt.cat != EsCategory::Video {
        return Err(VlcError::InvalidArg(
            "directx_va_Setup requires a video ES format".to_owned(),
        ));
    }

    let mut input_list = backend.get_input_list()?;
    if input_list.is_empty() {
        input_list.release();
        return Err(VlcError::NotFound(
            "no DirectX VA input GUIDs reported by device".to_owned(),
        ));
    }

    let profile = if avctx.profile != 0 {
        avctx.profile
    } else {
        es_fmt.profile
    };

    let selected = modes.iter().find(|mode| {
        mode.is_supported()
            && mode.codec == avctx.codec_id
            && mode.supports_profile(profile)
            && mode.matches_pixel_format(desc)
            && input_list.contains(&mode.guid)
    });

    input_list.release();

    let mode = selected.ok_or_else(|| {
        VlcError::Unsupported(format!(
            "no matching DirectX VA mode for codec {:?} ({}-bit)",
            avctx.codec_id, desc.bit_depth
        ))
    })?;

    let mut fmt_out = es_fmt.video;
    if fmt_out.width == 0 && avctx.coded_width > 0 {
        fmt_out.width = avctx.coded_width as u32;
    }
    if fmt_out.height == 0 && avctx.coded_height > 0 {
        fmt_out.height = avctx.coded_height as u32;
    }
    if fmt_out.visible_width == 0 && avctx.width > 0 {
        fmt_out.visible_width = avctx.width as u32;
    }
    if fmt_out.visible_height == 0 && avctx.height > 0 {
        fmt_out.visible_height = avctx.height as u32;
    }

    backend.setup_output(mode, &fmt_out)?;

    Ok(DirectxSetupResult {
        mode,
        fmt_out,
        surface_count: compute_surface_count(avctx),
    })
}

/// Validates baseline decoder capability parameters (`directx_va_canUseDecoder` header contract).
///
/// Rejects zeroed vendor/device IDs or an all-zero codec GUID.
pub fn directx_va_can_use_decoder(query: &DecoderCapabilityQuery) -> bool {
    query.vendor_id != 0 && query.device_id != 0 && query.codec != Guid::default()
}

// ============================================================================
// Standard DXVA / DXVA2 / D3D11 Decoder Profile GUIDs & Header Aliases
// (mirrors the MSVC / mingw-w64 preprocessor redirects in directx_va.h)
// ============================================================================

#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG2_VLD: Guid =
    Guid::new(0xee27417f, 0x5e28, 0x4e65, 0xbe, 0xea, 0x1d, 0x26, 0xb5, 0x08, 0xad, 0xc9);
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG2_MoComp: Guid =
    Guid::new(0xe6a9f44b, 0x61b0, 0x4563, 0x9e, 0xa4, 0x63, 0xd2, 0xa3, 0xc6, 0xfe, 0x66);
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG2_IDCT: Guid =
    Guid::new(0xbf22ad00, 0x03ea, 0x4690, 0x80, 0x77, 0x47, 0x33, 0x46, 0x20, 0x9b, 0x7e);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeMPEG1_VLD: Guid =
    Guid::new(0x6f3ec719, 0x3735, 0x42cc, 0x80, 0x63, 0x65, 0xcc, 0x3c, 0xb3, 0x66, 0x16);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeMPEG2and1_VLD: Guid =
    Guid::new(0x86695f12, 0x340e, 0x4f04, 0x9f, 0xd3, 0x92, 0x53, 0xdd, 0x32, 0x74, 0x60);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_A: Guid =
    Guid::new(0x1b81be64, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_B: Guid =
    Guid::new(0x1b81be65, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_C: Guid =
    Guid::new(0x1b81be66, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_D: Guid =
    Guid::new(0x1b81be67, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_E: Guid =
    Guid::new(0x1b81be68, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_F: Guid =
    Guid::new(0x1b81be69, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_VLD_Stereo_Progressive_NoFGT: Guid =
    Guid::new(0xd79be8da, 0x0cf1, 0x4c81, 0xb8, 0x2a, 0x69, 0xa4, 0xe2, 0x36, 0xf4, 0x3d);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_VLD_Stereo_NoFGT: Guid =
    Guid::new(0xf9aaccbb, 0xc2b6, 0x4cfc, 0x87, 0x79, 0x57, 0x07, 0xb1, 0x76, 0x05, 0x52);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeH264_VLD_Multiview_NoFGT: Guid =
    Guid::new(0x705b9d82, 0x76cf, 0x49d6, 0xb7, 0xe6, 0xac, 0x88, 0x72, 0xdb, 0x01, 0x3c);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeWMV8_A: Guid =
    Guid::new(0x1b81be80, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeWMV8_B: Guid =
    Guid::new(0x1b81be81, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeWMV9_A: Guid =
    Guid::new(0x1b81be90, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeWMV9_B: Guid =
    Guid::new(0x1b81be91, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeWMV9_C: Guid =
    Guid::new(0x1b81be94, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeVC1_A: Guid =
    Guid::new(0x1b81bea0, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeVC1_B: Guid =
    Guid::new(0x1b81bea1, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeVC1_C: Guid =
    Guid::new(0x1b81bea2, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeVC1_D: Guid =
    Guid::new(0x1b81bea3, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeVC1_D2010: Guid =
    Guid::new(0x1b81bea4, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeMPEG4pt2_VLD_Simple: Guid =
    Guid::new(0xefd64d74, 0xc9e8, 0x41d7, 0xa5, 0xe9, 0xe9, 0xb0, 0xe3, 0x9f, 0xa3, 0x19);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeMPEG4pt2_VLD_AdvSimple_NoGMC: Guid =
    Guid::new(0xed418a9f, 0x010d, 0x4eda, 0x9a, 0xe3, 0x9a, 0x65, 0x35, 0x8d, 0x8d, 0x2e);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeMPEG4pt2_VLD_AdvSimple_GMC: Guid =
    Guid::new(0xab998b5b, 0x4258, 0x44a9, 0x9f, 0xeb, 0x94, 0xe5, 0x97, 0xa6, 0xba, 0xae);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeHEVC_VLD_Main: Guid =
    Guid::new(0x5b11d51b, 0x2f4c, 0x4452, 0xbc, 0xc3, 0x09, 0xf2, 0xa1, 0x16, 0x0c, 0xc0);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeHEVC_VLD_Main10: Guid =
    Guid::new(0x107af0e0, 0xef1a, 0x4d19, 0xab, 0xa8, 0x67, 0xa1, 0x63, 0x07, 0x3d, 0x13);

#[allow(non_upper_case_globals)]
pub const DXVA_ModeVP8_VLD: Guid =
    Guid::new(0x90b899ea, 0x3a62, 0x4705, 0x88, 0xb3, 0x8d, 0xf0, 0x4b, 0x27, 0x44, 0xe7);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeVP9_VLD_Profile0: Guid =
    Guid::new(0x463707f8, 0xa1d0, 0x4585, 0x87, 0x6d, 0x83, 0xaa, 0x6d, 0x60, 0xb8, 0x9e);
#[allow(non_upper_case_globals)]
pub const DXVA_ModeVP9_VLD_10bit_Profile2: Guid =
    Guid::new(0xa4c749ef, 0x6ecf, 0x48aa, 0x84, 0x48, 0x50, 0xa7, 0xa1, 0x16, 0x5f, 0xf7);

// DXVA2_* equivalents redirected in directx_va.h
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG1_VLD: Guid = DXVA_ModeMPEG1_VLD;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG2and1_VLD: Guid = DXVA_ModeMPEG2and1_VLD;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_A: Guid = DXVA_ModeH264_A;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_B: Guid = DXVA_ModeH264_B;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_C: Guid = DXVA_ModeH264_C;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_D: Guid = DXVA_ModeH264_D;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_E: Guid = DXVA_ModeH264_E;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_F: Guid = DXVA_ModeH264_F;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_VLD_Stereo_Progressive_NoFGT: Guid =
    DXVA_ModeH264_VLD_Stereo_Progressive_NoFGT;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_VLD_Stereo_NoFGT: Guid = DXVA_ModeH264_VLD_Stereo_NoFGT;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeH264_VLD_Multiview_NoFGT: Guid = DXVA_ModeH264_VLD_Multiview_NoFGT;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeWMV8_A: Guid = DXVA_ModeWMV8_A;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeWMV8_B: Guid = DXVA_ModeWMV8_B;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeWMV9_A: Guid = DXVA_ModeWMV9_A;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeWMV9_B: Guid = DXVA_ModeWMV9_B;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeWMV9_C: Guid = DXVA_ModeWMV9_C;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVC1_A: Guid = DXVA_ModeVC1_A;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVC1_B: Guid = DXVA_ModeVC1_B;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVC1_C: Guid = DXVA_ModeVC1_C;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVC1_D: Guid = DXVA_ModeVC1_D;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVC1_D2010: Guid = DXVA_ModeVC1_D2010;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG4pt2_VLD_Simple: Guid = DXVA_ModeMPEG4pt2_VLD_Simple;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG4pt2_VLD_AdvSimple_NoGMC: Guid = DXVA_ModeMPEG4pt2_VLD_AdvSimple_NoGMC;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeMPEG4pt2_VLD_AdvSimple_GMC: Guid = DXVA_ModeMPEG4pt2_VLD_AdvSimple_GMC;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeHEVC_VLD_Main: Guid = DXVA_ModeHEVC_VLD_Main;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeHEVC_VLD_Main10: Guid = DXVA_ModeHEVC_VLD_Main10;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVP8_VLD: Guid = DXVA_ModeVP8_VLD;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVP9_VLD_Profile0: Guid = DXVA_ModeVP9_VLD_Profile0;
#[allow(non_upper_case_globals)]
pub const DXVA2_ModeVP9_VLD_10bit_Profile2: Guid = DXVA_ModeVP9_VLD_10bit_Profile2;

// D3D11_DECODER_PROFILE_* equivalents redirected in directx_va.h
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG2_VLD: Guid = DXVA2_ModeMPEG2_VLD;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG2_MOCOMP: Guid = DXVA2_ModeMPEG2_MoComp;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG2_IDCT: Guid = DXVA2_ModeMPEG2_IDCT;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG1_VLD: Guid = DXVA_ModeMPEG1_VLD;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG2and1_VLD: Guid = DXVA_ModeMPEG2and1_VLD;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_MOCOMP_NOFGT: Guid = DXVA_ModeH264_A;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_MOCOMP_FGT: Guid = DXVA_ModeH264_B;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_IDCT_NOFGT: Guid = DXVA_ModeH264_C;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_IDCT_FGT: Guid = DXVA_ModeH264_D;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_VLD_NOFGT: Guid = DXVA_ModeH264_E;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_VLD_FGT: Guid = DXVA_ModeH264_F;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_VLD_STEREO_PROGRESSIVE_NOFGT: Guid =
    DXVA_ModeH264_VLD_Stereo_Progressive_NoFGT;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_VLD_STEREO_NOFGT: Guid = DXVA_ModeH264_VLD_Stereo_NoFGT;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_H264_VLD_MULTIVIEW_NOFGT: Guid =
    DXVA_ModeH264_VLD_Multiview_NoFGT;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_WMV8_POSTPROC: Guid = DXVA_ModeWMV8_A;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_WMV8_MOCOMP: Guid = DXVA_ModeWMV8_B;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_WMV9_POSTPROC: Guid = DXVA_ModeWMV9_A;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_WMV9_MOCOMP: Guid = DXVA_ModeWMV9_B;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_WMV9_IDCT: Guid = DXVA_ModeWMV9_C;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VC1_POSTPROC: Guid = DXVA_ModeVC1_A;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VC1_MOCOMP: Guid = DXVA_ModeVC1_B;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VC1_IDCT: Guid = DXVA_ModeVC1_C;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VC1_VLD: Guid = DXVA_ModeVC1_D;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VC1_D2010: Guid = DXVA_ModeVC1_D2010;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG4PT2_VLD_SIMPLE: Guid = DXVA_ModeMPEG4pt2_VLD_Simple;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG4PT2_VLD_ADVSIMPLE_NOGMC: Guid =
    DXVA_ModeMPEG4pt2_VLD_AdvSimple_NoGMC;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_MPEG4PT2_VLD_ADVSIMPLE_GMC: Guid =
    DXVA_ModeMPEG4pt2_VLD_AdvSimple_GMC;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_HEVC_VLD_MAIN: Guid = DXVA_ModeHEVC_VLD_Main;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_HEVC_VLD_MAIN10: Guid = DXVA_ModeHEVC_VLD_Main10;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VP8_VLD: Guid = DXVA_ModeVP8_VLD;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VP9_VLD_PROFILE0: Guid = DXVA_ModeVP9_VLD_Profile0;
#[allow(non_upper_case_globals)]
pub const D3D11_DECODER_PROFILE_VP9_VLD_10BIT_PROFILE2: Guid = DXVA_ModeVP9_VLD_10bit_Profile2;

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        inputs: Vec<Guid>,
        configured_mode: Option<String>,
        configured_dims: Option<(u32, u32)>,
    }

    impl DirectxVaBackend for MockBackend {
        fn get_input_list(&mut self) -> VlcResult<InputList> {
            Ok(InputList::from_vec(self.inputs.clone()))
        }

        fn setup_output(&mut self, mode: &DirectxVaMode, fmt: &VideoFormat) -> VlcResult<()> {
            self.configured_mode = Some(mode.name.to_owned());
            self.configured_dims = Some((fmt.width, fmt.height));
            Ok(())
        }
    }

    #[test]
    fn guid_aliases_and_roundtrip_bytes() {
        assert_eq!(DXVA_ModeH264_E, DXVA2_ModeH264_E);
        assert_eq!(DXVA_ModeH264_E, D3D11_DECODER_PROFILE_H264_VLD_NOFGT);
        assert_eq!(DXVA2_ModeMPEG2_VLD, D3D11_DECODER_PROFILE_MPEG2_VLD);
        assert_eq!(
            DXVA_ModeHEVC_VLD_Main10,
            D3D11_DECODER_PROFILE_HEVC_VLD_MAIN10
        );

        let bytes = DXVA_ModeHEVC_VLD_Main10.to_bytes_le();
        assert_eq!(Guid::from_bytes_le(bytes), DXVA_ModeHEVC_VLD_Main10);
        assert_eq!(
            DXVA_ModeHEVC_VLD_Main10.to_string(),
            "107AF0E0-EF1A-4D19-ABA8-67A163073D13"
        );
    }

    #[test]
    fn mode_profile_matching_and_surface_clamping() {
        static H264_PROFILES: [i32; 4] = [66, 77, 100, 0];
        let mode = DirectxVaMode {
            name: "H.264 VLD NoFGT",
            guid: DXVA_ModeH264_E,
            bit_depth: 8,
            nb_components: 3,
            log2_chroma_w: 1,
            log2_chroma_h: 1,
            codec: AvCodecId::H264,
            profiles: &H264_PROFILES,
        };

        assert!(mode.is_supported());
        assert!(mode.supports_profile(100));
        assert!(!mode.supports_profile(110));
        assert_eq!(
            mode.chroma_subsampling(),
            ChromaSubsampling {
                log2_chroma_w: 1,
                log2_chroma_h: 1
            }
        );

        let avctx = AvCodecContext {
            codec_id: AvCodecId::H264,
            refs: 16,
            thread_count: 100,
            ..AvCodecContext::default()
        };
        assert_eq!(MAX_SURFACE_COUNT, 64);
        assert_eq!(compute_surface_count(&avctx), MAX_SURFACE_COUNT);
    }

    #[test]
    fn setup_with_modes_selects_matching_guid_and_populates_dimensions() {
        static HEVC_PROFILES: [i32; 2] = [1, 0];
        let modes = [
            DirectxVaMode {
                name: "HEVC Main",
                guid: DXVA_ModeHEVC_VLD_Main,
                bit_depth: 8,
                nb_components: 3,
                log2_chroma_w: 1,
                log2_chroma_h: 1,
                codec: AvCodecId::Hevc,
                profiles: &HEVC_PROFILES,
            },
            DirectxVaMode {
                name: "HEVC Main 10",
                guid: DXVA_ModeHEVC_VLD_Main10,
                bit_depth: 10,
                nb_components: 3,
                log2_chroma_w: 1,
                log2_chroma_h: 1,
                codec: AvCodecId::Hevc,
                profiles: &[],
            },
        ];

        let mut backend = MockBackend {
            inputs: vec![DXVA_ModeVP9_VLD_Profile0, DXVA_ModeHEVC_VLD_Main10],
            configured_mode: None,
            configured_dims: None,
        };
        let avctx = AvCodecContext {
            codec_id: AvCodecId::Hevc,
            profile: 2,
            coded_width: 3840,
            coded_height: 2160,
            width: 3840,
            height: 2160,
            refs: 6,
            thread_count: 4,
        };
        let desc = AvPixFmtDescriptor {
            name: "yuv420p10le",
            nb_components: 3,
            log2_chroma_w: 1,
            log2_chroma_h: 1,
            bit_depth: 10,
        };
        let es_fmt = EsFormat {
            cat: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"hevc"),
            profile: 2,
            level: 150,
            video: VideoFormat::default(),
        };

        let result = directx_va_setup_with_modes(&mut backend, &modes, &avctx, &desc, &es_fmt, 0)
            .expect("HEVC Main 10 mode should match");
        assert_eq!(result.mode.guid, DXVA_ModeHEVC_VLD_Main10);
        assert_eq!(result.fmt_out.width, 3840);
        assert_eq!(result.fmt_out.height, 2160);
        assert_eq!(backend.configured_mode.as_deref(), Some("HEVC Main 10"));
        assert_eq!(backend.configured_dims, Some((3840, 2160)));
    }

    #[test]
    fn capability_query_rejects_zero_identifiers() {
        assert!(!directx_va_can_use_decoder(&DecoderCapabilityQuery {
            vendor_id: 0,
            device_id: 0x1234,
            codec: DXVA_ModeH264_E,
            driver_build: 100,
        }));
        assert!(!directx_va_can_use_decoder(&DecoderCapabilityQuery {
            vendor_id: 0x8086,
            device_id: 0x1234,
            codec: Guid::default(),
            driver_build: 100,
        }));
        assert!(directx_va_can_use_decoder(&DecoderCapabilityQuery {
            vendor_id: 0x8086,
            device_id: 0x5912,
            codec: DXVA_ModeH264_E,
            driver_build: 100,
        }));
    }
}
