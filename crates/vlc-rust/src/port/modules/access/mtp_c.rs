//! Pure-Rust port of `videolan/vlc` `modules/access/mtp.c`.
//!
//! Original C module:
//! - Source: `modules/access/mtp.c` (MTP input access plug-in, `mtp:` scheme)
//! - Copyright (C) 2001-2006 VLC authors and VideoLAN
//! - Copyright (C) 2006-2008 Rémi Denis-Courmont
//! - Authors: Fabio Ritrovato, Christophe Massiot, Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module parses `mtp:` locations (`<bus>:<dev>:<product_id>:<track_id>`),
//! discovers matching MTP raw devices via an abstract [`MtpBackend`], copies the
//! requested track into an in-memory buffer (mirroring `vlc_memfd()`), and
//! exposes seekable, pausable stream read and control operations.

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin()` in `modules/access/mtp.c`.
pub const MODULE_DESCRIPTION: &str = "MTP input";
pub const MODULE_SHORTNAME: &str = "MTP";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "mtp";

/// Default `file-caching` duration in milliseconds used for `STREAM_GET_PTS_DELAY`.
pub const DEFAULT_FILE_CACHING_MS: i64 = 300;

/// Parsed `mtp:` stream location (`<bus>:<dev>:<product_id>:<track_id>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MtpLocation {
    pub bus_location: u32,
    pub devnum: u8,
    pub product_id: u16,
    pub track_id: i32,
}

impl MtpLocation {
    /// Parses a VLC MTP location string (`"bus:dev:product_id:track_id"`).
    ///
    /// Mirrors `sscanf(psz_location, "%"SCNu32":%"SCNu8":%"SCNu16":%d", ...)`
    /// in `Open()`.
    pub fn parse(location: &str) -> VlcResult<Self> {
        let trimmed = location.trim();
        let mut parts = trimmed.split(':');
        let bus_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing MTP bus location".into()))?;
        let dev_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing MTP device number".into()))?;
        let prod_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing MTP product ID".into()))?;
        let track_str = parts
            .next()
            .ok_or_else(|| VlcError::InvalidArg("missing MTP track ID".into()))?;

        if parts.next().is_some() {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing components in MTP location: {location}"
            )));
        }

        let bus_location = bus_str
            .parse::<u32>()
            .map_err(|e| VlcError::InvalidArg(format!("invalid MTP bus location '{bus_str}': {e}")))?;
        let devnum = dev_str
            .parse::<u8>()
            .map_err(|e| VlcError::InvalidArg(format!("invalid MTP device number '{dev_str}': {e}")))?;
        let product_id = prod_str
            .parse::<u16>()
            .map_err(|e| VlcError::InvalidArg(format!("invalid MTP product ID '{prod_str}': {e}")))?;
        let track_id = track_str
            .parse::<i32>()
            .map_err(|e| VlcError::InvalidArg(format!("invalid MTP track ID '{track_str}': {e}")))?;

        Ok(Self {
            bus_location,
            devnum,
            product_id,
            track_id,
        })
    }

    /// Formats the location back into canonical `<bus>:<dev>:<product_id>:<track_id>` form.
    pub fn format_canonical(self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.bus_location, self.devnum, self.product_id, self.track_id
        )
    }
}

/// Device entry metadata mirroring `LIBMTP_device_entry_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MtpDeviceEntry {
    pub vendor: String,
    pub vendor_id: u16,
    pub product: String,
    pub product_id: u16,
    pub device_flags: u32,
}

/// Raw MTP device descriptor mirroring `LIBMTP_raw_device_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MtpRawDevice {
    pub device_entry: MtpDeviceEntry,
    pub bus_location: u32,
    pub devnum: u8,
}

impl MtpRawDevice {
    /// Returns `true` if this raw device matches the bus, device, and product ID
    /// from an [`MtpLocation`].
    pub fn matches(&self, loc: &MtpLocation) -> bool {
        self.bus_location == loc.bus_location
            && self.devnum == loc.devnum
            && self.device_entry.product_id == loc.product_id
    }
}

