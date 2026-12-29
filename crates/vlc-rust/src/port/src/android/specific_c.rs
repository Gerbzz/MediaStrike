//! Pure-Rust port of `videolan/vlc` `src/android/specific.c`
//! (Android OS-specific initialization, JNI environment management, user/system
//! directory resolution, and system HTTP proxy lookup).
//!
//! Upstream provenance: `videolan/vlc` (`src/android/specific.c`),
//! Copyright (C) 2016 VLC authors and VideoLAN, licensed under the
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::fs::DirBuilder;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// JNI 1.2 version constant returned by `JNI_OnLoad`.
pub const JNI_VERSION_1_2: i32 = 0x0001_0002;
/// JNI success status code (`JNI_OK`).
pub const JNI_OK: i32 = 0;
/// JNI error status code (`JNI_ERR`).
pub const JNI_ERR: i32 = -1;

/// Number of generic user directory entries (`VLC_SNAPSHOTS_DIR - VLC_DESKTOP_DIR + 1`).
pub const GENERIC_DIR_COUNT: usize = 9;

/// `android.os.Environment` static string field names indexed from `VlcUserDir::Desktop`.
pub const ENV_DIR_FIELD_NAMES: [Option<&str>; GENERIC_DIR_COUNT] = [
    None,                        // VLC_DESKTOP_DIR
    Some("DIRECTORY_DOWNLOADS"), // VLC_DOWNLOAD_DIR
    None,                        // VLC_TEMPLATES_DIR
    None,                        // VLC_PUBLICSHARE_DIR
    Some("DIRECTORY_DOCUMENTS"), // VLC_DOCUMENTS_DIR
    Some("DIRECTORY_MUSIC"),     // VLC_MUSIC_DIR
    Some("DIRECTORY_PICTURES"),  // VLC_PICTURES_DIR
    Some("DIRECTORY_MOVIES"),    // VLC_VIDEOS_DIR
    Some("DIRECTORY_SCREENSHOTS"), // VLC_SNAPSHOTS_DIR
];

/// Default Android user-data directory fallback when `HOME` is unavailable.
pub const DEFAULT_USERDATA_DIR: &str = "/sdcard/Android/data/org.videolan.vlc";
/// Default Android cache directory fallback when `HOME` is unavailable.
pub const DEFAULT_CACHE_DIR: &str = "/sdcard/Android/data/org.videolan.vlc/cache";
/// Default Android system data directory (`VLC_SYSDATA_DIR`).
pub const ANDROID_SYSDATA_DIR: &str = "/system/usr/share";

/// LibVLC variable name storing the active JavaVM handle.
pub const ANDROID_JVM_VAR: &str = "android-jvm";

/// Java system property key for the HTTP proxy host.
pub const PROXY_HOST_PROPERTY: &str = "http.proxyHost";
/// Java system property key for the HTTP proxy port.
pub const PROXY_PORT_PROPERTY: &str = "http.proxyPort";

/// User directory categories (`vlc_userdir_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcUserDir {
    Home,
    Config,
    UserData,
    Cache,
    Desktop,
    Download,
    Templates,
    PublicShare,
    Documents,
    Music,
    Pictures,
    Videos,
    Snapshots,
}

impl VlcUserDir {
    /// Returns the index into `ENV_DIR_FIELD_NAMES` / `generic_names` for
    /// generic public directories (`Desktop..=Snapshots`).
    pub const fn generic_index(self) -> Option<usize> {
        match self {
            Self::Desktop => Some(0),
            Self::Download => Some(1),
            Self::Templates => Some(2),
            Self::PublicShare => Some(3),
            Self::Documents => Some(4),
            Self::Music => Some(5),
            Self::Pictures => Some(6),
            Self::Videos => Some(7),
            Self::Snapshots => Some(8),
            Self::Home | Self::Config | Self::UserData | Self::Cache => None,
        }
    }
}

/// System directory categories (`vlc_sysdir_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcSysDir {
    SysData,
    Lib,
    SysConf,
    SysCache,
    Locale,
}

/// Variable type tag mirroring `VLC_VAR_*` constants used by `var_Create`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Void,
    Bool,
    Integer,
    Float,
    String,
    Address,
}

/// Opaque safe handle representing a JNI class (`jclass`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct JniClassRef(pub u64);

/// Opaque safe handle representing a JNI object (`jobject` / `jstring`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct JniObjectRef(pub u64);

/// Opaque safe handle representing a JNI field identifier (`jfieldID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct JniFieldId(pub u64);

/// Opaque safe handle representing a JNI method identifier (`jmethodID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct JniMethodId(pub u64);

/// Safe pure-Rust representation of JNI arguments/results.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum JniValue {
    Null,
    String(String),
    Object(JniObjectRef),
}

/// Safe pure-Rust abstraction of `JNIEnv` operations used by `src/android/specific.c`.
pub trait JniEnv: Send {
    fn find_class(&mut self, name: &str) -> Option<JniClassRef>;
    fn new_global_ref(&mut self, clazz: JniClassRef) -> Option<JniClassRef>;
    fn delete_global_ref(&mut self, clazz: JniClassRef);
    fn delete_local_ref_class(&mut self, clazz: JniClassRef);
    fn delete_local_ref_obj(&mut self, obj: JniObjectRef);

