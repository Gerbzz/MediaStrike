//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/audioformat_jni.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_output/android/audioformat_jni.c` (and `audioformat_jni.h`)
//! - Copyright © 2012-2022 VLC authors and VideoLAN, VideoLabs
//! - Authors: Thomas Guillem <thomas@gllm.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Resolves `android.media.AudioFormat` `ENCODING_*` static integer constants once
//! and maps between VLC audio FourCC codecs and Android `AudioFormat` encoding
//! identifiers / capability bitmasks.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Thread name passed to `android_getEnv` in upstream `audioformat_jni.c`.
pub const THREAD_NAME: &str = "android_audio";

/// JNI class descriptor for `android.media.AudioFormat`.
pub const AUDIO_FORMAT_CLASS: &str = "android/media/AudioFormat";

/// JNI static integer field name for AC-3 (`VLC_CODEC_A52`).
pub const FIELD_ENCODING_AC3: &str = "ENCODING_AC3";
/// JNI static integer field name for E-AC-3 (`VLC_CODEC_EAC3`).
pub const FIELD_ENCODING_E_AC3: &str = "ENCODING_E_AC3";
/// JNI static integer field name for Dolby TrueHD / MLP (`VLC_CODEC_TRUEHD`, `VLC_CODEC_MLP`).
pub const FIELD_ENCODING_DOLBY_TRUEHD: &str = "ENCODING_DOLBY_TRUEHD";
/// JNI static integer field name for DTS (`VLC_CODEC_DTS`).
pub const FIELD_ENCODING_DTS: &str = "ENCODING_DTS";
/// JNI static integer field name for DTS-HD (`VLC_CODEC_DTSHD`).
pub const FIELD_ENCODING_DTS_HD: &str = "ENCODING_DTS_HD";

/// VLC codec FourCC for AC-3 (`a52 `), from `vlc_fourcc.h`.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// VLC codec FourCC for E-AC-3 (`eac3`), from `vlc_fourcc.h`.
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
/// VLC codec FourCC for DTS (`dts `), from `vlc_fourcc.h`.
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
/// VLC codec FourCC for DTS-HD (`dtsh`), from `vlc_fourcc.h`.
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
/// VLC codec FourCC for MLP (`mlp `), from `vlc_fourcc.h`.
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
/// VLC codec FourCC for Dolby TrueHD (`mlpa`), from `vlc_fourcc.h`.
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");

/// Initialization state mirroring `static int i_init_state` (`-1`, `0`, `1`) in C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum InitState {
    #[default]
    Uninitialized = -1,
    Failed = 0,
    Initialized = 1,
}

/// Cached `android.media.AudioFormat` encoding constants mirroring `jfields.AudioFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioFormatFields {
    pub encoding_ac3: i32,
    pub has_encoding_ac3: bool,
    pub encoding_e_ac3: i32,
    pub has_encoding_e_ac3: bool,
    pub encoding_dolby_truehd: i32,
    pub has_encoding_dolby_truehd: bool,
    pub encoding_dts: i32,
    pub has_encoding_dts: bool,
    pub encoding_dts_hd: i32,
    pub has_encoding_dts_hd: bool,
}

/// Safe abstraction over JNI class and static `int` field lookups used by
/// `vlc_android_AudioFormat_InitJNI`.
pub trait AudioFormatJniEnv {
    /// Looks up a JNI class by descriptor (e.g. `"android/media/AudioFormat"`).
    /// Returning `Err` models a JNI exception on a critical `FindClass` call.
    fn find_class(&mut self, class_name: &str) -> VlcResult<()>;

    /// Reads a static `I` (`jint`) field on `class_name`.
    /// Returning `Ok(None)` models `GetStaticFieldID` returning `NULL` (or an
    /// optional field missing on older Android API levels).
    fn get_static_int_field(&mut self, class_name: &str, field_name: &str) -> VlcResult<Option<i32>>;
}

