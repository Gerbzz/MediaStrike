//! Pure-Rust port of `videolan/vlc` `modules/access/smb2.c` (SMB2 / SMB3 access plug-in).
//!
//! Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs (upstream `modules/access/smb2.c`)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin()` in `modules/access/smb2.c`.
pub const MODULE_SHORTNAME: &str = "smb2";
pub const MODULE_DESCRIPTION: &str = "SMB2 / SMB3 input";
pub const MODULE_HELP: &str = "Samba (Windows network shares) input via libsmb2";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 21;
pub const MODULE_SHORTCUTS: &[&str] = &["smb", "smb2"];

/// Option keys and UI strings from `modules/access/smb2.c` and `modules/access/smb_common.h`.
pub const OPT_SMB_USER: &str = "smb-user";
pub const OPT_SMB_PWD: &str = "smb-pwd";
pub const OPT_SMB_DOMAIN: &str = "smb-domain";
pub const OPT_NETWORK_CACHING: &str = "network-caching";
pub const VAR_SMB_DIALOG_FAILED: &str = "smb-dialog-failed";

pub const SMB_USER_TEXT: &str = "Username";
pub const SMB_USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";
pub const SMB_PASS_TEXT: &str = "Password";
pub const SMB_PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";
pub const SMB_DOMAIN_TEXT: &str = "SMB domain";
pub const SMB_DOMAIN_LONGTEXT: &str = "Domain/Workgroup that will be used for the connection.";
pub const SMB_LOGIN_DIALOG_TITLE: &str = "SMB authentication required";
pub const SMB_LOGIN_DIALOG_TEXT: &str = "The computer (%s) you are trying to connect to requires authentication.\nPlease provide a username (ideally a domain name using the format DOMAIN;username) and a password.";

/// Maximum read chunk size enforced in `FileRead` (256 KiB).
pub const MAX_SMB2_READ_SIZE: usize = 262_144;

/// Default network caching in milliseconds when `network-caching` is not overridden.
pub const DEFAULT_NETWORK_CACHING_MS: i64 = 1_000;

/// SMB2 share type constants (`SMB2_SHARE_TYPE_*` / MS-SRVS `STYPE_*`).
pub const SMB2_SHARE_TYPE_DISKTREE: u32 = 0;
pub const SMB2_SHARE_TYPE_PRINTQ: u32 = 1;
pub const SMB2_SHARE_TYPE_DEVICE: u32 = 2;
pub const SMB2_SHARE_TYPE_IPC: u32 = 3;
pub const SMB2_SHARE_TYPE_MASK: u32 = 0x3;
pub const SMB2_SHARE_TYPE_HIDDEN: u32 = 0x8000_0000;

/// SMB2 negotiate security mode flag (`SMB2_NEGOTIATE_SIGNING_ENABLED`).
pub const SMB2_NEGOTIATE_SIGNING_ENABLED: u16 = 0x0001;

/// Open flags (`O_RDONLY`).
pub const SMB2_O_RDONLY: i32 = 0;

/// Seek origin (`SEEK_SET`).
pub const SMB2_SEEK_SET: i32 = 0;

/// POSIX-style errno constants used by libsmb2 and `modules/access/smb2.c`.
pub mod errno {
    pub const EINTR: i32 = 4;
    pub const EIO: i32 = 5;
    pub const EACCES: i32 = 13;
    pub const ENOMEM: i32 = 12;
    pub const ENOENT: i32 = 2;
    pub const EINVAL: i32 = 22;
    pub const ECONNREFUSED: i32 = 111;
}

/// Returns `true` when `status` represents an authentication/access denial
/// (`VLC_SMB2_STATUS_DENIED` in `modules/access/smb2.c`).
#[inline]
pub const fn vlc_smb2_status_denied(status: i32) -> bool {
    status == -errno::ECONNREFUSED || status == -errno::EACCES
}

/// File node types (`SMB2_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Smb2NodeType {
    File,
    Directory,
    Link,
    #[default]
    Unknown,
}

/// VLC input item type (`ITEM_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
}

/// File metadata (`struct smb2_stat_64`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Smb2Stat64 {
    pub smb2_type: Smb2NodeType,
    pub smb2_size: u64,
    pub smb2_mtime: u64,
    pub smb2_atime: u64,
    pub smb2_ctime: u64,
}

/// Directory entry (`struct smb2dirent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Smb2DirEnt {
    pub name: String,
    pub st: Smb2Stat64,
}

/// Share enumeration entry (`struct smb2_share_info_1`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Smb2ShareInfo {
    pub netname: String,
    pub share_type: u32,
    pub remark: String,
}

/// Discovered playlist/directory item produced by `AddItem` / `DirRead` / `ShareEnum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
    pub net: bool,
    pub stats: BTreeMap<String, u64>,
}

impl InputItem {
    pub fn new(uri: String, name: String, item_type: InputItemType, net: bool) -> Self {
        Self {
            uri,
            name,
            item_type,
            net,
            stats: BTreeMap::new(),
        }
    }

    pub fn add_stat(&mut self, key: &str, value: u64) {
        self.stats.insert(key.to_string(), value);
    }
}

/// Parsed URL (`vlc_url_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

/// Parsed SMB2 URL (`struct smb2_url`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Smb2Url {
    pub domain: Option<String>,
    pub user: Option<String>,
    pub server: String,
    pub port: u16,
    pub share: String,
    pub path: String,
}

/// Percent-encodes a path component (`vlc_uri_encode`).
pub fn vlc_uri_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Percent-decodes a URI string (`vlc_uri_decode`).
pub fn vlc_uri_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses a URL into `VlcUrl` (`vlc_UrlParseFixup`).
pub fn vlc_url_parse_fixup(raw_url: &str) -> Result<VlcUrl, i32> {
    if raw_url.is_empty() {
        return Err(-errno::EINVAL);
    }

    let (without_frag, fragment) = match raw_url.split_once('#') {
        Some((pre, frag)) => (pre, Some(frag.to_string())),
        None => (raw_url, None),
    };

    let (without_query, option) = match without_frag.split_once('?') {
        Some((pre, q)) => (pre, Some(q.to_string())),
        None => (without_frag, None),
    };

    let (protocol, rest) = match without_query.split_once("://") {
        Some((scheme, after)) if !scheme.is_empty() => (Some(scheme.to_string()), after),
        _ => return Err(-errno::EINVAL),
    };

    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], Some(rest[idx..].to_string())),
        None => (rest, None),
    };

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((ui, hp)) => (Some(ui), hp),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
            None => (Some(ui.to_string()), None),
        },
        None => (None, None),
    };

    let (host, port) = if let Some(stripped) = hostport.strip_prefix('[') {
        let close = stripped.find(']').ok_or(-errno::EINVAL)?;
        let h = &stripped[..close];
        let after_bracket = &stripped[close + 1..];
        let p = if let Some(port_str) = after_bracket.strip_prefix(':') {
            if port_str.is_empty() {
                0
            } else {
                port_str.parse::<u16>().map_err(|_| -errno::EINVAL)?
            }
        } else if after_bracket.is_empty() {
            0
        } else {
            return Err(-errno::EINVAL);
        };
        (Some(h.to_string()), p)
    } else if let Some((h, port_str)) = hostport.rsplit_once(':') {
        if port_str.is_empty() {
            (Some(h.to_string()), 0)
        } else {
            let p = port_str.parse::<u16>().map_err(|_| -errno::EINVAL)?;
            (Some(h.to_string()), p)
        }
    } else if hostport.is_empty() {
        (None, 0)
    } else {
        (Some(hostport.to_string()), 0)
    };

    Ok(VlcUrl {
        protocol,
        username,
        password,
        host,
        port,
        path,
        option,
        fragment,
    })
}

/// Composes a `VlcUrl` back into a URI string (`vlc_uri_compose`).
pub fn vlc_uri_compose(url: &VlcUrl) -> String {
    let mut out = String::new();
    if let Some(proto) = &url.protocol {
        out.push_str(proto);
        out.push_str("://");
    }
    if let Some(user) = &url.username {
        out.push_str(user);
        if let Some(pass) = &url.password {
            out.push(':');
            out.push_str(pass);
        }
        out.push('@');
    }
    if let Some(host) = &url.host {
        if host.contains(':') {
            out.push('[');
            out.push_str(host);
            out.push(']');
        } else {
            out.push_str(host);
        }
    }
    if url.port != 0 {
        out.push(':');
        out.push_str(&url.port.to_string());
    }
    if let Some(path) = &url.path {
        if !path.is_empty() && !path.starts_with('/') {
            out.push('/');
        }
        out.push_str(path);
    }
    if let Some(option) = &url.option {
        out.push('?');
        out.push_str(option);
    }
    if let Some(frag) = &url.fragment {
        out.push('#');
        out.push_str(frag);
    }
    out
}

