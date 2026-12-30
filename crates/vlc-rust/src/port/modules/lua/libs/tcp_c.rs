//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/tcp.c`.
//!
//! Upstream provenance: `modules/lua/libs/tcp.c` (~298 LOC), licensed under
//! LGPL-2.1-or-later / GPL-2.0-or-later (`Copyright (C) 2004-2006 VLC authors
//! and VideoLAN`, authors Laurent Aimar and Rémi Denis-Courmont).
//!
//! Implements SOCKS4/SOCKS5 negotiation and TCP connection setup (`net_ConnectTCP`)
//! using pure safe Rust `std::io` / `std::net` primitives.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};

use crate::prelude::*;

/// Default SOCKS proxy port when none is specified in the proxy string.
pub const DEFAULT_SOCKS_PORT: u16 = 1080;

/// SOCKS protocol version 4.
pub const SOCKS_VERSION_4: i32 = 4;

/// SOCKS protocol version 5.
pub const SOCKS_VERSION_5: i32 = 5;

/// SOCKS5 authentication method: no authentication required (`0x00`).
pub const SOCKS5_METHOD_NO_AUTH: u8 = 0x00;

/// SOCKS5 authentication method: username/password per RFC 1929 (`0x02`).
pub const SOCKS5_METHOD_USER_PASS: u8 = 0x02;

/// SOCKS5 username/password authentication success status (`0x00`).
pub const SOCKS5_AUTH_STATUS_OK: u8 = 0x00;

/// SOCKS4 command code: CONNECT (`0x01`).
pub const SOCKS4_CMD_CONNECT: u8 = 0x01;

/// SOCKS4 reply code: request granted (`90`).
pub const SOCKS4_CD_GRANTED: u8 = 90;

/// SOCKS5 command code: CONNECT (`0x01`).
pub const SOCKS5_CMD_CONNECT: u8 = 0x01;

/// SOCKS5 reply code: succeeded (`0x00`).
pub const SOCKS5_REP_SUCCEEDED: u8 = 0x00;

/// SOCKS5 address type: IPv4 (`0x01`).
pub const SOCKS5_ATYP_IPV4: u8 = 0x01;

/// SOCKS5 address type: domain name (`0x03`).
pub const SOCKS5_ATYP_DOMAIN: u8 = 0x03;

/// SOCKS5 address type: IPv6 (`0x04`).
pub const SOCKS5_ATYP_IPV6: u8 = 0x04;

/// Maximum username/password length in RFC 1929 and domain length in RFC 1928.
pub const MAX_SOCKS_FIELD_LEN: usize = 255;

/// Scratch buffer capacity mirroring `uint8_t buffer[128 + 2 * 256]`.
pub const SOCKS_BUFFER_SIZE: usize = 128 + 2 * 256;

/// Configuration variables inherited by `net_ConnectTCP` (`socks`, `socks-user`, `socks-pwd`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SocksConfig {
    /// SOCKS proxy specification (`host` or `host:port`), matching `"socks"`.
    pub proxy: Option<String>,
    /// Optional SOCKS5 username, matching `"socks-user"`.
    pub username: Option<String>,
    /// Optional SOCKS5 password, matching `"socks-pwd"`.
    pub password: Option<String>,
}

impl SocksConfig {
    /// Creates an empty configuration for direct TCP connections.
    pub fn direct() -> Self {
        Self::default()
    }

    /// Creates a configuration targeting the given SOCKS proxy without credentials.
    pub fn with_proxy(proxy: impl Into<String>) -> Self {
        Self {
            proxy: Some(proxy.into()),
            username: None,
            password: None,
        }
    }

    /// Creates a configuration targeting the given SOCKS proxy with credentials.
    pub fn with_proxy_auth(
        proxy: impl Into<String>,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            proxy: Some(proxy.into()),
            username: Some(username.into()),
            password: Some(password.into()),
        }
    }
}

/// Normalizes a SOCKS protocol version number to `4` or `5` (defaulting to `5`).
///
/// Mirrors lines 153-157 of `tcp.c`.
pub fn normalize_socks_version(socks_version: i32) -> i32 {
    if socks_version != SOCKS_VERSION_4 && socks_version != SOCKS_VERSION_5 {
        SOCKS_VERSION_5
    } else {
        socks_version
    }
}

/// Parses a leading decimal integer in the manner of C `atoi` and converts to `u16`.
fn parse_c_atoi_port(s: &str) -> u16 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let negative = match chars.peek() {
        Some('+') => {
            chars.next();
            false
        }
        Some('-') => {
            chars.next();
            true
        }
        _ => false,
    };

    let mut acc: i64 = 0;
    let mut has_digit = false;
    for c in chars {
        if let Some(d) = c.to_digit(10) {
            has_digit = true;
            acc = acc.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            break;
        }
    }

    if !has_digit {
        return 0;
    }
    let val = if negative { -acc } else { acc };
    (val as i32) as u16
}

