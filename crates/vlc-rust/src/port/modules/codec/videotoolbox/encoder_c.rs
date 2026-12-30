//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/encoder.c`
//! (VideoToolbox H.264 video encoder).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VideoLabs (Alexandre Janniaux, Marvin Scholz)
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as distributed in `videolan/vlc`.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Annex-B 4-byte NAL unit start code (`{0x00, 0x00, 0x00, 0x01}`).
pub const ANNEXB_STARTCODE: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// FourCC for H.264 (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for CoreVideo NV12 (`VLC_CODEC_CVPX_NV12`).
pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
/// FourCC for CoreVideo UYVY (`VLC_CODEC_CVPX_UYVY`).
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPY");
/// FourCC for CoreVideo I420 (`VLC_CODEC_CVPX_I420`).
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
/// FourCC for CoreVideo BGRA (`VLC_CODEC_CVPX_BGRA`).
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");
/// FourCC for CoreVideo P010 (`VLC_CODEC_CVPX_P010`).
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVPP");

/// Keyframe / I-frame block flag (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Access unit end block flag (`BLOCK_FLAG_AU_END` / `VLC_FRAME_FLAG_AU_END`).
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

/// Module descriptor metadata matching `vlc_module_begin()` in `encoder.c`.
pub const VT_ENCODER_SECTION: &str = "Encoding";
pub const VT_ENCODER_DESCRIPTION: &str = "VideoToolbox video encoder";
pub const VT_ENCODER_CAPABILITY: &str = "video encoder";
pub const VT_ENCODER_PRIORITY: i32 = 1000;

/// CoreMedia timestamp representation (`CMTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CmTime {
    pub value: i64,
    pub timescale: i32,
    pub valid: bool,
}

impl CmTime {
    /// Creates a valid `CMTime` (`CMTimeMake(value, timescale)`).
    pub const fn new(value: i64, timescale: i32) -> Self {
        Self {
            value,
            timescale,
            valid: timescale > 0,
        }
    }

    /// Returns `kCMTimeInvalid`.
    pub const fn invalid() -> Self {
        Self {
            value: 0,
            timescale: 0,
            valid: false,
        }
    }

    /// Equivalent to `CMTIME_IS_VALID(ts)`.
    pub const fn is_valid(&self) -> bool {
        self.valid && self.timescale > 0
    }

    /// Converts `self` to `new_timescale` using default round-half-away-from-zero
    /// semantics (`CMTimeConvertScale(..., kCMTimeRoundingMethod_Default)`).
    pub fn convert_scale(&self, new_timescale: i32) -> Self {
        if !self.is_valid() || new_timescale <= 0 {
            return Self::invalid();
        }
        if self.timescale == new_timescale {
            return *self;
        }

        let num = (self.value as i128) * (new_timescale as i128);
        let den = self.timescale as i128;
        let half = den / 2;
        let rounded = if num >= 0 {
            (num + half) / den
        } else {
            (num - half) / den
        };

        let clamped = rounded.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        Self::new(clamped, new_timescale)
    }
}

impl Default for CmTime {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Converts a `CMTime` to a `VlcTick` (`vlc_CMTime_to_tick`).
pub fn vlc_cmtime_to_tick(timestamp: CmTime) -> VlcTick {
    let scaled = timestamp.convert_scale(CLOCK_FREQ as i32);
    if !scaled.is_valid() {
        return VLC_TICK_INVALID;
    }
    VLC_TICK_0.saturating_add(scaled.value)
}

/// Video format parameters used by `OpenEncoder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format subset required by the VideoToolbox encoder.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

/// Normalizes the input pixel format codec according to `OpenEncoder`.
///
/// Supports `CVPX_NV12`, `CVPX_BGRA`, `CVPX_UYVY`, `CVPX_P010`, and `CVPX_I420`.
/// Any other codec falls back to `VLC_CODEC_CVPX_I420` (QuickTime prefers I420).
pub const fn normalize_input_codec(codec: VlcFourcc) -> VlcFourcc {
    match codec.0 {
        c if c == VLC_CODEC_CVPX_NV12.0
            || c == VLC_CODEC_CVPX_BGRA.0
            || c == VLC_CODEC_CVPX_UYVY.0
            || c == VLC_CODEC_CVPX_P010.0
            || c == VLC_CODEC_CVPX_I420.0 =>
        {
            codec
        }
        _ => VLC_CODEC_CVPX_I420,
    }
}

/// H.264 SPS/PPS parameter sets extracted from `CMVideoFormatDescription`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct H264ParameterSets {
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
    pub nal_unit_header_length: u8,
}

