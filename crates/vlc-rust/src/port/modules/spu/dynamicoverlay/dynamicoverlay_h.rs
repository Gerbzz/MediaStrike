//! Pure-Rust port of `videolan/vlc` `modules/spu/dynamicoverlay/dynamicoverlay.h`.
//!
//! Original C header:
//! Copyright (C) 2008 VLC authors and VideoLAN
//! Author: Jean-Paul Saman <jpsaman@videolan.org>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Initial allocation size used when growing `OverlayBuffer` (matches `1024` in VLC).
pub const OVERLAY_BUFFER_INITIAL_CAP: usize = 1024;

/// Default alpha value for fully opaque styles (`STYLE_ALPHA_OPAQUE`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
/// Default alpha value for fully transparent styles (`STYLE_ALPHA_TRANSPARENT`).
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Style feature flags (`i_features`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_FULLY_SET: u16 = 0xFFFF;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u16 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u16 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u16 = 1 << 6;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;
pub const STYLE_HAS_WRAP_INFO: u16 = 1 << 9;
pub const STYLE_HAS_BLENDING_MODE: u16 = 1 << 10;

/// Style formatting flags (`i_style_flags`).
pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_OUTLINE: u16 = 1 << 2;
pub const STYLE_SHADOW: u16 = 1 << 3;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_STRIKEOUT: u16 = 1 << 6;
pub const STYLE_HALFWIDTH: u16 = 1 << 7;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_DOUBLEWIDTH: u16 = 1 << 9;
pub const STYLE_BLINK_FOREGROUND: u16 = 1 << 10;
pub const STYLE_BLINK_BACKGROUND: u16 = 1 << 11;

pub const STYLE_DEFAULT_FONT_SIZE: i32 = 20;
pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

/// Line breaking policy (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleWrapInfo {
    #[default]
    Default = 0,
    Char = 1,
    None = 2,
}

/// Text blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleBlendingMode {
    #[default]
    Default = 0,
    Transparent = 1,
}

/// Text formatting descriptor mirroring `text_style_t` from `vlc_text_style.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub features: u16,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub spacing: i32,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub outline_width: i32,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub shadow_width: i32,
    pub background_color: u32,
    pub background_alpha: u8,
    pub wrapinfo: StyleWrapInfo,
    pub blending_mode: StyleBlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            fontname: None,
            monofontname: None,
            features: STYLE_NO_DEFAULTS,
            style_flags: 0,
            font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
            font_size: STYLE_DEFAULT_FONT_SIZE,
            font_color: 0x00FF_FFFF,
            font_alpha: STYLE_ALPHA_OPAQUE,
            spacing: 0,
            outline_color: 0x0000_0000,
            outline_alpha: STYLE_ALPHA_OPAQUE,
            outline_width: 1,
            shadow_color: 0x0000_0000,
            shadow_alpha: STYLE_ALPHA_OPAQUE,
            shadow_width: 0,
            background_color: 0x0000_0000,
            background_alpha: STYLE_ALPHA_OPAQUE,
            wrapinfo: StyleWrapInfo::Default,
            blending_mode: StyleBlendingMode::Default,
        }
    }
}

/// Command and response ring/sliding buffer mirroring `buffer_t`.
///
/// Tracks an allocated backing `Vec<u8>` (`memory`), a read cursor `begin`,
/// and the active byte count `length`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OverlayBuffer {
    memory: Vec<u8>,
    begin: usize,
    length: usize,
}

impl OverlayBuffer {
    /// Creates an empty initialized buffer (`BufferInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the buffer to an empty state (`BufferInit`).
    pub fn init(&mut self) {
        self.memory.clear();
        self.begin = 0;
        self.length = 0;
    }

    /// Releases all backing storage (`BufferDestroy`).
    pub fn destroy(&mut self) {
        self.memory = Vec::new();
        self.begin = 0;
        self.length = 0;
    }

    /// Number of valid unread bytes stored in the buffer.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Returns `true` when no valid bytes are stored.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Total allocated buffer size in bytes (`i_size`).
    pub fn capacity(&self) -> usize {
        self.memory.len()
    }

    /// Returns the active unread byte slice (`[p_begin .. p_begin + i_length]`).
    pub fn as_bytes(&self) -> &[u8] {
        &self.memory[self.begin..self.begin + self.length]
    }

