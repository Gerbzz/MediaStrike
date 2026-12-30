//! Pure-Rust port of `videolan/vlc` `modules/logger/json.c` (JSON tracer plugin).
//!
//! Upstream provenance:
//! - Source: `modules/logger/json.c` (Copyright © 2021 Videolabs, Author: Nicolas Le Quec)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::prelude::*;

/// Default JSON tracer output filename (`JSON_FILENAME` in `json.c`).
pub const JSON_FILENAME: &str = "vlc-log.json";

/// Module option key for overriding the log file path.
pub const OPTION_JSON_TRACER_FILE: &str = "json-tracer-file";

/// Module metadata mirroring `vlc_module_begin()` in `json.c`.
pub const MODULE_SHORTNAME: &str = "Tracer";
pub const MODULE_DESCRIPTION: &str = "JSON tracer";
pub const MODULE_CAPABILITY: &str = "tracer";
pub const MODULE_SCORE: i32 = 0;
pub const LOGFILE_NAME_TEXT: &str = "Log filename";
pub const LOGFILE_NAME_LONGTEXT: &str = "Specify the log filename.";

/// Converts a `VlcTick` (microseconds at `CLOCK_FREQ`) to nanoseconds (`TIME_FROM_TICK`).
#[inline]
pub const fn time_from_tick(ts: VlcTick) -> i64 {
    ts.saturating_mul(1_000_000_000 / CLOCK_FREQ)
}

/// Value variants supported by a `vlc_tracer_entry` (`enum vlc_tracer_value`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcTracerValue {
    /// Unsigned 64-bit integer (`VLC_TRACER_UINT`).
    Uint(u64),
    /// Signed 64-bit integer (`VLC_TRACER_INT`).
    Int(i64),
    /// 64-bit floating-point number (`VLC_TRACER_DOUBLE`).
    Double(f64),
    /// UTF-8 string value (`VLC_TRACER_STRING`).
    String(String),
    /// Raw byte string (`VLC_TRACER_STRING` when validating potentially non-UTF-8 input).
    Bytes(Vec<u8>),
}

impl From<u64> for VlcTracerValue {
    fn from(v: u64) -> Self {
        Self::Uint(v)
    }
}

impl From<i64> for VlcTracerValue {
    fn from(v: i64) -> Self {
        Self::Int(v)
    }
}

impl From<f64> for VlcTracerValue {
    fn from(v: f64) -> Self {
        Self::Double(v)
    }
}

impl From<&str> for VlcTracerValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_owned())
    }
}

impl From<String> for VlcTracerValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

/// A single key/value entry inside a trace record (`struct vlc_tracer_entry`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcTracerEntry {
    pub key: String,
    pub value: VlcTracerValue,
}

impl VlcTracerEntry {
    pub fn new(key: impl Into<String>, value: impl Into<VlcTracerValue>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// Trace record passed to the tracer (`struct vlc_tracer_trace`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcTracerTrace {
    pub entries: Vec<VlcTracerEntry>,
}

impl VlcTracerTrace {
    pub fn new(entries: Vec<VlcTracerEntry>) -> Self {
        Self { entries }
    }
}

/// Configuration for opening the JSON tracer (`var_InheritString(obj, "json-tracer-file")`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JsonTracerConfig {
    pub tracer_file: Option<PathBuf>,
}

impl JsonTracerConfig {
    /// Resolves the output file path, matching `Open()` in `json.c`.
    ///
    /// On macOS (`target_os = "macos"`), falls back to `$HOME/Library/Logs/vlc-log.json`
    /// if `tracer_file` is unset and `HOME` is defined; otherwise defaults to `vlc-log.json`.
    pub fn resolve_path(&self) -> PathBuf {
        if let Some(ref p) = self.tracer_file {
            return p.clone();
        }
        #[cfg(target_os = "macos")]
        if let Some(home) = std::env::var_os("HOME") {
            let mut path = PathBuf::from(home);
            path.push("Library");
            path.push("Logs");
            path.push(JSON_FILENAME);
            return path;
        }
        PathBuf::from(JSON_FILENAME)
    }
}

/// Writes a Unicode scalar value as `\uxxxx` (BMP) or a UTF-16 surrogate pair
/// `\uxxxx\uxxxx` (supplementary planes), matching `PrintUTF8Char`.
pub fn print_utf8_char<W: Write>(stream: &mut W, ch: char) -> io::Result<()> {
    let code = ch as u32;
    if code < 0x10000 {
        write!(stream, "\\u{code:04x}")
    } else {
        let adjusted = code - 0x10000;
        let high = 0xD800u16 | ((adjusted >> 10) as u16);
        let low = 0xDC00u16 | ((adjusted & 0x3FF) as u16);
        write!(stream, "\\u{high:04x}\\u{low:04x}")
    }
}

