//! Pure-Rust port of `videolan/vlc` `modules/access/samba.c` (Samba / libsmbclient input module).
//!
//! Upstream provenance:
//! - Source: `modules/access/samba.c` (and option strings from `modules/access/smb_common.h`)
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module provides an idiomatic, 100% safe pure-Rust port of VLC's Samba (`smb://`)
//! stream and directory access module, including URI construction/fixup/encoding,
//! credential handling (including the Windows 11 KB5026436 guest-auth fallback),
//! capped chunk reads (`1 MiB`), seeking, directory enumeration with entry filtering
//! and metadata attachment, and stream control queries.

use std::fmt;

use crate::prelude::*;

/// Module capability and metadata constants matching `vlc_module_begin()` in `modules/access/samba.c`.
pub const SMB_MODULE_SHORTNAME: &str = "SMB";
pub const SMB_MODULE_DESCRIPTION: &str = "SMB input";
pub const SMB_MODULE_HELP: &str = "Samba (Windows network shares) input";
pub const SMB_MODULE_CAPABILITY: &str = "access";
pub const SMB_MODULE_SCORE: i32 = 0;
pub const SMB_MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const SMB_MODULE_SHORTCUT: &str = "smb";

/// VLC option names and localized strings from `modules/access/samba.c` and `smb_common.h`.
pub const SMB_USER_OPTION: &str = "smb-user";
pub const SMB_USER_TEXT: &str = "Username";
pub const SMB_USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";

pub const SMB_PASS_OPTION: &str = "smb-pwd";
pub const SMB_PASS_TEXT: &str = "Password";
pub const SMB_PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";

pub const SMB_DOMAIN_OPTION: &str = "smb-domain";
pub const SMB_DOMAIN_TEXT: &str = "SMB domain";
pub const SMB_DOMAIN_LONGTEXT: &str = "Domain/Workgroup that will be used for the connection.";

pub const SMB_NETWORK_CACHING_OPTION: &str = "network-caching";
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

pub const SMB1_LOGIN_DIALOG_TITLE: &str = "SMBv1 authentication required";
pub const SMB_LOGIN_DIALOG_TITLE: &str = "SMB authentication required";
pub const SMB_LOGIN_DIALOG_TEXT: &str = "The computer (%s) you are trying to connect \
    to requires authentication.\nPlease provide a username (ideally a \
    domain name using the format DOMAIN;username) and a password.";

/// Maximum read size per `Read()` call (`8 MB / 8 = 1 MB`).
///
/// Upstream rationale (`samba.c`): `DEFAULT_SMB2_MAX_READ` is 8 MiB, and reading more than
/// the server limit can trigger `ECONNABORTED` (`STATUS_CONNECTION_ABORTED`). Dividing by 8
/// improves reliability across SMB servers.
pub const SMB_MAX_READ_LEN: usize = 1024 << 10;

/// Format the SMB login dialog prompt for a target host (`SMB_LOGIN_DIALOG_TEXT`).
pub fn smb_login_dialog_text(host: &str) -> String {
    SMB_LOGIN_DIALOG_TEXT.replacen("%s", host, 1)
}

/// Static descriptor for the ported VLC SMB access module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub help: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
}

impl Default for SmbModuleDescriptor {
    fn default() -> Self {
        Self {
            shortname: SMB_MODULE_SHORTNAME,
            description: SMB_MODULE_DESCRIPTION,
            help: SMB_MODULE_HELP,
            capability: SMB_MODULE_CAPABILITY,
            score: SMB_MODULE_SCORE,
            subcategory: SMB_MODULE_SUBCATEGORY,
            shortcut: SMB_MODULE_SHORTCUT,
        }
    }
}

/// Module runtime configuration corresponding to VLC variables (`smb-user`, `smb-pwd`,
/// `smb-domain`, `network-caching`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbConfig {
    pub smb_user: Option<String>,
    pub smb_pwd: Option<String>,
    pub smb_domain: Option<String>,
    pub network_caching_ms: i64,
}

impl Default for SmbConfig {
    fn default() -> Self {
        Self {
            smb_user: None,
            smb_pwd: None,
            smb_domain: None,
            network_caching_ms: DEFAULT_NETWORK_CACHING_MS,
        }
    }
}

impl SmbConfig {
    /// Read a configuration value using VLC variable names and `VlcValue` types.
    pub fn get_var(&self, name: &str) -> VlcResult<VlcValue> {
        match name {
            SMB_USER_OPTION => Ok(self
                .smb_user
                .as_ref()
                .map_or(VlcValue::Void, |s| VlcValue::String(s.clone()))),
            SMB_PASS_OPTION => Ok(self
                .smb_pwd
                .as_ref()
                .map_or(VlcValue::Void, |s| VlcValue::String(s.clone()))),
            SMB_DOMAIN_OPTION => Ok(self
                .smb_domain
                .as_ref()
                .map_or(VlcValue::Void, |s| VlcValue::String(s.clone()))),
            SMB_NETWORK_CACHING_OPTION => Ok(VlcValue::Int(self.network_caching_ms)),
            _ => Err(VlcError::NoVar),
        }
    }
}

