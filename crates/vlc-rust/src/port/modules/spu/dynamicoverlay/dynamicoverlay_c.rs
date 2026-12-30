//! Pure-Rust port of `videolan/vlc` `modules/spu/dynamicoverlay/dynamicoverlay.c`.
//!
//! Copyright (C) 2007 VLC authors and VideoLAN
//! Upstream author: Søren Bøg <avacore@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Read, Write};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module option labels matching upstream `dynamicoverlay.c`.
pub const INPUT_TEXT: &str = "Input FIFO";
pub const INPUT_LONGTEXT: &str = "FIFO which will be read for commands";
pub const OUTPUT_TEXT: &str = "Output FIFO";
pub const OUTPUT_LONGTEXT: &str = "FIFO which will be written to for responses";

/// Module metadata matching `vlc_module_begin ()` in `dynamicoverlay.c`.
pub const MODULE_DESCRIPTION: &str = "Dynamic video overlay";
pub const MODULE_SHORTNAME: &str = "Overlay";
pub const MODULE_SHORTCUT: &str = "overlay";
pub const SUBCAT_VIDEO_VFILTER: u32 = 203;

/// Configuration variable names and chain prefix.
pub const OPTION_PREFIX: &str = "overlay-";
pub const OPTION_OVERLAY_INPUT: &str = "overlay-input";
pub const OPTION_OVERLAY_OUTPUT: &str = "overlay-output";
pub const PPSZ_FILTER_OPTIONS: &[&str] = &["input", "output"];

/// Subpicture alignment flags (`vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;

/// VLC integer status codes returned over the dynamicoverlay response FIFO.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = i32::MIN;
pub const VLC_ENOMEM: i32 = -12;

/// Text style feature bits used by dynamicoverlay commands.
pub const STYLE_HAS_FONT_COLOR: u32 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u32 = 1 << 1;

/// Read chunk size used in `Filter()` when polling the input FIFO.
pub const INPUT_READ_CHUNK_SIZE: usize = 1024;

/// Module descriptor representation mirroring `vlc_module_begin ()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub subcategory: u32,
    pub shortcut: &'static str,
    pub input_option: &'static str,
    pub output_option: &'static str,
    pub filter_options: &'static [&'static str],
}

pub const DYNAMICOVERLAY_MODULE: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    shortname: MODULE_SHORTNAME,
    subcategory: SUBCAT_VIDEO_VFILTER,
    shortcut: MODULE_SHORTCUT,
    input_option: OPTION_OVERLAY_INPUT,
    output_option: OPTION_OVERLAY_OUTPUT,
    filter_options: PPSZ_FILTER_OPTIONS,
};

/// Command and response byte buffer (`buffer_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlayBuffer {
    memory: Vec<u8>,
    begin: usize,
}

impl OverlayBuffer {
    /// Initializes an empty buffer (`BufferInit`).
    pub fn init() -> Self {
        Self::default()
    }

    /// Clears and releases stored bytes (`BufferDestroy`).
    pub fn destroy(&mut self) {
        self.memory.clear();
        self.memory.shrink_to_fit();
        self.begin = 0;
    }

    /// Returns the active unread slice (`p_begin .. p_begin + i_length`).
    pub fn as_slice(&self) -> &[u8] {
        &self.memory[self.begin..]
    }

    /// Returns the active unread length (`i_length`).
    pub fn len(&self) -> usize {
        self.memory.len().saturating_sub(self.begin)
    }

    /// Returns `true` when there are no unread bytes.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Appends raw bytes to the buffer (`BufferAdd`), compacting consumed prefix when needed.
    pub fn add(&mut self, data: &[u8]) {
        if self.begin > 0 && self.begin >= 1024 && self.begin * 2 >= self.memory.len() {
            self.memory.drain(..self.begin);
            self.begin = 0;
        }
        self.memory.extend_from_slice(data);
    }

    /// Appends formatted text (`BufferPrintf`).
    pub fn push_str(&mut self, text: &str) {
        self.add(text.as_bytes());
    }

    /// Consumes `len` bytes from the front of the buffer (`BufferDel`).
    pub fn del(&mut self, len: usize) {
        let clamped = len.min(self.len());
        self.begin += clamped;
        if self.begin >= self.memory.len() {
            self.memory.clear();
            self.begin = 0;
        }
    }

    /// Skips leading ASCII whitespace and NUL bytes inside `range_end`, returning the token start offset.
    pub fn get_token_in_line(&self, line_len: usize) -> Option<usize> {
        let slice = &self.as_slice()[..line_len.min(self.len())];
        for (idx, &b) in slice.iter().enumerate() {
            if !is_c_space(b) && b != 0 {
                return Some(idx);
            }
        }
        None
    }
}

#[inline]
fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

