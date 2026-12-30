//! Pure-Rust port of `videolan/vlc` `modules/access/sftp.c` (SFTP input module).
//!
//! Upstream provenance: `modules/access/sftp.c`
//! Copyright (C) 2009 VLC authors and VideoLAN
//! Authors: Rémi Duraffort <ivoire@videolan.org>, Petri Hintukainen <phintuka@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::prelude::*;

/// Module metadata constants mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const SFTP_MODULE_SHORTNAME: &str = "SFTP";
pub const SFTP_MODULE_DESCRIPTION: &str = "SFTP input";
pub const SFTP_MODULE_CAPABILITY: &str = "access";
pub const SFTP_MODULE_SCORE: i32 = 0;
pub const SFTP_MODULE_SHORTCUT: &str = "sftp";

/// Configuration option keys and defaults from `sftp.c`.
pub const CFG_SFTP_PORT: &str = "sftp-port";
pub const CFG_SFTP_USER: &str = "sftp-user";
pub const CFG_SFTP_PWD: &str = "sftp-pwd";
pub const CFG_SFTP_PRIVATEKEY: &str = "sftp-privatekey";
pub const CFG_NETWORK_CACHING: &str = "network-caching";

pub const DEFAULT_SFTP_PORT: u16 = 22;
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

/// Option UI strings from `sftp.c`.
pub const PORT_TEXT: &str = "SFTP port";
pub const PORT_LONGTEXT: &str = "SFTP port number to use on the server";
pub const USER_TEXT: &str = "Username";
pub const USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";
pub const PASS_TEXT: &str = "Password";
pub const PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";
pub const PRIVATEKEY_TEXT: &str = "Private key file";
pub const PRIVATEKEY_LONGTEXT: &str =
    "Private-key file used for SSH public key authentication. Public-key file is assumed to be in the same directory with '.pub' appended. If unset, standard key paths will be attempted (e.g. '~/.ssh/id_rsa').";

/// Standard key algorithms tried when `sftp-privatekey` is unset (`defaultkeys` in `sftp.c`).
pub const DEFAULT_KEY_TYPES: [&str; 4] = ["rsa", "ed25519", "ecdsa", "dsa"];

/// Fixed path / filename buffer limit used in `Open` (realpath) and `DirRead` (`i_size = 1024`).
pub const SFTP_PATH_BUFFER_LEN: usize = 1024;

/// POSIX-style directory bit (`LIBSSH2_SFTP_S_IFMT` / `LIBSSH2_SFTP_S_IFDIR`).
pub const SFTP_S_IFMT: u32 = 0o170000;
pub const SFTP_S_IFDIR: u32 = 0o040000;
pub const SFTP_S_IFREG: u32 = 0o100000;

/// SFTP open flags (`LIBSSH2_FXF_READ`).
pub const SFTP_FXF_READ: u32 = 0x0000_0001;

/// Configuration options passed into the SFTP access module (`var_Inherit*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SftpConfig {
    pub port: u16,
    pub user: Option<String>,
    pub password: Option<String>,
    pub private_key_path: Option<String>,
    pub network_caching_ms: i64,
    pub home_dir: Option<String>,
}

impl Default for SftpConfig {
    fn default() -> Self {
        Self {
            port: DEFAULT_SFTP_PORT,
            user: None,
            password: None,
            private_key_path: None,
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
            home_dir: None,
        }
    }
}

/// SSH host key algorithm (`LIBSSH2_HOSTKEY_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HostKeyType {
    Rsa,
    Dss,
    Ecdsa256,
    Ecdsa384,
    Ecdsa521,
    Ed25519,
    Unknown(i32),
}

/// Known-hosts key algorithm (`LIBSSH2_KNOWNHOST_KEY_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KnownHostKeyAlgo {
    SshRsa,
    SshDss,
    Ecdsa256,
    Ecdsa384,
    Ecdsa521,
    Ed25519,
}

impl HostKeyType {
    /// Maps a session host-key type to its `known_hosts` algorithm, matching `Open` in `sftp.c`.
    pub fn to_knownhost_algo(self) -> VlcResult<KnownHostKeyAlgo> {
        match self {
            Self::Rsa => Ok(KnownHostKeyAlgo::SshRsa),
            Self::Dss => Ok(KnownHostKeyAlgo::SshDss),
            Self::Ecdsa256 => Ok(KnownHostKeyAlgo::Ecdsa256),
            Self::Ecdsa384 => Ok(KnownHostKeyAlgo::Ecdsa384),
            Self::Ecdsa521 => Ok(KnownHostKeyAlgo::Ecdsa521),
            Self::Ed25519 => Ok(KnownHostKeyAlgo::Ed25519),
            Self::Unknown(code) => Err(VlcError::Unsupported(format!(
                "Host uses unrecognized session-key algorithm ({code})"
            ))),
        }
    }
}

/// Result of `libssh2_knownhost_checkp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KnownHostCheckResult {
    Failure,
    NotFound,
    Match,
    Mismatch,
}

/// SFTP file attributes (`LIBSSH2_SFTP_ATTRIBUTES`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SftpAttributes {
    pub filesize: u64,
    pub mtime: u64,
    pub permissions: u32,
}

impl SftpAttributes {
    /// Mirrors `LIBSSH2_SFTP_S_ISDIR(attributes.permissions)`.
    pub const fn is_dir(&self) -> bool {
        (self.permissions & SFTP_S_IFMT) == SFTP_S_IFDIR
    }
}

/// Directory entry type (`ITEM_TYPE_DIRECTORY` vs `ITEM_TYPE_FILE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SftpItemType {
    File,
    Directory,
}

/// Directory item emitted by `DirRead` (mirrors `vlc_readdir_helper_additem` + `input_item_AddStat`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SftpDirEntry {
    pub name: String,
    pub uri: String,
    pub item_type: SftpItemType,
    pub is_net: bool,
    pub mtime: u64,
    pub size: u64,
}

