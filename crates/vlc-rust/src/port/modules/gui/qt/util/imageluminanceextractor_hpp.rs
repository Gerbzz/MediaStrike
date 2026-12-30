//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/imageluminanceextractor.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/imageluminanceextractor.hpp`
//! - Copyright (C) 2021 the VideoLAN team
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Provides [`ImageLuminanceExtractor`], [`LuminanceCalculator`], [`AsyncTask`],
//! [`TaskHandle`], and [`Status`] for asynchronous/deferred average-luminance
//! extraction from local image sources without requiring Qt/QML runtime bindings.

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Maximum scaled width/height used when sampling images for luminance.
/// Matches `QImage(path).scaled(128, 128, Qt::KeepAspectRatio)`.
pub const LUMINANCE_MAX_DIMENSION: u32 = 128;

/// Extraction status code matching `ImageLuminanceExtractor::Status`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Status {
    /// Indicates luminance extraction failed (`Status::FAILED = -1`).
    Failed = -1,
}

impl Status {
    /// Upstream C++ constant alias (`ImageLuminanceExtractor::FAILED`).
    pub const FAILED: i32 = Self::Failed as i32;
}

/// Pure-Rust representation of Qt's `QUrl` for image source tracking.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct ImageUrl(String);

/// Type alias preserving the upstream `QUrl` identifier in pure Rust.
pub type QUrl = ImageUrl;

impl ImageUrl {
    /// Creates a new [`ImageUrl`] from any string-like URL or path.
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    /// Creates a `file://` URL from a local filesystem path.
    pub fn from_local_file(path: impl AsRef<Path>) -> Self {
        let s = path.as_ref().to_string_lossy().replace('\\', "/");
        if s.starts_with("file://") {
            Self(s)
        } else if s.starts_with('/') {
            Self(format!("file://{s}"))
        } else {
            Self(format!("file:///{s}"))
        }
    }

    /// Returns the raw URL string (`QUrl::toString()`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if the URL is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns `true` when this URL refers to a local filesystem path
    /// (`QUrl::isLocalFile()`).
    pub fn is_local_file(&self) -> bool {
        if self.0.is_empty() {
            return false;
        }
        if self.0.starts_with("file://") {
            return true;
        }
        // Treat bare filesystem paths (including Windows drive paths `C:\...`)
        // without a URI scheme as local files, excluding `qrc:///` and remote schemes.
        !self.has_uri_scheme()
    }

    /// Returns `true` if the string begins with a `scheme://` prefix.
    fn has_uri_scheme(&self) -> bool {
        let Some(idx) = self.0.find("://") else {
            return false;
        };
        let scheme = &self.0[..idx];
        !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
    }

    /// Converts a local URL into a filesystem path (`QUrl::toLocalFile()`).
    pub fn to_local_file(&self) -> Option<String> {
        if !self.is_local_file() {
            return None;
        }
        if let Some(rest) = self.0.strip_prefix("file://localhost/") {
            return Some(normalize_file_uri_rest(rest));
        }
        if let Some(rest) = self.0.strip_prefix("file:///") {
            return Some(normalize_file_uri_rest(rest));
        }
        if let Some(rest) = self.0.strip_prefix("file://") {
            return Some(rest.to_string());
        }
        Some(self.0.clone())
    }

    /// Resolves the path string following `LuminanceCalculator::execute()` rules:
    /// - `file://` or bare local paths yield the local path.
    /// - `qrc:///` is rewritten to `:/`.
    /// - Non-local URLs return `Err(VlcError::InvalidArg(..))`.
    pub fn resolve_image_path(&self) -> VlcResult<String> {
        if self.is_local_file() {
            return self
                .to_local_file()
                .ok_or_else(|| VlcError::InvalidArg("empty local file URL".to_string()));
        }
        if let Some(rest) = self.0.strip_prefix("qrc:///") {
            return Ok(format!(":/{rest}"));
        }
        Err(VlcError::InvalidArg(format!(
            "unsupported non-local image URL: {}",
            self.0
        )))
    }
}

