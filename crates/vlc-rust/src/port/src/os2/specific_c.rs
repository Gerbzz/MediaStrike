//! Pure-Rust port of `videolan/vlc` `src/os2/specific.c` (OS/2 specific features).
//!
//! Upstream provenance:
//! - Source: `src/os2/specific.c` in `videolan/vlc`
//! - Copyright (C) 2010 KO Myung-Hun
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides OS/2 runtime initialization (`system_init`), process priority and
//! single-instance named-pipe IPC configuration (`system_configure`), playlist
//! item/option grouping from IPC messages (`ipc_helper_process_message` /
//! `ipc_helper_run_loop`), and graceful shutdown (`system_end`).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Named-pipe prefix for OS/2 single-instance IPC (`VLC_IPC_PIPE`).
pub const VLC_IPC_PIPE_PREFIX: &str = "\\PIPE\\VLC\\IPC\\";

/// Default named-pipe path for VLC 4.x (`"\\PIPE\\VLC\\IPC\\"VERSION`).
pub const VLC_IPC_PIPE: &str = "\\PIPE\\VLC\\IPC\\4.0";

/// IPC command: replace/start playback with the transmitted items (`IPC_CMD_GO`).
pub const IPC_CMD_GO: u32 = 0x00;

/// IPC command: append transmitted items to the playlist (`IPC_CMD_ENQUEUE`).
pub const IPC_CMD_ENQUEUE: u32 = 0x01;

/// IPC command: shut down the IPC helper thread (`IPC_CMD_QUIT`).
pub const IPC_CMD_QUIT: u32 = 0xFF;

/// Outbound buffer size passed to `DosCreateNPipe` (32 KiB).
pub const IPC_PIPE_OUTBUF_SIZE: usize = 32_768;

/// Inbound buffer size passed to `DosCreateNPipe` (32 KiB).
pub const IPC_PIPE_INBUF_SIZE: usize = 32_768;

/// Stack size passed to `_beginthread` for `IPCHelperThread` (1 MiB).
pub const IPC_HELPER_STACK_SIZE: usize = 1024 * 1024;

/// Input option trust flag passed to `input_item_AddOptions` (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x0002;

/// OS/2 `DosSetPriority` scope: current process (`PRTYS_PROCESS`).
pub const PRTYS_PROCESS: u32 = 0;

/// OS/2 `DosSetPriority` class: regular (`PRTYC_REGULAR`).
pub const PRTYC_REGULAR: u32 = 2;

/// OS/2 `DosSetPriority` delta: maximum (`PRTYD_MAXIMUM`).
pub const PRTYD_MAXIMUM: i32 = 31;

/// OS/2 file translation mode flag for binary I/O (`O_BINARY`).
pub const O_BINARY: u32 = 0x8000;

/// Builds the versioned OS/2 IPC named-pipe path (`"\\PIPE\\VLC\\IPC\\"VERSION`).
pub fn ipc_pipe_name(version: &str) -> String {
    format!("{VLC_IPC_PIPE_PREFIX}{version}")
}

/// Command codes transmitted over the OS/2 single-instance named pipe.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum IpcCommand {
    Go = IPC_CMD_GO,
    Enqueue = IPC_CMD_ENQUEUE,
    Quit = IPC_CMD_QUIT,
}

impl IpcCommand {
    /// Converts a raw `ULONG` command value from the IPC pipe into [`IpcCommand`].
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            IPC_CMD_GO => Ok(Self::Go),
            IPC_CMD_ENQUEUE => Ok(Self::Enqueue),
            IPC_CMD_QUIT => Ok(Self::Quit),
            other => Err(VlcError::InvalidArg(format!(
                "unknown OS/2 IPC command: 0x{other:02x}"
            ))),
        }
    }

    /// Returns the raw `ULONG` wire representation of this command.
    pub const fn to_raw(self) -> u32 {
        self as u32
    }
}

/// Decoded OS/2 IPC named-pipe message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum IpcMessage {
    /// Start playing the first transmitted item immediately (`IPC_CMD_GO`).
    Go(Vec<String>),
    /// Enqueue transmitted items without interrupting current playback (`IPC_CMD_ENQUEUE`).
    Enqueue(Vec<String>),
    /// Ask `IPCHelperThread` to terminate (`IPC_CMD_QUIT`).
    Quit,
}

