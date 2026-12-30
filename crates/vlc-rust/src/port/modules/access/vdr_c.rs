//! Pure-Rust port of `videolan/vlc` `modules/access/vdr.c`.
//!
//! Copyright (C) 2010 Tobias Güntner (upstream VLC `modules/access/vdr.c`)
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! VDR splits recordings into multiple part files and stores each recording in
//! a separate directory. When VLC opens a VDR recording directory, this module
//! concatenates the part files (`00001.ts`, `00002.ts`, ... for TS format or
//! `001.vdr`, `002.vdr`, ... for PES format) into a single continuous stream,
//! and imports metadata (`info` / `info.vdr`) and cut-mark chapters
//! (`marks` / `marks.vdr` + `index` / `index.vdr`).

use crate::prelude::*;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Short module name (`VDR`).
pub const VDR_SHORTNAME: &str = "VDR";
/// Module help text.
pub const VDR_HELP_TEXT: &str = "Support for VDR recordings (http://www.tvdr.de/).";
/// Chapter offset option label.
pub const VDR_CHAPTER_OFFSET_TEXT: &str = "Chapter offset in ms";
/// Chapter offset option description.
pub const VDR_CHAPTER_OFFSET_LONGTEXT: &str =
    "Move all chapters. This value should be set in milliseconds.";
/// Frame rate option label.
pub const VDR_FPS_TEXT: &str = "Frame rate";
/// Frame rate option description.
pub const VDR_FPS_LONGTEXT: &str = "Default frame rate for chapter import.";
/// Module capability string.
pub const VDR_CAPABILITY: &str = "access";
/// Module capability priority.
pub const VDR_PRIORITY: i32 = 60;
/// Module shortcuts.
pub const VDR_SHORTCUTS: &[&str] = &["vdr", "directory", "dir", "file"];

/// Minimum chapter size in seconds (`MIN_CHAPTER_SIZE`).
pub const MIN_CHAPTER_SIZE: i64 = 5;
/// Default frame rate for `vdr-fps`.
pub const DEFAULT_FPS: f32 = 25.0;
/// Minimum allowed frame rate for `vdr-fps`.
pub const MIN_FPS: f32 = 1.0;
/// Maximum allowed frame rate for `vdr-fps`.
pub const MAX_FPS: f32 = 1000.0;
/// Default chapter offset in milliseconds (`vdr-chapter-offset`).
pub const DEFAULT_CHAPTER_OFFSET_MS: i64 = 0;
/// Default file caching delay in milliseconds (`file-caching`).
pub const DEFAULT_FILE_CACHING_MS: i64 = 300;
/// Size in bytes of one VDR index entry (`index` / `index.vdr`).
pub const VDR_INDEX_RECORD_SIZE: usize = 8;

/// Recording container format detected in the VDR directory.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdrFormat {
    /// Transport Stream layout (`00001.ts`, `index`, `info`, `marks`).
    Ts,
    /// Program Elementary Stream layout (`001.vdr`, `index.vdr`, `info.vdr`, `marks.vdr`).
    Pes,
}

impl VdrFormat {
    /// MIME content type returned for `STREAM_GET_CONTENT_TYPE`.
    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Ts => "video/MP2T",
            Self::Pes => "video/MP2P",
        }
    }

    /// Returns whether this format is TS (`true`) or PES (`false`).
    pub const fn is_ts(self) -> bool {
        matches!(self, Self::Ts)
    }

    /// Builds the 0-indexed part file name (`00001.ts` or `001.vdr`).
    pub fn part_filename(self, file_index: usize) -> String {
        let num = file_index.saturating_add(1);
        match self {
            Self::Ts => format!("{num:05}.ts"),
            Self::Pes => format!("{num:03}.vdr"),
        }
    }

    /// Builds the relative sidecar file name (`stem` for TS, `stem.vdr` for PES).
    pub fn relative_filename(self, stem: &str) -> String {
        match self {
            Self::Ts => stem.to_string(),
            Self::Pes => format!("{stem}.vdr"),
        }
    }
}

/// Chapter / cut-mark seekpoint (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VdrSeekpoint {
    pub time_offset: VlcTick,
    pub name: String,
}

/// Title entry holding imported cut marks (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VdrTitle {
    pub name: String,
    pub length: VlcTick,
    pub seekpoints: Vec<VdrSeekpoint>,
}

/// Decoded 8-byte record from VDR's `index` / `index.vdr`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VdrIndexRecord {
    pub offset: u64,
    pub file_num: u16,
}

