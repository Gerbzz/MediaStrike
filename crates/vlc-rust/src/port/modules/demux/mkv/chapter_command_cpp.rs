//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command.cpp`
//! (and its companion interface declarations in `modules/demux/mkv/chapter_command.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/chapter_command.cpp`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;

use crate::prelude::*;

/// Matroska `ChapProcessTime` value: execute command during the chapter.
pub const MATROSKA_CHAPPROCESSTIME_DURING: u32 = 0;
/// Matroska `ChapProcessTime` value: execute command before entering the chapter.
pub const MATROSKA_CHAPPROCESSTIME_BEFORE: u32 = 1;
/// Matroska `ChapProcessTime` value: execute command after leaving the chapter.
pub const MATROSKA_CHAPPROCESSTIME_AFTER: u32 = 2;

/// Matroska `ChapProcessCodecID` value: native Matroska chapter scripts.
pub const MATROSKA_CHAPTER_CODEC_NATIVE: u32 = 0;
/// Matroska `ChapProcessCodecID` value: DVD-Video VM chapter commands.
pub const MATROSKA_CHAPTER_CODEC_DVD: u32 = 1;

/// Unique chapter identifier (`chapter_uid`, Matroska `ChapterUID`).
pub type ChapterUid = u64;

/// Raw chapter process command payload (`KaxChapterProcessData`).
pub type KaxChapterProcessData = Vec<u8>;

/// Raw chapter process private codec configuration (`KaxChapterProcessPrivate`).
pub type KaxChapterProcessPrivate = Vec<u8>;

/// Timing phase when a Matroska chapter process command is executed
/// (`MatroskaChapterProcessTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum MatroskaChapterProcessTime {
    During = MATROSKA_CHAPPROCESSTIME_DURING,
    Before = MATROSKA_CHAPPROCESSTIME_BEFORE,
    After = MATROSKA_CHAPPROCESSTIME_AFTER,
}

impl TryFrom<u32> for MatroskaChapterProcessTime {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            MATROSKA_CHAPPROCESSTIME_DURING => Ok(Self::During),
            MATROSKA_CHAPPROCESSTIME_BEFORE => Ok(Self::Before),
            MATROSKA_CHAPPROCESSTIME_AFTER => Ok(Self::After),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown ChapProcessTime {value}"
            ))),
        }
    }
}

impl From<MatroskaChapterProcessTime> for u32 {
    fn from(value: MatroskaChapterProcessTime) -> Self {
        value as u32
    }
}

impl fmt::Display for MatroskaChapterProcessTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::During => "during",
            Self::Before => "before",
            Self::After => "after",
        };
        write!(f, "{label} ({})", *self as u32)
    }
}

/// Supported Matroska chapter codec identifiers (`enum chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    #[default]
    Native = MATROSKA_CHAPTER_CODEC_NATIVE,
    Dvd = MATROSKA_CHAPTER_CODEC_DVD,
}

impl TryFrom<u32> for ChapterCodecId {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            MATROSKA_CHAPTER_CODEC_NATIVE => Ok(Self::Native),
            MATROSKA_CHAPTER_CODEC_DVD => Ok(Self::Dvd),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported chapter codec id {value}"
            ))),
        }
    }
}

impl fmt::Display for ChapterCodecId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Native => write!(f, "Matroska Native ({})", *self as u32),
            Self::Dvd => write!(f, "DVD ({})", *self as u32),
        }
    }
}

/// Interactive menu navigation keys (`NavivationKey` in `chapter_command.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationKey {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Menu,
    Popup,
}

/// SPU menu highlight parameters (`vlc_spu_highlight_t` summary).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub y_start: i32,
    pub x_end: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Virtual machine host callbacks exposed to chapter codecs (`chapter_codec_vm`).
pub trait ChapterCodecVm {
    /// Locate a chapter by UID across virtual segments, returning `(segment_index, uid)`.
    fn find_vchapter(&mut self, find_uid: ChapterUid) -> Option<(usize, ChapterUid)>;

