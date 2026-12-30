//! Forged MP4 initialization segment for Microsoft Smooth Streaming, ported from
//! `videolan/vlc` `modules/demux/smooth/playlist/ForgedInitSegment.hpp`.
//!
//! Copyright (C) 2015 - VideoLAN Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// ISO BMFF major brand for Smooth Streaming (`BRAND_isml`).
pub const BRAND_ISML: VlcFourcc = VlcFourcc::from_bytes(*b"isml");
/// ISO BMFF base media brand (`BRAND_isom`).
pub const BRAND_ISOM: VlcFourcc = VlcFourcc::from_bytes(*b"isom");
/// Protected Interoperable File Format brand (`BRAND_piff`).
pub const BRAND_PIFF: VlcFourcc = VlcFourcc::from_bytes(*b"piff");
/// ISO BMFF v2 brand (`BRAND_iso2`).
pub const BRAND_ISO2: VlcFourcc = VlcFourcc::from_bytes(*b"iso2");
/// Smooth Streaming brand (`BRAND_smoo`).
pub const BRAND_SMOO: VlcFourcc = VlcFourcc::from_bytes(*b"smoo");

/// Movie header timescale used when emitting forged `mvhd` boxes (milliseconds).
pub const MOOV_MOVIE_TIMESCALE: u32 = 1_000;

/// Track ID written into the forged `moov` (`tkhd`/`trex`), matching upstream
/// `mp4mux_track_Add(muxh, 0x01, ...)` where `tfhd` is patched on block read.
pub const FORGED_MOOV_TRACK_ID: u32 = 1;

/// Scaled time value (`adaptive::stime_t`).
pub type ScaledTime = i64;

