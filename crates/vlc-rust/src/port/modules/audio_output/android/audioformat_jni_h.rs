//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/audioformat_jni.h`.
//!
//! Android `AudioFormat` JNI vtable interface, codec-to-encoding mapping,
//! encoding bitmask checks, and one-time JNI field initialization state.
//!
//! Upstream provenance:
//! - Original file: `modules/audio_output/android/audioformat_jni.h`
//! - Copyright (C) 2012-2022 VLC authors and VideoLAN, VideoLabs
//! - Authors: Thomas Guillem <thomas@gllm.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// FourCC for Dolby Digital / AC-3 (`VLC_CODEC_A52`).
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
/// FourCC for Dolby Digital Plus / E-AC-3 (`VLC_CODEC_EAC3`).
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
/// FourCC for DTS Coherent Acoustics (`VLC_CODEC_DTS`).
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
/// FourCC for DTS-HD (`VLC_CODEC_DTSHD`).
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
/// FourCC for Meridian Lossless Packing (`VLC_CODEC_MLP`).
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
/// FourCC for Dolby TrueHD (`VLC_CODEC_TRUEHD`).
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");

/// Standard Android `android.media.AudioFormat.ENCODING_AC3` constant.
pub const ANDROID_AUDIO_FORMAT_ENCODING_AC3: i32 = 5;
/// Standard Android `android.media.AudioFormat.ENCODING_E_AC3` constant.
pub const ANDROID_AUDIO_FORMAT_ENCODING_E_AC3: i32 = 6;
/// Standard Android `android.media.AudioFormat.ENCODING_DTS` constant.
pub const ANDROID_AUDIO_FORMAT_ENCODING_DTS: i32 = 7;
/// Standard Android `android.media.AudioFormat.ENCODING_DTS_HD` constant.
pub const ANDROID_AUDIO_FORMAT_ENCODING_DTS_HD: i32 = 8;
/// Standard Android `android.media.AudioFormat.ENCODING_DOLBY_TRUEHD` constant.
pub const ANDROID_AUDIO_FORMAT_ENCODING_DOLBY_TRUEHD: i32 = 14;

/// Discovered `android.media.AudioFormat` static integer field values (`jfields.AudioFormat`).
///
/// Each field is `Some(value)` when the corresponding `ENCODING_*` static field was
/// resolved from the Android runtime `AudioFormat` class, or `None` if unavailable on
/// the current API level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioFormatJniFields {
    pub encoding_ac3: Option<i32>,
    pub encoding_e_ac3: Option<i32>,
    pub encoding_dolby_truehd: Option<i32>,
    pub encoding_dts: Option<i32>,
    pub encoding_dts_hd: Option<i32>,
}

impl AudioFormatJniFields {
    /// Returns a field set populated with standard Android SDK `AudioFormat.ENCODING_*` constants.
    pub const fn standard_android() -> Self {
        Self {
            encoding_ac3: Some(ANDROID_AUDIO_FORMAT_ENCODING_AC3),
            encoding_e_ac3: Some(ANDROID_AUDIO_FORMAT_ENCODING_E_AC3),
            encoding_dolby_truehd: Some(ANDROID_AUDIO_FORMAT_ENCODING_DOLBY_TRUEHD),
            encoding_dts: Some(ANDROID_AUDIO_FORMAT_ENCODING_DTS),
            encoding_dts_hd: Some(ANDROID_AUDIO_FORMAT_ENCODING_DTS_HD),
        }
    }
}

/// Initialization lifecycle state mirroring `i_init_state` (`-1`, `0`, `1`) in upstream JNI init.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioFormatInitState {
    #[default]
    Uninitialized,
    Initialized,
    Failed,
}

/// Trait representing a pure-Rust Android `AudioFormat` JNI environment provider
/// used during one-time initialization (`vlc_android_AudioFormat_InitJNI`).
pub trait AudioFormatJniResolver {
    /// Resolves `android/media/AudioFormat` and its `ENCODING_*` static integer fields.
    ///
    /// Returns `Err` when the JNI environment or `android/media/AudioFormat` class is
    /// unavailable (matching a critical failure in `InitJNI`).
    fn resolve_audio_format_fields(&mut self) -> VlcResult<AudioFormatJniFields>;
}

