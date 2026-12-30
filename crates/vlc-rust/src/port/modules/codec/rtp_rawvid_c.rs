//! Pure-Rust port of `videolan/vlc` `modules/codec/rtp-rawvid.c` (RTP raw video decoder).
//!
//! Upstream provenance:
//! - Original C file: `modules/codec/rtp-rawvid.c` (Copyright (C) 2022 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::ffi::CStr;

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `modules/codec/rtp-rawvid.c`.
pub const MODULE_DESCRIPTION: &str = "RTP raw video decoder";
pub const MODULE_CAPABILITY: &str = "video decoder";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_VCODEC";

/// Frame flags from `include/vlc_frame.h`.
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const VLC_FRAME_FLAG_END_OF_SEQUENCE: u32 = 0x0040;

/// FourCC codec constants from `include/vlc_fourcc.h`.
pub const VLC_CODEC_RTP_VIDEO_RAW: VlcFourcc = VlcFourcc::from_bytes(*b"RTPV");

pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_GBR_PLANAR_10B: VlcFourcc = VlcFourcc::from_bytes(*b"GBAB");
pub const VLC_CODEC_GBR_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBBL");
pub const VLC_CODEC_GBR_PLANAR_12B: VlcFourcc = VlcFourcc::from_bytes(*b"GBBB");
pub const VLC_CODEC_GBR_PLANAR_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GBFL");
pub const VLC_CODEC_GBR_PLANAR_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GBFB");

pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");

pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");

#[cfg(target_endian = "big")]
mod ne_codecs {
    use super::*;
    pub const VLC_CODEC_GBR_PLANAR_10: VlcFourcc = VLC_CODEC_GBR_PLANAR_10B;
    pub const VLC_CODEC_GBR_PLANAR_12: VlcFourcc = VLC_CODEC_GBR_PLANAR_12B;
    pub const VLC_CODEC_GBR_PLANAR_16: VlcFourcc = VLC_CODEC_GBR_PLANAR_16B;
    pub const VLC_CODEC_I444_10: VlcFourcc = VLC_CODEC_I444_10B;
    pub const VLC_CODEC_I444_12: VlcFourcc = VLC_CODEC_I444_12B;
    pub const VLC_CODEC_I444_16: VlcFourcc = VLC_CODEC_I444_16B;
    pub const VLC_CODEC_I422_10: VlcFourcc = VLC_CODEC_I422_10B;
    pub const VLC_CODEC_I422_12: VlcFourcc = VLC_CODEC_I422_12B;
    pub const VLC_CODEC_I422_16: VlcFourcc = VLC_CODEC_I422_16B;
    pub const VLC_CODEC_I420_10: VlcFourcc = VLC_CODEC_I420_10B;
    pub const VLC_CODEC_I420_12: VlcFourcc = VLC_CODEC_I420_12B;
    pub const VLC_CODEC_I420_16: VlcFourcc = VLC_CODEC_I420_16B;
}

#[cfg(target_endian = "little")]
mod ne_codecs {
    use super::*;
    pub const VLC_CODEC_GBR_PLANAR_10: VlcFourcc = VLC_CODEC_GBR_PLANAR_10L;
    pub const VLC_CODEC_GBR_PLANAR_12: VlcFourcc = VLC_CODEC_GBR_PLANAR_12L;
    pub const VLC_CODEC_GBR_PLANAR_16: VlcFourcc = VLC_CODEC_GBR_PLANAR_16L;
    pub const VLC_CODEC_I444_10: VlcFourcc = VLC_CODEC_I444_10L;
    pub const VLC_CODEC_I444_12: VlcFourcc = VLC_CODEC_I444_12L;
    pub const VLC_CODEC_I444_16: VlcFourcc = VLC_CODEC_I444_16L;
    pub const VLC_CODEC_I422_10: VlcFourcc = VLC_CODEC_I422_10L;
    pub const VLC_CODEC_I422_12: VlcFourcc = VLC_CODEC_I422_12L;
    pub const VLC_CODEC_I422_16: VlcFourcc = VLC_CODEC_I422_16L;
    pub const VLC_CODEC_I420_10: VlcFourcc = VLC_CODEC_I420_10L;
    pub const VLC_CODEC_I420_12: VlcFourcc = VLC_CODEC_I420_12L;
    pub const VLC_CODEC_I420_16: VlcFourcc = VLC_CODEC_I420_16L;
}

pub use ne_codecs::*;

/// Read four 10-bit samples from five octets (`READ_10`).
#[inline]
fn read_10(chunk: &[u8]) -> [u16; 4] {
    let b0 = chunk[0] as u16;
    let b1 = chunk[1] as u16;
    let b2 = chunk[2] as u16;
    let b3 = chunk[3] as u16;
    let b4 = chunk[4] as u16;
    [
        (b0 << 2) | (b1 >> 6),
        ((b1 << 4) | (b2 >> 4)) & 0x3ff,
        ((b2 << 6) | (b3 >> 2)) & 0x3ff,
        ((b3 << 8) | b4) & 0x3ff,
    ]
}

