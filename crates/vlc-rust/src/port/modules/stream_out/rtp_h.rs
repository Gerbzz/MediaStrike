//! Pure-Rust port of `videolan/vlc` header `modules/stream_out/rtp.h`
//! (RTP stream output module public interface, RTSP track bindings, RTCP sender,
//! SDP generation, RTP timestamp/header helpers, and payload format descriptors).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/stream_out/rtp.h`
//! - Copyright (C) 2003-2007 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt::Write as _;

use crate::prelude::*;

/// Fixed RTP header size in bytes (RFC 3550 Section 5.1).
pub const RTP_HEADER_LEN: usize = 12;

/// Default RTP maximum transmission unit (payload + 12-byte RTP header).
pub const RTP_DEFAULT_MTU: usize = 1450;

/// RTP packetizer callback type (`pf_rtp_packetizer_t`).
pub type pf_rtp_packetizer_t = fn(&mut sout_stream_id_sys_t, &mut VlcFrame) -> VlcResult<()>;

/// Rust-idiomatic alias for [`pf_rtp_packetizer_t`].
pub type RtpPacketizerFn = pf_rtp_packetizer_t;

/// Minimal elementary stream format descriptor passed to [`rtp_get_fmt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpEsFormat {
    pub codec: VlcFourcc,
    pub cat: EsCategory,
    pub bitrate: u32,
    pub audio_rate: u32,
    pub audio_channels: u32,
    pub video_width: u32,
    pub video_height: u32,
    pub extra: Vec<u8>,
}

impl Default for RtpEsFormat {
    fn default() -> Self {
        Self {
            codec: VlcFourcc::default(),
            cat: EsCategory::Unknown,
            bitrate: 0,
            audio_rate: 0,
            audio_channels: 0,
            video_width: 0,
            video_height: 0,
            extra: Vec::new(),
        }
    }
}

/// RTP payload format metadata and packetizer binding (`rtp_format_t`).
#[derive(Clone)]
pub struct rtp_format_t {
    /// RTP 7-bit payload type (`0..=127`).
    pub payload_type: u8,
    /// RTP clock rate in Hz (e.g., `90_000` for video, `48_000` for Opus).
    pub clock_rate: u32,
    /// Audio channel count (0 when non-audio or unspecified).
    pub channels: u32,
    /// Elementary stream category (`enum es_format_category_e`).
    pub cat: EsCategory,
    /// Stream bitrate in kbps (used in SDP `b=AS:`).
    pub bitrate: u32,
    /// RTP payload encoding name (e.g., `"H264"`, `"PCMU"`, `"MP2T"`).
    pub ptname: String,
    /// Optional SDP `a=fmtp:` parameters.
    pub fmtp: Option<String>,
    /// Packetization callback for this payload format.
    pub pf_packetize: Option<pf_rtp_packetizer_t>,
}

impl Default for rtp_format_t {
    fn default() -> Self {
        Self {
            payload_type: 96,
            clock_rate: 90_000,
            channels: 0,
            cat: EsCategory::Unknown,
            bitrate: 0,
            ptname: String::new(),
            fmtp: None,
            pf_packetize: None,
        }
    }
}

impl std::fmt::Debug for rtp_format_t {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("rtp_format_t")
            .field("payload_type", &self.payload_type)
            .field("clock_rate", &self.clock_rate)
            .field("channels", &self.channels)
            .field("cat", &self.cat)
            .field("bitrate", &self.bitrate)
            .field("ptname", &self.ptname)
            .field("fmtp", &self.fmtp)
            .field("has_packetizer", &self.pf_packetize.is_some())
            .finish()
    }
}

impl PartialEq for rtp_format_t {
    fn eq(&self, other: &Self) -> bool {
        self.payload_type == other.payload_type
            && self.clock_rate == other.clock_rate
            && self.channels == other.channels
            && self.cat == other.cat
            && self.bitrate == other.bitrate
            && self.ptname == other.ptname
            && self.fmtp == other.fmtp
    }
}

/// Rust-idiomatic alias for [`rtp_format_t`].
pub type RtpFormat = rtp_format_t;

/// RTCP sender state (`rtcp_sender_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct rtcp_sender_t {
    pub owner_name: String,
    pub rtp_fd: i32,
    pub proto: i32,
    pub mux: bool,
    pub packets_sent: u64,
    pub bytes_sent: u64,
    pub last_rtp_ts: u32,
    pub last_seq: u16,
    pub closed: bool,
}

