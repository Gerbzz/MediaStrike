//! Pure-Rust port of `videolan/vlc` `modules/access/vcd/vcd.c` (~507 LOC).
//!
//! VCD / SVCD input access module (`vcd://`, `svcd://`) handling MRL parsing,
//! TOC inspection, entry-point chapter mapping (`ENTRYVCD` / `ENTRYSVD`),
//! multi-sector block reading with bad-sector recovery, seeking, and stream
//! control queries.
//!
//! # Upstream Provenance
//! - Source: `modules/access/vcd/vcd.c` (with supporting sector/TOC definitions
//!   from `modules/access/vcd/cdrom.h`)
//! - Copyright (C) 2000-2011 VLC authors and VideoLAN
//! - Author: Johan Bilien <jobi@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;
use std::collections::BTreeMap;

/// Usage hint string matching upstream `HELP_TEXT`.
pub const HELP_TEXT: &str = "Usage hint: [vcd:][device][#[title][,[chapter]]]";

/// Module metadata constants matching `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "VCD";
pub const MODULE_DESCRIPTION: &str = "VCD input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_CAPABILITY_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: [&str; 2] = ["vcd", "svcd"];

/// How many blocks `VcdAccess::read_block` reads per iteration (`VCD_BLOCKS_ONCE`).
pub const VCD_BLOCKS_ONCE: usize = 20;

/// Raw CD sector size in bytes (`CD_RAW_SECTOR_SIZE`).
pub const CD_RAW_SECTOR_SIZE: usize = 2352;

/// Mode 1 CD-ROM data size in bytes (`CD_ROM_MODE1_DATA_SIZE` / `CD_SECTOR_SIZE`).
pub const CD_SECTOR_SIZE: usize = 2048;

/// Mode 2 Form 2 XA data size in bytes (`CD_ROM_XA_MODE2_F2_DATA_SIZE` / `VCD_DATA_SIZE`).
pub const VCD_DATA_SIZE: usize = 2324;

/// Bytes read in one full `VCD_BLOCKS_ONCE` batch (`VCD_DATA_ONCE`).
pub const VCD_DATA_ONCE: usize = VCD_BLOCKS_ONCE * VCD_DATA_SIZE;

/// LBA sector containing the VCD entry points table (`VCD_ENTRIES_SECTOR`).
pub const VCD_ENTRIES_SECTOR: i32 = 151;

/// Maximum number of titles tracked in a VCD (`access_sys_t::titles[99]`).
pub const VCD_MAX_TITLES: usize = 99;

/// Maximum number of entry points allowed in an entry sector (`entries_sect_t::entry[500]`).
pub const VCD_MAX_ENTRIES: usize = 500;

/// Number of CDDA frames per second (`CD_ROM_CDDA_FRAMES` = `(44100 * 4) / 2352 = 75`).
pub const CD_ROM_CDDA_FRAMES: i32 = (44100 * 4) / CD_RAW_SECTOR_SIZE as i32;

/// Content MIME type reported by `STREAM_GET_CONTENT_TYPE`.
pub const VCD_CONTENT_TYPE: &str = "video/MP2P";

/// Entry sector signature for Video CD (`"ENTRYVCD"`).
pub const ENTRY_ID_VCD: &[u8; 8] = b"ENTRYVCD";

/// Entry sector signature for Super Video CD (`"ENTRYSVD"`).
pub const ENTRY_ID_SVCD: &[u8; 8] = b"ENTRYSVD";

/// Disc sector read mode (`enum { CDDA_TYPE = 0, VCD_TYPE = 1 }` in `cdrom.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VcdDiscType {
    Cdda = 0,
    Vcd = 1,
}

/// Single TOC track sector descriptor (`vcddev_sector_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VcdSectorEntry {
    pub lba: i32,
    pub control: i32,
}

/// Disc Table of Contents (`vcddev_toc_t`).
///
/// `sectors` contains `tracks + 1` entries when valid, where `sectors[i]` is the
/// start LBA of track `i` and `sectors[tracks]` is the lead-out LBA.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VcdToc {
    pub tracks: i32,
    pub sectors: Vec<VcdSectorEntry>,
    pub first_track: i32,
    pub last_track: i32,
}

