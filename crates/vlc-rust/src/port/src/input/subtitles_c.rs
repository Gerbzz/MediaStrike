//! Pure-Rust port of `videolan/vlc` `src/input/subtitles.c` (subtitle detection).
//!
//! Upstream provenance:
//! - Source file: `src/input/subtitles.c`
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman <hartman at videolan.org> (adapted from MPlayer)
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::cmp::Ordering;
use std::fs;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use crate::prelude::*;

/// The possible extensions for subtitle files we support (`SLAVE_SPU_EXTENSIONS`),
/// in alphabetical order.
pub const SLAVE_SPU_EXTENSIONS: &[&str] = &[
    "aqt", "ass", "cdg", "dks", "idx", "jss", "mpl2", "mpsub", "pjs", "psb", "rt", "sami", "sbv",
    "scc", "smi", "srt", "ssa", "stl", "sub", "tt", "ttml", "usf", "vtt", "webvtt",
];

/// Alias matching `sub_exts` in `src/input/subtitles.c`.
pub const SUB_EXTS: &[&str] = SLAVE_SPU_EXTENSIONS;

/// Input item slave kind (`enum slave_type` from `include/vlc_input_item.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SlaveType {
    Spu,
    Generic,
}

/// Input item slave matching priority (`enum slave_priority` from `include/vlc_input_item.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum SlavePriority {
    MatchNone = 1,
    MatchRight = 2,
    MatchLeft = 3,
    MatchAll = 4,
    User = 5,
}

impl SlavePriority {
    /// Returns the integer priority value used by `sub-autodetect-fuzzy`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts an integer priority value into a `SlavePriority`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::MatchNone),
            2 => Some(Self::MatchRight),
            3 => Some(Self::MatchLeft),
            4 => Some(Self::MatchAll),
            5 => Some(Self::User),
            _ => None,
        }
    }
}

/// Detected or attached input slave descriptor (`input_item_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemSlave {
    pub slave_type: SlaveType,
    pub priority: SlavePriority,
    pub forced: bool,
    pub uri: String,
}

impl InputItemSlave {
    /// Creates a new `InputItemSlave` (`input_item_slave_New`).
    pub fn new(uri: impl Into<String>, slave_type: SlaveType, priority: SlavePriority) -> Self {
        Self {
            slave_type,
            priority,
            forced: false,
            uri: uri.into(),
        }
    }
}

/// Returns `s` with its trailing `.ext` removed, if any.
pub fn filename_strip_ext(s: &str) -> &str {
    match s.rfind('.') {
        Some(idx) => &s[..idx],
        None => s,
    }
}

/// Removes the file extension from `s` in place (`filename_strip_ext_inplace`).
pub fn filename_strip_ext_inplace(s: &mut String) {
    if let Some(idx) = s.rfind('.') {
        s.truncate(idx);
    }
}

/// Trims leading/trailing non-alphanumeric characters, collapses internal runs
/// of non-alphanumeric characters into a single `' '`, and lowercases all
/// alphanumeric characters (`filename_trim_inplace` semantics).
pub fn filename_trim(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut seen_alnum = false;
    let mut pending_space = false;

    for ch in s.chars() {
        if ch.is_alphanumeric() {
            if seen_alnum && pending_space {
                out.push(' ');
            }
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            seen_alnum = true;
            pending_space = false;
        } else if seen_alnum {
            pending_space = true;
        }
    }

    out
}

/// Trims special characters from a filename in place (`filename_trim_inplace`).
pub fn filename_trim_inplace(s: &mut String) {
    *s = filename_trim(s);
}

/// Returns `true` if `s` contains no alphanumeric characters (`whiteonly`).
pub fn whiteonly(s: &str) -> bool {
    !s.chars().any(|c| c.is_alphanumeric())
}

/// Compares two slaves lexicographically by their URI (`slave_strcmp`).
pub fn slave_strcmp(a: &InputItemSlave, b: &InputItemSlave) -> Ordering {
    a.uri.cmp(&b.uri)
}

/// Checks whether a filename ends with a supported subtitle extension (`subtitles_Filter`).
pub fn subtitles_filter(dir_content: &str) -> bool {
    let Some((_, ext)) = dir_content.rsplit_once('.') else {
        return false;
    };
    if ext.is_empty() {
        return false;
    }
    SUB_EXTS.iter().any(|&known| known.eq_ignore_ascii_case(ext))
}