impl IpcMessage {
    /// Returns the command code associated with this message.
    pub const fn command(&self) -> IpcCommand {
        match self {
            Self::Go(_) => IpcCommand::Go,
            Self::Enqueue(_) => IpcCommand::Enqueue,
            Self::Quit => IpcCommand::Quit,
        }
    }

    /// Encodes this message using the exact wire framing from `src/os2/specific.c`:
    /// - `ulCmd` (`u32` little-endian)
    /// - for non-`Quit`: `i_argc` (`i32` little-endian), followed for each argument by
    ///   `i_len` (`u32` little-endian, `strlen(mrl) + 1`) and `mrl` bytes + trailing NUL.
    pub fn encode(&self) -> VlcResult<Vec<u8>> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.command().to_raw().to_le_bytes());

        let args = match self {
            Self::Quit => return Ok(buf),
            Self::Go(args) | Self::Enqueue(args) => args,
        };

        let argc = i32::try_from(args.len())
            .map_err(|_| VlcError::InvalidArg("IPC argument count exceeds i32::MAX".into()))?;
        buf.extend_from_slice(&argc.to_le_bytes());

        for arg in args {
            let arg_bytes = arg.as_bytes();
            let wire_len = u32::try_from(arg_bytes.len().saturating_add(1))
                .map_err(|_| VlcError::InvalidArg("IPC argument length exceeds u32::MAX".into()))?;
            buf.extend_from_slice(&wire_len.to_le_bytes());
            buf.extend_from_slice(arg_bytes);
            buf.push(0);
        }

        Ok(buf)
    }

    /// Decodes a framed OS/2 IPC named-pipe message produced by [`IpcMessage::encode`].
    pub fn decode(data: &[u8]) -> VlcResult<Self> {
        let mut cursor = 0usize;
        let cmd_raw = read_u32_le(data, &mut cursor)?;
        let cmd = IpcCommand::from_raw(cmd_raw)?;
        if cmd == IpcCommand::Quit {
            return Ok(Self::Quit);
        }

        let argc_raw = read_i32_le(data, &mut cursor)?;
        if argc_raw < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative IPC argument count: {argc_raw}"
            )));
        }
        let argc = argc_raw as usize;
        let mut args = Vec::with_capacity(argc.min(1024));

        for _ in 0..argc {
            let len = read_u32_le(data, &mut cursor)? as usize;
            let end = cursor.checked_add(len).ok_or_else(|| {
                VlcError::InvalidArg("IPC argument length overflow".into())
            })?;
            if end > data.len() {
                return Err(VlcError::Eof);
            }
            let slice = &data[cursor..end];
            cursor = end;

            let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
            let s = String::from_utf8(trimmed.to_vec()).map_err(|e| {
                VlcError::InvalidArg(format!("non-UTF-8 IPC argument: {e}"))
            })?;
            args.push(s);
        }

        match cmd {
            IpcCommand::Go => Ok(Self::Go(args)),
            IpcCommand::Enqueue => Ok(Self::Enqueue(args)),
            IpcCommand::Quit => Ok(Self::Quit),
        }
    }
}

