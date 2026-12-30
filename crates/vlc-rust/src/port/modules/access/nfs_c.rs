//! Pure-Rust port of `videolan/vlc` `modules/access/nfs.c` (NFS VLC access plug-in).
//!
//! Original provenance:
//! Copyright © 2016 VLC authors, VideoLAN and VideoLabs.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Module capability and metadata constants matching `vlc_module_begin()` in `modules/access/nfs.c`.
pub const NFS_MODULE_SHORTNAME: &str = "NFS";
pub const NFS_MODULE_DESCRIPTION: &str = "NFS input";
pub const NFS_MODULE_CAPABILITY: &str = "access";
pub const NFS_MODULE_SHORTCUT: &str = "nfs";
pub const NFS_OPTION_AUTO_GUID: &str = "nfs-auto-guid";
pub const NFS_OPTION_AUTO_GUID_DEFAULT: bool = true;
pub const NFS_OPTION_NETWORK_CACHING: &str = "network-caching";
pub const NFS_DEFAULT_NETWORK_CACHING_MS: i64 = 1000;

pub const AUTO_GUID_TEXT: &str = "Set NFS uid/guid automatically";
pub const AUTO_GUID_LONGTEXT: &str =
    "If uid/gid are not specified in the url, VLC will automatically set a uid/gid.";

/// POSIX-style file mode bits used by `nfs_stat64_cb` (`S_IFMT`, `S_IFDIR`, `S_IFREG`).
pub const S_IFMT: u32 = 0o170000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFREG: u32 = 0o100000;

/// Standard errno values handled by `nfs_check_status` / `nfs_mount_cb`.
pub const ERRNO_EINTR: i32 = 4;
pub const ERRNO_EACCES: i32 = 13;

/// Opaque handle to an open NFS file (`struct nfsfh *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NfsHandle(pub u64);

/// Opaque handle to an open NFS directory (`struct nfsdir *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NfsDirHandle(pub u64);

/// RPC context kind used by `vlc_rpc_mainloop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RpcContextKind {
    Nfs,
    Mount,
}

/// Access mode selected after `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessMode {
    Unopened,
    File,
    Directory,
    MountExports,
}

/// Directory entry type matching `NF3REG` / `NF3DIR` from `libnfs-raw-nfs.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum NfsDirentType {
    Reg,
    Dir,
    Other(u32),
}

/// VLC playlist item type (`ITEM_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ItemType {
    Unknown,
    File,
    Directory,
}

/// Parsed VLC URL (`vlc_url_t`) produced by `VlcUrl::parse_fixup`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub host: String,
    pub port: Option<u16>,
    pub path: Option<String>,
    pub option: Option<String>,
}

impl VlcUrl {
    /// Parses a URL string in the style of `vlc_UrlParseFixup`.
    pub fn parse_fixup(input: &str) -> VlcResult<Self> {
        let trimmed = input.trim();
        let (protocol, rest) = match trimmed.split_once("://") {
            Some((proto, after)) => {
                if proto.is_empty() {
                    return Err(VlcError::InvalidArg("empty URL scheme".to_string()));
                }
                (Some(proto.to_ascii_lowercase()), after)
            }
            None => (None, trimmed),
        };

        let (before_query, option) = match rest.split_once('?') {
            Some((head, query)) => (
                head,
                if query.is_empty() {
                    None
                } else {
                    Some(query.to_string())
                },
            ),
            None => (rest, None),
        };

        let (authority, path) = match before_query.find('/') {
            Some(idx) => {
                let (auth, p) = before_query.split_at(idx);
                (auth, Some(p.to_string()))
            }
            None => (before_query, None),
        };

        if authority.is_empty() {
            return Err(VlcError::InvalidArg("missing host in URL".to_string()));
        }

        let authority_no_userinfo = match authority.rsplit_once('@') {
            Some((_, host_part)) => host_part,
            None => authority,
        };

        let (host, port) = if authority_no_userinfo.starts_with('[') {
            if let Some(end_bracket) = authority_no_userinfo.find(']') {
                let h = &authority_no_userinfo[..=end_bracket];
                let after = &authority_no_userinfo[end_bracket + 1..];
                let p = if let Some(port_str) = after.strip_prefix(':') {
                    Some(
                        port_str
                            .parse::<u16>()
                            .map_err(|_| VlcError::InvalidArg("invalid port".to_string()))?,
                    )
                } else if after.is_empty() {
                    None
                } else {
                    return Err(VlcError::InvalidArg("invalid IPv6 authority".to_string()));
                };
                (h.to_string(), p)
            } else {
                return Err(VlcError::InvalidArg("unclosed IPv6 bracket".to_string()));
            }
        } else if let Some((h, port_str)) = authority_no_userinfo.rsplit_once(':') {
            let p = port_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg("invalid port".to_string()))?;
            (h.to_string(), Some(p))
        } else {
            (authority_no_userinfo.to_string(), None)
        };

        if host.is_empty() {
            return Err(VlcError::InvalidArg("empty host in URL".to_string()));
        }

        Ok(Self {
            protocol,
            host,
            port,
            path,
            option,
        })
    }
}

