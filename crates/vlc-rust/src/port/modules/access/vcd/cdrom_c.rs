//! Pure-Rust port of `videolan/vlc` `modules/access/vcd/cdrom.c` (with required
//! types/constants from `cdrom.h` and `cdrom_internals.h`).
//!
//! Copyright (C) 1998-2001 VLC authors and VideoLAN
//! Upstream authors: Johan Bilien, Gildas Bazin, Rémi Denis-Courmont, Laurent Aimar,
//! Rémi Duraffort, Derk-Jan Hartman, Samuel Hocevar, Rafaël Carré, Christophe Massiot,
//! Jean-Baptiste Kempf.
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::prelude::*;

// ============================================================================
// Constants & Enums (from cdrom.h, cdrom_internals.h, cdrom.c)
// ============================================================================

/// Sector read mode: Audio CD (CDDA).
pub const CDDA_TYPE: i32 = 0;
/// Sector read mode: Video CD (Mode 2 Form 2).
pub const VCD_TYPE: i32 = 1;

/// Raw CD sector size in bytes.
pub const CD_RAW_SECTOR_SIZE: usize = 2352;
/// Mode 1 user data size in bytes.
pub const CD_ROM_MODE1_DATA_SIZE: usize = 2048;
/// Mode 2 user data size in bytes.
pub const CD_ROM_MODE2_DATA_SIZE: usize = 2336;
/// XA Mode 2 Form 1 user data size in bytes.
pub const CD_ROM_XA_MODE2_F1_DATA_SIZE: usize = 2048;
/// XA Mode 2 Form 2 user data size in bytes.
pub const CD_ROM_XA_MODE2_F2_DATA_SIZE: usize = 2324;

/// Number of CD-ROM XA frames per second.
pub const CD_ROM_XA_FRAMES: i32 = 75;
/// XA interval in frames.
pub const CD_ROM_XA_INTERVAL: i32 = (60 + 90 + 2) * CD_ROM_XA_FRAMES;

/// Standard frames per second on a CD.
pub const CD_FRAMES: i32 = 75;
/// Seconds per minute on a CD.
pub const CD_SECS: i32 = 60;

// Subcode control flags
pub const CD_ROM_SUBCODE_NONE: i32 = 0x00;
pub const CD_ROM_SUBCODE_PRE_EMPHASIS: i32 = 0x01;
pub const CD_ROM_SUBCODE_COPY_PERMITTED: i32 = 0x02;
pub const CD_ROM_SUBCODE_DATA: i32 = 0x04;
pub const CD_ROM_SUBCODE_4CH: i32 = 0x08;
pub const CD_ROM_SUBCODE_SCMS: i32 = 0x10;

/// Logical Mode 1 CD sector size.
pub const CD_SECTOR_SIZE: usize = CD_ROM_MODE1_DATA_SIZE;

/// Byte offset where payload data starts inside a raw VCD sector.
pub const VCD_DATA_START: usize = 24;
/// Payload size of a VCD sector (Mode 2 Form 2).
pub const VCD_DATA_SIZE: usize = CD_ROM_XA_MODE2_F2_DATA_SIZE;
/// Full raw VCD sector size (header + payload + EDC/ECC).
pub const VCD_SECTOR_SIZE: usize = CD_RAW_SECTOR_SIZE;
/// Sector index containing VCD entry points.
pub const VCD_ENTRIES_SECTOR: i32 = 151;

/// Available payload size on a CDDA sector.
pub const CDDA_DATA_SIZE: usize = CD_RAW_SECTOR_SIZE;
/// Full CDDA sector size.
pub const CDDA_SECTOR_SIZE: usize = CD_RAW_SECTOR_SIZE;
/// Number of audio frames (sectors) per second at 44.1 kHz stereo 16-bit.
pub const CD_ROM_CDDA_FRAMES: i32 = ((44_100 * 4) / CDDA_DATA_SIZE) as i32;

pub const CD_MIN_TRACK_NO: i32 = 1;
pub const CD_MAX_TRACK_NO: i32 = 99;
pub const CD_TRACKS_COUNT_MAX: usize = (CD_MAX_TRACK_NO - CD_MIN_TRACK_NO + 1) as usize;
pub const CD_TRACKS_WITH_LEADOUT_COUNT_MAX: usize = CD_TRACKS_COUNT_MAX + 1;

// SCSI READ CD constants
pub const SECTOR_TYPE_MODE2_FORM2: u8 = 0x14;
pub const SECTOR_TYPE_CDDA: u8 = 0x04;
pub const READ_CD_RAW_MODE2: u8 = 0xF0;
pub const READ_CD_USERDATA: u8 = 0x10;

// CD-TEXT constants
pub const CDTEXT_MAX_BLOCKS: usize = 8;
pub const CDTEXT_MAX_TRACKS: usize = 0x7f;
pub const CDTEXT_PACK_SIZE: usize = 18;
pub const CDTEXT_PACK_HEADER: usize = 4;
pub const CDTEXT_PACK_PAYLOAD: usize = 12;
pub const CDTEXT_TEXT_BUFFER: usize = 160;

/// Character set identifiers inside CD-TEXT block size info packs.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CdTextCharset {
    Iso88591,
    Ascii7Bit,
    MsJis,
    Unknown(u8),
}

impl From<u8> for CdTextCharset {
    fn from(value: u8) -> Self {
        match value {
            0x00 => Self::Iso88591,
            0x01 => Self::Ascii7Bit,
            0x80 => Self::MsJis,
            other => Self::Unknown(other),
        }
    }
}

/// CD-TEXT pack type identifiers (`0x80..=0x8f`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CdTextPackType {
    Title,
    Performer,
    Songwriter,
    Composer,
    Arrangers,
    Message,
    DiscId,
    Genre,
    Toc,
    Toc2,
    ClosedInfo,
    EanIsrc,
    BlockSize,
    MetaInvalid,
    Unknown(u8),
}

