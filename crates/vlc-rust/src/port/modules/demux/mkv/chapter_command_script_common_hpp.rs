//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command_script_common.hpp`.
//!
//! Copyright (C) 2003-2024 VLC authors and VideoLAN
//! SPDX-License-Identifier: LGPL-2.1-or-later
//!
//! Upstream authors:
//! - Laurent Aimar <fenrir@via.ecp.fr>
//! - Steve Lhomme <steve.lhomme@free.fr>
//!
//! Provides the common Matroska chapter script interpreter interface
//! (`MatroskaScriptInterpreterCommon`), chapter command container
//! (`ChapterCodecCmds`), VM/logger abstractions (`ChapterCodecVm`,
//! `ChapterLogger`), and shared codec base (`MatroskaScriptCodecCommon` /
//! `MatroskaScriptCodec`) used by MatroskaScript and Matroska JS chapter codecs.

use crate::prelude::*;
use std::fmt;

/// Matroska chapter process codec identifier (`enum chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChapterCodecId {
    /// Matroska Script codec (`MATROSKA_CODEC_ID_SCRIPT = 0`).
    MatroskaScript,
    /// DVD Menu chapter codec (`MATROSKA_CODEC_ID_DVD = 1`).
    DvdMenu,
    /// Any other codec identifier specified in `ChapterProcessCodecID`.
    Custom(u32),
}

impl ChapterCodecId {
    /// Raw Matroska codec ID for Matroska Script.
    pub const MATROSKA_SCRIPT_ID: u32 = 0;
    /// Raw Matroska codec ID for DVD Menu commands.
    pub const DVD_MENU_ID: u32 = 1;

    /// Converts a raw `ChapterProcessCodecID` integer into [`ChapterCodecId`].
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            Self::MATROSKA_SCRIPT_ID => Self::MatroskaScript,
            Self::DVD_MENU_ID => Self::DvdMenu,
            other => Self::Custom(other),
        }
    }

    /// Returns the raw `ChapterProcessCodecID` integer value.
    pub const fn to_raw(self) -> u32 {
        match self {
            Self::MatroskaScript => Self::MATROSKA_SCRIPT_ID,
            Self::DvdMenu => Self::DVD_MENU_ID,
            Self::Custom(id) => id,
        }
    }
}

impl Default for ChapterCodecId {
    fn default() -> Self {
        Self::MatroskaScript
    }
}

/// Execution phase for a Matroska chapter process command (`MatroskaChapterProcessTime`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MatroskaChapterProcessTime {
    /// Execute while playback is inside the chapter (`MATROSKA_CHAPPROCESSTIME_DURING = 0`).
    #[default]
    During = 0,
    /// Execute when entering the chapter (`MATROSKA_CHAPPROCESSTIME_BEFORE = 1`).
    Before = 1,
    /// Execute when leaving the chapter (`MATROSKA_CHAPPROCESSTIME_AFTER = 2`).
    After = 2,
}

impl MatroskaChapterProcessTime {
    /// Returns the raw numeric `MatroskaChapterProcessTime` discriminant.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for MatroskaChapterProcessTime {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::During),
            1 => Ok(Self::Before),
            2 => Ok(Self::After),
            other => Err(VlcError::InvalidArg(format!(
                "invalid MatroskaChapterProcessTime value: {other}"
            ))),
        }
    }
}

impl fmt::Display for MatroskaChapterProcessTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::During => f.write_str("during"),
            Self::Before => f.write_str("before"),
            Self::After => f.write_str("after"),
        }
    }
}

/// SPU highlight state passed to [`ChapterCodecVm::set_highlight`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ChapterHighlight {
    pub palette: [u32; 4],
    pub sx: i32,
    pub sy: i32,
    pub ex: i32,
    pub ey: i32,
    pub pts: VlcTick,
}

/// Logger abstraction mirroring `struct vlc_logger *` passed to chapter codecs.
pub trait ChapterLogger {
    /// Records a debug diagnostic message for chapter command execution.
    fn debug(&mut self, message: &str);
}

