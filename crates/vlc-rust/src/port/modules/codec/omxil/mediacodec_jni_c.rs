//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/mediacodec_jni.c`.
//!
//! Copyright © 2015 VLC authors and VideoLAN, VideoLabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version, or (where applicable) the GNU General
//! Public License as published by the Free Software Foundation; either version
//! 2.0 of the License, or (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Thread name used when attaching the Android JNI environment (`THREAD_NAME`).
pub const THREAD_NAME: &str = "mediacodec";

/// Quirk flags mirrored from `modules/codec/omxil/mediacodec.h`.
pub const MC_API_NO_QUIRKS: u32 = 0;
pub const MC_API_QUIRKS_NEED_CSD: u32 = 0x1;
pub const MC_API_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const MC_API_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;
pub const MC_API_VIDEO_QUIRKS_ADAPTIVE: u32 = 0x1000;
pub const MC_API_VIDEO_QUIRKS_IGNORE_SIZE: u32 = 0x2000;

/// Android Java class and feature names queried via JNI.
pub const CLASS_MEDIA_CODEC_LIST: &str = "android/media/MediaCodecList";
pub const CLASS_MEDIA_CODEC_INFO: &str = "android/media/MediaCodecInfo";
pub const CLASS_CODEC_CAPABILITIES: &str = "android/media/MediaCodecInfo$CodecCapabilities";
pub const CLASS_CODEC_PROFILE_LEVEL: &str = "android/media/MediaCodecInfo$CodecProfileLevel";
pub const CLASS_ANDROID_OS_BUILD: &str = "android/os/Build";

pub const FEATURE_ADAPTIVE_PLAYBACK: &str = "adaptive-playback";
pub const LUME_DECODER_PREFIX: &str = "OMX.LUMEVideoDecoder";
pub const MTK_DECODER_PREFIX: &str = "OMX.MTK.VIDEO.DECODER.";
pub const AMAZON_MANUFACTURER: &str = "Amazon";

/// JNI member kind (`enum Types` in `mediacodec_jni.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum JniMemberKind {
    Method,
    StaticMethod,
    Field,
}

/// Target slot inside [`JFields`] corresponding to `offsetof(struct jfields, ...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum JniFieldSlot {
    MediaCodecListClass,
    GetCodecCount,
    GetCodecInfoAt,
    IsEncoder,
    IsHardwareAccelerated,
    IsSoftwareOnly,
    GetSupportedTypes,
    GetName,
    GetCapabilitiesForType,
    IsFeatureSupported,
    ProfileLevelsField,
    ProfileField,
    LevelField,
}

/// Class descriptor entry (`struct classname`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct JniClassSpec {
    pub name: &'static str,
    pub slot: JniFieldSlot,
}

/// Member descriptor entry (`struct member`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct JniMemberSpec {
    pub name: &'static str,
    pub sig: &'static str,
    pub class_name: &'static str,
    pub slot: JniFieldSlot,
    pub kind: JniMemberKind,
    pub critical: bool,
}

/// Static table of JNI classes required by MediaCodec discovery (`classes[]`).
pub const JNI_CLASSES: &[JniClassSpec] = &[JniClassSpec {
    name: CLASS_MEDIA_CODEC_LIST,
    slot: JniFieldSlot::MediaCodecListClass,
}];