/// Active MTP device handle mirroring `LIBMTP_mtpdevice_t`.
pub trait MtpDeviceSession {
    /// Copies the track with `track_id` into `writer`, mirroring
    /// `LIBMTP_Get_File_To_File_Descriptor`.
    fn get_file_to_writer(&mut self, track_id: i32, writer: &mut dyn Write) -> VlcResult<()>;
}

/// Backend abstraction mirroring `libmtp` raw device enumeration and opening.
pub trait MtpBackend {
    /// Enumerates connected raw MTP devices (`LIBMTP_Detect_Raw_Devices`).
    fn detect_raw_devices(&self) -> VlcResult<Vec<MtpRawDevice>>;

    /// Opens a raw device session (`LIBMTP_Open_Raw_Device`).
    fn open_raw_device(&mut self, device: &MtpRawDevice) -> VlcResult<Box<dyn MtpDeviceSession>>;
}

/// Configuration options for opening an [`MtpAccess`] stream.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MtpOpenConfig {
    /// Equivalent to VLC's `"file-caching"` integer variable (in milliseconds).
    pub file_caching_ms: i64,
}

impl Default for MtpOpenConfig {
    fn default() -> Self {
        Self {
            file_caching_ms: DEFAULT_FILE_CACHING_MS,
        }
    }
}

/// Stream control queries handled by `Control()` in `modules/access/mtp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MtpControlQuery {
    StreamCanSeek,
    StreamCanFastSeek,
    StreamCanPause,
    StreamCanControlPace,
    StreamGetSize,
    StreamGetPtsDelay,
    StreamSetPauseState(bool),
}

/// Stream control query response.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MtpControlResult {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Open MTP access stream backed by an in-memory buffer (`vlc_memfd` equivalent).
#[derive(Debug, Clone)]
pub struct MtpAccess {
    location: MtpLocation,
    buffer: Cursor<Vec<u8>>,
    pts_delay: VlcTick,
    paused: bool,
    closed: bool,
}

impl MtpAccess {
    /// Opens an MTP track using the supplied [`MtpBackend`] and default configuration.
    ///
    /// Mirrors `Open(vlc_object_t *p_this)` in `modules/access/mtp.c`.
    pub fn open<B: MtpBackend + ?Sized>(location: &str, backend: &mut B) -> VlcResult<Self> {
        Self::open_with_config(location, backend, MtpOpenConfig::default())
    }

    /// Opens an MTP track using the supplied [`MtpBackend`] and [`MtpOpenConfig`].
    pub fn open_with_config<B: MtpBackend + ?Sized>(
        location: &str,
        backend: &mut B,
        config: MtpOpenConfig,
    ) -> VlcResult<Self> {
        let parsed = MtpLocation::parse(location)?;
        let raw_devices = backend.detect_raw_devices()?;

        let mut memfd_bytes: Option<Vec<u8>> = None;

        for raw in &raw_devices {
            if raw.matches(&parsed) {
                let mut device = match backend.open_raw_device(raw) {
                    Ok(dev) => dev,
                    Err(_) => break,
                };
                let mut buf = Vec::new();
                device.get_file_to_writer(parsed.track_id, &mut buf)?;
                // Device session is dropped here, mirroring LIBMTP_Release_Device().
                memfd_bytes = Some(buf);
                break;
            }
        }

        let Some(bytes) = memfd_bytes else {
            return Err(VlcError::NotFound(format!("cannot find {location}")));
        };

        let mut buffer = Cursor::new(bytes);
        buffer
            .seek(SeekFrom::Start(0))
            .map_err(|e| VlcError::Io(format!("lseek failed: {e}")))?;

        let caching_ms = config.file_caching_ms.max(0);

        Ok(Self {
            location: parsed,
            buffer,
            pts_delay: vlc_tick_from_ms(caching_ms),
            paused: false,
            closed: false,
        })
    }

    /// Returns the parsed [`MtpLocation`] for this stream.
    pub fn location(&self) -> MtpLocation {
        self.location
    }

    /// Returns the current byte offset within the in-memory track buffer.
    pub fn position(&self) -> u64 {
        self.buffer.position()
    }

