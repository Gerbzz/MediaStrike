//! Pure-Rust port of `videolan/vlc` `modules/access/vcd/cdrom_internals.h`.
//!
//! Upstream provenance:
//! - Source: `modules/access/vcd/cdrom_internals.h` (cdrom tools private header)
//! - Copyright (C) 1998-2001 VLC authors and VideoLAN
//! - Authors: Johan Bilien, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module defines the internal VCD/CD-ROM device descriptor (`VcdDev`),
//! track-count limits, sector read mode constants, Windows `DeviceIoControl`
//! CD-ROM structures/IOCTL codes, OS/2 packed CD-ROM structures, and traits
//! representing the platform-specific backend prototypes declared in
//! `cdrom_internals.h`.

use crate::prelude::*;

/// Binary open-mode fallback when the platform does not define `O_BINARY`.
pub const O_BINARY: i32 = 0;

/// Header guard/type marker matching `#define VCDDEV_T 1`.
pub const VCDDEV_T: i32 = 1;

/// Minimum valid Red Book / CD-ROM track number (`CD_MIN_TRACK_NO`).
pub const CD_MIN_TRACK_NO: u8 = 1;

/// Maximum valid Red Book / CD-ROM track number (`CD_MAX_TRACK_NO`).
pub const CD_MAX_TRACK_NO: u8 = 99;

/// Maximum number of playable tracks on a CD (`CD_TRACKS_COUNT_MAX`).
pub const CD_TRACKS_COUNT_MAX: usize = (CD_MAX_TRACK_NO - CD_MIN_TRACK_NO + 1) as usize;

/// Maximum number of TOC entries including the lead-out track
/// (`CD_TRACKS_WITH_LEADOUT_COUNT_MAX`).
pub const CD_TRACKS_WITH_LEADOUT_COUNT_MAX: usize = CD_TRACKS_COUNT_MAX + 1;

/// Maximum number of tracks in Win32 `CDROM_TOC` (`MAXIMUM_NUMBER_TRACKS`).
pub const MAXIMUM_NUMBER_TRACKS: usize = CD_TRACKS_WITH_LEADOUT_COUNT_MAX;

/// Mode 2 Form 2 sector type byte (`SECTOR_TYPE_MODE2_FORM2`, MMC `READ CD`).
pub const SECTOR_TYPE_MODE2_FORM2: u8 = 0x14;

/// CD-DA sector type byte (`SECTOR_TYPE_CDDA`, MMC `READ CD`).
pub const SECTOR_TYPE_CDDA: u8 = 0x04;

/// MMC `READ CD` flags for raw Mode 2 sector reads (`READ_CD_RAW_MODE2`).
pub const READ_CD_RAW_MODE2: u8 = 0xF0;

/// MMC `READ CD` flags for user-data-only reads (`READ_CD_USERDATA`).
pub const READ_CD_USERDATA: u8 = 0x10;

// ---------------------------------------------------------------------------
// Win32 DeviceIoControl constants
// ---------------------------------------------------------------------------

/// Windows `FILE_DEVICE_CD_ROM` device type constant.
pub const FILE_DEVICE_CD_ROM: u32 = 0x0000_0002;

/// Windows `METHOD_BUFFERED` I/O transfer type.
pub const METHOD_BUFFERED: u32 = 0;

/// Windows `METHOD_OUT_DIRECT` I/O transfer type.
pub const METHOD_OUT_DIRECT: u32 = 2;

/// Windows `FILE_READ_ACCESS` access mask.
pub const FILE_READ_ACCESS: u32 = 0x0001;

/// Computes a Windows `CTL_CODE` value from its four components.
pub const fn ctl_code(device_type: u32, function: u32, method: u32, access: u32) -> u32 {
    (device_type << 16) | (access << 14) | (function << 2) | method
}

/// Base device type for CD-ROM IOCTLs (`IOCTL_CDROM_BASE`).
pub const IOCTL_CDROM_BASE: u32 = FILE_DEVICE_CD_ROM;

/// Win32 `IOCTL_CDROM_READ_TOC` control code.
pub const IOCTL_CDROM_READ_TOC: u32 =
    ctl_code(IOCTL_CDROM_BASE, 0x0000, METHOD_BUFFERED, FILE_READ_ACCESS);

