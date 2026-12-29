//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc/libvlc.h` (LibVLC core external API)
//! - Copyright (C) 1998-2009 VLC authors and VideoLAN
//! - Authors: Clément Stenac, Jean-Paul Saman, Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides the core LibVLC instance lifecycle, thread-local error reporting,
//! ABI/version metadata, user-agent/app-id configuration, per-origin HTTP bearer
//! token management, structured logging callbacks and file sinks, module
//! description lists for audio/video filters, and monotonic microsecond clock
//! helpers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Instant;

use crate::prelude::*;

/// Represents a time value in microseconds (`libvlc_time_t`).
pub type LibvlcTime = VlcTick;

/// Bitmask for the major VLC version in `libvlc_abi_version()` (`0xFF000000`).
pub const LIBVLC_ABI_MAJOR_VLC_MASK: u32 = 0xFF00_0000;
/// Bitmask for the major ABI version in `libvlc_abi_version()` (`0x00FF0000`).
pub const LIBVLC_ABI_MAJOR_MASK: u32 = 0x00FF_0000;
/// Bitmask for the minor ABI version in `libvlc_abi_version()` (`0x0000FF00`).
pub const LIBVLC_ABI_MINOR_MASK: u32 = 0x0000_FF00;
/// Bitmask for the micro ABI version in `libvlc_abi_version()` (`0x000000FF`).
pub const LIBVLC_ABI_MICRO_MASK: u32 = 0x0000_00FF;

/// Compiled LibVLC ABI version integer (`LIBVLC_ABI_VERSION_INT`).
pub const LIBVLC_ABI_VERSION_INT: i32 = 0x0400_0000;

/// Human-readable LibVLC version string.
pub const LIBVLC_VERSION_STRING: &str = "4.0.0-dev MediaStrike";
/// Compiler identification string.
pub const LIBVLC_COMPILER_STRING: &str = "rustc (pure-Rust MediaStrike port)";
/// Changeset / revision identifier string.
pub const LIBVLC_CHANGESET_STRING: &str = "videolan/vlc-4.0-pure-rust";

/// Unpacked components of `libvlc_abi_version()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct LibvlcAbiVersion {
    pub vlc_major: u8,
    pub abi_major: u8,
    pub abi_minor: u8,
    pub abi_micro: u8,
}

impl LibvlcAbiVersion {
    /// Packs the four 8-bit version components into the `libvlc_abi_version()` integer format.
    pub const fn to_raw(self) -> i32 {
        let packed = ((self.vlc_major as u32) << 24)
            | ((self.abi_major as u32) << 16)
            | ((self.abi_minor as u32) << 8)
            | (self.abi_micro as u32);
        packed as i32
    }

    /// Unpacks a raw `libvlc_abi_version()` integer into its four components.
    pub const fn from_raw(raw: i32) -> Self {
        let u = raw as u32;
        Self {
            vlc_major: ((u & LIBVLC_ABI_MAJOR_VLC_MASK) >> 24) as u8,
            abi_major: ((u & LIBVLC_ABI_MAJOR_MASK) >> 16) as u8,
            abi_minor: ((u & LIBVLC_ABI_MINOR_MASK) >> 8) as u8,
            abi_micro: (u & LIBVLC_ABI_MICRO_MASK) as u8,
        }
    }
}

// -----------------------------------------------------------------------------
// Thread-local error handling (`libvlc_error`)
// -----------------------------------------------------------------------------

thread_local! {
    static THREAD_LAST_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Returns a human-readable error message for the last LibVLC error in the
/// calling thread, or `None` if no error is set (`libvlc_errmsg`).
pub fn libvlc_errmsg() -> Option<String> {
    THREAD_LAST_ERROR.with(|slot| slot.borrow().clone())
}

/// Clears the LibVLC error status for the current thread (`libvlc_clearerr`).
pub fn libvlc_clearerr() {
    THREAD_LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Sets the LibVLC error status and message for the current thread, overriding
/// any previous error, and returns the stored message (`libvlc_printerr`).
pub fn libvlc_printerr(msg: impl Into<String>) -> String {
    let text = msg.into();
    THREAD_LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = Some(text.clone());
    });
    text
}

