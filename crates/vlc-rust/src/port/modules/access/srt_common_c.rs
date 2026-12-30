//! Pure-Rust port of `videolan/vlc` `modules/access/srt_common.c` (and its
//! companion declarations from `modules/access/srt_common.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2019, Haivision Systems Inc.
//! Author: Aaron Boxer <aaron.boxer@collabora.com>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// SRT query parameter name for latency (ms).
pub const SRT_PARAM_LATENCY: &str = "latency";
/// SRT query parameter name for encryption passphrase.
pub const SRT_PARAM_PASSPHRASE: &str = "passphrase";
/// SRT query parameter name for payload size (bytes).
pub const SRT_PARAM_PAYLOAD_SIZE: &str = "payload-size";
/// SRT query parameter name for bandwidth overhead limit (%).
pub const SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT: &str = "bandwidth-overhead-limit";
/// SRT parameter name for read/write chunk size (bytes).
pub const SRT_PARAM_CHUNK_SIZE: &str = "chunk-size";
/// SRT parameter name for poll timeout (ms).
pub const SRT_PARAM_POLL_TIMEOUT: &str = "poll-timeout";
/// SRT query parameter name for crypto key length (bytes).
pub const SRT_PARAM_KEY_LENGTH: &str = "key-length";
/// SRT query parameter name for stream ID.
pub const SRT_PARAM_STREAMID: &str = "streamid";
/// SRT query parameter name for connection mode (`caller` / `listener`).
pub const SRT_PARAM_MODE: &str = "mode";

/// Textual representation of caller mode.
pub const SRT_MODE_CALLER_TEXT: &str = "caller";
/// Textual representation of listener mode.
pub const SRT_MODE_LISTENER_TEXT: &str = "listener";

/// Default bandwidth overhead limit percentage (`SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT`).
pub const SRT_DEFAULT_BANDWIDTH_OVERHEAD_LIMIT: i32 = 25;
/// Default live payload size in libsrt (`SRT_LIVE_DEF_PLSIZE`).
pub const SRT_LIVE_DEF_PLSIZE: i32 = 1316;
/// Default live latency in ms in libsrt (`SRT_LIVE_DEF_LATENCY_MS`).
pub const SRT_LIVE_DEF_LATENCY_MS: i32 = 120;
/// Default chunk size (`SRT_DEFAULT_CHUNK_SIZE`).
pub const SRT_DEFAULT_CHUNK_SIZE: i32 = SRT_LIVE_DEF_PLSIZE;
/// Default SRT binding port (`SRT_DEFAULT_PORT`).
pub const SRT_DEFAULT_PORT: u16 = 9000;
/// Minimum chunks to attempt reading from libsrt (`SRT_MIN_CHUNKS_TRYREAD`).
pub const SRT_MIN_CHUNKS_TRYREAD: usize = 10;
/// Maximum chunks to attempt reading from libsrt (`SRT_MAX_CHUNKS_TRYREAD`).
pub const SRT_MAX_CHUNKS_TRYREAD: usize = 100;
/// Default poll timeout in ms (`-1` = infinite).
pub const SRT_DEFAULT_POLL_TIMEOUT: i32 = -1;
/// Default latency in ms (`SRT_DEFAULT_LATENCY`).
pub const SRT_DEFAULT_LATENCY: i32 = SRT_LIVE_DEF_LATENCY_MS;
/// Default payload size in bytes (`SRT_DEFAULT_PAYLOAD_SIZE`).
pub const SRT_DEFAULT_PAYLOAD_SIZE: i32 = SRT_LIVE_DEF_PLSIZE;
/// Default crypto key length in bytes (`SRT_DEFAULT_KEY_LENGTH`).
pub const SRT_DEFAULT_KEY_LENGTH: i32 = 16;

/// Supported SRT crypto key lengths in bytes (`srt_key_lengths`).
pub const SRT_KEY_LENGTHS: [i32; 3] = [16, 24, 32];
/// Display labels for supported crypto key lengths (`srt_key_length_names`).
pub const SRT_KEY_LENGTH_NAMES: [&str; 3] = ["16 bytes", "24 bytes", "32 bytes"];
/// Display labels for SRT connection modes (`srt_mode_names`).
pub const SRT_MODE_NAMES: [&str; 2] = [SRT_MODE_CALLER_TEXT, SRT_MODE_LISTENER_TEXT];