    /// Jump playback to a chapter inside a virtual segment.
    fn jump_to(&mut self, segment_index: usize, chapter_uid: ChapterUid) -> VlcResult<()>;

    /// Apply SPU highlight coordinates and palette for interactive menus.
    fn set_highlight(&mut self, highlight: &SpuHighlight);
}

/// Parsed Matroska `KaxChapterProcessCommand` element containing optional
/// `ChapProcessTime` and `ChapProcessData` children.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KaxChapterProcessCommand {
    pub process_time: Option<u32>,
    pub process_data: Option<KaxChapterProcessData>,
}

impl KaxChapterProcessCommand {
    /// Creates a command from raw optional child fields.
    pub fn new(process_time: Option<u32>, process_data: Option<KaxChapterProcessData>) -> Self {
        Self {
            process_time,
            process_data,
        }
    }

    /// Creates a valid command with a typed [`MatroskaChapterProcessTime`] and payload.
    pub fn with_time_and_data(
        process_time: MatroskaChapterProcessTime,
        process_data: KaxChapterProcessData,
    ) -> Self {
        Self {
            process_time: Some(process_time.into()),
            process_data: Some(process_data),
        }
    }
}

/// Container and dispatcher for Matroska chapter codec commands
/// (`mkv::chapter_codec_cmds_c`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ChapterCodecCmds {
    pub codec_id: ChapterCodecId,
    pub private_data: Option<KaxChapterProcessPrivate>,
    pub enter_cmds: Vec<KaxChapterProcessData>,
    pub during_cmds: Vec<KaxChapterProcessData>,
    pub leave_cmds: Vec<KaxChapterProcessData>,
    debug_logs: Vec<String>,
}

