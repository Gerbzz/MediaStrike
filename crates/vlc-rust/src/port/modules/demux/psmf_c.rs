//! Pure-Rust port of `videolan/vlc` `modules/demux/psmf.c` (Sony PlayStation Movie Format demuxer).
//!
//! Upstream source: `modules/demux/psmf.c` (~1302 LOC)
//! Copyright (C) 2026 VideoLabs, VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Minimum PSMF file header size in bytes (`PSMF_MIN_HEADER_SIZE`).
pub const PSMF_MIN_HEADER_SIZE: usize = 0x82;
/// Size of each stream descriptor entry in bytes (`PSMF_STREAM_DESC_SIZE`).
pub const PSMF_STREAM_DESC_SIZE: usize = 16;
/// Size of each entry-point map entry in bytes (`PSMF_ENTRYPOINTS_ENTRY_SIZE`).
pub const PSMF_ENTRYPOINTS_ENTRY_SIZE: usize = 10;
/// Size of each mark entry in bytes (`PSMF_MARK_ENTRY_SIZE`).
pub const PSMF_MARK_ENTRY_SIZE: usize = 40;
/// Chapter mark entry type (`PSMF_MARK_TYPE_CHAPTER`).
pub const PSMF_MARK_TYPE_CHAPTER: u8 = 0x05;
/// Event mark entry type (`PSMF_MARK_TYPE_EVENT`).
pub const PSMF_MARK_TYPE_EVENT: u8 = 0x10;
/// MPEG-PS packet alignment size (`PSMF_PS_PACKET_SIZE`).
pub const PSMF_PS_PACKET_SIZE: usize = 2048;
/// Maximum number of streams allowed in a PSMF header (`PSMF_MAX_STREAMS`).
pub const PSMF_MAX_STREAMS: usize = 128;
/// Maximum PSMF metadata header size (`PSMF_MAX_HEADER_SIZE`).
pub const PSMF_MAX_HEADER_SIZE: usize = 16 * 1024 * 1024;

/// MPEG PES Private Stream 1 ID (`PSMF_PES_PRIVATE_STREAM_1`).
pub const PSMF_PES_PRIVATE_STREAM_1: u8 = 0xBD;
/// Base PS demux ID for Private Stream 1 substreams (`PSMF_PS_PRIVATE_ID_BASE`).
pub const PSMF_PS_PRIVATE_ID_BASE: u16 = 0xBD00;

/// ATRAC3+ frame sync word (`0x0FD0`).
pub const ATRAC3P_SYNC_WORD: u16 = 0x0FD0;
/// Fixed samples per ATRAC3+ frame (`2048`).
pub const ATRAC3P_SAMPLES_PER_FRAME: u32 = 2048;
/// PSMF 90 kHz MPEG-TS/PS timestamp clock rate.
pub const PSMF_TIMESCALE: u64 = 90_000;

/// Block flag indicating stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Demux update flag indicating seekpoint change (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0001;

/// Codec FourCC for H.264 (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// Codec FourCC for ATRAC3+ (`VLC_CODEC_ATRAC3P`).
pub const VLC_CODEC_ATRAC3P: VlcFourcc = VlcFourcc::from_bytes(*b"atrp");
/// Codec FourCC for signed 16-bit little-endian PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Channel mask constants matching VLC `AOUT_CHANS_*`.
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_BACK: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// ATRAC3+ channel layouts indexed by `channel_id` (`atrac3p_channel_layouts`).
pub const ATRAC3P_CHANNEL_LAYOUTS: [u32; 9] = [
    0, // invalid
    AOUT_CHANS_MONO,
    AOUT_CHANS_STEREO,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_6_1_BACK,
    AOUT_CHANS_7_1,
];

/// Big-endian 16-bit reader (`GetWBE`).
#[inline]
pub fn get_wbe(p: &[u8]) -> u16 {
    u16::from_be_bytes([p[0], p[1]])
}

/// Big-endian 32-bit reader (`GetDWBE`).
#[inline]
pub fn get_dwbe(p: &[u8]) -> u32 {
    u32::from_be_bytes([p[0], p[1], p[2], p[3]])
}

/// Big-endian 48-bit unsigned reader (`GetQW48BE`).
#[inline]
pub fn get_qw48be(p: &[u8]) -> u64 {
    ((p[0] as u64) << 40)
        | ((p[1] as u64) << 32)
        | ((p[2] as u64) << 24)
        | ((p[3] as u64) << 16)
        | ((p[4] as u64) << 8)
        | (p[5] as u64)
}

/// Converts sample/clock ticks at `rate` Hz to `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub fn vlc_tick_from_samples(samples: i64, rate: u64) -> VlcTick {
    if rate == 0 {
        return VLC_TICK_INVALID;
    }
    let val = (samples as i128 * CLOCK_FREQ as i128) / (rate as i128);
    val.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
}

/// Converts `VlcTick` to samples/clock ticks at `rate` Hz (`samples_from_vlc_tick`).
#[inline]
pub fn samples_from_vlc_tick(tick: VlcTick, rate: u64) -> i64 {
    let val = (tick as i128 * rate as i128) / (CLOCK_FREQ as i128);
    val.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Parsed ATRAC3+ frame header (`atrac3p_header_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Atrac3pHeader {
    pub rate: u32,
    pub channel_id: u32,
    pub frame_size: u32,
    pub samples_per_frame: u32,
    pub bitrate: u32,
}

/// Parses an ATRAC3+ frame header (`atrac3p_parse_header`).
pub fn atrac3p_parse_header(data: &[u8]) -> Option<Atrac3pHeader> {
    const RATES: [u32; 8] = [32000, 44100, 48000, 88200, 96000, 0, 0, 0];
    if data.len() < 4 || get_wbe(data) != ATRAC3P_SYNC_WORD {
        return None;
    }

    let cfg = get_wbe(&data[2..4]);
    let rate_idx = ((cfg >> 13) & 7) as usize;

    let rate = RATES[rate_idx];
    let channel_id = ((cfg >> 10) & 7) as u32;
    let frame_size = (((cfg & 0x3ff) << 3) + 8) as u32;
    let samples_per_frame = ATRAC3P_SAMPLES_PER_FRAME;

    if rate == 0 || channel_id == 0 || frame_size == 0 {
        return None;
    }

    let bitrate = ((frame_size as u64 * 8 * rate as u64) / samples_per_frame as u64) as u32;

    Some(Atrac3pHeader {
        rate,
        channel_id,
        frame_size,
        samples_per_frame,
        bitrate,
    })
}

/// Entry-point index entry (`psmf_ep_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PsmfEntryPoint {
    pub pts: u32,
    pub packet: u32,
    pub index: u8,
    pub pic_offset: u8,
}

/// Stream descriptor parsed from the PSMF header (`psmf_stream_descriptor_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsmfStreamDescriptor {
    pub ps_id: u16,
    pub data: [u8; PSMF_STREAM_DESC_SIZE],
}

/// Computes the PS stream identifier for a 16-byte PSMF descriptor (`psmf_DescriptorId`).
pub fn psmf_descriptor_id(desc: &[u8; PSMF_STREAM_DESC_SIZE]) -> u16 {
    let stream_id = desc[0];
    if stream_id == PSMF_PES_PRIVATE_STREAM_1 {
        PSMF_PS_PRIVATE_ID_BASE | (desc[1] as u16)
    } else {
        stream_id as u16
    }
}

/// Chapter/event seekpoint (`seekpoint_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsmfSeekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

/// Input title metadata containing seekpoints (`input_title_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PsmfTitle {
    pub length: VlcTick,
    pub seekpoints: Vec<PsmfSeekpoint>,
}

