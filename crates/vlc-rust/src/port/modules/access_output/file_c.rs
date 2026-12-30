//! Pure-Rust port of `videolan/vlc` `modules/access_output/file.c` (file stream output module).
//!
//! Upstream provenance:
//! - Source: `modules/access_output/file.c`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Eric Petit <titer@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Cursor, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-file-";

/// Option keys parsed by `config_ChainParse` (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["append", "format", "overwrite", "sync"];

/// Upstream module descriptor metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_DESCRIPTION: &str = "File stream output";
pub const MODULE_SHORTNAME: &str = "File";
pub const MODULE_CAPABILITY: &str = "sout access";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_ACO";
pub const MODULE_SHORTCUTS: &[&str] = &["file", "stream", "fd"];

/// Module configuration help strings.
pub const OVERWRITE_TEXT: &str = "Overwrite existing file";
pub const OVERWRITE_LONGTEXT: &str = "If the file already exists, it will be overwritten.";
pub const APPEND_TEXT: &str = "Append to file";
pub const APPEND_LONGTEXT: &str = "Append to file if it exists instead of replacing it.";
pub const FORMAT_TEXT: &str = "Format time and date";
pub const FORMAT_LONGTEXT: &str = "Perform ISO C time and date formatting on the file path";
pub const SYNC_TEXT: &str = "Synchronous writing";
pub const SYNC_LONGTEXT: &str = "Open the file with synchronous writing.";

/// Option defaults matching `add_bool(...)` in `vlc_module_begin()`.
pub const DEFAULT_OVERWRITE: bool = true;
pub const DEFAULT_APPEND: bool = false;
pub const DEFAULT_FORMAT: bool = false;
pub const DEFAULT_SYNC: bool = false;

/// Parsed configuration options for `file` access output (`sout-file-*`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct FileAccessConfig {
    pub overwrite: bool,
    pub append: bool,
    pub format: bool,
    pub sync: bool,
}

impl Default for FileAccessConfig {
    fn default() -> Self {
        Self {
            overwrite: DEFAULT_OVERWRITE,
            append: DEFAULT_APPEND,
            format: DEFAULT_FORMAT,
            sync: DEFAULT_SYNC,
        }
    }
}

impl FileAccessConfig {
    /// Populates `FileAccessConfig` from `sout-file-*` or bare option keys, matching
    /// `config_ChainParse` + `var_GetBool` / `var_InheritBool`.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(v) = lookup_bool(vars, "overwrite") {
            cfg.overwrite = v;
        }
        if let Some(v) = lookup_bool(vars, "append") {
            cfg.append = v;
        }
        if let Some(v) = lookup_bool(vars, "format") {
            cfg.format = v;
        }
        if let Some(v) = lookup_bool(vars, "sync") {
            cfg.sync = v;
        }
        cfg
    }
}

fn lookup_bool(vars: &HashMap<String, VlcValue>, option: &str) -> Option<bool> {
    let prefixed = format!("{SOUT_CFG_PREFIX}{option}");
    let val = vars.get(&prefixed).or_else(|| vars.get(option))?;
    match val {
        VlcValue::Bool(b) => Some(*b),
        VlcValue::Int(i) => Some(*i != 0),
        VlcValue::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// Access output control queries (`enum access_out_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutQuery {
    ControlsPace,
    CanSeek,
    Unsupported(i32),
}

/// Typed reply returned by [`FileAccessOut::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessOutControlValue {
    Bool(bool),
}

/// Target descriptor kind detected via `fstat` in `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TargetKind {
    /// Regular file or block device (`S_ISREG` / `S_ISBLK`): uses `Write` and supports `Seek`.
    RegularOrBlock,
    /// Socket (`S_ISSOCK`): uses `Send` and does not support `Seek`.
    Socket,
    /// Pipe, FIFO, stdout, or character stream: uses `WritePipe` and does not support `Seek`.
    PipeOrStream,
}

/// User response to the overwrite confirmation dialog (`vlc_dialog_wait_question`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum OverwriteDecision {
    /// Keep existing file (`0` / cancel).
    KeepExisting,
    /// Overwrite existing file (`1` / action1).
    Overwrite,
}

