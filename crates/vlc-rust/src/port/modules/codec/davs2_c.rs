//! Pure-Rust port of `videolan/vlc` `modules/codec/davs2.c` (AVS2-P2 video decoder using libdavs2).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/davs2.c`
//! - Copyright © 2021 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later);
//!   upstream linking against `libdavs2` is subject to GPL-2.0-or-later.

use crate::prelude::*;

/// FourCC for Chinese AVS2 video (`VLC_CODEC_CAVS2`).
pub const VLC_CODEC_CAVS2: VlcFourcc = VlcFourcc::from_bytes(*b"AVS2");

/// FourCC for planar 8-bit 4:2:0 YUV (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// FourCC for planar 8-bit 4:2:2 YUV (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// FourCC for planar 10-bit little-endian 4:2:0 YUV (`VLC_CODEC_I420_10L`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");

/// FourCC for planar 10-bit big-endian 4:2:0 YUV (`VLC_CODEC_I420_10B`).
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");

/// FourCC for planar 10-bit little-endian 4:2:2 YUV (`VLC_CODEC_I422_10L`).
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");

/// FourCC for planar 10-bit big-endian 4:2:2 YUV (`VLC_CODEC_I422_10B`).
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");

/// Frame/block corruption flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Maximum worker threads passed to `davs2_param_t::threads` in `Open()`.
pub const DAVS2_MAX_THREADS: usize = 8;

/// Module capability priority for `"video decoder"`.
pub const DAVS2_MODULE_SCORE: i32 = 200;

/// Module subcategory (`SUBCAT_INPUT_VCODEC`).
pub const SUBCAT_INPUT_VCODEC: &str = "video codec";

/// Standard AVS2 frame-rate lookup table (`frame_rates[]` in `UpdateFormat`).
///
/// Indexed by `frame_rate_id - 1` when `1 <= frame_rate_id <= 8`.
pub const FRAME_RATES: [(u16, u16); 8] = [
    (24000, 1001),
    (24, 1),
    (25, 1),
    (30000, 1001),
    (30, 1),
    (50, 1),
    (60000, 1001),
    (60, 1),
];

/// Static VLC module metadata matching `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
}

/// Module descriptor for `davs2`.
pub const DAVS2_MODULE: VlcModuleDescriptor = VlcModuleDescriptor {
    shortname: "davs2",
    description: "AVS2 decoder (using davs2)",
    capability: "video decoder",
    score: DAVS2_MODULE_SCORE,
    subcategory: SUBCAT_INPUT_VCODEC,
};

/// Status codes returned by `libdavs2` decoder calls (`davs2_ret_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Davs2Ret {
    Error = -1,
    Default = 0,
    GotFrame = 1,
    GotHeader = 2,
    End = 3,
}

/// Decoder status returned by `Decode()` (`VLCDEC_SUCCESS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecStatus {
    Success,
}

/// Opening parameters (`davs2_param_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Davs2Param {
    pub threads: usize,
}

impl Default for Davs2Param {
    fn default() -> Self {
        Self {
            threads: default_thread_count(),
        }
    }
}

/// Sequence header information (`davs2_seq_info_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Davs2SeqInfo {
    pub width: u32,
    pub height: u32,
    pub chroma_format: u32,
    pub output_bit_depth: u32,
    pub frame_rate_id: u32,
    pub frame_rate: f32,
}

/// Decoded picture output from `davs2` (`davs2_picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Davs2Picture {
    pub planes: [Vec<u8>; 3],
    pub lines: [usize; 3],
    pub strides: [usize; 3],
    pub bit_depth: u32,
    pub pts: VlcTick,
    pub dts: VlcTick,
}

impl Default for Davs2Picture {
    fn default() -> Self {
        Self {
            planes: [Vec::new(), Vec::new(), Vec::new()],
            lines: [0; 3],
            strides: [0; 3],
            bit_depth: 8,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
        }
    }
}

/// Compressed input packet passed to `davs2_decoder_send_packet` (`davs2_packet_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Davs2Packet<'a> {
    pub data: &'a [u8],
    pub len: i32,
    pub pts: VlcTick,
    pub dts: VlcTick,
}

/// VLC elementary-stream video format (`video_format_t` subset used by `davs2.c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

/// Single video plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