/// Win32 `IOCTL_CDROM_RAW_READ` control code.
pub const IOCTL_CDROM_RAW_READ: u32 =
    ctl_code(IOCTL_CDROM_BASE, 0x000F, METHOD_OUT_DIRECT, FILE_READ_ACCESS);

/// Win32 `IOCTL_CDROM_READ_TOC_EX` control code.
pub const IOCTL_CDROM_READ_TOC_EX: u32 =
    ctl_code(IOCTL_CDROM_BASE, 0x0015, METHOD_BUFFERED, FILE_READ_ACCESS);

/// Minimum payload size for `CDROM_READ_TOC_EX` (`MINIMUM_CDROM_READ_TOC_EX_SIZE`).
pub const MINIMUM_CDROM_READ_TOC_EX_SIZE: usize = 2;

/// `CDROM_READ_TOC_EX` format: standard TOC.
pub const CDROM_READ_TOC_EX_FORMAT_TOC: u8 = 0x00;

/// `CDROM_READ_TOC_EX` format: session info.
pub const CDROM_READ_TOC_EX_FORMAT_SESSION: u8 = 0x01;

/// `CDROM_READ_TOC_EX` format: full TOC.
pub const CDROM_READ_TOC_EX_FORMAT_FULL_TOC: u8 = 0x02;

/// `CDROM_READ_TOC_EX` format: PMA.
pub const CDROM_READ_TOC_EX_FORMAT_PMA: u8 = 0x03;

/// `CDROM_READ_TOC_EX` format: ATIP.
pub const CDROM_READ_TOC_EX_FORMAT_ATIP: u8 = 0x04;

/// `CDROM_READ_TOC_EX` format: CD-TEXT.
pub const CDROM_READ_TOC_EX_FORMAT_CDTEXT: u8 = 0x05;

// ---------------------------------------------------------------------------
// Core VCD device and TOC structures (`vcddev_s`, `vcddev_toc_t`)
// ---------------------------------------------------------------------------

/// Single sector entry in a VCD/CD-ROM TOC (`vcddev_sector_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VcddevSector {
    /// Logical block address (`i_lba`).
    pub lba: i32,
    /// Sub-channel control nibble (`i_control`).
    pub control: i32,
}

/// Track layout table stored inside `VcdDev` (`vcddev_toc_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VcddevToc {
    /// Number of tracks (`i_tracks`).
    pub tracks: i32,
    /// Track start sectors including lead-out (`p_sectors`).
    pub sectors: Vec<VcddevSector>,
    /// First track number (`i_first_track`).
    pub first_track: i32,
    /// Last track number (`i_last_track`).
    pub last_track: i32,
}

impl VcddevToc {
    /// Creates an empty TOC.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all TOC fields and clears stored sectors (`vcddev_toc_Reset`).
    pub fn reset(&mut self) {
        self.tracks = 0;
        self.sectors.clear();
        self.first_track = 0;
        self.last_track = 0;
    }
}

/// Platform-neutral handle for an opened physical CD/VCD device.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VcdDeviceHandle {
    /// No physical device is open.
    #[default]
    Closed,
    /// POSIX file descriptor (`i_device_handle`).
    PosixFd(i32),
    /// Windows `HANDLE` numeric value (`h_device_handle`).
    Win32Handle(u64),
    /// OS/2 `HFILE` numeric value (`hcd`).
    Os2Hfile(u32),
}

impl VcdDeviceHandle {
    /// Returns `true` when a device handle is currently open.
    pub const fn is_open(self) -> bool {
        !matches!(self, Self::Closed)
    }
}

/// Internal VCD device state (`struct vcddev_s` / `vcddev_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VcdDev {
    /// Device path or image filename (`psz_dev`).
    pub dev: String,
    /// File descriptor used in VCD image mode (`i_vcdimage_handle`, `-1` when closed).
    pub vcdimage_handle: i32,
    /// Parsed tracks layout on the VCD (`toc`).
    pub toc: VcddevToc,
    /// Platform handle used in VCD device mode.
    pub device_handle: VcdDeviceHandle,
}

impl Default for VcdDev {
    fn default() -> Self {
        Self {
            dev: String::new(),
            vcdimage_handle: -1,
            toc: VcddevToc::new(),
            device_handle: VcdDeviceHandle::Closed,
        }
    }
}

