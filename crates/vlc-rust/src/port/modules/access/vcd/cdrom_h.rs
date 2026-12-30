//! Pure-Rust port of `videolan/vlc` `modules/access/vcd/cdrom.h`.
//!
//! Original C header:
//! - Copyright (C) 1998-2001 VLC authors and VideoLAN
//! - Authors: Johan Bilien `<jobi@via.ecp.fr>`, Gildas Bazin `<gbazin@netcourrier.com>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Mutex;

use crate::prelude::*;

/// Disc type identifier matching upstream `CDDA_TYPE` / `VCD_TYPE`.
pub const CDDA_TYPE: i32 = 0;
/// Video CD disc type identifier (`VCD_TYPE`).
pub const VCD_TYPE: i32 = 1;

/// Typed representation of the upstream anonymous disc type enum.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DiscType {
    /// Audio CD (`CDDA_TYPE = 0`).
    #[default]
    Cdda = CDDA_TYPE,
    /// Video CD (`VCD_TYPE = 1`).
    Vcd = VCD_TYPE,
}

impl DiscType {
    /// Converts a raw C disc-type constant into [`DiscType`].
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            CDDA_TYPE => Some(Self::Cdda),
            VCD_TYPE => Some(Self::Vcd),
            _ => None,
        }
    }

    /// Returns the raw `i32` disc-type value (`CDDA_TYPE` or `VCD_TYPE`).
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for DiscType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown disc type: {value}")))
    }
}

impl From<DiscType> for i32 {
    fn from(value: DiscType) -> Self {
        value.as_raw()
    }
}

/// Raw CD sector size in bytes (`CD_RAW_SECTOR_SIZE`).
pub const CD_RAW_SECTOR_SIZE: usize = 2352;
/// CD-ROM Mode 1 user data size in bytes (`CD_ROM_MODE1_DATA_SIZE`).
pub const CD_ROM_MODE1_DATA_SIZE: usize = 2048;
/// CD-ROM Mode 2 user data size in bytes (`CD_ROM_MODE2_DATA_SIZE`).
pub const CD_ROM_MODE2_DATA_SIZE: usize = 2336;

/// CD-ROM XA Mode 2 Form 1 user data size in bytes (`CD_ROM_XA_MODE2_F1_DATA_SIZE`).
pub const CD_ROM_XA_MODE2_F1_DATA_SIZE: usize = 2048;
/// CD-ROM XA Mode 2 Form 2 user data size in bytes (`CD_ROM_XA_MODE2_F2_DATA_SIZE`).
pub const CD_ROM_XA_MODE2_F2_DATA_SIZE: usize = 2324;

/// Number of CD-ROM XA frames per second (`CD_ROM_XA_FRAMES`).
pub const CD_ROM_XA_FRAMES: usize = 75;
/// CD-ROM XA interval in frames (`CD_ROM_XA_INTERVAL`).
pub const CD_ROM_XA_INTERVAL: usize = (60 + 90 + 2) * CD_ROM_XA_FRAMES;

/// Subcode control flag: none (`CD_ROM_SUBCODE_NONE`).
pub const CD_ROM_SUBCODE_NONE: i32 = 0x00;
/// Subcode control flag: pre-emphasis (`CD_ROM_SUBCODE_PRE_EMPHASIS`).
pub const CD_ROM_SUBCODE_PRE_EMPHASIS: i32 = 0x01;
/// Subcode control flag: copy permitted (`CD_ROM_SUBCODE_COPY_PERMITTED`).
pub const CD_ROM_SUBCODE_COPY_PERMITTED: i32 = 0x02;
/// Subcode control flag: data track (`CD_ROM_SUBCODE_DATA`).
pub const CD_ROM_SUBCODE_DATA: i32 = 0x04;
/// Subcode control flag: four-channel audio (`CD_ROM_SUBCODE_4CH`).
pub const CD_ROM_SUBCODE_4CH: i32 = 0x08;
/// Subcode control flag: Serial Copy Management System (`CD_ROM_SUBCODE_SCMS`).
pub const CD_ROM_SUBCODE_SCMS: i32 = 0x10;

