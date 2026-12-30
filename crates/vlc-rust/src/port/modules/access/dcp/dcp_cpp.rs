//! Pure-Rust port of `videolan/vlc` `modules/access/dcp/dcp.cpp`
//! (Digital Cinema Package access-demux module).
//!
//! Upstream provenance:
//! - Original file: `modules/access/dcp/dcp.cpp`
//! - Copyright (C) 2012-2013 VLC authors and VideoLAN
//! - Authors: Nicolas Bertrand, Simona-Marinela Prodea, Jean-Baptiste Kempf,
//!   Guillaume Gonnaud, Valentin Vetter, Anthony Giniers, Ludovic Hoareau,
//!   Loukmane Dessai, Pierre Villard, Claire Etienne, Aurélie Sbinné,
//!   Samuel Kerjose, Julien Puyobro
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Help text for the `kdm` option (`KDM_HELP_TEXT`).
pub const KDM_HELP_TEXT: &str = "KDM file";
/// Long help text for the `kdm` option (`KDM_HELP_LONG_TEXT`).
pub const KDM_HELP_LONG_TEXT: &str = "Path to Key Delivery Message XML file";

/// Maximum frame length, in bytes, per "Digital Cinema System Specification
/// Version 1.2 with Errata as of 30 August 2012" (`FRAME_BUFFER_SIZE`).
pub const FRAME_BUFFER_SIZE: usize = 1_302_083;

/// Module descriptor constants mirroring `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "DCP";
pub const MODULE_SHORTCUT: &str = "dcp";
pub const MODULE_DESCRIPTION: &str = "Digital Cinema Package module";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;

/// Codec FourCCs used by the DCP demuxer (`vlc_fourcc.h`).
pub const VLC_CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");

/// Audio channel bitmasks from `vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: u32 = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0_MIDDLE: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_1_MIDDLE: u32 = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: u32 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// Default VLC WG4 channel order (`pi_vlc_chan_order_wg4`).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

/// 1 channel: mono (`i_channels_1`).
pub const I_CHANNELS_1: &[u32] = &[AOUT_CHAN_LEFT];

/// 2 channels: stereo (`i_channels_2`).
pub const I_CHANNELS_2: &[u32] = &[AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT];

/// 4 channels (`i_channels_4`).
pub const I_CHANNELS_4: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
];

/// 6 channels: 5.1 (`i_channels_6`).
pub const I_CHANNELS_6: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
];

/// 7 channels: 6.1 (`i_channels_7`).
pub const I_CHANNELS_7: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
];

/// 8 channels: 7.1 (`i_channels_8`).
pub const I_CHANNELS_8: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
];

/// 9 channels: 8.1 (`i_channels_9`).
pub const I_CHANNELS_9: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARCENTER,
];

/// Mapping from channel count (0..=9) to DCP channel order (`pi_channels_aout`).
pub const PI_CHANNELS_AOUT: [Option<&'static [u32]>; 10] = [
    None,
    Some(I_CHANNELS_1),
    Some(I_CHANNELS_2),
    None,
    Some(I_CHANNELS_4),
    None,
    Some(I_CHANNELS_6),
    Some(I_CHANNELS_7),
    Some(I_CHANNELS_8),
    Some(I_CHANNELS_9),
];

/// Mapping from channel count (0..=9) to VLC physical channel bitmask (`i_channel_mask`).
pub const I_CHANNEL_MASK: [u32; 10] = [
    0,
    AOUT_CHAN_LEFT,
    AOUT_CHANS_STEREO,
    0,
    AOUT_CHANS_3_1,
    0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_6_1_MIDDLE,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

/// Kind of MXF media type (`MxfMedia_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MxfMedia {
    #[default]
    Unknown = 0,
    Picture = 1,
    Audio = 2,
}

/// Supported AS-DCP essence container types (`ASDCP::EssenceType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EssenceType {
    #[default]
    Unknown,
    Mpeg2Ves,
    Jpeg2000,
    Pcm24b48k,
    Pcm24b96k,
    TimedText,
    Jpeg2000S,
}

/// Stereoscopic eye selection (`ASDCP::JP2K::StereoscopicEye_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StereoscopicEye {
    #[default]
    Left,
    Right,
}

/// Picture descriptor returned by JPEG2000 MXF readers (`JP2K::PictureDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PictureDescriptor {
    pub stored_width: u32,
    pub stored_height: u32,
    pub edit_rate: VlcRational,
}

/// Video descriptor returned by MPEG-2 MXF readers (`MPEG2::VideoDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoDescriptor {
    pub stored_width: u32,
    pub stored_height: u32,
    pub edit_rate: VlcRational,
}

/// Audio descriptor returned by PCM MXF readers (`PCM::AudioDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioDescriptor {
    pub audio_sampling_rate: VlcRational,
    pub quantization_bits: u32,
    pub block_align: u32,
    pub channel_count: u32,
}

/// Computes the PCM frame buffer size from an `AudioDescriptor`
/// (`PCM::CalcFrameBufferSize`).
pub fn calc_frame_buffer_size(desc: &AudioDescriptor, frame_rate_num: u32, frame_rate_denom: u32) -> u32 {
    if frame_rate_num == 0 || desc.audio_sampling_rate.den == 0 || desc.block_align == 0 {
        return 0;
    }
    let sample_rate = desc.audio_sampling_rate.num / desc.audio_sampling_rate.den;
    let samples_per_frame =
        (sample_rate as u64).saturating_mul(frame_rate_denom as u64) / (frame_rate_num as u64);
    (samples_per_frame.saturating_mul(desc.block_align as u64)).min(u32::MAX as u64) as u32
}