    fn get_static_field_id(
        &mut self,
        clazz: JniClassRef,
        name: &str,
        sig: &str,
    ) -> Option<JniFieldId>;
    fn get_static_object_field(
        &mut self,
        clazz: JniClassRef,
        field_id: JniFieldId,
    ) -> Option<JniObjectRef>;

    fn get_static_method_id(
        &mut self,
        clazz: JniClassRef,
        name: &str,
        sig: &str,
    ) -> Option<JniMethodId>;
    fn get_method_id(
        &mut self,
        clazz: JniClassRef,
        name: &str,
        sig: &str,
    ) -> Option<JniMethodId>;

    fn new_string_utf(&mut self, value: &str) -> Option<JniObjectRef>;
    fn get_string_utf(&mut self, jstr: JniObjectRef) -> Option<String>;

    fn call_static_object_method(
        &mut self,
        clazz: JniClassRef,
        method_id: JniMethodId,
        args: &[JniObjectRef],
    ) -> Option<JniObjectRef>;

    fn call_object_method(
        &mut self,
        obj: JniObjectRef,
        method_id: JniMethodId,
        args: &[JniObjectRef],
    ) -> Option<JniObjectRef>;

    fn exception_check(&self) -> bool;
    fn exception_clear(&mut self);
}

/// Safe pure-Rust abstraction of `JavaVM` (`GetEnv`, `AttachCurrentThread`, `DetachCurrentThread`).
pub trait JavaVm: Send + Sync {
    /// Mirrors `(*vm)->GetEnv(vm, &env, version)`. Returns `Err(JNI_ERR)` if
    /// the current thread is not attached to the JVM.
    fn get_env(&self, version: i32) -> Result<Box<dyn JniEnv>, i32>;

    /// Mirrors `(*vm)->AttachCurrentThread(vm, &env, &args)` with `thread_name`.
    fn attach_current_thread(&self, version: i32, thread_name: &str) -> Result<Box<dyn JniEnv>, i32>;

    /// Mirrors `(*vm)->DetachCurrentThread(vm)`.
    fn detach_current_thread(&self);
}

/// Minimal pure-Rust `libvlc_int_t` variable container for `system_Configure`.
#[derive(Default)]
pub struct LibVlcObject {
    vars: HashMap<String, (VlcVarType, VlcValue)>,
    jvm: Option<Arc<dyn JavaVm>>,
}

impl LibVlcObject {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `var_Create(p_libvlc, name, type)`.
    pub fn var_create(&mut self, name: impl Into<String>, var_type: VlcVarType) {
        let key = name.into();
        let initial = match var_type {
            VlcVarType::Bool => VlcValue::Bool(false),
            VlcVarType::Integer => VlcValue::Int(0),
            VlcVarType::Float => VlcValue::Float(0.0),
            VlcVarType::String => VlcValue::String(String::new()),
            VlcVarType::Void | VlcVarType::Address => VlcValue::Void,
        };
        self.vars.entry(key).or_insert((var_type, initial));
    }

    /// Mirrors `var_SetAddress(p_libvlc, "android-jvm", s_jvm)`.
    pub fn var_set_address(&mut self, name: &str, jvm: Arc<dyn JavaVm>) -> VlcResult<()> {
        let entry = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        if entry.0 != VlcVarType::Address {
            return Err(VlcError::BadVar);
        }
        entry.1 = VlcValue::Bool(true);
        if name == ANDROID_JVM_VAR {
            self.jvm = Some(jvm);
        }
        Ok(())
    }

    /// Returns the stored variable value if present.
    pub fn var_get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name).map(|(_, val)| val)
    }

    /// Returns the bound `JavaVm` registered via `system_configure`.
    pub fn android_jvm(&self) -> Option<&Arc<dyn JavaVm>> {
        self.jvm.as_ref()
    }
}

/// Cached JNI class references and method IDs matching `fields` in `specific.c`.
#[derive(Debug, Default, Clone)]
pub struct CachedJniFields {
    pub environment_clazz: Option<JniClassRef>,
    pub get_external_storage_public_directory: Option<JniMethodId>,
    pub file_get_absolute_path: Option<JniMethodId>,
    pub system_clazz: Option<JniClassRef>,
    pub system_get_property: Option<JniMethodId>,
}

/// RAII guard mirroring `get_env(&b_detach)` / `release_env(b_detach)`.
struct EnvGuard<'a> {
    vm: &'a dyn JavaVm,
    env: Box<dyn JniEnv>,
    detach: bool,
}

impl<'a> EnvGuard<'a> {
    fn acquire(vm: &'a dyn JavaVm, thread_name: &str) -> Option<Self> {
        match vm.get_env(JNI_VERSION_1_2) {
            Ok(env) => Some(Self {
                vm,
                env,
                detach: false,
            }),
            Err(_) => {
                let env = vm.attach_current_thread(JNI_VERSION_1_2, thread_name).ok()?;
                Some(Self {
                    vm,
                    env,
                    detach: true,
                })
            }
        }
    }
}

