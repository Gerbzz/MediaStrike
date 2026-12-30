//! Pure-Rust port of `videolan/vlc` `modules/video_output/android/env.h`.
//!
//! Upstream header: `modules/video_output/android/env.h`
//! Copyright (C) 2014-2015 VLC authors and VideoLAN
//! Authors: Felix Abecassis <felix.abecassis@gmail.com>
//!          Thomas Guillem <thomas@gllm.fr>
//!
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Standard JNI 1.6 interface version (`JNI_VERSION_1_6`).
pub const JNI_VERSION_1_6: i32 = 0x0001_0006;

/// Pure-Rust representation of a JNI `JavaVM *` handle.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JavaVmHandle {
    /// Logical identifier of the JVM instance.
    pub id: u64,
    /// JNI interface version (defaults to [`JNI_VERSION_1_6`]).
    pub version: i32,
    /// Optional human-readable label for diagnostics.
    pub label: String,
}

impl Default for JavaVmHandle {
    fn default() -> Self {
        Self {
            id: 1,
            version: JNI_VERSION_1_6,
            label: String::from("android-jvm"),
        }
    }
}

impl JavaVmHandle {
    /// Creates a new `JavaVmHandle` with the given identifier and JNI 1.6 version.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            version: JNI_VERSION_1_6,
            label: label.into(),
        }
    }

    /// Overrides the JNI version associated with this VM handle.
    pub fn with_version(mut self, version: i32) -> Self {
        self.version = version;
        self
    }
}

/// Pure-Rust representation of a thread-attached JNI `JNIEnv *` handle.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct JniEnvHandle {
    /// Identifier of the owning [`JavaVmHandle`].
    pub vm_id: u64,
    /// Thread name passed to `android_getEnvCommon` / `android_getEnv`.
    pub thread_name: String,
    /// Active JNI version for this environment.
    pub version: i32,
    /// Whether the thread is attached to the JVM.
    pub attached: bool,
}

/// Minimal safe representation of `vlc_object_t *` for Android JNI lookup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcObjectContext {
    /// Object name for diagnostics.
    pub object_name: String,
    /// Optional `JavaVM` bound to this object hierarchy.
    pub jvm: Option<JavaVmHandle>,
    /// Typed VLC object variables (`vlc_value_t`).
    pub vars: HashMap<String, VlcValue>,
}

impl VlcObjectContext {
    /// Creates a new object context without an attached JVM.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            jvm: None,
            vars: HashMap::new(),
        }
    }

    /// Creates a new object context carrying a `JavaVmHandle`.
    pub fn with_jvm(object_name: impl Into<String>, jvm: JavaVmHandle) -> Self {
        Self {
            object_name: object_name.into(),
            jvm: Some(jvm),
            vars: HashMap::new(),
        }
    }

    /// Sets a VLC object variable.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a VLC object variable.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }
}

/// Trait abstracting the `android_getEnvCommon` / `android_getEnv` contract.
pub trait AndroidEnvProvider {
    /// Resolves or attaches a [`JniEnvHandle`] for the calling thread.
    ///
    /// Mirrors `JNIEnv *android_getEnvCommon(vlc_object_t *p_obj, JavaVM *jvm, const char *psz_name)`.
    fn get_env_common(
        &self,
        obj: Option<&VlcObjectContext>,
        jvm: Option<&JavaVmHandle>,
        name: &str,
    ) -> VlcResult<JniEnvHandle>;

    /// Convenience wrapper matching the `static inline` `android_getEnv` in `env.h`.
    ///
    /// Mirrors `android_getEnv(p_obj, psz_name)` which forwards `NULL` for `jvm`.
    fn get_env(&self, obj: Option<&VlcObjectContext>, name: &str) -> VlcResult<JniEnvHandle> {
        self.get_env_common(obj, None, name)
    }
}

/// Default pure-Rust implementation of [`AndroidEnvProvider`].
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultAndroidEnvProvider;

