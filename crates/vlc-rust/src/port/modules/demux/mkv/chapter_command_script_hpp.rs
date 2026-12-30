//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command_script.hpp`
//! (and its inline MatroskaScript chapter codec contracts).
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/chapter_command_script.hpp`
//! - Copyright (C) 2003-2024 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later
//! - Authors: Laurent Aimar, Steve Lhomme

#[allow(unused_imports)]
use crate::prelude::*;

/// MatroskaScript command name for jumping to and playing a chapter by UID.
pub const CMD_MS_GOTO_AND_PLAY: &str = "GotoAndPlay";

/// Maximum nested MatroskaScript `Interpret` recursion depth (`M_MS_MAX_DEPTH`).
pub const M_MS_MAX_DEPTH: usize = 8;

/// Matroska chapter UID (`chapter_uid` in `mkv.hpp`).
pub type ChapterUid = u64;

/// Matroska chapter process execution timing (`MatroskaChapterProcessTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum MatroskaChapterProcessTime {
    #[default]
    During = 0,
    Before = 1,
    After = 2,
}

impl TryFrom<u32> for MatroskaChapterProcessTime {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::During),
            1 => Ok(Self::Before),
            2 => Ok(Self::After),
            other => Err(VlcError::InvalidArg(format!(
                "unknown MatroskaChapterProcessTime value: {other}"
            ))),
        }
    }
}

/// Matroska chapter codec identifier (`chapter_codec_id` in `mkv.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    /// `MATROSKA_CHAPTER_CODEC_NATIVE` (MatroskaScript).
    #[default]
    Native = 0,
    /// `MATROSKA_CHAPTER_CODEC_DVD` (DVD VM commands).
    Dvd = 1,
}

/// Virtual machine interface exposed to chapter command interpreters (`chapter_codec_vm`).
pub trait ChapterCodecVm {
    /// Returns the active `(segment_index, chapter_uid)` if a chapter is currently selected.
    fn current_chapter(&self) -> Option<(usize, ChapterUid)>;

    /// Finds a chapter by its `ChapterUid`, returning `(segment_index, chapter_uid)` if present.
    fn find_chapter(&self, uid: ChapterUid) -> Option<(usize, ChapterUid)>;

    /// Runs enter/leave transitions for the target chapter; returns `true` if a seek occurred.
    fn enter_and_leave(
        &mut self,
        segment_idx: usize,
        chapter_uid: ChapterUid,
        leave: bool,
    ) -> bool;

    /// Jumps playback to the specified virtual segment and chapter.
    fn jump_to(&mut self, segment_idx: usize, chapter_uid: ChapterUid);
}

/// Common interface implemented by MatroskaScript interpreters
/// (`matroska_script_interpreter_common_c`).
pub trait MatroskaScriptInterpreterCommon {
    /// Interprets a raw MatroskaScript command buffer at the given process time.
    /// Returns `true` if the command triggered a chapter navigation/seek action.
    fn interpret(
        &mut self,
        time: MatroskaChapterProcessTime,
        command: &[u8],
        vm: &mut dyn ChapterCodecVm,
    ) -> bool;
}

/// MatroskaScript interpreter (`matroska_script_interpretor_c`).
#[derive(Debug, Default, Clone)]
pub struct MatroskaScriptInterpretor {
    call_depth: usize,
    debug_log: Vec<String>,
}

/// Alias matching standard spelling alongside the upstream `interpretor` class name.
pub type MatroskaScriptInterpreter = MatroskaScriptInterpretor;

impl MatroskaScriptInterpretor {
    /// MatroskaScript `GotoAndPlay` command identifier (`CMD_MS_GOTO_AND_PLAY`).
    pub const CMD_MS_GOTO_AND_PLAY: &'static str = CMD_MS_GOTO_AND_PLAY;

    /// Creates a new MatroskaScript interpreter instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns recorded debug log lines produced during interpretation.
    pub fn debug_log(&self) -> &[String] {
        &self.debug_log
    }

    /// Clears accumulated debug log lines.
    pub fn clear_debug_log(&mut self) {
        self.debug_log.clear();
    }

