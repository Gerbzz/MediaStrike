//! DirectX Generic Video Acceleration (`directx_va`) helpers.
//!
//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/directx_va.c`
//! (and supporting declarations from `modules/codec/avcodec/directx_va.h`).
//!
//! Copyright (C) 2009 Geoffroy Couprie
//! Copyright (C) 2009 Laurent Aimar
//! Copyright (C) 2015 Steve Lhomme
//!
//! Authors: Geoffroy Couprie <geal@videolan.org>
//!          Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//!          Steve Lhomme <robux4@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Maximum number of surfaces supported by DirectX VA (`MAX_SURFACE_COUNT`).
pub const MAX_SURFACE_COUNT: u32 = 64;

/// Frame-level multithreading flag (`FF_THREAD_FRAME`).
pub const FF_THREAD_FRAME: u32 = 1;

/// FFmpeg DXVA2 Intel ClearVideo workaround flag (`FF_DXVA2_WORKAROUND_INTEL_CLEARVIDEO`).
pub const FF_DXVA2_WORKAROUND_INTEL_CLEARVIDEO: i32 = 2;

/// Unknown FFmpeg profile sentinel (`AV_PROFILE_UNKNOWN` / `FF_PROFILE_UNKNOWN`).
pub const AV_PROFILE_UNKNOWN: i32 = -99;

/// MPEG-2 profile constants (`AV_PROFILE_MPEG2_*`).
pub const AV_PROFILE_MPEG2_MAIN: i32 = 4;
pub const AV_PROFILE_MPEG2_SIMPLE: i32 = 5;

/// H.264 profile constants (`AV_PROFILE_H264_*`).
pub const AV_PROFILE_H264_CONSTRAINED: i32 = 1 << 9;
pub const AV_PROFILE_H264_BASELINE: i32 = 66;
pub const AV_PROFILE_H264_CONSTRAINED_BASELINE: i32 = 66 | AV_PROFILE_H264_CONSTRAINED;
pub const AV_PROFILE_H264_MAIN: i32 = 77;
pub const AV_PROFILE_H264_HIGH: i32 = 100;

/// HEVC profile constants (`AV_PROFILE_HEVC_*`).
pub const AV_PROFILE_HEVC_MAIN: i32 = 1;
pub const AV_PROFILE_HEVC_MAIN_10: i32 = 2;
pub const AV_PROFILE_HEVC_REXT: i32 = 4;

/// VP9 profile constants (`AV_PROFILE_VP9_*`).
pub const AV_PROFILE_VP9_0: i32 = 0;
pub const AV_PROFILE_VP9_2: i32 = 2;

/// AV1 profile constants (`AV_PROFILE_AV1_*`).
pub const AV_PROFILE_AV1_MAIN: i32 = 0;
pub const AV_PROFILE_AV1_HIGH: i32 = 1;
pub const AV_PROFILE_AV1_PROFESSIONAL: i32 = 2;

/// Windows/COM GUID representation (`GUID` / `vlc_guid_t` from `vlc_codecs.h`).
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Constructs a GUID matching the Windows `DEFINE_GUID` macro layout.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        data1: u32,
        data2: u16,
        data3: u16,
        d4_0: u8,
        d4_1: u8,
        d4_2: u8,
        d4_3: u8,
        d4_4: u8,
        d4_5: u8,
        d4_6: u8,
        d4_7: u8,
    ) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4: [d4_0, d4_1, d4_2, d4_3, d4_4, d4_5, d4_6, d4_7],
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
            "0x{:08x}-0x{:04x}-0x{:04x}-0x{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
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

/// Compares two GUIDs for equality (`IsEqualGUID`).
#[inline]
pub fn is_equal_guid(a: &Guid, b: &Guid) -> bool {
    a == b
}

/// FFmpeg codec identifier subset relevant to DirectX VA (`enum AVCodecID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    Mpeg1Video,
    Mpeg2Video,
    H264,
    Vc1,
    Wmv3,
    Hevc,
    Vp9,
    Av1,
    Other(u32),
}

/// Profile lists matching upstream `PROF_*` tables.
pub const PROF_MPEG2_MAIN: &[i32] = &[AV_PROFILE_MPEG2_SIMPLE, AV_PROFILE_MPEG2_MAIN];

pub const PROF_H264_HIGH: &[i32] = &[
    AV_PROFILE_H264_BASELINE,
    AV_PROFILE_H264_CONSTRAINED_BASELINE,
    AV_PROFILE_H264_MAIN,
    AV_PROFILE_H264_HIGH,
];

pub const PROF_HEVC_MAIN: &[i32] = &[AV_PROFILE_HEVC_MAIN];

pub const PROF_HEVC_MAIN10: &[i32] = &[AV_PROFILE_HEVC_MAIN, AV_PROFILE_HEVC_MAIN_10];

pub const PROF_HEVC_MAIN_REXT: &[i32] = &[AV_PROFILE_HEVC_REXT];

pub const PROF_VP9_MAIN: &[i32] = &[AV_PROFILE_VP9_0];

pub const PROF_VP9_10: &[i32] = &[AV_PROFILE_VP9_2];

pub const PROF_AV1_MAIN: &[i32] = &[AV_PROFILE_AV1_MAIN];

pub const PROF_AV1_HIGH: &[i32] = &[AV_PROFILE_AV1_HIGH, AV_PROFILE_AV1_MAIN];

pub const PROF_AV1_PRO: &[i32] = &[AV_PROFILE_AV1_PROFESSIONAL];

// ---------------------------------------------------------------------------
// DXVA Decoder Profile GUIDs
// ---------------------------------------------------------------------------

pub const DXVA_MODE_HEVC_VLD_MAIN12: Guid = Guid::new(0x1a72925f, 0x0c2c, 0x4f15, 0x96, 0xfb, 0xb1, 0x7d, 0x14, 0x73, 0x60, 0x3f);
pub const DXVA_MODE_HEVC_VLD_MAIN10_422: Guid = Guid::new(0x0bac4fe5, 0x1532, 0x4429, 0xa8, 0x54, 0xf8, 0x4d, 0xe0, 0x49, 0x53, 0xdb);
pub const DXVA_MODE_HEVC_VLD_MAIN12_422: Guid = Guid::new(0x55bcac81, 0xf311, 0x4093, 0xa7, 0xd0, 0x1c, 0xbc, 0x0b, 0x84, 0x9b, 0xee);
pub const DXVA_MODE_HEVC_VLD_MAIN_444: Guid = Guid::new(0x4008018f, 0xf537, 0x4b36, 0x98, 0xcf, 0x61, 0xaf, 0x8a, 0x2c, 0x1a, 0x33);
pub const DXVA_MODE_HEVC_VLD_MAIN10_444: Guid = Guid::new(0x0dabeffa, 0x4458, 0x4602, 0xbc, 0x03, 0x07, 0x95, 0x65, 0x9d, 0x61, 0x7c);
pub const DXVA_MODE_HEVC_VLD_MAIN12_444: Guid = Guid::new(0x9798634d, 0xfe9d, 0x48e5, 0xb4, 0xda, 0xdb, 0xec, 0x45, 0xb3, 0xdf, 0x01);