/// Audio format metadata inside `EsFormat`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u32,
    pub physical_channels: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            id: -1,
            category,
            codec,
            packetized: true,
            bitrate: 0,
            audio: AudioFormat::default(),
        }
    }
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EsOutId(pub usize);

/// Downstream `es_out_t` interface intercepted by `PsmfEsOut`.
pub trait EsOutSink {
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId>;
    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: EsOutId);
    fn set_es_fmt(&mut self, id: EsOutId, fmt: &EsFormat) -> VlcResult<()>;
}

/// Per-stream ATRAC3+ reassembly state (`psmf_atrac_es_t`).
#[derive(Debug, Clone)]
pub struct PsmfAtracEs {
    pub id: EsOutId,
    pub fmt: EsFormat,
    pub header: Atrac3pHeader,
    pub configured: bool,
    pub frame_header: [u8; 8],
    pub frame_header_size: usize,
    pub frame: Option<VlcFrame>,
}

impl PsmfAtracEs {
    fn new(id: EsOutId, fmt: EsFormat) -> Self {
        Self {
            id,
            fmt,
            header: Atrac3pHeader::default(),
            configured: false,
            frame_header: [0u8; 8],
            frame_header_size: 0,
            frame: None,
        }
    }

    /// Resets incomplete frame/header state (`psmf_atrac_Reset`).
    pub fn reset(&mut self) {
        self.frame = None;
        self.frame_header_size = 0;
    }

    fn update_format(
        &mut self,
        dst: &mut dyn EsOutSink,
        header: &Atrac3pHeader,
    ) -> VlcResult<()> {
        if header.channel_id == 0 || (header.channel_id as usize) >= ATRAC3P_CHANNEL_LAYOUTS.len() {
            return Err(VlcError::Generic(format!(
                "invalid ATRAC3+ channel_id {}",
                header.channel_id
            )));
        }

        if self.configured
            && self.header.rate == header.rate
            && self.header.channel_id == header.channel_id
            && self.header.frame_size == header.frame_size
        {
            return Ok(());
        }

        self.fmt.bitrate = header.bitrate;
        self.fmt.audio.rate = header.rate;
        self.fmt.audio.channels = header.channel_id;
        self.fmt.audio.physical_channels =
            ATRAC3P_CHANNEL_LAYOUTS[self.fmt.audio.channels as usize];
        self.fmt.audio.blockalign = header.frame_size;
        self.fmt.audio.bytes_per_frame = header.frame_size;

        dst.set_es_fmt(self.id, &self.fmt)?;

        self.header = *header;
        self.configured = true;
        Ok(())
    }

    fn start_frame(
        &mut self,
        dst: &mut dyn EsOutSink,
        header_data: &[u8; 8],
        source: &VlcFrame,
        ts_used: &mut bool,
    ) -> VlcResult<()> {
        let header = atrac3p_parse_header(header_data)
            .ok_or_else(|| VlcError::Generic("invalid ATRAC3+ header".to_owned()))?;

        self.update_format(dst, &header)?;

        let mut frame = VlcFrame::new(Vec::with_capacity(header.frame_size as usize));
        if *ts_used {
            frame.pts = VLC_TICK_INVALID;
            frame.dts = VLC_TICK_INVALID;
            frame.length = 0;
            frame.flags = source.flags & !BLOCK_FLAG_DISCONTINUITY;
        } else {
            frame.pts = source.pts;
            frame.dts = source.dts;
            frame.length = source.length;
            frame.flags = source.flags;
            *ts_used = true;
        }
        frame.nb_samples = header.samples_per_frame;
        self.frame = Some(frame);
        self.append(dst, header_data)
    }

    fn append(&mut self, dst: &mut dyn EsOutSink, data: &[u8]) -> VlcResult<()> {
        if !self.configured {
            return Err(VlcError::Generic("ATRAC3+ stream not configured".to_owned()));
        }

        let target_size = self.header.frame_size as usize;
        let frame = self
            .frame
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing active ATRAC3+ frame".to_owned()))?;

        let missing = target_size.saturating_sub(frame.data.len());
        if data.len() > missing {
            return Err(VlcError::Generic(
                "ATRAC3+ payload exceeds frame size".to_owned(),
            ));
        }

        frame.data.extend_from_slice(data);
        if frame.data.len() != target_size {
            return Ok(());
        }

        let completed = self.frame.take().expect("checked frame is Some");
        dst.send(self.id, completed)
    }

    fn consume_header(
        &mut self,
        dst: &mut dyn EsOutSink,
        data: &[u8],
        pos: &mut usize,
        source: &VlcFrame,
        ts_used: &mut bool,
    ) -> VlcResult<()> {
        let needed = self.frame_header.len() - self.frame_header_size;
        let remaining = data.len() - *pos;
        let amount = remaining.min(needed);

        self.frame_header[self.frame_header_size..self.frame_header_size + amount]
            .copy_from_slice(&data[*pos..*pos + amount]);
        self.frame_header_size += amount;
        *pos += amount;

        if self.frame_header_size < self.frame_header.len() {
            return Ok(());
        }

        let header_copy = self.frame_header;
        let res = self.start_frame(dst, &header_copy, source, ts_used);
        self.frame_header_size = 0;
        res
    }

    fn consume_continuation(
        &mut self,
        dst: &mut dyn EsOutSink,
        data: &[u8],
        pos: &mut usize,
        continuation: usize,
    ) -> VlcResult<()> {
        let remaining = data.len() - *pos;
        if continuation > remaining {
            self.reset();
            return Err(VlcError::Generic(
                "ATRAC3+ continuation exceeds packet payload".to_owned(),
            ));
        }

        let Some(frame) = self.frame.as_ref() else {
            // Can't continue without existing data; skip to next packet.
            *pos += continuation;
            return Ok(());
        };

        let missing = (self.header.frame_size as usize).saturating_sub(frame.data.len());
        if continuation != missing {
            // Implicit vs sum accounting disagreed: discard corrupted partial frame.
            self.frame = None;
            *pos += continuation;
            return Ok(());
        }

        let slice = &data[*pos..*pos + continuation];
        let res = self.append(dst, slice);
        *pos += continuation;
        res
    }
}