/// Builds a child item SMB URL from `encoded_url` and `file` (`vlc_smb2_get_url` in `smb2.c`).
pub fn vlc_smb2_get_url(url: &VlcUrl, file: &str) -> Option<String> {
    let host = url.host.as_deref()?;
    let mut out = String::new();
    if host.contains(':') {
        out.push_str("smb://[");
        out.push_str(host);
        out.push(']');
    } else {
        out.push_str("smb://");
        out.push_str(host);
    }

    if url.port != 0 {
        out.push(':');
        out.push_str(&url.port.to_string());
    }

    if let Some(path) = url.path.as_deref() {
        out.push_str(path);
        if !path.is_empty() && !path.ends_with('/') {
            out.push('/');
        }
    } else {
        out.push('/');
    }

    out.push_str(file);

    if let Some(option) = url.option.as_deref() {
        out.push('?');
        out.push_str(option);
    }

    Some(out)
}

/// Parses a decoded SMB URL into server, share, and in-share path (`smb2_parse_url`).
pub fn smb2_parse_url(url: &str) -> Result<Smb2Url, i32> {
    let parsed = vlc_url_parse_fixup(url)?;
    let proto = parsed.protocol.as_deref().unwrap_or("");
    if proto != "smb" && proto != "smb2" {
        return Err(-errno::EINVAL);
    }

    let server = parsed
        .host
        .filter(|h| !h.is_empty())
        .ok_or(-errno::EINVAL)?;

    let raw_path = parsed.path.as_deref().unwrap_or("");
    let trimmed = raw_path.trim_start_matches('/');
    let (share, path) = if trimmed.is_empty() {
        (String::new(), String::new())
    } else if let Some((s, p)) = trimmed.split_once('/') {
        (s.to_string(), p.trim_end_matches('/').to_string())
    } else {
        (trimmed.to_string(), String::new())
    };

    let (domain, user) = match parsed.username {
        Some(u) => match u.split_once(';') {
            Some((d, usr)) => (Some(d.to_string()), Some(usr.to_string())),
            None => (None, Some(u)),
        },
        None => (None, None),
    };

    Ok(Smb2Url {
        domain,
        user,
        server,
        port: parsed.port,
        share,
        path,
    })
}

/// Origin of retrieved credentials (`i_get_order` / `GET_FROM_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CredentialGetOrder {
    #[default]
    Init,
    Url,
    Option,
    Keystore,
    FromDialog,
}

/// VLC credential state (`vlc_credential`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcCredential {
    pub psz_username: Option<String>,
    pub psz_password: Option<String>,
    pub psz_realm: Option<String>,
    pub psz_authtype: Option<String>,
    pub i_get_order: CredentialGetOrder,
    dialog_asked: bool,
}

impl VlcCredential {
    /// Initializes credentials from `url` (`vlc_credential_init`).
    pub fn init(url: &VlcUrl) -> Self {
        Self {
            psz_username: url.username.clone(),
            psz_password: url.password.clone(),
            psz_realm: None,
            psz_authtype: None,
            i_get_order: if url.username.is_some() {
                CredentialGetOrder::Url
            } else {
                CredentialGetOrder::Init
            },
            dialog_asked: false,
        }
    }

    pub fn clean(&mut self) {
        self.psz_username = None;
        self.psz_password = None;
        self.psz_realm = None;
        self.psz_authtype = None;
    }
}

/// Outcome of an interruptible socket poll (`vlc_poll_i11e`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PollOutcome {
    Timeout,
    Ready(Vec<(i32, i16)>),
}

/// Result payload carried by `struct vlc_smb2_op`.
#[derive(Debug, Clone, Default)]
pub enum Smb2OpResult {
    #[default]
    None,
    ReadLen(usize),
    FileHandle(u64),
    DirHandle(u64),
    ShareEnum(Vec<Smb2ShareInfo>),
}

/// Asynchronous SMB2 operation tracker (`struct vlc_smb2_op` in `modules/access/smb2.c`).
#[derive(Debug, Clone, Default)]
pub struct Smb2Op {
    pub error_status: i32,
    pub res_done: bool,
    pub res: Smb2OpResult,
    pub last_error: Option<String>,
    pub logs: Vec<String>,
}

impl Smb2Op {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the operation for reuse (`vlc_smb2_op_reset`).
    pub fn reset(&mut self) {
        self.res_done = false;
        self.error_status = 0;
        self.res = Smb2OpResult::None;
        self.last_error = None;
    }

    /// Checks a libsmb2 callback status (`vlc_smb2_check_status` / `VLC_SMB2_CHECK_STATUS`).
    pub fn check_status<B: Smb2Backend>(
        &mut self,
        backend: &B,
        ctx: &B::Context,
        func: &str,
        status: i32,
    ) -> Result<(), i32> {
        if status < 0 {
            let err_str = backend.get_error(ctx);
            self.logs
                .push(format!("warning: {func} failed: {status}, '{err_str}'"));
            if !err_str.is_empty() {
                self.last_error = Some(err_str);
            }
            self.error_status = status;
            Err(-1)
        } else {
            self.res_done = true;
            Ok(())
        }
    }

    /// Records a fatal operation error and destroys the SMB2 context (`vlc_smb2_set_error`).
    pub fn set_error<B: Smb2Backend>(
        &mut self,
        backend: &mut B,
        ctx: &mut Option<B::Context>,
        func: &str,
        err: i32,
    ) {
        if let Some(c) = ctx.as_ref() {
            let err_str = backend.get_error(c);
            if !err_str.is_empty() && self.last_error.is_none() {
                self.last_error = Some(err_str.clone());
            }
            if err != -errno::EINTR {
                self.logs
                    .push(format!("error: {func} failed: {err}, {err_str}"));
            }
        }

        if self.error_status == 0 {
            self.error_status = err;
        }

        if let Some(c) = ctx.take() {
            backend.destroy_context(c);
        }
    }

    /// Runs the SMB2 event loop until `res_done` or `error_status != 0` (`vlc_smb2_mainloop`).
    pub fn mainloop<B: Smb2Backend>(
        &mut self,
        backend: &mut B,
        ctx: &mut Option<B::Context>,
    ) -> i32 {
        while self.error_status == 0 && !self.res_done {
            let Some(c) = ctx.as_mut() else {
                if self.error_status == 0 {
                    self.error_status = -errno::EINVAL;
                }
                break;
            };

            let (fds, timeout_ms) = backend.get_fds(c);
            let events = backend.which_events(c);

            match fds {
                None => {
                    self.set_error(backend, ctx, "poll", -errno::EINVAL);
                }
                Some(fd_list) => match backend.poll_i11e(&fd_list, events, timeout_ms) {
                    Err(err) => {
                        if err == errno::EINTR {
                            self.logs
                                .push("warning: vlc_poll_i11e interrupted".to_string());
                        }
                        self.set_error(backend, ctx, "poll", -err);
                    }
                    Ok(PollOutcome::Timeout) => {
                        let rc = if let Some(c) = ctx.as_mut() {
                            backend.service_fd(c, -1, 0, self)
                        } else {
                            -errno::EINVAL
                        };
                        if rc < 0 {
                            self.set_error(backend, ctx, "smb2_service", -errno::EINVAL);
                        }
                    }
                    Ok(PollOutcome::Ready(ready_fds)) => {
                        for (fd, revents) in ready_fds {
                            if revents != 0 {
                                let rc = if let Some(c) = ctx.as_mut() {
                                    backend.service_fd(c, fd, revents, self)
                                } else {
                                    -errno::EINVAL
                                };
                                if rc < 0 {
                                    self.set_error(backend, ctx, "smb2_service", -errno::EINVAL);
                                }
                            }
                        }
                    }
                },
            }
        }

        if self.error_status != 0 {
            if let Some(c) = ctx.take() {
                if self.last_error.is_none() {
                    let msg = backend.get_error(&c);
                    if !msg.is_empty() {
                        self.last_error = Some(msg);
                    }
                }
                backend.destroy_context(c);
            }
        }

        self.error_status
    }
}

/// Stream control queries handled by `FileControl` and `access_vaDirectoryControlHelper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    IsDirectory,
}

/// Stream control responses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamControlValue {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Active access mode established by `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Smb2AccessMode {
    File,
    Directory,
    ShareEnum,
}