/// Maximum number of URL query parameters parsed by `srt_parse_url` (`local_params[32]`).
pub const SRT_MAX_URL_PARAMS: usize = 32;

/// SRT connection mode (`srt_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum SrtMode {
    #[default]
    Caller = 0,
    Listener = 1,
}

/// Default SRT connection mode (`SRT_DEFAULT_MODE`).
pub const SRT_DEFAULT_MODE: SrtMode = SrtMode::Caller;
/// Enum values corresponding to `SRT_MODE_NAMES` (`srt_mode_values`).
pub const SRT_MODE_VALUES: [SrtMode; 2] = [SrtMode::Caller, SrtMode::Listener];

/// Parsed SRT URL parameters (`srt_params_t`).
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

impl Default for SrtParams {
    fn default() -> Self {
        Self {
            latency: -1,
            passphrase: None,
            key_length: -1,
            payload_size: -1,
            bandwidth_overhead_limit: -1,
            streamid: None,
            mode: SrtMode::Caller,
        }
    }
}

/// Key/value pair produced by `srt_url_parse_query` (`parsed_param_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ParsedParam<'a> {
    pub key: &'a str,
    pub val: &'a str,
}

/// Find the first occurrence of `needle` in `s` and return the slice
/// immediately following it (mirrors C `find()`).
#[inline]
pub fn find_after(s: &str, needle: char) -> Option<&str> {
    s.split_once(needle).map(|(_, after)| after)
}

/// Parse a query string into key/value pairs (mirrors `srt_url_parse_query`).
///
/// Splits `query` on any character present in `delimiter`, skipping consecutive
/// delimiters just like `strtok_r`. Each token is checked for `'='`; only
/// tokens with both a non-empty key and a non-empty value are recorded, up to
/// `max_params` entries.
///
/// Returns `Err(-1)` if `query` is empty, or `Ok(params)` otherwise (`Ok(vec![])`
/// when `max_params == 0`).
pub fn srt_url_parse_query<'a>(
    query: &'a str,
    delimiter: &str,
    max_params: usize,
) -> Result<Vec<ParsedParam<'a>>, i32> {
    if query.is_empty() {
        return Err(-1);
    }
    if max_params == 0 {
        return Ok(Vec::new());
    }

    let delims: Vec<char> = delimiter.chars().collect();
    let mut parsed = Vec::new();

    for token in query.split(|c| delims.contains(&c)) {
        if parsed.len() >= max_params {
            break;
        }
        // `strtok_r` skips empty segments produced by consecutive delimiters.
        if token.is_empty() {
            continue;
        }
        if let Some((key, val)) = token.split_once('=') {
            if !key.is_empty() && !val.is_empty() {
                parsed.push(ParsedParam { key, val });
            }
        }
    }

    Ok(parsed)
}

/// C-compatible `atoi` helper: skips leading ASCII whitespace, accepts an
/// optional `+`/`-` sign, and parses consecutive base-10 digits.
fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut idx = 0;

    while idx < bytes.len() && matches!(bytes[idx], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        idx += 1;
    }

    let mut neg = false;
    if idx < bytes.len() {
        if bytes[idx] == b'-' {
            neg = true;
            idx += 1;
        } else if bytes[idx] == b'+' {
            idx += 1;
        }
    }

    let mut acc: i64 = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        let digit = (bytes[idx] - b'0') as i64;
        acc = acc.saturating_mul(10).saturating_add(digit);
        idx += 1;
    }

    let signed = if neg { acc.saturating_neg() } else { acc };
    signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Parse SRT parameters from a URL's query string (mirrors `srt_parse_url`).