impl CdTextPackType {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0x80 => Self::Title,
            0x81 => Self::Performer,
            0x82 => Self::Songwriter,
            0x83 => Self::Composer,
            0x84 => Self::Arrangers,
            0x85 => Self::Message,
            0x86 => Self::DiscId,
            0x87 => Self::Genre,
            0x88 => Self::Toc,
            0x89 => Self::Toc2,
            0x8d => Self::ClosedInfo,
            0x8e => Self::EanIsrc,
            0x8f => Self::BlockSize,
            0x00 => Self::MetaInvalid,
            other => Self::Unknown(other),
        }
    }

    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Title => 0x80,
            Self::Performer => 0x81,
            Self::Songwriter => 0x82,
            Self::Composer => 0x83,
            Self::Arrangers => 0x84,
            Self::Message => 0x85,
            Self::DiscId => 0x86,
            Self::Genre => 0x87,
            Self::Toc => 0x88,
            Self::Toc2 => 0x89,
            Self::ClosedInfo => 0x8d,
            Self::EanIsrc => 0x8e,
            Self::BlockSize => 0x8f,
            Self::MetaInvalid => 0x00,
            Self::Unknown(v) => v,
        }
    }
}

// ============================================================================
// Core Data Structures & Helpers
// ============================================================================

/// Minute/second/frame location (`msf_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MsF {
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
}

/// Single track or lead-out entry in a Table of Contents (`vcddev_sector_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VcdDevSector {
    pub i_lba: i32,
    pub i_control: i32,
}

/// Disc Table of Contents (`vcddev_toc_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VcdDevToc {
    pub i_tracks: usize,
    pub p_sectors: Vec<VcdDevSector>,
    pub i_first_track: i32,
    pub i_last_track: i32,
}

impl VcdDevToc {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.i_tracks = 0;
        self.p_sectors.clear();
        self.i_first_track = 0;
        self.i_last_track = 0;
    }
}

/// VCD entry point sector (`entries_sect_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EntriesSect {
    pub psz_id: [u8; 8],
    pub i_version: u8,
    pub i_sys_prof_tag: u8,
    pub i_entries_nb: u16,
    pub entry: Vec<(u8, MsF)>,
}

/// Sector read failure classification matching `ioctl_ReadSectors` return codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ReadSectorError {
    /// Recoverable or unknown failure (`-1` in C, e.g., disc scratch).
    Recoverable,
    /// Irrecoverable failure (`-2` in C, e.g., disc ejected / device unplugged).
    Unrecoverable,
}

impl ReadSectorError {
    pub const fn code(self) -> i32 {
        match self {
            Self::Recoverable => -1,
            Self::Unrecoverable => -2,
        }
    }
}

/// Converts MSF (without 2-second pregap adjustment) to LBA (`MSF_TO_LBA`).
#[inline]
pub const fn msf_to_lba(min: u8, sec: u8, frame: u8) -> i32 {
    frame as i32 + CD_ROM_CDDA_FRAMES * (sec as i32 + 60 * min as i32)
}

/// Converts MSF (with 2-second pregap adjustment) to LBA (`MSF_TO_LBA2`).
#[inline]
pub const fn msf_to_lba2(min: u8, sec: u8, frame: u8) -> i32 {
    frame as i32 + CD_ROM_CDDA_FRAMES * (sec as i32 - 2 + 60 * min as i32)
}

/// Converts an LBA sector index into raw-read MSF (adding the 2-second lead-in offset).
#[inline]
pub const fn lba_to_raw_msf(sector: i32) -> MsF {
    let dummy = sector + 2 * CD_FRAMES;
    let frames_per_min = CD_FRAMES * CD_SECS;
    MsF {
        minute: (dummy / frames_per_min) as u8,
        second: ((dummy % frames_per_min) / CD_FRAMES) as u8,
        frame: ((dummy % frames_per_min) % CD_FRAMES) as u8,
    }
}

/// Converts BCD byte to binary (`BCD_TO_BIN`).
#[inline]
pub const fn bcd_to_bin(val: u8) -> u8 {
    (0x0f & val) + 10 * (val >> 4)
}

/// Validates a single CD track number (`TrackNumberIsValid`).
#[inline]
pub const fn track_number_is_valid(number: i32) -> bool {
    number >= CD_MIN_TRACK_NO && number <= CD_MAX_TRACK_NO
}

/// Validates a first..=last CD track range (`TracksRangeIsValid`).
#[inline]
pub const fn tracks_range_is_valid(first: i32, last: i32) -> bool {
    track_number_is_valid(first) && track_number_is_valid(last) && last >= first
}

/// Builds a 12-byte SCSI READ CD CDB matching the BSD/SCSI path in `cdrom.c`.
pub const fn build_scsi_read_cd_cdb(sector: i32, nb_sectors: i32, sector_type: i32) -> [u8; 12] {
    let stype = if sector_type == VCD_TYPE {
        SECTOR_TYPE_MODE2_FORM2
    } else {
        SECTOR_TYPE_CDDA
    };
    let flags = if sector_type == VCD_TYPE {
        READ_CD_RAW_MODE2
    } else {
        READ_CD_USERDATA
    };
    [
        0xBE,
        stype,
        ((sector >> 24) & 0xff) as u8,
        ((sector >> 16) & 0xff) as u8,
        ((sector >> 8) & 0xff) as u8,
        (sector & 0xff) as u8,
        ((nb_sectors >> 16) & 0xff) as u8,
        ((nb_sectors >> 8) & 0xff) as u8,
        (nb_sectors & 0xff) as u8,
        flags,
        0x00,
        0x00,
    ]
}