impl H264ParameterSets {
    /// Validates and constructs parameter sets.
    pub fn new(sps: Vec<u8>, pps: Vec<u8>, nal_unit_header_length: u8) -> VlcResult<Self> {
        if sps.is_empty() || pps.is_empty() {
            return Err(VlcError::InvalidArg("SPS and PPS must be non-empty".into()));
        }
        if sps.len() >= (1 << 16) || pps.len() >= (1 << 16) {
            return Err(VlcError::InvalidArg(
                "SPS and PPS lengths must be < 65536".into(),
            ));
        }
        if !is_valid_nal_length_size(nal_unit_header_length) {
            return Err(VlcError::InvalidArg(format!(
                "invalid NAL unit header length: {nal_unit_header_length}"
            )));
        }
        Ok(Self {
            sps,
            pps,
            nal_unit_header_length,
        })
    }

    /// Serializes Annex-B start-coded SPS + PPS header (`i_extra` bytes).
    pub fn to_annexb_header(&self) -> VlcResult<Vec<u8>> {
        if self.sps.len() >= (1 << 16) || self.pps.len() >= (1 << 16) {
            return Err(VlcError::InvalidArg(
                "SPS and PPS lengths must be < 65536".into(),
            ));
        }
        let extra_len = self.sps.len() + self.pps.len() + ANNEXB_STARTCODE.len() * 2;
        let mut out = Vec::with_capacity(extra_len);
        out.extend_from_slice(&ANNEXB_STARTCODE);
        out.extend_from_slice(&self.sps);
        out.extend_from_slice(&ANNEXB_STARTCODE);
        out.extend_from_slice(&self.pps);
        Ok(out)
    }
}

/// Checks `stdc_has_single_bit(n) && n <= 4` from `hxxx_nal.h`.
#[inline]
pub const fn is_valid_nal_length_size(n: u8) -> bool {
    matches!(n, 1 | 2 | 4)
}

/// Iterator over length-prefixed avcC NAL units (`hxxx_iterator_ctx_t`).
#[derive(Debug, Clone)]
pub struct HxxxNalIterator<'a> {
    data: &'a [u8],
    offset: usize,
    nal_length_size: u8,
}

impl<'a> HxxxNalIterator<'a> {
    /// Initializes an iterator matching `hxxx_iterator_init`.
    pub fn new(data: &'a [u8], nal_length_size: u8) -> Self {
        let valid_len = if is_valid_nal_length_size(nal_length_size) {
            nal_length_size
        } else {
            0
        };
        Self {
            data,
            offset: 0,
            nal_length_size: valid_len,
        }
    }
}

impl<'a> Iterator for HxxxNalIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        let len_size = self.nal_length_size as usize;
        if len_size == 0 || self.data.len().saturating_sub(self.offset) < len_size {
            return None;
        }

        let mut nal_size: usize = 0;
        for _ in 0..len_size {
            nal_size = (nal_size << 8) | (self.data[self.offset] as usize);
            self.offset += 1;
        }

        if nal_size > self.data.len().saturating_sub(self.offset) {
            return None;
        }

        let start = self.offset;
        self.offset += nal_size;
        Some(&self.data[start..self.offset])
    }
}

/// Converts an avcC length-prefixed NAL buffer into Annex-B startcode-prefixed bytes.
pub fn avcc_to_annexb(data: &[u8], nal_length_size: u8) -> Vec<u8> {
    let mut total_size = 0usize;
    for nal in HxxxNalIterator::new(data, nal_length_size) {
        total_size += ANNEXB_STARTCODE.len() + nal.len();
    }

    let mut out = Vec::with_capacity(total_size);
    for nal in HxxxNalIterator::new(data, nal_length_size) {
        out.extend_from_slice(&ANNEXB_STARTCODE);
        out.extend_from_slice(nal);
    }
    out
}