/// Formatted variant of `libvlc_printerr`.
pub fn libvlc_printerr_fmt(args: fmt::Arguments<'_>) -> String {
    libvlc_printerr(fmt::format(args))
}

// -----------------------------------------------------------------------------
// Logging (`libvlc_log`)
// -----------------------------------------------------------------------------

/// Logging message severity level (`enum libvlc_log_level`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum LibvlcLogLevel {
    /// Debug message (`LIBVLC_DEBUG = 0`).
    Debug = 0,
    /// Important informational message (`LIBVLC_NOTICE = 2`).
    Notice = 2,
    /// Warning (potential error) message (`LIBVLC_WARNING = 3`).
    Warning = 3,
    /// Error message (`LIBVLC_ERROR = 4`).
    Error = 4,
}

impl LibvlcLogLevel {
    /// Returns the numeric C enum value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns a short human-readable label for log formatting.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Notice => "notice",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

impl TryFrom<i32> for LibvlcLogLevel {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, VlcError> {
        match value {
            0 => Ok(Self::Debug),
            2 => Ok(Self::Notice),
            3 => Ok(Self::Warning),
            4 => Ok(LibvlcLogLevel::Error),
            other => Err(VlcError::InvalidArg(format!(
                "unknown libvlc_log_level: {other}"
            ))),
        }
    }
}

impl fmt::Display for LibvlcLogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Meta-information and debug context for a log message (`libvlc_log_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcLogContext {
    /// Name of the VLC module emitting the message (`None` if unknown).
    pub module: Option<String>,
    /// Source code file name (`None` if unknown).
    pub file: Option<String>,
    /// Source code line number (`0` if unknown).
    pub line: u32,
    /// Type name of the VLC object emitting the message (defaults to `"generic"`).
    pub object_name: String,
    /// Optional object header (e.g., used to distinguish VLM inputs).
    pub header: Option<String>,
    /// Temporarily-unique object identifier (`0` if not associated with any object).
    pub object_id: usize,
}

impl Default for LibvlcLogContext {
    fn default() -> Self {
        Self {
            module: None,
            file: None,
            line: 0,
            object_name: "generic".to_string(),
            header: None,
            object_id: 0,
        }
    }
}

impl LibvlcLogContext {
    /// Creates a new log context with `"generic"` object name and unknown debug info.
    pub fn new() -> Self {
        Self::default()
    }

    /// Retrieves self-debug information: `(module, file, line)` (`libvlc_log_get_context`).
    pub fn get_context(&self) -> (Option<&str>, Option<&str>, u32) {
        (self.module.as_deref(), self.file.as_deref(), self.line)
    }

    /// Retrieves object meta-information: `(object_name, header, id)` (`libvlc_log_get_object`).
    pub fn get_object(&self) -> (&str, Option<&str>, usize) {
        (
            if self.object_name.is_empty() {
                "generic"
            } else {
                self.object_name.as_str()
            },
            self.header.as_deref(),
            self.object_id,
        )
    }
}

/// Gets log message debug info (`libvlc_log_get_context`).
pub fn libvlc_log_get_context(ctx: &LibvlcLogContext) -> (Option<&str>, Option<&str>, u32) {
    ctx.get_context()
}

/// Gets log message object info (`libvlc_log_get_object`).
pub fn libvlc_log_get_object(ctx: &LibvlcLogContext) -> (&str, Option<&str>, usize) {
    ctx.get_object()
}

/// Callback prototype for LibVLC log message handlers (`libvlc_log_cb`).
pub type LibvlcLogCb =
    Arc<dyn Fn(LibvlcLogLevel, &LibvlcLogContext, &str) + Send + Sync + 'static>;

enum LogSink {
    None,
    Callback(LibvlcLogCb),
    Writer(Box<dyn Write + Send>),
}

// -----------------------------------------------------------------------------
// Application & HTTP Bearer Token Metadata
// -----------------------------------------------------------------------------

/// Human-readable application name and HTTP User-Agent string.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibvlcUserAgent {
    pub name: String,
    pub http: String,
}

/// Application identification metadata (`libvlc_set_app_id`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibvlcAppId {
    pub id: String,
    pub version: String,
    pub icon: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
struct HttpTokenKey {
    origin: String,
    realm: Option<String>,
    scope: Option<String>,
}

// -----------------------------------------------------------------------------
// Module Descriptions & Filter Lists
// -----------------------------------------------------------------------------

/// Description of a VLC module (`libvlc_module_description_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcModuleDescription {
    pub name: String,
    pub shortname: String,
    pub longname: String,
    pub help: Option<String>,
    pub help_html: Option<String>,
    pub next: Option<Box<LibvlcModuleDescription>>,
}

impl LibvlcModuleDescription {
    /// Creates a new module description node with no successor.
    pub fn new(
        name: impl Into<String>,
        shortname: impl Into<String>,
        longname: impl Into<String>,
        help: Option<String>,
        help_html: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            shortname: shortname.into(),
            longname: longname.into(),
            help,
            help_html,
            next: None,
        }
    }

    /// Converts a slice/vector of flat descriptions into a linked list matching
    /// `libvlc_module_description_t`.
    pub fn from_vec(items: Vec<Self>) -> Option<Box<Self>> {
        let mut head: Option<Box<Self>> = None;
        for mut item in items.into_iter().rev() {
            item.next = head;
            head = Some(Box::new(item));
        }
        head
    }

    /// Iterates over the linked list starting at `self`.
    pub fn iter(&self) -> LibvlcModuleDescriptionIter<'_> {
        LibvlcModuleDescriptionIter { cur: Some(self) }
    }
}

