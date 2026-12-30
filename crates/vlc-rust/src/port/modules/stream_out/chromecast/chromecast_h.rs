//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromecast/chromecast.h`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/chromecast/chromecast.h` (VideoLAN VLC)
//! - Copyright © 2014-2015 VideoLAN
//! - Authors: Adrien Maglo, Jean-Baptiste Kempf, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides Chromecast protocol constants, `CastMessage` framing/wire encoding,
//! connection/player state machine (`States`), `ChromecastCommunication`, and
//! the Chromecast stream-output interface state (`IntfSys`).

#![allow(dead_code)]

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Length in bytes of the big-endian CastV2 packet length prefix (`PACKET_HEADER_LEN`).
pub const PACKET_HEADER_LEN: usize = 4;

/// Default Chromecast receiver destination ID (`DEFAULT_CHOMECAST_RECEIVER`).
pub const DEFAULT_CHOMECAST_RECEIVER: &str = "receiver-0";

/// Cleanly spelled alias for [`DEFAULT_CHOMECAST_RECEIVER`].
pub const DEFAULT_CHROMECAST_RECEIVER: &str = DEFAULT_CHOMECAST_RECEIVER;

/// Default sender source ID used by CastV2 messages.
pub const DEFAULT_CHROMECAST_SENDER: &str = "sender-0";

/// CastV2 namespace for media playback control (`NAMESPACE_MEDIA`).
pub const NAMESPACE_MEDIA: &str = "urn:x-cast:com.google.cast.media";

/// CastV2 namespace for device authentication (`NAMESPACE_DEVICEAUTH`).
pub const NAMESPACE_DEVICEAUTH: &str = "urn:x-cast:com.google.cast.tp.deviceauth";

/// CastV2 namespace for transport connection management (`NAMESPACE_CONNECTION`).
pub const NAMESPACE_CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";

/// CastV2 namespace for heartbeat ping/pong (`NAMESPACE_HEARTBEAT`).
pub const NAMESPACE_HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";

/// CastV2 namespace for receiver app management (`NAMESPACE_RECEIVER`).
pub const NAMESPACE_RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";

/// Default Chromecast TLS control port (`CHROMECAST_CONTROL_PORT`).
pub const CHROMECAST_CONTROL_PORT: u16 = 8009;

/// Default local HTTP media server port (`HTTP_PORT`).
pub const HTTP_PORT: u16 = 8010;

/// Maximum CastV2 packet payload length in bytes (`PACKET_MAX_LEN`).
pub const PACKET_MAX_LEN: usize = 10 * 1024;

/// Default Media Receiver application ID (`APP_ID`).
pub const APP_ID: &str = "CC1AD845";

/// Shared variable name used between stream output and demux filter (`CC_SHARED_VAR_NAME`).
pub const CC_SHARED_VAR_NAME: &str = "cc_sout";

/// Pace status: fatal pacing error (`CC_PACE_ERR`).
pub const CC_PACE_ERR: i32 = -2;
/// Pace status: transient pacing error, retry (`CC_PACE_ERR_RETRY`).
pub const CC_PACE_ERR_RETRY: i32 = -1;
/// Pace status: pacing OK (`CC_PACE_OK`).
pub const CC_PACE_OK: i32 = 0;
/// Pace status: pacing OK, waiting (`CC_PACE_OK_WAIT`).
pub const CC_PACE_OK_WAIT: i32 = 1;
/// Pace status: pacing OK, playback ended (`CC_PACE_OK_ENDED`).
pub const CC_PACE_OK_ENDED: i32 = 2;

/// Default number of missed heartbeat pings before marking connection dead.
const DEFAULT_PING_RETRIES: u8 = 2;

/// Connection and playback state machine for Chromecast (`enum States`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum States {
    /// An authentication request has been sent.
    #[default]
    Authenticating,
    /// We are sending a connection request.
    Connecting,
    /// We are connected to the chromecast but the receiver app is not running.
    Connected,
    /// We are launching the media receiver app.
    Launching,
    /// The application is ready, but idle.
    Ready,
    /// The chromecast rejected the media.
    LoadFailed,
    /// A media session is being initiated.
    Loading,
    /// Media is buffering on the Chromecast receiver.
    Buffering,
    /// Media is actively playing on the Chromecast receiver.
    Playing,
    /// Media playback is paused on the Chromecast receiver.
    Paused,
    /// Stopping the active media playback.
    Stopping,
    /// Media playback has stopped.
    Stopped,
    /// Something went wrong and the connection is dead.
    Dead,
    /// Another playback started on the same cast device.
    TakenOver,
}

impl States {
    /// Returns `true` if this state represents an error or terminated session.
    pub const fn is_error(self) -> bool {
        matches!(self, Self::LoadFailed | Self::Dead | Self::TakenOver)
    }

    /// Returns `true` if media playback is active or pending playback.
    pub const fn is_playing(self) -> bool {
        matches!(
            self,
            Self::Loading | Self::Buffering | Self::Playing | Self::Paused
        )
    }

    /// Returns `true` if the receiver application is launched and ready for commands.
    pub const fn is_ready(self) -> bool {
        matches!(
            self,
            Self::Ready
                | Self::Loading
                | Self::Buffering
                | Self::Playing
                | Self::Paused
                | Self::Stopping
                | Self::Stopped
        )
    }
}

impl fmt::Display for States {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Authenticating => "Authenticating",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Launching => "Launching",
            Self::Ready => "Ready",
            Self::LoadFailed => "LoadFailed",
            Self::Loading => "Loading",
            Self::Buffering => "Buffering",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Stopping => "Stopping",
            Self::Stopped => "Stopped",
            Self::Dead => "Dead",
            Self::TakenOver => "TakenOver",
        };
        f.write_str(label)
    }
}

/// Input event kinds sent from Chromecast interface to demux filter (`enum cc_input_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CcInputEvent {
    Eof,
    Retry,
}

/// Input event argument (`union cc_input_arg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CcInputArg {
    pub eof: bool,
}

/// Callback invoked for input events (`on_input_event_itf`).
pub type OnInputEventCb = Arc<dyn Fn(CcInputEvent, CcInputArg) + Send + Sync>;

/// Callback invoked when pause state changes (`on_paused_changed_itf`).
pub type OnPausedChangedCb = Arc<dyn Fn(bool) + Send + Sync>;

/// CastV2 protocol version (`castchannel::CastMessage::ProtocolVersion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CastProtocolVersion {
    #[default]
    CastV2_1_0 = 0,
}

/// CastV2 message payload encoding (`castchannel::CastMessage::PayloadType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CastPayloadType {
    #[default]
    String = 0,
    Binary = 1,
}

/// Pure-Rust representation of `castchannel::CastMessage`.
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
            source_id: DEFAULT_CHROMECAST_SENDER.to_string(),
            destination_id: DEFAULT_CHOMECAST_RECEIVER.to_string(),
            namespace: String::new(),
            payload_type: CastPayloadType::String,
            payload_utf8: None,
            payload_binary: None,
        }
    }
}