/// Decoded VLC output picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPicture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl VlcPicture {
    /// Allocates a picture matching `format` (`decoder_NewPicture`).
    pub fn from_format(format: &VideoFormat) -> Option<Self> {
        let (pixel_pitch, sub_h) = match format.chroma {
            c if c == VLC_CODEC_I420 => (1usize, 2usize),
            c if c == VLC_CODEC_I422 => (1usize, 1usize),
            c if c == VLC_CODEC_I420_10L || c == VLC_CODEC_I420_10B => (2usize, 2usize),
            c if c == VLC_CODEC_I422_10L || c == VLC_CODEC_I422_10B => (2usize, 1usize),
            _ => return None,
        };

        if format.width == 0 || format.height == 0 {
            return None;
        }

        let w = format.width as usize;
        let h = format.height as usize;
        let cw = w.div_ceil(2);
        let ch = if sub_h == 2 { h.div_ceil(2) } else { h };

        let dims = [(w, h), (cw, ch), (cw, ch)];
        let mut planes = Vec::with_capacity(3);
        for &(pw, ph) in &dims {
            let visible_pitch = pw.checked_mul(pixel_pitch)?;
            let size = visible_pitch.checked_mul(ph)?;
            planes.push(Plane {
                pixels: vec![0u8; size],
                lines: ph,
                pitch: visible_pitch,
                pixel_pitch,
                visible_lines: ph,
                visible_pitch,
            });
        }

        Some(Self {
            format: format.clone(),
            planes,
            date: VLC_TICK_INVALID,
        })
    }
}

/// Diagnostic log severity emitted via `msg_Err` / `msg_Warn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Warn,
    Err,
}

/// Recorded decoder diagnostic message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderMessage {
    pub level: LogLevel,
    pub text: String,
}

