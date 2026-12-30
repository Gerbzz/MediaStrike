//! Pure-Rust port of `modules/gui/qt/dialogs/sout/profiles.hpp` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/sout/profiles.hpp`
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VideoLAN / VLC authors)
//!
//! Defines the built-in Qt Stream Output (`sout`) transcoding profile names
//! (`VIDEO_PROFILE_NAME_LIST`), serialized option strings
//! (`VIDEO_PROFILE_VALUE_LIST`), profile count (`NB_PROFILE`), and safe helpers
//! for looking up and parsing profile option lists.

use crate::prelude::*;

/// Maximum fixed C array row width in `video_profile_name_list[][37]`.
pub const PROFILE_NAME_MAX_BYTES: usize = 37;

/// Built-in transcode profile display names (`video_profile_name_list` in `profiles.hpp`).
pub const VIDEO_PROFILE_NAME_LIST: [&str; 25] = [
    "Video - H.264 + MP3 (MP4)",
    "Video - H.264 + AAC (MP4)",
    "Video - VP80 + Vorbis (Webm)",
    "Video - H.264 + MPGA (TS)",
    "Video - H.265 + AAC (TS)",
    "Video - H.265 + AAC (MP4)",
    "Video - Theora + Vorbis (OGG)",
    "Video - MPEG-2 + MPGA (TS)",
    "Video - WMV + WMA (ASF)",
    "Video - DIV3 + MP3 (ASF)",
    "Audio - AAC (MP4A)",
    "Audio - Vorbis (OGG)",
    "Audio - MP3",
    "Audio - FLAC",
    "Audio - CD (uncompressed)",
    "Video for MPEG4 720p TV/device",
    "Video for MPEG4 1080p TV/device",
    "Video for DivX compatible player",
    "Video for iPod SD",
    "Video for iPod HD/iPhone/PSP",
    "Video for Android SD Low",
    "Video for Android SD High",
    "Video for Android HD",
    "Video for Youtube SD",
    "Video for Youtube HD",
];

/// Built-in transcode profile option strings (`video_profile_value_list` in `profiles.hpp`).
///
/// Upstream note:
/// `!!! Do not add profiles here without widget or muxer alias (see standard.c) support in profile editor !!!`
pub const VIDEO_PROFILE_VALUE_LIST: [&str; 25] = [
    "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=0;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=h264;vcodec_bitrate=0;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "video_enable=yes;video_codec=VP80;vcodec_bitrate=2000;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=webm",
    "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=800;vcodec_qp=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=hevc;vcodec_bitrate=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    "audio_enable=yes;audio_codec=mp4a;video_enable=yes;video_codec=hevc;vcodec_bitrate=0;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=theo;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=ogg",
    "audio_enable=yes;audio_codec=mpga;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=mp2v;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;subtitles_enable=yes;subtitles_codec=dvbs;muxer_mux=ts",
    "audio_enable=yes;audio_codec=wma2;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=WMV2;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=asf",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=DIV3;vcodec_bitrate=800;vcodec_framerate=0;vcodec_width=0;vcodec_height=0;muxer_mux=asf",
    "audio_enable=yes;audio_codec=mp4a;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=vorb;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=ogg",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=mp3",
    "audio_enable=yes;audio_codec=flac;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=flac",
    "audio_enable=yes;audio_codec=s16l;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=wav",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=3500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1920;vcodec_height=1080;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "video_enable=yes;video_codec=DIV3;vcodec_bitrate=900;vcodec_framerate=0;vcodec_width=720;vcodec_height=576;audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;muxer_mux=avi",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=600;vcodec_qp=0;vcodec_framerate=0;vcodec_width=320;vcodec_height=180;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=700;vcodec_qp=0;vcodec_framerate=0;vcodec_width=480;vcodec_height=272;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=24;acodec_channels=1;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=56;vcodec_qp=0;vcodec_framerate=12;vcodec_width=176;vcodec_height=144;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=480;vcodec_height=360;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=192;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=2000;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;vcodec_custom=profile%3Dbaseline;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=800;vcodec_qp=0;vcodec_framerate=0;vcodec_width=640;vcodec_height=480;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
    "audio_enable=yes;audio_codec=mp3;acodec_bitrate=128;acodec_channels=2;acodec_samplerate=44100;video_enable=yes;video_codec=h264;vcodec_bitrate=1500;vcodec_qp=0;vcodec_framerate=0;vcodec_width=1280;vcodec_height=720;subtitles_enable=yes;subtitles_codec=tx3g;muxer_mux=mp4",
];

/// Number of built-in profiles (`NB_PROFILE` in `profiles.hpp`).
pub const NB_PROFILE: usize = VIDEO_PROFILE_VALUE_LIST.len();

/// Pair associating a built-in profile name with its serialized option string.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BuiltinProfile {
    pub name: &'static str,
    pub value: &'static str,
}