/// Text styling attributes (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextStyle {
    pub font_color: u32,
    pub font_alpha: u8,
    pub font_size: i32,
    pub features: u32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_color: 0x00FF_FFFF,
            font_alpha: 0xFF,
            font_size: 0,
            features: 0,
        }
    }
}

/// Picture payload attached to a picture overlay (`picture_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Overlay variant (`overlay_t::type`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayKind {
    Unset,
    Text { text: String },
    Picture(OverlayPicture),
}

/// Overlay entry stored in `overlays` (`overlay_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlay {
    pub x: i32,
    pub y: i32,
    pub alpha: i32,
    pub active: bool,
    pub fontstyle: TextStyle,
    pub kind: OverlayKind,
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

impl Overlay {
    /// Allocates a default inactive overlay (`OverlayCreate`).
    pub fn new() -> Self {
        Self {
            x: 0,
            y: 0,
            alpha: 0xFF,
            active: false,
            fontstyle: TextStyle::default(),
            kind: OverlayKind::Unset,
        }
    }
}

/// Command parameter/result payload (`commandparams_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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

/// Parser callback signature (`parser_func_t`).
pub type ParserFn = fn(args: &[u8], params: &mut CommandParams) -> i32;
/// Execution callback signature (`execute_func_t`).
pub type ExecuteFn =
    fn(state: &mut FilterState, params: &CommandParams, results: &mut CommandParams) -> i32;
/// Response unparser callback signature (`unparse_func_t`).
pub type UnparseFn = fn(results: &CommandParams, output: &mut OverlayBuffer) -> i32;

/// Registered command descriptor (`commanddesc_t`).
#[derive(Clone)]
pub struct CommandDesc {
    pub command: String,
    pub atomic: bool,
    pub parser: ParserFn,
    pub execute: ExecuteFn,
    pub unparse: UnparseFn,
}

impl std::fmt::Debug for CommandDesc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandDesc")
            .field("command", &self.command)
            .field("atomic", &self.atomic)
            .finish()
    }
}

/// Queued command instance (`command_t`).
#[derive(Debug, Clone)]
pub struct Command {
    pub desc: CommandDesc,
    pub status: i32,
    pub params: CommandParams,
    pub results: CommandParams,
}

/// FIFO command queue (`queue_t`).
#[derive(Debug, Clone, Default)]
pub struct CommandQueue {
    items: VecDeque<Command>,
}

impl CommandQueue {
    pub fn init() -> Self {
        Self {
            items: VecDeque::new(),
        }
    }

    pub fn destroy(&mut self) {
        self.items.clear();
    }

    pub fn enqueue(&mut self, cmd: Command) {
        self.items.push_back(cmd);
    }

    pub fn dequeue(&mut self) -> Option<Command> {
        self.items.pop_front()
    }

    pub fn transfer_from(&mut self, source: &mut CommandQueue) {
        while let Some(item) = source.dequeue() {
            self.enqueue(item);
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Produced subpicture region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpictureRegion {
    pub chroma: VlcFourcc,
    pub x: i32,
    pub y: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub align: u32,
    pub alpha: i32,
    pub text: Option<String>,
    pub fontstyle: Option<TextStyle>,
    pub picture: Option<OverlayPicture>,
}

/// Produced subpicture frame (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub regions: Vec<SubpictureRegion>,
}

/// Abstraction over FIFO/file endpoints for `Filter()`.
pub trait OverlayIo {
    fn is_input_open(&self) -> bool;
    fn open_input(&mut self, path: &str) -> io::Result<()>;
    fn read_input(&mut self, buf: &mut [u8]) -> io::Result<usize>;
    fn close_input(&mut self);

    fn is_output_open(&self) -> bool;
    fn open_output(&mut self, path: &str) -> io::Result<()>;
    fn write_output(&mut self, data: &[u8]) -> io::Result<usize>;
    fn close_output(&mut self);
}

/// Standard filesystem/FIFO implementation using `std::fs::File`.
#[derive(Debug, Default)]
pub struct StdOverlayIo {
    input_file: Option<std::fs::File>,
    output_file: Option<std::fs::File>,
}

impl OverlayIo for StdOverlayIo {
    fn is_input_open(&self) -> bool {
        self.input_file.is_some()
    }

    fn open_input(&mut self, path: &str) -> io::Result<()> {
        if path.is_empty() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "empty input FIFO path",
            ));
        }
        let file = OpenOptions::new().read(true).open(path)?;
        self.input_file = Some(file);
        Ok(())
    }

    fn read_input(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.input_file {
            Some(f) => f.read(buf),
            None => Err(io::Error::new(ErrorKind::NotConnected, "input not open")),
        }
    }

    fn close_input(&mut self) {
        self.input_file = None;
    }

    fn is_output_open(&self) -> bool {
        self.output_file.is_some()
    }

    fn open_output(&mut self, path: &str) -> io::Result<()> {
        if path.is_empty() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "empty output FIFO path",
            ));
        }
        let file = OpenOptions::new().write(true).open(path)?;
        self.output_file = Some(file);
        Ok(())
    }

    fn write_output(&mut self, data: &[u8]) -> io::Result<usize> {
        match &mut self.output_file {
            Some(f) => f.write(data),
            None => Err(io::Error::new(ErrorKind::NotConnected, "output not open")),
        }
    }

    fn close_output(&mut self) {
        self.output_file = None;
    }
}