/// Rational timescale converting between [`ScaledTime`] units and [`VlcTick`]
/// (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a new timescale with the given ticks-per-second `scale`.
    /// A `scale` of `0` marks the timescale as invalid.
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw scale value.
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` if `scale` is non-zero (`Timescale::isValid`).
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled timestamp `t` into a [`VlcTick`] (`Timescale::ToTime`).
    /// Returns `0` (`VLC_TICK_INVALID`) when `scale == 0`.
    pub const fn to_time(self, t: ScaledTime) -> VlcTick {
        if self.scale == 0 {
            return VLC_TICK_INVALID;
        }
        let s = self.scale as i128;
        let ti = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = ti / s;
        let r = ti % s;
        (v * cf + (r * cf) / s) as VlcTick
    }

    /// Converts a [`VlcTick`] into scaled units [`ScaledTime`] (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> ScaledTime {
        let s = self.scale as i128;
        let ti = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = ti / cf;
        let r = ti % cf;
        (v * s + (r * s) / cf) as ScaledTime
    }
}

impl From<u64> for Timescale {
    fn from(scale: u64) -> Self {
        Self::new(scale)
    }
}

impl From<Timescale> for u64 {
    fn from(ts: Timescale) -> Self {
        ts.scale
    }
}

/// Canonical URL resolution interface (`adaptive::playlist::ICanonicalUrl`).
pub trait ICanonicalUrl {
    /// Returns the optional parent URL node.
    fn parent_url(&self) -> Option<&str>;
    /// Returns this segment's relative or resolved URL string.
    fn url_segment(&self) -> String;
}

/// Concrete canonical URL node for initializing segments.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CanonicalUrl {
    pub url: String,
    pub parent: Option<String>,
}

impl CanonicalUrl {
    pub fn new(url: impl Into<String>, parent: Option<String>) -> Self {
        Self {
            url: url.into(),
            parent,
        }
    }
}

impl ICanonicalUrl for CanonicalUrl {
    fn parent_url(&self) -> Option<&str> {
        self.parent.as_deref()
    }

    fn url_segment(&self) -> String {
        self.url.clone()
    }
}

/// Media chunk classification (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ChunkType {
    #[default]
    Init,
    Segment,
    Index,
    Key,
}

/// Shared adaptive streaming resources context (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default)]
pub struct SharedResources {
    pub user_agent: String,
}

impl SharedResources {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Windows `WAVEFORMATEX` subset used by Smooth Streaming audio descriptors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}

/// Smooth Streaming elementary stream codec parameters (`smooth::playlist::CodecParameters`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CodecParameters {
    pub extradata: Vec<u8>,
    pub formatex: WaveFormatEx,
    pub fourcc: VlcFourcc,
    pub es_type: EsCategory,
}

impl CodecParameters {
    /// Creates an empty, unconfigured [`CodecParameters`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the four-character code and infers [`EsCategory`] (`CodecParameters::setFourCC`).
    pub fn set_fourcc(&mut self, fcc: &str) {
        let bytes = fcc.as_bytes();
        if bytes.len() == 4 {
            let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
            self.fourcc = VlcFourcc::from_bytes(arr);
            self.es_type = match &arr {
                b"AVC1" | b"AVCB" | b"H264" | b"WVC1" => EsCategory::Video,
                b"TTML" => EsCategory::Spu,
                _ => EsCategory::Audio,
            };
        }
    }

    /// Decodes hex-encoded `CodecPrivateData` into `extradata`.
    pub fn set_codec_private_data(&mut self, hex: &str) -> VlcResult<()> {
        self.extradata = decode_hex(hex)?;
        Ok(())
    }

    pub fn set_channels(&mut self, channels: u16) {
        self.formatex.channels = channels;
    }

    pub fn set_packet_size(&mut self, block_align: u16) {
        self.formatex.block_align = block_align;
    }

    pub fn set_sampling_rate(&mut self, rate: u32) {
        self.formatex.samples_per_sec = rate;
    }

    pub fn set_bits_per_sample(&mut self, bits: u16) {
        self.formatex.bits_per_sample = bits;
    }

    pub fn set_audio_tag(&mut self, tag: u16) {
        self.formatex.format_tag = tag;
        self.fourcc = match tag {
            0x00FF | 0x1610 => VlcFourcc::from_bytes(*b"mp4a"),
            0x0161 | 0x0162 => VlcFourcc::from_bytes(*b"WMAP"),
            0x0055 => VlcFourcc::from_bytes(*b"mp3 "),
            0x2000 => VlcFourcc::from_bytes(*b"ac-3"),
            0x2001 => VlcFourcc::from_bytes(*b"dtsc"),
            _ => self.fourcc,
        };
        if self.es_type == EsCategory::Unknown && self.fourcc.0 != 0 {
            self.es_type = EsCategory::Audio;
        }
    }

    /// Returns the normalized muxing FourCC matching `CodecParameters::initAndFillEsFmt`.
    pub fn resolved_fourcc(&self) -> VlcFourcc {
        let bytes = self.fourcc.to_bytes();
        match (self.es_type, &bytes) {
            (EsCategory::Video, b"AVC1" | b"AVCB" | b"H264") => VlcFourcc::from_bytes(*b"h264"),
            (EsCategory::Video, b"WVC1") => VlcFourcc::from_bytes(*b"VC-1"),
            (EsCategory::Audio, b"AACL") => VlcFourcc::from_bytes(*b"mp4a"),
            _ => self.fourcc,
        }
    }

    /// Returns the MP4 sample entry box FourCC used inside `stsd`.
    fn mp4_sample_entry_fourcc(&self) -> [u8; 4] {
        let resolved = self.resolved_fourcc().to_bytes();
        match &resolved {
            b"h264" => *b"avc1",
            b"VC-1" => *b"vc-1",
            b"WMAP" => *b"wma ",
            other => *other,
        }
    }
}

fn decode_hex(hex: &str) -> VlcResult<Vec<u8>> {
    let bytes = hex.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err(VlcError::InvalidArg(
            "CodecPrivateData hex string must have even length".to_string(),
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> VlcResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hex byte 0x{b:02x} in CodecPrivateData"
        ))),
    }
}

/// Abstract media representation interface (`adaptive::playlist::BaseRepresentation`).
pub trait BaseRepresentation {
    /// Returns Smooth Streaming [`CodecParameters`] when this representation is a
    /// `QualityLevel`, or `None` otherwise (mirroring `dynamic_cast<QualityLevel *>(rep)`).
    fn codec_parameters(&self) -> Option<&CodecParameters>;

    /// Optional representation identifier for diagnostics/chunk tagging.
    fn representation_id(&self) -> &str {
        ""
    }
}

/// Concrete Smooth Streaming quality level (`smooth::playlist::QualityLevel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QualityLevel {
    pub id: String,
    pub bandwidth: u64,
    pub codec_parameters: CodecParameters,
}

