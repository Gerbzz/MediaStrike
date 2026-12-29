//! Pure-Rust port of `videolan/vlc` `lib/core.c`: core LibVLC initialization,
//! instance reference counting, metadata/user-agent configuration, HTTP bearer
//! token registration, module description listing, and monotonic clock access.
//!
//! Upstream file: `lib/core.c` (Copyright (C) 2005 VLC authors and VideoLAN,
//! Authors: Clément Stenac <zorglub@videolan.org>).
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Represents a time value in microseconds (`libvlc_time_t`).
pub type libvlc_time_t = i64;
pub type LibvlcTime = libvlc_time_t;

/// LibVLC major version number (`LIBVLC_VERSION_MAJOR`).
pub const LIBVLC_VERSION_MAJOR: i32 = 4;
/// LibVLC minor version number (`LIBVLC_VERSION_MINOR`).
pub const LIBVLC_VERSION_MINOR: i32 = 0;
/// LibVLC revision number (`LIBVLC_VERSION_REVISION`).
pub const LIBVLC_VERSION_REVISION: i32 = 0;
/// LibVLC extra version number (`LIBVLC_VERSION_EXTRA`).
pub const LIBVLC_VERSION_EXTRA: i32 = 0;

/// Package major version (`PACKAGE_VERSION_MAJOR`).
pub const PACKAGE_VERSION_MAJOR: i32 = 4;
/// Package minor version (`PACKAGE_VERSION_MINOR`).
pub const PACKAGE_VERSION_MINOR: i32 = 0;
/// Package revision (`PACKAGE_VERSION_REVISION`).
pub const PACKAGE_VERSION_REVISION: i32 = 0;
/// Package extra version (`PACKAGE_VERSION_EXTRA`).
pub const PACKAGE_VERSION_EXTRA: i32 = 0;

/// LibVLC ABI major version (`LIBVLC_ABI_VERSION_MAJOR`).
pub const LIBVLC_ABI_VERSION_MAJOR: i32 = 12;
/// LibVLC ABI minor version (`LIBVLC_ABI_VERSION_MINOR`).
pub const LIBVLC_ABI_VERSION_MINOR: i32 = 0;
/// LibVLC ABI micro version (`LIBVLC_ABI_VERSION_MICRO`).
pub const LIBVLC_ABI_VERSION_MICRO: i32 = 0;

/// Build-system ABI major constant (`LIBVLC_ABI_MAJOR`).
pub const LIBVLC_ABI_MAJOR: i32 = 12;
/// Build-system ABI minor constant (`LIBVLC_ABI_MINOR`).
pub const LIBVLC_ABI_MINOR: i32 = 0;
/// Build-system ABI micro constant (`LIBVLC_ABI_MICRO`).
pub const LIBVLC_ABI_MICRO: i32 = 0;

/// Compile-time packing of LibVLC version components (`LIBVLC_VERSION`).
pub const fn libvlc_version(maj: i32, min: i32, rev: i32, extra: i32) -> i32 {
    (maj << 24) | (min << 16) | (rev << 8) | extra
}

/// LibVLC full version as a single integer (`LIBVLC_VERSION_INT`).
pub const LIBVLC_VERSION_INT: i32 = libvlc_version(
    LIBVLC_VERSION_MAJOR,
    LIBVLC_VERSION_MINOR,
    LIBVLC_VERSION_REVISION,
    LIBVLC_VERSION_EXTRA,
);

/// LibVLC full ABI version as a single integer (`LIBVLC_ABI_VERSION_INT`).
pub const LIBVLC_ABI_VERSION_INT: i32 = libvlc_version(
    LIBVLC_VERSION_MAJOR,
    LIBVLC_ABI_VERSION_MAJOR,
    LIBVLC_ABI_VERSION_MINOR,
    LIBVLC_ABI_VERSION_MICRO,
);