/// Configuration options mirrored from VLC module variables.
#[derive(Debug, Clone, PartialEq)]
pub struct VdrOpenOptions {
    /// Access scheme/name used to invoke the module (strict check skipped if `"vdr"`).
    pub access_name: String,
    /// `vdr-fps` setting (clamped to `[1.0, 1000.0]`).
    pub fps: f32,
    /// `vdr-chapter-offset` setting in milliseconds.
    pub chapter_offset_ms: i64,
    /// `file-caching` setting in milliseconds.
    pub file_caching_ms: i64,
}

impl Default for VdrOpenOptions {
    fn default() -> Self {
        Self {
            access_name: "vdr".to_string(),
            fps: DEFAULT_FPS,
            chapter_offset_ms: DEFAULT_CHAPTER_OFFSET_MS,
            file_caching_ms: DEFAULT_FILE_CACHING_MS,
        }
    }
}

/// Single-step result matching VLC's `Read()` callback contract.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VdrReadStatus {
    /// Bytes were read into the caller's buffer.
    Data(usize),
    /// Current part ended and the stream advanced to the next part (`-1` in C).
    SwitchedFile,
    /// Interrupted system call (`EINTR`, `-1` in C).
    Retry,
    /// End of stream / no active file (`0` in C).
    Eof,
}

/// Stream control requests matching `Control(stream_t *, int, va_list)`.
pub enum VdrControlQuery<'a> {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetContentType,
    SetTitle(usize),
    SetSeekpoint(usize),
    GetMeta(&'a mut VlcMeta),
}

/// Stream control responses.
#[derive(Debug, Clone, PartialEq)]
pub enum VdrControlReply {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
    TitleInfo(VdrTitle),
    Index(usize),
    ContentType(&'static str),
}

/// Stateful VDR multi-file directory access instance (`access_sys_t`).
#[derive(Debug)]
pub struct VdrAccess {
    base_dir: PathBuf,
    file_sizes: Vec<u64>,
    offset: u64,
    size: u64,
    current_file_index: usize,
    current_file: Option<File>,
    meta: Option<VlcMeta>,
    marks: Option<VdrTitle>,
    offsets: Vec<u64>,
    cur_seekpoint: usize,
    fps: f32,
    format: VdrFormat,
    chapter_offset_ms: i64,
    file_caching_ms: i64,
}

impl VdrAccess {
    /// Opens a VDR recording directory, scans part files, and imports metadata and cut marks.
    pub fn open(path: impl AsRef<Path>, opts: VdrOpenOptions) -> VlcResult<Self> {
        let path_ref = path.as_ref();
        let path_str = path_ref
            .to_str()
            .ok_or_else(|| VlcError::InvalidArg("non-UTF8 VDR directory path".into()))?;

        // Strict directory-name test is skipped when explicitly requested as "vdr".
        let strict = opts.access_name != "vdr";
        if strict && !is_vdr_dir_name(path_str) {
            return Err(VlcError::Generic(
                "directory name does not match VDR recording pattern".into(),
            ));
        }

        let meta_fs = fs::metadata(path_ref).map_err(|e| VlcError::Io(e.to_string()))?;
        if !meta_fs.is_dir() {
            return Err(VlcError::Generic("VDR target is not a directory".into()));
        }

        let clamped_fps = if opts.fps.is_finite() {
            opts.fps.clamp(MIN_FPS, MAX_FPS)
        } else {
            DEFAULT_FPS
        };

        let mut access = Self {
            base_dir: path_ref.to_path_buf(),
            file_sizes: Vec::new(),
            offset: 0,
            size: 0,
            current_file_index: 0,
            current_file: None,
            meta: None,
            marks: None,
            offsets: Vec::new(),
            cur_seekpoint: 0,
            fps: clamped_fps,
            format: VdrFormat::Ts,
            chapter_offset_ms: opts.chapter_offset_ms,
            file_caching_ms: opts.file_caching_ms,
        };

        if !access.scan_directory() || !access.switch_file(0) {
            access.close();
            return Err(VlcError::Generic(
                "failed to open VDR recording files".into(),
            ));
        }

        Ok(access)
    }

    /// Closes the active part handle (`Close`).
    pub fn close(&mut self) {
        self.current_file = None;
        self.file_sizes.clear();
        self.meta = None;
        self.offsets.clear();
        self.marks = None;
    }

    /// Returns the detected VDR recording format (`Ts` or `Pes`).
    pub const fn format(&self) -> VdrFormat {
        self.format
    }

    /// Returns the sizes of all discovered part files.
    pub fn file_sizes(&self) -> &[u64] {
        &self.file_sizes
    }

    /// Returns the number of discovered part files (`FILE_COUNT`).
    pub fn file_count(&self) -> usize {
        self.file_sizes.len()
    }

    /// Returns the current global byte offset across the concatenated recording.
    pub const fn offset(&self) -> u64 {
        self.offset
    }

