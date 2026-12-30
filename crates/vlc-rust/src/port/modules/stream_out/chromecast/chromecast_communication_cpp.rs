//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromecast/chromecast_communication.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/chromecast/chromecast_communication.cpp` (and companion
//!   declarations in `chromecast.h` / `cast_channel.proto`)
//! - Copyright (C) 2014-2017 VideoLAN
//! - Authors: Adrien Maglo, Jean-Baptiste Kempf, Steve Lhomme, Hugo Beauzée-Luyssen
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Handles Chromecast CASTV2 protocol framing, protobuf serialization (`CastMessage` and
//! `DeviceAuthMessage`), request ID allocation, JSON control/media payload construction,
//! metadata escaping, and partial-packet timeout reception over a transport stream.

use crate::prelude::*;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// 4-byte big-endian length prefix preceding every serialized `CastMessage`.
pub const PACKET_HEADER_LEN: usize = 4;

/// Maximum expected Cast packet size (`10 KiB` in `chromecast.h`).
pub const PACKET_MAX_LEN: usize = 10 * 1024;

/// Default Chromecast TLS control port (`CHROMECAST_CONTROL_PORT`).
pub const CHROMECAST_CONTROL_PORT: u16 = 8009;

/// Default HTTP streaming port (`HTTP_PORT`).
pub const HTTP_PORT: u16 = 8010;

/// Default Media Receiver application ID (`APP_ID`).
pub const APP_ID: &str = "CC1AD845";

/// Default receiver endpoint ID (`DEFAULT_CHOMECAST_RECEIVER` in upstream).
pub const DEFAULT_CHROMECAST_RECEIVER: &str = "receiver-0";

/// Default sender endpoint ID emitted by VLC (`"sender-vlc"`).
pub const SENDER_ID: &str = "sender-vlc";

/// Cast v2 namespaces used by `ChromecastCommunication`.
pub const NAMESPACE_MEDIA: &str = "urn:x-cast:com.google.cast.media";
pub const NAMESPACE_DEVICEAUTH: &str = "urn:x-cast:com.google.cast.tp.deviceauth";
pub const NAMESPACE_CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
pub const NAMESPACE_HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
pub const NAMESPACE_RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";

/// Sentinel returned by `msg_*` methods on error (`ChromecastCommunication::kInvalidId`).
pub const INVALID_REQUEST_ID: u32 = 0;

/// Indefinite / live input duration sentinel (`INPUT_DURATION_INDEFINITE` in `vlc_input_item.h`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Cast v2 protocol version (`castchannel::CastMessage_ProtocolVersion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[allow(non_camel_case_types)]
#[repr(u32)]
pub enum CastProtocolVersion {
    #[default]
    CastV2_1_0 = 0,
}

impl CastProtocolVersion {
    pub fn from_u64(raw: u64) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::CastV2_1_0),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown CastMessage protocol version: {raw}"
            ))),
        }
    }
}

/// Cast v2 payload encoding (`castchannel::CastMessage_PayloadType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum CastPayloadType {
    #[default]
    String = 0,
    Binary = 1,
}

impl CastPayloadType {
    pub fn from_u64(raw: u64) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::String),
            1 => Ok(Self::Binary),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown CastMessage payload type: {raw}"
            ))),
        }
    }
}

/// `castchannel::AuthChallenge` (empty protobuf message).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AuthChallenge;

/// `castchannel::AuthResponse`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AuthResponse {
    pub signature: Vec<u8>,
    pub client_auth_certificate: Vec<u8>,
}

/// `castchannel::AuthError_ErrorType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AuthErrorType {
    #[default]
    InternalError = 0,
    NoTls = 1,
}

impl AuthErrorType {
    pub fn from_u64(raw: u64) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::InternalError),
            1 => Ok(Self::NoTls),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown AuthError error_type: {raw}"
            ))),
        }
    }
}

/// `castchannel::AuthError`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AuthError {
    pub error_type: AuthErrorType,
}

/// `castchannel::DeviceAuthMessage`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DeviceAuthMessage {
    pub challenge: Option<AuthChallenge>,
    pub response: Option<AuthResponse>,
    pub error: Option<AuthError>,
}

impl DeviceAuthMessage {
    /// Serializes this `DeviceAuthMessage` in proto2 wire format.
    pub fn encode_protobuf(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self.challenge.is_some() {
            // Field 1, length-delimited empty AuthChallenge.
            encode_bytes_field(&mut out, 1, &[]);
        }
        if let Some(resp) = &self.response {
            let mut inner = Vec::new();
            encode_bytes_field(&mut inner, 1, &resp.signature);
            encode_bytes_field(&mut inner, 2, &resp.client_auth_certificate);
            encode_bytes_field(&mut out, 2, &inner);
        }
        if let Some(err) = &self.error {
            let mut inner = Vec::new();
            encode_varint_field(&mut inner, 1, err.error_type as u64);
            encode_bytes_field(&mut out, 3, &inner);
        }
        out
    }

    /// Decodes a `DeviceAuthMessage` from proto2 wire bytes.
    pub fn decode_protobuf(data: &[u8]) -> VlcResult<Self> {
        let mut msg = Self::default();
        let mut pos = 0usize;
        while pos < data.len() {
            let tag = decode_varint(data, &mut pos)?;
            let field_num = tag >> 3;
            let wire_type = tag & 0x07;
            match (field_num, wire_type) {
                (1, 2) => {
                    let _challenge_bytes = decode_length_delimited(data, &mut pos)?;
                    msg.challenge = Some(AuthChallenge);
                }
                (2, 2) => {
                    let sub = decode_length_delimited(data, &mut pos)?;
                    msg.response = Some(decode_auth_response(sub)?);
                }
                (3, 2) => {
                    let sub = decode_length_delimited(data, &mut pos)?;
                    msg.error = Some(decode_auth_error(sub)?);
                }
                (_, wt) => skip_unknown_field(data, &mut pos, wt)?,
            }
        }
        Ok(msg)
    }
}