impl VcdDev {
    /// Creates a new `VcdDev` bound to `dev` with closed handles and an empty TOC.
    pub fn new(dev: impl Into<String>) -> Self {
        Self {
            dev: dev.into(),
            ..Self::default()
        }
    }

    /// Returns `true` if the VCD image file handle is valid (`>= 0`).
    pub const fn has_image_handle(&self) -> bool {
        self.vcdimage_handle >= 0
    }

    /// Returns `true` if a physical device handle is open.
    pub const fn has_device_handle(&self) -> bool {
        self.device_handle.is_open()
    }
}

// ---------------------------------------------------------------------------
// Win32 DeviceIoControl structures
// ---------------------------------------------------------------------------

/// Win32 `TRACK_DATA` descriptor (8 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TrackData {
    /// Reserved byte (`Reserved`).
    pub reserved: u8,
    /// Packed `Control` (bits 0..=3) and `Adr` (bits 4..=7).
    pub control_adr: u8,
    /// Track number (`TrackNumber`, or `0xAA` for lead-out).
    pub track_number: u8,
    /// Reserved byte (`Reserved1`).
    pub reserved1: u8,
    /// Track start address (`Address[4]`, big-endian LBA or `[0, M, S, F]`).
    pub address: [u8; 4],
}

impl TrackData {
    /// Serialized wire size in bytes.
    pub const WIRE_SIZE: usize = 8;

    /// Constructs a `TrackData` entry from individual fields.
    pub const fn new(control: u8, adr: u8, track_number: u8, address: [u8; 4]) -> Self {
        Self {
            reserved: 0,
            control_adr: ((adr & 0x0F) << 4) | (control & 0x0F),
            track_number,
            reserved1: 0,
            address,
        }
    }

    /// Returns the 4-bit `Control` field.
    pub const fn control(self) -> u8 {
        self.control_adr & 0x0F
    }

    /// Returns the 4-bit `Adr` field.
    pub const fn adr(self) -> u8 {
        (self.control_adr >> 4) & 0x0F
    }

    /// Updates the 4-bit `Control` field while preserving `Adr`.
    pub fn set_control(&mut self, control: u8) {
        self.control_adr = (self.control_adr & 0xF0) | (control & 0x0F);
    }

    /// Updates the 4-bit `Adr` field while preserving `Control`.
    pub fn set_adr(&mut self, adr: u8) {
        self.control_adr = ((adr & 0x0F) << 4) | (self.control_adr & 0x0F);
    }

    /// Interprets `address` as a big-endian 32-bit LBA.
    pub const fn address_lba(self) -> u32 {
        u32::from_be_bytes(self.address)
    }

    /// Deserializes an 8-byte Win32 `TRACK_DATA` entry.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self {
            reserved: bytes[0],
            control_adr: bytes[1],
            track_number: bytes[2],
            reserved1: bytes[3],
            address: [bytes[4], bytes[5], bytes[6], bytes[7]],
        }
    }

    /// Serializes this entry into its 8-byte Win32 wire representation.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        [
            self.reserved,
            self.control_adr,
            self.track_number,
            self.reserved1,
            self.address[0],
            self.address[1],
            self.address[2],
            self.address[3],
        ]
    }
}

/// Win32 `CDROM_TOC` structure.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CdromToc {
    /// Big-endian byte length of the remaining TOC payload (`Length[2]`).
    pub length: [u8; 2],
    /// First track number on the disc (`FirstTrack`).
    pub first_track: u8,
    /// Last playable track number on the disc (`LastTrack`).
    pub last_track: u8,
    /// Track descriptor table (`TrackData[MAXIMUM_NUMBER_TRACKS]`).
    pub track_data: [TrackData; MAXIMUM_NUMBER_TRACKS],
}

impl Default for CdromToc {
    fn default() -> Self {
        Self {
            length: [0, 0],
            first_track: 0,
            last_track: 0,
            track_data: [TrackData::default(); MAXIMUM_NUMBER_TRACKS],
        }
    }
}

impl CdromToc {
    /// Header size in bytes (`Length` + `FirstTrack` + `LastTrack`).
    pub const HEADER_SIZE: usize = 4;