/// Builds a 12-byte SCSI READ TOC (format 5: CD-TEXT) CDB matching `CdTextRead`.
pub const fn build_scsi_cdtext_cdb(alloc_len: u16) -> [u8; 12] {
    [
        0x43, // READ TOC
        0x02, // MSF
        0x05, // CD-Text
        0x00,
        0x00,
        0x00,
        0x00,
        ((alloc_len >> 8) & 0xff) as u8,
        (alloc_len & 0xff) as u8,
        0x00,
        0x00,
        0x00,
    ]
}

/// Extracts total CD-TEXT buffer length from the 4-byte READ TOC response header.
#[inline]
pub fn parse_cdtext_header_size(header: &[u8; 4]) -> Option<usize> {
    let len = 2 + ((header[0] as usize) << 8) + (header[1] as usize);
    if len <= 4 {
        None
    } else {
        Some(len)
    }
}

// ============================================================================
// Device Abstraction & VCD/Cue Image Handling (`vcddev_t`)
// ============================================================================

/// Safe backend trait for physical optical drive operations (device mode).
pub trait CdromDeviceBackend {
    fn read_toc(&self) -> VlcResult<VcdDevToc>;
    fn read_raw_sectors(
        &self,
        sector: i32,
        nb_sectors: usize,
        sector_type: i32,
        out_raw: &mut [u8],
    ) -> Result<(), ReadSectorError>;
    fn read_cd_text(&self) -> VlcResult<Vec<u8>>;
}

/// Handle to an opened VCD image (`.cue`/`.bin`) or physical CD-ROM device (`vcddev_t`).
pub struct VcdDev {
    pub psz_dev: String,
    pub image_file: Option<File>,
    pub toc: VcdDevToc,
    pub backend: Option<Box<dyn CdromDeviceBackend>>,
}

impl std::fmt::Debug for VcdDev {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VcdDev")
            .field("psz_dev", &self.psz_dev)
            .field("is_image", &self.image_file.is_some())
            .field("toc", &self.toc)
            .field("has_backend", &self.backend.is_some())
            .finish()
    }
}

/// Determines whether `dev` refers to a drive/device path rather than a regular file.
fn is_device_path(dev: &str) -> bool {
    let bytes = dev.as_bytes();
    if bytes.len() == 2 && bytes[1] == b':' {
        return true;
    }
    if dev.starts_with(r"\\.\") {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if let Ok(meta) = std::fs::metadata(dev) {
            let ft = meta.file_type();
            if ft.is_block_device() || ft.is_char_device() {
                return true;
            }
        }
    }
    false
}

/// Derives the initial `(cue_path, bin_path)` pair from an input `.cue` or `.bin` path,
/// mirroring `OpenVCDImage` in `cdrom.c`.
pub fn derive_cue_and_image_paths(dev_path: &str) -> (PathBuf, PathBuf) {
    if let Some(dot_idx) = dev_path.rfind('.') {
        let ext = &dev_path[dot_idx..];
        let stem = &dev_path[..dot_idx];
        if ext.eq_ignore_ascii_case(".cue") {
            (PathBuf::from(dev_path), PathBuf::from(format!("{stem}.bin")))
        } else {
            (PathBuf::from(format!("{stem}.cue")), PathBuf::from(dev_path))
        }
    } else {
        (PathBuf::from(format!("{dev_path}.cue")), PathBuf::from(dev_path))
    }
}

/// Resolves a `FILE "..."` entry inside a `.cue` sheet relative to `cue_path`.
fn resolve_cue_referenced_file(cue_path: &Path, referenced: &str) -> PathBuf {
    if referenced.starts_with('/') {
        return PathBuf::from(referenced);
    }
    let cue_str = cue_path.to_string_lossy();
    let sep_idx = cue_str.rfind('/').into_iter().chain(cue_str.rfind('\\')).max();
    if let Some(idx) = sep_idx {
        let mut combined = String::with_capacity(idx + 1 + referenced.len());
        combined.push_str(&cue_str[..=idx]);
        combined.push_str(referenced);
        PathBuf::from(combined)
    } else {
        PathBuf::from(referenced)
    }
}

/// Parses a `FILE "<name>" [TYPE]` line from a `.cue` sheet.
/// Returns `Ok(Some((filename, Option<type>)))` if matched, `Ok(None)` if not a FILE line,
/// or `Err` if a non-`BINARY` type is specified.
fn parse_cue_file_line(line: &str) -> VlcResult<Option<(String, Option<String>)>> {
    let trimmed = line.trim_start();
    let Some(rest) = trimmed.strip_prefix("FILE ") else {
        return Ok(None);
    };
    let rest = rest.trim_start();
    let Some(after_quote) = rest.strip_prefix('"') else {
        return Ok(None);
    };
    let Some(end_quote) = after_quote.find('"') else {
        return Ok(None);
    };
    let filename = &after_quote[..end_quote];
    if filename.is_empty() {
        return Ok(None);
    }
    let after_name = after_quote[end_quote + 1..].trim_start();
    let file_type = after_name.split_whitespace().next().map(str::to_string);
    if let Some(ref ty) = file_type {
        if !ty.eq_ignore_ascii_case("BINARY") {
            return Err(VlcError::Unsupported(format!(
                "unsupported cue image data format: {ty}"
            )));
        }
    }
    Ok(Some((filename.to_string(), file_type)))
}

