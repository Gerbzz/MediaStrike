//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/win.c`.
//!
//! Windows-specific Lua console bindings (`win.console_init`, `win.console_wait`,
//! `win.console_read`, `win.console_write`) and UTF-8 Win32 console line reader.
//!
//! Upstream provenance: `modules/lua/libs/win.c`
//! Copyright (C) 2007-2012 the VideoLAN team
//! Authors: Antoine Cellerier <dionoea at videolan tod org>
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) as part of MediaStrike.

use std::collections::VecDeque;
use std::io::Write;

use crate::prelude::*;

/// Maximum line length for `ReadWin32` / `vlclua_console_read` (`MAX_LINE_LENGTH`).
pub const MAX_LINE_LENGTH: usize = 1024;

/// Win32 virtual-key constants filtered out by `ReadWin32`.
pub const VK_SHIFT: u16 = 0x10;
pub const VK_CONTROL: u16 = 0x11;
pub const VK_MENU: u16 = 0x12;
pub const VK_CAPITAL: u16 = 0x14;

/// Win32 `KEY_EVENT` record type discriminator.
pub const KEY_EVENT: u16 = 0x0001;

/// Win32 `WAIT_OBJECT_0` status value.
pub const WAIT_OBJECT_0: u32 = 0;

/// Win32 `INPUT_RECORD.Event.KeyEvent` representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEventRecord {
    pub key_down: bool,
    pub virtual_key_code: u16,
    pub ascii_char: u8,
    pub unicode_char: u16,
}

impl KeyEventRecord {
    /// Creates a key-down record from an ASCII byte.
    pub const fn from_ascii_down(ascii_char: u8) -> Self {
        Self {
            key_down: true,
            virtual_key_code: 0,
            ascii_char,
            unicode_char: ascii_char as u16,
        }
    }

    /// Creates a key-down record from a UTF-16 code unit (`WCHAR`).
    pub const fn from_unicode_down(unicode_char: u16) -> Self {
        let ascii_char = if unicode_char <= 0x7F {
            unicode_char as u8
        } else {
            0
        };
        Self {
            key_down: true,
            virtual_key_code: 0,
            ascii_char,
            unicode_char,
        }
    }
}

/// Win32 `INPUT_RECORD` abstraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Key(KeyEventRecord),
    Other(u16),
}

impl InputEvent {
    /// Returns the Win32 `EventType` discriminator.
    pub const fn event_type(&self) -> u16 {
        match self {
            Self::Key(_) => KEY_EVENT,
            Self::Other(ty) => *ty,
        }
    }
}

/// Opaque console input handle mirroring Win32 `HANDLE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConsoleHandle(pub usize);

/// Safe abstraction over Windows console I/O operations used by `win.c`.
pub trait ConsoleBackend {
    /// Allocates and attaches a console (`AllocConsole` + `freopen`).
    fn alloc_console(&mut self) -> VlcResult<()>;

    /// Acquires `STD_INPUT_HANDLE` (`GetStdHandle(STD_INPUT_HANDLE)`).
    fn get_console_handle(&self) -> VlcResult<ConsoleHandle>;

    /// Reads one `INPUT_RECORD` from the console (`ReadConsoleInput`).
    /// Returns `Ok(None)` when no more input records are available.
    fn read_console_input(&mut self, handle: ConsoleHandle) -> VlcResult<Option<InputEvent>>;

    /// Waits on the console handle (`WaitForSingleObject`), returning `true` on `WAIT_OBJECT_0`.
    fn wait_for_single_object(&mut self, handle: ConsoleHandle, timeout_ms: u32) -> VlcResult<bool>;

    /// Writes UTF-8 bytes to console standard output (`utf8_fprintf` / `putc` / `fputs`).
    fn write_stdout(&mut self, bytes: &[u8]) -> VlcResult<()>;
}

/// Deterministic in-memory console backend for testing and headless execution.
#[derive(Debug, Clone)]
pub struct MemoryConsoleBackend {
    pub handle: Option<ConsoleHandle>,
    pub console_allocated: bool,
    pub events: VecDeque<InputEvent>,
    pub stdout: Vec<u8>,
    pub wait_ready: Option<bool>,
}

impl Default for MemoryConsoleBackend {
    fn default() -> Self {
        Self {
            handle: Some(ConsoleHandle(1)),
            console_allocated: false,
            events: VecDeque::new(),
            stdout: Vec::new(),
            wait_ready: None,
        }
    }
}

