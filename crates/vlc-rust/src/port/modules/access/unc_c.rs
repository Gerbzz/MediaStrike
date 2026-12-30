//! Pure-Rust port of `videolan/vlc` `modules/access/unc.c`:
//! Microsoft Windows Universal Naming Convention (UNC / SMB) input module.
//!
//! Upstream provenance:
//! - Source file: `modules/access/unc.c` (and option strings from `modules/access/smb_common.h`)
//! - Copyright (C) 2001-2015 VLC authors and VideoLAN (Author: Gildas Bazin)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fs::{self, File, OpenOptions};
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_ms};

/// VLC module short name.
pub const MODULE_SHORTNAME: &str = "UNC";
/// VLC module description.
pub const MODULE_DESCRIPTION: &str = "UNC input";
/// VLC module help string.
pub const MODULE_HELP: &str = "Microsoft Windows networking (UNC) input";
/// VLC module capability.
pub const MODULE_CAPABILITY: &str = "access";
/// VLC module priority score.
pub const MODULE_SCORE: i32 = 0;
/// VLC module shortcut.
pub const MODULE_SHORTCUT: &str = "smb";

/// Module option name for SMB username.
pub const OPT_SMB_USER: &str = "smb-user";
/// Module option name for SMB password.
pub const OPT_SMB_PWD: &str = "smb-pwd";
/// Module option name for SMB domain/workgroup.
pub const OPT_SMB_DOMAIN: &str = "smb-domain";
/// Inherited option name for network caching in milliseconds.
pub const OPT_NETWORK_CACHING: &str = "network-caching";

/// Option label for SMB username (`smb_common.h`).
pub const SMB_USER_TEXT: &str = "Username";
/// Option help text for SMB username (`smb_common.h`).
pub const SMB_USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";
/// Option label for SMB password (`smb_common.h`).
pub const SMB_PASS_TEXT: &str = "Password";
/// Option help text for SMB password (`smb_common.h`).
pub const SMB_PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";
/// Option label for SMB domain (`smb_common.h`).
pub const SMB_DOMAIN_TEXT: &str = "SMB domain";
/// Option help text for SMB domain (`smb_common.h`).
pub const SMB_DOMAIN_LONGTEXT: &str =
    "Domain/Workgroup that will be used for the connection.";
/// Login dialog title (`smb_common.h`).
pub const SMB_LOGIN_DIALOG_TITLE: &str = "SMB authentication required";
/// Login dialog template (`smb_common.h`).
pub const SMB_LOGIN_DIALOG_TEXT: &str =
    "The computer (%s) you are trying to connect to requires authentication.\n\
     Please provide a username (ideally a domain name using the format DOMAIN;username) \
     and a password.";

/// Share type flag marking administrative/special shares (`IPC$`, `ADMIN$`, `C$`, etc.).
pub const STYPE_SPECIAL: u32 = 0x8000_0000;
/// Standard disk share type (`STYPE_DISKTREE`).
pub const STYPE_DISKTREE: u32 = 0x0000_0000;

/// Sentinel file size when `GetFileSizeEx` fails (`LONG_LONG_MIN` in `unc.c`).
pub const UNKNOWN_FILE_SIZE: i64 = i64::MIN;

/// Formats `SMB_LOGIN_DIALOG_TEXT` for a target host.
pub fn format_login_dialog_text(host: &str) -> String {
    SMB_LOGIN_DIALOG_TEXT.replacen("%s", host, 1)
}

/// Configuration options inherited by the UNC access module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncModuleConfig {
    pub smb_user: Option<String>,
    pub smb_pwd: Option<String>,
    pub smb_domain: Option<String>,
    pub network_caching_ms: i64,
}

impl Default for UncModuleConfig {
    fn default() -> Self {
        Self {
            smb_user: None,
            smb_pwd: None,
            smb_domain: None,
            network_caching_ms: 1_000,
        }
    }
}

