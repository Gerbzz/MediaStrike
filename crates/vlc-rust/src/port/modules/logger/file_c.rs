//! Pure-Rust port of `videolan/vlc` `modules/logger/file.c`.
//!
//! File logger plugin supporting plain UTF-8 text (`vlc-log.txt`) and HTML
//! (`vlc-log.html`) log output with verbosity filtering, line buffering, and
//! thread-safe serialized writes.
//!
//! Upstream provenance:
//! - Source: `modules/logger/file.c` (Authors: Samuel Hocevar, Rémi Denis-Courmont)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per `videolan/vlc` upstream)

use std::fs::{File, OpenOptions};
use std::io::{LineWriter, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::prelude::*;

/// Message type suffix labels (`msg_type[4][9]` in `modules/logger/file.c`).
pub const MSG_TYPE: [&str; 4] = ["", " error", " warning", " debug"];

/// Default filename for plain-text logs (`TEXT_FILENAME`).
pub const TEXT_FILENAME: &str = "vlc-log.txt";

/// UTF-8 BOM and header line written when opening a plain-text log (`TEXT_HEADER`).
pub const TEXT_HEADER: &str = "\u{FEFF}-- logger module started --\n";

/// Footer line written when closing a plain-text log (`TEXT_FOOTER`).
pub const TEXT_FOOTER: &str = "-- logger module stopped --\n";

/// Default filename for HTML logs (`HTML_FILENAME`).
pub const HTML_FILENAME: &str = "vlc-log.html";

/// HTML document header written when opening an HTML log (`HTML_HEADER`).
pub const HTML_HEADER: &str = concat!(
    "<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\"\n",
    "  \"http://www.w3.org/TR/html4/strict.dtd\">\n",
    "<html>\n",
    "  <head>\n",
    "    <title>vlc log</title>\n",
    "    <meta http-equiv=\"Content-Type\" content=\"text/html; charset=UTF-8\">\n",
    "  </head>\n",
    "  <body style=\"background-color: #000000; color: #aaaaaa;\">\n",
    "    <pre>\n",
    "      <strong>-- logger module started --</strong>\n",
);

/// HTML document footer written when closing an HTML log (`HTML_FOOTER`).
pub const HTML_FOOTER: &str = concat!(
    "      <strong>-- logger module stopped --</strong>\n",
    "    </pre>\n",
    "  </body>\n",
    "</html>\n",
);

/// Per-severity RGB hex colors for HTML log spans (`color[4]` in `LogHtml`).
pub const HTML_COLORS: [u32; 4] = [0xffffff, 0xff6666, 0xffff66, 0xaaaaaa];

/// Supported `"logmode"` option values (`mode_list`).
pub const MODE_LIST: [&str; 2] = ["text", "html"];

/// Display labels for `"logmode"` option values (`mode_list_text`).
pub const MODE_LIST_TEXT: [&str; 2] = ["Text", "HTML"];

/// Supported `"log-verbose"` integer option values (`verbosity_values`).
pub const VERBOSITY_VALUES: [i32; 5] = [
    -1,
    VlcMsgType::Info as i32,
    VlcMsgType::Err as i32,
    VlcMsgType::Warn as i32,
    VlcMsgType::Dbg as i32,
];

/// Display labels for `"log-verbose"` option values (`verbosity_text`).
pub const VERBOSITY_TEXT: [&str; 5] = ["Default", "Info", "Error", "Warning", "Debug"];

/// Module descriptor metadata from `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_CAPABILITY: &str = "logger";
pub const MODULE_SCORE: i32 = 15;
pub const MODULE_SHORTNAME: &str = "Logger";
pub const MODULE_DESCRIPTION: &str = "File logger";

pub const FILE_LOG_TEXT: &str = "Log to file";
pub const FILE_LOG_LONGTEXT: &str = "Log all VLC messages to a text file.";
pub const LOGFILE_NAME_TEXT: &str = "Log filename";
pub const LOGFILE_NAME_LONGTEXT: &str = "Specify the log filename.";
pub const LOGMODE_TEXT: &str = "Log format";
pub const LOGMODE_LONGTEXT: &str = "Specify the logging format.";
pub const LOGVERBOSE_TEXT: &str = "Verbosity";
pub const LOGVERBOSE_LONGTEXT: &str =
    "Select the logging verbosity or default to use the same verbosity given by --verbose.";

/// Message severity levels (`enum vlc_log_type` in `vlc_messages.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum VlcMsgType {
    /// Important information (`VLC_MSG_INFO = 0`).
    Info = 0,
    /// Error (`VLC_MSG_ERR = 1`).
    Err = 1,
    /// Warning (`VLC_MSG_WARN = 2`).
    Warn = 2,
    /// Debug (`VLC_MSG_DBG = 3`).
    Dbg = 3,
}