/// Converts a comma-separated list of directory paths (`psz_path`) into a list of
/// directories to search, prepending `dir` to entries starting with `'.'`
/// (`paths_to_list`).
pub fn paths_to_list(dir: &str, path: &str) -> Vec<String> {
    let mut subdirs = Vec::new();
    let mut rest = path;

    while !rest.is_empty() {
        let (subdir, next) = match rest.find(',') {
            Some(idx) => {
                let s = &rest[..idx];
                let after = rest[idx + 1..].trim_start_matches(' ');
                (s, after)
            }
            None => (rest, ""),
        };

        if subdir.starts_with('.') {
            subdirs.push(format!("{dir}{subdir}"));
        } else {
            subdirs.push(subdir.to_string());
        }

        rest = next;
    }

    subdirs
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return None;
            }
            out.push(decoded);
            i += 3;
        } else {
            if bytes[i] == 0 {
                return None;
            }
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8(out).ok()
}

fn percent_encode_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let keep = matches!(
            b,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':'
        );
        if keep {
            out.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Converts a `file://` URI into a local filesystem path (`vlc_uri2path`).
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    if uri.len() < 7 || !uri[..7].eq_ignore_ascii_case("file://") {
        return None;
    }

    let mut rest = &uri[7..];
    if let Some(idx) = rest.find(['?', '#']) {
        rest = &rest[..idx];
    }

    let raw_path = if rest.starts_with('/') {
        percent_decode(rest)?
    } else {
        let (auth, path_after_slash) = rest.split_once('/')?;
        let decoded_tail = percent_decode(path_after_slash)?;
        if auth.eq_ignore_ascii_case("localhost") {
            format!("/{decoded_tail}")
        } else if cfg!(windows) && !auth.is_empty() {
            let decoded_auth = percent_decode(auth)?;
            let win_tail = decoded_tail.replace('/', "\\");
            return Some(PathBuf::from(format!("\\\\{decoded_auth}\\{win_tail}")));
        } else {
            return None;
        }
    };

    let normalized = {
        let bytes = raw_path.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':'
        {
            &raw_path[1..]
        } else {
            &raw_path[..]
        }
    };

    if cfg!(windows) {
        Some(PathBuf::from(normalized.replace('/', "\\")))
    } else {
        Some(PathBuf::from(normalized))
    }
}

/// Converts a local filesystem path into a `file://` URI (`vlc_path2uri`).
pub fn path_to_uri(path: &Path) -> Option<String> {
    let raw = path.to_str()?;
    let slash_path = if cfg!(windows) {
        raw.replace('\\', "/")
    } else {
        raw.to_string()
    };

    if let Some(unc) = slash_path.strip_prefix("//") {
        let encoded = percent_encode_path(unc);
        return Some(format!("file://{encoded}"));
    }

    let encoded = percent_encode_path(&slash_path);
    if encoded.starts_with('/') {
        Some(format!("file://{encoded}"))
    } else {
        Some(format!("file:///{encoded}"))
    }
}

fn split_uri_stem_and_ext(uri: &str) -> Option<(&str, &str)> {
    let last_slash = uri.rfind('/');
    let dot = uri.rfind('.')?;
    if let Some(slash) = last_slash {
        if dot <= slash {
            return None;
        }
    }
    Some((&uri[..dot], &uri[dot + 1..]))
}