fn decode_auth_response(data: &[u8]) -> VlcResult<AuthResponse> {
    let mut sig = None;
    let mut cert = None;
    let mut pos = 0usize;
    while pos < data.len() {
        let tag = decode_varint(data, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match (field_num, wire_type) {
            (1, 2) => sig = Some(decode_length_delimited(data, &mut pos)?.to_vec()),
            (2, 2) => cert = Some(decode_length_delimited(data, &mut pos)?.to_vec()),
            (_, wt) => skip_unknown_field(data, &mut pos, wt)?,
        }
    }
    Ok(AuthResponse {
        signature: sig.ok_or_else(|| {
            VlcError::InvalidArg("AuthResponse missing required field signature".into())
        })?,
        client_auth_certificate: cert.ok_or_else(|| {
            VlcError::InvalidArg("AuthResponse missing required field client_auth_certificate".into())
        })?,
    })
}

fn decode_auth_error(data: &[u8]) -> VlcResult<AuthError> {
    let mut error_type = None;
    let mut pos = 0usize;
    while pos < data.len() {
        let tag = decode_varint(data, &mut pos)?;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match (field_num, wire_type) {
            (1, 0) => {
                let raw = decode_varint(data, &mut pos)?;
                error_type = Some(AuthErrorType::from_u64(raw)?);
            }
            (_, wt) => skip_unknown_field(data, &mut pos, wt)?,
        }
    }
    Ok(AuthError {
        error_type: error_type.ok_or_else(|| {
            VlcError::InvalidArg("AuthError missing required field error_type".into())
        })?,
    })
}

/// `castchannel::CastMessage` matching `cast_channel.proto`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CastMessage {
    pub protocol_version: CastProtocolVersion,
    pub source_id: String,
    pub destination_id: String,
    pub namespace: String,
    pub payload_type: CastPayloadType,
    pub payload_utf8: Option<String>,
    pub payload_binary: Option<Vec<u8>>,
}

impl Default for CastMessage {
    fn default() -> Self {
        Self {
            protocol_version: CastProtocolVersion::CastV2_1_0,
            source_id: SENDER_ID.to_string(),
            destination_id: DEFAULT_CHROMECAST_RECEIVER.to_string(),
            namespace: String::new(),
            payload_type: CastPayloadType::String,
            payload_utf8: None,
            payload_binary: None,
        }
    }
}

impl CastMessage {
    /// Serializes this `CastMessage` in proto2 wire format.
    pub fn encode_protobuf(&self) -> Vec<u8> {
        let mut out = Vec::new();
        encode_varint_field(&mut out, 1, self.protocol_version as u64);
        encode_bytes_field(&mut out, 2, self.source_id.as_bytes());
        encode_bytes_field(&mut out, 3, self.destination_id.as_bytes());
        encode_bytes_field(&mut out, 4, self.namespace.as_bytes());
        encode_varint_field(&mut out, 5, self.payload_type as u64);
        if let Some(utf8) = &self.payload_utf8 {
            encode_bytes_field(&mut out, 6, utf8.as_bytes());
        }
        if let Some(bin) = &self.payload_binary {
            encode_bytes_field(&mut out, 7, bin);
        }
        out
    }

    /// Encodes a framed Cast packet (`[4-byte big-endian length][protobuf bytes]`),
    /// matching `ChromecastCommunication::sendMessage`.
    pub fn frame_packet(&self) -> VlcResult<Vec<u8>> {
        let body = self.encode_protobuf();
        let len_u32 = u32::try_from(body.len()).map_err(|_| {
            VlcError::InvalidArg("CastMessage payload exceeds 32-bit length header".into())
        })?;
        let mut packet = Vec::with_capacity(PACKET_HEADER_LEN + body.len());
        packet.extend_from_slice(&len_u32.to_be_bytes());
        packet.extend_from_slice(&body);
        Ok(packet)
    }

    /// Decodes a `CastMessage` from raw proto2 wire bytes.
    pub fn decode_protobuf(data: &[u8]) -> VlcResult<Self> {
        let mut protocol_version = None;
        let mut source_id = None;
        let mut destination_id = None;
        let mut namespace = None;
        let mut payload_type = None;
        let mut payload_utf8 = None;
        let mut payload_binary = None;

        let mut pos = 0usize;
        while pos < data.len() {
            let tag = decode_varint(data, &mut pos)?;
            let field_num = tag >> 3;
            let wire_type = tag & 0x07;
            match (field_num, wire_type) {
                (1, 0) => {
                    let raw = decode_varint(data, &mut pos)?;
                    protocol_version = Some(CastProtocolVersion::from_u64(raw)?);
                }
                (2, 2) => {
                    let bytes = decode_length_delimited(data, &mut pos)?;
                    source_id = Some(decode_utf8_field("source_id", bytes)?);
                }
                (3, 2) => {
                    let bytes = decode_length_delimited(data, &mut pos)?;
                    destination_id = Some(decode_utf8_field("destination_id", bytes)?);
                }
                (4, 2) => {
                    let bytes = decode_length_delimited(data, &mut pos)?;
                    namespace = Some(decode_utf8_field("namespace", bytes)?);
                }
                (5, 0) => {
                    let raw = decode_varint(data, &mut pos)?;
                    payload_type = Some(CastPayloadType::from_u64(raw)?);
                }
                (6, 2) => {
                    let bytes = decode_length_delimited(data, &mut pos)?;
                    payload_utf8 = Some(decode_utf8_field("payload_utf8", bytes)?);
                }
                (7, 2) => {
                    let bytes = decode_length_delimited(data, &mut pos)?;
                    payload_binary = Some(bytes.to_vec());
                }
                (_, wt) => skip_unknown_field(data, &mut pos, wt)?,
            }
        }

        Ok(Self {
            protocol_version: protocol_version.ok_or_else(|| {
                VlcError::InvalidArg("CastMessage missing protocol_version".into())
            })?,
            source_id: source_id
                .ok_or_else(|| VlcError::InvalidArg("CastMessage missing source_id".into()))?,
            destination_id: destination_id
                .ok_or_else(|| VlcError::InvalidArg("CastMessage missing destination_id".into()))?,
            namespace: namespace
                .ok_or_else(|| VlcError::InvalidArg("CastMessage missing namespace".into()))?,
            payload_type: payload_type
                .ok_or_else(|| VlcError::InvalidArg("CastMessage missing payload_type".into()))?,
            payload_utf8,
            payload_binary,
        })
    }