impl Drop for EnvGuard<'_> {
    fn drop(&mut self) {
        if self.detach {
            self.vm.detach_current_thread();
        }
    }
}

/// State machine encapsulating Android JNI and filesystem configuration
/// from `src/android/specific.c`.
pub struct AndroidSystem {
    jvm: Option<Arc<dyn JavaVm>>,
    generic_names: [Option<String>; GENERIC_DIR_COUNT],
    fields: CachedJniFields,
    home_override: Option<Option<String>>,
    lib_dir_override: Option<Option<String>>,
    initialized: bool,
}

impl Default for AndroidSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidSystem {
    /// Creates an uninitialized `AndroidSystem` instance.
    pub const fn new() -> Self {
        Self {
            jvm: None,
            generic_names: [const { None }; GENERIC_DIR_COUNT],
            fields: CachedJniFields {
                environment_clazz: None,
                get_external_storage_public_directory: None,
                file_get_absolute_path: None,
                system_clazz: None,
                system_get_property: None,
            },
            home_override: None,
            lib_dir_override: None,
            initialized: false,
        }
    }

    /// Overrides the `HOME` lookup for isolated testing without mutating process env.
    pub fn set_home_override(&mut self, home: Option<String>) {
        self.home_override = Some(home);
    }

    /// Overrides `config_GetLibDir()` for isolated testing.
    pub fn set_lib_dir_override(&mut self, lib_dir: Option<String>) {
        self.lib_dir_override = Some(lib_dir);
    }

    /// Returns a snapshot of the cached JNI field IDs.
    pub fn cached_fields(&self) -> &CachedJniFields {
        &self.fields
    }

    /// Returns the resolved `android.os.Environment` directory constant names.
    pub fn generic_names(&self) -> &[Option<String>; GENERIC_DIR_COUNT] {
        &self.generic_names
    }

    /// Returns whether `system_Init` has been invoked.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Mirrors `get_java_string(JNIEnv *env, jclass clazz, const char *psz_name)`.
    pub fn get_java_string(
        env: &mut dyn JniEnv,
        clazz: JniClassRef,
        name: &str,
    ) -> Option<String> {
        let field_id = env.get_static_field_id(clazz, name, "Ljava/lang/String;");
        if env.exception_check() {
            env.exception_clear();
            return None;
        }
        let field_id = field_id?;
        let jstr = env.get_static_object_field(clazz, field_id)?;
        let result = env.get_string_utf(jstr);
        env.delete_local_ref_obj(jstr);
        result
    }

    /// Mirrors `JNI_OnUnload(JavaVM *vm, void *reserved)`.
    pub fn on_unload(&mut self, vm: &dyn JavaVm) {
        for slot in &mut self.generic_names {
            *slot = None;
        }

        if let Ok(mut env) = vm.get_env(JNI_VERSION_1_2) {
            if let Some(clazz) = self.fields.environment_clazz.take() {
                env.delete_global_ref(clazz);
            }
            if let Some(clazz) = self.fields.system_clazz.take() {
                env.delete_global_ref(clazz);
            }
        } else {
            self.fields.environment_clazz = None;
            self.fields.system_clazz = None;
        }

        self.fields.get_external_storage_public_directory = None;
        self.fields.file_get_absolute_path = None;
        self.fields.system_get_property = None;
        self.jvm = None;
    }

    /// Mirrors `JNI_OnLoad(JavaVM *vm, void *reserved)`.
    pub fn on_load(&mut self, vm: Arc<dyn JavaVm>) -> i32 {
        self.jvm = Some(Arc::clone(&vm));

        let mut env = match vm.get_env(JNI_VERSION_1_2) {
            Ok(env) => env,
            Err(_) => return JNI_ERR,
        };

        let mut local_clazz = env.find_class("android/os/Environment");
        if env.exception_check() || local_clazz.is_none() {
            return JNI_ERR;
        }
        let env_clazz = match local_clazz {
            Some(c) => c,
            None => return JNI_ERR,
        };

        for (slot, maybe_field) in self
            .generic_names
            .iter_mut()
            .zip(ENV_DIR_FIELD_NAMES.iter())
        {
            if let Some(field_name) = maybe_field {
                *slot = Self::get_java_string(env.as_mut(), env_clazz, field_name);
            }
        }

        self.fields.environment_clazz = env.new_global_ref(env_clazz);
        self.fields.get_external_storage_public_directory = env.get_static_method_id(
            env_clazz,
            "getExternalStoragePublicDirectory",
            "(Ljava/lang/String;)Ljava/io/File;",
        );
        if env.exception_check()
            || self.fields.environment_clazz.is_none()
            || self.fields.get_external_storage_public_directory.is_none()
        {
            env.delete_local_ref_class(env_clazz);
            drop(env);
            self.on_unload(vm.as_ref());
            return JNI_ERR;
        }
        env.delete_local_ref_class(env_clazz);

        local_clazz = env.find_class("java/io/File");
        let file_clazz = match local_clazz {
            Some(c) if !env.exception_check() => c,
            Some(c) => {
                env.delete_local_ref_class(c);
                drop(env);
                self.on_unload(vm.as_ref());
                return JNI_ERR;
            }
            None => {
                drop(env);
                self.on_unload(vm.as_ref());
                return JNI_ERR;
            }
        };

        self.fields.file_get_absolute_path =
            env.get_method_id(file_clazz, "getAbsolutePath", "()Ljava/lang/String;");
        if env.exception_check() || self.fields.file_get_absolute_path.is_none() {
            env.delete_local_ref_class(file_clazz);
            drop(env);
            self.on_unload(vm.as_ref());
            return JNI_ERR;
        }
        env.delete_local_ref_class(file_clazz);

        local_clazz = env.find_class("java/lang/System");
        let sys_clazz = match local_clazz {
            Some(c) if !env.exception_check() => c,
            Some(c) => {
                env.delete_local_ref_class(c);
                drop(env);
                self.on_unload(vm.as_ref());
                return JNI_ERR;
            }
            None => {
                drop(env);
                self.on_unload(vm.as_ref());
                return JNI_ERR;
            }
        };

        self.fields.system_clazz = env.new_global_ref(sys_clazz);
        self.fields.system_get_property = env.get_static_method_id(
            sys_clazz,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
        );
        env.delete_local_ref_class(sys_clazz);

        if self.fields.system_clazz.is_none() || self.fields.system_get_property.is_none() {
            drop(env);
            self.on_unload(vm.as_ref());
            return JNI_ERR;
        }

        JNI_VERSION_1_2
    }

