//! Pure-Rust port of `videolan/vlc` `modules/codec/hxxx_helper_testdec.c`.
//!
//! Test decoder module exercising the `hxxx_helper` API for H.264 (`h264`) and
//! HEVC (`hevc`) elementary streams, including `avcC` / `hvcC` / Annex-B
//! extradata parsing, NAL framing conversion, and propagation of colorimetry,
//! visible picture dimensions, and sample aspect ratio updates to the video
//! output format.
//!
//! Upstream copyright & license:
//! Copyright © 2020 VideoLAN, VLC authors and libbluray AUTHORS.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use crate::prelude::{EsCategory, VlcError, VlcFourcc, VlcFrame, VlcResult};

/// H.264 FourCC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

/// HEVC / H.265 FourCC (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// Video decoder module subcategory (`SUBCAT_INPUT_VCODEC`).
pub const SUBCAT_INPUT_VCODEC: i32 = 303;

/// Module capability string (`"video decoder"`).
pub const MODULE_CAPABILITY: &str = "video decoder";

/// Module capability score (`0` so it is only selected explicitly).
pub const MODULE_SCORE: i32 = 0;

/// Module human-readable description (`N_("hxxx test decoder")`).
pub const MODULE_DESCRIPTION: &str = "hxxx test decoder";

/// Module shortcut (`"hxxxhelper"`).
pub const MODULE_SHORTCUT: &str = "hxxxhelper";

/// Boolean configuration option enabling 4-byte xvcC output framing.
pub const CFG_XVCC_OPTION: &str = "hxxx-helper-testdec-xvcC";

/// Default value for [`CFG_XVCC_OPTION`].
pub const CFG_XVCC_DEFAULT: bool = false;

/// Maximum number of stored H.264 SPS / PPS / SPS-ext entries.
pub const H264_MAX_NUM_SPS: usize = 32;
pub const H264_MAX_NUM_PPS: usize = 256;

/// Maximum number of stored HEVC VPS / SPS / PPS / SEI entries.
pub const HEVC_MAX_NUM_VPS: usize = 16;
pub const HEVC_MAX_NUM_SPS: usize = 16;
pub const HEVC_MAX_NUM_PPS: usize = 64;
pub const HXXX_HELPER_SEI_COUNT: usize = 16;

const ANNEXB_STARTCODE_4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];
const ANNEXB_STARTCODE_3: [u8; 3] = [0x00, 0x00, 0x01];
const HEVC_MIN_HVCC_SIZE: usize = 23;
const H264_MIN_AVCC_SIZE: usize = 7;