/// Parses `MM:SS:FF` from an `INDEX 01 MM:SS:FF` line.
fn parse_cue_index01_line(line: &str) -> Option<MsF> {
    let mut parts = line.split_whitespace();
    let _kw = parts.next()?;
    let idx_str = parts.next()?;
    let msf_str = parts.next()?;
    let idx_num: u32 = idx_str.parse().ok()?;
    if idx_num != 1 {
        return None;
    }
    let mut comps = msf_str.split(':');
    let min: u8 = comps.next()?.parse().ok()?;
    let sec: u8 = comps.next()?.parse().ok()?;
    let frame: u8 = comps.next()?.parse().ok()?;
    if comps.next().is_some() {
        return None;
    }
    Some(MsF {
        minute: min,
        second: sec,
        frame,
    })
}

/// Parses `TRACK` and `INDEX 01` entries from a `.cue` reader positioned after the `FILE` line.
fn parse_cue_tracks_from_reader<R: BufRead>(
    reader: &mut R,
    image_size_bytes: u64,
) -> VlcResult<VcdDevToc> {
    let mut toc = VcdDevToc::new();
    let mut track_subcodes = CD_ROM_SUBCODE_NONE;
    let mut line = String::new();

    while toc.i_tracks < CD_TRACKS_COUNT_MAX {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        let Some(pos) = line.find("TRACK ") else {
            continue;
        };
        let after_track = &line[pos + 6..];
        let mut parts = after_track.split_whitespace();
        let Some(num_str) = parts.next() else {
            continue;
        };
        if num_str.parse::<u32>().is_err() {
            continue;
        }
        let track_type = parts.next().unwrap_or("");
        if !track_type.is_empty() && track_type != "AUDIO" {
            track_subcodes = CD_ROM_SUBCODE_DATA;
        } else {
            track_subcodes = CD_ROM_SUBCODE_NONE;
        }

        // Look for INDEX 01 line
        loop {
            line.clear();
            let idx_n = reader
                .read_line(&mut line)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if idx_n == 0 {
                break;
            }
            if let Some(msf) = parse_cue_index01_line(&line) {
                toc.p_sectors.push(VcdDevSector {
                    i_lba: msf_to_lba(msf.minute, msf.second, msf.frame),
                    i_control: track_subcodes,
                });
                toc.i_tracks += 1;
                break;
            }
        }
    }

    let leadout_lba = (image_size_bytes / VCD_SECTOR_SIZE as u64) as i32;
    toc.p_sectors.push(VcdDevSector {
        i_lba: leadout_lba,
        i_control: track_subcodes,
    });
    toc.i_first_track = 1;
    toc.i_last_track = toc.i_tracks as i32;

    Ok(toc)
}

/// Parses `.cue` sheet track layout given an already-known image byte size.
pub fn parse_cue_toc_from_reader<R: BufRead>(
    mut reader: R,
    image_size_bytes: u64,
) -> VlcResult<(Option<String>, VcdDevToc)> {
    let mut line = String::new();
    let mut referenced_file: Option<String> = None;

    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        if let Some((filename, _)) = parse_cue_file_line(&line)? {
            referenced_file = Some(filename);
            break;
        }
    }

    let toc = parse_cue_tracks_from_reader(&mut reader, image_size_bytes)?;
    Ok((referenced_file, toc))
}

/// Opens a VCD image from a `.cue`/`.bin` path (`OpenVCDImage`).
fn open_vcd_image(dev_path: &str) -> VlcResult<VcdDev> {
    let (cue_path, initial_bin_path) = derive_cue_and_image_paths(dev_path);

    let cue_file = File::open(&cue_path).map_err(|e| {
        VlcError::NotFound(format!("could not open cue file {}: {e}", cue_path.display()))
    })?;
    let mut reader = BufReader::new(cue_file);

    let mut image_file = File::open(&initial_bin_path).ok();
    let mut line = String::new();
    let mut found_file = false;

    while !found_file {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            break;
        }
        if let Some((filename, _)) = parse_cue_file_line(&line)? {
            if image_file.is_none() {
                let resolved = resolve_cue_referenced_file(&cue_path, &filename);
                image_file = File::open(&resolved).ok();
            }
            found_file = true;
        }
    }

    let mut image_file = image_file.ok_or_else(|| {
        VlcError::NotFound(format!("could not open VCD image file for {dev_path}"))
    })?;

    let image_size = image_file
        .seek(SeekFrom::End(0))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    image_file
        .seek(SeekFrom::Start(0))
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let toc = parse_cue_tracks_from_reader(&mut reader, image_size)?;

    Ok(VcdDev {
        psz_dev: dev_path.to_string(),
        image_file: Some(image_file),
        toc,
        backend: None,
    })
}

/// Opens a VCD device or `.cue`/`.bin` image (`ioctl_Open`).
pub fn ioctl_open(psz_dev: &str) -> VlcResult<VcdDev> {
    if psz_dev.is_empty() {
        return Err(VlcError::InvalidArg("empty device path".to_string()));
    }
    if is_device_path(psz_dev) {
        Err(VlcError::Unsupported(format!(
            "direct physical optical drive access requires a CdromDeviceBackend for {psz_dev}"
        )))
    } else {
        open_vcd_image(psz_dev)
    }
}

/// Opens a VCD device with a custom safe `CdromDeviceBackend`.
pub fn ioctl_open_with_backend(
    psz_dev: &str,
    backend: Box<dyn CdromDeviceBackend>,
) -> VlcResult<VcdDev> {
    if psz_dev.is_empty() {
        return Err(VlcError::InvalidArg("empty device path".to_string()));
    }
    Ok(VcdDev {
        psz_dev: psz_dev.to_string(),
        image_file: None,
        toc: VcdDevToc::new(),
        backend: Some(backend),
    })
}

/// Closes an opened `VcdDev` (`ioctl_Close`).
pub fn ioctl_close(vcddev: VcdDev) {
    drop(vcddev);
}

