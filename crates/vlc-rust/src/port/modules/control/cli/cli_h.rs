//! Pure-Rust port of `videolan/vlc` `modules/control/cli/cli.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/control/cli/cli.h` (66 LOC)
//! - Copyright (C) 2004-2009 the VideoLAN team
//! - Authors: Peter Surda, Jean-Paul Saman
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later VLC provenance)
//!
//! Defines the CLI remote-control client state, formatted output helpers,
//! command handler registration (`CliHandler` / `register_handlers`), and
//! player/playlist lifecycle hooks (`register_player`, `deregister_player`,
//! `register_playlist`).

use std::any::Any;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use crate::prelude::*;

/// Prefix emitted for CLI status change notifications (`#define STATUS_CHANGE "status change: "`).
pub const STATUS_CHANGE: &str = "status change: ";

/// Formats a status-change notification line using [`STATUS_CHANGE`].
pub fn format_status_change(status: &str) -> String {
    format!("{STATUS_CHANGE}{status}")
}

/// Type-erased thread-safe opaque context passed to [`CliCallback`] handlers (`void *opaque`).
pub type CliOpaque = Arc<dyn Any + Send + Sync>;

/// Callback signature for CLI commands (`cli_callback`).
///
/// Receives the active [`CliClient`], the tokenized command arguments (`argv[0]` is the command
/// name), and the optional opaque state registered alongside the handler.
pub type CliCallback = fn(&mut CliClient, &[&str], Option<&CliOpaque>) -> VlcResult<i32>;

/// Command name and callback descriptor (`struct cli_handler`).
#[derive(Clone)]
pub struct CliHandler {
    pub name: Cow<'static, str>,
    pub callback: CliCallback,
}

impl CliHandler {
    /// Creates a handler from a static command name literal.
    pub const fn from_static(name: &'static str, callback: CliCallback) -> Self {
        Self {
            name: Cow::Borrowed(name),
            callback,
        }
    }

    /// Creates a handler from any string-like command name.
    pub fn new(name: impl Into<Cow<'static, str>>, callback: CliCallback) -> Self {
        Self {
            name: name.into(),
            callback,
        }
    }
}

impl fmt::Debug for CliHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CliHandler")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Internal output buffer and optional downstream writer protected by `output_lock`.
struct CliOutputState {
    buffer: Vec<u8>,
    sink: Option<Box<dyn Write + Send>>,
}

impl CliOutputState {
    fn new(sink: Option<Box<dyn Write + Send>>) -> Self {
        Self {
            buffer: Vec::new(),
            sink,
        }
    }
}

/// Connected CLI client session (`struct cli_client`).
///
/// Mirrors VLC's per-client output lock, file descriptor metadata, zombie flag,
/// and owning interface/thread identifiers using safe Rust primitives.
pub struct CliClient {
    pub id: u64,
    pub intf_id: u64,
    pub fd: Option<i32>,
    pub zombie: AtomicBool,
    pub thread_id: Option<ThreadId>,
    output_lock: Mutex<CliOutputState>,
}

impl fmt::Debug for CliClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CliClient")
            .field("id", &self.id)
            .field("intf_id", &self.intf_id)
            .field("fd", &self.fd)
            .field("zombie", &self.is_zombie())
            .field("thread_id", &self.thread_id)
            .finish_non_exhaustive()
    }
}

impl CliClient {
    /// Creates a new active [`CliClient`] bound to an interface ID.
    pub fn new(id: u64, intf_id: u64) -> Self {
        Self {
            id,
            intf_id,
            fd: None,
            zombie: AtomicBool::new(false),
            thread_id: None,
            output_lock: Mutex::new(CliOutputState::new(None)),
        }
    }

    /// Creates a [`CliClient`] associated with a POSIX/socket descriptor.
    pub fn with_fd(id: u64, intf_id: u64, fd: i32) -> Self {
        Self {
            id,
            intf_id,
            fd: Some(fd),
            zombie: AtomicBool::new(false),
            thread_id: None,
            output_lock: Mutex::new(CliOutputState::new(None)),
        }
    }

    /// Creates a [`CliClient`] forwarding output to a custom `Write` sink.
    pub fn with_sink(
        id: u64,
        intf_id: u64,
        fd: Option<i32>,
        sink: Box<dyn Write + Send>,
    ) -> Self {
        Self {
            id,
            intf_id,
            fd,
            zombie: AtomicBool::new(false),
            thread_id: None,
            output_lock: Mutex::new(CliOutputState::new(Some(sink))),
        }
    }

