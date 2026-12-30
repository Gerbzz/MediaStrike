//! Pure-Rust port of `videolan/vlc` `modules/video_output/android/env.c`
//! (and its companion inline helper in `modules/video_output/android/env.h`).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/android/env.c` (~104 LOC)
//! - Copyright (C) 2014-2015 VLC authors and VideoLAN
//! - Authors: Felix Abecassis, Thomas Guillem
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides thread-safe `JavaVM` / `JNIEnv` thread attachment and automatic
//! thread-local detachment (`jni_detach_thread`) upon thread exit without
//! using `unsafe` code.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Once};
use std::thread::ThreadId;

use crate::prelude::*;

/// JNI 1.2 version constant (`JNI_VERSION_1_2`).
pub const JNI_VERSION_1_2: i32 = 0x0001_0002;

/// JNI return code indicating success (`JNI_OK`).
pub const JNI_OK: i32 = 0;

/// JNI return code indicating generic failure (`JNI_ERR`).
pub const JNI_ERR: i32 = -1;

/// JNI return code indicating the current thread is not attached (`JNI_EDETACHED`).
pub const JNI_EDETACHED: i32 = -2;

/// JNI return code indicating an unsupported JNI version (`JNI_EVERSION`).
pub const JNI_EVERSION: i32 = -3;

/// VLC object variable name used to look up the inherited `JavaVM` reference.
pub const ANDROID_JVM_VAR: &str = "android-jvm";

/// Arguments passed when attaching a native thread to a `JavaVM` (`JavaVMAttachArgs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaVmAttachArgs {
    /// Requested JNI interface version (e.g., [`JNI_VERSION_1_2`]).
    pub version: i32,
    /// Optional thread name (`psz_name`).
    pub name: Option<String>,
    /// Optional Java `ThreadGroup` identifier (`group`).
    pub group: Option<String>,
}

impl Default for JavaVmAttachArgs {
    fn default() -> Self {
        Self {
            version: JNI_VERSION_1_2,
            name: None,
            group: None,
        }
    }
}

/// Safe abstraction over an Android `JavaVM` handle.
pub trait JavaVm: Send + Sync + std::fmt::Debug {
    /// Queries whether the calling thread is already attached (`(*jvm)->GetEnv`).
    fn get_env(&self, version: i32) -> Result<JniEnv, i32>;

    /// Attaches the calling thread to the VM (`(*jvm)->AttachCurrentThread`).
    fn attach_current_thread(&self, args: &JavaVmAttachArgs) -> Result<JniEnv, i32>;

    /// Detaches the calling thread from the VM (`(*jvm)->DetachCurrentThread`).
    fn detach_current_thread(&self) -> i32;
}

/// Safe handle representing a thread's `JNIEnv*` bound to a [`JavaVm`].
#[derive(Clone, Debug)]
pub struct JniEnv {
    jvm: Arc<dyn JavaVm>,
    version: i32,
    thread_id: ThreadId,
    thread_name: Option<String>,
}

impl JniEnv {
    /// Creates a new `JniEnv` bound to `jvm` for the current thread.
    pub fn new(jvm: Arc<dyn JavaVm>, version: i32, thread_name: Option<String>) -> Self {
        Self {
            jvm,
            version,
            thread_id: std::thread::current().id(),
            thread_name,
        }
    }

    /// Mirrors `(*env)->GetJavaVM(env, &jvm)`.
    pub fn get_java_vm(&self) -> Arc<dyn JavaVm> {
        Arc::clone(&self.jvm)
    }

    /// Returns the JNI version negotiated for this environment.
    pub fn version(&self) -> i32 {
        self.version
    }

    /// Returns the OS/Rust thread ID associated with this `JNIEnv`.
    pub fn thread_id(&self) -> ThreadId {
        self.thread_id
    }

    /// Returns the optional thread name provided during attachment.
    pub fn thread_name(&self) -> Option<&str> {
        self.thread_name.as_deref()
    }
}

/// Abstraction over `vlc_object_t` supporting `var_InheritAddress(p_obj, "android-jvm")`.
pub trait AndroidVlcObject: std::fmt::Debug {
    /// Inherits the `"android-jvm"` pointer/handle from the VLC object hierarchy.
    fn var_inherit_android_jvm(&self) -> Option<Arc<dyn JavaVm>>;
}

/// Concrete VLC object variable container for Android module lookup.
#[derive(Debug, Default, Clone)]
pub struct AndroidObjectVars {
    /// Inherited VLC typed variables (`vlc_value_t`).
    pub vars: HashMap<String, VlcValue>,
    android_jvm: Option<Arc<dyn JavaVm>>,
}

