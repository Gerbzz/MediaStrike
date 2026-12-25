use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct SubtitleCue {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

pub fn validate_subtitle_path(path: &Path) -> Result<PathBuf, String> {
    if !path.is_file() {
        return Err(format!("Subtitle file not found: {}", path.display()));
    }
    let supported = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("srt") || extension.eq_ignore_ascii_case("vtt")
        });
    if !supported {
        return Err("Only local .srt and .vtt subtitle files are supported".to_owned());
    }
    let meta = fs::metadata(path).map_err(|error| error.to_string())?;
    if meta.len() == 0 {
        return Err("Subtitle file is empty".to_owned());
    }
    if meta.len() > 8 * 1024 * 1024 {
        return Err("Subtitle file exceeds the 8 MiB safety limit".to_owned());
    }
    path.canonicalize()
        .map_err(|error| format!("Cannot resolve subtitle file: {error}"))
}

pub fn parse_timestamp_secs(raw: &str) -> Option<f64> {
    let token = raw.trim().split_whitespace().next()?;
    let normalized = token.replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    match parts.as_slice() {
        [hours, mins, secs] => {
            let h: f64 = hours.parse().ok()?;
            let m: f64 = mins.parse().ok()?;
            let s: f64 = secs.parse().ok()?;
            if !h.is_finite() || !m.is_finite() || !s.is_finite() || m >= 60.0 || s >= 60.0 {
                return None;
            }
            Some(h * 3600.0 + m * 60.0 + s)
        }
        [mins, secs] => {
            let m: f64 = mins.parse().ok()?;
            let s: f64 = secs.parse().ok()?;
            if !m.is_finite() || !s.is_finite() || s >= 60.0 {
                return None;
            }
            Some(m * 60.0 + s)
        }
        _ => None,
    }
}

fn strip_inline_markup(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_tag = false;
    for ch in line.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

pub fn parse_subtitle_content(content: &str, is_vtt: bool) -> Result<Vec<SubtitleCue>, String> {
    let cleaned = content.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if cleaned.trim().is_empty() {
        return Err("Subtitle file is empty".to_owned());
    }
    if is_vtt && !cleaned.trim_start().starts_with("WEBVTT") {
        return Err("Subtitle loading failed: WebVTT file must start with WEBVTT".to_owned());
    }

    let mut cues = Vec::new();
    for block in cleaned.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        if lines[0].starts_with("WEBVTT")
            || lines[0].starts_with("NOTE")
            || lines[0].starts_with("STYLE")
        {
            continue;
        }
        let timing_idx = lines.iter().position(|line| line.contains("-->"));
        let Some(idx) = timing_idx else {
            continue;
        };
        let (left, right) = lines[idx]
            .split_once("-->")
            .ok_or_else(|| "Subtitle loading failed: malformed timing line".to_owned())?;
        let start_secs = parse_timestamp_secs(left)
            .ok_or_else(|| "Subtitle loading failed: invalid cue start time".to_owned())?;
        let end_secs = parse_timestamp_secs(right)
            .ok_or_else(|| "Subtitle loading failed: invalid cue end time".to_owned())?;
        if end_secs < start_secs {
            return Err("Subtitle loading failed: cue end precedes start".to_owned());
        }
        let text_lines: Vec<String> = lines[idx + 1..]
            .iter()
            .map(|line| strip_inline_markup(line))
            .filter(|line| !line.is_empty())
            .collect();
        if !text_lines.is_empty() {
            cues.push(SubtitleCue {
                start_secs,
                end_secs,
                text: text_lines.join("\n"),
            });
        }
    }

    if cues.is_empty() {
        return Err("Subtitle loading failed: no valid subtitle cues found".to_owned());
    }
    Ok(cues)
}

pub fn format_vtt_timestamp(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let total_ms = (clamped * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    format!("{hours:02}:{mins:02}:{secs:02}.{ms:03}")
}

pub fn srt_to_webvtt(cues: &[SubtitleCue], offset_secs: f64) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for (idx, cue) in cues.iter().enumerate() {
        let start = (cue.start_secs + offset_secs).max(0.0);
        let end = (cue.end_secs + offset_secs).max(start);
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_vtt_timestamp(start),
            format_vtt_timestamp(end),
            cue.text
        ));
    }
    out
}

pub fn active_cues_at(cues: &[SubtitleCue], position_secs: f64, offset_secs: f64) -> Vec<String> {
    let shifted = position_secs - offset_secs;
    cues.iter()
        .filter(|cue| shifted >= cue.start_secs && shifted <= cue.end_secs)
        .map(|cue| cue.text.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{active_cues_at, parse_subtitle_content, srt_to_webvtt, validate_subtitle_path};
    use std::path::Path;

    #[test]
    fn missing_subtitle_file_has_a_clear_error() {
        let error = validate_subtitle_path(Path::new("missing-subtitle-file.srt")).unwrap_err();
        assert!(error.starts_with("Subtitle file not found:"));
    }

    #[test]
    fn parses_srt_and_vtt_and_rejects_malformed_files() {
        let srt = "1\n00:00:01,250 --> 00:00:04,500\n<i>Smoke</i> CT spawn\n";
        let cues = parse_subtitle_content(srt, false).unwrap();
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].text, "Smoke CT spawn");
        assert_eq!(active_cues_at(&cues, 2.0, 0.0), vec!["Smoke CT spawn"]);
        assert!(active_cues_at(&cues, 0.5, 0.0).is_empty());

        let vtt = srt_to_webvtt(&cues, 0.5);
        assert!(vtt.starts_with("WEBVTT"));
        let vtt_cues = parse_subtitle_content(&vtt, true).unwrap();
        assert!((vtt_cues[0].start_secs - 1.75).abs() < 0.01);

        assert!(parse_subtitle_content("not a subtitle file", false).is_err());
        assert!(
            parse_subtitle_content("1\n00:00:01.000 --> 00:00:02.000\nMissing header", true)
                .is_err()
        );
    }
}