/// Formats and writes a JSON-escaped string from raw bytes, writing `"invalid string"`
/// if `bytes` is not valid UTF-8, matching `JsonPrintString`.
pub fn json_print_bytes<W: Write>(stream: &mut W, bytes: &[u8]) -> io::Result<()> {
    let Ok(s) = std::str::from_utf8(bytes) else {
        return stream.write_all(b"\"invalid string\"");
    };
    json_print_str(stream, s)
}

/// Formats and writes a JSON-escaped UTF-8 string, matching `JsonPrintString`.
pub fn json_print_str<W: Write>(stream: &mut W, s: &str) -> io::Result<()> {
    stream.write_all(b"\"")?;
    for ch in s.chars() {
        match ch {
            '/' => stream.write_all(b"\\/")?,
            '\x08' => stream.write_all(b"\\b")?,
            '\x0c' => stream.write_all(b"\\f")?,
            '\n' => stream.write_all(b"\\n")?,
            '\r' => stream.write_all(b"\\r")?,
            '\t' => stream.write_all(b"\\t")?,
            '\\' => stream.write_all(b"\\\\")?,
            '"' => stream.write_all(b"\\\"")?,
            c if (c as u32) <= 0x1F || (c as u32) == 0x7F => {
                write!(stream, "\\u{:04x}", c as u32)?;
            }
            c if (c as u32) < 0x80 => {
                stream.write_all(&[c as u8])?;
            }
            c => {
                print_utf8_char(stream, c)?;
            }
        }
    }
    stream.write_all(b"\"")
}

/// Formats a `f64` using C-locale `%le` scientific notation (6 fractional digits,
/// signed exponent with at least 2 digits).
pub fn format_c_le(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    let rust_exp = format!("{value:.6e}");
    if let Some((mantissa, exp_str)) = rust_exp.split_once('e') {
        if let Ok(exp) = exp_str.parse::<i32>() {
            return format!("{mantissa}e{exp:+03}");
        }
    }
    rust_exp
}

/// Writes `"key": "value"` for a signed 64-bit integer (`JsonPrintKeyValueNumber`).
pub fn json_print_key_value_number<W: Write>(
    stream: &mut W,
    key: &str,
    value: i64,
) -> io::Result<()> {
    json_print_str(stream, key)?;
    write!(stream, ": \"{value}\"")
}

/// Writes `"key": "value"` for an unsigned 64-bit integer (`JsonPrintKeyValueUnsigned`).
pub fn json_print_key_value_unsigned<W: Write>(
    stream: &mut W,
    key: &str,
    value: u64,
) -> io::Result<()> {
    json_print_str(stream, key)?;
    write!(stream, ": \"{value}\"")
}

/// Writes `"key": "<%le>"` for a floating-point number (`JsonPrintKeyValueNumberFromDouble`).
pub fn json_print_key_value_double<W: Write>(
    stream: &mut W,
    key: &str,
    value: f64,
) -> io::Result<()> {
    json_print_str(stream, key)?;
    let formatted = format_c_le(value);
    write!(stream, ": \"{formatted}\"")
}

/// Writes `"key": "value"` for a string label (`JsonPrintKeyValueLabel`).
pub fn json_print_key_value_label<W: Write>(
    stream: &mut W,
    key: &str,
    value: &[u8],
) -> io::Result<()> {
    json_print_str(stream, key)?;
    stream.write_all(b": ")?;
    json_print_bytes(stream, value)
}

/// Starts a JSON object or named object section (`JsonStartObjectSection`).
pub fn json_start_object_section<W: Write>(stream: &mut W, name: Option<&str>) -> io::Result<()> {
    match name {
        Some(n) => write!(stream, "\"{n}\": {{"),
        None => stream.write_all(b"{"),
    }
}

/// Ends a JSON object section (`JsonEndObjectSection`).
pub fn json_end_object_section<W: Write>(stream: &mut W) -> io::Result<()> {
    stream.write_all(b"}")
}

/// Writes a single NDJSON trace record to `stream`, matching `TraceJson` in `json.c`.
pub fn write_trace_json<W: Write>(
    stream: &mut W,
    ts: VlcTick,
    trace: &VlcTracerTrace,
) -> io::Result<()> {
    json_start_object_section(stream, None)?;
    json_print_key_value_number(stream, "Timestamp", time_from_tick(ts))?;
    stream.write_all(b",")?;

    json_start_object_section(stream, Some("Body"))?;
    for (idx, entry) in trace.entries.iter().enumerate() {
        if idx > 0 {
            stream.write_all(b",")?;
        }
        match &entry.value {
            VlcTracerValue::Uint(v) => json_print_key_value_unsigned(stream, &entry.key, *v)?,
            VlcTracerValue::Int(v) => json_print_key_value_number(stream, &entry.key, *v)?,
            VlcTracerValue::Double(v) => json_print_key_value_double(stream, &entry.key, *v)?,
            VlcTracerValue::String(s) => {
                json_print_key_value_label(stream, &entry.key, s.as_bytes())?
            }
            VlcTracerValue::Bytes(b) => json_print_key_value_label(stream, &entry.key, b)?,
        }
    }
    json_end_object_section(stream)?;
    json_end_object_section(stream)?;
    stream.write_all(b"\n")?;
    stream.flush()
}

