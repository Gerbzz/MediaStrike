//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command_script.cpp`.
//!
//! Matroska Script Codec for Matroska Chapter Codecs (`GotoAndPlay`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003-2024 VLC authors and VideoLAN
//! - SPDX-License-Identifier: LGPL-2.1-or-later
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>

use std::cell::Cell;

use crate::prelude::*;

/// Maximum Matroska Script call recursion depth (`M_MS_MAX_DEPTH`).
pub const M_MS_MAX_DEPTH: usize = 8;

/// Matroska Script `GotoAndPlay` command identifier (`CMD_MS_GOTO_AND_PLAY`).
pub const CMD_MS_GOTO_AND_PLAY: &str = "GotoAndPlay";

/// Native Matroska chapter codec identifier (`MATROSKA_CHAPTER_CODEC_NATIVE`).
pub const MATROSKA_CHAPTER_CODEC_NATIVE: u32 = 0x00;

/// Matroska chapter unique identifier (`chapter_uid` / `uint64_t`).
pub type ChapterUid = u64;

/// When a Matroska chapter process command is executed (`MatroskaChapterProcessTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MatroskaChapterProcessTime {
    /// `MATROSKA_CHAPPROCESSTIME_DURING`
    During = 0,
    /// `MATROSKA_CHAPPROCESSTIME_BEFORE`
    Before = 1,
    /// `MATROSKA_CHAPPROCESSTIME_AFTER`
    After = 2,
}

/// Parsed Matroska Script command.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MatroskaScriptCommand {
    /// `GotoAndPlay(<chapter_uid>)`
    GotoAndPlay(ChapterUid),
}

thread_local! {
    /// Per-thread recursion counter (`static thread_local int n_call = 0`).
    static N_CALL: Cell<usize> = const { Cell::new(0) };
}

struct CallDepthGuard;

impl Drop for CallDepthGuard {
    fn drop(&mut self) {
        N_CALL.with(|c| c.set(c.get().saturating_sub(1)));
    }
}

/// Virtual machine interface required by the Matroska Script interpreter
/// (`mkv::chapter_codec_vm` + `virtual_segment_c` / `virtual_chapter_c`).
pub trait ChapterCodecVm {
    /// Handle identifying a `virtual_segment_c`.
    type SegmentId: Copy + Eq;
    /// Handle identifying a `virtual_chapter_c`.
    type ChapterId: Copy + Eq;

    /// Returns the active chapter of the current virtual segment
    /// (`vm.GetCurrentVSegment()->CurrentChapter()`).
    fn current_chapter(&self) -> Option<Self::ChapterId>;

    /// Looks up the virtual segment and chapter for `uid`
    /// (`vm.FindVChapter(i_chapter_uid, p_vsegment)`).
    fn find_vchapter(&self, uid: ChapterUid) -> Option<(Self::SegmentId, Self::ChapterId)>;

    /// Executes enter/leave commands on `chapter` (`p_vchapter->EnterAndLeave(...)`).
    ///
    /// Returns `true` if the chapter's enter/leave handler performed a seek/jump.
    fn enter_and_leave_chapter(
        &mut self,
        chapter: Self::ChapterId,
        current_chapter: Option<Self::ChapterId>,
        leave: bool,
    ) -> bool;

    /// Jumps playback to `chapter` within `segment` (`vm.JumpTo(*p_vsegment, *p_vchapter)`).
    fn jump_to(&mut self, segment: Self::SegmentId, chapter: Self::ChapterId);
}