/// Access cache entry mirroring `struct vlc_access_cache_entry` (`modules/access/cache.h`).
pub struct Smb2CacheEntry<C> {
    pub context: Option<C>,
    pub url: String,
    pub username: Option<String>,
}

/// Builds the canonical cache key URL (`vlc_access_cache_entry_CreateSmbUrl`).
pub fn create_smb_cache_url(server: &str, share: &str) -> String {
    format!("smb://{server}/{share}")
}

/// Thread-safe-structured session cache mirroring `VLC_ACCESS_CACHE_REGISTER(smb2_cache)`.
pub struct Smb2AccessCache<C> {
    entries: Vec<Smb2CacheEntry<C>>,
}

impl<C> Default for Smb2AccessCache<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> Smb2AccessCache<C> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn take_smb_entry(
        &mut self,
        server: &str,
        share: &str,
        username: Option<&str>,
    ) -> Option<Smb2CacheEntry<C>> {
        let target_url = create_smb_cache_url(server, share);
        let pos = self
            .entries
            .iter()
            .position(|e| e.url == target_url && e.username.as_deref() == username)?;
        Some(self.entries.remove(pos))
    }

    pub fn add_entry(&mut self, entry: Smb2CacheEntry<C>) {
        self.entries.push(entry);
    }

    pub fn clear<B: Smb2Backend<Context = C>>(&mut self, backend: &mut B) {
        for mut entry in self.entries.drain(..) {
            if let Some(ctx) = entry.context.take() {
                let mut opt = Some(ctx);
                let mut op = Smb2Op::new();
                if let Some(c) = opt.as_mut() {
                    if backend.disconnect_share_async(c, &mut op) >= 0 {
                        let _ = op.mainloop(backend, &mut opt);
                    }
                }
                if let Some(c) = opt.take() {
                    backend.destroy_context(c);
                }
            }
        }
    }
}

/// Host environment abstraction for VLC options, dialogs, keystore, and NetBIOS resolution.
pub trait Smb2Environment {
    fn inherit_string(&self, name: &str) -> Option<String>;
    fn inherit_integer(&self, name: &str) -> Option<i64>;
    fn var_create_void(&mut self, name: &str);
    fn display_error(&mut self, title: &str, message: &str);
    fn is_killed(&self) -> bool;

    /// Retrieves credentials (`vlc_credential_get`), with `dialog_title == None` for non-interactive pass.
    fn credential_get(
        &mut self,
        cred: &mut VlcCredential,
        user_opt: &str,
        pwd_opt: &str,
        dialog_title: Option<&str>,
        dialog_text: Option<&str>,
        host: Option<&str>,
    ) -> i32;

    /// Stores validated credentials (`vlc_credential_store`).
    fn credential_store(&mut self, cred: &VlcCredential);

    /// NetBIOS / host fallback resolution (`vlc_smb2_resolve`).
    fn resolve_netbios(&mut self, host: &str, port: u16) -> Result<Option<String>, i32>;
}

/// Low-level libsmb2 protocol operations abstracted in pure safe Rust.
pub trait Smb2Backend {
    type Context;

    fn init_context(&mut self) -> Option<Self::Context>;
    fn destroy_context(&mut self, ctx: Self::Context);
    fn get_error(&self, ctx: &Self::Context) -> String;
    fn set_security_mode(&mut self, ctx: &mut Self::Context, mode: u16);
    fn set_password(&mut self, ctx: &mut Self::Context, password: Option<&str>);
    fn set_domain(&mut self, ctx: &mut Self::Context, domain: &str);
    fn local_addr(&self, ctx: &Self::Context) -> Option<IpAddr>;

    fn get_fds(&self, ctx: &Self::Context) -> (Option<Vec<i32>>, i32);
    fn which_events(&self, ctx: &Self::Context) -> i16;
    fn poll_i11e(&mut self, fds: &[i32], events: i16, timeout_ms: i32) -> Result<PollOutcome, i32>;
    fn service_fd(
        &mut self,
        ctx: &mut Self::Context,
        fd: i32,
        revents: i16,
        op: &mut Smb2Op,
    ) -> i32;

    fn connect_share_async(
        &mut self,
        ctx: &mut Self::Context,
        server: &str,
        share: &str,
        username: &str,
        op: &mut Smb2Op,
    ) -> i32;
    fn disconnect_share_async(&mut self, ctx: &mut Self::Context, op: &mut Smb2Op) -> i32;
    fn share_enum_async(&mut self, ctx: &mut Self::Context, op: &mut Smb2Op) -> i32;
    fn stat_async(
        &mut self,
        ctx: &mut Self::Context,
        path: &str,
        out_stat: &mut Smb2Stat64,
        op: &mut Smb2Op,
    ) -> i32;
    fn open_async(
        &mut self,
        ctx: &mut Self::Context,
        path: &str,
        flags: i32,
        op: &mut Smb2Op,
    ) -> i32;
    fn opendir_async(&mut self, ctx: &mut Self::Context, path: &str, op: &mut Smb2Op) -> i32;
    fn read_async(
        &mut self,
        ctx: &mut Self::Context,
        fh: u64,
        buf: &mut [u8],
        op: &mut Smb2Op,
    ) -> i32;
    fn close_async(&mut self, ctx: &mut Self::Context, fh: u64, op: &mut Smb2Op) -> i32;
    fn lseek(
        &mut self,
        ctx: &mut Self::Context,
        fh: u64,
        offset: u64,
        whence: i32,
    ) -> i64;
    fn readdir(&mut self, ctx: &mut Self::Context, dir_handle: u64) -> Option<Smb2DirEnt>;
    fn closedir(&mut self, ctx: &mut Self::Context, dir_handle: u64);
}

/// Core state mirroring `struct access_sys` in `modules/access/smb2.c`.
pub struct Smb2AccessSys<C> {
    pub smb2: Option<C>,
    pub smb2fh: Option<u64>,
    pub smb2dir: Option<u64>,
    pub share_enum: Option<Vec<Smb2ShareInfo>>,
    pub smb2_size: u64,
    pub encoded_url: VlcUrl,
    pub eof: bool,
    pub smb2_connected: bool,
    pub cache_entry: Option<Smb2CacheEntry<C>>,
    pub last_error: Option<String>,
    pub logs: Vec<String>,
}

impl<C> fmt::Debug for Smb2AccessSys<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Smb2AccessSys")
            .field("has_context", &self.smb2.is_some())
            .field("smb2fh", &self.smb2fh)
            .field("smb2dir", &self.smb2dir)
            .field(
                "share_enum_len",
                &self.share_enum.as_ref().map(|v| v.len()),
            )
            .field("smb2_size", &self.smb2_size)
            .field("encoded_url", &self.encoded_url)
            .field("eof", &self.eof)
            .field("smb2_connected", &self.smb2_connected)
            .finish()
    }
}

/// Stateful SMB2 access instance combining `stream_t` callbacks (`Open`, `FileRead`, `FileSeek`,
/// `FileControl`, `DirRead`, `ShareEnum`, `Close`).
pub struct Smb2Access<C> {
    pub sys: Smb2AccessSys<C>,
    pub mode: Smb2AccessMode,
    network_caching_ms: i64,
    closed: bool,
}

impl<C> fmt::Debug for Smb2Access<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Smb2Access")
            .field("sys", &self.sys)
            .field("mode", &self.mode)
            .field("network_caching_ms", &self.network_caching_ms)
            .field("closed", &self.closed)
            .finish()
    }
}