/// Video elementary stream format subset (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Audio elementary stream format subset (`audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
    pub physical_channels: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: Option<VideoFormat>,
    pub audio: Option<AudioFormat>,
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            video: if category == EsCategory::Video {
                Some(VideoFormat::default())
            } else {
                None
            },
            audio: if category == EsCategory::Audio {
                Some(AudioFormat {
                    format: codec,
                    ..AudioFormat::default()
                })
            } else {
                None
            },
        }
    }
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// AES decryption context for encrypted DCP reels (`ASDCP::AESDecContext`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AesDecContext {
    key: Option<[u8; 16]>,
}

impl AesDecContext {
    pub fn new() -> Self {
        Self { key: None }
    }

    /// Initializes the AES decryption key (`AESDecContext::InitKey`).
    pub fn init_key(&mut self, key: [u8; 16]) -> VlcResult<()> {
        self.key = Some(key);
        Ok(())
    }

    /// Returns the configured 128-bit AES key, if initialized.
    pub fn key(&self) -> Option<&[u8; 16]> {
        self.key.as_ref()
    }
}

/// Information about a single MXF reel (`info_reel` in `dcpparser.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InfoReel {
    pub filename: String,
    pub entrypoint: i32,
    pub duration: i32,
    /// `entrypoint - sum of previous durations`
    pub correction: i32,
    /// `correction + duration`
    pub absolute_end: u32,
    /// Optional 128-bit AES key from KDM (`p_key->getKey()`).
    pub key: Option<[u8; 16]>,
}

/// Parsed DCP package metadata (`dcp_t` in `dcpparser.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DcpInfo {
    pub path: String,
    pub audio_reels: Vec<InfoReel>,
    pub video_reels: Vec<InfoReel>,
}

/// Trait for 2D JPEG2000 MXF readers (`ASDCP::JP2K::MXFReader`).
pub trait Jp2kMxfReader {
    fn open_read(&mut self, filename: &str) -> VlcResult<()>;
    fn fill_picture_descriptor(&self) -> PictureDescriptor;
    fn read_frame(
        &mut self,
        frame_num: u32,
        buf: &mut [u8],
        aes_ctx: Option<&AesDecContext>,
    ) -> VlcResult<usize>;
    fn close(&mut self);
}

/// Trait for stereoscopic 3D JPEG2000 MXF readers (`ASDCP::JP2K::MXFSReader`).
pub trait Jp2kMxfsReader {
    fn open_read(&mut self, filename: &str) -> VlcResult<()>;
    fn fill_picture_descriptor(&self) -> PictureDescriptor;
    fn read_frame(
        &mut self,
        frame_num: u32,
        eye: StereoscopicEye,
        buf: &mut [u8],
        aes_ctx: Option<&AesDecContext>,
    ) -> VlcResult<usize>;
    fn close(&mut self);
}

/// Trait for MPEG-2 video MXF readers (`ASDCP::MPEG2::MXFReader`).
pub trait Mpeg2MxfReader {
    fn open_read(&mut self, filename: &str) -> VlcResult<()>;
    fn fill_video_descriptor(&self) -> VideoDescriptor;
    fn read_frame(
        &mut self,
        frame_num: u32,
        buf: &mut [u8],
        aes_ctx: Option<&AesDecContext>,
    ) -> VlcResult<usize>;
    fn close(&mut self);
}

/// Trait for PCM audio MXF readers (`ASDCP::PCM::MXFReader`).
pub trait PcmMxfReader {
    fn open_read(&mut self, filename: &str) -> VlcResult<()>;
    fn fill_audio_descriptor(&self) -> AudioDescriptor;
    fn calc_frame_buffer_size(&self, desc: &AudioDescriptor) -> u32;
    fn read_frame(
        &mut self,
        frame_num: u32,
        buf: &mut [u8],
        aes_ctx: Option<&AesDecContext>,
    ) -> VlcResult<usize>;
    fn close(&mut self);
}

/// Safe Rust replacement for `union videoReader_t`.
pub enum VideoReader {
    Jpeg2000(Box<dyn Jp2kMxfReader>),
    Jpeg2000S(Box<dyn Jp2kMxfsReader>),
    Mpeg2Ves(Box<dyn Mpeg2MxfReader>),
}

impl VideoReader {
    fn close(&mut self) {
        match self {
            Self::Jpeg2000(r) => r.close(),
            Self::Jpeg2000S(r) => r.close(),
            Self::Mpeg2Ves(r) => r.close(),
        }
    }
}

/// Audio MXF reader wrapper (`struct audioReader_t`).
pub struct AudioReader {
    pub reader: Box<dyn PcmMxfReader>,
}

/// Backend abstraction supplying XML/AssetMap parsing and ASDCP MXF readers.
pub trait DcpBackend {
    fn parse_assetmap(&self, assetmap_path: &str, dcp: &mut DcpInfo) -> VlcResult<()>;
    fn essence_type(&self, filename: &str) -> VlcResult<EssenceType>;
    fn create_jp2k_reader(&self) -> VlcResult<Box<dyn Jp2kMxfReader>>;
    fn create_jp2k_s_reader(&self) -> VlcResult<Box<dyn Jp2kMxfsReader>>;
    fn create_mpeg2_reader(&self) -> VlcResult<Box<dyn Mpeg2MxfReader>>;
    fn create_pcm_reader(&self) -> VlcResult<Box<dyn PcmMxfReader>>;
}

/// Elementary stream output sink (`es_out_t`).
pub trait DemuxOutput {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<EsOutId>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn set_next_display_time(&mut self, pts: VlcTick);
    fn send(&mut self, es: EsOutId, frame: VlcFrame);
}

/// Demuxer control queries (`demux_query_e` subset handled by `Control()`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    CanPause,
    CanControlPace,
    CanSeek,
    SetPauseState(bool),
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetPtsDelay,
}

/// Result values returned by [`DcpDemuxer::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    None,
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
}

/// Return codes for [`DcpDemuxer::demux`] matching `VLC_DEMUXER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    /// Frame(s) demuxed (`1`).
    Success = 1,
    /// End of stream (`0`).
    Eof = 0,
}

