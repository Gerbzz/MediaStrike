//! Pure-Rust port of `videolan/vlc` `modules/access/dsm/access.c`.
//!
//! Original C module: `bdsm/access.c` — libdsm-based SMB/CIFS access and share/directory
//! browsing module.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2001-2014 VLC authors and VideoLAN
//! Authors: Julien 'Lta' BALLET <contact # lta 'dot' io>
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).

use crate::prelude::*;
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------------------
// Module descriptor & UI/option string constants (access.c & smb_common.h)
// ---------------------------------------------------------------------------

pub const MODULE_SHORTNAME: &str = "dsm";
pub const MODULE_DESCRIPTION: &str = "libdsm SMB input";
pub const MODULE_SD_DESCRIPTION: &str = "libdsm NETBIOS discovery module";
pub const BDSM_HELP: &str = "libdsm's SMB (Windows network shares) input and browser";

pub const SMB_USER_TEXT: &str = "Username";
pub const SMB_USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";
pub const SMB_PASS_TEXT: &str = "Password";
pub const SMB_PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";
pub const SMB_DOMAIN_TEXT: &str = "SMB domain";
pub const SMB_DOMAIN_LONGTEXT: &str = "Domain/Workgroup that will be used for the connection.";

pub const SMB_FORCE_V1_TEXT: &str = "Force the SMBv1 protocol (At your own risk)";
pub const SMB_FORCE_V1_LONGTEXT: &str =
    "Enable it, at your own risk, if you can't connect to Windows shares. \
     If this option is needed, you should consider updating your Windows / \
     Samba server and disabling the SMBv1 protocol as using this protocol \
     has security implications.";

pub const SMB1_LOGIN_DIALOG_TITLE: &str = "SMBv1 authentication required";
pub const SMB_LOGIN_DIALOG_TEXT: &str =
    "The computer (%s) you are trying to connect to requires authentication.\n\
     Please provide a username (ideally a domain name using the format DOMAIN;username) and a password.";

pub const CAPABILITY_ACCESS_FORCED_SCORE: i32 = 22;
pub const CAPABILITY_ACCESS_NOT_FORCED_SCORE: i32 = 20;
pub const SHORTCUTS: [&str; 2] = ["smb", "cifs"];

// ---------------------------------------------------------------------------
// libdsm / POSIX / VLC constants mirrored from access.c
// ---------------------------------------------------------------------------

pub const DSM_SUCCESS: i32 = 0;
pub const DSM_ERROR_GENERIC: i32 = -1;
pub const DSM_ERROR_NT: i32 = -2;
pub const DSM_ERROR_NETWORK: i32 = -3;

pub const NT_STATUS_ACCESS_DENIED: u32 = 0xC000_0022;
pub const SMB_TRANSPORT_TCP: i32 = 1;
pub const SMB_MOD_RO: u32 = 1 << 0;
pub const SMB_SEEK_SET: i32 = 0;
pub const NETBIOS_FILESERVER: u8 = 0x20;
pub const NETBIOS_NAME_MAX_BYTES: usize = 16;

pub const ERRNO_EACCES: i32 = 13;
pub const ERRNO_ENOENT: i32 = 2;
pub const ERRNO_EINTR: i32 = 4;
pub const ERRNO_EAGAIN: i32 = 11;

pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

/// Item type classification for directory entries (`ITEM_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ItemType {
    File,
    Directory,
}

/// Item network flag (`ITEM_NET`).
pub const ITEM_NET: u32 = 1;

/// Parsed URL fields (`vlc_url_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
}

/// Parse an `smb://` or `cifs://` URL into `VlcUrl` (mirroring `vlc_UrlParseFixup`).
pub fn parse_smb_url(raw_url: &str) -> VlcResult<VlcUrl> {
    let trimmed = raw_url.trim();
    let (scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg(format!("missing URL scheme: {raw_url}")))?;
    if scheme.is_empty() {
        return Err(VlcError::InvalidArg("empty URL scheme".to_owned()));
    }

    let (authority, path_part) = match rest.find('/') {
        Some(idx) => (&rest[..idx], Some(&rest[idx..])),
        None => (rest, None),
    };

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, h)) => (Some(u), h),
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

    let (host, port) = if hostport.starts_with('[') {
        match hostport.split_once(']') {
            Some((h, after)) => {
                let port = if let Some(p_str) = after.strip_prefix(':') {
                    p_str
                        .parse::<u16>()
                        .map_err(|_| VlcError::InvalidArg(format!("invalid port: {p_str}")))?
                } else {
                    0
                };
                (Some(h.trim_start_matches('[').to_owned()), port)
            }
            None => return Err(VlcError::InvalidArg("unclosed IPv6 bracket".to_owned())),
        }
    } else if let Some((h, p_str)) = hostport.rsplit_once(':') {
        let port = p_str
            .parse::<u16>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid port: {p_str}")))?;
        (if h.is_empty() { None } else { Some(h.to_owned()) }, port)
    } else {
        (
            if hostport.is_empty() {
                None
            } else {
                Some(hostport.to_owned())
            },
            0,
        )
    };

    Ok(VlcUrl {
        protocol: Some(scheme.to_owned()),
        username,
        password,
        host,
        port,
        path: path_part.map(str::to_owned),
    })
}

/// Percent-decode a URI component (`vlc_uri_decode_duplicate`).
pub fn uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg("truncated percent-escape".to_owned()));
            }
            let hi = hex_val(bytes[i + 1])
                .ok_or_else(|| VlcError::InvalidArg("invalid hex digit in URI".to_owned()))?;
            let lo = hex_val(bytes[i + 2])
                .ok_or_else(|| VlcError::InvalidArg("invalid hex digit in URI".to_owned()))?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| VlcError::InvalidArg("invalid UTF-8 in decoded URI".to_owned()))
}