/// Build an SMB URI (`smb://server[/share[/path[/file]]]`), mirroring `smb_get_uri`.
pub fn smb_get_uri(server: &str, share_path: Option<&str>, name: Option<&str>) -> String {
    let path_part = share_path.unwrap_or("");
    let (sep, name_part) = match name {
        Some(n) => ("/", n),
        None => ("", ""),
    };
    format!("smb://{server}{path_part}{sep}{name_part}")
}

/// Percent-encode a URI path component (RFC 3986 unreserved characters preserved),
/// mirroring `vlc_uri_encode` for directory entry names.
pub fn uri_encode_component(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if is_unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Percent-decode a URI component, mirroring `vlc_uri_decode_duplicate`.
pub fn uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated percent-encoding in URI: {input}"
                )));
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid hex digit in URI: {input}"))
            })?;
            let lo = hex_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid hex digit in URI: {input}"))
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in decoded URI: {e}")))
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parsed URL components mirroring `vlc_url_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmbUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub path: Option<String>,
    pub option: Option<String>,
}

impl SmbUrl {
    /// Parse and fix up a URL string (encoding raw spaces in the path/authority),
    /// mirroring `vlc_UrlParseFixup`.
    pub fn parse_fixup(raw_url: &str) -> VlcResult<Self> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty SMB URL".to_string()));
        }

        let (protocol, rest) = match trimmed.split_once("://") {
            Some((scheme, after)) => {
                if scheme.is_empty() {
                    return Err(VlcError::InvalidArg("missing URL scheme".to_string()));
                }
                (Some(scheme.to_ascii_lowercase()), after)
            }
            None => return Err(VlcError::InvalidArg(format!("missing scheme in URL: {raw_url}"))),
        };

        let (before_query, option) = match rest.split_once('?') {
            Some((head, q)) => (head, Some(q.to_string())),
            None => (rest, None),
        };

        let (authority, path) = match before_query.find('/') {
            Some(idx) => {
                let auth = &before_query[..idx];
                let raw_path = &before_query[idx..];
                let fixed_path = raw_path.replace(' ', "%20");
                (auth, Some(fixed_path))
            }
            None => (before_query, None),
        };

        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((ui, hp)) => (Some(ui), hp),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(ui) => match ui.split_once(':') {
                Some((u, p)) => (
                    Some(uri_decode(u)?),
                    Some(uri_decode(p)?),
                ),
                None => (Some(uri_decode(ui)?), None),
            },
            None => (None, None),
        };

        let (host, port) = parse_host_port(hostport)?;
        if host.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty SMB host in URL: {raw_url}")));
        }

        Ok(Self {
            protocol,
            username,
            password,
            host: Some(host),
            port,
            path,
            option,
        })
    }
}

fn parse_host_port(hostport: &str) -> VlcResult<(String, Option<u16>)> {
    if let Some(after_open) = hostport.strip_prefix('[') {
        let Some((ipv6, remainder)) = after_open.split_once(']') else {
            return Err(VlcError::InvalidArg(format!(
                "unterminated IPv6 host in authority: {hostport}"
            )));
        };
        if remainder.is_empty() {
            return Ok((format!("[{ipv6}]"), None));
        }
        if let Some(port_str) = remainder.strip_prefix(':') {
            let port = port_str.parse::<u16>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid port in authority: {hostport}"))
            })?;
            return Ok((format!("[{ipv6}]"), Some(port)));
        }
        return Err(VlcError::InvalidArg(format!(
            "invalid IPv6 authority: {hostport}"
        )));
    }

    match hostport.rsplit_once(':') {
        Some((h, port_str)) if !port_str.is_empty() => {
            let port = port_str.parse::<u16>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid port in authority: {hostport}"))
            })?;
            Ok((h.to_string(), Some(port)))
        }
        _ => Ok((hostport.to_string(), None)),
    }
}

/// Credential state mirroring `vlc_credential` in `vlc_keystore.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmbCredential {
    pub realm: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
}

impl SmbCredential {
    /// Initialize credential defaults from a parsed `SmbUrl` (`vlc_credential_init`).
    pub fn init_from_url(url: &SmbUrl) -> Self {
        Self {
            realm: None,
            username: url.username.clone(),
            password: url.password.clone(),
        }
    }