/// Backend abstraction for safe pure-Rust I/O targets (regular files, stdout, sockets, pipes,
/// or in-memory test targets).
pub trait AccessTarget: Send {
    fn target_kind(&self) -> TargetKind;
    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize>;
    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize>;
    fn seek_pos(&mut self, pos: u64) -> io::Result<u64>;
    fn seek_end(&mut self) -> io::Result<u64>;
    fn sync(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn flush_target(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Regular filesystem target backed by [`std::fs::File`].
#[derive(Debug)]
pub struct FileTarget {
    file: File,
    kind: TargetKind,
}

impl FileTarget {
    pub fn new(file: File, kind: TargetKind) -> Self {
        Self { file, kind }
    }

    pub fn inner(&self) -> &File {
        &self.file
    }

    pub fn inner_mut(&mut self) -> &mut File {
        &mut self.file
    }
}

impl AccessTarget for FileTarget {
    fn target_kind(&self) -> TargetKind {
        self.kind
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }

    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }

    fn seek_pos(&mut self, pos: u64) -> io::Result<u64> {
        self.file.seek(SeekFrom::Start(pos))
    }

    fn seek_end(&mut self) -> io::Result<u64> {
        self.file.seek(SeekFrom::End(0))
    }

    fn sync(&mut self) -> io::Result<()> {
        self.file.sync_all()
    }

    fn flush_target(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Standard output target (`psz_path == "-"` or `fd == 1`).
#[derive(Debug, Default)]
pub struct StdoutTarget;

impl AccessTarget for StdoutTarget {
    fn target_kind(&self) -> TargetKind {
        TargetKind::PipeOrStream
    }

    fn read_bytes(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cannot read from stdout target",
        ))
    }

    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize> {
        io::stdout().write(buf)
    }

    fn seek_pos(&mut self, _pos: u64) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "stdout target is not seekable",
        ))
    }

    fn seek_end(&mut self) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "stdout target is not seekable",
        ))
    }

    fn flush_target(&mut self) -> io::Result<()> {
        io::stdout().flush()
    }
}

/// Standard error target (`fd == 2`).
#[derive(Debug, Default)]
pub struct StderrTarget;

impl AccessTarget for StderrTarget {
    fn target_kind(&self) -> TargetKind {
        TargetKind::PipeOrStream
    }

    fn read_bytes(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cannot read from stderr target",
        ))
    }

    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize> {
        io::stderr().write(buf)
    }

    fn seek_pos(&mut self, _pos: u64) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "stderr target is not seekable",
        ))
    }

    fn seek_end(&mut self) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "stderr target is not seekable",
        ))
    }

    fn flush_target(&mut self) -> io::Result<()> {
        io::stderr().flush()
    }
}

/// In-memory seekable or stream target for deterministic tests and virtual sinks.
#[derive(Debug, Clone)]
pub struct MemoryTarget {
    cursor: Cursor<Vec<u8>>,
    kind: TargetKind,
    max_chunk: Option<usize>,
}

impl MemoryTarget {
    pub fn new(kind: TargetKind) -> Self {
        Self {
            cursor: Cursor::new(Vec::new()),
            kind,
            max_chunk: None,
        }
    }

    pub fn with_initial(data: Vec<u8>, kind: TargetKind) -> Self {
        Self {
            cursor: Cursor::new(data),
            kind,
            max_chunk: None,
        }
    }

    /// Limits bytes written per single `write_bytes` call to exercise partial-write loops.
    pub fn with_max_chunk(mut self, max_chunk: usize) -> Self {
        self.max_chunk = Some(max_chunk.max(1));
        self
    }

    pub fn data(&self) -> &[u8] {
        self.cursor.get_ref()
    }

    pub fn position(&self) -> u64 {
        self.cursor.position()
    }
}

impl AccessTarget for MemoryTarget {
    fn target_kind(&self) -> TargetKind {
        self.kind
    }

    fn read_bytes(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.cursor.read(buf)
    }

    fn write_bytes(&mut self, buf: &[u8]) -> io::Result<usize> {
        let limit = self.max_chunk.unwrap_or(buf.len()).min(buf.len());
        self.cursor.write(&buf[..limit])
    }