/// Decodes percent-encoded URI bytes (`vlc_uri_decode_duplicate`).
pub fn vlc_uri_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg("truncated percent-escape".to_string()));
            }
            let hi = hex_nibble(bytes[i + 1])
                .ok_or_else(|| VlcError::InvalidArg("invalid hex digit".to_string()))?;
            let lo = hex_nibble(bytes[i + 2])
                .ok_or_else(|| VlcError::InvalidArg("invalid hex digit".to_string()))?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| VlcError::InvalidArg("invalid UTF-8 in decoded URI".to_string()))
}

/// Percent-encodes a path component (`vlc_uri_encode`).
pub fn vlc_uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX_UPPER[(b >> 4) as usize] as char);
            out.push(HEX_UPPER[(b & 0x0f) as usize] as char);
        }
    }
    out
}

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Constructs an `nfs://` URL (`NfsGetUrl` in `modules/access/nfs.c`).
///
/// Format: `nfs://<host><path><optional_slash><file>[?<option>]`
pub fn nfs_get_url(url: &VlcUrl, file: &str) -> String {
    let path = url.path.as_deref().unwrap_or("");
    let needs_slash = !path.is_empty() && !path.ends_with('/');
    let mut out = String::with_capacity(
        6 + url.host.len()
            + path.len()
            + usize::from(needs_slash)
            + file.len()
            + url.option.as_ref().map_or(0, |o| 1 + o.len()),
    );
    out.push_str("nfs://");
    out.push_str(&url.host);
    out.push_str(path);
    if needs_slash {
        out.push('/');
    }
    out.push_str(file);
    if let Some(opt) = &url.option {
        out.push('?');
        out.push_str(opt);
    }
    out
}

/// Parsed libnfs URL (`struct nfs_url`) from `nfs_parse_url_incomplete`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NfsUrl {
    pub server: String,
    pub port: Option<u16>,
    pub path: Option<String>,
    pub file: Option<String>,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
}

impl NfsUrl {
    /// Mirrors `nfs_parse_url_incomplete`:
    /// - `nfs://host` -> `path: None, file: None` (list exports)
    /// - `nfs://host/` -> `path: None, file: None`
    /// - `nfs://host/export/dir/file` -> `path: Some("/export/dir"), file: Some("/file")`
    /// - `nfs://host/export/` -> `path: Some("/export"), file: Some("/")`
    /// - `nfs://host/export//` -> `path: Some("/export"), file: Some("/")`
    pub fn parse_incomplete(url: &str) -> VlcResult<Self> {
        let parsed = VlcUrl::parse_fixup(url)?;
        if parsed.protocol.as_deref() != Some("nfs") {
            return Err(VlcError::InvalidArg("URL scheme must be 'nfs'".to_string()));
        }

        let mut uid = None;
        let mut gid = None;
        if let Some(opt) = &parsed.option {
            for pair in opt.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k == "uid" {
                        uid = v.parse::<u32>().ok();
                    } else if k == "gid" {
                        gid = v.parse::<u32>().ok();
                    }
                }
            }
        }

        let (path, file) = match parsed.path.as_deref() {
            None | Some("") | Some("/") => (None, None),
            Some(raw_path) => {
                let collapsed = raw_path.trim_end_matches('/');
                if collapsed.is_empty() {
                    (None, None)
                } else if raw_path.ends_with('/') {
                    (Some(collapsed.to_string()), Some("/".to_string()))
                } else if let Some(last_slash) = raw_path.rfind('/') {
                    if last_slash == 0 {
                        // Single segment like `nfs://host/export`
                        (Some(raw_path.to_string()), Some("/".to_string()))
                    } else {
                        let export = &raw_path[..last_slash];
                        let rel_file = &raw_path[last_slash..];
                        (Some(export.to_string()), Some(rel_file.to_string()))
                    }
                } else {
                    (None, None)
                }
            }
        };

        Ok(Self {
            server: parsed.host,
            port: parsed.port,
            path,
            file,
            uid,
            gid,
        })
    }
}

/// File metadata (`struct nfs_stat_64`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct NfsStat64 {
    pub nfs_mode: u32,
    pub nfs_uid: u32,
    pub nfs_gid: u32,
    pub nfs_size: u64,
    pub nfs_mtime_sec: i64,
}

impl NfsStat64 {
    pub const fn is_dir(self) -> bool {
        (self.nfs_mode & S_IFMT) == S_IFDIR
    }

    pub const fn is_reg(self) -> bool {
        (self.nfs_mode & S_IFMT) == S_IFREG
    }
}

/// Directory entry returned by `nfs_readdir` (`struct nfsdirent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NfsDirent {
    pub name: String,
    pub dirent_type: NfsDirentType,
    pub mtime_sec: i64,
    pub size: u64,
}

/// Output item produced by `DirRead` and `MountRead` (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub item_type: ItemType,
    pub is_net: bool,
    pub meta: VlcMeta,
    pub mtime: Option<i64>,
    pub size: Option<u64>,
}

/// Stream control requests matching `FileControl` in `modules/access/nfs.c`.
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