/// Static table of JNI methods and fields required by MediaCodec discovery (`members[]`).
pub const JNI_MEMBERS: &[JniMemberSpec] = &[
    JniMemberSpec {
        name: "getCodecCount",
        sig: "()I",
        class_name: CLASS_MEDIA_CODEC_LIST,
        slot: JniFieldSlot::GetCodecCount,
        kind: JniMemberKind::StaticMethod,
        critical: true,
    },
    JniMemberSpec {
        name: "getCodecInfoAt",
        sig: "(I)Landroid/media/MediaCodecInfo;",
        class_name: CLASS_MEDIA_CODEC_LIST,
        slot: JniFieldSlot::GetCodecInfoAt,
        kind: JniMemberKind::StaticMethod,
        critical: true,
    },
    JniMemberSpec {
        name: "isEncoder",
        sig: "()Z",
        class_name: CLASS_MEDIA_CODEC_INFO,
        slot: JniFieldSlot::IsEncoder,
        kind: JniMemberKind::Method,
        critical: true,
    },
    JniMemberSpec {
        name: "isHardwareAccelerated",
        sig: "()Z",
        class_name: CLASS_MEDIA_CODEC_INFO,
        slot: JniFieldSlot::IsHardwareAccelerated,
        kind: JniMemberKind::Method,
        critical: false,
    },
    JniMemberSpec {
        name: "isSoftwareOnly",
        sig: "()Z",
        class_name: CLASS_MEDIA_CODEC_INFO,
        slot: JniFieldSlot::IsSoftwareOnly,
        kind: JniMemberKind::Method,
        critical: false,
    },
    JniMemberSpec {
        name: "getSupportedTypes",
        sig: "()[Ljava/lang/String;",
        class_name: CLASS_MEDIA_CODEC_INFO,
        slot: JniFieldSlot::GetSupportedTypes,
        kind: JniMemberKind::Method,
        critical: true,
    },
    JniMemberSpec {
        name: "getName",
        sig: "()Ljava/lang/String;",
        class_name: CLASS_MEDIA_CODEC_INFO,
        slot: JniFieldSlot::GetName,
        kind: JniMemberKind::Method,
        critical: true,
    },
    JniMemberSpec {
        name: "getCapabilitiesForType",
        sig: "(Ljava/lang/String;)Landroid/media/MediaCodecInfo$CodecCapabilities;",
        class_name: CLASS_MEDIA_CODEC_INFO,
        slot: JniFieldSlot::GetCapabilitiesForType,
        kind: JniMemberKind::Method,
        critical: true,
    },
    JniMemberSpec {
        name: "isFeatureSupported",
        sig: "(Ljava/lang/String;)Z",
        class_name: CLASS_CODEC_CAPABILITIES,
        slot: JniFieldSlot::IsFeatureSupported,
        kind: JniMemberKind::Method,
        critical: false,
    },
    JniMemberSpec {
        name: "profileLevels",
        sig: "[Landroid/media/MediaCodecInfo$CodecProfileLevel;",
        class_name: CLASS_CODEC_CAPABILITIES,
        slot: JniFieldSlot::ProfileLevelsField,
        kind: JniMemberKind::Field,
        critical: true,
    },
    JniMemberSpec {
        name: "profile",
        sig: "I",
        class_name: CLASS_CODEC_PROFILE_LEVEL,
        slot: JniFieldSlot::ProfileField,
        kind: JniMemberKind::Field,
        critical: true,
    },
    JniMemberSpec {
        name: "level",
        sig: "I",
        class_name: CLASS_CODEC_PROFILE_LEVEL,
        slot: JniFieldSlot::LevelField,
        kind: JniMemberKind::Field,
        critical: true,
    },
];

/// Opaque JNI class identifier.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JniClassId(pub String);

/// Opaque JNI method identifier.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JniMethodId {
    pub class_name: String,
    pub name: String,
    pub sig: String,
    pub is_static: bool,
}

/// Opaque JNI field identifier.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JniFieldId {
    pub class_name: String,
    pub name: String,
    pub sig: String,
}

/// Resolved JNI classes, methods, and fields (`struct jfields`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct JFields {
    pub media_codec_list_class: Option<JniClassId>,
    pub get_codec_count: Option<JniMethodId>,
    pub get_codec_info_at: Option<JniMethodId>,
    pub is_encoder: Option<JniMethodId>,
    pub get_capabilities_for_type: Option<JniMethodId>,
    pub is_hardware_accelerated: Option<JniMethodId>,
    pub is_software_only: Option<JniMethodId>,
    pub is_feature_supported: Option<JniMethodId>,
    pub profile_levels_field: Option<JniFieldId>,
    pub profile_field: Option<JniFieldId>,
    pub level_field: Option<JniFieldId>,
    pub get_supported_types: Option<JniMethodId>,
    pub get_name: Option<JniMethodId>,
}

/// One-time initialization state matching `static int i_init_state` (`-1`, `0`, `1`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum JniInitState {
    Uninitialized,
    Failed,
    Initialized,
}

/// Thread-safe JNI field cache replacing static `lock`, `i_init_state`, and `jfields`.
#[derive(Debug)]
pub struct JniFieldCache {
    inner: Mutex<JniFieldCacheInner>,
}

#[derive(Debug)]
struct JniFieldCacheInner {
    state: JniInitState,
    fields: JFields,
}

impl Default for JniFieldCache {
    fn default() -> Self {
        Self::new()
    }
}

