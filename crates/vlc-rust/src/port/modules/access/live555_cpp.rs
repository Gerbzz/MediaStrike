//! Pure-Rust port of `videolan/vlc` `modules/access/live555.cpp`
//! (LIVE555 RTP/RTSP/SDP access and demuxer).
//!
//! Upstream provenance:
//! - Original file: `modules/access/live555.cpp` (and `modules/access/live555_dtsgen.h`)
//! - Copyright (C) 2003-2007 VLC authors and VideoLAN; Copyright (C) 2018 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

/// Default initial RTP frame buffer size for video tracks (`DEFAULT_FRAME_BUFFER_SIZE`).
pub const DEFAULT_FRAME_BUFFER_SIZE: usize = 250_000;
/// Maximum frame buffer growth cap (`2000000` in `StreamRead`).
pub const MAX_FRAME_BUFFER_SIZE: usize = 2_000_000;
/// Socket receive buffer size hint for audio tracks.
pub const AUDIO_RECEIVE_BUFFER_SIZE: usize = 100_000;
/// Socket receive buffer size hint for video tracks.
pub const VIDEO_RECEIVE_BUFFER_SIZE: usize = 2_000_000;
/// RTP packet reordering threshold in microseconds (`0.2s`).
pub const RTP_REORDER_THRESHOLD_US: u32 = 200_000;

/// Default RTSP TCP port when none is specified in the URL.
pub const DEFAULT_RTSP_PORT: u16 = 554;
/// Default HTTP tunnel port (`rtsp-http-port`).
pub const DEFAULT_HTTP_TUNNEL_PORT: u16 = 80;
/// Default RFC 2326 RTSP session timeout in seconds when server timeout <= 2.
pub const DEFAULT_RTSP_TIMEOUT_SEC: i64 = 60;

/// PCR observation threshold (`PCR_OBS = VLC_TICK_FROM_MS(250)`).
pub const PCR_OBS: VlcTick = vlc_tick_from_ms(250);
/// PCR offset subtracted from minimum track PCR (`PCR_OFF = PCR_OBS`).
pub const PCR_OFF: VlcTick = PCR_OBS;

/// Interval for `TaskInterruptData` watchdog in microseconds (`300ms`).
pub const DATA_INTERRUPT_INTERVAL_US: u64 = 300_000;
/// Consecutive data interrupts before unicast TCP rollover / EOF (~10s).
pub const UNICAST_NO_DATA_LIMIT: i32 = 34;
/// Consecutive data interrupts threshold for multicast (~36s).
pub const MULTICAST_NO_DATA_LIMIT: i32 = 120;

/// Server capability flag: supports RTSP `Scale:` rate control (`CAP_RATE_CONTROL`).
pub const CAP_RATE_CONTROL: u32 = 1 << 1;
/// Server capability flag: supports per-subsession `TEARDOWN` (`CAP_SUBSESSION_TEARDOWN`).
pub const CAP_SUBSESSION_TEARDOWN: u32 = 1 << 2;
/// Server capability flag: supports per-subsession `PAUSE` (`CAP_SUBSESSION_PAUSE`).
pub const CAP_SUBSESSION_PAUSE: u32 = 1 << 3;
/// Default capabilities bitmask (`CAPS_DEFAULT`).
pub const CAPS_DEFAULT: u32 = CAP_RATE_CONTROL;

/// Block/frame discontinuity flag (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
/// Block/frame corrupted flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;
/// Block/frame access-unit end flag (`BLOCK_FLAG_AU_END`).
pub const BLOCK_FLAG_AU_END: u32 = 1 << 11;

/// Maximum B-frame reorder depth tracked by `DtsGen` (`DTSGEN_REORDER_MAX`).
pub const DTSGEN_REORDER_MAX: usize = 4;
/// History window size for `DtsGen` (`DTSGEN_HISTORY_COUNT`).
pub const DTSGEN_HISTORY_COUNT: usize = DTSGEN_REORDER_MAX + 2;

/// VLC FourCC constants used by `live555.cpp`.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes([0, 0, 0, 0]);
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S20B: VlcFourcc = VlcFourcc::from_bytes(*b"s20b");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_DAT12: VlcFourcc = VlcFourcc::from_bytes(*b"da12");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = VlcFourcc::from_bytes(*b"g726");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spxr");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");

pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_H261: VlcFourcc = VlcFourcc::from_bytes(*b"h261");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");

pub const VLC_CODEC_ITU_T140: VlcFourcc = VlcFourcc::from_bytes(*b"t140");

/// Kasenna User-Agent override required for KeepAlive parsing (`VLC_MEDIA_PLAYER_KA`).
pub const KASENNA_USER_AGENT: &str = "VLC_MEDIA_PLAYER_KA";

/// Module options corresponding to `vlc_module_begin ()` in `live555.cpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Live555Config {
    pub rtsp_tcp: bool,
    pub rtp_client_port: i32,
    pub rtsp_mcast: bool,
    pub rtsp_http: bool,
    pub rtsp_http_port: u16,
    pub rtsp_kasenna: bool,
    pub rtsp_wmserver: bool,
    pub rtsp_user: Option<String>,
    pub rtsp_pwd: Option<String>,
    pub rtsp_frame_buffer_size: usize,
    pub network_caching_ms: i64,
    pub ipv4_timeout_ms: i32,
    pub satip_host: Option<String>,
}

impl Default for Live555Config {
    fn default() -> Self {
        Self {
            rtsp_tcp: false,
            rtp_client_port: -1,
            rtsp_mcast: false,
            rtsp_http: false,
            rtsp_http_port: DEFAULT_HTTP_TUNNEL_PORT,
            rtsp_kasenna: false,
            rtsp_wmserver: false,
            rtsp_user: None,
            rtsp_pwd: None,
            rtsp_frame_buffer_size: DEFAULT_FRAME_BUFFER_SIZE,
            network_caching_ms: 1000,
            ipv4_timeout_ms: 5000,
            satip_host: None,
        }
    }
}

/// Parsed URL structure mirroring `vlc_url_t` for RTSP/SDP connections.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RtspUrl {
    pub protocol: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub option: Option<String>,
}

impl RtspUrl {
    /// Parses a URL string into `RtspUrl`.
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        let (protocol, rest) = match trimmed.find("://") {
            Some(idx) => (&trimmed[..idx], &trimmed[idx + 3..]),
            None => {
                return Err(VlcError::InvalidArg(format!(
                    "missing scheme in RTSP URL: {raw}"
                )));
            }
        };

        let (authority, path_and_query) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };

        let (path, option) = match path_and_query.find('?') {
            Some(idx) => (
                path_and_query[..idx].to_string(),
                Some(path_and_query[idx + 1..].to_string()),
            ),
            None => (path_and_query.to_string(), None),
        };

        let (userinfo, hostport) = match authority.rfind('@') {
            Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(ui) => match ui.find(':') {
                Some(idx) => (
                    Some(ui[..idx].to_string()),
                    Some(ui[idx + 1..].to_string()),
                ),
                None => (Some(ui.to_string()), None),
            },
            None => (None, None),
        };

        let (host, port) = if hostport.starts_with('[') {
            if let Some(end_bracket) = hostport.find(']') {
                let h = hostport[1..end_bracket].to_string();
                let after = &hostport[end_bracket + 1..];
                let p = if let Some(port_str) = after.strip_prefix(':') {
                    port_str.parse::<u16>().unwrap_or(0)
                } else {
                    0
                };
                (h, p)
            } else {
                (hostport.to_string(), 0)
            }
        } else if let Some(colon) = hostport.rfind(':') {
            let p = hostport[colon + 1..].parse::<u16>().unwrap_or(0);
            (hostport[..colon].to_string(), p)
        } else {
            (hostport.to_string(), 0)
        };

        Ok(Self {
            protocol: protocol.to_ascii_lowercase(),
            username,
            password,
            host,
            port,
            path,
            option,
        })
    }

    /// Formats the URL without credentials and defaulting port `0` to `554` (`passwordLessURL`).
    pub fn password_less_url(&self) -> String {
        let port = if self.port == 0 {
            DEFAULT_RTSP_PORT
        } else {
            self.port
        };
        let host_fmt = if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let mut out = format!("{}://{}:{}", self.protocol, host_fmt, port);
        if !self.path.is_empty() {
            if !self.path.starts_with('/') {
                out.push('/');
            }
            out.push_str(&self.path);
        }
        if let Some(opt) = &self.option {
            out.push('?');
            out.push_str(opt);
        }
        out
    }
}

/// Checks whether `Open()` should bail out early so the SAT>IP module handles the stream.
pub fn should_bail_for_satip(location: &str, satip_host: Option<&str>) -> bool {
    location.starts_with("sat.ip") || satip_host.is_some()
}