impl QualityLevel {
    pub fn new(id: impl Into<String>, codec_parameters: CodecParameters) -> Self {
        Self {
            id: id.into(),
            bandwidth: 0,
            codec_parameters,
        }
    }
}

impl BaseRepresentation for QualityLevel {
    fn codec_parameters(&self) -> Option<&CodecParameters> {
        Some(&self.codec_parameters)
    }

    fn representation_id(&self) -> &str {
        &self.id
    }
}

/// In-memory initialization/media chunk (`adaptive::playlist::SegmentChunk` backed by
/// `smooth::http::MemoryChunkSource`).
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentChunk {
    chunk_type: ChunkType,
    frame: Option<VlcFrame>,
    read_offset: usize,
    content_length: usize,
    representation_id: String,
}

impl SegmentChunk {
    /// Creates a new memory-backed [`SegmentChunk`] from an initialized [`VlcFrame`].
    pub fn new(
        chunk_type: ChunkType,
        frame: VlcFrame,
        representation_id: impl Into<String>,
    ) -> Self {
        let content_length = frame.data.len();
        Self {
            chunk_type,
            frame: Some(frame),
            read_offset: 0,
            content_length,
            representation_id: representation_id.into(),
        }
    }

    pub fn chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    pub fn content_length(&self) -> usize {
        self.content_length
    }

    pub fn bytes_read(&self) -> usize {
        self.read_offset
    }

    pub fn has_more_data(&self) -> bool {
        self.frame
            .as_ref()
            .is_some_and(|f| self.read_offset < f.data.len())
    }

    pub fn representation_id(&self) -> &str {
        &self.representation_id
    }

    pub fn data(&self) -> Option<&[u8]> {
        self.frame.as_ref().map(|f| f.data.as_slice())
    }

    /// Consumes and returns the entire backing frame (`MemoryChunkSource::readBlock`).
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        let frame = self.frame.take();
        if let Some(ref f) = frame {
            self.read_offset = f.data.len();
        }
        frame
    }

    /// Reads up to `to_read` bytes into a new [`VlcFrame`] (`MemoryChunkSource::read`).
    pub fn read(&mut self, to_read: usize) -> Option<VlcFrame> {
        let frame = self.frame.as_ref()?;
        let remaining = frame.data.len().saturating_sub(self.read_offset);
        let n = remaining.min(to_read);
        if n == 0 {
            return None;
        }
        let slice = frame.data[self.read_offset..self.read_offset + n].to_vec();
        self.read_offset += n;
        Some(VlcFrame::new(slice))
    }
}

/// Base initialization segment fields (`adaptive::playlist::InitSegment` / `ISegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InitSegment {
    pub parent_url: Option<String>,
    pub start_time: ScaledTime,
    pub duration: VlcTick,
    pub sequence: u64,
    pub discontinuity: bool,
}

impl InitSegment {
    pub fn new(parent: Option<&dyn ICanonicalUrl>) -> Self {
        Self {
            parent_url: parent.map(|p| p.url_segment()),
            start_time: 0,
            duration: VLC_TICK_INVALID,
            sequence: 0,
            discontinuity: false,
        }
    }
}

