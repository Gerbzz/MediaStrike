//! Pure-Rust port of `videolan/vlc` `modules/control/cli/cli.c` (Remote control stdin/stdout/socket CLI module).
//!
//! Upstream provenance:
//! - File: `modules/control/cli/cli.c` (and accompanying declarations in `modules/control/cli/cli.h`)
//! - Copyright (C) 2004-2009 the VideoLAN team
//! - Authors: Peter Surda, Jean-Paul Saman
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! This module implements the core command registry, command-line parsing
//! (both shell-word splitting and simple first-space splitting), built-in
//! control commands (`help`, `logout`, `quit`, `intf`, `key`/`hotkey`),
//! multi-client output broadcasting, Win32-style UTF-8 console line editing,
//! `rc-host` / `rc-unix` configuration parsing, and module lifecycle state.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum length of a single CLI command line in bytes (`MAX_LINE_LENGTH`).
pub const MAX_LINE_LENGTH: usize = 1024;

/// Standard `sockaddr_un::sun_path` capacity used to validate `rc-unix` paths.
pub const UNIX_SUN_PATH_MAX: usize = 108;

/// Prefix used for asynchronous status notifications (`STATUS_CHANGE` in `cli.h`).
pub const STATUS_CHANGE: &str = "status change: ";

/// Default interface idle sleep interval (`INTF_IDLE_SLEEP`, 50 ms).
pub const INTF_IDLE_SLEEP: VlcTick = vlc_tick_from_ms(50);

/// VLC module descriptor metadata matching `vlc_module_begin()` in `cli.c`.
pub const MODULE_SHORTNAME: &str = "RC";
pub const MODULE_DESCRIPTION: &str = "Remote control interface";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_PRIORITY: i32 = 20;
pub const MODULE_SHORTCUTS: [&str; 3] = ["cli", "rc", "oldrc"];

/// Module configuration option keys.
pub const OPT_RC_SHOW_POS: &str = "rc-show-pos";
pub const OPT_RC_QUIET: &str = "rc-quiet";
pub const OPT_RC_FAKE_TTY: &str = "rc-fake-tty";
pub const OPT_RC_UNIX: &str = "rc-unix";
pub const OPT_RC_HOST: &str = "rc-host";

/// Module option descriptions preserved from `cli.c`.
pub const POS_TEXT: &str = "Show stream position";
pub const POS_LONGTEXT: &str =
    "Show the current position in seconds within the stream from time to time.";
pub const TTY_TEXT: &str = "Fake TTY";
pub const TTY_LONGTEXT: &str = "Force the rc module to use stdin as if it was a TTY.";
pub const UNIX_TEXT: &str = "UNIX socket command input";
pub const UNIX_LONGTEXT: &str = "Accept commands over a Unix socket rather than stdin.";
pub const HOST_TEXT: &str = "TCP command input";
pub const HOST_LONGTEXT: &str =
    "Accept commands over a socket rather than stdin. You can set the address and port the interface will bind to.";
pub const QUIET_TEXT: &str = "Do not open a DOS command box interface";
pub const QUIET_LONGTEXT: &str =
    "By default the rc interface plugin will start a DOS command box. Enabling the quiet mode will not bring this command box but can also be pretty annoying when you want to stop VLC and no video window is open.";

/// Help output lines emitted by `Help()` in `cli.c`.
pub const HELP_LINES: &[&str] = &[
    "+----[ Remote control commands ]",
    "| ",
    "| add XYZ  . . . . . . . . . . . . add XYZ to playlist",
    "| enqueue XYZ  . . . . . . . . . queue XYZ to playlist",
    "| playlist . . . . .  show items currently in playlist",
    "| play . . . . . . . . . . . . . . . . . . play stream",
    "| stop . . . . . . . . . . . . . . . . . . stop stream",
    "| next . . . . . . . . . . . . . .  next playlist item",
    "| prev . . . . . . . . . . . .  previous playlist item",
    "| goto . . . . . . . . . . . . . .  goto item at index",
    "| repeat [on|off] . . . .  toggle playlist item repeat",
    "| loop [on|off] . . . . . . . . . toggle playlist loop",
    "| random [on|off] . . . . . . .  toggle random jumping",
    "| clear . . . . . . . . . . . . . . clear the playlist",
    "| status . . . . . . . . . . . current playlist status",
    "| title [X]  . . . . . . set/get title in current item",
    "| title_n  . . . . . . . .  next title in current item",
    "| title_p  . . . . . .  previous title in current item",
    "| chapter [X]  . . . . set/get chapter in current item",
    "| chapter_n  . . . . . .  next chapter in current item",
    "| chapter_p  . . . .  previous chapter in current item",
    "| ",
    "| seek X . . . seek in seconds, for instance `seek 12'",
    "| pause  . . . . . . . . . . . . . . . .  toggle pause",
    "| fastforward  . . . . . . . .  .  set to maximum rate",
    "| rewind  . . . . . . . . . . . .  set to minimum rate",
    "| faster . . . . . . . . . .  faster playing of stream",
    "| slower . . . . . . . . . .  slower playing of stream",
    "| normal . . . . . . . . . .  normal playing of stream",
    "| frame. . . . . . . . . .  play frame by frame",
    "| f [on|off] . . . . . . . . . . . . toggle fullscreen",
    "| info . . . . .  information about the current stream",
    "| stats  . . . . . . . .  show statistical information",
    "| get_time . . seconds elapsed since stream's beginning",
    "| is_playing . . . .  1 if a stream plays, 0 otherwise",
    "| get_title . . . . .  the title of the current stream",
    "| get_length . . . .  the length of the current stream",
    "| ",
    "| volume [X] . . . . . . . . . .  set/get audio volume",
    "| volup [X]  . . . . . . .  raise audio volume X steps",
    "| voldown [X]  . . . . . .  lower audio volume X steps",
    "| adev [device]  . . . . . . . .  set/get audio device",
    "| achan [X]. . . . . . . . . .  set/get audio channels",
    "| atrack [X] . . . . . . . . . . . set/get audio track",
    "| vtrack [X] . . . . . . . . . . . set/get video track",
    "| vratio [X]  . . . . . . . set/get video aspect ratio",
    "| vcrop [X]  . . . . . . . . . . .  set/get video crop",
    "| vzoom [X]  . . . . . . . . . . .  set/get video zoom",
    "| snapshot . . . . . . . . . . . . take video snapshot",
    "| record [on|off] . . . . . . . . . . toggle recording",
    "| strack [X] . . . . . . . . .  set/get subtitle track",
    "| key [hotkey name] . . . . . .  simulate hotkey press",
    "| ",
    "| help . . . . . . . . . . . . . . . this help message",
    "| logout . . . . . . .  exit (if in socket connection)",
    "| quit . . . . . . . . . . . . . . . . . . .  quit vlc",
    "| ",
    "+----[ end of help ]",
];