impl<C> Smb2Access<C> {
    /// Opens an SMB2 resource (`Open` in `modules/access/smb2.c`).
    pub fn open<B, E>(
        raw_url: &str,
        backend: &mut B,
        env: &mut E,
        cache: &mut Smb2AccessCache<C>,
    ) -> VlcResult<Self>
    where
        B: Smb2Backend<Context = C>,
        E: Smb2Environment,
    {
        let mut encoded_url =
            vlc_url_parse_fixup(raw_url).map_err(|_| VlcError::Generic("invalid url".into()))?;
        if encoded_url.path.is_none() {
            encoded_url.path = Some("/".to_string());
        }

        let host = encoded_url.host.clone().unwrap_or_default();
        let resolved_host = match env.resolve_netbios(&host, encoded_url.port) {
            Ok(Some(resolved)) => Some(resolved),
            Ok(None) => None,
            Err(err) => {
                return Err(map_open_error(err, env.is_killed(), "resolve"));
            }
        };

        let composed = if let Some(ref rh) = resolved_host {
            let mut resolved_url = encoded_url.clone();
            resolved_url.host = Some(rh.clone());
            vlc_uri_compose(&resolved_url)
        } else {
            vlc_uri_compose(&encoded_url)
        };

        let decoded_url = match vlc_uri_decode(&composed) {
            Some(u) => u,
            None => return Err(map_open_error(-errno::ENOMEM, env.is_killed(), "uri_decode")),
        };

        let mut credential = VlcCredential::init(&encoded_url);
        let var_domain = env.inherit_string(OPT_SMB_DOMAIN);
        credential.psz_realm = var_domain;

        if env.credential_get(&mut credential, OPT_SMB_USER, OPT_SMB_PWD, None, None, None)
            == -errno::EINTR
        {
            credential.clean();
            return Err(map_open_error(
                -errno::EINTR,
                env.is_killed(),
                "credential_get",
            ));
        }

        let mut sys = Smb2AccessSys {
            smb2: None,
            smb2fh: None,
            smb2dir: None,
            share_enum: None,
            smb2_size: 0,
            encoded_url,
            eof: false,
            smb2_connected: false,
            cache_entry: None,
            last_error: None,
            logs: Vec::new(),
        };

        let mut ret = Self::connect_open_share(
            &mut sys,
            &decoded_url,
            &credential,
            false,
            backend,
            cache,
        );

        // Windows 11 KB5026436 guest/anonymous login workaround: retry with empty password.
        if ret == -errno::EINVAL && credential.psz_username.is_none() {
            ret = Self::connect_open_share(
                &mut sys,
                &decoded_url,
                &credential,
                true,
                backend,
                cache,
            );
        }

        let dialog_host = sys.encoded_url.host.clone();
        while vlc_smb2_status_denied(ret)
            && env.credential_get(
                &mut credential,
                OPT_SMB_USER,
                OPT_SMB_PWD,
                Some(SMB_LOGIN_DIALOG_TITLE),
                Some(SMB_LOGIN_DIALOG_TEXT),
                dialog_host.as_deref(),
            ) == 0
        {
            ret = Self::connect_open_share(
                &mut sys,
                &decoded_url,
                &credential,
                false,
                backend,
                cache,
            );
        }

        if ret == 0 {
            env.credential_store(&credential);
        }

        let from_dialog = credential.i_get_order == CredentialGetOrder::FromDialog;
        credential.clean();

        if ret != 0 {
            let err_msg = if let Some(ref c) = sys.smb2 {
                backend.get_error(c)
            } else {
                sys.last_error.clone().unwrap_or_default()
            };
            if !err_msg.is_empty() {
                env.display_error("SMB2 operation failed", &err_msg);
            }
            if from_dialog {
                env.var_create_void(VAR_SMB_DIALOG_FAILED);
            }
            if let Some(c) = sys.smb2.take() {
                backend.destroy_context(c);
            }
            return Err(map_open_error(ret, env.is_killed(), "smb2_open"));
        }

        let mode = if sys.smb2fh.is_some() {
            Smb2AccessMode::File
        } else if sys.smb2dir.is_some() {
            Smb2AccessMode::Directory
        } else if sys.share_enum.is_some() {
            Smb2AccessMode::ShareEnum
        } else {
            return Err(VlcError::Generic("unreachable smb2 access state".into()));
        };

        let network_caching_ms = env
            .inherit_integer(OPT_NETWORK_CACHING)
            .unwrap_or(DEFAULT_NETWORK_CACHING_MS);

        Ok(Self {
            sys,
            mode,
            network_caching_ms,
            closed: false,
        })
    }

    fn connect_open_share<B: Smb2Backend<Context = C>>(
        sys: &mut Smb2AccessSys<C>,
        url: &str,
        credential: &VlcCredential,
        guest_with_valid_passwd: bool,
        backend: &mut B,
        cache: &mut Smb2AccessCache<C>,
    ) -> i32 {
        let Some(fresh_ctx) = backend.init_context() else {
            sys.logs.push("error: smb2_init_context failed".to_string());
            return -errno::ENOMEM;
        };
        sys.smb2 = Some(fresh_ctx);

        let smb2_url = match smb2_parse_url(url) {
            Ok(parsed) => parsed,
            Err(_) => {
                sys.logs.push("error: smb2_parse_url failed".to_string());
                Self::cleanup_failed_connect(sys, backend);
                return -errno::EINVAL;
            }
        };

        let do_enum = smb2_url.share.is_empty();
        let share = if do_enum { "IPC$" } else { &smb2_url.share };
        let (username, password): (&str, Option<&str>) = match credential.psz_username.as_deref() {
            Some(u) => (u, credential.psz_password.as_deref()),
            None => (
                "Guest",
                if guest_with_valid_passwd {
                    Some("")
                } else {
                    None
                },
            ),
        };
        let domain = credential.psz_realm.as_deref().unwrap_or("");

        if let Some(mut cache_entry) = cache.take_smb_entry(
            &smb2_url.server,
            share,
            credential.psz_username.as_deref(),
        ) {
            let mut cached_ctx = cache_entry.context.take();
            let err = Self::open_share(sys, &mut cached_ctx, &smb2_url, do_enum, backend);
            if err == 0 && cached_ctx.is_some() {
                if let Some(unused) = sys.smb2.take() {
                    backend.destroy_context(unused);
                }
                sys.smb2 = cached_ctx;
                sys.smb2_connected = true;
                sys.cache_entry = Some(cache_entry);
                sys.logs.push("debug: re-using old smb2 session".to_string());
                return 0;
            } else if let Some(c) = cached_ctx.take() {
                backend.destroy_context(c);
            }
        }

        if let Some(c) = sys.smb2.as_mut() {
            backend.set_security_mode(c, SMB2_NEGOTIATE_SIGNING_ENABLED);
            backend.set_password(c, password);
            backend.set_domain(c, domain);
        }

        let err = Self::connect_share(sys, &smb2_url.server, share, username, backend);
        if err < 0 {
            Self::cleanup_failed_connect(sys, backend);
            return err;
        }

        sys.smb2_connected = true;
        Self::print_addr(sys, backend);

        let mut ctx_opt = sys.smb2.take();
        let err = Self::open_share(sys, &mut ctx_opt, &smb2_url, do_enum, backend);
        sys.smb2 = ctx_opt;
        if err < 0 {
            Self::cleanup_failed_connect(sys, backend);
            return err;
        }

        sys.cache_entry = Some(Smb2CacheEntry {
            context: None,
            url: create_smb_cache_url(&smb2_url.server, share),
            username: credential.psz_username.clone(),
        });

        0
    }

    fn cleanup_failed_connect<B: Smb2Backend<Context = C>>(
        sys: &mut Smb2AccessSys<C>,
        backend: &mut B,
    ) {
        if sys.smb2.is_some() {
            if sys.smb2_connected {
                let mut ctx = sys.smb2.take();
                let _ = Self::disconnect_share(&mut ctx, backend, &mut sys.logs);
                sys.smb2 = ctx;
                sys.smb2_connected = false;
            }
            if let Some(c) = sys.smb2.take() {
                backend.destroy_context(c);
            }
        }
    }

    fn connect_share<B: Smb2Backend<Context = C>>(
        sys: &mut Smb2AccessSys<C>,
        server: &str,
        share: &str,
        username: &str,
        backend: &mut B,
    ) -> i32 {
        let mut op = Smb2Op::new();
        let mut ctx = sys.smb2.take();
        let err = match ctx.as_mut() {
            Some(c) => backend.connect_share_async(c, server, share, username, &mut op),
            None => -errno::EINVAL,
        };
        if err < 0 {
            op.set_error(backend, &mut ctx, "smb2_connect_share_async", err);
            if op.last_error.is_some() {
                sys.last_error = op.last_error.take();
            }
            sys.logs.extend(op.logs);
            sys.smb2 = ctx;
            return op.error_status;
        }
        let rc = op.mainloop(backend, &mut ctx);
        if op.last_error.is_some() {
            sys.last_error = op.last_error.take();
        }
        sys.logs.extend(op.logs);
        sys.smb2 = ctx;
        rc
    }

    fn disconnect_share<B: Smb2Backend<Context = C>>(
        ctx: &mut Option<C>,
        backend: &mut B,
        logs: &mut Vec<String>,
    ) -> i32 {
        let mut op = Smb2Op::new();
        let err = match ctx.as_mut() {
            Some(c) => backend.disconnect_share_async(c, &mut op),
            None => -errno::EINVAL,
        };
        if err < 0 {
            op.set_error(backend, ctx, "smb2_disconnect_share_async", err);
            logs.extend(op.logs);
            return -1;
        }
        let rc = op.mainloop(backend, ctx);
        logs.extend(op.logs);
        rc
    }