/// Reads the Table of Contents (`ioctl_GetTOC`).
pub fn ioctl_get_toc(vcddev: &VcdDev) -> VlcResult<VcdDevToc> {
    if vcddev.image_file.is_some() {
        return Ok(vcddev.toc.clone());
    }
    if let Some(ref backend) = vcddev.backend {
        let toc = backend.read_toc()?;
        if toc.i_tracks > 0 && !tracks_range_is_valid(toc.i_first_track, toc.i_last_track) {
            return Err(VlcError::Generic("invalid tracks range".to_string()));
        }
        return Ok(toc);
    }
    Err(VlcError::NoObj)
}

/// Reads `i_nb` VCD or CDDA sectors starting at `i_sector` (`ioctl_ReadSectors`).
///
/// For `VCD_TYPE`, `p_buffer` must hold at least `i_nb * VCD_DATA_SIZE` bytes;
/// for `CDDA_TYPE`, `p_buffer` must hold at least `i_nb * CDDA_DATA_SIZE` bytes.
pub fn ioctl_read_sectors(
    vcddev: &mut VcdDev,
    i_sector: i32,
    p_buffer: &mut [u8],
    i_nb: usize,
    i_type: i32,
) -> Result<(), ReadSectorError> {
    if i_sector < 0 || i_nb == 0 {
        return Err(ReadSectorError::Recoverable);
    }
    let out_stride = if i_type == VCD_TYPE {
        VCD_DATA_SIZE
    } else {
        CDDA_DATA_SIZE
    };
    let required_out = i_nb
        .checked_mul(out_stride)
        .ok_or(ReadSectorError::Recoverable)?;
    if p_buffer.len() < required_out {
        return Err(ReadSectorError::Recoverable);
    }

    let raw_len = i_nb
        .checked_mul(VCD_SECTOR_SIZE)
        .ok_or(ReadSectorError::Recoverable)?;

    let mut raw_scratch = if i_type == VCD_TYPE {
        Some(vec![0u8; raw_len])
    } else {
        None
    };

    {
        let block: &mut [u8] = match raw_scratch.as_deref_mut() {
            Some(buf) => buf,
            None => &mut p_buffer[..raw_len],
        };

        if let Some(ref mut file) = vcddev.image_file {
            let offset = (i_sector as u64)
                .checked_mul(VCD_SECTOR_SIZE as u64)
                .ok_or(ReadSectorError::Recoverable)?;
            file.seek(SeekFrom::Start(offset))
                .map_err(|_| ReadSectorError::Recoverable)?;
            file.read_exact(block)
                .map_err(|_| ReadSectorError::Recoverable)?;
        } else if let Some(ref backend) = vcddev.backend {
            backend.read_raw_sectors(i_sector, i_nb, i_type, block)?;
        } else {
            return Err(ReadSectorError::Recoverable);
        }
    }

    if let Some(ref raw) = raw_scratch {
        for i in 0..i_nb {
            let src_start = i * VCD_SECTOR_SIZE + VCD_DATA_START;
            let dst_start = i * VCD_DATA_SIZE;
            p_buffer[dst_start..dst_start + VCD_DATA_SIZE]
                .copy_from_slice(&raw[src_start..src_start + VCD_DATA_SIZE]);
        }
    }

    Ok(())
}

// ============================================================================
// CD-TEXT Decoding & Metadata Extraction
// ============================================================================

/// Decodes a Shift-JIS (MS-JIS) byte slice into UTF-8.
/// Handles ASCII (`0x00..=0x7F`), half-width Katakana (`0xA1..=0xDF`), and
/// safely replaces unmapped double-byte sequences with U+FFFD if needed.
fn decode_msjis_to_utf8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    let mut i = 0;
    while i < bytes.len() {
        let b1 = bytes[i];
        if b1 == 0 {
            break;
        }
        if b1 < 0x80 {
            out.push(b1 as char);
            i += 1;
        } else if (0xA1..=0xDF).contains(&b1) {
            // JIS X 0201 half-width katakana -> U+FF61..=U+FF9F
            if let Some(ch) = char::from_u32(0xFF61 + (b1 - 0xA1) as u32) {
                out.push(ch);
            }
            i += 1;
        } else if ((0x81..=0x9F).contains(&b1) || (0xE0..=0xEF).contains(&b1))
            && i + 1 < bytes.len()
        {
            let b2 = bytes[i + 1];
            if b2 == 0 {
                break;
            }
            if !(0x40..=0xFC).contains(&b2) || b2 == 0x7F {
                out.push('\u{FFFD}');
                i += 2;
                continue;
            }
            // Convert Shift-JIS (b1, b2) to JIS X 0208 (row, col)
            let c1 = if b1 <= 0x9F {
                (b1 - 0x81) * 2 + 0x21
            } else {
                (b1 - 0xE0) * 2 + 0x5F
            };
            let (jis1, jis2) = if b2 < 0x7F {
                (c1, b2 - 0x1F)
            } else if b2 < 0x9F {
                (c1, b2 - 0x20)
            } else {
                (c1 + 1, b2 - 0x7E)
            };
            // Map common ASCII-equivalent full-width JIS X 0208 symbols (row 0x23)
            if jis1 == 0x23 && (0x30..=0x39).contains(&jis2) {
                if let Some(ch) = char::from_u32(0xFF10 + (jis2 - 0x30) as u32) {
                    out.push(ch);
                }
            } else if jis1 == 0x23 && (0x41..=0x5A).contains(&jis2) {
                if let Some(ch) = char::from_u32(0xFF21 + (jis2 - 0x41) as u32) {
                    out.push(ch);
                }
            } else if jis1 == 0x23 && (0x61..=0x7A).contains(&jis2) {
                if let Some(ch) = char::from_u32(0xFF41 + (jis2 - 0x61) as u32) {
                    out.push(ch);
                }
            } else if jis1 == 0x21 && jis2 == 0x21 {
                out.push('\u{3000}');
            } else {
                out.push('\u{FFFD}');
            }
            i += 2;
        } else {
            out.push('\u{FFFD}');
            i += 1;
        }
    }
    out
}

