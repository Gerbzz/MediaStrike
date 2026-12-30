//! Pure-Rust port of `videolan/vlc` `modules/access/ndi.c` (NDI® network input plugin).
//!
//! Upstream provenance:
//! - Source: `modules/access/ndi.c` in `videolan/vlc`
//! - Copyright © 2025-2026 VideoLAN, VLC authors, and libnoidea authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Default TCP port used by NDI streams (`NDI_STREAM_TCP_PORT`).
pub const NDI_STREAM_TCP_PORT: u16 = 5961;

/// Minimum VLC tick sentinel (`VLC_TICK_MIN` in `vlc_tick.h`), used to indicate
/// that no PTS has been observed yet for an elementary stream.
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// VLC item type constant for live streams (`ITEM_TYPE_STREAM`).
pub const ITEM_TYPE_STREAM: i32 = 5;

/// Module metadata mirroring `vlc_module_begin ()` in `modules/access/ndi.c`.
pub const MODULE_DESCRIPTION: &str = "NDI® (Network Device Interface) input";
pub const MODULE_SHORTNAME: &str = "NDI";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "ndi";

/// NDI / libnoidea FourCC identifiers.
pub const NDI_FOURCC_SPEEDHQ: VlcFourcc = VlcFourcc::from_bytes(*b"SHQ2");
pub const NDI_FOURCC_FOWT: VlcFourcc = VlcFourcc::from_bytes(*b"fowt");
pub const NDI_FOURCC_SOWT: VlcFourcc = VlcFourcc::from_bytes(*b"sowt");

/// VLC codec FourCCs produced by this demuxer.
pub const VLC_CODEC_SPEEDHQ: VlcFourcc = VlcFourcc::from_bytes(*b"SHQ2");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// VLC audio physical channel mask bits (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHAN_REARCENTER: u32 = 0x10;
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// Opaque elementary stream identifier returned by `NdiEsOut::add_es`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NdiEsId(pub usize);

/// Tally state advertised to the NDI sender (`noidea_opts.initial_tally_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum NdiTallyState {
    None,
    Preview,
    #[default]
    Live,
}

/// Connection options equivalent to `noidea_opts`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NdiOpts {
    pub host: String,
    pub port: u16,
    pub initial_tally_state: NdiTallyState,
}

impl Default for NdiOpts {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: NDI_STREAM_TCP_PORT,
            initial_tally_state: NdiTallyState::Live,
        }
    }
}

/// Elementary stream format descriptor passed to `es_out_Add`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NdiEsFormat {
    Video {
        category: EsCategory,
        fourcc: VlcFourcc,
        width: u32,
        height: u32,
        frame_rate: u32,
        frame_rate_base: u32,
    },
    Audio {
        category: EsCategory,
        fourcc: VlcFourcc,
        rate: u32,
        channels: u32,
        bits_per_sample: u32,
        physical_channels: u32,
    },
}

/// Video frame payload (`noidea_packet_video_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NdiPacketVideo {
    pub fourcc: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub timecode: u64,
    pub data: Vec<u8>,
}

/// Planar audio frame payload (`noidea_packet_audio_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NdiPacketAudio {
    pub fourcc: VlcFourcc,
    pub sample_rate: u32,
    pub num_channels: u32,
    pub num_samples: u32,
    pub timecode: u64,
    /// Planar channel buffers (`data[channel][sample * bytes_per_sample ..]`).
    pub data: Vec<Vec<u8>>,
}

/// Metadata XML/text payload (`noidea_packet_metadata_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NdiPacketMetadata {
    pub data: String,
}

/// Incoming NDI packet variants (`noidea_packet_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NdiPacket {
    Video(NdiPacketVideo),
    Audio(NdiPacketAudio),
    Metadata(NdiPacketMetadata),
    Unsupported(i32),
}

/// Return status from `demux_step` (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
    GenericError,
}

/// Demuxer control queries handled by `Control()` in `modules/access/ndi.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanPause,
    CanControlPace,
    CanSeek,
    SetPauseState(bool),
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetNormalTime,
    GetPtsDelay,
    GetType,
}

/// Typed reply from `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Time(VlcTick),
    ItemType(i32),
    Ack,
}

