//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/record.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_filter/record.c`
//! - Copyright (C) 2008 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements VLC's internal stream recording filter, which passes
//! `Read`, `Seek`, and `Control` operations transparently to the underlying
//! stream while optionally teeing all read bytes into a recording output file
//! controlled via `STREAM_SET_RECORD_STATE`.

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Upstream VLC module description (`N_("Internal stream record")`).
pub const MODULE_DESCRIPTION: &str = "Internal stream record";
/// Upstream VLC module capability (`"stream_filter"`).
pub const MODULE_CAPABILITY: &str = "stream_filter";
/// Upstream VLC module priority score (`0`).
pub const MODULE_SCORE: i32 = 0;

/// Default recording file extension when none is provided (`"dat"`).
pub const DEFAULT_RECORD_EXTENSION: &str = "dat";

/// Default recording filename template (`INPUT_RECORD_PREFIX` in `vlc_input_item.h`).
pub const INPUT_RECORD_PREFIX: &str = "vlc-record-%Y-%m-%d-%Hh%Mm%Ss-$ N-$ p";

/// Variable name for the configured recording directory (`"input-record-path"`).
pub const VAR_INPUT_RECORD_PATH: &str = "input-record-path";

/// Variable name on ancestor objects updated with the active output file path (`"record-file"`).
pub const VAR_RECORD_FILE: &str = "record-file";

/// Upstream `STREAM_SET_RECORD_STATE` control query code.
pub const STREAM_SET_RECORD_STATE: i32 = 0x1000;

/// Control query forwarded through `RecordStreamFilter::control`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamControl<'a> {
    /// Mirrors `STREAM_SET_RECORD_STATE(bool active, const char *dir_path, const char *ext)`.
    SetRecordState {
        active: bool,
        dir_path: Option<&'a str>,
        extension: Option<&'a str>,
    },
    /// Any other stream control query, forwarded transparently to the upstream stream.
    Forward {
        query: i32,
        arg: Option<&'a str>,
    },
}

/// Underlying stream interface (`stream_t *s->s`).
pub trait UpstreamStream {
    /// Mirrors `vlc_stream_Read(s->s, buf, len)`. Returns `Ok(0)` at EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Mirrors `vlc_stream_Seek(s->s, offset)`.
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Mirrors `vlc_stream_vaControl(s->s, i_query, args)`.
    fn control(&mut self, query: StreamControl<'_>) -> VlcResult<()>;
}

/// Host environment abstraction for VLC object variables, config directories,
/// filename creation, logging, and opening the recording output file.
pub trait RecordHost {
    /// Mirrors `var_CreateGetNonEmptyString(s, "input-record-path")`.
    fn input_record_path(&self) -> Option<String>;

    /// Mirrors `config_GetUserDir(VLC_DOWNLOAD_DIR)`.
    fn download_dir(&self) -> Option<String>;

    /// Mirrors `input_item_CreateFilename(s->p_input_item, dir_path, INPUT_RECORD_PREFIX, ext)`.
    fn create_filename(
        &self,
        dir_path: &str,
        prefix: &str,
        extension: &str,
    ) -> VlcResult<PathBuf>;

    /// Mirrors `set_record_file_var(VLC_OBJECT(s), psz_file)`.
    fn set_record_file_var(&mut self, file: &str);

    /// Mirrors `vlc_fopen(psz_file, "wb")`.
    fn open_record_writer(&mut self, path: &Path) -> VlcResult<Box<dyn Write + Send>>;

    /// Mirrors `msg_Dbg(s, ...)`.
    fn msg_dbg(&mut self, message: &str);