impl JniFieldCache {
    /// Creates an uninitialized JNI field cache.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(JniFieldCacheInner {
                state: JniInitState::Uninitialized,
                fields: JFields::default(),
            }),
        }
    }

    /// Returns the current initialization state.
    pub fn state(&self) -> JniInitState {
        self.inner
            .lock()
            .map(|g| g.state)
            .unwrap_or(JniInitState::Failed)
    }

    /// Returns a cloned snapshot of resolved [`JFields`] if initialization succeeded.
    pub fn fields(&self) -> Option<JFields> {
        let guard = self.inner.lock().ok()?;
        if guard.state == JniInitState::Initialized {
            Some(guard.fields.clone())
        } else {
            None
        }
    }
}

/// Android `MediaCodecInfo.CodecProfileLevel` representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CodecProfileLevel {
    pub profile: i32,
    pub level: i32,
}

/// Android `MediaCodecInfo.CodecCapabilities` representation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CodecCapabilities {
    pub profile_levels: Vec<CodecProfileLevel>,
    pub supported_features: Vec<String>,
}

/// Android `MediaCodecInfo` representation.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaCodecInfo {
    pub name: String,
    pub is_encoder: bool,
    pub is_hardware_accelerated: Option<bool>,
    pub is_software_only: Option<bool>,
    pub supported_types: Vec<String>,
    pub capabilities_by_type: HashMap<String, Result<CodecCapabilities, String>>,
}

/// Diagnostics collected during `init_jni_fields` and `media_codec_get_name`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MediaCodecLog {
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub debugs: Vec<String>,
}

impl MediaCodecLog {
    fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    fn err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }

    fn dbg(&mut self, msg: impl Into<String>) {
        self.debugs.push(msg.into());
    }
}

/// Trait abstracting Android JNI calls used by `mediacodec_jni.c`.
pub trait MediaCodecJniEnv {
    /// Checks whether a JNI exception is pending and clears it (`check_exception`).
    fn check_exception(&mut self) -> bool;

    /// Converts a UTF-8 string into a JNI string (`jni_new_string`).
    fn new_string(&mut self, value: &str) -> Option<String>;

    /// Looks up a Java class (`FindClass`).
    fn find_class(&mut self, name: &str) -> Option<JniClassId>;

    /// Looks up an instance method (`GetMethodID`).
    fn get_method_id(&mut self, class: &JniClassId, name: &str, sig: &str) -> Option<JniMethodId>;

    /// Looks up a static method (`GetStaticMethodID`).
    fn get_static_method_id(
        &mut self,
        class: &JniClassId,
        name: &str,
        sig: &str,
    ) -> Option<JniMethodId>;

    /// Looks up an instance field (`GetFieldID`).
    fn get_field_id(&mut self, class: &JniClassId, name: &str, sig: &str) -> Option<JniFieldId>;

    /// Reads `android.os.Build.MANUFACTURER` (`GetManufacturer`).
    fn get_build_manufacturer(&mut self) -> Option<String>;

    /// Invokes `MediaCodecList.getCodecCount()`.
    fn get_codec_count(&mut self, fields: &JFields) -> usize;

    /// Invokes `MediaCodecList.getCodecInfoAt(index)`.
    fn get_codec_info_at(&mut self, fields: &JFields, index: usize) -> Option<MediaCodecInfo>;

    /// Invokes `MediaCodecInfo.getCapabilitiesForType(mime)`.
    fn get_capabilities_for_type(
        &mut self,
        fields: &JFields,
        info: &MediaCodecInfo,
        mime: &str,
    ) -> Option<CodecCapabilities>;

    /// Invokes `CodecCapabilities.isFeatureSupported(feature)`.
    fn is_feature_supported(
        &mut self,
        fields: &JFields,
        caps: &CodecCapabilities,
        feature: &str,
    ) -> bool;
}

/// Self-contained in-memory Android JNI environment for deterministic MediaCodec probing.
#[derive(Debug, Clone)]
pub struct AndroidJniEnv {
    pub manufacturer: Option<String>,
    pub codecs: Vec<MediaCodecInfo>,
    pub missing_classes: Vec<String>,
    pub missing_members: Vec<String>,
    pub pending_exception: bool,
    pub invalid_utf_inputs: Vec<String>,
}

impl Default for AndroidJniEnv {
    fn default() -> Self {
        Self {
            manufacturer: None,
            codecs: Vec::new(),
            missing_classes: Vec::new(),
            missing_members: Vec::new(),
            pending_exception: false,
            invalid_utf_inputs: Vec::new(),
        }
    }
}

impl AndroidJniEnv {
    /// Creates an environment populated with standard Android MediaCodec classes.
    pub fn new(manufacturer: Option<String>, codecs: Vec<MediaCodecInfo>) -> Self {
        Self {
            manufacturer,
            codecs,
            ..Self::default()
        }
    }

