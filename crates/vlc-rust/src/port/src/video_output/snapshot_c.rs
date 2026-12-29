//! Pure-Rust port of `videolan/vlc` `src/video_output/snapshot.c` (and `snapshot.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2009 Laurent Aimar
//! - Authors: Gildas Bazin, Laurent Aimar
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as part of VideoLAN VLC.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Default snapshot filename prefix when `prefix_fmt` is unset (`"vlcsnap-"`).
pub const DEFAULT_SNAPSHOT_PREFIX: &str = "vlcsnap-";

/// Subset of VLC `video_format_t` fields used by snapshot capture and crop copying.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::default(),
        }
    }
}

impl VideoFormat {
    /// Copies crop and visible region fields from `src` (`video_format_CopyCrop`).
    pub fn copy_crop(&mut self, src: &Self) {
        self.x_offset = src.x_offset;
        self.y_offset = src.y_offset;
        self.visible_width = src.visible_width;
        self.visible_height = src.visible_height;
    }
}

/// Video picture snapshot payload (mirrors `picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPicture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
}

impl SnapshotPicture {
    /// Creates a new `SnapshotPicture` with `VLC_TICK_INVALID` timestamp.
    pub fn new(format: VideoFormat, data: Vec<u8>) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            data,
        }
    }
}

/// Configuration for saving a snapshot image to disk (`vout_snapshot_save_cfg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutSnapshotSaveCfg {
    pub is_sequential: bool,
    pub sequence: i32,
    pub path: String,
    pub format: String,
    pub prefix_fmt: Option<String>,
}

impl Default for VoutSnapshotSaveCfg {
    fn default() -> Self {
        Self {
            is_sequential: false,
            sequence: 0,
            path: String::new(),
            format: "png".to_string(),
            prefix_fmt: None,
        }
    }
}

/// Output metadata returned by [`vout_snapshot_save_image`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotSaveResult {
    pub path: PathBuf,
    pub sequential: i32,
}

#[derive(Debug)]
struct SnapshotState {
    is_available: bool,
    request_count: usize,
    pics: VecDeque<SnapshotPicture>,
}

/// Thread-safe video output snapshot coordinator (`vout_snapshot_t`).
#[derive(Debug)]
pub struct VoutSnapshot {
    state: Mutex<SnapshotState>,
    wait: Condvar,
}

impl Default for VoutSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

impl VoutSnapshot {
    /// Creates an active snapshot coordinator (`vout_snapshot_New`).
    pub fn new() -> Self {
        Self {
            state: Mutex::new(SnapshotState {
                is_available: true,
                request_count: 0,
                pics: VecDeque::new(),
            }),
            wait: Condvar::new(),
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, SnapshotState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Marks the snapshot coordinator unavailable and wakes all waiters (`vout_snapshot_End`).
    pub fn end(&self) {
        let mut state = self.lock_state();
        state.is_available = false;
        self.wait.notify_all();
    }

    /// Waits up to `timeout` ticks for a snapshot picture (`vout_snapshot_Get`).
    ///
    /// Increments the pending request counter while waiting. If no picture is produced before
    /// the deadline or before [`Self::end`] is called, decrements the request counter and
    /// returns `None`.
    pub fn get(&self, timeout: VlcTick) -> Option<SnapshotPicture> {
        let timeout_dur = tick_to_duration(timeout);
        let deadline = Instant::now().checked_add(timeout_dur);

        let mut state = self.lock_state();
        state.request_count = state.request_count.saturating_add(1);

        while state.is_available && state.pics.is_empty() {
            let remaining = match deadline {
                Some(dl) => {
                    let now = Instant::now();
                    if now >= dl {
                        break;
                    }
                    dl.saturating_duration_since(now)
                }
                None => Duration::from_secs(3600),
            };

            let (guard, wait_result) = self
                .wait
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = guard;

            if wait_result.timed_out() {
                break;
            }
        }

        let picture = state.pics.pop_front();
        if picture.is_none() && state.request_count > 0 {
            state.request_count -= 1;
        }
        picture
    }

    /// Non-blocking check for pending snapshot requests (`vout_snapshot_IsRequested`).
    pub fn is_requested(&self) -> bool {
        match self.state.try_lock() {
            Ok(state) => state.request_count > 0,
            Err(TryLockError::Poisoned(e)) => e.into_inner().request_count > 0,
            Err(TryLockError::WouldBlock) => false,
        }
    }

    /// Delivers `picture` to all pending snapshot requests (`vout_snapshot_Set`).
    ///
    /// Clones `picture` once per pending request, applies crop geometry from `fmt` (or
    /// `picture.format` when `fmt` is `None`), appends each clone, and wakes all waiters.
    pub fn set(&self, fmt: Option<&VideoFormat>, picture: &SnapshotPicture) {
        let effective_fmt = fmt.unwrap_or(&picture.format);

        let mut state = self.lock_state();
        while state.request_count > 0 {
            let mut dup = picture.clone();
            dup.format.copy_crop(effective_fmt);
            state.pics.push_back(dup);
            state.request_count -= 1;
        }
        self.wait.notify_all();
    }
}

/// Returns the user directory used for storing snapshots (`vout_snapshot_GetDirectory`).
pub fn vout_snapshot_get_directory() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile).join("Pictures");
            }
        }
        if let (Some(drive), Some(path)) =
            (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH"))
        {
            let mut base = PathBuf::from(drive);
            base.push(path);
            return base.join("Pictures");
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_PICTURES_DIR") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg);
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home).join("Pictures");
            }
        }
    }

    std::env::temp_dir()
}