    /// Clear sensitive fields (`vlc_credential_clean`).
    pub fn clean(&mut self) {
        self.realm = None;
        self.username = None;
        self.password = None;
    }
}

/// Auth callback output matching `smb_auth` in `modules/access/samba.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmbAuthCredentials {
    pub workgroup: String,
    pub username: String,
    pub password: String,
}

/// Fill SMB authentication strings from `SmbCredential`, reproducing `smb_auth` from `samba.c`.
///
/// Specifically preserves the Windows 11 update (KB5026436) workaround: when no password is
/// supplied, `username` is copied into `password` so guest/anonymous logins present a non-empty
/// authentication pair when a username is present.
pub fn smb_auth_fill(cred: &SmbCredential, auth: &mut SmbAuthCredentials) {
    if let Some(realm) = &cred.realm {
        auth.workgroup.clone_from(realm);
    }
    if let Some(username) = &cred.username {
        auth.username.clone_from(username);
    }
    if let Some(password) = &cred.password {
        auth.password.clone_from(password);
    } else {
        auth.password.clone_from(&auth.username);
    }
}

/// Outcome of a credential lookup or interactive prompt (`vlc_credential_get`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CredentialGetStatus {
    Found,
    NotFound,
    Interrupted,
}

/// Abstraction for VLC's keystore / dialog credential retrieval and storage.
pub trait SmbCredentialProvider {
    fn credential_get(
        &mut self,
        cred: &mut SmbCredential,
        config: &SmbConfig,
        dialog_title: Option<&str>,
        dialog_text: Option<&str>,
    ) -> CredentialGetStatus;

    fn credential_store(&mut self, _cred: &SmbCredential) {}
}

/// Default non-interactive credential provider reading only `SmbConfig` (`smb-user`, `smb-pwd`,
/// `smb-domain`) and URL fields.
#[derive(Debug, Default)]
pub struct ConfigOnlyCredentialProvider;

impl SmbCredentialProvider for ConfigOnlyCredentialProvider {
    fn credential_get(
        &mut self,
        cred: &mut SmbCredential,
        config: &SmbConfig,
        dialog_title: Option<&str>,
        _dialog_text: Option<&str>,
    ) -> CredentialGetStatus {
        if dialog_title.is_some() {
            return CredentialGetStatus::NotFound;
        }
        if cred.username.is_none() {
            cred.username = config.smb_user.clone();
        }
        if cred.password.is_none() {
            cred.password = config.smb_pwd.clone();
        }
        if cred.realm.is_none() {
            cred.realm = config.smb_domain.clone();
        }
        CredentialGetStatus::Found
    }
}

/// Errors returned by the `libsmbclient` backend abstraction.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SmbBackendError {
    PermissionDenied,
    Interrupted,
    ConnectionAborted,
    NotFound,
    InvalidOperation(String),
    Io(String),
}

impl SmbBackendError {
    pub fn is_auth_retryable(&self) -> bool {
        matches!(self, Self::PermissionDenied)
    }
}

impl fmt::Display for SmbBackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied => write!(f, "permission denied (EACCES/EPERM)"),
            Self::Interrupted => write!(f, "interrupted (EINTR)"),
            Self::ConnectionAborted => write!(f, "connection aborted (ECONNABORTED)"),
            Self::NotFound => write!(f, "no such file or directory (ENOENT)"),
            Self::InvalidOperation(m) => write!(f, "invalid SMB operation: {m}"),
            Self::Io(m) => write!(f, "SMB I/O error: {m}"),
        }
    }
}

impl From<SmbBackendError> for VlcError {
    fn from(err: SmbBackendError) -> Self {
        match err {
            SmbBackendError::NotFound => VlcError::NotFound(err.to_string()),
            SmbBackendError::InvalidOperation(m) => VlcError::InvalidArg(m),
            _ => VlcError::Io(err.to_string()),
        }
    }
}

/// Directory entry types from `libsmbclient.h` (`SMBC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SmbDirentType {
    Workgroup,
    Server,
    FileShare,
    PrinterShare,
    CommsShare,
    IpcShare,
    Dir,
    File,
    Link,
    Other(u32),
}

/// Directory entry returned by `smbc_readdir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbDirEntry {
    pub smbc_type: SmbDirentType,
    pub name: String,
    pub comment: String,
}

/// File/directory metadata returned by `smbc_stat`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SmbStat {
    pub size: u64,
    pub mtime: i64,
    pub is_dir: bool,
}

/// Pure-Rust backend interface abstracting `libsmbclient` (`SMBCCTX` + `filevt`/`dirvt`).
pub trait SmbClientBackend {
    fn set_debug(&mut self, level: i32);
    fn init_context(&mut self) -> Result<(), SmbBackendError>;
    fn free_context(&mut self);