/// Stream control responses returned by `FileControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlResponse {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Asynchronous events delivered to the `vlc_rpc_mainloop` callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NfsEvent {
    MountComplete {
        status: i32,
        error: Option<String>,
    },
    Stat64Complete {
        status: i32,
        stat: Option<NfsStat64>,
        error: Option<String>,
    },
    OpenDirComplete {
        status: i32,
        dir: Option<NfsDirHandle>,
        error: Option<String>,
    },
    OpenComplete {
        status: i32,
        fh: Option<NfsHandle>,
        error: Option<String>,
    },
    ReadComplete {
        status: i32,
        data: Vec<u8>,
        error: Option<String>,
    },
    SeekComplete {
        status: i32,
        error: Option<String>,
    },
    GetExportsComplete {
        status: i32,
        exports: Vec<String>,
        error: Option<String>,
    },
}

/// Safe pure-Rust abstraction over the `libnfs` + ONC-RPC client context.
pub trait NfsTransport {
    fn nfs_init_context(&mut self) -> VlcResult<()>;
    fn nfs_destroy_context(&mut self);
    fn rpc_init_context(&mut self) -> VlcResult<()>;
    fn rpc_destroy_context(&mut self);

    fn nfs_set_uid(&mut self, uid: u32);
    fn nfs_set_gid(&mut self, gid: u32);

    fn nfs_mount_async(&mut self, server: &str, path: &str) -> Result<(), String>;
    fn nfs_stat64_async(&mut self, file: &str) -> Result<(), String>;
    fn nfs_opendir_async(&mut self, file: &str) -> Result<(), String>;
    fn nfs_open_async(&mut self, file: &str) -> Result<(), String>;
    fn nfs_read_async(&mut self, fh: NfsHandle, len: usize) -> Result<(), String>;
    fn nfs_lseek_async(&mut self, fh: NfsHandle, pos: u64) -> Result<(), String>;
    fn nfs_readdir(&mut self, dir: NfsDirHandle) -> Option<NfsDirent>;
    fn nfs_close(&mut self, fh: NfsHandle);
    fn nfs_closedir(&mut self, dir: NfsDirHandle);
    fn mount_getexports_async(&mut self, server: &str) -> Result<(), String>;

    /// Polls and services the RPC/NFS socket once, returning the next completed callback event.
    fn poll_service(&mut self, ctx: RpcContextKind) -> Result<Option<NfsEvent>, i32>;
}

/// Pending async operation result (`union res` in `access_sys_t`).
#[derive(Debug, Clone, Default)]
enum PendingResult {
    #[default]
    None,
    Exports(Option<Vec<String>>),
    Read {
        buf: Vec<u8>,
        finished: bool,
    },
    Seek {
        done: bool,
    },
}

/// Configuration options inherited from VLC variables.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NfsOpenConfig {
    pub auto_guid: bool,
    pub network_caching_ms: i64,
}

impl Default for NfsOpenConfig {
    fn default() -> Self {
        Self {
            auto_guid: NFS_OPTION_AUTO_GUID_DEFAULT,
            network_caching_ms: NFS_DEFAULT_NETWORK_CACHING_MS,
        }
    }
}

/// Port of `access_sys_t` and `stream_t` access operations from `modules/access/nfs.c`.
pub struct NfsAccess<T: NfsTransport> {
    transport: T,
    url_raw: String,
    encoded_url: VlcUrl,
    url_decoded: String,
    url_decoded_slash: Option<String>,
    nfs_url: Option<NfsUrl>,
    stat: NfsStat64,
    nfs_ctx_active: bool,
    mount_ctx_active: bool,
    nfsfh: Option<NfsHandle>,
    nfsdir: Option<NfsDirHandle>,
    eof: bool,
    error: bool,
    auto_guid: bool,
    network_caching_ms: i64,
    mode: AccessMode,
    res: PendingResult,
    last_error_dialog: Option<String>,
    logs: Vec<String>,
}

impl<T: NfsTransport> fmt::Debug for NfsAccess<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NfsAccess")
            .field("url_raw", &self.url_raw)
            .field("mode", &self.mode)
            .field("eof", &self.eof)
            .field("error", &self.error)
            .field("auto_guid", &self.auto_guid)
            .field("stat", &self.stat)
            .finish()
    }
}

impl<T: NfsTransport> NfsAccess<T> {
    /// Opens an NFS file, directory, or server export list (`Open` in `modules/access/nfs.c`).
    pub fn open(transport: T, url: &str, config: NfsOpenConfig) -> VlcResult<Self> {
        let mut auto_guid = config.auto_guid;
        let url_decoded = vlc_uri_decode(url)?;
        let encoded_url = VlcUrl::parse_fixup(url)?;

        if encoded_url
            .option
            .as_deref()
            .is_some_and(|opt| opt.contains("uid") || opt.contains("gid"))
        {
            auto_guid = false;
        }

        let mut access = Self {
            transport,
            url_raw: url.to_string(),
            encoded_url,
            url_decoded,
            url_decoded_slash: None,
            nfs_url: None,
            stat: NfsStat64::default(),
            nfs_ctx_active: false,
            mount_ctx_active: false,
            nfsfh: None,
            nfsdir: None,
            eof: false,
            error: false,
            auto_guid,
            network_caching_ms: config.network_caching_ms,
            mode: AccessMode::Unopened,
            res: PendingResult::None,
            last_error_dialog: None,
            logs: Vec::new(),
        };

        let result = access.open_inner();
        if let Err(err) = result {
            access.close();
            return Err(err);
        }
        Ok(access)
    }