/// Parsed URL components corresponding to `vlc_url_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcUrl {
    pub scheme: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub path: Option<String>,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl VlcUrl {
    /// Parses a URL string in the spirit of `vlc_UrlParseFixup`.
    ///
    /// Supports `smb://[[domain;]user[:password]@]host[:port][/path][?query][#fragment]`
    /// as well as UNC-like `//host/share/path` or `\\host\share\path`.
    pub fn parse_fixup(raw_url: &str) -> VlcResult<Self> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty URL".to_owned()));
        }

        // Normalize backslashes before splitting authority/path for UNC inputs.
        let normalized;
        let input = if trimmed.starts_with("\\\\") {
            normalized = trimmed.replace('\\', "/");
            normalized.as_str()
        } else {
            trimmed
        };

        let (scheme, after_scheme) = if let Some(idx) = input.find("://") {
            let s = &input[..idx];
            if s.is_empty() {
                return Err(VlcError::InvalidArg("missing URL scheme".to_owned()));
            }
            (Some(s.to_ascii_lowercase()), &input[idx + 3..])
        } else if let Some(rest) = input.strip_prefix("//") {
            (None, rest)
        } else {
            return Err(VlcError::InvalidArg(format!(
                "URL lacks scheme or UNC prefix: {raw_url}"
            )));
        };

        let (without_frag, fragment) = match after_scheme.split_once('#') {
            Some((left, frag)) => (left, Some(frag.to_owned())),
            None => (after_scheme, None),
        };

        let (before_query, query) = match without_frag.split_once('?') {
            Some((left, q)) => (left, Some(q.to_owned())),
            None => (without_frag, None),
        };

        let (authority, path) = match before_query.find('/') {
            Some(idx) => {
                let p = &before_query[idx..];
                (&before_query[..idx], Some(p.to_owned()))
            }
            None => (before_query, None),
        };

        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((u, hp)) => (Some(u), hp),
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
        if host.is_none() {
            return Err(VlcError::InvalidArg("missing host in UNC/SMB URL".to_owned()));
        }

        Ok(Self {
            scheme,
            username,
            password,
            host,
            port,
            path,
            query,
            fragment,
        })
    }
}

fn parse_host_port(hostport: &str) -> VlcResult<(Option<String>, Option<u16>)> {
    if hostport.is_empty() {
        return Ok((None, None));
    }
    if let Some(rest) = hostport.strip_prefix('[') {
        let close = rest
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".to_owned()))?;
        let host = &rest[..close];
        let after = &rest[close + 1..];
        let port = if let Some(p_str) = after.strip_prefix(':') {
            Some(
                p_str
                    .parse::<u16>()
                    .map_err(|_| VlcError::InvalidArg(format!("invalid port: {p_str}")))?,
            )
        } else if after.is_empty() {
            None
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing authority chars: {after}"
            )));
        };
        return Ok((Some(host.to_owned()), port));
    }

    match hostport.rsplit_once(':') {
        Some((h, p_str)) if !h.is_empty() && !p_str.is_empty() => {
            let port = p_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port: {p_str}")))?;
            Ok((Some(h.to_owned()), Some(port)))
        }
        _ => Ok((Some(hostport.to_owned()), None)),
    }
}

/// Percent-decodes a URI component (`vlc_uri_decode_duplicate`).
pub fn uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "incomplete percent-encoding in URI".to_owned(),
                ));
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in URI escape".to_owned())
            })?;
            let lo = hex_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in URI escape".to_owned())
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out)
        .map_err(|_| VlcError::InvalidArg("percent-decoded URI is not valid UTF-8".to_owned()))
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Builds the Windows `NETRESOURCE.lpRemoteName` (`\\server\share` or `\\server\`),
/// matching `Win32AddConnection` in `modules/access/unc.c`.
pub fn build_unc_remote_name(server: &str, share: Option<&str>) -> String {
    match share {
        Some(s) if !s.is_empty() => {
            // C code: `int slen = strcspn(++share, "/");`
            let stripped = s.strip_prefix('/').unwrap_or(s);
            let share_name = match stripped.find('/') {
                Some(idx) => &stripped[..idx],
                None => stripped,
            };
            format!("\\\\{server}\\{share_name}")
        }
        _ => format!("\\\\{server}\\"),
    }
}

/// Builds a UNC path (`//server[/share_path][/name]`), matching `smb_get_uri` in
/// `modules/access/unc.c`.
pub fn smb_get_unc_path(
    server: &str,
    share_path: Option<&str>,
    name: Option<&str>,
) -> VlcResult<String> {
    if server.is_empty() {
        return Err(VlcError::InvalidArg("UNC server must not be empty".to_owned()));
    }
    let sp = share_path.unwrap_or("");
    let (sep, item) = match name {
        Some(n) => ("/", n),
        None => ("", ""),
    };
    Ok(format!("//{server}{sp}{sep}{item}"))
}

/// Prepends the `file:` scheme onto a `//`-prefixed UNC path as done by `DirRead`.
pub fn format_dir_item_uri(unc_path: &str) -> String {
    format!("file:{unc_path}")
}

/// Converts a `//server/share/path` UNC path into Windows `\\server\share\path` form.
pub fn unc_slash_to_backslash(unc_path: &str) -> String {
    unc_path.replace('/', "\\")
}

/// Outcome of `Win32AddConnection`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetConnectStatus {
    Connected,
    AlreadyConnected,
    Failed(String),
}