/// Protected FIFO path configuration (`psz_inputfile`, `psz_outputfile` under `lock`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IoPaths {
    pub input_file: Option<String>,
    pub output_file: Option<String>,
}

/// Mutable state manipulated by commands and `Filter()` (`filter_sys_t` core fields).
#[derive(Debug)]
pub struct FilterState {
    pub input: OverlayBuffer,
    pub output: OverlayBuffer,
    pub updated: bool,
    pub atomic: bool,
    pub atomic_queue: CommandQueue,
    pub pending_queue: CommandQueue,
    pub processed_queue: CommandQueue,
    pub overlays: Vec<Option<Overlay>>,
    pub commands: Vec<CommandDesc>,
    pub logs: Vec<String>,
}

impl Default for FilterState {
    fn default() -> Self {
        Self {
            input: OverlayBuffer::init(),
            output: OverlayBuffer::init(),
            updated: true,
            atomic: false,
            atomic_queue: CommandQueue::init(),
            pending_queue: CommandQueue::init(),
            processed_queue: CommandQueue::init(),
            overlays: Vec::new(),
            commands: Vec::new(),
            logs: Vec::new(),
        }
    }
}

/// Dynamic overlay subpicture source filter (`filter_t` + `filter_sys_t`).
pub struct DynamicOverlayFilter<IO: OverlayIo = StdOverlayIo> {
    pub state: FilterState,
    pub paths_lock: Arc<Mutex<IoPaths>>,
    pub io: IO,
    pub callbacks_registered: bool,
}

impl Default for DynamicOverlayFilter<StdOverlayIo> {
    fn default() -> Self {
        Self::create(None, None, StdOverlayIo::default())
    }
}

impl<IO: OverlayIo> DynamicOverlayFilter<IO> {
    /// Creates and initializes the dynamic overlay filter (`Create`).
    pub fn create(input_file: Option<String>, output_file: Option<String>, io: IO) -> Self {
        let mut state = FilterState::default();
        register_commands(&mut state);

        let paths = IoPaths {
            input_file,
            output_file,
        };

        Self {
            state,
            paths_lock: Arc::new(Mutex::new(paths)),
            io,
            callbacks_registered: true,
        }
    }

    /// Releases buffers, queues, overlays, registered commands, and callbacks (`Destroy`).
    pub fn destroy(&mut self) {
        self.state.input.destroy();
        self.state.output.destroy();
        self.state.atomic_queue.destroy();
        self.state.pending_queue.destroy();
        self.state.processed_queue.destroy();
        self.state.overlays.clear();
        unregister_commands(&mut self.state);
        self.io.close_input();
        self.io.close_output();
        self.callbacks_registered = false;
    }

    /// Variable callback updating `overlay-input` / `overlay-output` (`AdjustCallback`).
    ///
    /// Mirrors upstream behavior by returning `VLC_EGENERIC` after updating the
    /// mutex-protected path string.
    pub fn adjust_callback(&self, var_name: &str, newval: &VlcValue) -> i32 {
        let mut guard = match self.paths_lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        if let VlcValue::String(val) = newval {
            if var_name.starts_with(OPTION_OVERLAY_INPUT) {
                guard.input_file = Some(val.clone());
            } else if var_name.starts_with(OPTION_OVERLAY_OUTPUT) {
                guard.output_file = Some(val.clone());
            }
        }
        VLC_EGENERIC
    }