fn read_u32_le(data: &[u8], cursor: &mut usize) -> VlcResult<u32> {
    let end = cursor.checked_add(4).ok_or(VlcError::Eof)?;
    let slice = data.get(*cursor..end).ok_or(VlcError::Eof)?;
    *cursor = end;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_le(data: &[u8], cursor: &mut usize) -> VlcResult<i32> {
    let end = cursor.checked_add(4).ok_or(VlcError::Eof)?;
    let slice = data.get(*cursor..end).ok_or(VlcError::Eof)?;
    *cursor = end;
    Ok(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Media item appended to the playlist by `add_to_playlist`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistEntry {
    pub uri: String,
    pub options: Vec<String>,
    pub option_flags: u32,
    pub play_now: bool,
}

/// In-memory representation of the main VLC playlist updated by `IPCHelperThread`.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct Os2Playlist {
    pub entries: Vec<PlaylistEntry>,
    pub started: bool,
    pub lock_depth: usize,
}

impl Os2Playlist {
    /// Mirrors `add_to_playlist` in `src/os2/specific.c`.
    pub fn add_to_playlist(
        &mut self,
        uri: &str,
        play_now: bool,
        options: &[String],
    ) {
        if uri.is_empty() {
            return;
        }
        self.lock_depth += 1;
        self.entries.push(PlaylistEntry {
            uri: uri.to_string(),
            options: options.to_vec(),
            option_flags: VLC_INPUT_OPTION_TRUSTED,
            play_now,
        });
        if play_now {
            self.started = true;
        }
        self.lock_depth -= 1;
    }
}

/// Groups a raw IPC argument vector into `(uri, play_now, options)` tuples
/// using the exact scan loop from `IPCHelperThread` in `src/os2/specific.c`.
pub fn parse_ipc_playlist_items(
    cmd: IpcCommand,
    argv: &[String],
) -> Vec<(String, bool, Vec<String>)> {
    let mut items = Vec::new();
    let mut i_opt = 0usize;

    while i_opt < argv.len() {
        let mut i_options = 0usize;
        while i_opt + i_options + 1 < argv.len()
            && argv[i_opt + i_options + 1].starts_with(':')
        {
            i_options += 1;
        }

        let play_now = i_opt == 0 && cmd != IpcCommand::Enqueue;
        let opts = argv[i_opt + 1..=i_opt + i_options].to_vec();
        items.push((argv[i_opt].clone(), play_now, opts));

        i_opt += i_options + 1;
    }

    items
}

/// Resolves a client CLI argument into a URI/MRL before sending it over the IPC pipe.
///
/// Mirrors lines 238–246 of `src/os2/specific.c`:
/// - Arguments containing `"://"` are kept verbatim.
/// - Leading `':'` input options are preserved verbatim so `IPCHelperThread`
///   continues to recognize them as per-item options.
/// - Local filesystem paths (relative or absolute, with `/` or `\`) are converted
///   to `file://` URIs using `base_dir` when relative.
pub fn resolve_mrl(arg: &str, base_dir: Option<&str>) -> String {
    if arg.contains("://") || arg.starts_with(':') {
        return arg.to_string();
    }
    path_to_file_uri(arg, base_dir).unwrap_or_else(|| arg.to_string())
}

fn path_to_file_uri(path: &str, base_dir: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }

    let normalized = path.replace('\\', "/");
    let full_path = if is_absolute_os2_or_posix_path(&normalized) {
        normalized
    } else if let Some(base) = base_dir {
        let base_norm = base.replace('\\', "/");
        let trimmed = base_norm.trim_end_matches('/');
        if trimmed.is_empty() {
            format!("/{normalized}")
        } else {
            format!("{trimmed}/{normalized}")
        }
    } else {
        return None;
    };

    let collapsed = collapse_dot_segments(&full_path);
    let mut uri = String::from("file://");
    if !collapsed.starts_with('/') {
        uri.push('/');
    }
    percent_encode_uri_path(&collapsed, &mut uri);
    Some(uri)
}

fn is_absolute_os2_or_posix_path(path: &str) -> bool {
    if path.starts_with('/') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'/'
}

fn collapse_dot_segments(path: &str) -> String {
    let bytes = path.as_bytes();
    let (prefix, rest) = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        (&path[..2], &path[2..])
    } else {
        ("", path)
    };

    let leading_slash = rest.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }

    let mut out = String::from(prefix);
    if leading_slash || !prefix.is_empty() {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    out
}

fn percent_encode_uri_path(path: &str, out: &mut String) {
    let bytes = path.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        let is_drive_colon = idx == 1 && b == b':' && bytes[0].is_ascii_alphabetic();
        let unreserved = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/')
            || is_drive_colon;
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0F));
        }
    }
}

const fn hex_upper(nibble: u8) -> char {
    match nibble & 0x0F {
        0..=9 => (b'0' + (nibble & 0x0F)) as char,
        v => (b'A' + (v - 10)) as char,
    }
}

/// Configuration variable container backing `var_InheritBool` lookups in `system_Configure`.
#[derive(Debug, Default, Clone)]
pub struct Os2VarStore {
    vars: std::collections::HashMap<String, VlcValue>,
}

impl Os2VarStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_bool(&mut self, name: &str, val: bool) {
        self.vars.insert(name.to_string(), VlcValue::Bool(val));
    }

    pub fn inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }
}

/// Log severity matching `msg_Dbg`, `msg_Info`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Error,
}