/// Fake `es_out_t` interceptor handling PSMF stream descriptors and ATRAC3+ framing (`psmf_esout_priv_t`).
#[derive(Debug, Clone)]
pub struct PsmfEsOut {
    pub descriptors: Vec<PsmfStreamDescriptor>,
    pub atrac: Vec<PsmfAtracEs>,
}

impl PsmfEsOut {
    /// Creates a new `PsmfEsOut` from a PSMF header slice (`psmf_es_out_New`).
    pub fn new(header: &[u8], stream_count: u16) -> VlcResult<Self> {
        if (stream_count as usize) > PSMF_MAX_STREAMS {
            return Err(VlcError::Generic("too many PSMF streams".to_owned()));
        }

        let descriptors_size = (stream_count as usize) * PSMF_STREAM_DESC_SIZE;
        if PSMF_MIN_HEADER_SIZE > header.len()
            || descriptors_size > header.len() - PSMF_MIN_HEADER_SIZE
        {
            return Err(VlcError::Generic(
                "PSMF header too small for stream descriptors".to_owned(),
            ));
        }

        let mut descriptors = Vec::with_capacity(stream_count as usize);
        for i in 0..(stream_count as usize) {
            let offset = PSMF_MIN_HEADER_SIZE + i * PSMF_STREAM_DESC_SIZE;
            let mut data = [0u8; PSMF_STREAM_DESC_SIZE];
            data.copy_from_slice(&header[offset..offset + PSMF_STREAM_DESC_SIZE]);
            let ps_id = psmf_descriptor_id(&data);
            descriptors.push(PsmfStreamDescriptor { ps_id, data });
        }

        Ok(Self {
            descriptors,
            atrac: Vec::new(),
        })
    }

    /// Finds a stream descriptor by PS stream ID (`psmf_FindDescriptor`).
    pub fn find_descriptor(&self, id: i32) -> Option<&PsmfStreamDescriptor> {
        if id < 0 || id > u16::MAX as i32 {
            return None;
        }
        let target = id as u16;
        self.descriptors.iter().find(|d| d.ps_id == target)
    }

    fn find_atrac_mut(&mut self, id: EsOutId) -> Option<&mut PsmfAtracEs> {
        self.atrac.iter_mut().find(|s| s.id == id)
    }

    /// Intercepts `es_out_Add` (`psmf_es_out_callback_Add`).
    pub fn add(&mut self, dst: &mut dyn EsOutSink, source_fmt: &EsFormat) -> Option<EsOutId> {
        let descriptor = self.find_descriptor(source_fmt.id)?;
        let stream_id = descriptor.data[0];
        let private_id = descriptor.data[1];

        if (stream_id & 0xf0) == 0xe0 {
            let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_H264);
            fmt.packetized = false;
            return dst.add(&fmt);
        }

        if stream_id == PSMF_PES_PRIVATE_STREAM_1 {
            if (private_id & 0xf0) == 0x00 {
                let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_ATRAC3P);
                fmt.packetized = true;
                // Set common values for decoder initialization; updated on in-band config.
                fmt.audio.blockalign = 376;
                fmt.audio.bytes_per_frame = 376;
                fmt.audio.channels = 2;
                fmt.audio.physical_channels = AOUT_CHANS_STEREO;
                fmt.audio.rate = 44100;
                fmt.audio.frame_length = 2048;

                let id = dst.add(&fmt)?;
                self.atrac.push(PsmfAtracEs::new(id, fmt));
                return Some(id);
            } else if (private_id & 0xf0) == 0x10 {
                let channels = descriptor.data[14] as u32;
                if channels != 1 && channels != 2 {
                    return None;
                }
                if descriptor.data[15] != 2 {
                    // Only 44.1 kHz is supported
                    return None;
                }

                let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16L);
                fmt.packetized = true;
                fmt.bitrate = 44100 * channels * 16;
                fmt.audio.rate = 44100;
                fmt.audio.channels = channels;
                fmt.audio.physical_channels = if channels == 1 {
                    AOUT_CHANS_MONO
                } else {
                    AOUT_CHANS_STEREO
                };
                fmt.audio.bitspersample = 16;
                fmt.audio.blockalign = channels * 2;
                fmt.audio.bytes_per_frame = channels * 2;
                fmt.audio.frame_length = 1;
                return dst.add(&fmt);
            }
        }

        None
    }

    /// Intercepts `es_out_Send` (`psmf_es_out_callback_Send`).
    pub fn send(
        &mut self,
        dst: &mut dyn EsOutSink,
        id: EsOutId,
        block: VlcFrame,
    ) -> VlcResult<()> {
        let Some(state) = self.find_atrac_mut(id) else {
            return dst.send(id, block);
        };

        if (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            state.reset();
        }

        if block.data.len() < 2 {
            return Ok(());
        }

        let data = &block.data;
        let mut pos = 2usize; // skip stream_id (data[0]) and reserved (data[1])
        let mut ts_used = false;

        // Tricky fragmentation header: either 0x0FD0 ATRAC frame sync word on new frame,
        // or uint16_t continuation_size if continuing.
        let mut continuation: u16 = 0;
        if data.len() - pos >= 2 && get_wbe(&data[pos..pos + 2]) != ATRAC3P_SYNC_WORD {
            continuation = get_wbe(&data[pos..pos + 2]);
            pos += 2;
        }

        let res: VlcResult<()> = (|| {
            if state.frame_header_size != 0 {
                state.consume_header(dst, data, &mut pos, &block, &mut ts_used)?;
                if state.frame_header_size != 0 {
                    return Ok(());
                }
            } else if continuation != 0 {
                state.consume_continuation(dst, data, &mut pos, continuation as usize)?;
            } else if state.frame.is_some() {
                // Discontinuity/loss: discard incomplete frame.
                state.frame = None;
            }

            while pos < data.len() {
                if state.frame.is_none() {
                    state.consume_header(dst, data, &mut pos, &block, &mut ts_used)?;
                    if state.frame.is_none() {
                        continue;
                    }
                }

                let target_size = state.header.frame_size as usize;
                let current_len = state
                    .frame
                    .as_ref()
                    .map(|f| f.data.len())
                    .unwrap_or(0);
                let missing = target_size.saturating_sub(current_len);
                let amount = (data.len() - pos).min(missing);

                state.append(dst, &data[pos..pos + amount])?;
                pos += amount;
            }

            Ok(())
        })();

        if res.is_err() {
            state.reset();
        }

        res
    }

    /// Intercepts `es_out_Del` (`psmf_es_out_callback_Del`).
    pub fn del(&mut self, dst: &mut dyn EsOutSink, id: EsOutId) {
        if let Some(pos) = self.atrac.iter().position(|s| s.id == id) {
            self.atrac.remove(pos);
        }
        dst.del(id);
    }
}