/// File attributes inspected during `Open`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct UncFileAttributes {
    pub is_directory: bool,
}

/// Network share entry returned by `NetShareEnum(..., level 1, ...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareInfo1 {
    pub netname: String,
    pub share_type: u32,
}

impl ShareInfo1 {
    /// Returns `true` if `STYPE_SPECIAL` is set (`IPC$`, `ADMIN$`, etc.).
    pub const fn is_special(&self) -> bool {
        (self.share_type & STYPE_SPECIAL) != 0
    }
}

/// Input item classification used by `DirRead` (`vlc_readdir_helper_additem`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum InputItemType {
    Directory,
    File,
}

/// Directory entry produced by `DirRead`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UncDirItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub is_net: bool,
}

/// Credential state modeled after `vlc_credential`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UncCredential {
    pub username: Option<String>,
    pub password: Option<String>,
    pub realm: Option<String>,
}

impl UncCredential {
    /// Initializes credentials from URL and `smb-domain` option.
    pub fn from_url_and_domain(url: &VlcUrl, domain: Option<&str>) -> Self {
        Self {
            username: url.username.clone(),
            password: url.password.clone(),
            realm: domain.map(str::to_owned),
        }
    }
}

/// Credential resolution/prompting abstraction (`vlc_credential_get` / `vlc_credential_store`).
pub trait CredentialProvider {
    /// Initial non-interactive credential lookup (`vlc_credential_get` before loop).
    /// Returns `Err` on cancellation (`-EINTR`).
    fn get_initial(
        &mut self,
        cred: &mut UncCredential,
        config: &UncModuleConfig,
    ) -> VlcResult<()>;

    /// Interactive/fallback credential step inside the `Open` loop.
    /// Returns `Ok(true)` if new credentials were provided to retry, or `Ok(false)` to proceed.
    fn prompt_retry(
        &mut self,
        cred: &mut UncCredential,
        title: &str,
        text: &str,
        host: &str,
    ) -> VlcResult<bool>;

    /// Persists accepted credentials (`vlc_credential_store`).
    fn store(&mut self, cred: &UncCredential);
}

/// Default non-interactive credential provider inheriting `smb-user` / `smb-pwd`.
#[derive(Debug, Default)]
pub struct DefaultCredentialProvider {
    pub stored: Option<UncCredential>,
}

impl CredentialProvider for DefaultCredentialProvider {
    fn get_initial(
        &mut self,
        cred: &mut UncCredential,
        config: &UncModuleConfig,
    ) -> VlcResult<()> {
        if cred.username.is_none() {
            cred.username = config.smb_user.clone();
        }
        if cred.password.is_none() {
            cred.password = config.smb_pwd.clone();
        }
        Ok(())
    }

    fn prompt_retry(
        &mut self,
        _cred: &mut UncCredential,
        _title: &str,
        _text: &str,
        _host: &str,
    ) -> VlcResult<bool> {
        Ok(false)
    }

    fn store(&mut self, cred: &UncCredential) {
        self.stored = Some(cred.clone());
    }
}

/// Readable and seekable file handle abstraction for UNC streams.
pub trait UncFileHandle {
    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn seek_pos(&mut self, pos: u64) -> VlcResult<()>;
    fn file_size(&self) -> VlcResult<i64>;
}

/// Backend abstraction encapsulating Windows Win32 UNC & NetAPI calls.
pub trait UncBackend {
    type Handle: UncFileHandle;