    /// Executes one subpicture source tick (`Filter(filter_t *, vlc_tick_t)`).
    pub fn filter(&mut self, date: VlcTick) -> VlcResult<Option<Subpicture>> {
        // 1. Open input and output FIFOs if currently closed, reading paths under lock.
        let (input_path, output_path) = {
            let guard = self
                .paths_lock
                .lock()
                .map_err(|_| VlcError::Generic("paths mutex poisoned".to_string()))?;
            (guard.input_file.clone(), guard.output_file.clone())
        };

        if !self.io.is_input_open() {
            if let Some(path) = input_path.as_deref() {
                match self.io.open_input(path) {
                    Ok(()) => {
                        self.state
                            .logs
                            .push(format!("Grabbed input file: {path}"));
                    }
                    Err(err) => {
                        self.state
                            .logs
                            .push(format!("Failed to grab input file: {path} ({err})"));
                    }
                }
            }
        }

        if !self.io.is_output_open() {
            if let Some(path) = output_path.as_deref() {
                match self.io.open_output(path) {
                    Ok(()) => {
                        self.state
                            .logs
                            .push(format!("Grabbed output file: {path}"));
                    }
                    Err(err) => {
                        // Upstream suppresses ENXIO warnings when no reader has opened the output FIFO.
                        if err.raw_os_error() != Some(6) {
                            self.state
                                .logs
                                .push(format!("Failed to grab output file: {path} ({err})"));
                        }
                    }
                }
            }
        }

        // 2. Read any waiting commands from input FIFO.
        if self.io.is_input_open() {
            let mut buf = [0u8; INPUT_READ_CHUNK_SIZE];
            match self.io.read_input(&mut buf) {
                Ok(0) => {
                    // End-of-file: keep fd open just like upstream.
                }
                Ok(len) => {
                    self.state.input.add(&buf[..len]);
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => {}
                Err(err) => {
                    self.state
                        .logs
                        .push(format!("Error on input file: {err}"));
                    self.io.close_input();
                }
            }
        }

        // 3. Parse any complete newline-terminated commands.
        while let Some(newline_pos) = self.state.input.as_slice().iter().position(|&b| b == b'\n')
        {
            let token_offset = self
                .state
                .input
                .get_token_in_line(newline_pos)
                .unwrap_or(newline_pos);
            let line = self.state.input.as_slice()[token_offset..newline_pos].to_vec();

            let mut matched_desc: Option<CommandDesc> = None;
            for desc in &self.state.commands {
                let cmd_bytes = desc.command.as_bytes();
                if line.starts_with(cmd_bytes) {
                    matched_desc = Some(desc.clone());
                    break;
                }
            }

            match matched_desc {
                None => {
                    let cmd_str = String::from_utf8_lossy(&line);
                    self.state
                        .logs
                        .push(format!("Got invalid command: {cmd_str}"));
                    self.state
                        .output
                        .push_str(&format!("FAILURE: {VLC_EGENERIC} Invalid Command\n"));
                }
                Some(desc) => {
                    self.state
                        .logs
                        .push(format!("Got valid command: {}", desc.command));
                    let cmd_len = desc.command.len();
                    let args = if line.len() > cmd_len {
                        &line[cmd_len + 1..]
                    } else {
                        &[][..]
                    };

                    let mut params = CommandParams::default();
                    let _parse_status = (desc.parser)(args, &mut params);

                    let cmd = Command {
                        desc: desc.clone(),
                        status: VLC_SUCCESS,
                        params,
                        results: CommandParams::default(),
                    };

                    if cmd.desc.atomic && self.state.atomic {
                        self.state.atomic_queue.enqueue(cmd);
                    } else {
                        self.state.pending_queue.enqueue(cmd);
                    }
                }
            }

            self.state.input.del(newline_pos + 1);
        }

        // 4. Process any pending commands.
        while let Some(mut cmd) = self.state.pending_queue.dequeue() {
            cmd.status = (cmd.desc.execute)(&mut self.state, &cmd.params, &mut cmd.results);
            self.state.processed_queue.enqueue(cmd);
        }

        // 5. Output any processed commands.
        while let Some(cmd) = self.state.processed_queue.dequeue() {
            if cmd.status == VLC_SUCCESS {
                self.state.output.push_str("SUCCESS:");
                (cmd.desc.unparse)(&cmd.results, &mut self.state.output);
                self.state.output.push_str("\n");
            } else {
                self.state
                    .output
                    .push_str(&format!("FAILURE: {}\n", cmd.status));
            }
        }

        // 6. Try emptying the output buffer.
        if self.io.is_output_open() && !self.state.output.is_empty() {
            match self.io.write_output(self.state.output.as_slice()) {
                Ok(written) => {
                    self.state.output.del(written);
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => {}
                Err(err) => {
                    self.state
                        .logs
                        .push(format!("Error on output file: {err}"));
                    self.io.close_output();
                }
            }
        }

        // 7. Build a new subpicture only when overlay state changed.
        if !self.state.updated {
            return Ok(None);
        }

        let mut regions = Vec::new();
        for overlay in self.state.overlays.iter().flatten() {
            if !overlay.active {
                continue;
            }
            match &overlay.kind {
                OverlayKind::Unset => continue,
                OverlayKind::Text { text } => {
                    self.state.logs.push(format!(
                        "Displaying overlay: TEXT, {}, {}, {}",
                        overlay.x, overlay.y, overlay.alpha
                    ));
                    regions.push(SubpictureRegion {
                        chroma: VlcFourcc(0),
                        x: overlay.x,
                        y: overlay.y,
                        absolute: true,
                        in_window: false,
                        align: SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP,
                        alpha: overlay.alpha,
                        text: Some(text.clone()),
                        fontstyle: Some(overlay.fontstyle.clone()),
                        picture: None,
                    });
                }
                OverlayKind::Picture(pic) => {
                    self.state.logs.push(format!(
                        "Displaying overlay: {}, {}, {}, {}",
                        pic.chroma, overlay.x, overlay.y, overlay.alpha
                    ));
                    regions.push(SubpictureRegion {
                        chroma: pic.chroma,
                        x: overlay.x,
                        y: overlay.y,
                        absolute: true,
                        in_window: false,
                        align: SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP,
                        alpha: overlay.alpha,
                        text: None,
                        fontstyle: None,
                        picture: Some(pic.clone()),
                    });
                }
            }
        }

        self.state.updated = false;
        Ok(Some(Subpicture {
            start: date,
            stop: VLC_TICK_INVALID,
            ephemer: true,
            regions,
        }))
    }
}

/// Registers the built-in dynamicoverlay commands (`RegisterCommand`).
pub fn register_commands(state: &mut FilterState) {
    state.commands = vec![
        CommandDesc {
            command: "DeleteImage".to_string(),
            atomic: true,
            parser: parser_id,
            execute: exec_delete_image,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "EndAtomic".to_string(),
            atomic: false,
            parser: parser_none,
            execute: exec_end_atomic,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "GenImage".to_string(),
            atomic: false,
            parser: parser_none,
            execute: exec_gen_image,
            unparse: unparse_gen_image,
        },
        CommandDesc {
            command: "GetAlpha".to_string(),
            atomic: false,
            parser: parser_id,
            execute: exec_get_alpha,
            unparse: unparse_get_alpha,
        },
        CommandDesc {
            command: "GetPosition".to_string(),
            atomic: false,
            parser: parser_id,
            execute: exec_get_position,
            unparse: unparse_get_position,
        },
        CommandDesc {
            command: "GetTextAlpha".to_string(),
            atomic: false,
            parser: parser_id,
            execute: exec_get_text_alpha,
            unparse: unparse_get_text_alpha,
        },
        CommandDesc {
            command: "GetTextColor".to_string(),
            atomic: false,
            parser: parser_id,
            execute: exec_get_text_color,
            unparse: unparse_get_text_color,
        },
        CommandDesc {
            command: "GetTextSize".to_string(),
            atomic: true,
            parser: parser_id,
            execute: exec_get_text_size,
            unparse: unparse_get_text_size,
        },
        CommandDesc {
            command: "GetVisibility".to_string(),
            atomic: false,
            parser: parser_id,
            execute: exec_get_visibility,
            unparse: unparse_get_visibility,
        },
        CommandDesc {
            command: "SetAlpha".to_string(),
            atomic: true,
            parser: parser_set_alpha,
            execute: exec_set_alpha,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "SetPosition".to_string(),
            atomic: true,
            parser: parser_set_position,
            execute: exec_set_position,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "SetTextAlpha".to_string(),
            atomic: true,
            parser: parser_set_text_alpha,
            execute: exec_set_text_alpha,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "SetTextColor".to_string(),
            atomic: true,
            parser: parser_set_text_color,
            execute: exec_set_text_color,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "SetTextSize".to_string(),
            atomic: true,
            parser: parser_set_text_size,
            execute: exec_set_text_size,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "SetVisibility".to_string(),
            atomic: true,
            parser: parser_set_visibility,
            execute: exec_set_visibility,
            unparse: unparse_default,
        },
        CommandDesc {
            command: "StartAtomic".to_string(),
            atomic: true,
            parser: parser_none,
            execute: exec_start_atomic,
            unparse: unparse_default,
        },
    ];
}

/// Clears all registered commands (`UnregisterCommand`).
pub fn unregister_commands(state: &mut FilterState) {
    state.commands.clear();
}

fn parse_i32_token(iter: &mut std::str::SplitAsciiWhitespace<'_>) -> Option<i32> {
    iter.next()?.parse::<i32>().ok()
}

fn parse_usize_token(iter: &mut std::str::SplitAsciiWhitespace<'_>) -> Option<usize> {
    let v = parse_i32_token(iter)?;
    if v < 0 {
        None
    } else {
        Some(v as usize)
    }
}

fn parser_none(_args: &[u8], _params: &mut CommandParams) -> i32 {
    VLC_SUCCESS
}

fn parser_id(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    match parse_usize_token(&mut it) {
        Some(id) => {
            params.id = id;
            VLC_SUCCESS
        }
        None => VLC_EGENERIC,
    }
}

fn parser_set_alpha(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    let Some(id) = parse_usize_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(alpha) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    params.id = id;
    params.alpha = alpha;
    VLC_SUCCESS
}

fn parser_set_position(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    let Some(id) = parse_usize_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(x) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(y) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    params.id = id;
    params.x = x;
    params.y = y;
    VLC_SUCCESS
}

fn parser_set_text_alpha(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    let Some(id) = parse_usize_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(alpha) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    params.id = id;
    params.fontstyle.font_alpha = alpha.clamp(0, 255) as u8;
    VLC_SUCCESS
}

fn parser_set_text_color(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    let Some(id) = parse_usize_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(r) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(g) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(b) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    params.id = id;
    let r = (r.clamp(0, 255) as u32) << 16;
    let g = (g.clamp(0, 255) as u32) << 8;
    let b = b.clamp(0, 255) as u32;
    params.fontstyle.font_color = r | g | b;
    VLC_SUCCESS
}

fn parser_set_text_size(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    let Some(id) = parse_usize_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(size) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    params.id = id;
    params.fontstyle.font_size = size;
    VLC_SUCCESS
}

fn parser_set_visibility(args: &[u8], params: &mut CommandParams) -> i32 {
    let s = String::from_utf8_lossy(args);
    let mut it = s.split_ascii_whitespace();
    let Some(id) = parse_usize_token(&mut it) else {
        return VLC_EGENERIC;
    };
    let Some(vis) = parse_i32_token(&mut it) else {
        return VLC_EGENERIC;
    };
    params.id = id;
    params.visible = vis != 0;
    VLC_SUCCESS
}

fn get_overlay_mut(state: &mut FilterState, id: usize) -> Option<&mut Overlay> {
    state.overlays.get_mut(id).and_then(|slot| slot.as_mut())
}

fn get_overlay(state: &FilterState, id: usize) -> Option<&Overlay> {
    state.overlays.get(id).and_then(|slot| slot.as_ref())
}

fn exec_gen_image(
    state: &mut FilterState,
    _params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    state.overlays.push(Some(Overlay::new()));
    results.id = state.overlays.len() - 1;
    VLC_SUCCESS
}

fn exec_delete_image(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(slot) = state.overlays.get_mut(params.id) else {
        return VLC_EGENERIC;
    };
    if slot.is_none() {
        return VLC_EGENERIC;
    }
    *slot = None;
    state.updated = true;
    VLC_SUCCESS
}

fn exec_start_atomic(
    state: &mut FilterState,
    _params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    state.atomic = true;
    VLC_SUCCESS
}

fn exec_end_atomic(
    state: &mut FilterState,
    _params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    state.pending_queue.transfer_from(&mut state.atomic_queue);
    state.atomic = false;
    VLC_SUCCESS
}

fn exec_get_alpha(
    state: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay(state, params.id) else {
        return VLC_EGENERIC;
    };
    results.alpha = ovl.alpha;
    VLC_SUCCESS
}

fn exec_get_position(
    state: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay(state, params.id) else {
        return VLC_EGENERIC;
    };
    results.x = ovl.x;
    results.y = ovl.y;
    VLC_SUCCESS
}

fn exec_get_text_alpha(
    state: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay(state, params.id) else {
        return VLC_EGENERIC;
    };
    results.fontstyle.font_alpha = ovl.fontstyle.font_alpha;
    results.fontstyle.features |= STYLE_HAS_FONT_ALPHA;
    VLC_SUCCESS
}

fn exec_get_text_color(
    state: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay(state, params.id) else {
        return VLC_EGENERIC;
    };
    results.fontstyle.font_color = ovl.fontstyle.font_color;
    results.fontstyle.features |= STYLE_HAS_FONT_COLOR;
    VLC_SUCCESS
}

fn exec_get_text_size(
    state: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay(state, params.id) else {
        return VLC_EGENERIC;
    };
    results.fontstyle.font_size = ovl.fontstyle.font_size;
    VLC_SUCCESS
}

fn exec_get_visibility(
    state: &mut FilterState,
    params: &CommandParams,
    results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay(state, params.id) else {
        return VLC_EGENERIC;
    };
    results.visible = ovl.active;
    VLC_SUCCESS
}

fn exec_set_alpha(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay_mut(state, params.id) else {
        return VLC_EGENERIC;
    };
    ovl.alpha = params.alpha;
    state.updated = ovl.active;
    VLC_SUCCESS
}

fn exec_set_position(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay_mut(state, params.id) else {
        return VLC_EGENERIC;
    };
    ovl.x = params.x;
    ovl.y = params.y;
    state.updated = ovl.active;
    VLC_SUCCESS
}

fn exec_set_text_alpha(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay_mut(state, params.id) else {
        return VLC_EGENERIC;
    };
    ovl.fontstyle.font_alpha = params.fontstyle.font_alpha;
    ovl.fontstyle.features |= STYLE_HAS_FONT_ALPHA;
    state.updated = ovl.active;
    VLC_SUCCESS
}

fn exec_set_text_color(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay_mut(state, params.id) else {
        return VLC_EGENERIC;
    };
    ovl.fontstyle.font_color = params.fontstyle.font_color;
    ovl.fontstyle.features |= STYLE_HAS_FONT_COLOR;
    state.updated = ovl.active;
    VLC_SUCCESS
}

fn exec_set_text_size(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay_mut(state, params.id) else {
        return VLC_EGENERIC;
    };
    ovl.fontstyle.font_size = params.fontstyle.font_size;
    state.updated = ovl.active;
    VLC_SUCCESS
}

fn exec_set_visibility(
    state: &mut FilterState,
    params: &CommandParams,
    _results: &mut CommandParams,
) -> i32 {
    let Some(ovl) = get_overlay_mut(state, params.id) else {
        return VLC_EGENERIC;
    };
    ovl.active = params.visible;
    state.updated = true;
    VLC_SUCCESS
}

fn unparse_default(_results: &CommandParams, _output: &mut OverlayBuffer) -> i32 {
    VLC_SUCCESS
}

fn unparse_gen_image(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    output.push_str(&format!(" {}", results.id));
    VLC_SUCCESS
}

fn unparse_get_alpha(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    output.push_str(&format!(" {}", results.alpha));
    VLC_SUCCESS
}

fn unparse_get_position(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    output.push_str(&format!(" {} {}", results.x, results.y));
    VLC_SUCCESS
}

fn unparse_get_text_alpha(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    output.push_str(&format!(" {}", results.fontstyle.font_alpha));
    VLC_SUCCESS
}

fn unparse_get_text_color(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    let c = results.fontstyle.font_color;
    output.push_str(&format!(
        " {} {} {}",
        (c >> 16) & 0xFF,
        (c >> 8) & 0xFF,
        c & 0xFF
    ));
    VLC_SUCCESS
}

fn unparse_get_text_size(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    output.push_str(&format!(" {}", results.fontstyle.font_size));
    VLC_SUCCESS
}

fn unparse_get_visibility(results: &CommandParams, output: &mut OverlayBuffer) -> i32 {
    output.push_str(&format!(" {}", i32::from(results.visible)));
    VLC_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MemoryOverlayIo {
        input_open: bool,
        output_open: bool,
        rx_chunks: VecDeque<Vec<u8>>,
        tx_bytes: Vec<u8>,
        fail_read_error: bool,
    }

    impl OverlayIo for MemoryOverlayIo {
        fn is_input_open(&self) -> bool {
            self.input_open
        }

        fn open_input(&mut self, _path: &str) -> io::Result<()> {
            self.input_open = true;
            Ok(())
        }

        fn read_input(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.fail_read_error {
                return Err(io::Error::new(ErrorKind::BrokenPipe, "broken pipe"));
            }
            let Some(mut front) = self.rx_chunks.pop_front() else {
                return Err(io::Error::new(ErrorKind::WouldBlock, "EAGAIN"));
            };
            let n = front.len().min(buf.len());
            buf[..n].copy_from_slice(&front[..n]);
            if n < front.len() {
                self.rx_chunks.push_front(front.split_off(n));
            }
            Ok(n)
        }

        fn close_input(&mut self) {
            self.input_open = false;
        }

        fn is_output_open(&self) -> bool {
            self.output_open
        }

        fn open_output(&mut self, _path: &str) -> io::Result<()> {
            self.output_open = true;
            Ok(())
        }

        fn write_output(&mut self, data: &[u8]) -> io::Result<usize> {
            self.tx_bytes.extend_from_slice(data);
            Ok(data.len())
        }

        fn close_output(&mut self) {
            self.output_open = false;
        }
    }

    #[test]
    fn module_metadata_and_adjust_callback_match_upstream() {
        assert_eq!(DYNAMICOVERLAY_MODULE.shortcut, "overlay");
        assert_eq!(DYNAMICOVERLAY_MODULE.filter_options, &["input", "output"]);

        let mut filter = DynamicOverlayFilter::create(
            Some("/tmp/in.fifo".to_string()),
            Some("/tmp/out.fifo".to_string()),
            MemoryOverlayIo::default(),
        );

        let ret = filter.adjust_callback(
            "overlay-input",
            &VlcValue::String("/tmp/new_in.fifo".to_string()),
        );
        assert_eq!(ret, VLC_EGENERIC);

        let ret2 = filter.adjust_callback(
            "overlay-output",
            &VlcValue::String("/tmp/new_out.fifo".to_string()),
        );
        assert_eq!(ret2, VLC_EGENERIC);

        let paths = filter.paths_lock.lock().unwrap();
        assert_eq!(paths.input_file.as_deref(), Some("/tmp/new_in.fifo"));
        assert_eq!(paths.output_file.as_deref(), Some("/tmp/new_out.fifo"));
        drop(paths);

        filter.destroy();
        assert!(!filter.callbacks_registered);
        assert!(filter.state.commands.is_empty());
    }

    #[test]
    fn filter_processes_commands_and_emits_subpicture_regions() {
        let mut io = MemoryOverlayIo::default();
        io.rx_chunks.push_back(
            b"GenImage\nSetPosition 0 12 34\nSetAlpha 0 180\nSetVisibility 0 1\n".to_vec(),
        );

        let mut filter = DynamicOverlayFilter::create(
            Some("in.fifo".to_string()),
            Some("out.fifo".to_string()),
            io,
        );
        filter.state.updated = false;

        // First call opens FIFOs, parses commands, executes them, and leaves overlay[0] Unset.
        let spu1 = filter.filter(vlc_tick_from_ms(100)).unwrap();
        assert!(spu1.is_some());
        let spu1 = spu1.unwrap();
        assert_eq!(spu1.start, vlc_tick_from_ms(100));
        assert_eq!(spu1.stop, VLC_TICK_INVALID);
        assert!(spu1.ephemer);
        assert!(spu1.regions.is_empty());

        let responses = String::from_utf8(filter.io.tx_bytes.clone()).unwrap();
        assert_eq!(responses, "SUCCESS: 0\nSUCCESS:\nSUCCESS:\nSUCCESS:\n");

        // Attach a text payload to overlay 0 and mark updated, then verify rendered region fields.
        if let Some(Some(ovl)) = filter.state.overlays.get_mut(0) {
            ovl.kind = OverlayKind::Text {
                text: "Hello VLC".to_string(),
            };
        }
        filter.state.updated = true;

        let spu2 = filter.filter(vlc_tick_from_ms(200)).unwrap().unwrap();
        assert_eq!(spu2.regions.len(), 1);
        let reg = &spu2.regions[0];
        assert_eq!(reg.x, 12);
        assert_eq!(reg.y, 34);
        assert_eq!(reg.alpha, 180);
        assert!(reg.absolute);
        assert!(!reg.in_window);
        assert_eq!(reg.align, SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_TOP);
        assert_eq!(reg.text.as_deref(), Some("Hello VLC"));

        // Subsequent tick without updates returns None.
        assert!(filter.filter(vlc_tick_from_ms(300)).unwrap().is_none());
    }

    #[test]
    fn filter_handles_unknown_command_and_atomic_queueing() {
        let mut io = MemoryOverlayIo::default();
        io.rx_chunks
            .push_back(b"BogusCmd\nGenImage\nStartAtomic\n".to_vec());

        let mut filter = DynamicOverlayFilter::create(
            Some("in.fifo".to_string()),
            Some("out.fifo".to_string()),
            io,
        );
        filter.state.updated = false;

        let _ = filter.filter(VLC_TICK_0).unwrap();
        let out_first = String::from_utf8(filter.io.tx_bytes.clone()).unwrap();
        assert_eq!(
            out_first,
            format!("FAILURE: {VLC_EGENERIC} Invalid Command\nSUCCESS: 0\nSUCCESS:\n")
        );
        assert!(filter.state.atomic);

        // With atomic mode active, SetPosition is queued in atomic_queue instead of executing.
        filter.io.tx_bytes.clear();
        filter.io.rx_chunks.push_back(b"SetPosition 0 50 60\n".to_vec());
        let _ = filter.filter(vlc_tick_from_ms(10)).unwrap();
        assert_eq!(filter.state.atomic_queue.len(), 1);
        assert_eq!(filter.state.overlays[0].as_ref().unwrap().x, 0);

        // EndAtomic transfers queued atomic commands to pending; next tick executes them.
        filter.io.rx_chunks.push_back(b"EndAtomic\n".to_vec());
        let _ = filter.filter(vlc_tick_from_ms(20)).unwrap();
        let _ = filter.filter(vlc_tick_from_ms(40)).unwrap();
        let ovl = filter.state.overlays[0].as_ref().unwrap();
        assert_eq!((ovl.x, ovl.y), (50, 60));
        assert!(!filter.state.atomic);
    }

    #[test]
    fn input_read_error_closes_input_handle_cleanly() {
        let mut io = MemoryOverlayIo {
            fail_read_error: true,
            ..Default::default()
        };
        io.open_input("in.fifo").unwrap();

        let mut filter = DynamicOverlayFilter::create(
            Some("in.fifo".to_string()),
            None,
            io,
        );

        assert!(filter.io.is_input_open());
        let _ = filter.filter(VLC_TICK_0).unwrap();
        assert!(!filter.io.is_input_open());
    }
}