/// Checks the initial SDP bytes peeked in `Open()` (`v=0\r\n`, `v=0\n`, or `[a-z]=`).
pub fn looks_like_sdp(peek: &[u8]) -> bool {
    if peek.len() < 7 {
        return false;
    }
    if peek.starts_with(b"v=0\r\n") || peek.starts_with(b"v=0\n") {
        return true;
    }
    peek[0].is_ascii_lowercase() && peek[1] == b'='
}

/// Normalizes a local SDP URL by replacing spaces with `'+'` as in `Open()`.
pub fn normalize_sdp_stream_url(url: &str) -> String {
    url.replace(' ', "+")
}

/// Elementary stream format descriptor (`es_format_t` subset used by `live555.cpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub bitrate: u32,
    pub audio_channels: u32,
    pub audio_rate: u32,
    pub audio_bits_per_sample: u32,
    pub video_width: u32,
    pub video_height: u32,
}

impl EsFormat {
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            packetized: true,
            extra: Vec::new(),
            language: None,
            bitrate: 0,
            audio_channels: 0,
            audio_rate: 0,
            audio_bits_per_sample: 0,
            video_width: 0,
            video_height: 0,
        }
    }
}

/// Track transport packaging mode (`live_track_t::format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TrackFormat {
    SingleStream,
    MultiplexedStream { muxer: &'static str },
    QuicktimeStream,
    AsfStream,
}

/// Track selection/teardown lifecycle state (`live_track_t::state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TrackState {
    None,
    Selected,
    Ignored,
    Teardown,
}

/// DTS rebuilder for PTS-only RTSP streams (`struct dtsgen_t` from `live555_dtsgen.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DtsGen {
    pub history: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub ordered_dts: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub starting_dts: VlcTick,
    pub starting_diff: VlcTick,
    pub reorder_depth: usize,
    pub count: usize,
}

impl Default for DtsGen {
    fn default() -> Self {
        Self::new()
    }
}

impl DtsGen {
    /// Initializes a fresh `DtsGen` (`dtsgen_Init`).
    pub fn new() -> Self {
        Self {
            history: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            ordered_dts: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            starting_dts: VLC_TICK_INVALID,
            starting_diff: 0,
            reorder_depth: 0,
            count: 0,
        }
    }

    /// Resets reordering history after a seek or discontinuity (`dtsgen_Resync`).
    pub fn resync(&mut self) {
        self.count = 0;
        self.reorder_depth = 0;
    }

    /// Records the next received frame PTS and updates detected B-frame reorder depth (`dtsgen_AddNextPTS`).
    pub fn add_next_pts(&mut self, pts: VlcTick) {
        if self.count > 0 && self.count < DTSGEN_HISTORY_COUNT {
            let start = self.count.saturating_sub(1 + self.reorder_depth);
            if start < self.count && self.history[start] > pts {
                if self.reorder_depth < DTSGEN_REORDER_MAX {
                    self.reorder_depth += 1;
                }
            }
        }

        if self.count == DTSGEN_HISTORY_COUNT {
            self.ordered_dts[0] = pts;
            self.history.copy_within(1..self.count, 0);
            self.history[self.count - 1] = pts;
        } else {
            self.history[self.count] = pts;
            self.ordered_dts[self.count] = pts;
            self.count += 1;
        }

        self.ordered_dts[..self.count].sort_unstable();
    }

    /// Computes monotonic DTS for the current frame (`dtsgen_GetDTS`).
    pub fn get_dts(&mut self) -> VlcTick {
        let mut dts = VLC_TICK_INVALID;
        if self.count > DTSGEN_REORDER_MAX {
            let idx = self.count - self.reorder_depth - 1;
            dts = self.ordered_dts[idx];
        } else if self.count == 1 {
            dts = (self.history[0] - vlc_tick_from_ms(150)).max(VLC_TICK_0);
            self.starting_dts = dts;
            self.starting_diff = self.history[0] - dts;
        } else if self.count > 1 {
            let diff = self.ordered_dts[self.count - 1] - self.ordered_dts[0];
            let step_diff = self.starting_diff.min(diff);
            self.starting_dts += step_diff / DTSGEN_REORDER_MAX as VlcTick;
            dts = self.starting_dts;
        }
        dts
    }
}

/// Decodes RFC 4648 base64 strings, ignoring ASCII whitespace.
pub fn base64_decode(input: &str) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    let mut padding_seen = false;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            padding_seen = true;
            continue;
        }
        if padding_seen {
            return Err(VlcError::InvalidArg(
                "unexpected base64 character after padding".to_string(),
            ));
        }
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid base64 byte: 0x{b:02x}"
                )));
            }
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }

    Ok(out)
}

/// Parses comma-separated base64 parameter sets (H.264 `sprop-parameter-sets` or H.265 xPS)
/// into Annex-B `00 00 00 01` prefixed NAL units (`parseH264ConfigStr`).
pub fn parse_h264_config_str(config_str: Option<&str>) -> Vec<u8> {
    let Some(s) = config_str else {
        return Vec::new();
    };
    if s.is_empty() {
        return Vec::new();
    }

    let mut cfg = Vec::new();
    for record in s.split(',') {
        cfg.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        if let Ok(decoded) = base64_decode(record.trim()) {
            cfg.extend_from_slice(&decoded);
        }
    }
    cfg
}

/// Combines H.265 VPS/SPS/PPS `fmtp` strings into a single Annex-B extradata buffer.
pub fn parse_hevc_config_strs(
    vps: Option<&str>,
    sps: Option<&str>,
    pps: Option<&str>,
) -> Vec<u8> {
    let mut out = Vec::new();
    for part in [vps, sps, pps] {
        out.extend_from_slice(&parse_h264_config_str(part));
    }
    out
}

/// Parses RFC 5215 base64 Vorbis/Theora configuration string (`parseVorbisConfigStr`).
pub fn parse_vorbis_config_str(config_str: Option<&str>) -> Option<Vec<u8>> {
    let s = config_str?;
    if s.is_empty() {
        return None;
    }
    let decoded = base64_decode(s).ok()?;
    const HEADER_SKIP: usize = 9;
    if decoded.len() > HEADER_SKIP && decoded[3] == 1 {
        Some(decoded[HEADER_SKIP..].to_vec())
    } else {
        None
    }
}

/// Parses hexadecimal config string (`parseGeneralConfigStr` / `parseStreamMuxConfigStr`).
pub fn parse_hex_config_str(config_str: Option<&str>) -> Vec<u8> {
    let Some(s) = config_str else {
        return Vec::new();
    };
    let hex_bytes: Vec<u8> = s
        .bytes()
        .filter(|b| b.is_ascii_hexdigit())
        .collect();
    let mut out = Vec::with_capacity(hex_bytes.len() / 2);
    for pair in hex_bytes.chunks_exact(2) {
        let hi = hex_val(pair[0]);
        let lo = hex_val(pair[1]);
        out.push((hi << 4) | lo);
    }
    out
}

fn hex_val(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        b'A'..=b'F' => b - b'A' + 10,
        _ => 0,
    }
}

/// Case-insensitive substring search helper (`strcasestr` equivalent).
fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let h_lower = haystack.to_ascii_lowercase();
    let n_lower = needle.to_ascii_lowercase();
    h_lower.find(&n_lower)
}