    /// Returns the total byte size across all discovered part files.
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// Returns the 0-based index of the currently open part file.
    pub const fn current_file_index(&self) -> usize {
        self.current_file_index
    }

    /// Returns the active chapter/seekpoint index.
    pub const fn cur_seekpoint(&self) -> usize {
        self.cur_seekpoint
    }

    /// Returns the frame rate used for chapter and duration calculations.
    pub const fn fps(&self) -> f32 {
        self.fps
    }

    /// Returns imported recording metadata if `info`/`info.vdr` was present.
    pub const fn meta(&self) -> Option<&VlcMeta> {
        self.meta.as_ref()
    }

    /// Returns imported cut-mark chapter info if `marks`/`marks.vdr` had valid chapters.
    pub const fn marks(&self) -> Option<&VdrTitle> {
        self.marks.as_ref()
    }

    /// Returns global byte offsets corresponding to each chapter in `marks()`.
    pub fn offsets(&self) -> &[u64] {
        &self.offsets
    }

    /// Performs a single VLC `Read()` step (may return `SwitchedFile` at part boundaries).
    pub fn read_step(&mut self, buf: &mut [u8]) -> VlcResult<VdrReadStatus> {
        let Some(file) = self.current_file.as_mut() else {
            return Ok(VdrReadStatus::Eof);
        };

        match file.read(buf) {
            Ok(n) if n > 0 => {
                self.offset = self.offset.saturating_add(n as u64);
                self.update_file_size();
                self.find_seekpoint();
                Ok(VdrReadStatus::Data(n))
            }
            Ok(_) => {
                // Check for newly written part files if the recording is still active.
                if self.current_file_index + 1 >= self.file_sizes.len() {
                    let _ = self.import_next_file();
                }
                let next = self.current_file_index + 1;
                if self.switch_file(next) {
                    Ok(VdrReadStatus::SwitchedFile)
                } else {
                    Ok(VdrReadStatus::Eof)
                }
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => Ok(VdrReadStatus::Retry),
            Err(err) => {
                self.current_file = None;
                Err(VlcError::Io(err.to_string()))
            }
        }
    }

    /// Reads bytes seamlessly across VDR part boundaries until data is available or EOF.
    pub fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            match self.read_step(buf)? {
                VdrReadStatus::Data(n) => return Ok(n),
                VdrReadStatus::SwitchedFile | VdrReadStatus::Retry => continue,
                VdrReadStatus::Eof => return Ok(0),
            }
        }
    }

    /// Seeks to a global byte position across the concatenated part files (`Seek`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let clamped_pos = pos.min(self.size);
        self.offset = clamped_pos;
        self.find_seekpoint();

        if self.file_sizes.is_empty() {
            return Err(VlcError::Generic("no VDR part files available".into()));
        }

        let mut remaining = clamped_pos;
        let mut i_file = 0usize;
        while i_file + 1 < self.file_sizes.len() && remaining >= self.file_sizes[i_file] {
            remaining -= self.file_sizes[i_file];
            i_file += 1;
        }

        if !self.switch_file(i_file) {
            return Err(VlcError::Generic(format!(
                "failed to switch to VDR part {i_file}"
            )));
        }