/// Underlying byte stream interface (`stream_t`) used by `PsmfStream` and `PsmfDemux`.
pub trait PsmfSourceStream {
    fn can_seek(&self) -> bool;
    fn can_pause(&self) -> bool;
    fn can_control_pace(&self) -> bool;
    fn can_fast_seek(&self) -> bool;
    fn tell(&self) -> u64;
    fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn get_pts_delay(&self) -> VlcTick;
    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()>;
    fn peek(&mut self, size: usize) -> VlcResult<&[u8]>;
}

/// Bounded sub-stream window over `[base, base + size)` (`psmf_stream_sys_t`).
#[derive(Debug)]
pub struct PsmfStream<S: PsmfSourceStream> {
    pub source: S,
    pub base: u64,
    pub size: u64,
}

impl<S: PsmfSourceStream> PsmfStream<S> {
    /// Creates a new bounded sub-stream and seeks `source` to `base` (`psmf_stream_New`).
    pub fn new(mut source: S, base: u64, size: u64) -> VlcResult<Self> {
        source.seek(base)?;
        Ok(Self { source, base, size })
    }

    /// Returns whether the underlying stream can seek (`psmf_stream_CanSeek`).
    pub fn can_seek(&self) -> bool {
        self.source.can_seek()
    }

    /// Returns whether the underlying stream can pause (`psmf_stream_CanPause`).
    pub fn can_pause(&self) -> bool {
        self.source.can_pause()
    }

    /// Returns whether the underlying stream can control pace (`psmf_stream_CanControlPace`).
    pub fn can_control_pace(&self) -> bool {
        self.source.can_control_pace()
    }

    /// Returns whether the underlying stream supports fast seeking (`psmf_stream_CanFastSeek`).
    pub fn can_fast_seek(&self) -> bool {
        self.source.can_fast_seek()
    }

    /// Reads up to `buf.len()` bytes clamped to the bounded window (`psmf_stream_Read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let Some(pos) = self.source.tell().checked_sub(self.base) else {
            return Ok(0);
        };
        if pos >= self.size {
            return Ok(0);
        }

        let left = self.size - pos;
        let len = (buf.len() as u64).min(left) as usize;
        self.source.read_partial(&mut buf[..len])
    }

    /// Seeks within `[0, size]` relative to `base` (`psmf_stream_Seek`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if pos > self.size || pos > u64::MAX - self.base {
            return Err(VlcError::Generic(
                "PSMF stream seek position out of bounds".to_owned(),
            ));
        }
        self.source.seek(self.base + pos)
    }

    /// Returns the bounded sub-stream size (`psmf_stream_GetSize`).
    pub fn get_size(&self) -> u64 {
        self.size
    }

    /// Returns the underlying PTS delay (`psmf_stream_GetPtsDelay`).
    pub fn get_pts_delay(&self) -> VlcTick {
        self.source.get_pts_delay()
    }

    /// Forwards pause state to the underlying stream (`psmf_stream_SetPauseState`).
    pub fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
        self.source.set_pause_state(paused)
    }
}

/// Subordinate MPEG-PS demuxer interface (`sys->psdemux`) driven by `PsmfDemux`.
pub trait PsSubDemux {
    fn demux(&mut self, es_out: &mut PsmfEsOut, dst: &mut dyn EsOutSink) -> VlcResult<bool>;
    fn get_length(&self) -> VlcResult<VlcTick>;
    fn get_time(&self) -> VlcResult<VlcTick>;
    fn get_position(&self) -> VlcResult<f64>;
    fn set_position(&mut self, pos: f64, precise: bool) -> VlcResult<()>;
    fn set_time(&mut self, time: VlcTick, precise: bool) -> VlcResult<()>;
}

/// Control queries handled by `PsmfDemux::control`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PsmfControlQuery {
    GetLength,
    SetTime { time: VlcTick, precise: bool },
    SetPosition { pos: f64, precise: bool },
    GetPosition,
    GetTitleInfo,
    GetTitle,
    SetTitle(i32),
    GetSeekpoint,
    SetSeekpoint(i32),
    TestAndClearFlags(u32),
}

/// Control query response values returned by `PsmfDemux::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum PsmfControlResponse {
    Ack,
    Length(VlcTick),
    Position(f64),
    TitleInfo {
        titles: Vec<PsmfTitle>,
        title_offset: i32,
        chapter_offset: i32,
    },
    Title(i32),
    Seekpoint(i32),
    Flags(u32),
}

/// Parsed PSMF header metadata summary before initializing sub-demuxer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsmfHeaderSummary {
    pub version: [u8; 4],
    pub data_offset: u32,
    pub data_size: u32,
    pub stream_count: u16,
    pub metadata_need: usize,
}

/// Parses and validates the fixed PSMF header prefix and calculates `metadata_need` (`Open` step 1).
pub fn parse_psmf_header_summary(header: &[u8]) -> VlcResult<PsmfHeaderSummary> {
    if header.len() < PSMF_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("PSMF header too short".to_owned()));
    }

    if &header[0..4] != b"PSMF" {
        return Err(VlcError::Generic("missing PSMF magic".to_owned()));
    }

    if header[4] != b'0'
        || header[5] != b'0'
        || header[6] != b'1'
        || !header[7].is_ascii_digit()
    {
        return Err(VlcError::Generic("unsupported PSMF version".to_owned()));
    }

    let data_offset = get_dwbe(&header[8..12]);
    let data_size = get_dwbe(&header[12..16]);
    let stream_count = get_wbe(&header[0x80..0x82]);

    if (data_offset as usize) < PSMF_MIN_HEADER_SIZE
        || (data_offset as usize) > PSMF_MAX_HEADER_SIZE
        || (data_offset as usize & (PSMF_PS_PACKET_SIZE - 1)) != 0
        || data_size == 0
        || (stream_count as usize) > PSMF_MAX_STREAMS
    {
        return Err(VlcError::Generic("invalid PSMF header parameters".to_owned()));
    }

    let need = PSMF_MIN_HEADER_SIZE + (stream_count as usize) * PSMF_STREAM_DESC_SIZE;
    if need > data_offset as usize {
        return Err(VlcError::Generic(
            "PSMF stream descriptors exceed data_offset".to_owned(),
        ));
    }

    if header.len() < need {
        return Err(VlcError::Generic(
            "PSMF header truncated before stream descriptors".to_owned(),
        ));
    }

    let mut metadata_need = need;

    let mark_offset = get_dwbe(&header[0x10..0x14]) as usize;
    let mark_size = get_dwbe(&header[0x14..0x18]) as usize;
    if mark_offset != 0
        && mark_size >= 6
        && mark_offset <= data_offset as usize
        && mark_size <= (data_offset as usize) - mark_offset
    {
        metadata_need = metadata_need.max(mark_offset + mark_size);
    }

    for i in 0..(stream_count as usize) {
        let desc_off = PSMF_MIN_HEADER_SIZE + i * PSMF_STREAM_DESC_SIZE;
        let desc = &header[desc_off..desc_off + PSMF_STREAM_DESC_SIZE];
        if (desc[0] & 0xf0) != 0xe0 {
            continue;
        }

        let ep_offset = get_dwbe(&desc[4..8]) as usize;
        let ep_count = get_dwbe(&desc[8..12]) as usize;
        if ep_offset == 0 || ep_count == 0 {
            continue;
        }

        let Some(ep_bytes) = ep_count.checked_mul(PSMF_ENTRYPOINTS_ENTRY_SIZE) else {
            continue;
        };

        if ep_offset > data_offset as usize || ep_bytes > (data_offset as usize) - ep_offset {
            continue;
        }

        metadata_need = metadata_need.max(ep_offset + ep_bytes);
    }

    if metadata_need > data_offset as usize {
        return Err(VlcError::Generic(
            "PSMF metadata exceeds data_offset".to_owned(),
        ));
    }

    Ok(PsmfHeaderSummary {
        version: [header[4], header[5], header[6], header[7]],
        data_offset,
        data_size,
        stream_count,
        metadata_need,
    })
}