/// No-op logger used when no `vlc_logger` sink is attached.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct NoopChapterLogger;

impl ChapterLogger for NoopChapterLogger {
    fn debug(&mut self, _message: &str) {}
}

/// In-memory logger collecting debug messages for inspection and testing.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct BufferedChapterLogger {
    pub entries: Vec<String>,
}

impl BufferedChapterLogger {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ChapterLogger for BufferedChapterLogger {
    fn debug(&mut self, message: &str) {
        self.entries.push(message.to_owned());
    }
}

/// Chapter codec VM abstraction mirroring `mkv::chapter_codec_vm`.
pub trait ChapterCodecVm {
    /// Returns the identifier of the current virtual segment, if any.
    fn current_vsegment_id(&self) -> Option<u64>;

    /// Looks up a chapter by UID and returns `(segment_id, chapter_uid)` if found.
    fn find_vchapter(&self, chapter_uid: u64) -> Option<(u64, u64)>;

    /// Jumps playback to the specified virtual segment and chapter UID.
    fn jump_to(&mut self, segment_id: u64, chapter_uid: u64) -> VlcResult<()>;

    /// Searches chapter codec private data matching a predicate and returns `(segment_id, chapter_uid)`.
    fn browse_codec_private(
        &self,
        codec_id: ChapterCodecId,
        private_data: &[u8],
    ) -> Option<(u64, u64)>;

    /// Applies an SPU highlight rectangle/palette update (`SetHighlight`).
    fn set_highlight(&mut self, highlight: &ChapterHighlight) -> VlcResult<()>;
}

/// Common Matroska script interpreter interface (`mkv::matroska_script_interpreter_common_c`).
pub trait MatroskaScriptInterpreterCommon {
    /// Interprets a binary chapter process command for the given process time.
    ///
    /// Mirrors `virtual bool Interpret(MatroskaChapterProcessTime time, const binary *p_command, size_t i_size) = 0`.
    /// Returns `true` if interpreting the command caused a seek/jump in the stream.
    fn interpret(&mut self, time: MatroskaChapterProcessTime, command: &[u8]) -> bool;
}

/// Shared protected state carried by `matroska_script_interpreter_common_c`
/// (`struct vlc_logger *l` and `chapter_codec_vm &vm`).
pub struct MatroskaScriptInterpreterState<'a, V: ChapterCodecVm> {
    pub logger: Option<&'a mut dyn ChapterLogger>,
    pub vm: &'a mut V,
}

impl<V: ChapterCodecVm + fmt::Debug> fmt::Debug for MatroskaScriptInterpreterState<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatroskaScriptInterpreterState")
            .field("has_logger", &self.logger.is_some())
            .field("vm", &self.vm)
            .finish()
    }
}

impl<'a, V: ChapterCodecVm> MatroskaScriptInterpreterState<'a, V> {
    /// Constructs interpreter state referencing an optional logger and the chapter VM.
    pub fn new(logger: Option<&'a mut dyn ChapterLogger>, vm: &'a mut V) -> Self {
        Self { logger, vm }
    }

    /// Emits a debug log line if a logger is attached.
    pub fn log_debug(&mut self, message: &str) {
        if let Some(logger) = self.logger.as_deref_mut() {
            logger.debug(message);
        }
    }
}

/// Base command storage mirroring `mkv::chapter_codec_cmds_c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterCodecCmds {
    pub codec_id: ChapterCodecId,
    pub private_data: Option<Vec<u8>>,
    pub enter_cmds: Vec<Vec<u8>>,
    pub during_cmds: Vec<Vec<u8>>,
    pub leave_cmds: Vec<Vec<u8>>,
}