///
/// Resets `params` to its unset sentinel defaults whenever `url` is non-empty,
/// then parses up to 32 `&`-separated query parameters after `'?'`.
/// Returns `true` if at least one valid `key=value` parameter was parsed,
/// `false` otherwise.
pub fn srt_parse_url(url: &str, params: &mut SrtParams) -> bool {
    if url.is_empty() {
        return false;
    }

    // Initialize params to unset defaults.
    *params = SrtParams::default();

    let mut rc = false;
    if let Some(query) = find_after(url, '?') {
        if let Ok(local_params) = srt_url_parse_query(query, "&", SRT_MAX_URL_PARAMS) {
            if !local_params.is_empty() {
                rc = true;
                for param in local_params {
                    let val = param.val;
                    match param.key {
                        SRT_PARAM_LATENCY => {
                            let temp = c_atoi(val);
                            if temp >= 0 {
                                params.latency = temp;
                            }
                        }
                        SRT_PARAM_PASSPHRASE => {
                            params.passphrase = Some(val.to_owned());
                        }
                        SRT_PARAM_STREAMID => {
                            params.streamid = Some(val.to_owned());
                        }
                        SRT_PARAM_PAYLOAD_SIZE => {
                            let temp = c_atoi(val);
                            if temp >= 0 {
                                params.payload_size = temp;
                            }
                        }
                        SRT_PARAM_KEY_LENGTH => {
                            let temp = c_atoi(val);
                            if temp == SRT_KEY_LENGTHS[0]
                                || temp == SRT_KEY_LENGTHS[1]
                                || temp == SRT_KEY_LENGTHS[2]
                            {
                                params.key_length = temp;
                            }
                        }
                        SRT_PARAM_BANDWIDTH_OVERHEAD_LIMIT => {
                            let temp = c_atoi(val);
                            if temp >= 0 {
                                params.bandwidth_overhead_limit = temp;
                            }
                        }
                        SRT_PARAM_MODE => {
                            if val == SRT_MODE_LISTENER_TEXT {
                                params.mode = SrtMode::Listener;
                            } else {
                                params.mode = SrtMode::Caller;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    rc
}

/// Opaque SRT socket descriptor (`SRTSOCKET`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SrtSocket(pub i32);

/// Sentinel invalid SRT socket (`SRT_INVALID_SOCK`).
pub const SRT_INVALID_SOCK: SrtSocket = SrtSocket(-1);

/// SRT socket option identifiers (`SRT_SOCKOPT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SrtSockOpt {
    Latency,
    Passphrase,
    PbKeyLen,
    PayloadSize,
    OverheadBw,
    StreamId,
    RcvSyn,
    SndSyn,
    Transtype,
    TlpktDrop,
    RcvLatency,
    PeerLatency,
    Custom(i32),
}

/// Typed SRT socket option value replacing `const void *optval, int optlen`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SrtOptValue {
    Int(i32),
    Bool(bool),
    Str(String),
    Bytes(Vec<u8>),
}

/// Abstraction over `srt_setsockopt` (`libsrt`) for safe pure-Rust execution.
pub trait SrtSocketOps {
    fn srt_setsockopt(
        &mut self,
        socket: SrtSocket,
        level: i32,
        opt: SrtSockOpt,
        optval: &SrtOptValue,
    ) -> Result<(), String>;
}

/// Error-logging sink representing `msg_Err(vlc_object_t *, ...)`.
pub trait VlcErrorSink {
    fn msg_err(&mut self, msg: &str);
}

impl VlcErrorSink for () {
    fn msg_err(&mut self, _msg: &str) {}
}

impl VlcErrorSink for Vec<String> {
    fn msg_err(&mut self, msg: &str) {
        self.push(msg.to_owned());
    }
}

/// Pure-Rust in-memory socket option store implementing [`SrtSocketOps`].
#[derive(Debug, Default)]
pub struct InMemorySrtSocketBackend {
    options: HashMap<(SrtSocket, SrtSockOpt), SrtOptValue>,
}

impl InMemorySrtSocketBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_option(&self, socket: SrtSocket, opt: SrtSockOpt) -> Option<&SrtOptValue> {
        self.options.get(&(socket, opt))
    }
}

impl SrtSocketOps for InMemorySrtSocketBackend {
    fn srt_setsockopt(
        &mut self,
        socket: SrtSocket,
        level: i32,
        opt: SrtSockOpt,
        optval: &SrtOptValue,
    ) -> Result<(), String> {
        if socket == SRT_INVALID_SOCK || socket.0 < 0 {
            return Err("invalid SRT socket".to_owned());
        }
        if level != 0 {
            return Err(format!("unsupported socket option level {level}"));
        }
        self.options.insert((socket, opt), optval.clone());
        Ok(())
    }
}

/// Set an SRT socket option and emit a VLC error log on failure (mirrors
/// `srt_set_socket_option`).
pub fn srt_set_socket_option<B: SrtSocketOps, L: VlcErrorSink>(
    obj: &mut L,
    backend: &mut B,
    srt_param: &str,
    u: SrtSocket,
    opt: SrtSockOpt,
    optval: &SrtOptValue,
) -> VlcResult<()> {
    match backend.srt_setsockopt(u, 0, opt, optval) {
        Ok(()) => Ok(()),
        Err(reason) => {
            let err_msg = format!("Failed to set socket option {srt_param} (reason: {reason})");
            obj.msg_err(&err_msg);
            Err(VlcError::Generic(err_msg))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_url_extracts_all_supported_params() {
        let mut params = SrtParams {
            latency: 999,
            passphrase: Some("stale".to_owned()),
            key_length: 32,
            payload_size: 500,
            bandwidth_overhead_limit: 50,
            streamid: Some("old".to_owned()),
            mode: SrtMode::Listener,
        };

        let url = "srt://127.0.0.1:9000?latency=200&passphrase=secretkey123&key-length=24&payload-size=1316&bandwidth-overhead-limit=30&streamid=#!::u=alice,m=publish&mode=listener";
        assert!(srt_parse_url(url, &mut params));
        assert_eq!(params.latency, 200);
        assert_eq!(params.passphrase.as_deref(), Some("secretkey123"));
        assert_eq!(params.key_length, 24);
        assert_eq!(params.payload_size, 1316);
        assert_eq!(params.bandwidth_overhead_limit, 30);
        assert_eq!(params.streamid.as_deref(), Some("#!::u=alice,m=publish"));
        assert_eq!(params.mode, SrtMode::Listener);
    }

    #[test]
    fn parse_url_validates_key_length_negatives_and_missing_query() {
        let mut params = SrtParams::default();

        // Empty query returns false and resets to defaults.
        assert!(!srt_parse_url("srt://example.com:9000?", &mut params));
        assert_eq!(params, SrtParams::default());

        // Unsupported key-length (12) and negative latency (-50) are ignored.
        let url = "srt://example.com:9000?latency=-50&key-length=12&mode=caller&unknown=1";
        assert!(srt_parse_url(url, &mut params));
        assert_eq!(params.latency, -1);
        assert_eq!(params.key_length, -1);
        assert_eq!(params.mode, SrtMode::Caller);

        // Empty URL returns false immediately.
        assert!(!srt_parse_url("", &mut params));
    }

    #[test]
    fn url_parse_query_handles_delimiters_empty_tokens_and_max_params() {
        assert_eq!(srt_url_parse_query("", "&", 32), Err(-1));
        assert_eq!(srt_url_parse_query("a=1&b=2", "&", 0), Ok(Vec::new()));

        let parsed = srt_url_parse_query("&&a=1&b=&=3&c=4=5&&d=6", "&", 2).unwrap();
        assert_eq!(
            parsed,
            vec![
                ParsedParam { key: "a", val: "1" },
                ParsedParam { key: "c", val: "4=5" },
            ]
        );
    }

    #[test]
    fn set_socket_option_records_value_and_logs_errors() {
        let mut backend = InMemorySrtSocketBackend::new();
        let mut errors = Vec::new();
        let sock = SrtSocket(7);

        let res = srt_set_socket_option(
            &mut errors,
            &mut backend,
            SRT_PARAM_LATENCY,
            sock,
            SrtSockOpt::Latency,
            &SrtOptValue::Int(120),
        );
        assert_eq!(res, Ok(()));
        assert!(errors.is_empty());
        assert_eq!(
            backend.get_option(sock, SrtSockOpt::Latency),
            Some(&SrtOptValue::Int(120))
        );

        let err_res = srt_set_socket_option(
            &mut errors,
            &mut backend,
            SRT_PARAM_PASSPHRASE,
            SRT_INVALID_SOCK,
            SrtSockOpt::Passphrase,
            &SrtOptValue::Str("secret".to_owned()),
        );
        assert!(matches!(err_res, Err(VlcError::Generic(_))));
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("Failed to set socket option passphrase"));
        assert!(errors[0].contains("invalid SRT socket"));
    }
}