impl MemoryConsoleBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_no_handle() -> Self {
        Self {
            handle: None,
            ..Self::default()
        }
    }

    pub fn push_event(&mut self, event: InputEvent) {
        self.events.push_back(event);
    }

    pub fn push_utf8_text(&mut self, text: &str) {
        for unit in text.encode_utf16() {
            self.events
                .push_back(InputEvent::Key(KeyEventRecord::from_unicode_down(unit)));
        }
    }

    pub fn stdout_str(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }
}

impl ConsoleBackend for MemoryConsoleBackend {
    fn alloc_console(&mut self) -> VlcResult<()> {
        self.console_allocated = true;
        if self.handle.is_none() {
            self.handle = Some(ConsoleHandle(1));
        }
        Ok(())
    }

    fn get_console_handle(&self) -> VlcResult<ConsoleHandle> {
        self.handle
            .ok_or_else(|| VlcError::NotFound("couldn't find user input handle".to_owned()))
    }

    fn read_console_input(&mut self, handle: ConsoleHandle) -> VlcResult<Option<InputEvent>> {
        if self.handle != Some(handle) {
            return Err(VlcError::InvalidArg("invalid console handle".to_owned()));
        }
        Ok(self.events.pop_front())
    }

    fn wait_for_single_object(&mut self, handle: ConsoleHandle, _timeout_ms: u32) -> VlcResult<bool> {
        if self.handle != Some(handle) {
            return Err(VlcError::InvalidArg("invalid console handle".to_owned()));
        }
        Ok(self.wait_ready.unwrap_or(!self.events.is_empty()))
    }

    fn write_stdout(&mut self, bytes: &[u8]) -> VlcResult<()> {
        self.stdout.extend_from_slice(bytes);
        Ok(())
    }
}

/// Safe standard-I/O console backend using `std::io`.
#[derive(Debug, Default)]
pub struct StdioConsoleBackend {
    pub allocated: bool,
    pub events: VecDeque<InputEvent>,
}

impl StdioConsoleBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ConsoleBackend for StdioConsoleBackend {
    fn alloc_console(&mut self) -> VlcResult<()> {
        self.allocated = true;
        Ok(())
    }

    fn get_console_handle(&self) -> VlcResult<ConsoleHandle> {
        Ok(ConsoleHandle(0))
    }

    fn read_console_input(&mut self, handle: ConsoleHandle) -> VlcResult<Option<InputEvent>> {
        if handle != ConsoleHandle(0) {
            return Err(VlcError::InvalidArg("invalid console handle".to_owned()));
        }
        Ok(self.events.pop_front())
    }

    fn wait_for_single_object(&mut self, handle: ConsoleHandle, _timeout_ms: u32) -> VlcResult<bool> {
        if handle != ConsoleHandle(0) {
            return Err(VlcError::InvalidArg("invalid console handle".to_owned()));
        }
        Ok(!self.events.is_empty())
    }