        let file = self
            .current_file
            .as_mut()
            .ok_or_else(|| VlcError::Generic("active VDR part closed unexpectedly".into()))?;
        file.seek(SeekFrom::Start(remaining))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(())
    }

    /// Handles VLC stream control queries (`Control`).
    pub fn control(&mut self, query: VdrControlQuery<'_>) -> VlcResult<VdrControlReply> {
        match query {
            VdrControlQuery::CanSeek
            | VdrControlQuery::CanFastSeek
            | VdrControlQuery::CanPause
            | VdrControlQuery::CanControlPace => Ok(VdrControlReply::Bool(true)),
            VdrControlQuery::GetSize => Ok(VdrControlReply::Size(self.size)),
            VdrControlQuery::GetPtsDelay => {
                Ok(VdrControlReply::PtsDelay(vlc_tick_from_ms(self.file_caching_ms)))
            }
            VdrControlQuery::SetPauseState(_) | VdrControlQuery::SetTitle(_) => {
                Ok(VdrControlReply::Ack)
            }
            VdrControlQuery::GetTitleInfo => {
                let marks = self
                    .marks
                    .clone()
                    .ok_or_else(|| VlcError::Generic("no VDR cut marks available".into()))?;
                Ok(VdrControlReply::TitleInfo(marks))
            }
            VdrControlQuery::GetTitle => Ok(VdrControlReply::Index(0)),
            VdrControlQuery::GetSeekpoint => Ok(VdrControlReply::Index(self.cur_seekpoint)),
            VdrControlQuery::GetContentType => {
                Ok(VdrControlReply::ContentType(self.format.content_type()))
            }
            VdrControlQuery::SetSeekpoint(idx) => {
                let Some(marks) = &self.marks else {
                    return Err(VlcError::Generic("no VDR cut marks available".into()));
                };
                if idx >= marks.seekpoints.len() || idx >= self.offsets.len() {
                    return Err(VlcError::InvalidArg("seekpoint index out of range".into()));
                }
                let target = self.offsets[idx];
                self.seek(target)?;
                Ok(VdrControlReply::Ack)
            }
            VdrControlQuery::GetMeta(target_meta) => {
                if let Some(src) = &self.meta {
                    for (k, v) in &src.fields {
                        target_meta.set(k.clone(), v.clone());
                    }
                }
                Ok(VdrControlReply::Ack)
            }
        }
    }

    /// Scans the directory to detect TS vs PES format, collect all parts, metadata, and marks.
    fn scan_directory(&mut self) -> bool {
        self.format = VdrFormat::Ts;
        if !self.import_next_file() {
            self.format = VdrFormat::Pes;
            if !self.import_next_file() {
                return false;
            }
        }

        while self.import_next_file() {}

        self.import_meta();
        self.import_marks();
        true
    }

    /// Checks whether the next sequential part file exists and registers its size.
    fn import_next_file(&mut self) -> bool {
        let path = get_file_path(&self.base_dir, self.format.is_ts(), self.file_sizes.len());
        let Ok(meta) = fs::metadata(&path) else {
            return false;
        };
        if !meta.is_file() {
            return false;
        }
        let len = meta.len();
        self.file_sizes.push(len);
        self.size = self.size.saturating_add(len);
        true
    }

    /// Closes the current part file and opens part `file_index`.
    fn switch_file(&mut self, file_index: usize) -> bool {
        if self.current_file.is_some() && self.current_file_index == file_index {
            return true;
        }

        self.current_file = None;
        if file_index >= self.file_sizes.len() {
            return false;
        }
        self.current_file_index = file_index;

        let path = get_file_path(&self.base_dir, self.format.is_ts(), file_index);
        let Ok(file) = File::open(&path) else {
            return false;
        };
        let Ok(meta) = file.metadata() else {
            return false;
        };
        if !meta.is_file() {
            return false;
        }

        self.current_file = Some(file);
        true
    }

    /// Updates cached part size if an active recording grew past `self.size`.
    fn update_file_size(&mut self) {
        if self.size >= self.offset {
            return;
        }
        let Some(file) = &self.current_file else {
            return;
        };
        let Ok(meta) = file.metadata() else {
            return;
        };
        let cur_idx = self.current_file_index;
        if cur_idx >= self.file_sizes.len() {
            return;
        }
        let new_size = meta.len();
        let old_size = self.file_sizes[cur_idx];
        if new_size <= old_size {
            return;
        }
        self.size = self.size - old_size + new_size;
        self.file_sizes[cur_idx] = new_size;
    }

    /// Updates `cur_seekpoint` to match `self.offset`.
    fn find_seekpoint(&mut self) {
        let Some(marks) = &self.marks else {
            return;
        };
        if marks.seekpoints.is_empty() || self.offsets.is_empty() {
            return;
        }

        let mut new_seekpoint = self.cur_seekpoint.min(self.offsets.len() - 1);
        if self.offset < self.offsets[new_seekpoint] {
            new_seekpoint = 0;
        }

        let limit = marks.seekpoints.len().min(self.offsets.len());
        while new_seekpoint + 1 < limit && self.offset >= self.offsets[new_seekpoint + 1] {
            new_seekpoint += 1;
        }

        self.cur_seekpoint = new_seekpoint;
    }

    /// Opens a sidecar file (`info`, `marks`, `index`) relative to `base_dir`.
    fn open_relative_file(&self, stem: &str) -> Option<File> {
        let rel = self.format.relative_filename(stem);
        File::open(self.base_dir.join(rel)).ok()
    }

    /// Imports metadata from `info` / `info.vdr`.
    fn import_meta(&mut self) {
        let Some(file) = self.open_relative_file("info") else {
            return;
        };
        let mut reader = BufReader::new(file);
        let mut lines = Vec::new();
        while let Some(line) = read_line_lossy(&mut reader) {
            lines.push(line);
        }

        let (meta, updated_fps) = parse_info_lines(&lines, self.fps);
        self.fps = updated_fps;
        self.meta = Some(meta);
    }

    /// Imports cut marks from `marks` + `index` (`marks.vdr` + `index.vdr`).
    fn import_marks(&mut self) {
        let Some(marks_file) = self.open_relative_file("marks") else {
            return;
        };
        let Some(mut index_file) = self.open_relative_file("index") else {
            return;
        };
        let Ok(index_meta) = index_file.metadata() else {
            return;
        };
        let frame_count = (index_meta.len() / VDR_INDEX_RECORD_SIZE as u64) as i64;

        let tick_per_frame = (CLOCK_FREQ as f32 / self.fps) as VlcTick;
        let mut title = VdrTitle {
            name: "VDR Cut Marks".to_string(),
            length: frame_count.saturating_mul(tick_per_frame),
            seekpoints: Vec::new(),
        };
        let mut offsets = Vec::new();

        let chapter_offset = ((self.fps / 1000.0) * (self.chapter_offset_ms as f32)) as i64;
        let min_chapter_size = (self.fps * MIN_CHAPTER_SIZE as f32) as i64;
        let mut prev_chapter: i64 = 0;

        let mut marks_reader = BufReader::new(marks_file);
        while let Some(line) = read_line_lossy(&mut marks_reader) {
            let mut frame = parse_frame_number(&line, self.fps);
            if frame - prev_chapter < min_chapter_size || frame >= frame_count - min_chapter_size {
                continue;
            }
            prev_chapter = frame;

            if frame > -chapter_offset {
                frame += chapter_offset;
            } else {
                frame = 0;
            }

            let Some(rec) = read_index_record(&mut index_file, self.format.is_ts(), frame) else {
                continue;
            };
            if rec.file_num < 1 || (rec.file_num as usize) > self.file_sizes.len() {
                continue;
            }

            let mut global_offset = rec.offset;
            for &part_size in &self.file_sizes[..(rec.file_num as usize - 1)] {
                global_offset = global_offset.saturating_add(part_size);
            }

            title.seekpoints.push(VdrSeekpoint {
                time_offset: frame.saturating_mul(tick_per_frame),
                name: line,
            });
            offsets.push(global_offset);
        }

        // Prepend a "Start" chapter at byte 0 if missing.
        if !title.seekpoints.is_empty() && offsets[0] > 0 {
            title.seekpoints.insert(
                0,
                VdrSeekpoint {
                    time_offset: 0,
                    name: "Start".to_string(),
                },
            );
            offsets.insert(0, 0);
        }

        if !title.seekpoints.is_empty() {
            self.marks = Some(title);
            self.offsets = offsets;
        }
    }
}