impl SftpDirEntry {
    /// Converts this entry's stats into `VlcMeta` (`"mtime"`, `"size"`).
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("title", &self.name);
        meta.set("url", &self.uri);
        meta.set("mtime", self.mtime.to_string());
        meta.set("size", self.size.to_string());
        meta
    }
}

/// Stream control queries handled by `Control` in `sftp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Stream control response values.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

impl StreamControlResponse {
    /// Converts the response into a `VlcValue` where representable.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Bool(b) => VlcValue::Bool(*b),
            Self::Size(s) => VlcValue::Int((*s).min(i64::MAX as u64) as i64),
            Self::PtsDelay(t) => VlcValue::Int(*t),
            Self::Ack => VlcValue::Void,
        }
    }
}

/// Parsed representation of an SFTP URL (`vlc_url_t` + `p_access->psz_location`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SftpUrl {
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    pub raw_path: Option<String>,
    pub decoded_path: Option<String>,
    pub location: String,
}

impl SftpUrl {
    /// Parses an `sftp://` URL in the spirit of `vlc_UrlParseFixup` + `vlc_uri_decode_duplicate`.
    pub fn parse(url: &str) -> VlcResult<Self> {
        let rest = url
            .strip_prefix("sftp://")
            .ok_or_else(|| VlcError::InvalidArg(format!("missing sftp:// scheme in {url}")))?;

        let location = rest.to_string();

        // Split authority from path (strip query/fragment if present for clean path extraction).
        let (authority, raw_path) = match rest.find('/') {
            Some(idx) => {
                let auth = &rest[..idx];
                let path_part = &rest[idx..];
                let path_no_qf = path_part.split(['?', '#']).next().unwrap_or(path_part);
                (auth, Some(path_no_qf.to_string()))
            }
            None => {
                let auth = rest.split(['?', '#']).next().unwrap_or(rest);
                (auth, None)
            }
        };

        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((ui, hp)) => (Some(ui), hp),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(ui) => match ui.split_once(':') {
                Some((u, p)) => (
                    uri_decode(u),
                    uri_decode(p),
                ),
                None => (uri_decode(ui), None),
            },
            None => (None, None),
        };

        let (host, port) = parse_host_port(hostport)?;
        if host.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "Unable to extract host from {url}"
            )));
        }

        let decoded_path = match &raw_path {
            Some(p) => Some(
                uri_decode(p)
                    .ok_or_else(|| VlcError::InvalidArg(format!("invalid URI encoding in {p}")))?,
            ),
            None => None,
        };

        Ok(Self {
            username,
            password,
            host,
            port,
            raw_path,
            decoded_path,
            location,
        })
    }
}

fn parse_host_port(hostport: &str) -> VlcResult<(String, u16)> {
    if hostport.starts_with('[') {
        let close = hostport
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".into()))?;
        let host = hostport[1..close].to_string();
        let tail = &hostport[close + 1..];
        let port = if let Some(p_str) = tail.strip_prefix(':') {
            parse_port_num(p_str)?
        } else if tail.is_empty() {
            0
        } else {
            return Err(VlcError::InvalidArg(format!("invalid hostport {hostport}")));
        };
        Ok((host, port))
    } else if let Some((h, p_str)) = hostport.rsplit_once(':') {
        let port = parse_port_num(p_str)?;
        Ok((h.to_string(), port))
    } else {
        Ok((hostport.to_string(), 0))
    }
}

fn parse_port_num(p_str: &str) -> VlcResult<u16> {
    if p_str.is_empty() {
        return Ok(0);
    }
    let port: u16 = p_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port '{p_str}'")))?;
    Ok(port)
}

/// Percent-decodes a URI component (`vlc_uri_decode_duplicate`), rejecting embedded NUL bytes.
pub fn uri_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                let decoded = (hi << 4) | lo;
                if decoded == 0 {
                    return None;
                }
                out.push(decoded);
                i += 3;
                continue;
            }
        }
        if bytes[i] == 0 {
            return None;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Percent-encodes a single path segment (`vlc_uri_encode` for directory entry names in `DirRead`).
pub fn uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if is_uri_unreserved(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_char(b >> 4));
            out.push(hex_char(b & 0x0F));
        }
    }
    out
}

/// Percent-encodes a POSIX path while preserving `/` separators (`vlc_path2uri(path, "sftp")` suffix).
pub fn path_to_sftp_uri_suffix(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for &b in path.as_bytes() {
        if b == b'/' || is_uri_unreserved(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_char(b >> 4));
            out.push(hex_char(b & 0x0F));
        }
    }
    out
}

const fn is_uri_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

const fn hex_char(nibble: u8) -> char {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    HEX[(nibble & 0x0F) as usize] as char
}

/// Credential state (`vlc_credential`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SftpCredential {
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Outcome of `vlc_credential_get`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum CredentialStatus {
    Ok,
    Cancelled,
    Interrupted,
}

/// SSH agent identity (`struct libssh2_agent_publickey`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AgentIdentity {
    pub id: u64,
    pub comment: String,
}

/// Errors surfaced by the transport layer (mirrors `LIBSSH2_ERROR_*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SftpTransportError {
    Again,
    BufferTooSmall,
    AuthFailed,
    Io(String),
    Generic(String),
}

impl fmt::Display for SftpTransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Again => write!(f, "EAGAIN"),
            Self::BufferTooSmall => write!(f, "buffer too small"),
            Self::AuthFailed => write!(f, "authentication failed"),
            Self::Io(s) => write!(f, "I/O error: {s}"),
            Self::Generic(s) => write!(f, "{s}"),
        }
    }
}