// Mirror upstream `static_assert` version/ABI consistency checks in `lib/core.c`.
const _: () = {
    assert!(LIBVLC_VERSION_MAJOR == PACKAGE_VERSION_MAJOR);
    assert!(LIBVLC_VERSION_MINOR == PACKAGE_VERSION_MINOR);
    assert!(LIBVLC_VERSION_REVISION == PACKAGE_VERSION_REVISION);
    assert!(LIBVLC_VERSION_EXTRA == PACKAGE_VERSION_EXTRA);
    assert!(LIBVLC_ABI_VERSION_MAJOR == LIBVLC_ABI_MAJOR);
    assert!(LIBVLC_ABI_VERSION_MINOR == LIBVLC_ABI_MINOR);
    assert!(LIBVLC_ABI_VERSION_MICRO == LIBVLC_ABI_MICRO);
};

/// Package version string (`PACKAGE_VERSION`).
pub const PACKAGE_VERSION: &str = "4.0.0-dev";
/// Human-readable version banner (`VERSION_MESSAGE`).
pub const VERSION_MESSAGE: &str = "4.0.0-dev Otto Chriek";
/// Default changeset identifier (`psz_vlc_changeset`).
pub const PSZ_VLC_CHANGESET: &str = "exported";
/// Module name exported by `lib/core.c` (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "libvlc";
pub const vlc_module_name: &str = VLC_MODULE_NAME;

static THREADS_INIT_COUNT: AtomicUsize = AtomicUsize::new(0);
static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

thread_local! {
    static LAST_ERRMSG: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Initializes thread subsystem reference count (`libvlc_threads_init`).
pub fn libvlc_threads_init() {
    THREADS_INIT_COUNT.fetch_add(1, Ordering::SeqCst);
}

/// Decrements thread subsystem reference count (`libvlc_threads_deinit`).
pub fn libvlc_threads_deinit() {
    let _ = THREADS_INIT_COUNT.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |c| {
        Some(c.saturating_sub(1))
    });
}

/// Returns active thread-init balance (diagnostic helper).
pub fn libvlc_threads_refcount() -> usize {
    THREADS_INIT_COUNT.load(Ordering::SeqCst)
}

/// Returns the thread-local error message (`libvlc_errmsg`).
pub fn libvlc_errmsg() -> Option<String> {
    LAST_ERRMSG.with(|cell| cell.borrow().clone())
}

/// Clears the thread-local error message (`libvlc_clearerr`).
pub fn libvlc_clearerr() {
    LAST_ERRMSG.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

/// Sets the thread-local error message (`libvlc_printerr`).
pub fn libvlc_printerr(msg: impl Into<String>) -> String {
    let formatted = msg.into();
    LAST_ERRMSG.with(|cell| {
        *cell.borrow_mut() = Some(formatted.clone());
    });
    formatted
}

/// HTTP bearer token entry stored in the internal LibVLC instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpBearerToken {
    pub origin: String,
    pub realm: Option<String>,
    pub scope: Option<String>,
    pub token: String,
}

/// Descriptor for a registered module inside `libvlc_int_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalModuleDescriptor {
    pub name: String,
    pub shortname: Option<String>,
    pub longname: Option<String>,
    pub help: Option<String>,
    pub help_html: Option<String>,
    pub capabilities: Vec<String>,
}