/// Borrowing iterator over a `LibvlcModuleDescription` linked list.
pub struct LibvlcModuleDescriptionIter<'a> {
    cur: Option<&'a LibvlcModuleDescription>,
}

impl<'a> Iterator for LibvlcModuleDescriptionIter<'a> {
    type Item = &'a LibvlcModuleDescription;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.cur?;
        self.cur = node.next.as_deref();
        Some(node)
    }
}

/// Releases a list of module descriptions (`libvlc_module_description_list_release`).
pub fn libvlc_module_description_list_release(list: Option<Box<LibvlcModuleDescription>>) {
    let mut cur = list;
    while let Some(mut node) = cur {
        cur = node.next.take();
    }
}

// -----------------------------------------------------------------------------
// LibVLC Instance (`libvlc_instance_t`)
// -----------------------------------------------------------------------------

/// Core LibVLC instance (`libvlc_instance_t`).
pub struct LibvlcInstance {
    args: Vec<String>,
    user_agent: RwLock<Option<LibvlcUserAgent>>,
    app_id: RwLock<Option<LibvlcAppId>>,
    http_tokens: RwLock<HashMap<HttpTokenKey, String>>,
    log_sink: Mutex<LogSink>,
    audio_filters: RwLock<Vec<LibvlcModuleDescription>>,
    video_filters: RwLock<Vec<LibvlcModuleDescription>>,
}

impl fmt::Debug for LibvlcInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcInstance")
            .field("args", &self.args)
            .finish_non_exhaustive()
    }
}

fn default_audio_filters() -> Vec<LibvlcModuleDescription> {
    vec![
        LibvlcModuleDescription::new(
            "equalizer",
            "Equalizer",
            "Equalizer with 10 bands",
            Some("10-band graphic audio equalizer".to_string()),
            None,
        ),
        LibvlcModuleDescription::new(
            "compressor",
            "Compressor",
            "Dynamic range compressor",
            Some("Audio dynamic range compressor".to_string()),
            None,
        ),
        LibvlcModuleDescription::new(
            "normvol",
            "Volume normalizer",
            "Volume normalizer",
            Some("Keeps audio loudness within a target envelope".to_string()),
            None,
        ),
    ]
}