    fn print_addr<B: Smb2Backend<Context = C>>(sys: &mut Smb2AccessSys<C>, backend: &B) {
        let Some(c) = sys.smb2.as_ref() else {
            return;
        };
        let Some(addr) = backend.local_addr(c) else {
            return;
        };
        let ip_str = addr.to_string();
        if sys.encoded_url.host.as_deref() == Some(ip_str.as_str()) {
            return;
        }
        let host = sys.encoded_url.host.as_deref().unwrap_or("");
        sys.logs
            .push(format!("debug: {host}: connected from {ip_str}"));
    }

    fn open_share<B: Smb2Backend<Context = C>>(
        sys: &mut Smb2AccessSys<C>,
        ctx: &mut Option<C>,
        smb2_url: &Smb2Url,
        do_enum: bool,
        backend: &mut B,
    ) -> i32 {
        let mut op = Smb2Op::new();
        let mut smb2_stat = Smb2Stat64::default();

        let ret = if do_enum {
            match ctx.as_mut() {
                Some(c) => backend.share_enum_async(c, &mut op),
                None => -errno::EINVAL,
            }
        } else {
            let stat_ret = match ctx.as_mut() {
                Some(c) => backend.stat_async(c, &smb2_url.path, &mut smb2_stat, &mut op),
                None => -errno::EINVAL,
            };
            if stat_ret < 0 {
                op.set_error(backend, ctx, "smb2_stat_async", stat_ret);
                if op.last_error.is_some() {
                    sys.last_error = op.last_error.take();
                }
                sys.logs.extend(op.logs);
                return op.error_status;
            }
            if op.mainloop(backend, ctx) != 0 {
                if op.last_error.is_some() {
                    sys.last_error = op.last_error.take();
                }
                sys.logs.extend(op.logs);
                return op.error_status;
            }

            match smb2_stat.smb2_type {
                Smb2NodeType::File => {
                    op.reset();
                    sys.smb2_size = smb2_stat.smb2_size;
                    match ctx.as_mut() {
                        Some(c) => {
                            backend.open_async(c, &smb2_url.path, SMB2_O_RDONLY, &mut op)
                        }
                        None => -errno::EINVAL,
                    }
                }
                Smb2NodeType::Directory => {
                    op.reset();
                    match ctx.as_mut() {
                        Some(c) => backend.opendir_async(c, &smb2_url.path, &mut op),
                        None => -errno::EINVAL,
                    }
                }
                _ => {
                    sys.logs
                        .push("error: smb2_stat_cb: file type not handled".to_string());
                    -errno::ENOENT
                }
            }
        };

        if ret < 0 {
            op.set_error(backend, ctx, "smb2_open*_async", ret);
            if op.last_error.is_some() {
                sys.last_error = op.last_error.take();
            }
            sys.logs.extend(op.logs);
            return op.error_status;
        }

        if op.mainloop(backend, ctx) != 0 {
            if op.last_error.is_some() {
                sys.last_error = op.last_error.take();
            }
            sys.logs.extend(op.logs);
            return op.error_status;
        }

        sys.logs.extend(op.logs);
        match op.res {
            Smb2OpResult::ShareEnum(shares) if do_enum => {
                sys.share_enum = Some(shares);
                0
            }
            Smb2OpResult::FileHandle(fh) if !do_enum && smb2_stat.smb2_type == Smb2NodeType::File => {
                sys.smb2fh = Some(fh);
                0
            }
            Smb2OpResult::DirHandle(dh)
                if !do_enum && smb2_stat.smb2_type == Smb2NodeType::Directory =>
            {
                sys.smb2dir = Some(dh);
                0
            }
            _ => -errno::EINVAL,
        }
    }

    /// Reads up to `buf.len()` bytes (clamped to 256 KiB per `FileRead` in `smb2.c`).
    pub fn file_read<B: Smb2Backend<Context = C>>(
        &mut self,
        backend: &mut B,
        buf: &mut [u8],
    ) -> usize {
        if self.mode != Smb2AccessMode::File || self.sys.eof || self.sys.smb2.is_none() {
            return 0;
        }
        let Some(fh) = self.sys.smb2fh else {
            return 0;
        };

        let clamped_len = buf.len().min(MAX_SMB2_READ_SIZE);
        let slice = &mut buf[..clamped_len];

        let mut op = Smb2Op::new();
        let mut ctx = self.sys.smb2.take();
        let err = match ctx.as_mut() {
            Some(c) => backend.read_async(c, fh, slice, &mut op),
            None => -errno::EINVAL,
        };
        if err < 0 {
            op.set_error(backend, &mut ctx, "smb2_read_async", err);
            self.sys.logs.extend(op.logs);
            self.sys.smb2 = ctx;
            return 0;
        }

        let rc = op.mainloop(backend, &mut ctx);
        self.sys.logs.extend(op.logs);
        self.sys.smb2 = ctx;
        if rc < 0 {
            return 0;
        }

        let read_len = match op.res {
            Smb2OpResult::ReadLen(n) => n,
            _ => 0,
        };
        if read_len == 0 {
            self.sys.eof = true;
        }
        read_len
    }

    /// Seeks to byte offset `pos` (`FileSeek` in `modules/access/smb2.c`).
    pub fn file_seek<B: Smb2Backend<Context = C>>(
        &mut self,
        backend: &mut B,
        pos: u64,
    ) -> VlcResult<()> {
        if self.mode != Smb2AccessMode::File || self.sys.smb2.is_none() {
            return Err(VlcError::Generic("smb2 context closed".into()));
        }
        if pos > i64::MAX as u64 {
            self.sys.logs.push(format!(
                "error: can't seek past INT64_MAX (requested: {pos})"
            ));
            return Err(VlcError::Generic("seek past i64::MAX".into()));
        }
        let Some(fh) = self.sys.smb2fh else {
            return Err(VlcError::Generic("missing file handle".into()));
        };

        let mut op = Smb2Op::new();
        let mut ctx = self.sys.smb2.take();
        let err = match ctx.as_mut() {
            Some(c) => backend.lseek(c, fh, pos, SMB2_SEEK_SET),
            None => -errno::EINVAL as i64,
        };
        if err < 0 {
            op.set_error(backend, &mut ctx, "smb2_lseek", err as i32);
            self.sys.logs.extend(op.logs);
            self.sys.smb2 = ctx;
            return Err(VlcError::Io(format!("smb2_lseek failed: {err}")));
        }
        self.sys.smb2 = ctx;
        self.sys.eof = false;
        Ok(())
    }