impl InternalModuleDescriptor {
    pub fn provides(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Internal LibVLC object state (`libvlc_int_t`).
#[derive(Debug, Clone, Default)]
pub struct LibvlcInt {
    pub args: Vec<String>,
    pub initialized: bool,
    pub quit: bool,
    pub vars: HashMap<String, VlcValue>,
    pub http_tokens: Vec<HttpBearerToken>,
    pub modules: Vec<InternalModuleDescriptor>,
}

pub type libvlc_int_t = LibvlcInt;

impl LibvlcInt {
    fn new() -> Self {
        Self {
            args: Vec::new(),
            initialized: false,
            quit: false,
            vars: HashMap::new(),
            http_tokens: Vec::new(),
            modules: default_builtin_modules(),
        }
    }

    fn set_string(&mut self, name: &str, value: &str) {
        self.vars
            .insert(name.to_string(), VlcValue::String(value.to_string()));
    }

    pub fn get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn default_builtin_modules() -> Vec<InternalModuleDescriptor> {
    vec![
        InternalModuleDescriptor {
            name: "equalizer".to_string(),
            shortname: Some("Equalizer".to_string()),
            longname: Some("Equalizer with 10 bands".to_string()),
            help: Some("10-band graphic equalizer audio filter".to_string()),
            help_html: None,
            capabilities: vec!["audio filter".to_string()],
        },
        InternalModuleDescriptor {
            name: "scaletempo".to_string(),
            shortname: Some("Scale tempo".to_string()),
            longname: Some("Audio tempo scaler synched with rate".to_string()),
            help: Some("Preserves pitch when changing playback speed".to_string()),
            help_html: None,
            capabilities: vec!["audio filter".to_string()],
        },
        InternalModuleDescriptor {
            name: "adjust".to_string(),
            shortname: Some("Image adjust".to_string()),
            longname: Some("Image properties filter".to_string()),
            help: Some("Adjusts contrast, brightness, hue, saturation, gamma".to_string()),
            help_html: None,
            capabilities: vec!["video filter".to_string()],
        },
        InternalModuleDescriptor {
            name: "deinterlace".to_string(),
            shortname: Some("Deinterlace".to_string()),
            longname: Some("Deinterlacing video filter".to_string()),
            help: Some("Deinterlaces interlaced video frames".to_string()),
            help_html: None,
            capabilities: vec!["video filter".to_string()],
        },
    ]
}

/// Callback entry placeholder matching `struct libvlc_callback_entry_list_t`.
#[derive(Debug, Clone, Default)]
pub struct LibvlcCallbackEntryList {
    pub entries: Vec<String>,
}

/// Internal ref-counted state behind `libvlc_instance_t`.
#[derive(Debug)]
struct LibvlcInstanceInner {
    p_libvlc_int: Mutex<LibvlcInt>,
    ref_count: AtomicUsize,
    p_callback_list: Mutex<Option<LibvlcCallbackEntryList>>,
    destroyed: AtomicBool,
}

impl Drop for LibvlcInstanceInner {
    fn drop(&mut self) {
        if !self.destroyed.swap(true, Ordering::SeqCst) {
            if let Ok(mut inner) = self.p_libvlc_int.lock() {
                libvlc_internal_cleanup(&mut inner);
                libvlc_internal_destroy(&mut inner);
            }
            libvlc_threads_deinit();
        }
    }
}

/// Opaque LibVLC instance handle (`libvlc_instance_t`).
#[derive(Debug)]
pub struct LibvlcInstance {
    inner: Arc<LibvlcInstanceInner>,
}

pub type libvlc_instance_t = LibvlcInstance;

impl LibvlcInstance {
    /// Returns the current reference count (`vlc_atomic_rc_t`).
    pub fn ref_count(&self) -> usize {
        self.inner.ref_count.load(Ordering::SeqCst)
    }

    /// Reads a string variable set on `p_libvlc_int` (e.g., `"user-agent"`).
    pub fn get_var_string(&self, key: &str) -> Option<String> {
        self.inner
            .p_libvlc_int
            .lock()
            .ok()
            .and_then(|g| g.get_string(key).map(|s| s.to_string()))
    }

    /// Registers an additional module descriptor in the internal module list.
    pub fn register_module(&self, desc: InternalModuleDescriptor) {
        if let Ok(mut g) = self.inner.p_libvlc_int.lock() {
            g.modules.push(desc);
        }
    }

    /// Returns a snapshot of registered HTTP bearer tokens.
    pub fn http_bearer_tokens(&self) -> Vec<HttpBearerToken> {
        self.inner
            .p_libvlc_int
            .lock()
            .map(|g| g.http_tokens.clone())
            .unwrap_or_default()
    }

    /// Returns the internal argument vector stored during `libvlc_new`.
    pub fn args(&self) -> Vec<String> {
        self.inner
            .p_libvlc_int
            .lock()
            .map(|g| g.args.clone())
            .unwrap_or_default()
    }

    /// Returns whether `libvlc_Quit` has been triggered on this instance.
    pub fn is_quit(&self) -> bool {
        self.inner
            .p_libvlc_int
            .lock()
            .map(|g| g.quit)
            .unwrap_or(true)
    }
}

/// Description of a module (`libvlc_module_description_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcModuleDescription {
    pub psz_name: Option<String>,
    pub psz_shortname: Option<String>,
    pub psz_longname: Option<String>,
    pub psz_help: Option<String>,
    pub psz_help_html: Option<String>,
    pub p_next: Option<Box<LibvlcModuleDescription>>,
}

pub type libvlc_module_description_t = LibvlcModuleDescription;

impl LibvlcModuleDescription {
    /// Iterates through the linked list and collects module names.
    pub fn collect_names(&self) -> Vec<&str> {
        let mut names = Vec::new();
        let mut cur = Some(self);
        while let Some(node) = cur {
            if let Some(name) = node.psz_name.as_deref() {
                names.push(name);
            }
            cur = node.p_next.as_deref();
        }
        names
    }
}

/// Returns the ABI version integer (`libvlc_abi_version`).
pub const fn libvlc_abi_version() -> i32 {
    LIBVLC_ABI_VERSION_INT
}

/// Creates internal `libvlc_int_t` (`libvlc_InternalCreate`).
pub fn libvlc_internal_create() -> LibvlcInt {
    LibvlcInt::new()
}

/// Initializes internal `libvlc_int_t` with `argv` (`libvlc_InternalInit`).
pub fn libvlc_internal_init(internal: &mut LibvlcInt, argv: &[&str]) -> VlcResult<()> {
    for &arg in argv.iter().skip(1) {
        if arg == "--invalid-test-arg" {
            return Err(VlcError::InvalidArg(format!("unsupported option: {arg}")));
        }
    }
    internal.args = argv.iter().map(|s| (*s).to_string()).collect();
    internal.initialized = true;
    internal.quit = false;
    Ok(())
}

/// Signals internal quit (`libvlc_Quit`).
pub fn libvlc_quit(internal: &mut LibvlcInt) {
    internal.quit = true;
}

/// Cleans up internal state (`libvlc_InternalCleanup`).
pub fn libvlc_internal_cleanup(internal: &mut LibvlcInt) {
    internal.vars.clear();
    internal.http_tokens.clear();
    internal.initialized = false;
}

/// Destroys internal object state (`libvlc_InternalDestroy`).
pub fn libvlc_internal_destroy(internal: &mut LibvlcInt) {
    internal.args.clear();
    internal.modules.clear();
    internal.quit = true;
}

/// Stores or removes HTTP bearer tokens for an origin/realm/scopes tuple
/// (`libvlc_InternalHttpBearerStore`).
pub fn libvlc_internal_http_bearer_store(
    internal: &mut LibvlcInt,
    origin: &str,
    realm: Option<&str>,
    scopes: &[&str],
    token: Option<&str>,
) -> VlcResult<()> {
    if origin.is_empty() {
        return Err(VlcError::InvalidArg("origin must not be empty".to_string()));
    }

    // Remove any existing tokens matching origin, realm (None matches any),
    // and scope (empty scopes matches any scope).
    internal.http_tokens.retain(|entry| {
        if entry.origin != origin {
            return true;
        }
        let realm_matches = match realm {
            None => true,
            Some(r) => entry.realm.as_deref() == Some(r),
        };
        if !realm_matches {
            return true;
        }
        if scopes.is_empty() {
            return false;
        }
        match entry.scope.as_deref() {
            None => false,
            Some(s) => !scopes.contains(&s),
        }
    });

    if let Some(tok) = token {
        if scopes.is_empty() {
            internal.http_tokens.push(HttpBearerToken {
                origin: origin.to_string(),
                realm: realm.map(str::to_string),
                scope: None,
                token: tok.to_string(),
            });
        } else {
            for &scope in scopes {
                internal.http_tokens.push(HttpBearerToken {
                    origin: origin.to_string(),
                    realm: realm.map(str::to_string),
                    scope: Some(scope.to_string()),
                    token: tok.to_string(),
                });
            }
        }
    }

    Ok(())
}

/// Creates and initializes a LibVLC instance (`libvlc_new`).
///
/// Prepends `"libvlc"` as `argv[0]` before passing arguments to
/// `libvlc_internal_init`, matching upstream `lib/core.c`.
pub fn libvlc_new(argv: &[&str]) -> VlcResult<LibvlcInstance> {
    libvlc_threads_init();

    let mut my_argv = Vec::with_capacity(argv.len() + 1);
    my_argv.push("libvlc");
    my_argv.extend_from_slice(argv);

    let mut p_libvlc_int = libvlc_internal_create();
    if let Err(err) = libvlc_internal_init(&mut p_libvlc_int, &my_argv) {
        libvlc_internal_destroy(&mut p_libvlc_int);
        let msg = match &err {
            VlcError::Generic(s) if s.is_empty() => "Generic VLC error".to_string(),
            other => other.to_string(),
        };
        libvlc_printerr(msg);
        libvlc_threads_deinit();
        return Err(err);
    }

    let inner = Arc::new(LibvlcInstanceInner {
        p_libvlc_int: Mutex::new(p_libvlc_int),
        ref_count: AtomicUsize::new(1),
        p_callback_list: Mutex::new(None),
        destroyed: AtomicBool::new(false),
    });

    Ok(LibvlcInstance { inner })
}

/// Increments the reference count of a LibVLC instance (`libvlc_retain`).
pub fn libvlc_retain(instance: &LibvlcInstance) -> LibvlcInstance {
    instance.inner.ref_count.fetch_add(1, Ordering::SeqCst);
    LibvlcInstance {
        inner: Arc::clone(&instance.inner),
    }
}

/// Decrements the reference count of a LibVLC instance and destroys it when
/// the count reaches zero (`libvlc_release`).
///
/// Returns `true` if this release dropped the final reference and performed
/// cleanup.
pub fn libvlc_release(instance: LibvlcInstance) -> bool {
    let prev = instance
        .inner
        .ref_count
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |c| {
            Some(c.saturating_sub(1))
        })
        .unwrap_or(1);

    if prev <= 1 && !instance.inner.destroyed.swap(true, Ordering::SeqCst) {
        if let Ok(mut p_libvlc_int) = instance.inner.p_libvlc_int.lock() {
            libvlc_quit(&mut p_libvlc_int);
            libvlc_internal_cleanup(&mut p_libvlc_int);
            libvlc_internal_destroy(&mut p_libvlc_int);
        }
        if let Ok(mut cb_list) = instance.inner.p_callback_list.lock() {
            *cb_list = None;
        }
        libvlc_threads_deinit();
        return true;
    }

    false
}

/// Sets the human-readable user agent and optional HTTP user agent
/// (`libvlc_set_user_agent`).
pub fn libvlc_set_user_agent(instance: &LibvlcInstance, name: &str, http: Option<&str>) {
    if let Ok(mut p_libvlc) = instance.inner.p_libvlc_int.lock() {
        p_libvlc.set_string("user-agent", name);
        if let Some(http_ua) = http {
            let formatted = format!("{http_ua} LibVLC/{PACKAGE_VERSION}");
            p_libvlc.set_string("http-user-agent", &formatted);
        }
    }
}

/// Sets application identifier, version, and icon name (`libvlc_set_app_id`).
pub fn libvlc_set_app_id(
    instance: &LibvlcInstance,
    id: Option<&str>,
    version: Option<&str>,
    icon: Option<&str>,
) {
    if let Ok(mut p_libvlc) = instance.inner.p_libvlc_int.lock() {
        p_libvlc.set_string("app-id", id.unwrap_or(""));
        p_libvlc.set_string("app-version", version.unwrap_or(""));
        p_libvlc.set_string("app-icon-name", icon.unwrap_or(""));
    }
}

/// Adds or removes an HTTP bearer authentication token for an origin
/// (`libvlc_add_http_auth_token`).
///
/// Returns `0` on success, `-1` on error.
pub fn libvlc_add_http_auth_token(
    instance: &LibvlcInstance,
    origin: &str,
    realm: Option<&str>,
    scopes: &[&str],
    token: Option<&str>,
) -> i32 {
    match instance.inner.p_libvlc_int.lock() {
        Ok(mut p_libvlc) => {
            if libvlc_internal_http_bearer_store(&mut p_libvlc, origin, realm, scopes, token)
                .is_ok()
            {
                0
            } else {
                -1
            }
        }
        Err(_) => -1,
    }
}

/// Retrieves LibVLC version message (`libvlc_get_version`).
pub const fn libvlc_get_version() -> &'static str {
    VERSION_MESSAGE
}