    /// Mirrors `msg_Err(s, ...)`.
    fn msg_err(&mut self, message: &str);
}

/// Walks an ancestor object list from nearest parent to root and sets `"record-file"`
/// on the first ancestor that already declares the `"record-file"` variable.
///
/// Mirrors `set_record_file_var` in `record.c`.
pub fn set_record_file_var(ancestors: &mut [HashMap<String, VlcValue>], file: &str) -> bool {
    for obj_vars in ancestors.iter_mut() {
        if obj_vars.contains_key(VAR_RECORD_FILE) {
            obj_vars.insert(
                VAR_RECORD_FILE.to_string(),
                VlcValue::String(file.to_string()),
            );
            return true;
        }
    }
    false
}

/// Sanitizes a single filename stem component by replacing path separators and
/// reserved characters with `'_'`.
pub fn sanitize_filename_component(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect()
}

/// Formats a recording output path from `dir_path`, `prefix`, `extension`, and
/// optional item metadata (`item_name`, `now_playing`, `timestamp`).
pub fn build_record_filename(
    dir_path: &str,
    prefix: &str,
    extension: &str,
    item_name: Option<&str>,
    now_playing: Option<&str>,
    timestamp: Option<(u32, u8, u8, u8, u8, u8)>,
) -> PathBuf {
    let (year, month, day, hour, minute, second) = timestamp.unwrap_or((1970, 1, 1, 0, 0, 0));
    let safe_name = sanitize_filename_component(item_name.unwrap_or("stream"));
    let safe_np = sanitize_filename_component(now_playing.unwrap_or(""));

    let mut stem = prefix
        .replace("%Y", &format!("{year:04}"))
        .replace("%m", &format!("{month:02}"))
        .replace("%d", &format!("{day:02}"))
        .replace("%H", &format!("{hour:02}"))
        .replace("%M", &format!("{minute:02}"))
        .replace("%S", &format!("{second:02}"))
        .replace("$ N", &safe_name)
        .replace("$N", &safe_name)
        .replace("$ p", &safe_np)
        .replace("$p", &safe_np);

    stem = stem.trim_end_matches(['-', ' ']).to_string();
    if stem.is_empty() {
        stem = "vlc-record".to_string();
    }
    let stem = sanitize_filename_component(&stem);
    let safe_ext = sanitize_filename_component(extension);

    let file_name = if safe_ext.is_empty() {
        stem
    } else {
        format!("{stem}.{safe_ext}")
    };

    Path::new(dir_path).join(file_name)
}

/// Standard filesystem-backed `RecordHost` implementation.
#[derive(Debug, Default)]
pub struct DefaultRecordHost {
    pub input_record_path_var: Option<String>,
    pub user_download_dir: Option<String>,
    pub item_name: Option<String>,
    pub now_playing: Option<String>,
    pub timestamp: Option<(u32, u8, u8, u8, u8, u8)>,
    /// Ancestor object variable tables ordered from nearest parent to root.
    pub ancestor_vars: Vec<HashMap<String, VlcValue>>,
    pub debug_logs: Vec<String>,
    pub error_logs: Vec<String>,
}

impl DefaultRecordHost {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RecordHost for DefaultRecordHost {
    fn input_record_path(&self) -> Option<String> {
        self.input_record_path_var
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }

    fn download_dir(&self) -> Option<String> {
        self.user_download_dir
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }

    fn create_filename(
        &self,
        dir_path: &str,
        prefix: &str,
        extension: &str,
    ) -> VlcResult<PathBuf> {
        if dir_path.is_empty() {
            return Err(VlcError::NoMem);
        }
        Ok(build_record_filename(
            dir_path,
            prefix,
            extension,
            self.item_name.as_deref(),
            self.now_playing.as_deref(),
            self.timestamp,
        ))
    }

    fn set_record_file_var(&mut self, file: &str) {
        set_record_file_var(&mut self.ancestor_vars, file);
    }

    fn open_record_writer(&mut self, path: &Path) -> VlcResult<Box<dyn Write + Send>> {
        let file = File::create(path).map_err(|e| VlcError::Generic(e.to_string()))?;
        Ok(Box::new(file))
    }

