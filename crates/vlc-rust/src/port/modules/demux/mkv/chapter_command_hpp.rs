//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapter_command.hpp`.
//!
//! Copyright (C) 2003-2004 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!          Steve Lhomme <steve.lhomme@free.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Maximum number of entries in `video_palette_t` (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Standard CLUT palette entry count (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Matroska chapter unique identifier (`mkv::chapter_uid`).
pub type ChapterUid = u64;

/// Opaque handle referencing a `mkv::virtual_segment_c` instance inside a `ChapterCodecVm`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VirtualSegmentId(pub usize);

/// Opaque handle referencing a `mkv::virtual_chapter_c` instance inside a `ChapterCodecVm`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VirtualChapterId(pub usize);

/// Matroska chapter process execution timing (`MatroskaChapterProcessTime`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MatroskaChapterProcessTime {
    During = 0,
    Before = 1,
    After = 2,
}

pub const MATROSKA_CHAPPROCESSTIME_DURING: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::During;
pub const MATROSKA_CHAPPROCESSTIME_BEFORE: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::Before;
pub const MATROSKA_CHAPPROCESSTIME_AFTER: MatroskaChapterProcessTime =
    MatroskaChapterProcessTime::After;

impl MatroskaChapterProcessTime {
    /// Returns the numeric EBML `ChapProcessTime` discriminant.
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
            _ => Err(VlcError::InvalidArg(format!(
                "unknown ChapProcessTime {value}"
            ))),
        }
    }
}

/// Matroska chapter codec identifier (`mkv::chapter_codec_id`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum ChapterCodecId {
    #[default]
    Native = 0,
    Dvd = 1,
}

pub const MATROSKA_CHAPTER_CODEC_NATIVE: ChapterCodecId = ChapterCodecId::Native;
pub const MATROSKA_CHAPTER_CODEC_DVD: ChapterCodecId = ChapterCodecId::Dvd;

impl ChapterCodecId {
    /// Returns the numeric `ChapProcessCodecID` discriminant.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for ChapterCodecId {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Native),
            1 => Ok(Self::Dvd),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown chapter_codec_id {value}"
            ))),
        }
    }
}

/// Menu navigation keys (`mkv::NavivationKey` in `chapter_command.hpp`).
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

/// Exact-spelling alias preserving the upstream `mkv::NavivationKey` identifier.
pub type NavivationKey = NavigationKey;

/// Video CLUT palette (`video_palette_t` from `vlc_es.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Subpicture highlight rectangle and palette (`vlc_spu_highlight_t` from `vlc_subpicture.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: VideoPalette,
}

impl VlcSpuHighlight {
    /// Creates a highlight region with an empty default palette.
    pub fn new(x_start: i32, x_end: i32, y_start: i32, y_end: i32) -> Self {
        Self {
            x_start,
            x_end,
            y_start,
            y_end,
            palette: VideoPalette::default(),
        }
    }
}

/// Binary payload of a Matroska `KaxChapterProcessPrivate` element.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KaxChapterProcessPrivate {
    pub data: Vec<u8>,
}

impl KaxChapterProcessPrivate {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// Binary payload of a Matroska `KaxChapterProcessData` element.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KaxChapterProcessData {
    pub data: Vec<u8>,
}

impl KaxChapterProcessData {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// Matroska `KaxChapterProcessCommand` element containing timing and binary command data.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KaxChapterProcessCommand {
    pub process_time: Option<u32>,
    pub data: Option<KaxChapterProcessData>,
}

impl KaxChapterProcessCommand {
    /// Constructs a valid process command for the given timing phase and command bytes.
    pub fn new(process_time: MatroskaChapterProcessTime, data: Vec<u8>) -> Self {
        Self {
            process_time: Some(process_time.as_u32()),
            data: Some(KaxChapterProcessData::new(data)),
        }
    }

