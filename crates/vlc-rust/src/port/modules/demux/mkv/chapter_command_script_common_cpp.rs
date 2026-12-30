//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command_script_common.cpp`
//! (and its companion declarations in `chapter_command_script_common.hpp` / `chapter_command.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/chapter_command_script_common.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme, Khalid Masum
//! - License: LGPL-2.1-or-later
//!
//! Provides the common Matroska chapter script codec dispatch (`Enter` / `Leave`)
//! shared by Matroska Script and Matroska JS chapter command interpreters.

use crate::prelude::*;

/// Matroska `ChapProcessTime` execution phase (`MATROSKA_CHAPPROCESSTIME_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MatroskaChapterProcessTime {
    /// Execute during the chapter (`MATROSKA_CHAPPROCESSTIME_DURING = 0`).
    During = 0,
    /// Execute before entering the chapter (`MATROSKA_CHAPPROCESSTIME_BEFORE = 1`).
    Before = 1,
    /// Execute after leaving the chapter (`MATROSKA_CHAPPROCESSTIME_AFTER = 2`).
    After = 2,
}

pub const MATROSKA_CHAPPROCESSTIME_DURING: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::During;
pub const MATROSKA_CHAPPROCESSTIME_BEFORE: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::Before;
pub const MATROSKA_CHAPPROCESSTIME_AFTER: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::After;

impl TryFrom<u8> for MatroskaChapterProcessTime {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::During),
            1 => Ok(Self::Before),
            2 => Ok(Self::After),
            other => Err(VlcError::InvalidArg(format!(
                "invalid MatroskaChapterProcessTime: {other}"
            ))),
        }
    }
}

/// Matroska chapter codec identifier (`enum chapter_codec_id` in `mkv.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ChapterCodecId {
    /// Matroska Script native codec (`MATROSKA_CHAPTER_CODEC_NATIVE = 0`).
    Native = 0,
    /// DVD command codec (`MATROSKA_CHAPTER_CODEC_DVD = 1`).
    Dvd = 1,
}

pub const MATROSKA_CHAPTER_CODEC_NATIVE: ChapterCodecId = ChapterCodecId::Native;
pub const MATROSKA_CHAPTER_CODEC_DVD: ChapterCodecId = ChapterCodecId::Dvd;

impl TryFrom<u32> for ChapterCodecId {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Native),
            1 => Ok(Self::Dvd),
            other => Err(VlcError::InvalidArg(format!(
                "invalid ChapterCodecId: {other}"
            ))),
        }
    }
}

/// Common byte-buffer storage for a `KaxChapterProcessData` command payload.
pub type ChapterProcessData = Vec<u8>;

/// Sequence of chapter process commands (`ChapterProcess`).
pub type ChapterProcess = Vec<ChapterProcessData>;

/// Common interpreter interface (`mkv::matroska_script_interpreter_common_c`).
pub trait MatroskaScriptInterpreterCommon {
    /// Interprets a single chapter process command payload for the given execution phase.
    ///
    /// Returns `true` if interpreting the command caused a seek / jump.
    fn interpret(&mut self, time: MatroskaChapterProcessTime, command: &[u8]) -> bool;
}

/// Common Matroska chapter script codec container and lifecycle dispatcher
/// (`mkv::matroska_script_codec_common_c` / `mkv::chapter_codec_cmds_c`).
#[derive(Debug, Clone)]
pub struct MatroskaScriptCodecCommon<I: MatroskaScriptInterpreterCommon> {
    codec_id: ChapterCodecId,
    private_data: Option<Vec<u8>>,
    enter_cmds: ChapterProcess,
    during_cmds: ChapterProcess,
    leave_cmds: ChapterProcess,
    interpreter: I,
}