impl From<SftpTransportError> for VlcError {
    fn from(err: SftpTransportError) -> Self {
        match err {
            SftpTransportError::Io(s) => VlcError::Io(s),
            other => VlcError::Generic(other.to_string()),
        }
    }
}

/// Diagnostic log severity matching `msg_Dbg`, `msg_Info`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Recorded log message from `SftpAccess` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogRecord {
    pub level: LogLevel,
    pub message: String,
}

/// Pure-Rust transport & OS credential abstraction mirroring `libssh2` + `vlc_network` + `vlc_keystore`.
pub trait SftpBackend {
    fn net_connect(&mut self, host: &str, port: u16) -> Result<u64, SftpTransportError>;
    fn net_close(&mut self, socket_id: u64);

    fn ssh_session_init(&mut self) -> Result<u64, SftpTransportError>;
    fn ssh_session_handshake(
        &mut self,
        session_id: u64,
        socket_id: u64,
    ) -> Result<(), SftpTransportError>;
    fn ssh_session_set_blocking(&mut self, session_id: u64, blocking: bool);
    fn ssh_session_free(&mut self, session_id: u64);

    fn knownhost_check(
        &mut self,
        session_id: u64,
        known_hosts_path: Option<&str>,
        host: &str,
        port: u16,
    ) -> Result<(KnownHostCheckResult, HostKeyType), SftpTransportError>;

    fn credential_get(
        &mut self,
        cred: &mut SftpCredential,
        url: &SftpUrl,
        config: &SftpConfig,
        prompt_title: Option<&str>,
        prompt_msg: Option<&str>,
    ) -> CredentialStatus;

    fn credential_store(&mut self, cred: &SftpCredential, host: &str);

    fn userauth_list(&mut self, session_id: u64, username: &str) -> Result<String, SftpTransportError>;

    fn agent_list_identities(
        &mut self,
        session_id: u64,
    ) -> Result<Vec<AgentIdentity>, SftpTransportError>;
    fn agent_userauth(
        &mut self,
        session_id: u64,
        username: &str,
        identity: &AgentIdentity,
    ) -> Result<(), SftpTransportError>;

    fn userauth_publickey_from_file(
        &mut self,
        session_id: u64,
        username: &str,
        public_key: &str,
        private_key: &str,
    ) -> Result<(), SftpTransportError>;

    fn userauth_password(
        &mut self,
        session_id: u64,
        username: &str,
        password: &str,
    ) -> Result<(), SftpTransportError>;

    fn sftp_init(&mut self, ssh_session_id: u64) -> Result<u64, SftpTransportError>;
    fn sftp_shutdown(&mut self, sftp_session_id: u64);

    fn sftp_realpath(
        &mut self,
        sftp_session_id: u64,
        path: &str,
        max_len: usize,
    ) -> Result<String, SftpTransportError>;

    fn sftp_stat(
        &mut self,
        sftp_session_id: u64,
        path: &str,
    ) -> Result<SftpAttributes, SftpTransportError>;

    fn sftp_open(
        &mut self,
        sftp_session_id: u64,
        path: &str,
        flags: u32,
    ) -> Result<u64, SftpTransportError>;

    fn sftp_opendir(
        &mut self,
        sftp_session_id: u64,
        path: &str,
    ) -> Result<u64, SftpTransportError>;

    fn sftp_close_handle(&mut self, handle_id: u64);
    fn sftp_read(&mut self, handle_id: u64, buf: &mut [u8]) -> Result<usize, SftpTransportError>;
    fn sftp_seek64(&mut self, handle_id: u64, pos: u64);

    fn sftp_readdir(
        &mut self,
        handle_id: u64,
        max_name_len: usize,
    ) -> Result<Option<(String, SftpAttributes)>, SftpTransportError>;
}

/// Internal module state (`access_sys_t` in `sftp.c`).
#[derive(Debug, Default)]
struct SftpSys {
    socket_id: Option<u64>,
    ssh_session_id: Option<u64>,
    sftp_session_id: Option<u64>,
    file_handle_id: Option<u64>,
    filesize: u64,
    base_url: Option<String>,
    is_directory: bool,
}

/// Ported SFTP access module (`stream_t` + `access_sys_t` + callbacks).
pub struct SftpAccess<B: SftpBackend> {
    backend: B,
    config: SftpConfig,
    sys: SftpSys,
    logs: Vec<LogRecord>,
}

impl<B: SftpBackend> SftpAccess<B> {
    /// Creates an unopened SFTP access instance with the given backend and configuration.
    pub fn new(backend: B, config: SftpConfig) -> Self {
        Self {
            backend,
            config,
            sys: SftpSys::default(),
            logs: Vec::new(),
        }
    }

    /// Returns recorded diagnostic log messages.
    pub fn logs(&self) -> &[LogRecord] {
        &self.logs
    }

    /// Returns a reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns whether the opened target is a directory (`pf_readdir != NULL` in `sftp.c`).
    pub fn is_directory(&self) -> bool {
        self.sys.is_directory
    }

    /// Returns the resolved base URL used for directory listings, if any.
    pub fn base_url(&self) -> Option<&str> {
        self.sys.base_url.as_deref()
    }