    /// Returns the current recursion depth.
    pub fn call_depth(&self) -> usize {
        self.call_depth
    }

    /// Parses a `GotoAndPlay(<chapter_uid>)` MatroskaScript command into its target `ChapterUid`.
    pub fn parse_goto_and_play(command: &[u8]) -> VlcResult<ChapterUid> {
        let cmd_str = std::str::from_utf8(command)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 command: {e}")))?;

        let rest = cmd_str.strip_prefix(CMD_MS_GOTO_AND_PLAY).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported MatroskaScript command: {cmd_str}"))
        })?;

        let mut chars = rest.char_indices();
        let mut open_idx = None;
        for (idx, ch) in &mut chars {
            if ch == ' ' {
                continue;
            }
            if ch == '(' {
                open_idx = Some(idx);
                break;
            }
            return Err(VlcError::InvalidArg(format!(
                "unexpected character '{ch}' between {CMD_MS_GOTO_AND_PLAY} and '('"
            )));
        }

        let open = open_idx.ok_or_else(|| {
            VlcError::InvalidArg(format!("missing '(' in {CMD_MS_GOTO_AND_PLAY} command"))
        })?;

        let after_open = &rest[open + 1..];
        let close = after_open.find(')').ok_or_else(|| {
            VlcError::InvalidArg(format!("missing ')' in {CMD_MS_GOTO_AND_PLAY} command"))
        })?;

        let arg = after_open[..close].trim();
        if arg.is_empty() {
            return Err(VlcError::InvalidArg(
                "empty chapter UID in GotoAndPlay()".to_owned(),
            ));
        }

        arg.parse::<ChapterUid>().map_err(|e| {
            VlcError::InvalidArg(format!("invalid chapter UID '{arg}': {e}"))
        })
    }

    /// Interprets a raw MatroskaScript command against `vm`.
    pub fn interpret(
        &mut self,
        time: MatroskaChapterProcessTime,
        command: &[u8],
        vm: &mut dyn ChapterCodecVm,
    ) -> bool {
        if self.call_depth > M_MS_MAX_DEPTH {
            return false;
        }
        self.call_depth += 1;
        let result = self.interpret_inner(time, command, vm);
        self.call_depth -= 1;
        result
    }

    fn interpret_inner(
        &mut self,
        time: MatroskaChapterProcessTime,
        command: &[u8],
        vm: &mut dyn ChapterCodecVm,
    ) -> bool {
        let cmd_text = match std::str::from_utf8(command) {
            Ok(s) => s,
            Err(_) => return false,
        };
        self.debug_log.push(format!("command : {cmd_text}"));

        let Ok(chapter_uid) = Self::parse_goto_and_play(command) else {
            return false;
        };

        let Some((seg_idx, target_uid)) = vm.find_chapter(chapter_uid) else {
            self.debug_log
                .push(format!("Chapter {chapter_uid} not found"));
            return false;
        };

        let current = vm.current_chapter();
        if current == Some((seg_idx, target_uid)) {
            if time == MatroskaChapterProcessTime::Before {
                // Avoid infinite loop when an enter command jumps to itself.
                return false;
            }
            vm.jump_to(seg_idx, target_uid);
        } else if !vm.enter_and_leave(seg_idx, target_uid, false) {
            vm.jump_to(seg_idx, target_uid);
        }

        true
    }
}

impl MatroskaScriptInterpreterCommon for MatroskaScriptInterpretor {
    fn interpret(
        &mut self,
        time: MatroskaChapterProcessTime,
        command: &[u8],
        vm: &mut dyn ChapterCodecVm,
    ) -> bool {
        Self::interpret(self, time, command, vm)
    }
}

/// Native MatroskaScript chapter codec (`matroska_script_codec_c`).
#[derive(Debug)]
pub struct MatroskaScriptCodec<V: ChapterCodecVm> {
    pub codec_id: ChapterCodecId,
    pub private_data: Option<Vec<u8>>,
    enter_cmds: Vec<Vec<u8>>,
    during_cmds: Vec<Vec<u8>>,
    leave_cmds: Vec<Vec<u8>>,
    vm: V,
    interpreter: MatroskaScriptInterpretor,
}