/// Pure-Rust backend trait abstracting the `libdavs2` decoder instance (`void *hd`).
pub trait Davs2Backend {
    /// Submits an elementary AVS2 packet (`davs2_decoder_send_packet`).
    fn send_packet(&mut self, packet: &Davs2Packet<'_>) -> Davs2Ret;

    /// Receives the next header, picture, or status (`davs2_decoder_recv_frame`).
    fn recv_frame(&mut self) -> (Davs2Ret, Option<Davs2SeqInfo>, Option<Davs2Picture>);

    /// Flushes/drains one step from the decoder (`davs2_decoder_flush`).
    fn flush(&mut self) -> (Davs2Ret, Option<Davs2SeqInfo>, Option<Davs2Picture>);

    /// Releases a picture returned by `recv_frame` or `flush` (`davs2_decoder_frame_unref`).
    fn frame_unref(&mut self, _frame: Davs2Picture) {}
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum DequeueMode {
    RecvFrame,
    Flush,
}

/// Pure-Rust AVS2-P2 (`davs2`) video decoder state matching `modules/codec/davs2.c`.
pub struct Davs2Decoder<B: Davs2Backend> {
    backend: B,
    threads: usize,
    fmt_in_codec: VlcFourcc,
    fmt_out: VideoFormat,
    output_queue: Vec<VlcPicture>,
    messages: Vec<DecoderMessage>,
}

/// Computes `min(vlc_GetCPUCount(), DAVS2_MAX_THREADS)` clamped to at least `1`.
pub fn default_thread_count() -> usize {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    cpus.clamp(1, DAVS2_MAX_THREADS)
}

/// Copies visible pixel rows from `src_pixels` (described by `src`) into `dst` (`plane_CopyPixels`).
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane, src_pixels: &[u8]) {
    let lines = dst.visible_lines.min(src.visible_lines).min(dst.lines).min(src.lines);
    let row_bytes = dst
        .visible_pitch
        .min(src.visible_pitch)
        .min(dst.pitch)
        .min(src.pitch);

    if lines == 0 || row_bytes == 0 {
        return;
    }

    for y in 0..lines {
        let Some(src_start) = y.checked_mul(src.pitch) else {
            break;
        };
        let Some(dst_start) = y.checked_mul(dst.pitch) else {
            break;
        };
        let Some(src_end) = src_start.checked_add(row_bytes) else {
            break;
        };
        let Some(dst_end) = dst_start.checked_add(row_bytes) else {
            break;
        };
        if src_end > src_pixels.len() || dst_end > dst.pixels.len() {
            break;
        }
        dst.pixels[dst_start..dst_end].copy_from_slice(&src_pixels[src_start..src_end]);
    }
}

/// Maps `libdavs2` `(output_bit_depth, chroma_format)` to a VLC chroma FourCC.
///
/// Mirrors the `switch (info->output_bit_depth)` / `switch (info->chroma_format)`
/// logic in `UpdateFormat`.
pub fn resolve_chroma_fourcc(
    output_bit_depth: u32,
    chroma_format: u32,
) -> Result<VlcFourcc, String> {
    match output_bit_depth {
        8 => match chroma_format {
            1 => Ok(VLC_CODEC_I420),
            2 => Ok(VLC_CODEC_I422),
            other => Err(format!("unsupported chromatic sampling: {other}")),
        },
        10 => match chroma_format {
            #[cfg(target_endian = "big")]
            1 => Ok(VLC_CODEC_I420_10B),
            #[cfg(target_endian = "big")]
            2 => Ok(VLC_CODEC_I422_10B),
            #[cfg(not(target_endian = "big"))]
            1 => Ok(VLC_CODEC_I420_10L),
            #[cfg(not(target_endian = "big"))]
            2 => Ok(VLC_CODEC_I422_10L),
            other => Err(format!("unsupported chromatic sampling: {other}")),
        },
        other => Err(format!("unsupported bit depth: {other}")),
    }
}

impl<B: Davs2Backend> Davs2Decoder<B> {
    /// Opens the `davs2` decoder (`Open()`), validating `fmt_in_codec == VLC_CODEC_CAVS2`
    /// and clamping `threads <= 8`.
    pub fn open<F>(fmt_in_codec: VlcFourcc, factory: F) -> VlcResult<Self>
    where
        F: FnOnce(Davs2Param) -> Option<B>,
    {
        if fmt_in_codec != VLC_CODEC_CAVS2 {
            return Err(VlcError::Generic(format!(
                "unsupported input codec {fmt_in_codec}; expected {VLC_CODEC_CAVS2}"
            )));
        }

        let params = Davs2Param {
            threads: default_thread_count(),
        };

        let Some(backend) = factory(params) else {
            return Err(VlcError::Generic("decoder opening error".to_string()));
        };

        Ok(Self {
            backend,
            threads: params.threads,
            fmt_in_codec,
            fmt_out: VideoFormat::default(),
            output_queue: Vec::new(),
            messages: Vec::new(),
        })
    }

    /// Returns the clamped thread count configured at `Open()`.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Returns the input codec FourCC (`VLC_CODEC_CAVS2`).
    pub fn input_codec(&self) -> VlcFourcc {
        self.fmt_in_codec
    }

