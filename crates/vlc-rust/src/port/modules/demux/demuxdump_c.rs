//! Pure-Rust port of `videolan/vlc` `modules/demux/demuxdump.c` (File dumper pseudo-demuxer).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/demuxdump.c` (~149 LOC)
//! - Copyright (C) 2001-2004 VLC authors and VideoLAN
//! - Original author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed with `videolan/vlc`.

use std::fs::{File, OpenOptions};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use crate::prelude::*;

/// Module UI / option strings matching `demuxdump.c`.
pub const ACCESS_TEXT: &str = "Dump module";
pub const FILE_TEXT: &str = "Dump filename";
pub const FILE_LONGTEXT: &str = "Name of the file to which the raw stream will be dumped.";
pub const APPEND_TEXT: &str = "Append to existing file";
pub const APPEND_LONGTEXT: &str = "If the file already exists, it will not be overwritten.";

/// Module descriptor constants matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "Dump";
pub const MODULE_DESCRIPTION: &str = "File dumper";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_PRIORITY: i32 = 0;
pub const MODULE_SHORTCUT: &str = "dump";
pub const DEFAULT_ACCESS_MODULE: &str = "file";

/// Read chunk size (`#define DUMP_BLOCKSIZE 16384`).
pub const DUMP_BLOCKSIZE: usize = 16_384;

/// Static descriptor mirroring `vlc_module_begin()` metadata in `demuxdump.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemuxDumpModuleInfo {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: &'static str,
    pub default_access: &'static str,
    pub default_append: bool,
}

impl DemuxDumpModuleInfo {
    pub const fn descriptor() -> Self {
        Self {
            shortname: MODULE_SHORTNAME,
            description: MODULE_DESCRIPTION,
            capability: MODULE_CAPABILITY,
            priority: MODULE_PRIORITY,
            shortcut: MODULE_SHORTCUT,
            default_access: DEFAULT_ACCESS_MODULE,
            default_append: false,
        }
    }
}

/// Configuration variables read during `Open(vlc_object_t *)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemuxDumpConfig {
    /// Mirrors `p_demux->obj.force` ("Accept only if forced").
    pub force: bool,
    /// Mirrors `var_InheritString(p_demux, "demuxdump-access")`.
    pub access: Option<String>,
    /// Mirrors `var_InheritString(p_demux, "demuxdump-file")`.
    pub file_path: Option<String>,
    /// Mirrors `var_InheritBool(p_demux, "demuxdump-append")`.
    pub append: bool,
}

impl Default for DemuxDumpConfig {
    fn default() -> Self {
        Self {
            force: false,
            access: Some(DEFAULT_ACCESS_MODULE.to_string()),
            file_path: None,
            append: false,
        }
    }
}

impl DemuxDumpConfig {
    /// Creates a forced dump configuration for `file_path` using the default `"file"` access.
    pub fn new(file_path: impl Into<String>) -> Self {
        Self {
            force: true,
            access: Some(DEFAULT_ACCESS_MODULE.to_string()),
            file_path: Some(file_path.into()),
            append: false,
        }
    }

    pub fn with_force(mut self, force: bool) -> Self {
        self.force = force;
        self
    }

    pub fn with_access(mut self, access: Option<String>) -> Self {
        self.access = access;
        self
    }

    pub fn with_append(mut self, append: bool) -> Self {
        self.append = append;
        self
    }
}

/// Resolved `sout-file-*` variables propagated by `Open` to the stream output access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoutFileOptions {
    /// `--sout-file-append` (mirrors `demuxdump-append`, defaults to `false`).
    pub append: bool,
    /// `--sout-file-format` (always `false` in `demuxdump.c`).
    pub format: bool,
}

/// Return status of a single `Demux()` step (`VLC_DEMUXER_EOF = 0`, `VLC_DEMUXER_SUCCESS = 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxStatus {
    /// `0`: End of stream (`rd == 0`).
    Eof,
    /// `1`: One block successfully read and written.
    Success,
}

impl DemuxStatus {
    pub const fn as_vlc_code(self) -> i32 {
        match self {
            Self::Eof => 0,
            Self::Success => 1,
        }
    }
}

/// Input stream abstraction mirroring the subset of `stream_t` used by `Demux` and `Control`.
pub trait DumpInputStream {
    /// Reads up to `buf.len()` bytes (`vlc_stream_Read`). Returns `0` on EOF.
    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Total byte length if known (`vlc_stream_GetSize`).
    fn size(&self) -> Option<u64>;