    fn add_connection(
        &mut self,
        remote_name: &str,
        user: Option<&str>,
        pwd: Option<&str>,
    ) -> NetConnectStatus;

    fn get_file_attributes(&self, unc_path: &str) -> Option<UncFileAttributes>;

    fn open_file(&mut self, unc_path: &str) -> VlcResult<Self::Handle>;

    fn enum_shares(&self, host: &str) -> VlcResult<Vec<ShareInfo1>>;
}

/// Standard-library filesystem file handle wrapper.
#[derive(Debug)]
pub struct StdUncFileHandle {
    file: File,
}

impl UncFileHandle for StdUncFileHandle {
    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.file
            .read(buf)
            .map_err(|e| VlcError::Io(format!("read failed: {e}")))
    }

    fn seek_pos(&mut self, pos: u64) -> VlcResult<()> {
        self.file
            .seek(SeekFrom::Start(pos))
            .map(|_| ())
            .map_err(|e| VlcError::Io(format!("seek failed: {e}")))
    }

    fn file_size(&self) -> VlcResult<i64> {
        let len = self
            .file
            .metadata()
            .map_err(|e| VlcError::Io(format!("GetFileSizeEx failed: {e}")))?
            .len();
        i64::try_from(len).map_err(|_| VlcError::Generic("file size exceeds i64::MAX".to_owned()))
    }
}

/// Pure-Rust `std::fs` backend for UNC/local paths without Win32 FFI.
#[derive(Debug, Default)]
pub struct StdUncBackend {
    root_override: Option<PathBuf>,
}

impl StdUncBackend {
    /// Creates a standard backend operating on OS paths directly.
    pub fn new() -> Self {
        Self { root_override: None }
    }

    /// Creates a standard backend anchored under `root` (useful for testing against temp dirs).
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self {
            root_override: Some(root.into()),
        }
    }

    fn resolve_path(&self, unc_path: &str) -> PathBuf {
        if let Some(root) = &self.root_override {
            let rel = unc_path.trim_start_matches('/');
            root.join(rel)
        } else if cfg!(windows) {
            PathBuf::from(unc_slash_to_backslash(unc_path))
        } else {
            PathBuf::from(unc_path)
        }
    }
}

impl UncBackend for StdUncBackend {
    type Handle = StdUncFileHandle;

    fn add_connection(
        &mut self,
        _remote_name: &str,
        _user: Option<&str>,
        _pwd: Option<&str>,
    ) -> NetConnectStatus {
        NetConnectStatus::AlreadyConnected
    }

    fn get_file_attributes(&self, unc_path: &str) -> Option<UncFileAttributes> {
        let path = self.resolve_path(unc_path);
        fs::metadata(&path).ok().map(|meta| UncFileAttributes {
            is_directory: meta.is_dir(),
        })
    }

    fn open_file(&mut self, unc_path: &str) -> VlcResult<Self::Handle> {
        let path = self.resolve_path(unc_path);
        let file = OpenOptions::new()
            .read(true)
            .open(&path)
            .map_err(|e| VlcError::Io(format!("cannot open {}: {e}", path.display())))?;
        Ok(StdUncFileHandle { file })
    }

    fn enum_shares(&self, host: &str) -> VlcResult<Vec<ShareInfo1>> {
        let dir = match &self.root_override {
            Some(root) => root.join(host),
            None => Path::new(&format!("//{host}")).to_path_buf(),
        };
        let entries = fs::read_dir(&dir)
            .map_err(|e| VlcError::Io(format!("share enumeration failed for {host}: {e}")))?;
        let mut shares = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| VlcError::Io(e.to_string()))?;
            let is_dir = entry
                .file_type()
                .map(|ft| ft.is_dir())
                .unwrap_or(false);
            if is_dir {
                let netname = entry.file_name().to_string_lossy().into_owned();
                shares.push(ShareInfo1 {
                    netname,
                    share_type: STYPE_DISKTREE,
                });
            }
        }
        Ok(shares)
    }
}

/// Stream control queries handled by `Control()` in `modules/access/unc.c`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum StreamControlQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    CanFastSeek,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Stream control query response.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum StreamControlResponse {
    Bool(bool),
    Size(u64),
    Tick(VlcTick),
    Ack,
}