/// Log entry emitted by `system_Configure` / `IPCHelperThread`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogRecord {
    pub level: LogLevel,
    pub message: String,
}

impl fmt::Display for LogRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tag = match self.level {
            LogLevel::Debug => "dbg",
            LogLevel::Info => "info",
            LogLevel::Error => "err",
        };
        write!(f, "[{tag}] {}", self.message)
    }
}

/// Result of `system_configure`, detailing priority elevation and single-instance state.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OneInstanceOutcome {
    /// One-instance mode was not enabled.
    Disabled,
    /// Named pipe creation failed; VLC continues normally.
    PipeCreationFailed,
    /// Helper thread creation failed; VLC continues without IPC listener.
    HelperThreadFailed,
    /// This process is the first instance and owns the IPC server pipe.
    FirstInstanceServer {
        pipe_handle: u32,
        tid_first: u64,
        tid_helper: u64,
    },
    /// Another instance was running; arguments were sent and this process should exit(0).
    DispatchedToExistingInstance {
        command: IpcCommand,
        sent_args: Vec<String>,
        should_exit: bool,
    },
}

/// Combined outcome returned by [`Os2Specific::system_configure`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigureOutcome {
    pub priority_requested: bool,
    pub priority_raised: bool,
    pub one_instance: OneInstanceOutcome,
}

/// Abstraction over OS/2 system & named-pipe APIs (`Dos*`, `_gettid`, `_beginthread`).
pub trait Os2Environment {
    fn current_tid(&self) -> u64;
    fn current_dir(&self) -> Option<&str>;
    fn set_priority(&mut self, scope: u32, class: u32, delta: i32, pid: u32) -> VlcResult<()>;
    fn open_pipe(&mut self, pipe_name: &str) -> Result<u32, PipeOpenError>;
    fn wait_pipe(&mut self, pipe_name: &str) -> VlcResult<()>;
    fn create_named_pipe(
        &mut self,
        pipe_name: &str,
        out_buf: usize,
        in_buf: usize,
    ) -> VlcResult<u32>;
    fn connect_pipe(&mut self, handle: u32) -> VlcResult<()>;
    fn disconnect_pipe(&mut self, handle: u32) -> VlcResult<()>;
    fn read_pipe(&mut self, handle: u32) -> VlcResult<Vec<u8>>;
    fn write_pipe(&mut self, handle: u32, bytes: &[u8]) -> VlcResult<usize>;
    fn close_pipe(&mut self, handle: u32) -> VlcResult<()>;
    fn spawn_helper_thread(&mut self, stack_size: usize) -> VlcResult<u64>;
    fn wait_thread(&mut self, tid: u64) -> VlcResult<()>;
}

/// Error codes returned when attempting to open an existing OS/2 named pipe.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PipeOpenError {
    NotFound,
    Busy,
    AccessDenied,
}

/// Deterministic in-memory implementation of [`Os2Environment`] for host testing
/// and simulation without OS/2 syscalls.
#[derive(Debug, Clone)]
pub struct MemoryOs2Environment {
    pub tid: u64,
    pub next_helper_tid: u64,
    pub cwd: Option<String>,
    pub allow_priority_raise: bool,
    pub allow_create_pipe: bool,
    pub allow_spawn_thread: bool,
    pub pipe_exists: bool,
    pub pipe_busy_retries: usize,
    pub next_handle: u32,
    pub active_pipe_name: Option<String>,
    pub server_handle: Option<u32>,
    pub incoming_messages: VecDeque<Vec<u8>>,
    pub sent_messages: Vec<Vec<u8>>,
    pub priority_calls: Vec<(u32, u32, i32, u32)>,
    pub helper_waited_tids: Vec<u64>,
    pub closed_handles: Vec<u32>,
}

impl Default for MemoryOs2Environment {
    fn default() -> Self {
        Self {
            tid: 1,
            next_helper_tid: 2,
            cwd: Some("C:\\Users\\vlc".to_string()),
            allow_priority_raise: true,
            allow_create_pipe: true,
            allow_spawn_thread: true,
            pipe_exists: false,
            pipe_busy_retries: 0,
            next_handle: 10,
            active_pipe_name: None,
            server_handle: None,
            incoming_messages: VecDeque::new(),
            sent_messages: Vec::new(),
            priority_calls: Vec::new(),
            helper_waited_tids: Vec::new(),
            closed_handles: Vec::new(),
        }
    }
}