impl VcdToc {
    /// Returns the number of usable movie titles (`USABLE_TITLES(tracks)` = `tracks - 1`).
    ///
    /// Track 0 is the ISO/VCD filesystem track and is skipped.
    pub fn usable_titles(&self) -> usize {
        if self.tracks <= 1 {
            0
        } else {
            let max_by_sectors = self.sectors.len().saturating_sub(2);
            ((self.tracks - 1) as usize).min(max_by_sectors)
        }
    }
}

/// Minute/Second/Frame BCD location (`msf_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Msf {
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
}

/// One entry point record inside an `entries_sect_t` sector.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EntryPointRecord {
    pub track: u8,
    pub msf: Msf,
}

/// Parsed VCD/SVCD entry points sector (`entries_sect_t`, 2048 bytes).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EntriesSector {
    pub id: [u8; 8],
    pub version: u8,
    pub sys_prof_tag: u8,
    pub entries_nb: u16,
    pub entries: Vec<EntryPointRecord>,
    pub zeros: [u8; 36],
}

impl EntriesSector {
    /// Parses and validates a raw 2048-byte entry points sector (`VCD_ENTRIES_SECTOR`).
    pub fn parse(sector: &[u8]) -> VlcResult<Self> {
        if sector.len() < CD_SECTOR_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "entry sector too short: {} < {CD_SECTOR_SIZE}",
                sector.len()
            )));
        }

        let mut id = [0u8; 8];
        id.copy_from_slice(&sector[0..8]);
        if &id != ENTRY_ID_VCD && &id != ENTRY_ID_SVCD {
            return Err(VlcError::Generic(
                "unrecognized entry points format".to_string(),
            ));
        }

        let version = sector[8];
        let sys_prof_tag = sector[9];
        let entries_nb = u16::from_be_bytes([sector[10], sector[11]]);

        if entries_nb == 0 || (entries_nb as usize) > VCD_MAX_ENTRIES {
            return Err(VlcError::Generic(
                "invalid entry points number".to_string(),
            ));
        }

        let mut entries = Vec::with_capacity(entries_nb as usize);
        let mut offset = 12usize;
        for _ in 0..entries_nb {
            let track = sector[offset];
            let msf = Msf {
                minute: sector[offset + 1],
                second: sector[offset + 2],
                frame: sector[offset + 3],
            };
            entries.push(EntryPointRecord { track, msf });
            offset += 4;
        }

        let mut zeros = [0u8; 36];
        zeros.copy_from_slice(&sector[2012..2048]);

        Ok(Self {
            id,
            version,
            sys_prof_tag,
            entries_nb,
            entries,
            zeros,
        })
    }
}

/// Converts a single Binary-Coded Decimal byte to binary (`BCD_TO_BIN`).
pub const fn bcd_to_bin(val: u8) -> u8 {
    (val & 0x0f) + 10 * (val >> 4)
}

/// Converts Minute/Second/Frame to LBA with the 2-second pregap offset (`MSF_TO_LBA2`).
pub const fn msf_to_lba2(min: u8, sec: u8, frame: u8) -> i32 {
    frame as i32 + CD_ROM_CDDA_FRAMES * ((sec as i32) - 2 + 60 * (min as i32))
}

/// Computes `USABLE_TITLES(tracks)` (`tracks.saturating_sub(1)`).
pub const fn usable_titles(tracks: usize) -> usize {
    tracks.saturating_sub(1)
}

/// Error returned by `VcdDevice::read_sectors`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VcdReadError {
    /// Recoverable sector read failure (`ioctl_ReadSectors` returned `-1`), e.g. scratch.
    Recoverable,
    /// Irrecoverable failure (`ioctl_ReadSectors` returned `-2`), e.g. disc ejected.
    Irrecoverable,
}

/// Abstraction over platform CD-ROM/VCD sector & TOC ioctls (`cdrom.h`).
pub trait VcdDevice {
    /// Reads the disc Table of Contents (`ioctl_GetTOC`).
    fn get_toc(&mut self) -> VlcResult<VcdToc>;

    /// Reads `blocks` sectors starting at `lba` into `buf` (`ioctl_ReadSectors`).
    ///
    /// `buf.len()` must be at least `blocks * VCD_DATA_SIZE` (or `CD_SECTOR_SIZE`
    /// when reading a single metadata sector).
    fn read_sectors(
        &mut self,
        lba: i32,
        blocks: usize,
        disc_type: VcdDiscType,
        buf: &mut [u8],
    ) -> Result<(), VcdReadError>;