/// In-memory pure-Rust implementation of [`AudioFormatJniEnv`] for deterministic
/// configuration and unit testing without FFI.
#[derive(Debug, Clone, Default)]
pub struct StaticAudioFormatJniEnv {
    classes: HashMap<String, HashMap<String, i32>>,
}

impl StaticAudioFormatJniEnv {
    /// Creates an empty JNI environment with no registered classes.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an environment pre-populated with standard Android `AudioFormat`
    /// constant values (`ENCODING_AC3 = 5`, `ENCODING_E_AC3 = 6`,
    /// `ENCODING_DTS = 7`, `ENCODING_DTS_HD = 8`, `ENCODING_DOLBY_TRUEHD = 14`).
    pub fn with_standard_android_fields() -> Self {
        let mut env = Self::new();
        env.register_class(AUDIO_FORMAT_CLASS);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_AC3, 5);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_E_AC3, 6);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_DTS, 7);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_DTS_HD, 8);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_DOLBY_TRUEHD, 14);
        env
    }

    /// Registers a JNI class descriptor so `find_class` succeeds for it.
    pub fn register_class(&mut self, class_name: impl Into<String>) {
        self.classes.entry(class_name.into()).or_default();
    }

    /// Sets a static integer field on `class_name` (registering the class if absent).
    pub fn set_static_int_field(
        &mut self,
        class_name: impl Into<String>,
        field_name: impl Into<String>,
        value: i32,
    ) {
        self.classes
            .entry(class_name.into())
            .or_default()
            .insert(field_name.into(), value);
    }
}

