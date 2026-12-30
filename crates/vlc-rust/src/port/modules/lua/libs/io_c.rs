//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/io.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs/io.c` (upstream header comment: `misc.c`)
//! - Copyright (C) 2007-2018 the VideoLAN team
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   LGPL-2.1-or-later provenance preserved per MediaStrike port policy.
//!
//! Exposes the `vlc.io` Lua library primitives (`open`, `readdir`, `unlink`,
//! `mkdir`) and `io_file` handle operations (`read`, `write`, `seek`, `flush`,
//! `close`).

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::prelude::*;

/// Lua metatable name used for file handles opened via `vlc.io.open`.
pub const IO_FILE_METATABLE: &str = "io_file";

/// Default chunk size (`LUAL_BUFFERSIZE` equivalent) for buffered file reads.
pub const IO_READ_CHUNK_SIZE: usize = 8192;

/// Method names registered on the `io_file` metatable (`vlclua_io_file_reg`).
pub const VLCLUA_IO_FILE_METHODS: &[&str] = &["read", "write", "seek", "flush", "close"];

/// Function names registered on the `vlc.io` table (`vlclua_io_reg`).
pub const VLCLUA_IO_FUNCTIONS: &[&str] = &["mkdir", "open", "readdir", "unlink"];

/// Read format selector for `file:read(...)` (`vlclua_io_file_read`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoReadMode {
    /// Read up to `n` raw bytes (`file:read(n)`).
    Bytes(usize),
    /// Read next line without trailing `'\n'` (`"*l"`).
    Line,
    /// Scan next floating-point number (`"*n"`).
    Number,
    /// Read remaining bytes until EOF (`"*a"`).
    All,
}

impl IoReadMode {
    /// Parses a string format specifier matching `vlclua_io_file_read`.
    ///
    /// Upstream checks `*psz_mode == '*'` and dispatches on `psz_mode[1]`
    /// (`'l'`, `'n'`, `'a'`).
    pub fn parse(spec: &str) -> VlcResult<Self> {
        let bytes = spec.as_bytes();
        if bytes.first() != Some(&b'*') {
            return Err(VlcError::InvalidArg(format!(
                "Invalid file:read() format: {spec}"
            )));
        }
        match bytes.get(1) {
            Some(b'l') => Ok(Self::Line),
            Some(b'n') => Ok(Self::Number),
            Some(b'a') => Ok(Self::All),
            _ => Err(VlcError::InvalidArg(format!(
                "Invalid file:read() format: {spec}"
            ))),
        }
    }
}

/// Result value produced by `VlcLuaFile::read`.
#[derive(Debug, Clone, PartialEq)]
pub enum IoReadResult {
    /// Byte sequence returned by `Bytes(n)`, `Line`, or `All`.
    Bytes(Vec<u8>),
    /// Numeric value returned by `Number`.
    Number(f64),
}

/// Argument accepted by `VlcLuaFile::write` (`vlclua_io_file_write`).
#[derive(Debug, Clone, PartialEq)]
pub enum IoWriteArg<'a> {
    /// Numeric argument formatted as a Lua number.
    Number(f64),
    /// Raw byte/string argument written directly.
    Bytes(&'a [u8]),
}

impl<'a> IoWriteArg<'a> {
    /// Convenience constructor for string arguments.
    pub fn text(s: &'a str) -> Self {
        Self::Bytes(s.as_bytes())
    }
}

/// Seek origin for `file:seek([whence [, offset]])` (`vlclua_io_file_seek`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoSeekWhence {
    /// Seek from beginning of file (`"set"` / `SEEK_SET`).
    Set,
    /// Seek from end of file (`"end"` / `SEEK_END`).
    End,
    /// Seek from current logical position (`"cur"` / `SEEK_CUR`, default).
    Cur,
}

impl IoSeekWhence {
    /// Parses a Lua seek mode string matching `vlclua_io_file_seek`:
    /// `"set"` -> `Set`, `"end"` -> `End`, anything else -> `Cur`.
    pub fn parse(mode: &str) -> Self {
        match mode {
            "set" => Self::Set,
            "end" => Self::End,
            _ => Self::Cur,
        }
    }
}

/// Parsed C `fopen` mode flags for `vlc.io.open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcOpenMode {
    pub read: bool,
    pub write: bool,
    pub append: bool,
    pub create: bool,
    pub truncate: bool,
    pub create_new: bool,
}