impl Read for VdrAccess {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.read_bytes(buf)
            .map_err(|e| std::io::Error::other(e.to_string()))
    }
}

impl Seek for VdrAccess {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let target: i128 = match pos {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::Current(delta) => (self.offset as i128) + (delta as i128),
            SeekFrom::End(delta) => (self.size as i128) + (delta as i128),
        };
        if target < 0 {
            return Err(std::io::Error::new(
                ErrorKind::InvalidInput,
                "invalid seek to a negative position",
            ));
        }
        VdrAccess::seek(self, target as u64).map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(self.offset)
    }
}

/// Returns the last path component including any trailing directory separators (`BaseName`).
pub fn base_name(path: &str) -> &str {
    let bytes = path.as_bytes();
    let mut i = bytes.len();

    while i > 0 && is_sep(bytes[i - 1]) {
        i -= 1;
    }
    while i > 0 && !is_sep(bytes[i - 1]) {
        i -= 1;
    }

    &path[i..]
}

/// Checks whether `path`'s directory name matches VDR's `YYYY-MM-DD.HH.MM.PP.LL.rec` convention.
pub fn is_vdr_dir_name(path: &str) -> bool {
    let name = base_name(path);
    let mut rest = name;

    // %*u-%*u-%*u.%*u.%*u.%*u
    let Some(r) = consume_uint(rest) else {
        return false;
    };
    let Some(r) = r.strip_prefix('-') else {
        return false;
    };
    let Some(r) = consume_uint(r) else {
        return false;
    };
    let Some(r) = r.strip_prefix('-') else {
        return false;
    };
    let Some(r) = consume_uint(r) else {
        return false;
    };
    let Some(r) = r.strip_prefix('.') else {
        return false;
    };
    let Some(r) = consume_uint(r) else {
        return false;
    };
    let Some(r) = r.strip_prefix('.') else {
        return false;
    };
    let Some(r) = consume_uint(r) else {
        return false;
    };
    let Some(r) = r.strip_prefix('.') else {
        return false;
    };
    let Some(r) = consume_uint(r) else {
        return false;
    };

    // %*[-.]%*u.
    let trimmed = r.trim_start_matches(['-', '.']);
    if trimmed.len() == r.len() {
        return false;
    }
    let Some(r) = consume_uint(trimmed) else {
        return false;
    };
    let Some(r) = r.strip_prefix('.') else {
        return false;
    };
    rest = r;

    // %3s == "rec" (case-insensitive) followed by separator or end of string.
    if rest.len() < 3 || !rest.is_char_boundary(3) {
        return false;
    }
    let (ext, tail) = rest.split_at(3);
    if !ext.eq_ignore_ascii_case("rec") {
        return false;
    }

    tail.is_empty() || is_sep(tail.as_bytes()[0])
}