    /// Returns the cached file size (`sys.filesize`).
    pub fn filesize(&self) -> u64 {
        self.sys.filesize
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogRecord {
            level,
            message: message.into(),
        });
    }

    /// Port of `SSHSessionDestroy`.
    fn ssh_session_destroy(&mut self) {
        if let Some(ssh_id) = self.sys.ssh_session_id.take() {
            self.backend.ssh_session_free(ssh_id);
        }
        if let Some(sock_id) = self.sys.socket_id.take() {
            self.backend.net_close(sock_id);
        }
    }

    /// Port of `SSHSessionInit`.
    fn ssh_session_init(&mut self, host: &str, port: u16) -> VlcResult<()> {
        debug_assert!(self.sys.socket_id.is_none());

        let init_result: VlcResult<()> = (|| {
            let sock_id = self.backend.net_connect(host, port)?;
            self.sys.socket_id = Some(sock_id);

            let ssh_id = self.backend.ssh_session_init()?;
            self.sys.ssh_session_id = Some(ssh_id);

            loop {
                match self.backend.ssh_session_handshake(ssh_id, sock_id) {
                    Ok(()) => break,
                    Err(SftpTransportError::Again) => continue,
                    Err(e) => return Err(e.into()),
                }
            }

            self.backend.ssh_session_set_blocking(ssh_id, true);
            Ok(())
        })();

        if let Err(err) = init_result {
            self.log(
                LogLevel::Error,
                format!("Impossible to open the connection to {host}:{port}"),
            );
            self.ssh_session_destroy();
            return Err(err);
        }

        Ok(())
    }

    /// Port of `AuthKeyAgent`.
    fn auth_key_agent(&mut self, username: &str) -> VlcResult<()> {
        if username.is_empty() {
            return Err(VlcError::Generic("empty username for key agent".into()));
        }
        let ssh_id = self
            .sys
            .ssh_session_id
            .ok_or_else(|| VlcError::Generic("no active ssh session".into()))?;

        let identities = match self.backend.agent_list_identities(ssh_id) {
            Ok(ids) => ids,
            Err(e) => {
                self.log(LogLevel::Debug, format!("Key agent unavailable: {e}"));
                return Err(e.into());
            }
        };

        for identity in identities {
            self.log(LogLevel::Debug, format!("Using key {}", identity.comment));
            if self
                .backend
                .agent_userauth(ssh_id, username, &identity)
                .is_ok()
            {
                self.log(LogLevel::Info, "Public key agent authentication succeeded");
                return Ok(());
            }
            self.log(LogLevel::Debug, "Public key agent authentication failed");
        }

        Err(VlcError::Generic(
            "Public key agent authentication failed".into(),
        ))
    }

    /// Port of `AuthPublicKey`.
    fn auth_public_key(&mut self, home_dir: Option<&str>, username: &str) -> VlcResult<()> {
        if username.is_empty() {
            return Err(VlcError::Generic("empty username for public key auth".into()));
        }
        let ssh_id = self
            .sys
            .ssh_session_id
            .ok_or_else(|| VlcError::Generic("no active ssh session".into()))?;

        if let Some(priv_key) = self.config.private_key_path.clone() {
            let pub_key = format!("{priv_key}.pub");
            self.log(
                LogLevel::Debug,
                format!("Trying paths {pub_key} (public) and {priv_key} (private) as a possible key pair"),
            );
            if self
                .backend
                .userauth_publickey_from_file(ssh_id, username, &pub_key, &priv_key)
                .is_ok()
            {
                self.log(LogLevel::Info, "Public key authentication succeeded");
                return Ok(());
            }
            self.log(LogLevel::Error, "Public key authentication failed");
            return Err(VlcError::Generic("Public key authentication failed".into()));
        }

        let Some(home) = home_dir else {
            return Err(VlcError::Generic(
                "No home directory available for default SSH keys".into(),
            ));
        };

        for key_name in DEFAULT_KEY_TYPES {
            let pub_key = format!("{home}/.ssh/id_{key_name}.pub");
            let priv_key = format!("{home}/.ssh/id_{key_name}");
            self.log(
                LogLevel::Debug,
                format!("Trying paths {pub_key} (public) and {priv_key} (private) as a possible key pair"),
            );
            if self
                .backend
                .userauth_publickey_from_file(ssh_id, username, &pub_key, &priv_key)
                .is_ok()
            {
                self.log(LogLevel::Info, "Public key authentication succeeded");
                return Ok(());
            }
            self.log(LogLevel::Debug, "Public key authentication failed");
        }

        Err(VlcError::Generic("Public key authentication failed".into()))
    }

    /// Port of `Open` (`static int Open(vlc_object_t *p_this)`).
    pub fn open(&mut self, url_str: &str) -> VlcResult<()> {
        let result = self.open_inner(url_str);
        if result.is_err() {
            self.close();
        }
        result
    }

    fn open_inner(&mut self, url_str: &str) -> VlcResult<()> {
        let url = SftpUrl::parse(url_str)?;
        if url.location.is_empty() {
            return Err(VlcError::InvalidArg("empty SFTP location".into()));
        }

        let port = if url.port == 0 {
            self.config.port
        } else {
            url.port
        };

        self.ssh_session_init(&url.host, port)?;

        let home_dir = self.config.home_dir.clone();
        let known_hosts_path = home_dir.as_deref().map(|h| format!("{h}/.ssh/known_hosts"));
        let ssh_id = self
            .sys
            .ssh_session_id
            .ok_or_else(|| VlcError::Generic("missing ssh session".into()))?;

        let (check_res, key_type) = self.backend.knownhost_check(
            ssh_id,
            known_hosts_path.as_deref(),
            &url.host,
            port,
        )?;
        // Validate key algorithm mapping (matches `switch (i_type)` in `sftp.c`).
        if let Err(err) = key_type.to_knownhost_algo() {
            self.log(
                LogLevel::Error,
                "Host uses unrecognized session-key algorithm",
            );
            return Err(err);
        }

        match check_res {
            KnownHostCheckResult::Failure | KnownHostCheckResult::NotFound => {
                self.log(LogLevel::Debug, "Unable to check the remote host");
            }
            KnownHostCheckResult::Match => {
                self.log(LogLevel::Debug, "Successfully matched the host");
            }
            KnownHostCheckResult::Mismatch => {
                self.log(
                    LogLevel::Error,
                    "The host does not match !! The remote key changed !!",
                );
                return Err(VlcError::Generic(
                    "The host does not match; the remote key changed".into(),
                ));
            }
        }

        let mut credential = SftpCredential {
            username: url.username.clone(),
            password: url.password.clone(),
        };

        if self
            .backend
            .credential_get(&mut credential, &url, &self.config, None, None)
            == CredentialStatus::Interrupted
        {
            return Err(VlcError::Generic("credential lookup interrupted".into()));
        }

        let mut session_username: Option<String> = None;
        let mut userauth_list: Option<String> = None;
        let mut publickey_tried = false;
        let mut authenticated = false;

        loop {
            let username_opt = credential.username.clone().filter(|u| !u.is_empty());
            if let Some(username) = username_opt {
                if session_username.as_deref() != Some(username.as_str()) {
                    if session_username.is_some() {
                        self.log(
                            LogLevel::Warn,
                            "The username changed, starting a new ssh session",
                        );
                        self.ssh_session_destroy();
                        self.ssh_session_init(&url.host, port)?;
                        publickey_tried = false;
                    }
                    let current_ssh_id = self
                        .sys
                        .ssh_session_id
                        .ok_or_else(|| VlcError::Generic("missing ssh session".into()))?;
                    let auths = self.backend.userauth_list(current_ssh_id, &username)?;
                    session_username = Some(username.clone());
                    userauth_list = Some(auths);
                }

                let auths = userauth_list
                    .as_deref()
                    .ok_or_else(|| VlcError::Generic("missing userauth list".into()))?;

                if auths.contains("publickey") && !publickey_tried {
                    publickey_tried = true;
                    if self.auth_key_agent(&username).is_ok()
                        || self.auth_public_key(home_dir.as_deref(), &username).is_ok()
                    {
                        self.backend.credential_store(&credential, &url.host);
                        authenticated = true;
                        break;
                    }
                }

                if auths.contains("password") {
                    if let Some(password) = credential.password.as_deref() {
                        let current_ssh_id = self
                            .sys
                            .ssh_session_id
                            .ok_or_else(|| VlcError::Generic("missing ssh session".into()))?;
                        if self
                            .backend
                            .userauth_password(current_ssh_id, &username, password)
                            .is_ok()
                        {
                            self.backend.credential_store(&credential, &url.host);
                            authenticated = true;
                            break;
                        }
                    }
                }

                self.log(LogLevel::Warn, format!("sftp auth failed for {username}"));
            }

            let prompt_msg = format!(
                "Please enter a valid login and password for the SFTP connection to {}",
                url.host
            );
            if self.backend.credential_get(
                &mut credential,
                &url,
                &self.config,
                Some("SFTP authentication"),
                Some(&prompt_msg),
            ) != CredentialStatus::Ok
            {
                break;
            }
        }

        if !authenticated {
            return Err(VlcError::Generic("SFTP authentication failed".into()));
        }

        let current_ssh_id = self
            .sys
            .ssh_session_id
            .ok_or_else(|| VlcError::Generic("missing ssh session".into()))?;
        let sftp_id = self.backend.sftp_init(current_ssh_id).map_err(|e| {
            self.log(LogLevel::Error, "Unable to initialize the SFTP session");
            VlcError::from(e)
        })?;
        self.sys.sftp_session_id = Some(sftp_id);

        let path = match url.decoded_path {
            Some(p) => p,
            None => {
                let remote_home = self
                    .backend
                    .sftp_realpath(sftp_id, ".", SFTP_PATH_BUFFER_LEN - 1)
                    .map_err(|e| {
                        self.log(LogLevel::Error, "Impossible to get the Home directory");
                        VlcError::from(e)
                    })?;
                let suffix = path_to_sftp_uri_suffix(&remote_home);
                self.sys.base_url = Some(format!("sftp://{}{}", url.location, suffix));
                remote_home
            }
        };

        let attrs = self.backend.sftp_stat(sftp_id, &path).map_err(|e| {
            self.log(
                LogLevel::Error,
                format!("Impossible to get information about the remote path {path}"),
            );
            VlcError::from(e)
        })?;

        if !attrs.is_dir() {
            let handle = self
                .backend
                .sftp_open(sftp_id, &path, SFTP_FXF_READ)
                .map_err(|e| {
                    self.log(
                        LogLevel::Error,
                        format!("Unable to open the remote path {path}"),
                    );
                    VlcError::from(e)
                })?;
            self.sys.file_handle_id = Some(handle);
            self.sys.filesize = attrs.filesize;
            self.sys.is_directory = false;
        } else {
            let handle = self.backend.sftp_opendir(sftp_id, &path).map_err(|e| {
                self.log(
                    LogLevel::Error,
                    format!("Unable to open the remote path {path}"),
                );
                VlcError::from(e)
            })?;
            self.sys.file_handle_id = Some(handle);
            self.sys.is_directory = true;

            if self.sys.base_url.is_none() {
                let mut base = format!("sftp://{}", url.location);
                if base.ends_with('/') {
                    base.pop();
                }
                self.sys.base_url = Some(base);
            }
        }

        Ok(())
    }

    /// Port of `Close`.
    pub fn close(&mut self) {
        if let Some(handle_id) = self.sys.file_handle_id.take() {
            self.backend.sftp_close_handle(handle_id);
        }
        if let Some(sftp_id) = self.sys.sftp_session_id.take() {
            self.backend.sftp_shutdown(sftp_id);
        }
        self.ssh_session_destroy();
        self.sys.base_url = None;
        self.sys.filesize = 0;
        self.sys.is_directory = false;
    }

    /// Port of `Read`. Returns `0` on EOF or read error (logging `"read failed"` on error).
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let Some(handle_id) = self.sys.file_handle_id else {
            self.log(LogLevel::Error, "read failed");
            return 0;
        };
        match self.backend.sftp_read(handle_id, buf) {
            Ok(n) => n,
            Err(_) => {
                self.log(LogLevel::Error, "read failed");
                0
            }
        }
    }

    /// Port of `Seek`.
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let handle_id = self
            .sys
            .file_handle_id
            .ok_or_else(|| VlcError::Generic("no open SFTP file handle".into()))?;
        self.backend.sftp_seek64(handle_id, pos);
        Ok(())
    }

    /// Port of `Control`.
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek => Ok(StreamControlResponse::Bool(true)),
            StreamControlQuery::CanFastSeek => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace
            | StreamControlQuery::CanDownload => Ok(StreamControlResponse::Bool(true)),
            StreamControlQuery::GetSize => {
                if self.sys.is_directory {
                    return Err(VlcError::Generic(
                        "STREAM_GET_SIZE not supported on directory stream".into(),
                    ));
                }
                Ok(StreamControlResponse::Size(self.sys.filesize))
            }
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::PtsDelay(
                vlc_tick_from_ms(self.config.network_caching_ms),
            )),
            StreamControlQuery::SetPauseState(_) => Ok(StreamControlResponse::Ack),
            StreamControlQuery::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "unsupported stream control query {code}"
            ))),
        }
    }

    /// Port of `DirRead`.
    pub fn dir_read(&mut self) -> VlcResult<Vec<SftpDirEntry>> {
        let handle_id = self
            .sys
            .file_handle_id
            .ok_or_else(|| VlcError::Generic("no open SFTP directory handle".into()))?;
        let base_url = self
            .sys
            .base_url
            .clone()
            .unwrap_or_else(|| "sftp://".to_string());

        let mut entries = Vec::new();
        loop {
            match self
                .backend
                .sftp_readdir(handle_id, SFTP_PATH_BUFFER_LEN)
            {
                Ok(None) => break,
                Ok(Some((name, attrs))) => {
                    let encoded = uri_encode(&name);
                    let full_uri = format!("{base_url}/{encoded}");
                    let item_type = if attrs.is_dir() {
                        SftpItemType::Directory
                    } else {
                        SftpItemType::File
                    };
                    entries.push(SftpDirEntry {
                        name,
                        uri: full_uri,
                        item_type,
                        is_net: true,
                        mtime: attrs.mtime,
                        size: attrs.filesize,
                    });
                }
                Err(SftpTransportError::BufferTooSmall) => {
                    self.log(LogLevel::Debug, "skipped too long file name");
                    continue;
                }
                Err(SftpTransportError::Again) => {
                    continue;
                }
                Err(_) => {
                    self.log(LogLevel::Error, "directory read failed");
                    break;
                }
            }
        }

        Ok(entries)
    }
}