/// Size of a CD Mode 1 sector (`CD_SECTOR_SIZE`).
pub const CD_SECTOR_SIZE: usize = CD_ROM_MODE1_DATA_SIZE;

/// Byte offset where payload data starts inside a raw VCD sector (`VCD_DATA_START`).
pub const VCD_DATA_START: usize = 24;
/// Size of available payload data on a VCD sector (`VCD_DATA_SIZE`).
pub const VCD_DATA_SIZE: usize = CD_ROM_XA_MODE2_F2_DATA_SIZE;
/// Full VCD sector size including header and tail (`VCD_SECTOR_SIZE`).
pub const VCD_SECTOR_SIZE: usize = CD_RAW_SECTOR_SIZE;
/// Logical sector containing VCD entry points (`VCD_ENTRIES_SECTOR`).
pub const VCD_ENTRIES_SECTOR: i32 = 151;

/// Size of available payload data on a CDDA sector (`CDDA_DATA_SIZE`).
pub const CDDA_DATA_SIZE: usize = CD_RAW_SECTOR_SIZE;
/// Full CDDA sector size (`CDDA_SECTOR_SIZE`).
pub const CDDA_SECTOR_SIZE: usize = CD_RAW_SECTOR_SIZE;
/// Number of CDDA audio frames per second (`CD_ROM_CDDA_FRAMES`).
pub const CD_ROM_CDDA_FRAMES: usize = (44100 * 4) / CDDA_DATA_SIZE;

const _: () = assert!((44100 * 4) % CDDA_DATA_SIZE == 0);

/// Maximum number of entry points stored in `EntriesSect`.
pub const VCD_MAX_ENTRIES: usize = 500;
/// Size in bytes of the trailing zero padding in `EntriesSect`.
pub const VCD_ENTRIES_ZEROS_LEN: usize = 36;
/// Identifier string expected in `EntriesSect::psz_id`.
pub const VCD_ENTRIES_ID: &[u8; 8] = b"ENTRYVCD";

/// Return code for successful `ioctl_ReadSectors`.
pub const IOCTL_READ_SUCCESS: i32 = 0;
/// Return code for a recoverable `ioctl_ReadSectors` failure (e.g. a scratch).
pub const IOCTL_READ_RECOVERABLE_ERR: i32 = -1;
/// Return code for an irrecoverable `ioctl_ReadSectors` failure (e.g. disc ejected).
pub const IOCTL_READ_IRRECOVERABLE_ERR: i32 = -2;

/// Converts `(minute, second, frame)` MSF address to a Logical Block Address (`MSF_TO_LBA`).
#[inline]
pub const fn msf_to_lba(min: u8, sec: u8, frame: u8) -> i32 {
    frame as i32 + (CD_ROM_CDDA_FRAMES as i32) * (sec as i32 + 60 * (min as i32))
}

/// Converts `(minute, second, frame)` MSF address to a 0-based LBA subtracting the 2-second pregap (`MSF_TO_LBA2`).
#[inline]
pub const fn msf_to_lba2(min: u8, sec: u8, frame: u8) -> i32 {
    frame as i32 + (CD_ROM_CDDA_FRAMES as i32) * (sec as i32 - 2 + 60 * (min as i32))
}

/// Converts a single Binary-Coded Decimal byte to binary (`BCD_TO_BIN`).
#[inline]
pub const fn bcd_to_bin(i: u8) -> u8 {
    (i & 0x0f) + 10 * (i >> 4)
}

/// Validates and converts a single Binary-Coded Decimal byte to binary.
#[inline]
pub const fn try_bcd_to_bin(i: u8) -> Option<u8> {
    let lo = i & 0x0f;
    let hi = i >> 4;
    if lo <= 9 && hi <= 9 {
        Some(lo + 10 * hi)
    } else {
        None
    }
}

/// TOC track entry (`vcddev_sector_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VcddevSector {
    pub i_lba: i32,
    pub i_control: i32,
}

impl VcddevSector {
    /// Creates a new `VcddevSector`.
    pub const fn new(i_lba: i32, i_control: i32) -> Self {
        Self { i_lba, i_control }
    }