/// Rust-idiomatic alias for [`rtcp_sender_t`].
pub type RtcpSender = rtcp_sender_t;

/// Downstream RTP socket sink attached to a [`sout_stream_id_sys_t`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpSink {
    pub rtp_fd: i32,
    pub rtcp_mux: bool,
    pub rtcp: Option<rtcp_sender_t>,
}

/// Per-elementary-stream RTP output state (`sout_stream_id_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct sout_stream_id_sys_t {
    pub rtp_fmt: rtp_format_t,
    pub ssrc: [u8; 4],
    pub i_sequence: u32,
    pub i_seq_sent_next: u16,
    pub i_mtu: usize,
    pub b_ts_init: bool,
    pub i_ts_offset: u32,
    pub i_caching: VlcTick,
    pub i_pts_zero: VlcTick,
    pub i_pts_offset: VlcTick,
    pub i_npt_zero: VlcTick,
    pub sinks: Vec<RtpSink>,
    pub queue: Vec<VlcFrame>,
}

impl Default for sout_stream_id_sys_t {
    fn default() -> Self {
        Self {
            rtp_fmt: rtp_format_t::default(),
            ssrc: [0x12, 0x34, 0x56, 0x78],
            i_sequence: 0,
            i_seq_sent_next: 0,
            i_mtu: RTP_DEFAULT_MTU,
            b_ts_init: false,
            i_ts_offset: 0,
            i_caching: 0,
            i_pts_zero: VLC_TICK_0,
            i_pts_offset: 0,
            i_npt_zero: VLC_TICK_INVALID,
            sinks: Vec::new(),
            queue: Vec::new(),
        }
    }
}

/// Rust-idiomatic alias for [`sout_stream_id_sys_t`].
pub type SoutStreamIdSys = sout_stream_id_sys_t;

/// RTP stream output session state (`sout_stream_t` view for RTP/SDP helpers).
#[derive(Debug, Clone, PartialEq)]
pub struct sout_stream_t {
    pub session_name: String,
    pub session_description: String,
    pub session_category: String,
    pub destination: String,
    pub i_pts_zero: VlcTick,
    pub i_npt_zero: VlcTick,
    pub i_pts_offset: VlcTick,
    pub streams: Vec<sout_stream_id_sys_t>,
}

impl Default for sout_stream_t {
    fn default() -> Self {
        Self {
            session_name: "Unnamed".to_string(),
            session_description: String::new(),
            session_category: String::new(),
            destination: "0.0.0.0".to_string(),
            i_pts_zero: VLC_TICK_0,
            i_npt_zero: VLC_TICK_INVALID,
            i_pts_offset: 0,
            streams: Vec::new(),
        }
    }
}

/// RTSP track descriptor (`rtsp_stream_id_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct rtsp_stream_id_t {
    pub track_id: usize,
    pub ssrc: u32,
    pub clock_rate: u32,
    pub mcast_fd: i32,
    pub attached_session: Option<String>,
    pub seq_init: u16,
}

/// Rust-idiomatic alias for [`rtsp_stream_id_t`].
pub type RtspStreamId = rtsp_stream_id_t;

/// RTSP server session state (`rtsp_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct rtsp_stream_t {
    pub owner: String,
    pub path: String,
    pub tracks: Vec<rtsp_stream_id_t>,
    next_track_id: usize,
}

/// Rust-idiomatic alias for [`rtsp_stream_t`].
pub type RtspStream = rtsp_stream_t;

/// Creates and initializes an RTSP stream controller (`RtspSetup`).
pub fn RtspSetup(owner: &str, path: &str) -> VlcResult<rtsp_stream_t> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("RTSP path must not be empty".to_string()));
    }
    Ok(rtsp_stream_t {
        owner: owner.to_string(),
        path: path.to_string(),
        tracks: Vec::new(),
        next_track_id: 0,
    })
}

/// Tears down an RTSP stream controller (`RtspUnsetup`).
pub fn RtspUnsetup(mut rtsp: rtsp_stream_t) {
    rtsp.tracks.clear();
}