/// Appends and transcodes a CD-TEXT payload segment (`CdTextAppendPayload`).
fn cd_text_append_payload(
    buffer: &[u8],
    charset: CdTextCharset,
    target: &mut Option<String>,
) {
    let decoded = match charset {
        CdTextCharset::Ascii7Bit => String::from_utf8_lossy(buffer).into_owned(),
        CdTextCharset::Iso88591 => buffer.iter().map(|&b| b as char).collect(),
        CdTextCharset::MsJis => decode_msjis_to_utf8(buffer),
        CdTextCharset::Unknown(_) => return,
    };
    match target {
        Some(existing) => existing.push_str(&decoded),
        None => *target = Some(decoded),
    }
}

/// Computes payload length before NUL terminator (`CdTextPayloadLength`).
fn cd_text_payload_length(buffer: &[u8], double_bytes: bool) -> usize {
    if double_bytes {
        let mut len = 0;
        for chunk in buffer.chunks_exact(2) {
            if chunk[0] == 0 && chunk[1] == 0 {
                break;
            }
            len += 2;
        }
        len
    } else {
        buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len())
    }
}

/// Parses a single 18-byte CD-TEXT text pack (`CdTextParsePackText`).
fn cd_text_parse_pack_text(
    pack: &[u8],
    charset: CdTextCharset,
    textbuffer: &mut Vec<u8>,
    repeatbuffer: &mut Vec<u8>,
    last_track: &mut i32,
    info: &mut [Vec<Option<String>>],
) {
    let pack_type = pack[0];
    let mut track = (pack[1] & 0x7f) as usize;
    let double_byte = (pack[3] & 0x80) != 0;
    let char_position = pack[3] & 0x0f;

    if char_position == 0 {
        textbuffer.clear();
    }

    let payload_slice = &pack[CDTEXT_PACK_HEADER..CDTEXT_PACK_HEADER + CDTEXT_PACK_PAYLOAD];
    let mut read_idx = 0usize;

    while read_idx < payload_slice.len() {
        let remaining = &payload_slice[read_idx..];
        let payload_len = cd_text_payload_length(remaining, double_byte);

        if payload_len > 0 {
            *last_track = (*last_track).max(track as i32);
        }

        if payload_len == 1
            && remaining[0] == b'\t'
            && !repeatbuffer.is_empty()
            && textbuffer.is_empty()
        {
            textbuffer.extend_from_slice(repeatbuffer);
        } else {
            let room = CDTEXT_TEXT_BUFFER.saturating_sub(textbuffer.len());
            let append_len = payload_len.min(room);
            textbuffer.extend_from_slice(&remaining[..append_len]);
            repeatbuffer.clear();
        }

        if read_idx + payload_len < payload_slice.len() {
            if !textbuffer.is_empty() {
                let slot_idx = (pack_type - 0x80) as usize;
                if track < info.len() && slot_idx < info[track].len() {
                    cd_text_append_payload(textbuffer, charset, &mut info[track][slot_idx]);
                }
                repeatbuffer.clear();
                repeatbuffer.extend_from_slice(textbuffer);
                textbuffer.clear();

                track += 1;
                if track > CDTEXT_MAX_TRACKS {
                    break;
                }
            }
            read_idx += payload_len + if double_byte { 2 } else { 1 };
        } else {
            read_idx = payload_slice.len();
        }
    }
}

/// Filters junk empty or single-space CD-TEXT strings.
fn normalize_cdtext_value(val: Option<&str>) -> Option<&str> {
    match val {
        Some("") | Some(" ") | None => None,
        Some(s) => Some(s),
    }
}

