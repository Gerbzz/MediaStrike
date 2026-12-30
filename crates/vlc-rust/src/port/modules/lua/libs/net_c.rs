//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/net.c`.
//!
//! Upstream provenance:
//! - Source: `modules/lua/libs/net.c` (~526 LOC)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Author: Antoine Cellerier `<dionoea at videolan tod org>`
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC provenance)
//!
//! Provides the VLC Lua descriptor table (`VlcLuaDtable`), interrupt state
//! (`VlcInterrupt`), TCP listener/client networking (`net_listen_tcp`,
//! `net_accept`, `net_connect_tcp`, `net_close`, `net_send`, `net_recv`,
//! `net_poll`), file descriptor I/O (`fd_read`, `fd_write`), filesystem
//! `stat`, and directory listing (`opendir`).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::prelude::{VlcError, VlcResult};

/// Number of reserved standard OS descriptors (`stdin = 0`, `stdout = 1`, `stderr = 2`).
pub const LUA_FD_RESERVED: usize = 3;

/// Maximum number of mapped descriptors in a `VlcLuaDtable` (`dt->fdc < 64`).
pub const LUA_FD_MAX_COUNT: usize = 64;

/// Poll flag: data other than high-priority data may be read without blocking.
pub const POLLIN: i16 = 0x0001;
/// Poll flag: high-priority data may be read without blocking.
pub const POLLPRI: i16 = 0x0002;
/// Poll flag: normal data may be written without blocking.
pub const POLLOUT: i16 = 0x0004;
/// Poll flag: an error has occurred (`revents` only).
pub const POLLERR: i16 = 0x0008;
/// Poll flag: device/peer disconnected (`revents` only).
pub const POLLHUP: i16 = 0x0010;
/// Poll flag: invalid request / fd not open (`revents` only).
pub const POLLNVAL: i16 = 0x0020;

/// Mask applied to caller-provided `events` in `vlclua_net_poll`.
pub const POLL_EVENT_MASK: i16 = POLLIN | POLLPRI | POLLOUT;

/// Poll constants exposed on the Lua `vlc.net` table (`ADD_CONSTANT` in `luaopen_net_intf`).
pub const NET_POLL_CONSTANTS: &[(&str, i16)] = &[
    ("POLLIN", POLLIN),
    ("POLLPRI", POLLPRI),
    ("POLLOUT", POLLOUT),
    ("POLLERR", POLLERR),
    ("POLLHUP", POLLHUP),
    ("POLLNVAL", POLLNVAL),
];

/// Methods registered on `"net_listen"` userdata metatable (`vlclua_net_listen_reg`).
pub const NET_LISTEN_METHODS: &[&str] = &["accept", "fds"];

/// Functions registered on the `vlc.net` Lua interface table (`vlclua_net_intf_reg`).
pub const NET_INTF_REG: &[&str] = &[
    "listen_tcp",
    "connect_tcp",
    "close",
    "send",
    "recv",
    "poll",
    "read",
    "write",
    "url_parse",
    "stat",
    "opendir",
];

/// Interrupt flag mirroring `vlc_interrupt_t` for Lua network operations.
#[derive(Debug, Default)]
pub struct VlcInterrupt {
    killed: AtomicBool,
}

impl VlcInterrupt {
    /// Creates a new un-killed interrupt context (`vlc_interrupt_create`).
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            killed: AtomicBool::new(false),
        })
    }

    /// Marks the interrupt as killed (`vlc_interrupt_kill`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    /// Clears the killed flag.
    pub fn reset(&self) {
        self.killed.store(false, Ordering::SeqCst);
    }

    /// Returns `true` if `kill` has been signaled (`vlc_killed`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

/// Lua file-descriptor mapping table (`vlclua_dtable_t`).
///
/// Maps OS / internal descriptors (`>= 3`) into compact Lua FD slots starting at `3`.
/// Slots `0..3` are reserved for `stdin`, `stdout`, and `stderr` and are never
/// mapped or closed through the table.
#[derive(Debug)]
pub struct VlcLuaDtable {
    pub interrupt: Arc<VlcInterrupt>,
    fdv: Vec<i32>,
}

impl Default for VlcLuaDtable {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLuaDtable {
    /// Initializes an empty descriptor table (`vlclua_fd_init`).
    pub fn new() -> Self {
        Self {
            interrupt: VlcInterrupt::new(),
            fdv: Vec::new(),
        }
    }