impl ChapterCodecCmds {
    /// Creates an empty command container for `codec_id`.
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            codec_id,
            private_data: None,
            enter_cmds: Vec::new(),
            during_cmds: Vec::new(),
            leave_cmds: Vec::new(),
        }
    }

    /// Stores `KaxChapterProcessPrivate` payload bytes (`SetPrivate`).
    pub fn set_private(&mut self, private_data: Vec<u8>) {
        self.private_data = Some(private_data);
    }

    /// Appends a `KaxChapterProcessCommand` payload to the list corresponding to `time` (`AddCommand`).
    pub fn add_command(&mut self, time: MatroskaChapterProcessTime, data: Vec<u8>) {
        match time {
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(data),
            MatroskaChapterProcessTime::During => self.during_cmds.push(data),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(data),
        }
    }

    /// Returns the registered `Before` (enter) command buffers.
    pub fn enter_commands(&self) -> &[Vec<u8>] {
        &self.enter_cmds
    }

    /// Returns the registered `During` command buffers.
    pub fn during_commands(&self) -> &[Vec<u8>] {
        &self.during_cmds
    }

    /// Returns the registered `After` (leave) command buffers.
    pub fn leave_commands(&self) -> &[Vec<u8>] {
        &self.leave_cmds
    }

    /// Default `chapter_codec_cmds_c::GetCodecName` implementation.
    pub fn default_codec_name(&self, _translate: bool) -> &str {
        ""
    }

    /// Default `chapter_codec_cmds_c::GetTitleNumber` implementation.
    pub fn default_title_number(&self) -> i16 {
        -1
    }
}

/// Disjoint references yielded by [`MatroskaScriptCodecCommon::codec_parts_mut`] so
/// `Enter()` and `Leave()` can access commands, logger, and interpreter concurrently.
pub struct MatroskaScriptCodecParts<'a> {
    pub cmds: &'a ChapterCodecCmds,
    pub logger: Option<&'a mut dyn ChapterLogger>,
    pub interpreter: &'a mut dyn MatroskaScriptInterpreterCommon,
}

/// Executes a slice of chapter process commands against `interpreter`, matching the
/// exact non-short-circuiting `f_result |= get_interpreter().Interpret(...)` loop
/// from `matroska_script_codec_common_c::Enter` / `Leave`.
pub fn execute_chapter_commands(
    time: MatroskaChapterProcessTime,
    commands: &[Vec<u8>],
    debug_label: &str,
    mut logger: Option<&mut dyn ChapterLogger>,
    interpreter: &mut dyn MatroskaScriptInterpreterCommon,
) -> bool {
    let mut result = false;
    for cmd in commands {
        if !cmd.is_empty() {
            if let Some(log) = logger.as_deref_mut() {
                log.debug(debug_label);
            }
            result |= interpreter.interpret(time, cmd.as_slice());
        }
    }
    result
}

/// Common Matroska script chapter codec interface (`mkv::matroska_script_codec_common_c`).
pub trait MatroskaScriptCodecCommon {
    /// Returns immutable access to the underlying [`ChapterCodecCmds`] base data.
    fn cmds(&self) -> &ChapterCodecCmds;

    /// Returns mutable access to the underlying [`ChapterCodecCmds`] base data.
    fn cmds_mut(&mut self) -> &mut ChapterCodecCmds;

    /// Returns disjoint borrows of the commands, optional logger, and script interpreter
    /// (safe equivalent of `get_interpreter()` combined with inherited `chapter_codec_cmds_c` members).
    fn codec_parts_mut(&mut self) -> MatroskaScriptCodecParts<'_>;

    /// Executes all `Before` (`enter_cmds`) commands via the interpreter (`Enter()`).
    ///
    /// Returns `true` if any command caused a seek.
    fn enter(&mut self) -> bool {
        let parts = self.codec_parts_mut();
        execute_chapter_commands(
            MatroskaChapterProcessTime::Before,
            parts.cmds.enter_commands(),
            "Matroska Script enter command",
            parts.logger,
            parts.interpreter,
        )
    }

    /// Executes all `After` (`leave_cmds`) commands via the interpreter (`Leave()`).
    ///
    /// Returns `true` if any command caused a seek.
    fn leave(&mut self) -> bool {
        let parts = self.codec_parts_mut();
        execute_chapter_commands(
            MatroskaChapterProcessTime::After,
            parts.cmds.leave_commands(),
            "Matroska Script leave command",
            parts.logger,
            parts.interpreter,
        )
    }
}