impl VlcOpenMode {
    /// Parses a C `fopen` mode string (e.g. `"r"`, `"rb"`, `"r+"`, `"w"`,
    /// `"w+"`, `"a"`, `"a+"`, with optional `'b'`, `'t'`, `'x'`).
    pub fn parse(mode: &str) -> VlcResult<Self> {
        let mut chars = mode.chars();
        let base = chars.next().ok_or_else(|| {
            VlcError::InvalidArg("empty file open mode".to_string())
        })?;

        let mut plus = false;
        let mut excl = false;
        for ch in chars {
            match ch {
                '+' => plus = true,
                'x' => excl = true,
                'b' | 't' => {}
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid file open mode character '{other}' in {mode:?}"
                    )));
                }
            }
        }

        match base {
            'r' => Ok(Self {
                read: true,
                write: plus,
                append: false,
                create: false,
                truncate: false,
                create_new: false,
            }),
            'w' => Ok(Self {
                read: plus,
                write: true,
                append: false,
                create: !excl,
                truncate: !excl,
                create_new: excl,
            }),
            'a' => Ok(Self {
                read: plus,
                write: true,
                append: true,
                create: !excl,
                truncate: false,
                create_new: excl,
            }),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid file open mode: {mode:?}"
            ))),
        }
    }

    /// Converts parsed flags into `std::fs::OpenOptions`.
    pub fn to_open_options(self) -> OpenOptions {
        let mut opts = OpenOptions::new();
        opts.read(self.read)
            .write(self.write)
            .append(self.append)
            .create(self.create)
            .truncate(self.truncate)
            .create_new(self.create_new);
        opts
    }
}

/// Safe pure-Rust representation of a Lua `io_file` userdata (`FILE **`).
///
/// Tracks an internal read buffer so `read_line`, `read_number`, `read_chars`,
/// `write`, `seek`, and `tell` keep consistent logical stream offsets without
/// splitting ownership of the underlying `File`.
#[derive(Debug)]
pub struct VlcLuaFile {
    file: Option<File>,
    read_buf: Vec<u8>,
    read_pos: usize,
}

impl VlcLuaFile {
    /// Wraps an already-opened `std::fs::File`.
    pub fn from_file(file: File) -> Self {
        Self {
            file: Some(file),
            read_buf: Vec::new(),
            read_pos: 0,
        }
    }

    /// Opens a file like `vlclua_io_open` (`vlc.io.open(path [, mode])`).
    ///
    /// Returns `Ok(None)` if the OS open fails (matching upstream returning `0`
    /// values when `vlc_fopen` returns `NULL`), or `Err` if `mode` is invalid.
    pub fn open(path: impl AsRef<Path>, mode: Option<&str>) -> VlcResult<Option<Self>> {
        let mode_str = mode.unwrap_or("r");
        let parsed = VlcOpenMode::parse(mode_str)?;
        match parsed.to_open_options().open(path.as_ref()) {
            Ok(f) => Ok(Some(Self::from_file(f))),
            Err(_) => Ok(None),
        }
    }