/// Non-blocking transport status mapped from `errno` in `ndi.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NdiTransportError {
    WouldBlock,
    InProgress,
    Interrupted,
    BadFd,
    Io(String),
}

/// Sink interface abstracting VLC `es_out_t` (`es_out_Add`, `es_out_Send`, `es_out_SetPCR`).
pub trait NdiEsOut {
    fn add_es(&mut self, format: NdiEsFormat) -> Option<NdiEsId>;
    fn send(&mut self, es_id: NdiEsId, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// Transport interface abstracting `libnoidea` (`noidea_recv_*`).
pub trait NdiTransport {
    fn is_connected(&self) -> bool;
    fn connect(&mut self) -> Result<(), NdiTransportError>;
    fn send_metadata(&mut self) -> Result<(), NdiTransportError>;
    fn capture(&mut self) -> Result<Option<NdiPacket>, NdiTransportError>;
    fn close(&mut self);
}

/// Pure-Rust in-memory `NdiEsOut` implementation useful for tests and integration.
#[derive(Debug, Default)]
pub struct MemoryEsOut {
    pub formats: Vec<NdiEsFormat>,
    pub frames: Vec<(NdiEsId, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
}

impl NdiEsOut for MemoryEsOut {
    fn add_es(&mut self, format: NdiEsFormat) -> Option<NdiEsId> {
        let id = NdiEsId(self.formats.len());
        self.formats.push(format);
        Some(id)
    }

    fn send(&mut self, es_id: NdiEsId, frame: VlcFrame) {
        self.frames.push((es_id, frame));
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }
}

/// Demuxer private state mirroring `demux_sys_t` in `modules/access/ndi.c`.
#[derive(Debug, Clone)]
pub struct NdiDemuxSys {
    pub video_es: Option<NdiEsId>,
    pub audio_es: Option<NdiEsId>,
    pub pcr: VlcTick,
    pub last_video_pts: VlcTick,
    pub last_audio_pts: VlcTick,
    pub video_timecode_base: u64,
    pub audio_timecode_base: u64,
    pub audio_bps: u32,
    pub network_caching_ms: i64,
    pub last_metadata: Option<String>,
    pub logs: Vec<String>,
}

impl Default for NdiDemuxSys {
    fn default() -> Self {
        Self {
            video_es: None,
            audio_es: None,
            pcr: VLC_TICK_0,
            last_video_pts: VLC_TICK_MIN,
            last_audio_pts: VLC_TICK_MIN,
            video_timecode_base: u64::MAX,
            audio_timecode_base: u64::MAX,
            audio_bps: 0,
            network_caching_ms: 300,
            last_metadata: None,
            logs: Vec::new(),
        }
    }
}

impl NdiDemuxSys {
    pub fn new(network_caching_ms: i64) -> Self {
        Self {
            network_caching_ms,
            ..Self::default()
        }
    }
}

/// Converts a rational duration `(num / den)` seconds into `VlcTick` (`vlc_tick_from_frac`).
pub fn vlc_tick_from_frac(num: u32, den: u32) -> VlcTick {
    if den == 0 {
        return 0;
    }
    ((i128::from(num) * i128::from(CLOCK_FREQ)) / i128::from(den)) as VlcTick
}

/// Converts sample count at `sample_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub fn vlc_tick_from_samples(samples: u32, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return 0;
    }
    ((i128::from(samples) * i128::from(CLOCK_FREQ)) / i128::from(sample_rate)) as VlcTick
}

/// Updates PCR to the minimum observed PTS across active video and audio streams (`update_pcr`).
pub fn update_pcr(sys: &mut NdiDemuxSys, out: &mut dyn NdiEsOut) {
    let min_pts = if sys.last_video_pts == VLC_TICK_MIN {
        sys.last_audio_pts
    } else if sys.last_audio_pts == VLC_TICK_MIN {
        sys.last_video_pts
    } else {
        sys.last_video_pts.min(sys.last_audio_pts)
    };

    if min_pts > sys.pcr {
        sys.pcr = min_pts;
        out.set_pcr(min_pts);
    }
}

/// Converts an NDI 100-nanosecond timecode into VLC microsecond PTS relative to `*base` (`timecode_to_pts`).
pub fn timecode_to_pts(base: &mut u64, timecode: u64) -> VlcTick {
    if *base == u64::MAX {
        *base = timecode;
    }
    let delta = timecode.wrapping_sub(*base) as i64;
    VLC_TICK_0.saturating_add(delta / 10)
}

/// Maps channel count to VLC physical audio channel bitmask (`get_physical_channels`).
pub const fn get_physical_channels(channels: u32) -> u32 {
    match channels {
        1 => AOUT_CHANS_MONO,
        2 => AOUT_CHANS_STEREO,
        4 => AOUT_CHANS_4_0,
        5 => AOUT_CHANS_5_0,
        6 => AOUT_CHANS_5_1,
        8 => AOUT_CHANS_7_1,
        _ => AOUT_CHANS_STEREO,
    }
}

/// Parses an NDI URL (`ndi://host:port`) into `NdiOpts` mirroring `vlc_UrlParse` + `Open()` defaults.
pub fn parse_ndi_url(url: &str) -> VlcResult<NdiOpts> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("empty NDI URL".to_string()));
    }

    let rest = if let Some((_, after_scheme)) = trimmed.split_once("://") {
        after_scheme
    } else {
        trimmed
    };

    // Strip path/query/fragment to isolate authority (`[user@]host[:port]`).
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);

    let (raw_host, raw_port) = if let Some(stripped) = host_port.strip_prefix('[') {
        // Bracketed IPv6 literal, e.g. `[::1]:5961`.
        let close = stripped
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".to_string()))?;
        let host = &stripped[..close];
        let after = &stripped[close + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            Some(p)
        } else if after.is_empty() {
            None
        } else {
            return Err(VlcError::InvalidArg("invalid characters after IPv6 host".to_string()));
        };
        (host, port)
    } else if let Some((h, p)) = host_port.rsplit_once(':') {
        (h, Some(p))
    } else {
        (host_port, None)
    };

    let host = if raw_host.is_empty() {
        "localhost".to_string()
    } else {
        raw_host.to_string()
    };

    let port = match raw_port {
        None | Some("") => NDI_STREAM_TCP_PORT,
        Some(p) => {
            let parsed: i32 = p
                .parse()
                .map_err(|_| VlcError::InvalidArg(format!("invalid NDI port: {p}")))?;
            if parsed > 0 && parsed <= u16::MAX as i32 {
                parsed as u16
            } else if parsed == 0 {
                NDI_STREAM_TCP_PORT
            } else {
                return Err(VlcError::InvalidArg(format!("NDI port out of range: {parsed}")));
            }
        }
    };

    Ok(NdiOpts {
        host,
        port,
        initial_tally_state: NdiTallyState::Live,
    })
}