    /// Mirrors `system_Init(void)`.
    pub fn system_init(&mut self) {
        self.initialized = true;
    }

    /// Mirrors `system_Configure(libvlc_int_t *p_libvlc, int i_argc, const char *const pp_argv[])`.
    pub fn system_configure(&self, libvlc: &mut LibVlcObject) -> VlcResult<()> {
        let vm = self
            .jvm
            .as_ref()
            .ok_or(VlcError::NoObj)?;
        libvlc.var_create(ANDROID_JVM_VAR, VlcVarType::Address);
        libvlc.var_set_address(ANDROID_JVM_VAR, Arc::clone(vm))
    }

    fn resolve_home(&self) -> Option<String> {
        match &self.home_override {
            Some(v) => v.clone(),
            None => std::env::var("HOME").ok(),
        }
    }

    fn resolve_lib_dir(&self) -> Option<String> {
        match &self.lib_dir_override {
            Some(v) => v.clone(),
            None => std::env::var("VLC_LIB_DIR").ok(),
        }
    }

    /// Mirrors `config_GetHomeDir(const char *psz_dir, const char *psz_default_dir)`.
    pub fn config_get_home_dir(
        &self,
        sub_dir: Option<&str>,
        default_dir: Option<&str>,
    ) -> Option<String> {
        let home = match self.resolve_home() {
            Some(h) if !h.is_empty() => h,
            _ => return default_dir.map(str::to_string),
        };

        let sub = match sub_dir {
            Some(s) => s,
            None => return Some(home),
        };

        let mut path = PathBuf::from(&home);
        path.push(sub);
        let fullpath = path.to_string_lossy().into_owned();

        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }

        match builder.create(&path) {
            Ok(()) => Some(fullpath),
            Err(err) if err.kind() == ErrorKind::AlreadyExists => Some(fullpath),
            Err(_) => default_dir.map(str::to_string),
        }
    }

    /// Mirrors `config_GetGenericDir(const char *psz_name)`.
    pub fn config_get_generic_dir(&self, name: &str) -> Option<String> {
        let vm = self.jvm.as_deref()?;
        let env_clazz = self.fields.environment_clazz?;
        let get_pub_dir = self.fields.get_external_storage_public_directory?;
        let get_abs_path = self.fields.file_get_absolute_path?;

        let mut guard = EnvGuard::acquire(vm, "config_GetGenericDir")?;

        let jname = guard.env.new_string_utf(name);
        if guard.env.exception_check() {
            guard.env.exception_clear();
            return None;
        }
        let jname = jname?;

        let jfile = guard
            .env
            .call_static_object_method(env_clazz, get_pub_dir, &[jname]);
        guard.env.delete_local_ref_obj(jname);
        if guard.env.exception_check() {
            guard.env.exception_clear();
            return None;
        }
        let jfile = jfile?;

        let jpath = guard.env.call_object_method(jfile, get_abs_path, &[]);
        guard.env.delete_local_ref_obj(jfile);
        if guard.env.exception_check() {
            guard.env.exception_clear();
            return None;
        }
        let jpath = jpath?;

        let path = guard.env.get_string_utf(jpath);
        guard.env.delete_local_ref_obj(jpath);
        path
    }

    /// Mirrors `platform_GetUserDir(vlc_userdir_t type)`.
    pub fn platform_get_user_dir(&self, dir_type: VlcUserDir) -> Option<String> {
        match dir_type {
            VlcUserDir::UserData => self.config_get_home_dir(Some(".share"), Some(DEFAULT_USERDATA_DIR)),
            VlcUserDir::Cache => self.config_get_home_dir(Some(".cache"), Some(DEFAULT_CACHE_DIR)),
            VlcUserDir::Home => self.config_get_home_dir(None, None),
            VlcUserDir::Config => self.config_get_home_dir(Some(".config"), None),
            other => {
                let idx = other.generic_index()?;
                let name = self.generic_names.get(idx)?.as_deref()?;
                self.config_get_generic_dir(name)
            }
        }
    }

    /// Mirrors `config_GetSysPath(vlc_sysdir_t type, const char *filename)`.
    pub fn config_get_sys_path(
        &self,
        dir_type: VlcSysDir,
        filename: Option<&str>,
    ) -> Option<String> {
        let dir = match dir_type {
            VlcSysDir::SysData => Some(ANDROID_SYSDATA_DIR.to_string()),
            VlcSysDir::Lib => self.resolve_lib_dir(),
            VlcSysDir::SysConf | VlcSysDir::SysCache | VlcSysDir::Locale => None,
        }?;

        match filename {
            None => Some(dir),
            Some(file) => Some(format!("{dir}/{file}")),
        }
    }

    /// Mirrors `vlc_getProxyUrl(const char *url)`.
    pub fn vlc_get_proxy_url(&self, _url: Option<&str>) -> Option<String> {
        let vm = self.jvm.as_deref()?;
        let sys_clazz = self.fields.system_clazz?;
        let get_prop = self.fields.system_get_property?;

        let mut guard = EnvGuard::acquire(vm, "config_GetGenericDir")?;

        let host = Self::call_system_get_property(
            guard.env.as_mut(),
            sys_clazz,
            get_prop,
            PROXY_HOST_PROPERTY,
        )?;
        if host.is_empty() {
            return None;
        }

        let port = Self::call_system_get_property(
            guard.env.as_mut(),
            sys_clazz,
            get_prop,
            PROXY_PORT_PROPERTY,
        )
        .filter(|p| !p.is_empty() && !p.starts_with('0'));

        Some(match port {
            Some(p) => format!("http://{host}:{p}"),
            None => format!("http://{host}"),
        })
    }

    fn call_system_get_property(
        env: &mut dyn JniEnv,
        sys_clazz: JniClassRef,
        get_prop: JniMethodId,
        key: &str,
    ) -> Option<String> {
        let jkey = env.new_string_utf(key);
        if env.exception_check() {
            env.exception_clear();
            return None;
        }
        let jkey = jkey?;

        let jval = env.call_static_object_method(sys_clazz, get_prop, &[jkey]);
        env.delete_local_ref_obj(jkey);
        if env.exception_check() {
            env.exception_clear();
            return None;
        }
        let jval = jval?;

        let result = env.get_string_utf(jval);
        env.delete_local_ref_obj(jval);
        result
    }
}

static GLOBAL_ANDROID_SYSTEM: OnceLock<Mutex<AndroidSystem>> = OnceLock::new();