/// Structured representation of a serialized Qt `sout` profile string.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SoutProfileSpec {
    pub audio_enable: bool,
    pub audio_codec: Option<String>,
    pub acodec_bitrate: Option<u32>,
    pub acodec_channels: Option<u32>,
    pub acodec_samplerate: Option<u32>,
    pub video_enable: bool,
    pub video_codec: Option<String>,
    pub vcodec_bitrate: Option<u32>,
    pub vcodec_qp: Option<u32>,
    pub vcodec_framerate: Option<u32>,
    pub vcodec_width: Option<u32>,
    pub vcodec_height: Option<u32>,
    pub vcodec_custom: Option<String>,
    pub subtitles_enable: bool,
    pub subtitles_codec: Option<String>,
    pub muxer_mux: Option<String>,
    pub extra: Vec<(String, String)>,
}

impl SoutProfileSpec {
    /// Parses a semicolon-delimited `key=value` profile string from `VIDEO_PROFILE_VALUE_LIST`.
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let mut spec = Self::default();
        for entry in raw.split(';') {
            if entry.is_empty() {
                continue;
            }
            let Some((key, val)) = entry.split_once('=') else {
                return Err(VlcError::InvalidArg(format!(
                    "malformed sout profile entry without '=': {entry}"
                )));
            };
            match key {
                "audio_enable" => spec.audio_enable = parse_yes_no(val)?,
                "audio_codec" => spec.audio_codec = Some(val.to_string()),
                "acodec_bitrate" => spec.acodec_bitrate = Some(parse_u32(key, val)?),
                "acodec_channels" => spec.acodec_channels = Some(parse_u32(key, val)?),
                "acodec_samplerate" => spec.acodec_samplerate = Some(parse_u32(key, val)?),
                "video_enable" => spec.video_enable = parse_yes_no(val)?,
                "video_codec" => spec.video_codec = Some(val.to_string()),
                "vcodec_bitrate" => spec.vcodec_bitrate = Some(parse_u32(key, val)?),
                "vcodec_qp" => spec.vcodec_qp = Some(parse_u32(key, val)?),
                "vcodec_framerate" => spec.vcodec_framerate = Some(parse_u32(key, val)?),
                "vcodec_width" => spec.vcodec_width = Some(parse_u32(key, val)?),
                "vcodec_height" => spec.vcodec_height = Some(parse_u32(key, val)?),
                "vcodec_custom" => spec.vcodec_custom = Some(percent_decode(val)),
                "subtitles_enable" => spec.subtitles_enable = parse_yes_no(val)?,
                "subtitles_codec" => spec.subtitles_codec = Some(val.to_string()),
                "muxer_mux" => spec.muxer_mux = Some(val.to_string()),
                _ => spec.extra.push((key.to_string(), val.to_string())),
            }
        }
        Ok(spec)
    }

    /// Serializes this specification back into a semicolon-delimited `key=value` profile string.
    pub fn to_profile_string(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.audio_enable {
            parts.push("audio_enable=yes".to_string());
        }
        if let Some(ref codec) = self.audio_codec {
            parts.push(format!("audio_codec={codec}"));
        }
        if let Some(v) = self.acodec_bitrate {
            parts.push(format!("acodec_bitrate={v}"));
        }
        if let Some(v) = self.acodec_channels {
            parts.push(format!("acodec_channels={v}"));
        }
        if let Some(v) = self.acodec_samplerate {
            parts.push(format!("acodec_samplerate={v}"));
        }
        if self.video_enable {
            parts.push("video_enable=yes".to_string());
        }
        if let Some(ref codec) = self.video_codec {
            parts.push(format!("video_codec={codec}"));
        }
        if let Some(v) = self.vcodec_bitrate {
            parts.push(format!("vcodec_bitrate={v}"));
        }
        if let Some(v) = self.vcodec_qp {
            parts.push(format!("vcodec_qp={v}"));
        }
        if let Some(v) = self.vcodec_framerate {
            parts.push(format!("vcodec_framerate={v}"));
        }
        if let Some(v) = self.vcodec_width {
            parts.push(format!("vcodec_width={v}"));
        }
        if let Some(v) = self.vcodec_height {
            parts.push(format!("vcodec_height={v}"));
        }
        if let Some(ref custom) = self.vcodec_custom {
            parts.push(format!("vcodec_custom={}", percent_encode_custom(custom)));
        }
        if self.subtitles_enable {
            parts.push("subtitles_enable=yes".to_string());
        }
        if let Some(ref codec) = self.subtitles_codec {
            parts.push(format!("subtitles_codec={codec}"));
        }
        if let Some(ref mux) = self.muxer_mux {
            parts.push(format!("muxer_mux={mux}"));
        }
        for (k, v) in &self.extra {
            parts.push(format!("{k}={v}"));
        }
        parts.join(";")
    }
}