/// Builds the full path for 0-based part `file_index` inside `base_dir` (`GetFilePath`).
pub fn get_file_path(base_dir: &Path, ts_format: bool, file_index: usize) -> PathBuf {
    let fmt = if ts_format {
        VdrFormat::Ts
    } else {
        VdrFormat::Pes
    };
    base_dir.join(fmt.part_filename(file_index))
}

/// Decodes an 8-byte VDR index entry (`ReadIndexRecord` bit layout).
pub fn read_index_record_bytes(record: &[u8; 8], ts_format: bool) -> VdrIndexRecord {
    if ts_format {
        let entry = u64::from_le_bytes(*record);
        VdrIndexRecord {
            offset: entry & 0x00FF_FFFF_FFFF,
            file_num: (entry >> 48) as u16,
        }
    } else {
        let offset = u32::from_le_bytes([record[0], record[1], record[2], record[3]]) as u64;
        VdrIndexRecord {
            offset,
            file_num: record[5] as u16,
        }
    }
}

/// Seeks to `frame` in `index` / `index.vdr` and decodes its 8-byte `VdrIndexRecord`.
pub fn read_index_record<R: Read + Seek>(
    reader: &mut R,
    ts_format: bool,
    frame: i64,
) -> Option<VdrIndexRecord> {
    if frame < 0 {
        return None;
    }
    let byte_pos = (frame as u64).checked_mul(VDR_INDEX_RECORD_SIZE as u64)?;
    reader.seek(SeekFrom::Start(byte_pos)).ok()?;
    let mut record = [0u8; VDR_INDEX_RECORD_SIZE];
    reader.read_exact(&mut record).ok()?;
    Some(read_index_record_bytes(&record, ts_format))
}

/// Parses a `marks` timestamp (`H:MM:SS.FF`, `H:MM:SS`, or raw frame number) into a 0-based frame index.
pub fn parse_frame_number(line: &str, fps: f32) -> i64 {
    if let Some((h, m, s, f)) = parse_hmsf(line) {
        let seconds = (h as i64) * 3600 + (m as i64) * 60 + (s as i64);
        let frames_from_hms = ((seconds as f64) * (fps as f64)) as i64;
        return frames_from_hms + (f.max(1) as i64) - 1;
    }

    let raw_frame = parse_leading_i64(line);
    raw_frame.max(1) - 1
}

/// Parses VDR `info` / `info.vdr` lines into `VlcMeta` and an updated `fps` value.
pub fn parse_info_lines(lines: &[String], initial_fps: f32) -> (VlcMeta, f32) {
    let mut meta = VlcMeta::new();
    let mut fps = initial_fps;

    for line in lines {
        let bytes = line.as_bytes();
        if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b' ' {
            continue;
        }

        let tag = bytes[0] as char;
        let text = &line[2..];

        match tag {
            'C' => {
                if let Some((transponder, channel)) = text.split_once(' ') {
                    meta.set("Channel", channel);
                    meta.set("Transponder", transponder);
                } else {
                    meta.set("Transponder", text);
                }
            }
            'E' => {
                if let Some((_id, start, length)) = parse_e_tag(text) {
                    meta.set("Date", format_vdr_timestamp(start));
                    let mins = length.saturating_add(59) / 60;
                    meta.set("Duration", format!("{}:{:02}", mins / 60, mins % 60));
                }
            }
            'T' => meta.set("Title", text),
            'S' => meta.set("Info", text),
            'D' => {
                let desc = text.replace('|', "\n");
                meta.set("description", desc);
            }
            'F' => {
                let parsed_fps = parse_leading_f32(text);
                if parsed_fps >= 1.0 {
                    fps = parsed_fps;
                }
                meta.set("Frame Rate", text);
            }
            'P' => meta.set("Priority", text),
            'L' => meta.set("Lifetime", text),
            _ => {}
        }
    }

    let title = meta.get("Title").map(str::to_owned);
    let smalltext = meta.get("Info").map(str::to_owned);
    let date = meta.get("Date").map(str::to_owned);

    let mut combined = String::new();
    if let Some(ref t) = title {
        combined.push_str(t);
        if smalltext.is_some() {
            combined.push_str(" - ");
        }
    }
    if let Some(ref s) = smalltext {
        combined.push_str(s);
    }
    if title.is_some() || smalltext.is_some() {
        if let Some(ref d) = date {
            combined.push_str(&format!(" ({d})"));
        }
    }
    if !combined.is_empty() {
        meta.set("title", combined);
    }

    (meta, fps)
}