impl<B: SftpBackend> Drop for SftpAccess<B> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Deterministic pure-Rust in-memory SFTP backend for testing and offline simulation.
#[derive(Debug, Default)]
pub struct InMemorySftpBackend {
    pub host_key_type: Option<HostKeyType>,
    pub known_host_result: Option<KnownHostCheckResult>,
    pub userauth_methods: String,
    pub agent_identities: Vec<(String, AgentIdentity)>,
    pub key_files: HashMap<(String, String, String), bool>,
    pub passwords: HashMap<(String, String), bool>,
    pub queued_credentials: Vec<SftpCredential>,
    pub interrupt_initial_credential: bool,
    pub handshake_eagain_count: usize,
    pub remote_home: String,
    pub files: BTreeMap<String, (Vec<u8>, u64)>,
    pub dirs: BTreeMap<String, Vec<(String, SftpAttributes)>>,
    pub session_count: u64,
    next_id: u64,
    open_sockets: HashMap<u64, bool>,
    open_ssh_sessions: HashMap<u64, bool>,
    open_sftp_sessions: HashMap<u64, bool>,
    open_files: HashMap<u64, (String, usize)>,
    open_dirs: HashMap<u64, (String, usize)>,
}

impl InMemorySftpBackend {
    pub fn new() -> Self {
        Self {
            host_key_type: Some(HostKeyType::Ed25519),
            known_host_result: Some(KnownHostCheckResult::Match),
            userauth_methods: "publickey,password".to_string(),
            remote_home: "/home/user".to_string(),
            ..Self::default()
        }
    }

    fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

impl SftpBackend for InMemorySftpBackend {
    fn net_connect(&mut self, _host: &str, _port: u16) -> Result<u64, SftpTransportError> {
        let id = self.alloc_id();
        self.open_sockets.insert(id, true);
        Ok(id)
    }

    fn net_close(&mut self, socket_id: u64) {
        self.open_sockets.remove(&socket_id);
    }

    fn ssh_session_init(&mut self) -> Result<u64, SftpTransportError> {
        let id = self.alloc_id();
        self.session_count += 1;
        self.open_ssh_sessions.insert(id, true);
        Ok(id)
    }

    fn ssh_session_handshake(
        &mut self,
        _session_id: u64,
        _socket_id: u64,
    ) -> Result<(), SftpTransportError> {
        if self.handshake_eagain_count > 0 {
            self.handshake_eagain_count -= 1;
            return Err(SftpTransportError::Again);
        }
        Ok(())
    }

    fn ssh_session_set_blocking(&mut self, _session_id: u64, _blocking: bool) {}

    fn ssh_session_free(&mut self, session_id: u64) {
        self.open_ssh_sessions.remove(&session_id);
    }

    fn knownhost_check(
        &mut self,
        _session_id: u64,
        _known_hosts_path: Option<&str>,
        _host: &str,
        _port: u16,
    ) -> Result<(KnownHostCheckResult, HostKeyType), SftpTransportError> {
        Ok((
            self.known_host_result
                .unwrap_or(KnownHostCheckResult::NotFound),
            self.host_key_type.unwrap_or(HostKeyType::Ed25519),
        ))
    }