    fn stat(&mut self, uri: &str, auth: &SmbAuthCredentials) -> Result<SmbStat, SmbBackendError>;

    fn open_file(
        &mut self,
        uri: &str,
        auth: &SmbAuthCredentials,
    ) -> Result<u64, SmbBackendError>;
    fn read_file(&mut self, handle: u64, buf: &mut [u8]) -> Result<usize, SmbBackendError>;
    fn seek_file(&mut self, handle: u64, pos: u64) -> Result<u64, SmbBackendError>;
    fn close_file(&mut self, handle: u64) -> Result<(), SmbBackendError>;

    fn open_dir(
        &mut self,
        uri: &str,
        auth: &SmbAuthCredentials,
    ) -> Result<u64, SmbBackendError>;
    fn read_dir(&mut self, handle: u64) -> Result<Option<SmbDirEntry>, SmbBackendError>;
    fn close_dir(&mut self, handle: u64) -> Result<(), SmbBackendError>;
}

/// Item classification corresponding to `ITEM_TYPE_DIRECTORY` / `ITEM_TYPE_FILE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SmbItemType {
    Directory,
    File,
}

/// Discovered input item emitted by `DirRead` (`vlc_readdir_helper_additem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbInputItem {
    pub uri: String,
    pub name: String,
    pub item_type: SmbItemType,
    pub is_net: bool,
    pub meta: VlcMeta,
    pub mtime: Option<i64>,
    pub size: Option<u64>,
}

/// Stream control queries handled by `Control()` in `modules/access/samba.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SmbStreamQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    CanFastSeek,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
}

/// Stream control responses returned by `SmbAccess::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SmbStreamControlValue {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

#[derive(Debug, Clone)]
enum SmbHandleMode {
    File { handle: u64, size: u64 },
    Directory { handle: u64, url: SmbUrl },
}

/// Open Samba access instance mirroring `stream_t` + `access_sys_t`.
pub struct SmbAccess<B: SmbClientBackend> {
    backend: B,
    mode: SmbHandleMode,
    credential: SmbCredential,
    config: SmbConfig,
    location: String,
    last_error: Option<String>,
    closed: bool,
}

impl<B: SmbClientBackend> SmbAccess<B> {
    /// Open an `smb://` stream or directory, mirroring `Open(vlc_object_t *)`.
    pub fn open<C: SmbCredentialProvider>(
        mut backend: B,
        raw_url: &str,
        config: SmbConfig,
        cred_provider: &mut C,
    ) -> VlcResult<Self> {
        backend.set_debug(0);
        if let Err(e) = backend.init_context() {
            backend.free_context();
            return Err(e.into());
        }

        let url = match SmbUrl::parse_fixup(raw_url) {
            Ok(u) => u,
            Err(e) => {
                backend.free_context();
                return Err(e);
            }
        };

        let decoded_path = match url.path.as_deref() {
            Some(p) => match uri_decode(p) {
                Ok(d) => Some(d),
                Err(e) => {
                    backend.free_context();
                    return Err(e);
                }
            },
            None => None,
        };

        let mut credential = SmbCredential::init_from_url(&url);
        credential.realm = config.smb_domain.clone();

        if cred_provider.credential_get(&mut credential, &config, None, None)
            == CredentialGetStatus::Interrupted
        {
            credential.clean();
            backend.free_context();
            return Err(VlcError::Generic("credential lookup interrupted".to_string()));
        }

        let host = url.host.as_deref().unwrap_or("");
        let uri;
        let is_dir;
        let size;

        loop {
            let candidate_uri = smb_get_uri(host, decoded_path.as_deref(), None);
            let mut auth = SmbAuthCredentials::default();
            smb_auth_fill(&credential, &mut auth);

            match backend.stat(&candidate_uri, &auth) {
                Ok(st) => {
                    uri = candidate_uri;
                    is_dir = st.is_dir;
                    size = st.size;
                    break;
                }
                Err(err) => {
                    // `smbc_stat()` fails on servers or shares; assume directory.
                    if !err.is_auth_retryable() {
                        uri = candidate_uri;
                        is_dir = true;
                        size = 0;
                        break;
                    }

                    let prompt = smb_login_dialog_text(host);
                    if cred_provider.credential_get(
                        &mut credential,
                        &config,
                        Some(SMB_LOGIN_DIALOG_TITLE),
                        Some(&prompt),
                    ) != CredentialGetStatus::Found
                    {
                        uri = candidate_uri;
                        is_dir = true;
                        size = 0;
                        break;
                    }
                }
            }
        }

        let mut auth = SmbAuthCredentials::default();
        smb_auth_fill(&credential, &mut auth);

        let mode = if is_dir {
            match backend.open_dir(&uri, &auth) {
                Ok(handle) => SmbHandleMode::Directory { handle, url },
                Err(e) => {
                    credential.clean();
                    backend.free_context();
                    return Err(VlcError::Generic(format!("cannot open {raw_url}: {e}")));
                }
            }
        } else {
            match backend.open_file(&uri, &auth) {
                Ok(handle) => SmbHandleMode::File { handle, size },
                Err(e) => {
                    credential.clean();
                    backend.free_context();
                    return Err(VlcError::Generic(format!("cannot open {raw_url}: {e}")));
                }
            }
        };

        cred_provider.credential_store(&credential);

        Ok(Self {
            backend,
            mode,
            credential,
            config,
            location: raw_url.to_string(),
            last_error: None,
            closed: false,
        })
    }