/// Internal DCP demuxer state (`demux_sys_t`).
pub struct DemuxSys {
    /// ASDCP Picture Essence Type.
    pub picture_ess_type: EssenceType,
    /// ASDCP Video MXF Readers.
    pub v_video_reader: Vec<VideoReader>,
    /// ASDCP Audio MXF Readers.
    pub v_audio_reader: Vec<AudioReader>,
    /// Audio buffer size in bytes.
    pub i_audio_buffer: u32,
    /// Video elementary stream handle.
    pub p_video_es: Option<EsOutId>,
    /// Audio elementary stream handle.
    pub p_audio_es: Option<EsOutId>,
    /// DCP object.
    pub p_dcp: DcpInfo,
    /// Current absolute frame number.
    pub frame_no: u32,
    /// Frame rate numerator.
    pub frame_rate_num: u32,
    /// Frame rate denominator.
    pub frame_rate_denom: u32,
    /// Total number of frames across all video reels.
    pub frames_total: u32,
    /// Current video reel index.
    pub i_video_reel: usize,
    /// Current audio reel index.
    pub i_audio_reel: usize,
    /// Non-zero if audio channel reordering is required.
    pub i_chans_to_reorder: u8,
    /// Channel reorder permutation table (`pi_chan_table[AOUT_CHAN_MAX]`).
    pub pi_chan_table: [u8; AOUT_CHAN_MAX],
    /// Number of audio channels.
    pub i_channels: u8,
    /// Current presentation timestamp.
    pub i_pts: VlcTick,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            picture_ess_type: EssenceType::Unknown,
            v_video_reader: Vec::new(),
            v_audio_reader: Vec::new(),
            i_audio_buffer: 0,
            p_video_es: None,
            p_audio_es: None,
            p_dcp: DcpInfo::default(),
            frame_no: 0,
            frame_rate_num: 0,
            frame_rate_denom: 0,
            frames_total: 0,
            i_video_reel: 0,
            i_audio_reel: 0,
            i_chans_to_reorder: 0,
            pi_chan_table: [0; AOUT_CHAN_MAX],
            i_channels: 0,
            i_pts: 0,
        }
    }
}

/// Safe pure-Rust DCP access-demuxer (`Open`, `Close`, `Demux`, `Control`).
pub struct DcpDemuxer {
    sys: DemuxSys,
    file_caching_ms: i64,
    closed: bool,
}

impl DcpDemuxer {
    /// Opens a DCP directory (`Open` in `dcp.cpp`), discovering `ASSETMAP` /
    /// `ASSETMAP.xml`, parsing reel metadata, and opening all video/audio MXF
    /// readers.
    pub fn open(
        filepath: &str,
        file_caching_ms: i64,
        backend: &dyn DcpBackend,
        output: &mut dyn DemuxOutput,
    ) -> VlcResult<Self> {
        if filepath.is_empty() {
            return Err(VlcError::InvalidArg("empty DCP filepath".to_string()));
        }

        let mut dcp = DcpInfo::default();
        dcp_init(filepath, &mut dcp, backend)?;
        Self::open_with_dcp(dcp, file_caching_ms, backend, output)
    }

    /// Opens a DCP demuxer from an already-populated [`DcpInfo`], performing
    /// integrity checks and initializing all video/audio MXF readers and ES outputs.
    pub fn open_with_dcp(
        dcp: DcpInfo,
        file_caching_ms: i64,
        backend: &dyn DcpBackend,
        output: &mut dyn DemuxOutput,
    ) -> VlcResult<Self> {
        let mut sys = DemuxSys {
            p_dcp: dcp,
            ..DemuxSys::default()
        };

        let result = Self::init_readers(&mut sys, backend, output);
        if let Err(err) = result {
            close_dcp_and_mxf(&mut sys);
            return Err(err);
        }

        Ok(Self {
            sys,
            file_caching_ms,
            closed: false,
        })
    }