    /// Full fixed structure size in bytes.
    pub const MAX_WIRE_SIZE: usize = Self::HEADER_SIZE + MAXIMUM_NUMBER_TRACKS * TrackData::WIRE_SIZE;

    /// Returns the big-endian `Length` field.
    pub const fn payload_length(&self) -> u16 {
        u16::from_be_bytes(self.length)
    }

    /// Parses a Win32 `CDROM_TOC` buffer (4-byte header + `N * 8`-byte `TRACK_DATA` entries).
    pub fn from_bytes(bytes: &[u8]) -> VlcResult<Self> {
        if bytes.len() < Self::HEADER_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "CDROM_TOC buffer too short: {} bytes (minimum {})",
                bytes.len(),
                Self::HEADER_SIZE
            )));
        }
        if bytes.len() > Self::MAX_WIRE_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "CDROM_TOC buffer too large: {} bytes (maximum {})",
                bytes.len(),
                Self::MAX_WIRE_SIZE
            )));
        }
        let body_len = bytes.len() - Self::HEADER_SIZE;
        if body_len % TrackData::WIRE_SIZE != 0 {
            return Err(VlcError::InvalidArg(format!(
                "CDROM_TOC track table size ({body_len}) is not a multiple of {}",
                TrackData::WIRE_SIZE
            )));
        }

        let mut toc = Self {
            length: [bytes[0], bytes[1]],
            first_track: bytes[2],
            last_track: bytes[3],
            track_data: [TrackData::default(); MAXIMUM_NUMBER_TRACKS],
        };

        let entry_count = body_len / TrackData::WIRE_SIZE;
        for (i, slot) in toc.track_data.iter_mut().take(entry_count).enumerate() {
            let offset = Self::HEADER_SIZE + i * TrackData::WIRE_SIZE;
            let raw: [u8; TrackData::WIRE_SIZE] = bytes[offset..offset + TrackData::WIRE_SIZE]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid TRACK_DATA slice".to_owned()))?;
            *slot = TrackData::from_bytes(raw);
        }

        Ok(toc)
    }

    /// Serializes the header and `entry_count` track entries into bytes.
    pub fn to_bytes(&self, entry_count: usize) -> VlcResult<Vec<u8>> {
        if entry_count > MAXIMUM_NUMBER_TRACKS {
            return Err(VlcError::InvalidArg(format!(
                "entry_count {entry_count} exceeds MAXIMUM_NUMBER_TRACKS ({MAXIMUM_NUMBER_TRACKS})"
            )));
        }
        let mut out = Vec::with_capacity(Self::HEADER_SIZE + entry_count * TrackData::WIRE_SIZE);
        out.extend_from_slice(&self.length);
        out.push(self.first_track);
        out.push(self.last_track);
        for track in self.track_data.iter().take(entry_count) {
            out.extend_from_slice(&track.to_bytes());
        }
        Ok(out)
    }
}

/// Win32 `TRACK_MODE_TYPE` enum passed in `RAW_READ_INFO`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum TrackModeType {
    /// Yellow Book Mode 2 (`YellowMode2`).
    #[default]
    YellowMode2 = 0,
    /// CD-ROM XA Mode 2 Form 2 (`XAForm2`).
    XaForm2 = 1,
    /// Red Book CD-DA audio (`CDDA`).
    Cdda = 2,
}

impl TrackModeType {
    /// Converts a raw `u32` discriminant into `TrackModeType`.
    pub fn from_u32(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::YellowMode2),
            1 => Ok(Self::XaForm2),
            2 => Ok(Self::Cdda),
            other => Err(VlcError::InvalidArg(format!(
                "unknown TRACK_MODE_TYPE discriminant: {other}"
            ))),
        }
    }

    /// Returns the integer discriminant matching Windows `TRACK_MODE_TYPE`.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

/// Win32 `RAW_READ_INFO` input buffer for `IOCTL_CDROM_RAW_READ`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RawReadInfo {
    /// Byte offset on disc (`LARGE_INTEGER DiskOffset`, `sector * 2048`).
    pub disk_offset: i64,
    /// Number of sectors to read (`ULONG SectorCount`).
    pub sector_count: u32,
    /// Sector format (`TRACK_MODE_TYPE TrackMode`).
    pub track_mode: TrackModeType,
}