/// Configuration option metadata for the RC/CLI module.
#[derive(Debug, Clone, PartialEq)]
pub struct CliOptionSpec {
    pub name: &'static str,
    pub default_value: VlcValue,
    pub short_text: &'static str,
    pub long_text: &'static str,
}

/// Returns the static module option specifications registered by `vlc_module_begin()`.
pub fn cli_module_options() -> Vec<CliOptionSpec> {
    vec![
        CliOptionSpec {
            name: OPT_RC_SHOW_POS,
            default_value: VlcValue::Bool(false),
            short_text: POS_TEXT,
            long_text: POS_LONGTEXT,
        },
        CliOptionSpec {
            name: OPT_RC_QUIET,
            default_value: VlcValue::Bool(false),
            short_text: QUIET_TEXT,
            long_text: QUIET_LONGTEXT,
        },
        CliOptionSpec {
            name: OPT_RC_FAKE_TTY,
            default_value: VlcValue::Bool(false),
            short_text: TTY_TEXT,
            long_text: TTY_LONGTEXT,
        },
        CliOptionSpec {
            name: OPT_RC_UNIX,
            default_value: VlcValue::String(String::new()),
            short_text: UNIX_TEXT,
            long_text: UNIX_LONGTEXT,
        },
        CliOptionSpec {
            name: OPT_RC_HOST,
            default_value: VlcValue::String(String::new()),
            short_text: HOST_TEXT,
            long_text: HOST_LONGTEXT,
        },
    ]
}

/// Line ending style for CLI output (`\n` on POSIX, `\r\n` on Windows socket/console).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum LineEnding {
    #[default]
    Lf,
    CrLf,
}

impl LineEnding {
    pub const fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::Lf => b"\n",
            Self::CrLf => b"\r\n",
        }
    }
}

/// Host abstraction bridging `cli.c` to libvlc / interface / player / playlist subsystems.
pub trait CliHost {
    /// Creates an additional interface module (`intf_Create`).
    fn create_intf(&mut self, name: &str) -> VlcResult<()>;

    /// Requests application termination (`libvlc_Quit`).
    fn quit(&mut self);

    /// Resolves and dispatches a hotkey action (`vlc_actions_get_id` + `var_SetInteger("key-action", ...)`).
    fn trigger_key_action(&mut self, action_name: &str) -> VlcResult<()>;

    /// Registers player CLI handlers (`RegisterPlayer`), returning an opaque token.
    fn register_player(&mut self, registry: &mut CommandRegistry) -> VlcResult<u64>;

    /// Deregisters player CLI handlers (`DeregisterPlayer`).
    fn deregister_player(&mut self, token: u64);

    /// Registers playlist CLI handlers (`RegisterPlaylist`).
    fn register_playlist(&mut self, registry: &mut CommandRegistry);

    /// Reads an inherited boolean option (`var_InheritBool`).
    fn inherit_bool(&self, name: &str) -> bool;

    /// Reads an inherited string option (`var_InheritString`).
    fn inherit_string(&self, name: &str) -> Option<String>;

    /// Returns whether standard input is attached to a TTY (`isatty(STDIN_FILENO)`).
    fn stdin_is_tty(&self) -> bool {
        false
    }
}

/// Simple in-memory [`CliHost`] implementation suitable for embedding and deterministic tests.
#[derive(Debug, Default)]
pub struct MemoryCliHost {
    pub bool_vars: BTreeMap<String, bool>,
    pub string_vars: BTreeMap<String, String>,
    pub is_tty: bool,
    pub quit_requested: bool,
    pub created_intfs: Vec<String>,
    pub key_actions: Vec<String>,
    pub player_token_counter: u64,
    pub active_player_token: Option<u64>,
    pub playlist_registered: bool,
    pub next_command_handlers: Vec<CliHandler>,
}

impl MemoryCliHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.bool_vars.insert(key.into(), value);
    }

    pub fn set_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.string_vars.insert(key.into(), value.into());
    }
}

impl CliHost for MemoryCliHost {
    fn create_intf(&mut self, name: &str) -> VlcResult<()> {
        self.created_intfs.push(name.to_owned());
        Ok(())
    }