    fn init_readers(
        sys: &mut DemuxSys,
        backend: &dyn DcpBackend,
        output: &mut dyn DemuxOutput,
    ) -> VlcResult<()> {
        let mut video_format = EsFormat::init(EsCategory::Video, VLC_CODEC_JPEG2000);

        // Open video reels.
        for i in 0..sys.p_dcp.video_reels.len() {
            let filename = sys.p_dcp.video_reels[i].filename.clone();
            let reel_duration = sys.p_dcp.video_reels[i].duration;
            let ess_inter = backend.essence_type(&filename)?;

            if i == 0 {
                sys.picture_ess_type = ess_inter;
            } else if ess_inter != sys.picture_ess_type {
                return Err(VlcError::Generic(
                    "Integrity check failed : different essence containers".to_string(),
                ));
            }

            match ess_inter {
                EssenceType::Unknown => {
                    return Err(VlcError::Unsupported(format!(
                        "The file {filename} is not a supported AS_DCP essence container"
                    )));
                }
                EssenceType::Jpeg2000 | EssenceType::Jpeg2000S => {
                    let pic_desc = if sys.picture_ess_type == EssenceType::Jpeg2000S {
                        let mut reader = backend.create_jp2k_s_reader()?;
                        reader.open_read(&filename)?;
                        let desc = reader.fill_picture_descriptor();
                        sys.v_video_reader.push(VideoReader::Jpeg2000S(reader));
                        desc
                    } else {
                        let mut reader = backend.create_jp2k_reader()?;
                        reader.open_read(&filename)?;
                        let desc = reader.fill_picture_descriptor();
                        sys.v_video_reader.push(VideoReader::Jpeg2000(reader));
                        desc
                    };

                    video_format = EsFormat::init(EsCategory::Video, VLC_CODEC_JPEG2000);
                    if let Some(ref mut vf) = video_format.video {
                        fill_video_fmt(
                            vf,
                            pic_desc.stored_width,
                            pic_desc.stored_height,
                            pic_desc.edit_rate.num,
                            pic_desc.edit_rate.den,
                        );
                    }

                    if i > 0 {
                        if sys.frame_rate_num != pic_desc.edit_rate.num
                            || sys.frame_rate_denom != pic_desc.edit_rate.den
                        {
                            return Err(VlcError::Generic(
                                "Integrity check failed : different frame rates".to_string(),
                            ));
                        }
                    } else {
                        sys.frame_rate_num = pic_desc.edit_rate.num;
                        sys.frame_rate_denom = pic_desc.edit_rate.den;
                    }

                    if reel_duration < 0 {
                        return Err(VlcError::Generic(
                            "Negative video reel duration".to_string(),
                        ));
                    }
                    sys.frames_total = sys.frames_total.saturating_add(reel_duration as u32);
                }
                EssenceType::Mpeg2Ves => {
                    let mut reader = backend.create_mpeg2_reader()?;
                    reader.open_read(&filename)?;
                    let video_desc = reader.fill_video_descriptor();
                    sys.v_video_reader.push(VideoReader::Mpeg2Ves(reader));

                    video_format = EsFormat::init(EsCategory::Video, VLC_CODEC_MPGV);
                    if let Some(ref mut vf) = video_format.video {
                        fill_video_fmt(
                            vf,
                            video_desc.stored_width,
                            video_desc.stored_height,
                            video_desc.edit_rate.num,
                            video_desc.edit_rate.den,
                        );
                    }

                    if i > 0 {
                        if sys.frame_rate_num != video_desc.edit_rate.num
                            || sys.frame_rate_denom != video_desc.edit_rate.den
                        {
                            return Err(VlcError::Generic(
                                "Integrity check failed : different frame rates".to_string(),
                            ));
                        }
                    } else {
                        sys.frame_rate_num = video_desc.edit_rate.num;
                        sys.frame_rate_denom = video_desc.edit_rate.den;
                    }

                    if reel_duration < 0 {
                        return Err(VlcError::Generic(
                            "Negative video reel duration".to_string(),
                        ));
                    }
                    sys.frames_total = sys.frames_total.saturating_add(reel_duration as u32);
                }
                _ => {
                    return Err(VlcError::Unsupported(
                        "Unrecognized video format".to_string(),
                    ));
                }
            }
        }

        if sys.frame_rate_num == 0 || sys.frame_rate_denom == 0 {
            return Err(VlcError::Generic(format!(
                "Invalid frame rate ({}/{})",
                sys.frame_rate_num, sys.frame_rate_denom
            )));
        }

        sys.p_video_es = Some(
            output
                .add_es(&video_format)
                .ok_or_else(|| VlcError::Generic("Failed to add video es".to_string()))?,
        );

        // Open audio reels if present.
        if !sys.p_dcp.audio_reels.is_empty() {
            let first_audio_name = sys.p_dcp.audio_reels[0].filename.clone();
            let audio_ess_type = backend.essence_type(&first_audio_name)?;

            if audio_ess_type != EssenceType::Pcm24b48k
                && audio_ess_type != EssenceType::Pcm24b96k
            {
                return Err(VlcError::Unsupported(format!(
                    "The file {first_audio_name} is not a supported AS_DCP essence container"
                )));
            }

            let mut last_audio_desc = AudioDescriptor::default();
            let mut last_buf_size = 0u32;

            for i in 0..sys.p_dcp.audio_reels.len() {
                let filename = sys.p_dcp.audio_reels[i].filename.clone();
                if i != 0 {
                    let compare = backend.essence_type(&filename)?;
                    if compare != audio_ess_type {
                        return Err(VlcError::Generic(format!(
                            "Integrity check failed : different audio essence types in {filename}"
                        )));
                    }
                }

                let mut reader = backend.create_pcm_reader()?;
                reader.open_read(&filename)?;
                let audio_desc = reader.fill_audio_descriptor();

                let ch = audio_desc.channel_count as usize;
                if ch >= PI_CHANNELS_AOUT.len() || PI_CHANNELS_AOUT[ch].is_none() {
                    reader.close();
                    return Err(VlcError::Unsupported(format!(
                        "DCP module does not support {} channels",
                        audio_desc.channel_count
                    )));
                }

                last_buf_size = reader.calc_frame_buffer_size(&audio_desc);
                last_audio_desc = audio_desc;
                sys.v_audio_reader.push(AudioReader { reader });
            }

            let mut audio_format = EsFormat::init(EsCategory::Audio, VLC_CODEC_S24L);
            let rate = if last_audio_desc.audio_sampling_rate.den != 0 {
                last_audio_desc.audio_sampling_rate.num / last_audio_desc.audio_sampling_rate.den
            } else if audio_ess_type == EssenceType::Pcm24b96k {
                96_000
            } else {
                48_000
            };

            sys.i_audio_buffer = last_buf_size;
            if sys.i_audio_buffer == 0 {
                return Err(VlcError::Generic(
                    "Failed to get audio buffer size".to_string(),
                ));
            }

            let ch_count = last_audio_desc.channel_count as usize;
            let chans_in = PI_CHANNELS_AOUT[ch_count];
            let mask_out = I_CHANNEL_MASK[ch_count];
            sys.i_channels = last_audio_desc.channel_count as u8;
            sys.i_chans_to_reorder =
                aout_check_channel_reorder(chans_in, None, mask_out, &mut sys.pi_chan_table);

            if let Some(ref mut af) = audio_format.audio {
                af.rate = rate;
                af.bits_per_sample = last_audio_desc.quantization_bits;
                af.block_align = last_audio_desc.block_align;
                af.channels = sys.i_channels;
                af.physical_channels = mask_out;
            }

            sys.p_audio_es = Some(
                output
                    .add_es(&audio_format)
                    .ok_or_else(|| VlcError::Generic("Failed to add audio es".to_string()))?,
            );
        }

        let first_entrypoint = sys
            .p_dcp
            .video_reels
            .first()
            .map(|r| r.entrypoint.max(0) as u32)
            .unwrap_or(0);
        sys.frame_no = first_entrypoint;

        Ok(())
    }