    /// Attempts to view the active unread bytes as UTF-8.
    pub fn as_str(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(self.as_bytes())
    }

    /// Appends `data` to the end of the buffer (`BufferAdd`).
    ///
    /// If trailing space is insufficient but total free capacity fits `data`,
    /// existing bytes are shifted to the front of `memory`; otherwise capacity
    /// grows in powers of two starting at `OVERLAY_BUFFER_INITIAL_CAP`.
    pub fn add(&mut self, data: &[u8]) -> VlcResult<()> {
        let len = data.len();
        if len == 0 {
            return Ok(());
        }

        let current_cap = self.memory.len();
        let trailing_free = current_cap.saturating_sub(self.begin + self.length);
        if trailing_free < len {
            if current_cap.saturating_sub(self.length) >= len {
                self.memory.copy_within(self.begin..self.begin + self.length, 0);
                self.begin = 0;
            } else {
                let needed = self
                    .length
                    .checked_add(len)
                    .ok_or(VlcError::NoMem)?;
                let mut new_size = OVERLAY_BUFFER_INITIAL_CAP;
                while new_size < needed {
                    new_size = new_size.checked_mul(2).ok_or(VlcError::NoMem)?;
                }
                let mut new_mem = vec![0u8; new_size];
                if self.length > 0 {
                    new_mem[..self.length]
                        .copy_from_slice(&self.memory[self.begin..self.begin + self.length]);
                }
                self.memory = new_mem;
                self.begin = 0;
            }
        }

        let write_start = self.begin + self.length;
        self.memory[write_start..write_start + len].copy_from_slice(data);
        self.length += len;
        Ok(())
    }

    /// Appends a string slice to the buffer.
    pub fn push_str(&mut self, s: &str) -> VlcResult<()> {
        self.add(s.as_bytes())
    }

    /// Formats and appends text to the buffer (`BufferPrintf`).
    pub fn push_fmt(&mut self, args: fmt::Arguments<'_>) -> VlcResult<()> {
        let formatted = fmt::format(args);
        self.add(formatted.as_bytes())
    }

    /// Consumes `len` bytes from the front of the buffer (`BufferDel`).
    pub fn del(&mut self, len: usize) -> VlcResult<()> {
        if len > self.length {
            return Err(VlcError::InvalidArg(format!(
                "cannot delete {len} bytes from buffer of length {}",
                self.length
            )));
        }
        self.length -= len;
        if self.length == 0 {
            self.begin = 0;
        } else {
            self.begin += len;
        }
        Ok(())
    }

    /// Skips leading ASCII whitespace and NUL bytes, returning the remaining slice
    /// starting at the next token, or `None` if no token bytes remain (`BufferGetToken`).
    pub fn get_token(&self) -> Option<&[u8]> {
        let slice = self.as_bytes();
        let offset = slice
            .iter()
            .position(|&b| !(b.is_ascii_whitespace() || b == 0))?;
        Some(&slice[offset..])
    }
}

/// Command parameter and result payload mirroring `commandparams_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandParams {
    pub id: usize,
    pub shmid: i32,
    pub fourcc: VlcFourcc,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: i32,
    pub fontstyle: TextStyle,
    pub visible: bool,
}

impl Default for CommandParams {
    fn default() -> Self {
        Self {
            id: 0,
            shmid: -1,
            fourcc: VlcFourcc::default(),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            alpha: i32::from(STYLE_ALPHA_OPAQUE),
            fontstyle: TextStyle::default(),
            visible: false,
        }
    }
}

/// Parses textual command arguments into `CommandParams` (`parser_func_t`).
pub type ParserFunc = fn(&str, &mut CommandParams) -> VlcResult<()>;

/// Executes a parsed command against the filter state (`execute_func_t`).
pub type ExecuteFunc = fn(&mut FilterSys, &CommandParams, &mut CommandParams) -> VlcResult<()>;

/// Serializes command execution results into an output buffer (`unparse_func_t`).
pub type UnparseFunc = fn(&CommandParams, &mut OverlayBuffer) -> VlcResult<()>;