    fn write_stdout(&mut self, bytes: &[u8]) -> VlcResult<()> {
        let mut out = std::io::stdout().lock();
        out.write_all(bytes)
            .and_then(|()| out.flush())
            .map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Equivalent of `GetConsole(lua_State *L)` in `win.c`.
pub fn get_console(backend: &dyn ConsoleBackend) -> VlcResult<ConsoleHandle> {
    backend.get_console_handle()
}

/// Decodes a single UTF-16 `WCHAR` (`u16`) to UTF-8, matching `FromWide` on a 1-element string.
fn encode_wchar_to_utf8(wchar: u16, out: &mut [u8; 4]) -> usize {
    if wchar == 0 {
        return 0;
    }
    let ch = char::decode_utf16(std::iter::once(wchar))
        .next()
        .and_then(Result::ok)
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    ch.encode_utf8(out).len()
}

/// Pure-Rust port of `ReadWin32(HANDLE *hConsoleIn, unsigned char *p_buffer, int *pi_size)`.
///
/// Reads key-down events into `buffer` until a newline (`\n` or `\r`), `MAX_LINE_LENGTH - 4`
/// headroom limit, or input exhaustion (`Ok(None)`). Handles UTF-8 multi-byte backspace
/// deletion and echoes typed/deleted characters to `backend.write_stdout`.
pub fn read_win32(
    backend: &mut dyn ConsoleBackend,
    handle: ConsoleHandle,
    buffer: &mut Vec<u8>,
) -> VlcResult<bool> {
    // Prefer to fail early when there's not enough space to store a 4-byte UTF-8 character.
    // The function can be immediately called again without losing an input event.
    while buffer.len() < MAX_LINE_LENGTH - 4 {
        let Some(event) = backend.read_console_input(handle)? else {
            break;
        };

        let InputEvent::Key(key) = event else {
            continue;
        };

        if !key.key_down
            || key.virtual_key_code == VK_SHIFT
            || key.virtual_key_code == VK_CONTROL
            || key.virtual_key_code == VK_MENU
            || key.virtual_key_code == VK_CAPITAL
        {
            continue;
        }

        if key.ascii_char == b'\n' || key.ascii_char == b'\r' {
            backend.write_stdout(b"\n")?;
            buffer.push(b'\n');
            break;
        }

        match key.ascii_char {
            b'\x08' => {
                if buffer.is_empty() {
                    continue;
                }
                let last_idx = buffer.len() - 1;
                if buffer.len() > 1 && (buffer[last_idx] & 0xC0) == 0x80 {
                    // Roll back past UTF-8 continuation bytes (10xxxxxx) to the leading byte.
                    let mut pos = buffer.len() - 2;
                    let mut nb_bytes: u32 = 1;
                    while pos > 0 && (buffer[pos] & 0xC0) == 0x80 {
                        pos -= 1;
                        nb_bytes += 1;
                    }
                    if buffer[pos].leading_ones() != nb_bytes + 1 {
                        return Err(VlcError::Generic(
                            "invalid UTF-8 leading byte count during console backspace".to_owned(),
                        ));
                    }
                    buffer.truncate(pos);
                } else {
                    buffer.pop();
                }
                backend.write_stdout(b"\x08 \x08")?;
            }
            _ => {
                let mut utf8_buf = [0u8; 4];
                let input_size = encode_wchar_to_utf8(key.unicode_char, &mut utf8_buf);
                if buffer.len() + input_size > MAX_LINE_LENGTH {
                    return Ok(false);
                }
                let slice = &utf8_buf[..input_size];
                buffer.extend_from_slice(slice);
                backend.write_stdout(slice)?;
            }
        }
    }

    Ok(true)
}

/// Lua function entry (`luaL_Reg`).
#[derive(Clone, Copy)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: fn(&mut dyn ConsoleBackend, &[VlcValue]) -> VlcResult<Vec<VlcValue>>,
}

/// `vlclua_console_init(lua_State *L)`
pub fn vlclua_console_init(
    backend: &mut dyn ConsoleBackend,
    _args: &[VlcValue],
) -> VlcResult<Vec<VlcValue>> {
    backend.alloc_console()?;
    Ok(Vec::new())
}

/// `vlclua_console_wait(lua_State *L)`
pub fn vlclua_console_wait(
    backend: &mut dyn ConsoleBackend,
    args: &[VlcValue],
) -> VlcResult<Vec<VlcValue>> {
    let timeout_ms: u32 = match args.first() {
        None | Some(VlcValue::Void) => 0,
        Some(VlcValue::Int(v)) => (*v as i32) as u32,
        Some(VlcValue::Float(v)) => (*v as i32) as u32,
        Some(_) => {
            return Err(VlcError::InvalidArg(
                "win.console_wait usage: ([timeout_ms])".to_owned(),
            ));
        }
    };

    let handle = get_console(backend)?;
    let ready = backend.wait_for_single_object(handle, timeout_ms)?;
    Ok(vec![VlcValue::Bool(ready)])
}

/// `vlclua_console_read(lua_State *L)`
pub fn vlclua_console_read(
    backend: &mut dyn ConsoleBackend,
    _args: &[VlcValue],
) -> VlcResult<Vec<VlcValue>> {
    let handle = get_console(backend)?;
    let mut buffer = Vec::with_capacity(MAX_LINE_LENGTH + 1);
    read_win32(backend, handle, &mut buffer)?;
    let line = String::from_utf8(buffer)
        .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    Ok(vec![VlcValue::String(line)])
}

/// `vlclua_console_write(lua_State *L)`
pub fn vlclua_console_write(
    backend: &mut dyn ConsoleBackend,
    args: &[VlcValue],
) -> VlcResult<Vec<VlcValue>> {
    let Some(VlcValue::String(line)) = args.first() else {
        return Err(VlcError::InvalidArg(
            "win.console_write usage: (text)".to_owned(),
        ));
    };
    backend.write_stdout(line.as_bytes())?;
    Ok(Vec::new())
}

/// Registration table `vlclua_win_reg[]`.
pub const VLCLUA_WIN_REG: &[LuaRegEntry] = &[
    LuaRegEntry {
        name: "console_init",
        func: vlclua_console_init,
    },
    LuaRegEntry {
        name: "console_wait",
        func: vlclua_console_wait,
    },
    LuaRegEntry {
        name: "console_read",
        func: vlclua_console_read,
    },
    LuaRegEntry {
        name: "console_write",
        func: vlclua_console_write,
    },
];

/// Registers the `"win"` Lua library table (`luaopen_win`).
pub fn luaopen_win() -> (&'static str, &'static [LuaRegEntry]) {
    ("win", VLCLUA_WIN_REG)
}

/// Dispatches a named function in the `"win"` Lua table.
pub fn call_win_func(
    name: &str,
    backend: &mut dyn ConsoleBackend,
    args: &[VlcValue],
) -> VlcResult<Vec<VlcValue>> {
    let entry = VLCLUA_WIN_REG
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| VlcError::NotFound(format!("win.{name}")))?;
    (entry.func)(backend, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_win32_filters_modifiers_and_reads_line() {
        let mut backend = MemoryConsoleBackend::new();
        backend.push_event(InputEvent::Other(0x0002));
        backend.push_event(InputEvent::Key(KeyEventRecord {
            key_down: false,
            virtual_key_code: b'X' as u16,
            ascii_char: b'X',
            unicode_char: b'X' as u16,
        }));
        backend.push_event(InputEvent::Key(KeyEventRecord {
            key_down: true,
            virtual_key_code: VK_SHIFT,
            ascii_char: 0,
            unicode_char: 0,
        }));
        backend.push_event(InputEvent::Key(KeyEventRecord {
            key_down: true,
            virtual_key_code: VK_CONTROL,
            ascii_char: 0,
            unicode_char: 0,
        }));
        backend.push_utf8_text("hi");
        backend.push_event(InputEvent::Key(KeyEventRecord::from_ascii_down(b'\r')));

        let ret = vlclua_console_read(&mut backend, &[]).unwrap();
        assert_eq!(ret, vec![VlcValue::String("hi\n".to_owned())]);
        assert_eq!(backend.stdout_str(), "hi\n");
    }

    #[test]
    fn read_win32_backspace_erases_multibyte_utf8_and_handles_empty() {
        let mut backend = MemoryConsoleBackend::new();
        // Backspace on empty buffer should be a no-op.
        backend.push_event(InputEvent::Key(KeyEventRecord::from_ascii_down(b'\x08')));
        // Push "a€b", then two backspaces (erases 'b' and 3-byte '€'), then 'c\n'.
        backend.push_utf8_text("a€b");
        backend.push_event(InputEvent::Key(KeyEventRecord::from_ascii_down(b'\x08')));
        backend.push_event(InputEvent::Key(KeyEventRecord::from_ascii_down(b'\x08')));
        backend.push_utf8_text("c\n");

        let ret = vlclua_console_read(&mut backend, &[]).unwrap();
        assert_eq!(ret, vec![VlcValue::String("ac\n".to_owned())]);
        assert_eq!(backend.stdout_str(), "a€b\x08 \x08\x08 \x08c\n");
    }

    #[test]
    fn read_win32_respects_headroom_and_missing_handle() {
        let mut no_handle = MemoryConsoleBackend::with_no_handle();
        let err = vlclua_console_read(&mut no_handle, &[]).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));