    /// Releases device handles (`ioctl_Close`).
    fn close(&mut self) {}
}

/// In-memory VCD device implementation useful for testing or memory-backed images.
#[derive(Debug, Clone, Default)]
pub struct MemoryVcdDevice {
    pub toc: VcdToc,
    pub sectors: BTreeMap<i32, Vec<u8>>,
    pub bad_sectors: BTreeMap<i32, VcdReadError>,
    pub closed: bool,
}

impl MemoryVcdDevice {
    pub fn new(toc: VcdToc) -> Self {
        Self {
            toc,
            sectors: BTreeMap::new(),
            bad_sectors: BTreeMap::new(),
            closed: false,
        }
    }
}

impl VcdDevice for MemoryVcdDevice {
    fn get_toc(&mut self) -> VlcResult<VcdToc> {
        Ok(self.toc.clone())
    }

    fn read_sectors(
        &mut self,
        lba: i32,
        blocks: usize,
        _disc_type: VcdDiscType,
        buf: &mut [u8],
    ) -> Result<(), VcdReadError> {
        for b in 0..blocks {
            let cur_lba = lba + b as i32;
            if let Some(&err) = self.bad_sectors.get(&cur_lba) {
                return Err(err);
            }
            let dst_start = b * VCD_DATA_SIZE;
            let dst_end = (dst_start + VCD_DATA_SIZE).min(buf.len());
            if dst_start >= buf.len() {
                break;
            }
            if let Some(src) = self.sectors.get(&cur_lba) {
                let copy_len = (dst_end - dst_start).min(src.len());
                buf[dst_start..dst_start + copy_len].copy_from_slice(&src[..copy_len]);
                if copy_len < dst_end - dst_start {
                    buf[dst_start + copy_len..dst_end].fill(0);
                }
            } else {
                buf[dst_start..dst_end].fill(0);
            }
        }
        Ok(())
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Parsed components of a VCD MRL `[device][#[title][,[chapter]]]`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ParsedVcdMrl {
    pub device_path: String,
    pub title: i32,
    pub chapter: i32,
}

/// Parses an integer prefix following C `strtol(s, &end, 0)` rules (base 16/8/10)
/// and returns `(value, remainder)`.
fn parse_c_strtol_base0(input: &str) -> (i32, &str) {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return (0, "");
    }

    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };

    let (radix, digits_str) = if let Some(r) = rest
        .strip_prefix("0x")
        .or_else(|| rest.strip_prefix("0X"))
    {
        if r.chars().next().is_some_and(|c| c.is_ascii_hexdigit()) {
            (16u32, r)
        } else {
            // C strtol("0x...", 0) parses just "0" if char after 'x' isn't hex.
            return (0, &rest[1..]);
        }
    } else if rest.starts_with('0') {
        (8u32, rest)
    } else {
        (10u32, rest)
    };

    let mut consumed = 0usize;
    let mut acc: i64 = 0;
    for (idx, ch) in digits_str.char_indices() {
        if let Some(d) = ch.to_digit(radix) {
            acc = acc.saturating_mul(radix as i64).saturating_add(d as i64);
            consumed = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    if consumed == 0 {
        return (0, input);
    }

    let signed = if neg { -acc } else { acc };
    let clamped = signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    (clamped, &digits_str[consumed..])
}

/// Normalizes a Windows/OS2 drive root like `"D:\\"` to `"D:"`.
pub fn normalize_device_path(path: &str, strip_win_root_backslash: bool) -> String {
    if strip_win_root_backslash {
        let bytes = path.as_bytes();
        if bytes.len() == 3 && bytes[0] != 0 && bytes[1] == b':' && bytes[2] == b'\\' {
            return path[..2].to_string();
        }
    }
    path.to_string()
}

/// Parses `[device][#[title][,[chapter]]]` and applies default device fallback rules
/// matching `Open()` in `modules/access/vcd/vcd.c`.
pub fn parse_vcd_mrl(
    filepath: Option<&str>,
    access_name: &str,
    default_vcd_device: Option<&str>,
) -> VlcResult<ParsedVcdMrl> {
    let raw = filepath.ok_or_else(|| VlcError::Generic("missing VCD filepath".to_string()))?;

    let (dev_part, frag_part) = match raw.split_once('#') {
        Some((dev, frag)) => (dev, Some(frag)),
        None => (raw, None),
    };

    let mut title = 0i32;
    let mut chapter = 0i32;
    if let Some(frag) = frag_part {
        let (t, rest) = parse_c_strtol_base0(frag);
        title = t;
        if let Some(after_sep) = rest.chars().next().map(|c| &rest[c.len_utf8()..]) {
            let (c, _) = parse_c_strtol_base0(after_sep);
            chapter = c;
        }
    }

    let device_raw = if dev_part.is_empty() {
        if access_name != "vcd" && access_name != "svcd" {
            return Err(VlcError::Generic(
                "empty device path only allowed for vcd/svcd".to_string(),
            ));
        }
        let fallback = default_vcd_device.unwrap_or("");
        if fallback.is_empty() {
            return Err(VlcError::Generic("no default VCD device configured".to_string()));
        }
        fallback
    } else {
        dev_part
    };

    let device_path = normalize_device_path(device_raw, cfg!(windows));

    Ok(ParsedVcdMrl {
        device_path,
        title,
        chapter,
    })
}

/// Per-title chapter/seekpoint table (`access_sys_t::titles[i]`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VcdTitleSeekpoints {
    /// Byte offsets relative to the title's starting sector.
    pub seekpoints: Vec<u64>,
}

/// Title descriptor returned by `VcdControlQuery::GetTitleInfo` (`input_title_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VcdInputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub seekpoints: Vec<u64>,
}