    fn quit(&mut self) {
        self.quit_requested = true;
    }

    fn trigger_key_action(&mut self, action_name: &str) -> VlcResult<()> {
        self.key_actions.push(action_name.to_owned());
        Ok(())
    }

    fn register_player(&mut self, _registry: &mut CommandRegistry) -> VlcResult<u64> {
        self.player_token_counter += 1;
        let token = self.player_token_counter;
        self.active_player_token = Some(token);
        Ok(token)
    }

    fn deregister_player(&mut self, token: u64) {
        if self.active_player_token == Some(token) {
            self.active_player_token = None;
        }
    }

    fn register_playlist(&mut self, registry: &mut CommandRegistry) {
        self.playlist_registered = true;
        if !self.next_command_handlers.is_empty() {
            let handlers = std::mem::take(&mut self.next_command_handlers);
            let _ = registry.register_handlers(handlers);
        }
    }

    fn inherit_bool(&self, name: &str) -> bool {
        self.bool_vars.get(name).copied().unwrap_or(false)
    }

    fn inherit_string(&self, name: &str) -> Option<String> {
        self.string_vars.get(name).cloned()
    }

    fn stdin_is_tty(&self) -> bool {
        self.is_tty
    }
}

enum OutputSink {
    Buffer(Vec<u8>),
    Writer(Box<dyn Write + Send>),
    Closed,
}

impl OutputSink {
    fn write_all_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Self::Buffer(buf) => {
                buf.extend_from_slice(bytes);
                Ok(())
            }
            Self::Writer(writer) => {
                writer.write_all(bytes)?;
                writer.flush()
            }
            Self::Closed => Err(io::Error::new(io::ErrorKind::BrokenPipe, "client closed")),
        }
    }
}

static NEXT_CLIENT_ID: AtomicU64 = AtomicU64::new(1);

/// Connected CLI client (`struct cli_client` in `cli.h` / `cli.c`).
pub struct CliClient {
    id: u64,
    is_stdin: bool,
    line_ending: LineEnding,
    zombie: Arc<AtomicBool>,
    output_lock: Arc<Mutex<OutputSink>>,
}

impl fmt::Debug for CliClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CliClient")
            .field("id", &self.id)
            .field("is_stdin", &self.is_stdin)
            .field("line_ending", &self.line_ending)
            .field("zombie", &self.is_zombie())
            .finish()
    }
}

impl CliClient {
    /// Creates an in-memory buffered CLI client (useful for tests and headless bridges).
    pub fn new_buffered(is_stdin: bool) -> Self {
        Self {
            id: NEXT_CLIENT_ID.fetch_add(1, Ordering::Relaxed),
            is_stdin,
            line_ending: LineEnding::Lf,
            zombie: Arc::new(AtomicBool::new(false)),
            output_lock: Arc::new(Mutex::new(OutputSink::Buffer(Vec::new()))),
        }
    }

    /// Creates a CLI client backed by an arbitrary [`Write`] sink.
    pub fn new_writer(writer: Box<dyn Write + Send>, is_stdin: bool, line_ending: LineEnding) -> Self {
        Self {
            id: NEXT_CLIENT_ID.fetch_add(1, Ordering::Relaxed),
            is_stdin,
            line_ending,
            zombie: Arc::new(AtomicBool::new(false)),
            output_lock: Arc::new(Mutex::new(OutputSink::Writer(writer))),
        }
    }

    /// Returns the unique client identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns whether this client represents standard input (`cl->stream == stdin`).
    pub fn is_stdin(&self) -> bool {
        self.is_stdin
    }

    /// Configures the line ending appended by [`Self::printf`] / [`Self::write_line`].
    pub fn set_line_ending(&mut self, line_ending: LineEnding) {
        self.line_ending = line_ending;
    }

    /// Marks this client as a zombie ready to be reaped (`atomic_store(&cl->zombie, true)`).
    pub fn mark_zombie(&self) {
        self.zombie.store(true, Ordering::Release);
    }

    /// Returns whether this client has been marked as a zombie.
    pub fn is_zombie(&self) -> bool {
        self.zombie.load(Ordering::Acquire)
    }

    /// Closes this client's output stream (mirroring `LogOut` / `EPIPE`).
    pub fn close(&self) {
        if let Ok(mut guard) = self.output_lock.lock() {
            *guard = OutputSink::Closed;
        }
    }

    /// Returns whether this client has been closed.
    pub fn is_closed(&self) -> bool {
        match self.output_lock.lock() {
            Ok(guard) => matches!(*guard, OutputSink::Closed),
            Err(_) => true,
        }
    }

    /// Writes a formatted line followed by the configured line ending (`cli_printf` / `cli_vprintf`).
    ///
    /// Returns the number of bytes written (including the line ending).
    pub fn printf(&self, msg: &str) -> VlcResult<usize> {
        self.write_line(msg)
    }

    /// Writes a line followed by the configured line ending under `output_lock` (`cli_writev`).
    pub fn write_line(&self, line: &str) -> VlcResult<usize> {
        let eol = self.line_ending.as_bytes();
        let mut guard = self
            .output_lock
            .lock()
            .map_err(|_| VlcError::Io("output mutex poisoned".to_owned()))?;
        guard
            .write_all_bytes(line.as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))?;
        guard
            .write_all_bytes(eol)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(line.len() + eol.len())
    }

    /// Reads and drains any captured output if this is a buffered client.
    pub fn take_output(&self) -> String {
        let Ok(mut guard) = self.output_lock.lock() else {
            return String::new();
        };
        match &mut *guard {
            OutputSink::Buffer(buf) => {
                let bytes = std::mem::take(buf);
                String::from_utf8_lossy(&bytes).into_owned()
            }
            _ => String::new(),
        }
    }

    /// Peeks captured output without draining it (for buffered clients).
    pub fn peek_output(&self) -> String {
        let Ok(guard) = self.output_lock.lock() else {
            return String::new();
        };
        match &*guard {
            OutputSink::Buffer(buf) => String::from_utf8_lossy(buf).into_owned(),
            _ => String::new(),
        }
    }
}