impl VlcMsgType {
    /// Converts a raw integer message level to `VlcMsgType`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Info),
            1 => Some(Self::Err),
            2 => Some(Self::Warn),
            3 => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the `0..=3` table index for `MSG_TYPE` and `HTML_COLORS`.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Returns the suffix string appended after the module name.
    pub const fn suffix(self) -> &'static str {
        MSG_TYPE[self.as_index()]
    }

    /// Returns the 24-bit RGB color used by `LogHtml`.
    pub const fn html_color(self) -> u32 {
        HTML_COLORS[self.as_index()]
    }
}

/// Output format selected by `"logmode"`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogMode {
    #[default]
    Text,
    Html,
}

impl LogMode {
    /// Parses `"text"` or `"html"` (`Open` in `modules/logger/file.c`).
    ///
    /// Invalid values default to `LogMode::Text` and return an explanatory
    /// warning message matching `msg_Warn(obj, "invalid log mode \"%s\"", mode)`.
    pub fn from_option_str(mode: &str) -> (Self, Option<String>) {
        match mode {
            "text" => (Self::Text, None),
            "html" => (Self::Html, None),
            other => (Self::Text, Some(format!("invalid log mode \"{other}\""))),
        }
    }

    /// Default filename associated with this format.
    pub const fn default_filename(self) -> &'static str {
        match self {
            Self::Text => TEXT_FILENAME,
            Self::Html => HTML_FILENAME,
        }
    }

    /// Header text written immediately after opening the stream.
    pub const fn header(self) -> &'static str {
        match self {
            Self::Text => TEXT_HEADER,
            Self::Html => HTML_HEADER,
        }
    }

    /// Footer text written when closing the logger.
    pub const fn footer(self) -> &'static str {
        match self {
            Self::Text => TEXT_FOOTER,
            Self::Html => HTML_FOOTER,
        }
    }
}

/// Metadata attached to a log entry (`vlc_log_t` in `vlc_messages.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLogMeta {
    pub object_id: usize,
    pub object_type: String,
    pub module: String,
    pub header: Option<String>,
    pub file: Option<String>,
    pub line: i32,
    pub func: Option<String>,
    pub tid: u64,
}

impl VlcLogMeta {
    /// Creates metadata for an emitting module name.
    pub fn new(module: impl Into<String>) -> Self {
        Self {
            module: module.into(),
            line: -1,
            ..Self::default()
        }
    }
}

/// Inherited configuration options read by `Open` in `modules/logger/file.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileLoggerConfig {
    /// `"file-logging"` (default: `false`).
    pub file_logging: bool,
    /// `"logfile"` (default: `None`).
    pub logfile: Option<PathBuf>,
    /// `"logmode"` (default: `"text"`).
    pub logmode: String,
    /// `"log-verbose"` (default: `-1`, meaning inherit `"verbose"`).
    pub log_verbose: i32,
    /// `"verbose"` fallback when `log_verbose == -1` (default: `0`).
    pub verbose: i32,
    /// Optional user home directory used on Apple targets for `~/Library/Logs/<filename>`.
    pub home_dir: Option<PathBuf>,
}

impl Default for FileLoggerConfig {
    fn default() -> Self {
        Self {
            file_logging: false,
            logfile: None,
            logmode: "text".to_string(),
            log_verbose: -1,
            verbose: 0,
            home_dir: None,
        }
    }
}