    fn nfs_init(&mut self, decoded_url: &str) -> VlcResult<()> {
        self.transport.nfs_init_context()?;
        self.nfs_ctx_active = true;
        let parsed = NfsUrl::parse_incomplete(decoded_url)?;
        if parsed.server.is_empty() {
            return Err(VlcError::InvalidArg("missing NFS server".to_string()));
        }
        self.nfs_url = Some(parsed);
        Ok(())
    }

    fn open_inner(&mut self) -> VlcResult<()> {
        let decoded = self.url_decoded.clone();
        self.nfs_init(&decoded)?;

        let (server, path_opt, file_opt) = {
            let u = self
                .nfs_url
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing parsed nfs_url".to_string()))?;
            (u.server.clone(), u.path.clone(), u.file.clone())
        };

        if let (Some(path), Some(_file)) = (path_opt, file_opt) {
            self.logs.push(format!(
                "nfs_mount: server: '{server}', path: '{path}'"
            ));
            self.transport
                .nfs_mount_async(&server, &path)
                .map_err(VlcError::Io)?;

            self.vlc_nfs_mainloop(|sys| {
                sys.nfsfh.is_some()
                    || sys.nfsdir.is_some()
                    || sys.url_decoded_slash.is_some()
            })?;

            if let Some(slash_url) = self.url_decoded_slash.take() {
                // Retry mount by adding a '/' to the decoded path (see `nfs_mount_cb`).
                self.nfs_url = None;
                self.transport.nfs_destroy_context();
                self.nfs_ctx_active = false;

                self.nfs_init(&slash_url)?;
                let (retry_server, retry_path) = {
                    let u = self
                        .nfs_url
                        .as_ref()
                        .ok_or_else(|| VlcError::Generic("missing parsed nfs_url".to_string()))?;
                    match (&u.path, &u.file) {
                        (Some(p), Some(_)) => (u.server.clone(), p.clone()),
                        _ => {
                            return Err(VlcError::Generic(
                                "retry URL missing path/file".to_string(),
                            ));
                        }
                    }
                };

                self.transport
                    .nfs_mount_async(&retry_server, &retry_path)
                    .map_err(VlcError::Io)?;

                self.vlc_nfs_mainloop(|sys| sys.nfsfh.is_some() || sys.nfsdir.is_some())?;
            }

            if self.nfsfh.is_some() {
                self.mode = AccessMode::File;
            } else if self.nfsdir.is_some() {
                self.mode = AccessMode::Directory;
            } else {
                return Err(VlcError::Generic(
                    "neither file nor directory handle opened".to_string(),
                ));
            }
        } else {
            // URL targets just the NFS server: fetch export list.
            self.transport.nfs_destroy_context();
            self.nfs_ctx_active = false;

            self.transport.rpc_init_context()?;
            self.mount_ctx_active = true;
            self.res = PendingResult::Exports(None);

            self.transport
                .mount_getexports_async(&server)
                .map_err(VlcError::Io)?;

            self.vlc_mount_mainloop(|sys| matches!(sys.res, PendingResult::Exports(Some(_))))?;
            self.mode = AccessMode::MountExports;
        }

        Ok(())
    }

    pub fn mode(&self) -> AccessMode {
        self.mode
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }

    pub fn has_error(&self) -> bool {
        self.error
    }

    pub fn stat(&self) -> NfsStat64 {
        self.stat
    }

    pub fn last_error_dialog(&self) -> Option<&str> {
        self.last_error_dialog.as_deref()
    }

    pub fn logs(&self) -> &[String] {
        &self.logs
    }

    fn nfs_check_status(&mut self, status: i32, error_msg: Option<&str>, func: &str) -> bool {
        if status < 0 {
            let msg = error_msg.unwrap_or("unknown error");
            if status != -ERRNO_EINTR {
                self.logs
                    .push(format!("{func} failed: {status}, '{msg}'"));
                if !self.error {
                    self.last_error_dialog = Some(format!("NFS operation failed: {msg}"));
                }
            } else {
                self.logs.push(format!("{func} interrupted"));
            }
            self.error = true;
            true
        } else {
            false
        }
    }

    fn dispatch_event(&mut self, event: NfsEvent) {
        match event {
            NfsEvent::MountComplete { status, error } => {
                self.on_mount_cb(status, error.as_deref());
            }
            NfsEvent::Stat64Complete {
                status,
                stat,
                error,
            } => {
                self.on_stat64_cb(status, stat, error.as_deref());
            }
            NfsEvent::OpenDirComplete { status, dir, error } => {
                self.on_opendir_cb(status, dir, error.as_deref());
            }
            NfsEvent::OpenComplete { status, fh, error } => {
                self.on_open_cb(status, fh, error.as_deref());
            }
            NfsEvent::ReadComplete {
                status,
                data,
                error,
            } => {
                self.on_read_cb(status, data, error.as_deref());
            }
            NfsEvent::SeekComplete { status, error } => {
                self.on_seek_cb(status, error.as_deref());
            }
            NfsEvent::GetExportsComplete {
                status,
                exports,
                error,
            } => {
                self.on_mount_export_cb(status, exports, error.as_deref());
            }
        }
    }