/// Processes a single incoming NDI packet (`data_callback` in `modules/access/ndi.c`).
pub fn handle_packet(
    sys: &mut NdiDemuxSys,
    out: &mut dyn NdiEsOut,
    packet: NdiPacket,
) -> VlcResult<()> {
    match packet {
        NdiPacket::Video(video) => handle_video_packet(sys, out, video),
        NdiPacket::Audio(audio) => handle_audio_packet(sys, out, audio),
        NdiPacket::Metadata(meta) => {
            sys.logs
                .push(format!("Received NDI metadata: {}", meta.data));
            sys.last_metadata = Some(meta.data);
            Ok(())
        }
        NdiPacket::Unsupported(kind) => {
            let msg = format!("Received unsupported NDI data type: {kind}");
            sys.logs.push(msg.clone());
            Err(VlcError::Unsupported(msg))
        }
    }
}

fn handle_video_packet(
    sys: &mut NdiDemuxSys,
    out: &mut dyn NdiEsOut,
    video: NdiPacketVideo,
) -> VlcResult<()> {
    let es_id = match sys.video_es {
        Some(id) => id,
        None => {
            let fourcc = if video.fourcc == NDI_FOURCC_SPEEDHQ {
                VLC_CODEC_SPEEDHQ
            } else {
                let msg = format!("Unsupported video FourCC: {}", video.fourcc);
                sys.logs.push(msg.clone());
                return Err(VlcError::Unsupported(msg));
            };

            let fmt = NdiEsFormat::Video {
                category: EsCategory::Video,
                fourcc,
                width: video.width,
                height: video.height,
                frame_rate: video.fps_num,
                frame_rate_base: video.fps_den,
            };

            let id = out.add_es(fmt).ok_or_else(|| {
                let msg = "Failed to add video ES".to_string();
                sys.logs.push(msg.clone());
                VlcError::Generic(msg)
            })?;
            sys.video_es = Some(id);
            id
        }
    };

    let pts = timecode_to_pts(&mut sys.video_timecode_base, video.timecode);
    let mut frame = VlcFrame::new(video.data);
    frame.pts = pts;
    frame.dts = pts;
    if video.fps_num != 0 {
        frame.length = vlc_tick_from_frac(video.fps_den, video.fps_num);
    }

    sys.last_video_pts = pts;
    update_pcr(sys, out);
    out.send(es_id, frame);
    Ok(())
}

