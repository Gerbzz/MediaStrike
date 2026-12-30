//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/dynamicsprocessing_jni.h`
//! (Android `DynamicsProcessing` JNI interface).
//!
//! Upstream provenance: `videolan/vlc` — `modules/audio_output/android/dynamicsprocessing_jni.h`
//! Copyright (C) 2012-2023 VLC authors and VideoLAN, VideoLabs
//! Authors: Thomas Guillem <thomas@gllm.fr>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Minimum Android API level required before `DynamicsProcessing` is safe to use.
///
/// Upstream probes `android.media.AudioFormat.ENCODING_PCM_32BIT` (API 31 / Android 12)
/// to guard against random crashes on older Android releases.
pub const DYNAMICS_PROCESSING_MIN_API_LEVEL: u32 = 31;

/// Attenuation in decibels applied when linear `volume == 0.0`.
pub const DYNAMICS_PROCESSING_SILENCE_DB: f32 = -144.0;

/// Linear unity volume factor (`1.0`), corresponding to `0.0 dB` and bypass (`setEnabled(false)`).
pub const DYNAMICS_PROCESSING_UNITY_VOLUME: f32 = 1.0;

/// Decibel gain corresponding to unity volume (`0.0 dB`).
pub const DYNAMICS_PROCESSING_UNITY_DB: f32 = 0.0;

/// Android `AudioFormat.ENCODING_PCM_32BIT` constant value (API 31+).
pub const AUDIO_FORMAT_ENCODING_PCM_32BIT: i32 = 22;

static NEXT_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

/// Initialization state of the `DynamicsProcessing` JNI binding cache.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DynamicsProcessingJniState {
    /// JNI class/method lookup has not been attempted yet (`i_init_state == -1`).
    #[default]
    Uninitialized,
    /// Required Android classes and methods were resolved (`i_init_state == 1`).
    Initialized,
    /// Lookup failed or platform is below API 31 (`i_init_state == 0`).
    Failed,
}

/// Cached class and method descriptors matching `struct DynamicsProcessing_fields`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DynamicsProcessingFields {
    /// Resolved `android.media.AudioFormat.ENCODING_PCM_32BIT` value when available.
    pub encoding_pcm_32bit: Option<i32>,
    /// Whether `android.media.audiofx.DynamicsProcessing` class and methods are resolved.
    pub has_dynamics_processing_methods: bool,
}

impl Default for DynamicsProcessingFields {
    fn default() -> Self {
        Self {
            encoding_pcm_32bit: None,
            has_dynamics_processing_methods: false,
        }
    }
}

/// Pure-Rust representation of the VLC object & Android JNI environment context
/// passed as `vlc_object_t *obj` to `DynamicsProcessing_*` functions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicsProcessingEnv {
    /// Whether a JNI environment can be attached on the current audio thread.
    pub jni_available: bool,
    /// Simulated or queried Android SDK API level (must be >= 31 for `ENCODING_PCM_32BIT`).
    pub android_api_level: u32,
    /// Cached JNI initialization state.
    pub init_state: DynamicsProcessingJniState,
    /// Cached JNI field/method availability.
    pub fields: DynamicsProcessingFields,
}

impl Default for DynamicsProcessingEnv {
    fn default() -> Self {
        Self::new(true, DYNAMICS_PROCESSING_MIN_API_LEVEL)
    }
}

impl DynamicsProcessingEnv {
    /// Creates a new `DynamicsProcessingEnv` describing JNI availability and Android API level.
    pub fn new(jni_available: bool, android_api_level: u32) -> Self {
        Self {
            jni_available,
            android_api_level,
            init_state: DynamicsProcessingJniState::Uninitialized,
            fields: DynamicsProcessingFields::default(),
        }
    }

    /// Returns `true` if JNI initialization has already succeeded.
    pub const fn is_initialized(&self) -> bool {
        matches!(self.init_state, DynamicsProcessingJniState::Initialized)
    }
}

/// Trait abstracting operations on an Android `DynamicsProcessing` instance.
pub trait DynamicsProcessingOps {
    /// Returns the Android audio session identifier passed to the constructor.
    fn session_id(&self) -> i32;

    /// Returns the current input gain in decibels (`setInputGainAllChannelsTo`).
    fn input_gain_db(&self) -> f32;

    /// Returns whether the effect is currently enabled (`setEnabled`).
    fn is_enabled(&self) -> bool;

    /// Returns whether the global reference has been released (`DynamicsProcessing_Delete`).
    fn is_deleted(&self) -> bool;

    /// Sets the input gain in decibels across all channels (`setInputGainAllChannelsTo`).
    fn set_input_gain_all_channels_to(&mut self, gain_db: f32) -> VlcResult<()>;

    /// Enables or disables the `DynamicsProcessing` effect (`setEnabled`).
    fn set_enabled(&mut self, enabled: bool) -> VlcResult<()>;
}

/// Pure-Rust handle mirroring the Android `android.media.audiofx.DynamicsProcessing`
/// `jobject` global reference returned by `DynamicsProcessing_New`.
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicsProcessing {
    id: u64,
    session_id: i32,
    input_gain_db: f32,
    enabled: bool,
    deleted: bool,
    last_linear_volume: f32,
}