    fn vlc_rpc_mainloop<F>(&mut self, ctx: RpcContextKind, until_cb: F) -> VlcResult<()>
    where
        F: Fn(&Self) -> bool,
    {
        while !self.error && !until_cb(self) {
            match self.transport.poll_service(ctx) {
                Ok(Some(ev)) => self.dispatch_event(ev),
                Ok(None) => {
                    self.logs.push("rpc_service yielded no event".to_string());
                    self.error = true;
                }
                Err(errno) => {
                    if errno == ERRNO_EINTR {
                        self.logs.push("vlc_poll_i11e interrupted".to_string());
                    } else {
                        self.logs.push(format!("vlc_poll_i11e/service failed: {errno}"));
                    }
                    self.error = true;
                }
            }
        }
        if self.error {
            Err(VlcError::Generic(
                self.last_error_dialog
                    .clone()
                    .unwrap_or_else(|| "NFS RPC mainloop failed".to_string()),
            ))
        } else {
            Ok(())
        }
    }

    fn vlc_nfs_mainloop<F>(&mut self, until_cb: F) -> VlcResult<()>
    where
        F: Fn(&Self) -> bool,
    {
        if !self.nfs_ctx_active {
            return Err(VlcError::InvalidArg("NFS context not initialized".to_string()));
        }
        self.vlc_rpc_mainloop(RpcContextKind::Nfs, until_cb)
    }

    fn vlc_mount_mainloop<F>(&mut self, until_cb: F) -> VlcResult<()>
    where
        F: Fn(&Self) -> bool,
    {
        if !self.mount_ctx_active {
            return Err(VlcError::InvalidArg(
                "mount RPC context not initialized".to_string(),
            ));
        }
        self.vlc_rpc_mainloop(RpcContextKind::Mount, until_cb)
    }

    fn on_mount_cb(&mut self, status: i32, error: Option<&str>) {
        if status == -ERRNO_EACCES && self.url_decoded_slash.is_none() {
            if let Ok(url) = VlcUrl::parse_fixup(&self.url_raw) {
                let can_retry = url
                    .path
                    .as_deref()
                    .is_some_and(|p| !p.is_empty() && !p.ends_with('/'));
                if can_retry {
                    self.url_decoded_slash = Some(nfs_get_url(&url, "/"));
                    self.logs.push(format!(
                        "trying to mount '{}' again by adding a '/'",
                        self.url_raw
                    ));
                    return;
                }
            }
            self.nfs_check_status(status, error, "nfs_mount_cb");
            return;
        }

        if self.nfs_check_status(status, error, "nfs_mount_cb") {
            return;
        }

        let file = match self.nfs_url.as_ref().and_then(|u| u.file.as_deref()) {
            Some(f) => f.to_string(),
            None => {
                self.error = true;
                return;
            }
        };

        if let Err(err) = self.transport.nfs_stat64_async(&file) {
            self.logs.push(format!("nfs_stat64_async failed: {err}"));
            self.error = true;
        }
    }

    fn on_stat64_cb(&mut self, status: i32, stat: Option<NfsStat64>, error: Option<&str>) {
        if self.nfs_check_status(status, error, "nfs_stat64_cb") {
            return;
        }
        let Some(st) = stat else {
            self.error = true;
            return;
        };
        self.stat = st;

        if self.auto_guid {
            self.transport.nfs_set_uid(st.nfs_uid);
            self.transport.nfs_set_gid(st.nfs_gid);
        }

        let file = match self.nfs_url.as_ref().and_then(|u| u.file.as_deref()) {
            Some(f) => f.to_string(),
            None => {
                self.error = true;
                return;
            }
        };

        if st.is_dir() {
            self.logs.push(format!("nfs_opendir: '{file}'"));
            if let Err(err) = self.transport.nfs_opendir_async(&file) {
                self.logs.push(format!("nfs_opendir_async failed: {err}"));
                self.error = true;
            }
        } else if st.is_reg() {
            self.logs.push(format!("nfs_open: '{file}'"));
            if let Err(err) = self.transport.nfs_open_async(&file) {
                self.logs.push(format!("nfs_open_async failed: {err}"));
                self.error = true;
            }
        } else {
            self.logs
                .push("nfs_stat64_cb: file type not handled".to_string());
            self.error = true;
        }
    }

    fn on_opendir_cb(&mut self, status: i32, dir: Option<NfsDirHandle>, error: Option<&str>) {
        if self.nfs_check_status(status, error, "nfs_opendir_cb") {
            return;
        }
        self.nfsdir = dir;
        if dir.is_none() {
            self.error = true;
        }
    }

    fn on_open_cb(&mut self, status: i32, fh: Option<NfsHandle>, error: Option<&str>) {
        if self.nfs_check_status(status, error, "nfs_open_cb") {
            return;
        }
        self.nfsfh = fh;
        if fh.is_none() {
            self.error = true;
        }
    }

    fn on_read_cb(&mut self, status: i32, data: Vec<u8>, error: Option<&str>) {
        if self.nfs_check_status(status, error, "nfs_read_cb") {
            return;
        }
        if status == 0 || data.is_empty() {
            self.eof = true;
        } else {
            self.res = PendingResult::Read {
                buf: data,
                finished: true,
            };
        }
    }