/// Stream control queries handled by `VcdAccess::control` (`Control()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VcdControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay { disc_caching_ms: i64 },
    SetPauseState(bool),
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetContentType,
    SetTitle(usize),
    SetSeekpoint(usize),
}

/// Stream control query responses from `VcdAccess::control`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VcdControlResponse {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
    TitleInfo(Vec<VcdInputTitle>),
    Title(u32),
    Seekpoint(u32),
    ContentType(String),
}

/// Pure-Rust state machine for the VLC VCD access module (`access_sys_t`).
#[derive(Debug)]
pub struct VcdAccess<D: VcdDevice> {
    device: D,
    offset: u64,
    toc: VcdToc,
    titles: Vec<VcdTitleSeekpoints>,
    current_title: usize,
    current_seekpoint: usize,
    sector: i32,
    entry_points_loaded: bool,
}

impl<D: VcdDevice> VcdAccess<D> {
    /// Opens a VCD session given an MRL, module shortcut name, optional default
    /// device path, and a device-opener callback (`ioctl_Open`).
    pub fn open<F>(
        filepath: Option<&str>,
        access_name: &str,
        default_vcd_device: Option<&str>,
        mut open_device: F,
    ) -> VlcResult<Self>
    where
        F: FnMut(&str) -> VlcResult<D>,
    {
        let parsed = parse_vcd_mrl(filepath, access_name, default_vcd_device)?;
        let device = open_device(&parsed.device_path)?;
        Self::from_device(device, parsed.title, parsed.chapter)
    }

    /// Initializes a `VcdAccess` instance directly from an opened `VcdDevice`,
    /// reading TOC and optional entry points, mirroring `Open()` in `vcd.c`.
    pub fn from_device(mut device: D, initial_title: i32, initial_chapter: i32) -> VlcResult<Self> {
        let toc = match device.get_toc() {
            Ok(t) => t,
            Err(err) => {
                device.close();
                return Err(err);
            }
        };

        if toc.tracks <= 1 || toc.usable_titles() == 0 {
            device.close();
            return Err(VlcError::Generic("no movie tracks found".to_string()));
        }

        let titles = vec![VcdTitleSeekpoints::default(); VCD_MAX_TITLES];
        let mut access = Self {
            device,
            offset: 0,
            toc,
            titles,
            current_title: 0,
            current_seekpoint: 0,
            sector: 0,
            entry_points_loaded: false,
        };

        // Entry points failure is non-fatal in upstream vcd.c (warns and continues).
        if access.load_entry_points().is_ok() {
            access.entry_points_loaded = true;
        }

        let usable = access.toc.usable_titles();
        let title_idx = if initial_title < 0 || (initial_title as usize) >= usable {
            0usize
        } else {
            initial_title as usize
        };

        let chapter_count = access.titles[title_idx].seekpoints.len();
        let chapter_idx = if initial_chapter < 0 || (initial_chapter as usize) >= chapter_count {
            0usize
        } else {
            initial_chapter as usize
        };

        let title_start_lba = access.toc.sectors[1 + title_idx].lba;
        let mut start_sector = title_start_lba;
        if chapter_idx > 0 {
            start_sector +=
                (access.titles[title_idx].seekpoints[chapter_idx] / VCD_DATA_SIZE as u64) as i32;
        }

        access.current_title = title_idx;
        access.current_seekpoint = chapter_idx;
        access.sector = start_sector;
        access.offset = start_sector.saturating_sub(title_start_lba).max(0) as u64
            * VCD_DATA_SIZE as u64;

        Ok(access)
    }