/// Synthesized MP4 initialization segment for Smooth Streaming playlists
/// (`smooth::playlist::ForgedInitSegment`).
///
/// Smooth Streaming manifests do not reference an external MP4 init file; instead,
/// this segment forges an `ftyp` + `moov` box in memory from the representation's
/// [`CodecParameters`] and stream metadata (`width`, `height`, `language`, `timescale`,
/// `duration`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ForgedInitSegment {
    base: InitSegment,
    stream_type: String,
    language: String,
    width: u32,
    height: u32,
    track_id: u32,
    timescale: Timescale,
}

impl fmt::Display for ForgedInitSegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ForgedInitSegment(type={}, track_id={}, {}x{}, timescale={}, duration={})",
            self.stream_type,
            self.track_id,
            self.width,
            self.height,
            self.timescale.scale(),
            self.base.duration
        )
    }
}

impl ForgedInitSegment {
    /// Constructs a new [`ForgedInitSegment`] (`ForgedInitSegment::ForgedInitSegment`).
    pub fn new(
        parent: Option<&dyn ICanonicalUrl>,
        stream_type: impl Into<String>,
        timescale: u64,
        duration: VlcTick,
    ) -> Self {
        let mut base = InitSegment::new(parent);
        base.duration = duration;
        Self {
            base,
            stream_type: stream_type.into(),
            language: String::new(),
            width: 0,
            height: 0,
            track_id: FORGED_MOOV_TRACK_ID,
            timescale: Timescale::new(timescale),
        }
    }