/// Formats a Unix epoch timestamp (seconds) as `YYYY-MM-DD HH:MM` (UTC).
pub fn format_vdr_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

const fn is_sep(b: u8) -> bool {
    b == b'/' || b == b'\\'
}

fn consume_uint(input: &str) -> Option<&str> {
    let trimmed = input.trim_start_matches(char::is_whitespace);
    let digit_len = trimmed
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        None
    } else {
        Some(&trimmed[digit_len..])
    }
}

fn parse_uint_prefix(input: &str) -> Option<(u32, &str)> {
    let trimmed = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let digit_len = trimmed
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return None;
    }
    let val = trimmed[..digit_len].parse::<u32>().ok()?;
    Some((val, &trimmed[digit_len..]))
}

fn parse_hmsf(line: &str) -> Option<(u32, u32, u32, u32)> {
    let (h, rest) = parse_uint_prefix(line)?;
    let rest = rest.strip_prefix(':')?;
    let (m, rest) = parse_uint_prefix(rest)?;
    let rest = rest.strip_prefix(':')?;
    let (s, rest) = parse_uint_prefix(rest)?;
    let f = if let Some(after_dot) = rest.strip_prefix('.') {
        parse_uint_prefix(after_dot).map(|(v, _)| v).unwrap_or(1)
    } else {
        1
    };
    Some((h, m, s, f))
}

fn parse_leading_i64(line: &str) -> i64 {
    let trimmed = line.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut end = 0usize;
    let bytes = trimmed.as_bytes();
    if !bytes.is_empty() && (bytes[0] == b'+' || bytes[0] == b'-') {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 || (end == 1 && (bytes[0] == b'+' || bytes[0] == b'-')) {
        return 0;
    }
    trimmed[..end].parse::<i64>().unwrap_or(0)
}

fn parse_leading_f32(text: &str) -> f32 {
    let trimmed = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut end = 0usize;
    let mut seen_dot = false;
    let mut seen_digit = false;
    let bytes = trimmed.as_bytes();
    if !bytes.is_empty() && (bytes[0] == b'+' || bytes[0] == b'-') {
        end = 1;
    }
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() {
            seen_digit = true;
            end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            end += 1;
        } else {
            break;
        }
    }
    if !seen_digit {
        return 0.0;
    }
    trimmed[..end].parse::<f32>().unwrap_or(0.0)
}

fn parse_e_tag(text: &str) -> Option<(u32, u64, u32)> {
    let mut parts = text.split_ascii_whitespace();
    let id = parts.next()?.parse::<u32>().ok()?;
    let start = parts.next()?.parse::<u64>().ok()?;
    let length = parts.next()?.parse::<u32>().ok()?;
    Some((id, start, length))
}