/// Parses `Opus` `fmtp` parameters (`maxcodedaudiobandwidth=`, `stereo=`) and builds
/// an RFC 7845 `OpusHead` extradata packet (`parseOpusConfigStr`).
pub fn parse_opus_config_str(config_str: Option<&str>) -> (Vec<u8>, u32, u32) {
    let mut input_sample_rate: u32 = 48_000;
    let mut channels: u32 = 2;

    if let Some(cfg) = config_str {
        if let Some(idx) = find_ascii_case_insensitive(cfg, "maxcodedaudiobandwidth=") {
            let rest = &cfg[idx + 23..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(parsed) = digits.parse::<u32>() {
                const VALID_RATES_KHZ: [u32; 4] = [8, 12, 16, 24];
                if VALID_RATES_KHZ.iter().any(|&k| k * 1000 == parsed) {
                    input_sample_rate = parsed;
                }
            }
        }
        if let Some(idx) = find_ascii_case_insensitive(cfg, "stereo=") {
            let rest = &cfg[idx + 7..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(parsed) = digits.parse::<u32>() {
                if (parsed & !1u32) == 0 {
                    channels = parsed;
                } else {
                    channels = 2;
                }
            }
        }
    }

    // Build standard 19-byte RFC 7845 OpusHead header.
    let mut extra = Vec::with_capacity(19);
    extra.extend_from_slice(b"OpusHead");
    extra.push(1); // Version
    extra.push(channels.min(255) as u8);
    extra.extend_from_slice(&0u16.to_le_bytes()); // Pre-skip
    extra.extend_from_slice(&input_sample_rate.to_le_bytes());
    extra.extend_from_slice(&0i16.to_le_bytes()); // Output gain
    extra.push(0); // Channel mapping family 0

    (extra, channels, input_sample_rate)
}

/// Checks if an IPv4 or IPv6 address string is a multicast address (`IsMulticastAddress`).
pub fn is_multicast_address(addr: &str) -> bool {
    let trimmed = addr.trim().trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip4) = trimmed.parse::<std::net::Ipv4Addr>() {
        return ip4.is_multicast();
    }
    if let Ok(ip6) = trimmed.parse::<std::net::Ipv6Addr>() {
        return ip6.is_multicast();
    }
    false
}

/// Extracts session-level `a=lang:` before the first `m=` media section.
pub fn extract_session_language(sdp: &str) -> Option<String> {
    let attr_end = sdp
        .find("\nm=")
        .or_else(|| sdp.find("\rm="))?;
    let head = &sdp[..attr_end];
    let lang_idx = head.find("a=lang:")?;
    let val = &head[lang_idx + 7..];
    let len = val.find([' ', '\r', '\n']).unwrap_or(val.len());
    if len == 0 {
        None
    } else {
        Some(val[..len].to_string())
    }
}

/// Extracts track-level `a=lang:` or falls back to session-level language.
pub fn extract_track_language(sub_sdp: &str, session_lang: Option<&str>) -> Option<String> {
    if let Some(idx) = sub_sdp.find("a=lang:") {
        let val = &sub_sdp[idx + 7..];
        let len = val.find([' ', '\r', '\n']).unwrap_or(val.len());
        if len > 0 {
            return Some(val[..len].to_string());
        }
    }
    session_lang.map(str::to_string)
}

/// Extracts and base64-decodes an ASF header embedded in an SDP `a=pgmpu:` line (`ParseASF`).
pub fn parse_asf_sdp_header(sdp: &str) -> VlcResult<Vec<u8>> {
    const MARKER: &str = "a=pgmpu:data:application/vnd.ms.wms-hdr.asfv1;base64,";
    let start = find_ascii_case_insensitive(sdp, MARKER)
        .ok_or_else(|| VlcError::NotFound("ASF pgmpu header marker not found".to_string()))?;
    let after = &sdp[start + MARKER.len()..];
    let line = after.split('\n').next().unwrap_or(after).trim_end_matches('\r');
    if line.is_empty() {
        return Err(VlcError::Generic("empty ASF header payload".to_string()));
    }
    let decoded = base64_decode(line)?;
    if decoded.is_empty() {
        return Err(VlcError::Generic("decoded ASF header is empty".to_string()));
    }
    Ok(decoded)
}

/// Extracts `i_min_data_packet_size` from a decoded ASF header object when present.
pub fn parse_asf_min_packet_size(header: &[u8]) -> Option<usize> {
    // Standard ASF File Properties Object GUID: 8CABDCA1-A947-11CF-8EE4-00C00C205365
    const FILE_PROP_GUID: [u8; 16] = [
        0xA1, 0xDC, 0xAB, 0x8C, 0x47, 0xA9, 0xCF, 0x11,
        0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65,
    ];
    if header.len() < 30 {
        return None;
    }
    // Search sub-objects starting after the 30-byte ASF Header Object prefix.
    let mut offset = 30usize;
    while offset + 24 <= header.len() {
        let obj_size = u64::from_le_bytes(header[offset + 16..offset + 24].try_into().ok()?) as usize;
        if obj_size < 24 || offset.saturating_add(obj_size) > header.len() {
            break;
        }
        if header[offset..offset + 16] == FILE_PROP_GUID && offset + 96 <= header.len() {
            // Minimum Data Packet Size is at offset 92 within File Properties Object.
            let min_pkt = u32::from_le_bytes(
                header[offset + 92..offset + 96].try_into().ok()?,
            ) as usize;
            return if min_pkt > 0 { Some(min_pkt) } else { None };
        }
        offset += obj_size;
    }
    None
}

/// Parsed SDP media subsession descriptor mirroring Live555 `MediaSubsession`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSubsessionDesc {
    pub medium_name: String,
    pub codec_name: String,
    pub num_channels: u32,
    pub rtp_timestamp_frequency: u32,
    pub connection_endpoint: String,
    pub session_id: Option<String>,
    pub saved_sdp_lines: String,
    pub fmtp_config: Option<String>,
    pub fmtp_sprop_parameter_sets: Option<String>,
    pub fmtp_sprop_vps: Option<String>,
    pub fmtp_sprop_sps: Option<String>,
    pub fmtp_sprop_pps: Option<String>,
    pub client_port: Option<u16>,
    pub play_start_time: f64,
    pub play_end_time: f64,
}

impl Default for MediaSubsessionDesc {
    fn default() -> Self {
        Self {
            medium_name: String::new(),
            codec_name: String::new(),
            num_channels: 1,
            rtp_timestamp_frequency: 90_000,
            connection_endpoint: String::new(),
            session_id: None,
            saved_sdp_lines: String::new(),
            fmtp_config: None,
            fmtp_sprop_parameter_sets: None,
            fmtp_sprop_vps: None,
            fmtp_sprop_sps: None,
            fmtp_sprop_pps: None,
            client_port: None,
            play_start_time: 0.0,
            play_end_time: 0.0,
        }
    }
}

/// Minimal SDP parser extracting session metadata and media subsessions.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSdpSession {
    pub session_language: Option<String>,
    pub play_start_time: f64,
    pub play_end_time: f64,
    pub subsessions: Vec<MediaSubsessionDesc>,
}

