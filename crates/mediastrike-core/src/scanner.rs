use crate::queue::MAX_QUEUE_ITEMS;
use std::fs;
use std::path::{Path, PathBuf};

pub const SUPPORTED_VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mkv", "avi", "mov", "webm", "wmv", "mpg", "mpeg", "ogv", "ts", "m2ts",
];

pub const SUPPORTED_AUDIO_EXTENSIONS: &[&str] =
    &["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aiff"];

pub fn is_media_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_VIDEO_EXTENSIONS.contains(&lower.as_str())
                || SUPPORTED_AUDIO_EXTENSIONS.contains(&lower.as_str())
        })
}

pub fn is_audio_only_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_AUDIO_EXTENSIONS.contains(&lower.as_str())
        })
}

pub fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn media_paths_match(
    left: &Path,
    left_identity: Option<&Path>,
    right: &Path,
    right_identity: Option<&Path>,
) -> bool {
    left == right
        || left_identity
            .zip(right_identity)
            .is_some_and(|(a, b)| a == b)
}

pub fn matching_queue_index(items: &[PathBuf], path: &Path) -> Option<usize> {
    let identity = fs::canonicalize(path).ok();
    items.iter().position(|item| {
        media_paths_match(
            item,
            fs::canonicalize(item).ok().as_deref(),
            path,
            identity.as_deref(),
        )
    })
}

pub fn scan_media_folder(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir(folder).map_err(|error| format!("Cannot browse folder: {error}"))?;
    let mut files = Vec::new();
    for (seen, entry) in entries.enumerate() {
        if seen >= 10_000 {
            return Err("Folder has too many entries to browse safely".to_owned());
        }
        let entry = entry.map_err(|error| format!("Cannot read folder entry: {error}"))?;
        if !entry
            .file_type()
            .map_err(|error| format!("Cannot inspect folder entry: {error}"))?
            .is_file()
        {
            continue;
        }
        let path = entry.path();
        if !is_media_path(&path) {
            continue;
        }
        files.push(path);
        if files.len() > MAX_QUEUE_ITEMS {
            return Err("Folder has more than 1,000 supported media files".to_owned());
        }
    }
    files.sort_by_key(|path| file_label(path).to_lowercase());
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::{
        is_audio_only_path, is_media_path, matching_queue_index, media_paths_match,
        scan_media_folder,
    };
    use std::path::{Path, PathBuf};

    #[test]
    fn folder_browser_lists_only_regular_supported_media_in_name_order() {
        let folder = std::env::temp_dir().join(format!(
            "mediastrike-browser-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("b.MP4"), b"synthetic").unwrap();
        std::fs::write(folder.join("a.flac"), b"synthetic").unwrap();
        std::fs::write(folder.join("notes.txt"), b"synthetic").unwrap();
        std::fs::create_dir(folder.join("nested.mkv")).unwrap();
        let files = scan_media_folder(&folder).unwrap();
        assert_eq!(
            files
                .iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["a.flac", "b.MP4"]
        );
        assert!(is_media_path(Path::new("voice.OPUS")));
        assert!(is_audio_only_path(Path::new("voice.OPUS")));
        assert!(!is_audio_only_path(Path::new("clip.mp4")));
        assert!(!is_media_path(Path::new("script.exe")));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn browser_matches_relative_queue_path_by_file_identity() {
        let folder = std::env::temp_dir().join(format!(
            "mediastrike-path-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&folder).unwrap();
        let relative = folder.join("clip.mp4");
        std::fs::write(&relative, b"synthetic").unwrap();
        let absolute = std::fs::canonicalize(&relative).unwrap();
        assert!(media_paths_match(
            &relative,
            Some(&absolute),
            &absolute,
            Some(&absolute)
        ));
        assert_eq!(
            matching_queue_index(&[relative.clone(), relative.clone()], &absolute),
            Some(0)
        );
        assert_eq!(
            matching_queue_index(&[PathBuf::from("missing.mp4")], &absolute),
            None
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}
