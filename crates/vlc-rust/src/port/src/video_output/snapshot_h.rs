//! Pure-Rust port of `videolan/vlc` `src/video_output/snapshot.h` (with runtime
//! coordination and file-saving semantics matching `src/video_output/snapshot.c`).
//!
//! Upstream provenance:
//! - File: `src/video_output/snapshot.h`
//! - Copyright (C) 2009 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::env;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, TryLockError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Minimal video format description (`video_format_t`) used to convey pixel
/// dimensions, crop geometry, and sample aspect ratio for video snapshots.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct SnapshotVideoFormat {
    /// Picture pixel chroma (`i_chroma`).
    pub chroma: VlcFourcc,
    /// Full picture width in pixels (`i_width`).
    pub width: u32,
    /// Full picture height in pixels (`i_height`).
    pub height: u32,
    /// Horizontal offset of the visible area (`i_x_offset`).
    pub x_offset: u32,
    /// Vertical offset of the visible area (`i_y_offset`).
    pub y_offset: u32,
    /// Width of the visible area (`i_visible_width`).
    pub visible_width: u32,
    /// Height of the visible area (`i_visible_height`).
    pub visible_height: u32,
    /// Sample/pixel aspect ratio (`i_sar_num` / `i_sar_den`).
    pub sar: VlcRational,
}

impl SnapshotVideoFormat {
    /// Initializes a format with the given chroma and dimensions.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }

    /// Copies the crop properties from `src` (`video_format_CopyCrop`).
    pub fn copy_crop(&mut self, src: &Self) {
        self.x_offset = src.x_offset;
        self.y_offset = src.y_offset;
        self.visible_width = src.visible_width;
        self.visible_height = src.visible_height;
    }

    /// Copies both crop properties and sample aspect ratio (`video_format_CopyCropAr`).
    pub fn copy_crop_ar(&mut self, src: &Self) {
        self.copy_crop(src);
        self.sar = src.sar;
    }
}

/// Snapshot picture buffer (`picture_t`) carrying format metadata, raw image
/// payload (`VlcFrame`), and presentation timestamp.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotPicture {
    /// Video format and crop rectangle associated with this picture.
    pub format: SnapshotVideoFormat,
    /// Picture data buffer.
    pub frame: VlcFrame,
    /// Picture presentation date (`date`).
    pub date: VlcTick,
}

impl SnapshotPicture {
    /// Creates a new snapshot picture from a format and frame buffer.
    pub fn new(format: SnapshotVideoFormat, frame: VlcFrame) -> Self {
        let date = frame.pts;
        Self {
            format,
            frame,
            date,
        }
    }
}

/// Configuration for saving an encoded snapshot image (`vout_snapshot_save_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutSnapshotSaveCfg {
    /// Whether filenames use sequential numbering instead of timestamps.
    pub is_sequential: bool,
    /// Starting sequence number when `is_sequential` is enabled.
    pub sequence: i32,
    /// Destination directory or explicit output file path.
    pub path: String,
    /// Output image file extension/format (e.g. `"png"` or `"jpg"`).
    pub format: String,
    /// Optional filename prefix template.
    pub prefix_fmt: Option<String>,
}

impl Default for VoutSnapshotSaveCfg {
    fn default() -> Self {
        Self {
            is_sequential: false,
            sequence: 1,
            path: String::new(),
            format: String::from("png"),
            prefix_fmt: None,
        }
    }
}

#[derive(Debug)]
struct VoutSnapshotState {
    is_available: bool,
    request_count: usize,
    pics: VecDeque<SnapshotPicture>,
}

/// Thread-safe video output snapshot coordinator (`vout_snapshot_t`).
#[derive(Debug)]
pub struct VoutSnapshot {
    lock: Mutex<VoutSnapshotState>,
    wait: Condvar,
}

impl Default for VoutSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