    /// Seeks to byte offset `pos` (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Whether the underlying stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool {
        false
    }

    /// Whether the underlying stream supports fast seeking (`STREAM_CAN_FASTSEEK`).
    fn can_fast_seek(&self) -> bool {
        false
    }

    /// Whether the underlying stream supports pausing (`STREAM_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        false
    }

    /// Whether pace control is supported (`STREAM_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        false
    }

    /// Stream PTS delay (`STREAM_GET_PTS_DELAY`), defaults to 300ms (`DEFAULT_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick {
        vlc_tick_from_ms(300)
    }
}

/// In-memory seekable `DumpInputStream` backed by `std::io::Cursor<T>`.
#[derive(Debug, Clone)]
pub struct MemoryInputStream<T> {
    cursor: Cursor<T>,
    len: u64,
    seekable: bool,
    pausable: bool,
    pts_delay: VlcTick,
}

impl<T: AsRef<[u8]>> MemoryInputStream<T> {
    pub fn new(data: T) -> Self {
        let len = data.as_ref().len() as u64;
        Self {
            cursor: Cursor::new(data),
            len,
            seekable: true,
            pausable: true,
            pts_delay: vlc_tick_from_ms(300),
        }
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    pub fn into_inner(self) -> T {
        self.cursor.into_inner()
    }
}

impl<T: AsRef<[u8]>> DumpInputStream for MemoryInputStream<T> {
    fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.cursor
            .read(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn tell(&self) -> u64 {
        self.cursor.position()
    }

    fn size(&self) -> Option<u64> {
        Some(self.len)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        self.cursor
            .seek(SeekFrom::Start(pos))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fast_seek(&self) -> bool {
        self.seekable
    }

    fn can_pause(&self) -> bool {
        self.pausable
    }

    fn can_control_pace(&self) -> bool {
        self.pausable
    }

    fn pts_delay(&self) -> VlcTick {
        self.pts_delay
    }
}

/// Output sink abstraction mirroring `sout_access_out_t`.
pub trait SoutAccessOut {
    /// Writes `frame.data` (`sout_AccessOutWrite`), returning bytes written.
    fn write_frame(&mut self, frame: &VlcFrame) -> VlcResult<usize>;

    /// Flushes buffered output before `sout_AccessOutDelete`.
    fn flush(&mut self) -> VlcResult<()>;
}

/// Standard filesystem `sout_access_out_t` implementation (`"file"` access).
#[derive(Debug)]
pub struct FileAccessOut {
    file: File,
    path: String,
    options: SoutFileOptions,
}

impl FileAccessOut {
    /// Opens or creates the dump target file honoring `SoutFileOptions::append`.
    pub fn open(path: impl Into<String>, options: SoutFileOptions) -> VlcResult<Self> {
        let path = path.into();
        let mut open_opts = OpenOptions::new();
        open_opts.write(true).create(true);
        if options.append {
            open_opts.append(true);
        } else {
            open_opts.truncate(true);
        }
        let file = open_opts
            .open(&path)
            .map_err(|e| VlcError::Io(format!("{path}: {e}")))?;
        Ok(Self {
            file,
            path,
            options,
        })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub const fn options(&self) -> SoutFileOptions {
        self.options
    }
}

impl SoutAccessOut for FileAccessOut {
    fn write_frame(&mut self, frame: &VlcFrame) -> VlcResult<usize> {
        self.file
            .write_all(&frame.data)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(frame.data.len())
    }

    fn flush(&mut self) -> VlcResult<()> {
        self.file.flush().map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// In-memory `SoutAccessOut` sink for deterministic buffering or tests.
#[derive(Debug, Clone, Default)]
pub struct MemoryAccessOut {
    pub path: String,
    pub options: SoutFileOptions,
    pub data: Vec<u8>,
    pub max_bytes: Option<usize>,
    pub flushed: bool,
}

impl Default for SoutFileOptions {
    fn default() -> Self {
        Self {
            append: false,
            format: false,
        }
    }
}

impl MemoryAccessOut {
    pub fn new(path: impl Into<String>, options: SoutFileOptions) -> Self {
        Self {
            path: path.into(),
            options,
            data: Vec::new(),
            max_bytes: None,
            flushed: false,
        }
    }

    /// Limits total accepted bytes (simulating a short write / disk full condition).
    pub fn with_max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = Some(max_bytes);
        self
    }
}

impl SoutAccessOut for MemoryAccessOut {
    fn write_frame(&mut self, frame: &VlcFrame) -> VlcResult<usize> {
        let allowed = match self.max_bytes {
            Some(cap) => cap.saturating_sub(self.data.len()).min(frame.data.len()),
            None => frame.data.len(),
        };
        self.data.extend_from_slice(&frame.data[..allowed]);
        Ok(allowed)
    }

    fn flush(&mut self) -> VlcResult<()> {
        self.flushed = true;
        Ok(())
    }
}

/// Subset of `demux_query_e` handled by `demux_vaControlHelper`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPosition,
    SetPosition { position: f64, precise: bool },
    GetLength,
    GetTime,
    SetTime { time: VlcTick, precise: bool },
    GetPtsDelay,
    GetNormalTime,
    SetPauseState(bool),
}

/// Typed return values for `DemuxControlQuery`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Ack,
}

/// Pure-Rust equivalent of `demux_vaControlHelper(s, 0, -1, 0, 1, i_query, args)`.
pub fn demux_va_control_helper<S: DumpInputStream>(
    stream: &mut S,
    start: u64,
    end: i64,
    align: u64,
    bitrate: i64,
    query: DemuxControlQuery,
) -> VlcResult<DemuxControlResult> {
    let resolved_end = if end < 0 {
        stream.size()
    } else {
        Some(end as u64)
    };
    let align = align.max(1);

    match query {
        DemuxControlQuery::CanSeek => Ok(DemuxControlResult::Bool(stream.can_seek())),
        DemuxControlQuery::CanPause => Ok(DemuxControlResult::Bool(stream.can_pause())),
        DemuxControlQuery::CanControlPace => Ok(DemuxControlResult::Bool(stream.can_control_pace())),
        DemuxControlQuery::GetPtsDelay => Ok(DemuxControlResult::Tick(stream.pts_delay())),
        DemuxControlQuery::GetNormalTime => Ok(DemuxControlResult::Tick(VLC_TICK_0)),
        DemuxControlQuery::SetPauseState(_paused) => {
            if stream.can_pause() {
                Ok(DemuxControlResult::Ack)
            } else {
                Err(VlcError::Unsupported("pause not supported".into()))
            }
        }
        DemuxControlQuery::GetPosition => {
            let pos = match resolved_end {
                Some(e) if e > start => {
                    let tell = stream.tell().saturating_sub(start);
                    (tell as f64 / (e - start) as f64).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };
            Ok(DemuxControlResult::Position(pos))
        }
        DemuxControlQuery::SetPosition { position, .. } => {
            if !stream.can_seek() {
                return Err(VlcError::Unsupported("stream cannot seek".into()));
            }
            let end_pos = resolved_end
                .filter(|&e| e >= start)
                .ok_or_else(|| VlcError::Generic("unknown stream size for seek".into()))?;
            let clamped = position.clamp(0.0, 1.0);
            let span = (end_pos - start) as f64;
            let raw_offset = (clamped * span) as u64;
            let aligned_offset = (raw_offset / align) * align;
            stream.seek(start.saturating_add(aligned_offset))?;
            Ok(DemuxControlResult::Ack)
        }
        DemuxControlQuery::GetLength => {
            if bitrate > 0 {
                if let Some(e) = resolved_end.filter(|&e| e >= start) {
                    let span = (e - start) as i128;
                    let ticks = (span * CLOCK_FREQ as i128) / (bitrate as i128);
                    return Ok(DemuxControlResult::Tick(ticks as VlcTick));
                }
            }
            Ok(DemuxControlResult::Tick(0))
        }
        DemuxControlQuery::GetTime => {
            if bitrate > 0 {
                let tell = stream.tell().saturating_sub(start) as i128;
                let ticks = (tell * CLOCK_FREQ as i128) / (bitrate as i128);
                Ok(DemuxControlResult::Tick(ticks as VlcTick))
            } else {
                Ok(DemuxControlResult::Tick(0))
            }
        }
        DemuxControlQuery::SetTime { time, .. } => {
            if !stream.can_seek() || bitrate <= 0 {
                return Err(VlcError::Unsupported("cannot seek by time".into()));
            }
            let time = time.max(0) as i128;
            let byte_offset = ((time * bitrate as i128) / CLOCK_FREQ as i128) as u64;
            let aligned_offset = (byte_offset / align) * align;
            let target = start.saturating_add(aligned_offset);
            if let Some(e) = resolved_end {
                if target > e {
                    return Err(VlcError::InvalidArg("seek time past end of stream".into()));
                }
            }
            stream.seek(target)?;
            Ok(DemuxControlResult::Ack)
        }
    }
}

/// Raw stream dumper pseudo-demuxer (`demux_t` + `sout_access_out_t` state).
pub struct DemuxDump<S, O> {
    stream: S,
    output: O,
    config: DemuxDumpConfig,
    sout_options: SoutFileOptions,
    bytes_dumped: u64,
}

impl<S: DumpInputStream, O: SoutAccessOut> DemuxDump<S, O> {
    /// Initializes the raw dump pseudo-demuxer (`Open(vlc_object_t *)`).
    ///
    /// Mirrors every validation step in `demuxdump.c`:
    /// 1. Rejects unless `config.force` is `true` (`VLC_EGENERIC`).
    /// 2. Requires non-empty `demuxdump-access` (`VLC_EGENERIC`).
    /// 3. Derives `sout-file-append` from `demuxdump-append` and sets `sout-file-format = false`.
    /// 4. Requires non-empty `demuxdump-file` (`VLC_EGENERIC`).
    /// 5. Creates `sout_access_out_t` via `open_output(access, path, options)`.
    pub fn open<F>(stream: S, config: &DemuxDumpConfig, open_output: F) -> VlcResult<Self>
    where
        F: FnOnce(&str, &str, SoutFileOptions) -> VlcResult<O>,
    {
        if !config.force {
            return Err(VlcError::Generic("demuxdump requires forced demuxer".into()));
        }

        let access = config
            .access
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::Generic("missing demuxdump-access".into()))?;

        let sout_options = SoutFileOptions {
            append: config.append,
            format: false,
        };

        let path = config
            .file_path
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::Generic("no dump file name given".into()))?;

        let output = open_output(access, path, sout_options)
            .map_err(|e| VlcError::Generic(format!("cannot create output: {e}")))?;

        Ok(Self {
            stream,
            output,
            config: config.clone(),
            sout_options,
            bytes_dumped: 0,
        })
    }

    /// Copies up to `DUMP_BLOCKSIZE` bytes from input stream to dump output (`Demux(demux_t *)`).
    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        let mut buf = vec![0u8; DUMP_BLOCKSIZE];
        let rd = self.stream.read_bytes(&mut buf)?;
        if rd == 0 {
            return Ok(DemuxStatus::Eof);
        }
        buf.truncate(rd);
        let block = VlcFrame::new(buf);

        let wr = self.output.write_frame(&block)?;
        if wr != rd {
            return Err(VlcError::Io("cannot write data".into()));
        }
        self.bytes_dumped = self.bytes_dumped.saturating_add(wr as u64);
        Ok(DemuxStatus::Success)
    }