    fn has_class(&self, name: &str) -> bool {
        let known = matches!(
            name,
            CLASS_MEDIA_CODEC_LIST
                | CLASS_MEDIA_CODEC_INFO
                | CLASS_CODEC_CAPABILITIES
                | CLASS_CODEC_PROFILE_LEVEL
                | CLASS_ANDROID_OS_BUILD
        );
        known && !self.missing_classes.iter().any(|c| c == name)
    }

    fn has_member(&self, class_name: &str, member_name: &str) -> bool {
        if self.missing_members.iter().any(|m| m == member_name) {
            return false;
        }
        let fq = format!("{class_name}.{member_name}");
        !self.missing_members.iter().any(|m| m == &fq)
    }
}

impl MediaCodecJniEnv for AndroidJniEnv {
    fn check_exception(&mut self) -> bool {
        if self.pending_exception {
            self.pending_exception = false;
            true
        } else {
            false
        }
    }

    fn new_string(&mut self, value: &str) -> Option<String> {
        if self.invalid_utf_inputs.iter().any(|s| s == value) {
            self.pending_exception = true;
            let _ = self.check_exception();
            None
        } else if self.check_exception() {
            None
        } else {
            Some(value.to_owned())
        }
    }

    fn find_class(&mut self, name: &str) -> Option<JniClassId> {
        if self.has_class(name) {
            Some(JniClassId(name.to_owned()))
        } else {
            self.pending_exception = true;
            None
        }
    }

    fn get_method_id(&mut self, class: &JniClassId, name: &str, sig: &str) -> Option<JniMethodId> {
        if self.has_member(&class.0, name) {
            Some(JniMethodId {
                class_name: class.0.clone(),
                name: name.to_owned(),
                sig: sig.to_owned(),
                is_static: false,
            })
        } else {
            self.pending_exception = true;
            None
        }
    }

    fn get_static_method_id(
        &mut self,
        class: &JniClassId,
        name: &str,
        sig: &str,
    ) -> Option<JniMethodId> {
        if self.has_member(&class.0, name) {
            Some(JniMethodId {
                class_name: class.0.clone(),
                name: name.to_owned(),
                sig: sig.to_owned(),
                is_static: true,
            })
        } else {
            self.pending_exception = true;
            None
        }
    }

    fn get_field_id(&mut self, class: &JniClassId, name: &str, sig: &str) -> Option<JniFieldId> {
        if self.has_member(&class.0, name) {
            Some(JniFieldId {
                class_name: class.0.clone(),
                name: name.to_owned(),
                sig: sig.to_owned(),
            })
        } else {
            self.pending_exception = true;
            None
        }
    }

    fn get_build_manufacturer(&mut self) -> Option<String> {
        if self.find_class(CLASS_ANDROID_OS_BUILD).is_none() {
            let _ = self.check_exception();
            return None;
        }
        if !self.has_member(CLASS_ANDROID_OS_BUILD, "MANUFACTURER") {
            self.pending_exception = true;
            let _ = self.check_exception();
            return None;
        }
        self.manufacturer.clone()
    }

    fn get_codec_count(&mut self, fields: &JFields) -> usize {
        if fields.media_codec_list_class.is_some() && fields.get_codec_count.is_some() {
            self.codecs.len()
        } else {
            0
        }
    }

    fn get_codec_info_at(&mut self, fields: &JFields, index: usize) -> Option<MediaCodecInfo> {
        if fields.media_codec_list_class.is_some() && fields.get_codec_info_at.is_some() {
            self.codecs.get(index).cloned()
        } else {
            None
        }
    }

    fn get_capabilities_for_type(
        &mut self,
        fields: &JFields,
        info: &MediaCodecInfo,
        mime: &str,
    ) -> Option<CodecCapabilities> {
        fields.get_capabilities_for_type.as_ref()?;
        match info.capabilities_by_type.get(mime) {
            Some(Ok(caps)) => Some(caps.clone()),
            Some(Err(_)) => {
                self.pending_exception = true;
                None
            }
            None => None,
        }
    }

    fn is_feature_supported(
        &mut self,
        fields: &JFields,
        caps: &CodecCapabilities,
        feature: &str,
    ) -> bool {
        if fields.is_feature_supported.is_none() {
            return false;
        }
        caps.supported_features.iter().any(|f| f == feature)
    }
}