    fn msg_dbg(&mut self, message: &str) {
        self.debug_logs.push(message.to_string());
    }

    fn msg_err(&mut self, message: &str) {
        self.error_logs.push(message.to_string());
    }
}

/// Private state of the record stream filter (`stream_sys_t` in `record.c`).
pub struct RecordSys {
    writer: Option<Box<dyn Write + Send>>,
    error: bool,
    active_file: Option<PathBuf>,
}

impl RecordSys {
    /// Creates an inactive `RecordSys` (`Open` initialization).
    pub fn new() -> Self {
        Self {
            writer: None,
            error: false,
            active_file: None,
        }
    }

    /// Returns `true` when recording is currently active (`p_sys->f != NULL`).
    pub fn is_active(&self) -> bool {
        self.writer.is_some()
    }

    /// Returns `true` if the most recent write attempt failed (`p_sys->b_error`).
    pub fn has_error(&self) -> bool {
        self.error
    }

    /// Returns the currently open recording path, if active.
    pub fn active_file(&self) -> Option<&Path> {
        self.active_file.as_deref()
    }
}

impl Default for RecordSys {
    fn default() -> Self {
        Self::new()
    }
}

/// Stream filter wrapping an upstream `UpstreamStream` and mirroring all read
/// bytes into a recording sink when active (`record.c`).
pub struct RecordStreamFilter<S, H> {
    upstream: S,
    host: H,
    sys: RecordSys,
}

impl<S: UpstreamStream, H: RecordHost> RecordStreamFilter<S, H> {
    /// Mirrors `Open(vlc_object_t *)`: initializes the filter wrapping `upstream`.
    pub fn open(upstream: S, host: H) -> Self {
        Self {
            upstream,
            host,
            sys: RecordSys::new(),
        }
    }

    /// Mirrors `Close(vlc_object_t *)`: stops any active recording and releases state.
    pub fn close(mut self) -> VlcResult<(S, H)> {
        if self.sys.is_active() {
            self.stop()?;
        }
        Ok((self.upstream, self.host))
    }

    /// Immutable access to filter state.
    pub fn sys(&self) -> &RecordSys {
        &self.sys
    }

    /// Immutable access to the host environment.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// Mutable access to the host environment.
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Immutable access to the upstream stream.
    pub fn upstream(&self) -> &S {
        &self.upstream
    }

    /// Mirrors `Read(stream_t *, void *p_read, size_t i_read)`.
    ///
    /// Reads from the upstream stream and, when recording is active and more
    /// than zero bytes were read, writes them to the active recording sink.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = self.upstream.read(buf)?;

        if self.sys.is_active() && n > 0 {
            self.write_recorded(&buf[..n]);
        }

        Ok(n)
    }

    /// Mirrors `Seek(stream_t *, uint64_t offset)`.
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.upstream.seek(offset)
    }

    /// Mirrors `Control(stream_t *, int i_query, va_list args)`.
    pub fn control(&mut self, query: StreamControl<'_>) -> VlcResult<()> {
        match query {
            StreamControl::SetRecordState {
                active,
                dir_path,
                extension,
            } => {
                if self.sys.is_active() == active {
                    return Ok(());
                }
                if active {
                    self.start(dir_path, extension)
                } else {
                    self.stop()
                }
            }
            other => self.upstream.control(other),
        }
    }

    /// Mirrors `Start(stream_t *, const char *dir_path, const char *psz_extension)`.
    fn start(&mut self, dir_path: Option<&str>, extension: Option<&str>) -> VlcResult<()> {
        let ext = extension.unwrap_or(DEFAULT_RECORD_EXTENSION);

        let resolved_dir = match dir_path {
            Some(dir) => dir.to_string(),
            None => self
                .host
                .input_record_path()
                .or_else(|| self.host.download_dir())
                .ok_or(VlcError::NoMem)?,
        };

        let path = self
            .host
            .create_filename(&resolved_dir, INPUT_RECORD_PREFIX, ext)
            .map_err(|_| VlcError::NoMem)?;

        let writer = self.host.open_record_writer(&path)?;

        let path_str = path.to_string_lossy().into_owned();
        self.host.set_record_file_var(&path_str);
        self.host.msg_dbg(&format!("Recording into {path_str}"));

        self.sys.writer = Some(writer);
        self.sys.error = false;
        self.sys.active_file = Some(path);
        Ok(())
    }