/// Returns a built-in profile by index (`0..NB_PROFILE`).
pub fn builtin_profile(index: usize) -> Option<BuiltinProfile> {
    let name = *VIDEO_PROFILE_NAME_LIST.get(index)?;
    let value = *VIDEO_PROFILE_VALUE_LIST.get(index)?;
    Some(BuiltinProfile { name, value })
}

/// Iterates over all `NB_PROFILE` built-in `(name, value)` pairs.
pub fn builtin_profiles() -> impl Iterator<Item = BuiltinProfile> {
    VIDEO_PROFILE_NAME_LIST
        .iter()
        .zip(VIDEO_PROFILE_VALUE_LIST.iter())
        .map(|(&name, &value)| BuiltinProfile { name, value })
}

/// Looks up a built-in profile option string by exact display name.
pub fn find_profile_by_name(name: &str) -> Option<&'static str> {
    builtin_profiles()
        .find(|p| p.name == name)
        .map(|p| p.value)
}

fn parse_yes_no(val: &str) -> VlcResult<bool> {
    match val {
        "yes" | "true" | "1" => Ok(true),
        "no" | "false" | "0" => Ok(false),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid boolean profile value: {val}"
        ))),
    }
}

fn parse_u32(key: &str, val: &str) -> VlcResult<u32> {
    val.parse::<u32>().map_err(|_| {
        VlcError::InvalidArg(format!("invalid integer value for {key}: {val}"))
    })
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode_custom(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            ';' => out.push_str("%3B"),
            '=' => out.push_str("%3D"),
            '%' => out.push_str("%25"),
            _ => out.push(ch),
        }
    }
    out
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_tables_match_c_dimensions_and_bounds() {
        assert_eq!(NB_PROFILE, 25);
        assert_eq!(VIDEO_PROFILE_NAME_LIST.len(), NB_PROFILE);
        assert_eq!(VIDEO_PROFILE_VALUE_LIST.len(), NB_PROFILE);
        for name in VIDEO_PROFILE_NAME_LIST {
            // Upstream fixed row width is 37 bytes including trailing NUL.
            assert!(name.len() < PROFILE_NAME_MAX_BYTES, "name too long: {name}");
        }
    }

    #[test]
    fn all_builtin_profiles_parse_cleanly() {
        for profile in builtin_profiles() {
            let parsed = SoutProfileSpec::parse(profile.value)
                .unwrap_or_else(|e| panic!("failed to parse {}: {e}", profile.name));
            assert!(parsed.muxer_mux.is_some(), "missing muxer in {}", profile.name);
            assert!(
                parsed.extra.is_empty(),
                "unexpected unknown keys in {}: {:?}",
                profile.name,
                parsed.extra
            );
        }
    }

    #[test]
    fn android_and_audio_profiles_preserve_exact_parameters() {
        let android_low = find_profile_by_name("Video for Android SD Low").unwrap();
        let spec = SoutProfileSpec::parse(android_low).unwrap();
        assert!(spec.audio_enable);
        assert_eq!(spec.audio_codec.as_deref(), Some("mp3"));
        assert_eq!(spec.acodec_bitrate, Some(24));
        assert_eq!(spec.acodec_channels, Some(1));
        assert_eq!(spec.acodec_samplerate, Some(44_100));
        assert!(spec.video_enable);
        assert_eq!(spec.video_codec.as_deref(), Some("h264"));
        assert_eq!(spec.vcodec_bitrate, Some(56));
        assert_eq!(spec.vcodec_framerate, Some(12));
        assert_eq!(spec.vcodec_width, Some(176));
        assert_eq!(spec.vcodec_height, Some(144));
        assert_eq!(spec.vcodec_custom.as_deref(), Some("profile=baseline"));
        assert_eq!(spec.subtitles_codec.as_deref(), Some("tx3g"));
        assert_eq!(spec.muxer_mux.as_deref(), Some("mp4"));
        assert_eq!(spec.to_profile_string(), android_low);

        let aac = find_profile_by_name("Audio - AAC (MP4A)").unwrap();
        let aac_spec = SoutProfileSpec::parse(aac).unwrap();
        assert!(aac_spec.audio_enable);
        assert!(!aac_spec.video_enable);
        assert_eq!(aac_spec.audio_codec.as_deref(), Some("mp4a"));
        assert_eq!(aac_spec.muxer_mux.as_deref(), Some("mp4"));
    }

    #[test]
    fn invalid_profile_entries_return_errors() {
        assert!(SoutProfileSpec::parse("audio_enable=maybe").is_err());
        assert!(SoutProfileSpec::parse("vcodec_bitrate=fast").is_err());
        assert!(SoutProfileSpec::parse("missing_equals").is_err());
        assert!(builtin_profile(NB_PROFILE).is_none());
        assert!(find_profile_by_name("Nonexistent Profile").is_none());
    }
}