impl<V: ChapterCodecVm> MatroskaScriptCodec<V> {
    /// Constructs a new `MatroskaScriptCodec` bound to `MATROSKA_CHAPTER_CODEC_NATIVE`.
    pub fn new(vm: V, interpreter: MatroskaScriptInterpretor) -> Self {
        Self {
            codec_id: ChapterCodecId::Native,
            private_data: None,
            enter_cmds: Vec::new(),
            during_cmds: Vec::new(),
            leave_cmds: Vec::new(),
            vm,
            interpreter,
        }
    }

    /// Sets the codec private data (`KaxChapterProcessPrivate`).
    pub fn set_private(&mut self, private_data: Vec<u8>) {
        self.private_data = Some(private_data);
    }

    /// Appends a chapter process command for the specified execution timing.
    pub fn add_command(&mut self, time: MatroskaChapterProcessTime, command: Vec<u8>) {
        match time {
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(command),
            MatroskaChapterProcessTime::During => self.during_cmds.push(command),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(command),
        }
    }

    /// Returns a shared reference to the underlying interpreter (`get_interpreter`).
    pub fn get_interpreter(&self) -> &dyn MatroskaScriptInterpreterCommon {
        &self.interpreter
    }

    /// Returns a mutable reference to the underlying interpreter (`get_interpreter`).
    pub fn get_interpreter_mut(&mut self) -> &mut dyn MatroskaScriptInterpreterCommon {
        &mut self.interpreter
    }

    /// Returns a shared reference to the VM.
    pub fn vm(&self) -> &V {
        &self.vm
    }

    /// Returns a mutable reference to the VM.
    pub fn vm_mut(&mut self) -> &mut V {
        &mut self.vm
    }

    /// Executes all chapter enter commands (`MatroskaChapterProcessTime::Before`).
    pub fn enter(&mut self) -> bool {
        let mut result = false;
        for cmd in &self.enter_cmds {
            if !cmd.is_empty() {
                result |= self.interpreter.interpret(
                    MatroskaChapterProcessTime::Before,
                    cmd,
                    &mut self.vm,
                );
            }
        }
        result
    }

    /// Executes all chapter leave commands (`MatroskaChapterProcessTime::After`).
    pub fn leave(&mut self) -> bool {
        let mut result = false;
        for cmd in &self.leave_cmds {
            if !cmd.is_empty() {
                result |= self.interpreter.interpret(
                    MatroskaChapterProcessTime::After,
                    cmd,
                    &mut self.vm,
                );
            }
        }
        result
    }