    /// Sets the video frame dimensions (`ForgedInitSegment::setVideoSize`).
    pub fn set_video_size(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    /// Sets the Smooth Streaming track identifier (`ForgedInitSegment::setTrackID`).
    pub fn set_track_id(&mut self, track_id: u32) {
        self.track_id = track_id;
    }

    /// Sets the ISO-639 language string (`ForgedInitSegment::setLanguage`).
    pub fn set_language(&mut self, language: impl Into<String>) {
        self.language = language.into();
    }

    /// Returns the inherited [`InitSegment`] metadata.
    pub fn base(&self) -> &InitSegment {
        &self.base
    }

    /// Returns the Smooth Streaming stream type string (e.g. `"video"`, `"audio"`, `"text"`).
    pub fn stream_type(&self) -> &str {
        &self.stream_type
    }

    /// Returns the configured track language string.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Returns `(width, height)` set via [`Self::set_video_size`].
    pub fn video_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the track ID set via [`Self::set_track_id`].
    pub fn track_id(&self) -> u32 {
        self.track_id
    }

    /// Returns the segment [`Timescale`].
    pub fn timescale(&self) -> Timescale {
        self.timescale
    }

    /// Returns the segment duration.
    pub fn duration(&self) -> VlcTick {
        self.base.duration
    }

    /// Forges an MP4 initialization [`SegmentChunk`] for `rep`
    /// (`ForgedInitSegment::toChunk`).
    pub fn to_chunk(
        &self,
        _resources: Option<&SharedResources>,
        _index: usize,
        rep: &dyn BaseRepresentation,
    ) -> VlcResult<SegmentChunk> {
        let codec_params = rep.codec_parameters().ok_or_else(|| {
            VlcError::InvalidArg("representation is not a Smooth QualityLevel".to_string())
        })?;
        let moov = self.build_moov_box(codec_params)?;
        Ok(SegmentChunk::new(
            ChunkType::Init,
            moov,
            rep.representation_id(),
        ))
    }

    /// Forges the complete `ftyp` + `moov` initialization buffer
    /// (`ForgedInitSegment::buildMoovBox`).
    fn build_moov_box(&self, codec_params: &CodecParameters) -> VlcResult<VlcFrame> {
        if codec_params.es_type == EsCategory::Unknown || codec_params.fourcc.0 == 0 {
            return Err(VlcError::Unsupported(
                "cannot forge Smooth Streaming moov box without codec fourcc and ES category"
                    .to_string(),
            ));
        }

        let movie_duration_ticks = self.timescale.to_time(self.base.duration);
        let movie_duration_ms = ms_from_vlc_tick(movie_duration_ticks)
            .clamp(0, u32::MAX as i64) as u32;
        let media_timescale = (self.timescale.scale().min(u32::MAX as u64) as u32).max(1);
        let media_duration = self.base.duration.clamp(0, u32::MAX as i64) as u32;

        let mut writer = Mp4BoxWriter::new();

        // `ftyp` box: major `isml` (v1), compatible `isom`, `piff`, `iso2`, `smoo`.
        writer.box_with(*b"ftyp", |w| {
            w.write_fourcc(BRAND_ISML);
            w.write_u32_be(0x01);
            w.write_fourcc(BRAND_ISOM);
            w.write_fourcc(BRAND_PIFF);
            w.write_fourcc(BRAND_ISO2);
            w.write_fourcc(BRAND_SMOO);
        });

        // `moov` box
        writer.box_with(*b"moov", |moov| {
            // `mvhd` (version 0)
            moov.full_box_with(*b"mvhd", 0, 0, |mvhd| {
                mvhd.write_u32_be(0); // creation_time
                mvhd.write_u32_be(0); // modification_time
                mvhd.write_u32_be(MOOV_MOVIE_TIMESCALE);
                mvhd.write_u32_be(movie_duration_ms);
                mvhd.write_u32_be(0x0001_0000); // rate 1.0
                mvhd.write_u16_be(0x0100); // volume 1.0
                mvhd.write_zeros(10); // reserved
                write_unity_matrix(mvhd);
                mvhd.write_zeros(24); // pre_defined[6]
                mvhd.write_u32_be(FORGED_MOOV_TRACK_ID + 1); // next_track_ID
            });

            // `trak`
            moov.box_with(*b"trak", |trak| {
                // `tkhd` (version 0, flags = enabled | in_movie | in_preview)
                trak.full_box_with(*b"tkhd", 0, 0x00_0007, |tkhd| {
                    tkhd.write_u32_be(0); // creation_time
                    tkhd.write_u32_be(0); // modification_time
                    tkhd.write_u32_be(FORGED_MOOV_TRACK_ID);
                    tkhd.write_u32_be(0); // reserved
                    tkhd.write_u32_be(movie_duration_ms);
                    tkhd.write_zeros(8); // reserved[2]
                    tkhd.write_u16_be(0); // layer
                    tkhd.write_u16_be(0); // alternate_group
                    tkhd.write_u16_be(if codec_params.es_type == EsCategory::Audio {
                        0x0100
                    } else {
                        0
                    });
                    tkhd.write_u16_be(0); // reserved
                    write_unity_matrix(tkhd);
                    let (w_fp, h_fp) = if codec_params.es_type == EsCategory::Video {
                        (self.width << 16, self.height << 16)
                    } else {
                        (0, 0)
                    };
                    tkhd.write_u32_be(w_fp);
                    tkhd.write_u32_be(h_fp);
                });

                // `mdia`
                trak.box_with(*b"mdia", |mdia| {
                    // `mdhd` (version 0)
                    mdia.full_box_with(*b"mdhd", 0, 0, |mdhd| {
                        mdhd.write_u32_be(0); // creation_time
                        mdhd.write_u32_be(0); // modification_time
                        mdhd.write_u32_be(media_timescale);
                        mdhd.write_u32_be(media_duration);
                        mdhd.write_u16_be(pack_iso639_language(&self.language));
                        mdhd.write_u16_be(0); // pre_defined
                    });

                    // `hdlr` (version 0)
                    mdia.full_box_with(*b"hdlr", 0, 0, |hdlr| {
                        hdlr.write_u32_be(0); // pre_defined
                        let (handler_type, handler_name): ([u8; 4], &[u8]) =
                            match codec_params.es_type {
                                EsCategory::Video => (*b"vide", b"VideoHandler\0"),
                                EsCategory::Audio => (*b"soun", b"SoundHandler\0"),
                                EsCategory::Spu => (*b"subt", b"SubtitleHandler\0"),
                                _ => (*b"meta", b"DataHandler\0"),
                            };
                        hdlr.write_bytes(&handler_type);
                        hdlr.write_zeros(12); // reserved[3]
                        hdlr.write_bytes(handler_name);
                    });

                    // `minf`
                    mdia.box_with(*b"minf", |minf| {
                        match codec_params.es_type {
                            EsCategory::Video => {
                                minf.full_box_with(*b"vmhd", 0, 1, |vmhd| {
                                    vmhd.write_zeros(8);
                                });
                            }
                            EsCategory::Audio => {
                                minf.full_box_with(*b"smhd", 0, 0, |smhd| {
                                    smhd.write_zeros(4);
                                });
                            }
                            _ => {
                                minf.full_box_with(*b"nmhd", 0, 0, |_| {});
                            }
                        }

                        // `dinf` -> `dref` -> `url `
                        minf.box_with(*b"dinf", |dinf| {
                            dinf.full_box_with(*b"dref", 0, 0, |dref| {
                                dref.write_u32_be(1);
                                dref.full_box_with(*b"url ", 0, 1, |_| {});
                            });
                        });

                        // `stbl`
                        minf.box_with(*b"stbl", |stbl| {
                            stbl.full_box_with(*b"stsd", 0, 0, |stsd| {
                                stsd.write_u32_be(1); // entry_count
                                let entry_tag = codec_params.mp4_sample_entry_fourcc();
                                stsd.box_with(entry_tag, |entry| {
                                    entry.write_zeros(6); // reserved
                                    entry.write_u16_be(1); // data_reference_index
                                    match codec_params.es_type {
                                        EsCategory::Video => {
                                            entry.write_zeros(16); // pre_defined + reserved
                                            entry.write_u16_be(self.width.min(u16::MAX as u32) as u16);
                                            entry.write_u16_be(self.height.min(u16::MAX as u32) as u16);
                                            entry.write_u32_be(0x0048_0000); // horizresolution 72 dpi
                                            entry.write_u32_be(0x0048_0000); // vertresolution 72 dpi
                                            entry.write_u32_be(0); // reserved
                                            entry.write_u16_be(1); // frame_count
                                            entry.write_zeros(32); // compressorname
                                            entry.write_u16_be(0x0018); // depth 24-bit
                                            entry.write_u16_be(0xFFFF); // pre_defined (-1)
                                            if !codec_params.extradata.is_empty() {
                                                let config_tag = if &entry_tag == b"avc1" {
                                                    *b"avcC"
                                                } else if &entry_tag == b"vc-1" {
                                                    *b"dvc1"
                                                } else {
                                                    *b"glbl"
                                                };
                                                entry.box_with(config_tag, |cfg| {
                                                    cfg.write_bytes(&codec_params.extradata);
                                                });
                                            }
                                        }
                                        EsCategory::Audio => {
                                            entry.write_zeros(8); // reserved
                                            let channels = if codec_params.formatex.channels == 0 {
                                                2
                                            } else {
                                                codec_params.formatex.channels
                                            };
                                            let bits = if codec_params.formatex.bits_per_sample == 0 {
                                                16
                                            } else {
                                                codec_params.formatex.bits_per_sample
                                            };
                                            entry.write_u16_be(channels);
                                            entry.write_u16_be(bits);
                                            entry.write_u16_be(0); // pre_defined
                                            entry.write_u16_be(0); // reserved
                                            entry.write_u32_be(
                                                codec_params.formatex.samples_per_sec << 16,
                                            );
                                            if !codec_params.extradata.is_empty() {
                                                entry.box_with(*b"glbl", |cfg| {
                                                    cfg.write_bytes(&codec_params.extradata);
                                                });
                                            }
                                        }
                                        _ => {
                                            if !codec_params.extradata.is_empty() {
                                                entry.write_bytes(&codec_params.extradata);
                                            }
                                        }
                                    }
                                });
                            });

                            // Empty sample tables required for fragmented MP4 init segments.
                            stbl.full_box_with(*b"stts", 0, 0, |b| b.write_u32_be(0));
                            stbl.full_box_with(*b"stsc", 0, 0, |b| b.write_u32_be(0));
                            stbl.full_box_with(*b"stsz", 0, 0, |b| {
                                b.write_u32_be(0);
                                b.write_u32_be(0);
                            });
                            stbl.full_box_with(*b"stco", 0, 0, |b| b.write_u32_be(0));
                        });
                    });
                });
            });

            // `mvex` -> `trex` for fragmented Smooth Streaming playback
            moov.box_with(*b"mvex", |mvex| {
                mvex.full_box_with(*b"trex", 0, 0, |trex| {
                    trex.write_u32_be(FORGED_MOOV_TRACK_ID);
                    trex.write_u32_be(1); // default_sample_description_index
                    trex.write_u32_be(0); // default_sample_duration
                    trex.write_u32_be(0); // default_sample_size
                    trex.write_u32_be(0); // default_sample_flags
                });
            });
        });

        let mut frame = VlcFrame::new(writer.into_inner());
        frame.length = movie_duration_ticks;
        Ok(frame)
    }
}

/// Packs a 3-letter ISO-639-2/T language code into the 16-bit `mdhd` format.
/// Defaults to `"und"` (`0x55C4`) when `lang` is empty or non-3-letter ASCII.
fn pack_iso639_language(lang: &str) -> u16 {
    let b = lang.as_bytes();
    if b.len() == 3 && b.iter().all(|c| c.is_ascii_alphabetic()) {
        let c0 = ((b[0].to_ascii_lowercase() - 0x60) & 0x1F) as u16;
        let c1 = ((b[1].to_ascii_lowercase() - 0x60) & 0x1F) as u16;
        let c2 = ((b[2].to_ascii_lowercase() - 0x60) & 0x1F) as u16;
        (c0 << 10) | (c1 << 5) | c2
    } else {
        0x55C4 // "und"
    }
}

fn write_unity_matrix(w: &mut Mp4BoxWriter) {
    const UNITY_MATRIX: [u32; 9] = [
        0x0001_0000, 0, 0,
        0, 0x0001_0000, 0,
        0, 0, 0x4000_0000,
    ];
    for entry in UNITY_MATRIX {
        w.write_u32_be(entry);
    }
}

/// Big-endian ISO BMFF box writer with automatic size back-patching.
struct Mp4BoxWriter {
    buf: Vec<u8>,
}

impl Mp4BoxWriter {
    fn new() -> Self {
        Self {
            buf: Vec::with_capacity(512),
        }
    }

    fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn write_u16_be(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_u32_be(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn write_bytes(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    fn write_zeros(&mut self, count: usize) {
        self.buf.resize(self.buf.len() + count, 0);
    }

    fn write_fourcc(&mut self, fcc: VlcFourcc) {
        self.buf.extend_from_slice(&fcc.to_bytes());
    }

    fn box_with(&mut self, tag: [u8; 4], body: impl FnOnce(&mut Self)) {
        let start = self.buf.len();
        self.write_u32_be(0);
        self.write_bytes(&tag);
        body(self);
        let len = (self.buf.len() - start) as u32;
        self.buf[start..start + 4].copy_from_slice(&len.to_be_bytes());
    }

    fn full_box_with(&mut self, tag: [u8; 4], version: u8, flags: u32, body: impl FnOnce(&mut Self)) {
        self.box_with(tag, |w| {
            w.write_u8(version);
            let f = flags.to_be_bytes();
            w.write_bytes(&f[1..4]);
            body(w);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyRepresentation;
    impl BaseRepresentation for DummyRepresentation {
        fn codec_parameters(&self) -> Option<&CodecParameters> {
            None
        }
    }

    #[test]
    fn constructor_defaults_and_setters() {
        let parent = CanonicalUrl::new("https://example.invalid/Manifest", None);
        let mut seg = ForgedInitSegment::new(Some(&parent), "video", 10_000_000, 20_000_000);

        assert_eq!(seg.stream_type(), "video");
        assert_eq!(seg.timescale().scale(), 10_000_000);
        assert!(seg.timescale().is_valid());
        assert_eq!(seg.duration(), 20_000_000);
        assert_eq!(seg.video_size(), (0, 0));
        assert_eq!(seg.track_id(), 1);
        assert_eq!(seg.language(), "");
        assert_eq!(
            seg.base().parent_url.as_deref(),
            Some("https://example.invalid/Manifest")
        );

        seg.set_video_size(1920, 1080);
        seg.set_track_id(2);
        seg.set_language("eng");

        assert_eq!(seg.video_size(), (1920, 1080));
        assert_eq!(seg.track_id(), 2);
        assert_eq!(seg.language(), "eng");
    }

    #[test]
    fn to_chunk_forges_valid_video_ftyp_and_moov() {
        let mut seg = ForgedInitSegment::new(None, "video", 10_000_000, 100_000_000);
        seg.set_video_size(1280, 720);
        seg.set_language("fra");

        let mut codec = CodecParameters::new();
        codec.set_fourcc("AVC1");
        codec
            .set_codec_private_data("0164001f")
            .expect("valid hex");
        let rep = QualityLevel::new("video-1280x720", codec);

        let resources = SharedResources::new();
        let mut chunk = seg
            .to_chunk(Some(&resources), 0, &rep)
            .expect("forged init chunk should succeed");

        assert_eq!(chunk.chunk_type(), ChunkType::Init);
        assert!(chunk.has_more_data());
        let bytes = chunk.data().expect("chunk has bytes").to_vec();

        // Verify ftyp box at offset 0 with Smooth Streaming brands.
        let ftyp_size = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        assert_eq!(&bytes[4..8], b"ftyp");
        assert_eq!(&bytes[8..12], b"isml");
        assert_eq!(u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]), 1);
        assert_eq!(&bytes[16..20], b"isom");
        assert_eq!(&bytes[20..24], b"piff");
        assert_eq!(&bytes[24..28], b"iso2");
        assert_eq!(&bytes[28..32], b"smoo");
        assert_eq!(ftyp_size, 32);

        // Verify moov box immediately follows ftyp and spans the rest of the chunk.
        let moov_size =
            u32::from_be_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]) as usize;
        assert_eq!(&bytes[36..40], b"moov");
        assert_eq!(ftyp_size + moov_size, bytes.len());
        assert!(bytes.windows(4).any(|w| w == b"avc1"));
        assert!(bytes.windows(4).any(|w| w == b"avcC"));
        assert!(bytes.windows(4).any(|w| w == b"mvex"));

        // Verify MemoryChunkSource-like incremental read and read_block.
        let head = chunk.read(8).expect("partial read");
        assert_eq!(&head.data, &bytes[0..8]);
        assert_eq!(chunk.bytes_read(), 8);
        let full = chunk.read_block().expect("read_block");
        assert_eq!(full.length, vlc_tick_from_sec(10));
        assert!(!chunk.has_more_data());
    }

    #[test]
    fn to_chunk_rejects_non_quality_level_and_invalid_codec() {
        let seg = ForgedInitSegment::new(None, "audio", 48_000, 48_000);
        let dummy = DummyRepresentation;
        assert!(matches!(
            seg.to_chunk(None, 0, &dummy),
            Err(VlcError::InvalidArg(_))
        ));

        let unconfigured_rep = QualityLevel::new("empty", CodecParameters::new());
        assert!(matches!(
            seg.to_chunk(None, 0, &unconfigured_rep),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn timescale_conversions_and_iso639_packing() {
        let ts = Timescale::new(10_000_000);
        assert_eq!(ts.to_time(25_000_000), vlc_tick_from_ms(2_500));
        assert_eq!(ts.to_scaled(vlc_tick_from_sec(3)), 30_000_000);
        assert_eq!(Timescale::new(0).to_time(12345), VLC_TICK_INVALID);

        assert_eq!(pack_iso639_language("eng"), 0x15C7);
        assert_eq!(pack_iso639_language("und"), 0x55C4);
        assert_eq!(pack_iso639_language(""), 0x55C4);
    }
}