    /// Handles `FileControl` (and directory control helper for `Directory` / `ShareEnum`).
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        match self.mode {
            Smb2AccessMode::File => match query {
                StreamControlQuery::CanSeek => Ok(StreamControlValue::Bool(true)),
                StreamControlQuery::CanFastSeek => Ok(StreamControlValue::Bool(false)),
                StreamControlQuery::CanPause
                | StreamControlQuery::CanControlPace
                | StreamControlQuery::CanDownload => Ok(StreamControlValue::Bool(true)),
                StreamControlQuery::GetSize => Ok(StreamControlValue::Size(self.sys.smb2_size)),
                StreamControlQuery::GetPtsDelay => Ok(StreamControlValue::PtsDelay(
                    vlc_tick_from_ms(self.network_caching_ms),
                )),
                StreamControlQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
                StreamControlQuery::IsDirectory => Ok(StreamControlValue::Bool(false)),
            },
            Smb2AccessMode::Directory | Smb2AccessMode::ShareEnum => match query {
                StreamControlQuery::CanSeek
                | StreamControlQuery::CanFastSeek
                | StreamControlQuery::CanPause
                | StreamControlQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
                StreamControlQuery::IsDirectory => Ok(StreamControlValue::Bool(true)),
                StreamControlQuery::GetPtsDelay => Ok(StreamControlValue::PtsDelay(
                    vlc_tick_from_ms(self.network_caching_ms),
                )),
                _ => Err(VlcError::Generic("unsupported directory control".into())),
            },
        }
    }

    /// Builds and appends an `InputItem` (`AddItem` in `modules/access/smb2.c`).
    fn add_item(
        &self,
        items: &mut Vec<InputItem>,
        name: &str,
        item_type: InputItemType,
        stats: Option<&Smb2Stat64>,
    ) -> VlcResult<()> {
        let name_encoded = vlc_uri_encode(name);
        let url = vlc_smb2_get_url(&self.sys.encoded_url, &name_encoded)
            .ok_or(VlcError::NoMem)?;

        let mut item = InputItem::new(url, name.to_string(), item_type, true);
        if let Some(st) = stats {
            item.add_stat("mtime", st.smb2_mtime);
            item.add_stat("size", st.smb2_size);
        }
        items.push(item);
        Ok(())
    }

    /// Enumerates directory entries (`DirRead` in `modules/access/smb2.c`).
    pub fn dir_read<B: Smb2Backend<Context = C>>(
        &mut self,
        backend: &mut B,
    ) -> VlcResult<Vec<InputItem>> {
        if self.mode != Smb2AccessMode::Directory {
            return Err(VlcError::Generic("not a directory stream".into()));
        }
        let dir_handle = self
            .sys
            .smb2dir
            .ok_or_else(|| VlcError::Generic("missing smb2dir".into()))?;

        let mut items = Vec::new();
        loop {
            let dirent = match self.sys.smb2.as_mut() {
                Some(c) => backend.readdir(c, dir_handle),
                None => None,
            };
            let Some(de) = dirent else {
                break;
            };
            let item_type = match de.st.smb2_type {
                Smb2NodeType::File => InputItemType::File,
                Smb2NodeType::Directory => InputItemType::Directory,
                _ => InputItemType::Unknown,
            };
            self.add_item(&mut items, &de.name, item_type, Some(&de.st))?;
        }
        Ok(items)
    }

    /// Enumerates visible disk shares (`ShareEnum` in `modules/access/smb2.c`).
    pub fn share_enum(&self) -> VlcResult<Vec<InputItem>> {
        if self.mode != Smb2AccessMode::ShareEnum {
            return Err(VlcError::Generic("not a share enum stream".into()));
        }
        let shares = self
            .sys
            .share_enum
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing share_enum".into()))?;

        let mut items = Vec::new();
        for info in shares {
            if (info.share_type & SMB2_SHARE_TYPE_HIDDEN) != 0 {
                continue;
            }
            if (info.share_type & SMB2_SHARE_TYPE_MASK) == SMB2_SHARE_TYPE_DISKTREE {
                self.add_item(&mut items, &info.netname, InputItemType::Directory, None)?;
            }
        }
        Ok(items)
    }

    /// Closes the SMB2 access stream and updates the session cache (`Close` in `smb2.c`).
    pub fn close<B: Smb2Backend<Context = C>>(
        mut self,
        backend: &mut B,
        cache: &mut Smb2AccessCache<C>,
    ) {
        self.close_inner(backend, cache);
    }

    fn close_inner<B: Smb2Backend<Context = C>>(
        &mut self,
        backend: &mut B,
        cache: &mut Smb2AccessCache<C>,
    ) {
        if self.closed {
            return;
        }
        self.closed = true;

        if let Some(fh) = self.sys.smb2fh.take() {
            if self.sys.smb2.is_some() {
                let mut ctx = self.sys.smb2.take();
                let mut op = Smb2Op::new();
                let err = match ctx.as_mut() {
                    Some(c) => backend.close_async(c, fh, &mut op),
                    None => -errno::EINVAL,
                };
                if err < 0 {
                    op.set_error(backend, &mut ctx, "smb2_close_async", err);
                } else {
                    let _ = op.mainloop(backend, &mut ctx);
                }
                self.sys.logs.extend(op.logs);
                self.sys.smb2 = ctx;
            }
        } else if let Some(dh) = self.sys.smb2dir.take() {
            if let Some(c) = self.sys.smb2.as_mut() {
                backend.closedir(c, dh);
            }
        } else if let Some(_shares) = self.sys.share_enum.take() {
            // Owned Vec<Smb2ShareInfo> is freed on drop (`smb2_free_data`).
        }

        if let Some(ctx) = self.sys.smb2.take() {
            if let Some(mut entry) = self.sys.cache_entry.take() {
                entry.context = Some(ctx);
                cache.add_entry(entry);
            } else {
                backend.destroy_context(ctx);
            }
        }
    }
}

fn map_open_error(ret: i32, killed: bool, context: &str) -> VlcError {
    if ret == -errno::EINTR || ret == -errno::EIO || killed {
        VlcError::Timeout
    } else {
        VlcError::Generic(format!("{context} failed ({ret})"))
    }
}

/// Validates an IPv4 address string (helper mirroring `inet_pton(AF_INET, ...)`).
pub fn is_valid_ipv4(host: &str) -> bool {
    host.parse::<Ipv4Addr>().is_ok()
}

/// In-memory virtual SMB2 backend and environment useful for deterministic testing and emulation.
#[derive(Debug, Clone)]
pub enum VirtualEntry {
    File { data: Vec<u8>, mtime: u64 },
    Directory { children: Vec<String> },
}

#[derive(Debug, Clone)]
pub struct VirtualContext {
    pub id: u64,
    pub security_mode: u16,
    pub password: Option<String>,
    pub domain: String,
    pub connected_server: Option<String>,
    pub connected_share: Option<String>,
    pub connected_user: Option<String>,
    pub next_handle: u64,
    pub open_files: HashMap<u64, (String, usize)>,
    pub open_dirs: HashMap<u64, (Vec<Smb2DirEnt>, usize)>,
    pub last_error: String,
    pub local_ip: IpAddr,
    pub pending_result: Option<(i32, Smb2OpResult)>,
}

#[derive(Debug, Default)]
pub struct VirtualSmb2Backend {
    pub shares: HashMap<String, Vec<Smb2ShareInfo>>,
    pub files: HashMap<(String, String), VirtualEntry>,
    pub require_auth_for_guest_null: bool,
    pub require_credentials: Option<(String, String)>,
    pub next_ctx_id: u64,
    pub active_contexts: usize,
}

impl VirtualSmb2Backend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_share(&mut self, server: &str, name: &str, share_type: u32, remark: &str) {
        self.shares
            .entry(server.to_string())
            .or_default()
            .push(Smb2ShareInfo {
                netname: name.to_string(),
                share_type,
                remark: remark.to_string(),
            });
    }

    pub fn add_file(&mut self, share: &str, path: &str, data: Vec<u8>, mtime: u64) {
        self.files.insert(
            (share.to_string(), path.to_string()),
            VirtualEntry::File { data, mtime },
        );
    }

    pub fn add_dir(&mut self, share: &str, path: &str, children: Vec<String>) {
        self.files.insert(
            (share.to_string(), path.to_string()),
            VirtualEntry::Directory { children },
        );
    }
}

impl Smb2Backend for VirtualSmb2Backend {
    type Context = VirtualContext;

    fn init_context(&mut self) -> Option<Self::Context> {
        self.next_ctx_id += 1;
        self.active_contexts += 1;
        Some(VirtualContext {
            id: self.next_ctx_id,
            security_mode: 0,
            password: None,
            domain: String::new(),
            connected_server: None,
            connected_share: None,
            connected_user: None,
            next_handle: 1,
            open_files: HashMap::new(),
            open_dirs: HashMap::new(),
            last_error: String::new(),
            local_ip: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
            pending_result: None,
        })
    }

    fn destroy_context(&mut self, _ctx: Self::Context) {
        self.active_contexts = self.active_contexts.saturating_sub(1);
    }

    fn get_error(&self, ctx: &Self::Context) -> String {
        ctx.last_error.clone()
    }

    fn set_security_mode(&mut self, ctx: &mut Self::Context, mode: u16) {
        ctx.security_mode = mode;
    }

    fn set_password(&mut self, ctx: &mut Self::Context, password: Option<&str>) {
        ctx.password = password.map(str::to_string);
    }

    fn set_domain(&mut self, ctx: &mut Self::Context, domain: &str) {
        ctx.domain = domain.to_string();
    }

    fn local_addr(&self, ctx: &Self::Context) -> Option<IpAddr> {
        Some(ctx.local_ip)
    }

    fn get_fds(&self, _ctx: &Self::Context) -> (Option<Vec<i32>>, i32) {
        (Some(vec![3]), 1000)
    }

    fn which_events(&self, _ctx: &Self::Context) -> i16 {
        1
    }

    fn poll_i11e(
        &mut self,
        fds: &[i32],
        events: i16,
        _timeout_ms: i32,
    ) -> Result<PollOutcome, i32> {
        Ok(PollOutcome::Ready(
            fds.iter().map(|&fd| (fd, events)).collect(),
        ))
    }

    fn service_fd(
        &mut self,
        ctx: &mut Self::Context,
        _fd: i32,
        _revents: i16,
        op: &mut Smb2Op,
    ) -> i32 {
        if let Some((status, res)) = ctx.pending_result.take() {
            if op.check_status(self, ctx, "virtual_cb", status).is_ok() {
                op.res = res;
            }
        }
        0
    }