impl AudioFormatJniEnv for StaticAudioFormatJniEnv {
    fn find_class(&mut self, class_name: &str) -> VlcResult<()> {
        if self.classes.contains_key(class_name) {
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("FindClass({class_name}) failed")))
        }
    }

    fn get_static_int_field(&mut self, class_name: &str, field_name: &str) -> VlcResult<Option<i32>> {
        Ok(self
            .classes
            .get(class_name)
            .and_then(|fields| fields.get(field_name).copied()))
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct AudioFormatJniInner {
    init_state: InitState,
    fields: AudioFormatFields,
}

/// Thread-safe holder for cached Android `AudioFormat` JNI field state.
#[derive(Debug)]
pub struct AudioFormatJni {
    inner: Mutex<AudioFormatJniInner>,
}

impl Default for AudioFormatJni {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioFormatJni {
    /// Creates a new uninitialized [`AudioFormatJni`] state.
    pub const fn new() -> Self {
        Self {
            inner: Mutex::new(AudioFormatJniInner {
                init_state: InitState::Uninitialized,
                fields: AudioFormatFields {
                    encoding_ac3: 0,
                    has_encoding_ac3: false,
                    encoding_e_ac3: 0,
                    has_encoding_e_ac3: false,
                    encoding_dolby_truehd: 0,
                    has_encoding_dolby_truehd: false,
                    encoding_dts: 0,
                    has_encoding_dts: false,
                    encoding_dts_hd: 0,
                    has_encoding_dts_hd: false,
                },
            }),
        }
    }

    /// Returns a copy of the cached `AudioFormat` fields.
    pub fn fields(&self) -> AudioFormatFields {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).fields
    }

    /// Returns the current one-time initialization state.
    pub fn init_state(&self) -> InitState {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).init_state
    }

    /// Ports `vlc_android_AudioFormat_HasEncoding`.
    ///
    /// Checks whether `format` is supported given `encoding_flags`. If
    /// `encoding_flags == 0`, any present `AudioFormat.ENCODING_*` field matches;
    /// otherwise bit `1 << encoding` must be set. Non-passthrough formats
    /// (default switch branch) always return `true`.
    pub fn has_encoding(&self, encoding_flags: i64, format: VlcFourcc) -> bool {
        let fields = self.fields();
        has_encoding_with_fields(&fields, encoding_flags, format)
    }

    /// Ports `vlc_android_AudioFormat_FourCCToEncoding`.
    ///
    /// Maps `VLC_CODEC_A52`, `VLC_CODEC_EAC3`, and `VLC_CODEC_DTS` to their
    /// resolved `AudioFormat.ENCODING_*` integer constants when available.
    pub fn fourcc_to_encoding(&self, format: VlcFourcc) -> VlcResult<i32> {
        let fields = self.fields();
        fourcc_to_encoding_with_fields(&fields, format)
    }

    /// Ports `vlc_android_AudioFormat_InitJNI`.
    ///
    /// If `env` is `None` (equivalent to `android_getEnv(...) == NULL`), returns
    /// `Err(VlcError::Generic(_))` without locking or changing `init_state`.
    /// Otherwise performs one-time resolution of `android/media/AudioFormat`
    /// static integer fields under the mutex.
    pub fn init_jni(&self, env: Option<&mut dyn AudioFormatJniEnv>) -> VlcResult<()> {
        let Some(env) = env else {
            return Err(VlcError::Generic("android_getEnv returned NULL".into()));
        };

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match guard.init_state {
            InitState::Initialized => return Ok(()),
            InitState::Failed => {
                return Err(VlcError::Generic(
                    "AudioFormat JNI initialization previously failed".into(),
                ));
            }
            InitState::Uninitialized => {}
        }

        if let Err(err) = env.find_class(AUDIO_FORMAT_CLASS) {
            guard.init_state = InitState::Failed;
            return Err(err);
        }

        let (ac3, has_ac3) = read_optional_static_int(env, FIELD_ENCODING_AC3);
        guard.fields.encoding_ac3 = ac3;
        guard.fields.has_encoding_ac3 = has_ac3;

        let (eac3, has_eac3) = read_optional_static_int(env, FIELD_ENCODING_E_AC3);
        guard.fields.encoding_e_ac3 = eac3;
        guard.fields.has_encoding_e_ac3 = has_eac3;

        let (dts, has_dts) = read_optional_static_int(env, FIELD_ENCODING_DTS);
        guard.fields.encoding_dts = dts;
        guard.fields.has_encoding_dts = has_dts;

        let (dtshd, has_dtshd) = read_optional_static_int(env, FIELD_ENCODING_DTS_HD);
        guard.fields.encoding_dts_hd = dtshd;
        guard.fields.has_encoding_dts_hd = has_dtshd;

        let (truehd, has_truehd) = read_optional_static_int(env, FIELD_ENCODING_DOLBY_TRUEHD);
        guard.fields.encoding_dolby_truehd = truehd;
        guard.fields.has_encoding_dolby_truehd = has_truehd;

        guard.init_state = InitState::Initialized;
        Ok(())
    }
}

static GLOBAL_AUDIO_FORMAT_JNI: AudioFormatJni = AudioFormatJni::new();

/// Ports `vlc_android_AudioFormat_HasEncoding` against the global JNI cache.
pub fn vlc_android_audio_format_has_encoding(encoding_flags: i64, format: VlcFourcc) -> bool {
    GLOBAL_AUDIO_FORMAT_JNI.has_encoding(encoding_flags, format)
}

/// Ports `vlc_android_AudioFormat_FourCCToEncoding` against the global JNI cache.
pub fn vlc_android_audio_format_fourcc_to_encoding(format: VlcFourcc) -> VlcResult<i32> {
    GLOBAL_AUDIO_FORMAT_JNI.fourcc_to_encoding(format)
}

/// Ports `vlc_android_AudioFormat_InitJNI` against the global JNI cache.
pub fn vlc_android_audio_format_init_jni(
    env: Option<&mut dyn AudioFormatJniEnv>,
) -> VlcResult<()> {
    GLOBAL_AUDIO_FORMAT_JNI.init_jni(env)
}