/// Concrete self-contained implementation wrapper for `mkv::matroska_script_codec_common_c`
/// pairing a [`ChapterCodecCmds`] command store, optional logger, and interpreter `I`.
#[derive(Debug)]
pub struct MatroskaScriptCodec<I, L = NoopChapterLogger>
where
    I: MatroskaScriptInterpreterCommon,
    L: ChapterLogger,
{
    pub cmds: ChapterCodecCmds,
    pub logger: Option<L>,
    pub interpreter: I,
}

impl<I, L> MatroskaScriptCodec<I, L>
where
    I: MatroskaScriptInterpreterCommon,
    L: ChapterLogger,
{
    /// Constructs a new codec instance with `codec_id`, optional `logger`, and `interpreter`.
    pub fn new(codec_id: ChapterCodecId, logger: Option<L>, interpreter: I) -> Self {
        Self {
            cmds: ChapterCodecCmds::new(codec_id),
            logger,
            interpreter,
        }
    }

    /// Returns a mutable reference to the concrete interpreter (`get_interpreter()`).
    pub fn get_interpreter(&mut self) -> &mut I {
        &mut self.interpreter
    }

    /// Returns an immutable reference to the concrete interpreter.
    pub fn interpreter(&self) -> &I {
        &self.interpreter
    }
}