    /// Returns the active slot count (`dt->fdc`), always trimmed of trailing `-1`s.
    pub fn fdc(&self) -> usize {
        self.fdv.len()
    }

    /// Sets and returns the active interrupt handle (`vlclua_set_interrupt`).
    pub fn set_interrupt(&self) -> Arc<VlcInterrupt> {
        Arc::clone(&self.interrupt)
    }

    /// Triggers the table's interrupt (`vlclua_fd_interrupt`).
    pub fn interrupt(&self) {
        self.interrupt.kill();
    }

    /// Maps an OS file descriptor to a VLC Lua file descriptor (`vlclua_fd_map`).
    ///
    /// Returns `-1` if `fd < 3` (including negative values), if `fd` is already
    /// mapped, or if the table has reached `LUA_FD_MAX_COUNT` (64).
    pub fn fd_map(&mut self, fd: i32) -> i32 {
        if fd < LUA_FD_RESERVED as i32 {
            return -1;
        }
        if self.fdv.contains(&fd) {
            return -1;
        }

        for (i, slot) in self.fdv.iter_mut().enumerate() {
            if *slot == -1 {
                *slot = fd;
                return (LUA_FD_RESERVED + i) as i32;
            }
        }

        if self.fdv.len() >= LUA_FD_MAX_COUNT {
            return -1;
        }

        let luafd = (LUA_FD_RESERVED + self.fdv.len()) as i32;
        self.fdv.push(fd);
        luafd
    }

    /// Maps `fd`, invoking `close_fn(fd)` if mapping fails (`vlclua_fd_map_safe`).
    pub fn fd_map_safe<F>(&mut self, fd: i32, mut close_fn: F) -> i32
    where
        F: FnMut(i32),
    {
        let luafd = self.fd_map(fd);
        if luafd == -1 && fd >= 0 {
            close_fn(fd);
        }
        luafd
    }

    /// Gets the OS file descriptor mapped to a VLC Lua descriptor (`vlclua_fd_get`).
    pub fn fd_get(&self, idx: i32) -> i32 {
        if idx < 0 {
            return -1;
        }
        let u = idx as usize;
        if u < LUA_FD_RESERVED {
            return idx;
        }
        let slot = u - LUA_FD_RESERVED;
        self.fdv.get(slot).copied().unwrap_or(-1)
    }

    /// Gets the VLC Lua descriptor mapped from an OS file descriptor (`vlclua_fd_get_lua`).
    pub fn fd_get_lua(&self, fd: i32) -> i32 {
        if fd < 0 {
            return -1;
        }
        if (fd as usize) < LUA_FD_RESERVED {
            return fd;
        }
        for (i, &mapped) in self.fdv.iter().enumerate() {
            if mapped == fd {
                return (LUA_FD_RESERVED + i) as i32;
            }
        }
        -1
    }

    /// Unmaps a VLC Lua descriptor (`vlclua_fd_unmap`).
    ///
    /// Never unmaps reserved descriptors `< 3`. Trims trailing empty slots.
    pub fn fd_unmap(&mut self, idx: i32) {
        if idx < LUA_FD_RESERVED as i32 {
            return;
        }
        let slot = (idx as usize) - LUA_FD_RESERVED;
        if slot >= self.fdv.len() {
            return;
        }

        self.fdv[slot] = -1;
        while self.fdv.last() == Some(&-1) {
            self.fdv.pop();
        }
    }

    /// Unmaps `idx` and closes the underlying OS descriptor if valid (`vlclua_fd_unmap_safe`).
    pub fn fd_unmap_safe<F>(&mut self, idx: i32, mut close_fn: F)
    where
        F: FnMut(i32),
    {
        let fd = self.fd_get(idx);
        self.fd_unmap(idx);
        if idx >= LUA_FD_RESERVED as i32 && fd != -1 {
            close_fn(fd);
        }
    }

    /// Releases all leaked descriptors (`vlclua_fd_cleanup`).
    pub fn cleanup<F>(&mut self, mut close_fn: F)
    where
        F: FnMut(i32),
    {
        for &fd in &self.fdv {
            if fd != -1 {
                close_fn(fd);
            }
        }
        self.fdv.clear();
    }
}

/// Handle representing an active `net_listen` userdata object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetListenHandle {
    os_fds: Vec<i32>,
    closed: bool,
}