/// Read two 12-bit samples from three octets (`READ_12`).
#[inline]
fn read_12(chunk: &[u8]) -> [u16; 2] {
    let b0 = chunk[0] as u16;
    let b1 = chunk[1] as u16;
    let b2 = chunk[2] as u16;
    [
        (b0 << 4) | (b1 >> 4),
        // Preserves upstream `((b1_ << 4) | (b2_ >> 0)) & 0xfff` expression.
        ((b1 << 4) | b2) & 0xfff,
    ]
}

/// Read one 16-bit big-endian sample from two octets (`READ_16`).
#[inline]
fn read_16(chunk: &[u8]) -> u16 {
    u16::from_be_bytes([chunk[0], chunk[1]])
}

#[inline]
fn write_u8(plane: &mut [u8], idx: &mut usize, val: u8) {
    if let Some(slot) = plane.get_mut(*idx) {
        *slot = val;
        *idx += 1;
    }
}

#[inline]
fn write_u16_ne(plane: &mut [u8], idx: &mut usize, val: u16) {
    let bytes = val.to_ne_bytes();
    if let Some(dst) = plane.get_mut(*idx..*idx + 2) {
        dst.copy_from_slice(&bytes);
        *idx += 2;
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_rgb_8(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    r: u8,
    g: u8,
    b: u8,
) {
    write_u8(p0, i0, g);
    write_u8(p1, i1, b);
    write_u8(p2, i2, r);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_rgb_16(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    r: u16,
    g: u16,
    b: u16,
) {
    write_u16_ne(p0, i0, g);
    write_u16_ne(p1, i1, b);
    write_u16_ne(p2, i2, r);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_rgba_8(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    p3: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    i3: &mut usize,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
) {
    write_u8(p0, i0, g);
    write_u8(p1, i1, b);
    write_u8(p2, i2, r);
    write_u8(p3, i3, a);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_rgba_16(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    p3: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    i3: &mut usize,
    r: u16,
    g: u16,
    b: u16,
    a: u16,
) {
    write_u16_ne(p0, i0, g);
    write_u16_ne(p1, i1, b);
    write_u16_ne(p2, i2, r);
    write_u16_ne(p3, i3, a);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv444_8(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    y: u8,
    u: u8,
    v: u8,
) {
    write_u8(p0, i0, y);
    write_u8(p1, i1, u);
    write_u8(p2, i2, v);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv444_16(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    y: u16,
    u: u16,
    v: u16,
) {
    write_u16_ne(p0, i0, y);
    write_u16_ne(p1, i1, u);
    write_u16_ne(p2, i2, v);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv422_8(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    y0: u8,
    y1: u8,
    u: u8,
    v: u8,
) {
    write_u8(p0, i0, y0);
    write_u8(p0, i0, y1);
    write_u8(p1, i1, u);
    write_u8(p2, i2, v);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv422_16(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    y0: u16,
    y1: u16,
    u: u16,
    v: u16,
) {
    write_u16_ne(p0, i0, y0);
    write_u16_ne(p0, i0, y1);
    write_u16_ne(p1, i1, u);
    write_u16_ne(p2, i2, v);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv420_8(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    p3: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    i3: &mut usize,
    y00: u8,
    y01: u8,
    y10: u8,
    y11: u8,
    u: u8,
    v: u8,
) {
    write_u8(p0, i0, y00);
    write_u8(p0, i0, y01);
    write_u8(p3, i3, y10);
    write_u8(p3, i3, y11);
    write_u8(p1, i1, u);
    write_u8(p2, i2, v);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv420_16(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    p3: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    i3: &mut usize,
    y00: u16,
    y01: u16,
    y10: u16,
    y11: u16,
    u: u16,
    v: u16,
) {
    write_u16_ne(p0, i0, y00);
    write_u16_ne(p0, i0, y01);
    write_u16_ne(p3, i3, y10);
    write_u16_ne(p3, i3, y11);
    write_u16_ne(p1, i1, u);
    write_u16_ne(p2, i2, v);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn write_yuv411_8(
    p0: &mut [u8],
    p1: &mut [u8],
    p2: &mut [u8],
    i0: &mut usize,
    i1: &mut usize,
    i2: &mut usize,
    y0: u8,
    y1: u8,
    y2: u8,
    y3: u8,
    u: u8,
    v: u8,
) {
    write_u8(p0, i0, y0);
    write_u8(p0, i0, y1);
    write_u8(p0, i0, y2);
    write_u8(p0, i0, y3);
    write_u8(p1, i1, u);
    write_u8(p2, i2, v);
}

pub fn decode_rgb_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(3) {
        write_rgb_8(p0, p1, p2, &mut i0, &mut i1, &mut i2, c[0], c[1], c[2]);
    }
}

pub fn decode_rgb_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(15) {
        let [r0, g0, b0, r1] = read_10(&c[0..5]);
        let [g1, b1, r2, g2] = read_10(&c[5..10]);
        let [b2, r3, b3, g3] = read_10(&c[10..15]);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r0, g0, b0);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r1, g1, b1);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r2, g2, b2);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r3, g3, b3);
    }
}

pub fn decode_rgb_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(9) {
        let [r0, g0] = read_12(&c[0..3]);
        let [b0, r1] = read_12(&c[3..6]);
        let [g1, b1] = read_12(&c[6..9]);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r0, g0, b0);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r1, g1, b1);
    }
}

pub fn decode_rgb_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        let r0 = read_16(&c[0..2]);
        let g0 = read_16(&c[2..4]);
        let b0 = read_16(&c[4..6]);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r0, g0, b0);
    }
}