/// Detects subtitle files matching `media_uri` in its directory and optional
/// comma-separated `sub_paths` subdirectories (`subtitles_Detect`).
///
/// Mirrors `subtitles_Detect()` in `src/input/subtitles.c`:
/// - Returns `Err(VlcError::Generic(_))` when `fuzzy == 0` or `media_uri` does not
///   resolve to a local file path with a directory separator.
/// - Scans the media file's own directory first, then each non-duplicate subdirectory
///   from `paths_to_list`.
/// - Scores candidate subtitle files with [`SlavePriority::MatchAll`],
///   [`SlavePriority::MatchLeft`], [`SlavePriority::MatchRight`], or
///   [`SlavePriority::MatchNone`].
/// - Rejects `.sub` slaves when a matching `.idx` slave is present, and rejects
///   `.cdg` slaves with priority below [`SlavePriority::MatchAll`].
/// - Sorts `slaves` lexicographically by URI.
pub fn subtitles_detect(
    fuzzy: i32,
    sub_paths: Option<&str>,
    media_uri: &str,
    slaves: &mut Vec<InputItemSlave>,
) -> VlcResult<()> {
    if fuzzy == 0 {
        return Err(VlcError::Generic(
            "subtitle autodetection disabled (fuzzy == 0)".to_string(),
        ));
    }

    let fname_ext_buf = uri_to_path(media_uri)
        .ok_or_else(|| VlcError::Generic("media URI is not a local file path".to_string()))?;
    let fname_ext = fname_ext_buf
        .to_str()
        .ok_or_else(|| VlcError::Generic("media path is not valid UTF-8".to_string()))?;

    let sep_pos = fname_ext
        .rfind(|c| c == '/' || c == MAIN_SEPARATOR)
        .ok_or_else(|| {
            VlcError::Generic("media path has no directory separator".to_string())
        })?;

    // Keep the trailing directory separator in `f_dir`, matching `subtitles.c`.
    let f_dir = &fname_ext[..=sep_pos];
    let f_fname = &fname_ext[sep_pos + 1..];
    let f_fname_trim = filename_trim(filename_strip_ext(f_fname));

    let subdirs = sub_paths.map(|p| paths_to_list(f_dir, p)).unwrap_or_default();

    for j in -1..(subdirs.len() as isize) {
        let psz_dir: &str = if j < 0 {
            f_dir
        } else {
            let candidate = &subdirs[j as usize];
            if candidate == f_dir || candidate.is_empty() {
                continue;
            }
            candidate.as_str()
        };

        let Ok(entries) = fs::read_dir(psz_dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let file_name_os = entry.file_name();
            let Some(psz_name) = file_name_os.to_str() else {
                continue;
            };

            if psz_name.starts_with('.') || !subtitles_filter(psz_name) {
                continue;
            }

            let tmp_fname_trim = filename_trim(filename_strip_ext(psz_name));
            let mut i_prio = 0i32;

            if tmp_fname_trim == f_fname_trim {
                i_prio = SlavePriority::MatchAll.as_i32();
            } else if let Some(pos) = tmp_fname_trim.find(&f_fname_trim) {
                let after = &tmp_fname_trim[pos + f_fname_trim.len()..];
                if whiteonly(after) {
                    i_prio = SlavePriority::MatchRight.as_i32();
                } else {
                    i_prio = SlavePriority::MatchLeft.as_i32();
                }
            } else if j == -1 {
                i_prio = SlavePriority::MatchNone.as_i32();
            }

            if i_prio >= fuzzy {
                let candidate_path = Path::new(psz_dir).join(psz_name);
                if candidate_path == fname_ext_buf {
                    continue;
                }
                let Ok(meta) = fs::metadata(&candidate_path) else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }

                if let Some(uri) = path_to_uri(&candidate_path) {
                    let priority = SlavePriority::from_i32(i_prio).unwrap_or(SlavePriority::MatchNone);
                    let mut slave = InputItemSlave::new(uri, SlaveType::Spu, priority);
                    slave.forced = true;
                    slaves.push(slave);
                }
            }
        }
    }

    // Post-filtering: reject `.sub` if matching `.idx` exists, and reject `.cdg`
    // if priority < MatchAll.
    let mut reject = vec![false; slaves.len()];
    for i in 0..slaves.len() {
        let Some((stem, ext)) = split_uri_stem_and_ext(&slaves[i].uri) else {
            continue;
        };

        if ext.eq_ignore_ascii_case("sub") {
            for (k, other) in slaves.iter().enumerate() {
                if reject[k] {
                    continue;
                }
                let Some((other_stem, other_ext)) = split_uri_stem_and_ext(&other.uri) else {
                    continue;
                };
                if stem.eq_ignore_ascii_case(other_stem) && other_ext.eq_ignore_ascii_case("idx") {
                    reject[i] = true;
                    break;
                }
            }
        } else if ext.eq_ignore_ascii_case("cdg") && slaves[i].priority < SlavePriority::MatchAll {
            reject[i] = true;
        }
    }

    let mut idx = 0usize;
    slaves.retain(|_| {
        let keep = !reject[idx];
        idx += 1;
        keep
    });

    slaves.sort_by(slave_strcmp);
    Ok(())
}