/// Registers an RTP elementary stream track with the RTSP session (`RtspAddId`).
pub fn RtspAddId(
    rtsp: &mut rtsp_stream_t,
    sid: Option<&sout_stream_id_sys_t>,
    ssrc: u32,
    clock_rate: u32,
    mcast_fd: i32,
) -> VlcResult<usize> {
    if clock_rate == 0 {
        return Err(VlcError::InvalidArg(
            "RTSP track clock_rate must be non-zero".to_string(),
        ));
    }
    let track_id = rtsp.next_track_id;
    rtsp.next_track_id += 1;
    let seq_init = sid.map_or(0, rtp_get_seq);
    rtsp.tracks.push(rtsp_stream_id_t {
        track_id,
        ssrc,
        clock_rate,
        mcast_fd,
        attached_session: None,
        seq_init,
    });
    Ok(track_id)
}

/// Removes a registered track from the RTSP session (`RtspDelId`).
pub fn RtspDelId(rtsp: &mut rtsp_stream_t, track_id: usize) -> VlcResult<()> {
    let pos = rtsp
        .tracks
        .iter()
        .position(|t| t.track_id == track_id)
        .ok_or_else(|| VlcError::NotFound(format!("RTSP track {track_id}")))?;
    rtsp.tracks.remove(pos);
    Ok(())
}

/// Appends `/trackID=<n>` to `base` for SDP `a=control:` attributes (`RtspAppendTrackPath`).
pub fn RtspAppendTrackPath(id: &rtsp_stream_id_t, base: &str) -> String {
    let trimmed = base.trim_end_matches('/');
    format!("{trimmed}/trackID={}", id.track_id)
}

/// Attaches a client session name to an RTSP track and returns `(ssrc, seq_init)` (`RtspTrackAttach`).
pub fn RtspTrackAttach(
    rtsp: &mut rtsp_stream_t,
    name: &str,
    track_id: usize,
    sout_id: &sout_stream_id_sys_t,
) -> VlcResult<(u32, u16)> {
    let seq_init = rtp_get_seq(sout_id);
    let track = rtsp
        .tracks
        .iter_mut()
        .find(|t| t.track_id == track_id)
        .ok_or_else(|| VlcError::NotFound(format!("RTSP track {track_id}")))?;
    track.attached_session = Some(name.to_string());
    track.seq_init = seq_init;
    Ok((track.ssrc, seq_init))
}

/// Detaches a client session from matching RTSP tracks (`RtspTrackDetach`).
pub fn RtspTrackDetach(
    rtsp: &mut rtsp_stream_t,
    name: &str,
    sout_id: Option<&sout_stream_id_sys_t>,
) -> VlcResult<()> {
    let target_ssrc = sout_id.map(|s| u32::from_be_bytes(s.ssrc));
    let mut detached = false;
    for track in &mut rtsp.tracks {
        let session_matches = track.attached_session.as_deref() == Some(name);
        let ssrc_matches = target_ssrc.map_or(true, |s| s == track.ssrc);
        if session_matches && ssrc_matches {
            track.attached_session = None;
            detached = true;
        }
    }
    if detached {
        Ok(())
    } else {
        Err(VlcError::NotFound(format!(
            "attached RTSP session '{name}'"
        )))
    }
}

/// Generates an RFC 4566 Session Description Protocol (SDP) payload (`SDPGenerate`).
pub fn SDPGenerate(p_stream: &sout_stream_t, rtsp_url: Option<&str>) -> String {
    let mut sdp = String::new();
    let _ = writeln!(sdp, "v=0");
    let _ = writeln!(
        sdp,
        "o=- {} 1 IN IP4 {}",
        p_stream.i_pts_zero.max(0),
        p_stream.destination
    );
    let _ = writeln!(sdp, "s={}", p_stream.session_name);
    if !p_stream.session_description.is_empty() {
        let _ = writeln!(sdp, "i={}", p_stream.session_description);
    }
    let _ = writeln!(sdp, "c=IN IP4 {}", p_stream.destination);
    let _ = writeln!(sdp, "t=0 0");
    let _ = writeln!(sdp, "a=tool:MediaStrike-vlc-rust");
    if let Some(url) = rtsp_url {
        let _ = writeln!(sdp, "a=control:{url}");
    }

    for (idx, id) in p_stream.streams.iter().enumerate() {
        let media = match id.rtp_fmt.cat {
            EsCategory::Audio => "audio",
            EsCategory::Video => "video",
            EsCategory::Spu => "text",
            EsCategory::Data | EsCategory::Unknown => "application",
        };
        let _ = writeln!(sdp, "m={media} 0 RTP/AVP {}", id.rtp_fmt.payload_type);
        if id.rtp_fmt.bitrate > 0 {
            let _ = writeln!(sdp, "b=AS:{}", id.rtp_fmt.bitrate);
        }
        if !id.rtp_fmt.ptname.is_empty() {
            if id.rtp_fmt.cat == EsCategory::Audio && id.rtp_fmt.channels > 1 {
                let _ = writeln!(
                    sdp,
                    "a=rtpmap:{} {}/{}/{}",
                    id.rtp_fmt.payload_type,
                    id.rtp_fmt.ptname,
                    id.rtp_fmt.clock_rate,
                    id.rtp_fmt.channels
                );
            } else {
                let _ = writeln!(
                    sdp,
                    "a=rtpmap:{} {}/{}",
                    id.rtp_fmt.payload_type, id.rtp_fmt.ptname, id.rtp_fmt.clock_rate
                );
            }
        }
        if let Some(fmtp) = &id.rtp_fmt.fmtp {
            let _ = writeln!(sdp, "a=fmtp:{} {fmtp}", id.rtp_fmt.payload_type);
        }
        if let Some(url) = rtsp_url {
            let trimmed = url.trim_end_matches('/');
            let _ = writeln!(sdp, "a=control:{trimmed}/trackID={idx}");
        }
    }

    sdp
}