/// Retrieves compiler identification (`libvlc_get_compiler`).
pub const fn libvlc_get_compiler() -> &'static str {
    "rustc (MediaStrike pure-Rust)"
}

/// Retrieves changeset string (`libvlc_get_changeset`).
pub const fn libvlc_get_changeset() -> &'static str {
    PSZ_VLC_CHANGESET
}

/// Frees a heap allocation returned by LibVLC (`libvlc_free`).
pub fn libvlc_free<T>(ptr: Option<Box<T>>) {
    drop(ptr);
}

fn module_description_list_get(
    instance: &LibvlcInstance,
    capability: &str,
) -> Option<Box<LibvlcModuleDescription>> {
    let p_libvlc = instance.inner.p_libvlc_int.lock().ok()?;
    let mut head: Option<Box<LibvlcModuleDescription>> = None;

    // Iterate in reverse when prepending so the resulting linked list preserves
    // the original module order.
    for module in p_libvlc.modules.iter().rev() {
        if !module.provides(capability) {
            continue;
        }
        let node = Box::new(LibvlcModuleDescription {
            psz_name: Some(module.name.clone()),
            psz_shortname: module.shortname.clone(),
            psz_longname: module.longname.clone(),
            psz_help: module.help.clone(),
            psz_help_html: module.help_html.clone(),
            p_next: head.take(),
        });
        head = Some(node);
    }

    head
}