impl AndroidEnvProvider for DefaultAndroidEnvProvider {
    fn get_env_common(
        &self,
        obj: Option<&VlcObjectContext>,
        jvm: Option<&JavaVmHandle>,
        name: &str,
    ) -> VlcResult<JniEnvHandle> {
        android_get_env_common(obj, jvm, name)
    }
}

/// Resolves a thread's [`JniEnvHandle`] from an explicit `JavaVmHandle` or a [`VlcObjectContext`].
///
/// Mirrors `JNIEnv *android_getEnvCommon(vlc_object_t *p_obj, JavaVM *jvm, const char *psz_name)`
/// from `modules/video_output/android/env.h`.
pub fn android_get_env_common(
    obj: Option<&VlcObjectContext>,
    jvm: Option<&JavaVmHandle>,
    name: &str,
) -> VlcResult<JniEnvHandle> {
    if name.trim().is_empty() {
        return Err(VlcError::InvalidArg(String::from(
            "JNI thread name must not be empty",
        )));
    }

    let resolved_vm = match jvm {
        Some(vm) => vm,
        None => match obj {
            Some(ctx) => ctx.jvm.as_ref().ok_or_else(|| {
                VlcError::NotFound(format!(
                    "no JavaVM bound to VLC object '{}'",
                    ctx.object_name
                ))
            })?,
            None => return Err(VlcError::NoObj),
        },
    };

    Ok(JniEnvHandle {
        vm_id: resolved_vm.id,
        thread_name: name.to_string(),
        version: resolved_vm.version,
        attached: true,
    })
}

/// Resolves a thread's [`JniEnvHandle`] from a [`VlcObjectContext`] with `jvm = None`.
///
/// Direct Rust equivalent of `static inline JNIEnv *android_getEnv(vlc_object_t *p_obj, const char *psz_name)`
/// in `modules/video_output/android/env.h`.
#[inline]
pub fn android_get_env(obj: Option<&VlcObjectContext>, name: &str) -> VlcResult<JniEnvHandle> {
    android_get_env_common(obj, None, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_env_common_uses_explicit_jvm_even_without_object() {
        let vm = JavaVmHandle::new(42, "test-vm");
        let env = android_get_env_common(None, Some(&vm), "vout-android")
            .expect("explicit JavaVM should resolve JNIEnv");
        assert_eq!(env.vm_id, 42);
        assert_eq!(env.thread_name, "vout-android");
        assert_eq!(env.version, JNI_VERSION_1_6);
        assert!(env.attached);
    }

    #[test]
    fn get_env_forwards_none_jvm_to_object_context() {
        let vm = JavaVmHandle::new(7, "obj-vm").with_version(0x0001_0008);
        let obj = VlcObjectContext::with_jvm("android_display", vm);

        let env = android_get_env(Some(&obj), "surface-thread")
            .expect("object-bound JavaVM should resolve JNIEnv");
        assert_eq!(env.vm_id, 7);
        assert_eq!(env.version, 0x0001_0008);
        assert_eq!(env.thread_name, "surface-thread");
        assert!(env.attached);
    }

    #[test]
    fn get_env_errors_when_object_or_jvm_missing_or_name_empty() {
        assert_eq!(
            android_get_env(None, "worker"),
            Err(VlcError::NoObj)
        );

        let obj_no_vm = VlcObjectContext::new("android_window");
        assert!(matches!(
            android_get_env(Some(&obj_no_vm), "worker"),
            Err(VlcError::NotFound(_))
        ));

        let vm = JavaVmHandle::default();
        assert!(matches!(
            android_get_env_common(None, Some(&vm), "   "),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn provider_trait_default_get_env_matches_free_function() {
        let provider = DefaultAndroidEnvProvider;
        let mut obj = VlcObjectContext::with_jvm("mediacodec", JavaVmHandle::new(99, "mc-vm"));
        obj.set_var("android-sdk", VlcValue::Int(34));

        assert_eq!(obj.get_var("android-sdk"), Some(&VlcValue::Int(34)));
        assert_eq!(
            provider.get_env(Some(&obj), "decoder-thread"),
            android_get_env(Some(&obj), "decoder-thread")
        );
    }
}