/// Converts a VLC tick timestamp into a 32-bit RTP clock timestamp without 64-bit overflow (`rtp_compute_ts`).
pub const fn rtp_compute_ts(i_clock_rate: u32, i_pts: VlcTick) -> u32 {
    let quot = i_pts / CLOCK_FREQ;
    let rem = i_pts % CLOCK_FREQ;
    let rate = i_clock_rate as i64;
    let ts = quot
        .wrapping_mul(rate)
        .wrapping_add((rem.wrapping_mul(rate)) / CLOCK_FREQ);
    ts as u32
}

/// Adds a downstream sink socket to an RTP stream ID (`rtp_add_sink`).
pub fn rtp_add_sink(
    id: &mut sout_stream_id_sys_t,
    fd: i32,
    rtcp_mux: bool,
) -> VlcResult<u16> {
    if fd < 0 {
        return Err(VlcError::InvalidArg("sink file descriptor must be >= 0".to_string()));
    }
    if id.sinks.iter().any(|s| s.rtp_fd == fd) {
        return Err(VlcError::InvalidArg(format!("sink fd {fd} already registered")));
    }
    let rtcp = OpenRTCP("rtp-sink", fd, 0, rtcp_mux).ok();
    id.sinks.push(RtpSink {
        rtp_fd: fd,
        rtcp_mux,
        rtcp,
    });
    Ok(id.i_seq_sent_next)
}

/// Removes a downstream sink socket from an RTP stream ID (`rtp_del_sink`).
///
/// Safe to call even if `fd` is not currently registered.
pub fn rtp_del_sink(id: &mut sout_stream_id_sys_t, fd: i32) -> bool {
    if let Some(pos) = id.sinks.iter().position(|s| s.rtp_fd == fd) {
        let mut sink = id.sinks.remove(pos);
        if let Some(mut rtcp) = sink.rtcp.take() {
            CloseRTCP(&mut rtcp);
        }
        true
    } else {
        false
    }
}

/// Returns the next RTP sequence number to be sent (`rtp_get_seq`).
pub const fn rtp_get_seq(id: &sout_stream_id_sys_t) -> u16 {
    id.i_seq_sent_next
}

/// Computes the current RTP presentation timestamp and Normal Play Time (`rtp_get_ts`).
///
/// Returns `(timestamp, npt)`. Mirrors upstream `rtp_get_ts` deterministically using
/// caller-supplied `now`.
pub fn rtp_get_ts(
    p_stream: Option<&sout_stream_t>,
    id: Option<&sout_stream_id_sys_t>,
    now: VlcTick,
) -> (VlcTick, VlcTick) {
    let (pts_zero, npt_zero) = if let Some(stream) = p_stream {
        (stream.i_pts_zero, stream.i_npt_zero)
    } else if let Some(sid) = id {
        (sid.i_pts_zero, sid.i_npt_zero)
    } else {
        return (now, 0);
    };

    if npt_zero == VLC_TICK_INVALID || now < npt_zero {
        return (pts_zero, 0);
    }

    let npt = now - npt_zero;
    (pts_zero.saturating_add(npt), npt)
}