/// Port of C `jstrcmp`: returns `0` when `jni_str` matches `target` exactly in
/// byte length and content, and `-1` (or non-zero) otherwise.
pub fn jstrcmp(jni_str: &str, target: &str) -> i32 {
    let a = jni_str.as_bytes();
    let b = target.as_bytes();
    if a.len() != b.len() {
        return -1;
    }
    if a == b {
        0
    } else {
        for (&x, &y) in a.iter().zip(b.iter()) {
            if x != y {
                return (x as i32) - (y as i32);
            }
        }
        0
    }
}

/// Port of C `check_exception(JNIEnv *env)`.
pub fn check_exception<E: MediaCodecJniEnv>(env: &mut E) -> bool {
    env.check_exception()
}

/// Port of C `jni_new_string(JNIEnv *env, const char *psz_string)`.
pub fn jni_new_string<E: MediaCodecJniEnv>(env: &mut E, value: &str) -> Option<String> {
    env.new_string(value)
}

/// Port of C `GetManufacturer(JNIEnv *env)`.
pub fn get_manufacturer<E: MediaCodecJniEnv>(env: &mut E) -> Option<String> {
    env.get_build_manufacturer()
}

/// Port of C `InitJNIFields(vlc_object_t *p_obj, JNIEnv *env)`.
///
/// Performs one-time initialization guarded by `cache`'s mutex. Once
/// initialization fails (`JniInitState::Failed`) or succeeds
/// (`JniInitState::Initialized`), subsequent calls return immediately without
/// re-probing JNI classes or members.
pub fn init_jni_fields<E: MediaCodecJniEnv>(
    cache: &JniFieldCache,
    env: &mut E,
    log: &mut MediaCodecLog,
) -> bool {
    let mut guard = match cache.inner.lock() {
        Ok(g) => g,
        Err(_) => {
            log.err("MediaCodec jni init failed");
            return false;
        }
    };

    if guard.state != JniInitState::Uninitialized {
        let ok = guard.state == JniInitState::Initialized;
        if !ok {
            log.err("MediaCodec jni init failed");
        }
        return ok;
    }

    guard.state = JniInitState::Failed;

    for cls in JNI_CLASSES {
        let found = env.find_class(cls.name);
        if check_exception(env) || found.is_none() {
            log.warn(format!("Unable to find class {}", cls.name));
            log.err("MediaCodec jni init failed");
            return false;
        }
        if cls.slot == JniFieldSlot::MediaCodecListClass {
            guard.fields.media_codec_list_class = found;
        }
    }

    let mut last_class_name: Option<&'static str> = None;
    let mut last_class: Option<JniClassId> = None;

    for member in JNI_MEMBERS {
        if last_class_name != Some(member.class_name) {
            last_class = env.find_class(member.class_name);
            last_class_name = Some(member.class_name);
        }

        if check_exception(env) || last_class.is_none() {
            log.warn(format!("Unable to find class {}", member.class_name));
            log.err("MediaCodec jni init failed");
            return false;
        }

        let cls = match last_class.as_ref() {
            Some(c) => c,
            None => {
                log.err("MediaCodec jni init failed");
                return false;
            }
        };

        match member.kind {
            JniMemberKind::Method => {
                let id = env.get_method_id(cls, member.name, member.sig);
                if check_exception(env) || id.is_none() {
                    log.warn(format!(
                        "Unable to find the member {} in {}",
                        member.name, member.class_name
                    ));
                    if member.critical {
                        log.err("MediaCodec jni init failed");
                        return false;
                    }
                } else {
                    assign_method_slot(&mut guard.fields, member.slot, id);
                }
            }
            JniMemberKind::StaticMethod => {
                let id = env.get_static_method_id(cls, member.name, member.sig);
                if check_exception(env) || id.is_none() {
                    log.warn(format!(
                        "Unable to find the member {} in {}",
                        member.name, member.class_name
                    ));
                    if member.critical {
                        log.err("MediaCodec jni init failed");
                        return false;
                    }
                } else {
                    assign_method_slot(&mut guard.fields, member.slot, id);
                }
            }
            JniMemberKind::Field => {
                let id = env.get_field_id(cls, member.name, member.sig);
                if check_exception(env) || id.is_none() {
                    log.warn(format!(
                        "Unable to find the member {} in {}",
                        member.name, member.class_name
                    ));
                    if member.critical {
                        log.err("MediaCodec jni init failed");
                        return false;
                    }
                } else {
                    assign_field_slot(&mut guard.fields, member.slot, id);
                }
            }
        }
    }

    guard.state = JniInitState::Initialized;
    true
}