    /// Returns `true` if [`Self::close`] has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Returns `true` if the stream is currently marked paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Reads bytes from the in-memory MTP track buffer.
    ///
    /// Mirrors `Read(stream_t *, void *, size_t)` in `modules/access/mtp.c`.
    /// Returns `Ok(0)` on EOF.
    pub fn read(&mut self, out: &mut [u8]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Io("MTP stream is closed".into()));
        }
        self.buffer
            .read(out)
            .map_err(|e| VlcError::Io(format!("File reading failed: {e}")))
    }

    /// Seeks to `pos` bytes from the start of the track.
    ///
    /// Mirrors `Seek(stream_t *, uint64_t)` in `modules/access/mtp.c`.
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Io("MTP stream is closed".into()));
        }
        self.buffer
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Generic(format!("seek failed: {e}")))?;
        Ok(())
    }

    /// Handles stream control queries.
    ///
    /// Mirrors `Control(stream_t *, int, va_list)` in `modules/access/mtp.c`.
    pub fn control(&mut self, query: MtpControlQuery) -> VlcResult<MtpControlResult> {
        if self.closed {
            return Err(VlcError::Io("MTP stream is closed".into()));
        }

        match query {
            MtpControlQuery::StreamCanSeek | MtpControlQuery::StreamCanFastSeek => {
                Ok(MtpControlResult::Bool(true))
            }
            MtpControlQuery::StreamCanPause | MtpControlQuery::StreamCanControlPace => {
                Ok(MtpControlResult::Bool(true))
            }
            MtpControlQuery::StreamGetSize => {
                let len = u64::try_from(self.buffer.get_ref().len())
                    .map_err(|_| VlcError::Generic("stream size overflow".into()))?;
                Ok(MtpControlResult::Size(len))
            }
            MtpControlQuery::StreamGetPtsDelay => Ok(MtpControlResult::PtsDelay(self.pts_delay)),
            MtpControlQuery::StreamSetPauseState(paused) => {
                self.paused = paused;
                Ok(MtpControlResult::Ack)
            }
        }
    }

    /// Closes the stream and releases the in-memory buffer.
    ///
    /// Mirrors `Close(vlc_object_t *)` in `modules/access/mtp.c`.
    pub fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            self.buffer.get_mut().clear();
            self.buffer.set_position(0);
        }
    }
}

/// Pure-Rust in-memory [`MtpBackend`] useful for virtual devices and deterministic tests.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMtpBackend {
    devices: Vec<(MtpRawDevice, HashMap<i32, Vec<u8>>)>,
}

impl InMemoryMtpBackend {
    /// Creates an empty in-memory MTP backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a virtual MTP device and its tracks (`track_id -> payload`).
    pub fn add_device(&mut self, device: MtpRawDevice, tracks: HashMap<i32, Vec<u8>>) {
        self.devices.push((device, tracks));
    }
}

struct InMemoryMtpSession {
    tracks: HashMap<i32, Vec<u8>>,
}

impl MtpDeviceSession for InMemoryMtpSession {
    fn get_file_to_writer(&mut self, track_id: i32, writer: &mut dyn Write) -> VlcResult<()> {
        let payload = self
            .tracks
            .get(&track_id)
            .ok_or_else(|| VlcError::NotFound(format!("MTP track {track_id} not found")))?;
        writer
            .write_all(payload)
            .map_err(|e| VlcError::Io(format!("failed to copy MTP track {track_id}: {e}")))
    }
}

impl MtpBackend for InMemoryMtpBackend {
    fn detect_raw_devices(&self) -> VlcResult<Vec<MtpRawDevice>> {
        Ok(self.devices.iter().map(|(dev, _)| dev.clone()).collect())
    }