impl DynamicsProcessing {
    /// Constructs a new `DynamicsProcessing` instance bound to `session_id`.
    pub fn new(session_id: i32) -> Self {
        Self {
            id: NEXT_INSTANCE_ID.fetch_add(1, Ordering::Relaxed),
            session_id,
            input_gain_db: DYNAMICS_PROCESSING_UNITY_DB,
            enabled: false,
            deleted: false,
            last_linear_volume: DYNAMICS_PROCESSING_UNITY_VOLUME,
        }
    }

    /// Returns the unique handle identifier for this instance.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the last linear volume value applied via `DynamicsProcessing_SetVolume`.
    pub const fn last_linear_volume(&self) -> f32 {
        self.last_linear_volume
    }

    fn ensure_alive(&self) -> VlcResult<()> {
        if self.deleted {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }
}

impl DynamicsProcessingOps for DynamicsProcessing {
    fn session_id(&self) -> i32 {
        self.session_id
    }

    fn input_gain_db(&self) -> f32 {
        self.input_gain_db
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn is_deleted(&self) -> bool {
        self.deleted
    }

    fn set_input_gain_all_channels_to(&mut self, gain_db: f32) -> VlcResult<()> {
        self.ensure_alive()?;
        if !gain_db.is_finite() {
            return Err(VlcError::InvalidArg(format!(
                "invalid DynamicsProcessing gain_db: {gain_db}"
            )));
        }
        self.input_gain_db = gain_db;
        Ok(())
    }

    fn set_enabled(&mut self, enabled: bool) -> VlcResult<()> {
        self.ensure_alive()?;
        self.enabled = enabled;
        Ok(())
    }
}

impl fmt::Display for DynamicsProcessing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DynamicsProcessing(id={}, session_id={}, gain_db={:.2}, enabled={}, deleted={})",
            self.id, self.session_id, self.input_gain_db, self.enabled, self.deleted
        )
    }
}

/// Converts a linear gain factor to decibels using upstream VLC's exact formula:
/// - `volume == 0.0` -> `-144.0 dB`
/// - `volume > 0.0` -> `20.0 * log10(volume)`
pub fn linear_volume_to_db(volume: f32) -> VlcResult<f32> {
    if !volume.is_finite() || volume < 0.0 {
        return Err(VlcError::InvalidArg(format!(
            "linear volume must be finite and non-negative, got {volume}"
        )));
    }
    if volume == 0.0 {
        Ok(DYNAMICS_PROCESSING_SILENCE_DB)
    } else {
        Ok(20.0_f32 * volume.log10())
    }
}

/// Initializes JNI class and method lookups for `android.media.audiofx.DynamicsProcessing`
/// (`DynamicsProcessing_InitJNI`).
///
/// Succeeds only when JNI is available and the platform supports Android 12+
/// (`AudioFormat.ENCODING_PCM_32BIT`, API level >= 31). Sticky once initialized or failed,
/// matching upstream `i_init_state`.
#[allow(non_snake_case)]
pub fn DynamicsProcessing_InitJNI(obj: &mut DynamicsProcessingEnv) -> VlcResult<()> {
    if !obj.jni_available {
        return Err(VlcError::Generic(
            "android_getEnv failed for DynamicsProcessing".to_string(),
        ));
    }

    match obj.init_state {
        DynamicsProcessingJniState::Initialized => return Ok(()),
        DynamicsProcessingJniState::Failed => {
            return Err(VlcError::Unsupported(
                "DynamicsProcessing JNI initialization previously failed".to_string(),
            ));
        }
        DynamicsProcessingJniState::Uninitialized => {}
    }

    if obj.android_api_level < DYNAMICS_PROCESSING_MIN_API_LEVEL {
        obj.init_state = DynamicsProcessingJniState::Failed;
        return Err(VlcError::Unsupported(format!(
            "DynamicsProcessing requires Android API >= {DYNAMICS_PROCESSING_MIN_API_LEVEL} (got {})",
            obj.android_api_level
        )));
    }

    obj.fields = DynamicsProcessingFields {
        encoding_pcm_32bit: Some(AUDIO_FORMAT_ENCODING_PCM_32BIT),
        has_dynamics_processing_methods: true,
    };
    obj.init_state = DynamicsProcessingJniState::Initialized;
    Ok(())
}

/// Creates a new `DynamicsProcessing` instance attached to `session_id`
/// (`DynamicsProcessing_New`).
#[allow(non_snake_case)]
pub fn DynamicsProcessing_New(
    obj: &mut DynamicsProcessingEnv,
    session_id: i32,
) -> VlcResult<DynamicsProcessing> {
    if !obj.jni_available {
        return Err(VlcError::Generic(
            "android_getEnv failed for DynamicsProcessing_New".to_string(),
        ));
    }

    DynamicsProcessing_InitJNI(obj)?;

    if session_id < 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid Android audio session_id: {session_id}"
        )));
    }

    Ok(DynamicsProcessing::new(session_id))
}