    /// Decodes a 4-byte length-prefixed Cast packet into a `CastMessage`.
    pub fn decode_framed_packet(packet: &[u8]) -> VlcResult<Self> {
        if packet.len() < PACKET_HEADER_LEN {
            return Err(VlcError::InvalidArg(
                "Cast packet shorter than 4-byte header".into(),
            ));
        }
        let header: [u8; PACKET_HEADER_LEN] = packet[..PACKET_HEADER_LEN]
            .try_into()
            .map_err(|_| VlcError::InvalidArg("invalid packet header".into()))?;
        let expected_len = u32::from_be_bytes(header) as usize;
        let body = &packet[PACKET_HEADER_LEN..];
        if body.len() != expected_len {
            return Err(VlcError::InvalidArg(format!(
                "Cast packet length mismatch: header={expected_len}, actual={}",
                body.len()
            )));
        }
        Self::decode_protobuf(body)
    }
}

fn decode_utf8_field(name: &str, bytes: &[u8]) -> VlcResult<String> {
    String::from_utf8(bytes.to_vec())
        .map_err(|_| VlcError::InvalidArg(format!("CastMessage field {name} is not valid UTF-8")))
}

fn encode_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
}

fn encode_varint_field(out: &mut Vec<u8>, field_number: u32, value: u64) {
    encode_varint(out, u64::from(field_number) << 3);
    encode_varint(out, value);
}

fn encode_bytes_field(out: &mut Vec<u8>, field_number: u32, bytes: &[u8]) {
    encode_varint(out, (u64::from(field_number) << 3) | 2);
    encode_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn decode_varint(data: &[u8], pos: &mut usize) -> VlcResult<u64> {
    let mut result = 0u64;
    let mut shift = 0u32;
    while *pos < data.len() {
        let byte = data[*pos];
        *pos += 1;
        if shift >= 64 {
            return Err(VlcError::InvalidArg("protobuf varint overflow".into()));
        }
        result |= u64::from(byte & 0x7f) << shift;
        if (byte & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
    Err(VlcError::InvalidArg("truncated protobuf varint".into()))
}

fn decode_length_delimited<'a>(data: &'a [u8], pos: &mut usize) -> VlcResult<&'a [u8]> {
    let len_u64 = decode_varint(data, pos)?;
    let len = usize::try_from(len_u64)
        .map_err(|_| VlcError::InvalidArg("protobuf length exceeds usize".into()))?;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| VlcError::InvalidArg("protobuf length overflow".into()))?;
    if end > data.len() {
        return Err(VlcError::InvalidArg(
            "truncated protobuf length-delimited field".into(),
        ));
    }
    let slice = &data[*pos..end];
    *pos = end;
    Ok(slice)
}

fn skip_unknown_field(data: &[u8], pos: &mut usize, wire_type: u64) -> VlcResult<()> {
    match wire_type {
        0 => {
            let _ = decode_varint(data, pos)?;
            Ok(())
        }
        1 => {
            let end = pos
                .checked_add(8)
                .ok_or_else(|| VlcError::InvalidArg("protobuf skip overflow".into()))?;
            if end > data.len() {
                return Err(VlcError::InvalidArg("truncated 64-bit protobuf field".into()));
            }
            *pos = end;
            Ok(())
        }
        2 => {
            let _ = decode_length_delimited(data, pos)?;
            Ok(())
        }
        5 => {
            let end = pos
                .checked_add(4)
                .ok_or_else(|| VlcError::InvalidArg("protobuf skip overflow".into()))?;
            if end > data.len() {
                return Err(VlcError::InvalidArg("truncated 32-bit protobuf field".into()));
            }
            *pos = end;
            Ok(())
        }
        _ => Err(VlcError::InvalidArg(format!(
            "unsupported protobuf wire type: {wire_type}"
        ))),
    }
}

/// Metadata keys referenced by `ChromecastCommunication::GetMedia` (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChromecastMetaKey {
    Title,
    Artist,
    Album,
    TrackNumber,
    NowPlaying,
    EsNowPlaying,
    ArtworkUrl,
    AlbumArtist,
    DiscNumber,
}

impl ChromecastMetaKey {
    /// Canonical `vlc_meta_TypeToString` / `VlcMeta` lookup keys in preference order.
    pub fn lookup_keys(self) -> &'static [&'static str] {
        match self {
            Self::Title => &["Title", "title"],
            Self::Artist => &["Artist", "artist"],
            Self::Album => &["Album", "album"],
            Self::TrackNumber => &["Track number", "trackNumber", "track_number"],
            Self::NowPlaying => &["Now Playing", "nowPlaying", "now_playing"],
            Self::EsNowPlaying => &["ESNowPlaying", "esNowPlaying", "es_now_playing", "Now Playing"],
            Self::ArtworkUrl => &["Artwork URL", "artworkURL", "artwork_url"],
            Self::AlbumArtist => &["Album Artist", "albumArtist", "album_artist"],
            Self::DiscNumber => &["Disc number", "discNumber", "disc_number"],
        }
    }

    /// Primary canonical key matching `VlcMeta`.
    pub const fn canonical_key(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::TrackNumber => "Track number",
            Self::NowPlaying => "Now Playing",
            Self::EsNowPlaying => "ESNowPlaying",
            Self::ArtworkUrl => "Artwork URL",
            Self::AlbumArtist => "Album Artist",
            Self::DiscNumber => "Disc number",
        }
    }
}