fn handle_audio_packet(
    sys: &mut NdiDemuxSys,
    out: &mut dyn NdiEsOut,
    audio: NdiPacketAudio,
) -> VlcResult<()> {
    if audio.sample_rate == 0 {
        sys.logs
            .push("Audio packet with zero sample rate, skipping".to_string());
        return Ok(());
    }

    let es_id = match sys.audio_es {
        Some(id) => id,
        None => {
            let (bps, fourcc) = if audio.fourcc == NDI_FOURCC_FOWT {
                (std::mem::size_of::<f32>() as u32, VLC_CODEC_F32L)
            } else if audio.fourcc == NDI_FOURCC_SOWT {
                (std::mem::size_of::<i16>() as u32, VLC_CODEC_S16L)
            } else {
                let msg = format!("Unsupported audio FourCC: {}", audio.fourcc);
                sys.logs.push(msg.clone());
                return Err(VlcError::Unsupported(msg));
            };

            sys.audio_bps = bps;
            let fmt = NdiEsFormat::Audio {
                category: EsCategory::Audio,
                fourcc,
                rate: audio.sample_rate,
                channels: audio.num_channels,
                bits_per_sample: bps.saturating_mul(8),
                physical_channels: get_physical_channels(audio.num_channels),
            };

            let id = out.add_es(fmt).ok_or_else(|| {
                let msg = "Failed to add audio ES".to_string();
                sys.logs.push(msg.clone());
                VlcError::Generic(msg)
            })?;
            sys.audio_es = Some(id);
            id
        }
    };

    let bps = sys.audio_bps as usize;
    let num_channels = audio.num_channels as usize;
    let num_samples = audio.num_samples as usize;

    if bps == 0 {
        return Err(VlcError::Generic("audio bytes-per-sample is zero".to_string()));
    }
    if audio.data.len() < num_channels {
        return Err(VlcError::InvalidArg(format!(
            "expected {num_channels} audio channel planes, got {}",
            audio.data.len()
        )));
    }
    let required_plane_bytes = num_samples
        .checked_mul(bps)
        .ok_or(VlcError::NoMem)?;
    for (ch, plane) in audio.data.iter().take(num_channels).enumerate() {
        if plane.len() < required_plane_bytes {
            return Err(VlcError::InvalidArg(format!(
                "audio channel {ch} truncated: need {required_plane_bytes} bytes, got {}",
                plane.len()
            )));
        }
    }

    let buffer_size = num_channels
        .checked_mul(required_plane_bytes)
        .ok_or(VlcError::NoMem)?;
    let mut interleaved = Vec::with_capacity(buffer_size);

    for s in 0..num_samples {
        let offset = s * bps;
        for plane in audio.data.iter().take(num_channels) {
            interleaved.extend_from_slice(&plane[offset..offset + bps]);
        }
    }

    if sys.audio_bps == std::mem::size_of::<f32>() as u32 {
        for sample_bytes in interleaved.chunks_exact_mut(4) {
            let val = f32::from_le_bytes([
                sample_bytes[0],
                sample_bytes[1],
                sample_bytes[2],
                sample_bytes[3],
            ]) * 10.0_f32;
            sample_bytes.copy_from_slice(&val.to_le_bytes());
        }
    }

    let pts = timecode_to_pts(&mut sys.audio_timecode_base, audio.timecode);
    let mut frame = VlcFrame::new(interleaved);
    frame.nb_samples = audio.num_samples;
    frame.length = vlc_tick_from_samples(audio.num_samples, audio.sample_rate);
    frame.pts = pts;
    frame.dts = pts;

    sys.last_audio_pts = pts;
    update_pcr(sys, out);
    out.send(es_id, frame);
    Ok(())
}