fn assign_method_slot(fields: &mut JFields, slot: JniFieldSlot, id: Option<JniMethodId>) {
    match slot {
        JniFieldSlot::GetCodecCount => fields.get_codec_count = id,
        JniFieldSlot::GetCodecInfoAt => fields.get_codec_info_at = id,
        JniFieldSlot::IsEncoder => fields.is_encoder = id,
        JniFieldSlot::IsHardwareAccelerated => fields.is_hardware_accelerated = id,
        JniFieldSlot::IsSoftwareOnly => fields.is_software_only = id,
        JniFieldSlot::GetSupportedTypes => fields.get_supported_types = id,
        JniFieldSlot::GetName => fields.get_name = id,
        JniFieldSlot::GetCapabilitiesForType => fields.get_capabilities_for_type = id,
        JniFieldSlot::IsFeatureSupported => fields.is_feature_supported = id,
        JniFieldSlot::MediaCodecListClass
        | JniFieldSlot::ProfileLevelsField
        | JniFieldSlot::ProfileField
        | JniFieldSlot::LevelField => {}
    }
}

fn assign_field_slot(fields: &mut JFields, slot: JniFieldSlot, id: Option<JniFieldId>) {
    match slot {
        JniFieldSlot::ProfileLevelsField => fields.profile_levels_field = id,
        JniFieldSlot::ProfileField => fields.profile_field = id,
        JniFieldSlot::LevelField => fields.level_field = id,
        JniFieldSlot::MediaCodecListClass
        | JniFieldSlot::GetCodecCount
        | JniFieldSlot::GetCodecInfoAt
        | JniFieldSlot::IsEncoder
        | JniFieldSlot::IsHardwareAccelerated
        | JniFieldSlot::IsSoftwareOnly
        | JniFieldSlot::GetSupportedTypes
        | JniFieldSlot::GetName
        | JniFieldSlot::GetCapabilitiesForType
        | JniFieldSlot::IsFeatureSupported => {}
    }
}

/// Request parameters for [`media_codec_get_name`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaCodecQuery<'a> {
    pub codec: VlcFourcc,
    pub mime: &'a str,
    pub profile: i32,
    pub hardware_only: bool,
}

/// Result returned when a matching MediaCodec decoder is selected.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaCodecMatch {
    pub name: String,
    pub quirks: u32,
    pub is_hardware_accelerated: Option<bool>,
    pub is_software_only: Option<bool>,
}