    /// Original URL/location passed when opening the stream.
    pub fn location(&self) -> &str {
        &self.location
    }

    /// Most recent non-fatal read error message, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Whether this access handle was opened as a directory (`pf_readdir != NULL`).
    pub fn is_directory(&self) -> bool {
        matches!(self.mode, SmbHandleMode::Directory { .. })
    }

    /// Seek to an absolute byte offset, mirroring `Seek(stream_t *, uint64_t)`.
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if pos >= i64::MAX as u64 {
            return Err(VlcError::Generic(format!("seek position out of range: {pos}")));
        }

        let handle = match self.mode {
            SmbHandleMode::File { handle, .. } => handle,
            SmbHandleMode::Directory { .. } => {
                return Err(VlcError::Unsupported(
                    "cannot seek on an SMB directory".to_string(),
                ));
            }
        };

        self.backend
            .seek_file(handle, pos)
            .map(|_| ())
            .map_err(|e| VlcError::Generic(format!("seek failed ({e})")))
    }

    /// Read up to `buf.len()` bytes (capped at `SMB_MAX_READ_LEN = 1 MiB`), mirroring `Read()`.
    ///
    /// Matches VLC's `Read`: on backend read failure, records the error message and returns `0`
    /// rather than propagating an error code (EOF / 0 bytes read).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let handle = match self.mode {
            SmbHandleMode::File { handle, .. } => handle,
            SmbHandleMode::Directory { .. } => {
                return Err(VlcError::Unsupported(
                    "cannot read bytes from an SMB directory".to_string(),
                ));
            }
        };

        let capped_len = buf.len().min(SMB_MAX_READ_LEN);
        match self.backend.read_file(handle, &mut buf[..capped_len]) {
            Ok(n) => {
                self.last_error = None;
                Ok(n)
            }
            Err(e) => {
                self.last_error = Some(format!("read failed ({e})"));
                Ok(0)
            }
        }
    }

    /// Enumerate all eligible entries in an opened SMB directory, mirroring `DirRead()`.
    pub fn dir_read(&mut self) -> VlcResult<Vec<SmbInputItem>> {
        let (handle, url) = match &self.mode {
            SmbHandleMode::Directory { handle, url } => (*handle, url.clone()),
            SmbHandleMode::File { .. } => {
                return Err(VlcError::Unsupported(
                    "cannot read directory entries from an SMB file".to_string(),
                ));
            }
        };

        let mut items = Vec::new();
        let mut auth = SmbAuthCredentials::default();
        smb_auth_fill(&self.credential, &mut auth);

        while let Some(entry) = self.backend.read_dir(handle).map_err(VlcError::from)? {
            let mut server = url.host.as_deref().unwrap_or("");
            let mut path = url.path.as_deref();
            let mut name: Option<&str> = Some(entry.name.as_str());

            let item_type = match entry.smbc_type {
                SmbDirentType::Server | SmbDirentType::Workgroup => {
                    server = url.host.as_deref().unwrap_or("");
                    path = None;
                    name = None;
                    SmbItemType::Directory
                }
                SmbDirentType::FileShare | SmbDirentType::Dir => SmbItemType::Directory,
                SmbDirentType::File => SmbItemType::File,
                SmbDirentType::PrinterShare
                | SmbDirentType::CommsShare
                | SmbDirentType::IpcShare
                | SmbDirentType::Link
                | SmbDirentType::Other(_) => continue,
            };

            let encoded_name = name.map(uri_encode_component);
            let uri = smb_get_uri(server, path, encoded_name.as_deref());
            let st = self.backend.stat(&uri, &auth).ok();

            let mut meta = VlcMeta::new();
            meta.set("title", entry.name.as_str());

            items.push(SmbInputItem {
                uri,
                name: entry.name,
                item_type,
                is_net: true,
                meta,
                mtime: st.map(|s| s.mtime),
                size: st.map(|s| s.size),
            });
        }

        Ok(items)
    }

    /// Handle `STREAM_*` control queries, mirroring `Control()`.
    pub fn control(&self, query: SmbStreamQuery) -> VlcResult<SmbStreamControlValue> {
        match query {
            SmbStreamQuery::CanSeek
            | SmbStreamQuery::CanPause
            | SmbStreamQuery::CanControlPace
            | SmbStreamQuery::CanDownload => Ok(SmbStreamControlValue::Bool(true)),

            SmbStreamQuery::CanFastSeek => Ok(SmbStreamControlValue::Bool(false)),

            SmbStreamQuery::GetSize => match self.mode {
                SmbHandleMode::Directory { .. } => {
                    Err(VlcError::Generic("directory size unavailable".to_string()))
                }
                SmbHandleMode::File { size, .. } => Ok(SmbStreamControlValue::Size(size)),
            },

            SmbStreamQuery::GetPtsDelay => Ok(SmbStreamControlValue::PtsDelay(vlc_tick_from_ms(
                self.config.network_caching_ms,
            ))),

            SmbStreamQuery::SetPauseState(_) => Ok(SmbStreamControlValue::Ack),
        }
    }

    /// Explicitly close the SMB access handle and release backend resources (`Close`).
    pub fn close(mut self) -> VlcResult<()> {
        self.close_internal()
    }

    fn close_internal(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        self.credential.clean();
        let res = match self.mode {
            SmbHandleMode::Directory { handle, .. } => self.backend.close_dir(handle),
            SmbHandleMode::File { handle, .. } => self.backend.close_file(handle),
        };
        self.backend.free_context();
        res.map_err(VlcError::from)
    }
}

