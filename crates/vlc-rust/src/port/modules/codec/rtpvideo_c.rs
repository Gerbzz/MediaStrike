//! Pure-Rust port of `videolan/vlc` `modules/codec/rtpvideo.c`.
//!
//! Raw video encoder for RTP (RFC 4175), packing planar I420 (`Y:U:V` 4:2:0)
//! into `r420` 2x2 macropixels (`Y00-Y01-Y10-Y11-U00-V00`).
//!
//! Upstream copyright & license:
//! Copyright (C) 2015 VLC authors and VideoLAN
//! Author: Tristan Matthews <tmatth@videolan.org>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// FourCC for planar YUV 4:2:0 8-bit (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// FourCC for I420 packed for RTP per RFC 4175 (`r420`).
pub const VLC_CODEC_R420: VlcFourcc = VlcFourcc::from_bytes(*b"r420");

/// Horizontal chroma decimation factor for I420.
pub const I420_X_DECIMATION: usize = 2;

/// Vertical chroma decimation factor for I420.
pub const I420_Y_DECIMATION: usize = 2;

/// Packed RFC 4175 4:2:0 pixel group (pgroup) size in bytes:
/// 4 luma samples (`Y00, Y01, Y10, Y11`) + 1 `U` + 1 `V`.
pub const RFC4175_420_PGROUP_BYTES: usize = 6;

/// Module capability string from `vlc_module_begin()`.
pub const MODULE_CAPABILITY: &str = "video encoder";

/// Module priority from `set_capability("video encoder", 50)`.
pub const MODULE_PRIORITY: i32 = 50;

/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "Raw video encoder for RTP";

/// Module shortcut name (`add_shortcut("rtpvideo")`).
pub const MODULE_SHORTCUT: &str = "rtpvideo";

/// Module subcategory (`SUBCAT_INPUT_VCODEC`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_VCODEC";

/// Metadata descriptor matching the upstream `vlc_module_begin()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
}

/// Static module descriptor for `rtpvideo`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    priority: MODULE_PRIORITY,
    subcategory: MODULE_SUBCATEGORY,
    shortcut: MODULE_SHORTCUT,
};

/// Single image plane descriptor (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates a plane with explicit stride (`pitch`) and visible dimensions.
    pub fn new(
        pixels: Vec<u8>,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        if visible_lines > 0 && visible_pitch > 0 {
            let required = (visible_lines - 1)
                .checked_mul(pitch)
                .and_then(|n| n.checked_add(visible_pitch))
                .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".into()))?;
            if pixels.len() < required {
                return Err(VlcError::InvalidArg(format!(
                    "plane buffer too small: len={} < required={required}",
                    pixels.len()
                )));
            }
        }
        Ok(Self {
            pixels,
            pitch,
            visible_lines,
            visible_pitch,
        })
    }

    /// Creates a tightly packed plane (`pitch == visible_pitch`).
    pub fn packed(pixels: Vec<u8>, visible_lines: usize, visible_pitch: usize) -> VlcResult<Self> {
        Self::new(pixels, visible_pitch, visible_lines, visible_pitch)
    }
}

/// Planar YUV picture (`picture_t`) carrying `[Y, U, V]` planes and timestamp.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub planes: [Plane; 3],
    pub date: VlcTick,
}

impl Picture {
    /// Constructs a 3-plane picture with the given presentation timestamp.
    pub fn new(planes: [Plane; 3], date: VlcTick) -> Self {
        Self { planes, date }
    }
}

/// Video format subset (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Elementary stream format subset (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
        }
    }
}

/// Pure-Rust representation of `encoder_t` configured for `rtpvideo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RtpVideoEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub force: bool,
}