impl<I: MatroskaScriptInterpreterCommon> MatroskaScriptCodecCommon<I> {
    /// Creates a new `MatroskaScriptCodecCommon` bound to `codec_id` and `interpreter`.
    pub fn new(codec_id: ChapterCodecId, interpreter: I) -> Self {
        Self {
            codec_id,
            private_data: None,
            enter_cmds: Vec::new(),
            during_cmds: Vec::new(),
            leave_cmds: Vec::new(),
            interpreter,
        }
    }

    /// Returns the chapter codec identifier (`i_codec_id`).
    pub const fn codec_id(&self) -> ChapterCodecId {
        self.codec_id
    }

    /// Stores the `KaxChapterProcessPrivate` payload (`SetPrivate`).
    pub fn set_private(&mut self, private_data: Vec<u8>) {
        self.private_data = Some(private_data);
    }

    /// Returns the stored `KaxChapterProcessPrivate` payload, if any.
    pub fn private_data(&self) -> Option<&[u8]> {
        self.private_data.as_deref()
    }

    /// Appends a command payload to the list corresponding to `time`.
    pub fn add_command(&mut self, time: MatroskaChapterProcessTime, command: ChapterProcessData) {
        match time {
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(command),
            MatroskaChapterProcessTime::During => self.during_cmds.push(command),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(command),
        }
    }

    /// Returns the registered `Before` (enter) command buffers.
    pub fn enter_cmds(&self) -> &[ChapterProcessData] {
        &self.enter_cmds
    }

    /// Returns the registered `During` command buffers.
    pub fn during_cmds(&self) -> &[ChapterProcessData] {
        &self.during_cmds
    }

    /// Returns the registered `After` (leave) command buffers.
    pub fn leave_cmds(&self) -> &[ChapterProcessData] {
        &self.leave_cmds
    }

    /// Returns a shared reference to the underlying interpreter (`get_interpreter`).
    pub fn interpreter(&self) -> &I {
        &self.interpreter
    }

    /// Returns a mutable reference to the underlying interpreter (`get_interpreter`).
    pub fn interpreter_mut(&mut self) -> &mut I {
        &mut self.interpreter
    }

    /// Runs all non-empty enter commands (`matroska_script_codec_common_c::Enter`).
    ///
    /// Every non-empty command is executed in order without short-circuiting; returns
    /// `true` if any command reported a seek/jump.
    pub fn enter(&mut self) -> bool {
        self.enter_with_logger(|_| {})
    }

    /// Runs all non-empty enter commands while forwarding debug messages to `log`.
    pub fn enter_with_logger<F>(&mut self, log: F) -> bool
    where
        F: FnMut(&str),
    {
        run_chapter_commands(
            &self.enter_cmds,
            &mut self.interpreter,
            MATROSKA_CHAPPROCESSTIME_BEFORE,
            "Matroska Script enter command",
            log,
        )
    }

    /// Runs all non-empty leave commands (`matroska_script_codec_common_c::Leave`).
    ///
    /// Every non-empty command is executed in order without short-circuiting; returns
    /// `true` if any command reported a seek/jump.
    pub fn leave(&mut self) -> bool {
        self.leave_with_logger(|_| {})
    }

    /// Runs all non-empty leave commands while forwarding debug messages to `log`.
    pub fn leave_with_logger<F>(&mut self, log: F) -> bool
    where
        F: FnMut(&str),
    {
        run_chapter_commands(
            &self.leave_cmds,
            &mut self.interpreter,
            MATROSKA_CHAPPROCESSTIME_AFTER,
            "Matroska Script leave command",
            log,
        )
    }
}