        let mut backend = MemoryConsoleBackend::new();
        backend.push_utf8_text("abcdef");
        let handle = get_console(&backend).unwrap();
        let mut buf = vec![b'x'; MAX_LINE_LENGTH - 5];
        let ok = read_win32(&mut backend, handle, &mut buf).unwrap();
        assert!(ok);
        // Stops once buffer reaches MAX_LINE_LENGTH - 4, leaving remaining events unread.
        assert_eq!(buf.len(), MAX_LINE_LENGTH - 4);
        assert_eq!(backend.events.len(), 5);
    }

    #[test]
    fn lua_win_registry_init_wait_and_write() {
        let (table_name, entries) = luaopen_win();
        assert_eq!(table_name, "win");
        assert_eq!(entries.len(), 4);

        let mut backend = MemoryConsoleBackend::with_no_handle();
        assert!(call_win_func("console_init", &mut backend, &[]).is_ok());
        assert!(backend.console_allocated);

        let wait_false = call_win_func("console_wait", &mut backend, &[VlcValue::Int(0)]).unwrap();
        assert_eq!(wait_false, vec![VlcValue::Bool(false)]);

        backend.push_utf8_text("ok");
        let wait_true = call_win_func("console_wait", &mut backend, &[]).unwrap();
        assert_eq!(wait_true, vec![VlcValue::Bool(true)]);

        assert!(call_win_func("console_write", &mut backend, &[VlcValue::String("hello".into())]).is_ok());
        assert_eq!(backend.stdout_str(), "hello");

        let bad_write = call_win_func("console_write", &mut backend, &[VlcValue::Int(42)]);
        assert!(matches!(bad_write, Err(VlcError::InvalidArg(_))));
    }
}