pub fn decode_rgba_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(4) {
        write_rgba_8(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, c[0], c[1], c[2], c[3],
        );
    }
}

pub fn decode_rgba_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(5) {
        let [r0, g0, b0, a0] = read_10(c);
        write_rgba_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, r0, g0, b0, a0,
        );
    }
}

pub fn decode_rgba_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        let [r0, g0] = read_12(&c[0..3]);
        let [b0, a0] = read_12(&c[3..6]);
        write_rgba_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, r0, g0, b0, a0,
        );
    }
}

pub fn decode_rgba_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(8) {
        let r0 = read_16(&c[0..2]);
        let g0 = read_16(&c[2..4]);
        let b0 = read_16(&c[4..6]);
        let a0 = read_16(&c[6..8]);
        write_rgba_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, r0, g0, b0, a0,
        );
    }
}

pub fn decode_bgr_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(3) {
        write_rgb_8(p0, p1, p2, &mut i0, &mut i1, &mut i2, c[2], c[1], c[0]);
    }
}

pub fn decode_bgr_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(15) {
        let [b0, g0, r0, b1] = read_10(&c[0..5]);
        let [g1, r1, b2, g2] = read_10(&c[5..10]);
        let [r2, b3, g3, r3] = read_10(&c[10..15]);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r0, g0, b0);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r1, g1, b1);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r2, g2, b2);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r3, g3, b3);
    }
}

pub fn decode_bgr_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(9) {
        let [b0, g0] = read_12(&c[0..3]);
        let [r0, b1] = read_12(&c[3..6]);
        let [g1, r1] = read_12(&c[6..9]);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r0, g0, b0);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r1, g1, b1);
    }
}

pub fn decode_bgr_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        let b0 = read_16(&c[0..2]);
        let g0 = read_16(&c[2..4]);
        let r0 = read_16(&c[4..6]);
        write_rgb_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, r0, g0, b0);
    }
}

pub fn decode_bgra_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(4) {
        write_rgba_8(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, c[2], c[1], c[0], c[3],
        );
    }
}

pub fn decode_bgra_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(5) {
        let [b0, g0, r0, a0] = read_10(c);
        write_rgba_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, r0, g0, b0, a0,
        );
    }
}

pub fn decode_bgra_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        let [b0, g0] = read_12(&c[0..3]);
        let [r0, a0] = read_12(&c[3..6]);
        write_rgba_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, r0, g0, b0, a0,
        );
    }
}

pub fn decode_bgra_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(8) {
        let b0 = read_16(&c[0..2]);
        let g0 = read_16(&c[2..4]);
        let r0 = read_16(&c[4..6]);
        let a0 = read_16(&c[6..8]);
        write_rgba_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, r0, g0, b0, a0,
        );
    }
}

pub fn decode_yuv444_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(3) {
        write_yuv444_8(p0, p1, p2, &mut i0, &mut i1, &mut i2, c[1], c[0], c[2]);
    }
}

pub fn decode_yuv444_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(15) {
        let [u0, y0, v0, u1] = read_10(&c[0..5]);
        let [y1, v1, u2, y2] = read_10(&c[5..10]);
        let [v2, u3, y3, v3] = read_10(&c[10..15]);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y0, u0, v0);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y1, u1, v1);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y2, u2, v2);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y3, u3, v3);
    }
}

pub fn decode_yuv444_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(9) {
        let [u0, y0] = read_12(&c[0..3]);
        let [v0, u1] = read_12(&c[3..6]);
        let [y1, v1] = read_12(&c[6..9]);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y0, u0, v0);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y1, u1, v1);
    }
}

pub fn decode_yuv444_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        let u0 = read_16(&c[0..2]);
        let y0 = read_16(&c[2..4]);
        let v0 = read_16(&c[4..6]);
        write_yuv444_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y0, u0, v0);
    }
}

pub fn decode_yuv422_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(4) {
        write_yuv422_8(
            p0, p1, p2, &mut i0, &mut i1, &mut i2, c[1], c[3], c[0], c[2],
        );
    }
}

pub fn decode_yuv422_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(5) {
        let [u0, y00, v0, y10] = read_10(c);
        write_yuv422_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y00, y10, u0, v0);
    }
}

pub fn decode_yuv422_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        let [u0, y00] = read_12(&c[0..3]);
        let [v0, y10] = read_12(&c[3..6]);
        write_yuv422_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y00, y10, u0, v0);
    }
}

pub fn decode_yuv422_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(8) {
        let u0 = read_16(&c[0..2]);
        let y00 = read_16(&c[2..4]);
        let v0 = read_16(&c[4..6]);
        let y10 = read_16(&c[6..8]);
        write_yuv422_16(p0, p1, p2, &mut i0, &mut i1, &mut i2, y00, y10, u0, v0);
    }
}