    /// Returns `true` if the file handle is still open.
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }

    fn file_mut(&mut self) -> VlcResult<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("Attempt to use a closed file".to_string()))
    }

    fn buffered_unread_len(&self) -> usize {
        self.read_buf.len().saturating_sub(self.read_pos)
    }

    fn discard_read_buffer(&mut self) {
        self.read_buf.clear();
        self.read_pos = 0;
    }

    /// Synchronizes the OS file cursor back to the logical read position
    /// before performing a write or relative seek.
    fn sync_read_cursor(&mut self) -> VlcResult<()> {
        let unread = self.buffered_unread_len();
        if unread > 0 {
            let back = i64::try_from(unread)
                .map_err(|_| VlcError::Io("buffered offset overflow".to_string()))?;
            let f = self.file_mut()?;
            f.seek(SeekFrom::Current(-back))
                .map_err(|e| VlcError::Io(format!("Failed to seek: {e}")))?;
        }
        self.discard_read_buffer();
        Ok(())
    }

    fn fill_read_buffer(&mut self) -> VlcResult<bool> {
        if self.read_pos < self.read_buf.len() {
            return Ok(true);
        }
        self.read_buf.resize(IO_READ_CHUNK_SIZE, 0);
        self.read_pos = 0;
        let n = {
            let buf = &mut self.read_buf;
            let f = self
                .file
                .as_mut()
                .ok_or_else(|| VlcError::InvalidArg("Attempt to use a closed file".to_string()))?;
            f.read(buf)
                .map_err(|e| VlcError::Io(format!("read failed: {e}")))?
        };
        self.read_buf.truncate(n);
        Ok(n > 0)
    }

    fn read_next_byte(&mut self) -> VlcResult<Option<u8>> {
        if !self.fill_read_buffer()? {
            return Ok(None);
        }
        let b = self.read_buf[self.read_pos];
        self.read_pos += 1;
        Ok(Some(b))
    }

    fn peek_next_byte(&mut self) -> VlcResult<Option<u8>> {
        if !self.fill_read_buffer()? {
            return Ok(None);
        }
        Ok(Some(self.read_buf[self.read_pos]))
    }

    /// Pushes unconsumed bytes back to the front of the unread buffer so
    /// failed/partial token scans do not lose bytes from the logical stream.
    fn unread_bytes(&mut self, prefix: &[u8]) {
        if prefix.is_empty() {
            return;
        }
        if self.read_pos >= prefix.len() {
            self.read_pos -= prefix.len();
            self.read_buf[self.read_pos..self.read_pos + prefix.len()].copy_from_slice(prefix);
            return;
        }
        let mut combined = Vec::with_capacity(prefix.len() + self.buffered_unread_len());
        combined.extend_from_slice(prefix);
        combined.extend_from_slice(&self.read_buf[self.read_pos..]);
        self.read_buf = combined;
        self.read_pos = 0;
    }

    /// Ports `vlclua_io_file_read_line`: reads until `'\n'` or EOF and strips a
    /// single trailing `'\n'`. Returns `Ok(None)` at EOF.
    pub fn read_line(&mut self) -> VlcResult<Option<Vec<u8>>> {
        let _ = self.file_mut()?;
        let mut out = Vec::new();
        while let Some(b) = self.read_next_byte()? {
            if b == b'\n' {
                return Ok(Some(out));
            }
            out.push(b);
        }
        if out.is_empty() {
            Ok(None)
        } else {
            Ok(Some(out))
        }
    }

    /// Ports `vlclua_io_file_read_chars`: reads up to `len` bytes.
    ///
    /// Preserves upstream line 80 semantics:
    /// - `len == 0` returns `Ok(Some(Vec::new()))`.
    /// - `len > 0` returns `Ok(Some(bytes))` if at least 1 byte was read, or
    ///   `Ok(None)` at EOF.
    pub fn read_chars(&mut self, mut len: usize) -> VlcResult<Option<Vec<u8>>> {
        let _ = self.file_mut()?;
        if len == 0 {
            return Ok(Some(Vec::new()));
        }
        let mut out = Vec::new();
        while len > 0 {
            if !self.fill_read_buffer()? {
                break;
            }
            let avail = &self.read_buf[self.read_pos..];
            let take = avail.len().min(len);
            out.extend_from_slice(&avail[..take]);
            self.read_pos += take;
            len -= take;
        }
        if len == 0 || !out.is_empty() {
            Ok(Some(out))
        } else {
            Ok(None)
        }
    }

    /// Ports `vlclua_io_file_read_number` (`fscanf(p_file, "%lf", &num)`).
    ///
    /// Skips leading ASCII whitespace, parses a decimal floating-point prefix
    /// (with optional sign, fractional part, and exponent), and restores any
    /// trailing non-numeric bytes back onto the unread stream.
    pub fn read_number(&mut self) -> VlcResult<Option<f64>> {
        let _ = self.file_mut()?;

        // Skip leading whitespace just as `%lf` does.
        while let Some(b) = self.peek_next_byte()? {
            if b.is_ascii_whitespace() {
                let _ = self.read_next_byte()?;
            } else {
                break;
            }
        }

        let mut consumed = Vec::new();

        // Optional sign.
        if let Some(b @ (b'+' | b'-')) = self.peek_next_byte()? {
            consumed.push(b);
            let _ = self.read_next_byte()?;
        }

        // Integer digits.
        let mut has_digits = false;
        while let Some(b) = self.peek_next_byte()? {
            if b.is_ascii_digit() {
                has_digits = true;
                consumed.push(b);
                let _ = self.read_next_byte()?;
            } else {
                break;
            }
        }

        // Optional decimal point + fraction digits.
        if self.peek_next_byte()? == Some(b'.') {
            consumed.push(b'.');
            let _ = self.read_next_byte()?;
            while let Some(b) = self.peek_next_byte()? {
                if b.is_ascii_digit() {
                    has_digits = true;
                    consumed.push(b);
                    let _ = self.read_next_byte()?;
                } else {
                    break;
                }
            }
        }

        if !has_digits {
            self.unread_bytes(&consumed);
            return Ok(None);
        }

        // Optional exponent `[eE][+-]?[0-9]+`.
        if let Some(e @ (b'e' | b'E')) = self.peek_next_byte()? {
            let mut exp_buf = vec![e];
            let _ = self.read_next_byte()?;
            if let Some(sign @ (b'+' | b'-')) = self.peek_next_byte()? {
                exp_buf.push(sign);
                let _ = self.read_next_byte()?;
            }
            let mut has_exp_digits = false;
            while let Some(b) = self.peek_next_byte()? {
                if b.is_ascii_digit() {
                    has_exp_digits = true;
                    exp_buf.push(b);
                    let _ = self.read_next_byte()?;
                } else {
                    break;
                }
            }
            if has_exp_digits {
                consumed.extend_from_slice(&exp_buf);
            } else {
                self.unread_bytes(&exp_buf);
            }
        }

        let text = match std::str::from_utf8(&consumed) {
            Ok(s) => s,
            Err(_) => {
                self.unread_bytes(&consumed);
                return Ok(None);
            }
        };

        match text.parse::<f64>() {
            Ok(num) => Ok(Some(num)),
            Err(_) => {
                self.unread_bytes(&consumed);
                Ok(None)
            }
        }
    }

    /// Ports `vlclua_io_file_read`.
    pub fn read(&mut self, mode: IoReadMode) -> VlcResult<Option<IoReadResult>> {
        match mode {
            IoReadMode::Bytes(n) => Ok(self.read_chars(n)?.map(IoReadResult::Bytes)),
            IoReadMode::Line => Ok(self.read_line()?.map(IoReadResult::Bytes)),
            IoReadMode::Number => Ok(self.read_number()?.map(IoReadResult::Number)),
            IoReadMode::All => Ok(self.read_chars(usize::MAX)?.map(IoReadResult::Bytes)),
        }
    }

    /// Ports `vlclua_io_file_write`.
    ///
    /// Returns `true` if every argument wrote > 0 bytes without error (matching
    /// C `fprintf(...) > 0` and `fwrite(..., i_len, ...) > 0`).
    pub fn write(&mut self, args: &[IoWriteArg<'_>]) -> VlcResult<bool> {
        let _ = self.file_mut()?;
        self.sync_read_cursor()?;
        let f = self.file_mut()?;

        let mut success = true;
        for arg in args {
            let res = match arg {
                IoWriteArg::Number(n) => {
                    let formatted = format!("{n}");
                    !formatted.is_empty() && f.write_all(formatted.as_bytes()).is_ok()
                }
                IoWriteArg::Bytes(bytes) => {
                    !bytes.is_empty() && f.write_all(bytes).is_ok()
                }
            };
            success = success && res;
        }
        Ok(success)
    }

    /// Ports `vlclua_io_file_seek`.
    ///
    /// When `whence` is `None`, returns the current logical byte offset without
    /// moving the cursor. When `whence` is `Some(mode)`, seeks by
    /// `offset.unwrap_or(0)` and returns the new byte offset.
    pub fn seek(&mut self, whence: Option<IoSeekWhence>, offset: Option<i64>) -> VlcResult<u64> {
        let _ = self.file_mut()?;
        if let Some(mode) = whence {
            let off = offset.unwrap_or(0);
            match mode {
                IoSeekWhence::Set => {
                    self.discard_read_buffer();
                    let pos = u64::try_from(off)
                        .map_err(|_| VlcError::Io("Failed to seek".to_string()))?;
                    let f = self.file_mut()?;
                    f.seek(SeekFrom::Start(pos))
                        .map_err(|_| VlcError::Io("Failed to seek".to_string()))
                }
                IoSeekWhence::End => {
                    self.discard_read_buffer();
                    let f = self.file_mut()?;
                    f.seek(SeekFrom::End(off))
                        .map_err(|_| VlcError::Io("Failed to seek".to_string()))
                }
                IoSeekWhence::Cur => {
                    self.sync_read_cursor()?;
                    let f = self.file_mut()?;
                    f.seek(SeekFrom::Current(off))
                        .map_err(|_| VlcError::Io("Failed to seek".to_string()))
                }
            }
        } else {
            let unread = self.buffered_unread_len() as u64;
            let f = self.file_mut()?;
            let raw_pos = f
                .stream_position()
                .map_err(|e| VlcError::Io(format!("ftell failed: {e}")))?;
            Ok(raw_pos.saturating_sub(unread))
        }
    }

    /// Ports `vlclua_io_file_flush`.
    pub fn flush(&mut self) -> VlcResult<()> {
        let f = self.file_mut()?;
        f.flush()
            .map_err(|e| VlcError::Io(format!("flush failed: {e}")))
    }

    /// Ports `vlclua_io_file_close` (idempotent).
    pub fn close(&mut self) {
        if let Some(mut f) = self.file.take() {
            let _ = f.flush();
        }
        self.discard_read_buffer();
    }
}