impl ParsedSdpSession {
    /// Parses an SDP description string into session and media subsessions.
    pub fn parse(sdp: &str) -> VlcResult<Self> {
        if sdp.trim().is_empty() {
            return Err(VlcError::InvalidArg("empty SDP description".to_string()));
        }

        let session_language = extract_session_language(sdp);
        let mut session_conn = String::new();
        let mut play_start = 0.0_f64;
        let mut play_end = 0.0_f64;
        let mut subsessions: Vec<MediaSubsessionDesc> = Vec::new();
        let mut current: Option<MediaSubsessionDesc> = None;

        for raw_line in sdp.lines() {
            let line = raw_line.trim_end_matches('\r');
            if let Some(m_rest) = line.strip_prefix("m=") {
                if let Some(prev) = current.take() {
                    subsessions.push(prev);
                }
                let mut parts = m_rest.split_whitespace();
                let medium = parts.next().unwrap_or("").to_string();
                let _port = parts.next();
                let _proto = parts.next();
                let payload_type = parts.next().unwrap_or("");
                let mut sub = MediaSubsessionDesc {
                    medium_name: medium.clone(),
                    connection_endpoint: session_conn.clone(),
                    saved_sdp_lines: format!("{line}\n"),
                    ..MediaSubsessionDesc::default()
                };
                // Static RTP payload defaults (RFC 3551)
                match payload_type {
                    "0" => {
                        sub.codec_name = "PCMU".to_string();
                        sub.rtp_timestamp_frequency = 8000;
                    }
                    "8" => {
                        sub.codec_name = "PCMA".to_string();
                        sub.rtp_timestamp_frequency = 8000;
                    }
                    "14" => {
                        sub.codec_name = "MPA".to_string();
                        sub.rtp_timestamp_frequency = 90_000;
                    }
                    "26" => {
                        sub.codec_name = "JPEG".to_string();
                        sub.rtp_timestamp_frequency = 90_000;
                    }
                    "31" => {
                        sub.codec_name = "H261".to_string();
                        sub.rtp_timestamp_frequency = 90_000;
                    }
                    "32" => {
                        sub.codec_name = "MPV".to_string();
                        sub.rtp_timestamp_frequency = 90_000;
                    }
                    "33" => {
                        sub.codec_name = "MP2T".to_string();
                        sub.rtp_timestamp_frequency = 90_000;
                    }
                    "34" => {
                        sub.codec_name = "H263".to_string();
                        sub.rtp_timestamp_frequency = 90_000;
                    }
                    _ => {}
                }
                current = Some(sub);
                continue;
            }

            if let Some(c_rest) = line.strip_prefix("c=") {
                // c=IN IP4 <addr>[/<ttl>]
                if let Some(addr_tok) = c_rest.split_whitespace().nth(2) {
                    let addr = addr_tok.split('/').next().unwrap_or(addr_tok).to_string();
                    if let Some(sub) = current.as_mut() {
                        sub.connection_endpoint = addr;
                    } else {
                        session_conn = addr;
                    }
                }
            } else if let Some(range_rest) = line.strip_prefix("a=range:npt=") {
                if let Some((s_str, e_str)) = range_rest.split_once('-') {
                    if let Ok(s_val) = s_str.trim().parse::<f64>() {
                        play_start = s_val;
                    }
                    if let Ok(e_val) = e_str.trim().parse::<f64>() {
                        play_end = e_val;
                    }
                }
            }

            if let Some(sub) = current.as_mut() {
                sub.saved_sdp_lines.push_str(line);
                sub.saved_sdp_lines.push('\n');

                if let Some(rtpmap) = line.strip_prefix("a=rtpmap:") {
                    if let Some((_, enc)) = rtpmap.split_once(' ') {
                        let mut enc_parts = enc.split('/');
                        if let Some(codec) = enc_parts.next() {
                            sub.codec_name = codec.trim().to_string();
                        }
                        if let Some(rate) = enc_parts.next().and_then(|r| r.trim().parse::<u32>().ok())
                        {
                            sub.rtp_timestamp_frequency = rate;
                        }
                        if let Some(ch) = enc_parts.next().and_then(|c| c.trim().parse::<u32>().ok())
                        {
                            sub.num_channels = ch;
                        }
                    }
                } else if let Some(fmtp) = line.strip_prefix("a=fmtp:") {
                    let params = fmtp.split_once(' ').map(|(_, p)| p).unwrap_or(fmtp);
                    if sub.codec_name.eq_ignore_ascii_case("OPUS") {
                        sub.fmtp_config = Some(params.to_string());
                    }
                    for kv in params.split(';') {
                        let kv = kv.trim();
                        if let Some((k, v)) = kv.split_once('=') {
                            let key = k.trim().to_ascii_lowercase();
                            let val = v.trim().to_string();
                            match key.as_str() {
                                "config" => sub.fmtp_config = Some(val),
                                "sprop-parameter-sets" => {
                                    sub.fmtp_sprop_parameter_sets = Some(val)
                                }
                                "sprop-vps" => sub.fmtp_sprop_vps = Some(val),
                                "sprop-sps" => sub.fmtp_sprop_sps = Some(val),
                                "sprop-pps" => sub.fmtp_sprop_pps = Some(val),
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        if let Some(last) = current {
            subsessions.push(last);
        }

        for sub in &mut subsessions {
            sub.play_start_time = play_start;
            sub.play_end_time = play_end;
        }

        Ok(Self {
            session_language,
            play_start_time: play_start,
            play_end_time: play_end,
            subsessions,
        })
    }
}

/// Configures `EsFormat` and `TrackFormat` from an SDP `MediaSubsessionDesc`
/// matching the exact codec table in `SessionsSetup()`.
pub fn configure_track_from_subsession(
    sub: &MediaSubsessionDesc,
    session_lang: Option<&str>,
) -> Option<(EsFormat, TrackFormat, bool)> {
    let mut format = TrackFormat::SingleStream;
    let mut discard_trunc = false;
    let mut fmt;

    match sub.medium_name.as_str() {
        "audio" => {
            fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_UNKNOWN);
            fmt.audio_channels = sub.num_channels;
            fmt.audio_rate = sub.rtp_timestamp_frequency;

            match sub.codec_name.as_str() {
                "MPA" | "MPA-ROBUST" | "X-MP3-DRAFT-00" => {
                    fmt.codec = VLC_CODEC_MPGA;
                    fmt.audio_rate = 0;
                }
                "AC3" => {
                    fmt.codec = VLC_CODEC_A52;
                    fmt.audio_rate = 0;
                }
                "L16" => {
                    fmt.codec = VLC_CODEC_S16B;
                    fmt.audio_bits_per_sample = 16;
                }
                "L20" => {
                    fmt.codec = VLC_CODEC_S20B;
                    fmt.audio_bits_per_sample = 20;
                }
                "L24" => {
                    fmt.codec = VLC_CODEC_S24B;
                    fmt.audio_bits_per_sample = 24;
                }
                "L8" => {
                    fmt.codec = VLC_CODEC_U8;
                    fmt.audio_bits_per_sample = 8;
                }
                "DAT12" => {
                    fmt.codec = VLC_CODEC_DAT12;
                    fmt.audio_bits_per_sample = 12;
                }
                "PCMU" => {
                    fmt.codec = VLC_CODEC_MULAW;
                    fmt.audio_bits_per_sample = 8;
                }
                "PCMA" => {
                    fmt.codec = VLC_CODEC_ALAW;
                    fmt.audio_bits_per_sample = 8;
                }
                c if c.starts_with("G726") => {
                    fmt.codec = VLC_CODEC_ADPCM_G726;
                    fmt.audio_rate = 8000;
                    fmt.audio_channels = 1;
                    if let Some(rate_suffix) = c.get(5..) {
                        fmt.bitrate = match rate_suffix {
                            "40" => 40_000,
                            "32" => 32_000,
                            "24" => 24_000,
                            "16" => 16_000,
                            _ => 0,
                        };
                    }
                }
                "AMR" => fmt.codec = VLC_CODEC_AMR_NB,
                "AMR-WB" => fmt.codec = VLC_CODEC_AMR_WB,
                "MP4A-LATM" | "MPEG4-GENERIC" => {
                    fmt.codec = VLC_CODEC_MP4A;
                    fmt.extra = parse_hex_config_str(sub.fmtp_config.as_deref());
                }
                "X-ASF-PF" => {
                    format = TrackFormat::AsfStream;
                }
                "X-QT" | "X-QUICKTIME" => {
                    format = TrackFormat::QuicktimeStream;
                }
                "SPEEX" => {
                    fmt.codec = VLC_CODEC_SPEEX;
                }
                "VORBIS" => {
                    fmt.codec = VLC_CODEC_VORBIS;
                    if let Some(extra) = parse_vorbis_config_str(sub.fmtp_config.as_deref()) {
                        fmt.extra = extra;
                    }
                }
                "OPUS" => {
                    let (extra, ch, rate) =
                        parse_opus_config_str(sub.fmtp_config.as_deref());
                    fmt.codec = VLC_CODEC_OPUS;
                    fmt.audio_channels = ch;
                    fmt.audio_rate = rate;
                    fmt.extra = extra;
                }
                _ => {}
            }
        }
        "video" => {
            fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_UNKNOWN);
            match sub.codec_name.as_str() {
                "MPV" => {
                    fmt.codec = VLC_CODEC_MPGV;
                    fmt.packetized = false;
                }
                "H263" | "H263-1998" | "H263-2000" => {
                    fmt.codec = VLC_CODEC_H263;
                }
                "H261" => {
                    fmt.codec = VLC_CODEC_H261;
                }
                "H264" => {
                    fmt.codec = VLC_CODEC_H264;
                    fmt.packetized = false;
                    fmt.extra =
                        parse_h264_config_str(sub.fmtp_sprop_parameter_sets.as_deref());
                }
                "H265" => {
                    fmt.codec = VLC_CODEC_HEVC;
                    fmt.packetized = false;
                    fmt.extra = parse_hevc_config_strs(
                        sub.fmtp_sprop_vps.as_deref(),
                        sub.fmtp_sprop_sps.as_deref(),
                        sub.fmtp_sprop_pps.as_deref(),
                    );
                }
                "JPEG" => fmt.codec = VLC_CODEC_MJPG,
                "MP4V-ES" => {
                    fmt.codec = VLC_CODEC_MP4V;
                    fmt.extra = parse_hex_config_str(sub.fmtp_config.as_deref());
                }
                "X-QT" | "X-QUICKTIME" | "X-QDM" | "X-SV3V-ES" | "X-SORENSONVIDEO" => {
                    format = TrackFormat::QuicktimeStream;
                }
                "MP2T" => {
                    format = TrackFormat::MultiplexedStream { muxer: "ts" };
                }
                "MP2P" | "MP1S" => {
                    format = TrackFormat::MultiplexedStream { muxer: "ps" };
                }
                "X-ASF-PF" => {
                    format = TrackFormat::AsfStream;
                }
                "DV" => {
                    format = TrackFormat::MultiplexedStream { muxer: "rawdv" };
                    discard_trunc = true;
                }
                "VP8" => fmt.codec = VLC_CODEC_VP8,
                "THEORA" => {
                    fmt.codec = VLC_CODEC_THEORA;
                    if let Some(extra) = parse_vorbis_config_str(sub.fmtp_config.as_deref()) {
                        fmt.extra = extra;
                    }
                }
                _ => {}
            }
        }
        "text" => {
            fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_UNKNOWN);
            if sub.codec_name == "T140" {
                fmt.codec = VLC_CODEC_ITU_T140;
            }
        }
        _ => return None,
    }

    fmt.language = extract_track_language(&sub.saved_sdp_lines, session_lang);
    Some((fmt, format, discard_trunc))
}

/// Parses QuickTime `sdAtom` metadata for `X-QT`/`X-QUICKTIME` RTP tracks (`StreamRead`).
pub fn parse_quicktime_sd_atom(sd_atom: &[u8], fmt: &mut EsFormat) -> VlcResult<()> {
    if fmt.category == EsCategory::Video {
        if sd_atom.len() < 48 {
            return Err(VlcError::InvalidArg("QT video sdAtom too short".to_string()));
        }
        let body = &sd_atom[4..];
        fmt.codec = VlcFourcc::from_bytes([body[0], body[1], body[2], body[3]]);
        fmt.video_width = ((body[28] as u32) << 8) | (body[29] as u32);
        fmt.video_height = ((body[30] as u32) << 8) | (body[31] as u32);

        if fmt.codec == VLC_CODEC_AVC1 {
            let mut pos = 86usize;
            while pos + 8 < sd_atom.len() {
                let atom_len = u32::from_be_bytes([
                    sd_atom[pos],
                    sd_atom[pos + 1],
                    sd_atom[pos + 2],
                    sd_atom[pos + 3],
                ]) as usize;
                if atom_len == 0 || atom_len > sd_atom.len() - pos {
                    break;
                }
                if &sd_atom[pos + 4..pos + 8] == b"avcC" && atom_len > 8 {
                    fmt.extra = sd_atom[pos + 8..pos + atom_len].to_vec();
                    break;
                }
                pos += atom_len;
            }
        } else if sd_atom.len() >= 16 {
            fmt.extra = body[12..sd_atom.len() - 4].to_vec();
        }
    } else {
        if sd_atom.len() < 28 {
            return Err(VlcError::InvalidArg("QT audio sdAtom too short".to_string()));
        }
        let body = &sd_atom[4..];
        fmt.codec = VlcFourcc::from_bytes([body[0], body[1], body[2], body[3]]);
        fmt.audio_bits_per_sample = ((body[22] as u32) << 8) | (body[23] as u32);
    }
    Ok(())
}

/// RTP packet input for `Live555Demuxer::stream_read`.
#[derive(Debug, Clone)]
pub struct RtpPacketInput<'a> {
    pub data: &'a [u8],
    pub truncated_bytes: usize,
    pub pts_sec: i64,
    pub pts_usec: i64,
    pub marker_bit: bool,
    pub rtcp_synchronized: bool,
    pub npt: f64,
    pub amr_frame_header: Option<u8>,
    pub h261_special_header: Option<u32>,
}

/// Track state for each RTSP subsession (`live_track_t`).
#[derive(Debug, Clone)]
pub struct LiveTrack {
    pub subsession: MediaSubsessionDesc,
    pub fmt: EsFormat,
    pub es_id: Option<usize>,
    pub format: TrackFormat,
    pub asf_packet_buf: Vec<u8>,
    pub discard_trunc: bool,
    pub buffer_capacity: usize,
    pub rtcp_sync: bool,
    pub flushing_discontinuity: bool,
    pub next_block_flags: u32,
    pub waiting: bool,
    pub prev_pts: VlcTick,
    pub pcr: VlcTick,
    pub npt: f64,
    pub dtsgen: DtsGen,
    pub state: TrackState,
    pub es_enabled: bool,
}

impl LiveTrack {
    pub fn new(
        subsession: MediaSubsessionDesc,
        fmt: EsFormat,
        format: TrackFormat,
        discard_trunc: bool,
        buffer_capacity: usize,
    ) -> Self {
        Self {
            subsession,
            fmt,
            es_id: None,
            format,
            asf_packet_buf: Vec::new(),
            discard_trunc,
            buffer_capacity,
            rtcp_sync: false,
            flushing_discontinuity: false,
            next_block_flags: 0,
            waiting: false,
            prev_pts: VLC_TICK_INVALID,
            pcr: VLC_TICK_INVALID,
            npt: 0.0,
            dtsgen: DtsGen::new(),
            state: TrackState::Selected,
            es_enabled: true,
        }
    }
}

/// Actions emitted by `Live555Demuxer` for the host transport/ES sink to observe.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxEvent {
    EsAdded { track_idx: usize, fmt: EsFormat },
    EsSelected { track_idx: usize, selected: bool },
    EsFrame { track_idx: usize, frame: VlcFrame },
    MuxedFrame { track_idx: usize, muxer: &'static str, frame: VlcFrame },
    AsfFrame { frame: VlcFrame },
    SetPcr(VlcTick),
    ResetPcr,
    RtspTeardownSubsession(usize),
    RolloverTcpRequested,
}

/// Result of a `demux_step` iteration (`VLC_DEMUXER_SUCCESS` vs `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Demuxer control queries matching `Control()` in `live555.cpp`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControl {
    GetTime,
    GetLength,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
    CanPause,
    CanSeek,
    CanControlPace,
    CanControlRate,
    SetRate(f32),
    SetPauseState(bool),
    GetTitleInfo,
    SetTitle(i32),
    SetSeekpoint(i32),
    GetPtsDelay,
}

/// Demuxer control query response values.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Tick(VlcTick),
    Position(f64),
    Bool(bool),
    Rate(f32),
}