/// Populates the 12-byte RFC 3550 RTP header at the start of `out.data` (`rtp_packetize_common`).
pub fn rtp_packetize_common(
    id: &mut sout_stream_id_sys_t,
    out: &mut VlcFrame,
    b_m_bit: bool,
    i_pts: VlcTick,
) -> VlcResult<()> {
    if out.data.len() < RTP_HEADER_LEN {
        return Err(VlcError::InvalidArg(format!(
            "RTP packet buffer too small ({} < {RTP_HEADER_LEN})",
            out.data.len()
        )));
    }

    if !id.b_ts_init {
        if id.i_npt_zero == VLC_TICK_INVALID {
            id.i_npt_zero = i_pts.saturating_add(id.i_caching);
            id.i_pts_offset = id.i_pts_zero.saturating_sub(i_pts);
        }
        id.i_ts_offset = rtp_compute_ts(id.rtp_fmt.clock_rate, id.i_pts_offset);
        id.b_ts_init = true;
    }

    let i_timestamp =
        rtp_compute_ts(id.rtp_fmt.clock_rate, i_pts).wrapping_add(id.i_ts_offset);
    let seq = (id.i_sequence & 0xffff) as u16;

    out.data[0] = 0x80;
    out.data[1] = (if b_m_bit { 0x80 } else { 0x00 }) | (id.rtp_fmt.payload_type & 0x7f);
    out.data[2..4].copy_from_slice(&seq.to_be_bytes());
    out.data[4..8].copy_from_slice(&i_timestamp.to_be_bytes());
    out.data[8..12].copy_from_slice(&id.ssrc);
    out.pts = i_pts;

    id.i_sequence = id.i_sequence.wrapping_add(1);
    Ok(())
}

/// Enqueues a finalized RTP packet for transmission (`rtp_packetize_send`).
pub fn rtp_packetize_send(id: &mut sout_stream_id_sys_t, out: VlcFrame) {
    if out.data.len() >= RTP_HEADER_LEN {
        let seq = u16::from_be_bytes([out.data[2], out.data[3]]);
        id.i_seq_sent_next = seq.wrapping_add(1);
        for sink in &mut id.sinks {
            if let Some(rtcp) = &mut sink.rtcp {
                SendRTCP(rtcp, &out);
            }
        }
    }
    id.queue.push(out);
}

/// Returns the configured maximum RTP payload size excluding the 12-byte RTP header (`rtp_mtu`).
pub const fn rtp_mtu(id: &sout_stream_id_sys_t) -> usize {
    id.i_mtu.saturating_sub(RTP_HEADER_LEN)
}

fn decode_base64(input: &str) -> VlcResult<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return Err(VlcError::InvalidArg("invalid base64 length".to_string()));
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let a = val(chunk[0]).ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?;
        let b = val(chunk[1]).ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?;
        out.push((a << 2) | (b >> 4));

        if chunk[2] != b'=' {
            let c = val(chunk[2])
                .ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])
                    .ok_or_else(|| VlcError::InvalidArg("invalid base64 char".to_string()))?;
                out.push((c << 6) | d);
            }
        } else if chunk[3] != b'=' {
            return Err(VlcError::InvalidArg("invalid base64 padding".to_string()));
        }
    }
    Ok(out)
}

/// Emits an RFC 5215 packed Xiph configuration RTP packet extracted from `fmtp` (`rtp_packetize_xiph_config`).
pub fn rtp_packetize_xiph_config(
    id: &mut sout_stream_id_sys_t,
    fmtp: &str,
    i_pts: VlcTick,
) -> VlcResult<()> {
    let config_b64 = fmtp
        .split(';')
        .map(str::trim)
        .find_map(|part| part.strip_prefix("configuration="))
        .ok_or_else(|| VlcError::NotFound("Xiph configuration parameter in fmtp".to_string()))?;

    let config = decode_base64(config_b64)?;
    if config.len() < 9 {
        return Err(VlcError::InvalidArg(
            "Xiph configuration payload too short".to_string(),
        ));
    }

    // RFC 5215 payload header (4 bytes): 24-bit ident + F(2)=0 | VDT(2)=1 | pkts(4)=1
    let mut pkt = vec![0u8; RTP_HEADER_LEN + 4 + 2 + config.len()];
    pkt[RTP_HEADER_LEN..RTP_HEADER_LEN + 3].copy_from_slice(&config[0..3]);
    pkt[RTP_HEADER_LEN + 3] = 0x11;
    let payload_len = (config.len().min(u16::MAX as usize)) as u16;
    pkt[RTP_HEADER_LEN + 4..RTP_HEADER_LEN + 6].copy_from_slice(&payload_len.to_be_bytes());
    pkt[RTP_HEADER_LEN + 6..].copy_from_slice(&config);

    let mut frame = VlcFrame::new(pkt);
    rtp_packetize_common(id, &mut frame, false, i_pts)?;
    rtp_packetize_send(id, frame);
    Ok(())
}