impl NetListenHandle {
    /// Returns the underlying OS descriptor IDs for this listener.
    pub fn os_fds(&self) -> &[i32] {
        &self.os_fds
    }

    /// Returns `true` if `net_listen_close` has already been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

/// Internal TCP listener state with a queue of non-blockingly pre-accepted connections
/// so `net_poll` can probe readiness accurately without dropping incoming connections.
#[derive(Debug)]
struct TcpListenerState {
    listener: TcpListener,
    pending: VecDeque<TcpStream>,
}

/// In-memory duplex/pipe descriptor for deterministic `fd_read`/`fd_write` and polling.
#[derive(Debug, Default)]
pub struct PipeBuffer {
    pub read_buf: VecDeque<u8>,
    pub write_buf: Vec<u8>,
    pub closed: bool,
}

/// Network or descriptor resource owned by [`LuaNetContext`].
#[derive(Debug)]
enum NetResource {
    TcpStream(TcpStream),
    TcpListener(TcpListenerState),
    Pipe(PipeBuffer),
}

/// File metadata returned by [`stat`] (`vlclua_stat`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LuaFileStat {
    pub file_type: String,
    pub mode: u64,
    pub uid: u64,
    pub gid: u64,
    pub size: u64,
    pub access_time: i64,
    pub modification_time: i64,
    pub creation_time: i64,
}

/// Pure-Rust execution context for `modules/lua/libs/net.c`.
#[derive(Debug)]
pub struct LuaNetContext {
    pub dtable: VlcLuaDtable,
    resources: HashMap<i32, NetResource>,
    next_os_fd: i32,
}

impl Default for LuaNetContext {
    fn default() -> Self {
        Self::new()
    }
}

impl LuaNetContext {
    /// Initializes a new Lua network context (`vlclua_fd_init`).
    pub fn new() -> Self {
        Self {
            dtable: VlcLuaDtable::new(),
            resources: HashMap::new(),
            next_os_fd: LUA_FD_RESERVED as i32,
        }
    }

    fn alloc_os_fd(&mut self) -> i32 {
        loop {
            let candidate = self.next_os_fd;
            self.next_os_fd = if self.next_os_fd == i32::MAX {
                LUA_FD_RESERVED as i32
            } else {
                self.next_os_fd + 1
            };
            if candidate >= LUA_FD_RESERVED as i32 && !self.resources.contains_key(&candidate) {
                return candidate;
            }
        }
    }

    /// Creates an in-memory pipe descriptor and maps it into `dtable`.
    ///
    /// Useful for `fd_read` / `fd_write` and deterministic unit tests.
    pub fn open_pipe(&mut self, initial_read: &[u8]) -> VlcResult<i32> {
        let os_fd = self.alloc_os_fd();
        let luafd = self.dtable.fd_map(os_fd);
        if luafd == -1 {
            return Err(VlcError::Generic("Descriptor table full".into()));
        }
        let pipe = PipeBuffer {
            read_buf: initial_read.iter().copied().collect(),
            write_buf: Vec::new(),
            closed: false,
        };
        self.resources.insert(os_fd, NetResource::Pipe(pipe));
        Ok(luafd)
    }

    /// Reads the bytes written to an in-memory pipe descriptor.
    pub fn pipe_written(&self, lua_fd: i32) -> Option<&[u8]> {
        let os_fd = self.dtable.fd_get(lua_fd);
        match self.resources.get(&os_fd) {
            Some(NetResource::Pipe(p)) => Some(p.write_buf.as_slice()),
            _ => None,
        }
    }

    /// Pushes additional incoming bytes onto an in-memory pipe descriptor.
    pub fn pipe_push_input(&mut self, lua_fd: i32, data: &[u8]) -> bool {
        let os_fd = self.dtable.fd_get(lua_fd);
        match self.resources.get_mut(&os_fd) {
            Some(NetResource::Pipe(p)) => {
                p.read_buf.extend(data);
                true
            }
            _ => false,
        }
    }