/// Escapes JSON control characters (`0x00..=0x1f`), `"` and `\` using `\u00XX`,
/// matching upstream `escape_json`.
pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if ch == '"' || ch == '\\' || code <= 0x1f {
            out.push_str(&format!("\\u{code:04x}"));
        } else {
            out.push(ch);
        }
    }
    out
}

/// Reads and JSON-escapes a metadata field from `VlcMeta`, matching `meta_get_escaped`.
pub fn meta_get_escaped(meta: &VlcMeta, key: ChromecastMetaKey) -> String {
    for candidate in key.lookup_keys() {
        if let Some(val) = meta.get(candidate) {
            return escape_json(val);
        }
    }
    String::new()
}

/// Result of a single non-blocking read / poll step from a [`CastTransport`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TransportRead {
    /// Read `n` bytes (`n > 0`).
    Bytes(usize),
    /// Socket would block (`EAGAIN` / `WSAEWOULDBLOCK`); retry after polling.
    WouldBlock,
    /// Poll timed out before data became available.
    TimedOut,
    /// Peer closed the connection cleanly (`read == 0`).
    Eof,
}

/// Outcome of [`ChromecastCommunication::receive`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ReceiveResult {
    /// Total bytes written into the caller buffer before completion or timeout.
    pub bytes_received: usize,
    /// `true` if the receive stopped early due to a timeout (`*pb_timeout = true`).
    pub timed_out: bool,
}

/// Abstraction over the underlying TLS / socket connection used by `ChromecastCommunication`.
pub trait CastTransport {
    /// Attempts to read into `buf`, waiting at most `timeout_ms` if the stream would block.
    fn read_some(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<TransportRead>;

    /// Writes the full `data` buffer to the peer.
    fn write_all(&mut self, data: &[u8]) -> VlcResult<()>;

    /// Returns the local IP address bound to this connection (`net_GetSockAddress`).
    fn local_ip(&self) -> VlcResult<String>;

    /// Closes the underlying connection.
    fn close(&mut self);
}

impl CastTransport for TcpStream {
    fn read_some(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<TransportRead> {
        if buf.is_empty() {
            return Ok(TransportRead::Bytes(0));
        }
        let timeout = if timeout_ms < 0 {
            None
        } else {
            Some(Duration::from_millis(timeout_ms as u64))
        };
        let _ = self.set_read_timeout(timeout);
        match self.read(buf) {
            Ok(0) => Ok(TransportRead::Eof),
            Ok(n) => Ok(TransportRead::Bytes(n)),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(TransportRead::TimedOut)
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(TransportRead::WouldBlock),
            Err(e) => Err(VlcError::Io(e.to_string())),
        }
    }

    fn write_all(&mut self, data: &[u8]) -> VlcResult<()> {
        Write::write_all(self, data).map_err(|e| VlcError::Io(e.to_string()))
    }

    fn local_ip(&self) -> VlcResult<String> {
        self.local_addr()
            .map(|addr| addr.ip().to_string())
            .map_err(|e| VlcError::Io(format!("cannot get local IP address: {e}")))
    }

    fn close(&mut self) {
        let _ = self.shutdown(std::net::Shutdown::Both);
    }
}

/// Deterministic in-memory [`CastTransport`] useful for offline protocol testing and buffering.
#[derive(Debug, Clone)]
pub struct MemoryCastTransport {
    pub local_ip: String,
    pub incoming: VecDeque<TransportReadResult>,
    pub outgoing: Vec<u8>,
    pub closed: bool,
    pub fail_writes: bool,
}

/// Scripted read event for [`MemoryCastTransport`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum TransportReadResult {
    Data(Vec<u8>),
    WouldBlock,
    TimedOut,
    Eof,
    Error(String),
}

impl MemoryCastTransport {
    pub fn new(local_ip: impl Into<String>) -> Self {
        Self {
            local_ip: local_ip.into(),
            incoming: VecDeque::new(),
            outgoing: Vec::new(),
            closed: false,
            fail_writes: false,
        }
    }

    pub fn push_incoming(&mut self, event: TransportReadResult) {
        self.incoming.push_back(event);
    }

    /// Decodes all framed `CastMessage` packets currently written to `outgoing`.
    pub fn sent_messages(&self) -> VlcResult<Vec<CastMessage>> {
        let mut msgs = Vec::new();
        let mut offset = 0usize;
        while offset < self.outgoing.len() {
            if self.outgoing.len() - offset < PACKET_HEADER_LEN {
                return Err(VlcError::InvalidArg("incomplete outgoing Cast header".into()));
            }
            let len = u32::from_be_bytes([
                self.outgoing[offset],
                self.outgoing[offset + 1],
                self.outgoing[offset + 2],
                self.outgoing[offset + 3],
            ]) as usize;
            let total = PACKET_HEADER_LEN + len;
            if self.outgoing.len() - offset < total {
                return Err(VlcError::InvalidArg("incomplete outgoing Cast body".into()));
            }
            msgs.push(CastMessage::decode_framed_packet(
                &self.outgoing[offset..offset + total],
            )?);
            offset += total;
        }
        Ok(msgs)
    }
}

impl CastTransport for MemoryCastTransport {
    fn read_some(&mut self, buf: &mut [u8], _timeout_ms: i32) -> VlcResult<TransportRead> {
        if self.closed {
            return Err(VlcError::Io("transport is closed".into()));
        }
        let Some(front) = self.incoming.front_mut() else {
            return Ok(TransportRead::TimedOut);
        };
        match front {
            TransportReadResult::Data(bytes) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                bytes.drain(..n);
                if bytes.is_empty() {
                    self.incoming.pop_front();
                }
                Ok(TransportRead::Bytes(n))
            }
            TransportReadResult::WouldBlock => {
                self.incoming.pop_front();
                Ok(TransportRead::WouldBlock)
            }
            TransportReadResult::TimedOut => {
                self.incoming.pop_front();
                Ok(TransportRead::TimedOut)
            }
            TransportReadResult::Eof => {
                self.incoming.pop_front();
                Ok(TransportRead::Eof)
            }
            TransportReadResult::Error(msg) => {
                let err = msg.clone();
                self.incoming.pop_front();
                Err(VlcError::Io(err))
            }
        }
    }