    /// Mirrors `Stop(stream_t *)`.
    fn stop(&mut self) -> VlcResult<()> {
        if let Some(mut writer) = self.sys.writer.take() {
            let _ = writer.flush();
            self.sys.active_file = None;
            self.host.msg_dbg("Recording completed");
            Ok(())
        } else {
            Err(VlcError::Generic(
                "Stop called while recording is not active".to_string(),
            ))
        }
    }

    /// Mirrors `Write(stream_t *, const uint8_t *p_buffer, size_t i_buffer)`.
    fn write_recorded(&mut self, buffer: &[u8]) {
        if buffer.is_empty() {
            return;
        }
        let previous_error = self.sys.error;
        let write_failed = match self.sys.writer.as_mut() {
            Some(writer) => writer.write_all(buffer).is_err(),
            None => true,
        };

        self.sys.error = write_failed;

        if self.sys.error && !previous_error {
            self.host.msg_err("Failed to record data (begin)");
        } else if !self.sys.error && previous_error {
            self.host.msg_err("Failed to record data (end)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::{Arc, Mutex};

    struct MockStream {
        data: Vec<u8>,
        pos: usize,
        forwarded_controls: Vec<i32>,
    }

    impl MockStream {
        fn new(data: Vec<u8>) -> Self {
            Self {
                data,
                pos: 0,
                forwarded_controls: Vec::new(),
            }
        }
    }

    impl UpstreamStream for MockStream {
        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let remaining = &self.data[self.pos..];
            let n = remaining.len().min(buf.len());
            buf[..n].copy_from_slice(&remaining[..n]);
            self.pos += n;
            Ok(n)
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            let idx = usize::try_from(offset).map_err(|_| VlcError::InvalidArg("offset".into()))?;
            if idx > self.data.len() {
                return Err(VlcError::Generic("seek past end".into()));
            }
            self.pos = idx;
            Ok(())
        }

        fn control(&mut self, query: StreamControl<'_>) -> VlcResult<()> {
            if let StreamControl::Forward { query, .. } = query {
                self.forwarded_controls.push(query);
            }
            Ok(())
        }
    }

    #[derive(Clone)]
    struct SharedSink {
        bytes: Arc<Mutex<Vec<u8>>>,
        fail_next: Arc<Mutex<bool>>,
    }

    impl SharedSink {
        fn new() -> Self {
            Self {
                bytes: Arc::new(Mutex::new(Vec::new())),
                fail_next: Arc::new(Mutex::new(false)),
            }
        }
    }

    impl Write for SharedSink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if *self.fail_next.lock().unwrap() {
                return Err(io::Error::new(io::ErrorKind::Other, "simulated disk full"));
            }
            self.bytes.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct MockHost {
        inner: DefaultRecordHost,
        sink: SharedSink,
        open_should_fail: bool,
    }

    impl MockHost {
        fn new(sink: SharedSink) -> Self {
            let mut ancestor = HashMap::new();
            ancestor.insert(VAR_RECORD_FILE.to_string(), VlcValue::String(String::new()));
            let mut root = HashMap::new();
            root.insert(VAR_RECORD_FILE.to_string(), VlcValue::String("root".into()));

            let mut inner = DefaultRecordHost::new();
            inner.input_record_path_var = Some("/recordings".to_string());
            inner.user_download_dir = Some("/downloads".to_string());
            inner.item_name = Some("live:stream".to_string());
            inner.ancestor_vars = vec![HashMap::new(), ancestor, root];

            Self {
                inner,
                sink,
                open_should_fail: false,
            }
        }
    }

    impl RecordHost for MockHost {
        fn input_record_path(&self) -> Option<String> {
            self.inner.input_record_path()
        }

        fn download_dir(&self) -> Option<String> {
            self.inner.download_dir()
        }

        fn create_filename(
            &self,
            dir_path: &str,
            prefix: &str,
            extension: &str,
        ) -> VlcResult<PathBuf> {
            self.inner.create_filename(dir_path, prefix, extension)
        }

        fn set_record_file_var(&mut self, file: &str) {
            self.inner.set_record_file_var(file);
        }

        fn open_record_writer(&mut self, _path: &Path) -> VlcResult<Box<dyn Write + Send>> {
            if self.open_should_fail {
                return Err(VlcError::Generic("cannot open file".into()));
            }
            Ok(Box::new(self.sink.clone()))
        }

        fn msg_dbg(&mut self, message: &str) {
            self.inner.msg_dbg(message);
        }

        fn msg_err(&mut self, message: &str) {
            self.inner.msg_err(message);
        }
    }

    #[test]
    fn start_read_seek_stop_records_only_while_active() {
        let sink = SharedSink::new();
        let stream = MockStream::new(b"HEADER_PAYLOAD_TAIL".to_vec());
        let host = MockHost::new(sink.clone());
        let mut filter = RecordStreamFilter::open(stream, host);

        // Read before recording starts: not captured.
        let mut buf = [0u8; 7];
        assert_eq!(filter.read(&mut buf).unwrap(), 7);
        assert_eq!(&buf, b"HEADER_");
        assert!(sink.bytes.lock().unwrap().is_empty());

        // Redundant stop is a no-op returning Ok.
        filter
            .control(StreamControl::SetRecordState {
                active: false,
                dir_path: None,
                extension: None,
            })
            .unwrap();
        assert!(!filter.sys().is_active());

        // Start recording with default extension ("dat") and configured input-record-path.
        filter
            .control(StreamControl::SetRecordState {
                active: true,
                dir_path: None,
                extension: None,
            })
            .unwrap();
        assert!(filter.sys().is_active());

        // Redundant start is a no-op.
        filter
            .control(StreamControl::SetRecordState {
                active: true,
                dir_path: Some("/ignored"),
                extension: Some("ts"),
            })
            .unwrap();

        // Nearest ancestor with "record-file" gets updated; root remains untouched.
        let expected_file = filter.sys().active_file().unwrap().to_string_lossy().into_owned();
        assert!(expected_file.ends_with(".dat"));
        assert_eq!(
            filter.host().inner.ancestor_vars[1].get(VAR_RECORD_FILE),
            Some(&VlcValue::String(expected_file))
        );
        assert_eq!(
            filter.host().inner.ancestor_vars[2].get(VAR_RECORD_FILE),
            Some(&VlcValue::String("root".to_string()))
        );

        let mut mid = [0u8; 8];
        assert_eq!(filter.read(&mut mid).unwrap(), 8);
        assert_eq!(&mid, b"PAYLOAD_");

        // Stop recording; subsequent reads must not append.
        filter
            .control(StreamControl::SetRecordState {
                active: false,
                dir_path: None,
                extension: None,
            })
            .unwrap();
        assert!(!filter.sys().is_active());

        let mut tail = [0u8; 4];
        assert_eq!(filter.read(&mut tail).unwrap(), 4);
        assert_eq!(&tail, b"TAIL");
        assert_eq!(&*sink.bytes.lock().unwrap(), b"PAYLOAD_");

        // Seek and forward control pass through to upstream.
        filter.seek(0).unwrap();
        filter
            .control(StreamControl::Forward {
                query: 42,
                arg: None,
            })
            .unwrap();
        assert_eq!(filter.upstream().forwarded_controls, vec![42]);

        let (_upstream, host) = filter.close().unwrap();
        assert_eq!(host.inner.debug_logs.len(), 2);
        assert!(host.inner.debug_logs[0].starts_with("Recording into "));
        assert_eq!(host.inner.debug_logs[1], "Recording completed");
    }

    #[test]
    fn write_error_logging_emits_begin_and_end_transitions_only() {
        let sink = SharedSink::new();
        let stream = MockStream::new(b"AABBCCDD".to_vec());
        let host = MockHost::new(sink.clone());
        let mut filter = RecordStreamFilter::open(stream, host);

        filter
            .control(StreamControl::SetRecordState {
                active: true,
                dir_path: Some("/out"),
                extension: Some("ts"),
            })
            .unwrap();

        // Fail twice consecutively: only one "(begin)" log should be emitted.
        *sink.fail_next.lock().unwrap() = true;
        let mut chunk = [0u8; 2];
        assert_eq!(filter.read(&mut chunk).unwrap(), 2);
        assert!(filter.sys().has_error());
        assert_eq!(filter.read(&mut chunk).unwrap(), 2);
        assert!(filter.sys().has_error());
        assert_eq!(
            filter.host().inner.error_logs,
            vec!["Failed to record data (begin)".to_string()]
        );

        // Recover: "(end)" log should be emitted once, and subsequent success emits nothing.
        *sink.fail_next.lock().unwrap() = false;
        assert_eq!(filter.read(&mut chunk).unwrap(), 2);
        assert!(!filter.sys().has_error());
        assert_eq!(filter.read(&mut chunk).unwrap(), 2);
        assert_eq!(
            filter.host().inner.error_logs,
            vec![
                "Failed to record data (begin)".to_string(),
                "Failed to record data (end)".to_string(),
            ]
        );
        assert_eq!(&*sink.bytes.lock().unwrap(), b"CCDD");

        // Close automatically stops active recording.
        let (_u, host) = filter.close().unwrap();
        assert_eq!(host.inner.debug_logs.last().map(String::as_str), Some("Recording completed"));
    }

    #[test]
    fn start_falls_back_to_download_dir_and_errors_when_no_dir_or_open_fails() {
        let sink = SharedSink::new();
        let mut host = MockHost::new(sink.clone());
        host.inner.input_record_path_var = Some(String::new());
        let mut filter = RecordStreamFilter::open(MockStream::new(vec![1, 2, 3]), host);

        filter
            .control(StreamControl::SetRecordState {
                active: true,
                dir_path: None,
                extension: Some("mkv"),
            })
            .unwrap();
        let active = filter.sys().active_file().unwrap().to_path_buf();
        assert!(active.starts_with(Path::new("/downloads")));
        assert_eq!(active.extension().and_then(|e| e.to_str()), Some("mkv"));
        filter.close().unwrap();

        // Missing both input-record-path and download dir returns NoMem (VLC_ENOMEM).
        let mut host_no_dir = MockHost::new(sink.clone());
        host_no_dir.inner.input_record_path_var = None;
        host_no_dir.inner.user_download_dir = None;
        let mut filter_no_dir = RecordStreamFilter::open(MockStream::new(vec![]), host_no_dir);
        let err = filter_no_dir
            .control(StreamControl::SetRecordState {
                active: true,
                dir_path: None,
                extension: None,
            })
            .unwrap_err();
        assert_eq!(err, VlcError::NoMem);

        // Open failure returns Generic (VLC_EGENERIC).
        let mut host_open_err = MockHost::new(sink);
        host_open_err.open_should_fail = true;
        let mut filter_open_err = RecordStreamFilter::open(MockStream::new(vec![]), host_open_err);
        let err = filter_open_err
            .control(StreamControl::SetRecordState {
                active: true,
                dir_path: Some("/out"),
                extension: None,
            })
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