impl RtpVideoEncoder {
    /// Opens the RTP raw video encoder (`OpenEncoder`).
    ///
    /// Rejects output codecs other than `VLC_CODEC_R420` unless `force` is
    /// true. On success, forces `fmt_in.codec` and `fmt_in.video.chroma` to
    /// `VLC_CODEC_I420` and `fmt_out.codec` to `VLC_CODEC_R420`.
    pub fn open(mut fmt_in: EsFormat, mut fmt_out: EsFormat, force: bool) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_R420 && !force {
            return Err(VlcError::Generic(format!(
                "unsupported output codec {} (expected {})",
                fmt_out.codec, VLC_CODEC_R420
            )));
        }

        fmt_in.category = EsCategory::Video;
        fmt_in.codec = VLC_CODEC_I420;
        fmt_in.video.chroma = VLC_CODEC_I420;
        fmt_out.category = EsCategory::Video;
        fmt_out.codec = VLC_CODEC_R420;

        Ok(Self {
            fmt_in,
            fmt_out,
            force,
        })
    }

    /// Encodes an optional I420 [`Picture`] into an RFC 4175 `r420` [`VlcFrame`] (`Encode`).
    ///
    /// Returns `Ok(None)` when `pict` is `None`, matching upstream `if( !p_pict ) return NULL;`.
    pub fn encode(&self, pict: Option<&Picture>) -> VlcResult<Option<VlcFrame>> {
        match pict {
            None => Ok(None),
            Some(p) => encode_video(p).map(Some),
        }
    }

    /// Encodes a non-null I420 [`Picture`] into an RFC 4175 `r420` [`VlcFrame`].
    pub fn encode_picture(&self, pict: &Picture) -> VlcResult<VlcFrame> {
        encode_video(pict)
    }
}

/// Standalone entry point matching upstream `OpenEncoder`.
pub fn open_encoder(fmt_in: EsFormat, fmt_out: EsFormat, force: bool) -> VlcResult<RtpVideoEncoder> {
    RtpVideoEncoder::open(fmt_in, fmt_out, force)
}