impl RawReadInfo {
    /// Little-endian wire size on Windows (`8 + 4 + 4 = 16` bytes).
    pub const WIRE_SIZE: usize = 16;

    /// Serializes into little-endian Windows `RAW_READ_INFO` layout.
    pub fn to_le_bytes(self) -> [u8; Self::WIRE_SIZE] {
        let mut out = [0u8; Self::WIRE_SIZE];
        out[0..8].copy_from_slice(&self.disk_offset.to_le_bytes());
        out[8..12].copy_from_slice(&self.sector_count.to_le_bytes());
        out[12..16].copy_from_slice(&self.track_mode.as_u32().to_le_bytes());
        out
    }

    /// Deserializes from little-endian Windows `RAW_READ_INFO` bytes.
    pub fn from_le_bytes(bytes: [u8; Self::WIRE_SIZE]) -> VlcResult<Self> {
        let disk_offset = i64::from_le_bytes(
            bytes[0..8]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid disk_offset".to_owned()))?,
        );
        let sector_count = u32::from_le_bytes(
            bytes[8..12]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid sector_count".to_owned()))?,
        );
        let raw_mode = u32::from_le_bytes(
            bytes[12..16]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid track_mode".to_owned()))?,
        );
        Ok(Self {
            disk_offset,
            sector_count,
            track_mode: TrackModeType::from_u32(raw_mode)?,
        })
    }
}

/// Win32 `CDROM_READ_TOC_EX` input structure (4 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CdromReadTocEx {
    /// Packed `Format` (bits 0..=3), `Reserved1` (bits 4..=6), and `Msf` (bit 7).
    pub flags: u8,
    /// Session or track number (`SessionTrack`).
    pub session_track: u8,
    /// Reserved byte (`Reserved2`).
    pub reserved2: u8,
    /// Reserved byte (`Reserved3`).
    pub reserved3: u8,
}

impl CdromReadTocEx {
    /// Wire size in bytes.
    pub const WIRE_SIZE: usize = 4;

    /// Constructs a `CdromReadTocEx` request.
    pub const fn new(format: u8, msf: bool, session_track: u8) -> Self {
        let msf_bit = if msf { 0x80 } else { 0x00 };
        Self {
            flags: (format & 0x0F) | msf_bit,
            session_track,
            reserved2: 0,
            reserved3: 0,
        }
    }

    /// Returns the 4-bit `Format` field (`CDROM_READ_TOC_EX_FORMAT_*`).
    pub const fn format(self) -> u8 {
        self.flags & 0x0F
    }

    /// Returns the 3-bit `Reserved1` field.
    pub const fn reserved1(self) -> u8 {
        (self.flags >> 4) & 0x07
    }

    /// Returns the 1-bit `Msf` flag.
    pub const fn msf(self) -> bool {
        (self.flags & 0x80) != 0
    }

    /// Serializes into the 4-byte wire representation.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        [self.flags, self.session_track, self.reserved2, self.reserved3]
    }

    /// Deserializes from a 4-byte wire representation.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self {
            flags: bytes[0],
            session_track: bytes[1],
            reserved2: bytes[2],
            reserved3: bytes[3],
        }
    }
}

// ---------------------------------------------------------------------------
// OS/2 packed CD-ROM structures (`#pragma pack(push, 1)`)
// ---------------------------------------------------------------------------

/// OS/2 `os2_msf_t` packed MSF structure (4 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Os2Msf {
    pub frame: u8,
    pub second: u8,
    pub minute: u8,
    pub reserved: u8,
}

impl Os2Msf {
    /// Packed wire size in bytes.
    pub const WIRE_SIZE: usize = 4;

    /// Deserializes from 4 packed bytes.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self {
            frame: bytes[0],
            second: bytes[1],
            minute: bytes[2],
            reserved: bytes[3],
        }
    }

    /// Serializes to 4 packed bytes.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        [self.frame, self.second, self.minute, self.reserved]
    }
}

/// OS/2 `cdrom_get_tochdr_t` packed request (4 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CdromGetTochdr {
    /// Command signature (`sign[4]`, e.g. `*b"CD01"`).
    pub sign: [u8; 4],
}