/// High-level NDI demuxer session combining `NdiDemuxSys` and an `NdiTransport` (`Open`/`Demux`/`Control`/`Close`).
#[derive(Debug)]
pub struct NdiDemuxer<T: NdiTransport> {
    pub opts: NdiOpts,
    pub sys: NdiDemuxSys,
    pub transport: T,
}

impl<T: NdiTransport> NdiDemuxer<T> {
    /// Equivalent to `Open()` in `modules/access/ndi.c`: parses URL, connects transport,
    /// sends initial metadata handshake, and initializes demux state.
    pub fn open(
        url: &str,
        network_caching_ms: i64,
        preparsing: bool,
        mut transport: T,
    ) -> VlcResult<Self> {
        if preparsing {
            return Err(VlcError::Generic("preparsing not supported for NDI".to_string()));
        }

        let opts = parse_ndi_url(url)?;
        if let Err(err) = Self::connect_and_handshake(&opts, &mut transport) {
            transport.close();
            return Err(err);
        }

        Ok(Self {
            opts,
            sys: NdiDemuxSys::new(network_caching_ms),
            transport,
        })
    }

    fn connect_and_handshake(opts: &NdiOpts, transport: &mut T) -> VlcResult<()> {
        loop {
            match transport.connect() {
                Ok(()) => break,
                Err(NdiTransportError::InProgress | NdiTransportError::Interrupted) => continue,
                Err(err) => {
                    return Err(VlcError::Io(format!(
                        "Failed to connect to NDI source {}:{}: {:?}",
                        opts.host, opts.port, err
                    )));
                }
            }
        }

        loop {
            match transport.send_metadata() {
                Ok(()) => break,
                Err(NdiTransportError::WouldBlock | NdiTransportError::Interrupted) => continue,
                Err(err) => {
                    return Err(VlcError::Io(format!(
                        "Failed to send metadata to NDI source {}:{}: {:?}",
                        opts.host, opts.port, err
                    )));
                }
            }
        }

        Ok(())
    }

    /// Equivalent to `Demux()` in `modules/access/ndi.c`.
    pub fn demux(&mut self, out: &mut dyn NdiEsOut, killed: bool) -> DemuxStatus {
        if !self.transport.is_connected() {
            return DemuxStatus::Eof;
        }

        while !killed {
            match self.transport.capture() {
                Ok(Some(packet)) => {
                    let _ = handle_packet(&mut self.sys, out, packet);
                }
                Ok(None) => break,
                Err(NdiTransportError::WouldBlock) => {
                    // Ready for next poll/demux cycle without spinning infinitely in pure Rust.
                    break;
                }
                Err(NdiTransportError::Interrupted) => {
                    self.sys.logs.push("NDI demux interrupted".to_string());
                    return DemuxStatus::Eof;
                }
                Err(NdiTransportError::BadFd) => {
                    self.sys
                        .logs
                        .push("NDI socket closed unexpectedly".to_string());
                    return DemuxStatus::Eof;
                }
                Err(NdiTransportError::InProgress) => break,
                Err(NdiTransportError::Io(err)) => {
                    self.sys
                        .logs
                        .push(format!("Failed to capture NDI data: {err}"));
                    break;
                }
            }
        }

        DemuxStatus::Success
    }