    fn credential_get(
        &mut self,
        cred: &mut SftpCredential,
        url: &SftpUrl,
        config: &SftpConfig,
        prompt_title: Option<&str>,
        _prompt_msg: Option<&str>,
    ) -> CredentialStatus {
        if prompt_title.is_none() {
            if self.interrupt_initial_credential {
                return CredentialStatus::Interrupted;
            }
            if cred.username.is_none() {
                cred.username = url.username.clone().or_else(|| config.user.clone());
            }
            if cred.password.is_none() {
                cred.password = url.password.clone().or_else(|| config.password.clone());
            }
            return CredentialStatus::Ok;
        }

        if self.queued_credentials.is_empty() {
            return CredentialStatus::Cancelled;
        }
        *cred = self.queued_credentials.remove(0);
        CredentialStatus::Ok
    }

    fn credential_store(&mut self, _cred: &SftpCredential, _host: &str) {}

    fn userauth_list(&mut self, _session_id: u64, _username: &str) -> Result<String, SftpTransportError> {
        Ok(self.userauth_methods.clone())
    }

    fn agent_list_identities(
        &mut self,
        _session_id: u64,
    ) -> Result<Vec<AgentIdentity>, SftpTransportError> {
        Ok(self
            .agent_identities
            .iter()
            .map(|(_, id)| id.clone())
            .collect())
    }

    fn agent_userauth(
        &mut self,
        _session_id: u64,
        username: &str,
        identity: &AgentIdentity,
    ) -> Result<(), SftpTransportError> {
        if self
            .agent_identities
            .iter()
            .any(|(u, id)| u == username && id.id == identity.id)
        {
            Ok(())
        } else {
            Err(SftpTransportError::AuthFailed)
        }
    }

    fn userauth_publickey_from_file(
        &mut self,
        _session_id: u64,
        username: &str,
        public_key: &str,
        private_key: &str,
    ) -> Result<(), SftpTransportError> {
        let key = (
            username.to_string(),
            public_key.to_string(),
            private_key.to_string(),
        );
        if self.key_files.get(&key).copied().unwrap_or(false) {
            Ok(())
        } else {
            Err(SftpTransportError::AuthFailed)
        }
    }

    fn userauth_password(
        &mut self,
        _session_id: u64,
        username: &str,
        password: &str,
    ) -> Result<(), SftpTransportError> {
        let key = (username.to_string(), password.to_string());
        if self.passwords.get(&key).copied().unwrap_or(false) {
            Ok(())
        } else {
            Err(SftpTransportError::AuthFailed)
        }
    }

    fn sftp_init(&mut self, _ssh_session_id: u64) -> Result<u64, SftpTransportError> {
        let id = self.alloc_id();
        self.open_sftp_sessions.insert(id, true);
        Ok(id)
    }

    fn sftp_shutdown(&mut self, sftp_session_id: u64) {
        self.open_sftp_sessions.remove(&sftp_session_id);
    }

    fn sftp_realpath(
        &mut self,
        _sftp_session_id: u64,
        _path: &str,
        max_len: usize,
    ) -> Result<String, SftpTransportError> {
        if self.remote_home.len() > max_len {
            return Err(SftpTransportError::BufferTooSmall);
        }
        Ok(self.remote_home.clone())
    }

    fn sftp_stat(
        &mut self,
        _sftp_session_id: u64,
        path: &str,
    ) -> Result<SftpAttributes, SftpTransportError> {
        if let Some((data, mtime)) = self.files.get(path) {
            return Ok(SftpAttributes {
                filesize: data.len() as u64,
                mtime: *mtime,
                permissions: SFTP_S_IFREG | 0o644,
            });
        }
        if self.dirs.contains_key(path) {
            return Ok(SftpAttributes {
                filesize: 0,
                mtime: 0,
                permissions: SFTP_S_IFDIR | 0o755,
            });
        }
        Err(SftpTransportError::Generic(format!("not found: {path}")))
    }

    fn sftp_open(
        &mut self,
        _sftp_session_id: u64,
        path: &str,
        _flags: u32,
    ) -> Result<u64, SftpTransportError> {
        if !self.files.contains_key(path) {
            return Err(SftpTransportError::Generic("file not found".into()));
        }
        let id = self.alloc_id();
        self.open_files.insert(id, (path.to_string(), 0));
        Ok(id)
    }

    fn sftp_opendir(
        &mut self,
        _sftp_session_id: u64,
        path: &str,
    ) -> Result<u64, SftpTransportError> {
        if !self.dirs.contains_key(path) {
            return Err(SftpTransportError::Generic("dir not found".into()));
        }
        let id = self.alloc_id();
        self.open_dirs.insert(id, (path.to_string(), 0));
        Ok(id)
    }

    fn sftp_close_handle(&mut self, handle_id: u64) {
        self.open_files.remove(&handle_id);
        self.open_dirs.remove(&handle_id);
    }

    fn sftp_read(&mut self, handle_id: u64, buf: &mut [u8]) -> Result<usize, SftpTransportError> {
        let Some((path, offset)) = self.open_files.get_mut(&handle_id) else {
            return Err(SftpTransportError::Generic("invalid file handle".into()));
        };
        let Some((data, _)) = self.files.get(path) else {
            return Err(SftpTransportError::Generic("file vanished".into()));
        };
        if *offset >= data.len() {
            return Ok(0);
        }
        let avail = data.len() - *offset;
        let to_copy = avail.min(buf.len());
        buf[..to_copy].copy_from_slice(&data[*offset..*offset + to_copy]);
        *offset += to_copy;
        Ok(to_copy)
    }

    fn sftp_seek64(&mut self, handle_id: u64, pos: u64) {
        if let Some((_, offset)) = self.open_files.get_mut(&handle_id) {
            *offset = pos as usize;
        }
    }