/// Opens an RTCP sender instance bound to an RTP socket (`OpenRTCP`).
pub fn OpenRTCP(
    obj: &str,
    rtp_fd: i32,
    proto: i32,
    mux: bool,
) -> VlcResult<rtcp_sender_t> {
    if rtp_fd < 0 {
        return Err(VlcError::InvalidArg("rtp_fd must be non-negative".to_string()));
    }
    Ok(rtcp_sender_t {
        owner_name: obj.to_string(),
        rtp_fd,
        proto,
        mux,
        packets_sent: 0,
        bytes_sent: 0,
        last_rtp_ts: 0,
        last_seq: 0,
        closed: false,
    })
}

/// Closes an RTCP sender instance (`CloseRTCP`).
pub fn CloseRTCP(rtcp: &mut rtcp_sender_t) {
    rtcp.closed = true;
}

/// Updates RTCP sender report statistics for an outgoing RTP packet (`SendRTCP`).
pub fn SendRTCP(rtcp: &mut rtcp_sender_t, rtp: &VlcFrame) {
    if rtcp.closed || rtp.data.len() < RTP_HEADER_LEN {
        return;
    }
    let seq = u16::from_be_bytes([rtp.data[2], rtp.data[3]]);
    let ts = u32::from_be_bytes([rtp.data[4], rtp.data[5], rtp.data[6], rtp.data[7]]);
    let payload_len = rtp.data.len() - RTP_HEADER_LEN;

    rtcp.packets_sent = rtcp.packets_sent.saturating_add(1);
    rtcp.bytes_sent = rtcp.bytes_sent.saturating_add(payload_len as u64);
    rtcp.last_seq = seq;
    rtcp.last_rtp_ts = ts;
}

/// Resolves an RTP payload format descriptor from an elementary stream format or muxer (`rtp_get_fmt`).
pub fn rtp_get_fmt(
    _obj: &str,
    p_fmt: Option<&RtpEsFormat>,
    mux: Option<&str>,
) -> VlcResult<rtp_format_t> {
    if p_fmt.is_none() && mux.is_none() {
        return Err(VlcError::InvalidArg(
            "either elementary stream format or muxer must be provided".to_string(),
        ));
    }

    let mut fmt = rtp_format_t {
        payload_type: 96,
        cat: if mux.is_some() {
            EsCategory::Video
        } else {
            p_fmt.map_or(EsCategory::Unknown, |f| f.cat)
        },
        clock_rate: 90_000,
        channels: 0,
        bitrate: p_fmt.map_or(0, |f| f.bitrate / 1000),
        ptname: String::new(),
        fmtp: None,
        pf_packetize: None,
    };

    if fmt.cat == EsCategory::Audio {
        if let Some(es) = p_fmt {
            fmt.clock_rate = es.audio_rate;
            fmt.channels = es.audio_channels;
        }
    }

    if let Some(mux_name) = mux {
        if mux_name.starts_with("ts") {
            fmt.payload_type = 33;
            fmt.ptname = "MP2T".to_string();
        } else {
            fmt.ptname = "MP2P".to_string();
        }
        return Ok(fmt);
    }

    let es = p_fmt.ok_or_else(|| VlcError::InvalidArg("missing ES format".to_string()))?;
    match &es.codec.to_bytes() {
        b"ulaw" => {
            if es.audio_channels == 1 && es.audio_rate == 8000 {
                fmt.payload_type = 0;
            }
            fmt.ptname = "PCMU".to_string();
        }
        b"alaw" => {
            if es.audio_channels == 1 && es.audio_rate == 8000 {
                fmt.payload_type = 8;
            }
            fmt.ptname = "PCMA".to_string();
        }
        b"s16b" | b"s16l" => {
            if es.audio_channels == 1 && es.audio_rate == 44100 {
                fmt.payload_type = 11;
            } else if es.audio_channels == 2 && es.audio_rate == 44100 {
                fmt.payload_type = 10;
            }
            fmt.ptname = "L16".to_string();
        }
        b"mpga" => {
            fmt.payload_type = 14;
            fmt.clock_rate = 90_000;
            fmt.ptname = "MPA".to_string();
        }
        b"mpgv" => {
            fmt.payload_type = 32;
            fmt.ptname = "MPV".to_string();
        }
        b"h264" => {
            fmt.ptname = "H264".to_string();
            fmt.fmtp = Some("packetization-mode=1".to_string());
        }
        b"hevc" => {
            fmt.ptname = "H265".to_string();
        }
        b"mp4v" => {
            fmt.ptname = "MP4V-ES".to_string();
        }
        b"mp4a" => {
            fmt.ptname = "MP4A-LATM".to_string();
        }
        b"a52 " => {
            fmt.ptname = "AC3".to_string();
        }
        b"Opus" => {
            fmt.clock_rate = 48_000;
            fmt.channels = 2;
            fmt.ptname = "opus".to_string();
        }
        b"vorb" => {
            fmt.ptname = "vorbis".to_string();
        }
        b"theo" => {
            fmt.ptname = "theora".to_string();
        }
        b"VP80" => {
            fmt.ptname = "VP8".to_string();
        }
        b"VP90" => {
            fmt.ptname = "VP9".to_string();
        }
        b"RV24" | b"I420" => {
            fmt.ptname = "raw".to_string();
            if es.video_width > 0 && es.video_height > 0 {
                fmt.fmtp = Some(format!(
                    "sampling=YCbCr-4:2:0; width={}; height={}; depth=8; colorimetry=BT601-5",
                    es.video_width, es.video_height
                ));
            }
        }
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported RTP codec {}",
                es.codec
            )));
        }
    }

    Ok(fmt)
}