/// Splits a `"socks"` proxy string into `(host, port)`, defaulting to [`DEFAULT_SOCKS_PORT`].
///
/// Mirrors `strchr(socks, ':')` / `atoi(p)` in `net_ConnectTCP`.
pub fn parse_socks_endpoint(socks: &str) -> (&str, u16) {
    match socks.split_once(':') {
        Some((host, port_str)) => (host, parse_c_atoi_port(port_str)),
        None => (socks, DEFAULT_SOCKS_PORT),
    }
}

/// Negotiate authentication with a SOCKS server (`SocksNegotiate`).
pub fn socks_negotiate<S: Read + Write>(
    stream: &mut S,
    socks_version: i32,
    socks_user: Option<&str>,
    socks_passwd: Option<&str>,
) -> VlcResult<()> {
    if socks_version != SOCKS_VERSION_5 {
        return Ok(());
    }

    let mut buffer = [0u8; SOCKS_BUFFER_SIZE];
    let mut b_auth = false;

    buffer[0] = socks_version as u8;
    let len = match (socks_user, socks_passwd) {
        (Some(_), Some(_)) => {
            buffer[1] = 2;
            buffer[2] = SOCKS5_METHOD_NO_AUTH;
            buffer[3] = SOCKS5_METHOD_USER_PASS;
            b_auth = true;
            4
        }
        _ => {
            buffer[1] = 1;
            buffer[2] = SOCKS5_METHOD_NO_AUTH;
            3
        }
    };

    stream
        .write_all(&buffer[..len])
        .map_err(|e| VlcError::Io(format!("socks negotiate write failed: {e}")))?;

    stream
        .read_exact(&mut buffer[..2])
        .map_err(|e| VlcError::Io(format!("socks negotiate read failed: {e}")))?;

    match buffer[1] {
        SOCKS5_METHOD_NO_AUTH => Ok(()),
        SOCKS5_METHOD_USER_PASS => {
            let (Some(user), Some(passwd)) = (socks_user, socks_passwd) else {
                return Err(VlcError::Generic(
                    "socks: server mandates authentication but a username and/or password was not supplied".into(),
                ));
            };

            let user_bytes = user.as_bytes();
            let pass_bytes = passwd.as_bytes();
            if user_bytes.len() > MAX_SOCKS_FIELD_LEN || pass_bytes.len() > MAX_SOCKS_FIELD_LEN {
                return Err(VlcError::Generic(
                    "socks: rejecting username and/or password due to violation of RFC1929 (longer than 255 bytes)".into(),
                ));
            }

            let user_len = user_bytes.len();
            let pass_len = pass_bytes.len();

            // Upstream `tcp.c` line 106 writes `i_socks_version` in `buffer[0]`.
            buffer[0] = socks_version as u8;
            buffer[1] = user_len as u8;
            buffer[2..2 + user_len].copy_from_slice(user_bytes);
            buffer[2 + user_len] = pass_len as u8;
            buffer[3 + user_len..3 + user_len + pass_len].copy_from_slice(pass_bytes);

            let auth_len = 3 + user_len + pass_len;
            stream
                .write_all(&buffer[..auth_len])
                .map_err(|e| VlcError::Io(format!("socks auth write failed: {e}")))?;

            stream
                .read_exact(&mut buffer[..2])
                .map_err(|e| VlcError::Io(format!("socks auth read failed: {e}")))?;

            if buffer[1] != SOCKS5_AUTH_STATUS_OK {
                return Err(VlcError::Generic("socks: authentication rejected".into()));
            }

            Ok(())
        }
        other => {
            if b_auth {
                Err(VlcError::Generic(format!(
                    "socks: unsupported authentication method {other:x}"
                )))
            } else {
                Err(VlcError::Generic("socks: authentication needed".into()))
            }
        }
    }
}

/// Resolves a hostname to its first IPv4 address for SOCKS4 CONNECT.
fn default_resolve_ipv4(host: &str) -> VlcResult<Ipv4Addr> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Ok(ip);
    }
    let addrs = (host, 0u16)
        .to_socket_addrs()
        .map_err(|e| VlcError::Io(format!("socks4 hostname resolution failed: {e}")))?;
    for addr in addrs {
        if let SocketAddr::V4(v4) = addr {
            return Ok(*v4.ip());
        }
    }
    Err(VlcError::NotFound(format!(
        "no IPv4 address resolved for host '{host}'"
    )))
}