impl Os2Environment for MemoryOs2Environment {
    fn current_tid(&self) -> u64 {
        self.tid
    }

    fn current_dir(&self) -> Option<&str> {
        self.cwd.as_deref()
    }

    fn set_priority(&mut self, scope: u32, class: u32, delta: i32, pid: u32) -> VlcResult<()> {
        self.priority_calls.push((scope, class, delta, pid));
        if self.allow_priority_raise {
            Ok(())
        } else {
            Err(VlcError::Generic("DosSetPriority denied".into()))
        }
    }

    fn open_pipe(&mut self, pipe_name: &str) -> Result<u32, PipeOpenError> {
        if self.pipe_busy_retries > 0 {
            self.pipe_busy_retries -= 1;
            return Err(PipeOpenError::Busy);
        }
        if !self.pipe_exists {
            return Err(PipeOpenError::NotFound);
        }
        let handle = self.next_handle;
        self.next_handle += 1;
        self.active_pipe_name = Some(pipe_name.to_string());
        Ok(handle)
    }

    fn wait_pipe(&mut self, _pipe_name: &str) -> VlcResult<()> {
        Ok(())
    }

    fn create_named_pipe(
        &mut self,
        pipe_name: &str,
        _out_buf: usize,
        _in_buf: usize,
    ) -> VlcResult<u32> {
        if !self.allow_create_pipe {
            return Err(VlcError::Io("DosCreateNPipe failed".into()));
        }
        let handle = self.next_handle;
        self.next_handle += 1;
        self.pipe_exists = true;
        self.active_pipe_name = Some(pipe_name.to_string());
        self.server_handle = Some(handle);
        Ok(handle)
    }

    fn connect_pipe(&mut self, handle: u32) -> VlcResult<()> {
        if self.server_handle == Some(handle) {
            Ok(())
        } else {
            Err(VlcError::InvalidArg("invalid server pipe handle".into()))
        }
    }

    fn disconnect_pipe(&mut self, handle: u32) -> VlcResult<()> {
        if self.server_handle == Some(handle) {
            Ok(())
        } else {
            Err(VlcError::InvalidArg("invalid server pipe handle".into()))
        }
    }

    fn read_pipe(&mut self, handle: u32) -> VlcResult<Vec<u8>> {
        if self.server_handle != Some(handle) {
            return Err(VlcError::InvalidArg("invalid server pipe handle".into()));
        }
        self.incoming_messages.pop_front().ok_or(VlcError::Eof)
    }

    fn write_pipe(&mut self, _handle: u32, bytes: &[u8]) -> VlcResult<usize> {
        let copy = bytes.to_vec();
        self.sent_messages.push(copy.clone());
        self.incoming_messages.push_back(copy);
        Ok(bytes.len())
    }

    fn close_pipe(&mut self, handle: u32) -> VlcResult<()> {
        self.closed_handles.push(handle);
        if self.server_handle == Some(handle) {
            self.server_handle = None;
            self.pipe_exists = false;
        }
        Ok(())
    }

    fn spawn_helper_thread(&mut self, _stack_size: usize) -> VlcResult<u64> {
        if !self.allow_spawn_thread {
            return Err(VlcError::Generic("_beginthread failed".into()));
        }
        let tid = self.next_helper_tid;
        self.next_helper_tid += 1;
        Ok(tid)
    }

    fn wait_thread(&mut self, tid: u64) -> VlcResult<()> {
        self.helper_waited_tids.push(tid);
        Ok(())
    }
}

/// Pure-Rust state mirroring the static globals and lifecycle of `src/os2/specific.c`.
#[derive(Debug, Default, Clone)]
pub struct Os2Specific {
    /// Mirrors `_fmode_bin = 1` set in `system_Init`.
    pub fmode_bin: bool,
    /// Mirrors `setmode(fileno(stdin), O_BINARY)` when `!isatty(fileno(stdin))`.
    pub stdin_binary_mode: bool,
    /// Mirrors `static HPIPE hpipeIPC`.
    pub hpipe_ipc: Option<u32>,
    /// Mirrors `static int tidIPCFirst`.
    pub tid_ipc_first: Option<u64>,
    /// Mirrors `static int tidIPCHelper`.
    pub tid_ipc_helper: Option<u64>,
    /// Main playlist updated by `IPCHelperThread`.
    pub playlist: Os2Playlist,
    /// Diagnostic messages emitted via `msg_Dbg` / `msg_Info` / `msg_Err`.
    pub logs: Vec<LogRecord>,
}