    fn open_raw_device(&mut self, device: &MtpRawDevice) -> VlcResult<Box<dyn MtpDeviceSession>> {
        let (_, tracks) = self
            .devices
            .iter()
            .find(|(d, _)| {
                d.bus_location == device.bus_location
                    && d.devnum == device.devnum
                    && d.device_entry.product_id == device.device_entry.product_id
            })
            .ok_or_else(|| VlcError::NotFound("MTP raw device disappeared".into()))?;

        Ok(Box::new(InMemoryMtpSession {
            tracks: tracks.clone(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_backend() -> InMemoryMtpBackend {
        let mut backend = InMemoryMtpBackend::new();
        let dev = MtpRawDevice {
            device_entry: MtpDeviceEntry {
                vendor: "ExampleVendor".into(),
                vendor_id: 0x1234,
                product: "ExamplePlayer".into(),
                product_id: 0x5678,
                device_flags: 0,
            },
            bus_location: 2,
            devnum: 17,
        };
        let mut tracks = HashMap::new();
        tracks.insert(42, b"ID3-MTP-PAYLOAD-0123456789".to_vec());
        backend.add_device(dev, tracks);
        backend
    }

    #[test]
    fn parses_and_rejects_mtp_locations() {
        let loc = MtpLocation::parse("2:17:22136:42").expect("valid MTP location");
        assert_eq!(loc.bus_location, 2);
        assert_eq!(loc.devnum, 17);
        assert_eq!(loc.product_id, 0x5678);
        assert_eq!(loc.track_id, 42);
        assert_eq!(loc.format_canonical(), "2:17:22136:42");

        assert!(MtpLocation::parse("2:17:22136").is_err());
        assert!(MtpLocation::parse("2:256:22136:42").is_err());
        assert!(MtpLocation::parse("2:17:22136:42:99").is_err());
    }

    #[test]
    fn open_read_seek_and_close_roundtrip() {
        let mut backend = sample_backend();
        let mut access = MtpAccess::open("2:17:22136:42", &mut backend).expect("open succeeds");

        let mut head = [0u8; 7];
        let n = access.read(&mut head).expect("read succeeds");
        assert_eq!(n, 7);
        assert_eq!(&head, b"ID3-MTP");
        assert_eq!(access.position(), 7);

        access.seek(16).expect("seek succeeds");
        let mut tail = [0u8; 16];
        let n2 = access.read(&mut tail).expect("read tail succeeds");
        assert_eq!(n2, 10);
        assert_eq!(&tail[..n2], b"0123456789");

        // EOF returns 0.
        assert_eq!(access.read(&mut tail).expect("eof read"), 0);

        access.close();
        assert!(access.is_closed());
        assert!(access.read(&mut head).is_err());
        assert!(access.seek(0).is_err());
    }

    #[test]
    fn control_queries_match_vlc_mtp_contract() {
        let mut backend = sample_backend();
        let cfg = MtpOpenConfig {
            file_caching_ms: 450,
        };
        let mut access =
            MtpAccess::open_with_config("2:17:22136:42", &mut backend, cfg).expect("open succeeds");

        assert_eq!(
            access.control(MtpControlQuery::StreamCanSeek).unwrap(),
            MtpControlResult::Bool(true)
        );
        assert_eq!(
            access.control(MtpControlQuery::StreamCanFastSeek).unwrap(),
            MtpControlResult::Bool(true)
        );
        assert_eq!(
            access.control(MtpControlQuery::StreamCanPause).unwrap(),
            MtpControlResult::Bool(true)
        );
        assert_eq!(
            access
                .control(MtpControlQuery::StreamCanControlPace)
                .unwrap(),
            MtpControlResult::Bool(true)
        );
        assert_eq!(
            access.control(MtpControlQuery::StreamGetSize).unwrap(),
            MtpControlResult::Size(26)
        );
        assert_eq!(
            access.control(MtpControlQuery::StreamGetPtsDelay).unwrap(),
            MtpControlResult::PtsDelay(vlc_tick_from_ms(450))
        );
        assert_eq!(
            access
                .control(MtpControlQuery::StreamSetPauseState(true))
                .unwrap(),
            MtpControlResult::Ack
        );
        assert!(access.is_paused());
    }

    #[test]
    fn missing_device_or_track_returns_error() {
        let mut backend = sample_backend();
        let missing_dev = MtpAccess::open("9:1:22136:42", &mut backend);
        assert!(matches!(missing_dev, Err(VlcError::NotFound(_))));

        let missing_track = MtpAccess::open("2:17:22136:999", &mut backend);
        assert!(matches!(missing_track, Err(VlcError::NotFound(_))));
    }
}