    /// Reads `VCD_ENTRIES_SECTOR` and populates chapter seekpoints (`EntryPoints()`).
    fn load_entry_points(&mut self) -> VlcResult<()> {
        let mut sector = [0u8; VCD_DATA_SIZE];
        self.device
            .read_sectors(VCD_ENTRIES_SECTOR, 1, VcdDiscType::Vcd, &mut sector)
            .map_err(|_| VlcError::Io("could not read entry points sector".to_string()))?;

        let parsed = EntriesSector::parse(&sector[..CD_SECTOR_SIZE])?;
        let usable = self.toc.usable_titles().min(VCD_MAX_TITLES);

        for entry in &parsed.entries {
            let i_title = bcd_to_bin(entry.track) as i32 - 2;
            if i_title < 0 || (i_title as usize) >= usable {
                continue;
            }
            let title_idx = i_title as usize;
            let i_sector = msf_to_lba2(
                bcd_to_bin(entry.msf.minute),
                bcd_to_bin(entry.msf.second),
                bcd_to_bin(entry.msf.frame),
            );
            let title_start_lba = self.toc.sectors[title_idx + 1].lba;
            let byte_offset =
                (i_sector as i64 - title_start_lba as i64).max(0) as u64 * VCD_DATA_SIZE as u64;
            self.titles[title_idx].seekpoints.push(byte_offset);
        }

        Ok(())
    }

    /// Reads the next block of up to `VCD_BLOCKS_ONCE` sectors (`Block()`).
    ///
    /// Sets `eof = true` and returns `None` at the end of the disc or on an
    /// irrecoverable device error. On a recoverable sector error, skips one
    /// sector and returns `None` with `eof` unchanged (matching `vcd.c`).
    pub fn read_block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        let usable = self.toc.usable_titles();

        while self.sector >= self.toc.sectors[self.current_title + 2].lba {
            if self.current_title + 2 > usable {
                *eof = true;
                return None;
            }
            self.current_title += 1;
            self.current_seekpoint = 0;
            self.offset = 0;
        }

        let title_end_lba = self.toc.sectors[self.current_title + 2].lba;
        let remaining_blocks = (title_end_lba - self.sector).max(0) as usize;
        let blocks = VCD_BLOCKS_ONCE.min(remaining_blocks);

        if blocks == 0 {
            return None;
        }

        let byte_len = blocks * VCD_DATA_SIZE;
        let mut buf = vec![0u8; byte_len];

        match self
            .device
            .read_sectors(self.sector, blocks, VcdDiscType::Vcd, &mut buf)
        {
            Ok(()) => {}
            Err(VcdReadError::Irrecoverable) => {
                *eof = true;
                return None;
            }
            Err(VcdReadError::Recoverable) => {
                self.offset += VCD_DATA_SIZE as u64;
                self.sector += 1;
                return None;
            }
        }

        let title_seekpoints = &self.titles[self.current_title].seekpoints;
        for i_read in 0..blocks {
            if !title_seekpoints.is_empty()
                && self.current_seekpoint + 1 < title_seekpoints.len()
                && (self.offset + (i_read * VCD_DATA_SIZE) as u64)
                    >= title_seekpoints[self.current_seekpoint + 1]
            {
                self.current_seekpoint += 1;
            }
        }

        self.offset += buf.len() as u64;
        self.sector += blocks as i32;