/// Parses a raw Matroska Script `GotoAndPlay(<uid>)` command buffer.
///
/// Mirrors the command-prefix, optional spaces before `'('`, `'(' ... ')'` extraction,
/// and unsigned 64-bit chapter UID parsing in `matroska_script_interpretor_c::Interpret`.
pub fn parse_goto_and_play(command: &[u8]) -> VlcResult<ChapterUid> {
    let sz_command = String::from_utf8_lossy(command);
    if !sz_command.starts_with(CMD_MS_GOTO_AND_PLAY) {
        return Err(VlcError::Unsupported(format!(
            "unsupported Matroska Script command: {sz_command}"
        )));
    }

    let bytes = sz_command.as_bytes();
    let mut open_after = None;
    let mut i = CMD_MS_GOTO_AND_PLAY.len();
    while i < bytes.len() {
        match bytes[i] {
            b' ' => i += 1,
            b'(' => {
                open_after = Some(i + 1);
                break;
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    "extra characters between command and '(' are not supported".into(),
                ));
            }
        }
    }

    let Some(start) = open_after else {
        return Err(VlcError::InvalidArg(
            "missing '(' in GotoAndPlay command".into(),
        ));
    };

    let mut close_idx = None;
    let mut j = start;
    while j < bytes.len() {
        if bytes[j] == b')' {
            close_idx = Some(j);
            break;
        }
        j += 1;
    }

    let Some(end) = close_idx else {
        return Err(VlcError::InvalidArg(
            "missing ')' in GotoAndPlay command".into(),
        ));
    };

    if start >= end {
        return Err(VlcError::InvalidArg(
            "empty chapter UID in GotoAndPlay command".into(),
        ));
    }

    let arg = sz_command[start..end].trim();
    if arg.is_empty() {
        return Err(VlcError::InvalidArg(
            "blank chapter UID in GotoAndPlay command".into(),
        ));
    }

    arg.parse::<ChapterUid>().map_err(|err| {
        VlcError::InvalidArg(format!("invalid chapter UID '{arg}' in GotoAndPlay: {err}"))
    })
}

/// Parses a raw Matroska Script buffer into a [`MatroskaScriptCommand`].
pub fn parse_command(command: &[u8]) -> VlcResult<MatroskaScriptCommand> {
    parse_goto_and_play(command).map(MatroskaScriptCommand::GotoAndPlay)
}

/// Matroska Script command interpreter (`mkv::matroska_script_interpretor_c`).
#[derive(Debug, Default, Clone)]
pub struct MatroskaScriptInterpreter {
    debug_log: Vec<String>,
}

impl MatroskaScriptInterpreter {
    /// Creates a new [`MatroskaScriptInterpreter`].
    pub fn new() -> Self {
        Self {
            debug_log: Vec::new(),
        }
    }

    /// Returns recorded `vlc_debug` lines emitted by this interpreter instance.
    pub fn debug_logs(&self) -> &[String] {
        &self.debug_log
    }

    /// Clears recorded `vlc_debug` lines.
    pub fn clear_logs(&mut self) {
        self.debug_log.clear();
    }