/// Callback signature for registered CLI commands (`cli_callback` in `cli.h`).
pub type CliCallback =
    Arc<dyn Fn(&mut CliClient, &[&str], &mut dyn CliHost) -> VlcResult<()> + Send + Sync>;

/// Command registration descriptor (`struct cli_handler` in `cli.h`).
#[derive(Clone)]
pub struct CliHandler {
    pub name: String,
    pub callback: CliCallback,
}

impl fmt::Debug for CliHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CliHandler")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl CliHandler {
    /// Creates a new [`CliHandler`] from a command name and callback closure/function.
    pub fn new<F>(name: impl Into<String>, callback: F) -> Self
    where
        F: Fn(&mut CliClient, &[&str], &mut dyn CliHost) -> VlcResult<()> + Send + Sync + 'static,
    {
        Self {
            name: name.into(),
            callback: Arc::new(callback),
        }
    }
}

/// Binary-tree-backed CLI command registry (`tsearch`/`tfind`/`tdestroy` with `cmdcmp` in `cli.c`).
#[derive(Debug, Default)]
pub struct CommandRegistry {
    commands: BTreeMap<String, CliHandler>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a slice/vec of handlers (`RegisterHandlers` in `cli.c`).
    ///
    /// Fails with [`VlcError::InvalidArg`] if a duplicate command name is registered,
    /// mirroring `assert(*pp == cmd);` in `cli.c`.
    pub fn register_handlers<I>(&mut self, handlers: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = CliHandler>,
    {
        for handler in handlers {
            if self.commands.contains_key(&handler.name) {
                return Err(VlcError::InvalidArg(format!(
                    "duplicate CLI command `{}`",
                    handler.name
                )));
            }
            self.commands.insert(handler.name.clone(), handler);
        }
        Ok(())
    }

    /// Looks up a registered command by exact name (`tfind`).
    pub fn find(&self, name: &str) -> Option<&CliHandler> {
        self.commands.get(name)
    }

    /// Returns the number of registered commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Returns `true` if no commands are registered.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Returns an iterator over registered command names in lexicographical order (`cmdcmp`).
    pub fn command_names(&self) -> impl Iterator<Item = &str> {
        self.commands.keys().map(String::as_str)
    }

    /// Clears all registered commands (`tdestroy`).
    pub fn clear(&mut self) {
        self.commands.clear();
    }
}

/// Command tokenization mode matching `#ifdef HAVE_WORDEXP` vs `#else` in `Process()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WordSplitMode {
    /// Shell-like quoting and backslash escaping (`wordexp` subset without subshell expansion).
    #[default]
    WordExp,
    /// Simple split at the first ASCII space (`strchr(cmd_dup, ' ')`), keeping the remainder as `args[1]`.
    FirstSpace,
}

/// Parses a CLI line using `HAVE_WORDEXP`-compatible quoting and escaping rules.
///
/// Supports single quotes `'...'`, double quotes `"..."` (with `\"`, `\\`, `\$`, `` \` `` escapes),
/// and unquoted backslash escapes `\x`. Rejects unclosed quotes or a trailing lone backslash.
pub fn parse_command_args_wordexp(line: &str) -> VlcResult<Vec<String>> {
    let cmd = line.trim_start_matches(' ');
    if cmd.is_empty() {
        return Ok(Vec::new());
    }

    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_single_quote = false;
    let mut in_double_quote = false;
    let mut chars = cmd.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_single_quote {
            if ch == '\'' {
                in_single_quote = false;
            } else {
                current.push(ch);
            }
            continue;
        }

        if in_double_quote {
            if ch == '"' {
                in_double_quote = false;
            } else if ch == '\\' {
                match chars.next() {
                    Some(esc @ ('"' | '\\' | '$' | '`')) => current.push(esc),
                    Some(other) => {
                        current.push('\\');
                        current.push(other);
                    }
                    None => {
                        return Err(VlcError::InvalidArg("parse error".to_owned()));
                    }
                }
            } else {
                current.push(ch);
            }
            continue;
        }

        match ch {
            ' ' | '\t' => {
                if in_token {
                    args.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            '\'' => {
                in_single_quote = true;
                in_token = true;
            }
            '"' => {
                in_double_quote = true;
                in_token = true;
            }
            '\\' => match chars.next() {
                Some(esc) => {
                    current.push(esc);
                    in_token = true;
                }
                None => {
                    return Err(VlcError::InvalidArg("parse error".to_owned()));
                }
            },
            _ => {
                current.push(ch);
                in_token = true;
            }
        }
    }

    if in_single_quote || in_double_quote {
        return Err(VlcError::InvalidArg("parse error".to_owned()));
    }

    if in_token {
        args.push(current);
    }

    Ok(args)
}

/// Parses a CLI line using the fallback `#else` logic in `Process()`:
/// splits at the first `' '`, skips spaces before the argument, and keeps the remainder intact.
pub fn parse_command_args_first_space(line: &str) -> Vec<String> {
    let cmd = line.trim_start_matches(' ');
    if cmd.is_empty() {
        return Vec::new();
    }

    match cmd.find(' ') {
        Some(idx) => {
            let head = &cmd[..idx];
            let rest = cmd[idx + 1..].trim_start_matches(' ');
            if rest.is_empty() {
                vec![head.to_owned()]
            } else {
                vec![head.to_owned(), rest.to_owned()]
            }
        }
        None => vec![cmd.to_owned()],
    }
}

/// Parsed TCP host/port target for `rc-host`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RcHostEndpoint {
    pub host: String,
    pub port: u16,
}