        Some(VlcFrame::new(buf))
    }

    /// Seeks to byte offset `pos` within the current title (`Seek()`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let title = self.current_title;
        let start_lba = self.toc.sectors[title + 1].lba;

        self.offset = pos;
        self.sector = (pos / VCD_DATA_SIZE as u64) as i32 + start_lba;

        let seekpoints = &self.titles[title].seekpoints;
        let mut new_seekpoint = 0usize;
        for sp in 0..seekpoints.len() {
            new_seekpoint = sp;
            if sp + 1 >= seekpoints.len() {
                break;
            }
            if seekpoints[sp + 1] > 0 && pos < seekpoints[sp + 1] {
                break;
            }
        }

        if new_seekpoint != self.current_seekpoint {
            self.current_seekpoint = new_seekpoint;
        }

        Ok(())
    }

    /// Handles stream control queries (`Control()`).
    pub fn control(&mut self, query: VcdControlQuery) -> VlcResult<VcdControlResponse> {
        let usable = self.toc.usable_titles();
        match query {
            VcdControlQuery::CanSeek
            | VcdControlQuery::CanFastSeek
            | VcdControlQuery::CanPause
            | VcdControlQuery::CanControlPace => Ok(VcdControlResponse::Bool(true)),

            VcdControlQuery::GetSize => {
                let i = self.current_title;
                let sectors = (self.toc.sectors[i + 2].lba - self.toc.sectors[i + 1].lba).max(0);
                Ok(VcdControlResponse::Size(
                    sectors as u64 * VCD_DATA_SIZE as u64,
                ))
            }

            VcdControlQuery::GetPtsDelay { disc_caching_ms } => {
                Ok(VcdControlResponse::PtsDelay(vlc_tick_from_ms(
                    disc_caching_ms,
                )))
            }

            VcdControlQuery::SetPauseState(_) => Ok(VcdControlResponse::Ack),

            VcdControlQuery::GetTitleInfo => {
                let info = (0..usable)
                    .map(|idx| VcdInputTitle {
                        name: None,
                        length: VLC_TICK_INVALID,
                        seekpoints: self.titles[idx].seekpoints.clone(),
                    })
                    .collect();
                Ok(VcdControlResponse::TitleInfo(info))
            }

            VcdControlQuery::GetTitle => Ok(VcdControlResponse::Title(self.current_title as u32)),

            VcdControlQuery::GetSeekpoint => {
                Ok(VcdControlResponse::Seekpoint(self.current_seekpoint as u32))
            }

            VcdControlQuery::GetContentType => {
                Ok(VcdControlResponse::ContentType(VCD_CONTENT_TYPE.to_string()))
            }

            VcdControlQuery::SetTitle(i) => {
                if i >= usable {
                    return Err(VlcError::InvalidArg(format!(
                        "title index {i} out of range ({usable})"
                    )));
                }
                if i != self.current_title {
                    self.offset = 0;
                    self.current_title = i;
                    self.current_seekpoint = 0;
                    self.sector = self.toc.sectors[1 + i].lba;
                }
                Ok(VcdControlResponse::Ack)
            }

            VcdControlQuery::SetSeekpoint(i) => {
                let title = self.current_title;
                let seekpoints = &self.titles[title].seekpoints;
                if !seekpoints.is_empty() {
                    if i >= seekpoints.len() {
                        return Err(VlcError::InvalidArg(format!(
                            "seekpoint index {i} out of range ({})",
                            seekpoints.len()
                        )));
                    }
                    self.current_seekpoint = i;
                    let start_lba = self.toc.sectors[1 + title].lba;
                    self.sector = start_lba + (seekpoints[i] / VCD_DATA_SIZE as u64) as i32;
                    self.offset = self.sector.saturating_sub(start_lba).max(0) as u64
                        * VCD_DATA_SIZE as u64;
                }
                Ok(VcdControlResponse::Ack)
            }
        }
    }

    /// Closes the underlying VCD device (`Close()`).
    pub fn close(self) {
        drop(self);
    }

    /// Returns current byte offset within the active title.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Returns current LBA sector cursor.
    pub fn sector(&self) -> i32 {
        self.sector
    }

    /// Returns active 0-based usable title index.
    pub fn current_title(&self) -> usize {
        self.current_title
    }

    /// Returns active 0-based seekpoint/chapter index.
    pub fn current_seekpoint(&self) -> usize {
        self.current_seekpoint
    }

    /// Returns whether entry points were successfully loaded from `VCD_ENTRIES_SECTOR`.
    pub fn entry_points_loaded(&self) -> bool {
        self.entry_points_loaded
    }

    /// Returns immutable reference to the disc TOC.
    pub fn toc(&self) -> &VcdToc {
        &self.toc
    }

    /// Returns seekpoint byte offsets for a given usable title index.
    pub fn title_seekpoints(&self, title: usize) -> &[u64] {
        self.titles
            .get(title)
            .map(|t| t.seekpoints.as_slice())
            .unwrap_or(&[])
    }

    /// Borrows the underlying device.
    pub fn device(&self) -> &D {
        &self.device
    }
}