    /// Returns `true` if the client stream has been marked dead/zombie.
    pub fn is_zombie(&self) -> bool {
        self.zombie.load(Ordering::Acquire)
    }

    /// Updates the client's zombie status.
    pub fn set_zombie(&self, zombie: bool) {
        self.zombie.store(zombie, Ordering::Release);
    }

    /// Writes raw bytes to the client under `output_lock`.
    ///
    /// If the client is already a zombie or writing to the underlying sink fails,
    /// the client is marked zombie and an [`VlcError::Io`] error is returned.
    pub fn write_bytes(&self, data: &[u8]) -> VlcResult<usize> {
        if self.is_zombie() {
            return Err(VlcError::Io("cli client is closed (zombie)".to_string()));
        }

        let mut guard = self
            .output_lock
            .lock()
            .map_err(|_| VlcError::Generic("cli output_lock poisoned".to_string()))?;

        if let Some(sink) = guard.sink.as_mut() {
            if let Err(err) = sink.write_all(data).and_then(|()| sink.flush()) {
                self.set_zombie(true);
                return Err(VlcError::Io(err.to_string()));
            }
        }
        guard.buffer.extend_from_slice(data);
        Ok(data.len())
    }

    /// Formats and writes text to this client (`cli_printf`).
    pub fn printf(&self, args: fmt::Arguments<'_>) -> VlcResult<usize> {
        let formatted = fmt::format(args);
        self.write_bytes(formatted.as_bytes())
    }

    /// Drains and returns all buffered bytes emitted to this client.
    pub fn take_output(&self) -> VlcResult<Vec<u8>> {
        let mut guard = self
            .output_lock
            .lock()
            .map_err(|_| VlcError::Generic("cli output_lock poisoned".to_string()))?;
        Ok(std::mem::take(&mut guard.buffer))
    }

    /// Returns a lossy UTF-8 snapshot of the buffered output without draining it.
    pub fn output_snapshot(&self) -> VlcResult<String> {
        let guard = self
            .output_lock
            .lock()
            .map_err(|_| VlcError::Generic("cli output_lock poisoned".to_string()))?;
        Ok(String::from_utf8_lossy(&guard.buffer).into_owned())
    }
}

/// Sends formatted output to a [`CliClient`] (`int cli_printf(struct cli_client *cl, const char *fmt, ...)`).
pub fn cli_printf(cl: &CliClient, args: fmt::Arguments<'_>) -> VlcResult<usize> {
    cl.printf(args)
}

/// Alias helper mirroring `#define msg_rc(...) cli_printf(cl, __VA_ARGS__)`.
pub fn msg_rc(cl: &CliClient, args: fmt::Arguments<'_>) -> VlcResult<usize> {
    cli_printf(cl, args)
}

/// Registered handler entry pairing a [`CliHandler`] with its opaque context.
#[derive(Clone)]
pub struct RegisteredCliHandler {
    pub handler: CliHandler,
    pub opaque: Option<CliOpaque>,
}

/// Opaque handle returned by [`register_player`] and consumed by [`deregister_player`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CliPlayerHandle {
    pub token: u64,
}

/// CLI interface state representing `intf_thread_t` for the remote-control module.
pub struct CliIntf {
    pub id: u64,
    handlers: HashMap<String, RegisteredCliHandler>,
    clients: Vec<Arc<CliClient>>,
    messages: Mutex<Vec<String>>,
    next_player_token: u64,
    active_player_token: Option<u64>,
    playlist_registered: bool,
}

impl fmt::Debug for CliIntf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CliIntf")
            .field("id", &self.id)
            .field("handler_count", &self.handlers.len())
            .field("client_count", &self.clients.len())
            .field("active_player_token", &self.active_player_token)
            .field("playlist_registered", &self.playlist_registered)
            .finish()
    }
}

