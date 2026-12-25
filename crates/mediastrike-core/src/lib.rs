pub mod playback;
pub mod probe;
pub mod queue;
pub mod scanner;
pub mod subtitles;

#[cfg(feature = "gstreamer")]
pub mod gst_player;

pub use playback::{
    AbLoop, Bookmark, LaunchArgs, PLAYBACK_SPEEDS, STUDIO_SPEEDS, config_dir, format_time,
    format_time_precise, next_speed, parse_launch_args, validate_rate,
};
pub use probe::{EmbeddedSubtitleStream, MediaStreamInfo, probe_media_file};
pub use queue::{MAX_QUEUE_ITEMS, MediaQueue, RepeatMode};
pub use scanner::{
    SUPPORTED_AUDIO_EXTENSIONS, SUPPORTED_VIDEO_EXTENSIONS, file_label, is_audio_only_path,
    is_media_path, matching_queue_index, media_paths_match, scan_media_folder,
};
pub use subtitles::{
    SubtitleCue, active_cues_at, parse_subtitle_content, srt_to_webvtt, validate_subtitle_path,
};