/// Vtable interface mirroring `modules/audio_output/android/audioformat_jni.h`.
pub trait AudioFormatJniVtable {
    /// Checks whether `format` is supported according to `encoding_flags` and resolved JNI fields.
    ///
    /// Mirrors `vlc_android_AudioFormat_HasEncoding(long long encoding_flags, vlc_fourcc_t i_format)`.
    fn has_encoding(&self, encoding_flags: i64, format: VlcFourcc) -> bool;

    /// Converts a VLC codec FourCC into an Android `AudioFormat.ENCODING_*` integer.
    ///
    /// Mirrors `vlc_android_AudioFormat_FourCCToEncoding(vlc_fourcc_t format, int *encoding)`.
    fn fourcc_to_encoding(&self, format: VlcFourcc) -> VlcResult<i32>;

    /// Performs one-time initialization of the `AudioFormat` JNI field cache.
    ///
    /// Mirrors `vlc_android_AudioFormat_InitJNI(vlc_object_t *p_aout)`.
    fn init_jni(&self, resolver: &mut dyn AudioFormatJniResolver) -> VlcResult<()>;
}

#[derive(Debug, Clone, Copy, Default)]
struct AudioFormatState {
    init_state: AudioFormatInitState,
    fields: AudioFormatJniFields,
}

/// Thread-safe pure-Rust state and vtable implementation for Android `AudioFormat` JNI queries.
#[derive(Debug, Default)]
pub struct AudioFormatJni {
    state: Mutex<AudioFormatState>,
}

impl AudioFormatJni {
    /// Creates a new uninitialized `AudioFormatJni` instance.
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(AudioFormatState {
                init_state: AudioFormatInitState::Uninitialized,
                fields: AudioFormatJniFields {
                    encoding_ac3: None,
                    encoding_e_ac3: None,
                    encoding_dolby_truehd: None,
                    encoding_dts: None,
                    encoding_dts_hd: None,
                },
            }),
        }
    }

    /// Creates an already-initialized `AudioFormatJni` instance from known fields.
    pub const fn with_fields(fields: AudioFormatJniFields) -> Self {
        Self {
            state: Mutex::new(AudioFormatState {
                init_state: AudioFormatInitState::Initialized,
                fields,
            }),
        }
    }

    /// Returns the current initialization state.
    pub fn init_state(&self) -> AudioFormatInitState {
        self.lock_state().init_state
    }

    /// Returns a copy of the cached `AudioFormat` fields.
    pub fn fields(&self) -> AudioFormatJniFields {
        self.lock_state().fields
    }

    fn lock_state(&self) -> MutexGuard<'_, AudioFormatState> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl AudioFormatJniVtable for AudioFormatJni {
    fn has_encoding(&self, encoding_flags: i64, format: VlcFourcc) -> bool {
        let fields = self.lock_state().fields;
        vlc_android_audio_format_has_encoding(&fields, encoding_flags, format)
    }

    fn fourcc_to_encoding(&self, format: VlcFourcc) -> VlcResult<i32> {
        let fields = self.lock_state().fields;
        vlc_android_audio_format_fourcc_to_encoding(&fields, format)
    }

    fn init_jni(&self, resolver: &mut dyn AudioFormatJniResolver) -> VlcResult<()> {
        vlc_android_audio_format_init_jni(self, resolver)
    }
}

fn match_encoding_flag(encoding: Option<i32>, encoding_flags: i64) -> bool {
    let Some(enc) = encoding else {
        return false;
    };
    if encoding_flags == 0 {
        return true;
    }
    if !(0..63).contains(&enc) {
        return false;
    }
    (encoding_flags & (1_i64 << (enc as u32))) != 0
}

/// Pure-Rust equivalent of `vlc_android_AudioFormat_HasEncoding`.
///
/// For compressed bitstream FourCCs (`DTSHD`, `DTS`, `A52`, `EAC3`, `TRUEHD`, `MLP`),
/// checks that the corresponding `AudioFormat.ENCODING_*` constant was resolved and,
/// when `encoding_flags != 0`, that bit `1 << encoding` is set in `encoding_flags`.
/// All other formats (e.g., PCM) return `true`.
pub fn vlc_android_audio_format_has_encoding(
    fields: &AudioFormatJniFields,
    encoding_flags: i64,
    format: VlcFourcc,
) -> bool {
    if format == VLC_CODEC_DTSHD {
        match_encoding_flag(fields.encoding_dts_hd, encoding_flags)
    } else if format == VLC_CODEC_DTS {
        match_encoding_flag(fields.encoding_dts, encoding_flags)
    } else if format == VLC_CODEC_A52 {
        match_encoding_flag(fields.encoding_ac3, encoding_flags)
    } else if format == VLC_CODEC_EAC3 {
        match_encoding_flag(fields.encoding_e_ac3, encoding_flags)
    } else if format == VLC_CODEC_TRUEHD || format == VLC_CODEC_MLP {
        match_encoding_flag(fields.encoding_dolby_truehd, encoding_flags)
    } else {
        true
    }
}