    fn connect_share_async(
        &mut self,
        ctx: &mut Self::Context,
        server: &str,
        share: &str,
        username: &str,
        _op: &mut Smb2Op,
    ) -> i32 {
        if self.require_auth_for_guest_null && username == "Guest" && ctx.password.is_none() {
            ctx.last_error = "STATUS_INVALID_PARAMETER".to_string();
            ctx.pending_result = Some((-errno::EINVAL, Smb2OpResult::None));
            return 0;
        }
        if let Some((ref req_u, ref req_p)) = self.require_credentials {
            if username != req_u || ctx.password.as_deref() != Some(req_p.as_str()) {
                ctx.last_error = "STATUS_LOGON_FAILURE".to_string();
                ctx.pending_result = Some((-errno::EACCES, Smb2OpResult::None));
                return 0;
            }
        }

        ctx.connected_server = Some(server.to_string());
        ctx.connected_share = Some(share.to_string());
        ctx.connected_user = Some(username.to_string());
        ctx.pending_result = Some((0, Smb2OpResult::None));
        0
    }

    fn disconnect_share_async(&mut self, ctx: &mut Self::Context, _op: &mut Smb2Op) -> i32 {
        ctx.connected_server = None;
        ctx.connected_share = None;
        ctx.pending_result = Some((0, Smb2OpResult::None));
        0
    }

    fn share_enum_async(&mut self, ctx: &mut Self::Context, _op: &mut Smb2Op) -> i32 {
        let list = match ctx.connected_server.as_deref() {
            Some(srv) => self.shares.get(srv).cloned().unwrap_or_default(),
            None => self.shares.values().flatten().cloned().collect(),
        };
        ctx.pending_result = Some((0, Smb2OpResult::ShareEnum(list)));
        0
    }

    fn stat_async(
        &mut self,
        ctx: &mut Self::Context,
        path: &str,
        out_stat: &mut Smb2Stat64,
        _op: &mut Smb2Op,
    ) -> i32 {
        let share = ctx.connected_share.clone().unwrap_or_default();
        match self.files.get(&(share, path.to_string())) {
            Some(VirtualEntry::File { data, mtime }) => {
                *out_stat = Smb2Stat64 {
                    smb2_type: Smb2NodeType::File,
                    smb2_size: data.len() as u64,
                    smb2_mtime: *mtime,
                    smb2_atime: *mtime,
                    smb2_ctime: *mtime,
                };
                ctx.pending_result = Some((0, Smb2OpResult::None));
                0
            }
            Some(VirtualEntry::Directory { .. }) => {
                *out_stat = Smb2Stat64 {
                    smb2_type: Smb2NodeType::Directory,
                    smb2_size: 0,
                    smb2_mtime: 0,
                    smb2_atime: 0,
                    smb2_ctime: 0,
                };
                ctx.pending_result = Some((0, Smb2OpResult::None));
                0
            }
            None => {
                ctx.last_error = "STATUS_OBJECT_NAME_NOT_FOUND".to_string();
                ctx.pending_result = Some((-errno::ENOENT, Smb2OpResult::None));
                0
            }
        }
    }

    fn open_async(
        &mut self,
        ctx: &mut Self::Context,
        path: &str,
        _flags: i32,
        _op: &mut Smb2Op,
    ) -> i32 {
        let fh = ctx.next_handle;
        ctx.next_handle += 1;
        ctx.open_files.insert(fh, (path.to_string(), 0));
        ctx.pending_result = Some((0, Smb2OpResult::FileHandle(fh)));
        0
    }

    fn opendir_async(&mut self, ctx: &mut Self::Context, path: &str, _op: &mut Smb2Op) -> i32 {
        let share = ctx.connected_share.clone().unwrap_or_default();
        let entries = match self.files.get(&(share.clone(), path.to_string())) {
            Some(VirtualEntry::Directory { children }) => children
                .iter()
                .map(|child| {
                    let child_path = if path.is_empty() {
                        child.clone()
                    } else {
                        format!("{path}/{child}")
                    };
                    let st = match self.files.get(&(share.clone(), child_path)) {
                        Some(VirtualEntry::File { data, mtime }) => Smb2Stat64 {
                            smb2_type: Smb2NodeType::File,
                            smb2_size: data.len() as u64,
                            smb2_mtime: *mtime,
                            smb2_atime: *mtime,
                            smb2_ctime: *mtime,
                        },
                        Some(VirtualEntry::Directory { .. }) => Smb2Stat64 {
                            smb2_type: Smb2NodeType::Directory,
                            ..Default::default()
                        },
                        None => Smb2Stat64::default(),
                    };
                    Smb2DirEnt {
                        name: child.clone(),
                        st,
                    }
                })
                .collect(),
            _ => Vec::new(),
        };
        let dh = ctx.next_handle;
        ctx.next_handle += 1;
        ctx.open_dirs.insert(dh, (entries, 0));
        ctx.pending_result = Some((0, Smb2OpResult::DirHandle(dh)));
        0
    }

    fn read_async(
        &mut self,
        ctx: &mut Self::Context,
        fh: u64,
        buf: &mut [u8],
        _op: &mut Smb2Op,
    ) -> i32 {
        let share = ctx.connected_share.clone().unwrap_or_default();
        let Some((path, offset)) = ctx.open_files.get_mut(&fh) else {
            ctx.pending_result = Some((-errno::EINVAL, Smb2OpResult::None));
            return 0;
        };
        let Some(VirtualEntry::File { data, .. }) = self.files.get(&(share, path.clone())) else {
            ctx.pending_result = Some((-errno::ENOENT, Smb2OpResult::None));
            return 0;
        };
        if *offset >= data.len() {
            ctx.pending_result = Some((0, Smb2OpResult::ReadLen(0)));
            return 0;
        }
        let avail = &data[*offset..];
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        *offset += n;
        ctx.pending_result = Some((n as i32, Smb2OpResult::ReadLen(n)));
        0
    }

    fn close_async(&mut self, ctx: &mut Self::Context, fh: u64, _op: &mut Smb2Op) -> i32 {
        ctx.open_files.remove(&fh);
        ctx.pending_result = Some((0, Smb2OpResult::None));
        0
    }

    fn lseek(
        &mut self,
        ctx: &mut Self::Context,
        fh: u64,
        offset: u64,
        whence: i32,
    ) -> i64 {
        if whence != SMB2_SEEK_SET {
            return -errno::EINVAL as i64;
        }
        let Some((_, pos)) = ctx.open_files.get_mut(&fh) else {
            return -errno::EINVAL as i64;
        };
        *pos = offset as usize;
        offset as i64
    }

    fn readdir(&mut self, ctx: &mut Self::Context, dir_handle: u64) -> Option<Smb2DirEnt> {
        let (entries, idx) = ctx.open_dirs.get_mut(&dir_handle)?;
        if *idx < entries.len() {
            let item = entries[*idx].clone();
            *idx += 1;
            Some(item)
        } else {
            None
        }
    }

    fn closedir(&mut self, ctx: &mut Self::Context, dir_handle: u64) {
        ctx.open_dirs.remove(&dir_handle);
    }
}

/// Minimal in-memory `Smb2Environment` for unit tests and standalone hosting.
#[derive(Debug, Default)]
pub struct MemorySmb2Environment {
    pub strings: HashMap<String, String>,
    pub integers: HashMap<String, i64>,
    pub void_vars: Vec<String>,
    pub errors: Vec<(String, String)>,
    pub dialog_credentials: Option<(String, String)>,
    pub stored_credentials: Vec<(Option<String>, Option<String>)>,
    pub netbios_map: HashMap<String, String>,
    pub killed: bool,
}

impl Smb2Environment for MemorySmb2Environment {
    fn inherit_string(&self, name: &str) -> Option<String> {
        self.strings.get(name).cloned()
    }

    fn inherit_integer(&self, name: &str) -> Option<i64> {
        self.integers.get(name).copied()
    }

    fn var_create_void(&mut self, name: &str) {
        self.void_vars.push(name.to_string());
    }

    fn display_error(&mut self, title: &str, message: &str) {
        self.errors.push((title.to_string(), message.to_string()));
    }

    fn is_killed(&self) -> bool {
        self.killed
    }