    /// Returns `true` if `CD_ROM_SUBCODE_DATA` is set in `i_control`.
    pub const fn is_data_track(self) -> bool {
        (self.i_control & CD_ROM_SUBCODE_DATA) != 0
    }
}

/// Table of contents structure (`vcddev_toc_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VcddevToc {
    pub i_tracks: i32,
    pub p_sectors: Vec<VcddevSector>,
    pub i_first_track: i32,
    pub i_last_track: i32,
}

impl VcddevToc {
    /// Allocates and zero-initializes a new TOC (`vcddev_toc_New`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears sectors and resets all TOC fields to zero (`vcddev_toc_Reset`).
    pub fn reset(&mut self) {
        self.p_sectors.clear();
        self.i_tracks = 0;
        self.i_first_track = 0;
        self.i_last_track = 0;
    }

    /// Drops and consumes the TOC (`vcddev_toc_Free`).
    pub fn free(self) {
        drop(self);
    }

    /// Returns the number of tracks as `usize` when non-negative.
    pub fn track_count(&self) -> usize {
        usize::try_from(self.i_tracks).unwrap_or(0)
    }
}

/// Minute/second/frame disc location (`msf_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Msf {
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
}

impl Msf {
    /// Creates a new [`Msf`] address.
    pub const fn new(minute: u8, second: u8, frame: u8) -> Self {
        Self {
            minute,
            second,
            frame,
        }
    }

    /// Decodes BCD-encoded minute, second, and frame fields to binary.
    pub const fn from_bcd(self) -> Self {
        Self {
            minute: bcd_to_bin(self.minute),
            second: bcd_to_bin(self.second),
            frame: bcd_to_bin(self.frame),
        }
    }

    /// Validates and decodes BCD-encoded fields to binary.
    pub const fn try_from_bcd(self) -> Option<Self> {
        let (Some(minute), Some(second), Some(frame)) = (
            try_bcd_to_bin(self.minute),
            try_bcd_to_bin(self.second),
            try_bcd_to_bin(self.frame),
        ) else {
            return None;
        };
        if second >= 60 || frame as usize >= CD_ROM_CDDA_FRAMES {
            return None;
        }
        Some(Self {
            minute,
            second,
            frame,
        })
    }

    /// Converts this binary MSF address to LBA via [`msf_to_lba`].
    pub const fn to_lba(self) -> i32 {
        msf_to_lba(self.minute, self.second, self.frame)
    }

    /// Converts this binary MSF address to LBA2 via [`msf_to_lba2`].
    pub const fn to_lba2(self) -> i32 {
        msf_to_lba2(self.minute, self.second, self.frame)
    }
}

/// Single entry inside [`EntriesSect`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VcdEntry {
    /// Track number.
    pub i_track: u8,
    /// MSF location (stored in BCD format in raw sectors).
    pub msf: Msf,
}

impl VcdEntry {
    /// Creates a new [`VcdEntry`].
    pub const fn new(i_track: u8, msf: Msf) -> Self {
        Self { i_track, msf }
    }

    /// Converts the BCD `msf` field to a binary [`Msf`].
    pub const fn decoded_msf(self) -> Msf {
        self.msf.from_bcd()
    }
}

/// Sector containing VCD entry points (`entries_sect_t`, 2048 bytes).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EntriesSect {
    /// ASCII signature, expected to be `"ENTRYVCD"`.
    pub psz_id: [u8; 8],
    /// `0x02` for VCD 2.0, `0x01` for SVCD.
    pub i_version: u8,
    /// `0x01` for VCD 1.1, `0x00` otherwise.
    pub i_sys_prof_tag: u8,
    /// Number of valid entries (`<= 500`).
    pub i_entries_nb: u16,
    /// Fixed table of up to 500 entry points.
    pub entry: [VcdEntry; VCD_MAX_ENTRIES],
    /// Trailing padding bytes (should be `0x00`).
    pub zeros: [u8; VCD_ENTRIES_ZEROS_LEN],
}