/// Pure-Rust equivalent of `vlc_android_AudioFormat_FourCCToEncoding`.
///
/// Maps `VLC_CODEC_A52`, `VLC_CODEC_EAC3`, and `VLC_CODEC_DTS` to their discovered
/// Android `AudioFormat.ENCODING_*` values, returning `Err(VlcError::Generic(_))` if
/// the format is not mapped or the field was not present on the device.
pub fn vlc_android_audio_format_fourcc_to_encoding(
    fields: &AudioFormatJniFields,
    format: VlcFourcc,
) -> VlcResult<i32> {
    if format == VLC_CODEC_A52 {
        fields
            .encoding_ac3
            .ok_or_else(|| VlcError::Generic("AudioFormat.ENCODING_AC3 unavailable".to_owned()))
    } else if format == VLC_CODEC_EAC3 {
        fields
            .encoding_e_ac3
            .ok_or_else(|| VlcError::Generic("AudioFormat.ENCODING_E_AC3 unavailable".to_owned()))
    } else if format == VLC_CODEC_DTS {
        fields
            .encoding_dts
            .ok_or_else(|| VlcError::Generic("AudioFormat.ENCODING_DTS unavailable".to_owned()))
    } else {
        Err(VlcError::Generic(format!(
            "unsupported AudioFormat FourCC: {format}"
        )))
    }
}