    /// Constructs a command from raw optional EBML child fields (for validation testing).
    pub fn from_raw(process_time: Option<u32>, data: Option<Vec<u8>>) -> Self {
        Self {
            process_time,
            data: data.map(KaxChapterProcessData::new),
        }
    }
}

/// Sequence of chapter process command payloads (`ChapterProcess` in `chapter_codec_cmds_c`).
pub type ChapterProcess = Vec<KaxChapterProcessData>;

/// Predicate type matching `mkv::chapter_cmd_match`.
pub type ChapterCmdMatch<'a> = &'a dyn Fn(&ChapterCodecCmdsBase) -> bool;

/// Virtual machine interface exposed to chapter codecs (`mkv::chapter_codec_vm`).
pub trait ChapterCodecVm {
    fn get_current_vsegment(&mut self) -> Option<VirtualSegmentId>;

    fn find_vchapter(&mut self, find_uid: ChapterUid)
        -> Option<(VirtualChapterId, VirtualSegmentId)>;

    fn jump_to(&mut self, segment: VirtualSegmentId, chapter: VirtualChapterId);

    fn browse_codec_private(
        &mut self,
        codec_id: ChapterCodecId,
        matcher: ChapterCmdMatch<'_>,
    ) -> Option<(VirtualChapterId, VirtualSegmentId)>;

    fn set_highlight(&mut self, highlight: &mut VlcSpuHighlight);
}

/// Shared state and command-registration logic of `mkv::chapter_codec_cmds_c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterCodecCmdsBase {
    pub i_codec_id: ChapterCodecId,
    pub p_private_data: Option<KaxChapterProcessPrivate>,
    pub enter_cmds: ChapterProcess,
    pub during_cmds: ChapterProcess,
    pub leave_cmds: ChapterProcess,
    pub debug_logs: Vec<String>,
}

impl ChapterCodecCmdsBase {
    /// Creates a new base command container for `codec_id`.
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            i_codec_id: codec_id,
            p_private_data: None,
            enter_cmds: Vec::new(),
            during_cmds: Vec::new(),
            leave_cmds: Vec::new(),
            debug_logs: Vec::new(),
        }
    }

    /// Returns the codec identifier.
    pub const fn codec_id(&self) -> ChapterCodecId {
        self.i_codec_id
    }

    /// Stores a copy of the chapter codec private data (`SetPrivate`).
    pub fn set_private(&mut self, private_data: KaxChapterProcessPrivate) {
        self.p_private_data = Some(private_data);
    }

    /// Returns the stored chapter codec private data, if any.
    pub fn private_data(&self) -> Option<&KaxChapterProcessPrivate> {
        self.p_private_data.as_ref()
    }

    /// Parses and dispatches a `KaxChapterProcessCommand` into `enter_cmds`,
    /// `during_cmds`, or `leave_cmds` (`AddCommand` from `chapter_command.cpp`).
    pub fn add_command(&mut self, command: &KaxChapterProcessCommand) -> VlcResult<()> {
        let Some(data) = command.data.as_ref() else {
            let msg = "missing ChapProcessData".to_string();
            self.debug_logs.push(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        };

        let Some(raw_time) = command.process_time else {
            let msg = "missing ChapProcessTime".to_string();
            self.debug_logs.push(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        };

        let process_time = match MatroskaChapterProcessTime::try_from(raw_time) {
            Ok(t) => t,
            Err(err) => {
                self.debug_logs
                    .push(format!("unknown ChapProcessTime {raw_time}"));
                return Err(err);
            }
        };

        match process_time {
            MatroskaChapterProcessTime::During => self.during_cmds.push(data.clone()),
            MatroskaChapterProcessTime::Before => self.enter_cmds.push(data.clone()),
            MatroskaChapterProcessTime::After => self.leave_cmds.push(data.clone()),
        }

        Ok(())
    }
}

/// Polymorphic chapter codec command interface (`mkv::chapter_codec_cmds_c`).
pub trait ChapterCodecCmds {
    fn base(&self) -> &ChapterCodecCmdsBase;
    fn base_mut(&mut self) -> &mut ChapterCodecCmdsBase;

    fn codec_id(&self) -> ChapterCodecId {
        self.base().codec_id()
    }

    fn set_private(&mut self, private_data: KaxChapterProcessPrivate) {
        self.base_mut().set_private(private_data);
    }

    fn add_command(&mut self, command: &KaxChapterProcessCommand) -> VlcResult<()> {
        self.base_mut().add_command(command)
    }

    /// Executes enter commands; returns whether the codec has seeked in the file.
    fn enter(&mut self, _vm: &mut dyn ChapterCodecVm) -> bool {
        false
    }

    /// Executes leave commands; returns whether the codec has seeked in the file.
    fn leave(&mut self, _vm: &mut dyn ChapterCodecVm) -> bool {
        false
    }

    fn get_codec_name(&self, _for_title: bool) -> String {
        String::new()
    }

    fn get_title_number(&self) -> i16 {
        -1
    }
}

/// Concrete default implementation of `ChapterCodecCmds` matching the base C++ class.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DefaultChapterCodecCmds {
    pub base: ChapterCodecCmdsBase,
}