impl Default for EntriesSect {
    fn default() -> Self {
        Self {
            psz_id: [0; 8],
            i_version: 0,
            i_sys_prof_tag: 0,
            i_entries_nb: 0,
            entry: [VcdEntry::default(); VCD_MAX_ENTRIES],
            zeros: [0; VCD_ENTRIES_ZEROS_LEN],
        }
    }
}

impl EntriesSect {
    /// Returns `true` if `psz_id` equals `"ENTRYVCD"`.
    pub fn has_vcd_id(&self) -> bool {
        &self.psz_id == VCD_ENTRIES_ID
    }

    /// Returns the active slice of entry points bounded by `VCD_MAX_ENTRIES`.
    pub fn entries(&self) -> &[VcdEntry] {
        let count = usize::from(self.i_entries_nb).min(VCD_MAX_ENTRIES);
        &self.entry[..count]
    }

    /// Parses an [`EntriesSect`] from a 2048-byte Mode 1 / XA Form 1 sector using big-endian `i_entries_nb`.
    pub fn from_be_bytes(data: &[u8]) -> VlcResult<Self> {
        Self::from_bytes_inner(data, true)
    }

    /// Parses an [`EntriesSect`] from a 2048-byte sector using little-endian `i_entries_nb`.
    pub fn from_le_bytes(data: &[u8]) -> VlcResult<Self> {
        Self::from_bytes_inner(data, false)
    }

    fn from_bytes_inner(data: &[u8], big_endian: bool) -> VlcResult<Self> {
        if data.len() < CD_ROM_MODE1_DATA_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "entries sector too short: {} < {}",
                data.len(),
                CD_ROM_MODE1_DATA_SIZE
            )));
        }

        let mut sect = Self::default();
        sect.psz_id.copy_from_slice(&data[0..8]);
        sect.i_version = data[8];
        sect.i_sys_prof_tag = data[9];
        let count_bytes = [data[10], data[11]];
        sect.i_entries_nb = if big_endian {
            u16::from_be_bytes(count_bytes)
        } else {
            u16::from_le_bytes(count_bytes)
        };

        let mut offset = 12;
        for slot in &mut sect.entry {
            slot.i_track = data[offset];
            slot.msf = Msf::new(data[offset + 1], data[offset + 2], data[offset + 3]);
            offset += 4;
        }
        sect.zeros
            .copy_from_slice(&data[offset..offset + VCD_ENTRIES_ZEROS_LEN]);
        Ok(sect)
    }

    /// Serializes this [`EntriesSect`] into a 2048-byte sector using big-endian `i_entries_nb`.
    pub fn to_be_bytes(&self) -> [u8; CD_ROM_MODE1_DATA_SIZE] {
        self.to_bytes_inner(true)
    }

    /// Serializes this [`EntriesSect`] into a 2048-byte sector using little-endian `i_entries_nb`.
    pub fn to_le_bytes(&self) -> [u8; CD_ROM_MODE1_DATA_SIZE] {
        self.to_bytes_inner(false)
    }

    fn to_bytes_inner(&self, big_endian: bool) -> [u8; CD_ROM_MODE1_DATA_SIZE] {
        let mut out = [0u8; CD_ROM_MODE1_DATA_SIZE];
        out[0..8].copy_from_slice(&self.psz_id);
        out[8] = self.i_version;
        out[9] = self.i_sys_prof_tag;
        let count_bytes = if big_endian {
            self.i_entries_nb.to_be_bytes()
        } else {
            self.i_entries_nb.to_le_bytes()
        };
        out[10..12].copy_from_slice(&count_bytes);

        let mut offset = 12;
        for slot in &self.entry {
            out[offset] = slot.i_track;
            out[offset + 1] = slot.msf.minute;
            out[offset + 2] = slot.msf.second;
            out[offset + 3] = slot.msf.frame;
            offset += 4;
        }
        out[offset..offset + VCD_ENTRIES_ZEROS_LEN].copy_from_slice(&self.zeros);
        out
    }
}