    fn write_all(&mut self, data: &[u8]) -> VlcResult<()> {
        if self.closed || self.fail_writes {
            return Err(VlcError::Io("write failed on CastTransport".into()));
        }
        self.outgoing.extend_from_slice(data);
        Ok(())
    }

    fn local_ip(&self) -> VlcResult<String> {
        Ok(self.local_ip.clone())
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Chromecast CASTV2 protocol communicator (`ChromecastCommunication`).
pub struct ChromecastCommunication<T: CastTransport> {
    transport: Option<T>,
    receiver_request_id: u32,
    request_id: u32,
    server_ip: String,
    server_path: String,
    server_port: u16,
    device_port: u16,
}

impl<T: CastTransport> ChromecastCommunication<T> {
    /// Creates a new `ChromecastCommunication` over an established [`CastTransport`].
    ///
    /// Mirrors `ChromecastCommunication::ChromecastCommunication(...)`:
    /// defaults `device_port == 0` to [`CHROMECAST_CONTROL_PORT`], initializes request
    /// counters to `1`, and resolves `server_ip` from the connected transport.
    pub fn new(
        transport: T,
        server_path: impl Into<String>,
        server_port: u16,
        device_port: u16,
    ) -> VlcResult<Self> {
        let effective_device_port = if device_port == 0 {
            CHROMECAST_CONTROL_PORT
        } else {
            device_port
        };
        let server_ip = transport.local_ip()?;
        Ok(Self {
            transport: Some(transport),
            receiver_request_id: 1,
            request_id: 1,
            server_ip,
            server_path: server_path.into(),
            server_port,
            device_port: effective_device_port,
        })
    }

    /// Returns the configured Chromecast control port (`8009` when `0` was passed).
    pub fn device_port(&self) -> u16 {
        self.device_port
    }

    /// Returns the resolved local server IP address.
    pub fn server_ip(&self) -> &str {
        &self.server_ip
    }

    /// Returns a reference to the active transport, if connected.
    pub fn transport(&self) -> Option<&T> {
        self.transport.as_ref()
    }

    /// Returns a mutable reference to the active transport, if connected.
    pub fn transport_mut(&mut self) -> Option<&mut T> {
        self.transport.as_mut()
    }

    /// Closes the connection with the Chromecast (`ChromecastCommunication::disconnect`).
    pub fn disconnect(&mut self) {
        if let Some(mut transport) = self.transport.take() {
            transport.close();
        }
    }

    /// Builds and sends a `CastMessage` (`ChromecastCommunication::buildMessage`).
    pub fn build_message(
        &mut self,
        namespace: &str,
        payload: &[u8],
        destination_id: &str,
        payload_type: CastPayloadType,
    ) -> VlcResult<()> {
        let mut msg = CastMessage {
            protocol_version: CastProtocolVersion::CastV2_1_0,
            source_id: SENDER_ID.to_string(),
            destination_id: destination_id.to_string(),
            namespace: namespace.to_string(),
            payload_type,
            payload_utf8: None,
            payload_binary: None,
        };
        match payload_type {
            CastPayloadType::String => {
                let text = std::str::from_utf8(payload).map_err(|_| {
                    VlcError::InvalidArg("STRING CastMessage payload is not valid UTF-8".into())
                })?;
                msg.payload_utf8 = Some(text.to_string());
            }
            CastPayloadType::Binary => {
                msg.payload_binary = Some(payload.to_vec());
            }
        }
        self.send_message(&msg)
    }

    /// Sends a serialized `CastMessage` prefixed with its 4-byte big-endian size
    /// (`ChromecastCommunication::sendMessage`).
    pub fn send_message(&mut self, msg: &CastMessage) -> VlcResult<()> {
        let transport = self
            .transport
            .as_mut()
            .ok_or_else(|| VlcError::Generic("Chromecast transport is disconnected".into()))?;
        let packet = msg.frame_packet()?;
        transport.write_all(&packet)
    }

    /// Receives up to `buf.len()` bytes from the Chromecast, looping across partial reads
    /// and `WouldBlock` events until filled or `timeout_ms` expires
    /// (`ChromecastCommunication::receive`).
    pub fn receive(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<ReceiveResult> {
        let transport = self
            .transport
            .as_mut()
            .ok_or_else(|| VlcError::Generic("Chromecast transport is disconnected".into()))?;

        let mut received = 0usize;
        while received < buf.len() {
            match transport.read_some(&mut buf[received..], timeout_ms)? {
                TransportRead::Bytes(0) | TransportRead::Eof => {
                    return Err(VlcError::Eof);
                }
                TransportRead::Bytes(n) => {
                    received += n;
                }
                TransportRead::WouldBlock => continue,
                TransportRead::TimedOut => {
                    return Ok(ReceiveResult {
                        bytes_received: received,
                        timed_out: true,
                    });
                }
            }
        }

        Ok(ReceiveResult {
            bytes_received: received,
            timed_out: false,
        })
    }

    /// Allocates the next non-zero receiver request ID (`getNextReceiverRequestId`).
    pub fn get_next_receiver_request_id(&mut self) -> u32 {
        let id = self.receiver_request_id;
        self.receiver_request_id = id.wrapping_add(1);
        if id != 0 {
            id
        } else {
            let next = self.receiver_request_id;
            self.receiver_request_id = next.wrapping_add(1);
            next
        }
    }

    /// Allocates the next non-zero media request ID (`getNextRequestId`).
    pub fn get_next_request_id(&mut self) -> u32 {
        let id = self.request_id;
        self.request_id = id.wrapping_add(1);
        if id != 0 {
            id
        } else {
            let next = self.request_id;
            self.request_id = next.wrapping_add(1);
            next
        }
    }

    /// Sends a binary `DeviceAuthMessage` challenge (`msgAuth`).
    pub fn msg_auth(&mut self) -> u32 {
        let auth_message = DeviceAuthMessage {
            challenge: Some(AuthChallenge),
            response: None,
            error: None,
        };
        let encoded = auth_message.encode_protobuf();
        match self.build_message(
            NAMESPACE_DEVICEAUTH,
            &encoded,
            DEFAULT_CHROMECAST_RECEIVER,
            CastPayloadType::Binary,
        ) {
            Ok(()) => 1,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a heartbeat `PING` (`msgPing`).
    pub fn msg_ping(&mut self) -> u32 {
        let payload = br#"{"type":"PING"}"#;
        match self.build_message(
            NAMESPACE_HEARTBEAT,
            payload,
            DEFAULT_CHROMECAST_RECEIVER,
            CastPayloadType::String,
        ) {
            Ok(()) => 1,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a heartbeat `PONG` (`msgPong`).
    pub fn msg_pong(&mut self) -> u32 {
        let payload = br#"{"type":"PONG"}"#;
        match self.build_message(
            NAMESPACE_HEARTBEAT,
            payload,
            DEFAULT_CHROMECAST_RECEIVER,
            CastPayloadType::String,
        ) {
            Ok(()) => 1,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a `CONNECT` message to `destination_id` (`msgConnect`).
    pub fn msg_connect(&mut self, destination_id: &str) -> u32 {
        let payload = br#"{"type":"CONNECT"}"#;
        match self.build_message(
            NAMESPACE_CONNECTION,
            payload,
            destination_id,
            CastPayloadType::String,
        ) {
            Ok(()) => 1,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a `CLOSE` message to `destination_id` (`msgReceiverClose`).
    pub fn msg_receiver_close(&mut self, destination_id: &str) -> u32 {
        let payload = br#"{"type":"CLOSE"}"#;
        match self.build_message(
            NAMESPACE_CONNECTION,
            payload,
            destination_id,
            CastPayloadType::String,
        ) {
            Ok(()) => 1,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Queries receiver status (`msgReceiverGetStatus`).
    pub fn msg_receiver_get_status(&mut self) -> u32 {
        let id = self.get_next_receiver_request_id();
        let payload = format!(r#"{{"type":"GET_STATUS","requestId":{id}}}"#);
        match self.build_message(
            NAMESPACE_RECEIVER,
            payload.as_bytes(),
            DEFAULT_CHROMECAST_RECEIVER,
            CastPayloadType::String,
        ) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Launches the default media receiver app (`msgReceiverLaunchApp`).
    pub fn msg_receiver_launch_app(&mut self) -> u32 {
        let id = self.get_next_receiver_request_id();
        let payload = format!(r#"{{"type":"LAUNCH","appId":"{APP_ID}","requestId":{id}}}"#);
        match self.build_message(
            NAMESPACE_RECEIVER,
            payload.as_bytes(),
            DEFAULT_CHROMECAST_RECEIVER,
            CastPayloadType::String,
        ) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Queries media player status (`msgPlayerGetStatus`).
    pub fn msg_player_get_status(&mut self, destination_id: &str) -> u32 {
        let id = self.get_next_request_id();
        let payload = format!(r#"{{"type":"GET_STATUS","requestId":{id}}}"#);
        match self.push_media_player_message(destination_id, &payload) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Composes the HTTP server base URL (`getServerBaseURL`), bracketing IPv6 literals
    /// like `vlc_uri_compose`.
    pub fn get_server_base_url(&self) -> String {
        let host = if self.server_ip.contains(':') && !self.server_ip.starts_with('[') {
            format!("[{}]", self.server_ip)
        } else {
            self.server_ip.clone()
        };
        if self.server_port != 0 {
            format!("http://{host}:{}", self.server_port)
        } else {
            format!("http://{host}")
        }
    }

    /// Formats the JSON `"media"` inner object fields (`ChromecastCommunication::GetMedia`).
    pub fn get_media(&self, mime: &str, meta: Option<&VlcMeta>, input_length: VlcTick) -> String {
        let mut out = String::new();
        let is_music = mime.starts_with("audio");

        if let Some(meta) = meta {
            let mut title = meta_get_escaped(meta, ChromecastMetaKey::Title);
            let artwork = meta_get_escaped(meta, ChromecastMetaKey::ArtworkUrl);

            let mut artist = String::new();
            let mut album = String::new();
            let mut album_artist = String::new();
            let mut track_number = String::new();
            let mut disc_number = String::new();

            if is_music && !title.is_empty() {
                artist = meta_get_escaped(meta, ChromecastMetaKey::Artist);
                album = meta_get_escaped(meta, ChromecastMetaKey::Album);
                album_artist = meta_get_escaped(meta, ChromecastMetaKey::AlbumArtist);
                track_number = meta_get_escaped(meta, ChromecastMetaKey::TrackNumber);
                disc_number = meta_get_escaped(meta, ChromecastMetaKey::DiscNumber);
            }

            if title.is_empty() {
                title = meta_get_escaped(meta, ChromecastMetaKey::NowPlaying);
                if title.is_empty() {
                    title = meta_get_escaped(meta, ChromecastMetaKey::EsNowPlaying);
                }
            }

            if !title.is_empty() {
                let metadata_type = if is_music { "3" } else { "0" };
                out.push_str(&format!(
                    r#""metadata":{{ "metadataType":{metadata_type},"title":"{title}""#
                ));
                if is_music {
                    if !artist.is_empty() {
                        out.push_str(&format!(r#","artist":"{artist}""#));
                    }
                    if !album.is_empty() {
                        out.push_str(&format!(r#","album":"{album}""#));
                    }
                    if !album_artist.is_empty() {
                        out.push_str(&format!(r#","albumArtist":"{album_artist}""#));
                    }
                    if !track_number.is_empty() {
                        out.push_str(&format!(r#","trackNumber":"{track_number}""#));
                    }
                    if !disc_number.is_empty() {
                        out.push_str(&format!(r#","discNumber":"{disc_number}""#));
                    }
                }
                if !artwork.is_empty() && artwork.starts_with("http") {
                    out.push_str(&format!(r#","images":[{{"url":"{artwork}"}}]"#));
                }
                out.push_str("},");
            }
        }

        let chromecast_url = format!("{}{}", self.get_server_base_url(), self.server_path);

        let is_buffered = input_length > VLC_TICK_0;
        let stream_type = if is_buffered {
            "BUFFERED"
        } else if input_length == INPUT_DURATION_INDEFINITE {
            "LIVE"
        } else {
            "NONE"
        };

        out.push_str(&format!(
            r#""contentId":"{chromecast_url}","streamType":"{stream_type}","contentType":"{mime}""#
        ));

        if is_buffered {
            let duration_sec = input_length as f64 / CLOCK_FREQ as f64;
            out.push_str(&format!(r#","duration":{duration_sec:.6}"#));
        }

        out
    }

    /// Sends a media `LOAD` request (`msgPlayerLoad`).
    pub fn msg_player_load(
        &mut self,
        destination_id: &str,
        mime: &str,
        meta: Option<&VlcMeta>,
        input_length: VlcTick,
    ) -> u32 {
        let id = self.get_next_request_id();
        let media = self.get_media(mime, meta, input_length);
        let payload = format!(r#"{{"type":"LOAD","media":{{{media}}},"requestId":{id}}}"#);
        match self.push_media_player_message(destination_id, &payload) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a media `PLAY` request (`msgPlayerPlay`).
    pub fn msg_player_play(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
        if media_session_id == 0 {
            return INVALID_REQUEST_ID;
        }
        let id = self.get_next_request_id();
        let payload =
            format!(r#"{{"type":"PLAY","mediaSessionId":{media_session_id},"requestId":{id}}}"#);
        match self.push_media_player_message(destination_id, &payload) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a media `STOP` request (`msgPlayerStop`).
    pub fn msg_player_stop(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
        if media_session_id == 0 {
            return INVALID_REQUEST_ID;
        }
        let id = self.get_next_request_id();
        let payload =
            format!(r#"{{"type":"STOP","mediaSessionId":{media_session_id},"requestId":{id}}}"#);
        match self.push_media_player_message(destination_id, &payload) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a media `PAUSE` request (`msgPlayerPause`).
    pub fn msg_player_pause(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
        if media_session_id == 0 {
            return INVALID_REQUEST_ID;
        }
        let id = self.get_next_request_id();
        let payload =
            format!(r#"{{"type":"PAUSE","mediaSessionId":{media_session_id},"requestId":{id}}}"#);
        match self.push_media_player_message(destination_id, &payload) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a media `SET_VOLUME` request (`msgPlayerSetVolume`).
    ///
    /// Rejects `volume` values outside `0.0..=1.0` (including `NaN`) and `media_session_id == 0`,
    /// returning [`INVALID_REQUEST_ID`].
    pub fn msg_player_set_volume(
        &mut self,
        destination_id: &str,
        media_session_id: i64,
        volume: f32,
        mute: bool,
    ) -> u32 {
        if media_session_id == 0 || !(0.0..=1.0).contains(&volume) {
            return INVALID_REQUEST_ID;
        }
        let id = self.get_next_request_id();
        let muted = if mute { "true" } else { "false" };
        let payload = format!(
            r#"{{"type":"SET_VOLUME","volume":{{"level":{volume},"muted":{muted}}},"mediaSessionId":{media_session_id},"requestId":{id}}}"#
        );
        match self.push_media_player_message(destination_id, &payload) {
            Ok(()) => id,
            Err(_) => INVALID_REQUEST_ID,
        }
    }

    /// Sends a `NAMESPACE_MEDIA` string message to `destination_id` (`pushMediaPlayerMessage`).
    pub fn push_media_player_message(
        &mut self,
        destination_id: &str,
        payload: &str,
    ) -> VlcResult<()> {
        if destination_id.is_empty() {
            return Err(VlcError::InvalidArg(
                "destinationId must not be empty for media player message".into(),
            ));
        }
        self.build_message(
            NAMESPACE_MEDIA,
            payload.as_bytes(),
            destination_id,
            CastPayloadType::String,
        )
    }
}

impl<T: CastTransport> Drop for ChromecastCommunication<T> {
    fn drop(&mut self) {
        self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protobuf_roundtrip_and_auth_challenge() {
        let auth = DeviceAuthMessage {
            challenge: Some(AuthChallenge),
            response: None,
            error: None,
        };
        let encoded_auth = auth.encode_protobuf();
        assert_eq!(encoded_auth, vec![0x0a, 0x00]);
        assert_eq!(DeviceAuthMessage::decode_protobuf(&encoded_auth), Ok(auth));

        let msg = CastMessage {
            protocol_version: CastProtocolVersion::CastV2_1_0,
            source_id: SENDER_ID.to_string(),
            destination_id: DEFAULT_CHROMECAST_RECEIVER.to_string(),
            namespace: NAMESPACE_HEARTBEAT.to_string(),
            payload_type: CastPayloadType::String,
            payload_utf8: Some(r#"{"type":"PING"}"#.to_string()),
            payload_binary: None,
        };
        let packet = msg.frame_packet().expect("frame packet");
        let len = u32::from_be_bytes([packet[0], packet[1], packet[2], packet[3]]) as usize;
        assert_eq!(len, packet.len() - PACKET_HEADER_LEN);
        assert_eq!(CastMessage::decode_framed_packet(&packet), Ok(msg));
    }

    #[test]
    fn json_escaping_and_music_media_metadata() {
        assert_eq!(escape_json("a\"b\\c\n\x01"), r#"a\u0022b\u005cc\u000a\u0001"#);

        let transport = MemoryCastTransport::new("192.168.1.42");
        let comm = ChromecastCommunication::new(transport, "/stream", HTTP_PORT, 0)
            .expect("init communicator");
        assert_eq!(comm.device_port(), CHROMECAST_CONTROL_PORT);
        assert_eq!(comm.get_server_base_url(), "http://192.168.1.42:8010");

        let mut meta = VlcMeta::new();
        meta.set(ChromecastMetaKey::Title.canonical_key(), "Track \"One\"");
        meta.set(ChromecastMetaKey::Artist.canonical_key(), "Artist\\Name");
        meta.set(ChromecastMetaKey::Album.canonical_key(), "Album");
        meta.set(
            ChromecastMetaKey::ArtworkUrl.canonical_key(),
            "https://example.com/art.jpg",
        );

        let media = comm.get_media("audio/mp3", Some(&meta), vlc_tick_from_ms(12_500));
        assert!(media.contains(r#""metadata":{ "metadataType":3,"title":"Track \u0022One\u0022""#));
        assert!(media.contains(r#","artist":"Artist\u005cName""#));
        assert!(media.contains(r#","images":[{"url":"https://example.com/art.jpg"}]"#));
        assert!(media.contains(
            r#""contentId":"http://192.168.1.42:8010/stream","streamType":"BUFFERED","contentType":"audio/mp3","duration":12.500000"#
        ));

        let live = comm.get_media("video/webm", None, INPUT_DURATION_INDEFINITE);
        assert!(live.contains(r#""streamType":"LIVE""#));
    }

    #[test]
    fn request_ids_and_player_commands() {
        let transport = MemoryCastTransport::new("::1");
        let mut comm = ChromecastCommunication::new(transport, "/s", 8010, 0).expect("init");
        assert_eq!(comm.get_server_base_url(), "http://[::1]:8010");

        assert_eq!(comm.msg_auth(), 1);
        assert_eq!(comm.msg_ping(), 1);
        assert_eq!(comm.msg_receiver_launch_app(), 1);
        assert_eq!(comm.msg_receiver_get_status(), 2);

        // Wraparound skips 0 (INVALID_REQUEST_ID).
        comm.request_id = u32::MAX;
        assert_eq!(comm.get_next_request_id(), u32::MAX);
        assert_eq!(comm.get_next_request_id(), 1);

        // Volume bounds & invalid mediaSessionId checks.
        assert_eq!(comm.msg_player_set_volume("app-1", 10, 1.5, false), INVALID_REQUEST_ID);
        assert_eq!(comm.msg_player_set_volume("app-1", 10, -0.1, false), INVALID_REQUEST_ID);
        assert_eq!(comm.msg_player_set_volume("app-1", 0, 0.5, false), INVALID_REQUEST_ID);
        let vol_id = comm.msg_player_set_volume("app-1", 42, 0.5, true);
        assert_eq!(vol_id, 2);

        let sent = comm.transport().unwrap().sent_messages().expect("decode sent");
        assert_eq!(sent.len(), 5);
        assert_eq!(sent[0].namespace, NAMESPACE_DEVICEAUTH);
        assert_eq!(sent[0].payload_type, CastPayloadType::Binary);
        assert_eq!(
            sent[4].payload_utf8.as_deref(),
            Some(r#"{"type":"SET_VOLUME","volume":{"level":0.5,"muted":true},"mediaSessionId":42,"requestId":2}"#)
        );
    }

    #[test]
    fn receive_handles_partial_reads_wouldblock_and_timeout() {
        let mut transport = MemoryCastTransport::new("127.0.0.1");
        transport.push_incoming(TransportReadResult::Data(vec![1, 2]));
        transport.push_incoming(TransportReadResult::WouldBlock);
        transport.push_incoming(TransportReadResult::Data(vec![3, 4]));
        transport.push_incoming(TransportReadResult::Data(vec![5]));
        transport.push_incoming(TransportReadResult::TimedOut);

        let mut comm = ChromecastCommunication::new(transport, "/s", 8010, 8009).expect("init");

        let mut full = [0u8; 4];
        let res = comm.receive(&mut full, 100).expect("receive full");
        assert_eq!(
            res,
            ReceiveResult {
                bytes_received: 4,
                timed_out: false,
            }
        );
        assert_eq!(full, [1, 2, 3, 4]);

        let mut partial = [0u8; 4];
        let res2 = comm.receive(&mut partial, 100).expect("receive timeout");
        assert_eq!(
            res2,
            ReceiveResult {
                bytes_received: 1,
                timed_out: true,
            }
        );
        assert_eq!(partial[0], 5);
    }
}