/// Parses a complete raw CD-TEXT buffer (4-byte header + 18-byte packs) into per-track
/// `VlcMeta` entries (`CdTextParse`). Index 0 holds album-level metadata.
pub fn cd_text_parse(buffer: &[u8]) -> VlcResult<Vec<Option<VlcMeta>>> {
    if buffer.len() <= 4 {
        return Err(VlcError::InvalidArg("CD-TEXT buffer too short".to_string()));
    }

    let packs_buf = &buffer[4..];
    let pack_count = packs_buf.len() / CDTEXT_PACK_SIZE;

    // Block size information is split in a sequence of 3 packs
    let mut bsz_info: [Option<&[u8]>; 3] = [None, None, None];
    for i in 0..pack_count {
        let pack = &packs_buf[i * CDTEXT_PACK_SIZE..(i + 1) * CDTEXT_PACK_SIZE];
        let block_number = (pack[3] >> 4) & 0x07;
        let pack_type = CdTextPackType::from_u8(pack[0]);
        if block_number > 0 {
            continue;
        }
        if pack_type == CdTextPackType::BlockSize {
            let track = (pack[1] & 0x7f) as usize;
            if track > 2 || bsz_info[track].is_some() {
                return Err(VlcError::Generic("invalid CD-TEXT block size packs".to_string()));
            }
            bsz_info[track] = Some(&pack[CDTEXT_PACK_HEADER..CDTEXT_PACK_HEADER + CDTEXT_PACK_PAYLOAD]);
        }
    }

    // Incomplete block-size sequence?
    if (bsz_info[0].is_some() != bsz_info[1].is_some())
        || (bsz_info[1].is_some() != bsz_info[2].is_some())
    {
        return Err(VlcError::Generic("incomplete CD-TEXT block size sequence".to_string()));
    }

    let charset = if let Some(b0) = bsz_info[0] {
        let parsed = CdTextCharset::from(b0[0]);
        if parsed == CdTextCharset::Ascii7Bit {
            CdTextCharset::Iso88591
        } else {
            parsed
        }
    } else {
        CdTextCharset::Ascii7Bit
    };

    let mut info: Vec<Vec<Option<String>>> = vec![vec![None; 0x10]; CDTEXT_MAX_TRACKS + 1];
    let mut track_last: i32 = -1;
    let mut textbuffer = Vec::with_capacity(CDTEXT_TEXT_BUFFER);
    let mut repeatbuffer = Vec::with_capacity(CDTEXT_TEXT_BUFFER);
    let mut prev_pack_type = CdTextPackType::MetaInvalid;

    for i in 0..pack_count {
        let pack = &packs_buf[i * CDTEXT_PACK_SIZE..(i + 1) * CDTEXT_PACK_SIZE];
        let pack_type = CdTextPackType::from_u8(pack[0]);
        let block_number = (pack[3] >> 4) & 0x07;

        if !textbuffer.is_empty() && pack_type != prev_pack_type {
            textbuffer.clear();
            repeatbuffer.clear();
        }
        prev_pack_type = pack_type;

        if (pack[1] & 0x80) != 0 || block_number > 0 {
            prev_pack_type = CdTextPackType::MetaInvalid;
            continue;
        }

        match pack_type {
            CdTextPackType::Title
            | CdTextPackType::Performer
            | CdTextPackType::Message
            | CdTextPackType::Genre
            | CdTextPackType::Songwriter
            | CdTextPackType::Composer
            | CdTextPackType::Arrangers
            | CdTextPackType::EanIsrc => {
                cd_text_parse_pack_text(
                    pack,
                    charset,
                    &mut textbuffer,
                    &mut repeatbuffer,
                    &mut track_last,
                    &mut info,
                );
            }
            CdTextPackType::DiscId | CdTextPackType::ClosedInfo | _ => {}
        }
    }

    if track_last < 0 {
        return Err(VlcError::NotFound("no CD-TEXT tracks found".to_string()));
    }

    let track_count = (track_last + 1) as usize;
    let mut tracks: Vec<Option<VlcMeta>> = vec![None; track_count];

    for j in 0..0x10usize {
        let pack_type = CdTextPackType::from_u8(0x80 + j as u8);
        for i in 0..track_count {
            let default_val = normalize_cdtext_value(info[0][j].as_deref());
            let value = normalize_cdtext_value(info[i][j].as_deref());

            if value.is_none() && default_val.is_none() {
                continue;
            }
            let meta = tracks[i].get_or_insert_with(VlcMeta::new);
            match pack_type {
                CdTextPackType::Title => {
                    if i == 0 {
                        if let Some(v) = value {
                            meta.set("album", v);
                        }
                    } else {
                        if let Some(v) = value {
                            meta.set("title", v);
                        }
                        if let Some(d) = default_val {
                            meta.set("album", d);
                        }
                    }
                }
                CdTextPackType::Performer => {
                    if let Some(v) = value.or(default_val) {
                        meta.set("artist", v);
                    }
                    if value.is_some() && i != 0 {
                        if let Some(d) = default_val {
                            meta.set("album_artist", d);
                        }
                    }
                }
                CdTextPackType::Message => {
                    if let Some(v) = value.or(default_val) {
                        meta.set("description", v);
                    }
                }
                CdTextPackType::Genre => {
                    if let Some(v) = value.or(default_val) {
                        meta.set("genre", v);
                    }
                }
                CdTextPackType::Songwriter => {
                    if let Some(v) = value.or(default_val) {
                        meta.set("AUTHOR", v);
                    }
                }
                CdTextPackType::Composer => {
                    if let Some(v) = value.or(default_val) {
                        meta.set("COMPOSER", v);
                    }
                }
                CdTextPackType::Arrangers => {
                    if let Some(v) = value.or(default_val) {
                        meta.set("ARRANGER", v);
                    }
                }
                CdTextPackType::EanIsrc => {
                    if i == 0 {
                        if let Some(d) = default_val {
                            meta.set("EAN/UPN", d);
                        }
                    } else if let Some(v) = value {
                        meta.set("ISRC", v);
                    }
                }
                _ => {}
            }
        }
    }

    Ok(tracks)
}