/// Failure classification returned by `ioctl_ReadSectors`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ReadSectorError {
    /// `-1`: recoverable failure, or at least not known not to be (e.g. a scratch).
    Recoverable,
    /// `-2`: irrecoverable failure (e.g. disc ejected, device unplugged).
    Irrecoverable,
}

impl ReadSectorError {
    /// Converts to the upstream C `int` return code (`-1` or `-2`).
    pub const fn as_code(self) -> i32 {
        match self {
            Self::Recoverable => IOCTL_READ_RECOVERABLE_ERR,
            Self::Irrecoverable => IOCTL_READ_IRRECOVERABLE_ERR,
        }
    }

    /// Converts an upstream `ioctl_ReadSectors` return code into `Result<(), Self>`.
    pub const fn from_code(code: i32) -> Result<(), Self> {
        match code {
            IOCTL_READ_SUCCESS => Ok(()),
            IOCTL_READ_RECOVERABLE_ERR => Err(Self::Recoverable),
            _ => Err(Self::Irrecoverable),
        }
    }
}

impl fmt::Display for ReadSectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Recoverable => write!(f, "recoverable sector read failure (-1)"),
            Self::Irrecoverable => write!(f, "irrecoverable sector read failure (-2)"),
        }
    }
}

impl std::error::Error for ReadSectorError {}

impl From<ReadSectorError> for VlcError {
    fn from(err: ReadSectorError) -> Self {
        VlcError::Io(err.to_string())
    }
}

/// Returns `(sector_stride, data_offset, payload_size)` for a given [`DiscType`].
pub const fn disc_sector_layout(disc_type: DiscType) -> (usize, usize, usize) {
    match disc_type {
        DiscType::Cdda => (CDDA_SECTOR_SIZE, 0, CDDA_DATA_SIZE),
        DiscType::Vcd => (VCD_SECTOR_SIZE, VCD_DATA_START, VCD_DATA_SIZE),
    }
}

/// Trait abstracting the CD-ROM / VCD sector and TOC I/O backend (`vcddev_t`).
pub trait CdromBackend: Send + Sync {
    /// Reads the disc table of contents (`ioctl_GetTOC`).
    fn get_toc(&self) -> VlcResult<VcddevToc>;

    /// Reads `nb_sectors` starting at `sector` into `buffer` (`ioctl_ReadSectors`).
    fn read_sectors(
        &self,
        sector: i32,
        buffer: &mut [u8],
        nb_sectors: usize,
        disc_type: DiscType,
    ) -> Result<(), ReadSectorError>;

    /// Reads CD-TEXT metadata where index `0` holds album metadata (`ioctl_GetCdText`).
    fn get_cd_text(&self) -> VlcResult<Vec<VlcMeta>>;
}

/// In-memory raw 2352-byte sector image backend for deterministic testing and image playback.
#[derive(Debug, Clone, Default)]
pub struct MemoryCdromBackend {
    raw_sectors: Vec<u8>,
    toc: VcddevToc,
    cd_text: Vec<VlcMeta>,
}

impl MemoryCdromBackend {
    /// Creates an in-memory CD-ROM backend from raw 2352-byte sectors, TOC, and CD-TEXT.
    pub fn new(raw_sectors: Vec<u8>, toc: VcddevToc, cd_text: Vec<VlcMeta>) -> Self {
        Self {
            raw_sectors,
            toc,
            cd_text,
        }
    }

    /// Returns the total number of full 2352-byte sectors stored.
    pub fn sector_count(&self) -> usize {
        self.raw_sectors.len() / CD_RAW_SECTOR_SIZE
    }
}

impl CdromBackend for MemoryCdromBackend {
    fn get_toc(&self) -> VlcResult<VcddevToc> {
        Ok(self.toc.clone())
    }