    /// Executes all chapter during commands (`MatroskaChapterProcessTime::During`).
    pub fn during(&mut self) -> bool {
        let mut result = false;
        for cmd in &self.during_cmds {
            if !cmd.is_empty() {
                result |= self.interpreter.interpret(
                    MatroskaChapterProcessTime::During,
                    cmd,
                    &mut self.vm,
                );
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockVm {
        current: Option<(usize, ChapterUid)>,
        chapters: Vec<(usize, ChapterUid)>,
        enter_leave_seeks: bool,
        jumps: Vec<(usize, ChapterUid)>,
    }

    impl ChapterCodecVm for MockVm {
        fn current_chapter(&self) -> Option<(usize, ChapterUid)> {
            self.current
        }

        fn find_chapter(&self, uid: ChapterUid) -> Option<(usize, ChapterUid)> {
            self.chapters.iter().copied().find(|&(_, id)| id == uid)
        }

        fn enter_and_leave(
            &mut self,
            _segment_idx: usize,
            _chapter_uid: ChapterUid,
            _leave: bool,
        ) -> bool {
            self.enter_leave_seeks
        }

        fn jump_to(&mut self, segment_idx: usize, chapter_uid: ChapterUid) {
            self.jumps.push((segment_idx, chapter_uid));
            self.current = Some((segment_idx, chapter_uid));
        }
    }

    #[test]
    fn parse_goto_and_play_valid_and_invalid() {
        assert_eq!(
            MatroskaScriptInterpretor::parse_goto_and_play(b"GotoAndPlay(42)").unwrap(),
            42
        );
        assert_eq!(
            MatroskaScriptInterpretor::parse_goto_and_play(b"GotoAndPlay  ( 18446744073709551615 )")
                .unwrap(),
            u64::MAX
        );
        assert!(MatroskaScriptInterpretor::parse_goto_and_play(b"GotoAndPlayExtra(1)").is_err());
        assert!(MatroskaScriptInterpretor::parse_goto_and_play(b"GotoAndPlay()").is_err());
        assert!(MatroskaScriptInterpretor::parse_goto_and_play(b"Unknown(1)").is_err());
    }

    #[test]
    fn interpret_jumps_to_target_and_guards_self_enter_loop() {
        let mut vm = MockVm {
            current: Some((0, 10)),
            chapters: vec![(0, 10), (1, 20)],
            enter_leave_seeks: false,
            jumps: Vec::new(),
        };
        let mut interp = MatroskaScriptInterpretor::new();

        // Jumping to a different chapter triggers jump_to.
        assert!(interp.interpret(MatroskaChapterProcessTime::Before, b"GotoAndPlay(20)", &mut vm));
        assert_eq!(vm.jumps, vec![(1, 20)]);

        // Self-jump on Before (enter) must return false to avoid infinite recursion.
        assert!(!interp.interpret(MatroskaChapterProcessTime::Before, b"GotoAndPlay(20)", &mut vm));
        assert_eq!(vm.jumps.len(), 1);

        // Self-jump on After (leave) is allowed.
        assert!(interp.interpret(MatroskaChapterProcessTime::After, b"GotoAndPlay(20)", &mut vm));
        assert_eq!(vm.jumps.len(), 2);
        assert_eq!(interp.call_depth(), 0);
    }

    #[test]
    fn codec_executes_enter_and_leave_commands_with_native_id() {
        let vm = MockVm {
            current: Some((0, 1)),
            chapters: vec![(0, 1), (0, 2), (0, 3)],
            enter_leave_seeks: false,
            jumps: Vec::new(),
        };
        let mut codec = MatroskaScriptCodec::new(vm, MatroskaScriptInterpretor::new());
        assert_eq!(codec.codec_id, ChapterCodecId::Native);
        assert_eq!(
            MatroskaScriptInterpretor::CMD_MS_GOTO_AND_PLAY,
            "GotoAndPlay"
        );

        codec.add_command(MatroskaChapterProcessTime::Before, b"GotoAndPlay(2)".to_vec());
        codec.add_command(MatroskaChapterProcessTime::After, b"GotoAndPlay(3)".to_vec());

        assert!(codec.enter());
        assert!(codec.leave());
        assert_eq!(codec.vm().jumps, vec![(0, 2), (0, 3)]);
    }

    #[test]
    fn recursion_depth_limit_enforced() {
        struct RecursiveVm {
            interp: MatroskaScriptInterpretor,
            depth_seen: usize,
        }
        impl ChapterCodecVm for RecursiveVm {
            fn current_chapter(&self) -> Option<(usize, ChapterUid)> {
                None
            }
            fn find_chapter(&self, uid: ChapterUid) -> Option<(usize, ChapterUid)> {
                Some((0, uid))
            }
            fn enter_and_leave(&mut self, _: usize, _: ChapterUid, _: bool) -> bool {
                false
            }
            fn jump_to(&mut self, _: usize, _: ChapterUid) {}
        }

        let mut vm = RecursiveVm {
            interp: MatroskaScriptInterpretor::new(),
            depth_seen: 0,
        };
        // Simulate exceeding M_MS_MAX_DEPTH
        let mut interp = MatroskaScriptInterpretor::new();
        interp.call_depth = M_MS_MAX_DEPTH + 1;
        assert!(!interp.interpret(MatroskaChapterProcessTime::After, b"GotoAndPlay(1)", &mut vm));
        assert_eq!(vm.depth_seen, 0);
        assert_eq!(vm.interp.call_depth(), 0);
    }
}