/// Dynamic command descriptor mirroring `commanddesc_t`.
#[derive(Clone)]
pub struct CommandDesc {
    pub command: String,
    pub atomic: bool,
    pub parser: Option<ParserFunc>,
    pub execute: Option<ExecuteFunc>,
    pub unparse: Option<UnparseFunc>,
}

impl fmt::Debug for CommandDesc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandDesc")
            .field("command", &self.command)
            .field("atomic", &self.atomic)
            .field("has_parser", &self.parser.is_some())
            .field("has_execute", &self.execute.is_some())
            .field("has_unparse", &self.unparse.is_some())
            .finish()
    }
}

/// Static command descriptor mirroring `commanddesc_static_t`.
#[derive(Copy, Clone)]
pub struct CommandDescStatic {
    pub command: &'static str,
    pub atomic: bool,
    pub parser: Option<ParserFunc>,
    pub execute: Option<ExecuteFunc>,
    pub unparse: Option<UnparseFunc>,
}

impl From<&CommandDescStatic> for CommandDesc {
    fn from(src: &CommandDescStatic) -> Self {
        Self {
            command: src.command.to_owned(),
            atomic: src.atomic,
            parser: src.parser,
            execute: src.execute,
            unparse: src.unparse,
        }
    }
}

/// Queued command instance mirroring `command_t`.
#[derive(Debug, Clone)]
pub struct Command {
    pub command: Option<CommandDesc>,
    pub status: i32,
    pub params: CommandParams,
    pub results: CommandParams,
}

impl Default for Command {
    fn default() -> Self {
        Self {
            command: None,
            status: 0,
            params: CommandParams::default(),
            results: CommandParams::default(),
        }
    }
}

/// FIFO queue of overlay commands mirroring `queue_t`.
#[derive(Debug, Clone, Default)]
pub struct CommandQueue {
    items: VecDeque<Command>,
}

impl CommandQueue {
    /// Creates an empty command queue (`QueueInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Re-initializes the queue (`QueueInit`).
    pub fn init(&mut self) {
        self.items.clear();
    }

    /// Destroys all queued commands (`QueueDestroy`).
    pub fn destroy(&mut self) {
        self.items.clear();
    }

    /// Appends a command to the tail of the queue (`QueueEnqueue`).
    pub fn enqueue(&mut self, cmd: Command) {
        self.items.push_back(cmd);
    }

    /// Removes and returns the head command from the queue (`QueueDequeue`).
    pub fn dequeue(&mut self) -> Option<Command> {
        self.items.pop_front()
    }

    /// Moves all commands from `source` to the tail of `self` (`QueueTransfer`).
    pub fn transfer(&mut self, source: &mut CommandQueue) {
        if source.items.is_empty() {
            return;
        }
        self.items.append(&mut source.items);
    }

    /// Number of commands currently in the queue.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the queue contains no commands.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Discriminator for an overlay's active payload (`overlay_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OverlayType {
    #[default]
    Unset,
    Text,
    Picture,
}

/// Self-contained picture payload representing `picture_t *p_pic` in an overlay.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayPicture {
    pub fourcc: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub frame: VlcFrame,
}

/// Overlay payload union (`overlay_t::data`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum OverlayData {
    #[default]
    None,
    Text(String),
    Picture(OverlayPicture),
}

/// Dynamic overlay item descriptor mirroring `overlay_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlay {
    pub x: i32,
    pub y: i32,
    pub alpha: i32,
    pub active: bool,
    pub overlay_type: OverlayType,
    pub fontstyle: Option<TextStyle>,
    pub data: OverlayData,
}

impl Default for Overlay {
    fn default() -> Self {
        Self::create()
    }
}

impl Overlay {
    /// Allocates and initializes a default unset overlay (`OverlayCreate`).
    pub fn create() -> Self {
        Self {
            x: 0,
            y: 0,
            alpha: i32::from(STYLE_ALPHA_OPAQUE),
            active: false,
            overlay_type: OverlayType::Unset,
            fontstyle: None,
            data: OverlayData::None,
        }
    }

    /// Releases overlay payload resources and resets to unset state (`OverlayDestroy`).
    pub fn destroy(&mut self) {
        self.active = false;
        self.overlay_type = OverlayType::Unset;
        self.fontstyle = None;
        self.data = OverlayData::None;
    }