impl CastMessage {
    /// Creates a UTF-8 string `CastMessage` targeting `destination_id` on `namespace`.
    pub fn new_string(
        namespace: impl Into<String>,
        payload: impl Into<String>,
        destination_id: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version: CastProtocolVersion::CastV2_1_0,
            source_id: DEFAULT_CHROMECAST_SENDER.to_string(),
            destination_id: destination_id.into(),
            namespace: namespace.into(),
            payload_type: CastPayloadType::String,
            payload_utf8: Some(payload.into()),
            payload_binary: None,
        }
    }

    /// Creates a binary `CastMessage` targeting `destination_id` on `namespace`.
    pub fn new_binary(
        namespace: impl Into<String>,
        payload: Vec<u8>,
        destination_id: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version: CastProtocolVersion::CastV2_1_0,
            source_id: DEFAULT_CHROMECAST_SENDER.to_string(),
            destination_id: destination_id.into(),
            namespace: namespace.into(),
            payload_type: CastPayloadType::Binary,
            payload_utf8: None,
            payload_binary: Some(payload),
        }
    }

    /// Encodes the `CastMessage` in Protobuf2 wire format (without the 4-byte length header).
    pub fn encode_protobuf(&self) -> VlcResult<Vec<u8>> {
        let mut out = Vec::with_capacity(128);
        // Field 1: protocol_version (varint)
        encode_varint_field(&mut out, 1, self.protocol_version as u64);
        // Field 2: source_id (length-delimited)
        encode_bytes_field(&mut out, 2, self.source_id.as_bytes());
        // Field 3: destination_id (length-delimited)
        encode_bytes_field(&mut out, 3, self.destination_id.as_bytes());
        // Field 4: namespace (length-delimited)
        encode_bytes_field(&mut out, 4, self.namespace.as_bytes());
        // Field 5: payload_type (varint)
        encode_varint_field(&mut out, 5, self.payload_type as u64);
        match self.payload_type {
            CastPayloadType::String => {
                let text = self.payload_utf8.as_deref().unwrap_or("");
                encode_bytes_field(&mut out, 6, text.as_bytes());
            }
            CastPayloadType::Binary => {
                let bytes = self.payload_binary.as_deref().unwrap_or(&[]);
                encode_bytes_field(&mut out, 7, bytes);
            }
        }
        if out.len() > PACKET_MAX_LEN {
            return Err(VlcError::InvalidArg(format!(
                "CastMessage exceeds PACKET_MAX_LEN ({} > {})",
                out.len(),
                PACKET_MAX_LEN
            )));
        }
        Ok(out)
    }

    /// Encodes the `CastMessage` with the 4-byte big-endian length prefix (`PACKET_HEADER_LEN`).
    pub fn encode_framed(&self) -> VlcResult<Vec<u8>> {
        let payload = self.encode_protobuf()?;
        let len_u32 = u32::try_from(payload.len())
            .map_err(|_| VlcError::InvalidArg("CastMessage length overflow".into()))?;
        let mut packet = Vec::with_capacity(PACKET_HEADER_LEN + payload.len());
        packet.extend_from_slice(&len_u32.to_be_bytes());
        packet.extend_from_slice(&payload);
        Ok(packet)
    }

    /// Decodes a `CastMessage` from raw Protobuf2 bytes (without the 4-byte length prefix).
    pub fn decode_protobuf(data: &[u8]) -> VlcResult<Self> {
        if data.len() > PACKET_MAX_LEN {
            return Err(VlcError::InvalidArg(format!(
                "CastMessage payload too large: {}",
                data.len()
            )));
        }
        let mut msg = Self::default();
        let mut has_protocol = false;
        let mut has_source = false;
        let mut has_dest = false;
        let mut has_namespace = false;
        let mut has_payload_type = false;

        let mut pos = 0usize;
        while pos < data.len() {
            let tag = decode_varint(data, &mut pos)?;
            let field_num = tag >> 3;
            let wire_type = tag & 0x07;
            match (field_num, wire_type) {
                (1, 0) => {
                    let val = decode_varint(data, &mut pos)?;
                    msg.protocol_version = match val {
                        0 => CastProtocolVersion::CastV2_1_0,
                        _ => {
                            return Err(VlcError::Unsupported(format!(
                                "unknown CastMessage protocol_version: {val}"
                            )));
                        }
                    };
                    has_protocol = true;
                }
                (2, 2) => {
                    let bytes = decode_len_delimited(data, &mut pos)?;
                    msg.source_id = String::from_utf8(bytes.to_vec())
                        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in source_id".into()))?;
                    has_source = true;
                }
                (3, 2) => {
                    let bytes = decode_len_delimited(data, &mut pos)?;
                    msg.destination_id = String::from_utf8(bytes.to_vec()).map_err(|_| {
                        VlcError::InvalidArg("invalid UTF-8 in destination_id".into())
                    })?;
                    has_dest = true;
                }
                (4, 2) => {
                    let bytes = decode_len_delimited(data, &mut pos)?;
                    msg.namespace = String::from_utf8(bytes.to_vec())
                        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in namespace".into()))?;
                    has_namespace = true;
                }
                (5, 0) => {
                    let val = decode_varint(data, &mut pos)?;
                    msg.payload_type = match val {
                        0 => CastPayloadType::String,
                        1 => CastPayloadType::Binary,
                        _ => {
                            return Err(VlcError::Unsupported(format!(
                                "unknown CastMessage payload_type: {val}"
                            )));
                        }
                    };
                    has_payload_type = true;
                }
                (6, 2) => {
                    let bytes = decode_len_delimited(data, &mut pos)?;
                    let s = String::from_utf8(bytes.to_vec()).map_err(|_| {
                        VlcError::InvalidArg("invalid UTF-8 in payload_utf8".into())
                    })?;
                    msg.payload_utf8 = Some(s);
                }
                (7, 2) => {
                    let bytes = decode_len_delimited(data, &mut pos)?;
                    msg.payload_binary = Some(bytes.to_vec());
                }
                (_, 0) => {
                    let _ = decode_varint(data, &mut pos)?;
                }
                (_, 2) => {
                    let _ = decode_len_delimited(data, &mut pos)?;
                }
                (_, 5) => {
                    if pos + 4 > data.len() {
                        return Err(VlcError::InvalidArg("truncated 32-bit field".into()));
                    }
                    pos += 4;
                }
                (_, 1) => {
                    if pos + 8 > data.len() {
                        return Err(VlcError::InvalidArg("truncated 64-bit field".into()));
                    }
                    pos += 8;
                }
                _ => {
                    return Err(VlcError::InvalidArg(format!(
                        "unsupported protobuf wire type {wire_type}"
                    )));
                }
            }
        }

        if !(has_protocol && has_source && has_dest && has_namespace && has_payload_type) {
            return Err(VlcError::InvalidArg(
                "incomplete CastMessage: missing required fields".into(),
            ));
        }
        Ok(msg)
    }

    /// Decodes a framed packet starting with the 4-byte big-endian header (`PACKET_HEADER_LEN`).
    pub fn decode_framed(packet: &[u8]) -> VlcResult<Self> {
        if packet.len() < PACKET_HEADER_LEN {
            return Err(VlcError::InvalidArg("packet shorter than PACKET_HEADER_LEN".into()));
        }
        let payload_len =
            u32::from_be_bytes([packet[0], packet[1], packet[2], packet[3]]) as usize;
        if payload_len > PACKET_MAX_LEN {
            return Err(VlcError::InvalidArg(format!(
                "framed CastMessage exceeds PACKET_MAX_LEN ({payload_len} > {PACKET_MAX_LEN})"
            )));
        }
        if packet.len() < PACKET_HEADER_LEN + payload_len {
            return Err(VlcError::InvalidArg("truncated framed CastMessage payload".into()));
        }
        Self::decode_protobuf(&packet[PACKET_HEADER_LEN..PACKET_HEADER_LEN + payload_len])
    }
}