fn default_video_filters() -> Vec<LibvlcModuleDescription> {
    vec![
        LibvlcModuleDescription::new(
            "adjust",
            "Image adjust",
            "Image properties filter",
            Some("Adjusts brightness, contrast, hue, saturation, and gamma".to_string()),
            None,
        ),
        LibvlcModuleDescription::new(
            "deinterlace",
            "Deinterlace",
            "Deinterlacing video filter",
            Some("Converts interlaced video frames into progressive frames".to_string()),
            None,
        ),
        LibvlcModuleDescription::new(
            "transform",
            "Transform",
            "Video transformation filter",
            Some("Rotates or flips video frames".to_string()),
            None,
        ),
    ]
}

impl LibvlcInstance {
    /// Creates and initializes a new `LibvlcInstance` (`libvlc_new`).
    pub fn new(args: &[&str]) -> VlcResult<Arc<Self>> {
        let mut owned_args = Vec::with_capacity(args.len());
        for (idx, &arg) in args.iter().enumerate() {
            if arg.is_empty() || arg.contains('\0') {
                let msg = format!("invalid libvlc argument at index {idx}");
                libvlc_printerr(msg.clone());
                return Err(VlcError::InvalidArg(msg));
            }
            owned_args.push(arg.to_string());
        }

        Ok(Arc::new(Self {
            args: owned_args,
            user_agent: RwLock::new(None),
            app_id: RwLock::new(None),
            http_tokens: RwLock::new(HashMap::new()),
            log_sink: Mutex::new(LogSink::None),
            audio_filters: RwLock::new(default_audio_filters()),
            video_filters: RwLock::new(default_video_filters()),
        }))
    }

    /// Returns the arguments passed at initialization.
    pub fn args(&self) -> &[String] {
        &self.args
    }

    /// Returns the current reference count of an `Arc<LibvlcInstance>`.
    pub fn ref_count(instance: &Arc<Self>) -> usize {
        Arc::strong_count(instance)
    }

    /// Sets the application name and HTTP User-Agent string (`libvlc_set_user_agent`).
    pub fn set_user_agent(&self, name: &str, http: &str) {
        if let Ok(mut guard) = self.user_agent.write() {
            *guard = Some(LibvlcUserAgent {
                name: name.to_string(),
                http: http.to_string(),
            });
        }
    }

    /// Returns the configured user-agent metadata, if set.
    pub fn user_agent(&self) -> Option<LibvlcUserAgent> {
        self.user_agent.read().ok().and_then(|g| g.clone())
    }

    /// Sets application meta-information (`libvlc_set_app_id`).
    pub fn set_app_id(&self, id: &str, version: &str, icon: &str) {
        if let Ok(mut guard) = self.app_id.write() {
            *guard = Some(LibvlcAppId {
                id: id.to_string(),
                version: version.to_string(),
                icon: icon.to_string(),
            });
        }
    }

    /// Returns the configured application ID metadata, if set.
    pub fn app_id(&self) -> Option<LibvlcAppId> {
        self.app_id.read().ok().and_then(|g| g.clone())
    }