impl CdromGetTochdr {
    /// Packed wire size in bytes.
    pub const WIRE_SIZE: usize = 4;

    /// Deserializes from 4 packed bytes.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self { sign: bytes }
    }

    /// Serializes to 4 packed bytes.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        self.sign
    }
}

/// OS/2 `cdrom_tochdr_t` packed response (6 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CdromTochdr {
    pub first_track: u8,
    pub last_track: u8,
    pub lead_out: Os2Msf,
}

impl CdromTochdr {
    /// Packed wire size in bytes.
    pub const WIRE_SIZE: usize = 6;

    /// Deserializes from 6 packed bytes.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self {
            first_track: bytes[0],
            last_track: bytes[1],
            lead_out: Os2Msf::from_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]),
        }
    }

    /// Serializes to 6 packed bytes.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        let lo = self.lead_out.to_bytes();
        [self.first_track, self.last_track, lo[0], lo[1], lo[2], lo[3]]
    }
}

/// OS/2 `cdrom_get_track_t` packed request (5 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CdromGetTrack {
    pub sign: [u8; 4],
    pub track: u8,
}

impl CdromGetTrack {
    /// Packed wire size in bytes.
    pub const WIRE_SIZE: usize = 5;

    /// Deserializes from 5 packed bytes.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self {
            sign: [bytes[0], bytes[1], bytes[2], bytes[3]],
            track: bytes[4],
        }
    }

    /// Serializes to 5 packed bytes.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        [self.sign[0], self.sign[1], self.sign[2], self.sign[3], self.track]
    }
}

/// OS/2 `cdrom_track_t` packed response (5 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CdromTrack {
    pub start: Os2Msf,
    /// Packed `adr` (bits 0..=3) and `control` (bits 4..=7).
    pub adr_control: u8,
}

impl CdromTrack {
    /// Packed wire size in bytes.
    pub const WIRE_SIZE: usize = 5;

    /// Constructs a packed `CdromTrack`.
    pub const fn new(start: Os2Msf, adr: u8, control: u8) -> Self {
        Self {
            start,
            adr_control: ((control & 0x0F) << 4) | (adr & 0x0F),
        }
    }

    /// Returns the 4-bit `adr` field.
    pub const fn adr(self) -> u8 {
        self.adr_control & 0x0F
    }

    /// Returns the 4-bit `control` field.
    pub const fn control(self) -> u8 {
        (self.adr_control >> 4) & 0x0F
    }

    /// Deserializes from 5 packed bytes.
    pub const fn from_bytes(bytes: [u8; Self::WIRE_SIZE]) -> Self {
        Self {
            start: Os2Msf::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            adr_control: bytes[4],
        }
    }

    /// Serializes to 5 packed bytes.
    pub const fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        let s = self.start.to_bytes();
        [s[0], s[1], s[2], s[3], self.adr_control]
    }
}

/// OS/2 `cdrom_readlong_t` packed request (13 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CdromReadlong {
    pub sign: [u8; 4],
    pub addr_mode: u8,
    pub sectors: u16,
    pub start: u32,
    pub reserved: u8,
    pub interleaved_size: u8,
}

impl CdromReadlong {
    /// Packed wire size in bytes.
    pub const WIRE_SIZE: usize = 13;

    /// Serializes into 13 packed little-endian bytes.
    pub fn to_le_bytes(self) -> [u8; Self::WIRE_SIZE] {
        let mut out = [0u8; Self::WIRE_SIZE];
        out[0..4].copy_from_slice(&self.sign);
        out[4] = self.addr_mode;
        out[5..7].copy_from_slice(&self.sectors.to_le_bytes());
        out[7..11].copy_from_slice(&self.start.to_le_bytes());
        out[11] = self.reserved;
        out[12] = self.interleaved_size;
        out
    }

    /// Deserializes from 13 packed little-endian bytes.
    pub fn from_le_bytes(bytes: [u8; Self::WIRE_SIZE]) -> VlcResult<Self> {
        let sectors = u16::from_le_bytes(
            bytes[5..7]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid sectors slice".to_owned()))?,
        );
        let start = u32::from_le_bytes(
            bytes[7..11]
                .try_into()
                .map_err(|_| VlcError::InvalidArg("invalid start slice".to_owned()))?,
        );
        Ok(Self {
            sign: [bytes[0], bytes[1], bytes[2], bytes[3]],
            addr_mode: bytes[4],
            sectors,
            start,
            reserved: bytes[11],
            interleaved_size: bytes[12],
        })
    }
}