/// Pure-Rust RTSP/RTP/SDP demuxer state machine (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct Live555Demuxer {
    pub config: Live555Config,
    pub url: RtspUrl,
    pub password_less_url: String,
    pub sdp: Option<String>,
    pub capabilities: u32,
    pub tracks: Vec<LiveTrack>,
    pub asf_min_packet_size: usize,
    pub has_asf_demuxer: bool,
    pub is_real_codec: bool,
    pub pcr: VlcTick,
    pub rtcp_sync: bool,
    pub npt: f64,
    pub npt_length: f64,
    pub npt_start: f64,
    pub scale: f32,
    pub session_timeout_sec: i64,
    pub force_mcast: bool,
    pub multicast: bool,
    pub no_data: bool,
    pub no_data_ti: i32,
    pub get_param_supported: bool,
    pub paused: bool,
    pub error: bool,
    pub live555_ret: i32,
    pub seek_request: f32,
    pub rtsp_connected: bool,
    pub user_agent: String,
    pub events: VecDeque<DemuxEvent>,
    next_es_id: usize,
}

impl Live555Demuxer {
    /// Creates a new `Live555Demuxer` instance (`Open()`).
    pub fn open(raw_url: &str, location: &str, mut config: Live555Config) -> VlcResult<Self> {
        if should_bail_for_satip(location, config.satip_host.as_deref()) {
            return Err(VlcError::Generic("SAT>IP stream handled elsewhere".to_string()));
        }

        let mut capabilities = CAPS_DEFAULT;
        if config.rtsp_kasenna || config.rtsp_wmserver {
            capabilities &= !CAP_RATE_CONTROL;
        }
        if config.rtsp_frame_buffer_size == 0 {
            config.rtsp_frame_buffer_size = DEFAULT_FRAME_BUFFER_SIZE;
        }

        let url = RtspUrl::parse(raw_url)?;
        let password_less_url = url.password_less_url();
        let user_agent = if config.rtsp_kasenna {
            KASENNA_USER_AGENT.to_string()
        } else {
            "LibVLC".to_string()
        };

        Ok(Self {
            force_mcast: config.rtsp_mcast,
            config,
            url,
            password_less_url,
            sdp: None,
            capabilities,
            tracks: Vec::new(),
            asf_min_packet_size: 0,
            has_asf_demuxer: false,
            is_real_codec: false,
            pcr: VLC_TICK_INVALID,
            rtcp_sync: false,
            npt: 0.0,
            npt_length: 0.0,
            npt_start: 0.0,
            scale: 1.0,
            session_timeout_sec: DEFAULT_RTSP_TIMEOUT_SEC,
            multicast: false,
            no_data: true,
            no_data_ti: 0,
            get_param_supported: false,
            paused: false,
            error: false,
            live555_ret: 0,
            seek_request: -1.0,
            rtsp_connected: false,
            user_agent,
            events: VecDeque::new(),
            next_es_id: 1,
        })
    }

    /// Handles RTSP `OPTIONS` response (`continueAfterOPTIONS`).
    pub fn on_options_response(&mut self, result_code: i32, options_str: Option<&str>) {
        self.get_param_supported = result_code == 0
            && options_str
                .map(|s| s.contains("GET_PARAMETER"))
                .unwrap_or(false);
    }

    /// Handles RTSP `DESCRIBE` response (`continueAfterDESCRIBE`).
    pub fn on_describe_response(
        &mut self,
        result_code: i32,
        sdp_description: Option<&str>,
        server_string: Option<&str>,
    ) {
        self.live555_ret = result_code;
        if result_code == 0 {
            if let Some(sdp) = sdp_description {
                self.sdp = Some(sdp.to_string());
                self.error = false;
                self.rtsp_connected = true;
            } else {
                self.error = true;
            }
        } else {
            self.error = true;
        }

        if let Some(srv) = server_string {
            if srv.starts_with("Kasenna") || srv.starts_with("WMServer") {
                self.capabilities &= !CAP_RATE_CONTROL;
            }
            if srv.starts_with("VLC/") {
                self.capabilities |= CAP_SUBSESSION_TEARDOWN | CAP_SUBSESSION_PAUSE;
            }
        }
    }