/// Port of C `MediaCodec_GetName`.
///
/// Discovers the first non-blacklisted, non-encoder Android `MediaCodec` decoder
/// matching `query.mime` (and `query.profile` when `query.profile > 0`),
/// honoring `query.hardware_only` and populating `quirks` with
/// `MC_API_VIDEO_QUIRKS_IGNORE_SIZE` or `MC_API_VIDEO_QUIRKS_ADAPTIVE`.
pub fn media_codec_get_name<E, FBlacklist, FProfile>(
    cache: &JniFieldCache,
    env: &mut E,
    query: &MediaCodecQuery<'_>,
    quirks: &mut u32,
    is_blacklisted: FBlacklist,
    convert_omx_to_profile_idc: FProfile,
    log: &mut MediaCodecLog,
) -> Option<MediaCodecMatch>
where
    E: MediaCodecJniEnv,
    FBlacklist: Fn(&str) -> bool,
    FProfile: Fn(VlcFourcc, i32) -> i32,
{
    if !init_jni_fields(cache, env, log) {
        return None;
    }

    let fields = cache.fields()?;
    let jmime = jni_new_string(env, query.mime)?;
    let num_codecs = env.get_codec_count(&fields);

    for i in 0..num_codecs {
        let info = match env.get_codec_info_at(&fields, i) {
            Some(info) => info,
            None => continue,
        };

        if is_blacklisted(&info.name) {
            continue;
        }

        if info.is_encoder {
            continue;
        }

        let codec_capabilities = env.get_capabilities_for_type(&fields, &info, &jmime);
        if check_exception(env) {
            log.warn("Exception occurred in MediaCodecInfo.getCapabilitiesForType");
            continue;
        }

        let mut profile_levels_len = 0usize;
        let mut b_adaptive = false;
        if let Some(ref caps) = codec_capabilities {
            profile_levels_len = caps.profile_levels.len();
            if fields.is_feature_supported.is_some() {
                if let Some(jfeature) = jni_new_string(env, FEATURE_ADAPTIVE_PLAYBACK) {
                    b_adaptive = env.is_feature_supported(&fields, caps, &jfeature);
                    let _ = check_exception(env);
                }
            }
        }
        log.dbg(format!("Number of profile levels: {profile_levels_len}"));

        let is_hardware_accelerated = if fields.is_hardware_accelerated.is_some() {
            info.is_hardware_accelerated
        } else {
            None
        };
        let is_software_only = if fields.is_software_only.is_some() {
            info.is_software_only
        } else {
            None
        };

        let mut found = false;
        for supported_type in &info.supported_types {
            if found {
                break;
            }
            if jstrcmp(supported_type, &jmime) == 0
                && (!query.hardware_only || is_hardware_accelerated == Some(true))
            {
                if query.profile > 0 {
                    if info.name.starts_with(LUME_DECODER_PREFIX) {
                        found = true;
                    }
                    if let Some(ref caps) = codec_capabilities {
                        for pl in &caps.profile_levels {
                            if found {
                                break;
                            }
                            let codec_profile =
                                convert_omx_to_profile_idc(query.codec, pl.profile);
                            if codec_profile == query.profile {
                                found = true;
                            }
                        }
                    }
                } else {
                    found = true;
                }
            }
        }

        if found {
            let forced = if query.hardware_only { " forced" } else { "" };
            let hw = if is_software_only == Some(true) {
                " software-only"
            } else if is_hardware_accelerated == Some(true) {
                " hardware"
            } else {
                ""
            };
            log.dbg(format!("using {}{forced}{hw}", info.name));

            let mut ignore_size = false;
            if info.name.starts_with(MTK_DECODER_PREFIX) {
                if let Some(manufacturer) = get_manufacturer(env) {
                    if manufacturer == AMAZON_MANUFACTURER {
                        ignore_size = true;
                    }
                }
            }

            if ignore_size {
                *quirks |= MC_API_VIDEO_QUIRKS_IGNORE_SIZE;
            } else if b_adaptive {
                *quirks |= MC_API_VIDEO_QUIRKS_ADAPTIVE;
            }

            return Some(MediaCodecMatch {
                name: info.name,
                quirks: *quirks,
                is_hardware_accelerated,
                is_software_only,
            });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h264_fourcc() -> VlcFourcc {
        VlcFourcc::from_bytes(*b"h264")
    }

    fn make_avc_codec(
        name: &str,
        profiles: &[i32],
        adaptive: bool,
        hw: Option<bool>,
        sw: Option<bool>,
    ) -> MediaCodecInfo {
        let mut caps_map = HashMap::new();
        caps_map.insert(
            "video/avc".to_owned(),
            Ok(CodecCapabilities {
                profile_levels: profiles
                    .iter()
                    .map(|&p| CodecProfileLevel {
                        profile: p,
                        level: 31,
                    })
                    .collect(),
                supported_features: if adaptive {
                    vec![FEATURE_ADAPTIVE_PLAYBACK.to_owned()]
                } else {
                    Vec::new()
                },
            }),
        );
        MediaCodecInfo {
            name: name.to_owned(),
            is_encoder: false,
            is_hardware_accelerated: hw,
            is_software_only: sw,
            supported_types: vec!["video/avc".to_owned()],
            capabilities_by_type: caps_map,
        }
    }

    #[test]
    fn jstrcmp_and_jni_init_optional_vs_critical_members() {
        assert_eq!(jstrcmp("video/avc", "video/avc"), 0);
        assert_ne!(jstrcmp("video/avc", "video/hevc"), 0);
        assert_eq!(jstrcmp("video/avc", "video/av"), -1);

        // Missing non-critical member (isHardwareAccelerated) still succeeds.
        let cache_ok = JniFieldCache::new();
        let mut env_ok = AndroidJniEnv::default();
        env_ok
            .missing_members
            .push("isHardwareAccelerated".to_owned());
        let mut log = MediaCodecLog::default();
        assert!(init_jni_fields(&cache_ok, &mut env_ok, &mut log));
        assert_eq!(cache_ok.state(), JniInitState::Initialized);
        assert!(cache_ok.fields().unwrap().is_hardware_accelerated.is_none());

        // Missing critical member (getName) fails and latches Failed state.
        let cache_fail = JniFieldCache::new();
        let mut env_fail = AndroidJniEnv::default();
        env_fail.missing_members.push("getName".to_owned());
        let mut log_fail = MediaCodecLog::default();
        assert!(!init_jni_fields(&cache_fail, &mut env_fail, &mut log_fail));
        assert_eq!(cache_fail.state(), JniInitState::Failed);
        // Subsequent call does not re-probe even if env is repaired.
        env_fail.missing_members.clear();
        assert!(!init_jni_fields(&cache_fail, &mut env_fail, &mut log_fail));
    }

    #[test]
    fn selects_hardware_decoder_matching_profile_and_skips_blacklisted_and_encoders() {
        let mut encoder = make_avc_codec("OMX.qcom.video.encoder.avc", &[8], true, Some(true), Some(false));
        encoder.is_encoder = true;

        let blacklisted = make_avc_codec("OMX.SEC.avcdec", &[8], true, Some(true), Some(false));
        let sw_codec = make_avc_codec("c2.android.avc.decoder", &[8], true, Some(false), Some(true));
        let hw_codec = make_avc_codec("c2.qti.avc.decoder", &[2, 8], true, Some(true), Some(false));

        let cache = JniFieldCache::new();
        let mut env = AndroidJniEnv::new(
            Some("Google".to_owned()),
            vec![encoder, blacklisted, sw_codec, hw_codec],
        );
        let mut log = MediaCodecLog::default();
        let mut quirks = MC_API_NO_QUIRKS;

        let matched = media_codec_get_name(
            &cache,
            &mut env,
            &MediaCodecQuery {
                codec: h264_fourcc(),
                mime: "video/avc",
                profile: 100,
                hardware_only: true,
            },
            &mut quirks,
            |name| name == "OMX.SEC.avcdec",
            |_codec, omx_profile| if omx_profile == 8 { 100 } else { 66 },
            &mut log,
        )
        .expect("should match c2.qti.avc.decoder");

        assert_eq!(matched.name, "c2.qti.avc.decoder");
        assert_eq!(matched.quirks & MC_API_VIDEO_QUIRKS_ADAPTIVE, MC_API_VIDEO_QUIRKS_ADAPTIVE);
        assert_eq!(matched.quirks & MC_API_VIDEO_QUIRKS_IGNORE_SIZE, 0);
        assert!(log.debugs.iter().any(|d| d == "using c2.qti.avc.decoder forced hardware"));
    }

    #[test]
    fn amazon_mtk_sets_ignore_size_and_suppresses_adaptive_quirk() {
        let mtk = make_avc_codec(
            "OMX.MTK.VIDEO.DECODER.AVC",
            &[8],
            true,
            Some(true),
            Some(false),
        );
        let cache = JniFieldCache::new();
        let mut env = AndroidJniEnv::new(Some("Amazon".to_owned()), vec![mtk]);
        let mut log = MediaCodecLog::default();
        let mut quirks = MC_API_NO_QUIRKS;

        let matched = media_codec_get_name(
            &cache,
            &mut env,
            &MediaCodecQuery {
                codec: h264_fourcc(),
                mime: "video/avc",
                profile: 0,
                hardware_only: false,
            },
            &mut quirks,
            |_| false,
            |_, p| p,
            &mut log,
        )
        .expect("should match MTK decoder");

        assert_eq!(matched.name, "OMX.MTK.VIDEO.DECODER.AVC");
        assert_ne!(matched.quirks & MC_API_VIDEO_QUIRKS_IGNORE_SIZE, 0);
        assert_eq!(matched.quirks & MC_API_VIDEO_QUIRKS_ADAPTIVE, 0);
    }

    #[test]
    fn lume_decoder_bypasses_empty_profile_levels_and_exceptions_are_skipped() {
        let mut bad_caps = make_avc_codec("OMX.broken.avc", &[8], false, Some(true), Some(false));
        bad_caps
            .capabilities_by_type
            .insert("video/avc".to_owned(), Err("IllegalArgumentException".to_owned()));

        let lume = make_avc_codec("OMX.LUMEVideoDecoder.avc", &[], false, Some(true), Some(false));

        let cache = JniFieldCache::new();
        let mut env = AndroidJniEnv::new(None, vec![bad_caps, lume]);
        let mut log = MediaCodecLog::default();
        let mut quirks = MC_API_NO_QUIRKS;

        let matched = media_codec_get_name(
            &cache,
            &mut env,
            &MediaCodecQuery {
                codec: h264_fourcc(),
                mime: "video/avc",
                profile: 100,
                hardware_only: false,
            },
            &mut quirks,
            |_| false,
            |_, _| 0,
            &mut log,
        )
        .expect("LUME decoder should match even with empty profileLevels");

        assert_eq!(matched.name, "OMX.LUMEVideoDecoder.avc");
        assert!(log
            .warnings
            .iter()
            .any(|w| w.contains("getCapabilitiesForType")));
    }
}