/// Open a TCP connection using a SOCKS server (`SocksHandshakeTCP`, RFC 1928)
/// with a caller-supplied IPv4 resolver (used for SOCKS4).
pub fn socks_handshake_tcp_with_resolver<S, F>(
    stream: &mut S,
    socks_version: i32,
    user: Option<&str>,
    passwd: Option<&str>,
    host: &str,
    port: u16,
    resolve_ipv4: F,
) -> VlcResult<()>
where
    S: Read + Write,
    F: FnOnce(&str) -> VlcResult<Ipv4Addr>,
{
    let mut buffer = [0u8; SOCKS_BUFFER_SIZE];
    let version = normalize_socks_version(socks_version);

    if version == SOCKS_VERSION_5 {
        socks_negotiate(stream, version, user, passwd)?;
    }

    if version == SOCKS_VERSION_4 {
        let ip = resolve_ipv4(host)?;
        let port_be = port.to_be_bytes();

        buffer[0] = version as u8;
        buffer[1] = SOCKS4_CMD_CONNECT;
        buffer[2..4].copy_from_slice(&port_be);
        buffer[4..8].copy_from_slice(&ip.octets());
        buffer[8] = 0; // Empty user id

        stream
            .write_all(&buffer[..9])
            .map_err(|e| VlcError::Io(format!("socks4 connect write failed: {e}")))?;
        stream
            .read_exact(&mut buffer[..8])
            .map_err(|e| VlcError::Io(format!("socks4 connect read failed: {e}")))?;

        if buffer[1] != SOCKS4_CD_GRANTED {
            return Err(VlcError::Generic(format!(
                "socks4: connect rejected with code {}",
                buffer[1]
            )));
        }
    } else if version == SOCKS_VERSION_5 {
        let host_bytes = host.as_bytes();
        let hlen = host_bytes.len().min(MAX_SOCKS_FIELD_LEN);
        let port_be = port.to_be_bytes();

        buffer[0] = version as u8;
        buffer[1] = SOCKS5_CMD_CONNECT;
        buffer[2] = 0x00; // Reserved
        buffer[3] = SOCKS5_ATYP_DOMAIN;
        buffer[4] = hlen as u8;
        buffer[5..5 + hlen].copy_from_slice(&host_bytes[..hlen]);
        buffer[5 + hlen..7 + hlen].copy_from_slice(&port_be);

        let req_len = 5 + hlen + 2;
        stream
            .write_all(&buffer[..req_len])
            .map_err(|e| VlcError::Io(format!("socks5 connect write failed: {e}")))?;

        // Read the 5-byte response header: VER, REP, RSV, ATYP, and 1st payload/len byte.
        stream
            .read_exact(&mut buffer[..5])
            .map_err(|e| VlcError::Io(format!("socks5 connect header read failed: {e}")))?;

        if buffer[1] != SOCKS5_REP_SUCCEEDED {
            return Err(VlcError::Generic("socks: CONNECT request failed".into()));
        }

        let remaining = match buffer[3] {
            SOCKS5_ATYP_IPV4 => 4 - 1 + 2,
            SOCKS5_ATYP_DOMAIN => usize::from(buffer[4]) + 2,
            SOCKS5_ATYP_IPV6 => 16 - 1 + 2,
            other => {
                return Err(VlcError::Generic(format!(
                    "socks5: unsupported address type {other}"
                )));
            }
        };

        stream
            .read_exact(&mut buffer[..remaining])
            .map_err(|e| VlcError::Io(format!("socks5 connect tail read failed: {e}")))?;
    }

    Ok(())
}

/// Open a TCP connection using a SOCKS server (`SocksHandshakeTCP`, RFC 1928).
pub fn socks_handshake_tcp<S: Read + Write>(
    stream: &mut S,
    socks_version: i32,
    user: Option<&str>,
    passwd: Option<&str>,
    host: &str,
    port: u16,
) -> VlcResult<()> {
    socks_handshake_tcp_with_resolver(
        stream,
        socks_version,
        user,
        passwd,
        host,
        port,
        default_resolve_ipv4,
    )
}

/// Connects to `host:port` optionally tunneling through a SOCKS5 proxy (`net_ConnectTCP`)
/// using a caller-supplied transport connector.
pub fn connect_tcp_with<S, C>(
    config: &SocksConfig,
    host: &str,
    port: u16,
    connector: C,
) -> VlcResult<S>
where
    S: Read + Write,
    C: FnOnce(&str, u16) -> VlcResult<S>,
{
    if let Some(socks) = config.proxy.as_deref() {
        let (real_host, real_port) = parse_socks_endpoint(socks);
        let mut stream = connector(real_host, real_port)?;
        socks_handshake_tcp(
            &mut stream,
            SOCKS_VERSION_5,
            config.username.as_deref(),
            config.password.as_deref(),
            host,
            port,
        )?;
        Ok(stream)
    } else {
        connector(host, port)
    }
}