    fn seek_pos(&mut self, pos: u64) -> io::Result<u64> {
        if self.kind != TargetKind::RegularOrBlock {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "target is not seekable",
            ));
        }
        self.cursor.seek(SeekFrom::Start(pos))
    }

    fn seek_end(&mut self) -> io::Result<u64> {
        self.cursor.seek(SeekFrom::End(0))
    }
}

/// Active `file` stream access output instance (`sout_access_out_t` + `p_sys`).
pub struct FileAccessOut {
    access: String,
    path: String,
    resolved_path: String,
    config: FileAccessConfig,
    kind: TargetKind,
    target: Option<Box<dyn AccessTarget>>,
}

impl FileAccessOut {
    /// Opens an access output using default prompt behavior (never silently overwrites when
    /// `overwrite == false` unless confirmed). Matches `Open()` in `modules/access_output/file.c`.
    pub fn open(access: &str, path: &str, config: FileAccessConfig) -> VlcResult<Self> {
        Self::open_with_prompt(access, path, config, |_| OverwriteDecision::KeepExisting)
    }

    /// Opens an access output with an interactive overwrite confirmation callback matching
    /// `vlc_dialog_wait_question(..., _("Keep existing file"), _("Overwrite"), ...)`.
    pub fn open_with_prompt<F>(
        access: &str,
        path: &str,
        config: FileAccessConfig,
        mut prompt: F,
    ) -> VlcResult<Self>
    where
        F: FnMut(&str) -> OverwriteDecision,
    {
        if access == "fd" {
            let fd = parse_fd_str(path)?;
            let target: Box<dyn AccessTarget> = match fd {
                1 => Box::new(StdoutTarget),
                2 => Box::new(StderrTarget),
                _ => {
                    return Err(VlcError::Unsupported(format!(
                        "cannot duplicate arbitrary fd {fd} in safe pure Rust"
                    )));
                }
            };
            return Self::from_target(access, path, path, config, target);
        }

        if path == "-" {
            return Self::from_target(access, path, path, config, Box::new(StdoutTarget));
        }

        let resolved_path = if config.format {
            vlc_strftime(path)
        } else {
            path.to_owned()
        };

        let mut excl = !config.overwrite;
        let file = loop {
            let mut opts = OpenOptions::new();
            opts.read(true).write(true).create(true);
            if excl {
                opts.create_new(true);
            } else if !config.append {
                opts.truncate(true);
            }

            match opts.open(&resolved_path) {
                Ok(f) => break f,
                Err(err) => {
                    if config.overwrite || err.kind() != io::ErrorKind::AlreadyExists {
                        return Err(VlcError::Io(format!(
                            "cannot create {resolved_path}: {err}"
                        )));
                    }
                    excl = false;
                    if prompt(&resolved_path) != OverwriteDecision::Overwrite {
                        return Err(VlcError::Generic(format!(
                            "cannot create {resolved_path}: file exists"
                        )));
                    }
                }
            }
        };

        let meta = file
            .metadata()
            .map_err(|e| VlcError::Io(format!("write error: {e}")))?;
        let kind = if meta.file_type().is_file() {
            TargetKind::RegularOrBlock
        } else {
            TargetKind::PipeOrStream
        };

        let target: Box<dyn AccessTarget> = Box::new(FileTarget::new(file, kind));
        Self::from_target(access, path, &resolved_path, config, target)
    }

    /// Wraps an already-constructed [`AccessTarget`] (for unit testing or virtual sinks).
    /// Applies `append` seek-to-end just like `Open()` in `modules/access_output/file.c`.
    pub fn from_target(
        access: &str,
        path: &str,
        resolved_path: &str,
        config: FileAccessConfig,
        mut target: Box<dyn AccessTarget>,
    ) -> VlcResult<Self> {
        let kind = target.target_kind();
        if config.append && kind == TargetKind::RegularOrBlock {
            let _ = target.seek_end();
        }
        Ok(Self {
            access: access.to_owned(),
            path: path.to_owned(),
            resolved_path: resolved_path.to_owned(),
            config,
            kind,
            target: Some(target),
        })
    }