impl CliIntf {
    /// Creates a new CLI interface context with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            handlers: HashMap::new(),
            clients: Vec::new(),
            messages: Mutex::new(Vec::new()),
            next_player_token: 1,
            active_player_token: None,
            playlist_registered: false,
        }
    }

    /// Registers a slice of [`CliHandler`] commands sharing an optional `opaque` context.
    pub fn register_handlers(&mut self, handlers: &[CliHandler], opaque: Option<CliOpaque>) {
        for handler in handlers {
            self.handlers.insert(
                handler.name.as_ref().to_string(),
                RegisteredCliHandler {
                    handler: handler.clone(),
                    opaque: opaque.clone(),
                },
            );
        }
    }

    /// Returns the number of registered command handlers.
    pub fn handler_count(&self) -> usize {
        self.handlers.len()
    }

    /// Returns `true` if a handler with `name` is registered.
    pub fn has_handler(&self, name: &str) -> bool {
        self.handlers.contains_key(name)
    }

    /// Dispatches a tokenized CLI command (`args[0]` = command name) to its registered handler.
    pub fn dispatch(&self, cl: &mut CliClient, args: &[&str]) -> VlcResult<i32> {
        let Some(&cmd) = args.first() else {
            return Err(VlcError::InvalidArg("empty cli command".to_string()));
        };
        let Some(entry) = self.handlers.get(cmd) else {
            return Err(VlcError::NotFound(format!("unknown cli command: {cmd}")));
        };
        (entry.handler.callback)(cl, args, entry.opaque.as_ref())
    }

    /// Attaches a client session to this interface.
    pub fn add_client(&mut self, client: Arc<CliClient>) {
        self.clients.push(client);
    }

    /// Removes all clients marked zombie and returns the number pruned.
    pub fn prune_zombies(&mut self) -> usize {
        let before = self.clients.len();
        self.clients.retain(|c| !c.is_zombie());
        before - self.clients.len()
    }

    /// Returns the currently tracked client handles.
    pub fn clients(&self) -> &[Arc<CliClient>] {
        &self.clients
    }

    /// Broadcasts a message string to the interface log and all active non-zombie clients.
    ///
    /// Returns the number of clients that successfully received the message.
    pub fn broadcast(&self, msg: &str) -> usize {
        if let Ok(mut log) = self.messages.lock() {
            log.push(msg.to_string());
        }
        let mut delivered = 0usize;
        for client in &self.clients {
            if !client.is_zombie() && client.write_bytes(msg.as_bytes()).is_ok() {
                delivered += 1;
            }
        }
        delivered
    }

    /// Returns a snapshot of messages recorded via [`msg_print`] / [`Self::broadcast`].
    pub fn recorded_messages(&self) -> Vec<String> {
        self.messages
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Returns `true` if a player hook is currently registered.
    pub fn is_player_registered(&self) -> bool {
        self.active_player_token.is_some()
    }

    /// Returns `true` if the playlist commands have been registered.
    pub fn is_playlist_registered(&self) -> bool {
        self.playlist_registered
    }
}

/// Prints a formatted message to the CLI interface (`void msg_print(intf_thread_t *p_intf, const char *psz_fmt, ...)`).
pub fn msg_print(intf: &CliIntf, args: fmt::Arguments<'_>) {
    let msg = fmt::format(args);
    let _ = intf.broadcast(&msg);
}

/// Registers CLI command handlers on an interface (`RegisterHandlers`).
pub fn register_handlers(
    intf: &mut CliIntf,
    handlers: &[CliHandler],
    opaque: Option<CliOpaque>,
) {
    intf.register_handlers(handlers, opaque);
}

/// Registers player CLI handlers and returns an opaque handle (`void *RegisterPlayer(intf_thread_t *intf)`).
pub fn register_player(intf: &mut CliIntf) -> VlcResult<CliPlayerHandle> {
    if intf.active_player_token.is_some() {
        return Err(VlcError::Generic(
            "player already registered on cli interface".to_string(),
        ));
    }
    let token = intf.next_player_token;
    intf.next_player_token = intf.next_player_token.saturating_add(1);
    intf.active_player_token = Some(token);
    Ok(CliPlayerHandle { token })
}

/// Deregisters a previously registered player handle (`void DeregisterPlayer(intf_thread_t *intf, void *)`).
pub fn deregister_player(intf: &mut CliIntf, handle: CliPlayerHandle) -> VlcResult<()> {
    match intf.active_player_token {
        Some(active) if active == handle.token => {
            intf.active_player_token = None;
            Ok(())
        }
        Some(_) => Err(VlcError::InvalidArg(
            "mismatched cli player handle".to_string(),
        )),
        None => Err(VlcError::NoObj),
    }
}