/// Parses `rc-host` values mirroring `vlc_UrlParse` + backward-compatible `"//%s"` retry in `Activate()`.
pub fn parse_rc_host(raw: &str) -> VlcResult<RcHostEndpoint> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("rc-host must not be empty".to_owned()));
    }

    // Strip optional scheme (`scheme://...` or `//...`)
    let authority = if let Some(idx) = trimmed.find("://") {
        &trimmed[idx + 3..]
    } else if let Some(rest) = trimmed.strip_prefix("//") {
        rest
    } else {
        trimmed
    };

    // Drop optional path/query after authority
    let authority = authority.split('/').next().unwrap_or("");
    // Drop optional userinfo (`user@host`)
    let authority = authority.rsplit('@').next().unwrap_or("");

    if authority.is_empty() {
        return Err(VlcError::InvalidArg(format!("invalid rc-host `{raw}`")));
    }

    if let Some(rest) = authority.strip_prefix('[') {
        let Some(end_bracket) = rest.find(']') else {
            return Err(VlcError::InvalidArg(format!("unclosed IPv6 host in `{raw}`")));
        };
        let host = &rest[..end_bracket];
        if host.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty IPv6 host in `{raw}`")));
        }
        let after = &rest[end_bracket + 1..];
        let port = if after.is_empty() {
            0
        } else if let Some(port_str) = after.strip_prefix(':') {
            parse_port(port_str, raw)?
        } else {
            return Err(VlcError::InvalidArg(format!("invalid rc-host `{raw}`")));
        };
        return Ok(RcHostEndpoint {
            host: host.to_owned(),
            port,
        });
    }

    if let Some(colon) = authority.rfind(':') {
        let host = &authority[..colon];
        let port_str = &authority[colon + 1..];
        if host.is_empty() {
            return Err(VlcError::InvalidArg(format!("missing host in `{raw}`")));
        }
        let port = if port_str.is_empty() {
            0
        } else {
            parse_port(port_str, raw)?
        };
        Ok(RcHostEndpoint {
            host: host.to_owned(),
            port,
        })
    } else {
        Ok(RcHostEndpoint {
            host: authority.to_owned(),
            port: 0,
        })
    }
}

fn parse_port(port_str: &str, raw: &str) -> VlcResult<u16> {
    port_str
        .parse::<u16>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port in rc-host `{raw}`")))
}

/// Validates a `rc-unix` socket path against `sizeof(sockaddr_un.sun_path)` (`Activate()` lines 886-892).
pub fn validate_unix_socket_path(path: &str) -> VlcResult<&str> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("rc-unix path cannot be empty".to_owned()));
    }
    if path.len() >= UNIX_SUN_PATH_MAX {
        return Err(VlcError::InvalidArg(
            "rc-unix value is longer than expected".to_owned(),
        ));
    }
    Ok(path)
}

/// Virtual key codes filtered by `ReadWin32()` in `cli.c` lines 647-650.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ConsoleKey {
    Shift,
    Control,
    Menu,
    Capital,
    Enter,
    Backspace,
    Char(char),
}

/// Result of feeding a [`ConsoleKey`] into [`ConsoleLineEditor`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ConsoleEditStep {
    /// Key ignored or buffered; contains console echo bytes (e.g. `"\b \b"` or UTF-8 char).
    Incomplete { echo: String },
    /// Line completed on Enter; contains the completed line and `"\n"` echo.
    Completed { line: String, echo: String },
    /// Buffer capacity (`MAX_LINE_LENGTH`) would be exceeded (`ReadWin32` returns `false`).
    Overflow,
}

/// Safe Rust port of the Win32 console UTF-8 line editing state machine (`ReadWin32` in `cli.c`).
#[derive(Debug, Default, Clone)]
pub struct ConsoleLineEditor {
    buffer: Vec<u8>,
}

impl ConsoleLineEditor {
    pub fn new() -> Self {
        Self {
            buffer: Vec::with_capacity(MAX_LINE_LENGTH),
        }
    }

    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    pub fn current_text(&self) -> &str {
        std::str::from_utf8(&self.buffer).unwrap_or("")
    }