// ---------------------------------------------------------------------------
// Local prototype contracts (`cdrom_internals.h` static prototypes)
// ---------------------------------------------------------------------------

/// Safe representation of Darwin `CDTOC` data returned by `darwin_getTOC`.
///
/// Replaces C's raw `CDTOC *` and `darwin_freeTOC(p)` macro via Rust ownership.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DarwinCdToc {
    /// Raw `CDTOC` bytes from IOKit.
    pub raw_bytes: Vec<u8>,
}

/// Image-mode open/close backend contract (`OpenVCDImage` / `CloseVCDImage`).
pub trait VcdImageOps {
    /// Opens a cue/bin or raw VCD image file (`OpenVCDImage`).
    fn open_vcd_image(&mut self, path: &str, vcddev: &mut VcdDev) -> VlcResult<()>;

    /// Closes an open VCD image file (`CloseVCDImage`).
    fn close_vcd_image(&mut self, vcddev: &mut VcdDev);
}

/// macOS IOKit CD-ROM TOC backend contract (`darwin_getTOC` / `darwin_getNumberOfTracks`).
pub trait DarwinTocOps {
    /// Reads the raw `CDTOC` from the device (`darwin_getTOC`).
    fn darwin_get_toc(&self, vcddev: &VcdDev) -> VlcResult<DarwinCdToc>;

    /// Extracts descriptor count and first/last track range (`darwin_getNumberOfTracks`).
    fn darwin_get_number_of_tracks(
        &self,
        toc: &DarwinCdToc,
        descriptors_len: usize,
    ) -> VlcResult<(i32, i32, i32)>;
}

/// Win32 device open contract (`win32_vcd_open`).
pub trait Win32VcdOpen {
    /// Opens a Windows CD/VCD device (`win32_vcd_open`).
    fn win32_vcd_open(&mut self, dev: &str, vcddev: &mut VcdDev) -> VlcResult<()>;
}

/// OS/2 device open contract (`os2_vcd_open`).
pub trait Os2VcdOpen {
    /// Opens an OS/2 CD/VCD device (`os2_vcd_open`).
    fn os2_vcd_open(&mut self, dev: &str, vcddev: &mut VcdDev) -> VlcResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_limits_and_win32_ioctls_match_upstream() {
        assert_eq!(CD_MIN_TRACK_NO, 1);
        assert_eq!(CD_MAX_TRACK_NO, 99);
        assert_eq!(CD_TRACKS_COUNT_MAX, 99);
        assert_eq!(CD_TRACKS_WITH_LEADOUT_COUNT_MAX, 100);
        assert_eq!(MAXIMUM_NUMBER_TRACKS, 100);

        // Win32 CTL_CODE values for FILE_DEVICE_CD_ROM (0x0002) and FILE_READ_ACCESS (0x0001).
        assert_eq!(IOCTL_CDROM_READ_TOC, 0x0002_4000);
        assert_eq!(IOCTL_CDROM_RAW_READ, 0x0002_403E);
        assert_eq!(IOCTL_CDROM_READ_TOC_EX, 0x0002_4054);
        assert_eq!(SECTOR_TYPE_MODE2_FORM2, 0x14);
        assert_eq!(SECTOR_TYPE_CDDA, 0x04);
        assert_eq!(READ_CD_RAW_MODE2, 0xF0);
        assert_eq!(READ_CD_USERDATA, 0x10);
    }