    fn read_sectors(
        &self,
        sector: i32,
        buffer: &mut [u8],
        nb_sectors: usize,
        disc_type: DiscType,
    ) -> Result<(), ReadSectorError> {
        if sector < 0 {
            return Err(ReadSectorError::Irrecoverable);
        }
        let (stride, data_offset, data_size) = disc_sector_layout(disc_type);
        let required = nb_sectors
            .checked_mul(data_size)
            .ok_or(ReadSectorError::Irrecoverable)?;
        if buffer.len() < required {
            return Err(ReadSectorError::Irrecoverable);
        }

        let start_sector = sector as usize;
        for i in 0..nb_sectors {
            let raw_start = start_sector
                .checked_add(i)
                .and_then(|s| s.checked_mul(stride))
                .ok_or(ReadSectorError::Irrecoverable)?;
            let raw_end = raw_start
                .checked_add(stride)
                .ok_or(ReadSectorError::Irrecoverable)?;
            if raw_end > self.raw_sectors.len() {
                return Err(ReadSectorError::Irrecoverable);
            }
            let src = &self.raw_sectors[raw_start + data_offset..raw_start + data_offset + data_size];
            let dst_start = i * data_size;
            buffer[dst_start..dst_start + data_size].copy_from_slice(src);
        }
        Ok(())
    }

    fn get_cd_text(&self) -> VlcResult<Vec<VlcMeta>> {
        if self.cd_text.is_empty() {
            return Err(VlcError::NotFound("no CD-TEXT metadata available".into()));
        }
        Ok(self.cd_text.clone())
    }
}

/// File-backed raw 2352-byte sector image backend.
#[derive(Debug)]
pub struct FileImageBackend {
    file: Mutex<File>,
    byte_len: u64,
    toc: VcddevToc,
}

impl FileImageBackend {
    /// Opens a regular raw disc image file and builds a single-track fallback TOC if needed.
    pub fn open(path: &str) -> VlcResult<Self> {
        let file = File::open(path)
            .map_err(|e| VlcError::Io(format!("failed to open disc image '{path}': {e}")))?;
        let meta = file
            .metadata()
            .map_err(|e| VlcError::Io(format!("failed to stat disc image '{path}': {e}")))?;
        if !meta.is_file() {
            return Err(VlcError::Unsupported(format!(
                "raw optical device ioctl is unavailable in pure Rust for '{path}'"
            )));
        }
        let byte_len = meta.len();
        let sectors = i32::try_from(byte_len / CD_RAW_SECTOR_SIZE as u64).unwrap_or(i32::MAX);
        let toc = VcddevToc {
            i_tracks: 1,
            p_sectors: vec![
                VcddevSector::new(0, CD_ROM_SUBCODE_DATA),
                VcddevSector::new(sectors, CD_ROM_SUBCODE_DATA),
            ],
            i_first_track: 1,
            i_last_track: 1,
        };
        Ok(Self {
            file: Mutex::new(file),
            byte_len,
            toc,
        })
    }
}

impl CdromBackend for FileImageBackend {
    fn get_toc(&self) -> VlcResult<VcddevToc> {
        Ok(self.toc.clone())
    }

    fn read_sectors(
        &self,
        sector: i32,
        buffer: &mut [u8],
        nb_sectors: usize,
        disc_type: DiscType,
    ) -> Result<(), ReadSectorError> {
        if sector < 0 {
            return Err(ReadSectorError::Irrecoverable);
        }
        let (stride, data_offset, data_size) = disc_sector_layout(disc_type);
        let required = nb_sectors
            .checked_mul(data_size)
            .ok_or(ReadSectorError::Irrecoverable)?;
        if buffer.len() < required {
            return Err(ReadSectorError::Irrecoverable);
        }

        let start_byte = (sector as u64)
            .checked_mul(stride as u64)
            .ok_or(ReadSectorError::Irrecoverable)?;
        let total_raw = (nb_sectors as u64)
            .checked_mul(stride as u64)
            .ok_or(ReadSectorError::Irrecoverable)?;
        let end_byte = start_byte
            .checked_add(total_raw)
            .ok_or(ReadSectorError::Irrecoverable)?;
        if end_byte > self.byte_len {
            return Err(ReadSectorError::Irrecoverable);
        }

        let mut guard = self
            .file
            .lock()
            .map_err(|_| ReadSectorError::Irrecoverable)?;
        guard
            .seek(SeekFrom::Start(start_byte))
            .map_err(|_| ReadSectorError::Irrecoverable)?;

        let mut raw_sector = vec![0u8; stride];
        for i in 0..nb_sectors {
            guard
                .read_exact(&mut raw_sector)
                .map_err(|_| ReadSectorError::Recoverable)?;
            let dst_start = i * data_size;
            buffer[dst_start..dst_start + data_size]
                .copy_from_slice(&raw_sector[data_offset..data_offset + data_size]);
        }
        Ok(())
    }

