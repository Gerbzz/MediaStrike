use crate::queue::MAX_QUEUE_ITEMS;
use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

pub const PLAYBACK_SPEEDS: [f64; 4] = [0.5, 1.0, 1.5, 2.0];
pub const STUDIO_SPEEDS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

pub fn next_speed(rate: f64) -> f64 {
    let index = PLAYBACK_SPEEDS
        .iter()
        .position(|candidate| (*candidate - rate).abs() < 0.001)
        .unwrap_or(1);
    PLAYBACK_SPEEDS[(index + 1) % PLAYBACK_SPEEDS.len()]
}

pub fn validate_rate(rate: f64) -> Result<(), String> {
    if !rate.is_finite() || !(0.5..=2.0).contains(&rate) {
        return Err("Playback speed must be between 0.5× and 2×".to_owned());
    }
    Ok(())
}

pub fn format_time(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let minutes = seconds / 60;
    if minutes >= 60 {
        format!("{}:{:02}:{:02}", minutes / 60, minutes % 60, seconds % 60)
    } else {
        format!("{}:{:02}", minutes, seconds % 60)
    }
}

pub fn format_time_precise(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let tenths = ((clamped * 10.0).floor() as u64) % 10;
    format!("{}.{tenths}", format_time(clamped))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AbLoop {
    pub point_a: Option<f64>,
    pub point_b: Option<f64>,
}

impl AbLoop {
    pub fn set_a(&mut self, seconds: f64) {
        let clamped = seconds.max(0.0);
        self.point_a = Some(clamped);
        if let Some(b) = self.point_b {
            if b <= clamped + 0.05 {
                self.point_b = None;
            }
        }
    }

    pub fn set_b(&mut self, seconds: f64) {
        let clamped = seconds.max(0.0);
        if let Some(a) = self.point_a {
            if clamped > a + 0.05 {
                self.point_b = Some(clamped);
            }
        } else {
            self.point_a = Some(0.0);
            if clamped > 0.05 {
                self.point_b = Some(clamped);
            }
        }
    }

    pub fn clear(&mut self) {
        self.point_a = None;
        self.point_b = None;
    }

    pub fn should_wrap(&self, position: f64) -> Option<f64> {
        match (self.point_a, self.point_b) {
            (Some(a), Some(b)) if b > a && position >= b => Some(a),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub id: u64,
    pub time_secs: f64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchArgs {
    pub media_paths: Vec<PathBuf>,
    pub subtitle_path: Option<PathBuf>,
    pub focus_view: bool,
    pub capture_path: Option<PathBuf>,
}

pub fn parse_launch_args(args: impl IntoIterator<Item = OsString>) -> Result<LaunchArgs, String> {
    let mut args = args.into_iter().peekable();
    let mut media_paths = Vec::new();
    let mut subtitle_path = None;
    let mut focus_view = false;
    let mut capture_path = None;
    while let Some(arg) = args.next() {
        if arg == "--subtitle" {
            let Some(path) = args.next() else {
                return Err("--subtitle requires a local .srt or .vtt file".to_owned());
            };
            if subtitle_path.is_some()
                || path == "--capture"
                || path == "--subtitle"
                || path == "--focus-view"
            {
                return Err("Pass exactly one subtitle file to --subtitle".to_owned());
            }
            subtitle_path = Some(PathBuf::from(path));
        } else if arg == "--focus-view" {
            if focus_view {
                return Err("Pass --focus-view only once".to_owned());
            }
            focus_view = true;
        } else if arg == "--capture" {
            let Some(output) = args.next() else {
                return Err("--capture requires a new PNG path".to_owned());
            };
            if media_paths.is_empty() || args.peek().is_some() {
                return Err("--capture must follow one or more media files".to_owned());
            }
            let path = PathBuf::from(output);
            if path.extension().is_none_or(|ext| ext != "png") {
                return Err("Capture path must end in .png".to_owned());
            }
            capture_path = Some(path);
        } else {
            media_paths.push(PathBuf::from(arg));
            if media_paths.len() > MAX_QUEUE_ITEMS {
                return Err("Too many files for the session queue".to_owned());
            }
        }
    }
    if subtitle_path.is_some() && media_paths.is_empty() {
        return Err("--subtitle requires at least one media file".to_owned());
    }
    if focus_view && media_paths.is_empty() {
        return Err("--focus-view requires at least one media file".to_owned());
    }
    Ok(LaunchArgs {
        media_paths,
        subtitle_path,
        focus_view,
        capture_path,
    })
}

/// Resolves the isolated `%APPDATA%\MediaStrike` configuration directory
/// (honoring `MEDIASTRIKE_CONFIG_DIR` override when set).
pub fn config_dir() -> PathBuf {
    if let Some(custom) = env::var_os("MEDIASTRIKE_CONFIG_DIR") {
        let path = PathBuf::from(custom);
        if !path.as_os_str().is_empty() {
            return path;
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(appdata) = env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("MediaStrike");
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("MediaStrike");
    }
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("mediastrike");
    }
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("mediastrike");
    }
    PathBuf::from(".mediastrike")
}

#[cfg(test)]
mod tests {
    use super::{AbLoop, format_time, next_speed, parse_launch_args, validate_rate};
    use std::ffi::OsString;
    use std::path::PathBuf;

    #[test]
    fn speed_presets_cycle_within_supported_range() {
        assert_eq!(next_speed(1.0), 1.5);
        assert_eq!(next_speed(1.5), 2.0);
        assert_eq!(next_speed(2.0), 0.5);
        assert_eq!(next_speed(0.5), 1.0);
        assert!(validate_rate(0.0).is_err());
        assert!(validate_rate(1.25).is_ok());
    }

    #[test]
    fn time_label_handles_long_media() {
        assert_eq!(format_time(65.9), "1:05");
        assert_eq!(format_time(3661.0), "1:01:01");
    }

    #[test]
    fn ab_loop_wraps_cleanly() {
        let mut ab = AbLoop::default();
        ab.set_a(1.5);
        ab.set_b(4.0);
        assert_eq!(ab.should_wrap(3.9), None);
        assert_eq!(ab.should_wrap(4.1), Some(1.5));
        ab.clear();
        assert_eq!(ab.should_wrap(4.1), None);
    }

    #[test]
    fn accepts_multiple_local_files_before_capture_option() {
        let args = ["first.avi", "second.avi", "--capture", "new.png"]
            .into_iter()
            .map(OsString::from);
        let parsed = parse_launch_args(args).expect("valid multi-file launch");
        assert_eq!(
            parsed.media_paths,
            [PathBuf::from("first.avi"), PathBuf::from("second.avi")]
        );
        assert_eq!(parsed.capture_path, Some(PathBuf::from("new.png")));
        assert_eq!(parsed.subtitle_path, None);
        assert!(
            parse_launch_args([OsString::from("--capture"), OsString::from("new.png")]).is_err()
        );
    }

    #[test]
    fn accepts_one_external_subtitle_before_capture() {
        let args = [
            "first.avi",
            "--subtitle",
            "captions.srt",
            "--capture",
            "new.png",
        ]
        .into_iter()
        .map(OsString::from);
        let parsed = parse_launch_args(args).expect("valid subtitle launch");
        assert_eq!(parsed.subtitle_path, Some(PathBuf::from("captions.srt")));
        assert!(
            parse_launch_args([OsString::from("--subtitle"), OsString::from("captions.srt")])
                .is_err()
        );
    }

    #[test]
    fn focus_view_launch_keeps_the_media_list_intact() {
        let args = ["first.avi", "--focus-view", "--capture", "focus.png"]
            .into_iter()
            .map(OsString::from);
        let parsed = parse_launch_args(args).expect("valid focus-view capture launch");
        assert_eq!(parsed.media_paths, [PathBuf::from("first.avi")]);
        assert_eq!(parsed.capture_path, Some(PathBuf::from("focus.png")));
        assert!(parsed.focus_view);
        assert!(parse_launch_args([OsString::from("--focus-view")]).is_err());
        assert!(
            parse_launch_args([
                OsString::from("first.avi"),
                OsString::from("--focus-view"),
                OsString::from("--focus-view"),
            ])
            .is_err()
        );
    }
}