/// Connects a standard [`TcpStream`] to `host:port`, optionally via SOCKS5 (`net_ConnectTCP`).
pub fn net_connect_tcp(config: &SocksConfig, host: &str, port: u16) -> VlcResult<TcpStream> {
    connect_tcp_with(config, host, port, |target_host, target_port| {
        TcpStream::connect((target_host, target_port))
            .map_err(|e| VlcError::Io(format!("tcp connect to {target_host}:{target_port} failed: {e}")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct MockStream {
        rx: Cursor<Vec<u8>>,
        tx: Vec<u8>,
    }

    impl MockStream {
        fn new(response: Vec<u8>) -> Self {
            Self {
                rx: Cursor::new(response),
                tx: Vec::new(),
            }
        }
    }

    impl Read for MockStream {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.rx.read(buf)
        }
    }

    impl Write for MockStream {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.tx.write(buf)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn test_parse_socks_endpoint_and_version_normalization() {
        assert_eq!(parse_socks_endpoint("proxy.internal"), ("proxy.internal", 1080));
        assert_eq!(parse_socks_endpoint("127.0.0.1:9050"), ("127.0.0.1", 9050));
        assert_eq!(parse_socks_endpoint("127.0.0.1:invalid"), ("127.0.0.1", 0));
        assert_eq!(normalize_socks_version(4), SOCKS_VERSION_4);
        assert_eq!(normalize_socks_version(5), SOCKS_VERSION_5);
        assert_eq!(normalize_socks_version(99), SOCKS_VERSION_5);
    }

    #[test]
    fn test_socks5_handshake_with_auth_and_domain_reply() {
        // Greeting response: v5, user/pass (0x02)
        // Auth response: v5, status OK (0x00)
        // Connect response header: v5, rep=0, rsv=0, atyp=0x03 (domain), len=4
        // Connect response tail: "test" (4 bytes) + port 0x1F90 (2 bytes)
        let server_bytes = vec![
            5, 0x02,
            5, 0x00,
            5, 0x00, 0x00, 0x03, 4, b't', b'e', b's', b't', 0x1F, 0x90,
        ];
        let mut mock = MockStream::new(server_bytes);

        let res = socks_handshake_tcp(
            &mut mock,
            SOCKS_VERSION_5,
            Some("alice"),
            Some("secret"),
            "example.org",
            8080,
        );
        assert!(res.is_ok());

        let mut expected_tx = vec![
            5, 2, 0x00, 0x02, // greeting
            5, 5, b'a', b'l', b'i', b'c', b'e', 6, b's', b'e', b'c', b'r', b'e', b't', // auth
            5, 0x01, 0x00, 0x03, 11, // connect header
        ];
        expected_tx.extend_from_slice(b"example.org");
        expected_tx.extend_from_slice(&8080u16.to_be_bytes());
        assert_eq!(mock.tx, expected_tx);
    }

    #[test]
    fn test_socks5_rejects_oversized_rfc1929_credentials() {
        let mut mock = MockStream::new(vec![5, 0x02]);
        let long_user = "u".repeat(256);
        let err = socks_negotiate(&mut mock, SOCKS_VERSION_5, Some(&long_user), Some("pw"))
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn test_socks4_handshake_and_connect_tcp_with() {
        // SOCKS4 response: vn=0, cd=90 (granted), dstport=0, dstip=0
        let server_bytes = vec![0, 90, 0, 0, 0, 0, 0, 0];
        let mut mock = MockStream::new(server_bytes);

        socks_handshake_tcp_with_resolver(
            &mut mock,
            SOCKS_VERSION_4,
            None,
            None,
            "resolved.local",
            443,
            |_| Ok(Ipv4Addr::new(93, 184, 216, 34)),
        )
        .unwrap();

        assert_eq!(
            mock.tx,
            vec![4, 0x01, 0x01, 0xBB, 93, 184, 216, 34, 0]
        );

        // Verify connect_tcp_with routes through parsed proxy host/port.
        let cfg = SocksConfig::with_proxy("socks.local:1081");
        let mut dialed = None;
        let stream = connect_tcp_with(&cfg, "media.example", 554, |h, p| {
            dialed = Some((h.to_string(), p));
            Ok(MockStream::new(vec![
                5, 0x00, // no auth
                5, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0x02, 0x2A, // IPv4 reply
            ]))
        })
        .unwrap();
        assert_eq!(dialed, Some(("socks.local".to_string(), 1081)));
        assert!(!stream.tx.is_empty());
    }
}