/// Convenience wrapper around [`subtitles_detect`] returning a newly populated list.
pub fn detect_subtitles(
    fuzzy: i32,
    sub_paths: Option<&str>,
    media_uri: &str,
) -> VlcResult<Vec<InputItemSlave>> {
    let mut slaves = Vec::new();
    subtitles_detect(fuzzy, sub_paths, media_uri, &mut slaves)?;
    Ok(slaves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_subtitles_filter_extensions() {
        assert!(subtitles_filter("movie.srt"));
        assert!(subtitles_filter("MOVIE.SRT"));
        assert!(subtitles_filter("track.WebVTT"));
        assert!(subtitles_filter("karaoke.cdg"));
        assert!(subtitles_filter(".srt"));
        assert!(!subtitles_filter("movie.mkv"));
        assert!(!subtitles_filter("movie"));
        assert!(!subtitles_filter("movie."));
    }

    #[test]
    fn test_filename_strip_trim_and_whiteonly() {
        let mut name = String::from("...My.Movie_(2024)--[1080p].mkv");
        filename_strip_ext_inplace(&mut name);
        assert_eq!(name, "...My.Movie_(2024)--[1080p]");
        filename_trim_inplace(&mut name);
        assert_eq!(name, "my movie 2024 1080p");

        assert_eq!(filename_trim("___---..."), "");
        assert!(whiteonly("  --_!! "));
        assert!(!whiteonly("  en "));
    }

    #[test]
    fn test_paths_to_list() {
        let dir = "/movies/";
        let list = paths_to_list(dir, "., ./subs, subtitles, /opt/subs");
        assert_eq!(
            list,
            vec![
                "/movies/.",
                "/movies/./subs",
                "subtitles",
                "/opt/subs"
            ]
        );
        assert!(paths_to_list(dir, "").is_empty());
    }

    #[test]
    fn test_uri_and_path_roundtrip() {
        let base = std::env::temp_dir().join("vlc sub test");
        let file = base.join("Film (2024).mkv");
        let uri = path_to_uri(&file).expect("path_to_uri should succeed");
        assert!(uri.starts_with("file:///"));
        assert!(uri.contains("%20"));
        let decoded = uri_to_path(&uri).expect("uri_to_path should succeed");
        assert_eq!(decoded, file);
        assert_eq!(uri_to_path("https://example.com/video.mkv"), None);
    }

    #[test]
    fn test_subtitles_detect_priorities_and_postfilter() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "vlc_subtitles_c_test_{}_{}",
            std::process::id(),
            nanos
        ));
        let subs_dir = root.join("subs");
        fs::create_dir_all(&subs_dir).expect("create temp dirs");

        let movie = root.join("Great.Film.mkv");
        let files = [
            movie.clone(),
            root.join("Great.Film.srt"),      // MatchAll (4)
            root.join("Great.Film.en.ass"),   // MatchLeft (3)
            root.join("fr.Great.Film.vtt"),   // MatchRight (2)
            root.join("unrelated.smi"),       // MatchNone (1)
            root.join("Great.Film.sub"),      // rejected due to .idx
            root.join("Great.Film.idx"),      // kept (MatchAll)
            root.join("other.cdg"),           // rejected (.cdg with priority < MatchAll)
            root.join("Great.Film.cdg"),      // kept (.cdg with MatchAll)
            subs_dir.join("Great.Film.ssa"),  // subdir MatchAll (4)
            subs_dir.join("ignored_sub.srt"), // subdir unmatched -> priority 0 -> skipped
        ];
        for p in &files {
            fs::write(p, b"test").expect("write dummy file");
        }

        let media_uri = path_to_uri(&movie).expect("movie URI");

        // fuzzy == 0 must error
        assert!(detect_subtitles(0, Some("./subs"), &media_uri).is_err());

        // fuzzy == 1 keeps MatchNone..MatchAll, post-filters .sub/.idx and .cdg
        let detected = detect_subtitles(1, Some("./subs"), &media_uri).expect("detect_subtitles");
        let names: Vec<(&str, SlavePriority)> = detected
            .iter()
            .map(|s| {
                let fname = s.uri.rsplit('/').next().unwrap_or(&s.uri);
                (fname, s.priority)
            })
            .collect();

        assert!(names.contains(&("Great.Film.srt", SlavePriority::MatchAll)));
        assert!(names.contains(&("Great.Film.en.ass", SlavePriority::MatchLeft)));
        assert!(names.contains(&("fr.Great.Film.vtt", SlavePriority::MatchRight)));
        assert!(names.contains(&("unrelated.smi", SlavePriority::MatchNone)));
        assert!(names.contains(&("Great.Film.idx", SlavePriority::MatchAll)));
        assert!(names.contains(&("Great.Film.cdg", SlavePriority::MatchAll)));
        assert!(names.contains(&("Great.Film.ssa", SlavePriority::MatchAll)));
        assert!(!names.iter().any(|(n, _)| *n == "Great.Film.sub"));
        assert!(!names.iter().any(|(n, _)| *n == "other.cdg"));
        assert!(!names.iter().any(|(n, _)| *n == "ignored_sub.srt"));
        assert!(detected.iter().all(|s| s.forced && s.slave_type == SlaveType::Spu));
        assert!(detected.windows(2).all(|w| w[0].uri <= w[1].uri));

        // fuzzy == 3 keeps only MatchLeft and MatchAll
        let strict = detect_subtitles(3, None, &media_uri).expect("detect_subtitles fuzzy=3");
        assert!(strict.iter().all(|s| s.priority >= SlavePriority::MatchLeft));

        let _ = fs::remove_dir_all(&root);
    }
}
