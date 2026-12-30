use mediastrike_core::{
    MAX_QUEUE_ITEMS, MediaQueue, RepeatMode, config_dir, file_label, is_audio_only_path,
    matching_queue_index, parse_launch_args, parse_subtitle_content, probe_media_file,
    scan_media_folder, srt_to_webvtt, validate_subtitle_path,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
fn get_vlc_engine_info() -> serde_json::Value {
    use vlc_rust::prelude::*;
    serde_json::json!({
        "crateName": "vlc-rust",
        "portedModules": env!("VLC_PORT_COUNT").parse::<usize>().unwrap(),
        "totalVlcFiles": 3334,
        "pureRust": true,
        "fourccSample": VlcFourcc::from_bytes(*b"H264").to_string(),
    })
}

fn is_stream(path: &Path) -> bool {
    let value = path.to_string_lossy();
    value.starts_with("https://") || value.starts_with("http://")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntryDto {
    pub index: usize,
    pub path: String,
    pub name: String,
    pub extension: String,
    pub audio_only: bool,
    pub size_bytes: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshotDto {
    pub items: Vec<QueueEntryDto>,
    pub current: Option<usize>,
    pub repeat: String,
    pub max_items: usize,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleCueDto {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedSubtitleDto {
    pub path: String,
    pub label: String,
    pub webvtt: String,
    pub cues: Vec<SubtitleCueDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedSubtitleDto {
    pub stream_index: usize,
    pub codec_name: String,
    pub language: Option<String>,
    pub title: Option<String>,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbedMediaDto {
    pub path: String,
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
    pub embedded_subtitles: Vec<EmbeddedSubtitleDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPrefsDto {
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub repeat: String,
    pub show_left_panel: bool,
    pub left_tab: String,
    pub left_width: f64,
    pub show_queue_panel: bool,
    pub right_width: f64,
    pub recent_files: Vec<String>,
    pub last_folder: Option<String>,
}

impl Default for SessionPrefsDto {
    fn default() -> Self {
        Self {
            volume: 0.8,
            muted: false,
            speed: 1.0,
            repeat: "off".to_owned(),
            show_left_panel: false,
            left_tab: "browser".to_owned(),
            left_width: 280.0,
            show_queue_panel: false,
            right_width: 344.0,
            recent_files: Vec::new(),
            last_folder: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchStateDto {
    pub queue: QueueSnapshotDto,
    pub initial_subtitle: Option<LoadedSubtitleDto>,
    pub initial_subtitle_error: Option<String>,
    pub focus_view: bool,
    pub prefs: SessionPrefsDto,
    pub config_dir: String,
}

struct AppState {
    queue: MediaQueue,
    initial_subtitle: Option<LoadedSubtitleDto>,
    initial_subtitle_error: Option<String>,
    focus_view: bool,
    prefs: SessionPrefsDto,
}

fn entry_dto(index: usize, path: &Path) -> QueueEntryDto {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("FILE")
        .to_ascii_uppercase();
    let size_bytes = if is_stream(path) {
        None
    } else {
        fs::metadata(path).ok().map(|m| m.len())
    };
    QueueEntryDto {
        index,
        path: path.to_string_lossy().into_owned(),
        name: file_label(path),
        extension: ext,
        audio_only: is_audio_only_path(path),
        size_bytes,
    }
}

fn snapshot_queue(queue: &MediaQueue, warning: Option<String>) -> QueueSnapshotDto {
    QueueSnapshotDto {
        items: queue
            .items()
            .iter()
            .enumerate()
            .map(|(i, p)| entry_dto(i, p))
            .collect(),
        current: queue.current(),
        repeat: queue.repeat().as_key().to_owned(),
        max_items: MAX_QUEUE_ITEMS,
        warning,
    }
}

fn session_prefs_path() -> PathBuf {
    config_dir().join("session.json")
}

fn load_prefs_from_disk() -> SessionPrefsDto {
    let path = session_prefs_path();
    let Ok(bytes) = fs::read(path) else {
        return SessionPrefsDto::default();
    };
    let mut prefs: SessionPrefsDto = serde_json::from_slice(&bytes).unwrap_or_default();
    prefs.volume = prefs.volume.clamp(0.0, 1.0);
    if !(0.5..=2.0).contains(&prefs.speed) {
        prefs.speed = 1.0;
    }
    prefs.left_width = prefs.left_width.clamp(260.0, 440.0);
    prefs.right_width = prefs.right_width.clamp(265.0, 440.0);
    prefs.recent_files.retain(|item| Path::new(item).is_file());
    prefs.recent_files.truncate(12);
    prefs.last_folder = prefs.last_folder.filter(|dir| Path::new(dir).is_dir());
    prefs
}

fn load_subtitle_from_path(path: &Path) -> Result<LoadedSubtitleDto, String> {
    let canonical = validate_subtitle_path(path)?;
    let is_vtt = canonical
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("vtt"));
    let raw = fs::read_to_string(&canonical)
        .map_err(|e| format!("Subtitle loading failed: cannot read UTF-8 text ({e})"))?;
    let cues = parse_subtitle_content(&raw, is_vtt)?;
    let webvtt = srt_to_webvtt(&cues, 0.0);
    Ok(LoadedSubtitleDto {
        path: canonical.to_string_lossy().into_owned(),
        label: file_label(&canonical),
        webvtt,
        cues: cues
            .into_iter()
            .map(|c| SubtitleCueDto {
                start_secs: c.start_secs,
                end_secs: c.end_secs,
                text: c.text,
            })
            .collect(),
    })
}

#[tauri::command]
fn get_launch_state(state: State<'_, Mutex<AppState>>) -> Result<LaunchStateDto, String> {
    let guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    Ok(LaunchStateDto {
        queue: snapshot_queue(&guard.queue, None),
        initial_subtitle: guard.initial_subtitle.clone(),
        initial_subtitle_error: guard.initial_subtitle_error.clone(),
        focus_view: guard.focus_view,
        prefs: guard.prefs.clone(),
        config_dir: config_dir().to_string_lossy().into_owned(),
    })
}

#[tauri::command]
fn enqueue_paths(
    paths: Vec<String>,
    play_new: bool,
    state: State<'_, Mutex<AppState>>,
) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    let valid_files: Vec<PathBuf> = paths
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| is_stream(p) || p.is_file())
        .collect();
    if valid_files.is_empty() {
        return Err("No media was added to the queue".to_owned());
    }
    let requested = valid_files.len();
    let Some(first) = guard.queue.enqueue(valid_files) else {
        return Err("The session queue is full (1,000 files)".to_owned());
    };
    let added = guard.queue.items().len() - first;
    if play_new || guard.queue.current().is_none() {
        guard.queue.select(first);
    }
    let warning = (added < requested).then(|| "The session queue is full (1,000 files)".to_owned());
    Ok(snapshot_queue(&guard.queue, warning))
}

#[tauri::command]
fn open_or_select_path(
    path: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    let target = PathBuf::from(&path);
    if !target.is_file() {
        return Err(format!("File not found: {}", target.display()));
    }
    if let Some(existing) = matching_queue_index(guard.queue.items(), &target) {
        guard.queue.select(existing);
        return Ok(snapshot_queue(&guard.queue, None));
    }
    let Some(first) = guard.queue.enqueue(vec![target]) else {
        return Err("The session queue is full (1,000 files)".to_owned());
    };
    guard.queue.select(first);
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
fn queue_select(
    index: usize,
    state: State<'_, Mutex<AppState>>,
) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    if !guard.queue.select(index) {
        return Err("Selected track index is out of range".to_owned());
    }
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
fn queue_step(
    direction: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    let next = match direction.as_str() {
        "next" => guard.queue.next_index(),
        "prev" => guard.queue.previous_index(),
        "finished" => guard.queue.finished_index(),
        _ => None,
    };
    if let Some(idx) = next {
        guard.queue.select(idx);
    }
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
fn queue_remove(
    index: usize,
    state: State<'_, Mutex<AppState>>,
) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    guard.queue.remove(index);
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
fn queue_move(
    from: usize,
    to: usize,
    state: State<'_, Mutex<AppState>>,
) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    guard.queue.move_item(from, to);
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
fn queue_clear(state: State<'_, Mutex<AppState>>) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    guard.queue.clear();
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
fn queue_cycle_repeat(state: State<'_, Mutex<AppState>>) -> Result<QueueSnapshotDto, String> {
    let mut guard = state
        .lock()
        .map_err(|_| "Session lock poisoned".to_owned())?;
    guard.queue.cycle_repeat();
    Ok(snapshot_queue(&guard.queue, None))
}

#[tauri::command]
async fn scan_folder(folder: String) -> Result<Vec<QueueEntryDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let files = scan_media_folder(Path::new(&folder))?;
        Ok(files
            .iter()
            .enumerate()
            .map(|(i, p)| entry_dto(i, p))
            .collect())
    })
    .await
    .map_err(|e| format!("Folder scan task failed: {e}"))?
}

#[tauri::command]
async fn probe_media(path: String) -> Result<ProbedMediaDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let info = probe_media_file(Path::new(&path))?;
        Ok(ProbedMediaDto {
            path,
            file_name: info.file_name,
            container: info.container,
            file_size_bytes: info.file_size_bytes,
            duration_secs: info.duration_secs,
            bitrate_kbps: info.bitrate_kbps,
            video_codec: info.video_codec,
            width: info.width,
            height: info.height,
            fps: info.fps,
            audio_codec: info.audio_codec,
            sample_rate_hz: info.sample_rate_hz,
            channels: info.channels,
            audio_only: info.audio_only,
            embedded_subtitles: info
                .embedded_subtitles
                .into_iter()
                .map(|sub| {
                    let mut label = format!("Track {}", sub.stream_index + 1);
                    if let Some(title) = &sub.title {
                        label.push_str(&format!(" · {title}"));
                    } else if let Some(lang) = &sub.language {
                        label.push_str(&format!(" · {}", lang.to_ascii_uppercase()));
                    }
                    EmbeddedSubtitleDto {
                        stream_index: sub.stream_index,
                        codec_name: sub.codec_name,
                        language: sub.language,
                        title: sub.title,
                        label,
                    }
                })
                .collect(),
        })
    })
    .await
    .map_err(|e| format!("Media probe task failed: {e}"))?
}

#[tauri::command]
async fn load_subtitle_file(path: String) -> Result<LoadedSubtitleDto, String> {
    tauri::async_runtime::spawn_blocking(move || load_subtitle_from_path(Path::new(&path)))
        .await
        .map_err(|e| format!("Subtitle load task failed: {e}"))?
}

#[tauri::command]
async fn extract_embedded_subtitle(
    media_path: String,
    stream_index: usize,
) -> Result<LoadedSubtitleDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let media = Path::new(&media_path);
        if !media.is_file() {
            return Err(format!("Media file not found: {}", media.display()));
        }
        let ffmpeg = mediastrike_core::probe::locate_media_tool("ffmpeg");
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-v", "error", "-i"]).arg(media).args([
            "-map",
            &format!("0:s:{stream_index}"),
            "-f",
            "webvtt",
            "-",
        ]);

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let output = cmd
            .output()
            .map_err(|e| format!("Embedded subtitle extraction requires ffmpeg ({e})"))?;
        if !output.status.success() {
            return Err(format!(
                "Could not extract subtitle track {}: {}",
                stream_index + 1,
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let vtt = String::from_utf8_lossy(&output.stdout).into_owned();
        let cues = parse_subtitle_content(&vtt, true)?;
        Ok(LoadedSubtitleDto {
            path: format!("embedded:{stream_index}"),
            label: format!("Embedded track {}", stream_index + 1),
            webvtt: vtt,
            cues: cues
                .into_iter()
                .map(|c| SubtitleCueDto {
                    start_secs: c.start_secs,
                    end_secs: c.end_secs,
                    text: c.text,
                })
                .collect(),
        })
    })
    .await
    .map_err(|e| format!("Subtitle extraction task failed: {e}"))?
}

#[tauri::command]
fn save_session_prefs(
    prefs: SessionPrefsDto,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    {
        let mut guard = state
            .lock()
            .map_err(|_| "Session lock poisoned".to_owned())?;
        guard.queue.set_repeat(RepeatMode::from_key(&prefs.repeat));
        guard.prefs = prefs.clone();
    }
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create config folder: {e}"))?;
    let json = serde_json::to_vec_pretty(&prefs).map_err(|e| e.to_string())?;
    let tmp = dir.join("session.json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Cannot write session preferences: {e}"))?;
    fs::rename(&tmp, dir.join("session.json"))
        .map_err(|e| format!("Cannot commit session preferences: {e}"))?;
    Ok(())
}

pub fn run() {
    let mut prefs = load_prefs_from_disk();
    let mut queue = MediaQueue::default();
    queue.set_repeat(RepeatMode::from_key(&prefs.repeat));

    let mut initial_subtitle = None;
    let mut initial_subtitle_error = None;
    let mut focus_view = false;

    if let Ok(parsed) = parse_launch_args(std::env::args_os().skip(1)) {
        let valid: Vec<PathBuf> = parsed
            .media_paths
            .into_iter()
            .filter(|p| p.is_file())
            .collect();
        if let Some(first) = queue.enqueue(valid) {
            queue.select(first);
            focus_view = parsed.focus_view;
            if let Some(first_path) = queue.path(first) {
                let s = first_path.to_string_lossy().into_owned();
                prefs.recent_files.retain(|x| x != &s);
                prefs.recent_files.insert(0, s);
                prefs.recent_files.truncate(12);
            }
        }
        if let Some(sub_path) = parsed.subtitle_path {
            match load_subtitle_from_path(&sub_path) {
                Ok(sub) => initial_subtitle = Some(sub),
                Err(err) => initial_subtitle_error = Some(err),
            }
        }
    }

    let app_state = AppState {
        queue,
        initial_subtitle,
        initial_subtitle_error,
        focus_view,
        prefs,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(app_state))
        .invoke_handler(tauri::generate_handler![
            get_vlc_engine_info,
            get_launch_state,
            enqueue_paths,
            open_or_select_path,
            queue_select,
            queue_step,
            queue_remove,
            queue_move,
            queue_clear,
            queue_cycle_repeat,
            scan_folder,
            probe_media,
            load_subtitle_file,
            extract_embedded_subtitle,
            save_session_prefs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MediaStrike desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_command_reports_linked_port_and_fourcc() {
        let info = get_vlc_engine_info();
        assert_eq!(info["crateName"], "vlc-rust");
        assert_eq!(info["portedModules"], 3334);
        assert_eq!(info["totalVlcFiles"], 3334);
        assert_eq!(info["pureRust"], true);
        assert_eq!(info["fourccSample"], "H264");
    }
}