    /// Sets the overlay payload to text and updates its active type.
    pub fn set_text(&mut self, text: impl Into<String>, style: Option<TextStyle>) {
        self.overlay_type = OverlayType::Text;
        self.fontstyle = style;
        self.data = OverlayData::Text(text.into());
    }

    /// Sets the overlay payload to a picture and updates its active type.
    pub fn set_picture(&mut self, picture: OverlayPicture) {
        self.overlay_type = OverlayType::Picture;
        self.data = OverlayData::Picture(picture);
    }
}

/// Growable list of overlays mirroring `list_t` (`VLC_VECTOR(overlay_t *)`).
pub type OverlayList = Vec<Overlay>;

/// Dynamic overlay filter state mirroring `filter_sys_t`.
#[derive(Debug)]
pub struct FilterSys {
    pub input: OverlayBuffer,
    pub output: OverlayBuffer,
    pub input_fd: i32,
    pub output_fd: i32,
    pub input_file: Option<String>,
    pub output_file: Option<String>,
    pub commands: Vec<CommandDesc>,
    pub updated: bool,
    pub is_atomic: bool,
    pub atomic: CommandQueue,
    pub pending: CommandQueue,
    pub processed: CommandQueue,
    pub overlays: OverlayList,
    /// Protects `input_file` and `output_file` updates across threads.
    pub lock: Mutex<()>,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self::new()
    }
}

impl FilterSys {
    /// Constructs a new initialized `FilterSys` with closed descriptors (`-1`).
    pub fn new() -> Self {
        Self {
            input: OverlayBuffer::new(),
            output: OverlayBuffer::new(),
            input_fd: -1,
            output_fd: -1,
            input_file: None,
            output_file: None,
            commands: Vec::new(),
            updated: false,
            is_atomic: false,
            atomic: CommandQueue::new(),
            pending: CommandQueue::new(),
            processed: CommandQueue::new(),
            overlays: OverlayList::new(),
            lock: Mutex::new(()),
        }
    }

    /// Registers a single command descriptor into the filter (`RegisterCommand`).
    pub fn register_command(&mut self, desc: CommandDesc) {
        self.commands.push(desc);
    }

    /// Registers a slice of static command descriptors into the filter (`RegisterCommand`).
    pub fn register_commands(&mut self, descs: &[CommandDescStatic]) {
        self.commands.reserve(descs.len());
        for desc in descs {
            self.commands.push(CommandDesc::from(desc));
        }
    }

    /// Unregisters all command descriptors from the filter (`UnregisterCommand`).
    pub fn unregister_commands(&mut self) {
        self.commands.clear();
    }