impl Drop for VlcLuaFile {
    fn drop(&mut self) {
        self.close();
    }
}

/// Ports `vlclua_io_open`.
pub fn io_open(path: impl AsRef<Path>, mode: Option<&str>) -> VlcResult<Option<VlcLuaFile>> {
    VlcLuaFile::open(path, mode)
}

/// Ports `vlclua_io_readdir`: lists entry names in `path`.
///
/// Returns `Ok(None)` if `path` cannot be opened as a directory (matching
/// upstream `if (p_dir == NULL) return 0;`).
pub fn io_readdir(path: impl AsRef<Path>) -> VlcResult<Option<Vec<String>>> {
    let entries = match fs::read_dir(path.as_ref()) {
        Ok(rd) => rd,
        Err(_) => return Ok(None),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| VlcError::Io(format!("readdir failed: {e}")))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(Some(names))
}

/// Ports `vlclua_io_unlink`: deletes `path` and returns `(status, errno)`.
///
/// Returns `(0, 0)` on success, or `(-1, raw_os_error)` on failure.
pub fn io_unlink(path: impl AsRef<Path>) -> (i32, i32) {
    match fs::remove_file(path.as_ref()) {
        Ok(()) => (0, 0),
        Err(e) => (-1, e.raw_os_error().unwrap_or(1)),
    }
}