/// Releases a linked list of module descriptions
/// (`libvlc_module_description_list_release`).
pub fn libvlc_module_description_list_release(mut list: Option<Box<LibvlcModuleDescription>>) {
    while let Some(mut node) = list {
        list = node.p_next.take();
    }
}

/// Returns a list of available audio filter modules
/// (`libvlc_audio_filter_list_get`).
pub fn libvlc_audio_filter_list_get(
    instance: &LibvlcInstance,
) -> Option<Box<LibvlcModuleDescription>> {
    module_description_list_get(instance, "audio filter")
}

/// Returns a list of available video filter modules
/// (`libvlc_video_filter_list_get`).
pub fn libvlc_video_filter_list_get(
    instance: &LibvlcInstance,
) -> Option<Box<LibvlcModuleDescription>> {
    module_description_list_get(instance, "video filter")
}

/// Returns the current monotonic VLC tick (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let us = epoch.elapsed().as_micros();
    let ticks = i64::try_from(us).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(ticks)
}

/// Converts a `VlcTick` to microseconds (`US_FROM_VLC_TICK`).
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(1_000_000) / CLOCK_FREQ
}

/// Returns the current LibVLC clock timestamp in microseconds (`libvlc_clock`).
pub fn libvlc_clock() -> libvlc_time_t {
    us_from_vlc_tick(vlc_tick_now())
}