    /// Demuxes the next video (and optional audio) frame (`Demux` in `dcp.cpp`).
    pub fn demux(&mut self, output: &mut dyn DemuxOutput) -> VlcResult<DemuxStatus> {
        // Swapping video reels.
        if self.closed
            || self.sys.i_video_reel >= self.sys.p_dcp.video_reels.len()
            || self.sys.i_video_reel >= self.sys.v_video_reader.len()
        {
            return Ok(DemuxStatus::Eof);
        }
        if self.sys.frame_no == self.sys.p_dcp.video_reels[self.sys.i_video_reel].absolute_end {
            if self.sys.i_video_reel + 1 == self.sys.v_video_reader.len() {
                return Ok(DemuxStatus::Eof);
            }
            self.sys.i_video_reel += 1;
        }

        // Swapping audio reels.
        if !self.sys.p_dcp.audio_reels.is_empty()
            && self.sys.frame_no == self.sys.p_dcp.audio_reels[self.sys.i_audio_reel].absolute_end
        {
            if self.sys.i_audio_reel + 1 == self.sys.v_audio_reader.len() {
                return Ok(DemuxStatus::Eof);
            }
            self.sys.i_audio_reel += 1;
        }

        // Initialize AES context for video reel if encrypted.
        let mut video_aes_ctx = AesDecContext::new();
        let has_video_key = if let Some(reel) = self.sys.p_dcp.video_reels.get(self.sys.i_video_reel) {
            if let Some(key) = reel.key {
                video_aes_ctx.init_key(key)?;
                true
            } else {
                false
            }
        } else {
            false
        };
        let video_aes_ref = if has_video_key {
            Some(&video_aes_ctx)
        } else {
            None
        };

        let video_reel = &self.sys.p_dcp.video_reels[self.sys.i_video_reel];
        let next_video_frame_i64 = self.sys.frame_no as i64 + video_reel.correction as i64;
        if next_video_frame_i64 < 0 {
            return Err(VlcError::Generic("Negative corrected video frame index".to_string()));
        }
        let next_video_frame = next_video_frame_i64 as u32;

        let mut video_buf = vec![0u8; FRAME_BUFFER_SIZE];
        let video_size = match self.sys.picture_ess_type {
            EssenceType::Jpeg2000 => match &mut self.sys.v_video_reader[self.sys.i_video_reel] {
                VideoReader::Jpeg2000(r) => {
                    r.read_frame(next_video_frame, &mut video_buf, video_aes_ref)?
                }
                _ => {
                    return Err(VlcError::Generic(
                        "Video reader type mismatch for JPEG2000".to_string(),
                    ));
                }
            },
            EssenceType::Jpeg2000S => match &mut self.sys.v_video_reader[self.sys.i_video_reel] {
                VideoReader::Jpeg2000S(r) => r.read_frame(
                    next_video_frame,
                    StereoscopicEye::Left,
                    &mut video_buf,
                    video_aes_ref,
                )?,
                _ => {
                    return Err(VlcError::Generic(
                        "Video reader type mismatch for JPEG2000 stereoscopic".to_string(),
                    ));
                }
            },
            EssenceType::Mpeg2Ves => match &mut self.sys.v_video_reader[self.sys.i_video_reel] {
                VideoReader::Mpeg2Ves(r) => {
                    r.read_frame(next_video_frame, &mut video_buf, video_aes_ref)?
                }
                _ => {
                    return Err(VlcError::Generic(
                        "Video reader type mismatch for MPEG2 VES".to_string(),
                    ));
                }
            },
            _ => {
                return Err(VlcError::Unsupported(
                    "Unrecognized video format".to_string(),
                ));
            }
        };
        let video_size = video_size.min(video_buf.len());
        video_buf.truncate(video_size);

        let frame_length = vlc_tick_from_samples(
            self.sys.frame_rate_denom as i64,
            self.sys.frame_rate_num as i64,
        );
        let frame_pts = vlc_tick_from_samples(
            (self.sys.frame_no as i64).saturating_mul(self.sys.frame_rate_denom as i64),
            self.sys.frame_rate_num as i64,
        );

        let mut video_frame = VlcFrame::new(video_buf);
        video_frame.length = frame_length;
        video_frame.pts = frame_pts;

        // Read corresponding audio frame if audio reels are present.
        let audio_frame = if !self.sys.p_dcp.audio_reels.is_empty() {
            let mut audio_aes_ctx = AesDecContext::new();
            let has_audio_key =
                if let Some(reel) = self.sys.p_dcp.audio_reels.get(self.sys.i_audio_reel) {
                    if let Some(key) = reel.key {
                        audio_aes_ctx.init_key(key)?;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
            let audio_aes_ref = if has_audio_key {
                Some(&audio_aes_ctx)
            } else {
                None
            };

            let audio_reel = &self.sys.p_dcp.audio_reels[self.sys.i_audio_reel];
            let next_audio_frame_i64 = self.sys.frame_no as i64 + audio_reel.correction as i64;
            if next_audio_frame_i64 < 0 {
                return Err(VlcError::Generic(
                    "Negative corrected audio frame index".to_string(),
                ));
            }
            let next_audio_frame = next_audio_frame_i64 as u32;

            let mut audio_buf = vec![0u8; self.sys.i_audio_buffer as usize];
            let audio_size = self.sys.v_audio_reader[self.sys.i_audio_reel]
                .reader
                .read_frame(next_audio_frame, &mut audio_buf, audio_aes_ref)?
                .min(audio_buf.len());

            if self.sys.i_chans_to_reorder != 0 {
                aout_channel_reorder_s24l(
                    &mut audio_buf[..audio_size],
                    self.sys.i_chans_to_reorder,
                    &self.sys.pi_chan_table,
                );
            }
            audio_buf.truncate(audio_size);

            let mut frame = VlcFrame::new(audio_buf);
            frame.length = frame_length;
            frame.pts = frame_pts;
            Some(frame)
        } else {
            None
        };

        self.sys.i_pts = video_frame.pts;
        output.set_pcr(self.sys.i_pts);
        if let Some(video_es) = self.sys.p_video_es {
            output.send(video_es, video_frame);
        }
        if let (Some(audio_es), Some(af)) = (self.sys.p_audio_es, audio_frame) {
            output.send(audio_es, af);
        }

        self.sys.frame_no += 1;

        Ok(DemuxStatus::Success)
    }

    /// Handles demuxer control queries (`Control` in `dcp.cpp`).
    pub fn control(
        &mut self,
        query: DemuxQuery,
        output: &mut dyn DemuxOutput,
    ) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanPause | DemuxQuery::CanControlPace => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::CanSeek => {
                Ok(DemuxControlValue::Bool(
                    self.sys.picture_ess_type != EssenceType::Mpeg2Ves,
                ))
            }
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlValue::None),
            DemuxQuery::GetPosition => {
                let pos = if self.sys.frames_total != 0 {
                    self.sys.frame_no as f64 / self.sys.frames_total as f64
                } else {
                    0.0
                };
                Ok(DemuxControlValue::Position(pos))
            }
            DemuxQuery::SetPosition(f) => {
                let pos = if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) };
                self.sys.frame_no = (pos * self.sys.frames_total as f64) as u32;
                Ok(DemuxControlValue::None)
            }
            DemuxQuery::GetLength => {
                let secs = if self.sys.frame_rate_num != 0 {
                    (self.sys.frames_total as i64 * self.sys.frame_rate_denom as i64)
                        / self.sys.frame_rate_num as i64
                } else {
                    0
                };
                Ok(DemuxControlValue::Tick(vlc_tick_from_sec(secs)))
            }
            DemuxQuery::GetTime => Ok(DemuxControlValue::Tick(self.sys.i_pts.max(0))),
            DemuxQuery::SetTime(pts) => {
                self.sys.i_pts = pts;
                let denom = CLOCK_FREQ.saturating_mul(self.sys.frame_rate_denom as i64);
                self.sys.frame_no = if denom != 0 && pts >= 0 {
                    ((pts as i128 * self.sys.frame_rate_num as i128) / denom as i128) as u32
                } else {
                    0
                };
                output.set_pcr(self.sys.i_pts);
                output.set_next_display_time(self.sys.i_pts);
                Ok(DemuxControlValue::None)
            }
            DemuxQuery::GetPtsDelay => {
                Ok(DemuxControlValue::Tick(vlc_tick_from_ms(self.file_caching_ms)))
            }
        }
    }

    /// Closes all MXF readers (`Close` / `CloseDcpAndMxf` in `dcp.cpp`).
    pub fn close(&mut self) {
        if !self.closed {
            close_dcp_and_mxf(&mut self.sys);
            self.closed = true;
        }
    }

    /// Read-only access to the underlying `DemuxSys` state.
    pub fn sys(&self) -> &DemuxSys {
        &self.sys
    }
}