    fn on_seek_cb(&mut self, status: i32, error: Option<&str>) {
        if self.nfs_check_status(status, error, "nfs_seek_cb") {
            return;
        }
        self.res = PendingResult::Seek { done: true };
    }

    fn on_mount_export_cb(&mut self, status: i32, exports: Vec<String>, error: Option<&str>) {
        if self.nfs_check_status(status, error, "mount_export_cb") {
            return;
        }
        self.res = PendingResult::Exports(Some(exports));
    }

    /// Reads up to `buf.len()` bytes from an open NFS file (`FileRead`).
    pub fn file_read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.mode != AccessMode::File {
            return Err(VlcError::Unsupported("not opened in file mode".to_string()));
        }
        if self.eof || buf.is_empty() {
            return Ok(0);
        }
        let fh = self
            .nfsfh
            .ok_or_else(|| VlcError::Generic("missing NFS file handle".to_string()))?;

        self.res = PendingResult::Read {
            buf: Vec::new(),
            finished: false,
        };

        if let Err(err) = self.transport.nfs_read_async(fh, buf.len()) {
            self.logs.push(format!("nfs_read_async failed: {err}"));
            return Ok(0);
        }

        if self
            .vlc_nfs_mainloop(|sys| {
                sys.eof
                    || matches!(
                        sys.res,
                        PendingResult::Read { finished: true, .. }
                    )
            })
            .is_err()
        {
            return Ok(0);
        }

        if let PendingResult::Read { buf: data, .. } = std::mem::take(&mut self.res) {
            let n = data.len().min(buf.len());
            buf[..n].copy_from_slice(&data[..n]);
            Ok(n)
        } else {
            Ok(0)
        }
    }

    /// Seeks to `pos` in an open NFS file (`FileSeek`).
    pub fn file_seek(&mut self, pos: u64) -> VlcResult<()> {
        if self.mode != AccessMode::File {
            return Err(VlcError::Unsupported("not opened in file mode".to_string()));
        }
        let fh = self
            .nfsfh
            .ok_or_else(|| VlcError::Generic("missing NFS file handle".to_string()))?;

        self.res = PendingResult::Seek { done: false };
        if let Err(err) = self.transport.nfs_lseek_async(fh, pos) {
            self.logs.push(format!("nfs_seek_async failed: {err}"));
            return Err(VlcError::Generic("nfs_seek_async failed".to_string()));
        }

        self.vlc_nfs_mainloop(|sys| matches!(sys.res, PendingResult::Seek { done: true }))?;
        self.eof = false;
        Ok(())
    }

    /// Handles stream control queries (`FileControl`).
    pub fn file_control(&self, query: StreamControlQuery) -> VlcResult<StreamControlResponse> {
        if self.mode != AccessMode::File {
            return Err(VlcError::Unsupported(
                "file_control only valid in file mode".to_string(),
            ));
        }
        match query {
            StreamControlQuery::CanSeek => Ok(StreamControlResponse::Bool(true)),
            StreamControlQuery::CanFastSeek => Ok(StreamControlResponse::Bool(false)),
            StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace
            | StreamControlQuery::CanDownload => Ok(StreamControlResponse::Bool(true)),
            StreamControlQuery::GetSize => Ok(StreamControlResponse::Size(self.stat.nfs_size)),
            StreamControlQuery::GetPtsDelay => Ok(StreamControlResponse::PtsDelay(
                vlc_tick_from_ms(self.network_caching_ms),
            )),
            StreamControlQuery::SetPauseState(_) => Ok(StreamControlResponse::Ack),
            StreamControlQuery::Unsupported(_) => {
                Err(VlcError::Unsupported("unsupported stream control".to_string()))
            }
        }
    }

    /// Reads directory entries (`DirRead` in `modules/access/nfs.c`).
    pub fn dir_read(&mut self) -> VlcResult<Vec<InputItem>> {
        if self.mode != AccessMode::Directory {
            return Err(VlcError::Unsupported(
                "not opened in directory mode".to_string(),
            ));
        }
        let dir = self
            .nfsdir
            .ok_or_else(|| VlcError::Generic("missing NFS directory handle".to_string()))?;

        let mut items = Vec::new();
        while let Some(dirent) = self.transport.nfs_readdir(dir) {
            let encoded_name = vlc_uri_encode(&dirent.name);
            let uri = nfs_get_url(&self.encoded_url, &encoded_name);
            let item_type = match dirent.dirent_type {
                NfsDirentType::Reg => ItemType::File,
                NfsDirentType::Dir => ItemType::Directory,
                NfsDirentType::Other(_) => ItemType::Unknown,
            };
            let mut meta = VlcMeta::new();
            let (mtime, size) = if dirent.mtime_sec >= 0 {
                meta.set("mtime", dirent.mtime_sec.to_string());
                meta.set("size", dirent.size.to_string());
                (Some(dirent.mtime_sec), Some(dirent.size))
            } else {
                (None, None)
            };
            items.push(InputItem {
                uri,
                name: dirent.name,
                item_type,
                is_net: true,
                meta,
                mtime,
                size,
            });
        }

        Ok(items)
    }

    /// Reads exported NFS mount points (`MountRead` in `modules/access/nfs.c`).
    pub fn mount_read(&self) -> VlcResult<Vec<InputItem>> {
        if self.mode != AccessMode::MountExports {
            return Err(VlcError::Unsupported(
                "not opened in mount-exports mode".to_string(),
            ));
        }
        let exports = match &self.res {
            PendingResult::Exports(Some(list)) => list,
            _ => return Ok(Vec::new()),
        };

        let items = exports
            .iter()
            .map(|name| InputItem {
                uri: nfs_get_url(&self.encoded_url, name),
                name: name.clone(),
                item_type: ItemType::Directory,
                is_net: true,
                meta: VlcMeta::new(),
                mtime: None,
                size: None,
            })
            .collect();

        Ok(items)
    }

    /// Releases all open handles and contexts (`Close` in `modules/access/nfs.c`).
    pub fn close(&mut self) {
        if let Some(fh) = self.nfsfh.take() {
            self.transport.nfs_close(fh);
        }
        if let Some(dir) = self.nfsdir.take() {
            self.transport.nfs_closedir(dir);
        }
        if self.nfs_ctx_active {
            self.transport.nfs_destroy_context();
            self.nfs_ctx_active = false;
        }
        if self.mount_ctx_active {
            self.transport.rpc_destroy_context();
            self.mount_ctx_active = false;
        }
        self.nfs_url = None;
        self.mode = AccessMode::Unopened;
    }
}