impl FileLoggerConfig {
    /// Applies a typed VLC configuration variable (`var_Inherit*` equivalents).
    pub fn apply_option(&mut self, name: &str, value: &VlcValue) -> VlcResult<()> {
        match (name, value) {
            ("file-logging", VlcValue::Bool(v)) => self.file_logging = *v,
            ("logfile", VlcValue::String(v)) => {
                self.logfile = if v.is_empty() { None } else { Some(PathBuf::from(v)) };
            }
            ("logfile", VlcValue::Void) => self.logfile = None,
            ("logmode", VlcValue::String(v)) => self.logmode = v.clone(),
            ("log-verbose", VlcValue::Int(v)) => {
                self.log_verbose = i32::try_from(*v)
                    .map_err(|_| VlcError::InvalidArg("log-verbose out of i32 range".into()))?;
            }
            ("verbose", VlcValue::Int(v)) => {
                self.verbose = i32::try_from(*v)
                    .map_err(|_| VlcError::InvalidArg("verbose out of i32 range".into()))?;
            }
            (
                "file-logging" | "logfile" | "logmode" | "log-verbose" | "verbose",
                _,
            ) => return Err(VlcError::BadVar),
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }

    /// Computes the effective verbosity threshold (`verbosity + VLC_MSG_ERR`),
    /// returning `None` when file logging is disabled or verbosity is negative.
    pub fn effective_verbosity(&self) -> Option<i32> {
        if !self.file_logging {
            return None;
        }
        let verbosity = if self.log_verbose == -1 {
            self.verbose
        } else {
            self.log_verbose
        };
        if verbosity < 0 {
            return None;
        }
        Some(verbosity.saturating_add(VlcMsgType::Err as i32))
    }

    /// Resolves `"logmode"` to a `LogMode` plus an optional warning message.
    pub fn resolve_mode(&self) -> (LogMode, Option<String>) {
        LogMode::from_option_str(&self.logmode)
    }

    /// Resolves the output file path matching `Open` (including Apple `Library/Logs`).
    pub fn resolve_log_path(&self, mode: LogMode, is_apple: bool) -> PathBuf {
        if let Some(path) = &self.logfile {
            return path.clone();
        }
        let filename = mode.default_filename();
        if is_apple {
            if let Some(home) = &self.home_dir {
                return home.join("Library").join("Logs").join(filename);
            }
        }
        PathBuf::from(filename)
    }
}

struct FileLoggerState<W: Write> {
    writer: Option<W>,
    mode: LogMode,
    footer: &'static str,
    verbosity: i32,
}

fn finish_locked<W: Write>(state: &mut FileLoggerState<W>) -> VlcResult<Option<W>> {
    let Some(mut writer) = state.writer.take() else {
        return Ok(None);
    };
    writer
        .write_all(state.footer.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;
    writer.flush().map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(Some(writer))
}

/// Thread-safe file logger instance corresponding to `vlc_logger_sys_t` +
/// `vlc_logger_operations` (`text_ops` / `html_ops`).
pub struct FileLogger<W: Write = LineWriter<File>> {
    state: Mutex<FileLoggerState<W>>,
    mode: LogMode,
    verbosity: i32,
    path: Option<PathBuf>,
}

/// Result of attempting to open the file logger (`Open` in `modules/logger/file.c`).
#[derive(Debug)]
pub struct OpenOutcome<W: Write = LineWriter<File>> {
    /// Opened logger, or `None` when disabled (`!file-logging` or `verbosity < 0`).
    pub logger: Option<FileLogger<W>>,
    /// Diagnostic warnings emitted while parsing configuration (e.g. invalid `logmode`).
    pub warnings: Vec<String>,
}

impl FileLogger<LineWriter<File>> {
    /// Opens the configured log file in append mode with line buffering (`Open`).
    ///
    /// Returns `Ok(None)` when `"file-logging"` is false or effective verbosity is `< 0`.
    pub fn open(config: &FileLoggerConfig) -> VlcResult<Option<Self>> {
        Ok(Self::open_with_diagnostics(config)?.logger)
    }

    /// Opens the configured log file and also collects any non-fatal config warnings.
    pub fn open_with_diagnostics(config: &FileLoggerConfig) -> VlcResult<OpenOutcome<LineWriter<File>>> {
        let Some(verbosity) = config.effective_verbosity() else {
            return Ok(OpenOutcome {
                logger: None,
                warnings: Vec::new(),
            });
        };

        let (mode, warning) = config.resolve_mode();
        let mut warnings = Vec::new();
        if let Some(w) = warning {
            warnings.push(w);
        }

        let is_apple = cfg!(target_vendor = "apple");
        let path = config.resolve_log_path(mode, is_apple);

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| {
                VlcError::Io(format!(
                    "error opening log file `{}': {e}",
                    path.display()
                ))
            })?;

        let writer = LineWriter::new(file);
        let mut logger = Self::from_writer(writer, mode, verbosity)?;
        logger.path = Some(path);

        Ok(OpenOutcome {
            logger: Some(logger),
            warnings,
        })
    }
}

impl<W: Write> FileLogger<W> {
    /// Wraps an arbitrary `Write` sink, writes the format header, and initializes state.
    pub fn from_writer(mut writer: W, mode: LogMode, verbosity: i32) -> VlcResult<Self> {
        writer
            .write_all(mode.header().as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))?;
        writer.flush().map_err(|e| VlcError::Io(e.to_string()))?;