    /// Returns the current negotiated output `VideoFormat`.
    pub fn output_format(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// Drains all decoded output pictures queued so far (`decoder_QueueVideo`).
    pub fn take_pictures(&mut self) -> Vec<VlcPicture> {
        std::mem::take(&mut self.output_queue)
    }

    /// Returns recorded `msg_Err` / `msg_Warn` diagnostics.
    pub fn messages(&self) -> &[DecoderMessage] {
        &self.messages
    }

    /// Updates `fmt_out` from sequence header metadata (`UpdateFormat`).
    pub fn update_format(&mut self, info: &Davs2SeqInfo) -> VlcResult<()> {
        let chroma = match resolve_chroma_fourcc(info.output_bit_depth, info.chroma_format) {
            Ok(c) => c,
            Err(err) => {
                self.push_msg(LogLevel::Err, err);
                VlcFourcc(0)
            }
        };

        self.fmt_out = VideoFormat {
            codec: chroma,
            chroma,
            width: info.width,
            height: info.height,
            visible_width: info.width,
            visible_height: info.height,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
        };

        if info.frame_rate_id == 0 {
            return Err(VlcError::InvalidArg(
                "davs2 sequence info frame_rate_id must be non-zero".to_string(),
            ));
        }

        let idx = info.frame_rate_id as usize;
        if idx <= FRAME_RATES.len() {
            let (num, den) = FRAME_RATES[idx - 1];
            self.fmt_out.frame_rate = VlcRational::new(u32::from(num), u32::from(den));
        } else {
            self.push_msg(
                LogLevel::Warn,
                format!(
                    "unknown frame rate {} (ID: {})",
                    info.frame_rate, info.frame_rate_id
                ),
            );
            let scaled = (info.frame_rate * ((1u32 << 16) as f32)).round();
            let num = if scaled.is_finite() && scaled >= 0.0 {
                if scaled >= u32::MAX as f32 {
                    u32::MAX
                } else {
                    scaled as u32
                }
            } else {
                0
            };
            self.fmt_out.frame_rate = VlcRational::new(num, 1 << 16);
        }

        Ok(())
    }

    /// Copies a `Davs2Picture` into a newly allocated `VlcPicture` and queues it (`SendPicture`).
    pub fn send_picture(&mut self, frame: &Davs2Picture) {
        let Some(mut pic) = VlcPicture::from_format(&self.fmt_out) else {
            return;
        };

        let pixel_pitch = (frame.bit_depth as usize).saturating_add(7) / 8;
        for (i, dst_plane) in pic.planes.iter_mut().enumerate() {
            if i >= frame.planes.len() {
                break;
            }
            let src_plane_meta = Plane {
                pixels: Vec::new(),
                lines: frame.lines[i],
                pitch: frame.strides[i],
                pixel_pitch,
                visible_lines: frame.lines[i],
                visible_pitch: frame.strides[i],
            };
            plane_copy_pixels(dst_plane, &src_plane_meta, &frame.planes[i]);
        }

        pic.date = frame.pts;
        self.output_queue.push(pic);
    }

    /// Flushes the decoder, discarding buffered frames (`Flush`).
    pub fn flush(&mut self) {
        loop {
            let (ret, _info, frame) = self.backend.flush();
            if let Some(f) = frame {
                self.backend.frame_unref(f);
            }
            if ret == Davs2Ret::Error || ret == Davs2Ret::End {
                break;
            }
        }
    }

    /// Decodes a compressed packet, or drains all buffered frames when `block` is `None` (`Decode`).
    pub fn decode(&mut self, block: Option<VlcFrame>) -> VlcResult<VlcDecStatus> {
        let Some(frame) = block else {
            // Drain
            loop {
                let ret = self.dequeue(DequeueMode::Flush)?;
                if ret == Davs2Ret::Error || ret == Davs2Ret::End {
                    break;
                }
            }
            return Ok(VlcDecStatus::Success);
        };

        if (frame.flags & BLOCK_FLAG_CORRUPTED) == 0 {
            if frame.data.len() > i32::MAX as usize {
                return Err(VlcError::InvalidArg(
                    "input frame exceeds i32::MAX bytes".to_string(),
                ));
            }
            let packet = Davs2Packet {
                data: &frame.data,
                len: frame.data.len() as i32,
                pts: frame.pts,
                dts: frame.dts,
            };
            if self.backend.send_packet(&packet) == Davs2Ret::Error {
                self.push_msg(LogLevel::Err, "decoding error".to_string());
            }
        }

        drop(frame);

        self.dequeue(DequeueMode::RecvFrame)?;
        Ok(VlcDecStatus::Success)
    }

    /// Closes the decoder and returns the underlying backend (`Close`).
    pub fn close(self) -> B {
        self.backend
    }

    fn dequeue(&mut self, mode: DequeueMode) -> VlcResult<Davs2Ret> {
        let (ret, info, frame) = match mode {
            DequeueMode::RecvFrame => self.backend.recv_frame(),
            DequeueMode::Flush => self.backend.flush(),
        };

        let mut err: Option<VlcError> = None;

        match ret {
            Davs2Ret::Error => {
                self.push_msg(LogLevel::Err, "decoding error".to_string());
            }
            Davs2Ret::Default | Davs2Ret::End => {}
            Davs2Ret::GotHeader => {
                if let Some(seq_info) = info {
                    if let Err(e) = self.update_format(&seq_info) {
                        err = Some(e);
                    }
                }
            }
            Davs2Ret::GotFrame => {
                if self.decoder_update_video_format_ok() {
                    if let Some(ref f) = frame {
                        self.send_picture(f);
                    }
                }
            }
        }

        if let Some(f) = frame {
            self.backend.frame_unref(f);
        }

        match err {
            Some(e) => Err(e),
            None => Ok(ret),
        }
    }

    fn decoder_update_video_format_ok(&self) -> bool {
        self.fmt_out.chroma != VlcFourcc(0) && self.fmt_out.width > 0 && self.fmt_out.height > 0
    }

    fn push_msg(&mut self, level: LogLevel, text: String) {
        self.messages.push(DecoderMessage { level, text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct MockDavs2Backend {
        sent_packets: Vec<(Vec<u8>, VlcTick, VlcTick)>,
        recv_responses: VecDeque<(Davs2Ret, Option<Davs2SeqInfo>, Option<Davs2Picture>)>,
        flush_responses: VecDeque<(Davs2Ret, Option<Davs2SeqInfo>, Option<Davs2Picture>)>,
        unref_count: usize,
        fail_send: bool,
    }

    impl Davs2Backend for MockDavs2Backend {
        fn send_packet(&mut self, packet: &Davs2Packet<'_>) -> Davs2Ret {
            self.sent_packets
                .push((packet.data.to_vec(), packet.pts, packet.dts));
            if self.fail_send {
                Davs2Ret::Error
            } else {
                Davs2Ret::Default
            }
        }

        fn recv_frame(&mut self) -> (Davs2Ret, Option<Davs2SeqInfo>, Option<Davs2Picture>) {
            self.recv_responses
                .pop_front()
                .unwrap_or((Davs2Ret::Default, None, None))
        }

        fn flush(&mut self) -> (Davs2Ret, Option<Davs2SeqInfo>, Option<Davs2Picture>) {
            self.flush_responses
                .pop_front()
                .unwrap_or((Davs2Ret::End, None, None))
        }

        fn frame_unref(&mut self, _frame: Davs2Picture) {
            self.unref_count += 1;
        }
    }

    #[test]
    fn test_open_rejects_wrong_codec_and_clamps_threads() {
        let wrong = VlcFourcc::from_bytes(*b"h264");
        let err = Davs2Decoder::open(wrong, |_| Some(MockDavs2Backend::default()));
        assert!(matches!(err, Err(VlcError::Generic(_))));

        let open_fail = Davs2Decoder::<MockDavs2Backend>::open(VLC_CODEC_CAVS2, |_| None);
        assert!(matches!(open_fail, Err(VlcError::Generic(_))));

        let dec = Davs2Decoder::open(VLC_CODEC_CAVS2, |p| {
            assert!(p.threads >= 1 && p.threads <= DAVS2_MAX_THREADS);
            Some(MockDavs2Backend::default())
        })
        .expect("AVS2 open should succeed");
        assert_eq!(dec.input_codec(), VLC_CODEC_CAVS2);
        assert!(dec.threads() >= 1 && dec.threads() <= DAVS2_MAX_THREADS);
        assert_eq!(DAVS2_MODULE.capability, "video decoder");
        assert_eq!(DAVS2_MODULE.score, 200);
    }

    #[test]
    fn test_update_format_chromas_and_frame_rates() {
        let mut dec = Davs2Decoder::open(VLC_CODEC_CAVS2, |_| Some(MockDavs2Backend::default()))
            .expect("open");

        let seq_8_420 = Davs2SeqInfo {
            width: 1920,
            height: 1080,
            chroma_format: 1,
            output_bit_depth: 8,
            frame_rate_id: 1,
            frame_rate: 23.976,
        };
        dec.update_format(&seq_8_420).expect("valid header");
        assert_eq!(dec.output_format().chroma, VLC_CODEC_I420);
        assert_eq!(dec.output_format().frame_rate, VlcRational::new(24000, 1001));
        assert_eq!(dec.output_format().sar, VlcRational::new(1, 1));

        let seq_10_422 = Davs2SeqInfo {
            width: 3840,
            height: 2160,
            chroma_format: 2,
            output_bit_depth: 10,
            frame_rate_id: 9,
            frame_rate: 47.952,
        };
        dec.update_format(&seq_10_422).expect("fallback fps");
        #[cfg(target_endian = "big")]
        assert_eq!(dec.output_format().chroma, VLC_CODEC_I422_10B);
        #[cfg(not(target_endian = "big"))]
        assert_eq!(dec.output_format().chroma, VLC_CODEC_I422_10L);
        assert_eq!(dec.output_format().frame_rate.den, 1 << 16);
        assert_eq!(
            dec.output_format().frame_rate.num,
            (47.952_f32 * 65536.0_f32).round() as u32
        );
        assert!(dec.messages().iter().any(|m| m.level == LogLevel::Warn));

        let invalid_fps_id = Davs2SeqInfo {
            frame_rate_id: 0,
            ..seq_8_420
        };
        assert!(matches!(
            dec.update_format(&invalid_fps_id),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_decode_plane_copy_corrupted_skip_and_drain() {
        let mut backend = MockDavs2Backend::default();
        let seq = Davs2SeqInfo {
            width: 4,
            height: 2,
            chroma_format: 1,
            output_bit_depth: 8,
            frame_rate_id: 3, // 25/1
            frame_rate: 25.0,
        };
        // Stride = 8 (> width 4) on Y plane to exercise stride-aware plane copy.
        let pic1 = Davs2Picture {
            planes: [
                vec![
                    10, 11, 12, 13, 99, 99, 99, 99, // row 0 + padding
                    20, 21, 22, 23, 88, 88, 88, 88, // row 1 + padding
                ],
                vec![128, 129],
                vec![130, 131],
            ],
            lines: [2, 1, 1],
            strides: [8, 2, 2],
            bit_depth: 8,
            pts: vlc_tick_from_ms(40),
            dts: vlc_tick_from_ms(0),
        };
        let pic2 = Davs2Picture {
            planes: [vec![30, 31, 32, 33, 40, 41, 42, 43], vec![64, 65], vec![66, 67]],
            lines: [2, 1, 1],
            strides: [4, 2, 2],
            bit_depth: 8,
            pts: vlc_tick_from_ms(80),
            dts: vlc_tick_from_ms(40),
        };

        backend
            .recv_responses
            .push_back((Davs2Ret::GotHeader, Some(seq), None));
        backend
            .recv_responses
            .push_back((Davs2Ret::GotFrame, None, Some(pic1)));
        backend
            .flush_responses
            .push_back((Davs2Ret::GotFrame, None, Some(pic2)));
        backend
            .flush_responses
            .push_back((Davs2Ret::End, None, None));

        let mut dec = Davs2Decoder::open(VLC_CODEC_CAVS2, |_| Some(backend)).expect("open");

        let mut pkt1 = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xB0]);
        pkt1.pts = vlc_tick_from_ms(40);
        assert_eq!(dec.decode(Some(pkt1)).unwrap(), VlcDecStatus::Success);

        // Corrupted packet must not be submitted to send_packet, but still drives recv_frame.
        let mut corrupt = VlcFrame::new(vec![0xFF; 4]);
        corrupt.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode(Some(corrupt)).unwrap(), VlcDecStatus::Success);

        // Drain via None.
        assert_eq!(dec.decode(None).unwrap(), VlcDecStatus::Success);

        let outs = dec.take_pictures();
        assert_eq!(outs.len(), 2);
        assert_eq!(outs[0].date, vlc_tick_from_ms(40));
        assert_eq!(outs[0].planes[0].pixels, vec![10, 11, 12, 13, 20, 21, 22, 23]);
        assert_eq!(outs[0].planes[1].pixels, vec![128, 129]);
        assert_eq!(outs[1].date, vlc_tick_from_ms(80));
        assert_eq!(outs[1].planes[0].pixels, vec![30, 31, 32, 33, 40, 41, 42, 43]);

        let closed_backend = dec.close();
        assert_eq!(closed_backend.sent_packets.len(), 1);
        assert_eq!(closed_backend.unref_count, 2);
    }

    #[test]
    fn test_flush_discards_buffered_frames() {
        let mut backend = MockDavs2Backend::default();
        backend
            .flush_responses
            .push_back((Davs2Ret::GotFrame, None, Some(Davs2Picture::default())));
        backend
            .flush_responses
            .push_back((Davs2Ret::End, None, None));

        let mut dec = Davs2Decoder::open(VLC_CODEC_CAVS2, |_| Some(backend)).expect("open");
        dec.flush();
        assert!(dec.take_pictures().is_empty());
        let closed_backend = dec.close();
        assert_eq!(closed_backend.unref_count, 1);
    }
}