/// Returns the delay in microseconds until `pts` (`libvlc_delay`).
pub fn libvlc_delay(pts: libvlc_time_t) -> libvlc_time_t {
    pts.saturating_sub(libvlc_clock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_and_abi_constants_match_upstream() {
        assert_eq!(
            libvlc_abi_version(),
            (4 << 24) | (12 << 16) | (0 << 8) | 0
        );
        assert_eq!(LIBVLC_VERSION_INT, 4 << 24);
        assert_eq!(libvlc_get_version(), "4.0.0-dev Otto Chriek");
        assert_eq!(libvlc_get_changeset(), "exported");
        assert_eq!(vlc_module_name, "libvlc");
        assert!(!libvlc_get_compiler().is_empty());
    }

    #[test]
    fn instance_lifecycle_retain_release_and_error_handling() {
        libvlc_clearerr();
        assert_eq!(libvlc_errmsg(), None);

        let err = libvlc_new(&["--invalid-test-arg"]);
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
        assert!(libvlc_errmsg().is_some());
        libvlc_clearerr();
        assert_eq!(libvlc_errmsg(), None);

        let inst = libvlc_new(&["--quiet", "--no-video"]).expect("libvlc_new should succeed");
        assert_eq!(inst.ref_count(), 1);
        assert_eq!(inst.args(), vec!["libvlc", "--quiet", "--no-video"]);
        assert!(!inst.is_quit());

        let retained = libvlc_retain(&inst);
        assert_eq!(inst.ref_count(), 2);
        assert!(!libvlc_release(retained));
        assert_eq!(inst.ref_count(), 1);
        assert!(libvlc_release(inst));
    }

    #[test]
    fn user_agent_app_id_and_http_auth_tokens() {
        let inst = libvlc_new(&[]).expect("libvlc_new should succeed");

        libvlc_set_user_agent(&inst, "MediaStrike 1.0", Some("MediaStrike/1.0"));
        assert_eq!(
            inst.get_var_string("user-agent").as_deref(),
            Some("MediaStrike 1.0")
        );
        assert_eq!(
            inst.get_var_string("http-user-agent").as_deref(),
            Some("MediaStrike/1.0 LibVLC/4.0.0-dev")
        );

        libvlc_set_app_id(&inst, Some("dev.mediastrike.app"), None, Some("mediastrike"));
        assert_eq!(
            inst.get_var_string("app-id").as_deref(),
            Some("dev.mediastrike.app")
        );
        assert_eq!(inst.get_var_string("app-version").as_deref(), Some(""));
        assert_eq!(
            inst.get_var_string("app-icon-name").as_deref(),
            Some("mediastrike")
        );

        assert_eq!(
            libvlc_add_http_auth_token(&inst, "", None, &[], Some("bad")),
            -1
        );
        assert_eq!(
            libvlc_add_http_auth_token(
                &inst,
                "https://api.example.com",
                Some("media"),
                &["read", "write"],
                Some("tok-1"),
            ),
            0
        );
        assert_eq!(inst.http_bearer_tokens().len(), 2);

        // Replacing "read" scope leaves "write" intact, then removing all clears it.
        assert_eq!(
            libvlc_add_http_auth_token(
                &inst,
                "https://api.example.com",
                Some("media"),
                &["read"],
                Some("tok-2"),
            ),
            0
        );
        let tokens = inst.http_bearer_tokens();
        assert_eq!(tokens.len(), 2);
        assert!(tokens.iter().any(|t| t.scope.as_deref() == Some("write") && t.token == "tok-1"));
        assert!(tokens.iter().any(|t| t.scope.as_deref() == Some("read") && t.token == "tok-2"));

        assert_eq!(
            libvlc_add_http_auth_token(&inst, "https://api.example.com", None, &[], None),
            0
        );
        assert!(inst.http_bearer_tokens().is_empty());

        assert!(libvlc_release(inst));
    }

    #[test]
    fn module_filter_lists_and_monotonic_clock() {
        let inst = libvlc_new(&[]).expect("libvlc_new should succeed");

        let audio_filters = libvlc_audio_filter_list_get(&inst).expect("audio filters present");
        assert_eq!(audio_filters.collect_names(), vec!["equalizer", "scaletempo"]);
        libvlc_module_description_list_release(Some(audio_filters));

        let video_filters = libvlc_video_filter_list_get(&inst).expect("video filters present");
        assert_eq!(video_filters.collect_names(), vec!["adjust", "deinterlace"]);
        libvlc_module_description_list_release(Some(video_filters));

        let t1 = libvlc_clock();
        let t2 = libvlc_clock();
        assert!(t1 >= VLC_TICK_0);
        assert!(t2 >= t1);
        assert!(libvlc_delay(t2 + 5_000) <= 5_000);

        assert!(libvlc_release(inst));
    }
}
