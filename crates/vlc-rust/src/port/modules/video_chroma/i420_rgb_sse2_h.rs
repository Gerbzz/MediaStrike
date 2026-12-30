//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb_sse2.h`
//! ("SSE2 YUV transformation assembly").
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/i420_rgb_sse2.h`
//! - Copyright (C) 1999-2012 VLC authors and VideoLAN
//! - Author: Damien Fouilleul <damienf@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module ports the fixed-point BT.601 YUV-to-RGB conversion pipeline,
//! SSE2 128-bit register state machine (`SSE2_INIT_*`, `SSE2_YUV_MUL`,
//! `SSE2_YUV_ADD`, `SSE2_UNPACK_*`, `SSE2_END`), and pixel packing layouts
//! (`RGB555`, `RGB565`, `ARGB32`, `RGBA32`, `BGRA32`, `ABGR32`) in 100% safe
//! pure Rust.

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::atomic::{Ordering, fence};

/// Number of luma pixels processed by one SSE2 `SSE2_CALL` block.
pub const SSE2_PIXEL_BLOCK_WIDTH: usize = 16;

/// Number of chroma samples (`Cb`/`Cr`) loaded per 16-pixel I420 block.
pub const SSE2_CHROMA_BLOCK_WIDTH: usize = 8;

/// Chroma bias subtracted from 8-bit `Cb`/`Cr` samples (`0x0080` = 128).
pub const YUV_CHROMA_BIAS: i16 = 0x0080;

/// Luma black-level offset subtracted with unsigned saturation (`0x10` = 16).
pub const YUV_LUMA_BIAS: u8 = 0x10;

/// Left-shift applied to biased luma and chroma prior to `mulhi_epi16`.
pub const YUV_PRECISION_SHIFT: u32 = 3;

/// Fixed-point coefficient for `Cb -> G` (`0xf37d` = -3203, `-3203 / 8192`).
pub const YUV_CB_GREEN_COEFF: i16 = 0xf37d_u16 as i16;

/// Fixed-point coefficient for `Cr -> G` (`0xe5fc` = -6660, `-6660 / 8192`).
pub const YUV_CR_GREEN_COEFF: i16 = 0xe5fc_u16 as i16;

/// Fixed-point coefficient for `Cb -> B` (`0x4093` = 16531, `16531 / 8192`).
pub const YUV_CB_BLUE_COEFF: i16 = 0x4093_u16 as i16;

/// Fixed-point coefficient for `Cr -> R` (`0x3312` = 13074, `13074 / 8192`).
pub const YUV_CR_RED_COEFF: i16 = 0x3312_u16 as i16;

/// Fixed-point coefficient for `(Y - 16)` (`0x253f` = 9535, `9535 / 8192`).
pub const YUV_Y_COEFF: i16 = 0x253f_u16 as i16;

/// 5-bit component mask used for R/B in RGB555 and RGB565 (`0xf8`).
pub const RGB15_RB_MASK: u8 = 0xf8;

/// 5-bit component mask used for G in RGB555 (`0xf8`).
pub const RGB15_G_MASK: u8 = 0xf8;

/// 6-bit component mask used for G in RGB565 (`0xfc`).
pub const RGB16_G_MASK: u8 = 0xfc;

/// Target RGB packing format corresponding to `SSE2_UNPACK_*` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Sse2RgbFormat {
    /// 15-bit `0RRRRRGGGGGBBBBB` (`SSE2_UNPACK_15_*`).
    Rgb15,
    /// 16-bit `RRRRRGGGGGGBBBBB` (`SSE2_UNPACK_16_*`).
    Rgb16,
    /// 32-bit `0x00RRGGBB` / byte order `[B, G, R, 0]` (`SSE2_UNPACK_32_ARGB_*`).
    Argb32,
    /// 32-bit `0xRRGGBB00` / byte order `[0, B, G, R]` (`SSE2_UNPACK_32_RGBA_*`).
    Rgba32,
    /// 32-bit `0xBBGGRR00` / byte order `[0, R, G, B]` (`SSE2_UNPACK_32_BGRA_*`).
    Bgra32,
    /// 32-bit `0x00BBGGRR` / byte order `[R, G, B, 0]` (`SSE2_UNPACK_32_ABGR_*`).
    Abgr32,
}

impl Sse2RgbFormat {
    /// Bytes per output pixel for this format (2 for 15/16-bit, 4 for 32-bit).
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgb15 | Self::Rgb16 => 2,
            Self::Argb32 | Self::Rgba32 | Self::Bgra32 | Self::Abgr32 => 4,
        }
    }

    /// Returns `true` for 16-bit (`u16` pixel) formats (`Rgb15` / `Rgb16`).
    pub const fn is_16bit(self) -> bool {
        matches!(self, Self::Rgb15 | Self::Rgb16)
    }

    /// Returns `true` for 32-bit (`u32` pixel) formats.
    pub const fn is_32bit(self) -> bool {
        !self.is_16bit()
    }

    /// Returns the matching VLC `VlcFourcc` code for this output format.
    pub const fn fourcc(self) -> VlcFourcc {
        match self {
            Self::Rgb15 => VlcFourcc::from_bytes(*b"RV15"),
            Self::Rgb16 => VlcFourcc::from_bytes(*b"RV16"),
            Self::Argb32 => VlcFourcc::from_bytes(*b"ARGB"),
            Self::Rgba32 => VlcFourcc::from_bytes(*b"RGBA"),
            Self::Bgra32 => VlcFourcc::from_bytes(*b"BGRA"),
            Self::Abgr32 => VlcFourcc::from_bytes(*b"ABGR"),
        }
    }
}

/// Memory alignment mode distinguishing `*_ALIGNED` vs `*_UNALIGNED` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Sse2MemoryAlignment {
    /// 16-byte aligned source luma and non-temporal streaming destination stores.
    Aligned,
    /// Unaligned source luma load and unaligned destination stores.
    Unaligned,
}

/// Checks the 16-byte alignment predicate used before selecting `*_ALIGNED`
/// vs `*_UNALIGNED` kernels in `i420_rgb16_x86.c` / `i420_rgb32_x86.c`.
pub const fn is_sse2_16byte_aligned(
    y_pitch: usize,
    dest_pitch: usize,
    y_addr: usize,
    buf_addr: usize,
) -> bool {
    (15 & (y_pitch | dest_pitch | y_addr | buf_addr)) == 0
}

/// Virtual 128-bit SSE2 XMM register (`__m128i`) in little-endian byte order.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Xmm128(pub [u8; 16]);

impl Xmm128 {
    /// `_mm_setzero_si128()`
    pub const fn setzero_si128() -> Self {
        Self([0u8; 16])
    }

    /// `_mm_loadl_epi64(p)`: loads 8 bytes into the low 64 bits and zeros high 64 bits.
    pub const fn loadl_epi64(src: [u8; 8]) -> Self {
        Self([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7], 0, 0, 0, 0, 0, 0, 0, 0,
        ])
    }

    /// `_mm_load_si128(p)` / `_mm_loadu_si128(p)`: loads 16 bytes.
    pub const fn load_si128(src: [u8; 16]) -> Self {
        Self(src)
    }

    /// `_mm_set1_epi32(v)`: broadcasts a 32-bit little-endian lane 4 times.
    pub const fn set1_epi32(v: u32) -> Self {
        let b = v.to_le_bytes();
        Self([
            b[0], b[1], b[2], b[3], b[0], b[1], b[2], b[3], b[0], b[1], b[2], b[3], b[0], b[1],
            b[2], b[3],
        ])
    }

    /// Reads 8 signed 16-bit little-endian lanes.
    pub const fn as_i16x8(self) -> [i16; 8] {
        let b = self.0;
        [
            i16::from_le_bytes([b[0], b[1]]),
            i16::from_le_bytes([b[2], b[3]]),
            i16::from_le_bytes([b[4], b[5]]),
            i16::from_le_bytes([b[6], b[7]]),
            i16::from_le_bytes([b[8], b[9]]),
            i16::from_le_bytes([b[10], b[11]]),
            i16::from_le_bytes([b[12], b[13]]),
            i16::from_le_bytes([b[14], b[15]]),
        ]
    }

    /// Constructs a register from 8 signed 16-bit little-endian lanes.
    pub const fn from_i16x8(lanes: [i16; 8]) -> Self {
        let l0 = lanes[0].to_le_bytes();
        let l1 = lanes[1].to_le_bytes();
        let l2 = lanes[2].to_le_bytes();
        let l3 = lanes[3].to_le_bytes();
        let l4 = lanes[4].to_le_bytes();
        let l5 = lanes[5].to_le_bytes();
        let l6 = lanes[6].to_le_bytes();
        let l7 = lanes[7].to_le_bytes();
        Self([
            l0[0], l0[1], l1[0], l1[1], l2[0], l2[1], l3[0], l3[1], l4[0], l4[1], l5[0], l5[1],
            l6[0], l6[1], l7[0], l7[1],
        ])
    }

    /// Reads 8 unsigned 16-bit little-endian lanes.
    pub const fn as_u16x8(self) -> [u16; 8] {
        let b = self.0;
        [
            u16::from_le_bytes([b[0], b[1]]),
            u16::from_le_bytes([b[2], b[3]]),
            u16::from_le_bytes([b[4], b[5]]),
            u16::from_le_bytes([b[6], b[7]]),
            u16::from_le_bytes([b[8], b[9]]),
            u16::from_le_bytes([b[10], b[11]]),
            u16::from_le_bytes([b[12], b[13]]),
            u16::from_le_bytes([b[14], b[15]]),
        ]
    }

    /// Constructs a register from 8 unsigned 16-bit little-endian lanes.
    pub const fn from_u16x8(lanes: [u16; 8]) -> Self {
        let l0 = lanes[0].to_le_bytes();
        let l1 = lanes[1].to_le_bytes();
        let l2 = lanes[2].to_le_bytes();
        let l3 = lanes[3].to_le_bytes();
        let l4 = lanes[4].to_le_bytes();
        let l5 = lanes[5].to_le_bytes();
        let l6 = lanes[6].to_le_bytes();
        let l7 = lanes[7].to_le_bytes();
        Self([
            l0[0], l0[1], l1[0], l1[1], l2[0], l2[1], l3[0], l3[1], l4[0], l4[1], l5[0], l5[1],
            l6[0], l6[1], l7[0], l7[1],
        ])
    }

    /// Reads 4 unsigned 32-bit little-endian lanes.
    pub const fn as_u32x4(self) -> [u32; 4] {
        let b = self.0;
        [
            u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        ]
    }

    /// `_mm_and_si128(self, rhs)`
    pub const fn and_si128(self, rhs: Self) -> Self {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = self.0[i] & rhs.0[i];
            i += 1;
        }
        Self(out)
    }

    /// `_mm_or_si128(self, rhs)`
    pub const fn or_si128(self, rhs: Self) -> Self {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = self.0[i] | rhs.0[i];
            i += 1;
        }
        Self(out)
    }

    /// `_mm_subs_epu8(self, rhs)`: unsigned 8-bit saturating subtraction.
    pub const fn subs_epu8(self, rhs: Self) -> Self {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = self.0[i].saturating_sub(rhs.0[i]);
            i += 1;
        }
        Self(out)
    }

    /// `_mm_subs_epi16(self, rhs)`: signed 16-bit saturating subtraction.
    pub const fn subs_epi16(self, rhs: Self) -> Self {
        let a = self.as_i16x8();
        let b = rhs.as_i16x8();
        let mut out = [0i16; 8];
        let mut i = 0;
        while i < 8 {
            out[i] = a[i].saturating_sub(b[i]);
            i += 1;
        }
        Self::from_i16x8(out)
    }

    /// `_mm_adds_epi16(self, rhs)`: signed 16-bit saturating addition.
    pub const fn adds_epi16(self, rhs: Self) -> Self {
        let a = self.as_i16x8();
        let b = rhs.as_i16x8();
        let mut out = [0i16; 8];
        let mut i = 0;
        while i < 8 {
            out[i] = a[i].saturating_add(b[i]);
            i += 1;
        }
        Self::from_i16x8(out)
    }

    /// `_mm_slli_epi16(self, count)`: logical left shift of 16-bit lanes.
    pub const fn slli_epi16(self, count: u32) -> Self {
        let a = self.as_u16x8();
        let mut out = [0u16; 8];
        let mut i = 0;
        while i < 8 {
            out[i] = if count < 16 { a[i] << count } else { 0 };
            i += 1;
        }
        Self::from_u16x8(out)
    }

    /// `_mm_srli_epi16(self, count)`: logical right shift of 16-bit lanes.
    pub const fn srli_epi16(self, count: u32) -> Self {
        let a = self.as_u16x8();
        let mut out = [0u16; 8];
        let mut i = 0;
        while i < 8 {
            out[i] = if count < 16 { a[i] >> count } else { 0 };
            i += 1;
        }
        Self::from_u16x8(out)
    }

    /// `_mm_mulhi_epi16(self, rhs)`: high 16 bits of signed 16x16 -> 32-bit product.
    pub const fn mulhi_epi16(self, rhs: Self) -> Self {
        let a = self.as_i16x8();
        let b = rhs.as_i16x8();
        let mut out = [0i16; 8];
        let mut i = 0;
        while i < 8 {
            out[i] = (((a[i] as i32) * (b[i] as i32)) >> 16) as i16;
            i += 1;
        }
        Self::from_i16x8(out)
    }

    /// `_mm_packus_epi16(self, rhs)`: packs 16 signed 16-bit lanes into unsigned
    /// 8-bit lanes with saturation to `[0, 255]`.
    pub const fn packus_epi16(self, rhs: Self) -> Self {
        let a = self.as_i16x8();
        let b = rhs.as_i16x8();
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            out[i] = clamp_i16_to_u8(a[i]);
            out[i + 8] = clamp_i16_to_u8(b[i]);
            i += 1;
        }
        Self(out)
    }

    /// `_mm_unpacklo_epi8(self, rhs)`: interleaves low 8 bytes of `self` and `rhs`.
    pub const fn unpacklo_epi8(self, rhs: Self) -> Self {
        let a = self.0;
        let b = rhs.0;
        Self([
            a[0], b[0], a[1], b[1], a[2], b[2], a[3], b[3], a[4], b[4], a[5], b[5], a[6], b[6],
            a[7], b[7],
        ])
    }

    /// `_mm_unpackhi_epi8(self, rhs)`: interleaves high 8 bytes of `self` and `rhs`.
    pub const fn unpackhi_epi8(self, rhs: Self) -> Self {
        let a = self.0;
        let b = rhs.0;
        Self([
            a[8], b[8], a[9], b[9], a[10], b[10], a[11], b[11], a[12], b[12], a[13], b[13], a[14],
            b[14], a[15], b[15],
        ])
    }

    /// `_mm_unpacklo_epi16(self, rhs)`: interleaves low 4 16-bit lanes.
    pub const fn unpacklo_epi16(self, rhs: Self) -> Self {
        let a = self.as_u16x8();
        let b = rhs.as_u16x8();
        Self::from_u16x8([a[0], b[0], a[1], b[1], a[2], b[2], a[3], b[3]])
    }

    /// `_mm_unpackhi_epi16(self, rhs)`: interleaves high 4 16-bit lanes.
    pub const fn unpackhi_epi16(self, rhs: Self) -> Self {
        let a = self.as_u16x8();
        let b = rhs.as_u16x8();
        Self::from_u16x8([a[4], b[4], a[5], b[5], a[6], b[6], a[7], b[7]])
    }
}

#[inline(always)]
const fn clamp_i16_to_u8(v: i16) -> u8 {
    if v < 0 {
        0
    } else if v > 255 {
        255
    } else {
        v as u8
    }
}

/// Register file mirroring the 8 XMM registers (`xmm0`..`xmm7`) scoped inside `SSE2_CALL`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Sse2State {
    pub xmm0: Xmm128,
    pub xmm1: Xmm128,
    pub xmm2: Xmm128,
    pub xmm3: Xmm128,
    pub xmm4: Xmm128,
    pub xmm5: Xmm128,
    pub xmm6: Xmm128,
    pub xmm7: Xmm128,
}

impl Sse2State {
    /// Creates a zeroed `Sse2State`.
    pub const fn new() -> Self {
        Self {
            xmm0: Xmm128::setzero_si128(),
            xmm1: Xmm128::setzero_si128(),
            xmm2: Xmm128::setzero_si128(),
            xmm3: Xmm128::setzero_si128(),
            xmm4: Xmm128::setzero_si128(),
            xmm5: Xmm128::setzero_si128(),
            xmm6: Xmm128::setzero_si128(),
            xmm7: Xmm128::setzero_si128(),
        }
    }
}

/// `SSE2_END` (`sfence` / `_mm_sfence()`): orders non-temporal streaming stores.
#[inline]
pub fn sse2_end() {
    fence(Ordering::Release);
}

/// `SSE2_INIT_16_ALIGNED` / `SSE2_INIT_16_UNALIGNED`:
/// loads 8 `Cb` bytes (`u`), 8 `Cr` bytes (`v`), zeros `xmm4`, and loads 16 `Y` bytes (`y`).
#[inline]
pub fn sse2_init_16(state: &mut Sse2State, y: &[u8; 16], u: &[u8; 8], v: &[u8; 8]) {
    state.xmm0 = Xmm128::loadl_epi64(*u);
    state.xmm1 = Xmm128::loadl_epi64(*v);
    state.xmm4 = Xmm128::setzero_si128();
    state.xmm6 = Xmm128::load_si128(*y);
}

/// `SSE2_INIT_32_ALIGNED` / `SSE2_INIT_32_UNALIGNED`:
/// loads 8 `Cb` bytes (`u`), 8 `Cr` bytes (`v`), zeros `xmm4`, and loads 16 `Y` bytes (`y`).
#[inline]
pub fn sse2_init_32(state: &mut Sse2State, y: &[u8; 16], u: &[u8; 8], v: &[u8; 8]) {
    sse2_init_16(state, y, u, v);
}

/// `SSE2_YUV_MUL`: computes scaled chroma contributions (`xmm0`=`Cblue`, `xmm1`=`Cred`,
/// `xmm2`=`Cgreen`) and scaled even/odd luma terms (`xmm6`=`y_even`, `xmm7`=`y_odd`).
#[inline]
pub fn sse2_yuv_mul(state: &mut Sse2State) {
    // Convert the chroma part.
    state.xmm0 = state.xmm0.unpacklo_epi8(state.xmm4);
    state.xmm1 = state.xmm1.unpacklo_epi8(state.xmm4);
    state.xmm5 = Xmm128::set1_epi32(0x0080_0080);
    state.xmm0 = state.xmm0.subs_epi16(state.xmm5);
    state.xmm1 = state.xmm1.subs_epi16(state.xmm5);
    state.xmm0 = state.xmm0.slli_epi16(YUV_PRECISION_SHIFT);
    state.xmm1 = state.xmm1.slli_epi16(YUV_PRECISION_SHIFT);
    state.xmm2 = state.xmm0;
    state.xmm3 = state.xmm1;

    state.xmm5 = Xmm128::set1_epi32(0xf37d_f37d);
    state.xmm2 = state.xmm2.mulhi_epi16(state.xmm5);
    state.xmm5 = Xmm128::set1_epi32(0xe5fc_e5fc);
    state.xmm3 = state.xmm3.mulhi_epi16(state.xmm5);
    state.xmm5 = Xmm128::set1_epi32(0x4093_4093);
    state.xmm0 = state.xmm0.mulhi_epi16(state.xmm5);
    state.xmm5 = Xmm128::set1_epi32(0x3312_3312);
    state.xmm1 = state.xmm1.mulhi_epi16(state.xmm5);
    state.xmm2 = state.xmm2.adds_epi16(state.xmm3);

    // Convert the luma part.
    state.xmm5 = Xmm128::set1_epi32(0x1010_1010);
    state.xmm6 = state.xmm6.subs_epu8(state.xmm5);
    state.xmm7 = state.xmm6;
    state.xmm5 = Xmm128::set1_epi32(0x00ff_00ff);
    state.xmm6 = state.xmm6.and_si128(state.xmm5);
    state.xmm7 = state.xmm7.srli_epi16(8);
    state.xmm6 = state.xmm6.slli_epi16(YUV_PRECISION_SHIFT);
    state.xmm7 = state.xmm7.slli_epi16(YUV_PRECISION_SHIFT);
    state.xmm5 = Xmm128::set1_epi32(0x253f_253f);
    state.xmm6 = state.xmm6.mulhi_epi16(state.xmm5);
    state.xmm7 = state.xmm7.mulhi_epi16(state.xmm5);
}

/// `SSE2_YUV_ADD`: adds luma + chroma, saturates RGB channels to `[0, 255]`, and
/// interleaves even/odd pixels into `xmm0` (`B0..B15`), `xmm1` (`R0..R15`), `xmm2` (`G0..G15`).
#[inline]
pub fn sse2_yuv_add(state: &mut Sse2State) {
    state.xmm3 = state.xmm0;
    state.xmm4 = state.xmm1;
    state.xmm5 = state.xmm2;
    state.xmm0 = state.xmm0.adds_epi16(state.xmm6);
    state.xmm3 = state.xmm3.adds_epi16(state.xmm7);
    state.xmm1 = state.xmm1.adds_epi16(state.xmm6);
    state.xmm4 = state.xmm4.adds_epi16(state.xmm7);
    state.xmm2 = state.xmm2.adds_epi16(state.xmm6);
    state.xmm5 = state.xmm5.adds_epi16(state.xmm7);

    // Limit RGB even to 0..255.
    state.xmm0 = state.xmm0.packus_epi16(state.xmm0);
    state.xmm1 = state.xmm1.packus_epi16(state.xmm1);
    state.xmm2 = state.xmm2.packus_epi16(state.xmm2);

    // Limit RGB odd to 0..255.
    state.xmm3 = state.xmm3.packus_epi16(state.xmm3);
    state.xmm4 = state.xmm4.packus_epi16(state.xmm4);
    state.xmm5 = state.xmm5.packus_epi16(state.xmm5);

    // Interleave RGB even and odd.
    state.xmm0 = state.xmm0.unpacklo_epi8(state.xmm3);
    state.xmm1 = state.xmm1.unpacklo_epi8(state.xmm4);
    state.xmm2 = state.xmm2.unpacklo_epi8(state.xmm5);
}

/// `SSE2_UNPACK_15_ALIGNED` / `SSE2_UNPACK_15_UNALIGNED`:
/// packs 16 planar RGB bytes (`xmm0`=B, `xmm1`=R, `xmm2`=G) into 16 `RGB555` `u16` pixels.
#[inline]
pub fn sse2_unpack_15(state: &mut Sse2State, out: &mut [u16; 16]) {
    state.xmm5 = Xmm128::set1_epi32(0xf8f8_f8f8);
    state.xmm0 = state.xmm0.and_si128(state.xmm5);
    state.xmm0 = state.xmm0.srli_epi16(3);
    state.xmm2 = state.xmm2.and_si128(state.xmm5);
    state.xmm1 = state.xmm1.and_si128(state.xmm5);
    state.xmm1 = state.xmm1.srli_epi16(1);
    state.xmm4 = Xmm128::setzero_si128();
    state.xmm5 = state.xmm0;
    state.xmm7 = state.xmm2;

    state.xmm2 = state.xmm2.unpacklo_epi8(state.xmm4);
    state.xmm0 = state.xmm0.unpacklo_epi8(state.xmm1);
    state.xmm2 = state.xmm2.slli_epi16(2);
    state.xmm0 = state.xmm0.or_si128(state.xmm2);
    out[0..8].copy_from_slice(&state.xmm0.as_u16x8());

    state.xmm7 = state.xmm7.unpackhi_epi8(state.xmm4);
    state.xmm5 = state.xmm5.unpackhi_epi8(state.xmm1);
    state.xmm7 = state.xmm7.slli_epi16(2);
    state.xmm5 = state.xmm5.or_si128(state.xmm7);
    out[8..16].copy_from_slice(&state.xmm5.as_u16x8());
}

/// `SSE2_UNPACK_16_ALIGNED` / `SSE2_UNPACK_16_UNALIGNED`:
/// packs 16 planar RGB bytes (`xmm0`=B, `xmm1`=R, `xmm2`=G) into 16 `RGB565` `u16` pixels.
#[inline]
pub fn sse2_unpack_16(state: &mut Sse2State, out: &mut [u16; 16]) {
    state.xmm5 = Xmm128::set1_epi32(0xf8f8_f8f8);
    state.xmm0 = state.xmm0.and_si128(state.xmm5);
    state.xmm1 = state.xmm1.and_si128(state.xmm5);
    state.xmm5 = Xmm128::set1_epi32(0xfcfc_fcfc);
    state.xmm2 = state.xmm2.and_si128(state.xmm5);
    state.xmm0 = state.xmm0.srli_epi16(3);
    state.xmm4 = Xmm128::setzero_si128();
    state.xmm5 = state.xmm0;
    state.xmm7 = state.xmm2;

    state.xmm2 = state.xmm2.unpacklo_epi8(state.xmm4);
    state.xmm0 = state.xmm0.unpacklo_epi8(state.xmm1);
    state.xmm2 = state.xmm2.slli_epi16(3);
    state.xmm0 = state.xmm0.or_si128(state.xmm2);
    out[0..8].copy_from_slice(&state.xmm0.as_u16x8());

    state.xmm7 = state.xmm7.unpackhi_epi8(state.xmm4);
    state.xmm5 = state.xmm5.unpackhi_epi8(state.xmm1);
    state.xmm7 = state.xmm7.slli_epi16(3);
    state.xmm5 = state.xmm5.or_si128(state.xmm7);
    out[8..16].copy_from_slice(&state.xmm5.as_u16x8());
}

/// `SSE2_UNPACK_32_ARGB_ALIGNED` / `SSE2_UNPACK_32_ARGB_UNALIGNED`:
/// packs 16 planar RGB bytes (`xmm0`=B, `xmm1`=R, `xmm2`=G) into 16 `ARGB` `u32` pixels (`0x00RRGGBB`).
#[inline]
pub fn sse2_unpack_32_argb(state: &mut Sse2State, out: &mut [u32; 16]) {
    state.xmm3 = Xmm128::setzero_si128();
    state.xmm4 = state.xmm0;
    state.xmm4 = state.xmm4.unpacklo_epi8(state.xmm2);
    state.xmm5 = state.xmm1;
    state.xmm5 = state.xmm5.unpacklo_epi8(state.xmm3);
    state.xmm6 = state.xmm4;
    state.xmm4 = state.xmm4.unpacklo_epi16(state.xmm5);
    out[0..4].copy_from_slice(&state.xmm4.as_u32x4());
    state.xmm6 = state.xmm6.unpackhi_epi16(state.xmm5);
    out[4..8].copy_from_slice(&state.xmm6.as_u32x4());

    state.xmm0 = state.xmm0.unpackhi_epi8(state.xmm2);
    state.xmm1 = state.xmm1.unpackhi_epi8(state.xmm3);
    state.xmm5 = state.xmm0;
    state.xmm5 = state.xmm5.unpacklo_epi16(state.xmm1);
    out[8..12].copy_from_slice(&state.xmm5.as_u32x4());
    state.xmm0 = state.xmm0.unpackhi_epi16(state.xmm1);
    out[12..16].copy_from_slice(&state.xmm0.as_u32x4());
}

/// `SSE2_UNPACK_32_RGBA_ALIGNED` / `SSE2_UNPACK_32_RGBA_UNALIGNED`:
/// packs 16 planar RGB bytes (`xmm0`=B, `xmm1`=R, `xmm2`=G) into 16 `RGBA` `u32` pixels (`0xRRGGBB00`).
#[inline]
pub fn sse2_unpack_32_rgba(state: &mut Sse2State, out: &mut [u32; 16]) {
    state.xmm3 = Xmm128::setzero_si128();
    state.xmm4 = state.xmm2;
    state.xmm4 = state.xmm4.unpacklo_epi8(state.xmm1);
    state.xmm3 = state.xmm3.unpacklo_epi8(state.xmm0);
    state.xmm5 = state.xmm3;
    state.xmm3 = state.xmm3.unpacklo_epi16(state.xmm4);
    out[0..4].copy_from_slice(&state.xmm3.as_u32x4());
    state.xmm5 = state.xmm5.unpackhi_epi16(state.xmm4);
    out[4..8].copy_from_slice(&state.xmm5.as_u32x4());

    state.xmm6 = Xmm128::setzero_si128();
    state.xmm2 = state.xmm2.unpackhi_epi8(state.xmm1);
    state.xmm6 = state.xmm6.unpackhi_epi8(state.xmm0);
    state.xmm0 = state.xmm6;
    state.xmm6 = state.xmm6.unpacklo_epi16(state.xmm2);
    out[8..12].copy_from_slice(&state.xmm6.as_u32x4());
    state.xmm0 = state.xmm0.unpackhi_epi16(state.xmm2);
    out[12..16].copy_from_slice(&state.xmm0.as_u32x4());
}

/// `SSE2_UNPACK_32_BGRA_ALIGNED` / `SSE2_UNPACK_32_BGRA_UNALIGNED`:
/// packs 16 planar RGB bytes (`xmm0`=B, `xmm1`=R, `xmm2`=G) into 16 `BGRA` `u32` pixels (`0xBBGGRR00`).
#[inline]
pub fn sse2_unpack_32_bgra(state: &mut Sse2State, out: &mut [u32; 16]) {
    state.xmm3 = Xmm128::setzero_si128();
    state.xmm4 = state.xmm2;
    state.xmm4 = state.xmm4.unpacklo_epi8(state.xmm0);
    state.xmm3 = state.xmm3.unpacklo_epi8(state.xmm1);
    state.xmm5 = state.xmm3;
    state.xmm3 = state.xmm3.unpacklo_epi16(state.xmm4);
    out[0..4].copy_from_slice(&state.xmm3.as_u32x4());
    state.xmm5 = state.xmm5.unpackhi_epi16(state.xmm4);
    out[4..8].copy_from_slice(&state.xmm5.as_u32x4());

    state.xmm6 = Xmm128::setzero_si128();
    state.xmm2 = state.xmm2.unpackhi_epi8(state.xmm0);
    state.xmm6 = state.xmm6.unpackhi_epi8(state.xmm1);
    state.xmm0 = state.xmm6;
    state.xmm6 = state.xmm6.unpacklo_epi16(state.xmm2);
    out[8..12].copy_from_slice(&state.xmm6.as_u32x4());
    state.xmm0 = state.xmm0.unpackhi_epi16(state.xmm2);
    out[12..16].copy_from_slice(&state.xmm0.as_u32x4());
}

/// `SSE2_UNPACK_32_ABGR_ALIGNED` / `SSE2_UNPACK_32_ABGR_UNALIGNED`:
/// packs 16 planar RGB bytes (`xmm0`=B, `xmm1`=R, `xmm2`=G) into 16 `ABGR` `u32` pixels (`0x00BBGGRR`).
#[inline]
pub fn sse2_unpack_32_abgr(state: &mut Sse2State, out: &mut [u32; 16]) {
    state.xmm3 = Xmm128::setzero_si128();
    state.xmm4 = state.xmm1;
    state.xmm4 = state.xmm4.unpacklo_epi8(state.xmm2);
    state.xmm5 = state.xmm0;
    state.xmm5 = state.xmm5.unpacklo_epi8(state.xmm3);
    state.xmm6 = state.xmm4;
    state.xmm4 = state.xmm4.unpacklo_epi16(state.xmm5);
    out[0..4].copy_from_slice(&state.xmm4.as_u32x4());
    state.xmm6 = state.xmm6.unpackhi_epi16(state.xmm5);
    out[4..8].copy_from_slice(&state.xmm6.as_u32x4());

    state.xmm1 = state.xmm1.unpackhi_epi8(state.xmm2);
    state.xmm0 = state.xmm0.unpackhi_epi8(state.xmm3);
    state.xmm2 = state.xmm1;
    state.xmm1 = state.xmm1.unpacklo_epi16(state.xmm0);
    out[8..12].copy_from_slice(&state.xmm1.as_u32x4());
    state.xmm2 = state.xmm2.unpackhi_epi16(state.xmm0);
    out[12..16].copy_from_slice(&state.xmm2.as_u32x4());
}

/// Computes `(a * b) >> 16` for signed 16-bit fixed-point arithmetic, matching `_mm_mulhi_epi16`.
#[inline(always)]
const fn mulhi_i16(a: i16, b: i16) -> i16 {
    (((a as i32) * (b as i32)) >> 16) as i16
}

/// Computes the chroma `(c_red, c_green, c_blue)` offsets for one `(u, v)` pair
/// using the exact fixed-point arithmetic of `SSE2_YUV_MUL`.
#[inline]
pub const fn sse2_chroma_terms(u: u8, v: u8) -> (i16, i16, i16) {
    let cb = ((u as i16).saturating_sub(YUV_CHROMA_BIAS)) << YUV_PRECISION_SHIFT;
    let cr = ((v as i16).saturating_sub(YUV_CHROMA_BIAS)) << YUV_PRECISION_SHIFT;
    let c_blue = mulhi_i16(cb, YUV_CB_BLUE_COEFF);
    let c_red = mulhi_i16(cr, YUV_CR_RED_COEFF);
    let cb_green = mulhi_i16(cb, YUV_CB_GREEN_COEFF);
    let cr_green = mulhi_i16(cr, YUV_CR_GREEN_COEFF);
    let c_green = cb_green.saturating_add(cr_green);
    (c_red, c_green, c_blue)
}

/// Converts a single `(y, u, v)` pixel to clamped `(r, g, b)` bytes using the
/// exact fixed-point arithmetic of `SSE2_YUV_MUL` + `SSE2_YUV_ADD`.
#[inline]
pub const fn sse2_yuv_to_rgb8(y: u8, u: u8, v: u8) -> [u8; 3] {
    let (c_red, c_green, c_blue) = sse2_chroma_terms(u, v);
    let y_scaled = (y.saturating_sub(YUV_LUMA_BIAS) as i16) << YUV_PRECISION_SHIFT;
    let y_term = mulhi_i16(y_scaled, YUV_Y_COEFF);
    let r = clamp_i16_to_u8(y_term.saturating_add(c_red));
    let g = clamp_i16_to_u8(y_term.saturating_add(c_green));
    let b = clamp_i16_to_u8(y_term.saturating_add(c_blue));
    [r, g, b]
}

/// Packs `(r, g, b)` into 15-bit `RGB555` matching `SSE2_UNPACK_15_*`.
#[inline]
pub const fn pack_rgb15(r: u8, g: u8, b: u8) -> u16 {
    (((r & RGB15_RB_MASK) as u16) << 7)
        | (((g & RGB15_G_MASK) as u16) << 2)
        | (((b & RGB15_RB_MASK) as u16) >> 3)
}

/// Packs `(r, g, b)` into 16-bit `RGB565` matching `SSE2_UNPACK_16_*`.
#[inline]
pub const fn pack_rgb16(r: u8, g: u8, b: u8) -> u16 {
    (((r & RGB15_RB_MASK) as u16) << 8)
        | (((g & RGB16_G_MASK) as u16) << 3)
        | (((b & RGB15_RB_MASK) as u16) >> 3)
}

/// Packs `(r, g, b)` into a 32-bit pixel matching the requested `Sse2RgbFormat`
/// (`Argb32`, `Rgba32`, `Bgra32`, or `Abgr32`).
#[inline]
pub fn pack_rgb32(r: u8, g: u8, b: u8, fmt: Sse2RgbFormat) -> VlcResult<u32> {
    match fmt {
        Sse2RgbFormat::Argb32 => Ok(u32::from_le_bytes([b, g, r, 0])),
        Sse2RgbFormat::Rgba32 => Ok(u32::from_le_bytes([0, b, g, r])),
        Sse2RgbFormat::Bgra32 => Ok(u32::from_le_bytes([0, r, g, b])),
        Sse2RgbFormat::Abgr32 => Ok(u32::from_le_bytes([r, g, b, 0])),
        Sse2RgbFormat::Rgb15 | Sse2RgbFormat::Rgb16 => Err(VlcError::InvalidArg(format!(
            "format {fmt:?} is 16-bit, expected 32-bit RGB format"
        ))),
    }
}

/// Executes `SSE2_INIT_16` + `SSE2_YUV_MUL` + `SSE2_YUV_ADD` + `SSE2_UNPACK_15`
/// on a 16-pixel I420 block (`16` Y samples, `8` U samples, `8` V samples).
pub fn i420_block16_to_rgb15(y: &[u8; 16], u: &[u8; 8], v: &[u8; 8], out: &mut [u16; 16]) {
    let mut state = Sse2State::new();
    sse2_init_16(&mut state, y, u, v);
    sse2_yuv_mul(&mut state);
    sse2_yuv_add(&mut state);
    sse2_unpack_15(&mut state, out);
}

/// Executes `SSE2_INIT_16` + `SSE2_YUV_MUL` + `SSE2_YUV_ADD` + `SSE2_UNPACK_16`
/// on a 16-pixel I420 block (`16` Y samples, `8` U samples, `8` V samples).
pub fn i420_block16_to_rgb16(y: &[u8; 16], u: &[u8; 8], v: &[u8; 8], out: &mut [u16; 16]) {
    let mut state = Sse2State::new();
    sse2_init_16(&mut state, y, u, v);
    sse2_yuv_mul(&mut state);
    sse2_yuv_add(&mut state);
    sse2_unpack_16(&mut state, out);
}

/// Executes `SSE2_INIT_32` + `SSE2_YUV_MUL` + `SSE2_YUV_ADD` + `SSE2_UNPACK_32_*`
/// on a 16-pixel I420 block (`16` Y samples, `8` U samples, `8` V samples).
pub fn i420_block16_to_rgb32(
    y: &[u8; 16],
    u: &[u8; 8],
    v: &[u8; 8],
    fmt: Sse2RgbFormat,
    out: &mut [u32; 16],
) -> VlcResult<()> {
    let mut state = Sse2State::new();
    sse2_init_32(&mut state, y, u, v);
    sse2_yuv_mul(&mut state);
    sse2_yuv_add(&mut state);
    match fmt {
        Sse2RgbFormat::Argb32 => sse2_unpack_32_argb(&mut state, out),
        Sse2RgbFormat::Rgba32 => sse2_unpack_32_rgba(&mut state, out),
        Sse2RgbFormat::Bgra32 => sse2_unpack_32_bgra(&mut state, out),
        Sse2RgbFormat::Abgr32 => sse2_unpack_32_abgr(&mut state, out),
        Sse2RgbFormat::Rgb15 | Sse2RgbFormat::Rgb16 => {
            return Err(VlcError::InvalidArg(format!(
                "format {fmt:?} is 16-bit, expected 32-bit RGB format"
            )));
        }
    }
    Ok(())
}

/// Converts a 16-pixel I420 block into little-endian RGB output bytes (`32` bytes for
/// 15/16-bit formats, `64` bytes for 32-bit formats).
pub fn i420_block16_to_rgb_bytes(
    y: &[u8; 16],
    u: &[u8; 8],
    v: &[u8; 8],
    fmt: Sse2RgbFormat,
    out: &mut [u8],
) -> VlcResult<()> {
    let required = SSE2_PIXEL_BLOCK_WIDTH * fmt.bytes_per_pixel();
    if out.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "output block buffer too small: need {required} bytes, got {}",
            out.len()
        )));
    }
    match fmt {
        Sse2RgbFormat::Rgb15 => {
            let mut px = [0u16; 16];
            i420_block16_to_rgb15(y, u, v, &mut px);
            for (dst, &val) in out[..32].chunks_exact_mut(2).zip(px.iter()) {
                dst.copy_from_slice(&val.to_le_bytes());
            }
        }
        Sse2RgbFormat::Rgb16 => {
            let mut px = [0u16; 16];
            i420_block16_to_rgb16(y, u, v, &mut px);
            for (dst, &val) in out[..32].chunks_exact_mut(2).zip(px.iter()) {
                dst.copy_from_slice(&val.to_le_bytes());
            }
        }
        Sse2RgbFormat::Argb32
        | Sse2RgbFormat::Rgba32
        | Sse2RgbFormat::Bgra32
        | Sse2RgbFormat::Abgr32 => {
            let mut px = [0u32; 16];
            i420_block16_to_rgb32(y, u, v, fmt, &mut px)?;
            for (dst, &val) in out[..64].chunks_exact_mut(4).zip(px.iter()) {
                dst.copy_from_slice(&val.to_le_bytes());
            }
        }
    }
    Ok(())
}

/// Converts one horizontal row of `width` pixels from planar I420 `(y_row, u_row, v_row)`
/// into `out_bytes` using the 16-pixel SSE2 block pipeline and rewind tail strategy.
pub fn convert_i420_row_to_rgb(
    y_row: &[u8],
    u_row: &[u8],
    v_row: &[u8],
    width: usize,
    fmt: Sse2RgbFormat,
    out_bytes: &mut [u8],
) -> VlcResult<()> {
    let chroma_width = width.div_ceil(2);
    if y_row.len() < width {
        return Err(VlcError::InvalidArg(format!(
            "Y row too short: need {width}, got {}",
            y_row.len()
        )));
    }
    if u_row.len() < chroma_width || v_row.len() < chroma_width {
        return Err(VlcError::InvalidArg(format!(
            "chroma row too short: need {chroma_width}, got U={} V={}",
            u_row.len(),
            v_row.len()
        )));
    }
    let bpp = fmt.bytes_per_pixel();
    let row_bytes = width * bpp;
    if out_bytes.len() < row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "output row buffer too small: need {row_bytes} bytes, got {}",
            out_bytes.len()
        )));
    }
    if width == 0 {
        return Ok(());
    }

    let full_blocks = width / SSE2_PIXEL_BLOCK_WIDTH;
    for blk in 0..full_blocks {
        let y_off = blk * SSE2_PIXEL_BLOCK_WIDTH;
        let c_off = blk * SSE2_CHROMA_BLOCK_WIDTH;
        let out_off = y_off * bpp;
        let y_blk: &[u8; 16] = y_row[y_off..y_off + 16]
            .try_into()
            .map_err(|_| VlcError::Generic("internal Y block slice error".into()))?;
        let u_blk: &[u8; 8] = u_row[c_off..c_off + 8]
            .try_into()
            .map_err(|_| VlcError::Generic("internal U block slice error".into()))?;
        let v_blk: &[u8; 8] = v_row[c_off..c_off + 8]
            .try_into()
            .map_err(|_| VlcError::Generic("internal V block slice error".into()))?;
        i420_block16_to_rgb_bytes(
            y_blk,
            u_blk,
            v_blk,
            fmt,
            &mut out_bytes[out_off..out_off + 16 * bpp],
        )?;
    }

    let rem = width % SSE2_PIXEL_BLOCK_WIDTH;
    if rem != 0 {
        if width >= SSE2_PIXEL_BLOCK_WIDTH {
            // Rewind overlap strategy used in VLC's `i420_rgb16_x86.c` / `i420_rgb32_x86.c`:
            // step back so the final 16-pixel block ends right at `width`.
            let y_off = width - SSE2_PIXEL_BLOCK_WIDTH;
            let c_off = y_off / 2;
            let out_off = y_off * bpp;
            if y_off % 2 == 0 && c_off + 8 <= u_row.len() && c_off + 8 <= v_row.len() {
                let y_blk: &[u8; 16] = y_row[y_off..y_off + 16]
                    .try_into()
                    .map_err(|_| VlcError::Generic("internal rewind Y slice error".into()))?;
                let u_blk: &[u8; 8] = u_row[c_off..c_off + 8]
                    .try_into()
                    .map_err(|_| VlcError::Generic("internal rewind U slice error".into()))?;
                let v_blk: &[u8; 8] = v_row[c_off..c_off + 8]
                    .try_into()
                    .map_err(|_| VlcError::Generic("internal rewind V slice error".into()))?;
                i420_block16_to_rgb_bytes(
                    y_blk,
                    u_blk,
                    v_blk,
                    fmt,
                    &mut out_bytes[out_off..out_off + 16 * bpp],
                )?;
                return Ok(());
            }
        }

        // Odd-width or narrow (< 16 px) tail fallback using exact SSE2 scalar math.
        let start = full_blocks * SSE2_PIXEL_BLOCK_WIDTH;
        for x in start..width {
            let [r, g, b] = sse2_yuv_to_rgb8(y_row[x], u_row[x / 2], v_row[x / 2]);
            let dst = &mut out_bytes[x * bpp..(x + 1) * bpp];
            match fmt {
                Sse2RgbFormat::Rgb15 => dst.copy_from_slice(&pack_rgb15(r, g, b).to_le_bytes()),
                Sse2RgbFormat::Rgb16 => dst.copy_from_slice(&pack_rgb16(r, g, b).to_le_bytes()),
                Sse2RgbFormat::Argb32
                | Sse2RgbFormat::Rgba32
                | Sse2RgbFormat::Bgra32
                | Sse2RgbFormat::Abgr32 => {
                    let px = pack_rgb32(r, g, b, fmt)?;
                    dst.copy_from_slice(&px.to_le_bytes());
                }
            }
        }
    }

    Ok(())
}

/// Converts a full planar I420 frame `(y_plane, u_plane, v_plane)` with explicit
/// pitches into packed RGB in `out_plane` (`out_pitch` bytes per line).
#[allow(clippy::too_many_arguments)]
pub fn convert_i420_frame_to_rgb(
    y_plane: &[u8],
    y_pitch: usize,
    u_plane: &[u8],
    u_pitch: usize,
    v_plane: &[u8],
    v_pitch: usize,
    width: usize,
    height: usize,
    fmt: Sse2RgbFormat,
    out_plane: &mut [u8],
    out_pitch: usize,
) -> VlcResult<()> {
    let bpp = fmt.bytes_per_pixel();
    let min_out_pitch = width * bpp;
    let chroma_width = width.div_ceil(2);
    if y_pitch < width || u_pitch < chroma_width || v_pitch < chroma_width || out_pitch < min_out_pitch {
        return Err(VlcError::InvalidArg(
            "plane pitch smaller than active row width".into(),
        ));
    }
    if height == 0 || width == 0 {
        return Ok(());
    }

    for row in 0..height {
        let y_start = row * y_pitch;
        let c_row = row / 2;
        let u_start = c_row * u_pitch;
        let v_start = c_row * v_pitch;
        let out_start = row * out_pitch;

        if y_start + width > y_plane.len()
            || u_start + chroma_width > u_plane.len()
            || v_start + chroma_width > v_plane.len()
            || out_start + min_out_pitch > out_plane.len()
        {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small at row {row}"
            )));
        }

        convert_i420_row_to_rgb(
            &y_plane[y_start..y_start + width],
            &u_plane[u_start..u_start + chroma_width],
            &v_plane[v_start..v_start + chroma_width],
            width,
            fmt,
            &mut out_plane[out_start..out_start + min_out_pitch],
        )?;
    }

    sse2_end();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sse2_xmm_matches_scalar_across_all_formats() {
        let y: [u8; 16] = [
            16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 235, 255,
        ];
        let u: [u8; 8] = [16, 64, 96, 128, 144, 180, 220, 240];
        let v: [u8; 8] = [240, 200, 160, 128, 110, 80, 40, 16];

        // RGB555
        let mut out15 = [0u16; 16];
        i420_block16_to_rgb15(&y, &u, &v, &mut out15);
        for i in 0..16 {
            let [r, g, b] = sse2_yuv_to_rgb8(y[i], u[i / 2], v[i / 2]);
            assert_eq!(out15[i], pack_rgb15(r, g, b), "RGB15 mismatch at {i}");
        }

        // RGB565
        let mut out16 = [0u16; 16];
        i420_block16_to_rgb16(&y, &u, &v, &mut out16);
        for i in 0..16 {
            let [r, g, b] = sse2_yuv_to_rgb8(y[i], u[i / 2], v[i / 2]);
            assert_eq!(out16[i], pack_rgb16(r, g, b), "RGB16 mismatch at {i}");
        }

        // 32-bit formats
        for fmt in [
            Sse2RgbFormat::Argb32,
            Sse2RgbFormat::Rgba32,
            Sse2RgbFormat::Bgra32,
            Sse2RgbFormat::Abgr32,
        ] {
            let mut out32 = [0u32; 16];
            i420_block16_to_rgb32(&y, &u, &v, fmt, &mut out32).unwrap();
            for i in 0..16 {
                let [r, g, b] = sse2_yuv_to_rgb8(y[i], u[i / 2], v[i / 2]);
                let expected = pack_rgb32(r, g, b, fmt).unwrap();
                assert_eq!(out32[i], expected, "{fmt:?} mismatch at {i}");
            }
        }
    }

    #[test]
    fn test_bt601_black_gray_white_and_byte_layouts() {
        // Neutral black (Y=16, U=128, V=128) -> (0, 0, 0)
        assert_eq!(sse2_yuv_to_rgb8(16, 128, 128), [0, 0, 0]);
        // Below black (Y=0, U=128, V=128) saturates to 0
        assert_eq!(sse2_yuv_to_rgb8(0, 128, 128), [0, 0, 0]);
        // Neutral white (Y=235, U=128, V=128) -> (254..=255)
        let [rw, gw, bw] = sse2_yuv_to_rgb8(235, 128, 128);
        assert!(rw >= 254 && gw >= 254 && bw >= 254);

        // Verify byte layouts for a distinct (R, G, B) pixel:
        // Argb32 -> [B, G, R, 0], Rgba32 -> [0, B, G, R],
        // Bgra32 -> [0, R, G, B], Abgr32 -> [R, G, B, 0].
        let (r, g, b) = (0x11, 0x22, 0x33);
        assert_eq!(
            pack_rgb32(r, g, b, Sse2RgbFormat::Argb32).unwrap().to_le_bytes(),
            [b, g, r, 0]
        );
        assert_eq!(
            pack_rgb32(r, g, b, Sse2RgbFormat::Rgba32).unwrap().to_le_bytes(),
            [0, b, g, r]
        );
        assert_eq!(
            pack_rgb32(r, g, b, Sse2RgbFormat::Bgra32).unwrap().to_le_bytes(),
            [0, r, g, b]
        );
        assert_eq!(
            pack_rgb32(r, g, b, Sse2RgbFormat::Abgr32).unwrap().to_le_bytes(),
            [r, g, b, 0]
        );
    }

    #[test]
    fn test_row_and_frame_conversion_with_rewind_and_alignment() {
        assert!(is_sse2_16byte_aligned(32, 64, 0x1000, 0x2000));
        assert!(!is_sse2_16byte_aligned(20, 64, 0x1000, 0x2000));
        assert!(!is_sse2_16byte_aligned(32, 64, 0x1004, 0x2000));

        // 20-pixel wide x 2-row frame exercises both a 16-pixel aligned block and
        // the 4-pixel rewind tail.
        let width = 20usize;
        let height = 2usize;
        let y_pitch = 24usize;
        let c_pitch = 12usize;
        let out_pitch = width * 4;

        let mut y_plane = vec![16u8; y_pitch * height];
        let mut u_plane = vec![128u8; c_pitch];
        let mut v_plane = vec![128u8; c_pitch];
        for x in 0..width {
            y_plane[x] = 16 + (x as u8) * 10;
            y_plane[y_pitch + x] = 235 - (x as u8) * 8;
        }
        for cx in 0..10 {
            u_plane[cx] = 90 + (cx as u8) * 8;
            v_plane[cx] = 170 - (cx as u8) * 8;
        }

        let mut out = vec![0u8; out_pitch * height];
        convert_i420_frame_to_rgb(
            &y_plane,
            y_pitch,
            &u_plane,
            c_pitch,
            &v_plane,
            c_pitch,
            width,
            height,
            Sse2RgbFormat::Argb32,
            &mut out,
            out_pitch,
        )
        .unwrap();

        for row in 0..height {
            for x in 0..width {
                let y = y_plane[row * y_pitch + x];
                let u = u_plane[x / 2];
                let v = v_plane[x / 2];
                let [r, g, b] = sse2_yuv_to_rgb8(y, u, v);
                let off = row * out_pitch + x * 4;
                assert_eq!(&out[off..off + 4], &[b, g, r, 0]);
            }
        }
    }

    #[test]
    fn test_error_handling_and_format_metadata() {
        assert_eq!(Sse2RgbFormat::Rgb15.bytes_per_pixel(), 2);
        assert_eq!(Sse2RgbFormat::Rgb16.bytes_per_pixel(), 2);
        assert_eq!(Sse2RgbFormat::Argb32.bytes_per_pixel(), 4);
        assert_eq!(Sse2RgbFormat::Rgba32.fourcc(), VlcFourcc::from_bytes(*b"RGBA"));

        let mut out32 = [0u32; 16];
        let err = i420_block16_to_rgb32(
            &[16; 16],
            &[128; 8],
            &[128; 8],
            Sse2RgbFormat::Rgb16,
            &mut out32,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let mut small = [0u8; 8];
        let err2 =
            i420_block16_to_rgb_bytes(&[16; 16], &[128; 8], &[128; 8], Sse2RgbFormat::Rgb15, &mut small)
                .unwrap_err();
        assert!(matches!(err2, VlcError::InvalidArg(_)));
    }
}