fn with_global_system<R>(f: impl FnOnce(&mut AndroidSystem) -> R) -> R {
    let mutex = GLOBAL_ANDROID_SYSTEM.get_or_init(|| Mutex::new(AndroidSystem::new()));
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

/// Global entrypoint mirroring `JNI_OnLoad`.
pub fn jni_on_load(vm: Arc<dyn JavaVm>) -> i32 {
    with_global_system(|sys| sys.on_load(vm))
}

/// Global entrypoint mirroring `JNI_OnUnload`.
pub fn jni_on_unload(vm: &dyn JavaVm) {
    with_global_system(|sys| sys.on_unload(vm))
}

/// Global entrypoint mirroring `system_Init`.
pub fn system_init() {
    with_global_system(|sys| sys.system_init())
}

/// Global entrypoint mirroring `system_Configure`.
pub fn system_configure(libvlc: &mut LibVlcObject) -> VlcResult<()> {
    with_global_system(|sys| sys.system_configure(libvlc))
}

/// Global entrypoint mirroring `platform_GetUserDir`.
pub fn platform_get_user_dir(dir_type: VlcUserDir) -> Option<String> {
    with_global_system(|sys| sys.platform_get_user_dir(dir_type))
}

/// Global entrypoint mirroring `config_GetSysPath`.
pub fn config_get_sys_path(dir_type: VlcSysDir, filename: Option<&str>) -> Option<String> {
    with_global_system(|sys| sys.config_get_sys_path(dir_type, filename))
}

/// Global entrypoint mirroring `vlc_getProxyUrl`.
pub fn vlc_get_proxy_url(url: Option<&str>) -> Option<String> {
    with_global_system(|sys| sys.vlc_get_proxy_url(url))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    const ENV_CLASS_ID: u64 = 1;
    const FILE_CLASS_ID: u64 = 2;
    const SYSTEM_CLASS_ID: u64 = 3;

    const METHOD_GET_PUB_DIR: u64 = 10;
    const METHOD_GET_ABS_PATH: u64 = 11;
    const METHOD_GET_PROPERTY: u64 = 12;

    struct MockVmState {
        next_handle: u64,
        global_refs: usize,
        attach_count: usize,
        detach_count: usize,
        thread_attached: bool,
        fail_get_pub_dir: bool,
        fail_get_env: bool,
        properties: HashMap<String, String>,
        public_dirs: HashMap<String, String>,
        objects: HashMap<u64, String>,
    }

    impl MockVmState {
        fn new() -> Self {
            let mut public_dirs = HashMap::new();
            public_dirs.insert("Download".into(), "/storage/emulated/0/Download".into());
            public_dirs.insert("Documents".into(), "/storage/emulated/0/Documents".into());
            public_dirs.insert("Music".into(), "/storage/emulated/0/Music".into());
            public_dirs.insert("Pictures".into(), "/storage/emulated/0/Pictures".into());
            public_dirs.insert("Movies".into(), "/storage/emulated/0/Movies".into());
            public_dirs.insert(
                "Screenshots".into(),
                "/storage/emulated/0/Pictures/Screenshots".into(),
            );

            Self {
                next_handle: 100,
                global_refs: 0,
                attach_count: 0,
                detach_count: 0,
                thread_attached: true,
                fail_get_pub_dir: false,
                fail_get_env: false,
                properties: HashMap::new(),
                public_dirs,
                objects: HashMap::new(),
            }
        }

        fn alloc_obj(&mut self, value: String) -> JniObjectRef {
            self.next_handle += 1;
            let id = self.next_handle;
            self.objects.insert(id, value);
            JniObjectRef(id)
        }
    }

    struct MockVm {
        state: Arc<Mutex<MockVmState>>,
    }

    impl MockVm {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                state: Arc::new(Mutex::new(MockVmState::new())),
            })
        }
    }

    struct MockEnv {
        state: Arc<Mutex<MockVmState>>,
        exception: Arc<AtomicBool>,
    }

    impl JniEnv for MockEnv {
        fn find_class(&mut self, name: &str) -> Option<JniClassRef> {
            match name {
                "android/os/Environment" => Some(JniClassRef(ENV_CLASS_ID)),
                "java/io/File" => Some(JniClassRef(FILE_CLASS_ID)),
                "java/lang/System" => Some(JniClassRef(SYSTEM_CLASS_ID)),
                _ => {
                    self.exception.store(true, Ordering::SeqCst);
                    None
                }
            }
        }

        fn new_global_ref(&mut self, clazz: JniClassRef) -> Option<JniClassRef> {
            let mut st = self.state.lock().unwrap();
            st.global_refs += 1;
            Some(clazz)
        }

        fn delete_global_ref(&mut self, _clazz: JniClassRef) {
            let mut st = self.state.lock().unwrap();
            st.global_refs = st.global_refs.saturating_sub(1);
        }

        fn delete_local_ref_class(&mut self, _clazz: JniClassRef) {}

        fn delete_local_ref_obj(&mut self, obj: JniObjectRef) {
            let mut st = self.state.lock().unwrap();
            st.objects.remove(&obj.0);
        }

        fn get_static_field_id(
            &mut self,
            clazz: JniClassRef,
            name: &str,
            sig: &str,
        ) -> Option<JniFieldId> {
            if clazz.0 == ENV_CLASS_ID && sig == "Ljava/lang/String;" {
                let id = match name {
                    "DIRECTORY_DOWNLOADS" => 1,
                    "DIRECTORY_DOCUMENTS" => 2,
                    "DIRECTORY_MUSIC" => 3,
                    "DIRECTORY_PICTURES" => 4,
                    "DIRECTORY_MOVIES" => 5,
                    "DIRECTORY_SCREENSHOTS" => 6,
                    _ => {
                        self.exception.store(true, Ordering::SeqCst);
                        return None;
                    }
                };
                Some(JniFieldId(id))
            } else {
                self.exception.store(true, Ordering::SeqCst);
                None
            }
        }

        fn get_static_object_field(
            &mut self,
            clazz: JniClassRef,
            field_id: JniFieldId,
        ) -> Option<JniObjectRef> {
            if clazz.0 != ENV_CLASS_ID {
                return None;
            }
            let val = match field_id.0 {
                1 => "Download",
                2 => "Documents",
                3 => "Music",
                4 => "Pictures",
                5 => "Movies",
                6 => "Screenshots",
                _ => return None,
            };
            let mut st = self.state.lock().unwrap();
            Some(st.alloc_obj(val.to_string()))
        }

        fn get_static_method_id(
            &mut self,
            clazz: JniClassRef,
            name: &str,
            sig: &str,
        ) -> Option<JniMethodId> {
            let st = self.state.lock().unwrap();
            if clazz.0 == ENV_CLASS_ID
                && name == "getExternalStoragePublicDirectory"
                && sig == "(Ljava/lang/String;)Ljava/io/File;"
            {
                if st.fail_get_pub_dir {
                    self.exception.store(true, Ordering::SeqCst);
                    None
                } else {
                    Some(JniMethodId(METHOD_GET_PUB_DIR))
                }
            } else if clazz.0 == SYSTEM_CLASS_ID
                && name == "getProperty"
                && sig == "(Ljava/lang/String;)Ljava/lang/String;"
            {
                Some(JniMethodId(METHOD_GET_PROPERTY))
            } else {
                self.exception.store(true, Ordering::SeqCst);
                None
            }
        }

        fn get_method_id(
            &mut self,
            clazz: JniClassRef,
            name: &str,
            sig: &str,
        ) -> Option<JniMethodId> {
            if clazz.0 == FILE_CLASS_ID
                && name == "getAbsolutePath"
                && sig == "()Ljava/lang/String;"
            {
                Some(JniMethodId(METHOD_GET_ABS_PATH))
            } else {
                self.exception.store(true, Ordering::SeqCst);
                None
            }
        }

        fn new_string_utf(&mut self, value: &str) -> Option<JniObjectRef> {
            let mut st = self.state.lock().unwrap();
            Some(st.alloc_obj(value.to_string()))
        }

        fn get_string_utf(&mut self, jstr: JniObjectRef) -> Option<String> {
            let st = self.state.lock().unwrap();
            st.objects.get(&jstr.0).cloned()
        }

        fn call_static_object_method(
            &mut self,
            clazz: JniClassRef,
            method_id: JniMethodId,
            args: &[JniObjectRef],
        ) -> Option<JniObjectRef> {
            let mut st = self.state.lock().unwrap();
            let arg = st.objects.get(&args.first()?.0)?.clone();
            if clazz.0 == ENV_CLASS_ID && method_id.0 == METHOD_GET_PUB_DIR {
                let path = st.public_dirs.get(&arg).cloned()?;
                Some(st.alloc_obj(path))
            } else if clazz.0 == SYSTEM_CLASS_ID && method_id.0 == METHOD_GET_PROPERTY {
                let val = st.properties.get(&arg).cloned()?;
                Some(st.alloc_obj(val))
            } else {
                None
            }
        }

        fn call_object_method(
            &mut self,
            obj: JniObjectRef,
            method_id: JniMethodId,
            _args: &[JniObjectRef],
        ) -> Option<JniObjectRef> {
            if method_id.0 != METHOD_GET_ABS_PATH {
                return None;
            }
            let mut st = self.state.lock().unwrap();
            let path = st.objects.get(&obj.0)?.clone();
            Some(st.alloc_obj(path))
        }

        fn exception_check(&self) -> bool {
            self.exception.load(Ordering::SeqCst)
        }

        fn exception_clear(&mut self) {
            self.exception.store(false, Ordering::SeqCst);
        }
    }

    impl JavaVm for MockVm {
        fn get_env(&self, version: i32) -> Result<Box<dyn JniEnv>, i32> {
            let st = self.state.lock().unwrap();
            if version != JNI_VERSION_1_2 || st.fail_get_env || !st.thread_attached {
                return Err(JNI_ERR);
            }
            Ok(Box::new(MockEnv {
                state: Arc::clone(&self.state),
                exception: Arc::new(AtomicBool::new(false)),
            }))
        }

        fn attach_current_thread(
            &self,
            version: i32,
            _thread_name: &str,
        ) -> Result<Box<dyn JniEnv>, i32> {
            if version != JNI_VERSION_1_2 {
                return Err(JNI_ERR);
            }
            let mut st = self.state.lock().unwrap();
            st.attach_count += 1;
            st.thread_attached = true;
            Ok(Box::new(MockEnv {
                state: Arc::clone(&self.state),
                exception: Arc::new(AtomicBool::new(false)),
            }))
        }

        fn detach_current_thread(&self) {
            let mut st = self.state.lock().unwrap();
            st.detach_count += 1;
            st.thread_attached = false;
        }
    }

    #[test]
    fn test_jni_on_load_configure_and_unload() {
        let vm = MockVm::new();
        let mut sys = AndroidSystem::new();
        sys.system_init();
        assert!(sys.is_initialized());

        let version = sys.on_load(Arc::clone(&vm) as Arc<dyn JavaVm>);
        assert_eq!(version, JNI_VERSION_1_2);
        assert_eq!(vm.state.lock().unwrap().global_refs, 2);

        assert_eq!(sys.generic_names()[0], None);
        assert_eq!(sys.generic_names()[1].as_deref(), Some("Download"));
        assert_eq!(sys.generic_names()[8].as_deref(), Some("Screenshots"));

        let mut libvlc = LibVlcObject::new();
        assert_eq!(sys.system_configure(&mut libvlc), Ok(()));
        assert!(libvlc.android_jvm().is_some());
        assert_eq!(libvlc.var_get(ANDROID_JVM_VAR), Some(&VlcValue::Bool(true)));

        sys.on_unload(vm.as_ref());
        assert_eq!(vm.state.lock().unwrap().global_refs, 0);
        assert!(sys.generic_names().iter().all(Option::is_none));
    }

    #[test]
    fn test_jni_on_load_failure_and_unconfigured_error() {
        let vm = MockVm::new();
        vm.state.lock().unwrap().fail_get_pub_dir = true;

        let mut sys = AndroidSystem::new();
        let status = sys.on_load(Arc::clone(&vm) as Arc<dyn JavaVm>);
        assert_eq!(status, JNI_ERR);
        assert_eq!(vm.state.lock().unwrap().global_refs, 0);

        let mut libvlc = LibVlcObject::new();
        assert_eq!(sys.system_configure(&mut libvlc), Err(VlcError::NoObj));
    }

    #[test]
    fn test_platform_get_user_dir_home_fallback_and_generic() {
        static TEST_SEQ: AtomicUsize = AtomicUsize::new(0);
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let temp_home = std::env::temp_dir().join(format!(
            "mediastrike_android_specific_test_{}_{}",
            std::process::id(),
            seq
        ));
        std::fs::create_dir_all(&temp_home).unwrap();

        let vm = MockVm::new();
        let mut sys = AndroidSystem::new();
        assert_eq!(sys.on_load(Arc::clone(&vm) as Arc<dyn JavaVm>), JNI_VERSION_1_2);

        // With valid HOME, creates .share, .cache, .config
        let home_str = temp_home.to_string_lossy().into_owned();
        sys.set_home_override(Some(home_str.clone()));
        assert_eq!(sys.platform_get_user_dir(VlcUserDir::Home), Some(home_str));
        assert!(sys
            .platform_get_user_dir(VlcUserDir::UserData)
            .unwrap()
            .ends_with(".share"));
        assert!(sys
            .platform_get_user_dir(VlcUserDir::Cache)
            .unwrap()
            .ends_with(".cache"));
        assert!(sys
            .platform_get_user_dir(VlcUserDir::Config)
            .unwrap()
            .ends_with(".config"));

        // Generic public directories resolve via Environment/File JNI methods
        assert_eq!(
            sys.platform_get_user_dir(VlcUserDir::Download).as_deref(),
            Some("/storage/emulated/0/Download")
        );
        assert_eq!(
            sys.platform_get_user_dir(VlcUserDir::Snapshots).as_deref(),
            Some("/storage/emulated/0/Pictures/Screenshots")
        );
        assert_eq!(sys.platform_get_user_dir(VlcUserDir::Desktop), None);

        // With HOME unset, falls back to /sdcard/Android/data/org.videolan.vlc*
        sys.set_home_override(None);
        assert_eq!(
            sys.platform_get_user_dir(VlcUserDir::UserData).as_deref(),
            Some(DEFAULT_USERDATA_DIR)
        );
        assert_eq!(
            sys.platform_get_user_dir(VlcUserDir::Cache).as_deref(),
            Some(DEFAULT_CACHE_DIR)
        );
        assert_eq!(sys.platform_get_user_dir(VlcUserDir::Home), None);
        assert_eq!(sys.platform_get_user_dir(VlcUserDir::Config), None);

        let _ = std::fs::remove_dir_all(&temp_home);
    }

    #[test]
    fn test_config_get_sys_path() {
        let mut sys = AndroidSystem::new();
        sys.set_lib_dir_override(Some("/data/app/org.videolan.vlc/lib/arm64".into()));

        assert_eq!(
            sys.config_get_sys_path(VlcSysDir::SysData, None).as_deref(),
            Some("/system/usr/share")
        );
        assert_eq!(
            sys.config_get_sys_path(VlcSysDir::SysData, Some("vlc.lua"))
                .as_deref(),
            Some("/system/usr/share/vlc.lua")
        );
        assert_eq!(
            sys.config_get_sys_path(VlcSysDir::Lib, Some("libvlc.so"))
                .as_deref(),
            Some("/data/app/org.videolan.vlc/lib/arm64/libvlc.so")
        );
        assert_eq!(sys.config_get_sys_path(VlcSysDir::Locale, Some("en")), None);
    }

    #[test]
    fn test_vlc_get_proxy_url_and_thread_attach_detach() {
        let vm = MockVm::new();
        let mut sys = AndroidSystem::new();
        assert_eq!(sys.on_load(Arc::clone(&vm) as Arc<dyn JavaVm>), JNI_VERSION_1_2);

        // Simulate a background worker thread not currently attached to the JVM.
        vm.state.lock().unwrap().thread_attached = false;

        // No proxyHost -> None, and thread attached/detached cleanly.
        assert_eq!(sys.vlc_get_proxy_url(Some("https://example.org")), None);
        {
            let st = vm.state.lock().unwrap();
            assert_eq!(st.attach_count, 1);
            assert_eq!(st.detach_count, 1);
        }

        // Valid proxyHost + proxyPort -> http://host:port
        {
            let mut st = vm.state.lock().unwrap();
            st.properties
                .insert(PROXY_HOST_PROPERTY.into(), "10.0.2.2".into());
            st.properties
                .insert(PROXY_PORT_PROPERTY.into(), "8888".into());
        }
        assert_eq!(
            sys.vlc_get_proxy_url(None).as_deref(),
            Some("http://10.0.2.2:8888")
        );

        // Port "0" or empty is ignored, yielding http://host without colon.
        vm.state
            .lock()
            .unwrap()
            .properties
            .insert(PROXY_PORT_PROPERTY.into(), "0".into());
        assert_eq!(
            sys.vlc_get_proxy_url(None).as_deref(),
            Some("http://10.0.2.2")
        );

        vm.state
            .lock()
            .unwrap()
            .properties
            .insert(PROXY_HOST_PROPERTY.into(), String::new());
        assert_eq!(sys.vlc_get_proxy_url(None), None);
    }
}