    /// Binds TCP listener socket(s) (`vlclua_net_listen_tcp`).
    pub fn net_listen_tcp(&mut self, host: &str, port: u16) -> VlcResult<NetListenHandle> {
        let addrs: Vec<_> = (host, port)
            .to_socket_addrs()
            .map_err(|_| VlcError::Io(format!("Cannot listen on {host}:{port}")))?
            .collect();

        if addrs.is_empty() {
            return Err(VlcError::Io(format!("Cannot listen on {host}:{port}")));
        }

        let mut listeners = Vec::new();
        for addr in addrs {
            if let Ok(listener) = TcpListener::bind(addr) {
                listeners.push(listener);
            }
        }
        if listeners.is_empty() {
            return Err(VlcError::Io(format!("Cannot listen on {host}:{port}")));
        }

        let mut mapped_os_fds = Vec::with_capacity(listeners.len());
        for listener in listeners {
            let os_fd = self.alloc_os_fd();
            if self.dtable.fd_map(os_fd) == -1 {
                for rollback_os_fd in mapped_os_fds.drain(..) {
                    let lua_fd = self.dtable.fd_get_lua(rollback_os_fd);
                    self.dtable.fd_unmap(lua_fd);
                    self.resources.remove(&rollback_os_fd);
                }
                return Err(VlcError::Io(format!("Cannot listen on {host}:{port}")));
            }
            self.resources.insert(
                os_fd,
                NetResource::TcpListener(TcpListenerState {
                    listener,
                    pending: VecDeque::new(),
                }),
            );
            mapped_os_fds.push(os_fd);
        }

        Ok(NetListenHandle {
            os_fds: mapped_os_fds,
            closed: false,
        })
    }

    /// Closes a listener handle and unmaps its descriptors (`vlclua_net_listen_close`).
    pub fn net_listen_close(&mut self, handle: &mut NetListenHandle) {
        if handle.closed {
            return;
        }
        for &os_fd in &handle.os_fds {
            let lua_fd = self.dtable.fd_get_lua(os_fd);
            self.dtable.fd_unmap(lua_fd);
            self.resources.remove(&os_fd);
        }
        handle.os_fds.clear();
        handle.closed = true;
    }

    /// Returns the Lua file descriptors associated with a listener (`vlclua_net_fds`).
    pub fn net_fds(&self, handle: &NetListenHandle) -> Vec<i32> {
        handle
            .os_fds
            .iter()
            .map(|&os_fd| self.dtable.fd_get_lua(os_fd))
            .collect()
    }

    /// Returns the bound local socket address for the first socket in `handle`.
    pub fn net_listen_local_addr(&self, handle: &NetListenHandle) -> Option<std::net::SocketAddr> {
        let &os_fd = handle.os_fds.first()?;
        match self.resources.get(&os_fd) {
            Some(NetResource::TcpListener(state)) => state.listener.local_addr().ok(),
            _ => None,
        }
    }