impl ChapterCodecCmds {
    /// Creates an empty command set for the specified chapter codec.
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            codec_id,
            private_data: None,
            enter_cmds: Vec::new(),
            during_cmds: Vec::new(),
            leave_cmds: Vec::new(),
            debug_logs: Vec::new(),
        }
    }

    /// Sets the `ChapProcessPrivate` blob (`SetPrivate`).
    pub fn set_private(&mut self, private_data: KaxChapterProcessPrivate) {
        self.private_data = Some(private_data);
    }

    /// Validates and classifies a `KaxChapterProcessCommand` into
    /// `during_cmds`, `enter_cmds`, or `leave_cmds` (`AddCommand`).
    ///
    /// Mirrors upstream behavior: missing `ChapProcessData`, missing `ChapProcessTime`,
    /// or `ChapProcessTime >= 3` records a diagnostic message and returns without
    /// modifying command lists.
    pub fn add_command(&mut self, command: &KaxChapterProcessCommand) {
        let _ = self.try_add_command(command);
    }

    /// Validates and classifies a `KaxChapterProcessCommand`, returning `Err`
    /// with the exact diagnostic reason when a mandatory child is missing or
    /// `ChapProcessTime` is out of range (`>= 3`).
    pub fn try_add_command(&mut self, command: &KaxChapterProcessCommand) -> VlcResult<()> {
        let Some(data) = command.process_data.as_ref() else {
            let msg = "missing ChapProcessData".to_string();
            self.debug_logs.push(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        };

        let Some(codec_time) = command.process_time else {
            let msg = "missing ChapProcessTime".to_string();
            self.debug_logs.push(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        };

        let phase = match MatroskaChapterProcessTime::try_from(codec_time) {
            Ok(phase) => phase,
            Err(err) => {
                self.debug_logs
                    .push(format!("unknown ChapProcessTime {codec_time}"));
                return Err(err);
            }
        };

        match phase {
            MatroskaChapterProcessTime::During => self.during_cmds.push(data.clone()),
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(data.clone()),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(data.clone()),
        }

        Ok(())
    }

    /// Default `Enter()` hook: returns whether the codec seeked in the file.
    pub fn enter(&mut self) -> bool {
        false
    }

    /// Default `Leave()` hook: returns whether the codec seeked in the file.
    pub fn leave(&mut self) -> bool {
        false
    }

    /// Default `GetCodecName(bool)` hook.
    pub fn get_codec_name(&self, _translucent: bool) -> String {
        String::new()
    }

    /// Default `GetTitleNumber()` hook.
    pub fn get_title_number(&self) -> i16 {
        -1
    }

    /// Total number of registered commands across all execution phases.
    pub fn total_commands(&self) -> usize {
        self.enter_cmds.len() + self.during_cmds.len() + self.leave_cmds.len()
    }

    /// Diagnostic messages emitted during command ingestion.
    pub fn debug_logs(&self) -> &[String] {
        &self.debug_logs
    }

    /// Clears collected diagnostic messages.
    pub fn clear_debug_logs(&mut self) {
        self.debug_logs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_valid_commands_into_matching_phase_queues() {
        let mut cmds = ChapterCodecCmds::new(ChapterCodecId::Native);
        cmds.set_private(vec![0xDE, 0xAD, 0xBE, 0xEF]);

        cmds.add_command(&KaxChapterProcessCommand::with_time_and_data(
            MatroskaChapterProcessTime::During,
            vec![0x01, 0x02],
        ));
        cmds.add_command(&KaxChapterProcessCommand::with_time_and_data(
            MatroskaChapterProcessTime::Before,
            vec![0x03, 0x04],
        ));
        cmds.add_command(&KaxChapterProcessCommand::with_time_and_data(
            MatroskaChapterProcessTime::After,
            vec![0x05, 0x06],
        ));

        assert_eq!(cmds.private_data.as_deref(), Some(&[0xDE, 0xAD, 0xBE, 0xEF][..]));
        assert_eq!(cmds.during_cmds, vec![vec![0x01, 0x02]]);
        assert_eq!(cmds.enter_cmds, vec![vec![0x03, 0x04]]);
        assert_eq!(cmds.leave_cmds, vec![vec![0x05, 0x06]]);
        assert_eq!(cmds.total_commands(), 3);
        assert!(cmds.debug_logs().is_empty());
    }

    #[test]
    fn ignores_missing_data_or_time_and_logs_diagnostic() {
        let mut cmds = ChapterCodecCmds::new(ChapterCodecId::Dvd);

        let missing_data = KaxChapterProcessCommand::new(Some(MATROSKA_CHAPPROCESSTIME_BEFORE), None);
        cmds.add_command(&missing_data);

        let missing_time = KaxChapterProcessCommand::new(None, Some(vec![0x10]));
        cmds.add_command(&missing_time);

        assert_eq!(cmds.total_commands(), 0);
        assert_eq!(
            cmds.debug_logs(),
            [
                "missing ChapProcessData".to_string(),
                "missing ChapProcessTime".to_string(),
            ]
            .as_slice()
        );
    }

    #[test]
    fn rejects_unknown_process_time_greater_or_equal_to_three() {
        let mut cmds = ChapterCodecCmds::new(ChapterCodecId::Dvd);
        let invalid = KaxChapterProcessCommand::new(Some(3), Some(vec![0xAA, 0xBB]));

        let err = cmds.try_add_command(&invalid).unwrap_err();
        assert_eq!(
            err,
            VlcError::InvalidArg("unknown ChapProcessTime 3".to_string())
        );
        assert_eq!(cmds.total_commands(), 0);
        assert_eq!(
            cmds.debug_logs(),
            ["unknown ChapProcessTime 3".to_string()].as_slice()
        );
    }

    #[test]
    fn defaults_and_enum_conversions_match_upstream_contract() {
        let mut cmds = ChapterCodecCmds::new(ChapterCodecId::Native);
        assert!(!cmds.enter());
        assert!(!cmds.leave());
        assert_eq!(cmds.get_codec_name(false), "");
        assert_eq!(cmds.get_title_number(), -1);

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
        assert!(MatroskaChapterProcessTime::try_from(99).is_err());
        assert_eq!(ChapterCodecId::try_from(1), Ok(ChapterCodecId::Dvd));
        assert!(ChapterCodecId::try_from(42).is_err());
    }
}