/// Writes an encoded snapshot `image` to disk (`vout_snapshot_SaveImage`).
pub fn vout_snapshot_save_image(
    image: &VlcFrame,
    cfg: &VoutSnapshotSaveCfg,
) -> VlcResult<SnapshotSaveResult> {
    vout_snapshot_save_image_with_time(image, cfg, SystemTime::now())
}

/// Deterministic variant of [`vout_snapshot_save_image`] using a caller-supplied timestamp.
pub fn vout_snapshot_save_image_with_time(
    image: &VlcFrame,
    cfg: &VoutSnapshotSaveCfg,
    now: SystemTime,
) -> VlcResult<SnapshotSaveResult> {
    if cfg.path.is_empty() {
        return Err(VlcError::InvalidArg("snapshot path is empty".to_string()));
    }

    let prefix = match &cfg.prefix_fmt {
        Some(fmt) => filename_sanitize(&format_prefix_time(fmt, now)),
        None => DEFAULT_SNAPSHOT_PREFIX.to_string(),
    };

    let base_path = Path::new(&cfg.path);
    let mut sequential = cfg.sequence;
    let filename = if base_path.is_dir() {
        let ext = cfg.format.trim_start_matches('.');
        if cfg.is_sequential {
            let mut num = cfg.sequence;
            loop {
                let stem = format!("{prefix}{num:05}");
                let file_part = if ext.is_empty() {
                    stem
                } else {
                    format!("{stem}.{ext}")
                };
                let candidate = base_path.join(file_part);
                if std::fs::symlink_metadata(&candidate).is_err() {
                    sequential = num;
                    break candidate;
                }
                num = num.checked_add(1).ok_or_else(|| {
                    VlcError::Generic("sequential snapshot index overflow".to_string())
                })?;
            }
        } else {
            let (year, month, day, hour, minute, second, millis) = utc_components(now);
            let stem = format!(
                "{prefix}{year:04}-{month:02}-{day:02}-{hour:02}h{minute:02}m{second:02}s{millis:03}"
            );
            let file_part = if ext.is_empty() {
                stem
            } else {
                format!("{stem}.{ext}")
            };
            base_path.join(file_part)
        }
    } else {
        base_path.to_path_buf()
    };

    let mut file = File::create(&filename)
        .map_err(|e| VlcError::Io(format!("Failed to open '{}': {e}", filename.display())))?;
    file.write_all(&image.data)
        .map_err(|e| VlcError::Io(format!("Failed to write to '{}': {e}", filename.display())))?;
    file.flush()
        .map_err(|e| VlcError::Io(format!("Failed to flush '{}': {e}", filename.display())))?;

    Ok(SnapshotSaveResult {
        path: filename,
        sequential,
    })
}