/// Extracts `(width, height)` from RFC 4175 raw video `fmtp` parameters (`rtp_get_video_geometry`).
pub fn rtp_get_video_geometry(id: &sout_stream_id_sys_t) -> VlcResult<(i32, i32)> {
    let fmtp = id
        .rtp_fmt
        .fmtp
        .as_deref()
        .ok_or_else(|| VlcError::Generic("missing fmtp for video geometry".to_string()))?;

    let mut width: Option<i32> = None;
    let mut height: Option<i32> = None;
    for token in fmtp.split(|c: char| c == ';' || c.is_ascii_whitespace()) {
        let t = token.trim();
        if let Some(v) = t.strip_prefix("width=") {
            width = v.parse::<i32>().ok();
        } else if let Some(v) = t.strip_prefix("height=") {
            height = v.parse::<i32>().ok();
        }
    }

    match (width, height) {
        (Some(w), Some(h)) => Ok((w, h)),
        _ => Err(VlcError::Generic(
            "failed to parse width and height from fmtp".to_string(),
        )),
    }
}

/// Returns the upper 16 bits of the 32-bit extended RTP sequence counter (`rtp_get_extended_sequence`).
pub const fn rtp_get_extended_sequence(id: &sout_stream_id_sys_t) -> u16 {
    (id.i_sequence >> 16) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_ts_is_linear_and_overflow_safe() {
        assert_eq!(rtp_compute_ts(90_000, CLOCK_FREQ), 90_000);
        assert_eq!(rtp_compute_ts(90_000, vlc_tick_from_sec(10)), 900_000);
        assert_eq!(rtp_compute_ts(48_000, vlc_tick_from_ms(500)), 24_000);
        // Large tick value that would overflow naive i64 * 90_000 without lldiv split
        let big_pts = 200_000_000_000_000i64;
        let expected = ((big_pts / CLOCK_FREQ) * 90_000) as u32;
        assert_eq!(rtp_compute_ts(90_000, big_pts), expected);
    }

    #[test]
    fn packetize_common_and_extended_sequence() {
        let mut id = sout_stream_id_sys_t {
            rtp_fmt: rtp_format_t {
                payload_type: 96,
                clock_rate: 90_000,
                ..Default::default()
            },
            ssrc: [0xDE, 0xAD, 0xBE, 0xEF],
            i_sequence: 0x0001_ffff,
            i_mtu: 1450,
            ..Default::default()
        };

        assert_eq!(rtp_mtu(&id), 1438);
        assert_eq!(rtp_get_extended_sequence(&id), 1);

        let mut pkt = VlcFrame::new(vec![0u8; RTP_HEADER_LEN + 4]);
        rtp_packetize_common(&mut id, &mut pkt, true, vlc_tick_from_sec(2)).unwrap();

        assert_eq!(pkt.data[0], 0x80);
        assert_eq!(pkt.data[1], 0x80 | 96);
        assert_eq!(u16::from_be_bytes([pkt.data[2], pkt.data[3]]), 0xffff);
        assert_eq!(&pkt.data[8..12], &[0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(rtp_get_extended_sequence(&id), 2);

        rtp_packetize_send(&mut id, pkt);
        assert_eq!(rtp_get_seq(&id), 0);
        assert_eq!(id.queue.len(), 1);
    }

    #[test]
    fn rtp_format_and_video_geometry() {
        let ts_fmt = rtp_get_fmt("sout", None, Some("ts")).unwrap();
        assert_eq!(ts_fmt.payload_type, 33);
        assert_eq!(ts_fmt.ptname, "MP2T");

        let raw_es = RtpEsFormat {
            codec: VlcFourcc::from_bytes(*b"I420"),
            cat: EsCategory::Video,
            video_width: 1280,
            video_height: 720,
            ..Default::default()
        };
        let raw_fmt = rtp_get_fmt("sout", Some(&raw_es), None).unwrap();
        let id = sout_stream_id_sys_t {
            rtp_fmt: raw_fmt,
            ..Default::default()
        };
        assert_eq!(rtp_get_video_geometry(&id).unwrap(), (1280, 720));
    }

    #[test]
    fn rtsp_sdp_rtcp_and_xiph_config_roundtrip() {
        let mut rtsp = RtspSetup("sout", "/live").unwrap();
        let mut sid = sout_stream_id_sys_t {
            rtp_fmt: rtp_format_t {
                payload_type: 96,
                clock_rate: 48_000,
                channels: 2,
                cat: EsCategory::Audio,
                bitrate: 128,
                ptname: "vorbis".to_string(),
                fmtp: Some("configuration=AAAAAQIDBAUGBwgJ".to_string()),
                pf_packetize: None,
            },
            ssrc: [0x01, 0x02, 0x03, 0x04],
            ..Default::default()
        };

        assert_eq!(rtp_add_sink(&mut sid, 7, true).unwrap(), 0);
        let track_id = RtspAddId(&mut rtsp, Some(&sid), 0x0102_0304, 48_000, -1).unwrap();
        assert_eq!(
            RtspAppendTrackPath(&rtsp.tracks[0], "rtsp://127.0.0.1:8554/live/"),
            "rtsp://127.0.0.1:8554/live/trackID=0"
        );
        let (ssrc, seq) = RtspTrackAttach(&mut rtsp, "sess-1", track_id, &sid).unwrap();
        assert_eq!((ssrc, seq), (0x0102_0304, 0));

        rtp_packetize_xiph_config(
            &mut sid,
            "configuration=AAAAAQIDBAUGBwgJ",
            vlc_tick_from_sec(1),
        )
        .unwrap();
        assert_eq!(sid.queue.len(), 1);
        assert_eq!(sid.sinks[0].rtcp.as_ref().unwrap().packets_sent, 1);

        let stream = sout_stream_t {
            session_name: "TestStream".to_string(),
            destination: "127.0.0.1".to_string(),
            streams: vec![sid.clone()],
            ..Default::default()
        };
        let sdp = SDPGenerate(&stream, Some("rtsp://127.0.0.1:8554/live"));
        assert!(sdp.contains("m=audio 0 RTP/AVP 96"));
        assert!(sdp.contains("a=rtpmap:96 vorbis/48000/2"));
        assert!(sdp.contains("a=control:rtsp://127.0.0.1:8554/live/trackID=0"));

        RtspTrackDetach(&mut rtsp, "sess-1", Some(&sid)).unwrap();
        RtspDelId(&mut rtsp, track_id).unwrap();
        assert!(rtp_del_sink(&mut sid, 7));
        assert!(!rtp_del_sink(&mut sid, 7));
        RtspUnsetup(rtsp);
    }

    #[test]
    fn rtp_get_ts_tracks_npt_after_start() {
        let mut stream = sout_stream_t {
            i_pts_zero: vlc_tick_from_sec(100),
            i_npt_zero: VLC_TICK_INVALID,
            ..Default::default()
        };
        assert_eq!(
            rtp_get_ts(Some(&stream), None, vlc_tick_from_sec(50)),
            (vlc_tick_from_sec(100), 0)
        );

        stream.i_npt_zero = vlc_tick_from_sec(50);
        assert_eq!(
            rtp_get_ts(Some(&stream), None, vlc_tick_from_sec(55)),
            (vlc_tick_from_sec(105), vlc_tick_from_sec(5))
        );
    }
}