pub fn decode_yuv420_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        write_yuv420_8(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, c[0], c[1], c[2], c[3], c[4],
            c[5],
        );
    }
}

pub fn decode_yuv420_10(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(15) {
        let [y000, y010, y100, y110] = read_10(&c[0..5]);
        let [u0, v0, y001, y011] = read_10(&c[5..10]);
        let [y101, y111, u1, v1] = read_10(&c[10..15]);
        write_yuv420_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, y000, y010, y100, y110, u0, v0,
        );
        write_yuv420_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, y001, y011, y101, y111, u1, v1,
        );
    }
}

pub fn decode_yuv420_12(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(9) {
        let [y000, y010] = read_12(&c[0..3]);
        let [y100, y110] = read_12(&c[3..6]);
        let [u0, v0] = read_12(&c[6..9]);
        write_yuv420_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, y000, y010, y100, y110, u0, v0,
        );
    }
}

pub fn decode_yuv420_16(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, p3, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2, mut i3) = (0usize, 0usize, 0usize, 0usize);
    for c in input.chunks_exact(12) {
        let y000 = read_16(&c[0..2]);
        let y010 = read_16(&c[2..4]);
        let y100 = read_16(&c[4..6]);
        let y110 = read_16(&c[6..8]);
        let u0 = read_16(&c[8..10]);
        let v0 = read_16(&c[10..12]);
        write_yuv420_16(
            p0, p1, p2, p3, &mut i0, &mut i1, &mut i2, &mut i3, y000, y010, y100, y110, u0, v0,
        );
    }
}

pub fn decode_yuv411_8(planes: &mut [&mut [u8]], input: &[u8]) {
    let [p0, p1, p2, ..] = planes else {
        return;
    };
    let (mut i0, mut i1, mut i2) = (0usize, 0usize, 0usize);
    for c in input.chunks_exact(6) {
        write_yuv411_8(
            p0, p1, p2, &mut i0, &mut i1, &mut i2, c[1], c[2], c[4], c[5], c[0], c[3],
        );
    }
}

/// Callback type for decoding one RTP raw video scanline segment (`vlc_rtp_video_raw_cb`).
pub type RtpVideoRawCb = fn(&mut [&mut [u8]], &[u8]);

/// Format descriptor for a single sampling + bit-depth pair (`struct vlc_rtp_video_raw_format`).
#[derive(Copy, Clone)]
pub struct RtpVideoRawFormat {
    pub fourcc: Option<VlcFourcc>,
    pub line_cb: Option<RtpVideoRawCb>,
}

/// Supported per-component bit depths for a sampling (`struct vlc_rtp_video_raw_sampling`).
#[derive(Copy, Clone)]
pub struct RtpVideoRawSampling {
    pub depth8: RtpVideoRawFormat,
    pub depth10: RtpVideoRawFormat,
    pub depth12: RtpVideoRawFormat,
    pub depth16: RtpVideoRawFormat,
}

/// All supported RTP `video/raw` samplings (`struct vlc_rtp_video_raw_samplings`).
#[derive(Copy, Clone)]
pub struct RtpVideoRawSamplings {
    pub rgb: RtpVideoRawSampling,
    pub rgba: RtpVideoRawSampling,
    pub bgr: RtpVideoRawSampling,
    pub bgra: RtpVideoRawSampling,
    pub yuv444: RtpVideoRawSampling,
    pub yuv422: RtpVideoRawSampling,
    pub yuv420: RtpVideoRawSampling,
    pub yuv411: RtpVideoRawSampling,
}

pub static SAMPLINGS: RtpVideoRawSamplings = RtpVideoRawSamplings {
    rgb: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR),
            line_cb: Some(decode_rgb_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_10),
            line_cb: Some(decode_rgb_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_12),
            line_cb: Some(decode_rgb_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_16),
            line_cb: Some(decode_rgb_16),
        },
    },
    rgba: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR),
            line_cb: Some(decode_rgba_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_10),
            line_cb: Some(decode_rgba_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_12),
            line_cb: Some(decode_rgba_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_16),
            line_cb: Some(decode_rgba_16),
        },
    },
    bgr: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR),
            line_cb: Some(decode_bgr_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_10),
            line_cb: Some(decode_bgr_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_12),
            line_cb: Some(decode_bgr_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_16),
            line_cb: Some(decode_bgr_16),
        },
    },
    bgra: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR),
            line_cb: Some(decode_bgra_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_10),
            line_cb: Some(decode_bgra_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_12),
            line_cb: Some(decode_bgra_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_GBR_PLANAR_16),
            line_cb: Some(decode_bgra_16),
        },
    },
    yuv444: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I444),
            line_cb: Some(decode_yuv444_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I444_10),
            line_cb: Some(decode_yuv444_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I444_12),
            line_cb: Some(decode_yuv444_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I444_16),
            line_cb: Some(decode_yuv444_16),
        },
    },
    yuv422: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I422),
            line_cb: Some(decode_yuv422_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I422_10),
            line_cb: Some(decode_yuv422_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I422_12),
            line_cb: Some(decode_yuv422_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I422_16),
            line_cb: Some(decode_yuv422_16),
        },
    },
    yuv420: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I420),
            line_cb: Some(decode_yuv420_8),
        },
        depth10: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I420_10),
            line_cb: Some(decode_yuv420_10),
        },
        depth12: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I420_12),
            line_cb: Some(decode_yuv420_12),
        },
        depth16: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I420_16),
            line_cb: Some(decode_yuv420_16),
        },
    },
    yuv411: RtpVideoRawSampling {
        depth8: RtpVideoRawFormat {
            fourcc: Some(VLC_CODEC_I411),
            line_cb: Some(decode_yuv411_8),
        },
        // High-definition 4:1:1 not supported
        depth10: RtpVideoRawFormat {
            fourcc: None,
            line_cb: None,
        },
        depth12: RtpVideoRawFormat {
            fourcc: None,
            line_cb: None,
        },
        depth16: RtpVideoRawFormat {
            fourcc: None,
            line_cb: None,
        },
    },
};

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub lines: usize,
}