impl AndroidObjectVars {
    /// Creates an empty object variable container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches an `android-jvm` handle and records its variable presence.
    pub fn with_android_jvm(mut self, jvm: Arc<dyn JavaVm>) -> Self {
        self.vars
            .insert(ANDROID_JVM_VAR.to_owned(), VlcValue::Bool(true));
        self.android_jvm = Some(jvm);
        self
    }

    /// Sets an inherited VLC variable on this object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }
}

impl AndroidVlcObject for AndroidObjectVars {
    fn var_inherit_android_jvm(&self) -> Option<Arc<dyn JavaVm>> {
        self.android_jvm.clone()
    }
}

/// Thread-specific data wrapper whose `Drop` implementation runs `jni_detach_thread`.
struct JniTlsSlot {
    env: JniEnv,
}

impl Drop for JniTlsSlot {
    fn drop(&mut self) {
        jni_detach_thread(&self.env);
    }
}

static JNI_ENV_KEY_ONCE: Once = Once::new();

thread_local! {
    static JNI_ENV_KEY: RefCell<Option<JniTlsSlot>> = const { RefCell::new(None) };
}

/// Called when a thread attached to the Java VM exits or clears its TSD slot.
fn jni_detach_thread(env: &JniEnv) {
    let jvm = env.get_java_vm();
    let _ = jvm.detach_current_thread();
}

/// Initializes the one-time TSD key state (mirrors `pthread_once(&jni_env_key_once, jni_env_key_create)`).
fn jni_env_key_create() {
    JNI_ENV_KEY_ONCE.call_once(|| {
        // Rust `thread_local!` with `Drop` provides the destructor callback
        // equivalent to `pthread_key_create(&jni_env_key, jni_detach_thread)`.
    });
}

/// Retrieves (and if necessary attaches) the [`JniEnv`] for the current thread.
///
/// Mirrors `android_getEnvCommon(vlc_object_t *p_obj, JavaVM *jvm, const char *psz_name)`:
/// - Exactly one of `p_obj` or `jvm` must be `Some`.
/// - If a cached `JniEnv` already exists in thread-local storage, returns it directly.
/// - Otherwise resolves `jvm` (from `p_obj` via `"android-jvm"` if needed), probes
///   `GetEnv(JNI_VERSION_1_2)`, and if already attached (e.g. a Java thread) returns
///   it without registering a TLS detach destructor.
/// - If detached, attaches the current thread via `AttachCurrentThread` and stores
///   the `JniEnv` in thread-local storage so it detaches automatically on thread exit.
pub fn android_get_env_common(
    p_obj: Option<&dyn AndroidVlcObject>,
    jvm: Option<Arc<dyn JavaVm>>,
    name: Option<&str>,
) -> VlcResult<JniEnv> {
    let valid_exclusive = (p_obj.is_some() && jvm.is_none()) || (p_obj.is_none() && jvm.is_some());
    if !valid_exclusive {
        return Err(VlcError::InvalidArg(
            "exactly one of p_obj or jvm must be provided".to_owned(),
        ));
    }

    jni_env_key_create();

    if let Ok(Some(cached)) =
        JNI_ENV_KEY.try_with(|slot| slot.borrow().as_ref().map(|entry| entry.env.clone()))
    {
        return Ok(cached);
    }

    let resolved_jvm = match jvm {
        Some(vm) => vm,
        None => p_obj
            .and_then(|obj| obj.var_inherit_android_jvm())
            .ok_or(VlcError::NoObj)?,
    };

    if let Ok(env) = resolved_jvm.get_env(JNI_VERSION_1_2) {
        return Ok(env);
    }

    let args = JavaVmAttachArgs {
        version: JNI_VERSION_1_2,
        name: name.map(str::to_owned),
        group: None,
    };

    let env = resolved_jvm.attach_current_thread(&args).map_err(|code| {
        VlcError::Generic(format!(
            "JavaVM::AttachCurrentThread failed with JNI error {code}"
        ))
    })?;

    let stored = JNI_ENV_KEY
        .try_with(|slot| {
            let mut guard = slot.borrow_mut();
            *guard = Some(JniTlsSlot { env: env.clone() });
        })
        .is_ok();

    if !stored {
        resolved_jvm.detach_current_thread();
        return Err(VlcError::Generic(
            "failed to store JNIEnv in thread-local storage".to_owned(),
        ));
    }

    Ok(env)
}