/// Parses the PSMF entry-point map for the first valid video stream (`ParseEntryPointMap`).
pub fn parse_entry_point_map(header: &[u8], data_size: u32) -> VlcResult<Vec<PsmfEntryPoint>> {
    if header.len() < PSMF_MIN_HEADER_SIZE {
        return Err(VlcError::Generic("header shorter than minimum".to_owned()));
    }

    let stream_count = get_wbe(&header[0x80..0x82]) as usize;
    if stream_count == 0 || stream_count > PSMF_MAX_STREAMS {
        return Ok(Vec::new());
    }

    let descriptors_end = PSMF_MIN_HEADER_SIZE + stream_count * PSMF_STREAM_DESC_SIZE;
    if descriptors_end > header.len() {
        return Err(VlcError::Generic(
            "PSMF descriptors exceed header length".to_owned(),
        ));
    }

    for i in 0..stream_count {
        let desc_off = PSMF_MIN_HEADER_SIZE + i * PSMF_STREAM_DESC_SIZE;
        let desc = &header[desc_off..desc_off + PSMF_STREAM_DESC_SIZE];
        let stream_id = desc[0];

        if (stream_id & 0xf0) != 0xe0 {
            continue;
        }

        let ep_offset = get_dwbe(&desc[4..8]) as usize;
        let ep_count = get_dwbe(&desc[8..12]) as usize;
        if ep_offset == 0 || ep_count == 0 {
            continue;
        }

        let Some(ep_bytes) = ep_count.checked_mul(PSMF_ENTRYPOINTS_ENTRY_SIZE) else {
            continue;
        };

        if ep_offset > header.len() || ep_bytes > header.len() - ep_offset {
            continue;
        }

        let mut ep = Vec::with_capacity(ep_count);
        let mut last_pts = 0u32;
        let mut last_packet = 0u32;

        for j in 0..ep_count {
            let entry_off = ep_offset + j * PSMF_ENTRYPOINTS_ENTRY_SIZE;
            let entry = &header[entry_off..entry_off + PSMF_ENTRYPOINTS_ENTRY_SIZE];
            let pts = get_dwbe(&entry[2..6]);
            let packet = get_dwbe(&entry[6..10]);

            if (packet as u64) * (PSMF_PS_PACKET_SIZE as u64) >= (data_size as u64) {
                continue;
            }

            if !ep.is_empty() && (pts < last_pts || packet < last_packet) {
                break;
            }

            ep.push(PsmfEntryPoint {
                index: entry[0],
                pic_offset: entry[1],
                pts,
                packet,
            });
            last_pts = pts;
            last_packet = packet;
        }

        if ep.is_empty() {
            continue;
        }

        return Ok(ep);
    }

    Ok(Vec::new())
}

/// Parses chapter and event marks from the PSMF header (`ParseMarks`).
pub fn parse_marks(header: &[u8], pts_start: u64, duration: VlcTick) -> Option<PsmfTitle> {
    if header.len() < 0x18 {
        return None;
    }

    let mark_offset = get_dwbe(&header[0x10..0x14]) as usize;
    let mark_size = get_dwbe(&header[0x14..0x18]) as usize;

    if mark_offset == 0 || mark_size == 0 {
        return None;
    }

    if mark_size < 6 || mark_offset > header.len() || mark_size > header.len() - mark_offset {
        return None;
    }

    let section = &header[mark_offset..];
    let section_size = get_dwbe(&section[0..4]) as usize;
    let mark_count = get_wbe(&section[4..6]) as usize;

    if section_size < 6
        || section_size > mark_size
        || section_size > header.len() - mark_offset
        || mark_count > (section_size - 6) / PSMF_MARK_ENTRY_SIZE
    {
        return None;
    }

    let mut title = PsmfTitle {
        length: duration,
        seekpoints: Vec::new(),
    };

    for i in 0..mark_count {
        let entry_off = 6 + i * PSMF_MARK_ENTRY_SIZE;
        let entry = &section[entry_off..entry_off + PSMF_MARK_ENTRY_SIZE];
        let mark_type = entry[0];
        let name_length = entry[1];

        if mark_type != PSMF_MARK_TYPE_CHAPTER && mark_type != PSMF_MARK_TYPE_EVENT {
            continue;
        }

        let pts = get_qw48be(&entry[4..10]);
        if pts < pts_start {
            continue;
        }

        let delta = pts - pts_start;
        if delta > i64::MAX as u64 {
            continue;
        }

        let time = vlc_tick_from_samples(delta as i64, PSMF_TIMESCALE);
        if duration != VLC_TICK_INVALID && time > duration {
            continue;
        }

        let len = (name_length as usize).min(24);
        let name = if len > 0 {
            let raw = &entry[16..16 + len];
            let nul_pos = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            Some(String::from_utf8_lossy(&raw[..nul_pos]).into_owned())
        } else if mark_type == PSMF_MARK_TYPE_EVENT {
            Some(format!("Event {}", i + 1))
        } else {
            None
        };

        title.seekpoints.push(PsmfSeekpoint {
            time_offset: time,
            name,
        });
    }

    if title.seekpoints.is_empty() {
        None
    } else {
        Some(title)
    }
}

/// PSMF demuxer instance (`demux_sys_t`).
pub struct PsmfDemux<D: PsSubDemux> {
    pub es_out: PsmfEsOut,
    pub psdemux: D,
    pub version: [u8; 4],
    pub data_offset: u32,
    pub data_size: u32,
    pub pts_start: u64,
    pub pts_end: u64,
    pub duration: VlcTick,
    pub ep: Vec<PsmfEntryPoint>,
    pub title: Option<PsmfTitle>,
    pub current_seekpoint: usize,
    pub updates: u32,
}