        Ok(Self {
            state: Mutex::new(FileLoggerState {
                writer: Some(writer),
                mode,
                footer: mode.footer(),
                verbosity,
            }),
            mode,
            verbosity,
            path: None,
        })
    }

    /// Configured output mode (`LogMode::Text` or `LogMode::Html`).
    pub const fn mode(&self) -> LogMode {
        self.mode
    }

    /// Effective verbosity threshold (`verbosity + VLC_MSG_ERR`).
    pub const fn verbosity(&self) -> i32 {
        self.verbosity
    }

    /// Footer string written when this logger closes.
    pub const fn footer(&self) -> &'static str {
        self.mode.footer()
    }

    /// Log file path if opened via [`FileLogger::open`].
    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    /// Logs a formatted message (`LogText` / `LogHtml`).
    ///
    /// Returns `Ok(false)` when suppressed by verbosity (`sys->verbosity < type`),
    /// or `Ok(true)` when written and flushed.
    pub fn log(&self, msg_type: VlcMsgType, meta: &VlcLogMeta, message: &str) -> VlcResult<bool> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("logger mutex poisoned".to_string()))?;

        if state.verbosity < (msg_type as i32) {
            return Ok(false);
        }

        let mode = state.mode;
        let Some(writer) = state.writer.as_mut() else {
            return Err(VlcError::Generic("logger already closed".to_string()));
        };

        let idx = msg_type.as_index();
        match mode {
            LogMode::Text => {
                writeln!(writer, "{}{}: {}", meta.module, MSG_TYPE[idx], message)
                    .map_err(|e| VlcError::Io(e.to_string()))?;
            }
            LogMode::Html => {
                writeln!(
                    writer,
                    "{}{}: <span style=\"color: #{:06x}\">{}</span>",
                    meta.module, MSG_TYPE[idx], HTML_COLORS[idx], message
                )
                .map_err(|e| VlcError::Io(e.to_string()))?;
            }
        }
        writer.flush().map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(true)
    }

    /// Writes the footer, flushes, and closes the underlying stream (`Close`).
    pub fn close(self) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("logger mutex poisoned".to_string()))?;
        let _ = finish_locked(&mut state)?;
        Ok(())
    }

    /// Writes the footer, flushes, and returns the underlying writer.
    pub fn into_inner(self) -> VlcResult<W> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("logger mutex poisoned".to_string()))?;
        finish_locked(&mut state)?
            .ok_or_else(|| VlcError::Generic("logger already closed".to_string()))
    }
}

impl<W: Write> Drop for FileLogger<W> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            let _ = finish_locked(&mut state);
        }
    }
}