/// Decoder `pf_decode` status codes (`VLCDEC_*` in `vlc_codec.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeStatus {
    /// Frame processed (or drained); decoding may continue (`VLCDEC_SUCCESS`).
    Success,
    /// Critical decoder failure; decoding must stop (`VLCDEC_ECRITICAL`).
    Critical,
    /// Request decoder module reload (`VLCDEC_RELOAD`).
    Reload,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video quantization range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video colorimetry tuple returned by `hxxx_helper_get_colorimetry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

/// Picture dimensions returned by `hxxx_helper_get_current_picture_size`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PictureSize {
    pub offx: u32,
    pub offy: u32,
    pub width: u32,
    pub height: u32,
    pub vis_width: u32,
    pub vis_height: u32,
}

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub has_palette: bool,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Creates a new video elementary stream format for `codec`.
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Callback interface corresponding to `decoder_UpdateVideoOutput(dec, NULL)`.
pub trait VideoOutputUpdater {
    /// Notifies the video output pipeline of a new `fmt_out` video format.
    fn update_video_output(&mut self, fmt_out: &EsFormat) -> VlcResult<()>;
}

/// Default no-op video output updater used in standalone/test runs.
#[derive(Debug, Default)]
pub struct NoopVideoOutputUpdater {
    pub update_count: usize,
    pub last_video_format: Option<VideoFormat>,
}

impl VideoOutputUpdater for NoopVideoOutputUpdater {
    fn update_video_output(&mut self, fmt_out: &EsFormat) -> VlcResult<()> {
        self.update_count += 1;
        self.last_video_format = Some(fmt_out.video.clone());
        Ok(())
    }
}

/// Parsed SPS properties exposed by [`HxxxHelper`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxxxSpsParams {
    pub colorimetry: Option<VideoColorimetry>,
    pub picture_size: Option<PictureSize>,
    pub sar: Option<(u32, u32)>,
}

/// Minimal self-contained `hxxx_helper` state mirroring `modules/codec/hxxx_helper.c`.
#[derive(Debug, Clone)]
pub struct HxxxHelper {
    codec: VlcFourcc,
    input_nal_length_size: u8,
    output_nal_length_size: u8,
    config_version_prev: u8,
    config_version: u8,
    sps_nals: Vec<Vec<u8>>,
    pps_nals: Vec<Vec<u8>>,
    vps_nals: Vec<Vec<u8>>,
    sei_nals: Vec<Vec<u8>>,
    active_params: HxxxSpsParams,
}

impl HxxxHelper {
    /// Initializes an `HxxxHelper` (`hxxx_helper_init`).
    pub fn init(
        codec: VlcFourcc,
        input_length_size: u8,
        mut output_length_size: u8,
    ) -> VlcResult<Self> {
        if codec != VLC_CODEC_H264 && codec != VLC_CODEC_HEVC {
            return Err(VlcError::Unsupported(format!("unsupported codec {codec}")));
        }
        // Prefix length conversion between two non-zero xvcC sizes is not supported.
        if input_length_size != 0 && output_length_size != 0 {
            output_length_size = input_length_size;
        }
        Ok(Self {
            codec,
            input_nal_length_size: input_length_size,
            output_nal_length_size: output_length_size,
            config_version_prev: 0,
            config_version: 0,
            sps_nals: Vec::new(),
            pps_nals: Vec::new(),
            vps_nals: Vec::new(),
            sei_nals: Vec::new(),
            active_params: HxxxSpsParams::default(),
        })
    }

    /// Cleans stored parameter sets and resets helper state (`hxxx_helper_clean`).
    pub fn clean(&mut self) {
        self.sps_nals.clear();
        self.pps_nals.clear();
        self.vps_nals.clear();
        self.sei_nals.clear();
        self.active_params = HxxxSpsParams::default();
        self.config_version_prev = 0;
        self.config_version = 0;
    }

    /// Returns the configured codec (`VLC_CODEC_H264` or `VLC_CODEC_HEVC`).
    pub fn codec(&self) -> VlcFourcc {
        self.codec
    }

    /// Returns the detected or configured input NAL length prefix size (`0` = Annex-B).
    pub fn input_nal_length_size(&self) -> u8 {
        self.input_nal_length_size
    }

    /// Returns the configured output NAL length prefix size (`0` = Annex-B).
    pub fn output_nal_length_size(&self) -> u8 {
        self.output_nal_length_size
    }

    /// Updates active SPS metadata used by the `get_*` accessors when NAL parameter
    /// sets are loaded.
    pub fn set_active_sps_params(&mut self, params: HxxxSpsParams) {
        self.active_params = params;
    }

    /// Parses codec extradata (`avcC`, `hvcC`, or Annex-B) (`hxxx_helper_set_extra`).
    pub fn set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        if self.codec == VLC_CODEC_H264 {
            self.set_extra_h264(extra)
        } else {
            self.set_extra_hevc(extra)
        }
    }

    /// Processes a packetized access unit frame (`hxxx_helper_process_block`).
    ///
    /// Performs Annex-B <-> xvcC framing conversion when `input_nal_length_size != output_nal_length_size`.
    /// Returns `None` if the block fails NAL parsing.
    pub fn process_block(&mut self, mut frame: VlcFrame) -> Option<VlcFrame> {
        if self.process_buffer(&frame.data).is_err() {
            return None;
        }

        if self.input_nal_length_size != self.output_nal_length_size {
            if self.input_nal_length_size != 0 && self.output_nal_length_size != 0 {
                return Some(frame);
            } else if self.output_nal_length_size != 0 {
                let converted =
                    annexb_to_xvcc(&frame.data, self.output_nal_length_size).ok()?;
                frame.data = converted;
            } else {
                let converted =
                    xvcc_to_annexb(&frame.data, self.input_nal_length_size).ok()?;
                frame.data = converted;
            }
        }

        Some(frame)
    }

    /// Parses NAL units in a buffer and updates parameter-set version tracking
    /// (`hxxx_helper_process_buffer`).
    pub fn process_buffer(&mut self, buffer: &[u8]) -> VlcResult<()> {
        if self.config_version_prev != self.config_version {
            self.config_version_prev = self.config_version;
        }

        let nals = if self.input_nal_length_size != 0 {
            split_xvcc_nals(buffer, self.input_nal_length_size)?
        } else {
            split_annexb_nals(buffer)
        };

        for nal in nals {
            self.process_nal(nal)?;
        }
        Ok(())
    }

    /// Processes a single unframed NAL unit (`hxxx_helper_process_nal`).
    pub fn process_nal(&mut self, nal: &[u8]) -> VlcResult<()> {
        if nal.is_empty() {
            return Err(VlcError::Generic("empty NAL unit".to_string()));
        }

        if self.codec == VLC_CODEC_H264 {
            let nal_type = nal[0] & 0x1f;
            match nal_type {
                7 => {
                    if self.sps_nals.len() >= H264_MAX_NUM_SPS
                        && !self.sps_nals.iter().any(|s| s.as_slice() == nal)
                    {
                        return Err(VlcError::Generic("too many H.264 SPS".to_string()));
                    }
                    if store_unique_nal(&mut self.sps_nals, nal) {
                        self.config_version = self.config_version.wrapping_add(1);
                    }
                }
                8 => {
                    if self.pps_nals.len() >= H264_MAX_NUM_PPS
                        && !self.pps_nals.iter().any(|p| p.as_slice() == nal)
                    {
                        return Err(VlcError::Generic("too many H.264 PPS".to_string()));
                    }
                    if store_unique_nal(&mut self.pps_nals, nal) {
                        self.config_version = self.config_version.wrapping_add(1);
                    }
                }
                _ => {}
            }
        } else {
            if nal.len() < 2 {
                return Err(VlcError::Generic("HEVC NAL header too short".to_string()));
            }
            let nal_type = (nal[0] >> 1) & 0x3f;
            match nal_type {
                32 => {
                    if self.vps_nals.len() >= HEVC_MAX_NUM_VPS
                        && !self.vps_nals.iter().any(|v| v.as_slice() == nal)
                    {
                        return Err(VlcError::Generic("too many HEVC VPS".to_string()));
                    }
                    if store_unique_nal(&mut self.vps_nals, nal) {
                        self.config_version = self.config_version.wrapping_add(1);
                    }
                }
                33 => {
                    if self.sps_nals.len() >= HEVC_MAX_NUM_SPS
                        && !self.sps_nals.iter().any(|s| s.as_slice() == nal)
                    {
                        return Err(VlcError::Generic("too many HEVC SPS".to_string()));
                    }
                    if store_unique_nal(&mut self.sps_nals, nal) {
                        self.config_version = self.config_version.wrapping_add(1);
                    }
                }
                34 => {
                    if self.pps_nals.len() >= HEVC_MAX_NUM_PPS
                        && !self.pps_nals.iter().any(|p| p.as_slice() == nal)
                    {
                        return Err(VlcError::Generic("too many HEVC PPS".to_string()));
                    }
                    if store_unique_nal(&mut self.pps_nals, nal) {
                        self.config_version = self.config_version.wrapping_add(1);
                    }
                }
                39 | 40 => {
                    if self.sei_nals.len() < HXXX_HELPER_SEI_COUNT {
                        let _ = store_unique_nal(&mut self.sei_nals, nal);
                    }
                }
                _ => {}
            }
        }

        Ok(())
    }

    /// Returns `true` if a new parameter-set configuration was seen on the last
    /// processed buffer/block (`hxxx_helper_has_new_config`).
    pub fn has_new_config(&self) -> bool {
        self.config_version != self.config_version_prev
    }

    /// Returns `true` if minimum required parameter sets are present
    /// (`hxxx_helper_has_config`).
    pub fn has_config(&self) -> bool {
        if self.codec == VLC_CODEC_H264 {
            !self.sps_nals.is_empty() && !self.pps_nals.is_empty()
        } else {
            !self.vps_nals.is_empty() && !self.sps_nals.is_empty() && !self.pps_nals.is_empty()
        }
    }

    /// Retrieves active colorimetry metadata (`hxxx_helper_get_colorimetry`).
    pub fn get_colorimetry(&self) -> VlcResult<VideoColorimetry> {
        if self.sps_nals.is_empty() {
            return Err(VlcError::Generic("no active SPS".to_string()));
        }
        self.active_params
            .colorimetry
            .ok_or_else(|| VlcError::Generic("colorimetry unavailable".to_string()))
    }

    /// Retrieves active picture dimensions (`hxxx_helper_get_current_picture_size`).
    pub fn get_current_picture_size(&self) -> VlcResult<PictureSize> {
        if self.sps_nals.is_empty() {
            return Err(VlcError::Generic("no active SPS".to_string()));
        }
        self.active_params
            .picture_size
            .ok_or_else(|| VlcError::Generic("picture size unavailable".to_string()))
    }

    /// Retrieves active sample aspect ratio (`hxxx_helper_get_current_sar`).
    pub fn get_current_sar(&self) -> VlcResult<(u32, u32)> {
        if self.sps_nals.is_empty() {
            return Err(VlcError::Generic("no active SPS".to_string()));
        }
        self.active_params
            .sar
            .ok_or_else(|| VlcError::Generic("SAR unavailable".to_string()))
    }

    fn set_extra_h264(&mut self, extra: &[u8]) -> VlcResult<()> {
        if is_avcc(extra) {
            let nal_len_size = (extra[4] & 0x03) + 1;
            if !nal_length_valid(nal_len_size) {
                return Err(VlcError::Generic("invalid avcC NAL length size".to_string()));
            }
            self.input_nal_length_size = nal_len_size;

            if self.output_nal_length_size == 0 && self.input_nal_length_size != 4 {
                return Err(VlcError::Generic(
                    "avcC nal_length_size is too small for Annex-B conversion".to_string(),
                ));
            }
            self.parse_avcc(extra)
        } else if is_extra_annexb(extra) {
            self.input_nal_length_size = 0;
            if extra.is_empty() {
                Ok(())
            } else {
                self.process_buffer(extra)
            }
        } else {
            Err(VlcError::Generic("unrecognized H.264 extradata".to_string()))
        }
    }

    fn parse_avcc(&mut self, extra: &[u8]) -> VlcResult<()> {
        if extra.len() < H264_MIN_AVCC_SIZE {
            return Err(VlcError::Generic("truncated avcC".to_string()));
        }
        let mut pos = 5;
        let num_sps = (extra[pos] & 0x1f) as usize;
        pos += 1;

        for _ in 0..num_sps {
            if pos + 2 > extra.len() {
                return Err(VlcError::Generic("truncated avcC SPS".to_string()));
            }
            let sz = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
            pos += 2;
            if pos + sz > extra.len() {
                return Err(VlcError::Generic("truncated avcC SPS payload".to_string()));
            }
            self.process_nal(&extra[pos..pos + sz])?;
            pos += sz;
        }

        if pos >= extra.len() {
            return Ok(());
        }
        let num_pps = extra[pos] as usize;
        pos += 1;
        for _ in 0..num_pps {
            if pos + 2 > extra.len() {
                return Err(VlcError::Generic("truncated avcC PPS".to_string()));
            }
            let sz = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
            pos += 2;
            if pos + sz > extra.len() {
                return Err(VlcError::Generic("truncated avcC PPS payload".to_string()));
            }
            self.process_nal(&extra[pos..pos + sz])?;
            pos += sz;
        }

        Ok(())
    }

    fn set_extra_hevc(&mut self, extra: &[u8]) -> VlcResult<()> {
        if is_hvcc(extra) {
            let nal_len_size = (extra[21] & 0x03) + 1;
            if !nal_length_valid(nal_len_size) {
                return Err(VlcError::Generic("invalid hvcC NAL length size".to_string()));
            }
            self.input_nal_length_size = nal_len_size;
            self.parse_hvcc(extra)
        } else if is_extra_annexb(extra) {
            self.input_nal_length_size = 0;
            if extra.is_empty() {
                Ok(())
            } else {
                self.process_buffer(extra)
            }
        } else {
            Err(VlcError::Generic("unrecognized HEVC extradata".to_string()))
        }
    }

    fn parse_hvcc(&mut self, extra: &[u8]) -> VlcResult<()> {
        if extra.len() < HEVC_MIN_HVCC_SIZE {
            return Err(VlcError::Generic("truncated hvcC".to_string()));
        }
        let num_arrays = extra[22] as usize;
        let mut pos = 23;

        for _ in 0..num_arrays {
            if pos + 3 > extra.len() {
                return Err(VlcError::Generic("truncated hvcC array header".to_string()));
            }
            let num_nalus = u16::from_be_bytes([extra[pos + 1], extra[pos + 2]]) as usize;
            pos += 3;

            for _ in 0..num_nalus {
                if pos + 2 > extra.len() {
                    return Err(VlcError::Generic("truncated hvcC NALU length".to_string()));
                }
                let nalu_len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
                pos += 2;
                if pos + nalu_len > extra.len() {
                    return Err(VlcError::Generic("truncated hvcC NALU payload".to_string()));
                }
                self.process_nal(&extra[pos..pos + nalu_len])?;
                pos += nalu_len;
            }
        }
        Ok(())
    }
}

/// Decoder instance state (`struct decoder_sys` + `decoder_t` fields) for
/// `hxxx_helper_testdec.c`.
#[derive(Debug, Clone)]
pub struct HxxxHelperTestDecoder {
    /// Internal `hxxx_helper` instance (`sys->hh`).
    pub hh: HxxxHelper,
    /// Output format (`dec->fmt_out`).
    pub fmt_out: EsFormat,
}

impl HxxxHelperTestDecoder {
    /// Opens the test decoder (`OpenDecoder`).
    ///
    /// Accepts `VLC_CODEC_H264` and `VLC_CODEC_HEVC`; returns `Err` (`VLC_EGENERIC`)
    /// for any other codec or invalid extradata.
    pub fn open(fmt_in: &EsFormat, xvcc_output: bool) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_H264 && fmt_in.codec != VLC_CODEC_HEVC {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}",
                fmt_in.codec
            )));
        }

        let output_nal_len = if xvcc_output { 4 } else { 0 };
        let mut hh = HxxxHelper::init(fmt_in.codec, 0, output_nal_len)?;

        if let Err(err) = hh.set_extra(&fmt_in.extra) {
            hh.clean();
            return Err(err);
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.video.has_palette = false;

        Ok(Self { hh, fmt_out })
    }

    /// Flushes decoder state (`Flush`, no-op upstream).
    pub fn flush(&mut self) {}

    /// Processes one input block (`DecodeBlock`).
    pub fn decode_block(
        &mut self,
        block: Option<VlcFrame>,
        updater: &mut dyn VideoOutputUpdater,
    ) -> DecodeStatus {
        let Some(input_block) = block else {
            return DecodeStatus::Success;
        };

        let Some(processed_block) = self.hh.process_block(input_block) else {
            return DecodeStatus::Success;
        };

        if self.hh.has_new_config() {
            if let Ok(color) = self.hh.get_colorimetry() {
                self.fmt_out.video.primaries = color.primaries;
                self.fmt_out.video.transfer = color.transfer;
                self.fmt_out.video.space = color.space;
                self.fmt_out.video.color_range = color.color_range;
            }

            if let Ok(sz) = self.hh.get_current_picture_size() {
                self.fmt_out.video.x_offset = sz.offx;
                self.fmt_out.video.y_offset = sz.offy;
                self.fmt_out.video.width = sz.vis_width;
                self.fmt_out.video.visible_width = sz.vis_width;
                self.fmt_out.video.height = sz.vis_height;
                self.fmt_out.video.visible_height = sz.vis_height;
            }

            if let Ok((sar_num, sar_den)) = self.hh.get_current_sar() {
                self.fmt_out.video.sar_num = sar_num;
                self.fmt_out.video.sar_den = sar_den;
            }

            if updater.update_video_output(&self.fmt_out).is_err() {
                return DecodeStatus::Critical;
            }
        }

        drop(processed_block);
        DecodeStatus::Success
    }

    /// Closes the decoder and releases `hxxx_helper` resources (`CloseDecoder`).
    pub fn close(mut self) {
        self.hh.clean();
    }
}

fn nal_length_valid(len_size: u8) -> bool {
    matches!(len_size, 1 | 2 | 4)
}

fn is_avcc(extra: &[u8]) -> bool {
    extra.len() >= H264_MIN_AVCC_SIZE && extra[0] == 1
}

fn is_hvcc(extra: &[u8]) -> bool {
    extra.len() >= HEVC_MIN_HVCC_SIZE && (extra[0] == 1 || extra[0] == 0)
}

fn is_extra_annexb(extra: &[u8]) -> bool {
    extra.is_empty()
        || (extra.len() > 4 && extra.starts_with(&ANNEXB_STARTCODE_4))
        || (extra.len() > 3 && extra.starts_with(&ANNEXB_STARTCODE_3))
}

fn store_unique_nal(list: &mut Vec<Vec<u8>>, nal: &[u8]) -> bool {
    if list.iter().any(|existing| existing.as_slice() == nal) {
        return false;
    }
    list.push(nal.to_vec());
    true
}

fn find_annexb_startcode(buf: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut i = from;
    while i + 2 < buf.len() {
        if buf[i] == 0x00 && buf[i + 1] == 0x00 {
            if buf[i + 2] == 0x01 {
                return Some((i, 3));
            }
            if i + 3 < buf.len() && buf[i + 2] == 0x00 && buf[i + 3] == 0x01 {
                return Some((i, 4));
            }
        }
        i += 1;
    }
    None
}

fn split_annexb_nals(buf: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let Some((first_pos, first_sc_len)) = find_annexb_startcode(buf, 0) else {
        return out;
    };

    let mut nal_start = first_pos + first_sc_len;
    while nal_start < buf.len() {
        match find_annexb_startcode(buf, nal_start) {
            Some((next_pos, next_sc_len)) => {
                if next_pos > nal_start {
                    out.push(&buf[nal_start..next_pos]);
                }
                nal_start = next_pos + next_sc_len;
            }
            None => {
                out.push(&buf[nal_start..]);
                break;
            }
        }
    }
    out
}

fn read_nal_length(buf: &[u8], len_size: u8) -> Option<usize> {
    match len_size {
        1 if !buf.is_empty() => Some(buf[0] as usize),
        2 if buf.len() >= 2 => Some(u16::from_be_bytes([buf[0], buf[1]]) as usize),
        4 if buf.len() >= 4 => Some(u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize),
        _ => None,
    }
}

fn split_xvcc_nals(buf: &[u8], len_size: u8) -> VlcResult<Vec<&[u8]>> {
    let step = len_size as usize;
    let mut out = Vec::new();
    let mut pos = 0;

    while pos < buf.len() {
        let len = read_nal_length(&buf[pos..], len_size)
            .ok_or_else(|| VlcError::Generic("truncated xvcC NAL length".to_string()))?;
        pos += step;
        if pos + len > buf.len() {
            return Err(VlcError::Generic("truncated xvcC NAL payload".to_string()));
        }
        out.push(&buf[pos..pos + len]);
        pos += len;
    }

    Ok(out)
}

fn annexb_to_xvcc(buf: &[u8], out_len_size: u8) -> VlcResult<Vec<u8>> {
    if !nal_length_valid(out_len_size) {
        return Err(VlcError::InvalidArg("invalid xvcC NAL length size".to_string()));
    }
    let nals = split_annexb_nals(buf);
    let mut out = Vec::with_capacity(buf.len());
    for nal in nals {
        match out_len_size {
            1 => {
                let len = u8::try_from(nal.len())
                    .map_err(|_| VlcError::Generic("NAL exceeds 1-byte length".to_string()))?;
                out.push(len);
            }
            2 => {
                let len = u16::try_from(nal.len())
                    .map_err(|_| VlcError::Generic("NAL exceeds 2-byte length".to_string()))?;
                out.extend_from_slice(&len.to_be_bytes());
            }
            4 => {
                let len = u32::try_from(nal.len())
                    .map_err(|_| VlcError::Generic("NAL exceeds 4-byte length".to_string()))?;
                out.extend_from_slice(&len.to_be_bytes());
            }
            _ => unreachable!(),
        }
        out.extend_from_slice(nal);
    }
    Ok(out)
}

fn xvcc_to_annexb(buf: &[u8], in_len_size: u8) -> VlcResult<Vec<u8>> {
    let nals = split_xvcc_nals(buf, in_len_size)?;
    let mut out = Vec::with_capacity(buf.len() + nals.len() * 4);
    for nal in nals {
        out.extend_from_slice(&ANNEXB_STARTCODE_4);
        out.extend_from_slice(nal);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingUpdater;
    impl VideoOutputUpdater for FailingUpdater {
        fn update_video_output(&mut self, _fmt_out: &EsFormat) -> VlcResult<()> {
            Err(VlcError::Generic("video output failed".to_string()))
        }
    }

    #[test]
    fn open_rejects_non_hxxx_and_clears_palette() {
        let vp9_fmt = EsFormat::new_video(VlcFourcc::from_bytes(*b"VP90"));
        assert!(HxxxHelperTestDecoder::open(&vp9_fmt, false).is_err());

        let mut h264_fmt = EsFormat::new_video(VLC_CODEC_H264);
        h264_fmt.video.has_palette = true;
        let dec = HxxxHelperTestDecoder::open(&h264_fmt, true).expect("H264 should open");
        assert!(!dec.fmt_out.video.has_palette);
        assert_eq!(dec.hh.output_nal_length_size(), 4);
        dec.close();
    }

    #[test]
    fn decode_none_drains_cleanly_and_new_config_updates_fmt_out() {
        let h264_fmt = EsFormat::new_video(VLC_CODEC_H264);
        let mut dec = HxxxHelperTestDecoder::open(&h264_fmt, true).expect("open H264");
        let mut updater = NoopVideoOutputUpdater::default();

        // NULL block drains cleanly.
        assert_eq!(dec.decode_block(None, &mut updater), DecodeStatus::Success);
        assert_eq!(updater.update_count, 0);

        dec.hh.set_active_sps_params(HxxxSpsParams {
            colorimetry: Some(VideoColorimetry {
                primaries: VideoColorPrimaries::Bt709,
                transfer: VideoTransferFunc::Bt709,
                space: VideoColorSpace::Bt709,
                color_range: VideoColorRange::Limited,
            }),
            picture_size: Some(PictureSize {
                offx: 0,
                offy: 0,
                width: 1920,
                height: 1088,
                vis_width: 1920,
                vis_height: 1080,
            }),
            sar: Some((1, 1)),
        });

        // Annex-B SPS (NAL type 7) + IDR slice (NAL type 5).
        let au = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x67, 0x64, 0x00, 0x28, // SPS
            0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84,       // IDR
        ]);
        assert_eq!(
            dec.decode_block(Some(au), &mut updater),
            DecodeStatus::Success
        );
        assert_eq!(updater.update_count, 1);
        assert_eq!(dec.fmt_out.video.width, 1920);
        assert_eq!(dec.fmt_out.video.visible_width, 1920);
        assert_eq!(dec.fmt_out.video.height, 1080);
        assert_eq!(dec.fmt_out.video.visible_height, 1080);
        assert_eq!(dec.fmt_out.video.sar_num, 1);
        assert_eq!(dec.fmt_out.video.sar_den, 1);
        assert_eq!(dec.fmt_out.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(dec.fmt_out.video.color_range, VideoColorRange::Limited);
    }

    #[test]
    fn update_video_output_failure_returns_critical() {
        let hevc_fmt = EsFormat::new_video(VLC_CODEC_HEVC);
        let mut dec = HxxxHelperTestDecoder::open(&hevc_fmt, false).expect("open HEVC");
        let mut failing = FailingUpdater;

        // HEVC SPS NAL (type 33 => (0x42 >> 1) & 0x3f = 33).
        let au = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x42, 0x01, 0x01, 0x60]);
        assert_eq!(
            dec.decode_block(Some(au), &mut failing),
            DecodeStatus::Critical
        );
    }

    #[test]
    fn avcc_extradata_and_annexb_roundtrip_work() {
        // Minimal avcC record with 4-byte NAL lengths, 1 SPS, 1 PPS.
        let avcc = vec![
            0x01, 0x64, 0x00, 0x28, 0xff, // version, profile, compat, level, len_size=4
            0xe1, 0x00, 0x04, 0x67, 0x64, 0x00, 0x28, // 1 SPS (4 bytes)
            0x01, 0x00, 0x03, 0x68, 0xee, 0x3c, // 1 PPS (3 bytes)
        ];
        let mut fmt = EsFormat::new_video(VLC_CODEC_H264);
        fmt.extra = avcc;

        let mut dec = HxxxHelperTestDecoder::open(&fmt, false).expect("open avcC");
        assert_eq!(dec.hh.input_nal_length_size(), 4);
        assert!(dec.hh.has_config());

        // 4-byte length-prefixed IDR NAL converted to Annex-B by process_block.
        let frame = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x03, 0x65, 0x88, 0x84]);
        let out = dec.hh.process_block(frame).expect("avcC -> AnnexB");
        assert_eq!(out.data, vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84]);
    }
}