/// Internal module state corresponding to `access_sys_t`.
#[derive(Debug)]
pub struct AccessSys<H> {
    pub handle: Option<H>,
    pub size: i64,
    pub url: Option<VlcUrl>,
}

/// Open UNC/SMB access stream instance.
#[derive(Debug)]
pub struct UncAccess<B: UncBackend> {
    pub sys: AccessSys<B::Handle>,
    pub is_dir: bool,
    pub config: UncModuleConfig,
    pub backend: B,
    pub last_connection_status: Option<NetConnectStatus>,
}

impl<B: UncBackend> UncAccess<B> {
    /// Opens a UNC/SMB stream or directory (`Open()` in `modules/access/unc.c`).
    pub fn open(
        raw_url: &str,
        config: UncModuleConfig,
        mut backend: B,
        creds: &mut dyn CredentialProvider,
    ) -> VlcResult<Self> {
        let url = VlcUrl::parse_fixup(raw_url)?;
        let decoded_path = match url.path.as_deref() {
            Some(p) => Some(uri_decode(p)?),
            None => None,
        };
        let host = url
            .host
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("missing host".to_owned()))?;

        let mut credential =
            UncCredential::from_url_and_domain(&url, config.smb_domain.as_deref());
        creds.get_initial(&mut credential, &config)?;

        let mut target_unc_path: Option<String> = None;
        let mut is_dir = false;
        let mut last_conn_status = None;
        const MAX_CREDENTIAL_ATTEMPTS: usize = 8;

        for _ in 0..MAX_CREDENTIAL_ATTEMPTS {
            if let Some(user) = credential.username.as_deref() {
                let remote = build_unc_remote_name(host, decoded_path.as_deref());
                last_conn_status = Some(backend.add_connection(
                    &remote,
                    Some(user),
                    credential.password.as_deref(),
                ));
            }

            let unc_path = smb_get_unc_path(host, decoded_path.as_deref(), None)?;
            match backend.get_file_attributes(&unc_path) {
                Some(attrs) => {
                    is_dir = attrs.is_directory;
                    target_unc_path = Some(unc_path);

                    let dialog_text = format_login_dialog_text(host);
                    let retry = creds.prompt_retry(
                        &mut credential,
                        SMB_LOGIN_DIALOG_TITLE,
                        &dialog_text,
                        host,
                    )?;
                    if !retry {
                        break;
                    }
                }
                None => {
                    target_unc_path = None;
                    break;
                }
            }
        }

        creds.store(&credential);

        let unc_path = target_unc_path
            .ok_or_else(|| VlcError::Generic(format!("cannot access UNC path for {raw_url}")))?;

        let sys = if is_dir {
            AccessSys {
                handle: None,
                size: UNKNOWN_FILE_SIZE,
                url: Some(url),
            }
        } else {
            let handle = backend.open_file(&unc_path)?;
            let size = handle.file_size().unwrap_or(UNKNOWN_FILE_SIZE);
            AccessSys {
                handle: Some(handle),
                size,
                url: None,
            }
        };

