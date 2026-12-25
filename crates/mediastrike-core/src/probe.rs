use crate::scanner::{file_label, is_audio_only_path};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedSubtitleStream {
    pub stream_index: usize,
    pub codec_name: String,
    pub language: Option<String>,
    pub title: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaStreamInfo {
    pub file_name: String,
    pub container: String,
    pub file_size_bytes: u64,
    pub duration_secs: Option<f64>,
    pub bitrate_kbps: Option<u64>,
    pub video_codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub audio_codec: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u32>,
    pub audio_only: bool,
    pub embedded_subtitles: Vec<EmbeddedSubtitleStream>,
}

pub fn locate_media_tool(binary_stem: &str) -> PathBuf {
    let exe_name = if cfg!(windows) {
        format!("{binary_stem}.exe")
    } else {
        binary_stem.to_owned()
    };
    if let Some(dir) = std::env::var_os("MEDIASTRIKE_FFMPEG_DIR") {
        let candidate = PathBuf::from(dir).join(&exe_name);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(exe_name)
}

fn parse_fraction(raw: &str) -> Option<f64> {
    if let Some((num, den)) = raw.trim().split_once('/') {
        let n: f64 = num.parse().ok()?;
        let d: f64 = den.parse().ok()?;
        if d > 0.0 && n > 0.0 {
            return Some((n / d * 100.0).round() / 100.0);
        }
        None
    } else {
        let val: f64 = raw.trim().parse().ok()?;
        (val > 0.0).then_some(val)
    }
}

pub fn probe_media_file(path: &Path) -> Result<MediaStreamInfo, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    let metadata = fs::metadata(path).map_err(|e| format!("Cannot inspect file: {e}"))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("MEDIA")
        .to_ascii_uppercase();

    let mut info = MediaStreamInfo {
        file_name: file_label(path),
        container: ext,
        file_size_bytes: metadata.len(),
        audio_only: is_audio_only_path(path),
        ..Default::default()
    };

    let ffprobe = locate_media_tool("ffprobe");
    let mut cmd = Command::new(ffprobe);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration,bit_rate:stream=index,codec_type,codec_name,width,height,avg_frame_rate,sample_rate,channels:stream_tags=language,title",
        "-of",
        "compact",
    ])
    .arg(path);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    if let Ok(output) = cmd.output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            parse_ffprobe_compact(&stdout, &mut info);
        }
    }

    if info.video_codec.is_none() && info.audio_codec.is_some() {
        info.audio_only = true;
    }
    Ok(info)
}

fn parse_ffprobe_compact(stdout: &str, info: &mut MediaStreamInfo) {
    let mut sub_ordinal = 0usize;
    for line in stdout.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        let Some(&kind) = parts.first() else {
            continue;
        };
        let kv = |key: &str| -> Option<&str> {
            parts.iter().skip(1).find_map(|entry| {
                let (k, v) = entry.split_once('=')?;
                (k == key && !v.is_empty() && v != "N/A").then_some(v)
            })
        };
        if kind == "format" {
            if let Some(dur) = kv("duration").and_then(|v| v.parse::<f64>().ok()) {
                if dur.is_finite() && dur > 0.0 {
                    info.duration_secs = Some(dur);
                }
            }
            if let Some(bps) = kv("bit_rate").and_then(|v| v.parse::<u64>().ok()) {
                info.bitrate_kbps = Some(bps / 1000);
            }
        } else if kind == "stream" {
            match kv("codec_type") {
                Some("video") if info.video_codec.is_none() => {
                    info.video_codec = kv("codec_name").map(|s| s.to_ascii_uppercase());
                    info.width = kv("width").and_then(|v| v.parse().ok());
                    info.height = kv("height").and_then(|v| v.parse().ok());
                    info.fps = kv("avg_frame_rate").and_then(parse_fraction);
                    info.audio_only = false;
                }
                Some("audio") if info.audio_codec.is_none() => {
                    info.audio_codec = kv("codec_name").map(|s| s.to_ascii_uppercase());
                    info.sample_rate_hz = kv("sample_rate").and_then(|v| v.parse().ok());
                    info.channels = kv("channels").and_then(|v| v.parse().ok());
                }
                Some("subtitle") => {
                    let codec_name = kv("codec_name").unwrap_or("subrip").to_owned();
                    let language = kv("tag:language").map(str::to_owned);
                    let title = kv("tag:title").map(str::to_owned);
                    info.embedded_subtitles.push(EmbeddedSubtitleStream {
                        stream_index: sub_ordinal,
                        codec_name,
                        language,
                        title,
                    });
                    sub_ordinal += 1;
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MediaStreamInfo, parse_ffprobe_compact};

    #[test]
    fn parses_ffprobe_compact_streams_and_subtitles() {
        let sample = "\
stream|index=0|codec_name=h264|codec_type=video|width=1920|height=1080|avg_frame_rate=60/1
stream|index=1|codec_name=aac|codec_type=audio|sample_rate=48000|channels=2
stream|index=2|codec_name=subrip|codec_type=subtitle|tag:language=eng|tag:title=Commentary
format|duration=12.500000|bit_rate=4200000
";
        let mut info = MediaStreamInfo::default();
        parse_ffprobe_compact(sample, &mut info);
        assert_eq!(info.video_codec.as_deref(), Some("H264"));
        assert_eq!(info.width, Some(1920));
        assert_eq!(info.height, Some(1080));
        assert_eq!(info.fps, Some(60.0));
        assert_eq!(info.audio_codec.as_deref(), Some("AAC"));
        assert_eq!(info.sample_rate_hz, Some(48000));
        assert_eq!(info.channels, Some(2));
        assert_eq!(info.duration_secs, Some(12.5));
        assert_eq!(info.bitrate_kbps, Some(4200));
        assert_eq!(info.embedded_subtitles.len(), 1);
        assert_eq!(info.embedded_subtitles[0].language.as_deref(), Some("eng"));
    }
}