    /// Adds or removes an HTTP bearer token for `origin` (`libvlc_add_http_auth_token`).
    ///
    /// Matches upstream replacement rules:
    /// - Replaces, scope by scope, any token previously added for the same
    ///   `origin` and `realm`.
    /// - `realm = None` matches any existing realm for `origin`.
    /// - Empty `scopes` matches any existing scope for matching `(origin, realm)`.
    /// - A `token` of `None` removes all matching tokens without inserting new ones.
    pub fn add_http_auth_token(
        &self,
        origin: &str,
        realm: Option<&str>,
        scopes: &[&str],
        token: Option<&str>,
    ) -> VlcResult<()> {
        if origin.trim().is_empty() || origin.contains('\0') {
            let msg = "HTTP auth token origin must be a non-empty URL".to_string();
            libvlc_printerr(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        }
        if realm.is_some_and(|r| r.contains('\0')) {
            let msg = "HTTP auth token realm must not contain NUL".to_string();
            libvlc_printerr(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        }
        for &scope in scopes {
            if scope.is_empty() || scope.contains('\0') {
                let msg = "HTTP auth token scopes must be non-empty".to_string();
                libvlc_printerr(msg.clone());
                return Err(VlcError::InvalidArg(msg));
            }
        }
        if token.is_some_and(|t| t.contains('\0')) {
            let msg = "HTTP auth token must not contain NUL".to_string();
            libvlc_printerr(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        }

        let mut map = self
            .http_tokens
            .write()
            .map_err(|_| VlcError::Generic("http token lock poisoned".to_string()))?;

        map.retain(|k, _| {
            if k.origin != origin {
                return true;
            }
            let realm_matches = match realm {
                None => true,
                Some(r) => k.realm.as_deref() == Some(r),
            };
            if !realm_matches {
                return true;
            }
            if scopes.is_empty() {
                // Empty scope list matches any scope.
                false
            } else {
                // Remove entries whose exact scope matches any requested scope.
                !matches!(k.scope.as_deref(), Some(existing_scope) if scopes.contains(&existing_scope))
            }
        });

        if let Some(tok) = token {
            let realm_owned = realm.map(str::to_string);
            if scopes.is_empty() {
                map.insert(
                    HttpTokenKey {
                        origin: origin.to_string(),
                        realm: realm_owned,
                        scope: None,
                    },
                    tok.to_string(),
                );
            } else {
                for &scope in scopes {
                    map.insert(
                        HttpTokenKey {
                            origin: origin.to_string(),
                            realm: realm_owned.clone(),
                            scope: Some(scope.to_string()),
                        },
                        tok.to_string(),
                    );
                }
            }
        }

        Ok(())
    }

    /// Resolves the best-matching bearer token for `(origin, realm, scope)`.
    pub fn get_http_auth_token(
        &self,
        origin: &str,
        realm: Option<&str>,
        scope: Option<&str>,
    ) -> Option<String> {
        let map = self.http_tokens.read().ok()?;
        let candidates = [
            (realm.map(str::to_string), scope.map(str::to_string)),
            (realm.map(str::to_string), None),
            (None, scope.map(str::to_string)),
            (None, None),
        ];
        for (r, s) in candidates {
            let key = HttpTokenKey {
                origin: origin.to_string(),
                realm: r,
                scope: s,
            };
            if let Some(tok) = map.get(&key) {
                return Some(tok.clone());
            }
        }
        None
    }

    /// Unsets the logging callback or file sink (`libvlc_log_unset`).
    pub fn log_unset(&self) {
        if let Ok(mut sink) = self.log_sink.lock() {
            *sink = LogSink::None;
        }
    }

    /// Sets the logging callback (`libvlc_log_set`).
    pub fn log_set(&self, cb: LibvlcLogCb) {
        if let Ok(mut sink) = self.log_sink.lock() {
            *sink = LogSink::Callback(cb);
        }
    }

    /// Sets up logging to any `Write + Send` stream (`libvlc_log_set_file`).
    pub fn log_set_file<W: Write + Send + 'static>(&self, writer: W) {
        if let Ok(mut sink) = self.log_sink.lock() {
            *sink = LogSink::Writer(Box::new(writer));
        }
    }

    /// Emits a log message through the instance's active logging sink.
    pub fn log_message(&self, level: LibvlcLogLevel, ctx: &LibvlcLogContext, message: &str) {
        if let Ok(mut sink) = self.log_sink.lock() {
            match &mut *sink {
                LogSink::None => {}
                LogSink::Callback(cb) => {
                    cb(level, ctx, message);
                }
                LogSink::Writer(w) => {
                    let module = ctx.module.as_deref().unwrap_or("main");
                    let (obj_name, header, obj_id) = ctx.get_object();
                    let _ = match header {
                        Some(h) => writeln!(
                            w,
                            "[{obj_id:08x}] {obj_name} ({h}) {module} {level}: {message}"
                        ),
                        None => {
                            writeln!(w, "[{obj_id:08x}] {obj_name} {module} {level}: {message}")
                        }
                    };
                    let _ = w.flush();
                }
            }
        }
    }

    /// Registers an additional audio filter description for `libvlc_audio_filter_list_get`.
    pub fn register_audio_filter(&self, desc: LibvlcModuleDescription) {
        if let Ok(mut guard) = self.audio_filters.write() {
            guard.push(desc);
        }
    }

    /// Registers an additional video filter description for `libvlc_video_filter_list_get`.
    pub fn register_video_filter(&self, desc: LibvlcModuleDescription) {
        if let Ok(mut guard) = self.video_filters.write() {
            guard.push(desc);
        }
    }

    /// Returns a linked list of available audio filters (`libvlc_audio_filter_list_get`).
    pub fn audio_filter_list_get(&self) -> Option<Box<LibvlcModuleDescription>> {
        let guard = self.audio_filters.read().ok()?;
        LibvlcModuleDescription::from_vec(guard.clone())
    }

    /// Returns a linked list of available video filters (`libvlc_video_filter_list_get`).
    pub fn video_filter_list_get(&self) -> Option<Box<LibvlcModuleDescription>> {
        let guard = self.video_filters.read().ok()?;
        LibvlcModuleDescription::from_vec(guard.clone())
    }
}

// -----------------------------------------------------------------------------
// Free-Function C API Surface Mirrors
// -----------------------------------------------------------------------------

/// Creates and initializes a `LibvlcInstance` (`libvlc_new`).
pub fn libvlc_new(args: &[&str]) -> VlcResult<Arc<LibvlcInstance>> {
    LibvlcInstance::new(args)
}

/// Decrements the reference count of a `LibvlcInstance` and drops it if zero (`libvlc_release`).
pub fn libvlc_release(instance: Arc<LibvlcInstance>) {
    drop(instance);
}

/// Increments the reference count of a `LibvlcInstance` (`libvlc_retain`).
pub fn libvlc_retain(instance: &Arc<LibvlcInstance>) -> Arc<LibvlcInstance> {
    Arc::clone(instance)
}

/// Returns the ABI version integer (`libvlc_abi_version`).
pub const fn libvlc_abi_version() -> i32 {
    LIBVLC_ABI_VERSION_INT
}

/// Sets the application name and HTTP User-Agent (`libvlc_set_user_agent`).
pub fn libvlc_set_user_agent(instance: &LibvlcInstance, name: &str, http: &str) {
    instance.set_user_agent(name, http);
}

/// Sets application meta-information (`libvlc_set_app_id`).
pub fn libvlc_set_app_id(instance: &LibvlcInstance, id: &str, version: &str, icon: &str) {
    instance.set_app_id(id, version, icon);
}

/// Adds or removes an HTTP bearer token for an origin (`libvlc_add_http_auth_token`).
pub fn libvlc_add_http_auth_token(
    instance: &LibvlcInstance,
    origin: &str,
    realm: Option<&str>,
    scopes: &[&str],
    token: Option<&str>,
) -> VlcResult<()> {
    instance.add_http_auth_token(origin, realm, scopes, token)
}

/// Retrieves the LibVLC version string (`libvlc_get_version`).
pub const fn libvlc_get_version() -> &'static str {
    LIBVLC_VERSION_STRING
}

/// Retrieves the LibVLC compiler version string (`libvlc_get_compiler`).
pub const fn libvlc_get_compiler() -> &'static str {
    LIBVLC_COMPILER_STRING
}