impl<I, L> MatroskaScriptCodecCommon for MatroskaScriptCodec<I, L>
where
    I: MatroskaScriptInterpreterCommon,
    L: ChapterLogger,
{
    fn cmds(&self) -> &ChapterCodecCmds {
        &self.cmds
    }

    fn cmds_mut(&mut self) -> &mut ChapterCodecCmds {
        &mut self.cmds
    }

    fn codec_parts_mut(&mut self) -> MatroskaScriptCodecParts<'_> {
        let logger = self.logger.as_mut().map(|l| l as &mut dyn ChapterLogger);
        MatroskaScriptCodecParts {
            cmds: &self.cmds,
            logger,
            interpreter: &mut self.interpreter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingInterpreter {
        calls: Vec<(MatroskaChapterProcessTime, Vec<u8>)>,
        seek_on_first_byte: u8,
    }

    impl MatroskaScriptInterpreterCommon for RecordingInterpreter {
        fn interpret(&mut self, time: MatroskaChapterProcessTime, command: &[u8]) -> bool {
            self.calls.push((time, command.to_vec()));
            command.first().copied() == Some(self.seek_on_first_byte)
        }
    }

    struct DummyVm {
        current_seg: Option<u64>,
        jumped: Vec<(u64, u64)>,
        last_highlight: Option<ChapterHighlight>,
    }

    impl ChapterCodecVm for DummyVm {
        fn current_vsegment_id(&self) -> Option<u64> {
            self.current_seg
        }

        fn find_vchapter(&self, chapter_uid: u64) -> Option<(u64, u64)> {
            self.current_seg.map(|seg| (seg, chapter_uid))
        }

        fn jump_to(&mut self, segment_id: u64, chapter_uid: u64) -> VlcResult<()> {
            self.jumped.push((segment_id, chapter_uid));
            Ok(())
        }

        fn browse_codec_private(
            &self,
            codec_id: ChapterCodecId,
            private_data: &[u8],
        ) -> Option<(u64, u64)> {
            if codec_id == ChapterCodecId::MatroskaScript && !private_data.is_empty() {
                self.current_seg.map(|seg| (seg, 1))
            } else {
                None
            }
        }

        fn set_highlight(&mut self, highlight: &ChapterHighlight) -> VlcResult<()> {
            self.last_highlight = Some(highlight.clone());
            Ok(())
        }
    }

    #[test]
    fn chapter_process_time_and_codec_id_roundtrip() {
        assert_eq!(MatroskaChapterProcessTime::During.as_u32(), 0);
        assert_eq!(MatroskaChapterProcessTime::Before.as_u32(), 1);
        assert_eq!(MatroskaChapterProcessTime::After.as_u32(), 2);

        assert_eq!(
            MatroskaChapterProcessTime::try_from(0),
            Ok(MatroskaChapterProcessTime::During)
        );
        assert_eq!(
            MatroskaChapterProcessTime::try_from(1),
            Ok(MatroskaChapterProcessTime::Before)
        );
        assert_eq!(
            MatroskaChapterProcessTime::try_from(2),
            Ok(MatroskaChapterProcessTime::After)
        );
        assert!(matches!(
            MatroskaChapterProcessTime::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(ChapterCodecId::from_raw(0), ChapterCodecId::MatroskaScript);
        assert_eq!(ChapterCodecId::from_raw(1), ChapterCodecId::DvdMenu);
        assert_eq!(ChapterCodecId::from_raw(42), ChapterCodecId::Custom(42));
        assert_eq!(ChapterCodecId::Custom(42).to_raw(), 42);
    }

    #[test]
    fn enter_and_leave_execute_all_non_empty_commands_without_short_circuit() {
        let interp = RecordingInterpreter {
            calls: Vec::new(),
            seek_on_first_byte: 0xAA,
        };
        let mut codec = MatroskaScriptCodec::new(
            ChapterCodecId::MatroskaScript,
            Some(BufferedChapterLogger::new()),
            interp,
        );

        codec.cmds_mut().set_private(vec![0x01, 0x02]);
        codec
            .cmds_mut()
            .add_command(MatroskaChapterProcessTime::Before, Vec::new());
        codec
            .cmds_mut()
            .add_command(MatroskaChapterProcessTime::Before, vec![0xAA, 0x01]);
        codec
            .cmds_mut()
            .add_command(MatroskaChapterProcessTime::Before, vec![0xBB, 0x02]);
        codec
            .cmds_mut()
            .add_command(MatroskaChapterProcessTime::During, vec![0xCC]);
        codec
            .cmds_mut()
            .add_command(MatroskaChapterProcessTime::After, Vec::new());
        codec
            .cmds_mut()
            .add_command(MatroskaChapterProcessTime::After, vec![0xDD, 0x03]);

        assert!(codec.enter());
        assert!(!codec.leave());

        assert_eq!(
            codec.interpreter().calls,
            vec![
                (MatroskaChapterProcessTime::Before, vec![0xAA, 0x01]),
                (MatroskaChapterProcessTime::Before, vec![0xBB, 0x02]),
                (MatroskaChapterProcessTime::After, vec![0xDD, 0x03]),
            ]
        );
        let logs = &codec.logger.as_ref().expect("logger attached").entries;
        assert_eq!(
            logs,
            &vec![
                "Matroska Script enter command".to_string(),
                "Matroska Script enter command".to_string(),
                "Matroska Script leave command".to_string(),
            ]
        );
    }

    #[test]
    fn interpreter_state_logs_and_drives_vm() {
        let mut logger = BufferedChapterLogger::new();
        let mut vm = DummyVm {
            current_seg: Some(7),
            jumped: Vec::new(),
            last_highlight: None,
        };

        let mut state = MatroskaScriptInterpreterState::new(Some(&mut logger), &mut vm);
        state.log_debug("interpreting GotoAndPlay");
        let target = state
            .vm
            .find_vchapter(42)
            .expect("chapter lookup in active segment");
        state
            .vm
            .jump_to(target.0, target.1)
            .expect("jump_to succeeds");

        let highlight = ChapterHighlight {
            pts: vlc_tick_from_ms(250),
            ..ChapterHighlight::default()
        };
        state
            .vm
            .set_highlight(&highlight)
            .expect("set_highlight succeeds");

        assert_eq!(logger.entries, vec!["interpreting GotoAndPlay"]);
        assert_eq!(vm.jumped, vec![(7, 42)]);
        assert_eq!(
            vm.last_highlight.as_ref().map(|h| h.pts),
            Some(vlc_tick_from_ms(250))
        );
    }
}