    /// Interprets a Matroska Script binary command (`matroska_script_interpretor_c::Interpret`).
    ///
    /// Enforces per-thread recursion depth `<= M_MS_MAX_DEPTH`, parses `GotoAndPlay(<uid>)`,
    /// resolves the target virtual chapter via `vm`, guards against self-enter loops when
    /// `time == MatroskaChapterProcessTime::Before`, and delegates chapter transitions or jumps.
    pub fn interpret<V: ChapterCodecVm>(
        &mut self,
        vm: &mut V,
        time: MatroskaChapterProcessTime,
        command: &[u8],
    ) -> bool {
        let depth_exceeded = N_CALL.with(|cell| {
            let current = cell.get();
            if current > M_MS_MAX_DEPTH {
                true
            } else {
                cell.set(current + 1);
                false
            }
        });
        if depth_exceeded {
            return false;
        }
        let _guard = CallDepthGuard;

        let sz_command = String::from_utf8_lossy(command);
        self.debug_log.push(format!("command : {sz_command}"));

        let Ok(chapter_uid) = parse_goto_and_play(command) else {
            return false;
        };

        let Some((vsegment, vchapter)) = vm.find_vchapter(chapter_uid) else {
            self.debug_log
                .push(format!("Chapter {chapter_uid} not found"));
            return false;
        };

        let current_chapter = vm.current_chapter();
        if Some(vchapter) == current_chapter {
            if time == MatroskaChapterProcessTime::Before {
                // The enter command is entering itself; avoid an infinite loop.
                return false;
            }
            vm.jump_to(vsegment, vchapter);
        } else if !vm.enter_and_leave_chapter(vchapter, current_chapter, false) {
            vm.jump_to(vsegment, vchapter);
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockVm {
        chapters: HashMap<ChapterUid, (u32, u32)>,
        current: Option<u32>,
        jumps: Vec<(u32, u32)>,
        enter_returns: bool,
        enter_calls: usize,
        recurse_remaining: usize,
        max_depth_seen: usize,
    }

    impl ChapterCodecVm for MockVm {
        type SegmentId = u32;
        type ChapterId = u32;

        fn current_chapter(&self) -> Option<Self::ChapterId> {
            self.current
        }

        fn find_vchapter(&self, uid: ChapterUid) -> Option<(Self::SegmentId, Self::ChapterId)> {
            self.chapters.get(&uid).copied()
        }

        fn enter_and_leave_chapter(
            &mut self,
            _chapter: Self::ChapterId,
            _current_chapter: Option<Self::ChapterId>,
            _leave: bool,
        ) -> bool {
            self.enter_calls += 1;
            let cur_depth = N_CALL.with(|c| c.get());
            if cur_depth > self.max_depth_seen {
                self.max_depth_seen = cur_depth;
            }
            if self.recurse_remaining > 0 {
                self.recurse_remaining -= 1;
                let mut nested = MatroskaScriptInterpreter::new();
                return nested.interpret(
                    self,
                    MatroskaChapterProcessTime::During,
                    b"GotoAndPlay(2)",
                );
            }
            self.enter_returns
        }

        fn jump_to(&mut self, segment: Self::SegmentId, chapter: Self::ChapterId) {
            self.jumps.push((segment, chapter));
        }
    }

    #[test]
    fn test_parse_goto_and_play_variants() {
        assert_eq!(
            parse_command(b"GotoAndPlay(123456789012345)"),
            Ok(MatroskaScriptCommand::GotoAndPlay(123456789012345))
        );
        assert_eq!(parse_goto_and_play(b"GotoAndPlay   ( 42 )"), Ok(42));
        assert!(parse_goto_and_play(b"GotoAndPlayExtra(42)").is_err());
        assert!(parse_goto_and_play(b"GotoAndPlay()").is_err());
        assert!(parse_goto_and_play(b"GotoAndPlay(42").is_err());
        assert!(parse_goto_and_play(b"GotoAndPlay(abc)").is_err());
        assert!(parse_goto_and_play(b"UnknownCmd(1)").is_err());
    }

    #[test]
    fn test_interpret_chapter_not_found() {
        let mut vm = MockVm::default();
        let mut interp = MatroskaScriptInterpreter::new();
        assert!(!interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            b"GotoAndPlay(999)",
        ));
        assert!(vm.jumps.is_empty());
        assert_eq!(interp.debug_logs().len(), 2);
        assert_eq!(interp.debug_logs()[1], "Chapter 999 not found");
    }

    #[test]
    fn test_interpret_other_chapter_enter_and_jump() {
        let mut vm = MockVm {
            current: Some(1),
            ..Default::default()
        };
        vm.chapters.insert(200, (7, 2));

        let mut interp = MatroskaScriptInterpreter::new();
        assert!(interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            b"GotoAndPlay(200)",
        ));
        assert_eq!(vm.enter_calls, 1);
        assert_eq!(vm.jumps, vec![(7, 2)]);

        // If EnterAndLeave handles the transition (returns true), JumpTo is skipped.
        vm.jumps.clear();
        vm.enter_returns = true;
        assert!(interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::After,
            b"GotoAndPlay(200)",
        ));
        assert_eq!(vm.enter_calls, 2);
        assert!(vm.jumps.is_empty());
    }

    #[test]
    fn test_interpret_self_chapter_before_avoids_infinite_loop() {
        let mut vm = MockVm {
            current: Some(5),
            ..Default::default()
        };
        vm.chapters.insert(55, (1, 5));

        let mut interp = MatroskaScriptInterpreter::new();
        assert!(!interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::Before,
            b"GotoAndPlay(55)",
        ));
        assert!(vm.jumps.is_empty());

        assert!(interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            b"GotoAndPlay(55)",
        ));
        assert_eq!(vm.jumps, vec![(1, 5)]);
    }

    #[test]
    fn test_interpret_enforces_max_recursion_depth() {
        let mut vm = MockVm {
            current: Some(1),
            recurse_remaining: 20,
            ..Default::default()
        };
        vm.chapters.insert(2, (3, 2));

        let mut interp = MatroskaScriptInterpreter::new();
        assert!(interp.interpret(
            &mut vm,
            MatroskaChapterProcessTime::During,
            b"GotoAndPlay(2)",
        ));
        // Initial call sets N_CALL=1; calls up to N_CALL <= M_MS_MAX_DEPTH (8) are accepted,
        // meaning 9 total active frames (depth 1..=9) before the 10th call hits > 8 and returns false.
        assert_eq!(vm.max_depth_seen, M_MS_MAX_DEPTH + 1);
        // On the deepest accepted call, nested interpret returned false, so it fell back to jump_to.
        assert_eq!(vm.jumps, vec![(3, 2)]);
        // RAII guard must restore N_CALL back to 0.
        assert_eq!(N_CALL.with(|c| c.get()), 0);
    }
}