fn read_line_lossy<R: BufRead>(reader: &mut R) -> Option<String> {
    let mut buf = Vec::new();
    match reader.read_until(b'\n', &mut buf) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            if buf.last() == Some(&b'\n') {
                buf.pop();
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
            }
            Some(String::from_utf8_lossy(&buf).into_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("vlc_vdr_test_{label}_{nanos}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn dir_name_and_basename_matching() {
        assert_eq!(base_name("/srv/vdr/2020-02-29.12.30.10-0.rec/"), "2020-02-29.12.30.10-0.rec/");
        assert!(is_vdr_dir_name("/srv/vdr/2020-02-29.12.30.10-0.rec/"));
        assert!(is_vdr_dir_name("/srv/vdr/0000-00-00.00.00.00.00.rec"));
        assert!(is_vdr_dir_name("C:\\vdr\\2024-01-02.20.15.50.99.REC\\"));
        assert!(!is_vdr_dir_name("/srv/vdr/2020-02-29.12.30.10-0.recording"));
        assert!(!is_vdr_dir_name("/srv/vdr/ordinary_folder"));
    }

    #[test]
    fn index_record_and_frame_number_decoding() {
        // TS index entry: offset = 0x0012_3456_789A (40-bit), file_num = 3 (upper 16 bits)
        let ts_val: u64 = (3u64 << 48) | 0x0012_3456_789Au64;
        let ts_rec = read_index_record_bytes(&ts_val.to_le_bytes(), true);
        assert_eq!(ts_rec.offset, 0x0012_3456_789A);
        assert_eq!(ts_rec.file_num, 3);

        // PES index entry: 32-bit LE offset + byte[5] file_num
        let mut pes_bytes = [0u8; 8];
        pes_bytes[0..4].copy_from_slice(&0x0040_0000u32.to_le_bytes());
        pes_bytes[5] = 2;
        let pes_rec = read_index_record_bytes(&pes_bytes, false);
        assert_eq!(pes_rec.offset, 0x0040_0000);
        assert_eq!(pes_rec.file_num, 2);

        assert_eq!(parse_frame_number("0:00:00.01 start", 25.0), 0);
        assert_eq!(parse_frame_number("0:00:10.05 cut", 25.0), 254);
        assert_eq!(parse_frame_number("0:01:00 nofrac", 25.0), 1500);
        assert_eq!(parse_frame_number("125", 25.0), 124);
    }

    #[test]
    fn info_metadata_and_timestamp_parsing() {
        assert_eq!(format_vdr_timestamp(0), "1970-01-01 00:00");
        assert_eq!(format_vdr_timestamp(1_582_979_640), "2020-02-29 12:34");

        let lines = vec![
            "C S19.2E-1-1019-10301 Das Erste HD".to_string(),
            "E 123 1582979640 3601".to_string(),
            "T Tagesschau".to_string(),
            "S Evening News".to_string(),
            "D Line1|Line2".to_string(),
            "F 50.00".to_string(),
        ];
        let (meta, fps) = parse_info_lines(&lines, DEFAULT_FPS);
        assert!((fps - 50.0).abs() < f32::EPSILON);
        assert_eq!(meta.get("Channel"), Some("Das Erste HD"));
        assert_eq!(meta.get("Transponder"), Some("S19.2E-1-1019-10301"));
        assert_eq!(meta.get("Duration"), Some("1:01"));
        assert_eq!(meta.get("description"), Some("Line1\nLine2"));
        assert_eq!(
            meta.get("title"),
            Some("Tagesschau - Evening News (2020-02-29 12:34)")
        );
    }

    #[test]
    fn multi_part_ts_concat_seek_and_marks() {
        let dir = make_temp_dir("ts_concat");
        fs::write(dir.join("00001.ts"), b"AAAA").expect("write part 1");
        fs::write(dir.join("00002.ts"), b"BBBBBB").expect("write part 2");
        fs::write(dir.join("info"), b"T Sample\nF 25\n").expect("write info");

        // 1000 frames @ 25fps => 40s total; mark at 0:00:10.01 (frame 250) -> file 2, offset 2.
        let mut index_bytes = vec![0u8; 1000 * 8];
        let entry: u64 = (2u64 << 48) | 2u64;
        index_bytes[250 * 8..251 * 8].copy_from_slice(&entry.to_le_bytes());
        fs::write(dir.join("index"), &index_bytes).expect("write index");
        fs::write(dir.join("marks"), b"0:00:10.01 Chapter Two\n").expect("write marks");

        let access = VdrAccess::open(
            &dir,
            VdrOpenOptions {
                access_name: "dir".to_string(),
                ..Default::default()
            },
        );
        // "dir" enforces strict directory pattern; should fail on non-.rec dir name.
        assert!(access.is_err());

        // Explicit "vdr" skips strict directory pattern check.
        let mut vdr = VdrAccess::open(&dir, VdrOpenOptions::default()).expect("open vdr");
        assert_eq!(vdr.format(), VdrFormat::Ts);
        assert_eq!(vdr.size(), 10);
        assert_eq!(
            vdr.control(VdrControlQuery::GetContentType).unwrap(),
            VdrControlReply::ContentType("video/MP2T")
        );

        let mut full = Vec::new();
        let mut buf = [0u8; 3];
        loop {
            let n = vdr.read_bytes(&mut buf).expect("read");
            if n == 0 {
                break;
            }
            full.extend_from_slice(&buf[..n]);
        }
        assert_eq!(&full, b"AAAABBBBBB");

        // Seekpoint 0 = Start (offset 0), Seekpoint 1 = Chapter Two (global offset 4 + 2 = 6).
        vdr.control(VdrControlQuery::SetSeekpoint(1)).expect("seekpoint 1");
        assert_eq!(vdr.offset(), 6);
        assert_eq!(vdr.cur_seekpoint(), 1);
        let mut tail = [0u8; 4];
        let n = vdr.read_bytes(&mut tail).expect("read tail");
        assert_eq!(n, 4);
        assert_eq!(&tail, b"BBBB");

        // Verify growing file update on the final part.
        let mut f2 = fs::OpenOptions::new().append(true).open(dir.join("00002.ts")).unwrap();
        f2.write_all(b"CC").unwrap();
        drop(f2);
        let mut extra = [0u8; 4];
        let n2 = vdr.read_bytes(&mut extra).expect("read appended");
        assert_eq!(n2, 2);
        assert_eq!(&extra[..2], b"CC");
        assert_eq!(vdr.size(), 12);

        vdr.close();
        let _ = fs::remove_dir_all(&dir);
    }
}