    /// Processes a single console key-down event, mirroring `ReadWin32()`.
    pub fn handle_key(&mut self, key: ConsoleKey) -> ConsoleEditStep {
        match key {
            ConsoleKey::Shift | ConsoleKey::Control | ConsoleKey::Menu | ConsoleKey::Capital => {
                ConsoleEditStep::Incomplete {
                    echo: String::new(),
                }
            }
            ConsoleKey::Enter | ConsoleKey::Char('\n') | ConsoleKey::Char('\r') => {
                let line = String::from_utf8_lossy(&self.buffer).into_owned();
                self.buffer.clear();
                ConsoleEditStep::Completed {
                    line,
                    echo: "\n".to_owned(),
                }
            }
            ConsoleKey::Backspace => {
                if self.buffer.is_empty() {
                    return ConsoleEditStep::Incomplete {
                        echo: String::new(),
                    };
                }
                let mut len = self.buffer.len();
                if len > 1 && (self.buffer[len - 1] & 0xC0) == 0x80 {
                    // Roll back across UTF-8 continuation bytes, matching `cli.c` lines 666-678.
                    len -= 2;
                    let mut nb_bytes: u32 = 1;
                    while len > 0 && (self.buffer[len] & 0xC0) == 0x80 {
                        len -= 1;
                        nb_bytes += 1;
                    }
                    debug_assert_eq!(self.buffer[len].leading_ones(), nb_bytes + 1);
                    self.buffer.truncate(len);
                } else {
                    self.buffer.pop();
                }
                ConsoleEditStep::Incomplete {
                    echo: "\x08 \x08".to_owned(),
                }
            }
            ConsoleKey::Char('\x08') => self.handle_key(ConsoleKey::Backspace),
            ConsoleKey::Char(ch) => {
                let mut utf8 = [0u8; 4];
                let encoded = ch.encode_utf8(&mut utf8);
                if self.buffer.len() + encoded.len() > MAX_LINE_LENGTH {
                    return ConsoleEditStep::Overflow;
                }
                self.buffer.extend_from_slice(encoded.as_bytes());
                ConsoleEditStep::Incomplete {
                    echo: encoded.to_owned(),
                }
            }
        }
    }

    /// Feeds raw stream bytes (mirroring `ReadCommand` byte loop lines 727-763).
    ///
    /// Returns `Some(line)` when `\r`, `\n`, or `MAX_LINE_LENGTH` is reached.
    pub fn push_stream_byte(&mut self, byte: u8) -> Option<String> {
        if byte == b'\r' || byte == b'\n' {
            let line = String::from_utf8_lossy(&self.buffer).into_owned();
            self.buffer.clear();
            return Some(line);
        }
        if self.buffer.len() < MAX_LINE_LENGTH {
            self.buffer.push(byte);
        }
        if self.buffer.len() == MAX_LINE_LENGTH {
            let line = String::from_utf8_lossy(&self.buffer).into_owned();
            self.buffer.clear();
            return Some(line);
        }
        None
    }
}

/// Built-in `Help` command (`Help()` in `cli.c` lines 131-194).
pub fn cmd_help(cl: &mut CliClient, _args: &[&str], _host: &mut dyn CliHost) -> VlcResult<()> {
    for &line in HELP_LINES {
        cl.printf(line)?;
    }
    Ok(())
}

/// Built-in `Intf` command (`Intf()` in `cli.c` lines 196-204).
pub fn cmd_intf(_cl: &mut CliClient, args: &[&str], host: &mut dyn CliHost) -> VlcResult<()> {
    let name = if args.len() <= 1 { "" } else { args[1] };
    host.create_intf(name)
}

/// Built-in `Quit` command (`Quit()` in `cli.c` lines 206-214).
pub fn cmd_quit(_cl: &mut CliClient, _args: &[&str], host: &mut dyn CliHost) -> VlcResult<()> {
    host.quit();
    Ok(())
}

/// Built-in `LogOut` command (`LogOut()` in `cli.c` lines 216-251).
pub fn cmd_logout(cl: &mut CliClient, _args: &[&str], _host: &mut dyn CliHost) -> VlcResult<()> {
    cl.close();
    cl.mark_zombie();
    Ok(())
}

/// Built-in `KeyAction` command (`KeyAction()` in `cli.c` lines 253-265).
pub fn cmd_key_action(
    _cl: &mut CliClient,
    args: &[&str],
    host: &mut dyn CliHost,
) -> VlcResult<()> {
    if args.len() != 2 {
        return Err(VlcError::InvalidArg(
            "key/hotkey requires exactly one action argument".to_owned(),
        ));
    }
    host.trigger_key_action(args[1])
}

/// Returns the built-in CLI command handlers (`cmds[]` in `cli.c` lines 267-280).
pub fn builtin_handlers() -> Vec<CliHandler> {
    vec![
        CliHandler::new("longhelp", cmd_help),
        CliHandler::new("h", cmd_help),
        CliHandler::new("help", cmd_help),
        CliHandler::new("H", cmd_help),
        CliHandler::new("?", cmd_help),
        CliHandler::new("logout", cmd_logout),
        CliHandler::new("quit", cmd_quit),
        CliHandler::new("intf", cmd_intf),
        CliHandler::new("key", cmd_key_action),
        CliHandler::new("hotkey", cmd_key_action),
    ]
}

/// Internal module state (`struct intf_sys_t` in `cli.c` lines 69-86).
pub struct CliInterface {
    commands: CommandRegistry,
    player_cli_token: Option<u64>,
    clients_lock: Mutex<Vec<Arc<CliClient>>>,
    pub word_split_mode: WordSplitMode,
    pub show_pos: bool,
    pub fake_tty: bool,
    pub quiet: bool,
    pub unix_socket_path: Option<String>,
    pub host_endpoint: Option<RcHostEndpoint>,
    pub activated: bool,
}

impl Default for CliInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl CliInterface {
    pub fn new() -> Self {
        Self {
            commands: CommandRegistry::new(),
            player_cli_token: None,
            clients_lock: Mutex::new(Vec::new()),
            word_split_mode: WordSplitMode::WordExp,
            show_pos: false,
            fake_tty: false,
            quiet: false,
            unix_socket_path: None,
            host_endpoint: None,
            activated: false,
        }
    }

    /// Provides read access to the command registry.
    pub fn commands(&self) -> &CommandRegistry {
        &self.commands
    }