fn read_optional_static_int(env: &mut dyn AudioFormatJniEnv, field_name: &str) -> (i32, bool) {
    match env.get_static_int_field(AUDIO_FORMAT_CLASS, field_name) {
        Ok(Some(value)) => (value, true),
        Ok(None) | Err(_) => (0, false),
    }
}

fn match_encoding_flag(has_field: bool, field_value: i32, encoding_flags: i64) -> bool {
    if !has_field {
        return false;
    }
    if encoding_flags == 0 {
        return true;
    }
    let Some(shift) = u32::try_from(field_value).ok() else {
        return false;
    };
    let Some(mask) = 1_i64.checked_shl(shift) else {
        return false;
    };
    (encoding_flags & mask) != 0
}

fn has_encoding_with_fields(
    fields: &AudioFormatFields,
    encoding_flags: i64,
    format: VlcFourcc,
) -> bool {
    if format == VLC_CODEC_DTSHD {
        match_encoding_flag(fields.has_encoding_dts_hd, fields.encoding_dts_hd, encoding_flags)
    } else if format == VLC_CODEC_DTS {
        match_encoding_flag(fields.has_encoding_dts, fields.encoding_dts, encoding_flags)
    } else if format == VLC_CODEC_A52 {
        match_encoding_flag(fields.has_encoding_ac3, fields.encoding_ac3, encoding_flags)
    } else if format == VLC_CODEC_EAC3 {
        match_encoding_flag(fields.has_encoding_e_ac3, fields.encoding_e_ac3, encoding_flags)
    } else if format == VLC_CODEC_TRUEHD || format == VLC_CODEC_MLP {
        match_encoding_flag(
            fields.has_encoding_dolby_truehd,
            fields.encoding_dolby_truehd,
            encoding_flags,
        )
    } else {
        true
    }
}