/// Input picture passed to `EncodeCallback` (`picture_t` + `CVPixelBufferRef`).
#[derive(Debug, Clone, PartialEq)]
pub struct VtInputPicture {
    pub date: VlcTick,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub planes: Vec<Vec<u8>>,
}

/// Output sample buffer produced by `VTCompressionSession` (`CMSampleBufferRef`).
#[derive(Debug, Clone, PartialEq)]
pub struct VtSampleBuffer {
    pub pts: CmTime,
    pub dts: CmTime,
    /// Presence of sample attachments (`CMSampleBufferGetSampleAttachmentsArray`).
    /// When `None`, `PushBlockUnlocked` jumps directly to `parse_block` (no header injection)
    /// and treats the frame as IDR by default.
    /// When `Some(not_sync)`, `not_sync == Some(true)` indicates non-IDR (`kCMSampleAttachmentKey_NotSync`).
    pub attachments_not_sync: Option<Option<bool>>,
    /// H.264 parameter sets (`CMVideoFormatDescriptionGetH264ParameterSetAtIndex`).
    pub parameter_sets: Option<H264ParameterSets>,
    /// Contiguous or segmented data chunks (`CMBlockBufferGetDataPointer`).
    pub data_chunks: Vec<Vec<u8>>,
}

/// Abstraction over Apple's `VTCompressionSessionRef` lifecycle and frame submission.
pub trait VtCompressionBackend {
    /// Submits one picture to the compression session (`VTCompressionSessionEncodeFrame`).
    fn encode_frame(
        &mut self,
        pic: &VtInputPicture,
        pts: CmTime,
        duration: CmTime,
    ) -> VlcResult<Vec<VtSampleBuffer>>;

    /// Flushes all pending frames (`VTCompressionSessionCompleteFrames`).
    fn complete_frames(&mut self) -> VlcResult<Vec<VtSampleBuffer>>;

    /// Invalidates and releases the compression session (`VTCompressionSessionInvalidate`).
    fn invalidate(&mut self);
}

/// Internal encoder state mirroring `encoder_sys_t`.
#[derive(Debug)]
pub struct EncoderSys {
    pub last_date: CmTime,
    pub is_draining: bool,
    pub fifo: Mutex<VecDeque<VlcFrame>>,
    pub header: bool,
    pub nal_unit_header_length_out: u8,
    pub session_active: bool,
}

impl Default for EncoderSys {
    fn default() -> Self {
        Self {
            last_date: CmTime::new(0, CLOCK_FREQ as i32),
            is_draining: false,
            fifo: Mutex::new(VecDeque::new()),
            header: false,
            nal_unit_header_length_out: 4,
            session_active: false,
        }
    }
}