fn normalize_file_uri_rest(rest: &str) -> String {
    // Preserve Windows drive letter paths like `C:/foo.png`; otherwise keep leading `/`.
    let bytes = rest.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        rest.to_string()
    } else {
        format!("/{rest}")
    }
}

impl From<&str> for ImageUrl {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for ImageUrl {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for ImageUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Signals emitted by [`ImageLuminanceExtractor`] matching Qt `signals:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ExtractorSignal {
    /// `void sourceChanged(QUrl source)`
    SourceChanged(ImageUrl),
    /// `void luminanceChanged(int luminance)`
    LuminanceChanged(i32),
    /// `void enabledChanged(bool enabled)`
    EnabledChanged(bool),
}

/// Trait mirroring Qt/VLC `AsyncTask<T>` (`util/asynctask.hpp`).
pub trait AsyncTask {
    type Output;

    /// Executes the task and returns its computed output.
    fn execute(&mut self) -> Self::Output;
}

/// Handle managing an active [`AsyncTask`] instance (`TaskHandle<T>`).
#[derive(Debug)]
pub struct TaskHandle<T> {
    active: Option<(u64, T)>,
    next_id: u64,
}

impl<T> Default for TaskHandle<T> {
    fn default() -> Self {
        Self {
            active: None,
            next_id: 1,
        }
    }
}

impl<T> TaskHandle<T> {
    /// Creates an empty [`TaskHandle`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces any active task with `task` and returns its unique task ID.
    pub fn reset_with(&mut self, task: T) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.active = Some((id, task));
        id
    }

    /// Clears the active task handle (`m_task.reset()`).
    pub fn reset(&mut self) {
        self.active = None;
    }

    /// Returns `true` if a task is currently active.
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    /// Returns the ID of the currently active task, if any.
    pub fn active_id(&self) -> Option<u64> {
        self.active.as_ref().map(|(id, _)| *id)
    }

    /// Returns a shared reference to the active task.
    pub fn get(&self) -> Option<&T> {
        self.active.as_ref().map(|(_, task)| task)
    }

    /// Returns a mutable reference to the active task.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.active.as_mut().map(|(_, task)| task)
    }

    /// Takes the active task out of the handle if `expected_id` matches.
    pub fn take_if_matches(&mut self, expected_id: u64) -> Option<T> {
        match &self.active {
            Some((id, _)) if *id == expected_id => self.active.take().map(|(_, task)| task),
            _ => None,
        }
    }
}

/// Asynchronous worker task mirroring `ImageLuminanceExtractor::LuminanceCalculator`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuminanceCalculator {
    m_source: ImageUrl,
}

impl LuminanceCalculator {
    /// Constructs a new [`LuminanceCalculator`] for the given `source` URL.
    pub fn new(source: ImageUrl) -> Self {
        Self { m_source: source }
    }

    /// Returns the source URL assigned to this calculator.
    pub fn source(&self) -> &ImageUrl {
        &self.m_source
    }

    /// Computes average luminance over an in-memory tightly-packed RGB24 buffer.
    ///
    /// Mirrors upstream:
    /// - Scales down to fit within `128x128` preserving aspect ratio.
    /// - Uses weights `0.299 * R + 0.587 * G + 0.144 * B` per sampled pixel.
    /// - Returns [`Status::FAILED`] (`-1`) if dimensions are zero or buffer is invalid.
    pub fn compute_from_rgb24(width: u32, height: u32, rgb: &[u8]) -> i32 {
        compute_from_packed_pixels(width, height, 3, rgb)
    }

    /// Computes average luminance over an in-memory RGBA32 buffer (RGB channels
    /// contribute to luminance; returns [`Status::FAILED`] on invalid dimensions/buffer).
    pub fn compute_from_rgba32(width: u32, height: u32, rgba: &[u8]) -> i32 {
        compute_from_packed_pixels(width, height, 4, rgba)
    }

    /// Parses raw binary PPM (`P6`) or PGM (`P5`) image bytes and computes luminance.
    pub fn compute_from_pnm_bytes(bytes: &[u8]) -> VlcResult<i32> {
        let (magic, width, height, maxval, payload) = parse_pnm_header(bytes)?;
        if maxval == 0 || maxval > 255 {
            return Err(VlcError::Unsupported(format!(
                "unsupported PNM maxval {maxval}"
            )));
        }
        match magic {
            b"P6" => {
                let lum = Self::compute_from_rgb24(width, height, payload);
                if lum == Status::FAILED {
                    Err(VlcError::InvalidArg("truncated P6 PPM pixel data".to_string()))
                } else {
                    Ok(lum)
                }
            }
            b"P5" => {
                let needed = (width as usize)
                    .checked_mul(height as usize)
                    .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_string()))?;
                if payload.len() < needed {
                    return Err(VlcError::InvalidArg(
                        "truncated P5 PGM pixel data".to_string(),
                    ));
                }
                let mut rgb = Vec::with_capacity(needed * 3);
                for &gray in &payload[..needed] {
                    rgb.push(gray);
                    rgb.push(gray);
                    rgb.push(gray);
                }
                let lum = Self::compute_from_rgb24(width, height, &rgb);
                if lum == Status::FAILED {
                    Err(VlcError::Generic("luminance calculation failed".to_string()))
                } else {
                    Ok(lum)
                }
            }
            _ => Err(VlcError::Unsupported(
                "unsupported PNM image format".to_string(),
            )),
        }
    }

    /// Executes luminance extraction on `m_source` and returns a [`VlcResult<i32>`].
    pub fn execute_result(&self) -> VlcResult<i32> {
        let resolved = self.m_source.resolve_image_path()?;
        let path = PathBuf::from(&resolved);
        let data = fs::read(&path).map_err(|err| VlcError::Io(format!("{resolved}: {err}")))?;
        Self::compute_from_pnm_bytes(&data)
    }
}

impl AsyncTask for LuminanceCalculator {
    type Output = i32;

    /// Executes luminance extraction (`int execute() override`).
    /// Returns extracted luminance in `0..=262` or [`Status::FAILED`] (`-1`).
    fn execute(&mut self) -> i32 {
        self.execute_result().unwrap_or(Status::FAILED)
    }
}

fn compute_from_packed_pixels(width: u32, height: u32, stride: usize, pixels: &[u8]) -> i32 {
    if stride < 3 || width == 0 || height == 0 {
        return Status::FAILED;
    }
    let Some(expected_len) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(stride))
    else {
        return Status::FAILED;
    };
    if pixels.len() < expected_len {
        return Status::FAILED;
    }

    let (sw, sh) = scaled_dimensions(width, height, LUMINANCE_MAX_DIMENSION);
    let mut luminance_sum: f64 = 0.0;
    let mut count: usize = 0;

    for sy in 0..sh {
        let src_y = ((sy as u64 * height as u64) / sh as u64) as usize;
        for sx in 0..sw {
            let src_x = ((sx as u64 * width as u64) / sw as u64) as usize;
            let idx = (src_y * width as usize + src_x) * stride;
            let r = pixels[idx] as f64;
            let g = pixels[idx + 1] as f64;
            let b = pixels[idx + 2] as f64;
            luminance_sum += 0.299 * r + 0.587 * g + 0.144 * b;
            count += 1;
        }
    }

    if count == 0 {
        return Status::FAILED;
    }

    (luminance_sum / count as f64) as i32
}

fn scaled_dimensions(width: u32, height: u32, max_dim: u32) -> (u32, u32) {
    if width <= max_dim && height <= max_dim {
        return (width, height);
    }
    let scale = (max_dim as f64 / width as f64).min(max_dim as f64 / height as f64);
    let sw = ((width as f64 * scale).round() as u32).clamp(1, max_dim);
    let sh = ((height as f64 * scale).round() as u32).clamp(1, max_dim);
    (sw, sh)
}

fn parse_pnm_header(bytes: &[u8]) -> VlcResult<(&[u8], u32, u32, u32, &[u8])> {
    if bytes.len() < 3 {
        return Err(VlcError::InvalidArg("empty or too short PNM buffer".to_string()));
    }
    let mut pos = 0usize;
    let mut tokens: Vec<&[u8]> = Vec::with_capacity(4);

    while tokens.len() < 4 && pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b'#' {
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        if pos >= bytes.len() {
            break;
        }
        let start = pos;
        while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() && bytes[pos] != b'#' {
            pos += 1;
        }
        tokens.push(&bytes[start..pos]);
    }

    if tokens.len() < 4 || pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
        return Err(VlcError::InvalidArg("malformed PNM header".to_string()));
    }
    // Skip single whitespace delimiter before binary raster payload.
    pos += 1;

    let parse_u32 = |raw: &[u8]| -> VlcResult<u32> {
        let s = std::str::from_utf8(raw)
            .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in PNM header".to_string()))?;
        s.parse::<u32>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid integer in PNM header: {s}")))
    };

    let width = parse_u32(tokens[1])?;
    let height = parse_u32(tokens[2])?;
    let maxval = parse_u32(tokens[3])?;
    Ok((tokens[0], width, height, maxval, &bytes[pos..]))
}

/// Pure-Rust port of `ImageLuminanceExtractor` from
/// `modules/gui/qt/util/imageluminanceextractor.hpp`.
///
/// Manages `source`, `luminance`, and `enabled` properties, defers task execution
/// while disabled (`m_pendingUpdate`), and tracks active [`LuminanceCalculator`]
/// tasks via [`TaskHandle`] so stale completions are safely discarded.
#[derive(Debug)]
pub struct ImageLuminanceExtractor {
    m_source: ImageUrl,
    m_task: TaskHandle<LuminanceCalculator>,
    m_luminance: i32,
    m_enabled: bool,
    m_pending_update: bool,
    emitted_signals: Vec<ExtractorSignal>,
}

impl Default for ImageLuminanceExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageLuminanceExtractor {
    /// Constructs a new [`ImageLuminanceExtractor`] with default state
    /// (`luminance = 0`, `enabled = false`, `pending_update = false`).
    pub fn new() -> Self {
        Self {
            m_source: ImageUrl::default(),
            m_task: TaskHandle::new(),
            m_luminance: 0,
            m_enabled: false,
            m_pending_update: false,
            emitted_signals: Vec::new(),
        }
    }

    /// Returns the current image source URL (`QUrl source() const`).
    pub fn source(&self) -> &ImageUrl {
        &self.m_source
    }

    /// Returns the last extracted luminance value (`int luminance() const`).
    pub fn luminance(&self) -> i32 {
        self.m_luminance
    }

    /// Returns whether luminance extraction is enabled (`bool isEnabled() const`).
    pub fn is_enabled(&self) -> bool {
        self.m_enabled
    }

    /// Returns `true` if a source update is deferred until `enabled` becomes `true`.
    pub fn has_pending_update(&self) -> bool {
        self.m_pending_update
    }

    /// Returns `true` if a [`LuminanceCalculator`] task is currently pending/active.
    pub fn has_active_task(&self) -> bool {
        self.m_task.is_active()
    }

    /// Returns the ID of the currently active task, if any.
    pub fn active_task_id(&self) -> Option<u64> {
        self.m_task.active_id()
    }

    /// Drains and returns all emitted [`ExtractorSignal`] events since the last drain.
    pub fn drain_signals(&mut self) -> Vec<ExtractorSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Sets a new image source (`void setSource(const QUrl &source)`).
    ///
    /// If `source` equals the current source, does nothing. Otherwise updates
    /// `m_source`, starts a new task immediately when enabled (or marks
    /// `m_pending_update = true` when disabled), and emits `SourceChanged`.
    pub fn set_source(&mut self, source: impl Into<ImageUrl>) {
        let source = source.into();
        if self.m_source == source {
            return;
        }

        self.m_source = source.clone();
        if self.m_enabled {
            self.start_task();
        } else {
            self.m_pending_update = true;
        }
        self.emitted_signals
            .push(ExtractorSignal::SourceChanged(source));
    }

    /// Enables or disables luminance extraction (`void setIsEnabled(bool enabled)`).
    ///
    /// When transitioning from disabled to enabled with a pending update,
    /// immediately starts the deferred extraction task.
    pub fn set_is_enabled(&mut self, enabled: bool) {
        if self.m_enabled == enabled {
            return;
        }

        self.m_enabled = enabled;
        if self.m_enabled && self.m_pending_update {
            self.start_task();
        }
        self.emitted_signals
            .push(ExtractorSignal::EnabledChanged(enabled));
    }

    /// Completes an active task by ID with an externally computed result.
    ///
    /// Mirrors the `AsyncTask::result` lambda in `startTask()`:
    /// - Ignores stale completions whose `task_id` does not match the active `m_task`.
    /// - Updates `luminance` only when `result != Status::FAILED`.
    /// - Resets `m_task` afterward.
    ///
    /// Returns `true` if `task_id` matched the active task, `false` if ignored as stale.
    pub fn complete_task(&mut self, task_id: u64, result: i32) -> bool {
        if self.m_task.take_if_matches(task_id).is_none() {
            return false;
        }
        if result != Status::FAILED {
            self.set_luminance(result);
        }
        true
    }

    /// Executes the currently pending [`LuminanceCalculator`] task synchronously
    /// (for deterministic callers and unit tests) and applies its result.
    ///
    /// Returns `Some(result)` if a task was active, or `None` if no task was pending.
    pub fn run_pending_task_sync(&mut self) -> Option<i32> {
        let task_id = self.m_task.active_id()?;
        let result = self.m_task.get_mut()?.execute();
        self.complete_task(task_id, result);
        Some(result)
    }

    /// Private helper `void startTask()`.
    fn start_task(&mut self) {
        self.m_pending_update = false;
        let calculator = LuminanceCalculator::new(self.m_source.clone());
        self.m_task.reset_with(calculator);
    }

    /// Private helper `void setLuminance(int luminance)`.
    fn set_luminance(&mut self, luminance: i32) {
        self.m_luminance = luminance;
        self.emitted_signals
            .push(ExtractorSignal::LuminanceChanged(luminance));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_and_constants() {
        assert_eq!(Status::FAILED, -1);
        assert_eq!(Status::Failed as i32, -1);

        let extractor = ImageLuminanceExtractor::new();
        assert!(extractor.source().is_empty());
        assert_eq!(extractor.luminance(), 0);
        assert!(!extractor.is_enabled());
        assert!(!extractor.has_pending_update());
        assert!(!extractor.has_active_task());
    }

    #[test]
    fn test_deferred_update_until_enabled_and_noop_guards() {
        let mut extractor = ImageLuminanceExtractor::new();

        // Setting source while disabled defers the task.
        extractor.set_source("file:///tmp/cover.ppm");
        assert!(extractor.has_pending_update());
        assert!(!extractor.has_active_task());
        assert_eq!(
            extractor.drain_signals(),
            vec![ExtractorSignal::SourceChanged(ImageUrl::new(
                "file:///tmp/cover.ppm"
            ))]
        );

        // Re-setting identical source is a no-op.
        extractor.set_source("file:///tmp/cover.ppm");
        assert!(extractor.drain_signals().is_empty());

        // Enabling triggers the deferred task and clears pending_update.
        extractor.set_is_enabled(true);
        assert!(extractor.is_enabled());
        assert!(!extractor.has_pending_update());
        assert!(extractor.has_active_task());
        assert_eq!(
            extractor.drain_signals(),
            vec![ExtractorSignal::EnabledChanged(true)]
        );

        // Re-setting identical enabled state is a no-op.
        extractor.set_is_enabled(true);
        assert!(extractor.drain_signals().is_empty());
    }

    #[test]
    fn test_luminance_calculation_rgb_rgba_and_scaling() {
        // Invalid/empty inputs return Status::FAILED.
        assert_eq!(LuminanceCalculator::compute_from_rgb24(0, 10, &[]), Status::FAILED);
        assert_eq!(
            LuminanceCalculator::compute_from_rgb24(2, 2, &[10, 20, 30]),
            Status::FAILED
        );

        // 2x1 RGB: (100, 100, 100) => 103, (200, 200, 200) => 206 => avg 154.
        let rgb = [100, 100, 100, 200, 200, 200];
        let lum_rgb = LuminanceCalculator::compute_from_rgb24(2, 1, &rgb);
        assert_eq!(lum_rgb, 154);

        // 1x1 RGBA: pure green (0, 200, 0, 255) => 0.587 * 200 = 117.
        let rgba = [0, 200, 0, 255];
        assert_eq!(LuminanceCalculator::compute_from_rgba32(1, 1, &rgba), 117);

        // Oversized image (>128x128) scales down cleanly without overflow.
        let big = vec![100u8; 256 * 256 * 3];
        assert_eq!(LuminanceCalculator::compute_from_rgb24(256, 256, &big), 103);
    }

    #[test]
    fn test_stale_task_ignored_and_failed_preserves_luminance() {
        let mut extractor = ImageLuminanceExtractor::new();
        extractor.set_is_enabled(true);
        extractor.drain_signals();

        extractor.set_source("file:///tmp/first.ppm");
        let first_id = extractor.active_task_id().expect("first task active");

        // Changing source supersedes the first task.
        extractor.set_source("file:///tmp/second.ppm");
        let second_id = extractor.active_task_id().expect("second task active");
        assert_ne!(first_id, second_id);
        extractor.drain_signals();

        // Stale completion for first_id must be ignored.
        assert!(!extractor.complete_task(first_id, 222));
        assert_eq!(extractor.luminance(), 0);
        assert!(extractor.has_active_task());
        assert!(extractor.drain_signals().is_empty());

        // Valid completion updates luminance and clears active task.
        assert!(extractor.complete_task(second_id, 140));
        assert_eq!(extractor.luminance(), 140);
        assert!(!extractor.has_active_task());
        assert_eq!(
            extractor.drain_signals(),
            vec![ExtractorSignal::LuminanceChanged(140)]
        );

        // Failed completion must preserve previous luminance.
        extractor.set_source("file:///tmp/broken.ppm");
        let third_id = extractor.active_task_id().expect("third task active");
        extractor.drain_signals();
        assert!(extractor.complete_task(third_id, Status::FAILED));
        assert_eq!(extractor.luminance(), 140);
        assert!(!extractor.has_active_task());
        assert!(extractor.drain_signals().is_empty());
    }

    #[test]
    fn test_url_resolution_and_pnm_parsing() {
        let remote = ImageUrl::new("https://example.com/art.png");
        assert!(!remote.is_local_file());
        assert!(remote.resolve_image_path().is_err());

        let mut calc = LuminanceCalculator::new(remote);
        assert_eq!(calc.execute(), Status::FAILED);

        let qrc = ImageUrl::new("qrc:///icons/cover.png");
        assert_eq!(qrc.resolve_image_path().as_deref(), Ok(":/icons/cover.png"));

        let win_uri = ImageUrl::new("file:///C:/media/cover.ppm");
        assert!(win_uri.is_local_file());
        assert_eq!(win_uri.to_local_file().as_deref(), Some("C:/media/cover.ppm"));

        // Valid P6 PPM payload (2x1: black + white).
        let mut ppm = b"P6\n2 1\n255\n".to_vec();
        ppm.extend_from_slice(&[0, 0, 0, 200, 200, 200]);
        let lum = LuminanceCalculator::compute_from_pnm_bytes(&ppm).expect("valid P6 PPM");
        assert_eq!(lum, 103);
    }
}