    /// Looks up a registered command descriptor by exact command name.
    pub fn find_command(&self, name: &str) -> Option<&CommandDesc> {
        self.commands.iter().find(|cmd| cmd.command == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_add_del_token_and_compaction() {
        let mut buf = OverlayBuffer::new();
        assert!(buf.is_empty());
        assert_eq!(buf.get_token(), None);

        buf.push_str("  \0\tGenImage 1 2\n").unwrap();
        assert_eq!(buf.capacity(), OVERLAY_BUFFER_INITIAL_CAP);
        assert_eq!(buf.get_token(), Some(b"GenImage 1 2\n".as_slice()));

        buf.del(4).unwrap();
        assert_eq!(buf.as_bytes(), b"GenImage 1 2\n");

        // Deleting more than available must fail cleanly.
        let remaining = buf.len();
        assert!(matches!(buf.del(remaining + 1), Err(VlcError::InvalidArg(_))));

        // Deleting exact length resets cursor back to 0.
        buf.del(remaining).unwrap();
        assert!(buf.is_empty());

        // Growing past initial 1024-byte capacity doubles to 2048.
        let large = vec![b'A'; 1500];
        buf.add(&large).unwrap();
        assert_eq!(buf.len(), 1500);
        assert_eq!(buf.capacity(), 2048);

        // Consuming 1000 bytes leaves 500 at offset 1000; adding 1000 triggers
        // compaction without reallocating since 500 + 1000 <= 2048.
        buf.del(1000).unwrap();
        buf.add(&vec![b'B'; 1000]).unwrap();
        assert_eq!(buf.len(), 1500);
        assert_eq!(buf.capacity(), 2048);

        buf.destroy();
        assert!(buf.is_empty());
        assert_eq!(buf.capacity(), 0);
    }

    #[test]
    fn command_queue_fifo_and_transfer() {
        let mut pending = CommandQueue::new();
        let mut atomic = CommandQueue::new();

        for id in [10usize, 20] {
            let mut cmd = Command::default();
            cmd.params.id = id;
            atomic.enqueue(cmd);
        }

        let mut first = Command::default();
        first.params.id = 1;
        pending.enqueue(first);

        assert_eq!(pending.len(), 1);
        assert_eq!(atomic.len(), 2);

        pending.transfer(&mut atomic);
        assert!(atomic.is_empty());
        assert_eq!(pending.len(), 3);

        assert_eq!(pending.dequeue().unwrap().params.id, 1);
        assert_eq!(pending.dequeue().unwrap().params.id, 10);
        assert_eq!(pending.dequeue().unwrap().params.id, 20);
        assert!(pending.dequeue().is_none());
    }

    #[test]
    fn overlay_lifecycle_and_payload_transitions() {
        let mut ovl = Overlay::create();
        assert_eq!(ovl.overlay_type, OverlayType::Unset);
        assert_eq!(ovl.alpha, i32::from(STYLE_ALPHA_OPAQUE));
        assert!(!ovl.active);

        ovl.set_text("hello", Some(TextStyle::default()));
        ovl.active = true;
        assert_eq!(ovl.overlay_type, OverlayType::Text);
        assert!(matches!(ovl.data, OverlayData::Text(ref s) if s == "hello"));

        let pic = OverlayPicture {
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            width: 32,
            height: 16,
            frame: VlcFrame::new(vec![0u8; 32 * 16 * 4]),
        };
        ovl.set_picture(pic);
        assert_eq!(ovl.overlay_type, OverlayType::Picture);
        assert!(matches!(ovl.data, OverlayData::Picture(ref p) if p.width == 32 && p.height == 16));

        ovl.destroy();
        assert_eq!(ovl.overlay_type, OverlayType::Unset);
        assert!(!ovl.active);
        assert_eq!(ovl.data, OverlayData::None);
    }

    #[test]
    fn filter_sys_command_registration_and_execution() {
        fn parse_id(arg: &str, params: &mut CommandParams) -> VlcResult<()> {
            params.id = arg
                .trim()
                .parse::<usize>()
                .map_err(|_| VlcError::InvalidArg("invalid overlay id".into()))?;
            Ok(())
        }

        fn exec_activate(
            sys: &mut FilterSys,
            params: &CommandParams,
            results: &mut CommandParams,
        ) -> VlcResult<()> {
            let ovl = sys
                .overlays
                .get_mut(params.id)
                .ok_or_else(|| VlcError::NotFound("overlay id out of range".into()))?;
            ovl.active = true;
            sys.updated = true;
            results.id = params.id;
            results.visible = true;
            Ok(())
        }

        fn unparse_ok(results: &CommandParams, out: &mut OverlayBuffer) -> VlcResult<()> {
            out.push_fmt(format_args!("SUCCESS: {} {}\n", results.id, results.visible))
        }

        const DESCS: &[CommandDescStatic] = &[CommandDescStatic {
            command: "SetVisibility",
            atomic: true,
            parser: Some(parse_id),
            execute: Some(exec_activate),
            unparse: Some(unparse_ok),
        }];

        let mut sys = FilterSys::new();
        sys.overlays.push(Overlay::create());
        sys.register_commands(DESCS);

        let desc = sys.find_command("SetVisibility").cloned().unwrap();
        assert!(desc.atomic);

        let mut params = CommandParams::default();
        (desc.parser.unwrap())("0", &mut params).unwrap();

        let mut results = CommandParams::default();
        (desc.execute.unwrap())(&mut sys, &params, &mut results).unwrap();
        assert!(sys.updated);
        assert!(sys.overlays[0].active);

        let mut out = OverlayBuffer::new();
        (desc.unparse.unwrap())(&results, &mut out).unwrap();
        assert_eq!(out.as_str().unwrap(), "SUCCESS: 0 true\n");

        sys.unregister_commands();
        assert!(sys.find_command("SetVisibility").is_none());
    }
}