/// Processes one `CMSampleBuffer` and queues Annex-B `VlcFrame`s into `sys.fifo`
/// (`PushBlockUnlocked`).
pub fn push_block_unlocked(
    sys: &mut EncoderSys,
    sample: &VtSampleBuffer,
) -> VlcResult<()> {
    let vlc_pts = vlc_cmtime_to_tick(sample.pts);
    let vlc_dts = if sample.dts.is_valid() {
        vlc_cmtime_to_tick(sample.dts)
    } else {
        vlc_pts
    };

    // Frames are considered IDR by default unless kCMSampleAttachmentKey_NotSync is true.
    let mut is_idr = true;
    let mut header_bytes: Option<Vec<u8>> = None;

    if let Some(not_sync_opt) = sample.attachments_not_sync {
        if let Some(not_sync) = not_sync_opt {
            is_idr = !not_sync;
        }

        if is_idr && !sys.header {
            let params = sample.parameter_sets.as_ref().ok_or_else(|| {
                VlcError::Generic("missing H.264 parameter sets for initial IDR frame".into())
            })?;
            if params.sps.len() >= (1 << 16) || params.pps.len() >= (1 << 16) {
                return Err(VlcError::InvalidArg(
                    "SPS/PPS length exceeds 16-bit limit".into(),
                ));
            }
            if !is_valid_nal_length_size(params.nal_unit_header_length) {
                return Err(VlcError::InvalidArg(
                    "invalid NALUnitHeaderLengthOut".into(),
                ));
            }
            sys.nal_unit_header_length_out = params.nal_unit_header_length;
            header_bytes = Some(params.to_annexb_header()?);
            sys.header = true;
        }
    }

    let flags = (if is_idr { BLOCK_FLAG_TYPE_I } else { 0 }) | BLOCK_FLAG_AU_END;
    let mut queue = sys
        .fifo
        .lock()
        .map_err(|_| VlcError::Generic("encoder FIFO mutex poisoned".into()))?;

    for chunk in &sample.data_chunks {
        let mut payload = avcc_to_annexb(chunk, sys.nal_unit_header_length_out);

        if let Some(hdr) = header_bytes.take() {
            let mut combined = Vec::with_capacity(hdr.len() + payload.len());
            combined.extend_from_slice(&hdr);
            combined.extend_from_slice(&payload);
            payload = combined;
        }

        let mut frame = VlcFrame::new(payload);
        frame.pts = vlc_pts;
        frame.dts = vlc_dts;
        frame.flags = flags;
        queue.push_back(frame);
    }

    Ok(())
}

/// Callback invoked for each encoded sample (`EncoderOutputCallback` +
/// `PushEachBlockUnlocked`).
pub fn encoder_output_callback(
    sys: &mut EncoderSys,
    status_ok: bool,
    samples: &[VtSampleBuffer],
) -> VlcResult<()> {
    if !status_ok {
        return Ok(());
    }
    for sample in samples {
        push_block_unlocked(sys, sample)?;
    }
    Ok(())
}

/// VideoToolbox H.264 encoder instance (`encoder_t` + `encoder_sys_t`).
#[derive(Debug)]
pub struct VtVideoEncoder<B: VtCompressionBackend> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: EncoderSys,
    backend: B,
}

impl<B: VtCompressionBackend> VtVideoEncoder<B> {
    /// Opens the VideoToolbox encoder (`OpenEncoder`).
    pub fn open(mut fmt_in: EsFormat, mut fmt_out: EsFormat, backend: B) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_H264 {
            return Err(VlcError::Unsupported(format!(
                "VideoToolbox encoder only supports h264 output, got {}",
                fmt_out.codec
            )));
        }

        fmt_in.codec = normalize_input_codec(fmt_in.codec);
        fmt_out.video = fmt_in.video;
        fmt_out.codec = VLC_CODEC_H264;