    /// Accepts a pending client connection from `handle` (`vlclua_net_accept`).
    ///
    /// Returns the mapped Lua FD, or `-1` if no connection / interrupted / table full.
    pub fn net_accept(&mut self, handle: &NetListenHandle) -> VlcResult<i32> {
        if handle.closed || handle.os_fds.is_empty() {
            return Ok(-1);
        }
        if self.dtable.interrupt.is_killed() {
            return Err(VlcError::Generic("Interrupted.".into()));
        }

        // First drain any connection pre-accepted during `net_poll`.
        for &os_fd in &handle.os_fds {
            if let Some(NetResource::TcpListener(state)) = self.resources.get_mut(&os_fd) {
                if let Some(stream) = state.pending.pop_front() {
                    let client_os_fd = self.alloc_os_fd();
                    let luafd = self.dtable.fd_map(client_os_fd);
                    if luafd != -1 {
                        self.resources
                            .insert(client_os_fd, NetResource::TcpStream(stream));
                    }
                    return Ok(luafd);
                }
            }
        }

        // Poll across all bound listener sockets without losing dual-stack fairness.
        loop {
            if self.dtable.interrupt.is_killed() {
                return Err(VlcError::Generic("Interrupted.".into()));
            }
            for &os_fd in &handle.os_fds {
                if let Some(NetResource::TcpListener(state)) = self.resources.get_mut(&os_fd) {
                    let _ = state.listener.set_nonblocking(true);
                    let res = state.listener.accept();
                    let _ = state.listener.set_nonblocking(false);
                    match res {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let client_os_fd = self.alloc_os_fd();
                            let luafd = self.dtable.fd_map(client_os_fd);
                            if luafd != -1 {
                                self.resources
                                    .insert(client_os_fd, NetResource::TcpStream(stream));
                            }
                            return Ok(luafd);
                        }
                        Err(ref e) if e.kind() == ErrorKind::WouldBlock => continue,
                        Err(_) => return Ok(-1),
                    }
                }
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Connects to a remote TCP endpoint (`vlclua_net_connect_tcp`).
    ///
    /// Returns the mapped Lua FD, or `-1` if connection or mapping fails.
    pub fn net_connect_tcp(&mut self, host: &str, port: u16) -> i32 {
        let Ok(stream) = TcpStream::connect((host, port)) else {
            return -1;
        };
        let os_fd = self.alloc_os_fd();
        let luafd = self.dtable.fd_map(os_fd);
        if luafd == -1 {
            drop(stream);
            return -1;
        }
        self.resources.insert(os_fd, NetResource::TcpStream(stream));
        luafd
    }

    /// Closes and unmaps a Lua file descriptor (`vlclua_net_close`).
    pub fn net_close(&mut self, lua_fd: i32) {
        let resources = &mut self.resources;
        self.dtable.fd_unmap_safe(lua_fd, |os_fd| {
            resources.remove(&os_fd);
        });
    }

    /// Sends bytes on a mapped socket (`vlclua_net_send`).
    ///
    /// If `len` is `Some(n)`, sends up to `min(n, data.len())` bytes; otherwise sends `data`.
    pub fn net_send(&mut self, lua_fd: i32, data: &[u8], len: Option<usize>) -> isize {
        let os_fd = self.dtable.fd_get(lua_fd);
        if lua_fd < LUA_FD_RESERVED as i32 || os_fd == -1 {
            return -1;
        }
        let n = len.map_or(data.len(), |l| l.min(data.len()));
        let slice = &data[..n];

        match self.resources.get_mut(&os_fd) {
            Some(NetResource::TcpStream(stream)) => match stream.write(slice) {
                Ok(written) => written as isize,
                Err(_) => -1,
            },
            Some(NetResource::Pipe(pipe)) => {
                if pipe.closed {
                    return -1;
                }
                pipe.write_buf.extend_from_slice(slice);
                slice.len() as isize
            }
            _ => -1,
        }
    }

    /// Receives up to `max_len.unwrap_or(1)` bytes from a mapped socket (`vlclua_net_recv`).
    ///
    /// Returns `None` on EOF, error, or invalid descriptor (matching Lua `nil`).
    pub fn net_recv(&mut self, lua_fd: i32, max_len: Option<usize>) -> Option<Vec<u8>> {
        let os_fd = self.dtable.fd_get(lua_fd);
        if lua_fd < LUA_FD_RESERVED as i32 || os_fd == -1 {
            return None;
        }
        let cap = max_len.unwrap_or(1);
        if cap == 0 {
            return None;
        }

        match self.resources.get_mut(&os_fd) {
            Some(NetResource::TcpStream(stream)) => {
                let mut buf = vec![0u8; cap];
                match stream.read(&mut buf) {
                    Ok(n) if n > 0 => {
                        buf.truncate(n);
                        Some(buf)
                    }
                    _ => None,
                }
            }
            Some(NetResource::Pipe(pipe)) => {
                let avail = pipe.read_buf.len().min(cap);
                if avail == 0 {
                    return None;
                }
                let out: Vec<u8> = pipe.read_buf.drain(..avail).collect();
                Some(out)
            }
            _ => None,
        }
    }

    /// Non-blocking single-pass readiness probe for `net_poll`.
    fn probe_fd_revents(&mut self, lua_fd: i32, requested: i16) -> i16 {
        let events = requested & POLL_EVENT_MASK;
        if lua_fd < 0 {
            return POLLNVAL;
        }
        if (lua_fd as usize) < LUA_FD_RESERVED {
            // Standard FDs 0/1/2: report writable for stdout/stderr if requested.
            return if lua_fd > 0 { events & POLLOUT } else { 0 };
        }

        let os_fd = self.dtable.fd_get(lua_fd);
        if os_fd == -1 {
            return POLLNVAL;
        }

        match self.resources.get_mut(&os_fd) {
            None => POLLNVAL,
            Some(NetResource::Pipe(pipe)) => {
                let mut revents = 0i16;
                if (events & POLLIN) != 0 && (!pipe.read_buf.is_empty() || pipe.closed) {
                    revents |= POLLIN;
                }
                if (events & POLLOUT) != 0 && !pipe.closed {
                    revents |= POLLOUT;
                }
                if pipe.closed {
                    revents |= POLLHUP;
                }
                revents
            }
            Some(NetResource::TcpListener(state)) => {
                if (events & POLLIN) == 0 {
                    return 0;
                }
                if !state.pending.is_empty() {
                    return POLLIN;
                }
                let _ = state.listener.set_nonblocking(true);
                let res = state.listener.accept();
                let _ = state.listener.set_nonblocking(false);
                match res {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        state.pending.push_back(stream);
                        POLLIN
                    }
                    Err(ref e) if e.kind() == ErrorKind::WouldBlock => 0,
                    Err(_) => POLLERR,
                }
            }
            Some(NetResource::TcpStream(stream)) => {
                let mut revents = 0i16;
                if let Ok(Some(_)) = stream.take_error() {
                    return POLLERR;
                }
                if (events & (POLLIN | POLLPRI)) != 0 {
                    let _ = stream.set_nonblocking(true);
                    let mut peek_buf = [0u8; 1];
                    let peek_res = stream.peek(&mut peek_buf);
                    let _ = stream.set_nonblocking(false);
                    match peek_res {
                        Ok(0) => revents |= POLLIN | POLLHUP,
                        Ok(_) => revents |= POLLIN,
                        Err(ref e) if e.kind() == ErrorKind::WouldBlock => {}
                        Err(_) => revents |= POLLERR,
                    }
                }
                if (events & POLLOUT) != 0 {
                    revents |= POLLOUT;
                }
                revents
            }
        }
    }

    /// Polls `{ lua_fd => events }` until at least one FD is ready or interrupted (`vlclua_net_poll`).
    ///
    /// Mutates the map values from requested `events` into `revents` and returns
    /// the number of FDs with non-zero `revents`.
    pub fn net_poll(&mut self, table: &mut BTreeMap<i32, i16>) -> VlcResult<i32> {
        self.net_poll_with_timeout(table, None)
    }

    /// Polls `{ lua_fd => events }` with an optional timeout.
    ///
    /// Matches `vlclua_net_poll` semantics: masks requested events by `POLL_EVENT_MASK`,
    /// checks `VlcInterrupt::is_killed()`, updates every entry in `table` to its
    /// `revents`, and returns `Err(VlcError::Generic("Interrupted."))` if interrupted.
    pub fn net_poll_with_timeout(
        &mut self,
        table: &mut BTreeMap<i32, i16>,
        timeout: Option<Duration>,
    ) -> VlcResult<i32> {
        let requests: Vec<(i32, i16)> = table
            .iter()
            .map(|(&fd, &ev)| (fd, ev & POLL_EVENT_MASK))
            .collect();

        if requests.is_empty() {
            return if self.dtable.interrupt.is_killed() {
                for v in table.values_mut() {
                    *v = 0;
                }
                Err(VlcError::Generic("Interrupted.".into()))
            } else {
                Ok(0)
            };
        }

        let interrupt = self.dtable.set_interrupt();
        let start = Instant::now();

        loop {
            if interrupt.is_killed() {
                for v in table.values_mut() {
                    *v = 0;
                }
                return Err(VlcError::Generic("Interrupted.".into()));
            }

            let mut ready = 0i32;
            let mut results = Vec::with_capacity(requests.len());
            for &(fd, ev) in &requests {
                let rev = self.probe_fd_revents(fd, ev);
                if rev != 0 {
                    ready += 1;
                }
                results.push((fd, rev));
            }

            if ready > 0 || timeout.is_some_and(|t| start.elapsed() >= t) {
                for (fd, rev) in results {
                    table.insert(fd, rev);
                }
                return Ok(ready);
            }

            thread::sleep(Duration::from_millis(1));
        }
    }

    /// Writes bytes to a mapped descriptor (`vlclua_fd_write`).
    pub fn fd_write(&mut self, lua_fd: i32, data: &[u8], len: Option<usize>) -> isize {
        self.net_send(lua_fd, data, len)
    }

    /// Reads bytes from a mapped descriptor (`vlclua_fd_read`).
    pub fn fd_read(&mut self, lua_fd: i32, max_len: Option<usize>) -> Option<Vec<u8>> {
        self.net_recv(lua_fd, max_len)
    }

    /// Cleans up all remaining descriptors (`vlclua_fd_cleanup`).
    pub fn cleanup(&mut self) {
        let resources = &mut self.resources;
        self.dtable.cleanup(|os_fd| {
            resources.remove(&os_fd);
        });
        self.resources.clear();
    }
}

impl Drop for LuaNetContext {
    fn drop(&mut self) {
        self.cleanup();
    }
}

#[cfg(not(unix))]
fn system_time_to_unix_secs(time: std::io::Result<std::time::SystemTime>) -> i64 {
    match time {
        Ok(st) => match st.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        },
        Err(_) => 0,
    }
}