fn fourcc_to_encoding_with_fields(fields: &AudioFormatFields, format: VlcFourcc) -> VlcResult<i32> {
    if format == VLC_CODEC_A52 {
        if !fields.has_encoding_ac3 {
            return Err(VlcError::Generic("ENCODING_AC3 unavailable".into()));
        }
        Ok(fields.encoding_ac3)
    } else if format == VLC_CODEC_EAC3 {
        if !fields.has_encoding_e_ac3 {
            return Err(VlcError::Generic("ENCODING_E_AC3 unavailable".into()));
        }
        Ok(fields.encoding_e_ac3)
    } else if format == VLC_CODEC_DTS {
        if !fields.has_encoding_dts {
            return Err(VlcError::Generic("ENCODING_DTS unavailable".into()));
        }
        Ok(fields.encoding_dts)
    } else {
        Err(VlcError::Generic(format!(
            "unsupported FourCC for AudioFormat encoding: {format}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninitialized_defaults_and_non_passthrough_codecs() {
        let jni = AudioFormatJni::new();
        assert_eq!(jni.init_state(), InitState::Uninitialized);

        // Passthrough codecs require resolved JNI fields.
        for codec in [
            VLC_CODEC_A52,
            VLC_CODEC_EAC3,
            VLC_CODEC_DTS,
            VLC_CODEC_DTSHD,
            VLC_CODEC_TRUEHD,
            VLC_CODEC_MLP,
        ] {
            assert!(!jni.has_encoding(0, codec));
            assert!(jni.fourcc_to_encoding(codec).is_err());
        }

        // Uncompressed / other formats fall into the `default: return true;` branch.
        assert!(jni.has_encoding(0, VlcFourcc::from_bytes(*b"s16l")));
        assert!(jni.has_encoding(1 << 5, VlcFourcc::from_bytes(*b"fl32")));
    }

    #[test]
    fn init_jni_null_env_does_not_latch_failure() {
        let jni = AudioFormatJni::new();
        assert!(jni.init_jni(None).is_err());
        assert_eq!(jni.init_state(), InitState::Uninitialized);

        let mut env = StaticAudioFormatJniEnv::with_standard_android_fields();
        assert!(jni.init_jni(Some(&mut env)).is_ok());
        assert_eq!(jni.init_state(), InitState::Initialized);
        assert_eq!(jni.fourcc_to_encoding(VLC_CODEC_A52), Ok(5));
    }

    #[test]
    fn init_jni_missing_class_latches_failed_state() {
        let jni = AudioFormatJni::new();
        let mut empty_env = StaticAudioFormatJniEnv::new();
        assert!(jni.init_jni(Some(&mut empty_env)).is_err());
        assert_eq!(jni.init_state(), InitState::Failed);

        // Subsequent init calls do not re-run once i_init_state != -1.
        let mut valid_env = StaticAudioFormatJniEnv::with_standard_android_fields();
        assert!(jni.init_jni(Some(&mut valid_env)).is_err());
        assert_eq!(jni.init_state(), InitState::Failed);
    }

    #[test]
    fn has_encoding_and_fourcc_mapping_behavior() {
        let jni = AudioFormatJni::new();
        let mut env = StaticAudioFormatJniEnv::new();
        env.register_class(AUDIO_FORMAT_CLASS);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_AC3, 5);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_E_AC3, 6);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_DTS, 7);
        env.set_static_int_field(AUDIO_FORMAT_CLASS, FIELD_ENCODING_DOLBY_TRUEHD, 14);
        // Intentionally omit FIELD_ENCODING_DTS_HD to verify partial API-level availability.

        assert!(jni.init_jni(Some(&mut env)).is_ok());

        // encoding_flags == 0 matches any present field, but not missing DTS_HD.
        assert!(jni.has_encoding(0, VLC_CODEC_A52));
        assert!(jni.has_encoding(0, VLC_CODEC_EAC3));
        assert!(jni.has_encoding(0, VLC_CODEC_DTS));
        assert!(jni.has_encoding(0, VLC_CODEC_TRUEHD));
        assert!(jni.has_encoding(0, VLC_CODEC_MLP));
        assert!(!jni.has_encoding(0, VLC_CODEC_DTSHD));

        // Bitmask filtering.
        let flags = (1_i64 << 5) | (1_i64 << 14);
        assert!(jni.has_encoding(flags, VLC_CODEC_A52));
        assert!(!jni.has_encoding(flags, VLC_CODEC_EAC3));
        assert!(!jni.has_encoding(flags, VLC_CODEC_DTS));
        assert!(jni.has_encoding(flags, VLC_CODEC_TRUEHD));
        assert!(jni.has_encoding(flags, VLC_CODEC_MLP));

        // FourCCToEncoding only maps A52, EAC3, and DTS (matching upstream switch).
        assert_eq!(jni.fourcc_to_encoding(VLC_CODEC_A52), Ok(5));
        assert_eq!(jni.fourcc_to_encoding(VLC_CODEC_EAC3), Ok(6));
        assert_eq!(jni.fourcc_to_encoding(VLC_CODEC_DTS), Ok(7));
        assert!(jni.fourcc_to_encoding(VLC_CODEC_TRUEHD).is_err());
        assert!(jni.fourcc_to_encoding(VLC_CODEC_MLP).is_err());
        assert!(jni.fourcc_to_encoding(VLC_CODEC_DTSHD).is_err());
    }

    #[test]
    fn shift_bounds_do_not_panic() {
        let mut fields = AudioFormatFields::default();
        fields.has_encoding_ac3 = true;
        fields.encoding_ac3 = -1;
        assert!(!has_encoding_with_fields(&fields, 1, VLC_CODEC_A52));
        assert!(has_encoding_with_fields(&fields, 0, VLC_CODEC_A52));

        fields.encoding_ac3 = 64;
        assert!(!has_encoding_with_fields(&fields, -1, VLC_CODEC_A52));
    }
}