        let sys = EncoderSys {
            last_date: CmTime::new(0, CLOCK_FREQ as i32),
            is_draining: false,
            fifo: Mutex::new(VecDeque::new()),
            header: false,
            nal_unit_header_length_out: 4,
            session_active: true,
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            sys,
            backend,
        })
    }

    /// Encodes a picture or drains the encoder when `pic` is `None` (`EncodeCallback`).
    pub fn encode(&mut self, pic: Option<&VtInputPicture>) -> VlcResult<Vec<VlcFrame>> {
        if !self.sys.session_active {
            return Err(VlcError::Generic("compression session is closed".into()));
        }

        self.sys.is_draining |= pic.is_none();

        if let Some(p) = pic {
            let pts = CmTime::new(p.date, CLOCK_FREQ as i32);
            let samples = self.backend.encode_frame(p, pts, CmTime::invalid())?;
            encoder_output_callback(&mut self.sys, true, &samples)?;
        }

        if self.sys.is_draining {
            let drained = self.backend.complete_frames()?;
            encoder_output_callback(&mut self.sys, true, &drained)?;
        }

        let frames = self.dequeue_all()?;

        if let Some(p) = pic {
            self.sys.last_date = CmTime::new(p.date, CLOCK_FREQ as i32);
        }

        Ok(frames)
    }

    /// Dequeues all available encoded frames from `sys.fifo` (`vlc_fifo_DequeueAllUnlocked`).
    pub fn dequeue_all(&self) -> VlcResult<Vec<VlcFrame>> {
        let mut queue = self
            .sys
            .fifo
            .lock()
            .map_err(|_| VlcError::Generic("encoder FIFO mutex poisoned".into()))?;
        Ok(queue.drain(..).collect())
    }

    /// Completes pending frames, invalidates the session, and returns any remaining
    /// queued frames (`CloseEncoder`).
    pub fn close(&mut self) -> VlcResult<Vec<VlcFrame>> {
        if !self.sys.session_active {
            return Ok(Vec::new());
        }

        let drained = self.backend.complete_frames()?;
        encoder_output_callback(&mut self.sys, true, &drained)?;
        let remaining = self.dequeue_all()?;

        self.backend.invalidate();
        self.sys.session_active = false;
        Ok(remaining)
    }

    /// Returns an immutable reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVtBackend {
        pending: Vec<VtSampleBuffer>,
        invalidated: bool,
        delay_frames: bool,
    }

    impl MockVtBackend {
        fn new(delay_frames: bool) -> Self {
            Self {
                pending: Vec::new(),
                invalidated: false,
                delay_frames,
            }
        }
    }

    impl VtCompressionBackend for MockVtBackend {
        fn encode_frame(
            &mut self,
            pic: &VtInputPicture,
            pts: CmTime,
            _duration: CmTime,
        ) -> VlcResult<Vec<VtSampleBuffer>> {
            let is_first = self.pending.is_empty() && !self.delay_frames;
            // Build a single avcC NAL unit (length 4) from payload or dummy IDR/P slice.
            let nal_payload = if pic.planes.is_empty() {
                vec![0x65, 0x88, 0x84, 0x21]
            } else {
                pic.planes[0].clone()
            };
            let len = nal_payload.len() as u32;
            let mut avcc = Vec::with_capacity(4 + nal_payload.len());
            avcc.extend_from_slice(&len.to_be_bytes());
            avcc.extend_from_slice(&nal_payload);

            let sample = VtSampleBuffer {
                pts,
                dts: CmTime::invalid(),
                attachments_not_sync: Some(Some(!is_first && self.delay_frames)),
                parameter_sets: Some(H264ParameterSets::new(
                    vec![0x67, 0x42, 0x00, 0x1e],
                    vec![0x68, 0xce, 0x3c, 0x80],
                    4,
                )?),
                data_chunks: vec![avcc],
            };

            if self.delay_frames {
                self.pending.push(sample);
                Ok(Vec::new())
            } else {
                Ok(vec![sample])
            }
        }

        fn complete_frames(&mut self) -> VlcResult<Vec<VtSampleBuffer>> {
            Ok(std::mem::take(&mut self.pending))
        }

        fn invalidate(&mut self) {
            self.invalidated = true;
        }
    }

    #[test]
    fn cmtime_scale_and_tick_conversion() {
        let t = CmTime::new(3, 2); // 1.5s
        assert_eq!(vlc_cmtime_to_tick(t), VLC_TICK_0 + 1_500_000);

        let inv = CmTime::invalid();
        assert!(!inv.is_valid());
        assert_eq!(vlc_cmtime_to_tick(inv), VLC_TICK_INVALID);

        let neg = CmTime::new(-1, 3);
        let scaled = neg.convert_scale(1_000_000);
        assert_eq!(scaled.value, -333_333);
    }

    #[test]
    fn avcc_to_annexb_parses_multiple_nals() {
        // Two NAL units with 4-byte length prefix
        let mut avcc = Vec::new();
        avcc.extend_from_slice(&3u32.to_be_bytes());
        avcc.extend_from_slice(&[0x06, 0x05, 0x01]);
        avcc.extend_from_slice(&2u32.to_be_bytes());
        avcc.extend_from_slice(&[0x65, 0x88]);

        let annexb = avcc_to_annexb(&avcc, 4);
        assert_eq!(
            annexb,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x06, 0x05, 0x01, // SEI
                0x00, 0x00, 0x00, 0x01, 0x65, 0x88, // IDR
            ]
        );

        // Invalid length size (e.g. 3) yields empty output matching hxxx_iterator_init
        assert!(avcc_to_annexb(&avcc, 3).is_empty());
    }

    #[test]
    fn open_normalizes_input_codec_and_rejects_non_h264() {
        let fmt_in = EsFormat {
            codec: VlcFourcc::from_bytes(*b"I420"),
            video: VideoFormat {
                visible_width: 1920,
                visible_height: 1080,
                frame_rate: 30,
                frame_rate_base: 1,
            },
        };
        let fmt_out_bad = EsFormat {
            codec: VlcFourcc::from_bytes(*b"hevc"),
            video: VideoFormat::default(),
        };
        assert!(VtVideoEncoder::open(fmt_in, fmt_out_bad, MockVtBackend::new(false)).is_err());

        let fmt_out_ok = EsFormat {
            codec: VLC_CODEC_H264,
            video: VideoFormat::default(),
        };
        let enc = VtVideoEncoder::open(fmt_in, fmt_out_ok, MockVtBackend::new(false)).unwrap();
        assert_eq!(enc.fmt_in.codec, VLC_CODEC_CVPX_I420);
        assert_eq!(enc.fmt_out.codec, VLC_CODEC_H264);
        assert_eq!(enc.fmt_out.video.visible_width, 1920);
        assert_eq!(enc.fmt_out.video.frame_rate, 30);
    }

    #[test]
    fn encode_injects_sps_pps_once_and_drains_on_none_and_close() {
        let fmt_in = EsFormat {
            codec: VLC_CODEC_CVPX_NV12,
            video: VideoFormat {
                visible_width: 1280,
                visible_height: 720,
                frame_rate: 60,
                frame_rate_base: 1,
            },
        };
        let fmt_out = EsFormat {
            codec: VLC_CODEC_H264,
            video: VideoFormat::default(),
        };

        let mut enc = VtVideoEncoder::open(fmt_in, fmt_out, MockVtBackend::new(false)).unwrap();
        let pic1 = VtInputPicture {
            date: 10_000,
            codec: VLC_CODEC_CVPX_NV12,
            width: 1280,
            height: 720,
            planes: vec![vec![0x65, 0x11, 0x22]],
        };
        let frames1 = enc.encode(Some(&pic1)).unwrap();
        assert_eq!(frames1.len(), 1);
        assert_eq!(frames1[0].pts, VLC_TICK_0 + 10_000);
        assert_eq!(frames1[0].dts, VLC_TICK_0 + 10_000);
        assert_eq!(frames1[0].flags, BLOCK_FLAG_TYPE_I | BLOCK_FLAG_AU_END);
        // Should start with SPS, then PPS, then IDR NAL
        assert_eq!(
            frames1[0].data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e, // SPS
                0x00, 0x00, 0x00, 0x01, 0x68, 0xce, 0x3c, 0x80, // PPS
                0x00, 0x00, 0x00, 0x01, 0x65, 0x11, 0x22, // IDR
            ]
        );
        assert!(enc.sys.header);

        // Second IDR frame should NOT re-inject SPS/PPS
        let pic2 = VtInputPicture {
            date: 26_667,
            codec: VLC_CODEC_CVPX_NV12,
            width: 1280,
            height: 720,
            planes: vec![vec![0x41, 0x9a]],
        };
        let frames2 = enc.encode(Some(&pic2)).unwrap();
        assert_eq!(frames2.len(), 1);
        assert_eq!(frames2[0].data, vec![0x00, 0x00, 0x00, 0x01, 0x41, 0x9a]);

        // Delayed backend drains on None and invalidates on close
        let mut delayed_enc =
            VtVideoEncoder::open(fmt_in, fmt_out, MockVtBackend::new(true)).unwrap();
        assert!(delayed_enc.encode(Some(&pic1)).unwrap().is_empty());
        let drained = delayed_enc.encode(None).unwrap();
        assert_eq!(drained.len(), 1);
        assert!(delayed_enc.sys.is_draining);
        assert!(delayed_enc.close().unwrap().is_empty());
        assert!(delayed_enc.backend().invalidated);
        assert!(!delayed_enc.sys.session_active);
    }
}