/// Pure-Rust equivalent of `vlc_android_AudioFormat_InitJNI`.
///
/// Performs thread-safe one-time initialization: once `ctx` transitions to
/// [`AudioFormatInitState::Initialized`] or [`AudioFormatInitState::Failed`],
/// subsequent calls return the cached outcome without invoking `resolver` again.
pub fn vlc_android_audio_format_init_jni(
    ctx: &AudioFormatJni,
    resolver: &mut dyn AudioFormatJniResolver,
) -> VlcResult<()> {
    let mut guard = ctx.lock_state();
    match guard.init_state {
        AudioFormatInitState::Initialized => return Ok(()),
        AudioFormatInitState::Failed => {
            return Err(VlcError::Generic(
                "Android AudioFormat JNI initialization previously failed".to_owned(),
            ));
        }
        AudioFormatInitState::Uninitialized => {}
    }

    match resolver.resolve_audio_format_fields() {
        Ok(fields) => {
            guard.fields = fields;
            guard.init_state = AudioFormatInitState::Initialized;
            Ok(())
        }
        Err(err) => {
            guard.init_state = AudioFormatInitState::Failed;
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockResolver {
        calls: usize,
        result: Option<VlcResult<AudioFormatJniFields>>,
    }

    impl AudioFormatJniResolver for MockResolver {
        fn resolve_audio_format_fields(&mut self) -> VlcResult<AudioFormatJniFields> {
            self.calls += 1;
            self.result
                .take()
                .unwrap_or_else(|| Err(VlcError::Generic("no mock result".to_owned())))
        }
    }

    #[test]
    fn has_encoding_checks_bitmask_and_zero_wildcard() {
        let fields = AudioFormatJniFields::standard_android();

        // Zero flags means any resolved encoding is permitted.
        assert!(vlc_android_audio_format_has_encoding(&fields, 0, VLC_CODEC_A52));
        assert!(vlc_android_audio_format_has_encoding(&fields, 0, VLC_CODEC_TRUEHD));
        assert!(vlc_android_audio_format_has_encoding(&fields, 0, VLC_CODEC_MLP));

        // Non-zero mask must include (1 << encoding).
        let ac3_and_dts_mask =
            (1_i64 << ANDROID_AUDIO_FORMAT_ENCODING_AC3) | (1_i64 << ANDROID_AUDIO_FORMAT_ENCODING_DTS);
        assert!(vlc_android_audio_format_has_encoding(
            &fields,
            ac3_and_dts_mask,
            VLC_CODEC_A52
        ));
        assert!(vlc_android_audio_format_has_encoding(
            &fields,
            ac3_and_dts_mask,
            VLC_CODEC_DTS
        ));
        assert!(!vlc_android_audio_format_has_encoding(
            &fields,
            ac3_and_dts_mask,
            VLC_CODEC_EAC3
        ));
        assert!(!vlc_android_audio_format_has_encoding(
            &fields,
            ac3_and_dts_mask,
            VLC_CODEC_DTSHD
        ));

        // Unlisted formats (e.g., PCM) always return true regardless of flags.
        let pcm = VlcFourcc::from_bytes(*b"s16l");
        assert!(vlc_android_audio_format_has_encoding(&fields, ac3_and_dts_mask, pcm));
    }

    #[test]
    fn has_encoding_returns_false_when_field_missing() {
        let partial = AudioFormatJniFields {
            encoding_ac3: Some(ANDROID_AUDIO_FORMAT_ENCODING_AC3),
            encoding_e_ac3: None,
            encoding_dolby_truehd: None,
            encoding_dts: None,
            encoding_dts_hd: None,
        };

        assert!(vlc_android_audio_format_has_encoding(&partial, 0, VLC_CODEC_A52));
        assert!(!vlc_android_audio_format_has_encoding(&partial, 0, VLC_CODEC_EAC3));
        assert!(!vlc_android_audio_format_has_encoding(&partial, 0, VLC_CODEC_TRUEHD));
        assert!(!vlc_android_audio_format_has_encoding(&partial, 0, VLC_CODEC_MLP));
        assert!(!vlc_android_audio_format_has_encoding(&partial, 0, VLC_CODEC_DTS));
        assert!(!vlc_android_audio_format_has_encoding(&partial, 0, VLC_CODEC_DTSHD));
    }

    #[test]
    fn fourcc_to_encoding_maps_supported_codecs_only() {
        let fields = AudioFormatJniFields::standard_android();

        assert_eq!(
            vlc_android_audio_format_fourcc_to_encoding(&fields, VLC_CODEC_A52),
            Ok(ANDROID_AUDIO_FORMAT_ENCODING_AC3)
        );
        assert_eq!(
            vlc_android_audio_format_fourcc_to_encoding(&fields, VLC_CODEC_EAC3),
            Ok(ANDROID_AUDIO_FORMAT_ENCODING_E_AC3)
        );
        assert_eq!(
            vlc_android_audio_format_fourcc_to_encoding(&fields, VLC_CODEC_DTS),
            Ok(ANDROID_AUDIO_FORMAT_ENCODING_DTS)
        );

        // Upstream FourCCToEncoding explicitly rejects DTS-HD, TrueHD, MLP, and PCM.
        assert!(vlc_android_audio_format_fourcc_to_encoding(&fields, VLC_CODEC_DTSHD).is_err());
        assert!(vlc_android_audio_format_fourcc_to_encoding(&fields, VLC_CODEC_TRUEHD).is_err());
        assert!(vlc_android_audio_format_fourcc_to_encoding(&fields, VLC_CODEC_MLP).is_err());
    }

    #[test]
    fn init_jni_runs_once_and_caches_success_or_failure() {
        let ctx = AudioFormatJni::new();
        assert_eq!(ctx.init_state(), AudioFormatInitState::Uninitialized);

        let mut ok_resolver = MockResolver {
            calls: 0,
            result: Some(Ok(AudioFormatJniFields::standard_android())),
        };
        assert!(ctx.init_jni(&mut ok_resolver).is_ok());
        assert!(ctx.init_jni(&mut ok_resolver).is_ok());
        assert_eq!(ok_resolver.calls, 1);
        assert_eq!(ctx.init_state(), AudioFormatInitState::Initialized);
        assert_eq!(
            ctx.fourcc_to_encoding(VLC_CODEC_A52),
            Ok(ANDROID_AUDIO_FORMAT_ENCODING_AC3)
        );

        let failed_ctx = AudioFormatJni::new();
        let mut err_resolver = MockResolver {
            calls: 0,
            result: Some(Err(VlcError::Generic("FindClass failed".to_owned()))),
        };
        assert!(failed_ctx.init_jni(&mut err_resolver).is_err());
        assert!(failed_ctx.init_jni(&mut err_resolver).is_err());
        assert_eq!(err_resolver.calls, 1);
        assert_eq!(failed_ctx.init_state(), AudioFormatInitState::Failed);
    }
}