impl<T: NfsTransport> Drop for NfsAccess<T> {
    fn drop(&mut self) {
        self.close();
    }
}

/// Deterministic in-memory mock transport for unit tests (also usable by integration tests).
#[derive(Debug, Default)]
pub struct MemoryNfsTransport {
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    pub mounted_paths: Vec<(String, String)>,
    pub events: VecDeque<NfsEvent>,
    pub dir_entries: VecDeque<NfsDirent>,
    pub closed_files: Vec<NfsHandle>,
    pub closed_dirs: Vec<NfsDirHandle>,
    pub context_destroyed: bool,
    pub rpc_destroyed: bool,
    pub eacces_first_mount: bool,
}

impl NfsTransport for MemoryNfsTransport {
    fn nfs_init_context(&mut self) -> VlcResult<()> {
        self.context_destroyed = false;
        Ok(())
    }

    fn nfs_destroy_context(&mut self) {
        self.context_destroyed = true;
    }

    fn rpc_init_context(&mut self) -> VlcResult<()> {
        self.rpc_destroyed = false;
        Ok(())
    }

    fn rpc_destroy_context(&mut self) {
        self.rpc_destroyed = true;
    }

    fn nfs_set_uid(&mut self, uid: u32) {
        self.uid = Some(uid);
    }

    fn nfs_set_gid(&mut self, gid: u32) {
        self.gid = Some(gid);
    }

    fn nfs_mount_async(&mut self, server: &str, path: &str) -> Result<(), String> {
        self.mounted_paths
            .push((server.to_string(), path.to_string()));
        if self.eacces_first_mount {
            self.eacces_first_mount = false;
            self.events.push_front(NfsEvent::MountComplete {
                status: -ERRNO_EACCES,
                error: Some("EACCES".to_string()),
            });
        } else {
            self.events.push_front(NfsEvent::MountComplete {
                status: 0,
                error: None,
            });
        }
        Ok(())
    }

    fn nfs_stat64_async(&mut self, _file: &str) -> Result<(), String> {
        Ok(())
    }

    fn nfs_opendir_async(&mut self, _file: &str) -> Result<(), String> {
        Ok(())
    }

    fn nfs_open_async(&mut self, _file: &str) -> Result<(), String> {
        Ok(())
    }

    fn nfs_read_async(&mut self, _fh: NfsHandle, _len: usize) -> Result<(), String> {
        Ok(())
    }

    fn nfs_lseek_async(&mut self, _fh: NfsHandle, _pos: u64) -> Result<(), String> {
        Ok(())
    }

    fn nfs_readdir(&mut self, _dir: NfsDirHandle) -> Option<NfsDirent> {
        self.dir_entries.pop_front()
    }

    fn nfs_close(&mut self, fh: NfsHandle) {
        self.closed_files.push(fh);
    }

    fn nfs_closedir(&mut self, dir: NfsDirHandle) {
        self.closed_dirs.push(dir);
    }

    fn mount_getexports_async(&mut self, _server: &str) -> Result<(), String> {
        Ok(())
    }