/// Standalone encoding routine matching upstream `Encode`.
///
/// Packs planar I420 `[Y, U, V]` planes into RFC 4175 `r420` format with
/// 6-byte pixel groups (`Y00, Y01, Y10, Y11, U00, V00`) and propagates
/// `pict.date` to both `pts` and `dts` of the output [`VlcFrame`].
pub fn encode_video(pict: &Picture) -> VlcResult<VlcFrame> {
    let [y_plane, u_plane, v_plane] = &pict.planes;

    if y_plane.visible_lines % I420_Y_DECIMATION != 0
        || y_plane.visible_pitch % I420_X_DECIMATION != 0
    {
        return Err(VlcError::InvalidArg(format!(
            "I420 visible dimensions must be multiples of 2 (got {}x{})",
            y_plane.visible_pitch, y_plane.visible_lines
        )));
    }

    let expected_chroma_lines = y_plane.visible_lines / I420_Y_DECIMATION;
    let expected_chroma_pitch = y_plane.visible_pitch / I420_X_DECIMATION;

    for (name, plane) in [("Y", y_plane), ("U", u_plane), ("V", v_plane)] {
        if plane.visible_pitch > plane.pitch {
            return Err(VlcError::InvalidArg(format!(
                "{name} plane visible_pitch ({}) exceeds pitch ({})",
                plane.visible_pitch, plane.pitch
            )));
        }
    }

    if u_plane.visible_lines < expected_chroma_lines
        || u_plane.visible_pitch < expected_chroma_pitch
        || v_plane.visible_lines < expected_chroma_lines
        || v_plane.visible_pitch < expected_chroma_pitch
    {
        return Err(VlcError::InvalidArg(format!(
            "chroma planes smaller than expected {}x{}",
            expected_chroma_pitch, expected_chroma_lines
        )));
    }

    let y_bytes = y_plane
        .visible_lines
        .checked_mul(y_plane.visible_pitch)
        .ok_or_else(|| VlcError::InvalidArg("Y plane byte count overflow".into()))?;
    let u_bytes = u_plane
        .visible_lines
        .checked_mul(u_plane.visible_pitch)
        .ok_or_else(|| VlcError::InvalidArg("U plane byte count overflow".into()))?;
    let v_bytes = v_plane
        .visible_lines
        .checked_mul(v_plane.visible_pitch)
        .ok_or_else(|| VlcError::InvalidArg("V plane byte count overflow".into()))?;
    let i_length = y_bytes
        .checked_add(u_bytes)
        .and_then(|n| n.checked_add(v_bytes))
        .ok_or_else(|| VlcError::InvalidArg("output buffer length overflow".into()))?;

    let expected_packed_bytes = expected_chroma_lines
        .checked_mul(expected_chroma_pitch)
        .and_then(|n| n.checked_mul(RFC4175_420_PGROUP_BYTES))
        .ok_or_else(|| VlcError::InvalidArg("packed byte length overflow".into()))?;

    // Verify backing plane slices cover all rows that will be read.
    if y_plane.visible_lines > 0 && y_plane.visible_pitch > 0 {
        let y_req = (y_plane.visible_lines - 1)
            .checked_mul(y_plane.pitch)
            .and_then(|n| n.checked_add(y_plane.visible_pitch))
            .ok_or_else(|| VlcError::InvalidArg("Y plane offset overflow".into()))?;
        let u_req = (expected_chroma_lines - 1)
            .checked_mul(u_plane.pitch)
            .and_then(|n| n.checked_add(expected_chroma_pitch))
            .ok_or_else(|| VlcError::InvalidArg("U plane offset overflow".into()))?;
        let v_req = (expected_chroma_lines - 1)
            .checked_mul(v_plane.pitch)
            .and_then(|n| n.checked_add(expected_chroma_pitch))
            .ok_or_else(|| VlcError::InvalidArg("V plane offset overflow".into()))?;

        if y_plane.pixels.len() < y_req
            || u_plane.pixels.len() < u_req
            || v_plane.pixels.len() < v_req
        {
            return Err(VlcError::InvalidArg(
                "one or more I420 plane buffers are shorter than required by stride/visible size"
                    .into(),
            ));
        }
    }

    let mut out = Vec::with_capacity(i_length.max(expected_packed_bytes));

    // Y00-Y01-Y10-Y11-U00-V00 ... luma from adjacent lines.
    for (chroma_lin, y_lin) in (0..y_plane.visible_lines).step_by(I420_Y_DECIMATION).enumerate() {
        let yd1_row = &y_plane.pixels[y_lin * y_plane.pitch..];
        let yd2_row = &y_plane.pixels[(y_lin + 1) * y_plane.pitch..];
        let u_row = &u_plane.pixels[chroma_lin * u_plane.pitch..];
        let v_row = &v_plane.pixels[chroma_lin * v_plane.pitch..];

        for (chroma_col, y_pix) in (0..y_plane.visible_pitch).step_by(I420_X_DECIMATION).enumerate() {
            out.push(yd1_row[y_pix]);
            out.push(yd1_row[y_pix + 1]);
            out.push(yd2_row[y_pix]);
            out.push(yd2_row[y_pix + 1]);
            out.push(u_row[chroma_col]);
            out.push(v_row[chroma_col]);
        }
    }

    let mut frame = VlcFrame::new(out);
    frame.pts = pict.date;
    frame.dts = pict.date;
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_encoder_negotiates_i420_to_r420() {
        let fmt_in = EsFormat::default();
        let mut fmt_out = EsFormat::default();
        fmt_out.codec = VLC_CODEC_I420;

        // Rejected when output codec is not R420 and force is false.
        let err = open_encoder(fmt_in.clone(), fmt_out.clone(), false).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        // Accepted when force is true; codecs are rewritten to I420 -> R420.
        let enc_forced = open_encoder(fmt_in.clone(), fmt_out.clone(), true).unwrap();
        assert_eq!(enc_forced.fmt_in.codec, VLC_CODEC_I420);
        assert_eq!(enc_forced.fmt_in.video.chroma, VLC_CODEC_I420);
        assert_eq!(enc_forced.fmt_out.codec, VLC_CODEC_R420);

        // Accepted normally when output codec is already R420.
        fmt_out.codec = VLC_CODEC_R420;
        let enc = open_encoder(fmt_in, fmt_out, false).unwrap();
        assert_eq!(enc.fmt_out.codec, VLC_CODEC_R420);
    }

    #[test]
    fn encode_none_returns_none() {
        let mut fmt_out = EsFormat::default();
        fmt_out.codec = VLC_CODEC_R420;
        let enc = RtpVideoEncoder::open(EsFormat::default(), fmt_out, false).unwrap();
        assert_eq!(enc.encode(None).unwrap(), None);
    }

    #[test]
    fn encode_4x2_with_stride_padding_packs_rfc4175_order() {
        let mut fmt_out = EsFormat::default();
        fmt_out.codec = VLC_CODEC_R420;
        let enc = RtpVideoEncoder::open(EsFormat::default(), fmt_out, false).unwrap();

        // 4x2 luma with pitch=6 (2 bytes padding per line).
        let y = Plane::new(
            vec![
                10, 11, 12, 13, 0xFF, 0xFF, // line 0
                20, 21, 22, 23, 0xEE, 0xEE, // line 1
            ],
            6,
            2,
            4,
        )
        .unwrap();
        // 2x1 chroma with pitch=4 (2 bytes padding per line).
        let u = Plane::new(vec![100, 101, 0xAA, 0xAA], 4, 1, 2).unwrap();
        let v = Plane::new(vec![200, 201, 0xBB, 0xBB], 4, 1, 2).unwrap();

        let ts: VlcTick = VLC_TICK_0 + 42_000;
        let pict = Picture::new([y, u, v], ts);
        let frame = enc.encode(Some(&pict)).unwrap().unwrap();

        assert_eq!(frame.pts, ts);
        assert_eq!(frame.dts, ts);
        assert_eq!(
            frame.data,
            vec![
                10, 11, 20, 21, 100, 200, // macropixel 0
                12, 13, 22, 23, 101, 201, // macropixel 1
            ]
        );
    }

    #[test]
    fn encode_4x4_packed_packs_multiple_rows() {
        let y = Plane::packed(
            vec![
                1, 2, 3, 4, // row 0
                5, 6, 7, 8, // row 1
                9, 10, 11, 12, // row 2
                13, 14, 15, 16, // row 3
            ],
            4,
            4,
        )
        .unwrap();
        let u = Plane::packed(vec![50, 51, 52, 53], 2, 2).unwrap();
        let v = Plane::packed(vec![80, 81, 82, 83], 2, 2).unwrap();

        let pict = Picture::new([y, u, v], 123_456);
        let frame = encode_video(&pict).unwrap();
        assert_eq!(
            frame.data,
            vec![
                1, 2, 5, 6, 50, 80, // block (0, 0)
                3, 4, 7, 8, 51, 81, // block (1, 0)
                9, 10, 13, 14, 52, 82, // block (0, 1)
                11, 12, 15, 16, 53, 83, // block (1, 1)
            ]
        );
        assert_eq!(frame.pts, 123_456);
        assert_eq!(frame.dts, 123_456);
    }

    #[test]
    fn encode_rejects_odd_visible_dimensions() {
        let y = Plane::packed(vec![0; 9], 3, 3).unwrap();
        let u = Plane::packed(vec![0; 1], 1, 1).unwrap();
        let v = Plane::packed(vec![0; 1], 1, 1).unwrap();
        let pict = Picture::new([y, u, v], VLC_TICK_INVALID);
        let err = encode_video(&pict).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
