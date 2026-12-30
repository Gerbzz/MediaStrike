//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/dynamicsprocessing_jni.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_output/android/dynamicsprocessing_jni.c` (and `dynamicsprocessing_jni.h`)
//! - Copyright © 2012-2023 VLC authors and VideoLAN, VideoLabs
//! - Authors: Thomas Guillem <thomas@gllm.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as redistributed in VLC.
//!
//! This module models the Android `android.media.audiofx.DynamicsProcessing` JNI bridge
//! used by VLC's Android audio output to apply hardware/framework input gain in dB
//! (bypassing when linear volume equals `1.0` and attenuating down to `-144.0` dB at `0.0`),
//! guarded by an Android 12 (API 31+) `AudioFormat.ENCODING_PCM_32BIT` capability probe
//! (`videolan/vlc-android#2221`).

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Thread name passed to `android_getEnv(obj, THREAD_NAME)` in upstream `dynamicsprocessing_jni.c`.
pub const THREAD_NAME: &str = "android_audio";

/// Fully qualified JNI class name for `android.media.AudioFormat`.
pub const AUDIO_FORMAT_CLASS: &str = "android/media/AudioFormat";

/// Static field name probed on `AudioFormat` to verify Android 12 (API 31+) support.
pub const ENCODING_PCM_32BIT_FIELD: &str = "ENCODING_PCM_32BIT";

/// JNI field signature for `int` (`jint`).
pub const INT_FIELD_SIG: &str = "I";

/// Fully qualified JNI class name for `android.media.audiofx.DynamicsProcessing`.
pub const DYNAMICS_PROCESSING_CLASS: &str = "android/media/audiofx/DynamicsProcessing";

/// JNI constructor method name.
pub const DYNAMICS_PROCESSING_CTOR_NAME: &str = "<init>";

/// JNI constructor signature `(int sessionId) -> void`.
pub const DYNAMICS_PROCESSING_CTOR_SIG: &str = "(I)V";

/// JNI method name for setting input gain across all channels.
pub const SET_INPUT_GAIN_ALL_CHANNELS_TO_NAME: &str = "setInputGainAllChannelsTo";

/// JNI method signature `(float gainDb) -> void`.
pub const SET_INPUT_GAIN_ALL_CHANNELS_TO_SIG: &str = "(F)V";

/// JNI method name for enabling or disabling the `DynamicsProcessing` effect.
pub const SET_ENABLED_NAME: &str = "setEnabled";

/// JNI method signature `(boolean enabled) -> int`.
pub const SET_ENABLED_SIG: &str = "(Z)I";

/// Minimum gain floor in decibels used when linear volume is `0.0`.
pub const SILENCE_GAIN_DB: f32 = -144.0;

/// Unity linear gain at which `DynamicsProcessing` is disabled (bypassed).
pub const UNITY_LINEAR_VOLUME: f32 = 1.0;

/// Default Android `AudioFormat.ENCODING_PCM_32BIT` constant value (API 31+).
pub const DEFAULT_ENCODING_PCM_32BIT: i32 = 22;

/// Initialization state machine matching upstream `static int i_init_state` (`-1`, `0`, `1`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i8)]
pub enum InitState {
    /// Not yet probed (`i_init_state == -1`).
    #[default]
    Uninitialized = -1,
    /// Critical JNI class/field/method lookup failed (`i_init_state == 0`).
    Failed = 0,
    /// All required JNI references and method IDs resolved (`i_init_state == 1`).
    Initialized = 1,
}

/// Cached JNI references for `android.media.AudioFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormatFields {
    pub clazz: u64,
    pub encoding_pcm_32bit: i32,
}

/// Cached JNI references and method IDs for `android.media.audiofx.DynamicsProcessing`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DynamicsProcessingClassFields {
    pub clazz: u64,
    pub ctor: u64,
    pub set_input_gain_all_channels_to: u64,
    pub set_enabled: u64,
}

/// Mirrors `struct DynamicsProcessing_fields jfields`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DynamicsProcessingFields {
    pub audio_format: AudioFormatFields,
    pub dynamics_processing: DynamicsProcessingClassFields,
}

/// Represents a JNI exception caught and cleared by `CHECK_EXCEPTION`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JniException {
    pub context: String,
    pub message: String,
}

impl JniException {
    pub fn new(context: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            context: context.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for JniException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.context, self.message)
    }
}