    fn credential_get(
        &mut self,
        cred: &mut VlcCredential,
        user_opt: &str,
        pwd_opt: &str,
        dialog_title: Option<&str>,
        _dialog_text: Option<&str>,
        _host: Option<&str>,
    ) -> i32 {
        if dialog_title.is_none() {
            if cred.psz_username.is_none() {
                if let Some(u) = self.strings.get(user_opt) {
                    cred.psz_username = Some(u.clone());
                    cred.i_get_order = CredentialGetOrder::Option;
                }
            }
            if cred.psz_password.is_none() {
                if let Some(p) = self.strings.get(pwd_opt) {
                    cred.psz_password = Some(p.clone());
                }
            }
            0
        } else if !cred.dialog_asked {
            if let Some((ref u, ref p)) = self.dialog_credentials {
                cred.dialog_asked = true;
                cred.psz_username = Some(u.clone());
                cred.psz_password = Some(p.clone());
                cred.i_get_order = CredentialGetOrder::FromDialog;
                0
            } else {
                -1
            }
        } else {
            -1
        }
    }

    fn credential_store(&mut self, cred: &VlcCredential) {
        self.stored_credentials
            .push((cred.psz_username.clone(), cred.psz_password.clone()));
    }

    fn resolve_netbios(&mut self, host: &str, _port: u16) -> Result<Option<String>, i32> {
        if host.is_empty() || is_valid_ipv4(host) {
            return Ok(None);
        }
        Ok(self.netbios_map.get(host).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encoding_and_smb2_get_url_ipv6_handling() {
        let mut url = vlc_url_parse_fixup("smb://[::1]:445/movies/Action?opt=1").unwrap();
        assert_eq!(url.host.as_deref(), Some("::1"));
        assert_eq!(url.port, 445);
        assert_eq!(url.path.as_deref(), Some("/movies/Action"));
        assert_eq!(url.option.as_deref(), Some("opt=1"));

        let encoded = vlc_uri_encode("my film (2025).mkv");
        let built = vlc_smb2_get_url(&url, &encoded).unwrap();
        assert_eq!(
            built,
            "smb://[::1]:445/movies/Action/my%20film%20%282025%29.mkv?opt=1"
        );

        url.host = Some("fileserver".to_string());
        url.port = 0;
        url.path = Some("/".to_string());
        url.option = None;
        assert_eq!(
            vlc_smb2_get_url(&url, "clip.mp4").as_deref(),
            Some("smb://fileserver/clip.mp4")
        );

        let decoded = vlc_uri_decode(&built).unwrap();
        let smb_parsed = smb2_parse_url(&decoded).unwrap();
        assert_eq!(smb_parsed.server, "::1");
        assert_eq!(smb_parsed.share, "movies");
        assert_eq!(smb_parsed.path, "Action/my film (2025).mkv");
    }

    #[test]
    fn file_read_seek_control_and_session_cache_reuse() {
        let mut backend = VirtualSmb2Backend::new();
        let payload: Vec<u8> = (0..300_000).map(|i| (i % 251) as u8).collect();
        backend.add_file("media", "video.bin", payload.clone(), 1_700_000_000);

        let mut env = MemorySmb2Environment::default();
        env.integers.insert(OPT_NETWORK_CACHING.to_string(), 1_500);
        let mut cache = Smb2AccessCache::new();

        let mut access = Smb2Access::open(
            "smb://nas/media/video.bin",
            &mut backend,
            &mut env,
            &mut cache,
        )
        .unwrap();
        assert_eq!(access.mode, Smb2AccessMode::File);
        assert_eq!(
            access.control(StreamControlQuery::GetSize).unwrap(),
            StreamControlValue::Size(300_000)
        );
        assert_eq!(
            access.control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlValue::PtsDelay(vlc_tick_from_ms(1_500))
        );

        // Read buffer larger than 256 KiB is clamped to MAX_SMB2_READ_SIZE (262_144).
        let mut buf = vec![0u8; 300_000];
        let n1 = access.file_read(&mut backend, &mut buf);
        assert_eq!(n1, MAX_SMB2_READ_SIZE);
        assert_eq!(&buf[..n1], &payload[..MAX_SMB2_READ_SIZE]);

        // Seeking past i64::MAX must fail cleanly.
        assert!(access.file_seek(&mut backend, u64::MAX).is_err());

        // Seek back to 10 and verify read + EOF.
        access.file_seek(&mut backend, 10).unwrap();
        let mut tail = [0u8; 16];
        assert_eq!(access.file_read(&mut backend, &mut tail), 16);
        assert_eq!(&tail, &payload[10..26]);

        access.close(&mut backend, &mut cache);
        assert_eq!(cache.len(), 1);

        // Second open reuses cached session.
        let access2 = Smb2Access::open(
            "smb://nas/media/video.bin",
            &mut backend,
            &mut env,
            &mut cache,
        )
        .unwrap();
        assert!(
            access2
                .sys
                .logs
                .iter()
                .any(|l| l.contains("re-using old smb2 session"))
        );
        access2.close(&mut backend, &mut cache);
        cache.clear(&mut backend);
        assert_eq!(backend.active_contexts, 0);
    }

    #[test]
    fn kb5026436_guest_fallback_and_dialog_auth_retry() {
        let mut backend = VirtualSmb2Backend::new();
        backend.require_auth_for_guest_null = true;
        backend.add_file("public", "hello.txt", b"hello smb2".to_vec(), 42);

        let mut env = MemorySmb2Environment::default();
        let mut cache = Smb2AccessCache::new();

        // First attempt with NULL password returns -EINVAL; Open retries with "".
        let mut access = Smb2Access::open(
            "smb://win11/public/hello.txt",
            &mut backend,
            &mut env,
            &mut cache,
        )
        .unwrap();
        let mut out = [0u8; 32];
        let n = access.file_read(&mut backend, &mut out);
        assert_eq!(&out[..n], b"hello smb2");
        access.close(&mut backend, &mut cache);
        cache.clear(&mut backend);
        assert_eq!(backend.active_contexts, 0);

        // Now require explicit credentials and verify dialog fallback + smb-dialog-failed.
        backend.require_credentials = Some(("alice".into(), "secret".into()));
        let mut cache2 = Smb2AccessCache::new();
        let mut env2 = MemorySmb2Environment::default();
        env2.dialog_credentials = Some(("alice".into(), "wrong".into()));

        let err = Smb2Access::open(
            "smb://win11/public/hello.txt",
            &mut backend,
            &mut env2,
            &mut cache2,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(env2.void_vars.contains(&VAR_SMB_DIALOG_FAILED.to_string()));
        assert!(!env2.errors.is_empty());
        assert_eq!(backend.active_contexts, 0);
    }

    #[test]
    fn dir_read_and_share_enum_filter_hidden_and_non_disk_shares() {
        let mut backend = VirtualSmb2Backend::new();
        backend.add_share("srv", "IPC$", SMB2_SHARE_TYPE_IPC, "Remote IPC");
        backend.add_share(
            "srv",
            "C$",
            SMB2_SHARE_TYPE_DISKTREE | SMB2_SHARE_TYPE_HIDDEN,
            "Default share",
        );
        backend.add_share("srv", "Media", SMB2_SHARE_TYPE_DISKTREE, "Movies");
        backend.add_dir("Media", "", vec!["Sub".into(), "Clip 1.mp4".into()]);
        backend.add_dir("Media", "Sub", vec![]);
        backend.add_file("Media", "Clip 1.mp4", vec![1, 2, 3, 4], 999);

        let mut env = MemorySmb2Environment::default();
        let mut cache = Smb2AccessCache::new();

        // Share enumeration
        let shares_access =
            Smb2Access::open("smb://srv/", &mut backend, &mut env, &mut cache).unwrap();
        assert_eq!(shares_access.mode, Smb2AccessMode::ShareEnum);
        let shares = shares_access.share_enum().unwrap();
        assert_eq!(shares.len(), 1);
        assert_eq!(shares[0].name, "Media");
        assert_eq!(shares[0].uri, "smb://srv/Media");
        assert_eq!(shares[0].item_type, InputItemType::Directory);
        shares_access.close(&mut backend, &mut cache);

        // Directory enumeration
        let mut dir_access =
            Smb2Access::open("smb://srv/Media", &mut backend, &mut env, &mut cache).unwrap();
        assert_eq!(dir_access.mode, Smb2AccessMode::Directory);
        let items = dir_access.dir_read(&mut backend).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].item_type, InputItemType::Directory);
        assert_eq!(items[1].item_type, InputItemType::File);
        assert_eq!(items[1].uri, "smb://srv/Media/Clip%201.mp4");
        assert_eq!(items[1].stats.get("size"), Some(&4));
        assert_eq!(items[1].stats.get("mtime"), Some(&999));
        dir_access.close(&mut backend, &mut cache);
        cache.clear(&mut backend);
        assert_eq!(backend.active_contexts, 0);
    }
}