/// Applies linear `volume` to `dp` in dB via `setInputGainAllChannelsTo` and enables the
/// effect whenever `volume != 1.0` (`DynamicsProcessing_SetVolume`).
#[allow(non_snake_case)]
pub fn DynamicsProcessing_SetVolume(
    obj: &DynamicsProcessingEnv,
    dp: &mut DynamicsProcessing,
    volume: f32,
) -> VlcResult<()> {
    if !obj.jni_available {
        return Err(VlcError::Generic(
            "android_getEnv failed for DynamicsProcessing_SetVolume".to_string(),
        ));
    }
    if !obj.is_initialized() {
        return Err(VlcError::Generic(
            "DynamicsProcessing JNI is not initialized".to_string(),
        ));
    }

    let db = linear_volume_to_db(volume)?;
    dp.set_input_gain_all_channels_to(db)?;
    dp.set_enabled(volume != DYNAMICS_PROCESSING_UNITY_VOLUME)?;
    dp.last_linear_volume = volume;
    Ok(())
}

/// Disables `dp` (`setEnabled(false)`) without releasing the handle (`DynamicsProcessing_Disable`).
#[allow(non_snake_case)]
pub fn DynamicsProcessing_Disable(obj: &DynamicsProcessingEnv, dp: &mut DynamicsProcessing) {
    if !obj.jni_available || !obj.is_initialized() {
        return;
    }
    let _ = dp.set_enabled(false);
}

/// Disables `dp` and releases its underlying reference (`DynamicsProcessing_Delete`).
#[allow(non_snake_case)]
pub fn DynamicsProcessing_Delete(obj: &DynamicsProcessingEnv, dp: &mut DynamicsProcessing) {
    if !obj.jni_available {
        return;
    }
    if obj.is_initialized() {
        let _ = dp.set_enabled(false);
    }
    dp.deleted = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_jni_requires_android_12_and_jni_env() {
        let mut no_jni = DynamicsProcessingEnv::new(false, 33);
        assert!(DynamicsProcessing_InitJNI(&mut no_jni).is_err());
        assert_eq!(no_jni.init_state, DynamicsProcessingJniState::Uninitialized);

        let mut old_api = DynamicsProcessingEnv::new(true, 30);
        assert!(matches!(
            DynamicsProcessing_InitJNI(&mut old_api),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(old_api.init_state, DynamicsProcessingJniState::Failed);

        let mut api31 = DynamicsProcessingEnv::new(true, 31);
        assert_eq!(DynamicsProcessing_InitJNI(&mut api31), Ok(()));
        assert!(api31.is_initialized());
        assert_eq!(
            api31.fields.encoding_pcm_32bit,
            Some(AUDIO_FORMAT_ENCODING_PCM_32BIT)
        );
    }

    #[test]
    fn set_volume_converts_linear_gain_to_db_and_toggles_enabled() {
        let mut env = DynamicsProcessingEnv::default();
        let mut dp = DynamicsProcessing_New(&mut env, 42).expect("new DynamicsProcessing");
        assert_eq!(dp.session_id(), 42);
        assert!(!dp.is_enabled());

        // Mute -> -144 dB and enabled (volume != 1.0)
        DynamicsProcessing_SetVolume(&env, &mut dp, 0.0).expect("mute");
        assert_eq!(dp.input_gain_db(), DYNAMICS_PROCESSING_SILENCE_DB);
        assert!(dp.is_enabled());

        // Half amplitude -> ~ -6.0206 dB and enabled
        DynamicsProcessing_SetVolume(&env, &mut dp, 0.5).expect("half volume");
        assert!((dp.input_gain_db() - (-6.020_6)).abs() < 1e-3);
        assert!(dp.is_enabled());

        // Unity -> 0.0 dB and disabled (bypassed)
        DynamicsProcessing_SetVolume(&env, &mut dp, 1.0).expect("unity volume");
        assert!((dp.input_gain_db() - 0.0).abs() < 1e-6);
        assert!(!dp.is_enabled());
    }

    #[test]
    fn disable_delete_and_invalid_volume_behave_safely() {
        let mut env = DynamicsProcessingEnv::default();
        let mut dp = DynamicsProcessing_New(&mut env, 7).expect("new DynamicsProcessing");

        DynamicsProcessing_SetVolume(&env, &mut dp, 2.0).expect("boost volume");
        assert!(dp.is_enabled());
        assert!((dp.input_gain_db() - 6.020_6).abs() < 1e-3);

        // Invalid negative or NaN volume must fail without mutating state
        assert!(matches!(
            DynamicsProcessing_SetVolume(&env, &mut dp, -0.5),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            DynamicsProcessing_SetVolume(&env, &mut dp, f32::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(dp.is_enabled());

        DynamicsProcessing_Disable(&env, &mut dp);
        assert!(!dp.is_enabled());
        assert!(!dp.is_deleted());

        DynamicsProcessing_Delete(&env, &mut dp);
        assert!(dp.is_deleted());
        assert!(matches!(
            DynamicsProcessing_SetVolume(&env, &mut dp, 0.8),
            Err(VlcError::NoObj)
        ));
    }
}