/// Queries filesystem metadata for `path` (`vlclua_stat`).
///
/// Returns `None` when the path cannot be stat'd (matching `return 0` in C).
pub fn stat(path: impl AsRef<Path>) -> Option<LuaFileStat> {
    let meta = fs::symlink_metadata(path.as_ref()).ok()?;
    let ft = meta.file_type();

    let file_type = if ft.is_file() {
        "file"
    } else if ft.is_dir() {
        "dir"
    } else if ft.is_symlink() {
        "symbolic link"
    } else {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            if ft.is_char_device() {
                "character device"
            } else if ft.is_block_device() {
                "block device"
            } else if ft.is_fifo() {
                "fifo"
            } else if ft.is_socket() {
                "socket"
            } else {
                "unknown"
            }
        }
        #[cfg(not(unix))]
        {
            "unknown"
        }
    };

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(LuaFileStat {
            file_type: file_type.to_string(),
            mode: meta.mode() as u64,
            uid: meta.uid() as u64,
            gid: meta.gid() as u64,
            size: meta.len(),
            access_time: meta.atime(),
            modification_time: meta.mtime(),
            creation_time: meta.ctime(),
        })
    }

    #[cfg(not(unix))]
    {
        let type_bits = if ft.is_file() {
            0o100_000
        } else if ft.is_dir() {
            0o040_000
        } else if ft.is_symlink() {
            0o120_000
        } else {
            0
        };
        let perm_bits = if meta.permissions().readonly() {
            0o444
        } else {
            0o666
        };
        Some(LuaFileStat {
            file_type: file_type.to_string(),
            mode: type_bits | perm_bits,
            uid: 0,
            gid: 0,
            size: meta.len(),
            access_time: system_time_to_unix_secs(meta.accessed()),
            modification_time: system_time_to_unix_secs(meta.modified()),
            creation_time: system_time_to_unix_secs(meta.created()),
        })
    }
}