    /// Determines connection failure recovery action (`Connect()`).
    pub fn classify_connect_error(&mut self, result_code: i32) -> &'static str {
        self.live555_ret = result_code;
        if result_code == 401 {
            "retry_auth"
        } else if result_code > 0 && result_code != 404 && !self.config.rtsp_http {
            self.config.rtsp_http = true;
            "retry_http_tunnel"
        } else if result_code == 403 {
            "access_denied"
        } else if result_code == 0 {
            "timeout"
        } else {
            "error"
        }
    }

    /// Sets up media tracks from the stored SDP (`SessionsSetup()`).
    pub fn setup_sessions(&mut self) -> VlcResult<()> {
        let sdp_str = self
            .sdp
            .clone()
            .ok_or_else(|| VlcError::Generic("missing SDP description".to_string()))?;
        let parsed = ParsedSdpSession::parse(&sdp_str)?;
        self.tracks.clear();
        self.is_real_codec = false;
        self.multicast = false;
        self.has_asf_demuxer = false;

        let mut client_port = self.config.rtp_client_port;

        for mut sub in parsed.subsessions {
            if find_ascii_case_insensitive(&sub.codec_name, "REAL").is_some() {
                self.is_real_codec = true;
                continue;
            }
            if self.rtsp_connected && client_port != -1 && client_port >= 0 {
                sub.client_port = Some(client_port as u16);
                client_port += 2;
            }

            let Some((fmt, format, discard_trunc)) =
                configure_track_from_subsession(&sub, parsed.session_language.as_deref())
            else {
                continue;
            };

            if !self.multicast && is_multicast_address(&sub.connection_endpoint) {
                self.multicast = true;
            }

            if format == TrackFormat::AsfStream {
                self.has_asf_demuxer = true;
            }

            let buf_cap = if sub.medium_name == "video" {
                self.config.rtsp_frame_buffer_size
            } else {
                DEFAULT_FRAME_BUFFER_SIZE
            };

            let mut tk = LiveTrack::new(sub, fmt.clone(), format, discard_trunc, buf_cap);
            let track_idx = self.tracks.len();
            if format == TrackFormat::SingleStream {
                let id = self.next_es_id;
                self.next_es_id += 1;
                tk.es_id = Some(id);
                self.events.push_back(DemuxEvent::EsAdded { track_idx, fmt });
            }
            self.tracks.push(tk);
        }

        if self.is_real_codec || self.tracks.is_empty() {
            return Err(VlcError::Generic("no playable RTSP tracks".to_string()));
        }

        if self.has_asf_demuxer {
            if let Ok(hdr) = parse_asf_sdp_header(&sdp_str) {
                self.asf_min_packet_size = parse_asf_min_packet_size(&hdr).unwrap_or(0);
                let frame = VlcFrame::new(hdr);
                self.events.push_back(DemuxEvent::AsfFrame { frame });
            } else {
                return Err(VlcError::Generic("cannot find usable ASF header".to_string()));
            }
        }

        self.npt_start = parsed.play_start_time;
        self.npt_length = parsed.play_end_time;
        self.no_data = true;
        self.no_data_ti = 0;
        self.rtcp_sync = false;
        self.pcr = VLC_TICK_INVALID;

        Ok(())
    }

    /// Starts RTSP playback and sets the keepalive timer interval (`Play()`).
    pub fn play(&mut self, server_timeout_sec: i64, start: Option<f64>, end: Option<f64>) {
        self.session_timeout_sec = if server_timeout_sec <= 2 {
            DEFAULT_RTSP_TIMEOUT_SEC
        } else {
            server_timeout_sec
        };
        self.pcr = VLC_TICK_INVALID;
        if let Some(s) = start {
            self.npt_start = s;
        }
        if let Some(e) = end {
            if e > 0.0 {
                self.npt_length = e;
            }
        }
    }

    /// Returns true if another track shares the same RTSP `session_id` (`HasSharedSession`).
    pub fn has_shared_session(&self, track_idx: usize) -> bool {
        let Some(target) = self.tracks.get(track_idx) else {
            return false;
        };
        let Some(target_sid) = target.subsession.session_id.as_deref() else {
            return false;
        };
        self.tracks
            .iter()
            .enumerate()
            .any(|(i, tk)| i != track_idx && tk.subsession.session_id.as_deref() == Some(target_sid))
    }

    /// Parses RTP-encapsulated ASF packets (`StreamParseAsf`).
    pub fn parse_asf_packets(
        &mut self,
        track_idx: usize,
        marker: bool,
        mut data: &[u8],
    ) -> Vec<VlcFrame> {
        let packet_size = self.asf_min_packet_size;
        if packet_size == 0 {
            return Vec::new();
        }
        let Some(tk) = self.tracks.get_mut(track_idx) else {
            return Vec::new();
        };

        let mut out = Vec::new();
        while data.len() >= 4 {
            let flags = data[0];
            let length_offset =
                ((data[1] as usize) << 16) | ((data[2] as usize) << 8) | (data[3] as usize);
            let b_length = (flags & 0x40) != 0;
            let b_relative_ts = (flags & 0x20) != 0;
            let b_duration = (flags & 0x10) != 0;
            let b_location_id = (flags & 0x08) != 0;

            let mut header_size = 4usize;
            if b_relative_ts {
                header_size += 4;
            }
            if b_duration {
                header_size += 4;
            }
            if b_location_id {
                header_size += 4;
            }
            if header_size > data.len() {
                break;
            }

            let payload_len = if b_length {
                length_offset.min(data.len() - header_size)
            } else {
                data.len() - header_size
            };

            let offset = if b_length { 0 } else { length_offset };
            if offset == tk.asf_packet_buf.len() && offset + payload_len <= packet_size {
                tk.asf_packet_buf
                    .extend_from_slice(&data[header_size..header_size + payload_len]);
                if marker {
                    tk.asf_packet_buf.resize(packet_size, 0);
                    out.push(VlcFrame::new(std::mem::take(&mut tk.asf_packet_buf)));
                }
            } else {
                tk.asf_packet_buf.clear();
            }

            data = &data[header_size + payload_len..];
        }
        out
    }

    /// Processes a received RTP frame for `track_idx` (`StreamRead`).
    pub fn stream_read(&mut self, track_idx: usize, pkt: RtpPacketInput<'_>) -> VlcResult<()> {
        if track_idx >= self.tracks.len() {
            return Err(VlcError::InvalidArg("invalid track index".to_string()));
        }

        let raw_pts = vlc_tick_from_sec(pkt.pts_sec).saturating_add(pkt.pts_usec);
        let pts = raw_pts & 0x00ff_ffff_ffff_ffff;

        if self.tracks[track_idx].format == TrackFormat::QuicktimeStream
            && self.tracks[track_idx].es_id.is_none()
        {
            parse_quicktime_sd_atom(pkt.data, &mut self.tracks[track_idx].fmt)?;
            let id = self.next_es_id;
            self.next_es_id += 1;
            self.tracks[track_idx].es_id = Some(id);
            let fmt = self.tracks[track_idx].fmt.clone();
            self.events.push_back(DemuxEvent::EsAdded { track_idx, fmt });
            self.tracks[track_idx].waiting = false;
            return Ok(());
        }

        if pkt.truncated_bytes > 0 {
            let cap = self.tracks[track_idx].buffer_capacity;
            if cap < MAX_FRAME_BUFFER_SIZE {
                self.tracks[track_idx].buffer_capacity = cap.saturating_mul(2);
            }
            if self.tracks[track_idx].discard_trunc {
                self.tracks[track_idx].waiting = false;
                return Ok(());
            }
        }

        self.tracks[track_idx].npt = pkt.npt;
        let format = self.tracks[track_idx].format;
        let codec = self.tracks[track_idx].fmt.codec;

        let mut frames: Vec<VlcFrame> = Vec::new();
        if format == TrackFormat::AsfStream {
            frames = self.parse_asf_packets(track_idx, pkt.marker_bit, pkt.data);
        } else if codec == VLC_CODEC_AMR_NB || codec == VLC_CODEC_AMR_WB {
            let mut buf = Vec::with_capacity(pkt.data.len() + 1);
            buf.push(pkt.amr_frame_header.unwrap_or(0));
            buf.extend_from_slice(pkt.data);
            frames.push(VlcFrame::new(buf));
        } else if codec == VLC_CODEC_H261 {
            let mut buf = Vec::with_capacity(pkt.data.len() + 4);
            buf.extend_from_slice(&pkt.h261_special_header.unwrap_or(0).to_ne_bytes());
            buf.extend_from_slice(pkt.data);
            frames.push(VlcFrame::new(buf));
        } else if codec == VLC_CODEC_H264 || codec == VLC_CODEC_HEVC {
            let mut buf = Vec::with_capacity(pkt.data.len() + 4);
            buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            buf.extend_from_slice(pkt.data);
            let mut frame = VlcFrame::new(buf);
            if pkt.marker_bit {
                frame.flags |= BLOCK_FLAG_AU_END;
            }
            frames.push(frame);
        } else {
            frames.push(VlcFrame::new(pkt.data.to_vec()));
        }

        {
            let tk = &mut self.tracks[track_idx];
            if !tk.rtcp_sync && pkt.rtcp_synchronized {
                self.rtcp_sync = true;
                tk.rtcp_sync = true;
                if tk.pcr != VLC_TICK_INVALID {
                    tk.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                    let max_diff = vlc_tick_from_sec(if tk.fmt.category == EsCategory::Spu {
                        60
                    } else {
                        1
                    });
                    tk.flushing_discontinuity = (pts - tk.pcr).abs() > max_diff;
                    tk.pcr = pts;
                    tk.dtsgen.count = 0;
                }
            }

            if tk.npt > 0.0 && (tk.npt < self.npt_length || self.npt_length <= 0.0) {
                self.npt = tk.npt;
            }
        }

        for mut frame in frames {
            match format {
                TrackFormat::AsfStream => {
                    self.events.push_back(DemuxEvent::AsfFrame { frame });
                }
                TrackFormat::MultiplexedStream { muxer } => {
                    self.events
                        .push_back(DemuxEvent::MuxedFrame { track_idx, muxer, frame });
                }
                _ => {
                    let tk = &mut self.tracks[track_idx];
                    if pts != tk.prev_pts {
                        frame.pts = VLC_TICK_0 + pts;
                        tk.prev_pts = pts;
                        tk.dtsgen.add_next_pts(pts);
                    }

                    if codec == VLC_CODEC_MPGV || codec == VLC_CODEC_H264 || codec == VLC_CODEC_HEVC
                    {
                        frame.dts = tk.dtsgen.get_dts();
                    } else {
                        frame.dts = VLC_TICK_0 + pts;
                    }

                    if pkt.truncated_bytes > 0 {
                        frame.flags |= BLOCK_FLAG_CORRUPTED;
                    }
                    if tk.next_block_flags != 0 {
                        frame.flags |= tk.next_block_flags;
                        tk.next_block_flags = 0;
                    }

                    let frame_pcr = if frame.dts > VLC_TICK_INVALID {
                        frame.dts
                    } else {
                        frame.pts
                    };
                    if frame_pcr > VLC_TICK_INVALID && tk.pcr < frame_pcr {
                        tk.pcr = frame_pcr;
                    }
                    self.events.push_back(DemuxEvent::EsFrame { track_idx, frame });
                }
            }
        }

        self.tracks[track_idx].waiting = false;
        self.no_data = false;
        self.no_data_ti = 0;
        Ok(())
    }

    /// Handles an RTCP BYE / stream closure callback (`StreamClose`).
    pub fn stream_close(&mut self, track_idx: usize) {
        if let Some(tk) = self.tracks.get_mut(track_idx) {
            tk.state = TrackState::Ignored;
            tk.es_enabled = false;
            if tk.es_id.is_some() {
                self.events.push_back(DemuxEvent::EsSelected {
                    track_idx,
                    selected: false,
                });
            }
        }
        let active = self
            .tracks
            .iter()
            .filter(|tk| tk.state == TrackState::Selected)
            .count();
        if active == 0 {
            self.error = true;
        }
    }

    /// Records a data wait timeout interrupt (`TaskInterruptData`).
    pub fn task_interrupt_data(&mut self) {
        self.no_data_ti += 1;
    }

    /// Runs one demux iteration (`Demux()`): checks track states, updates PCR, and checks timeouts.
    pub fn demux_step(&mut self) -> DemuxStatus {
        let mut send_pcr = true;

        for idx in 0..self.tracks.len() {
            let has_es = self.tracks[idx].es_id.is_some();
            let enabled = self.tracks[idx].es_enabled;
            let state = self.tracks[idx].state;
            if has_es {
                if !enabled && state == TrackState::Selected && self.rtsp_connected {
                    if (self.capabilities & CAP_SUBSESSION_TEARDOWN) != 0
                        || !self.has_shared_session(idx)
                    {
                        self.tracks[idx].state = TrackState::Teardown;
                        self.events.push_back(DemuxEvent::RtspTeardownSubsession(idx));
                    } else {
                        self.tracks[idx].state = TrackState::Ignored;
                    }
                } else if enabled && state != TrackState::Selected {
                    self.tracks[idx].state = TrackState::Selected;
                }
            }
            if matches!(
                self.tracks[idx].format,
                TrackFormat::AsfStream | TrackFormat::MultiplexedStream { .. }
            ) {
                send_pcr = false;
            }
        }

        if send_pcr {
            let mut min_pcr = VLC_TICK_INVALID;
            let mut need_flush = false;

            for tk in &self.tracks {
                if tk.state != TrackState::Selected || (self.rtcp_sync && !tk.rtcp_sync) {
                    continue;
                }
                need_flush |= tk.flushing_discontinuity;
                if min_pcr == VLC_TICK_INVALID
                    || (tk.pcr != VLC_TICK_INVALID && min_pcr > tk.pcr)
                {
                    min_pcr = tk.pcr;
                }
            }

            if self.pcr != VLC_TICK_INVALID && need_flush {
                self.events.push_back(DemuxEvent::ResetPcr);
                self.pcr = min_pcr;
                self.npt = 0.0;

                for tk in &mut self.tracks {
                    tk.prev_pts = VLC_TICK_INVALID;
                    tk.pcr = VLC_TICK_INVALID;
                    tk.npt = 0.0;
                    tk.flushing_discontinuity = false;
                    tk.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                }

                if self.pcr != VLC_TICK_INVALID {
                    let pcr_out = VLC_TICK_0 + (self.pcr - PCR_OFF).max(0);
                    self.events.push_back(DemuxEvent::SetPcr(pcr_out));
                }
            } else if self.pcr == VLC_TICK_INVALID || min_pcr > self.pcr + PCR_OBS {
                if min_pcr != VLC_TICK_INVALID {
                    self.pcr = (min_pcr - PCR_OFF).max(0);
                    self.events
                        .push_back(DemuxEvent::SetPcr(VLC_TICK_0 + self.pcr));
                }
            }
        }

        if !self.multicast && !self.paused && self.no_data && self.no_data_ti > UNICAST_NO_DATA_LIMIT
        {
            let rtsp_tcp = self.config.rtsp_tcp || self.config.rtsp_http;
            if !rtsp_tcp && self.rtsp_connected {
                self.config.rtsp_tcp = true;
                self.events.push_back(DemuxEvent::RolloverTcpRequested);
                return DemuxStatus::Success;
            }
            return DemuxStatus::Eof;
        } else if !self.multicast && !self.paused && self.no_data_ti > UNICAST_NO_DATA_LIMIT {
            return DemuxStatus::Eof;
        }

        if self.error {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Selects keepalive method (`GET_PARAMETER` vs `OPTIONS`) for `TimeoutPrevention()`.
    pub fn keepalive_uses_get_parameter(&self) -> Option<bool> {
        if self.config.rtsp_tcp || !self.rtsp_connected {
            return None;
        }
        Some(self.get_param_supported || self.config.rtsp_wmserver)
    }

    /// Handles demuxer control requests (`Control()`).
    pub fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControl::GetTime => {
                if self.npt > 0.0 {
                    Ok(DemuxControlReply::Tick(
                        (self.npt * CLOCK_FREQ as f64) as VlcTick,
                    ))
                } else {
                    Err(VlcError::Generic("time unavailable".to_string()))
                }
            }
            DemuxControl::GetLength => {
                if self.npt_length > 0.0 {
                    let max_secs = (i64::MAX / CLOCK_FREQ) as f64;
                    let len = if self.npt_length >= max_secs {
                        i64::MAX
                    } else {
                        (self.npt_length * CLOCK_FREQ as f64) as VlcTick
                    };
                    Ok(DemuxControlReply::Tick(len))
                } else {
                    Err(VlcError::Generic("length unavailable".to_string()))
                }
            }
            DemuxControl::GetPosition => {
                if self.npt_length > 0.0 && self.npt > 0.0 {
                    Ok(DemuxControlReply::Position(self.npt / self.npt_length))
                } else {
                    Err(VlcError::Generic("position unavailable".to_string()))
                }
            }
            DemuxControl::SetPosition(pos) => {
                if !self.rtsp_connected || self.npt_length <= 0.0 {
                    return Err(VlcError::Generic("cannot seek".to_string()));
                }
                let time = (pos * self.npt_length) as f32;
                self.apply_seek(time)?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::SetTime(tick) => {
                if !self.rtsp_connected || self.npt_length <= 0.0 || self.npt <= 0.0 {
                    return Err(VlcError::Generic("cannot seek by time".to_string()));
                }
                let time = (tick as f64 / CLOCK_FREQ as f64) as f32;
                self.apply_seek(time)?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::CanPause | DemuxControl::CanSeek => {
                Ok(DemuxControlReply::Bool(
                    self.rtsp_connected && self.npt_length > 0.0,
                ))
            }
            DemuxControl::CanControlPace => Ok(DemuxControlReply::Bool(false)),
            DemuxControl::CanControlRate => Ok(DemuxControlReply::Bool(
                self.rtsp_connected
                    && self.npt_length > 0.0
                    && (self.capabilities & CAP_RATE_CONTROL) != 0,
            )),
            DemuxControl::SetRate(new_scale) => {
                if !self.rtsp_connected
                    || self.npt_length <= 0.0
                    || (self.capabilities & CAP_RATE_CONTROL) == 0
                {
                    return Err(VlcError::Generic("rate control unsupported".to_string()));
                }
                if (new_scale - self.scale).abs() < f32::EPSILON {
                    return Err(VlcError::Generic("no scale change".to_string()));
                }
                self.scale = new_scale;
                self.npt_start = 0.0;
                self.pcr = VLC_TICK_INVALID;
                self.npt = 0.0;
                Ok(DemuxControlReply::Rate(self.scale))
            }
            DemuxControl::SetPauseState(pause) => {
                if !self.rtsp_connected {
                    return Err(VlcError::Generic("not connected".to_string()));
                }
                if pause == self.paused {
                    return Ok(DemuxControlReply::Ack);
                }
                self.paused = pause;
                if !pause {
                    if self.seek_request >= 0.0 {
                        self.npt_start = self.seek_request as f64;
                        self.npt = self.npt_start;
                    }
                    for tk in &mut self.tracks {
                        tk.rtcp_sync = false;
                        tk.flushing_discontinuity = false;
                        tk.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                        tk.prev_pts = VLC_TICK_INVALID;
                        tk.pcr = VLC_TICK_INVALID;
                    }
                    self.pcr = VLC_TICK_INVALID;
                    self.events.push_back(DemuxEvent::ResetPcr);
                }
                self.seek_request = -1.0;
                self.no_data_ti = 0;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::GetTitleInfo
            | DemuxControl::SetTitle(_)
            | DemuxControl::SetSeekpoint(_) => Err(VlcError::Unsupported(
                "titles/seekpoints not supported".to_string(),
            )),
            DemuxControl::GetPtsDelay => Ok(DemuxControlReply::Tick(vlc_tick_from_ms(
                self.config.network_caching_ms,
            ))),
        }
    }

    fn apply_seek(&mut self, time_sec: f32) -> VlcResult<()> {
        if self.paused {
            self.seek_request = time_sec;
            return Ok(());
        }
        self.pcr = VLC_TICK_INVALID;
        for tk in &mut self.tracks {
            tk.rtcp_sync = false;
            tk.prev_pts = VLC_TICK_INVALID;
            tk.pcr = VLC_TICK_INVALID;
            tk.dtsgen.resync();
        }
        self.npt_start = time_sec as f64;
        self.npt = self.npt_start;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parsing_and_password_stripping() {
        let parsed = RtspUrl::parse("rtsp://alice:secret@cam.example.com/live/ch1?tcp").unwrap();
        assert_eq!(parsed.password_less_url(), "rtsp://cam.example.com:554/live/ch1?tcp");

        assert!(should_bail_for_satip("sat.ip/stream", None));
        assert!(should_bail_for_satip("10.0.0.2/stream", Some("10.0.0.2")));
        assert!(!should_bail_for_satip("10.0.0.2/stream", None));
        assert!(looks_like_sdp(b"v=0\r\no="));
        assert!(!looks_like_sdp(b"NOT_SDP"));
    }

    #[test]
    fn config_parsers_h264_opus_vorbis() {
        // H.264 two NALs ("AAAA", "AQID") -> Annex-B start codes + decoded bytes
        let h264 = parse_h264_config_str(Some("AAAA,AQID"));
        assert_eq!(
            h264,
            vec![0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 1, 2, 3]
        );

        let (opus_hdr, ch, rate) =
            parse_opus_config_str(Some("maxcodedaudiobandwidth=16000; stereo=1"));
        assert_eq!(&opus_hdr[..8], b"OpusHead");
        assert_eq!(ch, 1);
        assert_eq!(rate, 16_000);
        assert_eq!(opus_hdr.len(), 19);

        // RFC 5215 Vorbis header: 9-byte prefix where byte[3] == 1 followed by [0x42, 0x43]
        let vorbis = parse_vorbis_config_str(Some("AAAAAQAAAAAAQkM=")).unwrap();
        assert_eq!(vorbis, vec![0x42, 0x43]);
    }

    #[test]
    fn dtsgen_monotonic_with_b_frame_reordering() {
        let mut dtsgen = DtsGen::new();
        // Simulated decode order with B-frames: P0, P3, B1, B2, P6, B4, B5
        let pts_seq = [100_000, 220_000, 140_000, 180_000, 340_000, 260_000, 300_000];
        let mut dts_out = Vec::new();
        for &pts in &pts_seq {
            dtsgen.add_next_pts(VLC_TICK_0 + pts);
            dts_out.push(dtsgen.get_dts());
        }
        assert!(dtsgen.reorder_depth >= 1);
        for w in dts_out.windows(2) {
            assert!(w[0] <= w[1], "DTS must be monotonic: {:?}", dts_out);
        }
    }

    #[test]
    fn sdp_session_setup_and_demux_control_flow() {
        let sdp = "\
v=0\r\n\
o=- 1 1 IN IP4 127.0.0.1\r\n\
s=Test\r\n\
c=IN IP4 192.168.1.50\r\n\
a=lang:eng\r\n\
a=range:npt=0-120.0\r\n\
m=video 0 RTP/AVP 96\r\n\
a=rtpmap:96 H264/90000\r\n\
a=fmtp:96 packetization-mode=1;sprop-parameter-sets=AAAA,AQID\r\n\
m=audio 0 RTP/AVP 97\r\n\
a=rtpmap:97 OPUS/48000/2\r\n";

        let mut demux = Live555Demuxer::open(
            "rtsp://user:pass@192.168.1.50/stream",
            "192.168.1.50/stream",
            Live555Config::default(),
        )
        .unwrap();
        demux.on_options_response(0, Some("OPTIONS, DESCRIBE, SETUP, PLAY, GET_PARAMETER"));
        demux.on_describe_response(0, Some(sdp), Some("VLC/4.0"));
        assert!(demux.get_param_supported);
        assert_ne!(demux.capabilities & CAP_SUBSESSION_TEARDOWN, 0);

        demux.setup_sessions().unwrap();
        assert_eq!(demux.tracks.len(), 2);
        assert_eq!(demux.tracks[0].fmt.codec, VLC_CODEC_H264);
        assert_eq!(demux.tracks[0].fmt.language.as_deref(), Some("eng"));
        assert_eq!(demux.tracks[1].fmt.codec, VLC_CODEC_OPUS);

        demux.play(30, None, None);
        demux.stream_read(
            0,
            RtpPacketInput {
                data: &[0x65, 0x88, 0x84],
                truncated_bytes: 0,
                pts_sec: 1,
                pts_usec: 0,
                marker_bit: true,
                rtcp_synchronized: true,
                npt: 1.5,
                amr_frame_header: None,
                h261_special_header: None,
            },
        )
        .unwrap();

        assert_eq!(demux.demux_step(), DemuxStatus::Success);
        assert_eq!(
            demux.control(DemuxControl::CanSeek).unwrap(),
            DemuxControlReply::Bool(true)
        );
        assert_eq!(
            demux.control(DemuxControl::SetPauseState(true)).unwrap(),
            DemuxControlReply::Ack
        );
        demux.control(DemuxControl::SetPosition(0.5)).unwrap();
        assert!((demux.seek_request - 60.0).abs() < 0.01);
        demux.control(DemuxControl::SetPauseState(false)).unwrap();
        assert!((demux.npt - 60.0).abs() < 0.01);
    }

    #[test]
    fn tcp_rollover_after_unicast_data_timeouts() {
        let sdp = "v=0\r\nc=IN IP4 192.168.1.10\r\nm=video 0 RTP/AVP 33\r\n";
        let mut demux = Live555Demuxer::open(
            "rtsp://192.168.1.10/ts",
            "192.168.1.10/ts",
            Live555Config::default(),
        )
        .unwrap();
        demux.on_describe_response(0, Some(sdp), None);
        demux.setup_sessions().unwrap();
        demux.events.clear();

        for _ in 0..=UNICAST_NO_DATA_LIMIT {
            demux.task_interrupt_data();
        }
        assert_eq!(demux.demux_step(), DemuxStatus::Success);
        assert!(demux.config.rtsp_tcp);
        assert!(demux
            .events
            .iter()
            .any(|ev| matches!(ev, DemuxEvent::RolloverTcpRequested)));
    }
}