impl Plane {
    pub fn new(pitch: usize, pixel_pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            pixel_pitch,
            lines,
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub progressive: bool,
}

/// Video format subset (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Elementary stream format subset (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub level: u32,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
            level: 0,
            extra: Vec::new(),
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum SamplingKind {
    Rgb,
    Rgba,
    Bgr,
    Bgra,
    Yuv444,
    Yuv422,
    Yuv420,
    Yuv411,
}

/// Decoder state (`struct vlc_rtp_video_raw_dec` + `decoder_t` fields).
pub struct RtpVideoRawDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub pgroup: u32,
    pub half_height_uv: bool,
    pub decode_line: RtpVideoRawCb,
    pub pic: Option<Picture>,
    pub queued_pics: Vec<Picture>,
    pub errors: Vec<String>,
    sampling_kind: SamplingKind,
    depth: u32,
}

impl RtpVideoRawDecoder {
    /// Open and configure an RTP raw video decoder (`Open`).
    pub fn open(fmt_in: &EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_RTP_VIDEO_RAW {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec: {}",
                fmt_in.codec
            )));
        }

        if fmt_in.extra.is_empty() || *fmt_in.extra.last().unwrap_or(&1) != 0 {
            return Err(VlcError::InvalidArg(
                "missing NUL-terminated sampling string in extra data".to_owned(),
            ));
        }

        let sname_cstr = CStr::from_bytes_until_nul(&fmt_in.extra).map_err(|_| {
            VlcError::InvalidArg("sampling extra data is not NUL-terminated".to_owned())
        })?;
        let sname = sname_cstr.to_str().map_err(|_| {
            VlcError::Unsupported("non-UTF-8 RTP video sampling string".to_owned())
        })?;

        let depth = fmt_in.level;
        let (sampling, spmp, half_height_uv, sampling_kind) = match sname {
            "RGB" => (&SAMPLINGS.rgb, 3u32, false, SamplingKind::Rgb),
            "RGBA" => (&SAMPLINGS.rgba, 4u32, false, SamplingKind::Rgba),
            "BGR" => (&SAMPLINGS.bgr, 3u32, false, SamplingKind::Bgr),
            "BGRA" => (&SAMPLINGS.bgra, 4u32, false, SamplingKind::Bgra),
            "YCbCr-4:4:4" => (&SAMPLINGS.yuv444, 3u32, false, SamplingKind::Yuv444),
            "YCbCr-4:2:2" => (&SAMPLINGS.yuv422, 4u32, false, SamplingKind::Yuv422),
            "YCbCr-4:2:0" => (&SAMPLINGS.yuv420, 6u32, true, SamplingKind::Yuv420),
            "YCbCr-4:1:1" => (&SAMPLINGS.yuv411, 6u32, false, SamplingKind::Yuv411),
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unknown RTP video sampling {sname}"
                )));
            }
        };

        let format = match depth {
            8 => &sampling.depth8,
            10 => &sampling.depth10,
            12 => &sampling.depth12,
            16 => &sampling.depth16,
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported RTP video bit depth {depth}"
                )));
            }
        };

        let (Some(fourcc), Some(line_cb)) = (format.fourcc, format.line_cb) else {
            return Err(VlcError::Unsupported(format!(
                "unimplemented RTP video format {depth}-bit {sname}"
            )));
        };

        let mut fmt_out = fmt_in.clone();
        fmt_out.codec = fourcc;
        fmt_out.video.chroma = fourcc;

        let bpmp = depth * spmp;
        // pixel group size equals LCM(depth * spmp, 8) bits
        let shift = if bpmp % 8 != 0 {
            bpmp.trailing_zeros()
        } else {
            3
        };
        let pgroup = bpmp >> shift;

        Ok(Self {
            fmt_in: fmt_in.clone(),
            fmt_out,
            pgroup,
            half_height_uv,
            decode_line: line_cb,
            pic: None,
            queued_pics: Vec::new(),
            errors: Vec::new(),
            sampling_kind,
            depth,
        })
    }

    /// Allocate a picture matching the negotiated output format (`decoder_NewPicture`).
    fn new_picture(&self) -> Picture {
        let w = self.fmt_out.video.width as usize;
        let h = self.fmt_out.video.height as usize;
        let pixel_pitch = if self.depth > 8 { 2 } else { 1 };

        let planes = match self.sampling_kind {
            SamplingKind::Rgb | SamplingKind::Bgr | SamplingKind::Yuv444 => vec![
                Plane::new(w * pixel_pitch, pixel_pitch, h),
                Plane::new(w * pixel_pitch, pixel_pitch, h),
                Plane::new(w * pixel_pitch, pixel_pitch, h),
            ],
            SamplingKind::Rgba | SamplingKind::Bgra => vec![
                Plane::new(w * pixel_pitch, pixel_pitch, h),
                Plane::new(w * pixel_pitch, pixel_pitch, h),
                Plane::new(w * pixel_pitch, pixel_pitch, h),
                Plane::new(w * pixel_pitch, pixel_pitch, h),
            ],
            SamplingKind::Yuv422 => {
                let cw = (w + 1) / 2;
                vec![
                    Plane::new(w * pixel_pitch, pixel_pitch, h),
                    Plane::new(cw * pixel_pitch, pixel_pitch, h),
                    Plane::new(cw * pixel_pitch, pixel_pitch, h),
                ]
            }
            SamplingKind::Yuv420 => {
                let cw = (w + 1) / 2;
                let ch = (h + 1) / 2;
                vec![
                    Plane::new(w * pixel_pitch, pixel_pitch, h),
                    Plane::new(cw * pixel_pitch, pixel_pitch, ch),
                    Plane::new(cw * pixel_pitch, pixel_pitch, ch),
                ]
            }
            SamplingKind::Yuv411 => {
                let cw = (w + 3) / 4;
                vec![
                    Plane::new(w * pixel_pitch, pixel_pitch, h),
                    Plane::new(cw * pixel_pitch, pixel_pitch, h),
                    Plane::new(cw * pixel_pitch, pixel_pitch, h),
                ]
            }
        };

        Picture {
            planes,
            date: VLC_TICK_INVALID,
            progressive: true,
        }
    }

    /// Decode an incoming RTP raw video frame, or drain on `None` (`Decode`).
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<()> {
        let Some(frame) = block else {
            // Draining: send incomplete picture if present
            if let Some(pic) = self.pic.take() {
                self.queued_pics.push(pic);
            }
            return Ok(());
        };

        if (frame.flags & VLC_FRAME_FLAG_DISCONTINUITY) != 0
            && self.pic.as_ref().is_some_and(|pic| pic.date != frame.pts)
        {
            // Ideally, the EOS is set on the last block for a picture.
            // This manual check is necessary to deal with packet loss.
            if let Some(pic) = self.pic.take() {
                self.queued_pics.push(pic);
            }
        }

        if self.pic.is_none() {
            let mut pic = self.new_picture();
            pic.date = frame.pts;
            pic.progressive = true;
            self.pic = Some(pic);
        }

        let mut input: &[u8] = &frame.data;
        let width = self.fmt_out.video.width as usize;
        let height = self.fmt_out.video.height as usize;
        let pgroup = self.pgroup as usize;

        loop {
            if input.len() < 6 {
                self.errors
                    .push(format!("corrupt packet, {} bytes remaining", input.len()));
                break;
            }

            let length = u16::from_be_bytes([input[0], input[1]]) as usize;
            let mut lineno = u16::from_be_bytes([input[2], input[3]]) as usize;
            let raw_offset = u16::from_be_bytes([input[4], input[5]]) as usize;

            lineno &= 0x7fff;
            let continuation = (raw_offset & 0x8000) != 0;
            let offset = raw_offset & 0x7fff;

            input = &input[6..];

            let quot = length / pgroup;
            let rem = length % pgroup;

            if input.len() < length
                || rem != 0
                || offset.checked_add(quot).map_or(true, |end| end >= width)
                || lineno >= height
            {
                self.errors
                    .push(format!("corrupt packet, {} bytes remaining", input.len()));
                break;
            }

            let Some(pic) = self.pic.as_mut() else {
                break;
            };

            if self.half_height_uv {
                // For I420, treat the odd Y lines as the 4th plane
                if (lineno & 1) != 0 {
                    self.errors
                        .push(format!("corrupt packet, {} bytes remaining", input.len()));
                    break;
                }

                let uv_lineno = lineno / 2;
                let (p0_plane, rest) = pic.planes.split_first_mut().ok_or_else(|| {
                    VlcError::Generic("missing Y plane in I420 picture".to_owned())
                })?;
                let [p1_plane, p2_plane, ..] = rest else {
                    return Err(VlcError::Generic(
                        "missing UV planes in I420 picture".to_owned(),
                    ));
                };

                let row0_start = lineno * p0_plane.pitch + offset * p0_plane.pixel_pitch;
                let row1_start = row0_start + p0_plane.pitch;
                let uv_start_1 = uv_lineno * p1_plane.pitch + offset * p1_plane.pixel_pitch;
                let uv_start_2 = uv_lineno * p2_plane.pitch + offset * p2_plane.pixel_pitch;

                if row1_start > p0_plane.pixels.len()
                    || uv_start_1 > p1_plane.pixels.len()
                    || uv_start_2 > p2_plane.pixels.len()
                {
                    self.errors
                        .push(format!("corrupt packet, {} bytes remaining", input.len()));
                    break;
                }

                let (before_y1, p3_slice) = p0_plane.pixels.split_at_mut(row1_start);
                let p0_slice = &mut before_y1[row0_start..];
                let p1_slice = &mut p1_plane.pixels[uv_start_1..];
                let p2_slice = &mut p2_plane.pixels[uv_start_2..];

                (self.decode_line)(&mut [p0_slice, p1_slice, p2_slice, p3_slice], &input[..length]);
            } else {
                match pic.planes.as_mut_slice() {
                    [p0, p1, p2] => {
                        let s0 = lineno * p0.pitch + offset * p0.pixel_pitch;
                        let s1 = lineno * p1.pitch + offset * p1.pixel_pitch;
                        let s2 = lineno * p2.pitch + offset * p2.pixel_pitch;
                        if s0 > p0.pixels.len() || s1 > p1.pixels.len() || s2 > p2.pixels.len() {
                            self.errors
                                .push(format!("corrupt packet, {} bytes remaining", input.len()));
                            break;
                        }
                        (self.decode_line)(
                            &mut [&mut p0.pixels[s0..], &mut p1.pixels[s1..], &mut p2.pixels[s2..]],
                            &input[..length],
                        );
                    }
                    [p0, p1, p2, p3, ..] => {
                        let s0 = lineno * p0.pitch + offset * p0.pixel_pitch;
                        let s1 = lineno * p1.pitch + offset * p1.pixel_pitch;
                        let s2 = lineno * p2.pitch + offset * p2.pixel_pitch;
                        let s3 = lineno * p3.pitch + offset * p3.pixel_pitch;
                        if s0 > p0.pixels.len()
                            || s1 > p1.pixels.len()
                            || s2 > p2.pixels.len()
                            || s3 > p3.pixels.len()
                        {
                            self.errors
                                .push(format!("corrupt packet, {} bytes remaining", input.len()));
                            break;
                        }
                        (self.decode_line)(
                            &mut [
                                &mut p0.pixels[s0..],
                                &mut p1.pixels[s1..],
                                &mut p2.pixels[s2..],
                                &mut p3.pixels[s3..],
                            ],
                            &input[..length],
                        );
                    }
                    _ => {
                        return Err(VlcError::Generic("invalid plane count in picture".to_owned()));
                    }
                }
            }

            if !continuation {
                break;
            }
        }

        if (frame.flags & VLC_FRAME_FLAG_END_OF_SEQUENCE) != 0 {
            if let Some(pic) = self.pic.take() {
                self.queued_pics.push(pic);
            }
        }

        Ok(())
    }

    /// Take all queued output pictures.
    pub fn drain_queued(&mut self) -> Vec<Picture> {
        std::mem::take(&mut self.queued_pics)
    }

    /// Release decoder resources (`Close`).
    pub fn close(mut self) {
        self.pic = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fmt(sampling: &str, depth: u32, width: u32, height: u32) -> EsFormat {
        let mut extra = sampling.as_bytes().to_vec();
        extra.push(0);
        EsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_RTP_VIDEO_RAW,
            video: VideoFormat {
                chroma: VLC_CODEC_RTP_VIDEO_RAW,
                width,
                height,
            },
            level: depth,
            extra,
        }
    }

    #[test]
    fn open_pgroup_and_validation() {
        let dec_rgb8 = RtpVideoRawDecoder::open(&make_fmt("RGB", 8, 16, 8)).unwrap();
        assert_eq!(dec_rgb8.pgroup, 3);
        assert_eq!(dec_rgb8.fmt_out.codec, VLC_CODEC_GBR_PLANAR);
        assert!(!dec_rgb8.half_height_uv);

        let dec_rgb10 = RtpVideoRawDecoder::open(&make_fmt("RGB", 10, 16, 8)).unwrap();
        assert_eq!(dec_rgb10.pgroup, 15);
        assert_eq!(dec_rgb10.fmt_out.codec, VLC_CODEC_GBR_PLANAR_10);

        let dec_i420_10 = RtpVideoRawDecoder::open(&make_fmt("YCbCr-4:2:0", 10, 16, 8)).unwrap();
        assert_eq!(dec_i420_10.pgroup, 15);
        assert_eq!(dec_i420_10.fmt_out.codec, VLC_CODEC_I420_10);
        assert!(dec_i420_10.half_height_uv);

        // High-definition 4:1:1 is unsupported in upstream.
        assert!(matches!(
            RtpVideoRawDecoder::open(&make_fmt("YCbCr-4:1:1", 10, 16, 8)),
            Err(VlcError::Unsupported(_))
        ));

        // Missing trailing NUL in extra data is EINVAL.
        let mut bad = make_fmt("RGB", 8, 16, 8);
        bad.extra.pop();
        assert!(matches!(
            RtpVideoRawDecoder::open(&bad),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn decode_rgb8_and_eos_queueing() {
        let mut dec = RtpVideoRawDecoder::open(&make_fmt("RGB", 8, 8, 4)).unwrap();

        // Scanline header: length=6 (2 pixels), lineno=1, offset=2, no continuation.
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&6u16.to_be_bytes());
        pkt.extend_from_slice(&1u16.to_be_bytes());
        pkt.extend_from_slice(&2u16.to_be_bytes());
        // Pixel 0: (R=10, G=20, B=30), Pixel 1: (R=40, G=50, B=60)
        pkt.extend_from_slice(&[10, 20, 30, 40, 50, 60]);

        let mut frame = VlcFrame::new(pkt);
        frame.pts = vlc_tick_from_ms(100);
        frame.flags = VLC_FRAME_FLAG_END_OF_SEQUENCE;

        dec.decode(Some(&frame)).unwrap();
        let pics = dec.drain_queued();
        assert_eq!(pics.len(), 1);
        let pic = &pics[0];
        assert_eq!(pic.date, vlc_tick_from_ms(100));
        assert!(pic.progressive);
        // GBR planar: plane 0 = G, plane 1 = B, plane 2 = R
        let row_off = 8 + 2;
        assert_eq!(&pic.planes[0].pixels[row_off..row_off + 2], &[20, 50]);
        assert_eq!(&pic.planes[1].pixels[row_off..row_off + 2], &[30, 60]);
        assert_eq!(&pic.planes[2].pixels[row_off..row_off + 2], &[10, 40]);
    }

    #[test]
    fn decode_yuv420_8_even_and_odd_lines() {
        let mut dec = RtpVideoRawDecoder::open(&make_fmt("YCbCr-4:2:0", 8, 8, 4)).unwrap();

        // 1 macroblock (6 bytes): y00=11, y01=22, y10=33, y11=44, u=55, v=66
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&6u16.to_be_bytes());
        pkt.extend_from_slice(&2u16.to_be_bytes()); // even line 2
        pkt.extend_from_slice(&0u16.to_be_bytes());
        pkt.extend_from_slice(&[11, 22, 33, 44, 55, 66]);

        let mut frame = VlcFrame::new(pkt);
        frame.pts = vlc_tick_from_ms(40);
        dec.decode(Some(&frame)).unwrap();
        // Not EOS yet, drain with None
        assert!(dec.drain_queued().is_empty());
        dec.decode(None).unwrap();

        let pics = dec.drain_queued();
        assert_eq!(pics.len(), 1);
        let pic = &pics[0];
        assert_eq!(&pic.planes[0].pixels[2 * 8..2 * 8 + 2], &[11, 22]);
        assert_eq!(&pic.planes[0].pixels[3 * 8..3 * 8 + 2], &[33, 44]);
        assert_eq!(pic.planes[1].pixels[4], 55);
        assert_eq!(pic.planes[2].pixels[4], 66);
    }

    #[test]
    fn decode_10bit_rgba_and_discontinuity() {
        let mut dec = RtpVideoRawDecoder::open(&make_fmt("RGBA", 10, 4, 2)).unwrap();
        assert_eq!(dec.pgroup, 5);

        // Pack 4 10-bit samples: r=0x155, g=0x2AA, b=0x3FF, a=0x001
        let r: u16 = 0x155;
        let g: u16 = 0x2AA;
        let b: u16 = 0x3FF;
        let a: u16 = 0x001;
        let packed = [
            (r >> 2) as u8,
            (((r & 0x3) << 6) | (g >> 4)) as u8,
            (((g & 0xf) << 4) | (b >> 6)) as u8,
            (((b & 0x3f) << 2) | (a >> 8)) as u8,
            (a & 0xff) as u8,
        ];

        let mut pkt1 = Vec::new();
        pkt1.extend_from_slice(&5u16.to_be_bytes());
        pkt1.extend_from_slice(&0u16.to_be_bytes());
        pkt1.extend_from_slice(&0u16.to_be_bytes());
        pkt1.extend_from_slice(&packed);

        let mut f1 = VlcFrame::new(pkt1);
        f1.pts = 1000;
        dec.decode(Some(&f1)).unwrap();

        // Discontinuity with a new PTS flushes the previous incomplete picture.
        let mut f2 = VlcFrame::new(vec![0, 0, 0, 0]); // truncated packet (< 6 bytes)
        f2.pts = 2000;
        f2.flags = VLC_FRAME_FLAG_DISCONTINUITY;
        dec.decode(Some(&f2)).unwrap();

        let pics = dec.drain_queued();
        assert_eq!(pics.len(), 1);
        assert_eq!(pics[0].date, 1000);
        assert_eq!(&pics[0].planes[0].pixels[0..2], &g.to_ne_bytes());
        assert_eq!(&pics[0].planes[1].pixels[0..2], &b.to_ne_bytes());
        assert_eq!(&pics[0].planes[2].pixels[0..2], &r.to_ne_bytes());
        assert_eq!(&pics[0].planes[3].pixels[0..2], &a.to_ne_bytes());
        assert_eq!(dec.errors.len(), 1);
    }
}