impl<D: VcdDevice> Drop for VcdAccess<D> {
    fn drop(&mut self) {
        self.device.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_entry_sector(id: &[u8; 8], items: &[(u8, u8, u8, u8)]) -> Vec<u8> {
        let mut buf = vec![0u8; VCD_DATA_SIZE];
        buf[0..8].copy_from_slice(id);
        buf[8] = 0x02;
        buf[9] = 0x00;
        let nb = items.len() as u16;
        buf[10..12].copy_from_slice(&nb.to_be_bytes());
        for (idx, &(track_bcd, min_bcd, sec_bcd, frame_bcd)) in items.iter().enumerate() {
            let off = 12 + idx * 4;
            buf[off] = track_bcd;
            buf[off + 1] = min_bcd;
            buf[off + 2] = sec_bcd;
            buf[off + 3] = frame_bcd;
        }
        buf
    }

    fn sample_toc() -> VcdToc {
        // Track 0 (ISO): LBA 0..450
        // Title 0 (Track 1 / BCD 0x02): LBA 450..475 (25 sectors)
        // Title 1 (Track 2 / BCD 0x03): LBA 475..480 (5 sectors)
        // Lead-out: LBA 480
        VcdToc {
            tracks: 3,
            sectors: vec![
                VcdSectorEntry { lba: 0, control: 0 },
                VcdSectorEntry {
                    lba: 450,
                    control: 0,
                },
                VcdSectorEntry {
                    lba: 475,
                    control: 0,
                },
                VcdSectorEntry {
                    lba: 480,
                    control: 0,
                },
            ],
            first_track: 1,
            last_track: 3,
        }
    }

    #[test]
    fn test_constants_and_bcd_msf_conversions() {
        assert_eq!(VCD_DATA_SIZE, 2324);
        assert_eq!(VCD_BLOCKS_ONCE, 20);
        assert_eq!(VCD_DATA_ONCE, 46_480);
        assert_eq!(CD_SECTOR_SIZE, 2048);
        assert_eq!(CD_ROM_CDDA_FRAMES, 75);

        assert_eq!(bcd_to_bin(0x00), 0);
        assert_eq!(bcd_to_bin(0x09), 9);
        assert_eq!(bcd_to_bin(0x15), 15);
        assert_eq!(bcd_to_bin(0x59), 59);

        // 00:08:00 MSF -> (8 - 2) * 75 = 450 LBA
        assert_eq!(msf_to_lba2(0, 8, 0), 450);
        // 00:08:10 MSF -> 450 + 10 = 460 LBA
        assert_eq!(msf_to_lba2(0, 8, 10), 460);
    }

    #[test]
    fn test_mrl_parsing_and_drive_normalization() {
        let parsed = parse_vcd_mrl(Some("/dev/sr0#1,2"), "vcd", None).unwrap();
        assert_eq!(parsed.device_path, "/dev/sr0");
        assert_eq!(parsed.title, 1);
        assert_eq!(parsed.chapter, 2);

        let hex_parsed = parse_vcd_mrl(Some("D:\\#0x02,010"), "svcd", None).unwrap();
        assert_eq!(hex_parsed.title, 2);
        assert_eq!(hex_parsed.chapter, 8);
        assert_eq!(normalize_device_path("D:\\", true), "D:");
        assert_eq!(normalize_device_path("D:\\sub", true), "D:\\sub");

        let fallback = parse_vcd_mrl(Some("#0,1"), "vcd", Some("/dev/cdrom")).unwrap();
        assert_eq!(fallback.device_path, "/dev/cdrom");
        assert_eq!(fallback.title, 0);
        assert_eq!(fallback.chapter, 1);

        assert!(parse_vcd_mrl(Some(""), "file", Some("/dev/cdrom")).is_err());
        assert!(parse_vcd_mrl(None, "vcd", None).is_err());
    }

    #[test]
    fn test_entries_sector_parsing_and_validation() {
        let valid = build_entry_sector(
            ENTRY_ID_VCD,
            &[(0x02, 0x00, 0x08, 0x00), (0x02, 0x00, 0x08, 0x10)],
        );
        let parsed = EntriesSector::parse(&valid[..CD_SECTOR_SIZE]).unwrap();
        assert_eq!(&parsed.id, ENTRY_ID_VCD);
        assert_eq!(parsed.entries_nb, 2);
        assert_eq!(parsed.entries[0].track, 0x02);
        assert_eq!(parsed.entries[1].msf.frame, 0x10);

        let svcd = build_entry_sector(ENTRY_ID_SVCD, &[(0x03, 0x00, 0x08, 0x25)]);
        assert_eq!(
            EntriesSector::parse(&svcd[..CD_SECTOR_SIZE])
                .unwrap()
                .entries_nb,
            1
        );

        let mut bad_magic = valid.clone();
        bad_magic[0..4].copy_from_slice(b"NOPE");
        assert!(EntriesSector::parse(&bad_magic[..CD_SECTOR_SIZE]).is_err());

        let zero_entries = build_entry_sector(ENTRY_ID_VCD, &[]);
        assert!(EntriesSector::parse(&zero_entries[..CD_SECTOR_SIZE]).is_err());
    }

    #[test]
    fn test_vcd_access_open_read_seek_and_control() {
        let toc = sample_toc();
        let mut dev = MemoryVcdDevice::new(toc);

        // Entry points for track 1 (title 0): LBA 450 (00:08:00) and LBA 460 (00:08:10)
        dev.sectors.insert(
            VCD_ENTRIES_SECTOR,
            build_entry_sector(
                ENTRY_ID_VCD,
                &[(0x02, 0x00, 0x08, 0x00), (0x02, 0x00, 0x08, 0x10)],
            ),
        );
        for lba in 450..480 {
            dev.sectors.insert(lba, vec![(lba & 0xff) as u8; VCD_DATA_SIZE]);
        }
        // Simulate one recoverable scratch at LBA 476 in title 1
        dev.bad_sectors.insert(476, VcdReadError::Recoverable);

        let mut access = VcdAccess::from_device(dev, 0, 0).unwrap();
        assert!(access.entry_points_loaded());
        assert_eq!(access.sector(), 450);
        assert_eq!(
            access.title_seekpoints(0),
            &[0, 10 * VCD_DATA_SIZE as u64]
        );

        assert_eq!(
            access.control(VcdControlQuery::GetSize).unwrap(),
            VcdControlResponse::Size(25 * VCD_DATA_SIZE as u64)
        );
        assert_eq!(
            access.control(VcdControlQuery::GetContentType).unwrap(),
            VcdControlResponse::ContentType("video/MP2P".to_string())
        );
        assert_eq!(
            access
                .control(VcdControlQuery::GetPtsDelay {
                    disc_caching_ms: 300
                })
                .unwrap(),
            VcdControlResponse::PtsDelay(vlc_tick_from_ms(300))
        );

        let mut eof = false;
        // First read: 20 sectors (450..470) crosses seekpoint 1 at LBA 460
        let f1 = access.read_block(&mut eof).unwrap();
        assert!(!eof);
        assert_eq!(f1.data.len(), 20 * VCD_DATA_SIZE);
        assert_eq!(access.sector(), 470);
        assert_eq!(access.current_seekpoint(), 1);

        // Seek back to byte 0 -> seekpoint resets to 0
        access.seek(0).unwrap();
        assert_eq!(access.sector(), 450);
        assert_eq!(access.current_seekpoint(), 0);

        // Switch to title 1 (LBA 475..480), hit bad sector 476, skip, then read remainder & EOF
        access.control(VcdControlQuery::SetTitle(1)).unwrap();
        assert_eq!(access.current_title(), 1);
        assert_eq!(access.sector(), 475);

        // Reading 475..480 hits bad sector 476 -> skips 1 sector
        assert!(access.read_block(&mut eof).is_none());
        assert!(!eof);
        assert_eq!(access.sector(), 476);

        // Skip bad sector 476 again
        assert!(access.read_block(&mut eof).is_none());
        assert!(!eof);
        assert_eq!(access.sector(), 477);

        // Read remaining 3 sectors (477..480)
        let f2 = access.read_block(&mut eof).unwrap();
        assert_eq!(f2.data.len(), 3 * VCD_DATA_SIZE);
        assert_eq!(access.sector(), 480);

        // Next read reaches EOF
        assert!(access.read_block(&mut eof).is_none());
        assert!(eof);
    }
}