    /// Equivalent to `Control()` in `modules/access/ndi.c`.
    pub fn control(&self, query: DemuxControlQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanPause
            | DemuxControlQuery::CanControlPace
            | DemuxControlQuery::CanSeek => Ok(DemuxControlReply::Bool(false)),
            DemuxControlQuery::SetPauseState(_)
            | DemuxControlQuery::GetPosition
            | DemuxControlQuery::SetPosition(_)
            | DemuxControlQuery::GetLength
            | DemuxControlQuery::GetTime
            | DemuxControlQuery::SetTime(_) => {
                Err(VlcError::Generic("unsupported NDI control query".to_string()))
            }
            DemuxControlQuery::GetNormalTime => Ok(DemuxControlReply::Time(self.sys.pcr)),
            DemuxControlQuery::GetPtsDelay => {
                Ok(DemuxControlReply::Time(vlc_tick_from_ms(self.sys.network_caching_ms)))
            }
            DemuxControlQuery::GetType => Ok(DemuxControlReply::ItemType(ITEM_TYPE_STREAM)),
        }
    }

    /// Equivalent to `Close()` in `modules/access/ndi.c`.
    pub fn close(mut self) {
        self.transport.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct MockTransport {
        connected: bool,
        packets: VecDeque<Result<Option<NdiPacket>, NdiTransportError>>,
        closed: Rc<Cell<bool>>,
    }

    impl MockTransport {
        fn new(
            packets: Vec<Result<Option<NdiPacket>, NdiTransportError>>,
            closed: Rc<Cell<bool>>,
        ) -> Self {
            Self {
                connected: false,
                packets: packets.into_iter().collect(),
                closed,
            }
        }
    }

    impl NdiTransport for MockTransport {
        fn is_connected(&self) -> bool {
            self.connected
        }

        fn connect(&mut self) -> Result<(), NdiTransportError> {
            self.connected = true;
            Ok(())
        }

        fn send_metadata(&mut self) -> Result<(), NdiTransportError> {
            Ok(())
        }

        fn capture(&mut self) -> Result<Option<NdiPacket>, NdiTransportError> {
            self.packets.pop_front().unwrap_or(Ok(None))
        }

        fn close(&mut self) {
            self.connected = false;
            self.closed.set(true);
        }
    }

    #[test]
    fn url_parsing_defaults_and_explicit_port() {
        let def = parse_ndi_url("ndi://").unwrap();
        assert_eq!(def.host, "localhost");
        assert_eq!(def.port, NDI_STREAM_TCP_PORT);
        assert_eq!(def.initial_tally_state, NdiTallyState::Live);

        let explicit = parse_ndi_url("ndi://studio-cam.local:6123/stream").unwrap();
        assert_eq!(explicit.host, "studio-cam.local");
        assert_eq!(explicit.port, 6123);

        let ipv6 = parse_ndi_url("ndi://[::1]:7001").unwrap();
        assert_eq!(ipv6.host, "::1");
        assert_eq!(ipv6.port, 7001);
    }

    #[test]
    fn physical_channel_masks_and_timecode_pcr() {
        assert_eq!(get_physical_channels(1), AOUT_CHANS_MONO);
        assert_eq!(get_physical_channels(2), AOUT_CHANS_STEREO);
        assert_eq!(get_physical_channels(4), AOUT_CHANS_4_0);
        assert_eq!(get_physical_channels(5), AOUT_CHANS_5_0);
        assert_eq!(get_physical_channels(6), AOUT_CHANS_5_1);
        assert_eq!(get_physical_channels(8), AOUT_CHANS_7_1);
        assert_eq!(get_physical_channels(3), AOUT_CHANS_STEREO);

        let mut base = u64::MAX;
        assert_eq!(timecode_to_pts(&mut base, 5_000_000), VLC_TICK_0);
        assert_eq!(base, 5_000_000);
        // +1_000_000 * 100ns = +100_000 us
        assert_eq!(timecode_to_pts(&mut base, 6_000_000), VLC_TICK_0 + 100_000);
    }

    #[test]
    fn video_and_audio_interleaving_with_float_gain_and_pcr() {
        let mut sys = NdiDemuxSys::default();
        let mut out = MemoryEsOut::default();

        // Video frame at timecode 1_000_000 (pts = VLC_TICK_0)
        handle_packet(
            &mut sys,
            &mut out,
            NdiPacket::Video(NdiPacketVideo {
                fourcc: NDI_FOURCC_SPEEDHQ,
                width: 1920,
                height: 1080,
                fps_num: 60,
                fps_den: 1,
                timecode: 1_000_000,
                data: vec![0xAA, 0xBB, 0xCC],
            }),
        )
        .unwrap();

        assert_eq!(out.formats.len(), 1);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(out.frames[0].1.length, CLOCK_FREQ / 60);
        assert_eq!(out.pcrs, Vec::<VlcTick>::new()); // VLC_TICK_0 == sys.pcr initially

        // Audio planar F32L (2ch, 2 samples) at +50ms -> min(V, A) stays VLC_TICK_0,
        // then second video frame advances min(V, A) and emits PCR.
        let ch0: Vec<u8> = [0.25_f32, -0.5_f32]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let ch1: Vec<u8> = [0.1_f32, 0.2_f32]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        handle_packet(
            &mut sys,
            &mut out,
            NdiPacket::Audio(NdiPacketAudio {
                fourcc: NDI_FOURCC_FOWT,
                sample_rate: 48_000,
                num_channels: 2,
                num_samples: 2,
                timecode: 2_000_000,
                data: vec![ch0, ch1],
            }),
        )
        .unwrap();

        assert_eq!(out.formats.len(), 2);
        let (_, audio_frame) = &out.frames[1];
        assert_eq!(audio_frame.nb_samples, 2);
        assert_eq!(audio_frame.data.len(), 16);
        let s0_ch0 = f32::from_le_bytes(audio_frame.data[0..4].try_into().unwrap());
        let s0_ch1 = f32::from_le_bytes(audio_frame.data[4..8].try_into().unwrap());
        assert!((s0_ch0 - 2.5_f32).abs() < 1e-6);
        assert!((s0_ch1 - 1.0_f32).abs() < 1e-6);

        // Zero sample-rate audio packet is skipped gracefully
        handle_packet(
            &mut sys,
            &mut out,
            NdiPacket::Audio(NdiPacketAudio {
                fourcc: NDI_FOURCC_SOWT,
                sample_rate: 0,
                num_channels: 2,
                num_samples: 2,
                timecode: 2_500_000,
                data: vec![],
            }),
        )
        .unwrap();
        assert_eq!(out.frames.len(), 2);

        // Second video frame advances video PTS to +100ms while audio is at VLC_TICK_0,
        // so PCR stays at VLC_TICK_0; then second audio advances PCR to +100ms.
        handle_packet(
            &mut sys,
            &mut out,
            NdiPacket::Video(NdiPacketVideo {
                fourcc: NDI_FOURCC_SPEEDHQ,
                width: 1920,
                height: 1080,
                fps_num: 60,
                fps_den: 1,
                timecode: 2_000_000,
                data: vec![1, 2],
            }),
        )
        .unwrap();
        assert_eq!(sys.pcr, VLC_TICK_0);

        let ch_empty = vec![0_u8; 8];
        handle_packet(
            &mut sys,
            &mut out,
            NdiPacket::Audio(NdiPacketAudio {
                fourcc: NDI_FOURCC_FOWT,
                sample_rate: 48_000,
                num_channels: 2,
                num_samples: 2,
                timecode: 3_000_000,
                data: vec![ch_empty.clone(), ch_empty],
            }),
        )
        .unwrap();
        assert_eq!(sys.pcr, VLC_TICK_0 + 100_000);
        assert_eq!(out.pcrs, vec![VLC_TICK_0 + 100_000]);
    }

    #[test]
    fn demuxer_lifecycle_and_control_queries() {
        let closed_flag = Rc::new(Cell::new(false));
        let transport = MockTransport::new(
            vec![
                Ok(Some(NdiPacket::Metadata(NdiPacketMetadata {
                    data: "<ndi_metadata/>".to_string(),
                }))),
                Ok(None),
            ],
            Rc::clone(&closed_flag),
        );

        let mut demuxer = NdiDemuxer::open("ndi://127.0.0.1:5961", 250, false, transport).unwrap();
        let mut out = MemoryEsOut::default();

        assert_eq!(demuxer.demux(&mut out, false), DemuxStatus::Success);
        assert_eq!(demuxer.sys.last_metadata.as_deref(), Some("<ndi_metadata/>"));

        assert_eq!(
            demuxer.control(DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demuxer.control(DemuxControlQuery::GetPtsDelay).unwrap(),
            DemuxControlReply::Time(vlc_tick_from_ms(250))
        );
        assert_eq!(
            demuxer.control(DemuxControlQuery::GetType).unwrap(),
            DemuxControlReply::ItemType(ITEM_TYPE_STREAM)
        );
        assert!(demuxer.control(DemuxControlQuery::GetLength).is_err());

        demuxer.close();
        assert!(closed_flag.get());
    }
}