impl Drop for DcpDemuxer {
    fn drop(&mut self) {
        self.close();
    }
}

/// Converts a sample/frame count at `rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, rate: i64) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Fills video format dimensions and frame rate (`fillVideoFmt` in `dcp.cpp`).
pub fn fill_video_fmt(
    fmt: &mut VideoFormat,
    width: u32,
    height: u32,
    frame_rate_num: u32,
    frame_rate_denom: u32,
) {
    fmt.width = width;
    fmt.height = height;
    fmt.frame_rate = frame_rate_num;
    fmt.frame_rate_base = frame_rate_denom;
}

/// Closes all open MXF video and audio readers (`CloseDcpAndMxf` in `dcp.cpp`).
pub fn close_dcp_and_mxf(sys: &mut DemuxSys) {
    for reader in &mut sys.v_video_reader {
        reader.close();
    }
    for audio_reader in &mut sys.v_audio_reader {
        audio_reader.reader.close();
    }
    sys.v_video_reader.clear();
    sys.v_audio_reader.clear();
}

/// Handles DCP directory initialization and XML parsing (`dcpInit` in `dcp.cpp`).
pub fn dcp_init(filepath: &str, dcp: &mut DcpInfo, backend: &dyn DcpBackend) -> VlcResult<()> {
    dcp.path = filepath.to_string();
    if !dcp.path.ends_with('/') {
        dcp.path.push('/');
    }
    parse_xml(dcp, backend)
}

/// Finds `ASSETMAP` or `ASSETMAP.xml` (case-insensitive) inside `dcp_path`
/// (`assetmapPath` in `dcp.cpp`).
pub fn assetmap_path(dcp_path: &str) -> VlcResult<String> {
    let entries = fs::read_dir(Path::new(dcp_path))
        .map_err(|e| VlcError::Io(format!("Could not open the directory: {dcp_path}: {e}")))?;

    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            if name.eq_ignore_ascii_case("assetmap") || name.eq_ignore_ascii_case("assetmap.xml") {
                let mut result = dcp_path.to_string();
                if !result.ends_with('/') {
                    result.push('/');
                }
                result.push_str(name);
                return Ok(result);
            }
        }
    }

    Err(VlcError::NotFound(format!(
        "No ASSETMAP found in the directory: {dcp_path}"
    )))
}

/// Parses XML files in the DCP directory via `ASSETMAP` (`parseXML` in `dcp.cpp`).
pub fn parse_xml(dcp: &mut DcpInfo, backend: &dyn DcpBackend) -> VlcResult<()> {
    let map_path = assetmap_path(&dcp.path)?;
    backend.parse_assetmap(&map_path, dcp)
}