/// Percent-encode a path segment (`vlc_uri_encode`).
pub fn uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Replace all `/` delimiters with `\` (`backslash_path`).
pub fn backslash_path(path: &str) -> String {
    path.chars()
        .map(|c| if c == '/' { '\\' } else { c })
        .collect()
}

/// Truncate a NetBIOS name to fit within the 16-byte buffer (`strlcpy(..., 16)`).
pub fn format_netbios_name(name: &str) -> String {
    let mut end = name.len().min(NETBIOS_NAME_MAX_BYTES - 1);
    while end > 0 && !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned()
}

// ---------------------------------------------------------------------------
// File / Share stat & directory entry types
// ---------------------------------------------------------------------------

/// Mirrors `smb_stat` fields queried via `smb_stat_get`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SmbStat {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub mtime: u64,
}

/// Item collected by `vlc_readdir_helper_additem` + `input_item_AddStat`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirItem {
    pub uri: String,
    pub name: String,
    pub item_type: ItemType,
    pub net_flags: u32,
    pub mtime: Option<u64>,
    pub size: Option<u64>,
}

// ---------------------------------------------------------------------------
// Session cache (mirrors `dsm_cache_context` and `vlc_access_cache`)
// ---------------------------------------------------------------------------

pub type SessionId = u64;
pub type SmbFd = u32;
pub type SmbTid = u32;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DsmCacheContext {
    pub session_id: SessionId,
    pub tid: SmbTid,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DsmCacheEntry {
    pub url: String,
    pub username: Option<String>,
    pub context: DsmCacheContext,
}

impl DsmCacheEntry {
    pub fn create_smb_url(server: &str, share: &str) -> String {
        format!("smb://{server}/{share}")
    }

    pub fn new_smb(
        context: DsmCacheContext,
        server: &str,
        share: &str,
        username: Option<&str>,
    ) -> Self {
        Self {
            url: Self::create_smb_url(server, share),
            username: username.map(str::to_owned),
            context,
        }
    }
}

/// Thread-safe SMB session cache corresponding to `VLC_ACCESS_CACHE_REGISTER(dsm_cache)`.
#[derive(Debug, Default)]
pub struct DsmAccessCache {
    entries: Mutex<Vec<DsmCacheEntry>>,
}

impl DsmAccessCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_entry(&self, entry: DsmCacheEntry) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push(entry);
        }
    }

    pub fn get_smb_entry(
        &self,
        server: &str,
        share: Option<&str>,
        username: Option<&str>,
    ) -> Option<DsmCacheEntry> {
        let share = share?;
        let target_url = DsmCacheEntry::create_smb_url(server, share);
        let mut guard = self.entries.lock().ok()?;
        let pos = guard.iter().position(|entry| {
            entry.url == target_url && entry.username.as_deref() == username
        })?;
        Some(guard.remove(pos))
    }

    pub fn len(&self) -> usize {
        self.entries.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// ---------------------------------------------------------------------------
// Credentials & VLC host environment traits
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcCredential {
    pub username: Option<String>,
    pub password: Option<String>,
    pub realm: Option<String>,
    pub stored: bool,
}

impl VlcCredential {
    pub fn init(url: &VlcUrl) -> Self {
        Self {
            username: url.username.clone(),
            password: url.password.clone(),
            realm: None,
            stored: false,
        }
    }

    pub fn clean(&mut self) {
        self.username = None;
        self.password = None;
        self.realm = None;
    }
}

/// Abstracts VLC variables, logging, cancellation, and credential prompts.
pub trait VlcHostEnv {
    fn var_inherit_bool(&self, name: &str) -> bool;
    fn var_inherit_string(&self, name: &str) -> Option<String>;
    fn var_inherit_integer(&self, name: &str) -> Option<i64>;
    fn var_exists(&self, name: &str) -> bool;
    fn vlc_killed(&self) -> bool;
    fn is_interrupted(&self) -> bool;

    /// Mirrors `vlc_credential_get`: returns `Ok(true)` if credentials were obtained,
    /// `Ok(false)` if user cancelled/unavailable, or `Err(ERRNO_EINTR)` on interrupt.
    fn credential_get(
        &mut self,
        credential: &mut VlcCredential,
        user_var: &str,
        pwd_var: &str,
        dialog_title: Option<&str>,
        dialog_text: Option<&str>,
        host_label: Option<&str>,
    ) -> Result<bool, i32>;

    fn credential_store(&mut self, credential: &VlcCredential);
    fn log_dbg(&mut self, msg: &str);
    fn log_warn(&mut self, msg: &str);
    fn log_err(&mut self, msg: &str);
}

/// Abstracts `libdsm` (`smb_session`, `netbios_ns`) and DNS resolution calls.
pub trait DsmBackend {
    fn smb_session_new(&mut self) -> Option<SessionId>;
    fn smb_session_destroy(&mut self, session: SessionId);
    fn smb_session_abort(&mut self, session: SessionId);
    fn smb_session_set_creds(
        &mut self,
        session: SessionId,
        domain: &str,
        login: &str,
        password: &str,
    );
    fn smb_session_connect(
        &mut self,
        session: SessionId,
        name: &str,
        addr: Ipv4Addr,
        transport: i32,
    ) -> i32;
    fn smb_session_login(&mut self, session: SessionId) -> i32;
    fn smb_session_is_guest(&self, session: SessionId) -> i32;
    fn smb_session_get_nt_status(&self, session: SessionId) -> u32;

    fn smb_tree_connect(&mut self, session: SessionId, share: &str) -> Result<SmbTid, i32>;
    fn smb_fopen(
        &mut self,
        session: SessionId,
        tid: SmbTid,
        path: &str,
        mode: u32,
    ) -> Result<SmbFd, i32>;
    fn smb_fclose(&mut self, session: SessionId, fd: SmbFd);
    fn smb_fseek(&mut self, session: SessionId, fd: SmbFd, pos: u64, whence: i32) -> i32;
    fn smb_fread(&mut self, session: SessionId, fd: SmbFd, buf: &mut [u8]) -> Result<usize, i32>;
    fn smb_stat_fd(&self, session: SessionId, fd: SmbFd) -> Option<SmbStat>;
    fn smb_share_get_list(&self, session: SessionId) -> Result<Vec<String>, i32>;
    fn smb_find(&self, session: SessionId, tid: SmbTid, query: &str) -> Result<Vec<SmbStat>, i32>;

    fn netbios_resolve(&mut self, host: &str, kind: u8) -> Result<Ipv4Addr, i32>;
    fn netbios_inverse(&mut self, addr: Ipv4Addr) -> Result<Option<String>, i32>;
    fn dns_resolve_ipv4(&self, host: &str) -> Option<Ipv4Addr>;
}

// ---------------------------------------------------------------------------
// Stream control & access state
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    CanFastSeek,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessMode {
    FileStream,
    BrowseShare,
    BrowseDirectory,
}

/// Pure-Rust representation of `access_sys_t` + `stream_t` state.
#[derive(Debug, Clone)]
pub struct DsmAccess {
    pub url_raw: String,
    pub location: String,
    pub session_id: Option<SessionId>,
    pub url: VlcUrl,
    pub fullpath: Option<String>,
    pub share: Option<String>,
    pub path: Option<String>,
    pub netbios_name: String,
    pub addr: Ipv4Addr,
    pub fd: SmbFd,
    pub tid: SmbTid,
    pub cache_entry: Option<DsmCacheEntry>,
    pub mode: AccessMode,
}

impl DsmAccess {
    pub fn new(url_raw: impl Into<String>) -> Self {
        let url_raw = url_raw.into();
        let location = url_raw
            .split_once("://")
            .map(|(_, r)| r.to_owned())
            .unwrap_or_else(|| url_raw.clone());
        Self {
            url_raw,
            location,
            session_id: None,
            url: VlcUrl::default(),
            fullpath: None,
            share: None,
            path: None,
            netbios_name: String::new(),
            addr: Ipv4Addr::UNSPECIFIED,
            fd: 0,
            tid: 0,
            cache_entry: None,
            mode: AccessMode::FileStream,
        }
    }

    /// Mirrors `OpenForced`: only opens when `smb-force-v1` is true.
    pub fn open_forced(
        &mut self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
        cache: &Arc<DsmAccessCache>,
    ) -> VlcResult<()> {
        if !env.var_inherit_bool("smb-force-v1") {
            return Err(VlcError::Generic("smb-force-v1 not enabled".to_owned()));
        }
        env.log_warn("SMB 2/3 disabled by the user, using *unsafe* SMB 1");
        self.open(backend, env, cache)
    }

    /// Mirrors `OpenNotForced`: only opens when `smb-force-v1` is false.
    pub fn open_not_forced(
        &mut self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
        cache: &Arc<DsmAccessCache>,
    ) -> VlcResult<()> {
        if env.var_inherit_bool("smb-force-v1") {
            return Err(VlcError::Generic(
                "OpenForced should have been probed first".to_owned(),
            ));
        }
        self.open(backend, env, cache)
    }

    /// Mirrors `Open(vlc_object_t *)`.
    pub fn open(
        &mut self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
        cache: &Arc<DsmAccessCache>,
    ) -> VlcResult<()> {
        let mut status = DSM_ERROR_GENERIC;

        let sid = match backend.smb_session_new() {
            Some(id) => id,
            None => {
                self.close(backend, cache);
                return Err(if env.vlc_killed() {
                    VlcError::Timeout
                } else {
                    VlcError::Generic("smb_session_new failed".to_owned())
                });
            }
        };
        self.session_id = Some(sid);

        if let Err(e) = parse_smb_url(&self.url_raw).map(|u| self.url = u) {
            self.close(backend, cache);
            return Err(if env.vlc_killed() {
                VlcError::Timeout
            } else {
                e
            });
        }

        if self.get_address(backend, env).is_err() {
            status = DSM_ERROR_NETWORK;
            self.close(backend, cache);
            return Err(if env.vlc_killed() || status == DSM_ERROR_NETWORK {
                VlcError::Timeout
            } else {
                VlcError::Generic("get_address failed".to_owned())
            });
        }

        env.log_dbg(&format!(
            "Session: Host name = {}, ip = {}",
            self.netbios_name, self.addr
        ));

        self.get_path(env);

        if self.login(backend, env, cache).is_err() {
            env.log_err(&format!(
                "Unable to open file with path {:?} (in share {:?})",
                self.path, self.share
            ));
            self.close(backend, cache);
            return Err(if env.vlc_killed() || status == DSM_ERROR_NETWORK {
                VlcError::Timeout
            } else {
                VlcError::Generic("login failed".to_owned())
            });
        }

        if self.share.is_none() {
            self.browser_init();
            return Ok(());
        }

        if self.fd == 0 {
            self.close(backend, cache);
            return Err(VlcError::Generic("invalid SMB file descriptor".to_owned()));
        }

        env.log_dbg(&format!(
            "Path: Share name = {:?}, path = {:?}",
            self.share, self.path
        ));

        let sid = self.session_id.ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
        let st = backend.smb_stat_fd(sid, self.fd);
        if st.as_ref().is_some_and(|s| s.is_dir) {
            backend.smb_fclose(sid, self.fd);
            self.fd = 0;
            if env.is_interrupted() {
                self.close(backend, cache);
                return Err(if env.vlc_killed() {
                    VlcError::Timeout
                } else {
                    VlcError::Generic("interrupted".to_owned())
                });
            }
            self.browser_init();
            return Ok(());
        }

        if env.is_interrupted() {
            self.close(backend, cache);
            return Err(if env.vlc_killed() {
                VlcError::Timeout
            } else {
                VlcError::Generic("interrupted".to_owned())
            });
        }

        self.mode = AccessMode::FileStream;
        env.log_dbg(&format!("Successfully opened smb://{}", self.location));
        Ok(())
    }

    /// Mirrors `Close(vlc_object_t *)`.
    pub fn close(&mut self, backend: &mut dyn DsmBackend, cache: &Arc<DsmAccessCache>) {
        if let Some(sid) = self.session_id {
            if self.fd != 0 {
                backend.smb_fclose(sid, self.fd);
                self.fd = 0;
            }
            if let Some(entry) = self.cache_entry.take() {
                cache.add_entry(entry);
            } else {
                backend.smb_session_destroy(sid);
            }
            self.session_id = None;
        }
        self.fullpath = None;
        self.share = None;
        self.path = None;
    }

    /// Mirrors `get_address`: resolves IPv4 + NetBIOS name.
    pub fn get_address(
        &mut self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
    ) -> Result<(), i32> {
        if let Some(host) = self.url.host.clone() {
            if let Ok(ip) = host.parse::<Ipv4Addr>() {
                self.addr = ip;
            } else {
                match backend.netbios_resolve(&host, NETBIOS_FILESERVER) {
                    Ok(ip) => {
                        if env.is_interrupted() {
                            return Err(-ERRNO_EINTR);
                        }
                        self.addr = ip;
                        self.netbios_name = format_netbios_name(&host);
                        return Ok(());
                    }
                    Err(err) => {
                        if env.is_interrupted() || err == -ERRNO_EINTR {
                            return Err(-ERRNO_EINTR);
                        }
                        if let Some(ip) = backend.dns_resolve_ipv4(&host) {
                            self.addr = ip;
                        } else {
                            return Err(DSM_ERROR_GENERIC);
                        }
                    }
                }
            }
        }

        match backend.netbios_inverse(self.addr) {
            Ok(Some(nbt)) => {
                if env.is_interrupted() {
                    return Err(-ERRNO_EINTR);
                }
                self.netbios_name = format_netbios_name(&nbt);
            }
            Ok(None) => {
                if env.is_interrupted() {
                    return Err(-ERRNO_EINTR);
                }
                env.log_warn(&format!(
                    "Unable to get netbios name of {:?}",
                    self.url.host
                ));
                self.netbios_name.clear();
            }
            Err(err) => {
                if env.is_interrupted() || err == -ERRNO_EINTR {
                    return Err(-ERRNO_EINTR);
                }
                self.netbios_name.clear();
            }
        }

        Ok(())
    }

    /// Mirrors `get_path`: extracts `share` and `path` from `url.path`.
    pub fn get_path(&mut self, env: &mut dyn VlcHostEnv) -> bool {
        let Some(raw_path) = self.url.path.as_deref() else {
            return false;
        };
        let Ok(decoded) = uri_decode(raw_path) else {
            return false;
        };
        let fullpath = backslash_path(&decoded);
        self.fullpath = Some(fullpath.clone());

        if fullpath.len() <= 1 {
            env.log_dbg("no share, nor file path provided, will switch to browser");
            return false;
        }

        let trimmed = fullpath.trim_start_matches('\\');
        if trimmed.is_empty() {
            env.log_dbg("no share, nor file path provided, will switch to browser");
            return false;
        }

        match trimmed.find('\\') {
            None => {
                self.share = Some(trimmed.to_owned());
                self.path = Some(String::new());
                env.log_dbg("no file path provided, will switch to browser ");
                true
            }
            Some(sep) => {
                let share = &trimmed[..sep];
                let rest = &trimmed[sep + 1..];
                self.share = Some(share.to_owned());
                if rest.is_empty() {
                    self.path = Some(String::new());
                    env.log_dbg("no file path provided, will switch to browser ");
                } else {
                    self.path = Some(rest.to_owned());
                }
                true
            }
        }
    }

    /// Mirrors `smb_connect`: authenticates, connects tree, and opens file handle.
    fn smb_connect(
        &mut self,
        backend: &mut dyn DsmBackend,
        login: &str,
        password: &str,
        domain: &str,
    ) -> Result<(), i32> {
        let sid = self.session_id.ok_or(ERRNO_ENOENT)?;
        backend.smb_session_set_creds(sid, domain, login, password);
        if backend.smb_session_login(sid) != DSM_SUCCESS {
            return Err(ERRNO_EACCES);
        }

        let Some(share) = self.share.as_deref() else {
            return Ok(());
        };

        match backend.smb_tree_connect(sid, share) {
            Ok(tid) => self.tid = tid,
            Err(ret) => {
                return Err(
                    if ret == DSM_ERROR_NT
                        && backend.smb_session_get_nt_status(sid) == NT_STATUS_ACCESS_DENIED
                    {
                        ERRNO_EACCES
                    } else {
                        ERRNO_ENOENT
                    },
                );
            }
        }

        let path = self.path.as_deref().unwrap_or("");
        match backend.smb_fopen(sid, self.tid, path, SMB_MOD_RO) {
            Ok(fd) => {
                self.fd = fd;
                Ok(())
            }
            Err(ret) => Err(
                if ret == DSM_ERROR_NT
                    && backend.smb_session_get_nt_status(sid) == NT_STATUS_ACCESS_DENIED
                {
                    ERRNO_EACCES
                } else {
                    ERRNO_ENOENT
                },
            ),
        }
    }

    /// Mirrors `login`: handles cached session reuse, initial connect, and credential prompt loop.
    pub fn login(
        &mut self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
        cache: &Arc<DsmAccessCache>,
    ) -> VlcResult<()> {
        let mut credential = VlcCredential::init(&self.url);
        let var_domain = env.var_inherit_string("smb-domain");
        credential.realm = var_domain;

        if env
            .credential_get(&mut credential, "smb-user", "smb-pwd", None, None, None)
            == Err(-ERRNO_EINTR)
        {
            credential.clean();
            return Err(VlcError::Generic("credential lookup interrupted".to_owned()));
        }

        let mut b_guest = false;
        let (mut login_name, mut password) = match (&credential.username, &credential.password) {
            (None, _) => {
                b_guest = true;
                ("Guest".to_owned(), String::new())
            }
            (Some(u), p) => (u.clone(), p.clone().unwrap_or_default()),
        };
        let mut domain = credential
            .realm
            .clone()
            .unwrap_or_else(|| self.netbios_name.clone());

        if let Some(cache_entry) = cache.get_smb_entry(
            &self.netbios_name,
            self.share.as_deref(),
            credential.username.as_deref(),
        ) {
            let open_res = backend.smb_fopen(
                cache_entry.context.session_id,
                cache_entry.context.tid,
                self.path.as_deref().unwrap_or(""),
                SMB_MOD_RO,
            );
            if let Ok(fd) = open_res {
                if let Some(old_sid) = self.session_id.take() {
                    backend.smb_session_destroy(old_sid);
                }
                self.session_id = Some(cache_entry.context.session_id);
                self.tid = cache_entry.context.tid;
                self.fd = fd;
                self.cache_entry = Some(cache_entry);
                env.log_dbg("re-using old dsm session");
                credential.clean();
                return Ok(());
            }
        }

        let sid = self
            .session_id
            .ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
        if backend.smb_session_connect(sid, &self.netbios_name, self.addr, SMB_TRANSPORT_TCP)
            != DSM_SUCCESS
        {
            env.log_err("Unable to connect/negotiate SMB session");
            credential.clean();
            return Err(VlcError::Generic("SMB session connect failed".to_owned()));
        }

        let mut connect_res = self.smb_connect(backend, &login_name, &password, &domain);
        if connect_res == Err(ERRNO_ENOENT) {
            credential.clean();
            return Err(VlcError::NotFound("SMB share/file not found".to_owned()));
        }
        if env.is_interrupted() {
            credential.clean();
            return Err(VlcError::Generic("interrupted".to_owned()));
        }

        if connect_res == Err(ERRNO_EACCES) {
            if env.var_exists("smb-dialog-failed") {
                credential.clean();
                return Err(VlcError::Generic("smb-dialog-failed already set".to_owned()));
            }
            while connect_res == Err(ERRNO_EACCES) {
                let got = env.credential_get(
                    &mut credential,
                    "smb-user",
                    "smb-pwd",
                    Some(SMB1_LOGIN_DIALOG_TITLE),
                    Some(SMB_LOGIN_DIALOG_TEXT),
                    Some(&self.netbios_name),
                );
                if got != Ok(true) {
                    break;
                }
                b_guest = false;
                login_name = credential.username.clone().unwrap_or_default();
                password = credential.password.clone().unwrap_or_default();
                domain = credential
                    .realm
                    .clone()
                    .unwrap_or_else(|| self.netbios_name.clone());
                connect_res = self.smb_connect(backend, &login_name, &password, &domain);
            }

            if connect_res.is_err() {
                env.log_err("Unable to login");
                credential.clean();
                return Err(VlcError::Generic("Unable to login".to_owned()));
            }
        }

        if backend.smb_session_is_guest(sid) == 1 {
            env.log_warn("Login failure but you were logged in as a Guest");
            b_guest = true;
        }

        env.log_warn(&format!(
            "Creds: username = '{login_name}', domain = '{domain}'"
        ));
        if !b_guest {
            env.credential_store(&credential);
        }

        if let Some(share) = self.share.as_deref() {
            let context = DsmCacheContext {
                session_id: sid,
                tid: self.tid,
            };
            self.cache_entry = Some(DsmCacheEntry::new_smb(
                context,
                &self.netbios_name,
                share,
                credential.username.as_deref(),
            ));
        }

        credential.clean();
        Ok(())
    }

    /// Mirrors `Seek(stream_t *, uint64_t)`.
    pub fn seek(
        &self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
        pos: u64,
    ) -> VlcResult<()> {
        if pos >= i64::MAX as u64 {
            return Err(VlcError::InvalidArg("seek position >= INT64_MAX".to_owned()));
        }
        env.log_dbg(&format!("seeking to {pos}"));
        let sid = self
            .session_id
            .ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
        let ret = backend.smb_fseek(sid, self.fd, pos, SMB_SEEK_SET);
        if ret == -1 {
            Err(VlcError::Io("smb_fseek failed".to_owned()))
        } else {
            Ok(())
        }
    }

    /// Mirrors `Read(stream_t *, void *, size_t)`.
    ///
    /// Returns `Ok(0)` on non-retryable negative reads (matching C `return 0;`)
    /// and `Err(VlcError::Io)` on `EINTR`/`EAGAIN` (matching C `return -1;`).
    pub fn read(
        &self,
        backend: &mut dyn DsmBackend,
        env: &mut dyn VlcHostEnv,
        buf: &mut [u8],
    ) -> VlcResult<usize> {
        let sid = self
            .session_id
            .ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
        match backend.smb_fread(sid, self.fd, buf) {
            Ok(n) => Ok(n),
            Err(err) => {
                env.log_err("read failed");
                let effective_err = if env.is_interrupted() { ERRNO_EINTR } else { err };
                if effective_err != ERRNO_EINTR && effective_err != ERRNO_EAGAIN {
                    Ok(0)
                } else {
                    Err(VlcError::Io(format!("transient read error ({effective_err})")))
                }
            }
        }
    }

    /// Mirrors `Control(stream_t *, int, va_list)`.
    pub fn control(
        &self,
        backend: &dyn DsmBackend,
        env: &dyn VlcHostEnv,
        query: StreamControlQuery,
    ) -> VlcResult<StreamControlResponse> {
        match query {
            StreamControlQuery::CanSeek
            | StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace
            | StreamControlQuery::CanDownload => Ok(StreamControlResponse::Bool(true)),
            StreamControlQuery::CanFastSeek => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::GetSize => {
                let sid = self
                    .session_id
                    .ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
                let size = backend
                    .smb_stat_fd(sid, self.fd)
                    .map(|s| s.size)
                    .unwrap_or(0);
                Ok(StreamControlResponse::Size(size))
            }
            StreamControlQuery::GetPtsDelay => {
                let ms = env
                    .var_inherit_integer("network-caching")
                    .unwrap_or(DEFAULT_NETWORK_CACHING_MS);
                Ok(StreamControlResponse::PtsDelay(vlc_tick_from_ms(ms)))
            }
            StreamControlQuery::SetPauseState(_) => Ok(StreamControlResponse::Ack),
        }
    }

    fn add_item(&self, items: &mut Vec<DirItem>, name: &str, item_type: ItemType, st: Option<&SmbStat>) {
        let encoded_name = uri_encode(name);
        let sep = if !self.location.is_empty() && !self.location.ends_with('/') {
            "/"
        } else {
            ""
        };
        let uri = format!("smb://{}{sep}{encoded_name}", self.location);
        items.push(DirItem {
            uri,
            name: name.to_owned(),
            item_type,
            net_flags: ITEM_NET,
            mtime: st.map(|s| s.mtime),
            size: st.map(|s| s.size),
        });
    }

    /// Mirrors `BrowseShare`.
    pub fn browse_share(&self, backend: &dyn DsmBackend) -> VlcResult<Vec<DirItem>> {
        let sid = self
            .session_id
            .ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
        let shares = backend
            .smb_share_get_list(sid)
            .map_err(|_| VlcError::Generic("smb_share_get_list failed".to_owned()))?;

        let mut items = Vec::new();
        for name in shares {
            if name.ends_with('$') {
                continue;
            }
            self.add_item(&mut items, &name, ItemType::Directory, None);
        }
        Ok(items)
    }

    /// Mirrors `BrowseDirectory`.
    pub fn browse_directory(&self, backend: &dyn DsmBackend) -> VlcResult<Vec<DirItem>> {
        let sid = self
            .session_id
            .ok_or_else(|| VlcError::Generic("missing session".to_owned()))?;
        let query = match self.path.as_deref() {
            Some(p) => format!("{p}\\*"),
            None => "\\*".to_owned(),
        };
        let files = backend
            .smb_find(sid, self.tid, &query)
            .map_err(|_| VlcError::Generic("smb_find failed".to_owned()))?;

        let mut items = Vec::with_capacity(files.len());
        for st in files {
            let item_type = if st.is_dir {
                ItemType::Directory
            } else {
                ItemType::File
            };
            self.add_item(&mut items, &st.name, item_type, Some(&st));
        }
        Ok(items)
    }

    /// Mirrors `BrowserInit`.
    pub fn browser_init(&mut self) {
        if self.share.is_none() {
            self.mode = AccessMode::BrowseShare;
        } else {
            self.mode = AccessMode::BrowseDirectory;
        }
    }

    /// Dispatches directory listing according to `mode` (`pf_readdir`).
    pub fn readdir(&self, backend: &dyn DsmBackend) -> VlcResult<Vec<DirItem>> {
        match self.mode {
            AccessMode::BrowseShare => self.browse_share(backend),
            AccessMode::BrowseDirectory => self.browse_directory(backend),
            AccessMode::FileStream => {
                Err(VlcError::Unsupported("not in browser mode".to_owned()))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic pure-Rust mock/in-memory backend for tests & offline inspection
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct InMemoryHostEnv {
    pub bools: HashMap<String, bool>,
    pub strings: HashMap<String, String>,
    pub ints: HashMap<String, i64>,
    pub killed: bool,
    pub interrupted: bool,
    pub dialog_creds: Option<(String, String)>,
    pub stored_creds: Vec<VlcCredential>,
    pub logs: Vec<String>,
}

impl VlcHostEnv for InMemoryHostEnv {
    fn var_inherit_bool(&self, name: &str) -> bool {
        *self.bools.get(name).unwrap_or(&false)
    }
    fn var_inherit_string(&self, name: &str) -> Option<String> {
        self.strings.get(name).cloned()
    }
    fn var_inherit_integer(&self, name: &str) -> Option<i64> {
        self.ints.get(name).copied()
    }
    fn var_exists(&self, name: &str) -> bool {
        self.bools.contains_key(name)
            || self.strings.contains_key(name)
            || self.ints.contains_key(name)
    }
    fn vlc_killed(&self) -> bool {
        self.killed
    }
    fn is_interrupted(&self) -> bool {
        self.interrupted
    }
    fn credential_get(
        &mut self,
        credential: &mut VlcCredential,
        user_var: &str,
        pwd_var: &str,
        dialog_title: Option<&str>,
        _dialog_text: Option<&str>,
        _host_label: Option<&str>,
    ) -> Result<bool, i32> {
        if self.interrupted {
            return Err(-ERRNO_EINTR);
        }
        if dialog_title.is_none() {
            if credential.username.is_none() {
                if let Some(u) = self.strings.get(user_var) {
                    credential.username = Some(u.clone());
                }
            }
            if credential.password.is_none() {
                if let Some(p) = self.strings.get(pwd_var) {
                    credential.password = Some(p.clone());
                }
            }
            return Ok(credential.username.is_some());
        }
        if let Some((u, p)) = self.dialog_creds.take() {
            credential.username = Some(u);
            credential.password = Some(p);
            return Ok(true);
        }
        Ok(false)
    }
    fn credential_store(&mut self, credential: &VlcCredential) {
        self.stored_creds.push(credential.clone());
    }
    fn log_dbg(&mut self, msg: &str) {
        self.logs.push(format!("DBG: {msg}"));
    }
    fn log_warn(&mut self, msg: &str) {
        self.logs.push(format!("WARN: {msg}"));
    }
    fn log_err(&mut self, msg: &str) {
        self.logs.push(format!("ERR: {msg}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDsmBackend {
        next_sid: SessionId,
        valid_user: String,
        valid_pass: String,
        shares: Vec<String>,
        files: HashMap<String, Vec<u8>>,
        dirs: HashMap<String, Vec<SmbStat>>,
        positions: HashMap<(SessionId, SmbFd), u64>,
        open_paths: HashMap<(SessionId, SmbFd), String>,
        creds: HashMap<SessionId, (String, String)>,
        nt_status: u32,
    }

    impl MockDsmBackend {
        fn new() -> Self {
            let mut files = HashMap::new();
            files.insert("movies\\clip.bin".to_owned(), b"VLC_DSM_STREAM_DATA".to_vec());
            let mut dirs = HashMap::new();
            dirs.insert(
                "movies\\*".to_owned(),
                vec![
                    SmbStat {
                        name: "clip.bin".to_owned(),
                        is_dir: false,
                        size: 19,
                        mtime: 1_700_000_000,
                    },
                    SmbStat {
                        name: "sub folder".to_owned(),
                        is_dir: true,
                        size: 0,
                        mtime: 1_700_000_100,
                    },
                ],
            );
            Self {
                next_sid: 1,
                valid_user: "alice".to_owned(),
                valid_pass: "secret".to_owned(),
                shares: vec!["IPC$".to_owned(), "C$".to_owned(), "media".to_owned()],
                files,
                dirs,
                positions: HashMap::new(),
                open_paths: HashMap::new(),
                creds: HashMap::new(),
                nt_status: 0,
            }
        }
    }

    impl DsmBackend for MockDsmBackend {
        fn smb_session_new(&mut self) -> Option<SessionId> {
            let id = self.next_sid;
            self.next_sid += 1;
            Some(id)
        }
        fn smb_session_destroy(&mut self, _session: SessionId) {}
        fn smb_session_abort(&mut self, _session: SessionId) {}
        fn smb_session_set_creds(
            &mut self,
            session: SessionId,
            _domain: &str,
            login: &str,
            password: &str,
        ) {
            self.creds
                .insert(session, (login.to_owned(), password.to_owned()));
        }
        fn smb_session_connect(
            &mut self,
            _session: SessionId,
            _name: &str,
            _addr: Ipv4Addr,
            _transport: i32,
        ) -> i32 {
            DSM_SUCCESS
        }
        fn smb_session_login(&mut self, session: SessionId) -> i32 {
            match self.creds.get(&session) {
                Some((u, p)) if u == &self.valid_user && p == &self.valid_pass => DSM_SUCCESS,
                _ => DSM_ERROR_GENERIC,
            }
        }
        fn smb_session_is_guest(&self, _session: SessionId) -> i32 {
            0
        }
        fn smb_session_get_nt_status(&self, _session: SessionId) -> u32 {
            self.nt_status
        }
        fn smb_tree_connect(&mut self, _session: SessionId, share: &str) -> Result<SmbTid, i32> {
            if self.shares.iter().any(|s| s == share) {
                Ok(42)
            } else {
                Err(DSM_ERROR_GENERIC)
            }
        }
        fn smb_fopen(
            &mut self,
            session: SessionId,
            _tid: SmbTid,
            path: &str,
            _mode: u32,
        ) -> Result<SmbFd, i32> {
            if self.files.contains_key(path) || path.is_empty() || path == "movies" {
                let fd = 7;
                self.positions.insert((session, fd), 0);
                self.open_paths.insert((session, fd), path.to_owned());
                Ok(fd)
            } else {
                Err(DSM_ERROR_GENERIC)
            }
        }
        fn smb_fclose(&mut self, session: SessionId, fd: SmbFd) {
            self.positions.remove(&(session, fd));
            self.open_paths.remove(&(session, fd));
        }
        fn smb_fseek(&mut self, session: SessionId, fd: SmbFd, pos: u64, _whence: i32) -> i32 {
            self.positions.insert((session, fd), pos);
            0
        }
        fn smb_fread(
            &mut self,
            session: SessionId,
            fd: SmbFd,
            buf: &mut [u8],
        ) -> Result<usize, i32> {
            let path = self.open_paths.get(&(session, fd)).ok_or(ERRNO_ENOENT)?;
            let data = self.files.get(path).ok_or(ERRNO_ENOENT)?;
            let pos = *self.positions.get(&(session, fd)).unwrap_or(&0) as usize;
            if pos >= data.len() {
                return Ok(0);
            }
            let n = buf.len().min(data.len() - pos);
            buf[..n].copy_from_slice(&data[pos..pos + n]);
            self.positions.insert((session, fd), (pos + n) as u64);
            Ok(n)
        }
        fn smb_stat_fd(&self, session: SessionId, fd: SmbFd) -> Option<SmbStat> {
            let path = self.open_paths.get(&(session, fd))?;
            if path.is_empty() || path == "movies" {
                Some(SmbStat {
                    name: path.clone(),
                    is_dir: true,
                    size: 0,
                    mtime: 0,
                })
            } else {
                self.files.get(path).map(|d| SmbStat {
                    name: path.clone(),
                    is_dir: false,
                    size: d.len() as u64,
                    mtime: 123,
                })
            }
        }
        fn smb_share_get_list(&self, _session: SessionId) -> Result<Vec<String>, i32> {
            Ok(self.shares.clone())
        }
        fn smb_find(&self, _session: SessionId, _tid: SmbTid, query: &str) -> Result<Vec<SmbStat>, i32> {
            self.dirs.get(query).cloned().ok_or(DSM_ERROR_GENERIC)
        }
        fn netbios_resolve(&mut self, host: &str, _kind: u8) -> Result<Ipv4Addr, i32> {
            if host == "fileserver" {
                Ok(Ipv4Addr::new(192, 168, 1, 50))
            } else {
                Err(DSM_ERROR_GENERIC)
            }
        }
        fn netbios_inverse(&mut self, addr: Ipv4Addr) -> Result<Option<String>, i32> {
            if addr == Ipv4Addr::new(192, 168, 1, 50) {
                Ok(Some("FILESERVER".to_owned()))
            } else {
                Ok(None)
            }
        }
        fn dns_resolve_ipv4(&self, _host: &str) -> Option<Ipv4Addr> {
            None
        }
    }

    #[test]
    fn url_and_path_splitting() {
        let mut env = InMemoryHostEnv::default();
        let mut access = DsmAccess::new("smb://fileserver///media/movies/clip%201.bin");
        access.url = parse_smb_url(&access.url_raw).unwrap();
        assert!(access.get_path(&mut env));
        assert_eq!(access.share.as_deref(), Some("media"));
        assert_eq!(access.path.as_deref(), Some("movies\\clip 1.bin"));

        let mut root_access = DsmAccess::new("smb://fileserver/");
        root_access.url = parse_smb_url(&root_access.url_raw).unwrap();
        assert!(!root_access.get_path(&mut env));
        assert_eq!(root_access.share, None);
    }

    #[test]
    fn open_read_seek_control_and_cache_reuse() {
        let mut backend = MockDsmBackend::new();
        let mut env = InMemoryHostEnv::default();
        env.strings.insert("smb-user".to_owned(), "alice".to_owned());
        env.strings.insert("smb-pwd".to_owned(), "secret".to_owned());
        env.ints.insert("network-caching".to_owned(), 1500);
        let cache = Arc::new(DsmAccessCache::new());

        let mut access = DsmAccess::new("smb://fileserver/media/movies/clip.bin");
        access.open_not_forced(&mut backend, &mut env, &cache).unwrap();
        assert_eq!(access.mode, AccessMode::FileStream);

        assert_eq!(
            access.control(&backend, &env, StreamControlQuery::GetSize).unwrap(),
            StreamControlResponse::Size(19)
        );
        assert_eq!(
            access.control(&backend, &env, StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(1500))
        );

        access.seek(&mut backend, &mut env, 4).unwrap();
        let mut buf = [0u8; 3];
        let n = access.read(&mut backend, &mut env, &mut buf).unwrap();
        assert_eq!(n, 3);
        assert_eq!(&buf, b"DSM");

        assert!(access.seek(&mut backend, &mut env, i64::MAX as u64).is_err());

        access.close(&mut backend, &cache);
        assert_eq!(cache.len(), 1);

        // Re-opening on same share reuses cached session from DsmAccessCache.
        let mut second = DsmAccess::new("smb://fileserver/media/movies/clip.bin");
        second.open_not_forced(&mut backend, &mut env, &cache).unwrap();
        assert!(env.logs.iter().any(|l| l.contains("re-using old dsm session")));
        second.close(&mut backend, &cache);
    }

    #[test]
    fn browse_shares_filters_hidden_and_encodes_directory_items() {
        let mut backend = MockDsmBackend::new();
        let mut env = InMemoryHostEnv::default();
        env.strings.insert("smb-user".to_owned(), "alice".to_owned());
        env.strings.insert("smb-pwd".to_owned(), "secret".to_owned());
        let cache = Arc::new(DsmAccessCache::new());

        let mut share_browser = DsmAccess::new("smb://fileserver/");
        share_browser.open_not_forced(&mut backend, &mut env, &cache).unwrap();
        assert_eq!(share_browser.mode, AccessMode::BrowseShare);
        let shares = share_browser.readdir(&backend).unwrap();
        assert_eq!(shares.len(), 1);
        assert_eq!(shares[0].name, "media");
        assert_eq!(shares[0].uri, "smb://fileserver/media");
        share_browser.close(&mut backend, &cache);

        let mut dir_browser = DsmAccess::new("smb://fileserver/media/movies");
        dir_browser.open_not_forced(&mut backend, &mut env, &cache).unwrap();
        assert_eq!(dir_browser.mode, AccessMode::BrowseDirectory);
        let entries = dir_browser.readdir(&backend).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].uri, "smb://fileserver/media/movies/sub%20folder");
        assert_eq!(entries[1].item_type, ItemType::Directory);
        dir_browser.close(&mut backend, &cache);
    }
}