impl<D: PsSubDemux> PsmfDemux<D> {
    /// Opens a PSMF stream from a peeked header buffer and a constructed PS sub-demuxer (`Open`).
    pub fn open(header: &[u8], psdemux: D) -> VlcResult<Self> {
        let summary = parse_psmf_header_summary(header)?;
        if header.len() < summary.metadata_need {
            return Err(VlcError::Generic(
                "PSMF header shorter than metadata_need".to_owned(),
            ));
        }

        let metadata = &header[..summary.metadata_need];
        let es_out = PsmfEsOut::new(metadata, summary.stream_count)?;

        let pts_start = get_qw48be(&metadata[0x54..0x5a]);
        let pts_end = get_qw48be(&metadata[0x5a..0x60]);
        let duration = if pts_end >= pts_start && pts_end - pts_start <= i64::MAX as u64 {
            vlc_tick_from_samples((pts_end - pts_start) as i64, PSMF_TIMESCALE)
        } else {
            VLC_TICK_INVALID
        };

        let ep = parse_entry_point_map(metadata, summary.data_size)?;
        let title = parse_marks(metadata, pts_start, duration);

        Ok(Self {
            es_out,
            psdemux,
            version: summary.version,
            data_offset: summary.data_offset,
            data_size: summary.data_size,
            pts_start,
            pts_end,
            duration,
            ep,
            title,
            current_seekpoint: 0,
            updates: 0,
        })
    }

    /// Binary-searches the entry-point map for the last entry with `pts <= target` (`FindEntryPoint`).
    pub fn find_entry_point(&self, pts: u32) -> Option<usize> {
        if self.ep.is_empty() {
            return None;
        }

        let mut lo = 0usize;
        let mut hi = self.ep.len();

        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.ep[mid].pts <= pts {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }

        if lo == 0 { None } else { Some(lo - 1) }
    }

    /// Updates `current_seekpoint` and sets `INPUT_UPDATE_SEEKPOINT` if changed (`UpdateCurrentSeekpoint`).
    pub fn update_current_seekpoint(&mut self, time: VlcTick) {
        let Some(title) = self.title.as_ref() else {
            return;
        };
        if title.seekpoints.is_empty() {
            return;
        }

        let mut current = 0usize;
        for (i, sp) in title.seekpoints.iter().enumerate().skip(1) {
            if sp.time_offset > time {
                break;
            }
            current = i;
        }

        if self.current_seekpoint != current {
            self.current_seekpoint = current;
            self.updates |= INPUT_UPDATE_SEEKPOINT;
        }
    }

    /// Seeks to `time` using the EntryPoint map when available (`SeekTime`).
    pub fn seek_time(&mut self, mut time: VlcTick, precise: bool) -> VlcResult<()> {
        if time < 0 {
            time = 0;
        }
        if self.duration > 0 && time > self.duration {
            time = self.duration;
        }

        if !self.ep.is_empty() {
            let relpts = samples_from_vlc_tick(time, PSMF_TIMESCALE);
            let mut target = self.pts_start;

            if relpts > 0 && (relpts as u64) <= u64::MAX - target {
                target += relpts as u64;
            }

            if target > u32::MAX as u64 {
                target = u32::MAX as u64;
            }

            let byte_offset = match self.find_entry_point(target as u32) {
                Some(index) => (self.ep[index].packet as u64) * (PSMF_PS_PACKET_SIZE as u64),
                None => 0,
            };

            let pos = if self.data_size > 0 {
                (byte_offset as f64) / (self.data_size as f64)
            } else {
                0.0
            };

            return self.psdemux.set_position(pos, precise);
        }

        if self.duration > 0 {
            return self
                .psdemux
                .set_position((time as f64) / (self.duration as f64), precise);
        }

        self.psdemux.set_time(time, precise)
    }

    /// Demuxes one step by delegating to the wrapped PS demuxer (`Demux`).
    pub fn demux(&mut self, dst: &mut dyn EsOutSink) -> VlcResult<bool> {
        self.psdemux.demux(&mut self.es_out, dst)
    }

    /// Dispatches demux control queries (`Control`).
    pub fn control(&mut self, query: PsmfControlQuery) -> VlcResult<PsmfControlResponse> {
        match query {
            PsmfControlQuery::GetLength => {
                if self.duration != VLC_TICK_INVALID {
                    Ok(PsmfControlResponse::Length(self.duration))
                } else {
                    Ok(PsmfControlResponse::Length(self.psdemux.get_length()?))
                }
            }

            PsmfControlQuery::SetTime { time, precise } => {
                self.seek_time(time, precise)?;
                self.update_current_seekpoint(time);
                Ok(PsmfControlResponse::Ack)
            }

            PsmfControlQuery::SetPosition { pos, precise } => {
                let pos = pos.clamp(0.0, 1.0);
                if self.duration > 0 {
                    let time = (pos * self.duration as f64) as VlcTick;
                    self.seek_time(time, precise)?;
                    self.update_current_seekpoint(time);
                    return Ok(PsmfControlResponse::Ack);
                }
                self.psdemux.set_position(pos, precise)?;
                Ok(PsmfControlResponse::Ack)
            }

            PsmfControlQuery::GetPosition => {
                if self.duration > 0
                    && let Ok(time) = self.psdemux.get_time()
                {
                    let pos = ((time as f64) / (self.duration as f64)).clamp(0.0, 1.0);
                    return Ok(PsmfControlResponse::Position(pos));
                }
                Ok(PsmfControlResponse::Position(self.psdemux.get_position()?))
            }

            PsmfControlQuery::GetTitleInfo => {
                let Some(title) = self.title.as_ref() else {
                    return Err(VlcError::Generic("no PSMF title available".to_owned()));
                };
                Ok(PsmfControlResponse::TitleInfo {
                    titles: vec![title.clone()],
                    title_offset: 0,
                    chapter_offset: 0,
                })
            }

            PsmfControlQuery::GetTitle => {
                if self.title.is_none() {
                    return Err(VlcError::Generic("no PSMF title available".to_owned()));
                }
                Ok(PsmfControlResponse::Title(0))
            }

            PsmfControlQuery::SetTitle(index) => {
                if index == 0 && self.title.is_some() {
                    Ok(PsmfControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("invalid PSMF title index".to_owned()))
                }
            }

            PsmfControlQuery::GetSeekpoint => {
                if self.title.is_none() {
                    return Err(VlcError::Generic("no PSMF title available".to_owned()));
                }
                Ok(PsmfControlResponse::Seekpoint(self.current_seekpoint as i32))
            }

            PsmfControlQuery::SetSeekpoint(seekpoint) => {
                let time = {
                    let Some(title) = self.title.as_ref() else {
                        return Err(VlcError::Generic("no PSMF title available".to_owned()));
                    };
                    if seekpoint < 0 || (seekpoint as usize) >= title.seekpoints.len() {
                        return Err(VlcError::Generic("invalid PSMF seekpoint".to_owned()));
                    }
                    title.seekpoints[seekpoint as usize].time_offset
                };

                self.seek_time(time, true)?;
                self.current_seekpoint = seekpoint as usize;
                self.updates |= INPUT_UPDATE_SEEKPOINT;
                Ok(PsmfControlResponse::Ack)
            }

            PsmfControlQuery::TestAndClearFlags(mask) => {
                let cleared = mask & self.updates;
                self.updates &= !mask;
                Ok(PsmfControlResponse::Flags(cleared))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockEsOutSink {
        next_id: usize,
        added: Vec<(EsOutId, EsFormat)>,
        updated: Vec<(EsOutId, EsFormat)>,
        sent: Vec<(EsOutId, VlcFrame)>,
        deleted: Vec<EsOutId>,
    }

    impl MockEsOutSink {
        fn new() -> Self {
            Self {
                next_id: 1,
                added: Vec::new(),
                updated: Vec::new(),
                sent: Vec::new(),
                deleted: Vec::new(),
            }
        }
    }

    impl EsOutSink for MockEsOutSink {
        fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
            let id = EsOutId(self.next_id);
            self.next_id += 1;
            self.added.push((id, fmt.clone()));
            Some(id)
        }

        fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, frame));
            Ok(())
        }