/// Abstract transport used by [`ChromecastCommunication`] to send and receive framed Cast packets.
pub trait CastTransport: Send {
    fn send_packet(&mut self, framed_packet: &[u8]) -> VlcResult<()>;
    fn recv_bytes(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<(usize, bool)>;
    fn close(&mut self);
}

/// In-memory loopback / recording transport for deterministic operation and unit testing.
#[derive(Debug, Default)]
pub struct InMemoryCastTransport {
    pub sent_packets: Vec<Vec<u8>>,
    pub incoming_chunks: VecDeque<u8>,
    pub closed: bool,
}

impl InMemoryCastTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_incoming_message(&mut self, msg: &CastMessage) -> VlcResult<()> {
        let framed = msg.encode_framed()?;
        self.incoming_chunks.extend(framed);
        Ok(())
    }
}

impl CastTransport for InMemoryCastTransport {
    fn send_packet(&mut self, framed_packet: &[u8]) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Io("transport closed".into()));
        }
        self.sent_packets.push(framed_packet.to_vec());
        Ok(())
    }

    fn recv_bytes(&mut self, buf: &mut [u8], _timeout_ms: i32) -> VlcResult<(usize, bool)> {
        if self.closed {
            return Err(VlcError::Eof);
        }
        if self.incoming_chunks.is_empty() {
            return Ok((0, true));
        }
        let mut read = 0usize;
        while read < buf.len() {
            match self.incoming_chunks.pop_front() {
                Some(b) => {
                    buf[read] = b;
                    read += 1;
                }
                None => break,
            }
        }
        Ok((read, false))
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Handles CastV2 protocol communication with a Chromecast receiver (`ChromecastCommunication`).
pub struct ChromecastCommunication {
    receiver_request_id: u32,
    request_id: u32,
    server_ip: String,
    server_path: String,
    server_port: u32,
    target_ip: String,
    device_port: u32,
    connected: bool,
    transport: Box<dyn CastTransport>,
}

impl ChromecastCommunication {
    /// Invalid request ID sentinel (`ChromecastCommunication::kInvalidId`).
    pub const K_INVALID_ID: u32 = 0;

    /// Creates a new `ChromecastCommunication` bound to an in-memory transport by default.
    pub fn new(
        server_path: impl Into<String>,
        server_port: u32,
        target_ip: impl Into<String>,
        device_port: u32,
    ) -> Self {
        Self::with_transport(
            server_path,
            server_port,
            target_ip,
            device_port,
            Box::new(InMemoryCastTransport::new()),
        )
    }

    /// Creates a new `ChromecastCommunication` with a custom [`CastTransport`].
    pub fn with_transport(
        server_path: impl Into<String>,
        server_port: u32,
        target_ip: impl Into<String>,
        device_port: u32,
        transport: Box<dyn CastTransport>,
    ) -> Self {
        Self {
            receiver_request_id: 1,
            request_id: 1,
            server_ip: "127.0.0.1".to_string(),
            server_path: server_path.into(),
            server_port,
            target_ip: target_ip.into(),
            device_port,
            connected: true,
            transport,
        }
    }

    /// Sets the local HTTP server IP advertised to the Chromecast.
    pub fn set_server_ip(&mut self, ip: impl Into<String>) {
        self.server_ip = ip.into();
    }

    /// Returns the configured target Chromecast IP.
    pub fn target_ip(&self) -> &str {
        &self.target_ip
    }

    /// Returns the configured target Chromecast port.
    pub const fn device_port(&self) -> u32 {
        self.device_port
    }

    /// Returns whether the transport is currently connected.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Closes the connection with the Chromecast (`disconnect`).
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.transport.close();
    }

    /// Sends a heartbeat `PING` message (`msgPing`).
    pub fn msg_ping(&mut self) -> u32 {
        let payload = r#"{"type":"PING"}"#;
        if self
            .build_message(
                NAMESPACE_HEARTBEAT,
                payload,
                DEFAULT_CHOMECAST_RECEIVER,
                CastPayloadType::String,
            )
            .is_ok()
        {
            1
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a heartbeat `PONG` message (`msgPong`).
    pub fn msg_pong(&mut self) -> u32 {
        let payload = r#"{"type":"PONG"}"#;
        if self
            .build_message(
                NAMESPACE_HEARTBEAT,
                payload,
                DEFAULT_CHOMECAST_RECEIVER,
                CastPayloadType::String,
            )
            .is_ok()
        {
            1
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a `CONNECT` message to `destination_id` (`msgConnect`).
    pub fn msg_connect(&mut self, destination_id: &str) -> u32 {
        let payload = r#"{"type":"CONNECT"}"#;
        if self
            .build_message(
                NAMESPACE_CONNECTION,
                payload,
                destination_id,
                CastPayloadType::String,
            )
            .is_ok()
        {
            1
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Launches the default media receiver app (`msgReceiverLaunchApp`).
    pub fn msg_receiver_launch_app(&mut self) -> u32 {
        let id = self.get_next_receiver_request_id();
        let payload = format!(
            r#"{{"type":"LAUNCH","appId":"{}","requestId":{}}}"#,
            APP_ID, id
        );
        if self
            .build_message(
                NAMESPACE_RECEIVER,
                &payload,
                DEFAULT_CHOMECAST_RECEIVER,
                CastPayloadType::String,
            )
            .is_ok()
        {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Requests the receiver status (`msgReceiverGetStatus`).
    pub fn msg_receiver_get_status(&mut self) -> u32 {
        let id = self.get_next_receiver_request_id();
        let payload = format!(r#"{{"type":"GET_STATUS","requestId":{}}}"#, id);
        if self
            .build_message(
                NAMESPACE_RECEIVER,
                &payload,
                DEFAULT_CHOMECAST_RECEIVER,
                CastPayloadType::String,
            )
            .is_ok()
        {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a `CLOSE` connection message to `destination_id` (`msgReceiverClose`).
    pub fn msg_receiver_close(&mut self, destination_id: &str) -> u32 {
        let payload = r#"{"type":"CLOSE"}"#;
        if self
            .build_message(
                NAMESPACE_CONNECTION,
                payload,
                destination_id,
                CastPayloadType::String,
            )
            .is_ok()
        {
            1
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends an empty binary `AuthChallenge` device-auth message (`msgAuth`).
    pub fn msg_auth(&mut self) -> u32 {
        // Proto2 DeviceAuthMessage { optional AuthChallenge challenge = 1; } -> tag 0x0a, len 0x00.
        let auth_challenge_bytes: [u8; 2] = [0x0a, 0x00];
        let msg = CastMessage::new_binary(
            NAMESPACE_DEVICEAUTH,
            auth_challenge_bytes.to_vec(),
            DEFAULT_CHOMECAST_RECEIVER,
        );
        if self.send_message(&msg).is_ok() {
            1
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `LOAD` command (`msgPlayerLoad`).
    pub fn msg_player_load(
        &mut self,
        destination_id: &str,
        mime: &str,
        meta: Option<&VlcMeta>,
        input_length: VlcTick,
    ) -> u32 {
        let id = self.get_next_request_id();
        let media = self.get_media(mime, meta, input_length);
        let payload = format!(
            r#"{{"type":"LOAD","media":{},"autoplay":true,"requestId":{}}}"#,
            media, id
        );
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `PLAY` command (`msgPlayerPlay`).
    pub fn msg_player_play(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
        let id = self.get_next_request_id();
        let payload = format!(
            r#"{{"type":"PLAY","mediaSessionId":{},"requestId":{}}}"#,
            media_session_id, id
        );
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `STOP` command (`msgPlayerStop`).
    pub fn msg_player_stop(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
        let id = self.get_next_request_id();
        let payload = format!(
            r#"{{"type":"STOP","mediaSessionId":{},"requestId":{}}}"#,
            media_session_id, id
        );
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `PAUSE` command (`msgPlayerPause`).
    pub fn msg_player_pause(&mut self, destination_id: &str, media_session_id: i64) -> u32 {
        let id = self.get_next_request_id();
        let payload = format!(
            r#"{{"type":"PAUSE","mediaSessionId":{},"requestId":{}}}"#,
            media_session_id, id
        );
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `GET_STATUS` command (`msgPlayerGetStatus`).
    pub fn msg_player_get_status(&mut self, destination_id: &str) -> u32 {
        let id = self.get_next_request_id();
        let payload = format!(r#"{{"type":"GET_STATUS","requestId":{}}}"#, id);
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `SEEK` command (`msgPlayerSeek`).
    pub fn msg_player_seek(
        &mut self,
        destination_id: &str,
        media_session_id: i64,
        current_time: &str,
    ) -> u32 {
        let id = self.get_next_request_id();
        let payload = format!(
            r#"{{"type":"SEEK","mediaSessionId":{},"currentTime":{},"requestId":{}}}"#,
            media_session_id, current_time, id
        );
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Sends a media `SET_VOLUME` command (`msgPlayerSetVolume`).
    pub fn msg_player_set_volume(
        &mut self,
        destination_id: &str,
        media_session_id: i64,
        volume: f32,
        mute: bool,
    ) -> u32 {
        let id = self.get_next_request_id();
        let clamped_vol = volume.clamp(0.0, 1.0);
        let payload = format!(
            r#"{{"type":"SET_VOLUME","mediaSessionId":{},"volume":{{"level":{:.3},"muted":{}}},"requestId":{}}}"#,
            media_session_id, clamped_vol, mute, id
        );
        if self.push_media_player_message(destination_id, &payload).is_ok() {
            id
        } else {
            Self::K_INVALID_ID
        }
    }

    /// Receives raw bytes from the transport (`receive`), setting `timed_out`.
    pub fn receive(&mut self, buf: &mut [u8], timeout_ms: i32) -> VlcResult<(usize, bool)> {
        if !self.connected {
            return Err(VlcError::Eof);
        }
        self.transport.recv_bytes(buf, timeout_ms)
    }

    /// Returns the base HTTP URL of the local media server (`getServerBaseURL`).
    pub fn get_server_base_url(&self) -> String {
        format!("http://{}:{}", self.server_ip, self.server_port)
    }

    /// Returns the configured HTTP stream path.
    pub fn server_path(&self) -> &str {
        &self.server_path
    }

    /// Returns the configured HTTP stream port.
    pub const fn server_port(&self) -> u32 {
        self.server_port
    }

    fn send_message(&mut self, msg: &CastMessage) -> VlcResult<()> {
        if !self.connected {
            return Err(VlcError::Io("not connected to Chromecast".into()));
        }
        let framed = msg.encode_framed()?;
        self.transport.send_packet(&framed)
    }

    fn build_message(
        &mut self,
        namespace: &str,
        payload: &str,
        destination_id: &str,
        payload_type: CastPayloadType,
    ) -> VlcResult<()> {
        let msg = match payload_type {
            CastPayloadType::String => CastMessage::new_string(namespace, payload, destination_id),
            CastPayloadType::Binary => {
                CastMessage::new_binary(namespace, payload.as_bytes().to_vec(), destination_id)
            }
        };
        self.send_message(&msg)
    }

    fn push_media_player_message(&mut self, destination_id: &str, payload: &str) -> VlcResult<()> {
        self.build_message(
            NAMESPACE_MEDIA,
            payload,
            destination_id,
            CastPayloadType::String,
        )
    }

    fn get_media(&self, mime: &str, meta: Option<&VlcMeta>, input_length: VlcTick) -> String {
        let stream_url = format!("{}{}", self.get_server_base_url(), self.server_path);
        let stream_type = if input_length > VLC_TICK_0 {
            "BUFFERED"
        } else {
            "LIVE"
        };
        let mut metadata_fields = Vec::new();
        if let Some(m) = meta {
            if let Some(title) = m.get("title") {
                metadata_fields.push(format!(r#""title":"{}""#, escape_json_str(title)));
            }
            if let Some(artist) = m.get("artist") {
                metadata_fields.push(format!(r#""subtitle":"{}""#, escape_json_str(artist)));
            }
            if let Some(artwork) = m.get("artwork_url") {
                metadata_fields.push(format!(
                    r#""images":[{{"url":"{}"}}]"#,
                    escape_json_str(artwork)
                ));
            }
        }
        let metadata_json = if metadata_fields.is_empty() {
            r#""metadata":{"metadataType":0}"#.to_string()
        } else {
            format!(
                r#""metadata":{{"metadataType":0,{}}}"#,
                metadata_fields.join(",")
            )
        };
        if input_length > VLC_TICK_0 {
            let duration_sec = input_length as f64 / CLOCK_FREQ as f64;
            format!(
                r#"{{"contentId":"{}","streamType":"{}","contentType":"{}","duration":{:.3},{}}}"#,
                escape_json_str(&stream_url),
                stream_type,
                escape_json_str(mime),
                duration_sec,
                metadata_json
            )
        } else {
            format!(
                r#"{{"contentId":"{}","streamType":"{}","contentType":"{}",{}}}"#,
                escape_json_str(&stream_url),
                stream_type,
                escape_json_str(mime),
                metadata_json
            )
        }
    }

    fn get_next_receiver_request_id(&mut self) -> u32 {
        let id = self.receiver_request_id;
        self.receiver_request_id = self.receiver_request_id.wrapping_add(1).max(1);
        id
    }

    fn get_next_request_id(&mut self) -> u32 {
        let id = self.request_id;
        self.request_id = self.request_id.wrapping_add(1).max(1);
        id
    }
}

/// Queueable control messages for the Chromecast worker (`intf_sys_t::QueueableMessages`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QueueableMessages {
    Stop,
}

/// HTTP server binding metadata (`intf_sys_t::httpd_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpdInfo {
    pub port: i32,
    pub root: String,
    pub active: bool,
}

impl HttpdInfo {
    pub fn new(port: i32) -> Self {
        Self {
            port,
            root: format!("/chromecast/{port}"),
            active: true,
        }
    }

    pub fn close(&mut self) {
        self.active = false;
    }
}

/// Descriptor of the shared callback interface exposed to the demux filter (`chromecast_common`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChromecastCommonInfo {
    pub shared_var_name: &'static str,
    pub http_port: u32,
    pub http_path: String,
    pub device_name: String,
}

/// Internal synchronized state of `IntfSys` (`struct intf_sys_t`).
struct IntfState {
    mime: String,
    device_addr: String,
    device_name: String,
    device_port: i32,

    app_transport_id: String,
    last_request_id: u32,
    media_session_id: i64,

    on_input_event: Option<OnInputEventCb>,
    on_paused_changed: Option<OnPausedChangedCb>,

    communication: Option<ChromecastCommunication>,
    msg_queue: VecDeque<QueueableMessages>,
    state: States,
    retry_on_fail: bool,
    played_once: bool,
    paused_once: bool,
    request_stop: bool,
    request_load: bool,
    paused: bool,
    input_length: VlcTick,
    input_eof: bool,
    cc_eof: bool,
    pace: bool,
    interrupted: bool,

    meta: Option<VlcMeta>,
    httpd: HttpdInfo,
    art_http_ip: String,
    art_url: Option<String>,
    art_idx: u32,

    cc_time_last_request_date: VlcTick,
    cc_time_date: VlcTick,
    cc_time: VlcTick,

    ping_retries_left: u8,
    pause_started_at: Option<Instant>,
}

/// Description and status of the Chromecast stream-out interface (`struct intf_sys_t`).
pub struct IntfSys {
    inner: Mutex<IntfState>,
    state_changed_cond: Condvar,
    pace_cond: Condvar,
}

impl IntfSys {
    /// Creates a new `IntfSys` instance (`intf_sys_t::intf_sys_t`).
    pub fn new(local_port: i32, device_addr: impl Into<String>, device_port: i32) -> Self {
        let device_addr = device_addr.into();
        let httpd = HttpdInfo::new(local_port);
        let state = IntfState {
            mime: String::new(),
            device_addr: device_addr.clone(),
            device_name: device_addr,
            device_port,
            app_transport_id: String::new(),
            last_request_id: ChromecastCommunication::K_INVALID_ID,
            media_session_id: 0,
            on_input_event: None,
            on_paused_changed: None,
            communication: None,
            msg_queue: VecDeque::new(),
            state: States::Authenticating,
            retry_on_fail: false,
            played_once: false,
            paused_once: false,
            request_stop: false,
            request_load: false,
            paused: false,
            input_length: VLC_TICK_INVALID,
            input_eof: false,
            cc_eof: false,
            pace: false,
            interrupted: false,
            meta: None,
            httpd,
            art_http_ip: String::new(),
            art_url: None,
            art_idx: 0,
            cc_time_last_request_date: VLC_TICK_INVALID,
            cc_time_date: VLC_TICK_INVALID,
            cc_time: VLC_TICK_INVALID,
            ping_retries_left: DEFAULT_PING_RETRIES,
            pause_started_at: None,
        };
        Self {
            inner: Mutex::new(state),
            state_changed_cond: Condvar::new(),
            pace_cond: Condvar::new(),
        }
    }

    /// Sets the human-readable Chromecast device name.
    pub fn set_device_name(&self, name: impl Into<String>) {
        if let Ok(mut g) = self.inner.lock() {
            g.device_name = name.into();
        }
    }

    /// Sets whether connection/load should retry on failure (`setRetryOnFail`).
    pub fn set_retry_on_fail(&self, retry: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.retry_on_fail = retry;
        }
    }

    /// Notifies that an input stream with `mime_type` is attached (`setHasInput`).
    pub fn set_has_input(&self, mime_type: &str) {
        if let Ok(mut g) = self.inner.lock() {
            g.mime = mime_type.to_string();
            g.input_eof = false;
            g.cc_eof = false;
            if !mime_type.is_empty() {
                g.request_load = true;
                self.try_load_locked(&mut g);
            }
            self.state_changed_cond.notify_all();
        }
    }

    /// Registers the input event callback (`setOnInputEventCb`).
    pub fn set_on_input_event_cb(&self, cb: Option<OnInputEventCb>) {
        if let Ok(mut g) = self.inner.lock() {
            g.on_input_event = cb;
        }
    }

    /// Enables or disables demux-filter callbacks (`setDemuxEnabled`).
    pub fn set_demux_enabled(&self, enabled: bool, on_paused_changed: Option<OnPausedChangedCb>) {
        if let Ok(mut g) = self.inner.lock() {
            g.on_paused_changed = if enabled { on_paused_changed } else { None };
            if !enabled {
                g.pace = false;
                self.pace_cond.notify_all();
            }
        }
    }

    /// Requests the Chromecast player to stop (`requestPlayerStop`).
    pub fn request_player_stop(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.request_stop = true;
            g.msg_queue.push_back(QueueableMessages::Stop);
            self.state_changed_cond.notify_all();
        }
    }

    /// Returns the current [`States`] (`state`).
    pub fn state(&self) -> States {
        self.inner
            .lock()
            .map(|g| g.state)
            .unwrap_or(States::Dead)
    }

    /// Enables or disables stream pacing (`setPacing`).
    pub fn set_pacing(&self, do_pace: bool) {
        if let Ok(mut g) = self.inner.lock() {
            if g.pace != do_pace {
                g.pace = do_pace;
                self.pace_cond.notify_all();
            }
        }
    }

    /// Evaluates current pacing status (`pace`), returning one of `CC_PACE_*`.
    pub fn pace(&self) -> i32 {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return CC_PACE_ERR,
        };
        if g.interrupted {
            return CC_PACE_ERR;
        }
        if g.state.is_error() {
            return if g.retry_on_fail {
                CC_PACE_ERR_RETRY
            } else {
                CC_PACE_ERR
            };
        }
        if g.cc_eof || g.state == States::Stopped {
            return CC_PACE_OK_ENDED;
        }
        if g.pace {
            return CC_PACE_OK_WAIT;
        }
        CC_PACE_OK
    }

    /// Dispatches an input event from the demux filter (`sendInputEvent`).
    pub fn send_input_event(&self, event: CcInputEvent, arg: CcInputArg) {
        let cb_opt = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            match event {
                CcInputEvent::Eof => {
                    g.input_eof = arg.eof;
                }
                CcInputEvent::Retry => {
                    g.retry_on_fail = true;
                }
            }
            g.on_input_event.clone()
        };
        if let Some(cb) = cb_opt {
            cb(event, arg);
        }
    }

    /// Returns the elapsed pause duration as a `VlcTick` (`getPauseDelay`).
    pub fn get_pause_delay(&self) -> VlcTick {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        if !g.paused {
            return 0;
        }
        match g.pause_started_at {
            Some(started) => {
                let us = started.elapsed().as_micros();
                i64::try_from(us).unwrap_or(i64::MAX)
            }
            None => 0,
        }
    }

    /// Returns the local HTTP stream port (`getHttpStreamPort`).
    pub fn get_http_stream_port(&self) -> u32 {
        self.inner
            .lock()
            .map(|g| g.httpd.port.max(0) as u32)
            .unwrap_or(HTTP_PORT as u32)
    }

    /// Returns the local HTTP stream path (`getHttpStreamPath`).
    pub fn get_http_stream_path(&self) -> String {
        self.inner
            .lock()
            .map(|g| format!("{}/stream", g.httpd.root))
            .unwrap_or_else(|_| "/stream".to_string())
    }

    /// Returns the local HTTP artwork root path (`getHttpArtRoot`).
    pub fn get_http_art_root(&self) -> String {
        self.inner
            .lock()
            .map(|g| format!("{}/art", g.httpd.root))
            .unwrap_or_else(|_| "/art".to_string())
    }

    /// Returns the Chromecast device name (`getDeviceName`).
    pub fn get_device_name(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.device_name.clone())
            .unwrap_or_default()
    }

    /// Returns a snapshot descriptor of the common interface (`chromecast_common`).
    pub fn common_info(&self) -> ChromecastCommonInfo {
        ChromecastCommonInfo {
            shared_var_name: CC_SHARED_VAR_NAME,
            http_port: self.get_http_stream_port(),
            http_path: self.get_http_stream_path(),
            device_name: self.get_device_name(),
        }
    }

    /// Wakes up any waiting control/pacing threads (`interrupt_wake_up`).
    pub fn interrupt_wake_up(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.interrupted = true;
            g.pace = false;
            self.state_changed_cond.notify_all();
            self.pace_cond.notify_all();
        }
    }

    /// Preserves playback on teardown by disconnecting without stopping remote media (`preservePlaybackOnTeardown`).
    pub fn preserve_playback_on_teardown(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.request_stop = false;
            g.msg_queue.clear();
            if let Some(comm) = g.communication.as_mut() {
                comm.disconnect();
            }
        }
    }

    /// Re-initializes connection/session state (`reinit`).
    pub fn reinit(&self) {
        if let Ok(mut g) = self.inner.lock() {
            let port = g.httpd.port.max(0) as u32;
            let addr = g.device_addr.clone();
            let dport = g.device_port.max(0) as u32;
            let stream_path = format!("{}/stream", g.httpd.root);
            g.communication = Some(ChromecastCommunication::new(stream_path, port, addr, dport));
            g.app_transport_id.clear();
            g.media_session_id = 0;
            g.last_request_id = ChromecastCommunication::K_INVALID_ID;
            g.ping_retries_left = DEFAULT_PING_RETRIES;
            g.played_once = false;
            g.paused_once = false;
            g.cc_eof = false;
            Self::set_state_locked(&mut g, States::Authenticating, &self.state_changed_cond);
        }
    }

    /// Processes queued control messages (`handleMessages`). Returns `true` if handled cleanly.
    pub fn handle_messages(&self) -> bool {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        while let Some(msg) = g.msg_queue.pop_front() {
            match msg {
                QueueableMessages::Stop => {
                    self.do_stop_locked(&mut g);
                }
            }
        }
        true
    }

    /// Processes an incoming `CastMessage` (`processMessage`). Returns `true` to keep running.
    pub fn process_message(&self, msg: &CastMessage) -> bool {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };

        if msg.namespace == NAMESPACE_DEVICEAUTH {
            self.process_auth_message_locked(&mut g, msg);
            return !g.state.is_error();
        }

        let payload = msg.payload_utf8.as_deref().unwrap_or("");
        if msg.namespace == NAMESPACE_HEARTBEAT {
            self.process_heart_beat_message_locked(&mut g, msg, payload);
            return true;
        }
        if msg.namespace == NAMESPACE_RECEIVER {
            return self.process_receiver_message_locked(&mut g, msg, payload);
        }
        if msg.namespace == NAMESPACE_MEDIA {
            self.process_media_message_locked(&mut g, msg, payload);
            return true;
        }
        if msg.namespace == NAMESPACE_CONNECTION {
            self.process_connection_message_locked(&mut g, msg, payload);
            return !g.state.is_error();
        }

        true
    }

    /// Queues a control message (`queueMessage`).
    pub fn queue_message(&self, msg: QueueableMessages) {
        if let Ok(mut g) = self.inner.lock() {
            g.msg_queue.push_back(msg);
            self.state_changed_cond.notify_all();
        }
    }

    /// Updates paused state and sends PLAY/PAUSE to the Chromecast (`setPauseState`).
    pub fn set_pause_state(&self, paused: bool) {
        let paused_cb = {
            let mut g = match self.inner.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if g.paused == paused {
                return;
            }
            g.paused = paused;
            if paused {
                g.paused_once = true;
                g.pause_started_at = Some(Instant::now());
            } else {
                g.pause_started_at = None;
            }
            let transport_id = g.app_transport_id.clone();
            let session_id = g.media_session_id;
            if !transport_id.is_empty() && session_id != 0 {
                if let Some(comm) = g.communication.as_mut() {
                    let req = if paused {
                        comm.msg_player_pause(&transport_id, session_id)
                    } else {
                        comm.msg_player_play(&transport_id, session_id)
                    };
                    if req != ChromecastCommunication::K_INVALID_ID {
                        g.last_request_id = req;
                    }
                }
            }
            g.on_paused_changed.clone()
        };
        if let Some(cb) = paused_cb {
            cb(paused);
        }
    }

    /// Returns `true` if playback has finished (`isFinishedPlaying`).
    pub fn is_finished_playing(&self) -> bool {
        self.inner
            .lock()
            .map(|g| g.cc_eof || (g.played_once && matches!(g.state, States::Stopped | States::Ready)))
            .unwrap_or(true)
    }

    /// Returns `true` if the current state is an error state (`isStateError`).
    pub fn is_state_error(&self) -> bool {
        self.state().is_error()
    }

    /// Returns `true` if currently playing or buffering (`isStatePlaying`).
    pub fn is_state_playing(&self) -> bool {
        self.state().is_playing()
    }

    /// Returns `true` if the receiver application is ready (`isStateReady`).
    pub fn is_state_ready(&self) -> bool {
        self.state().is_ready()
    }

    /// Updates media metadata (`setMeta`).
    pub fn set_meta(&self, meta: Option<VlcMeta>) {
        if let Ok(mut g) = self.inner.lock() {
            g.meta = meta;
        }
    }

    /// Updates input media duration (`setInputLength`).
    pub fn set_input_length(&self, length: VlcTick) {
        if let Ok(mut g) = self.inner.lock() {
            g.input_length = length;
        }
    }

    /// Returns the estimated current playback timestamp in `VlcTick` (`getPlaybackTimestamp`).
    pub fn get_playback_timestamp(&self) -> VlcTick {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return VLC_TICK_INVALID,
        };
        if g.cc_time == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        g.cc_time
    }

    /// Returns normalized playback position in `[0.0, 1.0]` (`getPlaybackPosition`).
    pub fn get_playback_position(&self) -> f64 {
        let g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return 0.0,
        };
        if g.input_length <= VLC_TICK_0 || g.cc_time <= VLC_TICK_INVALID {
            return 0.0;
        }
        (g.cc_time as f64 / g.input_length as f64).clamp(0.0, 1.0)
    }

    /// Sets initial playback timestamp (`setInitialTime`).
    pub fn set_initial_time(&self, time: VlcTick) {
        if let Ok(mut g) = self.inner.lock() {
            g.cc_time = time;
            g.cc_time_date = time;
        }
    }

    /// Waits up to `timeout` for a state transition, returning the current state.
    pub fn wait_state_change(&self, expected_not: States, timeout: Duration) -> States {
        let mut g = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return States::Dead,
        };
        if g.state == expected_not && !g.interrupted {
            let (guard, _) = self
                .state_changed_cond
                .wait_timeout(g, timeout)
                .unwrap_or_else(|e| e.into_inner());
            g = guard;
        }
        g.state
    }

    /// Converts Chromecast seconds (`f64`) to VLC ticks (`timeCCToVLC`).
    pub fn time_cc_to_vlc(cc_time_sec: f64) -> VlcTick {
        if !cc_time_sec.is_finite() || cc_time_sec < 0.0 {
            return VLC_TICK_INVALID;
        }
        (cc_time_sec * CLOCK_FREQ as f64).round() as VlcTick
    }

    /// Converts VLC ticks to Chromecast seconds formatted as decimal string (`timeVLCToCC`).
    pub fn time_vlc_to_cc(time: VlcTick) -> String {
        if time <= VLC_TICK_INVALID {
            return "0.000".to_string();
        }
        format!("{:.3}", time as f64 / CLOCK_FREQ as f64)
    }

    fn set_state_locked(g: &mut IntfState, state: States, cond: &Condvar) {
        if g.state != state {
            g.state = state;
            cond.notify_all();
        }
    }

    fn try_load_locked(&self, g: &mut IntfState) {
        if !g.request_load || g.mime.is_empty() || !g.state.is_ready() {
            return;
        }
        let transport_id = g.app_transport_id.clone();
        if transport_id.is_empty() {
            return;
        }
        let mime = g.mime.clone();
        let meta = g.meta.clone();
        let input_length = g.input_length;
        if let Some(comm) = g.communication.as_mut() {
            let req = comm.msg_player_load(&transport_id, &mime, meta.as_ref(), input_length);
            if req != ChromecastCommunication::K_INVALID_ID {
                g.last_request_id = req;
                g.request_load = false;
                Self::set_state_locked(g, States::Loading, &self.state_changed_cond);
            }
        }
    }

    fn do_stop_locked(&self, g: &mut IntfState) {
        g.request_stop = false;
        let transport_id = g.app_transport_id.clone();
        let session_id = g.media_session_id;
        if !transport_id.is_empty() && session_id != 0 {
            if let Some(comm) = g.communication.as_mut() {
                let req = comm.msg_player_stop(&transport_id, session_id);
                if req != ChromecastCommunication::K_INVALID_ID {
                    g.last_request_id = req;
                    Self::set_state_locked(g, States::Stopping, &self.state_changed_cond);
                    return;
                }
            }
        }
        Self::set_state_locked(g, States::Stopped, &self.state_changed_cond);
    }

    fn process_auth_message_locked(&self, g: &mut IntfState, msg: &CastMessage) {
        // An auth response payload triggers transition to Connecting -> send CONNECT.
        if msg.payload_type == CastPayloadType::Binary && msg.payload_binary.is_some() {
            Self::set_state_locked(g, States::Connecting, &self.state_changed_cond);
            let connected = g
                .communication
                .as_mut()
                .map(|comm| {
                    comm.msg_connect(DEFAULT_CHOMECAST_RECEIVER)
                        != ChromecastCommunication::K_INVALID_ID
                })
                .unwrap_or(false);
            if connected {
                Self::set_state_locked(g, States::Connected, &self.state_changed_cond);
                let req = g
                    .communication
                    .as_mut()
                    .map(|comm| comm.msg_receiver_launch_app())
                    .unwrap_or(ChromecastCommunication::K_INVALID_ID);
                if req != ChromecastCommunication::K_INVALID_ID {
                    g.last_request_id = req;
                    Self::set_state_locked(g, States::Launching, &self.state_changed_cond);
                }
            }
        } else {
            Self::set_state_locked(g, States::Dead, &self.state_changed_cond);
        }
    }

    fn process_heart_beat_message_locked(
        &self,
        g: &mut IntfState,
        _msg: &CastMessage,
        payload: &str,
    ) {
        match extract_json_string(payload, "type").as_deref() {
            Some("PING") => {
                if let Some(comm) = g.communication.as_mut() {
                    let _ = comm.msg_pong();
                }
            }
            Some("PONG") => {
                g.ping_retries_left = DEFAULT_PING_RETRIES;
            }
            _ => {}
        }
    }

    fn process_receiver_message_locked(
        &self,
        g: &mut IntfState,
        _msg: &CastMessage,
        payload: &str,
    ) -> bool {
        let msg_type = extract_json_string(payload, "type");
        if msg_type.as_deref() == Some("RECEIVER_STATUS") {
            if extract_json_string(payload, "appId").as_deref() == Some(APP_ID) {
                if let Some(transport_id) = extract_json_string(payload, "transportId") {
                    let changed = g.app_transport_id != transport_id;
                    g.app_transport_id = transport_id.clone();
                    if changed {
                        if let Some(comm) = g.communication.as_mut() {
                            let _ = comm.msg_connect(&transport_id);
                        }
                    }
                    if !g.state.is_ready() {
                        Self::set_state_locked(g, States::Ready, &self.state_changed_cond);
                    }
                    self.try_load_locked(g);
                }
            } else if g.state == States::Launching {
                // App not yet listed; remain in Launching.
            } else if g.state.is_ready() {
                Self::set_state_locked(g, States::TakenOver, &self.state_changed_cond);
                return false;
            }
        } else if msg_type.as_deref() == Some("LAUNCH_ERROR") {
            Self::set_state_locked(g, States::Dead, &self.state_changed_cond);
            return false;
        }
        true
    }

    fn process_media_message_locked(
        &self,
        g: &mut IntfState,
        _msg: &CastMessage,
        payload: &str,
    ) {
        match extract_json_string(payload, "type").as_deref() {
            Some("MEDIA_STATUS") => {
                if let Some(session_id) = extract_json_i64(payload, "mediaSessionId") {
                    g.media_session_id = session_id;
                }
                if let Some(cur) = extract_json_f64(payload, "currentTime") {
                    g.cc_time = Self::time_cc_to_vlc(cur);
                    g.cc_time_date = g.cc_time;
                }
                match extract_json_string(payload, "playerState").as_deref() {
                    Some("PLAYING") => {
                        g.played_once = true;
                        g.paused = false;
                        g.pause_started_at = None;
                        Self::set_state_locked(g, States::Playing, &self.state_changed_cond);
                    }
                    Some("BUFFERING") => {
                        Self::set_state_locked(g, States::Buffering, &self.state_changed_cond);
                    }
                    Some("PAUSED") => {
                        g.paused = true;
                        g.paused_once = true;
                        if g.pause_started_at.is_none() {
                            g.pause_started_at = Some(Instant::now());
                        }
                        Self::set_state_locked(g, States::Paused, &self.state_changed_cond);
                    }
                    Some("IDLE") => {
                        if g.played_once
                            || extract_json_string(payload, "idleReason").as_deref()
                                == Some("FINISHED")
                        {
                            g.cc_eof = true;
                            Self::set_state_locked(g, States::Stopped, &self.state_changed_cond);
                        } else {
                            Self::set_state_locked(g, States::Ready, &self.state_changed_cond);
                        }
                    }
                    _ => {}
                }
            }
            Some("LOAD_FAILED") | Some("LOAD_CANCELLED") => {
                Self::set_state_locked(g, States::LoadFailed, &self.state_changed_cond);
            }
            Some("INVALID_REQUEST") => {
                Self::set_state_locked(g, States::LoadFailed, &self.state_changed_cond);
            }
            _ => {}
        }
    }

    fn process_connection_message_locked(
        &self,
        g: &mut IntfState,
        msg: &CastMessage,
        payload: &str,
    ) {
        if extract_json_string(payload, "type").as_deref() == Some("CLOSE") {
            if msg.source_id == g.app_transport_id {
                g.app_transport_id.clear();
                Self::set_state_locked(g, States::Connected, &self.state_changed_cond);
            } else {
                Self::set_state_locked(g, States::Dead, &self.state_changed_cond);
            }
        }
    }
}

fn encode_varint(out: &mut Vec<u8>, mut val: u64) {
    loop {
        let byte = (val & 0x7f) as u8;
        val >>= 7;
        if val == 0 {
            out.push(byte);
            break;
        } else {
            out.push(byte | 0x80);
        }
    }
}

fn encode_varint_field(out: &mut Vec<u8>, field_num: u32, val: u64) {
    encode_varint(out, ((field_num as u64) << 3) | 0);
    encode_varint(out, val);
}

fn encode_bytes_field(out: &mut Vec<u8>, field_num: u32, bytes: &[u8]) {
    encode_varint(out, ((field_num as u64) << 3) | 2);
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
        result |= ((byte & 0x7f) as u64) << shift;
        if (byte & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
    Err(VlcError::InvalidArg("truncated protobuf varint".into()))
}

fn decode_len_delimited<'a>(data: &'a [u8], pos: &mut usize) -> VlcResult<&'a [u8]> {
    let len = decode_varint(data, pos)? as usize;
    if *pos + len > data.len() {
        return Err(VlcError::InvalidArg(
            "truncated protobuf length-delimited field".into(),
        ));
    }
    let slice = &data[*pos..*pos + len];
    *pos += len;
    Ok(slice)
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn find_json_key_value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0usize;
    while let Some(rel_idx) = json[search_from..].find(&needle) {
        let after_key = search_from + rel_idx + needle.len();
        let rest = json[after_key..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            return Some(after_colon.trim_start());
        }
        search_from = after_key;
    }
    None
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let val = find_json_key_value(json, key)?;
    let rest = val.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => {
                let esc = chars.next()?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    None
}

fn extract_json_i64(json: &str, key: &str) -> Option<i64> {
    let val = find_json_key_value(json, key)?;
    let end = val
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(val.len());
    if end == 0 {
        return None;
    }
    val[..end].parse::<i64>().ok()
}

fn extract_json_f64(json: &str, key: &str) -> Option<f64> {
    let val = find_json_key_value(json, key)?;
    let end = val
        .find(|c: char| !c.is_ascii_digit() && c != '-' && c != '.' && c != 'e' && c != 'E' && c != '+')
        .unwrap_or(val.len());
    if end == 0 {
        return None;
    }
    val[..end].parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_state_predicates() {
        assert_eq!(PACKET_HEADER_LEN, 4);
        assert_eq!(CHROMECAST_CONTROL_PORT, 8009);
        assert_eq!(HTTP_PORT, 8010);
        assert_eq!(PACKET_MAX_LEN, 10 * 1024);
        assert_eq!(APP_ID, "CC1AD845");
        assert_eq!(DEFAULT_CHOMECAST_RECEIVER, "receiver-0");
        assert_eq!(NAMESPACE_MEDIA, "urn:x-cast:com.google.cast.media");

        assert!(States::Dead.is_error());
        assert!(States::LoadFailed.is_error());
        assert!(States::TakenOver.is_error());
        assert!(!States::Playing.is_error());

        assert!(States::Playing.is_playing());
        assert!(States::Paused.is_playing());
        assert!(States::Ready.is_ready());
        assert!(!States::Connecting.is_ready());
    }

    #[test]
    fn cast_message_framed_roundtrip() {
        let msg = CastMessage::new_string(
            NAMESPACE_HEARTBEAT,
            r#"{"type":"PING"}"#,
            DEFAULT_CHOMECAST_RECEIVER,
        );
        let framed = msg.encode_framed().expect("encode_framed should succeed");
        assert!(framed.len() > PACKET_HEADER_LEN);
        let header_len =
            u32::from_be_bytes([framed[0], framed[1], framed[2], framed[3]]) as usize;
        assert_eq!(header_len + PACKET_HEADER_LEN, framed.len());

        let decoded = CastMessage::decode_framed(&framed).expect("decode_framed should succeed");
        assert_eq!(decoded, msg);
    }

    #[test]
    fn communication_request_ids_and_media_load() {
        let mut comm = ChromecastCommunication::new("/chromecast/8010/stream", 8010, "192.168.1.50", 8009);
        assert_eq!(comm.get_server_base_url(), "http://127.0.0.1:8010");
        assert_eq!(comm.msg_ping(), 1);
        let launch_id = comm.msg_receiver_launch_app();
        let status_id = comm.msg_receiver_get_status();
        assert_ne!(launch_id, ChromecastCommunication::K_INVALID_ID);
        assert_eq!(status_id, launch_id + 1);

        let mut meta = VlcMeta::new();
        meta.set("title", "Sample \"Track\"");
        let load_id = comm.msg_player_load("transport-1", "video/mp4", Some(&meta), vlc_tick_from_sec(120));
        assert_ne!(load_id, ChromecastCommunication::K_INVALID_ID);

        comm.disconnect();
        assert_eq!(comm.msg_ping(), ChromecastCommunication::K_INVALID_ID);
    }

    #[test]
    fn intf_sys_state_transitions_and_time_conversions() {
        assert_eq!(IntfSys::time_cc_to_vlc(12.5), 12_500_000);
        assert_eq!(IntfSys::time_cc_to_vlc(-1.0), VLC_TICK_INVALID);
        assert_eq!(IntfSys::time_vlc_to_cc(12_500_000), "12.500");

        let intf = IntfSys::new(8010, "192.168.1.99", 8009);
        assert_eq!(intf.state(), States::Authenticating);
        intf.reinit();
        assert_eq!(intf.get_http_stream_port(), 8010);
        assert_eq!(intf.get_http_stream_path(), "/chromecast/8010/stream");

        // Auth response -> Launching
        let auth_msg = CastMessage::new_binary(
            NAMESPACE_DEVICEAUTH,
            vec![0x12, 0x02, 0x08, 0x00],
            DEFAULT_CHROMECAST_SENDER,
        );
        assert!(intf.process_message(&auth_msg));
        assert_eq!(intf.state(), States::Launching);

        // Receiver status with matching APP_ID -> Ready
        let recv_msg = CastMessage::new_string(
            NAMESPACE_RECEIVER,
            r#"{"type":"RECEIVER_STATUS","status":{"applications":[{"appId":"CC1AD845","transportId":"web-1"}]}}"#,
            DEFAULT_CHROMECAST_SENDER,
        );
        assert!(intf.process_message(&recv_msg));
        assert_eq!(intf.state(), States::Ready);

        // Media status PLAYING -> Playing + timestamp update
        let media_msg = CastMessage::new_string(
            NAMESPACE_MEDIA,
            r#"{"type":"MEDIA_STATUS","status":[{"mediaSessionId":42,"playerState":"PLAYING","currentTime":3.25}]}"#,
            DEFAULT_CHROMECAST_SENDER,
        );
        assert!(intf.process_message(&media_msg));
        assert_eq!(intf.state(), States::Playing);
        assert_eq!(intf.get_playback_timestamp(), 3_250_000);
        assert_eq!(intf.pace(), CC_PACE_OK);
    }
}