/// Retrieves the LibVLC changeset string (`libvlc_get_changeset`).
pub const fn libvlc_get_changeset() -> &'static str {
    LIBVLC_CHANGESET_STRING
}

/// Drops a heap allocation returned by LibVLC (`libvlc_free`).
pub fn libvlc_free<T>(val: T) {
    drop(val);
}

/// Unsets the logging callback (`libvlc_log_unset`).
pub fn libvlc_log_unset(instance: &LibvlcInstance) {
    instance.log_unset();
}

/// Sets the logging callback (`libvlc_log_set`).
pub fn libvlc_log_set(instance: &LibvlcInstance, cb: LibvlcLogCb) {
    instance.log_set(cb);
}

/// Sets up logging to a writable stream (`libvlc_log_set_file`).
pub fn libvlc_log_set_file<W: Write + Send + 'static>(instance: &LibvlcInstance, writer: W) {
    instance.log_set_file(writer);
}

/// Returns a list of available audio filters (`libvlc_audio_filter_list_get`).
pub fn libvlc_audio_filter_list_get(
    instance: &LibvlcInstance,
) -> Option<Box<LibvlcModuleDescription>> {
    instance.audio_filter_list_get()
}

/// Returns a list of available video filters (`libvlc_video_filter_list_get`).
pub fn libvlc_video_filter_list_get(
    instance: &LibvlcInstance,
) -> Option<Box<LibvlcModuleDescription>> {
    instance.video_filter_list_get()
}