        fn del(&mut self, id: EsOutId) {
            self.deleted.push(id);
        }

        fn set_es_fmt(&mut self, id: EsOutId, fmt: &EsFormat) -> VlcResult<()> {
            self.updated.push((id, fmt.clone()));
            Ok(())
        }
    }

    struct MockPsDemux {
        last_pos: Option<(f64, bool)>,
        last_time: Option<(VlcTick, bool)>,
        current_time: VlcTick,
    }

    impl MockPsDemux {
        fn new() -> Self {
            Self {
                last_pos: None,
                last_time: None,
                current_time: 0,
            }
        }
    }

    impl PsSubDemux for MockPsDemux {
        fn demux(&mut self, _es_out: &mut PsmfEsOut, _dst: &mut dyn EsOutSink) -> VlcResult<bool> {
            Ok(true)
        }
        fn get_length(&self) -> VlcResult<VlcTick> {
            Ok(VLC_TICK_INVALID)
        }
        fn get_time(&self) -> VlcResult<VlcTick> {
            Ok(self.current_time)
        }
        fn get_position(&self) -> VlcResult<f64> {
            Ok(0.0)
        }
        fn set_position(&mut self, pos: f64, precise: bool) -> VlcResult<()> {
            self.last_pos = Some((pos, precise));
            Ok(())
        }
        fn set_time(&mut self, time: VlcTick, precise: bool) -> VlcResult<()> {
            self.last_time = Some((time, precise));
            Ok(())
        }
    }

    struct MemSource {
        data: Vec<u8>,
        pos: u64,
    }

    impl PsmfSourceStream for MemSource {
        fn can_seek(&self) -> bool {
            true
        }
        fn can_pause(&self) -> bool {
            true
        }
        fn can_control_pace(&self) -> bool {
            true
        }
        fn can_fast_seek(&self) -> bool {
            true
        }
        fn tell(&self) -> u64 {
            self.pos
        }
        fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let start = self.pos as usize;
            if start >= self.data.len() {
                return Ok(0);
            }
            let n = buf.len().min(self.data.len() - start);
            buf[..n].copy_from_slice(&self.data[start..start + n]);
            self.pos += n as u64;
            Ok(n)
        }
        fn seek(&mut self, pos: u64) -> VlcResult<()> {
            if pos > self.data.len() as u64 {
                return Err(VlcError::Generic("EOF".to_owned()));
            }
            self.pos = pos;
            Ok(())
        }
        fn get_pts_delay(&self) -> VlcTick {
            vlc_tick_from_ms(300)
        }
        fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
            Ok(())
        }
        fn peek(&mut self, size: usize) -> VlcResult<&[u8]> {
            let start = self.pos as usize;
            let end = (start + size).min(self.data.len());
            Ok(&self.data[start..end])
        }
    }

    #[test]
    fn test_atrac3p_parse_header() {
        // 0x0FD0 sync word, rate_idx=2 (48000 Hz => bits 15..13 = 010),
        // channel_id=2 (stereo => bits 12..10 = 010),
        // frame_size_code=46 => ((46 << 3) + 8) = 376 bytes
        let cfg: u16 = (2 << 13) | (2 << 10) | 46;
        let mut hdr = [0u8; 4];
        hdr[0..2].copy_from_slice(&ATRAC3P_SYNC_WORD.to_be_bytes());
        hdr[2..4].copy_from_slice(&cfg.to_be_bytes());

        let parsed = atrac3p_parse_header(&hdr).expect("valid ATRAC3+ header");
        assert_eq!(parsed.rate, 48_000);
        assert_eq!(parsed.channel_id, 2);
        assert_eq!(parsed.frame_size, 376);
        assert_eq!(parsed.samples_per_frame, 2048);
        assert_eq!(parsed.bitrate, (376 * 8 * 48_000) / 2048);

        assert!(atrac3p_parse_header(&[0x00, 0x00, 0x00, 0x00]).is_none());
    }

    #[test]
    fn test_atrac3p_fragmentation_reassembly() {
        // Build minimal PSMF header with 1 ATRAC3+ private stream (0xBD, 0x00)
        let mut header = vec![0u8; PSMF_MIN_HEADER_SIZE + PSMF_STREAM_DESC_SIZE];
        header[0..4].copy_from_slice(b"PSMF");
        header[4..8].copy_from_slice(b"0015");
        header[PSMF_MIN_HEADER_SIZE] = PSMF_PES_PRIVATE_STREAM_1;
        header[PSMF_MIN_HEADER_SIZE + 1] = 0x00;

        let mut es_out = PsmfEsOut::new(&header, 1).expect("es_out");
        let mut sink = MockEsOutSink::new();

        let mut source_fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_ATRAC3P);
        source_fmt.id = PSMF_PS_PRIVATE_ID_BASE as i32;
        let id = es_out.add(&mut sink, &source_fmt).expect("ATRAC ES added");

        // Build a 16-byte ATRAC3+ frame: rate_idx=1 (44100), ch=2, frame_size_code=1 => (1<<3)+8 = 16
        let cfg: u16 = (1 << 13) | (2 << 10) | 1;
        let mut atrac_hdr = [0u8; 8];
        atrac_hdr[0..2].copy_from_slice(&ATRAC3P_SYNC_WORD.to_be_bytes());
        atrac_hdr[2..4].copy_from_slice(&cfg.to_be_bytes());
        atrac_hdr[4..8].copy_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);

        // Packet 1: stream_id + reserved + 8-byte header + 4 bytes body (4 bytes remaining)
        let mut pkt1_data = vec![0x00, 0x00];
        pkt1_data.extend_from_slice(&atrac_hdr);
        pkt1_data.extend_from_slice(&[1, 2, 3, 4]);
        let mut pkt1 = VlcFrame::new(pkt1_data);
        pkt1.pts = vlc_tick_from_ms(100);
        es_out.send(&mut sink, id, pkt1).expect("pkt1");
        assert!(sink.sent.is_empty());

        // Packet 2: stream_id + reserved + continuation=4 + 4 bytes tail
        let mut pkt2_data = vec![0x00, 0x00];
        pkt2_data.extend_from_slice(&4u16.to_be_bytes());
        pkt2_data.extend_from_slice(&[5, 6, 7, 8]);
        let pkt2 = VlcFrame::new(pkt2_data);
        es_out.send(&mut sink, id, pkt2).expect("pkt2");

        assert_eq!(sink.sent.len(), 1);
        assert_eq!(sink.sent[0].1.pts, vlc_tick_from_ms(100));
        assert_eq!(sink.sent[0].1.nb_samples, 2048);
        assert_eq!(sink.sent[0].1.data.len(), 16);
        assert_eq!(&sink.sent[0].1.data[8..16], &[1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn test_psmf_header_entrypoints_marks_and_seek() {
        // Construct a valid 2048-byte PSMF header with 1 video stream, 2 entrypoints, and 2 marks.
        let mut hdr = vec![0u8; 2048];
        hdr[0..4].copy_from_slice(b"PSMF");
        hdr[4..8].copy_from_slice(b"0015");
        hdr[8..12].copy_from_slice(&2048u32.to_be_bytes()); // data_offset
        hdr[12..16].copy_from_slice(&(100u32 * 2048).to_be_bytes()); // data_size

        let mark_offset = 0x100usize;
        let mark_size = 6 + 2 * PSMF_MARK_ENTRY_SIZE;
        hdr[0x10..0x14].copy_from_slice(&(mark_offset as u32).to_be_bytes());
        hdr[0x14..0x18].copy_from_slice(&(mark_size as u32).to_be_bytes());

        // pts_start = 90_000 (1s), pts_end = 990_000 (11s) => duration = 10s
        hdr[0x56..0x5a].copy_from_slice(&90_000u32.to_be_bytes());
        hdr[0x5c..0x60].copy_from_slice(&990_000u32.to_be_bytes());

        // stream_count = 1
        hdr[0x80..0x82].copy_from_slice(&1u16.to_be_bytes());

        // video descriptor at 0x82: stream_id=0xe0, ep_offset=0x200, ep_count=2
        let ep_offset = 0x200usize;
        hdr[0x82] = 0xe0;
        hdr[0x82 + 4..0x82 + 8].copy_from_slice(&(ep_offset as u32).to_be_bytes());
        hdr[0x82 + 8..0x82 + 12].copy_from_slice(&2u32.to_be_bytes());

        // Marks section
        hdr[mark_offset..mark_offset + 4].copy_from_slice(&(mark_size as u32).to_be_bytes());
        hdr[mark_offset + 4..mark_offset + 6].copy_from_slice(&2u16.to_be_bytes());

        let m0 = mark_offset + 6;
        hdr[m0] = PSMF_MARK_TYPE_CHAPTER;
        hdr[m0 + 1] = 5;
        hdr[m0 + 6..m0 + 10].copy_from_slice(&90_000u32.to_be_bytes());
        hdr[m0 + 16..m0 + 21].copy_from_slice(b"Intro");

        let m1 = m0 + PSMF_MARK_ENTRY_SIZE;
        hdr[m1] = PSMF_MARK_TYPE_EVENT;
        hdr[m1 + 1] = 0;
        hdr[m1 + 6..m1 + 10].copy_from_slice(&540_000u32.to_be_bytes()); // +5s

        // EntryPoint entries
        hdr[ep_offset..ep_offset + 2].copy_from_slice(&[0, 1]);
        hdr[ep_offset + 2..ep_offset + 6].copy_from_slice(&90_000u32.to_be_bytes());
        hdr[ep_offset + 6..ep_offset + 10].copy_from_slice(&0u32.to_be_bytes());

        let ep1 = ep_offset + PSMF_ENTRYPOINTS_ENTRY_SIZE;
        hdr[ep1..ep1 + 2].copy_from_slice(&[1, 1]);
        hdr[ep1 + 2..ep1 + 6].copy_from_slice(&540_000u32.to_be_bytes());
        hdr[ep1 + 6..ep1 + 10].copy_from_slice(&50u32.to_be_bytes());

        let mut demux = PsmfDemux::open(&hdr, MockPsDemux::new()).expect("open");
        assert_eq!(demux.duration, vlc_tick_from_sec(10));
        assert_eq!(demux.ep.len(), 2);

        let title = demux.title.as_ref().expect("title");
        assert_eq!(title.seekpoints.len(), 2);
        assert_eq!(title.seekpoints[0].name.as_deref(), Some("Intro"));
        assert_eq!(title.seekpoints[1].name.as_deref(), Some("Event 2"));
        assert_eq!(title.seekpoints[1].time_offset, vlc_tick_from_sec(5));

        demux
            .control(PsmfControlQuery::SetSeekpoint(1))
            .expect("seekpoint 1");
        assert_eq!(demux.psdemux.last_pos, Some((0.5, true)));
        assert_eq!(
            demux.control(PsmfControlQuery::TestAndClearFlags(INPUT_UPDATE_SEEKPOINT)),
            Ok(PsmfControlResponse::Flags(INPUT_UPDATE_SEEKPOINT))
        );
    }

    #[test]
    fn test_psmf_substream_bounds() {
        let backing: Vec<u8> = (0u8..32).collect();
        let src = MemSource {
            data: backing,
            pos: 0,
        };
        let mut sub = PsmfStream::new(src, 10, 6).expect("substream");
        assert_eq!(sub.get_size(), 6);

        let mut buf = [0u8; 10];
        let n = sub.read(&mut buf).expect("read");
        assert_eq!(n, 6);
        assert_eq!(&buf[..n], &[10, 11, 12, 13, 14, 15]);
        assert_eq!(sub.read(&mut buf).expect("eof read"), 0);

        sub.seek(2).expect("seek");
        let n2 = sub.read(&mut buf[..2]).expect("read after seek");
        assert_eq!(n2, 2);
        assert_eq!(&buf[..2], &[12, 13]);
        assert!(sub.seek(7).is_err());
    }
}