impl DefaultChapterCodecCmds {
    pub fn new(codec_id: ChapterCodecId) -> Self {
        Self {
            base: ChapterCodecCmdsBase::new(codec_id),
        }
    }
}

impl ChapterCodecCmds for DefaultChapterCodecCmds {
    fn base(&self) -> &ChapterCodecCmdsBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut ChapterCodecCmdsBase {
        &mut self.base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVm {
        current_seg: Option<VirtualSegmentId>,
        chapters: Vec<(ChapterUid, VirtualChapterId, VirtualSegmentId, ChapterCodecCmdsBase)>,
        jumps: Vec<(VirtualSegmentId, VirtualChapterId)>,
        last_highlight: Option<VlcSpuHighlight>,
    }

    impl ChapterCodecVm for MockVm {
        fn get_current_vsegment(&mut self) -> Option<VirtualSegmentId> {
            self.current_seg
        }

        fn find_vchapter(
            &mut self,
            find_uid: ChapterUid,
        ) -> Option<(VirtualChapterId, VirtualSegmentId)> {
            self.chapters
                .iter()
                .find(|(uid, _, _, _)| *uid == find_uid)
                .map(|(_, ch, seg, _)| (*ch, *seg))
        }

        fn jump_to(&mut self, segment: VirtualSegmentId, chapter: VirtualChapterId) {
            self.jumps.push((segment, chapter));
            self.current_seg = Some(segment);
        }

        fn browse_codec_private(
            &mut self,
            codec_id: ChapterCodecId,
            matcher: ChapterCmdMatch<'_>,
        ) -> Option<(VirtualChapterId, VirtualSegmentId)> {
            self.chapters
                .iter()
                .find(|(_, _, _, cmds)| cmds.codec_id() == codec_id && matcher(cmds))
                .map(|(_, ch, seg, _)| (*ch, *seg))
        }

        fn set_highlight(&mut self, highlight: &mut VlcSpuHighlight) {
            self.last_highlight = Some(highlight.clone());
        }
    }

    #[test]
    fn enum_discriminants_and_conversions() {
        assert_eq!(MatroskaChapterProcessTime::During.as_u32(), 0);
        assert_eq!(MatroskaChapterProcessTime::Before.as_u32(), 1);
        assert_eq!(MatroskaChapterProcessTime::After.as_u32(), 2);
        assert_eq!(
            MatroskaChapterProcessTime::try_from(1),
            Ok(MATROSKA_CHAPPROCESSTIME_BEFORE)
        );
        assert!(MatroskaChapterProcessTime::try_from(3).is_err());

        assert_eq!(ChapterCodecId::Native.as_u32(), 0);
        assert_eq!(ChapterCodecId::Dvd.as_u32(), 1);
        assert_eq!(ChapterCodecId::try_from(1), Ok(MATROSKA_CHAPTER_CODEC_DVD));
        assert!(ChapterCodecId::try_from(2).is_err());

        assert_eq!(NavivationKey::Menu, NavigationKey::Menu);
    }

    #[test]
    fn add_command_routes_by_process_time_and_rejects_invalid() {
        let mut cmds = DefaultChapterCodecCmds::new(ChapterCodecId::Dvd);
        assert_eq!(cmds.codec_id(), ChapterCodecId::Dvd);
        assert_eq!(cmds.get_title_number(), -1);
        assert_eq!(cmds.get_codec_name(false), "");

        cmds.set_private(KaxChapterProcessPrivate::new(vec![0x01, 0x02]));
        assert_eq!(
            cmds.base().private_data().map(KaxChapterProcessPrivate::as_slice),
            Some(&[0x01, 0x02][..])
        );

        cmds.add_command(&KaxChapterProcessCommand::new(
            MatroskaChapterProcessTime::Before,
            vec![0xAA],
        ))
        .unwrap();
        cmds.add_command(&KaxChapterProcessCommand::new(
            MatroskaChapterProcessTime::During,
            vec![0xBB],
        ))
        .unwrap();
        cmds.add_command(&KaxChapterProcessCommand::new(
            MatroskaChapterProcessTime::After,
            vec![0xCC],
        ))
        .unwrap();

        assert_eq!(cmds.base().enter_cmds, vec![KaxChapterProcessData::new(vec![0xAA])]);
        assert_eq!(cmds.base().during_cmds, vec![KaxChapterProcessData::new(vec![0xBB])]);
        assert_eq!(cmds.base().leave_cmds, vec![KaxChapterProcessData::new(vec![0xCC])]);

        assert!(cmds
            .add_command(&KaxChapterProcessCommand::from_raw(Some(0), None))
            .is_err());
        assert!(cmds
            .add_command(&KaxChapterProcessCommand::from_raw(None, Some(vec![1])))
            .is_err());
        assert!(cmds
            .add_command(&KaxChapterProcessCommand::from_raw(Some(99), Some(vec![1])))
            .is_err());
        assert_eq!(cmds.base().debug_logs.len(), 3);
    }

    #[test]
    fn vm_lookup_browse_jump_and_highlight() {
        let mut dvd_cmds = ChapterCodecCmdsBase::new(ChapterCodecId::Dvd);
        dvd_cmds.set_private(KaxChapterProcessPrivate::new(vec![0x30, 0x01]));

        let seg0 = VirtualSegmentId(0);
        let seg1 = VirtualSegmentId(1);
        let ch10 = VirtualChapterId(10);

        let mut vm = MockVm {
            current_seg: Some(seg0),
            chapters: vec![(0xDEAD_BEEF, ch10, seg1, dvd_cmds)],
            jumps: Vec::new(),
            last_highlight: None,
        };

        let mut default_codec = DefaultChapterCodecCmds::new(ChapterCodecId::Native);
        assert!(!default_codec.enter(&mut vm));
        assert!(!default_codec.leave(&mut vm));

        assert_eq!(vm.get_current_vsegment(), Some(seg0));
        assert_eq!(vm.find_vchapter(0xDEAD_BEEF), Some((ch10, seg1)));

        let found = vm.browse_codec_private(ChapterCodecId::Dvd, &|c| {
            c.private_data()
                .is_some_and(|p| p.as_slice().starts_with(&[0x30]))
        });
        assert_eq!(found, Some((ch10, seg1)));

        vm.jump_to(seg1, ch10);
        assert_eq!(vm.get_current_vsegment(), Some(seg1));
        assert_eq!(vm.jumps, vec![(seg1, ch10)]);

        let mut hl = VlcSpuHighlight::new(10, 100, 20, 60);
        hl.palette.entries = 2;
        hl.palette.palette[0] = [255, 255, 255, 255];
        vm.set_highlight(&mut hl);
        assert_eq!(vm.last_highlight.as_ref().map(|h| h.x_end), Some(100));
    }
}