/// Reads and parses CD-TEXT metadata from a physical device (`ioctl_GetCdText`).
pub fn ioctl_get_cd_text(vcddev: &VcdDev) -> VlcResult<Vec<Option<VlcMeta>>> {
    if vcddev.image_file.is_some() {
        return Err(VlcError::Unsupported(
            "CD-TEXT reading is not supported in VCD image mode".to_string(),
        ));
    }
    let backend = vcddev.backend.as_ref().ok_or(VlcError::NoObj)?;
    let raw = backend.read_cd_text()?;
    cd_text_parse(&raw)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_pack(pack_type: u8, track: u8, seq: u8, block_char: u8, payload: &[u8]) -> [u8; 18] {
        let mut pack = [0u8; 18];
        pack[0] = pack_type;
        pack[1] = track;
        pack[2] = seq;
        pack[3] = block_char;
        let copy_len = payload.len().min(12);
        pack[4..4 + copy_len].copy_from_slice(&payload[..copy_len]);
        pack
    }

    #[test]
    fn msf_bcd_and_track_validation() {
        assert_eq!(CD_ROM_CDDA_FRAMES, 75);
        assert_eq!(msf_to_lba(0, 2, 0), 150);
        assert_eq!(msf_to_lba2(0, 2, 0), 0);
        assert_eq!(lba_to_raw_msf(0), MsF { minute: 0, second: 2, frame: 0 });
        assert_eq!(bcd_to_bin(0x25), 25);
        assert!(tracks_range_is_valid(1, 99));
        assert!(!tracks_range_is_valid(0, 10));
        assert!(!tracks_range_is_valid(5, 3));
    }

    #[test]
    fn cue_sheet_toc_parsing() {
        let cue = "\
FILE \"movie.bin\" BINARY
  TRACK 01 MODE2/2352
    INDEX 01 00:00:00
  TRACK 02 MODE2/2352
    INDEX 01 00:10:00
";
        let image_bytes = (2000 * VCD_SECTOR_SIZE) as u64;
        let (file_ref, toc) = parse_cue_toc_from_reader(Cursor::new(cue), image_bytes).unwrap();
        assert_eq!(file_ref.as_deref(), Some("movie.bin"));
        assert_eq!(toc.i_tracks, 2);
        assert_eq!(toc.i_first_track, 1);
        assert_eq!(toc.i_last_track, 2);
        assert_eq!(toc.p_sectors.len(), 3);
        assert_eq!(toc.p_sectors[0], VcdDevSector { i_lba: 0, i_control: CD_ROM_SUBCODE_DATA });
        assert_eq!(toc.p_sectors[1], VcdDevSector { i_lba: 750, i_control: CD_ROM_SUBCODE_DATA });
        assert_eq!(toc.p_sectors[2].i_lba, 2000);
    }

    #[test]
    fn cdtext_parse_album_and_tracks_with_repeat_tab() {
        let mut buf = vec![0x00, 0x00, 0x00, 0x00];
        // Pack 0: Title for track 0 ("Album") and track 1 ("Song1") split inside 12-byte payload
        buf.extend_from_slice(&make_pack(0x80, 0, 0, 0x00, b"Album\0Song1\0"));
        // Pack 1: Performer for track 0 ("Band"), track 1 uses '\t' repeat
        buf.extend_from_slice(&make_pack(0x81, 0, 1, 0x00, b"Band\0\t\0"));

        let tracks = cd_text_parse(&buf).expect("valid CD-TEXT");
        assert_eq!(tracks.len(), 2);

        let t0 = tracks[0].as_ref().unwrap();
        assert_eq!(t0.get("album"), Some("Album"));
        assert_eq!(t0.get("artist"), Some("Band"));

        let t1 = tracks[1].as_ref().unwrap();
        assert_eq!(t1.get("title"), Some("Song1"));
        assert_eq!(t1.get("album"), Some("Album"));
        assert_eq!(t1.get("artist"), Some("Band"));
        assert_eq!(t1.get("album_artist"), Some("Band"));
    }

    #[test]
    fn vcd_backend_sector_extraction_and_scsi_cdb() {
        struct MockBackend;
        impl CdromDeviceBackend for MockBackend {
            fn read_toc(&self) -> VlcResult<VcdDevToc> {
                Ok(VcdDevToc {
                    i_tracks: 1,
                    p_sectors: vec![
                        VcdDevSector { i_lba: 0, i_control: CD_ROM_SUBCODE_DATA },
                        VcdDevSector { i_lba: 100, i_control: CD_ROM_SUBCODE_DATA },
                    ],
                    i_first_track: 1,
                    i_last_track: 1,
                })
            }
            fn read_raw_sectors(
                &self,
                _sector: i32,
                nb_sectors: usize,
                _sector_type: i32,
                out_raw: &mut [u8],
            ) -> Result<(), ReadSectorError> {
                for i in 0..nb_sectors {
                    let base = i * VCD_SECTOR_SIZE;
                    out_raw[base..base + VCD_SECTOR_SIZE].fill(0x11);
                    out_raw[base + VCD_DATA_START..base + VCD_DATA_START + VCD_DATA_SIZE]
                        .fill(0xAB);
                }
                Ok(())
            }
            fn read_cd_text(&self) -> VlcResult<Vec<u8>> {
                Err(VlcError::Unsupported("none".to_string()))
            }
        }

        let mut dev = ioctl_open_with_backend("/dev/cdrom", Box::new(MockBackend)).unwrap();
        let toc = ioctl_get_toc(&dev).unwrap();
        assert_eq!(toc.i_tracks, 1);

        let mut out = vec![0u8; VCD_DATA_SIZE * 2];
        ioctl_read_sectors(&mut dev, 10, &mut out, 2, VCD_TYPE).unwrap();
        assert!(out.iter().all(|&b| b == 0xAB));

        let mut cdda_out = vec![0u8; CDDA_DATA_SIZE];
        ioctl_read_sectors(&mut dev, 10, &mut cdda_out, 1, CDDA_TYPE).unwrap();
        assert_eq!(cdda_out[0], 0x11);
        assert_eq!(cdda_out[VCD_DATA_START], 0xAB);
        assert_eq!(cdda_out[CDDA_DATA_SIZE - 1], 0x11);

        let cdb = build_scsi_read_cd_cdb(0x01020304, 2, VCD_TYPE);
        assert_eq!(cdb[0], 0xBE);
        assert_eq!(cdb[1], SECTOR_TYPE_MODE2_FORM2);
        assert_eq!(&cdb[2..6], &[0x01, 0x02, 0x03, 0x04]);
        assert_eq!(cdb[8], 2);
        assert_eq!(cdb[9], READ_CD_RAW_MODE2);
    }

    #[test]
    fn msjis_decoding_handles_invalid_bytes_safely() {
        // Full-width 'A' (0x82, 0x60), half-width katakana, and invalid lead/trail bytes
        let decoded = decode_msjis_to_utf8(&[0x41, 0x82, 0x60, 0x80, 0xA0, 0x81, 0x10]);
        assert!(decoded.starts_with("A\u{FF21}"));
        assert!(decoded.contains('\u{FFFD}'));
    }
}