impl std::error::Error for JniException {}

/// Handle to a live `DynamicsProcessing` global JNI object (`jobject`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DynamicsProcessingObject {
    pub global_ref: u64,
    pub session_id: i32,
}

/// Abstraction over the Android JNI environment (`JNIEnv`) and `android_getEnv`.
///
/// Allows safe, deterministic execution and testing without raw `unsafe` JNI pointers.
pub trait DynamicsProcessingBackend {
    /// Mirrors `android_getEnv(obj, THREAD_NAME)`. Returning `Err` indicates no `JNIEnv`
    /// is attached for the current thread without latching `InitState::Failed`.
    fn get_env(&mut self, thread_name: &str) -> VlcResult<()>;

    /// Mirrors `(*env)->FindClass(env, name)`.
    fn find_class(&mut self, name: &str) -> Result<u64, JniException>;

    /// Mirrors `(*env)->GetStaticFieldID` + `GetStaticIntField`.
    fn get_static_int_field(
        &mut self,
        class_id: u64,
        field_name: &str,
        signature: &str,
    ) -> Result<i32, JniException>;

    /// Mirrors `(*env)->NewGlobalRef(env, obj)` for class/object handles.
    fn new_global_ref(&mut self, local_ref: u64) -> Result<u64, JniException>;

    /// Mirrors `(*env)->DeleteLocalRef(env, obj)`.
    fn delete_local_ref(&mut self, local_ref: u64);

    /// Mirrors `(*env)->DeleteGlobalRef(env, obj)`.
    fn delete_global_ref(&mut self, global_ref: u64);

    /// Mirrors `(*env)->GetMethodID(env, clazz, name, sig)`.
    fn get_method_id(
        &mut self,
        class_id: u64,
        name: &str,
        signature: &str,
    ) -> Result<u64, JniException>;

    /// Mirrors `(*env)->NewObject(env, clazz, ctor, session_id)`.
    fn new_object(
        &mut self,
        class_id: u64,
        ctor_id: u64,
        session_id: i32,
    ) -> Result<u64, JniException>;

    /// Mirrors `CallVoidMethod(dp, setInputGainAllChannelsTo, gain_db)`.
    fn call_set_input_gain_all_channels_to(
        &mut self,
        dp_global_ref: u64,
        method_id: u64,
        gain_db: f32,
    ) -> Result<(), JniException>;

    /// Mirrors `CallIntMethod(dp, setEnabled, enabled)`. Returns `0` on success.
    fn call_set_enabled(
        &mut self,
        dp_global_ref: u64,
        method_id: u64,
        enabled: bool,
    ) -> Result<i32, JniException>;
}

#[derive(Debug, Default)]
struct JniInitCache {
    init_state: InitState,
    fields: Option<DynamicsProcessingFields>,
    error_logs: Vec<String>,
}

impl JniInitCache {
    const fn new() -> Self {
        Self {
            init_state: InitState::Uninitialized,
            fields: None,
            error_logs: Vec::new(),
        }
    }

    fn log_error(&mut self, msg: impl Into<String>) {
        self.error_logs.push(msg.into());
    }
}

/// Thread-safe pure-Rust controller mirroring the static lock, cached `jfields`,
/// and lifecycle functions in `dynamicsprocessing_jni.c`.
#[derive(Debug)]
pub struct DynamicsProcessingJni {
    cache: Mutex<JniInitCache>,
}

impl Default for DynamicsProcessingJni {
    fn default() -> Self {
        Self::new()
    }
}

impl DynamicsProcessingJni {
    /// Creates a new uninitialized JNI state container.
    pub const fn new() -> Self {
        Self {
            cache: Mutex::new(JniInitCache::new()),
        }
    }

    /// Returns the current initialization state (`-1`, `0`, or `1`).
    pub fn init_state(&self) -> InitState {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .init_state
    }

    /// Returns the cached JNI fields if initialization succeeded.
    pub fn fields(&self) -> Option<DynamicsProcessingFields> {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fields
    }

    /// Returns recorded diagnostic error messages (mirrors `msg_Err` calls).
    pub fn error_logs(&self) -> Vec<String> {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .error_logs
            .clone()
    }