// -----------------------------------------------------------------------------
// Monotonic Clock & Delay (`libvlc_clock`, `libvlc_delay`)
// -----------------------------------------------------------------------------

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns the current monotonic LibVLC time in microseconds (`libvlc_clock`).
///
/// Anchored to an arbitrary process-consistent monotonic epoch starting at
/// `VLC_TICK_0` (1 microsecond) so returned timestamps are always valid
/// (`!= VLC_TICK_INVALID`) and monotonically non-decreasing.
pub fn libvlc_clock() -> LibvlcTime {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let micros = epoch.elapsed().as_micros();
    let clamped = micros.min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0 + clamped
}

/// Returns the delay (in microseconds) until `pts` (`libvlc_delay`).
///
/// Negative if `pts` is in the past, positive if `pts` is in the future.
pub fn libvlc_delay(pts: LibvlcTime) -> LibvlcTime {
    pts.saturating_sub(libvlc_clock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_local_error_lifecycle() {
        libvlc_clearerr();
        assert_eq!(libvlc_errmsg(), None);

        let err = libvlc_printerr("decoder open failed");
        assert_eq!(err, "decoder open failed");
        assert_eq!(libvlc_errmsg().as_deref(), Some("decoder open failed"));

        let err2 = libvlc_printerr_fmt(format_args!("code={}", -1));
        assert_eq!(err2, "code=-1");
        assert_eq!(libvlc_errmsg().as_deref(), Some("code=-1"));

        libvlc_clearerr();
        assert_eq!(libvlc_errmsg(), None);
    }

    #[test]
    fn abi_version_pack_unpack_and_metadata() {
        let ver = LibvlcAbiVersion::from_raw(libvlc_abi_version());
        assert_eq!(ver.vlc_major, 4);
        assert_eq!(ver.to_raw(), LIBVLC_ABI_VERSION_INT);

        let custom = LibvlcAbiVersion {
            vlc_major: 4,
            abi_major: 12,
            abi_minor: 3,
            abi_micro: 7,
        };
        assert_eq!(LibvlcAbiVersion::from_raw(custom.to_raw()), custom);
        assert!(!libvlc_get_version().is_empty());
        assert!(!libvlc_get_compiler().is_empty());
        assert!(!libvlc_get_changeset().is_empty());
    }

    #[test]
    fn instance_lifecycle_and_http_token_replacement() {
        assert!(libvlc_new(&[""]).is_err());

        let inst = libvlc_new(&["--no-video"]).expect("valid instance");
        let retained = libvlc_retain(&inst);
        assert_eq!(LibvlcInstance::ref_count(&inst), 2);
        libvlc_release(retained);
        assert_eq!(LibvlcInstance::ref_count(&inst), 1);

        libvlc_set_user_agent(&inst, "MediaStrike 1.0", "MediaStrike/1.0");
        libvlc_set_app_id(&inst, "org.mediastrike.app", "1.0.0", "mediastrike");
        assert_eq!(
            inst.user_agent().as_ref().map(|u| u.http.as_str()),
            Some("MediaStrike/1.0")
        );
        assert_eq!(
            inst.app_id().as_ref().map(|a| a.id.as_str()),
            Some("org.mediastrike.app")
        );

        let origin = "https://api.example.com:8443";
        libvlc_add_http_auth_token(&inst, origin, Some("media"), &["read", "write"], Some("tok1"))
            .unwrap();
        assert_eq!(
            inst.get_http_auth_token(origin, Some("media"), Some("read"))
                .as_deref(),
            Some("tok1")
        );

        // Replace only "read" scope in same realm
        libvlc_add_http_auth_token(&inst, origin, Some("media"), &["read"], Some("tok2")).unwrap();
        assert_eq!(
            inst.get_http_auth_token(origin, Some("media"), Some("read"))
                .as_deref(),
            Some("tok2")
        );
        assert_eq!(
            inst.get_http_auth_token(origin, Some("media"), Some("write"))
                .as_deref(),
            Some("tok1")
        );

        // NULL realm + empty scopes removes all tokens for the origin
        libvlc_add_http_auth_token(&inst, origin, None, &[], None).unwrap();
        assert_eq!(
            inst.get_http_auth_token(origin, Some("media"), Some("write")),
            None
        );
    }

    #[test]
    fn logging_callback_and_writer_sink() {
        let inst = libvlc_new(&[]).unwrap();
        let captured = Arc::new(Mutex::new(Vec::new()));
        let captured_clone = Arc::clone(&captured);

        libvlc_log_set(
            &inst,
            Arc::new(move |level, ctx, msg| {
                let (module, file, line) = libvlc_log_get_context(ctx);
                let (obj, header, id) = libvlc_log_get_object(ctx);
                captured_clone.lock().unwrap().push(format!(
                    "{level:?}:{module:?}:{file:?}:{line}:{obj}:{header:?}:{id}:{msg}"
                ));
            }),
        );

        let ctx = LibvlcLogContext {
            module: Some("demux".to_string()),
            file: Some("mp4.rs".to_string()),
            line: 42,
            object_name: "demuxer".to_string(),
            header: Some("track0".to_string()),
            object_id: 99,
        };
        inst.log_message(LibvlcLogLevel::Notice, &ctx, "opened stream");
        assert_eq!(captured.lock().unwrap().len(), 1);
        assert!(captured.lock().unwrap()[0].contains("opened stream"));

        // Switch to writer sink and verify log_unset clears output
        let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
        struct SharedBuf(Arc<Mutex<Vec<u8>>>);
        impl Write for SharedBuf {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        libvlc_log_set_file(&inst, SharedBuf(Arc::clone(&buf)));
        inst.log_message(LibvlcLogLevel::Warning, &LibvlcLogContext::default(), "hello");
        let logged = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("generic main warning: hello"));

        libvlc_log_unset(&inst);
        inst.log_message(LibvlcLogLevel::Error, &LibvlcLogContext::default(), "ignored");
        assert_eq!(
            String::from_utf8(buf.lock().unwrap().clone()).unwrap(),
            logged
        );
    }

    #[test]
    fn log_level_try_from_and_display() {
        assert_eq!(LibvlcLogLevel::try_from(0).unwrap(), LibvlcLogLevel::Debug);
        assert_eq!(LibvlcLogLevel::try_from(2).unwrap(), LibvlcLogLevel::Notice);
        assert_eq!(LibvlcLogLevel::try_from(3).unwrap(), LibvlcLogLevel::Warning);
        assert_eq!(LibvlcLogLevel::try_from(4).unwrap(), LibvlcLogLevel::Error);
        assert_eq!(LibvlcLogLevel::Error.as_raw(), 4);
        assert_eq!(LibvlcLogLevel::Error.to_string(), "error");
        assert!(matches!(
            LibvlcLogLevel::try_from(1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            LibvlcLogLevel::try_from(-1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn filter_lists_and_monotonic_clock() {
        let inst = libvlc_new(&[]).unwrap();
        let audio_list = libvlc_audio_filter_list_get(&inst).expect("audio filters");
        let names: Vec<&str> = audio_list.iter().map(|m| m.name.as_str()).collect();
        assert!(names.contains(&"equalizer"));
        libvlc_module_description_list_release(Some(audio_list));

        let video_list = libvlc_video_filter_list_get(&inst).expect("video filters");
        let vnames: Vec<&str> = video_list.iter().map(|m| m.name.as_str()).collect();
        assert!(vnames.contains(&"deinterlace"));
        libvlc_module_description_list_release(Some(video_list));

        let t1 = libvlc_clock();
        let t2 = libvlc_clock();
        assert!(t1 >= VLC_TICK_0);
        assert!(t2 >= t1);
        assert!(libvlc_delay(t2 + vlc_tick_from_sec(1)) > 0);
        assert!(libvlc_delay(0) < 0);
    }
}