    /// Returns the access scheme string (`psz_access`).
    pub fn access(&self) -> &str {
        &self.access
    }

    /// Returns the original path argument (`psz_path`).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the formatted/resolved path (equal to `path` unless `format` was enabled).
    pub fn resolved_path(&self) -> &str {
        &self.resolved_path
    }

    /// Returns the active configuration.
    pub fn config(&self) -> FileAccessConfig {
        self.config
    }

    /// Returns the detected target kind (`RegularOrBlock`, `Socket`, or `PipeOrStream`).
    pub fn target_kind(&self) -> TargetKind {
        self.kind
    }

    /// Returns `true` if `Close()` has been called.
    pub fn is_closed(&self) -> bool {
        self.target.is_none()
    }

    /// Returns `true` if seeking is supported (`pf_seek != NULL`).
    pub fn can_seek(&self) -> bool {
        self.kind == TargetKind::RegularOrBlock
    }

    /// Returns `true` if this access output controls pace (`strcmp(psz_access, "stream") != 0`).
    pub fn can_control_pace(&self) -> bool {
        self.access != "stream"
    }

    /// Standard read on the underlying target (`Read` in `modules/access_output/file.c`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let target = self
            .target
            .as_deref_mut()
            .ok_or_else(|| VlcError::Io("file access output is closed".into()))?;
        loop {
            match target.read_bytes(buf) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(VlcError::Io(format!("cannot read: {e}"))),
            }
        }
    }

    /// Writes a chain of frames (`Write`, `WritePipe`, or `Send` depending on `target_kind`).
    /// Consumes the chain on both success and failure (mirroring `block_Release` / `block_ChainRelease`).
    pub fn write(&mut self, frames: Vec<VlcFrame>) -> VlcResult<usize> {
        let mut total = 0usize;
        for frame in frames {
            total += self.write_bytes(&frame.data)?;
        }
        Ok(total)
    }

    /// Writes a single `VlcFrame`.
    pub fn write_frame(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        self.write_bytes(&frame.data)
    }

    /// Writes raw bytes using the dispatch semantics of `Write`, `WritePipe`, or `Send`.
    pub fn write_bytes(&mut self, data: &[u8]) -> VlcResult<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let kind = self.kind;
        let sync = self.config.sync;
        let target = self
            .target
            .as_deref_mut()
            .ok_or_else(|| VlcError::Io("file access output is closed".into()))?;

        let mut offset = 0usize;
        while offset < data.len() {
            match target.write_bytes(&data[offset..]) {
                Ok(0) => {
                    return Err(VlcError::Io(match kind {
                        TargetKind::Socket => "cannot write: socket closed (0 bytes sent)".into(),
                        TargetKind::RegularOrBlock => "cannot write: wrote 0 bytes".into(),
                        TargetKind::PipeOrStream => "cannot write: pipe returned 0".into(),
                    }));
                }
                Ok(n) => {
                    offset += n;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(VlcError::Io(format!("cannot write: {e}"))),
            }
        }

        if sync {
            target
                .sync()
                .map_err(|e| VlcError::Io(format!("cannot sync: {e}")))?;
        }

        Ok(offset)
    }

    /// Seeks to `pos` from the beginning of the file (`Seek` in `modules/access_output/file.c`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<u64> {
        if !self.can_seek() {
            return Err(VlcError::Unsupported(
                "seek is not supported on non-regular targets".into(),
            ));
        }
        let target = self
            .target
            .as_deref_mut()
            .ok_or_else(|| VlcError::Io("file access output is closed".into()))?;
        target
            .seek_pos(pos)
            .map_err(|e| VlcError::Io(format!("cannot seek: {e}")))
    }

    /// Handles control queries (`Control` in `modules/access_output/file.c`).
    pub fn control(&self, query: AccessOutQuery) -> VlcResult<AccessOutControlValue> {
        match query {
            AccessOutQuery::ControlsPace => {
                Ok(AccessOutControlValue::Bool(self.can_control_pace()))
            }
            AccessOutQuery::CanSeek => Ok(AccessOutControlValue::Bool(self.can_seek())),
            AccessOutQuery::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "unsupported access_out control query: {code}"
            ))),
        }
    }

    /// Accesses the underlying target (if still open).
    pub fn target(&self) -> Option<&dyn AccessTarget> {
        self.target.as_deref()
    }

    /// Closes the output target (`Close` in `modules/access_output/file.c`).
    pub fn close(&mut self) -> VlcResult<()> {
        if let Some(mut target) = self.target.take() {
            target
                .flush_target()
                .map_err(|e| VlcError::Io(format!("cannot flush on close: {e}")))?;
            if self.config.sync {
                target
                    .sync()
                    .map_err(|e| VlcError::Io(format!("cannot sync on close: {e}")))?;
            }
        }
        Ok(())
    }
}