    fn get_cd_text(&self) -> VlcResult<Vec<VlcMeta>> {
        Err(VlcError::NotFound(
            "CD-TEXT metadata is not stored in raw sector images".into(),
        ))
    }
}

/// Open CD-ROM / VCD device handle (`vcddev_t`).
pub struct VcdDev {
    device_path: String,
    backend: Box<dyn CdromBackend>,
}

impl fmt::Debug for VcdDev {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VcdDev")
            .field("device_path", &self.device_path)
            .finish_non_exhaustive()
    }
}

impl VcdDev {
    /// Creates a [`VcdDev`] handle backed by a custom [`CdromBackend`].
    pub fn with_backend(device_path: impl Into<String>, backend: Box<dyn CdromBackend>) -> Self {
        Self {
            device_path: device_path.into(),
            backend,
        }
    }

    /// Creates an in-memory [`VcdDev`] handle from raw 2352-byte sectors.
    pub fn from_memory(
        device_path: impl Into<String>,
        raw_sectors: Vec<u8>,
        toc: VcddevToc,
        cd_text: Vec<VlcMeta>,
    ) -> Self {
        Self::with_backend(
            device_path,
            Box::new(MemoryCdromBackend::new(raw_sectors, toc, cd_text)),
        )
    }

    /// Returns the device or image path associated with this handle.
    pub fn device_path(&self) -> &str {
        &self.device_path
    }
}

/// Opens a CD-ROM / VCD device or raw disc image (`ioctl_Open`).
pub fn ioctl_open(device: &str) -> VlcResult<VcdDev> {
    if device.is_empty() {
        return Err(VlcError::InvalidArg("empty CD-ROM device path".into()));
    }
    let backend = FileImageBackend::open(device)?;
    Ok(VcdDev::with_backend(device, Box::new(backend)))
}

/// Closes an open [`VcdDev`] handle (`ioctl_Close`).
pub fn ioctl_close(dev: VcdDev) {
    drop(dev);
}

/// Reads the table of contents from an open [`VcdDev`] (`ioctl_GetTOC`).
pub fn ioctl_get_toc(dev: &VcdDev) -> VlcResult<VcddevToc> {
    dev.backend.get_toc()
}

/// Reads `nb_sectors` starting at `sector` from an open [`VcdDev`] (`ioctl_ReadSectors`).
pub fn ioctl_read_sectors(
    dev: &VcdDev,
    sector: i32,
    buffer: &mut [u8],
    nb_sectors: usize,
    disc_type: DiscType,
) -> Result<(), ReadSectorError> {
    dev.backend
        .read_sectors(sector, buffer, nb_sectors, disc_type)
}