    /// Provides mutable access to the command registry.
    pub fn commands_mut(&mut self) -> &mut CommandRegistry {
        &mut self.commands
    }

    /// Registers additional command handlers (`RegisterHandlers` in `cli.c`).
    pub fn register_handlers<I>(&mut self, handlers: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = CliHandler>,
    {
        self.commands.register_handlers(handlers)
    }

    /// Activates the CLI interface (`Activate()` in `cli.c` lines 834-1001).
    pub fn activate(&mut self, host: &mut dyn CliHost) -> VlcResult<()> {
        if self.activated {
            return Ok(());
        }

        if let Err(err) = self.activate_inner(host) {
            self.cleanup_on_error(host);
            return Err(err);
        }

        self.activated = true;
        self.msg_print("Remote control interface initialized. Type `help' for help.");
        Ok(())
    }

    fn activate_inner(&mut self, host: &mut dyn CliHost) -> VlcResult<()> {
        self.commands.register_handlers(builtin_handlers())?;

        let player_token = host.register_player(&mut self.commands)?;
        self.player_cli_token = Some(player_token);

        host.register_playlist(&mut self.commands);

        self.show_pos = host.inherit_bool(OPT_RC_SHOW_POS);
        self.fake_tty = host.inherit_bool(OPT_RC_FAKE_TTY);
        self.quiet = host.inherit_bool(OPT_RC_QUIET);

        if host.stdin_is_tty() || self.fake_tty {
            let std_client = Arc::new(CliClient::new_buffered(true));
            self.add_client(std_client)?;
        }

        if let Some(unix_path) = host.inherit_string(OPT_RC_UNIX).filter(|p| !p.is_empty()) {
            validate_unix_socket_path(&unix_path)?;
            self.unix_socket_path = Some(unix_path);
        } else if let Some(raw_host) = host.inherit_string(OPT_RC_HOST).filter(|h| !h.is_empty()) {
            self.host_endpoint = Some(parse_rc_host(&raw_host)?);
        }

        Ok(())
    }

    fn cleanup_on_error(&mut self, host: &mut dyn CliHost) {
        self.deactivate(host);
    }

    /// Deactivates the CLI interface (`Deactivate()` in `cli.c` lines 1006-1037).
    pub fn deactivate(&mut self, host: &mut dyn CliHost) {
        if let Some(token) = self.player_cli_token.take() {
            host.deregister_player(token);
        }
        if let Ok(mut clients) = self.clients_lock.lock() {
            for client in clients.iter() {
                client.close();
                client.mark_zombie();
            }
            clients.clear();
        }
        self.commands.clear();
        self.unix_socket_path = None;
        self.host_endpoint = None;
        self.activated = false;
    }

    /// Appends a connected client (`vlc_list_append(&cl->node, &sys->clients)`).
    pub fn add_client(&self, client: Arc<CliClient>) -> VlcResult<()> {
        let mut clients = self
            .clients_lock
            .lock()
            .map_err(|_| VlcError::Io("clients mutex poisoned".to_owned()))?;
        clients.push(client);
        Ok(())
    }

    /// Reaps any zombie clients (`cli.c` lines 576-584), returning how many were removed.
    pub fn reap_zombies(&self) -> usize {
        let Ok(mut clients) = self.clients_lock.lock() else {
            return 0;
        };
        let before = clients.len();
        clients.retain(|cl| {
            if cl.is_zombie() {
                cl.close();
                false
            } else {
                true
            }
        });
        before - clients.len()
    }

    /// Returns the number of currently tracked clients.
    pub fn client_count(&self) -> usize {
        self.clients_lock.lock().map(|c| c.len()).unwrap_or(0)
    }

    /// Broadcasts a message line to all active clients (`msg_print` / `msg_vprint` in `cli.c`).
    pub fn msg_print(&self, msg: &str) {
        let Ok(clients) = self.clients_lock.lock() else {
            return;
        };
        for cl in clients.iter() {
            if !cl.is_closed() {
                let _ = cl.write_line(msg);
            }
        }
    }

    /// Parses and executes a single CLI command line (`Process()` in `cli.c` lines 282-367).
    pub fn process_line(
        &self,
        cl: &mut CliClient,
        line: &str,
        host: &mut dyn CliHost,
    ) -> VlcResult<()> {
        let owned_args = match self.word_split_mode {
            WordSplitMode::WordExp => match parse_command_args_wordexp(line) {
                Ok(v) => v,
                Err(err) => {
                    let _ = cl.printf("parse error");
                    return Err(err);
                }
            },
            WordSplitMode::FirstSpace => parse_command_args_first_space(line),
        };

        if owned_args.is_empty() {
            return Ok(());
        }

        let arg_refs: Vec<&str> = owned_args.iter().map(String::as_str).collect();
        if let Some(handler) = self.commands.find(arg_refs[0]) {
            (handler.callback)(cl, &arg_refs, host)
        } else {
            let _ = cl.printf(&format!(
                "Unknown command `{}'. Type `help' for help.",
                arg_refs[0]
            ));
            Err(VlcError::Generic(format!("unknown command `{}`", arg_refs[0])))
        }
    }

    /// Handles client EOF cleanup (`cli_client_thread` lines 474-486).
    pub fn handle_client_eof(&self, cl: &CliClient, host: &mut dyn CliHost) {
        if cl.is_stdin() {
            host.quit();
        } else {
            cl.close();
        }
        cl.mark_zombie();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_parsing_wordexp_and_first_space() {
        let empty = parse_command_args_wordexp("   ").unwrap();
        assert!(empty.is_empty());

        let parsed = parse_command_args_wordexp("  add \"my file.mkv\" 'second\\item' arg\\ 3 ")
            .unwrap();
        assert_eq!(parsed, vec!["add", "my file.mkv", "second\\item", "arg 3"]);

        assert!(parse_command_args_wordexp("add \"unterminated").is_err());
        assert!(parse_command_args_wordexp("add trailing\\").is_err());

        let simple = parse_command_args_first_space("   enqueue   foo bar baz");
        assert_eq!(simple, vec!["enqueue", "foo bar baz"]);
    }

    #[test]
    fn test_activate_process_builtins_and_deactivate() {
        let mut host = MemoryCliHost::new();
        host.set_bool(OPT_RC_FAKE_TTY, true);
        host.set_string(OPT_RC_HOST, "127.0.0.1:4212");

        let mut cli = CliInterface::new();
        cli.activate(&mut host).unwrap();
        assert!(cli.activated);
        assert!(host.playlist_registered);
        assert!(host.active_player_token.is_some());
        assert_eq!(cli.client_count(), 1);
        assert_eq!(
            cli.host_endpoint,
            Some(RcHostEndpoint {
                host: "127.0.0.1".to_owned(),
                port: 4212,
            })
        );

        let mut client = CliClient::new_buffered(false);
        cli.process_line(&mut client, "help", &mut host).unwrap();
        let help_out = client.take_output();
        assert!(help_out.contains("+----[ Remote control commands ]"));
        assert!(help_out.contains("+----[ end of help ]"));

        cli.process_line(&mut client, "intf telnet", &mut host)
            .unwrap();
        assert_eq!(host.created_intfs, vec!["telnet"]);

        assert!(cli.process_line(&mut client, "key", &mut host).is_err());
        cli.process_line(&mut client, "hotkey pause", &mut host)
            .unwrap();
        assert_eq!(host.key_actions, vec!["pause"]);

        assert!(cli.process_line(&mut client, "boguscmd", &mut host).is_err());
        assert!(client.take_output().contains("Unknown command `boguscmd'"));

        cli.process_line(&mut client, "quit", &mut host).unwrap();
        assert!(host.quit_requested);

        cli.process_line(&mut client, "logout", &mut host).unwrap();
        assert!(client.is_closed());
        assert!(client.is_zombie());
        assert!(client.write_line("after close").is_err());

        cli.deactivate(&mut host);
        assert!(!cli.activated);
        assert!(host.active_player_token.is_none());
        assert!(cli.commands().is_empty());
    }

    #[test]
    fn test_console_utf8_backspace_and_stream_line_editor() {
        let mut ed = ConsoleLineEditor::new();
        for ch in "ab€".chars() {
            let step = ed.handle_key(ConsoleKey::Char(ch));
            assert!(matches!(step, ConsoleEditStep::Incomplete { .. }));
        }
        assert_eq!(ed.len(), 5); // 'a' (1) + 'b' (1) + '€' (3)

        // Backspace should erase the entire 3-byte UTF-8 '€' character.
        let bs = ed.handle_key(ConsoleKey::Backspace);
        assert_eq!(
            bs,
            ConsoleEditStep::Incomplete {
                echo: "\x08 \x08".to_owned()
            }
        );
        assert_eq!(ed.current_text(), "ab");

        // Modifier keys produce no change or echo.
        assert_eq!(
            ed.handle_key(ConsoleKey::Shift),
            ConsoleEditStep::Incomplete {
                echo: String::new()
            }
        );

        let done = ed.handle_key(ConsoleKey::Enter);
        assert_eq!(
            done,
            ConsoleEditStep::Completed {
                line: "ab".to_owned(),
                echo: "\n".to_owned()
            }
        );
        assert!(ed.is_empty());

        // Stream byte mode completes on '\n'.
        assert_eq!(ed.push_stream_byte(b'o'), None);
        assert_eq!(ed.push_stream_byte(b'k'), None);
        assert_eq!(ed.push_stream_byte(b'\n'), Some("ok".to_owned()));
    }

    #[test]
    fn test_host_and_unix_path_validation_and_zombie_reaping() {
        assert_eq!(
            parse_rc_host("tcp://[::1]:9090").unwrap(),
            RcHostEndpoint {
                host: "::1".to_owned(),
                port: 9090
            }
        );
        assert_eq!(
            parse_rc_host("localhost").unwrap(),
            RcHostEndpoint {
                host: "localhost".to_owned(),
                port: 0
            }
        );
        assert!(parse_rc_host("localhost:99999").is_err());

        assert!(validate_unix_socket_path("/tmp/vlc.sock").is_ok());
        let too_long = "/".repeat(UNIX_SUN_PATH_MAX);
        assert!(validate_unix_socket_path(&too_long).is_err());

        let cli = CliInterface::new();
        let c1 = Arc::new(CliClient::new_buffered(false));
        let c2 = Arc::new(CliClient::new_buffered(false));
        cli.add_client(Arc::clone(&c1)).unwrap();
        cli.add_client(Arc::clone(&c2)).unwrap();

        cli.msg_print("hello clients");
        assert_eq!(c1.take_output(), "hello clients\n");
        assert_eq!(c2.take_output(), "hello clients\n");

        c1.mark_zombie();
        assert_eq!(cli.reap_zombies(), 1);
        assert_eq!(cli.client_count(), 1);
        assert!(c1.is_closed());
        assert!(!c2.is_closed());
    }
}