    fn sftp_readdir(
        &mut self,
        handle_id: u64,
        max_name_len: usize,
    ) -> Result<Option<(String, SftpAttributes)>, SftpTransportError> {
        let Some((path, idx)) = self.open_dirs.get_mut(&handle_id) else {
            return Err(SftpTransportError::Generic("invalid dir handle".into()));
        };
        let Some(entries) = self.dirs.get(path) else {
            return Ok(None);
        };
        if *idx >= entries.len() {
            return Ok(None);
        }
        let (name, attrs) = &entries[*idx];
        *idx += 1;
        if name.len() >= max_name_len {
            return Err(SftpTransportError::BufferTooSmall);
        }
        Ok(Some((name.clone(), *attrs)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parsing_and_uri_codecs() {
        let parsed = SftpUrl::parse("sftp://alice:s3cr%40t@media.example.com:2222/videos/my%20clip.mkv")
            .expect("valid SFTP URL");
        assert_eq!(parsed.username.as_deref(), Some("alice"));
        assert_eq!(parsed.password.as_deref(), Some("s3cr@t"));
        assert_eq!(parsed.host, "media.example.com");
        assert_eq!(parsed.port, 2222);
        assert_eq!(parsed.decoded_path.as_deref(), Some("/videos/my clip.mkv"));

        let ipv6 = SftpUrl::parse("sftp://[::1]/").expect("IPv6 SFTP URL");
        assert_eq!(ipv6.host, "::1");
        assert_eq!(ipv6.port, 0);
        assert_eq!(ipv6.decoded_path.as_deref(), Some("/"));

        assert_eq!(uri_encode("my clip (1).mkv"), "my%20clip%20%281%29.mkv");
        assert!(SftpUrl::parse("sftp:///no-host").is_err());
    }

    #[test]
    fn file_open_read_seek_and_control() {
        let mut backend = InMemorySftpBackend::new();
        backend.handshake_eagain_count = 2;
        backend.passwords.insert(("alice".into(), "secret".into()), true);
        backend
            .files
            .insert("/media/sample.bin".into(), (b"0123456789ABCDEF".to_vec(), 1_700_000_000));

        let mut cfg = SftpConfig::default();
        cfg.network_caching_ms = 1500;
        let mut access = SftpAccess::new(backend, cfg);

        access
            .open("sftp://alice:secret@files.local/media/sample.bin")
            .expect("open should succeed");
        assert!(!access.is_directory());
        assert_eq!(access.filesize(), 16);

        assert_eq!(
            access.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlResponse::Bool(true)
        );
        assert_eq!(
            access.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetSize).unwrap(),
            StreamControlResponse::Size(16)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(1500))
        );

        let mut buf = [0u8; 6];
        assert_eq!(access.read(&mut buf), 6);
        assert_eq!(&buf, b"012345");
        access.seek(10).unwrap();
        assert_eq!(access.read(&mut buf), 6);
        assert_eq!(&buf, b"ABCDEF");
    }

    #[test]
    fn directory_listing_and_home_default_path() {
        let mut backend = InMemorySftpBackend::new();
        backend.remote_home = "/home/bob".into();
        backend.key_files.insert(
            (
                "bob".into(),
                "/Users/bob/.ssh/id_ed25519.pub".into(),
                "/Users/bob/.ssh/id_ed25519".into(),
            ),
            true,
        );
        backend.dirs.insert(
            "/home/bob".into(),
            vec![
                (
                    "a".repeat(SFTP_PATH_BUFFER_LEN + 5),
                    SftpAttributes {
                        filesize: 10,
                        mtime: 1,
                        permissions: SFTP_S_IFREG | 0o644,
                    },
                ),
                (
                    "movie clip.mp4".into(),
                    SftpAttributes {
                        filesize: 4096,
                        mtime: 12345,
                        permissions: SFTP_S_IFREG | 0o644,
                    },
                ),
                (
                    "sub".into(),
                    SftpAttributes {
                        filesize: 0,
                        mtime: 67890,
                        permissions: SFTP_S_IFDIR | 0o755,
                    },
                ),
            ],
        );

        let mut cfg = SftpConfig::default();
        cfg.home_dir = Some("/Users/bob".into());
        cfg.user = Some("bob".into());

        let mut access = SftpAccess::new(backend, cfg);
        access.open("sftp://nas.local").expect("open home dir");
        assert!(access.is_directory());
        assert_eq!(access.base_url(), Some("sftp://nas.local/home/bob"));
        assert!(access.control(StreamControlQuery::GetSize).is_err());

        let entries = access.dir_read().expect("dir_read");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].uri, "sftp://nas.local/home/bob/movie%20clip.mp4");
        assert_eq!(entries[0].item_type, SftpItemType::File);
        assert_eq!(entries[0].size, 4096);
        assert_eq!(entries[0].mtime, 12345);
        assert_eq!(entries[1].item_type, SftpItemType::Directory);
    }

    #[test]
    fn host_mismatch_and_username_change_restarts_session() {
        let mut mismatch_backend = InMemorySftpBackend::new();
        mismatch_backend.known_host_result = Some(KnownHostCheckResult::Mismatch);
        let mut mismatch_access = SftpAccess::new(mismatch_backend, SftpConfig::default());
        assert!(mismatch_access.open("sftp://alice@badhost.local/file").is_err());

        let mut reauth_backend = InMemorySftpBackend::new();
        reauth_backend.passwords.insert(("bob".into(), "right".into()), true);
        reauth_backend.queued_credentials.push(SftpCredential {
            username: Some("bob".into()),
            password: Some("right".into()),
        });
        reauth_backend
            .files
            .insert("/data.ts".into(), (b"ts".to_vec(), 99));

        let mut access = SftpAccess::new(reauth_backend, SftpConfig::default());
        access
            .open("sftp://alice:wrong@host.local/data.ts")
            .expect("reauth with new username succeeds");
        assert_eq!(access.backend().session_count, 2);
    }
}