        Ok(Self {
            sys,
            is_dir,
            config,
            backend,
            last_connection_status: last_conn_status,
        })
    }

    /// Seeks to `pos` in an open file stream (`Seek()` in `modules/access/unc.c`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if pos >= i64::MAX as u64 {
            return Err(VlcError::Generic(
                "seek position exceeds signed 64-bit maximum".to_owned(),
            ));
        }
        let handle = self
            .sys
            .handle
            .as_mut()
            .ok_or_else(|| VlcError::Generic("cannot seek on directory stream".to_owned()))?;
        handle.seek_pos(pos)
    }

    /// Reads bytes from an open file stream (`Read()` in `modules/access/unc.c`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let handle = self
            .sys
            .handle
            .as_mut()
            .ok_or_else(|| VlcError::Generic("cannot read from directory stream".to_owned()))?;
        handle.read_bytes(buf)
    }

    /// Enumerates non-special network shares for a server (`DirRead()` in `modules/access/unc.c`).
    pub fn dir_read(&self) -> VlcResult<Vec<UncDirItem>> {
        let url = self
            .sys
            .url
            .as_ref()
            .ok_or_else(|| VlcError::Generic("directory URL not initialized".to_owned()))?;
        let host = url
            .host
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("missing host for share enum".to_owned()))?;

        let shares = self.backend.enum_shares(host)?;
        let mut items = Vec::new();
        for share in shares {
            if share.is_special() {
                continue;
            }
            let unc_path =
                smb_get_unc_path(host, url.path.as_deref(), Some(&share.netname))?;
            let uri = format_dir_item_uri(&unc_path);
            items.push(UncDirItem {
                uri,
                name: share.netname,
                item_type: InputItemType::Directory,
                is_net: true,
            });
        }
        Ok(items)
    }

    /// Handles stream control queries (`Control()` in `modules/access/unc.c`).
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace => Ok(StreamControlResponse::Bool(true)),
            StreamControlQuery::CanFastSeek => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::GetSize => {
                if self.is_dir || self.sys.size == UNKNOWN_FILE_SIZE {
                    return Err(VlcError::Generic("stream size unavailable".to_owned()));
                }
                let size_u64 = u64::try_from(self.sys.size).map_err(|_| {
                    VlcError::Generic("negative stream size".to_owned())
                })?;
                Ok(StreamControlResponse::Size(size_u64))
            }
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::Tick(
                vlc_tick_from_ms(self.config.network_caching_ms),
            )),
            StreamControlQuery::SetPauseState(_) => Ok(StreamControlResponse::Ack),
            StreamControlQuery::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "unsupported stream control query {code}"
            ))),
        }
    }

    /// Closes the stream handle and clears URL state (`Close()` in `modules/access/unc.c`).
    pub fn close(mut self) {
        self.sys.url = None;
        self.sys.handle = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::Cursor;

    struct MemHandle {
        cursor: Cursor<Vec<u8>>,
        report_unknown_size: bool,
    }

    impl UncFileHandle for MemHandle {
        fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            self.cursor
                .read(buf)
                .map_err(|e| VlcError::Io(e.to_string()))
        }

        fn seek_pos(&mut self, pos: u64) -> VlcResult<()> {
            self.cursor
                .seek(SeekFrom::Start(pos))
                .map(|_| ())
                .map_err(|e| VlcError::Io(e.to_string()))
        }

        fn file_size(&self) -> VlcResult<i64> {
            if self.report_unknown_size {
                Err(VlcError::Generic("size unavailable".to_owned()))
            } else {
                Ok(self.cursor.get_ref().len() as i64)
            }
        }
    }

    struct MockUncBackend {
        files: HashMap<String, Vec<u8>>,
        dirs: Vec<String>,
        shares: HashMap<String, Vec<ShareInfo1>>,
        connections: Vec<(String, Option<String>, Option<String>)>,
        unknown_size: bool,
    }

    impl MockUncBackend {
        fn new() -> Self {
            Self {
                files: HashMap::new(),
                dirs: Vec::new(),
                shares: HashMap::new(),
                connections: Vec::new(),
                unknown_size: false,
            }
        }
    }

    impl UncBackend for MockUncBackend {
        type Handle = MemHandle;

        fn add_connection(
            &mut self,
            remote_name: &str,
            user: Option<&str>,
            pwd: Option<&str>,
        ) -> NetConnectStatus {
            self.connections.push((
                remote_name.to_owned(),
                user.map(str::to_owned),
                pwd.map(str::to_owned),
            ));
            NetConnectStatus::Connected
        }

        fn get_file_attributes(&self, unc_path: &str) -> Option<UncFileAttributes> {
            if self.dirs.iter().any(|d| d == unc_path) {
                Some(UncFileAttributes { is_directory: true })
            } else if self.files.contains_key(unc_path) {
                Some(UncFileAttributes {
                    is_directory: false,
                })
            } else {
                None
            }
        }

        fn open_file(&mut self, unc_path: &str) -> VlcResult<Self::Handle> {
            let data = self
                .files
                .get(unc_path)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(unc_path.to_owned()))?;
            Ok(MemHandle {
                cursor: Cursor::new(data),
                report_unknown_size: self.unknown_size,
            })
        }

        fn enum_shares(&self, host: &str) -> VlcResult<Vec<ShareInfo1>> {
            Ok(self.shares.get(host).cloned().unwrap_or_default())
        }
    }

    #[test]
    fn unc_path_and_remote_name_formatting() {
        assert_eq!(
            build_unc_remote_name("nas01", Some("/media/movies/clip.mkv")),
            "\\\\nas01\\media"
        );
        assert_eq!(build_unc_remote_name("nas01", None), "\\\\nas01\\");
        assert_eq!(
            smb_get_unc_path("nas01", Some("/media"), Some("clip.mkv")).unwrap(),
            "//nas01/media/clip.mkv"
        );
        assert_eq!(
            format_dir_item_uri("//nas01/Public"),
            "file://nas01/Public"
        );
    }

    #[test]
    fn url_parse_fixup_and_uri_decode() {
        let url = VlcUrl::parse_fixup("smb://CORP;alice:s%3Aecret@filesrv:445/Media/My%20Video.mp4")
            .unwrap();
        assert_eq!(url.scheme.as_deref(), Some("smb"));
        assert_eq!(url.username.as_deref(), Some("CORP;alice"));
        assert_eq!(url.password.as_deref(), Some("s:ecret"));
        assert_eq!(url.host.as_deref(), Some("filesrv"));
        assert_eq!(url.port, Some(445));
        assert_eq!(
            uri_decode(url.path.as_deref().unwrap()).unwrap(),
            "/Media/My Video.mp4"
        );
    }

    #[test]
    fn open_read_seek_and_control_file_stream() {
        let mut backend = MockUncBackend::new();
        backend
            .files
            .insert("//nas01/media/demo file.bin".to_owned(), b"0123456789".to_vec());

        let mut creds = DefaultCredentialProvider::default();
        let config = UncModuleConfig {
            smb_user: Some("guest".to_owned()),
            smb_pwd: Some("pass".to_owned()),
            smb_domain: Some("WORKGROUP".to_owned()),
            network_caching_ms: 1500,
        };

        let mut stream = UncAccess::open(
            "smb://nas01/media/demo%20file.bin",
            config,
            backend,
            &mut creds,
        )
        .unwrap();

        assert!(!stream.is_dir);
        assert_eq!(
            stream.last_connection_status,
            Some(NetConnectStatus::Connected)
        );
        assert_eq!(
            stream.backend.connections,
            vec![(
                "\\\\nas01\\media".to_owned(),
                Some("guest".to_owned()),
                Some("pass".to_owned())
            )]
        );
        assert_eq!(
            stream.control(StreamControlQuery::GetSize).unwrap(),
            StreamControlResponse::Size(10)
        );
        assert_eq!(
            stream.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::Tick(vlc_tick_from_ms(1500))
        );
        assert_eq!(
            stream.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlResponse::Bool(false)
        );

        stream.seek(4).unwrap();
        let mut buf = [0u8; 4];
        assert_eq!(stream.read(&mut buf).unwrap(), 4);
        assert_eq!(&buf, b"4567");
        assert!(stream.seek(i64::MAX as u64).is_err());

        stream.close();
    }

    #[test]
    fn dir_read_skips_special_shares_and_denies_get_size() {
        let mut backend = MockUncBackend::new();
        backend.dirs.push("//filesrv".to_owned());
        backend.shares.insert(
            "filesrv".to_owned(),
            vec![
                ShareInfo1 {
                    netname: "IPC$".to_owned(),
                    share_type: STYPE_SPECIAL,
                },
                ShareInfo1 {
                    netname: "ADMIN$".to_owned(),
                    share_type: STYPE_SPECIAL | STYPE_DISKTREE,
                },
                ShareInfo1 {
                    netname: "Public".to_owned(),
                    share_type: STYPE_DISKTREE,
                },
            ],
        );

        let mut creds = DefaultCredentialProvider::default();
        let stream = UncAccess::open(
            "smb://filesrv",
            UncModuleConfig::default(),
            backend,
            &mut creds,
        )
        .unwrap();

        assert!(stream.is_dir);
        assert!(stream.control(StreamControlQuery::GetSize).is_err());
        let items = stream.dir_read().unwrap();
        assert_eq!(
            items,
            vec![UncDirItem {
                uri: "file://filesrv/Public".to_owned(),
                name: "Public".to_owned(),
                item_type: InputItemType::Directory,
                is_net: true,
            }]
        );
    }
}
