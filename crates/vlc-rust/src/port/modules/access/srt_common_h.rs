//! Pure-Rust port of `videolan/vlc` `modules/access/srt_common.h`.
//!
//! Upstream provenance:
//! - Source: `modules/access/srt_common.h` (and query-parsing contract from `srt_common.c`)
//! - Copyright (C) 2019, Haivision Systems Inc.
//! - Author: Aaron Boxer <aaron.boxer@collabora.com>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Default live payload size defined internally by libsrt (`SRT_LIVE_DEF_PLSIZE`).
pub const SRT_LIVE_DEF_PLSIZE: i32 = 1316;

/// Default live latency in milliseconds defined internally by libsrt (`SRT_LIVE_DEF_LATENCY_MS`).
pub const SRT_LIVE_DEF_LATENCY_MS: i32 = 120;

// SRT parameter names
pub const SRT_PARAM_LATENCY: &str = "latency";
pub const SRT_PARAM_PASSPHRASE: &str = "passphrase";
pub const SRT_PARAM_PAYLOAD_SIZE: &str = "payload-size";
pub const SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT: &str = "bandwidth-overhead-limit";
pub const SRT_PARAM_CHUNK_SIZE: &str = "chunk-size";
pub const SRT_PARAM_POLL_TIMEOUT: &str = "poll-timeout";
pub const SRT_PARAM_KEY_LENGTH: &str = "key-length";
pub const SRT_PARAM_STREAMID: &str = "streamid";
pub const SRT_PARAM_MODE: &str = "mode";

// SRT mode strings
pub const SRT_MODE_CALLER_TEXT: &str = "caller";
pub const SRT_MODE_LISTENER_TEXT: &str = "listener";

/// SRT connection mode (`enum srt_mode` / `srt_mode_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrtMode {
    #[default]
    Caller = 0,
    Listener = 1,
}

pub type srt_mode_t = SrtMode;
pub const SRT_MODE_CALLER: SrtMode = SrtMode::Caller;
pub const SRT_MODE_LISTENER: SrtMode = SrtMode::Listener;

impl SrtMode {
    /// Returns the canonical VLC parameter text for this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Caller => SRT_MODE_CALLER_TEXT,
            Self::Listener => SRT_MODE_LISTENER_TEXT,
        }
    }
}

impl fmt::Display for SrtMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SrtMode {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            SRT_MODE_CALLER_TEXT => Ok(Self::Caller),
            SRT_MODE_LISTENER_TEXT => Ok(Self::Listener),
            other => Err(VlcError::InvalidArg(format!("unknown SRT mode: {other}"))),
        }
    }
}

// Defaults and option ranges
pub const SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT: i32 = 25;
/// libsrt defines default packet size as 1316 internally so the SRT module takes the same value.
pub const SRT_DEFAULT_CHUNK_SIZE: i32 = SRT_LIVE_DEF_PLSIZE;
/// libsrt tutorial uses 9000 as a default binding port.
pub const SRT_DEFAULT_PORT: i32 = 9000;
/// Minimum chunks to allow reading at a time from libsrt.
pub const SRT_MIN_CHUNKS_TRYREAD: i32 = 10;
/// Maximum chunks to allow reading at a time from libsrt.
pub const SRT_MAX_CHUNKS_TRYREAD: i32 = 100;
/// The default poll timeout is -1 (infinite).
pub const SRT_DEFAULT_POLL_TIMEOUT: i32 = -1;
/// The default latency which the SRT library uses internally.
pub const SRT_DEFAULT_LATENCY: i32 = SRT_LIVE_DEF_LATENCY_MS;
pub const SRT_DEFAULT_PAYLOAD_SIZE: i32 = SRT_LIVE_DEF_PLSIZE;

/// Crypto key length label in bytes.
pub const SRT_KEY_LENGTH_TEXT: &str = "Crypto key length in bytes";
pub const SRT_DEFAULT_KEY_LENGTH: i32 = 16;

pub const SRT_KEY_LENGTHS: [i32; 3] = [16, 24, 32];
pub const SRT_KEY_LENGTH_NAMES: [&str; 3] = ["16 bytes", "24 bytes", "32 bytes"];
pub const srt_key_lengths: [i32; 3] = SRT_KEY_LENGTHS;
pub const srt_key_length_names: [&str; 3] = SRT_KEY_LENGTH_NAMES;

/// SRT mode option label.
pub const SRT_MODE_TEXT: &str = "SRT mode";
pub const SRT_DEFAULT_MODE: SrtMode = SrtMode::Caller;

pub const SRT_MODE_NAMES: [&str; 2] = [SRT_MODE_CALLER_TEXT, SRT_MODE_LISTENER_TEXT];
pub const SRT_MODE_VALUES: [i32; 2] = [SrtMode::Caller as i32, SrtMode::Listener as i32];
pub const srt_mode_names: [&str; 2] = SRT_MODE_NAMES;
pub const srt_mode_values: [i32; 2] = SRT_MODE_VALUES;

/// Maximum query parameters parsed by `srt_parse_url` (matches `local_params[32]`).
const SRT_MAX_URL_PARAMS: usize = 32;