impl VoutSnapshot {
    /// Allocates and initializes a new snapshot coordinator (`vout_snapshot_New`).
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(VoutSnapshotState {
                is_available: true,
                request_count: 0,
                pics: VecDeque::new(),
            }),
            wait: Condvar::new(),
        }
    }

    /// Marks the snapshot coordinator as ended and wakes all pending waiters
    /// (`vout_snapshot_End`).
    pub fn end(&self) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        state.is_available = false;
        self.wait.notify_all();
    }

    /// Requests a snapshot picture and waits up to `timeout` ticks (`vout_snapshot_Get`).
    ///
    /// Returns `None` if the coordinator is ended or the timeout expires before
    /// a picture is supplied via [`Self::set`].
    pub fn get(&self, timeout: VlcTick) -> Option<SnapshotPicture> {
        let deadline = if timeout > 0 {
            Some(Instant::now() + Duration::from_micros(timeout as u64))
        } else {
            None
        };

        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        state.request_count += 1;

        while state.is_available && state.pics.is_empty() {
            let Some(dl) = deadline else {
                break;
            };
            let now = Instant::now();
            if now >= dl {
                break;
            }
            let remaining = dl.saturating_duration_since(now);
            let (next_state, wait_res) = match self.wait.wait_timeout(state, remaining) {
                Ok(res) => res,
                Err(poisoned) => poisoned.into_inner(),
            };
            state = next_state;
            if wait_res.timed_out() {
                break;
            }
        }

        let picture = state.pics.pop_front();
        if picture.is_none() && state.request_count > 0 {
            state.request_count -= 1;
        }
        picture
    }

    /// Reports whether there are pending snapshot requests (`vout_snapshot_IsRequested`).
    pub fn is_requested(&self) -> bool {
        match self.lock.try_lock() {
            Ok(state) => state.request_count > 0,
            Err(TryLockError::Poisoned(e)) => e.into_inner().request_count > 0,
            Err(TryLockError::WouldBlock) => false,
        }
    }

    /// Sets the picture used to satisfy all pending snapshot requests
    /// (`vout_snapshot_Set`).
    ///
    /// The given picture is cloned for each pending request. If `fmt` is `Some`,
    /// its crop geometry overrides the picture's crop properties.
    pub fn set(&self, fmt: Option<&SnapshotVideoFormat>, picture: &SnapshotPicture) {
        let effective_fmt = fmt.unwrap_or(&picture.format);
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());

        while state.request_count > 0 {
            let mut dup = picture.clone();
            dup.format.copy_crop(effective_fmt);
            state.pics.push_back(dup);
            state.request_count -= 1;
        }

        self.wait.notify_all();
    }
}

/// Creates a new snapshot coordinator (`vout_snapshot_New`).
pub fn vout_snapshot_new() -> VoutSnapshot {
    VoutSnapshot::new()
}

/// Destroys a snapshot coordinator and releases queued pictures (`vout_snapshot_Destroy`).
pub fn vout_snapshot_destroy(snap: VoutSnapshot) {
    drop(snap);
}

/// Marks the snapshot coordinator as no longer available and wakes waiters (`vout_snapshot_End`).
pub fn vout_snapshot_end(snap: &VoutSnapshot) {
    snap.end();
}

/// Waits up to `timeout` ticks for a snapshot picture (`vout_snapshot_Get`).
pub fn vout_snapshot_get(snap: &VoutSnapshot, timeout: VlcTick) -> Option<SnapshotPicture> {
    snap.get(timeout)
}

/// Returns `true` if a snapshot request is pending (`vout_snapshot_IsRequested`).
pub fn vout_snapshot_is_requested(snap: &VoutSnapshot) -> bool {
    snap.is_requested()
}

/// Supplies a picture for pending snapshot requests (`vout_snapshot_Set`).
pub fn vout_snapshot_set(
    snap: &VoutSnapshot,
    fmt: Option<&SnapshotVideoFormat>,
    picture: &SnapshotPicture,
) {
    snap.set(fmt, picture);
}