    fn poll_service(&mut self, _ctx: RpcContextKind) -> Result<Option<NfsEvent>, i32> {
        Ok(self.events.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_helpers_and_nfs_url_parsing() {
        let u = VlcUrl::parse_fixup("nfs://nas.local/media/shows?uid=1000").unwrap();
        assert_eq!(u.host, "nas.local");
        assert_eq!(u.path.as_deref(), Some("/media/shows"));
        assert_eq!(u.option.as_deref(), Some("uid=1000"));

        assert_eq!(
            nfs_get_url(&u, "ep%201.mkv"),
            "nfs://nas.local/media/shows/ep%201.mkv?uid=1000"
        );

        let server_only = NfsUrl::parse_incomplete("nfs://nas.local").unwrap();
        assert_eq!(server_only.server, "nas.local");
        assert_eq!(server_only.path, None);
        assert_eq!(server_only.file, None);

        let file_url = NfsUrl::parse_incomplete("nfs://nas.local/export/video.mp4").unwrap();
        assert_eq!(file_url.path.as_deref(), Some("/export"));
        assert_eq!(file_url.file.as_deref(), Some("/video.mp4"));

        assert_eq!(vlc_uri_decode("a%20b%2Fc").unwrap(), "a b/c");
        assert_eq!(vlc_uri_encode("a b/c"), "a%20b%2Fc");
    }

    #[test]
    fn open_file_read_seek_control_and_auto_guid() {
        let mut transport = MemoryNfsTransport::default();
        transport.events.push_back(NfsEvent::Stat64Complete {
            status: 0,
            stat: Some(NfsStat64 {
                nfs_mode: S_IFREG | 0o644,
                nfs_uid: 1001,
                nfs_gid: 1002,
                nfs_size: 4096,
                nfs_mtime_sec: 1_700_000_000,
            }),
            error: None,
        });
        transport.events.push_back(NfsEvent::OpenComplete {
            status: 0,
            fh: Some(NfsHandle(7)),
            error: None,
        });
        transport.events.push_back(NfsEvent::ReadComplete {
            status: 5,
            data: b"hello".to_vec(),
            error: None,
        });
        transport.events.push_back(NfsEvent::ReadComplete {
            status: 0,
            data: Vec::new(),
            error: None,
        });
        transport.events.push_back(NfsEvent::SeekComplete {
            status: 0,
            error: None,
        });

        let mut access = NfsAccess::open(
            transport,
            "nfs://nas.local/media/movie.mkv",
            NfsOpenConfig {
                auto_guid: true,
                network_caching_ms: 1500,
            },
        )
        .unwrap();

        assert_eq!(access.mode(), AccessMode::File);
        assert_eq!(access.transport.uid, Some(1001));
        assert_eq!(access.transport.gid, Some(1002));
        assert_eq!(
            access.file_control(StreamControlQuery::GetSize).unwrap(),
            StreamControlResponse::Size(4096)
        );
        assert_eq!(
            access.file_control(StreamControlQuery::GetPtsDelay).unwrap(),
            StreamControlResponse::PtsDelay(vlc_tick_from_ms(1500))
        );

        let mut buf = [0u8; 16];
        assert_eq!(access.file_read(&mut buf).unwrap(), 5);
        assert_eq!(&buf[..5], b"hello");
        assert_eq!(access.file_read(&mut buf).unwrap(), 0);
        assert!(access.is_eof());

        access.file_seek(0).unwrap();
        assert!(!access.is_eof());
        access.close();
    }

    #[test]
    fn open_directory_eacces_retry_with_slash_and_dir_read() {
        let mut transport = MemoryNfsTransport {
            eacces_first_mount: true,
            ..Default::default()
        };
        transport.events.push_back(NfsEvent::Stat64Complete {
            status: 0,
            stat: Some(NfsStat64 {
                nfs_mode: S_IFDIR | 0o755,
                nfs_uid: 500,
                nfs_gid: 500,
                nfs_size: 0,
                nfs_mtime_sec: 100,
            }),
            error: None,
        });
        transport.events.push_back(NfsEvent::OpenDirComplete {
            status: 0,
            dir: Some(NfsDirHandle(9)),
            error: None,
        });
        transport.dir_entries.push_back(NfsDirent {
            name: "my clip.mp4".to_string(),
            dirent_type: NfsDirentType::Reg,
            mtime_sec: 1234,
            size: 999,
        });

        // uid=0 in query disables auto_guid
        let mut access = NfsAccess::open(
            transport,
            "nfs://nas.local/mnt/data?uid=0",
            NfsOpenConfig::default(),
        )
        .unwrap();

        assert_eq!(access.mode(), AccessMode::Directory);
        assert_eq!(access.transport.uid, None);
        assert_eq!(access.transport.mounted_paths.len(), 2);
        assert_eq!(access.transport.mounted_paths[0].1, "/mnt");
        assert_eq!(access.transport.mounted_paths[1].1, "/mnt/data");

        let items = access.dir_read().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].uri,
            "nfs://nas.local/mnt/data/my%20clip.mp4?uid=0"
        );
        assert_eq!(items[0].item_type, ItemType::File);
        assert_eq!(items[0].mtime, Some(1234));
        assert_eq!(items[0].size, Some(999));
    }

    #[test]
    fn open_server_only_lists_mount_exports() {
        let mut transport = MemoryNfsTransport::default();
        transport.events.push_back(NfsEvent::GetExportsComplete {
            status: 0,
            exports: vec!["/srv/media".to_string(), "/srv/backups".to_string()],
            error: None,
        });

        let access =
            NfsAccess::open(transport, "nfs://nas.local", NfsOpenConfig::default()).unwrap();
        assert_eq!(access.mode(), AccessMode::MountExports);

        let items = access.mount_read().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].uri, "nfs://nas.local/srv/media");
        assert_eq!(items[0].item_type, ItemType::Directory);
        assert_eq!(items[1].uri, "nfs://nas.local/srv/backups");
    }
}