impl<W: Write> std::fmt::Debug for FileLogger<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileLogger")
            .field("mode", &self.mode)
            .field("verbosity", &self.verbosity)
            .field("path", &self.path)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_logger_writes_bom_header_messages_and_footer() {
        let buf = Vec::<u8>::new();
        // verbose = 1 => effective verbosity = 1 + VLC_MSG_ERR(1) = 2 (Info, Err, Warn; filters Dbg).
        let mut config = FileLoggerConfig {
            file_logging: true,
            verbose: 1,
            ..FileLoggerConfig::default()
        };
        config
            .apply_option("logmode", &VlcValue::String("text".to_string()))
            .expect("valid logmode");
        let verbosity = config.effective_verbosity().expect("enabled");
        assert_eq!(verbosity, 2);

        let logger = FileLogger::from_writer(buf, LogMode::Text, verbosity).expect("create logger");
        let meta = VlcLogMeta::new("main");

        assert!(logger.log(VlcMsgType::Info, &meta, "started").expect("info"));
        assert!(logger.log(VlcMsgType::Err, &meta, "boom").expect("err"));
        assert!(logger.log(VlcMsgType::Warn, &meta, "careful").expect("warn"));
        assert!(!logger.log(VlcMsgType::Dbg, &meta, "hidden").expect("dbg filtered"));

        let out = logger.into_inner().expect("close");
        assert_eq!(&out[..3], &[0xEF, 0xBB, 0xBF]);
        let text = String::from_utf8(out).expect("valid utf-8");
        assert_eq!(
            text,
            concat!(
                "\u{FEFF}-- logger module started --\n",
                "main: started\n",
                "main error: boom\n",
                "main warning: careful\n",
                "-- logger module stopped --\n",
            )
        );
    }

    #[test]
    fn html_logger_formats_colors_and_tags() {
        let logger = FileLogger::from_writer(Vec::<u8>::new(), LogMode::Html, 3).expect("create");
        let meta = VlcLogMeta::new("core");

        assert!(logger.log(VlcMsgType::Info, &meta, "hello").expect("info"));
        assert!(logger.log(VlcMsgType::Err, &meta, "failed").expect("err"));
        assert!(logger.log(VlcMsgType::Warn, &meta, "slow").expect("warn"));
        assert!(logger.log(VlcMsgType::Dbg, &meta, "trace").expect("dbg"));

        let out = String::from_utf8(logger.into_inner().expect("close")).expect("utf-8");
        assert!(out.starts_with(HTML_HEADER));
        assert!(out.contains("core: <span style=\"color: #ffffff\">hello</span>\n"));
        assert!(out.contains("core error: <span style=\"color: #ff6666\">failed</span>\n"));
        assert!(out.contains("core warning: <span style=\"color: #ffff66\">slow</span>\n"));
        assert!(out.contains("core debug: <span style=\"color: #aaaaaa\">trace</span>\n"));
        assert!(out.ends_with(HTML_FOOTER));
    }

    #[test]
    fn config_verbosity_mode_and_apple_path_resolution() {
        let mut config = FileLoggerConfig::default();
        assert_eq!(config.effective_verbosity(), None);

        config.file_logging = true;
        config.verbose = -1;
        assert_eq!(config.effective_verbosity(), None);

        config.verbose = 2;
        assert_eq!(config.effective_verbosity(), Some(3));

        config.log_verbose = 0;
        assert_eq!(config.effective_verbosity(), Some(1));

        config.logmode = "xml".to_string();
        let (mode, warn) = config.resolve_mode();
        assert_eq!(mode, LogMode::Text);
        assert_eq!(warn.as_deref(), Some("invalid log mode \"xml\""));

        config.home_dir = Some(PathBuf::from("/Users/alice"));
        assert_eq!(
            config.resolve_log_path(LogMode::Html, true),
            PathBuf::from("/Users/alice/Library/Logs/vlc-log.html")
        );
        assert_eq!(
            config.resolve_log_path(LogMode::Html, false),
            PathBuf::from("vlc-log.html")
        );

        config.logfile = Some(PathBuf::from("/tmp/custom.log"));
        assert_eq!(
            config.resolve_log_path(LogMode::Html, true),
            PathBuf::from("/tmp/custom.log")
        );
    }

    #[test]
    fn open_returns_none_when_disabled_and_writes_file_when_enabled() {
        let disabled = FileLoggerConfig::default();
        assert!(FileLogger::open(&disabled).expect("open disabled").is_none());

        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let log_path = std::env::temp_dir().join(format!(
            "vlc_rust_file_c_test_{}_{}.log",
            std::process::id(),
            unique
        ));
        let _ = std::fs::remove_file(&log_path);

        let config = FileLoggerConfig {
            file_logging: true,
            logfile: Some(log_path.clone()),
            logmode: "text".to_string(),
            log_verbose: 0,
            verbose: 0,
            home_dir: None,
        };
        let logger = FileLogger::open(&config)
            .expect("open file")
            .expect("logger active");
        let meta = VlcLogMeta::new("file_test");
        assert!(logger.log(VlcMsgType::Err, &meta, "sample").expect("log err"));
        logger.close().expect("close file");

        let written = std::fs::read_to_string(&log_path).expect("read written log");
        let _ = std::fs::remove_file(&log_path);

        assert_eq!(
            written,
            concat!(
                "\u{FEFF}-- logger module started --\n",
                "file_test error: sample\n",
                "-- logger module stopped --\n",
            )
        );
    }
}