/// Convenience wrapper matching `android_getEnv(p_obj, psz_name)` from `env.h`.
pub fn android_get_env(p_obj: &dyn AndroidVlcObject, name: Option<&str>) -> VlcResult<JniEnv> {
    android_get_env_common(Some(p_obj), None, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Debug)]
    struct TestJavaVmState {
        attached_threads: HashMap<ThreadId, Option<String>>,
        attach_calls: usize,
        detach_calls: usize,
        fail_attach: bool,
    }

    #[derive(Debug, Clone)]
    struct ArcSharedVm {
        state: Arc<Mutex<TestJavaVmState>>,
    }

    impl ArcSharedVm {
        fn new(fail_attach: bool) -> Arc<Self> {
            Arc::new(Self {
                state: Arc::new(Mutex::new(TestJavaVmState {
                    attached_threads: HashMap::new(),
                    attach_calls: 0,
                    detach_calls: 0,
                    fail_attach,
                })),
            })
        }

        fn counts(&self) -> (usize, usize, usize) {
            let guard = self.state.lock().expect("lock poisoned");
            (
                guard.attach_calls,
                guard.detach_calls,
                guard.attached_threads.len(),
            )
        }
    }

    impl JavaVm for ArcSharedVm {
        fn get_env(&self, version: i32) -> Result<JniEnv, i32> {
            if version != JNI_VERSION_1_2 {
                return Err(JNI_EVERSION);
            }
            let tid = std::thread::current().id();
            let guard = self.state.lock().expect("lock poisoned");
            match guard.attached_threads.get(&tid) {
                Some(name) => Ok(JniEnv::new(
                    Arc::new(self.clone()),
                    version,
                    name.clone(),
                )),
                None => Err(JNI_EDETACHED),
            }
        }

        fn attach_current_thread(&self, args: &JavaVmAttachArgs) -> Result<JniEnv, i32> {
            let mut guard = self.state.lock().expect("lock poisoned");
            guard.attach_calls += 1;
            if guard.fail_attach {
                return Err(JNI_ERR);
            }
            let tid = std::thread::current().id();
            guard.attached_threads.insert(tid, args.name.clone());
            Ok(JniEnv::new(
                Arc::new(self.clone()),
                args.version,
                args.name.clone(),
            ))
        }

        fn detach_current_thread(&self) -> i32 {
            let mut guard = self.state.lock().expect("lock poisoned");
            guard.detach_calls += 1;
            let tid = std::thread::current().id();
            guard.attached_threads.remove(&tid);
            JNI_OK
        }
    }

    #[test]
    fn rejects_invalid_obj_and_jvm_combinations() {
        let vm = ArcSharedVm::new(false);
        let obj = AndroidObjectVars::new().with_android_jvm(vm.clone());

        assert!(matches!(
            android_get_env_common(None, None, Some("worker")),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            android_get_env_common(Some(&obj), Some(vm), Some("worker")),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn attaches_caches_in_tls_and_detaches_on_thread_exit() {
        let vm = ArcSharedVm::new(false);
        let vm_handle = vm.clone();

        let join = std::thread::spawn(move || {
            let obj = AndroidObjectVars::new().with_android_jvm(vm_handle);
            let env1 = android_get_env(&obj, Some("vlc-vout")).expect("first attach");
            let env2 = android_get_env(&obj, Some("vlc-vout")).expect("cached tls hit");
            assert_eq!(env1.version(), JNI_VERSION_1_2);
            assert_eq!(env1.thread_name(), Some("vlc-vout"));
            assert_eq!(env1.thread_id(), env2.thread_id());
        });
        join.join().expect("thread finished");

        let (attach_calls, detach_calls, active) = vm.counts();
        assert_eq!(attach_calls, 1);
        assert_eq!(detach_calls, 1);
        assert_eq!(active, 0);
    }

    #[test]
    fn preattached_java_thread_skips_attach_and_tls_detach() {
        let vm = ArcSharedVm::new(false);
        let vm_handle = vm.clone();

        let join = std::thread::spawn(move || {
            let tid = std::thread::current().id();
            {
                let mut guard = vm_handle.state.lock().expect("lock poisoned");
                guard
                    .attached_threads
                    .insert(tid, Some("java-main".to_owned()));
            }
            let env = android_get_env_common(None, Some(vm_handle), Some("ignored"))
                .expect("existing java thread env");
            assert_eq!(env.thread_name(), Some("java-main"));
        });
        join.join().expect("thread finished");

        let (attach_calls, detach_calls, active) = vm.counts();
        assert_eq!(attach_calls, 0);
        assert_eq!(detach_calls, 0);
        assert_eq!(active, 1);
    }

    #[test]
    fn missing_or_failing_jvm_returns_error() {
        let empty_obj = AndroidObjectVars::new();
        assert!(matches!(
            android_get_env(&empty_obj, Some("no-vm")),
            Err(VlcError::NoObj)
        ));

        let failing_vm = ArcSharedVm::new(true);
        let join = std::thread::spawn(move || {
            let res = android_get_env_common(None, Some(failing_vm), Some("fail-attach"));
            assert!(matches!(res, Err(VlcError::Generic(_))));
        });
        join.join().expect("thread finished");
    }
}