/// Computes the channel permutation table if reordering is needed
/// (`aout_CheckChannelReorder`). Returns the number of channels to reorder,
/// or `0` if input and output orders already match.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let in_order = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let out_order = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut channels: usize = 0;
    for &chan in in_order {
        if (mask_in_out & chan) == 0 {
            continue;
        }
        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in out_order {
            if out_chan == chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out += 1;
            }
        }
        if !found || channels >= AOUT_CHAN_MAX {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table.iter().take(channels).enumerate() {
        if mapped as usize != i {
            return channels as u8;
        }
    }
    0
}

/// In-place channel reordering for 24-bit (`S24L`, 3 bytes/sample) PCM buffers
/// (`aout_ChannelReorder(..., VLC_CODEC_S24L)`).
pub fn aout_channel_reorder_s24l(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8; AOUT_CHAN_MAX],
) {
    let ch = channels as usize;
    if buf.is_empty() || ch == 0 || ch > AOUT_CHAN_MAX {
        return;
    }
    const SAMPLE_BYTES: usize = 3;
    let frame_bytes = ch * SAMPLE_BYTES;
    let mut tmp = [0u8; AOUT_CHAN_MAX * SAMPLE_BYTES];

    for frame in buf.chunks_exact_mut(frame_bytes) {
        for j in 0..ch {
            let dst_ch = chans_table[j] as usize;
            if dst_ch < ch {
                let src_off = j * SAMPLE_BYTES;
                let dst_off = dst_ch * SAMPLE_BYTES;
                tmp[dst_off..dst_off + SAMPLE_BYTES]
                    .copy_from_slice(&frame[src_off..src_off + SAMPLE_BYTES]);
            }
        }
        frame.copy_from_slice(&tmp[..frame_bytes]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockJp2kReader {
        desc: PictureDescriptor,
    }

    impl Jp2kMxfReader for MockJp2kReader {
        fn open_read(&mut self, _filename: &str) -> VlcResult<()> {
            Ok(())
        }
        fn fill_picture_descriptor(&self) -> PictureDescriptor {
            self.desc
        }
        fn read_frame(
            &mut self,
            frame_num: u32,
            buf: &mut [u8],
            _aes_ctx: Option<&AesDecContext>,
        ) -> VlcResult<usize> {
            buf[0] = (frame_num & 0xff) as u8;
            buf[1] = 0x4A;
            buf[2] = 0x50;
            buf[3] = 0x32;
            Ok(4)
        }
        fn close(&mut self) {}
    }

    struct MockJp2kSReader;
    impl Jp2kMxfsReader for MockJp2kSReader {
        fn open_read(&mut self, _filename: &str) -> VlcResult<()> {
            Ok(())
        }
        fn fill_picture_descriptor(&self) -> PictureDescriptor {
            PictureDescriptor::default()
        }
        fn read_frame(
            &mut self,
            _frame_num: u32,
            _eye: StereoscopicEye,
            _buf: &mut [u8],
            _aes_ctx: Option<&AesDecContext>,
        ) -> VlcResult<usize> {
            Ok(0)
        }
        fn close(&mut self) {}
    }

    struct MockMpeg2Reader;
    impl Mpeg2MxfReader for MockMpeg2Reader {
        fn open_read(&mut self, _filename: &str) -> VlcResult<()> {
            Ok(())
        }
        fn fill_video_descriptor(&self) -> VideoDescriptor {
            VideoDescriptor::default()
        }
        fn read_frame(
            &mut self,
            _frame_num: u32,
            _buf: &mut [u8],
            _aes_ctx: Option<&AesDecContext>,
        ) -> VlcResult<usize> {
            Ok(0)
        }
        fn close(&mut self) {}
    }

    struct MockPcmReader {
        desc: AudioDescriptor,
    }

    impl PcmMxfReader for MockPcmReader {
        fn open_read(&mut self, _filename: &str) -> VlcResult<()> {
            Ok(())
        }
        fn fill_audio_descriptor(&self) -> AudioDescriptor {
            self.desc
        }
        fn calc_frame_buffer_size(&self, desc: &AudioDescriptor) -> u32 {
            calc_frame_buffer_size(desc, 24, 1)
        }
        fn read_frame(
            &mut self,
            _frame_num: u32,
            buf: &mut [u8],
            _aes_ctx: Option<&AesDecContext>,
        ) -> VlcResult<usize> {
            // 1 sample across 6 channels (S24L = 18 bytes): L, R, C, LFE, Ls, Rs
            for ch in 0..6u8 {
                let off = ch as usize * 3;
                buf[off] = ch + 1;
                buf[off + 1] = 0;
                buf[off + 2] = 0;
            }
            Ok(18)
        }
        fn close(&mut self) {}
    }

    struct MockBackend;
    impl DcpBackend for MockBackend {
        fn parse_assetmap(&self, _assetmap_path: &str, _dcp: &mut DcpInfo) -> VlcResult<()> {
            Ok(())
        }
        fn essence_type(&self, filename: &str) -> VlcResult<EssenceType> {
            if filename.contains("audio") {
                Ok(EssenceType::Pcm24b48k)
            } else {
                Ok(EssenceType::Jpeg2000)
            }
        }
        fn create_jp2k_reader(&self) -> VlcResult<Box<dyn Jp2kMxfReader>> {
            Ok(Box::new(MockJp2kReader {
                desc: PictureDescriptor {
                    stored_width: 2048,
                    stored_height: 1080,
                    edit_rate: VlcRational::new(24, 1),
                },
            }))
        }
        fn create_jp2k_s_reader(&self) -> VlcResult<Box<dyn Jp2kMxfsReader>> {
            Ok(Box::new(MockJp2kSReader))
        }
        fn create_mpeg2_reader(&self) -> VlcResult<Box<dyn Mpeg2MxfReader>> {
            Ok(Box::new(MockMpeg2Reader))
        }
        fn create_pcm_reader(&self) -> VlcResult<Box<dyn PcmMxfReader>> {
            Ok(Box::new(MockPcmReader {
                desc: AudioDescriptor {
                    audio_sampling_rate: VlcRational::new(48_000, 1),
                    quantization_bits: 24,
                    block_align: 18,
                    channel_count: 6,
                },
            }))
        }
    }

    #[derive(Default)]
    struct MockOutput {
        formats: Vec<EsFormat>,
        pcrs: Vec<VlcTick>,
        next_display: Vec<VlcTick>,
        sent: Vec<(EsOutId, VlcFrame)>,
    }

    impl DemuxOutput for MockOutput {
        fn add_es(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
            let id = EsOutId(self.formats.len());
            self.formats.push(fmt.clone());
            Some(id)
        }
        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
        fn set_next_display_time(&mut self, pts: VlcTick) {
            self.next_display.push(pts);
        }
        fn send(&mut self, es: EsOutId, frame: VlcFrame) {
            self.sent.push((es, frame));
        }
    }

    #[test]
    fn constants_and_video_fmt() {
        assert_eq!(FRAME_BUFFER_SIZE, 1_302_083);
        assert_eq!(VLC_CODEC_JPEG2000, VlcFourcc::from_bytes(*b"JP2K"));
        assert_eq!(VLC_CODEC_S24L, VlcFourcc::from_bytes(*b"s24l"));
        let mut vf = VideoFormat::default();
        fill_video_fmt(&mut vf, 4096, 2160, 24, 1);
        assert_eq!(
            vf,
            VideoFormat {
                width: 4096,
                height: 2160,
                frame_rate: 24,
                frame_rate_base: 1,
            }
        );
    }

    #[test]
    fn channel_reorder_5_1_s24l() {
        // DCP 5.1 order: L(1), R(2), C(3), LFE(4), Ls(5), Rs(6)
        // VLC WG4 5.1 order: L, R, Ls, Rs, C, LFE => indices [0, 1, 4, 5, 2, 3]
        let mut table = [0u8; AOUT_CHAN_MAX];
        let count = aout_check_channel_reorder(
            PI_CHANNELS_AOUT[6],
            None,
            I_CHANNEL_MASK[6],
            &mut table,
        );
        assert_eq!(count, 6);
        assert_eq!(&table[..6], &[0, 1, 4, 5, 2, 3]);

        let mut buf = [
            1, 0, 0, // L
            2, 0, 0, // R
            3, 0, 0, // C
            4, 0, 0, // LFE
            5, 0, 0, // Ls
            6, 0, 0, // Rs
        ];
        aout_channel_reorder_s24l(&mut buf, count, &table);
        assert_eq!(
            buf,
            [
                1, 0, 0, // L
                2, 0, 0, // R
                5, 0, 0, // Ls
                6, 0, 0, // Rs
                3, 0, 0, // C
                4, 0, 0, // LFE
            ]
        );
    }

    #[test]
    fn demux_two_reels_and_control() {
        let dcp = DcpInfo {
            path: "/dcp/".to_string(),
            video_reels: vec![
                InfoReel {
                    filename: "video1.mxf".to_string(),
                    entrypoint: 0,
                    duration: 2,
                    correction: 0,
                    absolute_end: 2,
                    key: None,
                },
                InfoReel {
                    filename: "video2.mxf".to_string(),
                    entrypoint: 0,
                    duration: 2,
                    correction: -2,
                    absolute_end: 4,
                    key: None,
                },
            ],
            audio_reels: vec![InfoReel {
                filename: "audio1.mxf".to_string(),
                entrypoint: 0,
                duration: 4,
                correction: 0,
                absolute_end: 4,
                key: None,
            }],
        };

        let backend = MockBackend;
        let mut output = MockOutput::default();
        let mut demuxer = DcpDemuxer::open_with_dcp(dcp, 300, &backend, &mut output).unwrap();

        assert_eq!(demuxer.sys().frames_total, 4);
        assert_eq!(
            demuxer.control(DemuxQuery::CanSeek, &mut output).unwrap(),
            DemuxControlValue::Bool(true)
        );
        assert_eq!(
            demuxer.control(DemuxQuery::GetPtsDelay, &mut output).unwrap(),
            DemuxControlValue::Tick(vlc_tick_from_ms(300))
        );

        // Demux 4 frames across the two video reels, then hit EOF.
        for _ in 0..4 {
            assert_eq!(demuxer.demux(&mut output).unwrap(), DemuxStatus::Success);
        }
        assert_eq!(demuxer.demux(&mut output).unwrap(), DemuxStatus::Eof);
        assert_eq!(output.sent.len(), 8); // 4 video + 4 audio frames
        assert_eq!(output.sent[4].1.data[0], 0); // reel 2 frame 0 (frame_no=2, correction=-2)
        assert_eq!(output.pcrs.len(), 4);

        demuxer
            .control(DemuxQuery::SetPosition(0.5), &mut output)
            .unwrap();
        assert_eq!(demuxer.sys().frame_no, 2);
        assert_eq!(
            demuxer.control(DemuxQuery::GetPosition, &mut output).unwrap(),
            DemuxControlValue::Position(0.5)
        );

        demuxer
            .control(DemuxQuery::SetTime(CLOCK_FREQ), &mut output)
            .unwrap();
        assert_eq!(demuxer.sys().frame_no, 24);
        assert_eq!(output.next_display.last(), Some(&CLOCK_FREQ));
    }

    #[test]
    fn tick_from_samples_matches_clock_freq() {
        // 1 frame at 24 fps = 1_000_000 / 24 = 41_666 ticks.
        assert_eq!(vlc_tick_from_samples(1, 24), CLOCK_FREQ / 24);
        assert_eq!(vlc_tick_from_samples(24, 24), CLOCK_FREQ);
        assert_eq!(vlc_tick_from_samples(10, 0), 0);
    }
}