impl Drop for FileAccessOut {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Parses a file descriptor string using C `strtol(psz_path, &end, 0)` rules and checks
/// that the entire string was consumed (`!*p_access->psz_path || *end` fails), and `fd >= 0`.
pub fn parse_fd_str(input: &str) -> VlcResult<i32> {
    if input.is_empty() {
        return Err(VlcError::Generic("invalid file descriptor: empty".into()));
    }

    let bytes = input.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() && is_c_space(bytes[idx]) {
        idx += 1;
    }
    if idx >= bytes.len() {
        return Err(VlcError::Generic(format!(
            "invalid file descriptor: {input}"
        )));
    }

    let neg = match bytes[idx] {
        b'-' => {
            idx += 1;
            true
        }
        b'+' => {
            idx += 1;
            false
        }
        _ => false,
    };

    let (radix, prefix_len) = if idx + 1 < bytes.len()
        && bytes[idx] == b'0'
        && (bytes[idx + 1] == b'x' || bytes[idx + 1] == b'X')
    {
        if idx + 2 < bytes.len() && bytes[idx + 2].is_ascii_hexdigit() {
            (16u32, 2usize)
        } else {
            // `strtol("0x", &end, 0)` stops at 'x', leaving trailing characters.
            return Err(VlcError::Generic(format!(
                "invalid file descriptor: {input}"
            )));
        }
    } else if idx < bytes.len() && bytes[idx] == b'0' {
        (8u32, 0usize)
    } else {
        (10u32, 0usize)
    };

    idx += prefix_len;
    if idx >= bytes.len() {
        return Err(VlcError::Generic(format!(
            "invalid file descriptor: {input}"
        )));
    }

    let digits = &input[idx..];
    if !digits.bytes().all(|b| (b as char).is_digit(radix)) {
        return Err(VlcError::Generic(format!(
            "invalid file descriptor: {input}"
        )));
    }

    let parsed = i64::from_str_radix(digits, radix)
        .map_err(|_| VlcError::Generic(format!("invalid file descriptor: {input}")))?;
    let signed = if neg { -parsed } else { parsed };
    if signed < 0 || signed > i32::MAX as i64 {
        return Err(VlcError::Generic(format!(
            "cannot use file descriptor: {signed}"
        )));
    }
    Ok(signed as i32)
}

const fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Formats ISO C `strftime` placeholders in `pattern` using the current UTC system time
/// (`vlc_strftime` in `modules/access_output/file.c`).
pub fn vlc_strftime(pattern: &str) -> String {
    format_strftime(pattern, SystemTime::now())
}

/// Deterministic `strftime` formatting helper accepting an explicit `SystemTime`.
pub fn format_strftime(pattern: &str, time: SystemTime) -> String {
    let secs = match time.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    let dt = UtcDateTime::from_unix_secs(secs);

    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let Some(spec) = chars.next() else {
            out.push('%');
            break;
        };
        match spec {
            '%' => out.push('%'),
            'Y' => out.push_str(&format!("{:04}", dt.year)),
            'y' => out.push_str(&format!("{:02}", dt.year.rem_euclid(100))),
            'C' => out.push_str(&format!("{:02}", dt.year.div_euclid(100))),
            'm' => out.push_str(&format!("{:02}", dt.month)),
            'd' => out.push_str(&format!("{:02}", dt.day)),
            'e' => out.push_str(&format!("{:2}", dt.day)),
            'H' => out.push_str(&format!("{:02}", dt.hour)),
            'k' => out.push_str(&format!("{:2}", dt.hour)),
            'I' => {
                let h12 = match dt.hour % 12 {
                    0 => 12,
                    v => v,
                };
                out.push_str(&format!("{h12:02}"));
            }
            'l' => {
                let h12 = match dt.hour % 12 {
                    0 => 12,
                    v => v,
                };
                out.push_str(&format!("{h12:2}"));
            }
            'M' => out.push_str(&format!("{:02}", dt.minute)),
            'S' => out.push_str(&format!("{:02}", dt.second)),
            'p' => out.push_str(if dt.hour < 12 { "AM" } else { "PM" }),
            'P' => out.push_str(if dt.hour < 12 { "am" } else { "pm" }),
            'F' => out.push_str(&format!("{:04}-{:02}-{:02}", dt.year, dt.month, dt.day)),
            'T' => out.push_str(&format!("{:02}:{:02}:{:02}", dt.hour, dt.minute, dt.second)),
            'R' => out.push_str(&format!("{:02}:{:02}", dt.hour, dt.minute)),
            'D' => out.push_str(&format!(
                "{:02}/{:02}/{:02}",
                dt.month,
                dt.day,
                dt.year.rem_euclid(100)
            )),
            'j' => out.push_str(&format!("{:03}", dt.day_of_year)),
            'w' => out.push_str(&dt.weekday_sun0.to_string()),
            'u' => {
                let iso = if dt.weekday_sun0 == 0 {
                    7
                } else {
                    dt.weekday_sun0
                };
                out.push_str(&iso.to_string());
            }
            's' => out.push_str(&secs.to_string()),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'z' => out.push_str("+0000"),
            'Z' => out.push_str("UTC"),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct UtcDateTime {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    day_of_year: u32,
    weekday_sun0: u32,
}

impl UtcDateTime {
    fn from_unix_secs(secs: i64) -> Self {
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400) as u32;
        let hour = rem / 3600;
        let minute = (rem % 3600) / 60;
        let second = rem % 60;

        let (year, month, day) = civil_from_days(days);
        let weekday_sun0 = (days + 4).rem_euclid(7) as u32;
        let day_of_year = day_of_year(year, month, day);

        Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            day_of_year,
            weekday_sun0,
        }
    }
}

/// Howard Hinnant's civil-from-days algorithm (`1970-01-01` -> `days = 0`).
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u32, d as u32)
}