/// Reads CD-TEXT metadata (`ioctl_GetCdText`). Track 0 contains album metadata.
pub fn ioctl_get_cd_text(dev: &VcdDev) -> VlcResult<Vec<VlcMeta>> {
    dev.backend.get_cd_text()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_msf_bcd_conversions() {
        assert_eq!(CD_RAW_SECTOR_SIZE, 2352);
        assert_eq!(CD_ROM_CDDA_FRAMES, 75);
        assert_eq!(CD_ROM_XA_INTERVAL, 11_400);
        assert_eq!(VCD_DATA_START + VCD_DATA_SIZE, 2348);

        assert_eq!(msf_to_lba(0, 2, 0), 150);
        assert_eq!(msf_to_lba2(0, 2, 0), 0);
        assert_eq!(msf_to_lba2(0, 0, 0), -150);
        assert_eq!(msf_to_lba(1, 2, 3), 4653);

        assert_eq!(bcd_to_bin(0x00), 0);
        assert_eq!(bcd_to_bin(0x15), 15);
        assert_eq!(bcd_to_bin(0x59), 59);
        assert_eq!(try_bcd_to_bin(0x2a), None);

        let bcd = Msf::new(0x01, 0x23, 0x45);
        assert_eq!(bcd.try_from_bcd(), Some(Msf::new(1, 23, 45)));
    }

    #[test]
    fn entries_sector_roundtrip_and_slicing() {
        let mut sect = EntriesSect::default();
        sect.psz_id = *VCD_ENTRIES_ID;
        sect.i_version = 0x02;
        sect.i_sys_prof_tag = 0x00;
        sect.i_entries_nb = 2;
        sect.entry[0] = VcdEntry::new(2, Msf::new(0x00, 0x04, 0x00));
        sect.entry[1] = VcdEntry::new(3, Msf::new(0x01, 0x30, 0x15));

        let raw = sect.to_be_bytes();
        assert_eq!(raw.len(), CD_ROM_MODE1_DATA_SIZE);

        let parsed = EntriesSect::from_be_bytes(&raw).expect("valid 2048-byte sector");
        assert!(parsed.has_vcd_id());
        assert_eq!(parsed.i_version, 0x02);
        assert_eq!(parsed.entries().len(), 2);
        assert_eq!(parsed.entries()[1].i_track, 3);
        assert_eq!(parsed.entries()[1].decoded_msf(), Msf::new(1, 30, 15));

        let short_err = EntriesSect::from_be_bytes(&raw[..100]);
        assert!(matches!(short_err, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn toc_lifecycle_and_memory_ioctl_read_sectors() {
        let mut toc = VcddevToc::new();
        toc.i_tracks = 1;
        toc.i_first_track = 1;
        toc.i_last_track = 1;
        toc.p_sectors = vec![
            VcddevSector::new(0, CD_ROM_SUBCODE_DATA),
            VcddevSector::new(2, CD_ROM_SUBCODE_DATA),
        ];
        assert!(toc.p_sectors[0].is_data_track());
        assert_eq!(toc.track_count(), 1);

        let mut raw = vec![0u8; 2 * CD_RAW_SECTOR_SIZE];
        raw[VCD_DATA_START] = 0xAA;
        raw[VCD_DATA_START + VCD_DATA_SIZE - 1] = 0xBB;
        raw[CD_RAW_SECTOR_SIZE + VCD_DATA_START] = 0xCC;

        let mut album = VlcMeta::new();
        album.set("album", "Test Disc");

        let dev = VcdDev::from_memory("mem://vcd", raw, toc.clone(), vec![album]);
        assert_eq!(ioctl_get_toc(&dev).unwrap(), toc);

        let mut vcd_buf = vec![0u8; VCD_DATA_SIZE * 2];
        ioctl_read_sectors(&dev, 0, &mut vcd_buf, 2, DiscType::Vcd).unwrap();
        assert_eq!(vcd_buf[0], 0xAA);
        assert_eq!(vcd_buf[VCD_DATA_SIZE - 1], 0xBB);
        assert_eq!(vcd_buf[VCD_DATA_SIZE], 0xCC);

        let mut cdda_buf = vec![0u8; CDDA_DATA_SIZE];
        ioctl_read_sectors(&dev, 0, &mut cdda_buf, 1, DiscType::Cdda).unwrap();
        assert_eq!(cdda_buf[VCD_DATA_START], 0xAA);

        let err = ioctl_read_sectors(&dev, 2, &mut vcd_buf, 1, DiscType::Vcd).unwrap_err();
        assert_eq!(err, ReadSectorError::Irrecoverable);
        assert_eq!(err.as_code(), IOCTL_READ_IRRECOVERABLE_ERR);

        let meta = ioctl_get_cd_text(&dev).unwrap();
        assert_eq!(meta[0].get("album"), Some("Test Disc"));
        ioctl_close(dev);

        toc.reset();
        assert_eq!(toc.i_tracks, 0);
        assert!(toc.p_sectors.is_empty());
        toc.free();
    }
}