/// Lists directory entry filenames (`vlclua_opendir`).
pub fn opendir(path: impl AsRef<Path>) -> VlcResult<Vec<String>> {
    let p = path.as_ref();
    let entries = fs::read_dir(p)
        .map_err(|_| VlcError::Io(format!("cannot open directory `{}'.", p.display())))?;

    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| VlcError::Io(e.to_string()))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dtable_mapping_reuse_limit_and_trim() {
        let mut dt = VlcLuaDtable::new();

        // Reserved descriptors 0..3 cannot be mapped and pass through in fd_get/fd_get_lua.
        assert_eq!(dt.fd_map(-1), -1);
        assert_eq!(dt.fd_map(0), -1);
        assert_eq!(dt.fd_map(1), -1);
        assert_eq!(dt.fd_map(2), -1);
        assert_eq!(dt.fd_get(1), 1);
        assert_eq!(dt.fd_get_lua(2), 2);

        // Map 10 and 11 -> Lua FDs 3 and 4; duplicate mapping fails.
        assert_eq!(dt.fd_map(10), 3);
        assert_eq!(dt.fd_map(10), -1);
        assert_eq!(dt.fd_map(11), 4);
        assert_eq!(dt.fdc(), 2);
        assert_eq!(dt.fd_get(3), 10);
        assert_eq!(dt.fd_get_lua(11), 4);

        // Unmapping middle slot reuses slot 3 on next map.
        dt.fd_unmap(3);
        assert_eq!(dt.fd_get(3), -1);
        assert_eq!(dt.fdc(), 2);
        assert_eq!(dt.fd_map(12), 3);

        // Unmapping trailing slots trims fdc back to 0.
        dt.fd_unmap(4);
        assert_eq!(dt.fdc(), 1);
        dt.fd_unmap(3);
        assert_eq!(dt.fdc(), 0);

        // Fill to LUA_FD_MAX_COUNT (64); 65th fails and triggers safe close callback.
        for i in 0..LUA_FD_MAX_COUNT as i32 {
            assert_eq!(dt.fd_map(100 + i), (LUA_FD_RESERVED as i32) + i);
        }
        let mut closed = None;
        let overflow = dt.fd_map_safe(999, |fd| closed = Some(fd));
        assert_eq!(overflow, -1);
        assert_eq!(closed, Some(999));

        // Reserved stdin/stdout/stderr are never closed by fd_unmap_safe.
        let mut closed_reserved = false;
        dt.fd_unmap_safe(1, |_| closed_reserved = true);
        assert!(!closed_reserved);
    }

    #[test]
    fn tcp_loopback_listen_poll_accept_send_recv() {
        let mut ctx = LuaNetContext::new();
        let mut listener = ctx.net_listen_tcp("127.0.0.1", 0).expect("bind loopback");
        let fds = ctx.net_fds(&listener);
        assert_eq!(fds.len(), 1);
        let listen_lua_fd = fds[0];
        assert!(listen_lua_fd >= 3);

        let port = ctx.net_listen_local_addr(&listener).expect("local_addr").port();
        let client_fd = ctx.net_connect_tcp("127.0.0.1", port);
        assert!(client_fd >= 3);

        // Poll listener for POLLIN (with masked extra bits ignored).
        let mut poll_table = BTreeMap::new();
        poll_table.insert(listen_lua_fd, POLLIN | POLLERR | POLLHUP);
        let ready = ctx
            .net_poll_with_timeout(&mut poll_table, Some(Duration::from_millis(500)))
            .expect("poll succeeded");
        assert_eq!(ready, 1);
        assert_eq!(poll_table.get(&listen_lua_fd), Some(&POLLIN));

        let server_fd = ctx.net_accept(&listener).expect("accept succeeded");
        assert!(server_fd >= 3);

        let sent = ctx.net_send(client_fd, b"hello-vlc", Some(5));
        assert_eq!(sent, 5);
        let recvd = ctx.net_recv(server_fd, Some(16)).expect("recv bytes");
        assert_eq!(recvd, b"hello");

        ctx.net_close(client_fd);
        ctx.net_close(server_fd);
        ctx.net_listen_close(&mut listener);
        assert!(listener.is_closed());
        assert_eq!(ctx.dtable.fdc(), 0);
    }

    #[test]
    fn pipe_io_and_interrupt_abort_poll() {
        let mut ctx = LuaNetContext::new();
        let pipe_fd = ctx.open_pipe(b"abc").expect("open pipe");

        assert_eq!(ctx.fd_read(pipe_fd, None), Some(b"a".to_vec()));
        assert_eq!(ctx.fd_read(pipe_fd, Some(10)), Some(b"bc".to_vec()));
        assert_eq!(ctx.fd_read(pipe_fd, Some(4)), None);

        assert_eq!(ctx.fd_write(pipe_fd, b"xyz123", Some(3)), 3);
        assert_eq!(ctx.pipe_written(pipe_fd), Some(b"xyz".as_slice()));

        ctx.dtable.interrupt();
        let mut poll_table = BTreeMap::new();
        poll_table.insert(pipe_fd, POLLIN);
        let err = ctx.net_poll(&mut poll_table).unwrap_err();
        assert_eq!(err, VlcError::Generic("Interrupted.".into()));
        assert_eq!(poll_table.get(&pipe_fd), Some(&0));
    }

    #[test]
    fn stat_and_opendir_roundtrip() {
        let base = std::env::temp_dir().join(format!(
            "vlc_rust_net_c_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("create temp dir");
        let file_path = base.join("sample.txt");
        fs::write(&file_path, b"1234567").expect("write temp file");

        let dir_stat = stat(&base).expect("stat dir");
        assert_eq!(dir_stat.file_type, "dir");

        let file_stat = stat(&file_path).expect("stat file");
        assert_eq!(file_stat.file_type, "file");
        assert_eq!(file_stat.size, 7);

        assert!(stat(base.join("nonexistent_entry")).is_none());

        let entries = opendir(&base).expect("opendir");
        assert_eq!(entries, vec!["sample.txt".to_string()]);
        assert!(opendir(base.join("missing_dir")).is_err());

        let _ = fs::remove_dir_all(&base);
    }
}