/// Returns the default directory used for snapshots (`vout_snapshot_GetDirectory`).
pub fn vout_snapshot_get_directory() -> Option<String> {
    if let Some(xdg) = env::var_os("XDG_PICTURES_DIR") {
        let s = xdg.to_string_lossy();
        if !s.is_empty() {
            return Some(s.into_owned());
        }
    }

    let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE"))?;
    if home.is_empty() {
        return None;
    }

    let mut dir = PathBuf::from(home);
    dir.push("Pictures");
    Some(dir.to_string_lossy().into_owned())
}

fn sanitize_filename_prefix(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect()
}

/// Converts days since the Unix epoch (1970-01-01) to `(year, month, day)`.
const fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn format_utc_timestamp(now: SystemTime) -> String {
    let dur = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();
    let days = (total_secs / 86_400) as i64;
    let sec_of_day = total_secs % 86_400;
    let hour = sec_of_day / 3_600;
    let min = (sec_of_day % 3_600) / 60;
    let sec = sec_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}-{hour:02}h{min:02}m{sec:02}s{millis:03}")
}

/// Writes an encoded snapshot image to disk and returns the created file path
/// (`vout_snapshot_SaveImage`).
pub fn vout_snapshot_save_image(
    mut sequential: Option<&mut i32>,
    image: &VlcFrame,
    cfg: &VoutSnapshotSaveCfg,
) -> VlcResult<String> {
    if cfg.path.is_empty() {
        return Err(VlcError::InvalidArg(
            "snapshot path must not be empty".to_string(),
        ));
    }

    let prefix = match cfg.prefix_fmt.as_deref() {
        Some(raw) if !raw.is_empty() => {
            let sanitized = sanitize_filename_prefix(raw);
            if sanitized.is_empty() {
                String::from("vlcsnap-")
            } else {
                sanitized
            }
        }
        _ => String::from("vlcsnap-"),
    };

    let target_dir = Path::new(&cfg.path);
    let filename: PathBuf = if target_dir.is_dir() {
        let ext = cfg.format.trim_start_matches('.');
        if ext.is_empty() {
            return Err(VlcError::InvalidArg(
                "snapshot format must not be empty".to_string(),
            ));
        }

        if cfg.is_sequential {
            let mut num = cfg.sequence;
            loop {
                let candidate = target_dir.join(format!("{prefix}{num:05}.{ext}"));
                if !candidate.exists() {
                    if let Some(seq_out) = sequential.as_deref_mut() {
                        *seq_out = num;
                    }
                    break candidate;
                }
                num = num.checked_add(1).ok_or_else(|| {
                    VlcError::Generic("snapshot sequence number overflow".to_string())
                })?;
            }
        } else {
            let stamp = format_utc_timestamp(SystemTime::now());
            target_dir.join(format!("{prefix}{stamp}.{ext}"))
        }
    } else {
        PathBuf::from(&cfg.path)
    };

    let mut file = File::create(&filename).map_err(|err| {
        VlcError::Io(format!(
            "failed to open snapshot output '{}': {err}",
            filename.display()
        ))
    })?;
    file.write_all(&image.data).map_err(|err| {
        VlcError::Io(format!(
            "failed to write snapshot output '{}': {err}",
            filename.display()
        ))
    })?;

    Ok(filename.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;
    use std::thread;

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "vlc_snapshot_test_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn snapshot_set_and_get_applies_crop_override() {
        let snap = Arc::new(vout_snapshot_new());
        assert!(!vout_snapshot_is_requested(&snap));

        let snap_producer = Arc::clone(&snap);
        let handle = thread::spawn(move || {
            while !vout_snapshot_is_requested(&snap_producer) {
                thread::sleep(Duration::from_millis(1));
            }
            let src_fmt = SnapshotVideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
            let mut crop_override = src_fmt;
            crop_override.x_offset = 16;
            crop_override.y_offset = 8;
            crop_override.visible_width = 1280;
            crop_override.visible_height = 720;

            let pic = SnapshotPicture::new(src_fmt, VlcFrame::new(vec![1, 2, 3, 4]));
            vout_snapshot_set(&snap_producer, Some(&crop_override), &pic);
        });

        let received = vout_snapshot_get(&snap, vlc_tick_from_sec(2))
            .expect("expected snapshot picture before timeout");
        handle.join().expect("producer thread join");

        assert_eq!(received.format.width, 1920);
        assert_eq!(received.format.height, 1080);
        assert_eq!(received.format.x_offset, 16);
        assert_eq!(received.format.y_offset, 8);
        assert_eq!(received.format.visible_width, 1280);
        assert_eq!(received.format.visible_height, 720);
        assert_eq!(received.frame.data, vec![1, 2, 3, 4]);
        assert!(!vout_snapshot_is_requested(&snap));
    }

    #[test]
    fn snapshot_timeout_and_end_unblock_waiter() {
        let snap = Arc::new(vout_snapshot_new());
        let timed_out = vout_snapshot_get(&snap, vlc_tick_from_ms(5));
        assert!(timed_out.is_none());
        assert!(!vout_snapshot_is_requested(&snap));

        let snap_ender = Arc::clone(&snap);
        let handle = thread::spawn(move || {
            while !vout_snapshot_is_requested(&snap_ender) {
                thread::sleep(Duration::from_millis(1));
            }
            vout_snapshot_end(&snap_ender);
        });

        let ended = vout_snapshot_get(&snap, vlc_tick_from_sec(2));
        handle.join().expect("ender thread join");
        assert!(ended.is_none());
        assert!(!vout_snapshot_is_requested(&snap));
    }

    #[test]
    fn save_image_sequential_increments_and_writes_payload() {
        let dir = make_temp_dir("seq");
        let cfg = VoutSnapshotSaveCfg {
            is_sequential: true,
            sequence: 1,
            path: dir.to_string_lossy().into_owned(),
            format: String::from("png"),
            prefix_fmt: None,
        };

        let frame1 = VlcFrame::new(b"PNGDATA1".to_vec());
        let mut seq = 0;
        let path1 = vout_snapshot_save_image(Some(&mut seq), &frame1, &cfg)
            .expect("save first sequential snapshot");
        assert_eq!(seq, 1);
        assert!(path1.ends_with("vlcsnap-00001.png"));
        assert_eq!(fs::read(&path1).expect("read first snapshot"), b"PNGDATA1");

        let frame2 = VlcFrame::new(b"PNGDATA2".to_vec());
        let path2 = vout_snapshot_save_image(Some(&mut seq), &frame2, &cfg)
            .expect("save second sequential snapshot");
        assert_eq!(seq, 2);
        assert!(path2.ends_with("vlcsnap-00002.png"));
        assert_eq!(fs::read(&path2).expect("read second snapshot"), b"PNGDATA2");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_image_sanitizes_prefix_and_uses_timestamp() {
        let dir = make_temp_dir("stamp");
        let cfg = VoutSnapshotSaveCfg {
            is_sequential: false,
            sequence: 1,
            path: dir.to_string_lossy().into_owned(),
            format: String::from("jpg"),
            prefix_fmt: Some(String::from("cam/1:shot-")),
        };

        let frame = VlcFrame::new(b"JPGDATA".to_vec());
        let saved = vout_snapshot_save_image(None, &frame, &cfg)
            .expect("save timestamped snapshot");
        let file_name = Path::new(&saved)
            .file_name()
            .and_then(|n| n.to_str())
            .expect("saved file name");
        assert!(file_name.starts_with("cam_1_shot-"));
        assert!(file_name.ends_with(".jpg"));
        assert_eq!(fs::read(&saved).expect("read timestamped snapshot"), b"JPGDATA");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn civil_from_days_matches_epoch_and_leap_day() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(10_957), (2000, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