    /// Runs `demux()` repeatedly until `DemuxStatus::Eof`, returning total bytes dumped.
    pub fn demux_all(&mut self) -> VlcResult<u64> {
        let start = self.bytes_dumped;
        while self.demux()? == DemuxStatus::Success {}
        Ok(self.bytes_dumped - start)
    }

    /// Delegates control queries (`Control(demux_t *, int, va_list)`).
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlResult> {
        demux_va_control_helper(&mut self.stream, 0, -1, 0, 1, query)
    }

    /// Flushes and destroys the pseudo-demuxer (`Close(vlc_object_t *)`).
    pub fn close(mut self) -> VlcResult<()> {
        self.output.flush()
    }

    /// Flushes and returns `(stream, output)` after closing.
    pub fn into_parts(mut self) -> VlcResult<(S, O)> {
        self.output.flush()?;
        Ok((self.stream, self.output))
    }

    pub const fn bytes_dumped(&self) -> u64 {
        self.bytes_dumped
    }

    pub const fn config(&self) -> &DemuxDumpConfig {
        &self.config
    }

    pub const fn sout_options(&self) -> SoutFileOptions {
        self.sout_options
    }

    pub const fn stream(&self) -> &S {
        &self.stream
    }

    pub const fn output(&self) -> &O {
        &self.output
    }
}

impl<S: DumpInputStream> DemuxDump<S, FileAccessOut> {
    /// Opens a filesystem-backed dump session using `"file"` access.
    pub fn open_file(stream: S, config: &DemuxDumpConfig) -> VlcResult<Self> {
        Self::open(stream, config, |access, path, opts| {
            if access != DEFAULT_ACCESS_MODULE {
                return Err(VlcError::Unsupported(format!(
                    "unsupported dump access module: {access}"
                )));
            }
            FileAccessOut::open(path, opts)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validation_matches_upstream_guards() {
        let stream = MemoryInputStream::new(b"hello".to_vec());

        // Rejects when force == false.
        let unforced = DemuxDumpConfig::new("out.bin").with_force(false);
        let err = DemuxDump::open(stream.clone(), &unforced, |_, p, o| {
            Ok(MemoryAccessOut::new(p, o))
        })
        .err()
        .expect("unforced open must fail");
        assert!(matches!(err, VlcError::Generic(_)));

        // Rejects when demuxdump-access is missing.
        let no_access = DemuxDumpConfig::new("out.bin").with_access(None);
        let err = DemuxDump::open(stream.clone(), &no_access, |_, p, o| {
            Ok(MemoryAccessOut::new(p, o))
        })
        .err()
        .expect("missing access must fail");
        assert!(matches!(err, VlcError::Generic(_)));

        // Rejects when demuxdump-file is missing.
        let no_file = DemuxDumpConfig {
            force: true,
            access: Some("file".to_string()),
            file_path: None,
            append: true,
        };
        let err = DemuxDump::open(stream, &no_file, |_, p, o| {
            Ok(MemoryAccessOut::new(p, o))
        })
        .err()
        .expect("missing file path must fail");
        assert!(matches!(err, VlcError::Generic(msg) if msg.contains("no dump file name")));
    }

    #[test]
    fn demux_copies_multi_block_stream_and_flushes_on_close() {
        // Larger than DUMP_BLOCKSIZE (16384) to exercise multiple Demux() iterations.
        let payload: Vec<u8> = (0..(DUMP_BLOCKSIZE * 2 + 123))
            .map(|i| (i % 251) as u8)
            .collect();
        let stream = MemoryInputStream::new(payload.clone());
        let cfg = DemuxDumpConfig::new("capture.ts").with_append(true);

        let mut dumper = DemuxDump::open(stream, &cfg, |access, path, opts| {
            assert_eq!(access, "file");
            assert_eq!(path, "capture.ts");
            assert!(opts.append);
            assert!(!opts.format);
            Ok(MemoryAccessOut::new(path, opts))
        })
        .expect("open should succeed");

        assert_eq!(dumper.demux().unwrap(), DemuxStatus::Success);
        assert_eq!(dumper.bytes_dumped(), DUMP_BLOCKSIZE as u64);

        let remaining = dumper.demux_all().unwrap();
        assert_eq!(remaining, (DUMP_BLOCKSIZE + 123) as u64);
        assert_eq!(dumper.demux().unwrap(), DemuxStatus::Eof);

        let (_, out) = dumper.into_parts().unwrap();
        assert!(out.flushed);
        assert_eq!(out.data, payload);
    }

    #[test]
    fn demux_reports_io_error_on_short_write() {
        let payload = vec![0xAAu8; 64];
        let stream = MemoryInputStream::new(payload);
        let cfg = DemuxDumpConfig::new("full_disk.bin");

        let mut dumper = DemuxDump::open(stream, &cfg, |_, path, opts| {
            Ok(MemoryAccessOut::new(path, opts).with_max_bytes(16))
        })
        .unwrap();

        let err = dumper.demux().unwrap_err();
        assert!(matches!(err, VlcError::Io(msg) if msg.contains("cannot write data")));
    }

    #[test]
    fn control_helper_supports_position_seek_and_queries() {
        let payload = vec![0x5Au8; 1000];
        let stream = MemoryInputStream::new(payload);
        let cfg = DemuxDumpConfig::new("seekable.bin");

        let mut dumper =
            DemuxDump::open(stream, &cfg, |_, p, o| Ok(MemoryAccessOut::new(p, o))).unwrap();

        assert_eq!(
            dumper.control(DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlResult::Bool(true)
        );
        assert_eq!(
            dumper.control(DemuxControlQuery::GetLength).unwrap(),
            DemuxControlResult::Tick(vlc_tick_from_sec(1000))
        );

        dumper
            .control(DemuxControlQuery::SetPosition {
                position: 0.25,
                precise: true,
            })
            .unwrap();
        assert_eq!(dumper.stream().tell(), 250);
        assert_eq!(
            dumper.control(DemuxControlQuery::GetPosition).unwrap(),
            DemuxControlResult::Position(0.25)
        );
        assert_eq!(
            dumper.control(DemuxControlQuery::GetTime).unwrap(),
            DemuxControlResult::Tick(vlc_tick_from_sec(250))
        );

        let info = DemuxDumpModuleInfo::descriptor();
        assert_eq!(info.shortname, "Dump");
        assert_eq!(info.shortcut, "dump");
        assert_eq!(info.capability, "demux");
    }
}