/// Parsed SRT URL parameters (`struct srt_params` / `srt_params_t`).
///
/// Unspecified numeric fields are represented as `-1` and unspecified strings as `None`,
/// matching upstream initialization in `srt_parse_url`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SrtParams {
    pub latency: i32,
    pub passphrase: Option<String>,
    pub key_length: i32,
    pub payload_size: i32,
    pub bandwidth_overhead_limit: i32,
    pub streamid: Option<String>,
    pub mode: SrtMode,
}

pub type srt_params_t = SrtParams;

impl Default for SrtParams {
    fn default() -> Self {
        Self {
            latency: -1,
            passphrase: None,
            key_length: -1,
            payload_size: -1,
            bandwidth_overhead_limit: -1,
            streamid: None,
            mode: SRT_DEFAULT_MODE,
        }
    }
}

impl SrtParams {
    /// Creates an `SrtParams` populated with VLC/libsrt module defaults.
    pub fn with_module_defaults() -> Self {
        Self {
            latency: SRT_DEFAULT_LATENCY,
            passphrase: None,
            key_length: SRT_DEFAULT_KEY_LENGTH,
            payload_size: SRT_DEFAULT_PAYLOAD_SIZE,
            bandwidth_overhead_limit: SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT,
            streamid: None,
            mode: SRT_DEFAULT_MODE,
        }
    }
}

/// Checks whether a key length in bytes is one of the allowed AES key sizes (`16`, `24`, `32`).
pub const fn is_valid_srt_key_length(len: i32) -> bool {
    len == SRT_KEY_LENGTHS[0] || len == SRT_KEY_LENGTHS[1] || len == SRT_KEY_LENGTHS[2]
}

/// Parses an SRT URL's query parameters into `params`.
///
/// Mirrors `bool srt_parse_url(char* url, srt_params_t* params)`:
/// - Initializes `params` to unset sentinels (`-1` / `None` / `SrtMode::Caller`).
/// - Extracts key/value pairs after `'?'` delimited by `'&'` (up to 32 pairs).
/// - Returns `true` if at least one valid `key=value` parameter was parsed.
pub fn srt_parse_url(url: &str, params: &mut SrtParams) -> bool {
    if url.is_empty() {
        return false;
    }

    *params = SrtParams::default();

    let Some((_, query)) = url.split_once('?') else {
        return false;
    };
    if query.is_empty() {
        return false;
    }

    let mut parsed_count = 0usize;
    for token in query.split('&').filter(|t| !t.is_empty()) {
        if parsed_count >= SRT_MAX_URL_PARAMS {
            break;
        }
        let Some((key, val)) = token.split_once('=') else {
            continue;
        };
        if key.is_empty() || val.is_empty() {
            continue;
        }
        parsed_count += 1;

        match key {
            SRT_PARAM_LATENCY => {
                if let Ok(temp) = val.parse::<i32>() {
                    if temp >= 0 {
                        params.latency = temp;
                    }
                }
            }
            SRT_PARAM_PASSPHRASE => {
                params.passphrase = Some(val.to_owned());
            }
            SRT_PARAM_STREAMID => {
                params.streamid = Some(val.to_owned());
            }
            SRT_PARAM_PAYLOAD_SIZE => {
                if let Ok(temp) = val.parse::<i32>() {
                    if temp >= 0 {
                        params.payload_size = temp;
                    }
                }
            }
            SRT_PARAM_KEY_LENGTH => {
                if let Ok(temp) = val.parse::<i32>() {
                    if is_valid_srt_key_length(temp) {
                        params.key_length = temp;
                    }
                }
            }
            SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT => {
                if let Ok(temp) = val.parse::<i32>() {
                    if temp >= 0 {
                        params.bandwidth_overhead_limit = temp;
                    }
                }
            }
            SRT_PARAM_MODE => {
                params.mode = if val == SRT_MODE_LISTENER_TEXT {
                    SrtMode::Listener
                } else {
                    SrtMode::Caller
                };
            }
            _ => {}
        }
    }

    parsed_count > 0
}

/// Opaque SRT socket handle (`SRTSOCKET`).
pub type SrtSocket = i32;
pub type SRTSOCKET = SrtSocket;

/// Typed representation of SRT socket options (`SRT_SOCKOPT`) used by VLC SRT modules.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SrtSockOpt {
    Latency,
    RcvLatency,
    PeerLatency,
    Passphrase,
    PbKeyLen,
    PayloadSize,
    OheadBw,
    StreamId,
    TsbpdMode,
    RcvSyn,
    SndSyn,
    Custom(i32),
}

pub type SRT_SOCKOPT = SrtSockOpt;

/// Typed socket option value passed to [`srt_set_socket_option`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SrtSockOptValue {
    Int(i32),
    Bool(bool),
    Str(String),
    Bytes(Vec<u8>),
}

/// Abstraction over a concrete SRT socket backend for setting `SRT_SOCKOPT` values.
pub trait SrtSocketBackend {
    fn set_sock_opt(
        &mut self,
        socket: SrtSocket,
        opt: SrtSockOpt,
        value: &SrtSockOptValue,
    ) -> Result<(), String>;
}