/// Sanitizes a filename fragment (`filename_sanitize`) by replacing control characters,
/// path separators, reserved symbols, and a leading `.` with `_`, and trimming trailing
/// spaces or dots.
pub fn filename_sanitize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, ch) in input.chars().enumerate() {
        let is_forbidden = ch.is_control()
            || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            || (idx == 0 && ch == '.');
        if is_forbidden {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    while out.ends_with(' ') || out.ends_with('.') {
        out.pop();
    }
    out
}

fn tick_to_duration(tick: VlcTick) -> Duration {
    if tick <= 0 || CLOCK_FREQ <= 0 {
        return Duration::ZERO;
    }
    let ticks = tick as u128;
    let freq = CLOCK_FREQ as u128;
    let secs = u64::try_from(ticks / freq).unwrap_or(u64::MAX);
    let nanos = (((ticks % freq) * 1_000_000_000) / freq) as u32;
    Duration::new(secs, nanos)
}

fn format_prefix_time(fmt: &str, now: SystemTime) -> String {
    let (year, month, day, hour, minute, second, _millis) = utc_components(now);
    let mut out = String::with_capacity(fmt.len());
    let mut chars = fmt.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            match chars.next() {
                Some('Y') => out.push_str(&format!("{year:04}")),
                Some('m') => out.push_str(&format!("{month:02}")),
                Some('d') => out.push_str(&format!("{day:02}")),
                Some('H') => out.push_str(&format!("{hour:02}")),
                Some('M') => out.push_str(&format!("{minute:02}")),
                Some('S') => out.push_str(&format!("{second:02}")),
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Converts `now` into UTC `(year, month, day, hour, minute, second, millis)`.
fn utc_components(now: SystemTime) -> (i64, u32, u32, u32, u32, u32, u32) {
    let dur = now.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();

    let days = (total_secs / 86_400) as i64;
    let rem_secs = (total_secs % 86_400) as u32;
    let hour = rem_secs / 3_600;
    let minute = (rem_secs % 3_600) / 60;
    let second = rem_secs % 60;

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

    (year, m as u32, d as u32, hour, minute, second, millis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    fn make_temp_dir(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "vlc_rust_snapshot_test_{label}_{}_{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn test_snapshot_set_and_get_applies_crop() {
        let snap = Arc::new(VoutSnapshot::new());
        assert!(!snap.is_requested());

        let reader_snap = Arc::clone(&snap);
        let handle = thread::spawn(move || reader_snap.get(vlc_tick_from_ms(500)));

        while !snap.is_requested() {
            thread::yield_now();
        }

        let base_fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            x_offset: 0,
            y_offset: 0,
            visible_width: 1920,
            visible_height: 1080,
            sar: VlcRational::new(1, 1),
        };
        let pic = SnapshotPicture::new(base_fmt, vec![0xAA, 0xBB, 0xCC]);

        let crop_fmt = VideoFormat {
            x_offset: 16,
            y_offset: 8,
            visible_width: 1280,
            visible_height: 720,
            ..Default::default()
        };
        snap.set(Some(&crop_fmt), &pic);

        let received = handle.join().expect("reader thread joined").expect("snapshot");
        assert_eq!(received.data, vec![0xAA, 0xBB, 0xCC]);
        assert_eq!(received.format.width, 1920);
        assert_eq!(received.format.height, 1080);
        assert_eq!(received.format.x_offset, 16);
        assert_eq!(received.format.y_offset, 8);
        assert_eq!(received.format.visible_width, 1280);
        assert_eq!(received.format.visible_height, 720);
        assert!(!snap.is_requested());
    }

    #[test]
    fn test_snapshot_timeout_and_end_clear_requests() {
        let snap = Arc::new(VoutSnapshot::new());
        assert!(snap.get(vlc_tick_from_ms(5)).is_none());
        assert!(!snap.is_requested());

        let reader_snap = Arc::clone(&snap);
        let handle = thread::spawn(move || reader_snap.get(vlc_tick_from_sec(2)));

        while !snap.is_requested() {
            thread::yield_now();
        }
        snap.end();

        assert!(handle.join().expect("reader thread joined").is_none());
        assert!(!snap.is_requested());
        assert!(snap.get(vlc_tick_from_ms(50)).is_none());
    }

    #[test]
    fn test_save_image_sequential_and_explicit_file() {
        let dir = make_temp_dir("seq");
        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        let cfg = VoutSnapshotSaveCfg {
            is_sequential: true,
            sequence: 1,
            path: dir.to_string_lossy().into_owned(),
            format: "png".to_string(),
            prefix_fmt: Some("shot-".to_string()),
        };

        let first = vout_snapshot_save_image(&frame, &cfg).expect("save first sequential");
        assert_eq!(first.sequential, 1);
        assert_eq!(first.path, dir.join("shot-00001.png"));
        assert_eq!(std::fs::read(&first.path).expect("read first"), vec![1, 2, 3, 4]);

        let second = vout_snapshot_save_image(&frame, &cfg).expect("save second sequential");
        assert_eq!(second.sequential, 2);
        assert_eq!(second.path, dir.join("shot-00002.png"));

        let explicit_path = dir.join("custom_name.bin");
        let explicit_cfg = VoutSnapshotSaveCfg {
            path: explicit_path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let explicit = vout_snapshot_save_image(&frame, &explicit_cfg).expect("save explicit");
        assert_eq!(explicit.path, explicit_path);
        assert_eq!(std::fs::read(&explicit.path).expect("read explicit"), vec![1, 2, 3, 4]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_save_image_timestamp_and_sanitize() {
        assert_eq!(filename_sanitize(".bad:name/1*?. "), "_bad_name_1__");

        let dir = make_temp_dir("ts");
        let frame = VlcFrame::new(vec![0x89, 0x50, 0x4E, 0x47]);
        let cfg = VoutSnapshotSaveCfg {
            is_sequential: false,
            sequence: 0,
            path: dir.to_string_lossy().into_owned(),
            format: "png".to_string(),
            prefix_fmt: None,
        };
        let stamp = UNIX_EPOCH + Duration::from_millis(42);
        let res = vout_snapshot_save_image_with_time(&frame, &cfg, stamp).expect("save timestamped");
        assert_eq!(
            res.path,
            dir.join("vlcsnap-1970-01-01-00h00m00s042.png")
        );
        assert_eq!(std::fs::read(&res.path).expect("read ts"), vec![0x89, 0x50, 0x4E, 0x47]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