pub const DXVA_MODE_MPEG2_AND_1_VLD: Guid = Guid::new(0x86695f12, 0x340e, 0x4f04, 0x9f, 0xd3, 0x92, 0x53, 0xdd, 0x32, 0x74, 0x60);
pub const DXVA_MODE_MPEG1_VLD: Guid = Guid::new(0x6f3ec719, 0x3735, 0x42cc, 0x80, 0x63, 0x65, 0xcc, 0x3c, 0xb3, 0x66, 0x16);
pub const DXVA2_MODE_MPEG2_VLD: Guid = Guid::new(0xee27417f, 0x5e28, 0x4e65, 0xbe, 0xea, 0x1d, 0x26, 0xb5, 0x08, 0xad, 0xc9);
pub const DXVA2_MODE_MPEG2_IDCT: Guid = Guid::new(0xbf22ad00, 0x03ea, 0x4690, 0x80, 0x77, 0x47, 0x33, 0x46, 0x20, 0x9b, 0x7e);
pub const DXVA2_MODE_MPEG2_MO_COMP: Guid = Guid::new(0xe6a9f44b, 0x61b0, 0x4563, 0x9e, 0xa4, 0x63, 0xd2, 0xa3, 0xc6, 0xfe, 0x66);
pub const DXVA_MODE_H264_A: Guid = Guid::new(0x1b81be64, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H264_B: Guid = Guid::new(0x1b81be65, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H264_C: Guid = Guid::new(0x1b81be66, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H264_D: Guid = Guid::new(0x1b81be67, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H264_E: Guid = Guid::new(0x1b81be68, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H264_F: Guid = Guid::new(0x1b81be69, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H264_VLD_STEREO_PROGRESSIVE_NO_FGT: Guid = Guid::new(0xd79be8da, 0x0cf1, 0x4c81, 0xb8, 0x2a, 0x69, 0xa4, 0xe2, 0x36, 0xf4, 0x3d);
pub const DXVA_MODE_H264_VLD_STEREO_NO_FGT: Guid = Guid::new(0xf9aaccbb, 0xc2b6, 0x4cfc, 0x87, 0x79, 0x57, 0x07, 0xb1, 0x76, 0x05, 0x52);
pub const DXVA_MODE_H264_VLD_MULTIVIEW_NO_FGT: Guid = Guid::new(0x705b9d82, 0x76cf, 0x49d6, 0xb7, 0xe6, 0xac, 0x88, 0x72, 0xdb, 0x01, 0x3c);
pub const DXVA_MODE_WMV8_A: Guid = Guid::new(0x1b81be80, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_WMV8_B: Guid = Guid::new(0x1b81be81, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_WMV9_A: Guid = Guid::new(0x1b81be90, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_WMV9_B: Guid = Guid::new(0x1b81be91, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_WMV9_C: Guid = Guid::new(0x1b81be94, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_VC1_A: Guid = Guid::new(0x1b81bea0, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_VC1_B: Guid = Guid::new(0x1b81bea1, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_VC1_C: Guid = Guid::new(0x1b81bea2, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_VC1_D: Guid = Guid::new(0x1b81bea3, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_VC1_D2010: Guid = Guid::new(0x1b81bea4, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_MPEG4PT2_VLD_SIMPLE: Guid = Guid::new(0xefd64d74, 0xc9e8, 0x41d7, 0xa5, 0xe9, 0xe9, 0xb0, 0xe3, 0x9f, 0xa3, 0x19);
pub const DXVA_MODE_MPEG4PT2_VLD_ADV_SIMPLE_NO_GMC: Guid = Guid::new(0xed418a9f, 0x010d, 0x4eda, 0x9a, 0xe3, 0x9a, 0x65, 0x35, 0x8d, 0x8d, 0x2e);
pub const DXVA_MODE_MPEG4PT2_VLD_ADV_SIMPLE_GMC: Guid = Guid::new(0xab998b5b, 0x4258, 0x44a9, 0x9f, 0xeb, 0x94, 0xe5, 0x97, 0xa6, 0xba, 0xae);
pub const DXVA_MODE_HEVC_VLD_MAIN: Guid = Guid::new(0x5b11d51b, 0x2f4c, 0x4452, 0xbc, 0xc3, 0x09, 0xf2, 0xa1, 0x16, 0x0c, 0xc0);
pub const DXVA_MODE_HEVC_VLD_MAIN10: Guid = Guid::new(0x107af0e0, 0xef1a, 0x4d19, 0xab, 0xa8, 0x67, 0xa1, 0x63, 0x07, 0x3d, 0x13);
pub const DXVA_MODE_VP8_VLD: Guid = Guid::new(0x90b899ea, 0x3a62, 0x4705, 0x88, 0xb3, 0x8d, 0xf0, 0x4b, 0x27, 0x44, 0xe7);
pub const DXVA_MODE_VP9_VLD_PROFILE0: Guid = Guid::new(0x463707f8, 0xa1d0, 0x4585, 0x87, 0x6d, 0x83, 0xaa, 0x6d, 0x60, 0xb8, 0x9e);
pub const DXVA_MODE_VP9_VLD_10BIT_PROFILE2: Guid = Guid::new(0xa4c749ef, 0x6ecf, 0x48aa, 0x84, 0x48, 0x50, 0xa7, 0xa1, 0x16, 0x5f, 0xf7);

pub const DXVA_MODE_MPEG1_A: Guid = Guid::new(0x1b81be09, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_MPEG2_A: Guid = Guid::new(0x1b81be0a, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_MPEG2_B: Guid = Guid::new(0x1b81be0b, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_MPEG2_C: Guid = Guid::new(0x1b81be0c, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_MPEG2_D: Guid = Guid::new(0x1b81be0d, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

pub const DXVA_MODE_H261_A: Guid = Guid::new(0x1b81be01, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H261_B: Guid = Guid::new(0x1b81be02, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

pub const DXVA_MODE_H263_A: Guid = Guid::new(0x1b81be03, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H263_B: Guid = Guid::new(0x1b81be04, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H263_C: Guid = Guid::new(0x1b81be05, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H263_D: Guid = Guid::new(0x1b81be06, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H263_E: Guid = Guid::new(0x1b81be07, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);
pub const DXVA_MODE_H263_F: Guid = Guid::new(0x1b81be08, 0xa0c7, 0x11d3, 0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5);

pub const DXVA_MODE_H264_VLD_WITH_FMOASO_NO_FGT: Guid = Guid::new(0xd5f04ff9, 0x3418, 0x45d8, 0x95, 0x61, 0x32, 0xa7, 0x6a, 0xae, 0x2d, 0xdd);

// GUIDs not found in the Platform SDK
pub const DXVA_MODE_H264_VLD_MULTIVIEW: Guid = Guid::new(0x9901ccd3, 0xca12, 0x4b7e, 0x86, 0x7a, 0xe2, 0x22, 0x3d, 0x92, 0x55, 0xc3);
pub const DXVADDI_INTEL_MODE_H264_A: Guid = Guid::new(0x604f8e64, 0x4951, 0x4c54, 0x88, 0xfe, 0xab, 0xd2, 0x5c, 0x15, 0xb3, 0xd6);
pub const DXVADDI_INTEL_MODE_H264_C: Guid = Guid::new(0x604f8e66, 0x4951, 0x4c54, 0x88, 0xfe, 0xab, 0xd2, 0x5c, 0x15, 0xb3, 0xd6);
pub const DXVA_INTEL_H264_NO_FGT_CLEAR_VIDEO: Guid = Guid::new(0x604f8e68, 0x4951, 0x4c54, 0x88, 0xfe, 0xab, 0xd2, 0x5c, 0x15, 0xb3, 0xd6);
pub const DXVA_MODE_H264_VLD_NO_FGT_FLASH: Guid = Guid::new(0x4245f676, 0x2bbc, 0x4166, 0xa0, 0xbb, 0x54, 0xe7, 0xb8, 0x49, 0xc3, 0x80);

pub const DXVA_INTEL_VC1_CLEAR_VIDEO: Guid = Guid::new(0xbcc5db6d, 0xa2b6, 0x4af0, 0xac, 0xe4, 0xad, 0xb1, 0xf7, 0x87, 0xbc, 0x89);
pub const DXVA_INTEL_VC1_CLEAR_VIDEO_2: Guid = Guid::new(0xe07ec519, 0xe651, 0x4cd6, 0xac, 0x84, 0x13, 0x70, 0xcc, 0xee, 0xc8, 0x51);

pub const DXVA_NVIDIA_MPEG4_ASP: Guid = Guid::new(0x9947ec6f, 0x689b, 0x11dc, 0xa3, 0x20, 0x00, 0x19, 0xdb, 0xbc, 0x41, 0x84);
pub const DXVA_MODE_MPEG4PT2_VLD_ADV_SIMPLE_AVIVO: Guid = Guid::new(0x7c74adc6, 0xe2ba, 0x4ade, 0x86, 0xde, 0x30, 0xbe, 0xab, 0xb4, 0x0c, 0xc1);

pub const DXVA_MODE_HEVC_VLD_MAIN_INTEL: Guid = Guid::new(0x8c56eb1e, 0x2b47, 0x466f, 0x8d, 0x33, 0x7d, 0xbc, 0xd6, 0x3f, 0x3d, 0xf2);
pub const DXVA_MODE_HEVC_VLD_MAIN10_INTEL: Guid = Guid::new(0x75fc75f7, 0xc589, 0x4a07, 0xa2, 0x5b, 0x72, 0xe0, 0x3b, 0x03, 0x83, 0xb3);
pub const DXVA_MODE_HEVC_VLD_MAIN12_INTEL: Guid = Guid::new(0x8ff8a3aa, 0xc456, 0x4132, 0xb6, 0xef, 0x69, 0xd9, 0xdd, 0x72, 0x57, 0x1d);
pub const DXVA_MODE_HEVC_VLD_MAIN422_10_INTEL: Guid = Guid::new(0xe484dcb8, 0xcac9, 0x4859, 0x99, 0xf5, 0x5c, 0x0d, 0x45, 0x06, 0x90, 0x89);
pub const DXVA_MODE_HEVC_VLD_MAIN422_12_INTEL: Guid = Guid::new(0xc23dd857, 0x874b, 0x423c, 0xb6, 0xe0, 0x82, 0xce, 0xaa, 0x9b, 0x11, 0x8a);
pub const DXVA_MODE_HEVC_VLD_MAIN444_INTEL: Guid = Guid::new(0x41a5af96, 0xe415, 0x4b0c, 0x9d, 0x03, 0x90, 0x78, 0x58, 0xe2, 0x3e, 0x78);
pub const DXVA_MODE_HEVC_VLD_MAIN444_10_INTEL: Guid = Guid::new(0x6a6a81ba, 0x912a, 0x485d, 0xb5, 0x7f, 0xcc, 0xd2, 0xd3, 0x7b, 0x8d, 0x94);
pub const DXVA_MODE_HEVC_VLD_MAIN444_12_INTEL: Guid = Guid::new(0x5b08e35d, 0x0c66, 0x4c51, 0xa6, 0xf1, 0x89, 0xd0, 0x0c, 0xb2, 0xc1, 0x97);

pub const DXVA_MODE_H264_VLD_SVC_SCALABLE_BASELINE: Guid = Guid::new(0xc30700c4, 0xe384, 0x43e0, 0xb9, 0x82, 0x2d, 0x89, 0xee, 0x7f, 0x77, 0xc4);
pub const DXVA_MODE_H264_VLD_SVC_RESTRICTED_SCALABLE_BASELINE: Guid = Guid::new(0x9b8175d4, 0xd670, 0x4cf2, 0xa9, 0xf0, 0xfa, 0x56, 0xdf, 0x71, 0xa1, 0xae);
pub const DXVA_MODE_H264_VLD_SVC_SCALABLE_HIGH: Guid = Guid::new(0x728012c9, 0x66a8, 0x422f, 0x97, 0xe9, 0xb5, 0xe3, 0x9b, 0x51, 0xc0, 0x53);
pub const DXVA_MODE_H264_VLD_SVC_RESTRICTED_SCALABLE_HIGH_PROGRESSIVE: Guid = Guid::new(0x8efa5926, 0xbd9e, 0x4b04, 0x8b, 0x72, 0x8f, 0x97, 0x7d, 0xc4, 0x4c, 0x36);

pub const DXVA_MODE_VP9_VLD_INTEL: Guid = Guid::new(0x76988a52, 0xdf13, 0x419a, 0x8e, 0x64, 0xff, 0xcf, 0x4a, 0x33, 0x6c, 0xf5);

// AV1 GUIDs
pub const DXVA_MODE_AV1_VLD_PROFILE0: Guid = Guid::new(0xb8be4ccb, 0xcf53, 0x46ba, 0x8d, 0x59, 0xd6, 0xb8, 0xa6, 0xda, 0x5d, 0x2a);
pub const DXVA_MODE_AV1_VLD_PROFILE1: Guid = Guid::new(0x6936ff0f, 0x45b1, 0x4163, 0x9c, 0xc1, 0x64, 0x6e, 0xf6, 0x94, 0x61, 0x08);
pub const DXVA_MODE_AV1_VLD_PROFILE2: Guid = Guid::new(0x0c5f2aa1, 0xe541, 0x4089, 0xbb, 0x7b, 0x98, 0x11, 0x0a, 0x19, 0xd7, 0xc8);
pub const DXVA_MODE_AV1_VLD_12BIT_PROFILE2: Guid = Guid::new(0x17127009, 0xa00f, 0x4ce1, 0x99, 0x4e, 0xbf, 0x40, 0x81, 0xf6, 0xf3, 0xf0);
pub const DXVA_MODE_AV1_VLD_12BIT_PROFILE2_420: Guid = Guid::new(0x2d80bed6, 0x9cac, 0x4835, 0x9e, 0x91, 0x32, 0x7b, 0xbc, 0x4f, 0x9e, 0xe8);

/// DirectX VA decoder mode descriptor (`directx_va_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DirectxVaMode {
    pub name: &'static str,
    pub guid: Guid,
    pub bit_depth: i32,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub codec: AvCodecId,
    pub profiles: Option<&'static [i32]>,
    pub workaround: i32,
}

impl DirectxVaMode {
    const fn new(
        name: &'static str,
        guid: Guid,
        bit_depth: i32,
        chroma_w: u8,
        chroma_h: u8,
        codec: AvCodecId,
        profiles: Option<&'static [i32]>,
        workaround: i32,
    ) -> Self {
        Self {
            name,
            guid,
            bit_depth,
            nb_components: 3,
            log2_chroma_w: chroma_w,
            log2_chroma_h: chroma_h,
            codec,
            profiles,
            workaround,
        }
    }

    const fn mode_420_8b(
        name: &'static str,
        guid: Guid,
        codec: AvCodecId,
        profiles: Option<&'static [i32]>,
    ) -> Self {
        Self::new(name, guid, 8, 1, 1, codec, profiles, 0)
    }

    const fn mode_420_10b(
        name: &'static str,
        guid: Guid,
        codec: AvCodecId,
        profiles: Option<&'static [i32]>,
    ) -> Self {
        Self::new(name, guid, 10, 1, 1, codec, profiles, 0)
    }

    const fn mode_420_8b_unsupported(name: &'static str, guid: Guid) -> Self {
        Self::new(name, guid, 8, 1, 1, AvCodecId::None, None, 0)
    }
}

/// Priority-ordered DirectX VA decoder mode table (`DXVA_MODES`).
/// Preferred modes must come first.
pub const DXVA_MODES: &[DirectxVaMode] = &[
    // MPEG-1/2
    DirectxVaMode::mode_420_8b_unsupported("MPEG-1 decoder, restricted profile A", DXVA_MODE_MPEG1_A),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-2 decoder, restricted profile A", DXVA_MODE_MPEG2_A),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-2 decoder, restricted profile B", DXVA_MODE_MPEG2_B),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-2 decoder, restricted profile C", DXVA_MODE_MPEG2_C),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-2 decoder, restricted profile D", DXVA_MODE_MPEG2_D),

    DirectxVaMode::mode_420_8b("MPEG-2 variable-length decoder", DXVA2_MODE_MPEG2_VLD, AvCodecId::Mpeg2Video, Some(PROF_MPEG2_MAIN)),
    DirectxVaMode::mode_420_8b("MPEG-2 & MPEG-1 variable-length decoder", DXVA_MODE_MPEG2_AND_1_VLD, AvCodecId::Mpeg2Video, Some(PROF_MPEG2_MAIN)),
    DirectxVaMode::mode_420_8b("MPEG-2 & MPEG-1 variable-length decoder", DXVA_MODE_MPEG2_AND_1_VLD, AvCodecId::Mpeg1Video, None),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-2 motion compensation", DXVA2_MODE_MPEG2_MO_COMP),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-2 inverse discrete cosine transform", DXVA2_MODE_MPEG2_IDCT),

    // MPEG-1
    DirectxVaMode::mode_420_8b_unsupported("MPEG-1 variable-length decoder, no D pictures", DXVA_MODE_MPEG1_VLD),

    // H.264
    DirectxVaMode::mode_420_8b("H.264 variable-length decoder, film grain technology", DXVA_MODE_H264_F, AvCodecId::H264, Some(PROF_H264_HIGH)),
    DirectxVaMode::mode_420_8b("H.264 variable-length decoder, no film grain technology", DXVA_MODE_H264_E, AvCodecId::H264, Some(PROF_H264_HIGH)),
    DirectxVaMode::new(
        "H.264 variable-length decoder, no film grain technology (Intel ClearVideo)",
        DXVA_INTEL_H264_NO_FGT_CLEAR_VIDEO,
        8,
        1,
        1,
        AvCodecId::H264,
        Some(PROF_H264_HIGH),
        FF_DXVA2_WORKAROUND_INTEL_CLEARVIDEO,
    ),
    DirectxVaMode::mode_420_8b("H.264 variable-length decoder, no film grain technology, FMO/ASO", DXVA_MODE_H264_VLD_WITH_FMOASO_NO_FGT, AvCodecId::H264, Some(PROF_H264_HIGH)),
    DirectxVaMode::mode_420_8b("H.264 variable-length decoder, no film grain technology, Flash", DXVA_MODE_H264_VLD_NO_FGT_FLASH, AvCodecId::H264, Some(PROF_H264_HIGH)),

    DirectxVaMode::mode_420_8b_unsupported("H.264 inverse discrete cosine transform, film grain technology", DXVA_MODE_H264_D),
    DirectxVaMode::mode_420_8b_unsupported("H.264 inverse discrete cosine transform, no film grain technology", DXVA_MODE_H264_C),
    DirectxVaMode::mode_420_8b_unsupported("H.264 inverse discrete cosine transform, no film grain technology (Intel)", DXVADDI_INTEL_MODE_H264_C),

    DirectxVaMode::mode_420_8b_unsupported("H.264 motion compensation, film grain technology", DXVA_MODE_H264_B),
    DirectxVaMode::mode_420_8b_unsupported("H.264 motion compensation, no film grain technology", DXVA_MODE_H264_A),
    DirectxVaMode::mode_420_8b_unsupported("H.264 motion compensation, no film grain technology (Intel)", DXVADDI_INTEL_MODE_H264_A),

    // Stereo / Multiview H.264
    DirectxVaMode::mode_420_8b_unsupported("H.264 stereo high profile, mbs flag set", DXVA_MODE_H264_VLD_STEREO_PROGRESSIVE_NO_FGT),
    DirectxVaMode::mode_420_8b_unsupported("H.264 stereo high profile", DXVA_MODE_H264_VLD_STEREO_NO_FGT),
    DirectxVaMode::mode_420_8b_unsupported("H.264 multiview high profile", DXVA_MODE_H264_VLD_MULTIVIEW_NO_FGT),

    // SVC
    DirectxVaMode::mode_420_8b_unsupported("H.264 scalable video coding, Scalable Baseline Profile", DXVA_MODE_H264_VLD_SVC_SCALABLE_BASELINE),
    DirectxVaMode::mode_420_8b_unsupported("H.264 scalable video coding, Scalable Constrained Baseline Profile", DXVA_MODE_H264_VLD_SVC_RESTRICTED_SCALABLE_BASELINE),
    DirectxVaMode::mode_420_8b_unsupported("H.264 scalable video coding, Scalable High Profile", DXVA_MODE_H264_VLD_SVC_SCALABLE_HIGH),
    DirectxVaMode::mode_420_8b_unsupported("H.264 scalable video coding, Scalable Constrained High Profile", DXVA_MODE_H264_VLD_SVC_RESTRICTED_SCALABLE_HIGH_PROGRESSIVE),

    // WMV
    DirectxVaMode::mode_420_8b_unsupported("Windows Media Video 8 motion compensation", DXVA_MODE_WMV8_B),
    DirectxVaMode::mode_420_8b_unsupported("Windows Media Video 8 post processing", DXVA_MODE_WMV8_A),

    DirectxVaMode::mode_420_8b_unsupported("Windows Media Video 9 IDCT", DXVA_MODE_WMV9_C),
    DirectxVaMode::mode_420_8b_unsupported("Windows Media Video 9 motion compensation", DXVA_MODE_WMV9_B),
    DirectxVaMode::mode_420_8b_unsupported("Windows Media Video 9 post processing", DXVA_MODE_WMV9_A),

    // VC-1
    DirectxVaMode::mode_420_8b("VC-1 variable-length decoder", DXVA_MODE_VC1_D, AvCodecId::Vc1, None),
    DirectxVaMode::mode_420_8b("VC-1 variable-length decoder", DXVA_MODE_VC1_D, AvCodecId::Wmv3, None),
    DirectxVaMode::mode_420_8b("VC-1 variable-length decoder", DXVA_MODE_VC1_D2010, AvCodecId::Vc1, None),
    DirectxVaMode::mode_420_8b("VC-1 variable-length decoder", DXVA_MODE_VC1_D2010, AvCodecId::Wmv3, None),
    DirectxVaMode::mode_420_8b_unsupported("VC-1 variable-length decoder 2 (Intel)", DXVA_INTEL_VC1_CLEAR_VIDEO_2),
    DirectxVaMode::mode_420_8b_unsupported("VC-1 variable-length decoder (Intel)", DXVA_INTEL_VC1_CLEAR_VIDEO),

    DirectxVaMode::mode_420_8b_unsupported("VC-1 inverse discrete cosine transform", DXVA_MODE_VC1_C),
    DirectxVaMode::mode_420_8b_unsupported("VC-1 motion compensation", DXVA_MODE_VC1_B),
    DirectxVaMode::mode_420_8b_unsupported("VC-1 post processing", DXVA_MODE_VC1_A),

    // MPEG-4 Part 2 (Xvid/DivX)
    DirectxVaMode::mode_420_8b_unsupported("MPEG-4 Part 2 nVidia bitstream decoder", DXVA_NVIDIA_MPEG4_ASP),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-4 Part 2 variable-length decoder, Simple Profile", DXVA_MODE_MPEG4PT2_VLD_SIMPLE),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-4 Part 2 variable-length decoder, Simple&Advanced Profile, no GMC", DXVA_MODE_MPEG4PT2_VLD_ADV_SIMPLE_NO_GMC),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-4 Part 2 variable-length decoder, Simple&Advanced Profile, GMC", DXVA_MODE_MPEG4PT2_VLD_ADV_SIMPLE_GMC),
    DirectxVaMode::mode_420_8b_unsupported("MPEG-4 Part 2 variable-length decoder, Simple&Advanced Profile, Avivo", DXVA_MODE_MPEG4PT2_VLD_ADV_SIMPLE_AVIVO),

    // HEVC (Intel specific GUID support first)
    DirectxVaMode::mode_420_8b("HEVC Main profile (Intel)", DXVA_MODE_HEVC_VLD_MAIN_INTEL, AvCodecId::Hevc, Some(PROF_HEVC_MAIN)),
    DirectxVaMode::mode_420_10b("HEVC Main 10 profile (Intel)", DXVA_MODE_HEVC_VLD_MAIN10_INTEL, AvCodecId::Hevc, Some(PROF_HEVC_MAIN10)),
    DirectxVaMode::new("HEVC Main profile 4:2:2 Range Extension (Intel)", DXVA_MODE_HEVC_VLD_MAIN12_INTEL, 8, 1, 0, AvCodecId::Hevc, None, 0),
    DirectxVaMode::new("HEVC Main 10 profile 4:2:2 Range Extension (Intel)", DXVA_MODE_HEVC_VLD_MAIN422_10_INTEL, 10, 1, 0, AvCodecId::Hevc, None, 0),
    DirectxVaMode::new("HEVC Main 12 profile 4:2:2 Range Extension (Intel)", DXVA_MODE_HEVC_VLD_MAIN422_12_INTEL, 12, 1, 0, AvCodecId::Hevc, None, 0),
    DirectxVaMode::new("HEVC Main profile 4:4:4 Range Extension (Intel)", DXVA_MODE_HEVC_VLD_MAIN444_INTEL, 8, 0, 0, AvCodecId::Hevc, None, 0),
    DirectxVaMode::new("HEVC Main 10 profile 4:4:4 Range Extension (Intel)", DXVA_MODE_HEVC_VLD_MAIN444_10_INTEL, 10, 0, 0, AvCodecId::Hevc, None, 0),
    DirectxVaMode::new("HEVC Main 12 profile 4:4:4 Range Extension (Intel)", DXVA_MODE_HEVC_VLD_MAIN444_12_INTEL, 12, 0, 0, AvCodecId::Hevc, None, 0),

    DirectxVaMode::mode_420_8b("HEVC Main profile", DXVA_MODE_HEVC_VLD_MAIN, AvCodecId::Hevc, Some(PROF_HEVC_MAIN)),
    DirectxVaMode::mode_420_10b("HEVC Main 10 profile", DXVA_MODE_HEVC_VLD_MAIN10, AvCodecId::Hevc, Some(PROF_HEVC_MAIN10)),
    DirectxVaMode::new("HEVC Main profile 4:2:2 Range Extension", DXVA_MODE_HEVC_VLD_MAIN12, 8, 1, 0, AvCodecId::Hevc, Some(PROF_HEVC_MAIN_REXT), 0),
    DirectxVaMode::new("HEVC Main 10 profile 4:2:2 Range Extension", DXVA_MODE_HEVC_VLD_MAIN10_422, 10, 1, 0, AvCodecId::Hevc, Some(PROF_HEVC_MAIN_REXT), 0),
    DirectxVaMode::new("HEVC Main 12 profile 4:2:2 Range Extension", DXVA_MODE_HEVC_VLD_MAIN12_422, 12, 1, 0, AvCodecId::Hevc, Some(PROF_HEVC_MAIN_REXT), 0),
    DirectxVaMode::new("HEVC Main profile 4:4:4 Range Extension", DXVA_MODE_HEVC_VLD_MAIN_444, 8, 0, 0, AvCodecId::Hevc, Some(PROF_HEVC_MAIN_REXT), 0),
    DirectxVaMode::new("HEVC Main 10 profile 4:4:4 Range Extension", DXVA_MODE_HEVC_VLD_MAIN10_444, 10, 0, 0, AvCodecId::Hevc, Some(PROF_HEVC_MAIN_REXT), 0),
    DirectxVaMode::new("HEVC Main 12 profile 4:4:4 Range Extension", DXVA_MODE_HEVC_VLD_MAIN12_444, 12, 0, 0, AvCodecId::Hevc, Some(PROF_HEVC_MAIN_REXT), 0),

    // H.261
    DirectxVaMode::mode_420_8b_unsupported("H.261 decoder, restricted profile A", DXVA_MODE_H261_A),
    DirectxVaMode::mode_420_8b_unsupported("H.261 decoder, restricted profile B", DXVA_MODE_H261_B),

    // H.263
    DirectxVaMode::mode_420_8b_unsupported("H.263 decoder, restricted profile A", DXVA_MODE_H263_A),
    DirectxVaMode::mode_420_8b_unsupported("H.263 decoder, restricted profile B", DXVA_MODE_H263_B),
    DirectxVaMode::mode_420_8b_unsupported("H.263 decoder, restricted profile C", DXVA_MODE_H263_C),
    DirectxVaMode::mode_420_8b_unsupported("H.263 decoder, restricted profile D", DXVA_MODE_H263_D),
    DirectxVaMode::mode_420_8b_unsupported("H.263 decoder, restricted profile E", DXVA_MODE_H263_E),
    DirectxVaMode::mode_420_8b_unsupported("H.263 decoder, restricted profile F", DXVA_MODE_H263_F),

    // VPx
    DirectxVaMode::mode_420_8b_unsupported("VP8", DXVA_MODE_VP8_VLD),
    DirectxVaMode::mode_420_8b("VP9 profile 0", DXVA_MODE_VP9_VLD_PROFILE0, AvCodecId::Vp9, Some(PROF_VP9_MAIN)),
    DirectxVaMode::mode_420_10b("VP9 profile 2", DXVA_MODE_VP9_VLD_10BIT_PROFILE2, AvCodecId::Vp9, Some(PROF_VP9_10)),
    DirectxVaMode::mode_420_8b_unsupported("VP9 profile Intel", DXVA_MODE_VP9_VLD_INTEL),

    // AV1
    DirectxVaMode::mode_420_8b("AV1 Main profile 8", DXVA_MODE_AV1_VLD_PROFILE0, AvCodecId::Av1, Some(PROF_AV1_MAIN)),
    DirectxVaMode::mode_420_10b("AV1 Main profile 10", DXVA_MODE_AV1_VLD_PROFILE0, AvCodecId::Av1, Some(PROF_AV1_MAIN)),
    DirectxVaMode::new("AV1 High profile 4:4:4 8", DXVA_MODE_AV1_VLD_PROFILE1, 8, 0, 0, AvCodecId::Av1, Some(PROF_AV1_HIGH), 0),
    DirectxVaMode::new("AV1 High profile 4:4:4 10", DXVA_MODE_AV1_VLD_PROFILE1, 10, 0, 0, AvCodecId::Av1, Some(PROF_AV1_HIGH), 0),
    DirectxVaMode::mode_420_8b("AV1 High profile 8", DXVA_MODE_AV1_VLD_PROFILE1, AvCodecId::Av1, Some(PROF_AV1_HIGH)),
    DirectxVaMode::mode_420_10b("AV1 High profile 10", DXVA_MODE_AV1_VLD_PROFILE1, AvCodecId::Av1, Some(PROF_AV1_HIGH)),
    DirectxVaMode::new("AV1 Professional profile 4:2:2 8", DXVA_MODE_AV1_VLD_PROFILE2, 8, 1, 0, AvCodecId::Av1, Some(PROF_AV1_PRO), 0),
    DirectxVaMode::new("AV1 Professional profile 4:2:2 10", DXVA_MODE_AV1_VLD_PROFILE2, 10, 1, 0, AvCodecId::Av1, Some(PROF_AV1_PRO), 0),
    DirectxVaMode::new("AV1 Professional 12-bit profile 4:2:2 8", DXVA_MODE_AV1_VLD_12BIT_PROFILE2, 8, 1, 0, AvCodecId::Av1, Some(PROF_AV1_PRO), 0),
    DirectxVaMode::new("AV1 Professional 12-bit profile 4:2:2 10", DXVA_MODE_AV1_VLD_12BIT_PROFILE2, 10, 1, 0, AvCodecId::Av1, Some(PROF_AV1_PRO), 0),
];

/// Component bit-depth descriptor (`AVComponentDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvComponentDescriptor {
    pub depth: i32,
}

/// Pixel format descriptor (`AVPixFmtDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvPixFmtDescriptor {
    pub name: String,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub comp: Vec<AvComponentDescriptor>,
}

/// Subset of `AVCodecContext` fields used by `directx_va_Setup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub profile: i32,
    pub coded_width: i32,
    pub coded_height: i32,
    pub active_thread_type: u32,
    pub thread_count: u32,
    pub framerate: VlcRational,
}

impl Default for AvCodecContext {
    fn default() -> Self {
        Self {
            codec_id: AvCodecId::None,
            profile: AV_PROFILE_UNKNOWN,
            coded_width: 0,
            coded_height: 0,
            active_thread_type: 0,
            thread_count: 0,
            framerate: VlcRational::new(0, 1),
        }
    }
}

/// Subset of `video_format_t` updated by `directx_va_Setup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_width: u32,
    pub i_height: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

/// Subset of `es_format_t` read by `directx_va_Setup` / `profile_supported`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub i_profile: i32,
    pub p_extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            i_profile: -1,
            p_extra: Vec::new(),
        }
    }
}

/// Trait abstracting the backend callbacks from `directx_sys_t`.
pub trait DirectxVaBackend {
    /// Read the list of supported decoder input GUIDs (`pf_get_input_list`).
    fn get_input_list(&mut self) -> VlcResult<Vec<Guid>>;

    /// Configure the decoder output for `mode` and `fmt_out` (`pf_setup_output`).
    fn setup_output(&mut self, mode: &DirectxVaMode, fmt_out: &VideoFormat) -> VlcResult<()>;
}

/// Aligns `v` up to a multiple of power-of-two `align` (`vlc_align`).
#[inline]
pub const fn vlc_align(v: usize, align: usize) -> usize {
    (v + (align - 1)) & !(align - 1)
}

/// Returns the human-readable decoder name for a DXVA mode GUID
/// (`directx_va_GetDecoderName`).
pub fn directx_va_get_decoder_name(guid: &Guid) -> String {
    for mode in DXVA_MODES {
        if is_equal_guid(&mode.guid, guid) {
            return mode.name.to_string();
        }
    }
    format!("Unknown decoder {guid}")
}

/// Extracts `(profile_idc, level_idc, nal_length_size)` from H.264 `avcC` or Annex B extradata
/// (`h264_get_profile_level`).
pub fn h264_get_profile_level(fmt: &EsFormat) -> Option<(u8, u8, Option<u8>)> {
    let extra = &fmt.p_extra;
    if extra.len() < 8 {
        return None;
    }

    let (sps, nal_len_size) = if extra[0] == 1 && extra.len() >= 12 {
        let nls = 1 + (extra[4] & 0x03);
        (&extra[8..], Some(nls))
    } else if extra[0] == 0 && extra[1] == 0 {
        if extra[2] == 0 && extra[3] == 1 {
            (&extra[4..], None)
        } else if extra[2] == 1 {
            (&extra[3..], None)
        } else {
            return None;
        }
    } else {
        return None;
    };

    if sps.len() < 4 || (sps[0] & 0x1f) != 7 {
        return None;
    }

    Some((sps[1], sps[3], nal_len_size))
}

/// Extracts `(profile_idc, level_idc, nal_length_size)` from HEVC `hvcC` extradata
/// (`hevc_get_profile_level`).
pub fn hevc_get_profile_level(fmt: &EsFormat) -> Option<(u8, u8, u8)> {
    let extra = &fmt.p_extra;
    if extra.len() < 23 || extra[0] != 1 {
        return None;
    }
    let profile = extra[1] & 0x1F;
    let level = extra[12];
    let nal_length_size = 1 + (extra[21] & 0x03);
    Some((profile, level, nal_length_size))
}

/// Checks whether `mode` supports the stream profile (`profile_supported`).
pub fn profile_supported(mode: &DirectxVaMode, fmt: &EsFormat, avctx: &AvCodecContext) -> bool {
    let Some(profiles) = mode.profiles else {
        return true;
    };

    let mut profile = if fmt.i_profile >= 0 {
        fmt.i_profile
    } else if avctx.profile != AV_PROFILE_UNKNOWN {
        avctx.profile
    } else {
        -1
    };

    if mode.codec == AvCodecId::H264 && profile == -1 {
        if let Some((h264_profile, _, _)) = h264_get_profile_level(fmt) {
            profile = i32::from(h264_profile);
        }
    }
    if mode.codec == AvCodecId::Hevc && profile == -1 {
        if let Some((hevc_profile, _, _)) = hevc_get_profile_level(fmt) {
            profile = i32::from(hevc_profile);
        }
    }

    if profile == -1 {
        return false;
    }

    profiles.contains(&profile)
}

/// Finds the best suited decoder mode GUID and configures the render format
/// (`FindVideoServiceConversion`).
pub fn find_video_service_conversion<B: DirectxVaBackend>(
    backend: &mut B,
    fmt: &EsFormat,
    fmt_out: &VideoFormat,
    avctx: &AvCodecContext,
    desc: Option<&AvPixFmtDescriptor>,
    flag_xbox: bool,
) -> VlcResult<&'static DirectxVaMode> {
    let input_list = backend.get_input_list()?;
    if input_list.is_empty() {
        return Err(VlcError::NotFound(
            "No input format found for HWAccel".to_string(),
        ));
    }

    for mode in DXVA_MODES {
        if mode.codec == AvCodecId::None || mode.codec != avctx.codec_id {
            continue;
        }
        if flag_xbox && mode.workaround == FF_DXVA2_WORKAROUND_INTEL_CLEARVIDEO {
            continue;
        }

        let is_supported = input_list.iter().any(|g| is_equal_guid(&mode.guid, g));
        if !is_supported {
            continue;
        }

        if let Some(d) = desc {
            if d.nb_components != 0 && d.nb_components != mode.nb_components {
                continue;
            }
        }

        let src_bit_depth = match desc {
            Some(d) if d.nb_components != 0 => d.comp.first().map(|c| c.depth).unwrap_or(8),
            _ => 8,
        };
        if src_bit_depth != mode.bit_depth {
            continue;
        }

        if let Some(d) = desc {
            if d.log2_chroma_w != mode.log2_chroma_w || d.log2_chroma_h != mode.log2_chroma_h {
                continue;
            }
        }

        if !profile_supported(mode, fmt, avctx) {
            continue;
        }

        if backend.setup_output(mode, fmt_out).is_ok() {
            return Ok(mode);
        }
    }

    Err(VlcError::NotFound(
        "FindVideoServiceConversion failed".to_string(),
    ))
}

/// Computes surface geometry/count and selects the matching DirectX VA mode
/// (`directx_va_Setup`).
///
/// Returns `(selected_mode, surface_count)` and updates `fmt_out` dimensions
/// and frame rate on success.
pub fn directx_va_setup<B: DirectxVaBackend>(
    backend: &mut B,
    avctx: &AvCodecContext,
    desc: Option<&AvPixFmtDescriptor>,
    fmt: &EsFormat,
    flag_xbox: bool,
    fmt_out: &mut VideoFormat,
) -> VlcResult<(&'static DirectxVaMode, u32)> {
    let mut surface_alignment: usize = 16;
    let mut surface_count: u32 = 2;

    match avctx.codec_id {
        AvCodecId::Mpeg2Video => {
            surface_alignment = 32;
            surface_count += 2 + 2;
        }
        AvCodecId::Hevc => {
            surface_alignment = if flag_xbox { 16 } else { 128 };
            surface_count += 16;
        }
        AvCodecId::H264 => {
            surface_count += 16 + 2;
        }
        AvCodecId::Vp9 => {
            surface_count += 8 + 1;
        }
        AvCodecId::Av1 => {
            surface_alignment = 128;
            surface_count += 8 + 1;
        }
        _ => {
            surface_count += 2;
        }
    }

    if (avctx.active_thread_type & FF_THREAD_FRAME) != 0 {
        surface_count = surface_count.saturating_add(avctx.thread_count);
    }

    if avctx.coded_width <= 0 || avctx.coded_height <= 0 {
        return Err(VlcError::InvalidArg(
            "coded_width and coded_height must be positive".to_string(),
        ));
    }

    debug_assert!(surface_alignment.is_power_of_two());

    let surface_width = vlc_align(avctx.coded_width as usize, surface_alignment) as u32;
    let surface_height = vlc_align(avctx.coded_height as usize, surface_alignment) as u32;

    fmt_out.i_width = surface_width;
    fmt_out.i_height = surface_height;

    if avctx.framerate.num != 0
        && avctx.framerate.den != 0
        && (fmt_out.i_frame_rate == 0 || fmt_out.i_frame_rate_base == 0)
    {
        fmt_out.i_frame_rate = avctx.framerate.num;
        fmt_out.i_frame_rate_base = avctx.framerate.den;
    }

    let mode = find_video_service_conversion(backend, fmt, fmt_out, avctx, desc, flag_xbox)?;
    Ok((mode, surface_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        guids: Vec<Guid>,
        reject_first: bool,
        setup_calls: usize,
    }

    impl DirectxVaBackend for MockBackend {
        fn get_input_list(&mut self) -> VlcResult<Vec<Guid>> {
            Ok(self.guids.clone())
        }

        fn setup_output(&mut self, _mode: &DirectxVaMode, _fmt_out: &VideoFormat) -> VlcResult<()> {
            self.setup_calls += 1;
            if self.reject_first && self.setup_calls == 1 {
                return Err(VlcError::Unsupported("rejected first".to_string()));
            }
            Ok(())
        }
    }

    #[test]
    fn decoder_name_known_and_unknown() {
        assert_eq!(
            directx_va_get_decoder_name(&DXVA_MODE_HEVC_VLD_MAIN10),
            "HEVC Main 10 profile"
        );
        let unknown = Guid::new(0x01020304, 0x0506, 0x0708, 1, 2, 3, 4, 5, 6, 7, 8);
        assert_eq!(
            directx_va_get_decoder_name(&unknown),
            "Unknown decoder 0x01020304-0x0506-0x0708-0x0102030405060708"
        );
    }

    #[test]
    fn setup_h264_alignment_surfaces_and_fallback() {
        let mut backend = MockBackend {
            guids: vec![DXVA_MODE_H264_F, DXVA_MODE_H264_E],
            reject_first: true,
            setup_calls: 0,
        };
        let avctx = AvCodecContext {
            codec_id: AvCodecId::H264,
            profile: AV_PROFILE_H264_HIGH,
            coded_width: 1920,
            coded_height: 1080,
            active_thread_type: FF_THREAD_FRAME,
            thread_count: 4,
            framerate: VlcRational::new(24000, 1001),
        };
        let desc = AvPixFmtDescriptor {
            name: "yuv420p".to_string(),
            nb_components: 3,
            log2_chroma_w: 1,
            log2_chroma_h: 1,
            comp: vec![AvComponentDescriptor { depth: 8 }],
        };
        let fmt = EsFormat::default();
        let mut fmt_out = VideoFormat::default();

        let (mode, surfaces) =
            directx_va_setup(&mut backend, &avctx, Some(&desc), &fmt, false, &mut fmt_out)
                .expect("H.264 setup should succeed on fallback GUID");

        assert_eq!(mode.guid, DXVA_MODE_H264_E);
        assert_eq!(surfaces, 2 + 16 + 2 + 4);
        assert_eq!(fmt_out.i_width, 1920);
        assert_eq!(fmt_out.i_height, 1088);
        assert_eq!(fmt_out.i_frame_rate, 24000);
        assert_eq!(fmt_out.i_frame_rate_base, 1001);
    }

    #[test]
    fn setup_hevc_10bit_alignment_and_xbox_flag() {
        let mut backend = MockBackend {
            guids: vec![DXVA_MODE_HEVC_VLD_MAIN, DXVA_MODE_HEVC_VLD_MAIN10],
            reject_first: false,
            setup_calls: 0,
        };
        let avctx = AvCodecContext {
            codec_id: AvCodecId::Hevc,
            profile: AV_PROFILE_HEVC_MAIN_10,
            coded_width: 3840,
            coded_height: 2160,
            ..Default::default()
        };
        let desc = AvPixFmtDescriptor {
            name: "yuv420p10le".to_string(),
            nb_components: 3,
            log2_chroma_w: 1,
            log2_chroma_h: 1,
            comp: vec![AvComponentDescriptor { depth: 10 }],
        };
        let fmt = EsFormat::default();

        let mut fmt_desktop = VideoFormat::default();
        let (mode, surfaces) = directx_va_setup(
            &mut backend,
            &avctx,
            Some(&desc),
            &fmt,
            false,
            &mut fmt_desktop,
        )
        .expect("HEVC 10-bit desktop setup should succeed");
        assert_eq!(mode.guid, DXVA_MODE_HEVC_VLD_MAIN10);
        assert_eq!(surfaces, 18);
        assert_eq!(fmt_desktop.i_width, 3840);
        assert_eq!(fmt_desktop.i_height, 2176); // 2160 aligned to 128

        let mut fmt_xbox = VideoFormat::default();
        let (_, _) = directx_va_setup(
            &mut backend,
            &avctx,
            Some(&desc),
            &fmt,
            true,
            &mut fmt_xbox,
        )
        .expect("HEVC 10-bit xbox setup should succeed");
        assert_eq!(fmt_xbox.i_height, 2160); // 2160 aligned to 16
    }

    #[test]
    fn extradata_profile_fallback_for_h264_and_hevc() {
        let h264_fmt = EsFormat {
            i_profile: -1,
            // avcC version=1, profile=High(100), compat=0, level=41, nls=4(0xff), sps_nal=0x67, profile=100, compat=0, level=41
            p_extra: vec![1, 100, 0, 41, 0xff, 0xe1, 0, 4, 0x67, 100, 0, 41],
        };
        let mut backend = MockBackend {
            guids: vec![DXVA_MODE_H264_E],
            reject_first: false,
            setup_calls: 0,
        };
        let avctx = AvCodecContext {
            codec_id: AvCodecId::H264,
            profile: AV_PROFILE_UNKNOWN,
            coded_width: 1280,
            coded_height: 720,
            ..Default::default()
        };
        let mut fmt_out = VideoFormat::default();
        let (mode, _) =
            directx_va_setup(&mut backend, &avctx, None, &h264_fmt, false, &mut fmt_out)
                .expect("H.264 avcC profile extraction should succeed");
        assert_eq!(mode.guid, DXVA_MODE_H264_E);

        let mut hevc_extra = vec![0u8; 23];
        hevc_extra[0] = 1;
        hevc_extra[1] = AV_PROFILE_HEVC_MAIN as u8;
        hevc_extra[12] = 120;
        hevc_extra[21] = 0x03;
        let hevc_fmt = EsFormat {
            i_profile: -1,
            p_extra: hevc_extra,
        };
        assert_eq!(hevc_get_profile_level(&hevc_fmt), Some((1, 120, 4)));
    }

    #[test]
    fn invalid_dimensions_rejected() {
        let mut backend = MockBackend {
            guids: vec![DXVA_MODE_VP9_VLD_PROFILE0],
            reject_first: false,
            setup_calls: 0,
        };
        let avctx = AvCodecContext {
            codec_id: AvCodecId::Vp9,
            coded_width: 0,
            coded_height: 1080,
            ..Default::default()
        };
        let mut fmt_out = VideoFormat::default();
        let res = directx_va_setup(
            &mut backend,
            &avctx,
            None,
            &EsFormat::default(),
            false,
            &mut fmt_out,
        );
        assert!(matches!(res, Err(VlcError::InvalidArg(_))));
        assert_eq!(backend.setup_calls, 0);
    }
}