fn run_chapter_commands<I, F>(
    commands: &[ChapterProcessData],
    interpreter: &mut I,
    time: MatroskaChapterProcessTime,
    debug_message: &str,
    mut log: F,
) -> bool
where
    I: MatroskaScriptInterpreterCommon,
    F: FnMut(&str),
{
    let mut result = false;
    for cmd in commands {
        if !cmd.is_empty() {
            log(debug_message);
            // Bitwise OR intentionally avoids short-circuiting so all commands run.
            result |= interpreter.interpret(time, cmd.as_slice());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockInterpreter {
        calls: Vec<(MatroskaChapterProcessTime, Vec<u8>)>,
        seek_on_byte: Option<u8>,
    }

    impl MatroskaScriptInterpreterCommon for MockInterpreter {
        fn interpret(&mut self, time: MatroskaChapterProcessTime, command: &[u8]) -> bool {
            self.calls.push((time, command.to_vec()));
            self.seek_on_byte
                .is_some_and(|needle| command.contains(&needle))
        }
    }

    #[test]
    fn enter_and_leave_skip_empty_and_do_not_short_circuit() {
        let interp = MockInterpreter {
            calls: Vec::new(),
            seek_on_byte: Some(b'S'),
        };
        let mut codec = MatroskaScriptCodecCommon::new(MATROSKA_CHAPTER_CODEC_NATIVE, interp);
        codec.add_command(MATROSKA_CHAPPROCESSTIME_BEFORE, Vec::new());
        codec.add_command(MATROSKA_CHAPPROCESSTIME_BEFORE, b"Seek(1)".to_vec());
        codec.add_command(MATROSKA_CHAPPROCESSTIME_BEFORE, b"Next()".to_vec());
        codec.add_command(MATROSKA_CHAPPROCESSTIME_DURING, b"During()".to_vec());
        codec.add_command(MATROSKA_CHAPPROCESSTIME_AFTER, Vec::new());
        codec.add_command(MATROSKA_CHAPPROCESSTIME_AFTER, b"Leave()".to_vec());

        let mut logs = Vec::new();
        assert!(codec.enter_with_logger(|m| logs.push(m.to_string())));
        assert!(!codec.leave_with_logger(|m| logs.push(m.to_string())));

        assert_eq!(
            logs,
            vec![
                "Matroska Script enter command",
                "Matroska Script enter command",
                "Matroska Script leave command",
            ]
        );
        assert_eq!(
            codec.interpreter().calls,
            vec![
                (MATROSKA_CHAPPROCESSTIME_BEFORE, b"Seek(1)".to_vec()),
                (MATROSKA_CHAPPROCESSTIME_BEFORE, b"Next()".to_vec()),
                (MATROSKA_CHAPPROCESSTIME_AFTER, b"Leave()".to_vec()),
            ]
        );
    }

    #[test]
    fn empty_command_lists_return_false_without_invoking_interpreter() {
        let mut codec = MatroskaScriptCodecCommon::new(
            MATROSKA_CHAPTER_CODEC_DVD,
            MockInterpreter::default(),
        );
        codec.add_command(MATROSKA_CHAPPROCESSTIME_BEFORE, Vec::new());
        codec.add_command(MATROSKA_CHAPPROCESSTIME_AFTER, Vec::new());

        assert!(!codec.enter());
        assert!(!codec.leave());
        assert!(codec.interpreter().calls.is_empty());
        assert_eq!(codec.codec_id(), ChapterCodecId::Dvd);
    }

    #[test]
    fn enum_conversions_and_private_data_storage() {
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
            MatroskaChapterProcessTime::try_from(3),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(ChapterCodecId::try_from(0), Ok(ChapterCodecId::Native));
        assert_eq!(ChapterCodecId::try_from(1), Ok(ChapterCodecId::Dvd));
        assert!(matches!(
            ChapterCodecId::try_from(2),
            Err(VlcError::InvalidArg(_))
        ));

        let mut codec = MatroskaScriptCodecCommon::new(
            ChapterCodecId::Native,
            MockInterpreter::default(),
        );
        assert_eq!(codec.private_data(), None);
        codec.set_private(vec![0x01, 0x02, 0x03]);
        assert_eq!(codec.private_data(), Some(&[0x01, 0x02, 0x03][..]));
        assert_eq!(codec.during_cmds().len(), 0);
        assert_eq!(codec.enter_cmds().len(), 0);
        assert_eq!(codec.leave_cmds().len(), 0);
    }
}