    /// Mirrors `DynamicsProcessing_InitJNI(vlc_object_t *obj)`.
    ///
    /// Note: if `backend.get_env(THREAD_NAME)` fails, this returns `Err` without
    /// changing `InitState::Uninitialized` to `Failed`, matching upstream behavior.
    pub fn init_jni<B: DynamicsProcessingBackend>(&self, backend: &mut B) -> VlcResult<()> {
        backend.get_env(THREAD_NAME)?;

        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        match guard.init_state {
            InitState::Initialized => return Ok(()),
            InitState::Failed => {
                return Err(VlcError::Generic(
                    "DynamicsProcessing JNI previously failed initialization".to_string(),
                ));
            }
            InitState::Uninitialized => {}
        }

        let audio_format_clazz = match backend.find_class(AUDIO_FORMAT_CLASS) {
            Ok(c) => c,
            Err(err) => {
                guard.log_error(format!("FindClass({AUDIO_FORMAT_CLASS}) failed: {err}"));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let encoding_pcm_32bit = match backend.get_static_int_field(
            audio_format_clazz,
            ENCODING_PCM_32BIT_FIELD,
            INT_FIELD_SIG,
        ) {
            Ok(v) => v,
            Err(err) => {
                guard.log_error(format!(
                    "AudioFormat.ENCODING_PCM_32BIT probe failed: {err}"
                ));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let dp_local_clazz = match backend.find_class(DYNAMICS_PROCESSING_CLASS) {
            Ok(c) => c,
            Err(err) => {
                guard.log_error(format!("FindClass({DYNAMICS_PROCESSING_CLASS}) failed: {err}"));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let dp_global_clazz = match backend.new_global_ref(dp_local_clazz) {
            Ok(c) => c,
            Err(err) => {
                guard.log_error(format!("NewGlobalRef failed: {err}"));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let ctor = match backend.get_method_id(
            dp_local_clazz,
            DYNAMICS_PROCESSING_CTOR_NAME,
            DYNAMICS_PROCESSING_CTOR_SIG,
        ) {
            Ok(m) => m,
            Err(err) => {
                guard.log_error(format!("GetMethodID(DynamicsProcessing.ctor) failed: {err}"));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let set_input_gain_all_channels_to = match backend.get_method_id(
            dp_local_clazz,
            SET_INPUT_GAIN_ALL_CHANNELS_TO_NAME,
            SET_INPUT_GAIN_ALL_CHANNELS_TO_SIG,
        ) {
            Ok(m) => m,
            Err(err) => {
                guard.log_error(format!(
                    "GetMethodID(DynamicsProcessing.setInputGainAllChannelsTo) failed: {err}"
                ));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let set_enabled = match backend.get_method_id(
            dp_local_clazz,
            SET_ENABLED_NAME,
            SET_ENABLED_SIG,
        ) {
            Ok(m) => m,
            Err(err) => {
                guard.log_error(format!(
                    "GetMethodID(DynamicsProcessing.setEnabled) failed: {err}"
                ));
                guard.init_state = InitState::Failed;
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        guard.fields = Some(DynamicsProcessingFields {
            audio_format: AudioFormatFields {
                clazz: audio_format_clazz,
                encoding_pcm_32bit,
            },
            dynamics_processing: DynamicsProcessingClassFields {
                clazz: dp_global_clazz,
                ctor,
                set_input_gain_all_channels_to,
                set_enabled,
            },
        });
        guard.init_state = InitState::Initialized;
        Ok(())
    }

    /// Mirrors `DynamicsProcessing_New(vlc_object_t *obj, int32_t session_id)`.
    pub fn new_instance<B: DynamicsProcessingBackend>(
        &self,
        backend: &mut B,
        session_id: i32,
    ) -> VlcResult<DynamicsProcessingObject> {
        backend.get_env(THREAD_NAME)?;
        self.init_jni(backend)?;

        let dp_fields = {
            let guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .fields
                .map(|f| f.dynamics_processing)
                .ok_or_else(|| VlcError::Generic("DynamicsProcessing fields unavailable".into()))?
        };

        let local_dp = match backend.new_object(dp_fields.clazz, dp_fields.ctor, session_id) {
            Ok(obj) => obj,
            Err(err) => {
                self.record_exception("DynamicsProcessing", "ctor", &err);
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        let global_dp = match backend.new_global_ref(local_dp) {
            Ok(g) => {
                backend.delete_local_ref(local_dp);
                g
            }
            Err(err) => {
                backend.delete_local_ref(local_dp);
                self.record_exception("DynamicsProcessing", "NewGlobalRef", &err);
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        Ok(DynamicsProcessingObject {
            global_ref: global_dp,
            session_id,
        })
    }

    /// Mirrors `DynamicsProcessing_Disable(vlc_object_t *obj, jobject dp)`.
    pub fn disable<B: DynamicsProcessingBackend>(
        &self,
        backend: &mut B,
        dp: DynamicsProcessingObject,
    ) {
        if backend.get_env(THREAD_NAME).is_err() {
            return;
        }
        let Some(method_id) = self.set_enabled_method_id() else {
            return;
        };
        if let Err(err) = backend.call_set_enabled(dp.global_ref, method_id, false) {
            self.record_exception("DynamicsProcessing", SET_ENABLED_NAME, &err);
        }
    }

    /// Mirrors `DynamicsProcessing_SetVolume(vlc_object_t *obj, jobject dp, float volume)`.
    ///
    /// Converts `volume` to dB (`-144.0` when `0.0`, otherwise `20.0 * log10(volume)`),
    /// updates `setInputGainAllChannelsTo`, and enables the effect iff `volume != 1.0`.
    pub fn set_volume<B: DynamicsProcessingBackend>(
        &self,
        backend: &mut B,
        dp: DynamicsProcessingObject,
        volume: f32,
    ) -> VlcResult<()> {
        backend.get_env(THREAD_NAME)?;

        let dp_fields = {
            let guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .fields
                .map(|f| f.dynamics_processing)
                .ok_or_else(|| VlcError::Generic("DynamicsProcessing not initialized".into()))?
        };

        let db = linear_volume_to_db(volume);

        if let Err(err) = backend.call_set_input_gain_all_channels_to(
            dp.global_ref,
            dp_fields.set_input_gain_all_channels_to,
            db,
        ) {
            self.record_exception("DynamicsProcessing", SET_INPUT_GAIN_ALL_CHANNELS_TO_NAME, &err);
            return Err(VlcError::Generic(err.to_string()));
        }

        let enabled = volume != UNITY_LINEAR_VOLUME;
        let ret = match backend.call_set_enabled(dp.global_ref, dp_fields.set_enabled, enabled) {
            Ok(code) => code,
            Err(err) => {
                self.record_exception("DynamicsProcessing", SET_ENABLED_NAME, &err);
                return Err(VlcError::Generic(err.to_string()));
            }
        };

        if ret != 0 {
            return Err(VlcError::Generic(format!(
                "DynamicsProcessing.setEnabled({enabled}) returned status {ret}"
            )));
        }

        Ok(())
    }

    /// Mirrors `DynamicsProcessing_Delete(vlc_object_t *obj, jobject dp)`.
    pub fn delete<B: DynamicsProcessingBackend>(
        &self,
        backend: &mut B,
        dp: DynamicsProcessingObject,
    ) {
        if backend.get_env(THREAD_NAME).is_err() {
            return;
        }
        if let Some(method_id) = self.set_enabled_method_id() {
            if let Err(err) = backend.call_set_enabled(dp.global_ref, method_id, false) {
                self.record_exception("DynamicsProcessing", SET_ENABLED_NAME, &err);
            }
        }
        backend.delete_global_ref(dp.global_ref);
    }

    fn set_enabled_method_id(&self) -> Option<u64> {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fields
            .map(|f| f.dynamics_processing.set_enabled)
    }

    fn record_exception(&self, class_name: &str, method_name: &str, err: &JniException) {
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.log_error(format!(
            "{class_name}.{method_name} triggered an exception ! ({err})"
        ));
    }
}

static GLOBAL_DYNAMICS_PROCESSING_JNI: DynamicsProcessingJni = DynamicsProcessingJni::new();

/// Converts linear audio gain (`volume`) to decibels using the exact upstream formula:
/// `volume == 0.0 ? -144.0 : 20.0 * log10(volume)`.
#[inline]
pub fn linear_volume_to_db(volume: f32) -> f32 {
    if volume == 0.0 {
        SILENCE_GAIN_DB
    } else {
        20.0_f32 * volume.log10()
    }
}

/// Top-level entrypoint mirroring `DynamicsProcessing_InitJNI(vlc_object_t *obj)`.
pub fn dynamics_processing_init_jni<B: DynamicsProcessingBackend>(
    backend: &mut B,
) -> VlcResult<()> {
    GLOBAL_DYNAMICS_PROCESSING_JNI.init_jni(backend)
}

/// Top-level entrypoint mirroring `DynamicsProcessing_New(vlc_object_t *obj, int32_t session_id)`.
pub fn dynamics_processing_new<B: DynamicsProcessingBackend>(
    backend: &mut B,
    session_id: i32,
) -> VlcResult<DynamicsProcessingObject> {
    GLOBAL_DYNAMICS_PROCESSING_JNI.new_instance(backend, session_id)
}

/// Top-level entrypoint mirroring `DynamicsProcessing_SetVolume(vlc_object_t *obj, jobject dp, float volume)`.
pub fn dynamics_processing_set_volume<B: DynamicsProcessingBackend>(
    backend: &mut B,
    dp: DynamicsProcessingObject,
    volume: f32,
) -> VlcResult<()> {
    GLOBAL_DYNAMICS_PROCESSING_JNI.set_volume(backend, dp, volume)
}

/// Top-level entrypoint mirroring `DynamicsProcessing_Disable(vlc_object_t *obj, jobject dp)`.
pub fn dynamics_processing_disable<B: DynamicsProcessingBackend>(
    backend: &mut B,
    dp: DynamicsProcessingObject,
) {
    GLOBAL_DYNAMICS_PROCESSING_JNI.disable(backend, dp);
}

/// Top-level entrypoint mirroring `DynamicsProcessing_Delete(vlc_object_t *obj, jobject dp)`.
pub fn dynamics_processing_delete<B: DynamicsProcessingBackend>(
    backend: &mut B,
    dp: DynamicsProcessingObject,
) {
    GLOBAL_DYNAMICS_PROCESSING_JNI.delete(backend, dp);
}

/// Simulated pure-Rust Android `DynamicsProcessing` instance state.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SimulatedDpInstance {
    pub session_id: i32,
    pub enabled: bool,
    pub input_gain_db: f32,
}

/// Pure-Rust in-memory implementation of `DynamicsProcessingBackend` modeling
/// Android API 31+ (`ENCODING_PCM_32BIT`) probing, reference lifecycles, and DSP gain state.
#[derive(Debug, Clone)]
pub struct InMemoryDynamicsProcessingBackend {
    pub env_attached: bool,
    pub android_api_31_plus: bool,
    pub next_handle: u64,
    pub local_refs: HashMap<u64, i32>,
    pub global_refs: HashMap<u64, SimulatedDpInstance>,
    pub global_class_refs: HashMap<u64, String>,
    pub fail_on_set_gain: Option<String>,
    pub fail_on_set_enabled: Option<String>,
    pub set_enabled_status_code: i32,
}

impl Default for InMemoryDynamicsProcessingBackend {
    fn default() -> Self {
        Self::new(true)
    }
}

impl InMemoryDynamicsProcessingBackend {
    /// Creates an in-memory backend; set `android_api_31_plus = false` to simulate pre-Android 12.
    pub fn new(android_api_31_plus: bool) -> Self {
        Self {
            env_attached: true,
            android_api_31_plus,
            next_handle: 100,
            local_refs: HashMap::new(),
            global_refs: HashMap::new(),
            global_class_refs: HashMap::new(),
            fail_on_set_gain: None,
            fail_on_set_enabled: None,
            set_enabled_status_code: 0,
        }
    }

    fn alloc_handle(&mut self) -> u64 {
        let id = self.next_handle;
        self.next_handle += 1;
        id
    }
}

impl DynamicsProcessingBackend for InMemoryDynamicsProcessingBackend {
    fn get_env(&mut self, thread_name: &str) -> VlcResult<()> {
        if !self.env_attached || thread_name.is_empty() {
            return Err(VlcError::Generic("android_getEnv returned NULL".into()));
        }
        Ok(())
    }

    fn find_class(&mut self, name: &str) -> Result<u64, JniException> {
        match name {
            AUDIO_FORMAT_CLASS | DYNAMICS_PROCESSING_CLASS => {
                let id = self.alloc_handle();
                self.global_class_refs.insert(id, name.to_string());
                Ok(id)
            }
            _ => Err(JniException::new(
                "FindClass",
                format!("ClassNotFoundException: {name}"),
            )),
        }
    }

    fn get_static_int_field(
        &mut self,
        class_id: u64,
        field_name: &str,
        signature: &str,
    ) -> Result<i32, JniException> {
        let class_name = self
            .global_class_refs
            .get(&class_id)
            .map(String::as_str)
            .unwrap_or("");
        if class_name == AUDIO_FORMAT_CLASS
            && field_name == ENCODING_PCM_32BIT_FIELD
            && signature == INT_FIELD_SIG
            && self.android_api_31_plus
        {
            Ok(DEFAULT_ENCODING_PCM_32BIT)
        } else {
            Err(JniException::new(
                "GetStaticFieldID",
                format!("NoSuchFieldError: {class_name}.{field_name}:{signature}"),
            ))
        }
    }

    fn new_global_ref(&mut self, local_ref: u64) -> Result<u64, JniException> {
        if let Some(class_name) = self.global_class_refs.get(&local_ref).cloned() {
            let id = self.alloc_handle();
            self.global_class_refs.insert(id, class_name);
            return Ok(id);
        }
        if let Some(session_id) = self.local_refs.get(&local_ref).copied() {
            let id = self.alloc_handle();
            self.global_refs.insert(
                id,
                SimulatedDpInstance {
                    session_id,
                    enabled: false,
                    input_gain_db: 0.0,
                },
            );
            return Ok(id);
        }
        Err(JniException::new("NewGlobalRef", "Invalid local reference"))
    }

    fn delete_local_ref(&mut self, local_ref: u64) {
        self.local_refs.remove(&local_ref);
    }

    fn delete_global_ref(&mut self, global_ref: u64) {
        self.global_refs.remove(&global_ref);
        self.global_class_refs.remove(&global_ref);
    }

    fn get_method_id(
        &mut self,
        class_id: u64,
        name: &str,
        signature: &str,
    ) -> Result<u64, JniException> {
        let class_name = self
            .global_class_refs
            .get(&class_id)
            .map(String::as_str)
            .unwrap_or("");
        if class_name != DYNAMICS_PROCESSING_CLASS {
            return Err(JniException::new(
                "GetMethodID",
                format!("Unexpected class {class_name}"),
            ));
        }
        match (name, signature) {
            (DYNAMICS_PROCESSING_CTOR_NAME, DYNAMICS_PROCESSING_CTOR_SIG) => Ok(1),
            (SET_INPUT_GAIN_ALL_CHANNELS_TO_NAME, SET_INPUT_GAIN_ALL_CHANNELS_TO_SIG) => Ok(2),
            (SET_ENABLED_NAME, SET_ENABLED_SIG) => Ok(3),
            _ => Err(JniException::new(
                "GetMethodID",
                format!("NoSuchMethodError: {name}{signature}"),
            )),
        }
    }

    fn new_object(
        &mut self,
        class_id: u64,
        ctor_id: u64,
        session_id: i32,
    ) -> Result<u64, JniException> {
        if !self.global_class_refs.contains_key(&class_id) || ctor_id != 1 {
            return Err(JniException::new("NewObject", "Invalid class or ctor ID"));
        }
        let local_id = self.alloc_handle();
        self.local_refs.insert(local_id, session_id);
        Ok(local_id)
    }

    fn call_set_input_gain_all_channels_to(
        &mut self,
        dp_global_ref: u64,
        method_id: u64,
        gain_db: f32,
    ) -> Result<(), JniException> {
        if let Some(msg) = self.fail_on_set_gain.clone() {
            return Err(JniException::new("setInputGainAllChannelsTo", msg));
        }
        if method_id != 2 {
            return Err(JniException::new(
                "setInputGainAllChannelsTo",
                "Invalid method ID",
            ));
        }
        let inst = self
            .global_refs
            .get_mut(&dp_global_ref)
            .ok_or_else(|| JniException::new("setInputGainAllChannelsTo", "Invalid object"))?;
        inst.input_gain_db = gain_db;
        Ok(())
    }

    fn call_set_enabled(
        &mut self,
        dp_global_ref: u64,
        method_id: u64,
        enabled: bool,
    ) -> Result<i32, JniException> {
        if let Some(msg) = self.fail_on_set_enabled.clone() {
            return Err(JniException::new("setEnabled", msg));
        }
        if method_id != 3 {
            return Err(JniException::new("setEnabled", "Invalid method ID"));
        }
        let inst = self
            .global_refs
            .get_mut(&dp_global_ref)
            .ok_or_else(|| JniException::new("setEnabled", "Invalid object"))?;
        inst.enabled = enabled;
        Ok(self.set_enabled_status_code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_volume_to_db_conversion() {
        assert_eq!(linear_volume_to_db(0.0), SILENCE_GAIN_DB);
        assert_eq!(linear_volume_to_db(-0.0), SILENCE_GAIN_DB);
        assert!((linear_volume_to_db(1.0) - 0.0).abs() < 1e-6);
        assert!((linear_volume_to_db(0.1) - (-20.0)).abs() < 1e-5);
        assert!((linear_volume_to_db(0.5) - (-6.0205999)).abs() < 1e-5);
    }

    #[test]
    fn test_init_jni_requires_android_12_pcm_32bit_probe() {
        let jni = DynamicsProcessingJni::new();
        let mut pre_api31 = InMemoryDynamicsProcessingBackend::new(false);

        assert_eq!(jni.init_state(), InitState::Uninitialized);
        assert!(jni.init_jni(&mut pre_api31).is_err());
        assert_eq!(jni.init_state(), InitState::Failed);

        // Once latched as Failed, subsequent probes even with API 31+ stay failed
        let mut api31 = InMemoryDynamicsProcessingBackend::new(true);
        assert!(jni.init_jni(&mut api31).is_err());
        assert_eq!(jni.init_state(), InitState::Failed);
        assert!(jni.fields().is_none());
    }

    #[test]
    fn test_init_jni_no_env_does_not_latch_failure() {
        let jni = DynamicsProcessingJni::new();
        let mut backend = InMemoryDynamicsProcessingBackend::new(true);
        backend.env_attached = false;

        assert!(jni.init_jni(&mut backend).is_err());
        assert_eq!(jni.init_state(), InitState::Uninitialized);

        backend.env_attached = true;
        assert!(jni.init_jni(&mut backend).is_ok());
        assert_eq!(jni.init_state(), InitState::Initialized);
        assert_eq!(
            jni.fields().unwrap().audio_format.encoding_pcm_32bit,
            DEFAULT_ENCODING_PCM_32BIT
        );
    }

    #[test]
    fn test_new_set_volume_disable_delete_lifecycle() {
        let jni = DynamicsProcessingJni::new();
        let mut backend = InMemoryDynamicsProcessingBackend::new(true);

        let dp = jni.new_instance(&mut backend, 42).expect("create dp");
        assert_eq!(dp.session_id, 42);
        assert!(backend.local_refs.is_empty());
        assert!(backend.global_refs.contains_key(&dp.global_ref));

        jni.set_volume(&mut backend, dp, 0.1).expect("set 0.1");
        let state = backend.global_refs[&dp.global_ref];
        assert!(state.enabled);
        assert!((state.input_gain_db - (-20.0)).abs() < 1e-5);

        // Unity volume disables the effect
        jni.set_volume(&mut backend, dp, 1.0).expect("set 1.0");
        let state = backend.global_refs[&dp.global_ref];
        assert!(!state.enabled);
        assert!((state.input_gain_db - 0.0).abs() < 1e-6);

        // Zero volume enables with -144 dB floor
        jni.set_volume(&mut backend, dp, 0.0).expect("set 0.0");
        let state = backend.global_refs[&dp.global_ref];
        assert!(state.enabled);
        assert_eq!(state.input_gain_db, SILENCE_GAIN_DB);

        jni.disable(&mut backend, dp);
        assert!(!backend.global_refs[&dp.global_ref].enabled);

        jni.delete(&mut backend, dp);
        assert!(!backend.global_refs.contains_key(&dp.global_ref));
    }

    #[test]
    fn test_set_volume_error_on_nonzero_status_or_exception() {
        let jni = DynamicsProcessingJni::new();
        let mut backend = InMemoryDynamicsProcessingBackend::new(true);
        let dp = jni.new_instance(&mut backend, 7).expect("create dp");

        backend.set_enabled_status_code = -1;
        assert!(jni.set_volume(&mut backend, dp, 0.5).is_err());

        backend.set_enabled_status_code = 0;
        backend.fail_on_set_gain = Some("IllegalStateException".to_string());
        assert!(jni.set_volume(&mut backend, dp, 0.5).is_err());
        assert!(!jni.error_logs().is_empty());

        backend.fail_on_set_gain = None;
        backend.fail_on_set_enabled = Some("RuntimeException".to_string());
        assert!(jni.set_volume(&mut backend, dp, 0.5).is_err());
    }
}