impl Os2Specific {
    pub fn new() -> Self {
        Self::default()
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogRecord {
            level,
            message: message.into(),
        });
    }

    /// Mirrors `system_Init()` in `src/os2/specific.c`.
    pub fn system_init(&mut self, stdin_is_tty: bool) {
        self.fmode_bin = true;
        if !stdin_is_tty {
            self.stdin_binary_mode = true;
        }
    }

    /// Mirrors `system_Configure()` in `src/os2/specific.c`.
    pub fn system_configure(
        &mut self,
        vars: &Os2VarStore,
        argv: &[&str],
        env: &mut impl Os2Environment,
    ) -> VlcResult<ConfigureOutcome> {
        let priority_requested = vars.inherit_bool("high-priority");
        let mut priority_raised = false;

        if priority_requested {
            if env
                .set_priority(PRTYS_PROCESS, PRTYC_REGULAR, PRTYD_MAXIMUM, 0)
                .is_ok()
            {
                self.log(LogLevel::Debug, "raised process priority");
                priority_raised = true;
            } else {
                self.log(LogLevel::Debug, "could not raise process priority");
            }
        }

        let one_instance_enabled = vars.inherit_bool("one-instance")
            || (vars.inherit_bool("one-instance-when-started-from-file")
                && vars.inherit_bool("started-from-file"));

        if !one_instance_enabled {
            return Ok(ConfigureOutcome {
                priority_requested,
                priority_raised,
                one_instance: OneInstanceOutcome::Disabled,
            });
        }

        self.log(LogLevel::Info, "one instance mode ENABLED");

        let client_pipe = loop {
            match env.open_pipe(VLC_IPC_PIPE) {
                Ok(handle) => break Some(handle),
                Err(PipeOpenError::Busy) => {
                    let _ = env.wait_pipe(VLC_IPC_PIPE);
                }
                Err(PipeOpenError::NotFound | PipeOpenError::AccessDenied) => break None,
            }
        };

        let one_instance = match client_pipe {
            None => {
                let Ok(server_handle) = env.create_named_pipe(
                    VLC_IPC_PIPE,
                    IPC_PIPE_OUTBUF_SIZE,
                    IPC_PIPE_INBUF_SIZE,
                ) else {
                    self.log(
                        LogLevel::Error,
                        "one instance mode DISABLED (a named pipe couldn't be created)",
                    );
                    return Ok(ConfigureOutcome {
                        priority_requested,
                        priority_raised,
                        one_instance: OneInstanceOutcome::PipeCreationFailed,
                    });
                };

                self.hpipe_ipc = Some(server_handle);
                let tid_first = env.current_tid();
                self.tid_ipc_first = Some(tid_first);

                match env.spawn_helper_thread(IPC_HELPER_STACK_SIZE) {
                    Ok(tid_helper) => {
                        self.tid_ipc_helper = Some(tid_helper);
                        OneInstanceOutcome::FirstInstanceServer {
                            pipe_handle: server_handle,
                            tid_first,
                            tid_helper,
                        }
                    }
                    Err(_) => {
                        self.log(
                            LogLevel::Error,
                            "one instance mode DISABLED (IPC helper thread couldn't be created)",
                        );
                        self.tid_ipc_first = None;
                        self.tid_ipc_helper = None;
                        OneInstanceOutcome::HelperThreadFailed
                    }
                }
            }
            Some(hpipe) => {
                let cmd = if vars.inherit_bool("playlist-enqueue") {
                    IpcCommand::Enqueue
                } else {
                    IpcCommand::Go
                };

                let base_dir = env.current_dir().map(str::to_string);
                let resolved_args: Vec<String> = argv
                    .iter()
                    .map(|arg| resolve_mrl(arg, base_dir.as_deref()))
                    .collect();

                let msg = match cmd {
                    IpcCommand::Enqueue => IpcMessage::Enqueue(resolved_args.clone()),
                    IpcCommand::Go => IpcMessage::Go(resolved_args.clone()),
                    IpcCommand::Quit => IpcMessage::Quit,
                };

                let encoded = msg.encode()?;
                env.write_pipe(hpipe, &encoded)?;
                env.close_pipe(hpipe)?;
                let _ = self.system_end(env)?;

                OneInstanceOutcome::DispatchedToExistingInstance {
                    command: cmd,
                    sent_args: resolved_args,
                    should_exit: true,
                }
            }
        };

        Ok(ConfigureOutcome {
            priority_requested,
            priority_raised,
            one_instance,
        })
    }

    /// Processes a single framed IPC payload in the same way as one iteration
    /// of `IPCHelperThread` in `src/os2/specific.c`.
    pub fn ipc_helper_process_message(&mut self, payload: &[u8]) -> VlcResult<IpcCommand> {
        let msg = IpcMessage::decode(payload)?;
        let cmd = msg.command();
        match msg {
            IpcMessage::Quit => Ok(IpcCommand::Quit),
            IpcMessage::Go(args) | IpcMessage::Enqueue(args) => {
                for (uri, play_now, opts) in parse_ipc_playlist_items(cmd, &args) {
                    self.playlist.add_to_playlist(&uri, play_now, &opts);
                }
                Ok(cmd)
            }
        }
    }

    /// Runs the `IPCHelperThread` message loop over `env` until `IPC_CMD_QUIT`
    /// is received or the pipe closes/reaches EOF, then cleans up server handles.
    pub fn ipc_helper_run_loop(&mut self, env: &mut impl Os2Environment) -> VlcResult<usize> {
        let handle = self
            .hpipe_ipc
            .ok_or_else(|| VlcError::NoObj)?;
        let mut processed = 0usize;

        loop {
            env.connect_pipe(handle)?;
            match env.read_pipe(handle) {
                Ok(payload) => {
                    let cmd = self.ipc_helper_process_message(&payload)?;
                    processed += 1;
                    let disconnected = env.disconnect_pipe(handle).is_err();
                    if cmd == IpcCommand::Quit || disconnected {
                        break;
                    }
                }
                Err(VlcError::Eof) => {
                    let _ = env.disconnect_pipe(handle);
                    break;
                }
                Err(e) => return Err(e),
            }
        }

        let _ = env.close_pipe(handle);
        self.hpipe_ipc = None;
        self.tid_ipc_first = None;
        self.tid_ipc_helper = None;
        Ok(processed)
    }

    /// Mirrors `system_End()` in `src/os2/specific.c`.
    ///
    /// Returns `Ok(true)` if this thread was `tidIPCFirst` and sent `IPC_CMD_QUIT`
    /// + waited for `tidIPCHelper`, or `Ok(false)` otherwise.
    pub fn system_end(&mut self, env: &mut impl Os2Environment) -> VlcResult<bool> {
        if self.tid_ipc_first != Some(env.current_tid()) {
            return Ok(false);
        }

        let mut retries = 0usize;
        let hpipe = loop {
            match env.open_pipe(VLC_IPC_PIPE) {
                Ok(handle) => break handle,
                Err(PipeOpenError::Busy) => {
                    let _ = env.wait_pipe(VLC_IPC_PIPE);
                }
                Err(PipeOpenError::NotFound | PipeOpenError::AccessDenied) => {
                    retries += 1;
                    if retries >= 16 {
                        return Err(VlcError::Timeout);
                    }
                }
            }
        };

        let quit_bytes = IpcMessage::Quit.encode()?;
        env.write_pipe(hpipe, &quit_bytes)?;
        env.close_pipe(hpipe)?;

        if let Some(tid_helper) = self.tid_ipc_helper {
            env.wait_thread(tid_helper)?;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_message_wire_roundtrip_and_quit() {
        let go_msg = IpcMessage::Go(vec![
            "file:///C:/media/clip%201.mkv".into(),
            ":sout=#dummy".into(),
            "https://example.com/stream.ts".into(),
        ]);
        let encoded = go_msg.encode().unwrap();
        let decoded = IpcMessage::decode(&encoded).unwrap();
        assert_eq!(decoded, go_msg);

        let quit_bytes = IpcMessage::Quit.encode().unwrap();
        assert_eq!(quit_bytes, IPC_CMD_QUIT.to_le_bytes());
        assert_eq!(IpcMessage::decode(&quit_bytes).unwrap(), IpcMessage::Quit);

        assert!(IpcCommand::from_raw(0x42).is_err());
    }

    #[test]
    fn ipc_playlist_grouping_matches_upstream_c_loop() {
        let args = vec![
            "file:///C:/a.mp4".into(),
            ":start-time=10".into(),
            ":no-audio".into(),
            "file:///C:/b.mp4".into(),
            ":rate=1.5".into(),
        ];

        let go_items = parse_ipc_playlist_items(IpcCommand::Go, &args);
        assert_eq!(go_items.len(), 2);
        assert_eq!(go_items[0].0, "file:///C:/a.mp4");
        assert!(go_items[0].1);
        assert_eq!(go_items[0].2, vec![":start-time=10", ":no-audio"]);
        assert_eq!(go_items[1].0, "file:///C:/b.mp4");
        assert!(!go_items[1].1);
        assert_eq!(go_items[1].2, vec![":rate=1.5"]);

        let enqueue_items = parse_ipc_playlist_items(IpcCommand::Enqueue, &args);
        assert!(!enqueue_items[0].1);
        assert!(!enqueue_items[1].1);
    }

    #[test]
    fn mrl_resolution_preserves_uris_and_options_and_converts_paths() {
        assert_eq!(
            resolve_mrl("https://example.org/v.mp4", Some("C:\\work")),
            "https://example.org/v.mp4"
        );
        assert_eq!(
            resolve_mrl(":avcodec-hw=none", Some("C:\\work")),
            ":avcodec-hw=none"
        );
        assert_eq!(
            resolve_mrl("sub\\my video.mkv", Some("C:\\work")),
            "file:///C:/work/sub/my%20video.mkv"
        );
        assert_eq!(
            resolve_mrl("D:\\clips\\..\\final.ts", None),
            "file:///D:/final.ts"
        );
    }

    #[test]
    fn one_instance_server_client_and_shutdown_lifecycle() {
        let mut env = MemoryOs2Environment::default();
        let mut first = Os2Specific::new();
        first.system_init(false);
        assert!(first.fmode_bin);
        assert!(first.stdin_binary_mode);

        let mut vars = Os2VarStore::new();
        vars.set_bool("high-priority", true);
        vars.set_bool("one-instance", true);

        let outcome1 = first.system_configure(&vars, &[], &mut env).unwrap();
        assert!(outcome1.priority_raised);
        assert!(matches!(
            outcome1.one_instance,
            OneInstanceOutcome::FirstInstanceServer { .. }
        ));
        assert_eq!(
            env.priority_calls,
            vec![(PRTYS_PROCESS, PRTYC_REGULAR, PRTYD_MAXIMUM, 0)]
        );

        // Second instance connects while first instance holds the pipe.
        env.tid = 99;
        vars.set_bool("playlist-enqueue", true);
        let mut second = Os2Specific::new();
        let outcome2 = second
            .system_configure(&vars, &["demo.mp4", ":loop"], &mut env)
            .unwrap();
        assert_eq!(
            outcome2.one_instance,
            OneInstanceOutcome::DispatchedToExistingInstance {
                command: IpcCommand::Enqueue,
                sent_args: vec![
                    "file:///C:/Users/vlc/demo.mp4".into(),
                    ":loop".into(),
                ],
                should_exit: true,
            }
        );

        // Switch back to first instance thread, signal end, and drain helper loop.
        env.tid = 1;
        assert!(first.system_end(&mut env).unwrap());
        let processed = first.ipc_helper_run_loop(&mut env).unwrap();
        assert_eq!(processed, 2);
        assert_eq!(first.playlist.entries.len(), 1);
        assert_eq!(
            first.playlist.entries[0].uri,
            "file:///C:/Users/vlc/demo.mp4"
        );
        assert!(!first.playlist.entries[0].play_now);
        assert_eq!(first.playlist.entries[0].options, vec![":loop"]);
        assert_eq!(first.playlist.entries[0].option_flags, VLC_INPUT_OPTION_TRUSTED);
        assert!(first.hpipe_ipc.is_none());
        assert!(first.tid_ipc_first.is_none());
        assert!(first.tid_ipc_helper.is_none());
    }
}