    #[test]
    fn win32_track_data_and_toc_roundtrip() {
        let mut t1 = TrackData::new(0x04, 0x01, 1, [0, 0, 0, 150]);
        assert_eq!(t1.control(), 0x04);
        assert_eq!(t1.adr(), 0x01);
        assert_eq!(t1.address_lba(), 150);
        t1.set_control(0x00);
        t1.set_adr(0x02);
        assert_eq!(t1.control(), 0x00);
        assert_eq!(t1.adr(), 0x02);

        let lead_out = TrackData::new(0x04, 0x01, 0xAA, 12_345u32.to_be_bytes());
        let mut toc = CdromToc {
            length: (2u16 + 2 * TrackData::WIRE_SIZE as u16).to_be_bytes(),
            first_track: 1,
            last_track: 1,
            track_data: [TrackData::default(); MAXIMUM_NUMBER_TRACKS],
        };
        toc.track_data[0] = t1;
        toc.track_data[1] = lead_out;

        let encoded = toc.to_bytes(2).expect("valid entry count");
        assert_eq!(encoded.len(), CdromToc::HEADER_SIZE + 2 * TrackData::WIRE_SIZE);

        let decoded = CdromToc::from_bytes(&encoded).expect("valid CDROM_TOC bytes");
        assert_eq!(decoded.payload_length(), 18);
        assert_eq!(decoded.first_track, 1);
        assert_eq!(decoded.last_track, 1);
        assert_eq!(decoded.track_data[0], t1);
        assert_eq!(decoded.track_data[1].track_number, 0xAA);
        assert_eq!(decoded.track_data[1].address_lba(), 12_345);
    }

    #[test]
    fn win32_toc_rejects_malformed_lengths() {
        assert!(CdromToc::from_bytes(&[0, 2, 1]).is_err());
        assert!(CdromToc::from_bytes(&[0, 2, 1, 1, 0, 0, 0]).is_err());
        let toc = CdromToc::default();
        assert!(toc.to_bytes(MAXIMUM_NUMBER_TRACKS + 1).is_err());
    }

    #[test]
    fn win32_raw_read_info_and_read_toc_ex_roundtrip() {
        let info = RawReadInfo {
            disk_offset: 2048 * 750,
            sector_count: 16,
            track_mode: TrackModeType::XaForm2,
        };
        let bytes = info.to_le_bytes();
        let parsed = RawReadInfo::from_le_bytes(bytes).expect("valid RAW_READ_INFO");
        assert_eq!(parsed, info);

        let bad_mode = [0u8; RawReadInfo::WIRE_SIZE];
        let mut bad = bad_mode;
        bad[12] = 99;
        assert!(RawReadInfo::from_le_bytes(bad).is_err());

        let req = CdromReadTocEx::new(CDROM_READ_TOC_EX_FORMAT_FULL_TOC, true, 1);
        assert_eq!(req.format(), CDROM_READ_TOC_EX_FORMAT_FULL_TOC);
        assert!(req.msf());
        assert_eq!(req.reserved1(), 0);
        assert_eq!(CdromReadTocEx::from_bytes(req.to_bytes()), req);
    }

    #[test]
    fn os2_packed_structs_and_vcddev_state() {
        let tochdr = CdromTochdr {
            first_track: 1,
            last_track: 3,
            lead_out: Os2Msf {
                frame: 25,
                second: 10,
                minute: 4,
                reserved: 0,
            },
        };
        assert_eq!(CdromTochdr::from_bytes(tochdr.to_bytes()), tochdr);

        let track = CdromTrack::new(tochdr.lead_out, 0x01, 0x04);
        assert_eq!(track.adr(), 0x01);
        assert_eq!(track.control(), 0x04);
        assert_eq!(CdromTrack::from_bytes(track.to_bytes()), track);

        let readlong = CdromReadlong {
            sign: *b"CD01",
            addr_mode: 0,
            sectors: 4,
            start: 150,
            reserved: 0,
            interleaved_size: 0,
        };
        let raw = readlong.to_le_bytes();
        assert_eq!(CdromReadlong::from_le_bytes(raw).expect("valid readlong"), readlong);

        let mut dev = VcdDev::new("/dev/cdrom");
        assert!(!dev.has_image_handle());
        assert!(!dev.has_device_handle());
        dev.vcdimage_handle = 3;
        dev.device_handle = VcdDeviceHandle::PosixFd(4);
        dev.toc.tracks = 2;
        dev.toc.sectors.push(VcddevSector { lba: 0, control: 4 });
        assert!(dev.has_image_handle());
        assert!(dev.has_device_handle());
        dev.toc.reset();
        assert_eq!(dev.toc.tracks, 0);
        assert!(dev.toc.sectors.is_empty());
    }
}