impl<B: SmbClientBackend> Drop for SmbAccess<B> {
    fn drop(&mut self) {
        let _ = self.close_internal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockLifecycle {
        closed_handles: Vec<u64>,
        freed: bool,
    }

    struct MockFile {
        data: Vec<u8>,
        pos: usize,
        mtime: i64,
    }

    struct MockDir {
        entries: Vec<SmbDirEntry>,
        cursor: usize,
    }

    struct MockSmbBackend {
        files: HashMap<String, Vec<u8>>,
        file_mtimes: HashMap<String, i64>,
        dirs: HashMap<String, Vec<SmbDirEntry>>,
        open_files: HashMap<u64, MockFile>,
        open_dirs: HashMap<u64, MockDir>,
        next_handle: u64,
        require_auth_until_user: Option<String>,
        lifecycle: Rc<RefCell<MockLifecycle>>,
    }

    impl MockSmbBackend {
        fn new() -> Self {
            Self {
                files: HashMap::new(),
                file_mtimes: HashMap::new(),
                dirs: HashMap::new(),
                open_files: HashMap::new(),
                open_dirs: HashMap::new(),
                next_handle: 1,
                require_auth_until_user: None,
                lifecycle: Rc::new(RefCell::new(MockLifecycle::default())),
            }
        }

        fn check_auth(&self, auth: &SmbAuthCredentials) -> Result<(), SmbBackendError> {
            if let Some(required) = &self.require_auth_until_user {
                if &auth.username != required {
                    return Err(SmbBackendError::PermissionDenied);
                }
            }
            Ok(())
        }
    }

    impl SmbClientBackend for MockSmbBackend {
        fn set_debug(&mut self, _level: i32) {}

        fn init_context(&mut self) -> Result<(), SmbBackendError> {
            Ok(())
        }

        fn free_context(&mut self) {
            self.lifecycle.borrow_mut().freed = true;
        }

        fn stat(&mut self, uri: &str, auth: &SmbAuthCredentials) -> Result<SmbStat, SmbBackendError> {
            self.check_auth(auth)?;
            if let Some(data) = self.files.get(uri) {
                return Ok(SmbStat {
                    size: data.len() as u64,
                    mtime: *self.file_mtimes.get(uri).unwrap_or(&0),
                    is_dir: false,
                });
            }
            if self.dirs.contains_key(uri) {
                return Ok(SmbStat {
                    size: 0,
                    mtime: 1_700_000_000,
                    is_dir: true,
                });
            }
            Err(SmbBackendError::NotFound)
        }

        fn open_file(
            &mut self,
            uri: &str,
            auth: &SmbAuthCredentials,
        ) -> Result<u64, SmbBackendError> {
            self.check_auth(auth)?;
            let data = self
                .files
                .get(uri)
                .cloned()
                .ok_or(SmbBackendError::NotFound)?;
            let handle = self.next_handle;
            self.next_handle += 1;
            let mtime = *self.file_mtimes.get(uri).unwrap_or(&0);
            self.open_files
                .insert(handle, MockFile { data, pos: 0, mtime });
            Ok(handle)
        }

        fn read_file(&mut self, handle: u64, buf: &mut [u8]) -> Result<usize, SmbBackendError> {
            let f = self
                .open_files
                .get_mut(&handle)
                .ok_or_else(|| SmbBackendError::InvalidOperation("bad file handle".into()))?;
            let _ = f.mtime;
            let avail = f.data.len().saturating_sub(f.pos);
            let n = avail.min(buf.len());
            buf[..n].copy_from_slice(&f.data[f.pos..f.pos + n]);
            f.pos += n;
            Ok(n)
        }

        fn seek_file(&mut self, handle: u64, pos: u64) -> Result<u64, SmbBackendError> {
            let f = self
                .open_files
                .get_mut(&handle)
                .ok_or_else(|| SmbBackendError::InvalidOperation("bad file handle".into()))?;
            let target = pos as usize;
            if target > f.data.len() {
                return Err(SmbBackendError::InvalidOperation("seek past EOF".into()));
            }
            f.pos = target;
            Ok(pos)
        }

        fn close_file(&mut self, handle: u64) -> Result<(), SmbBackendError> {
            self.open_files.remove(&handle);
            self.lifecycle.borrow_mut().closed_handles.push(handle);
            Ok(())
        }

        fn open_dir(
            &mut self,
            uri: &str,
            auth: &SmbAuthCredentials,
        ) -> Result<u64, SmbBackendError> {
            self.check_auth(auth)?;
            let entries = self
                .dirs
                .get(uri)
                .cloned()
                .ok_or(SmbBackendError::NotFound)?;
            let handle = self.next_handle;
            self.next_handle += 1;
            self.open_dirs.insert(handle, MockDir { entries, cursor: 0 });
            Ok(handle)
        }

        fn read_dir(&mut self, handle: u64) -> Result<Option<SmbDirEntry>, SmbBackendError> {
            let d = self
                .open_dirs
                .get_mut(&handle)
                .ok_or_else(|| SmbBackendError::InvalidOperation("bad dir handle".into()))?;
            if d.cursor >= d.entries.len() {
                return Ok(None);
            }
            let entry = d.entries[d.cursor].clone();
            d.cursor += 1;
            Ok(Some(entry))
        }

        fn close_dir(&mut self, handle: u64) -> Result<(), SmbBackendError> {
            self.open_dirs.remove(&handle);
            self.lifecycle.borrow_mut().closed_handles.push(handle);
            Ok(())
        }
    }

    struct PromptCredentialProvider {
        prompted: bool,
        user: String,
        pass: String,
    }

    impl SmbCredentialProvider for PromptCredentialProvider {
        fn credential_get(
            &mut self,
            cred: &mut SmbCredential,
            config: &SmbConfig,
            dialog_title: Option<&str>,
            _dialog_text: Option<&str>,
        ) -> CredentialGetStatus {
            if dialog_title.is_some() {
                self.prompted = true;
                cred.username = Some(self.user.clone());
                cred.password = Some(self.pass.clone());
                return CredentialGetStatus::Found;
            }
            if cred.realm.is_none() {
                cred.realm = config.smb_domain.clone();
            }
            CredentialGetStatus::Found
        }
    }

    #[test]
    fn test_smb_uri_helpers_and_url_parse() {
        assert_eq!(smb_get_uri("fileserver", None, None), "smb://fileserver");
        assert_eq!(
            smb_get_uri("fileserver", Some("/media"), Some("clip 1.mkv")),
            "smb://fileserver/media/clip 1.mkv"
        );
        assert_eq!(uri_encode_component("clip 1.mkv"), "clip%201.mkv");
        assert_eq!(
            uri_decode("/media/clip%201.mkv").unwrap(),
            "/media/clip 1.mkv"
        );

        let url = SmbUrl::parse_fixup("smb://alice:s3cr%20t@nas.local:445/share/my file.mp4")
            .unwrap();
        assert_eq!(url.protocol.as_deref(), Some("smb"));
        assert_eq!(url.username.as_deref(), Some("alice"));
        assert_eq!(url.password.as_deref(), Some("s3cr t"));
        assert_eq!(url.host.as_deref(), Some("nas.local"));
        assert_eq!(url.port, Some(445));
        assert_eq!(url.path.as_deref(), Some("/share/my%20file.mp4"));
    }

    #[test]
    fn test_smb_auth_kb5026436_guest_password_fallback() {
        let cred_guest = SmbCredential {
            realm: Some("WORKGROUP".into()),
            username: Some("guest".into()),
            password: None,
        };
        let mut auth = SmbAuthCredentials::default();
        smb_auth_fill(&cred_guest, &mut auth);
        assert_eq!(auth.workgroup, "WORKGROUP");
        assert_eq!(auth.username, "guest");
        assert_eq!(auth.password, "guest");

        let cred_explicit = SmbCredential {
            realm: None,
            username: Some("admin".into()),
            password: Some("hunter2".into()),
        };
        let mut auth2 = SmbAuthCredentials::default();
        smb_auth_fill(&cred_explicit, &mut auth2);
        assert_eq!(auth2.username, "admin");
        assert_eq!(auth2.password, "hunter2");
    }

    #[test]
    fn test_file_open_read_cap_seek_and_control() {
        let mut backend = MockSmbBackend::new();
        let lifecycle = Rc::clone(&backend.lifecycle);
        let payload = vec![0xAB; SMB_MAX_READ_LEN + 64];
        backend
            .files
            .insert("smb://nas/share/big file.bin".into(), payload.clone());

        let config = SmbConfig {
            network_caching_ms: 1500,
            ..Default::default()
        };
        let mut creds = ConfigOnlyCredentialProvider;
        let mut access = SmbAccess::open(
            backend,
            "smb://nas/share/big%20file.bin",
            config,
            &mut creds,
        )
        .unwrap();

        assert!(!access.is_directory());
        assert_eq!(
            access.control(SmbStreamQuery::CanSeek).unwrap(),
            SmbStreamControlValue::Bool(true)
        );
        assert_eq!(
            access.control(SmbStreamQuery::CanFastSeek).unwrap(),
            SmbStreamControlValue::Bool(false)
        );
        assert_eq!(
            access.control(SmbStreamQuery::GetSize).unwrap(),
            SmbStreamControlValue::Size(payload.len() as u64)
        );
        assert_eq!(
            access.control(SmbStreamQuery::GetPtsDelay).unwrap(),
            SmbStreamControlValue::PtsDelay(vlc_tick_from_ms(1500))
        );

        let mut huge_buf = vec![0u8; SMB_MAX_READ_LEN + 256];
        let n1 = access.read(&mut huge_buf).unwrap();
        assert_eq!(n1, SMB_MAX_READ_LEN);

        assert!(access.seek(i64::MAX as u64).is_err());
        access.seek(SMB_MAX_READ_LEN as u64).unwrap();
        let mut tail = [0u8; 128];
        let n2 = access.read(&mut tail).unwrap();
        assert_eq!(n2, 64);
        assert!(tail[..64].iter().all(|&b| b == 0xAB));

        access.close().unwrap();
        assert!(lifecycle.borrow().freed);
        assert_eq!(lifecycle.borrow().closed_handles, vec![1]);
    }

    #[test]
    fn test_dir_read_filtering_and_auth_retry() {
        let mut backend = MockSmbBackend::new();
        backend.require_auth_until_user = Some("neil".into());
        backend.dirs.insert(
            "smb://nas/share".into(),
            vec![
                SmbDirEntry {
                    smbc_type: SmbDirentType::IpcShare,
                    name: "IPC$".into(),
                    comment: String::new(),
                },
                SmbDirEntry {
                    smbc_type: SmbDirentType::Dir,
                    name: "Movies".into(),
                    comment: String::new(),
                },
                SmbDirEntry {
                    smbc_type: SmbDirentType::File,
                    name: "Demo Video.mp4".into(),
                    comment: String::new(),
                },
                SmbDirEntry {
                    smbc_type: SmbDirentType::Server,
                    name: "NAS2".into(),
                    comment: String::new(),
                },
            ],
        );
        backend
            .files
            .insert("smb://nas/share/Demo%20Video.mp4".into(), vec![1, 2, 3, 4]);
        backend
            .file_mtimes
            .insert("smb://nas/share/Demo%20Video.mp4".into(), 1_700_000_123);

        let mut creds = PromptCredentialProvider {
            prompted: false,
            user: "neil".into(),
            pass: "pw".into(),
        };
        let mut access =
            SmbAccess::open(backend, "smb://nas/share", SmbConfig::default(), &mut creds).unwrap();

        assert!(creds.prompted);
        assert!(access.is_directory());
        assert!(access.control(SmbStreamQuery::GetSize).is_err());

        let items = access.dir_read().unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].uri, "smb://nas/share/Movies");
        assert_eq!(items[0].item_type, SmbItemType::Directory);
        assert_eq!(items[1].uri, "smb://nas/share/Demo%20Video.mp4");
        assert_eq!(items[1].name, "Demo Video.mp4");
        assert_eq!(items[1].item_type, SmbItemType::File);
        assert_eq!(items[1].size, Some(4));
        assert_eq!(items[1].mtime, Some(1_700_000_123));
        assert_eq!(items[2].uri, "smb://nas");
        assert_eq!(items[2].item_type, SmbItemType::Directory);
        assert!(items.iter().all(|i| i.is_net));
    }
}