fn day_of_year(year: i32, month: u32, day: u32) -> u32 {
    const CUM_DAYS: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let leap_adj = if is_leap && month > 2 { 1 } else { 0 };
    CUM_DAYS[(month - 1) as usize] + day + leap_adj
}

/// Checks whether a path looks like an explicit stdout target (`"-"`).
pub fn is_stdout_path(path: &str) -> bool {
    path == "-"
}

/// Resolves a filesystem path for display/open diagnostics without mutating disk state.
pub fn resolve_output_path(path: &str, config: FileAccessConfig) -> PathBuf {
    if config.format && !is_stdout_path(path) {
        PathBuf::from(vlc_strftime(path))
    } else {
        Path::new(path).to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct TempFileGuard(PathBuf);

    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn config_parsing_and_fd_validation() {
        let mut vars = HashMap::new();
        vars.insert("sout-file-overwrite".into(), VlcValue::Bool(false));
        vars.insert("sout-file-append".into(), VlcValue::Bool(true));
        vars.insert("sout-file-format".into(), VlcValue::Bool(true));
        vars.insert("sout-file-sync".into(), VlcValue::Bool(true));

        let cfg = FileAccessConfig::from_vars(&vars);
        assert_eq!(
            cfg,
            FileAccessConfig {
                overwrite: false,
                append: true,
                format: true,
                sync: true,
            }
        );

        assert_eq!(parse_fd_str("1"), Ok(1));
        assert_eq!(parse_fd_str("0x10"), Ok(16));
        assert_eq!(parse_fd_str("010"), Ok(8));
        assert_eq!(parse_fd_str("  42"), Ok(42));
        assert!(parse_fd_str("").is_err());
        assert!(parse_fd_str("12abc").is_err());
        assert!(parse_fd_str("0x").is_err());
        assert!(parse_fd_str("-1").is_err());
    }

    #[test]
    fn partial_write_seek_read_and_control_dispatch() {
        let mem = MemoryTarget::new(TargetKind::RegularOrBlock).with_max_chunk(3);
        let mut ao = FileAccessOut::from_target(
            "file",
            "out.ts",
            "out.ts",
            FileAccessConfig::default(),
            Box::new(mem),
        )
        .unwrap();

        assert_eq!(
            ao.control(AccessOutQuery::ControlsPace),
            Ok(AccessOutControlValue::Bool(true))
        );
        assert_eq!(
            ao.control(AccessOutQuery::CanSeek),
            Ok(AccessOutControlValue::Bool(true))
        );

        let frames = vec![
            VlcFrame::new(b"hello ".to_vec()),
            VlcFrame::new(Vec::new()),
            VlcFrame::new(b"world!".to_vec()),
        ];
        assert_eq!(ao.write(frames), Ok(12));

        assert_eq!(ao.seek(6), Ok(6));
        let mut buf = [0u8; 6];
        assert_eq!(ao.read(&mut buf), Ok(6));
        assert_eq!(&buf, b"world!");

        // "stream" access disables pace control and pipe/socket targets disable seeking.
        let pipe = MemoryTarget::new(TargetKind::PipeOrStream);
        let mut stream_ao = FileAccessOut::from_target(
            "stream",
            "-",
            "-",
            FileAccessConfig::default(),
            Box::new(pipe),
        )
        .unwrap();
        assert_eq!(
            stream_ao.control(AccessOutQuery::ControlsPace),
            Ok(AccessOutControlValue::Bool(false))
        );
        assert_eq!(
            stream_ao.control(AccessOutQuery::CanSeek),
            Ok(AccessOutControlValue::Bool(false))
        );
        assert!(stream_ao.seek(0).is_err());
    }

    #[test]
    fn filesystem_open_overwrite_prompt_and_append() {
        let path = std::env::temp_dir().join(format!(
            "vlc_rust_access_out_file_test_{}.bin",
            std::process::id()
        ));
        let _guard = TempFileGuard(path.clone());
        let path_str = path.to_str().unwrap();

        // First creation succeeds and writes initial bytes.
        {
            let mut ao = FileAccessOut::open(
                "file",
                path_str,
                FileAccessConfig {
                    overwrite: false,
                    append: false,
                    format: false,
                    sync: false,
                },
            )
            .unwrap();
            assert_eq!(ao.write_bytes(b"ABCD"), Ok(4));
            ao.close().unwrap();
            assert!(ao.is_closed());
        }

        // Refusing overwrite on existing file fails.
        assert!(
            FileAccessOut::open_with_prompt(
                "file",
                path_str,
                FileAccessConfig {
                    overwrite: false,
                    ..Default::default()
                },
                |_| OverwriteDecision::KeepExisting,
            )
            .is_err()
        );

        // Confirming overwrite + append seeks to end and appends.
        {
            let mut ao = FileAccessOut::open_with_prompt(
                "file",
                path_str,
                FileAccessConfig {
                    overwrite: false,
                    append: true,
                    format: false,
                    sync: false,
                },
                |_| OverwriteDecision::Overwrite,
            )
            .unwrap();
            assert_eq!(ao.write_bytes(b"EF"), Ok(2));
            ao.close().unwrap();
        }

        let content = std::fs::read(&path).unwrap();
        assert_eq!(content, b"ABCDEF");
    }

    #[test]
    fn strftime_formatting_matches_iso_c_utc() {
        // 2024-02-29 14:05:09 UTC = 1709215509
        let t = UNIX_EPOCH + Duration::from_secs(1_709_215_509);
        assert_eq!(
            format_strftime("rec_%Y-%m-%d_%H-%M-%S_%j_%%.ts", t),
            "rec_2024-02-29_14-05-09_060_%.ts"
        );
        assert_eq!(format_strftime("%F %T %p %u", t), "2024-02-29 14:05:09 PM 4");
    }
}