/// Parses a C `strtoul(s, NULL, 0)` mode string (supports octal `0...`,
/// hexadecimal `0x...`, and decimal digits).
pub fn parse_c_mode_strtoul(s: &str) -> u32 {
    let s = s.trim_start();
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    let (radix, digits) = if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        if hex.as_bytes().first().is_some_and(|b| b.is_ascii_hexdigit()) {
            (16, hex)
        } else {
            (10, rest)
        }
    } else if rest.starts_with('0') {
        (8, rest)
    } else {
        (10, rest)
    };

    let mut acc: u32 = 0;
    let mut any = false;
    for ch in digits.chars() {
        let Some(d) = ch.to_digit(radix) else {
            break;
        };
        any = true;
        acc = acc.wrapping_mul(radix).wrapping_add(d);
    }
    if !any {
        return 0;
    }
    if neg { acc.wrapping_neg() } else { acc }
}

/// Ports `vlclua_mkdir`: creates directory `path` with C mode string `mode`,
/// returning `(status, errno)` (`(0, 0)` on success, `(-1, raw_os_error)` on
/// failure).
pub fn io_mkdir(path: impl AsRef<Path>, mode: &str) -> (i32, i32) {
    let parsed_mode = parse_c_mode_strtoul(mode);
    match fs::create_dir(path.as_ref()) {
        Ok(()) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if parsed_mode != 0 {
                    let _ = fs::set_permissions(
                        path.as_ref(),
                        fs::Permissions::from_mode(parsed_mode),
                    );
                }
            }
            let _ = parsed_mode;
            (0, 0)
        }
        Err(e) => (-1, e.raw_os_error().unwrap_or(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn unique_test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mediastrike_vlc_lua_io_{}_{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn parses_read_seek_and_open_modes() {
        assert_eq!(IoReadMode::parse("*l").unwrap(), IoReadMode::Line);
        assert_eq!(IoReadMode::parse("*n").unwrap(), IoReadMode::Number);
        assert_eq!(IoReadMode::parse("*a").unwrap(), IoReadMode::All);
        assert!(IoReadMode::parse("l").is_err());
        assert!(IoReadMode::parse("*z").is_err());

        assert_eq!(IoSeekWhence::parse("set"), IoSeekWhence::Set);
        assert_eq!(IoSeekWhence::parse("end"), IoSeekWhence::End);
        assert_eq!(IoSeekWhence::parse("cur"), IoSeekWhence::Cur);
        assert_eq!(IoSeekWhence::parse("other"), IoSeekWhence::Cur);

        let rw = VlcOpenMode::parse("w+b").unwrap();
        assert!(rw.read && rw.write && rw.create && rw.truncate && !rw.append);
        assert!(VlcOpenMode::parse("").is_err());
        assert!(VlcOpenMode::parse("z").is_err());

        assert_eq!(parse_c_mode_strtoul("0755"), 0o755);
        assert_eq!(parse_c_mode_strtoul("0x1ed"), 0x1ed);
        assert_eq!(parse_c_mode_strtoul("493"), 493);
        assert_eq!(parse_c_mode_strtoul("invalid"), 0);
    }

    #[test]
    fn file_write_seek_read_and_close_lifecycle() {
        let dir = unique_test_dir("lifecycle");
        let file_path = dir.join("sample.txt");

        let mut f = io_open(&file_path, Some("w+"))
            .expect("valid mode")
            .expect("file opened");

        let wrote = f
            .write(&[
                IoWriteArg::text("hello\n"),
                IoWriteArg::Number(42.5),
                IoWriteArg::text("world"),
            ])
            .expect("write");
        assert!(wrote);
        f.flush().expect("flush");

        assert_eq!(f.seek(Some(IoSeekWhence::Set), Some(0)).unwrap(), 0);
        assert_eq!(
            f.read(IoReadMode::Line).unwrap(),
            Some(IoReadResult::Bytes(b"hello".to_vec()))
        );
        assert_eq!(
            f.read(IoReadMode::Number).unwrap(),
            Some(IoReadResult::Number(42.5))
        );
        // Trailing "world" must remain unconsumed after number scan.
        assert_eq!(
            f.read(IoReadMode::Bytes(0)).unwrap(),
            Some(IoReadResult::Bytes(Vec::new()))
        );
        assert_eq!(
            f.read(IoReadMode::All).unwrap(),
            Some(IoReadResult::Bytes(b"world".to_vec()))
        );
        // At EOF, *a and *l return None.
        assert_eq!(f.read(IoReadMode::All).unwrap(), None);
        assert_eq!(f.read(IoReadMode::Line).unwrap(), None);
        assert_eq!(f.seek(None, None).unwrap(), 15);

        f.close();
        f.close(); // Idempotent close.
        assert!(!f.is_open());
        assert!(f.read(IoReadMode::Line).is_err());
        assert!(f.write(&[IoWriteArg::text("x")]).is_err());
        assert!(f.seek(None, None).is_err());
        assert!(f.flush().is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_number_preserves_stream_on_non_numeric_input() {
        let dir = unique_test_dir("num_scan");
        let file_path = dir.join("num.txt");
        fs::write(&file_path, b"  -abc 1.25e2!").unwrap();

        let mut f = io_open(&file_path, None).unwrap().unwrap();
        assert_eq!(f.read(IoReadMode::Number).unwrap(), None);
        assert_eq!(
            f.read(IoReadMode::Bytes(5)).unwrap(),
            Some(IoReadResult::Bytes(b"-abc ".to_vec()))
        );
        assert_eq!(
            f.read(IoReadMode::Number).unwrap(),
            Some(IoReadResult::Number(125.0))
        );
        assert_eq!(
            f.read(IoReadMode::All).unwrap(),
            Some(IoReadResult::Bytes(b"!".to_vec()))
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mkdir_readdir_and_unlink_roundtrip() {
        let dir = unique_test_dir("dir_ops");
        let sub = dir.join("sub");
        let (mk_res, mk_err) = io_mkdir(&sub, "0755");
        assert_eq!((mk_res, mk_err), (0, 0));

        let fpath = sub.join("a.bin");
        fs::write(&fpath, b"123").unwrap();

        let entries = io_readdir(&sub).unwrap().expect("dir readable");
        assert_eq!(entries, vec!["a.bin".to_string()]);
        assert_eq!(io_readdir(dir.join("missing")).unwrap(), None);

        assert_eq!(io_unlink(&fpath), (0, 0));
        let (ul_res, ul_err) = io_unlink(&fpath);
        assert_eq!(ul_res, -1);
        assert_ne!(ul_err, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