/// Registers playlist CLI handlers on an interface (`void RegisterPlaylist(intf_thread_t *intf)`).
pub fn register_playlist(intf: &mut CliIntf) -> VlcResult<()> {
    if intf.playlist_registered {
        return Err(VlcError::Generic(
            "playlist already registered on cli interface".to_string(),
        ));
    }
    intf.playlist_registered = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken pipe"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn cmd_ping(
        cl: &mut CliClient,
        args: &[&str],
        opaque: Option<&CliOpaque>,
    ) -> VlcResult<i32> {
        if let Some(ctx) = opaque.and_then(|o| o.downcast_ref::<Mutex<i32>>()) {
            let mut guard = ctx
                .lock()
                .map_err(|_| VlcError::Generic("mutex poisoned".to_string()))?;
            *guard += 1;
        }
        let target = args.get(1).copied().unwrap_or("world");
        msg_rc(cl, format_args!("pong {target}\n"))?;
        Ok(0)
    }

    #[test]
    fn test_status_change_constant_and_formatting() {
        assert_eq!(STATUS_CHANGE, "status change: ");
        assert_eq!(
            format_status_change("( new input: file:///a.mkv )"),
            "status change: ( new input: file:///a.mkv )"
        );
    }

    #[test]
    fn test_cli_printf_and_zombie_handling() {
        let cl = CliClient::with_fd(1, 42, 7);
        assert!(!cl.is_zombie());
        assert_eq!(cl.fd, Some(7));

        let n = cli_printf(&cl, format_args!("hello {}\n", 123)).unwrap();
        assert_eq!(n, 10);
        assert_eq!(cl.output_snapshot().unwrap(), "hello 123\n");
        assert_eq!(cl.take_output().unwrap(), b"hello 123\n");
        assert_eq!(cl.output_snapshot().unwrap(), "");

        cl.set_zombie(true);
        assert!(matches!(
            cli_printf(&cl, format_args!("ignored")),
            Err(VlcError::Io(_))
        ));

        let failing = CliClient::with_sink(2, 42, Some(8), Box::new(FailingWriter));
        assert!(matches!(
            cli_printf(&failing, format_args!("boom")),
            Err(VlcError::Io(_))
        ));
        assert!(failing.is_zombie());
    }

    #[test]
    fn test_register_handlers_and_dispatch() {
        let mut intf = CliIntf::new(10);
        let counter = Arc::new(Mutex::new(0i32));
        let handlers = [CliHandler::from_static("ping", cmd_ping)];

        register_handlers(&mut intf, &handlers, Some(counter.clone()));
        assert_eq!(intf.handler_count(), 1);
        assert!(intf.has_handler("ping"));

        let mut cl = CliClient::new(1, intf.id);
        let rc = intf.dispatch(&mut cl, &["ping", "vlc"]).unwrap();
        assert_eq!(rc, 0);
        assert_eq!(cl.output_snapshot().unwrap(), "pong vlc\n");
        assert_eq!(*counter.lock().unwrap(), 1);

        assert!(matches!(
            intf.dispatch(&mut cl, &[]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            intf.dispatch(&mut cl, &["missing"]),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn test_player_playlist_lifecycle_and_msg_print() {
        let mut intf = CliIntf::new(99);
        assert!(!intf.is_player_registered());
        assert!(!intf.is_playlist_registered());

        let handle = register_player(&mut intf).unwrap();
        assert!(intf.is_player_registered());
        assert!(register_player(&mut intf).is_err());

        let bad_handle = CliPlayerHandle {
            token: handle.token + 100,
        };
        assert!(matches!(
            deregister_player(&mut intf, bad_handle),
            Err(VlcError::InvalidArg(_))
        ));

        deregister_player(&mut intf, handle).unwrap();
        assert!(!intf.is_player_registered());
        assert!(matches!(
            deregister_player(&mut intf, handle),
            Err(VlcError::NoObj)
        ));

        register_playlist(&mut intf).unwrap();
        assert!(intf.is_playlist_registered());
        assert!(register_playlist(&mut intf).is_err());

        let c_live = Arc::new(CliClient::new(1, intf.id));
        let c_dead = Arc::new(CliClient::new(2, intf.id));
        c_dead.set_zombie(true);
        intf.add_client(c_live.clone());
        intf.add_client(c_dead.clone());

        msg_print(&intf, format_args!("{}state: playing\n", STATUS_CHANGE));
        assert_eq!(
            c_live.output_snapshot().unwrap(),
            "status change: state: playing\n"
        );
        assert_eq!(c_dead.output_snapshot().unwrap(), "");
        assert_eq!(
            intf.recorded_messages(),
            vec!["status change: state: playing\n".to_string()]
        );

        assert_eq!(intf.prune_zombies(), 1);
        assert_eq!(intf.clients().len(), 1);
    }
}