/// Thread-safe JSON tracer state (`vlc_tracer_sys_t` + `flockfile`/`funlockfile`).
#[derive(Debug)]
pub struct JsonTracer<W: Write> {
    stream: Mutex<W>,
}

impl<W: Write> JsonTracer<W> {
    /// Creates a `JsonTracer` wrapping an existing `Write` stream.
    pub fn from_writer(writer: W) -> Self {
        Self {
            stream: Mutex::new(writer),
        }
    }

    /// Emits a trace record as one JSON line and flushes the stream (`TraceJson`).
    pub fn trace(&self, ts: VlcTick, trace: &VlcTracerTrace) -> VlcResult<()> {
        let mut guard = self
            .stream
            .lock()
            .map_err(|_| VlcError::Generic("json tracer mutex poisoned".to_owned()))?;
        write_trace_json(&mut *guard, ts, trace).map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Flushes the underlying writer.
    pub fn flush(&self) -> VlcResult<()> {
        let mut guard = self
            .stream
            .lock()
            .map_err(|_| VlcError::Generic("json tracer mutex poisoned".to_owned()))?;
        guard.flush().map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Consumes the tracer and returns the inner writer (`Close` equivalent).
    pub fn into_inner(self) -> VlcResult<W> {
        self.stream
            .into_inner()
            .map_err(|_| VlcError::Generic("json tracer mutex poisoned".to_owned()))
    }
}

impl JsonTracer<BufWriter<File>> {
    /// Opens (or appends to) the configured JSON trace log file (`Open` in `json.c`).
    pub fn open(config: &JsonTracerConfig) -> VlcResult<Self> {
        let path = config.resolve_path();
        Self::open_path(&path)
    }

    /// Opens (or appends to) a specific log file path.
    pub fn open_path(path: impl AsRef<Path>) -> VlcResult<Self> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.as_ref())
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(Self::from_writer(BufWriter::new(file)))
    }

    /// Flushes and closes the tracer file (`Close` in `json.c`).
    pub fn close(self) -> VlcResult<()> {
        let mut writer = self.into_inner()?;
        writer.flush().map_err(|e| VlcError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_string_escaping_and_utf8_surrogates() {
        let mut buf = Vec::new();
        json_print_str(&mut buf, "a/b\x08\x0c\n\r\t\\\"é😀\x1f\x7f").unwrap();
        let out = String::from_utf8(buf).unwrap();
        assert_eq!(
            out,
            "\"a\\/b\\b\\f\\n\\r\\t\\\\\\\"\\u00e9\\ud83d\\ude00\\u001f\\u007f\""
        );
    }

    #[test]
    fn invalid_utf8_writes_invalid_string_literal() {
        let mut buf = Vec::new();
        json_print_bytes(&mut buf, &[0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(buf, b"\"invalid string\"");
    }

    #[test]
    fn trace_json_formats_all_entry_variants() {
        let tracer = JsonTracer::from_writer(Vec::<u8>::new());
        let trace = VlcTracerTrace::new(vec![
            VlcTracerEntry::new("u", VlcTracerValue::Uint(42)),
            VlcTracerEntry::new("i", VlcTracerValue::Int(-7)),
            VlcTracerEntry::new("d", VlcTracerValue::Double(1.5)),
            VlcTracerEntry::new("s", VlcTracerValue::String("ok/1".to_owned())),
            VlcTracerEntry::new("bad", VlcTracerValue::Bytes(vec![0x80])),
        ]);
        tracer.trace(1_234, &trace).unwrap();
        let bytes = tracer.into_inner().unwrap();
        let line = String::from_utf8(bytes).unwrap();
        assert_eq!(
            line,
            "{\"Timestamp\": \"1234000\",\"Body\": {\"u\": \"42\",\"i\": \"-7\",\"d\": \"1.500000e+00\",\"s\": \"ok\\/1\",\"bad\": \"invalid string\"}}\n"
        );
    }

    #[test]
    fn config_resolve_path_uses_explicit_or_default() {
        let custom = JsonTracerConfig {
            tracer_file: Some(PathBuf::from("custom-trace.json")),
        };
        assert_eq!(custom.resolve_path(), PathBuf::from("custom-trace.json"));

        let default_cfg = JsonTracerConfig::default();
        let resolved = default_cfg.resolve_path();
        assert!(resolved.ends_with(JSON_FILENAME));
    }

    #[test]
    fn format_c_le_matches_c_scientific_notation() {
        assert_eq!(format_c_le(0.0), "0.000000e+00");
        assert_eq!(format_c_le(-0.025), "-2.500000e-02");
        assert_eq!(format_c_le(f64::NAN), "nan");
        assert_eq!(format_c_le(f64::INFINITY), "inf");
        assert_eq!(format_c_le(f64::NEG_INFINITY), "-inf");
    }
}