/// Sets a socket option on `socket`, returning a formatted `VlcError::Io` on failure.
///
/// Mirrors `int srt_set_socket_option(vlc_object_t *this, const char *srt_param,
/// SRTSOCKET u, SRT_SOCKOPT opt, const void *optval, int optlen)`.
pub fn srt_set_socket_option<B: SrtSocketBackend>(
    backend: &mut B,
    srt_param: &str,
    socket: SrtSocket,
    opt: SrtSockOpt,
    optval: &SrtSockOptValue,
) -> VlcResult<()> {
    backend.set_sock_opt(socket, opt, optval).map_err(|reason| {
        VlcError::Io(format!(
            "Failed to set socket option {srt_param} (reason: {reason})"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_defaults_match_upstream() {
        assert_eq!(SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT, 25);
        assert_eq!(SRT_DEFAULT_CHUNK_SIZE, 1316);
        assert_eq!(SRT_DEFAULT_PAYLOAD_SIZE, 1316);
        assert_eq!(SRT_DEFAULT_PORT, 9000);
        assert_eq!(SRT_MIN_CHUNKS_TRYREAD, 10);
        assert_eq!(SRT_MAX_CHUNKS_TRYREAD, 100);
        assert_eq!(SRT_DEFAULT_POLL_TIMEOUT, -1);
        assert_eq!(SRT_DEFAULT_LATENCY, SRT_LIVE_DEF_LATENCY_MS);
        assert_eq!(SRT_DEFAULT_KEY_LENGTH, 16);
        assert_eq!(srt_key_lengths, [16, 24, 32]);
        assert_eq!(srt_key_length_names, ["16 bytes", "24 bytes", "32 bytes"]);
        assert_eq!(srt_mode_names, ["caller", "listener"]);
        assert_eq!(srt_mode_values, [0, 1]);
        assert_eq!(SRT_DEFAULT_MODE, SrtMode::Caller);
    }

    #[test]
    fn parse_url_extracts_all_supported_params() {
        let mut params = SrtParams::with_module_defaults();
        let ok = srt_parse_url(
            "srt://127.0.0.1:9000?latency=250&passphrase=topsecret&key-length=24&payload-size=1316&bandwidth-overhead-limit=30&streamid=live/cam1&mode=listener",
            &mut params,
        );
        assert!(ok);
        assert_eq!(params.latency, 250);
        assert_eq!(params.passphrase.as_deref(), Some("topsecret"));
        assert_eq!(params.key_length, 24);
        assert_eq!(params.payload_size, 1316);
        assert_eq!(params.bandwidth_overhead_limit, 30);
        assert_eq!(params.streamid.as_deref(), Some("live/cam1"));
        assert_eq!(params.mode, SrtMode::Listener);
    }

    #[test]
    fn parse_url_rejects_invalid_and_preserves_unset_sentinels() {
        let mut params = SrtParams::with_module_defaults();
        assert!(!srt_parse_url("", &mut params));
        assert!(!srt_parse_url("srt://example.com:9000", &mut params));
        assert_eq!(params, SrtParams::default());

        assert!(!srt_parse_url("srt://example.com:9000?", &mut params));

        let ok = srt_parse_url(
            "srt://example.com:9000?latency=-5&key-length=20&mode=unknown&=bad&empty=",
            &mut params,
        );
        assert!(ok);
        assert_eq!(params.latency, -1);
        assert_eq!(params.key_length, -1);
        assert_eq!(params.mode, SrtMode::Caller);
    }

    #[test]
    fn set_socket_option_forwards_and_formats_errors() {
        struct MockBackend {
            recorded: Vec<(SrtSocket, SrtSockOpt, SrtSockOptValue)>,
            fail_next: bool,
        }

        impl SrtSocketBackend for MockBackend {
            fn set_sock_opt(
                &mut self,
                socket: SrtSocket,
                opt: SrtSockOpt,
                value: &SrtSockOptValue,
            ) -> Result<(), String> {
                if self.fail_next {
                    return Err("invalid socket".to_owned());
                }
                self.recorded.push((socket, opt, value.clone()));
                Ok(())
            }
        }

        let mut backend = MockBackend {
            recorded: Vec::new(),
            fail_next: false,
        };
        assert!(
            srt_set_socket_option(
                &mut backend,
                SRT_PARAM_LATENCY,
                42,
                SrtSockOpt::Latency,
                &SrtSockOptValue::Int(200),
            )
            .is_ok()
        );
        assert_eq!(backend.recorded.len(), 1);
        assert_eq!(
            backend.recorded[0],
            (42, SrtSockOpt::Latency, SrtSockOptValue::Int(200))
        );

        backend.fail_next = true;
        let err = srt_set_socket_option(
            &mut backend,
            SRT_PARAM_PASSPHRASE,
            42,
            SrtSockOpt::Passphrase,
            &SrtSockOptValue::Str("secret".to_owned()),
        )
        .unwrap_err();
        assert_eq!(
            err,
            VlcError::Io(
                "Failed to set socket option passphrase (reason: invalid socket)".to_owned()
            )
        );
    }
}
