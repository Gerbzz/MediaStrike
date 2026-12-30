//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/LazyPreparser.h`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright © 2025 Videolabs, VideoLAN and VLC authors
//! Upstream author: Gabriel Lafond Thenaille <gabriel@videolabs.io>
//!
//! Provides `LazyPreparser`, a thread-safe lazy initializer that defers
//! creating a `VlcPreparser` (`vlc_preparser_t`) until the first call to
//! `LazyPreparser::instance()`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Preparser task flags mirrored from `include/vlc_preparser.h`.
pub const VLC_PREPARSER_TYPE_PARSE: i32 = 0x01;
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: i32 = 0x02;
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: i32 = 0x04;
pub const VLC_PREPARSER_TYPE_THUMBNAIL: i32 = 0x08;
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: i32 = 0x10;
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: i32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

pub const VLC_PREPARSER_OPTION_INTERACT: i32 = 0x1000;
pub const VLC_PREPARSER_OPTION_SUBITEMS: i32 = 0x2000;

const VLC_PREPARSER_KNOWN_FLAGS: i32 = VLC_PREPARSER_TYPE_PARSE
    | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
    | VLC_PREPARSER_TYPE_FETCHMETA_NET
    | VLC_PREPARSER_TYPE_THUMBNAIL
    | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES
    | VLC_PREPARSER_OPTION_INTERACT
    | VLC_PREPARSER_OPTION_SUBITEMS;

/// Log message emitted when `vlc_preparser_t` creation succeeds.
pub const MSG_PREPARSER_CREATED: &str = "LazyPreparser: vlc_preparser_t created!";

/// Log message emitted when `vlc_preparser_t` creation fails.
pub const MSG_PREPARSER_CREATE_FAILED: &str =
    "LazyPreparser: Failed to instantiate a vlc_preparser_t!";

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

/// Log severity corresponding to VLC's `msg_Dbg` / `msg_Warn` / `msg_Info` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MsgLevel {
    Dbg,
    Info,
    Warn,
    Err,
}

/// Structured log message emitted against a `VlcObjectHandle`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PreparserLogEntry {
    pub level: MsgLevel,
    pub object_id: u64,
    pub object_name: String,
    pub message: String,
}

/// Safe non-null handle representing a parent `vlc_object_t *`.
#[derive(Debug, Clone)]
pub struct VlcObjectHandle {
    id: u64,
    name: String,
    logs: Arc<Mutex<Vec<PreparserLogEntry>>>,
}

impl VlcObjectHandle {
    /// Creates a new named VLC object handle with an attached log buffer.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed),
            name: name.into(),
            logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Returns the unique object identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the object name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Records a debug message (`msg_Dbg`).
    pub fn msg_dbg(&self, message: impl Into<String>) {
        self.push_log(MsgLevel::Dbg, message.into());
    }

    /// Records a warning message (`msg_Warn`).
    pub fn msg_warn(&self, message: impl Into<String>) {
        self.push_log(MsgLevel::Warn, message.into());
    }

    /// Returns a snapshot of all log entries emitted for this object.
    pub fn logs(&self) -> Vec<PreparserLogEntry> {
        self.logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn push_log(&self, level: MsgLevel, message: String) {
        let mut guard = self.logs.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(PreparserLogEntry {
            level,
            object_id: self.id,
            object_name: self.name.clone(),
            message,
        });
    }
}

/// Preparser creation configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPreparserCfg {
    /// Bitwise OR of `VLC_PREPARSER_TYPE_*` and `VLC_PREPARSER_OPTION_*` flags.
    pub types: i32,
    /// Maximum parser worker threads (`0` selects the default of `1` thread).
    pub max_parser_threads: u32,
    /// Maximum thumbnailer worker threads (`0` selects the default of `1` thread).
    pub max_thumbnailer_threads: u32,
    /// Timeout for preparser/thumbnailer requests (`0` / `VLC_TICK_INVALID` for unlimited).
    pub timeout: VlcTick,
    /// Whether the preparser uses an external process.
    pub external_process: bool,
}

impl Default for VlcPreparserCfg {
    fn default() -> Self {
        Self {
            types: 0,
            max_parser_threads: 0,
            max_thumbnailer_threads: 0,
            timeout: VLC_TICK_INVALID,
            external_process: false,
        }
    }
}

impl VlcPreparserCfg {
    /// Effective parser thread count (`0` maps to `1` per `vlc_preparser.h`).
    pub const fn effective_parser_threads(&self) -> u32 {
        if self.max_parser_threads == 0 {
            1
        } else {
            self.max_parser_threads
        }
    }

    /// Effective thumbnailer thread count (`0` maps to `1` per `vlc_preparser.h`).
    pub const fn effective_thumbnailer_threads(&self) -> u32 {
        if self.max_thumbnailer_threads == 0 {
            1
        } else {
            self.max_thumbnailer_threads
        }
    }

    /// Returns `true` if all bits in `flag` are enabled in `self.types`.
    pub const fn has_type(&self, flag: i32) -> bool {
        (self.types & flag) == flag
    }

    /// Validates configuration fields before preparser creation.
    pub fn validate(&self) -> VlcResult<()> {
        if self.timeout < 0 {
            return Err(VlcError::InvalidArg(
                "preparser timeout must not be negative".to_string(),
            ));
        }
        if (self.types & !VLC_PREPARSER_KNOWN_FLAGS) != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unknown preparser type flags: 0x{:x}",
                self.types & !VLC_PREPARSER_KNOWN_FLAGS
            )));
        }
        Ok(())
    }
}

type DeleteHook = Arc<dyn Fn(&VlcObjectHandle, &VlcPreparserCfg) + Send + Sync>;

/// Safe Rust representation of `vlc_preparser_t`.
pub struct VlcPreparser {
    object: VlcObjectHandle,
    cfg: VlcPreparserCfg,
    on_delete: Option<DeleteHook>,
}

impl std::fmt::Debug for VlcPreparser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcPreparser")
            .field("object_id", &self.object.id())
            .field("object_name", &self.object.name())
            .field("cfg", &self.cfg)
            .finish()
    }
}

impl VlcPreparser {
    /// Creates a new `VlcPreparser` with an optional deletion callback
    /// mirroring `vlc_preparser_Delete`.
    pub fn with_delete_hook<F>(
        object: VlcObjectHandle,
        cfg: VlcPreparserCfg,
        on_delete: Option<F>,
    ) -> VlcResult<Self>
    where
        F: Fn(&VlcObjectHandle, &VlcPreparserCfg) + Send + Sync + 'static,
    {
        cfg.validate()?;
        Ok(Self {
            object,
            cfg,
            on_delete: on_delete.map(|f| Arc::new(f) as DeleteHook),
        })
    }

    /// Returns the parent object handle.
    pub fn object(&self) -> &VlcObjectHandle {
        &self.object
    }

    /// Returns the configuration used to instantiate this preparser.
    pub fn config(&self) -> &VlcPreparserCfg {
        &self.cfg
    }
}

impl Drop for VlcPreparser {
    fn drop(&mut self) {
        if let Some(hook) = &self.on_delete {
            hook(&self.object, &self.cfg);
        }
    }
}

/// Default `vlc_preparser_New` equivalent used by `LazyPreparser`.
pub fn vlc_preparser_new(
    obj: &VlcObjectHandle,
    cfg: &VlcPreparserCfg,
) -> Option<Arc<VlcPreparser>> {
    if cfg.validate().is_err() {
        return None;
    }
    Some(Arc::new(VlcPreparser {
        object: obj.clone(),
        cfg: *cfg,
        on_delete: None,
    }))
}

/// Default `vlc_preparser_Delete` equivalent releasing a `VlcPreparser` handle.
pub fn vlc_preparser_delete(preparser: Arc<VlcPreparser>) {
    drop(preparser);
}

type PreparserFactory =
    Box<dyn Fn(&VlcObjectHandle, &VlcPreparserCfg) -> Option<Arc<VlcPreparser>> + Send + Sync>;

/// Lazily creates a `VlcPreparser` on the first `instance()` request.
///
/// Mirrors the C++ `LazyPreparser` class from `modules/misc/medialibrary/LazyPreparser.h`:
/// - Protects initialization and lookup with an internal `Mutex`.
/// - `get()` returns the existing preparser if already instantiated, without creating one.
/// - `instance()` creates the preparser on first call and logs either
///   `MSG_PREPARSER_CREATED` (`Dbg`) or `MSG_PREPARSER_CREATE_FAILED` (`Warn`).
/// - Dropping `LazyPreparser` releases its owned preparser reference (`vlc_preparser_Delete`).
pub struct LazyPreparser {
    preparser: Mutex<Option<Arc<VlcPreparser>>>,
    obj: VlcObjectHandle,
    cfg: VlcPreparserCfg,
    factory: PreparserFactory,
}

impl std::fmt::Debug for LazyPreparser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let initialized = self
            .preparser
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some();
        f.debug_struct("LazyPreparser")
            .field("obj", &self.obj)
            .field("cfg", &self.cfg)
            .field("initialized", &initialized)
            .finish()
    }
}

impl LazyPreparser {
    /// Constructs a new `LazyPreparser` with the standard `vlc_preparser_new` factory.
    pub fn new(obj: VlcObjectHandle, cfg: VlcPreparserCfg) -> Self {
        Self::with_factory(obj, cfg, vlc_preparser_new)
    }

    /// Checked constructor mirroring `assert(obj != NULL)` without panicking.
    pub fn try_new(obj: Option<VlcObjectHandle>, cfg: VlcPreparserCfg) -> VlcResult<Self> {
        let obj = obj.ok_or(VlcError::NoObj)?;
        Ok(Self::new(obj, cfg))
    }

    /// Constructs a `LazyPreparser` with a custom instantiation factory.
    pub fn with_factory<F>(obj: VlcObjectHandle, cfg: VlcPreparserCfg, factory: F) -> Self
    where
        F: Fn(&VlcObjectHandle, &VlcPreparserCfg) -> Option<Arc<VlcPreparser>>
            + Send
            + Sync
            + 'static,
    {
        Self {
            preparser: Mutex::new(None),
            obj,
            cfg,
            factory: Box::new(factory),
        }
    }

    /// Returns the preparser instance, creating it lazily on the first call.
    ///
    /// Returns `None` if instantiation fails, emitting `MSG_PREPARSER_CREATE_FAILED`
    /// as a warning on the associated `VlcObjectHandle`.
    pub fn instance(&self) -> Option<Arc<VlcPreparser>> {
        let mut guard = self.preparser.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.as_ref() {
            return Some(Arc::clone(existing));
        }

        let created = (self.factory)(&self.obj, &self.cfg);
        match created {
            Some(preparser) => {
                self.obj.msg_dbg(MSG_PREPARSER_CREATED);
                *guard = Some(Arc::clone(&preparser));
                Some(preparser)
            }
            None => {
                self.obj.msg_warn(MSG_PREPARSER_CREATE_FAILED);
                None
            }
        }
    }

    /// Returns the preparser if it has already been instantiated, or `None` otherwise.
    pub fn get(&self) -> Option<Arc<VlcPreparser>> {
        let guard = self.preparser.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map(Arc::clone)
    }

    /// Returns the parent VLC object handle.
    pub fn object(&self) -> &VlcObjectHandle {
        &self.obj
    }

    /// Returns the preparser configuration.
    pub fn config(&self) -> &VlcPreparserCfg {
        &self.cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn lazy_instantiation_defers_until_first_instance_call() {
        let obj = VlcObjectHandle::new("medialibrary");
        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_ALL,
            max_parser_threads: 0,
            max_thumbnailer_threads: 2,
            timeout: vlc_tick_from_sec(5),
            external_process: false,
        };
        let lazy = LazyPreparser::new(obj.clone(), cfg);

        assert!(lazy.get().is_none());
        assert!(obj.logs().is_empty());

        let first = lazy.instance().expect("preparser should instantiate");
        let second = lazy.instance().expect("second call should reuse instance");
        let current = lazy.get().expect("get should now return instance");

        assert!(Arc::ptr_eq(&first, &second));
        assert!(Arc::ptr_eq(&first, &current));
        assert_eq!(first.config(), &cfg);

        let logs = obj.logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].level, MsgLevel::Dbg);
        assert_eq!(logs[0].message, MSG_PREPARSER_CREATED);
    }

    #[test]
    fn failed_instantiation_logs_warning_and_leaves_empty() {
        let obj = VlcObjectHandle::new("medialibrary");
        let invalid_cfg = VlcPreparserCfg {
            timeout: -1,
            ..VlcPreparserCfg::default()
        };
        let lazy = LazyPreparser::new(obj.clone(), invalid_cfg);

        assert!(lazy.instance().is_none());
        assert!(lazy.get().is_none());

        let logs = obj.logs();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].level, MsgLevel::Warn);
        assert_eq!(logs[0].message, MSG_PREPARSER_CREATE_FAILED);
    }

    #[test]
    fn config_validation_and_null_object_handling() {
        assert_eq!(
            LazyPreparser::try_new(None, VlcPreparserCfg::default()).unwrap_err(),
            VlcError::NoObj
        );

        let cfg = VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_FETCHMETA_ALL | VLC_PREPARSER_OPTION_INTERACT,
            max_parser_threads: 0,
            max_thumbnailer_threads: 4,
            timeout: VLC_TICK_INVALID,
            external_process: true,
        };
        assert_eq!(cfg.effective_parser_threads(), 1);
        assert_eq!(cfg.effective_thumbnailer_threads(), 4);
        assert!(cfg.has_type(VLC_PREPARSER_TYPE_FETCHMETA_LOCAL));
        assert!(cfg.has_type(VLC_PREPARSER_TYPE_FETCHMETA_NET));
        assert!(cfg.validate().is_ok());

        let bad_flags = VlcPreparserCfg {
            types: 0x4000,
            ..VlcPreparserCfg::default()
        };
        assert!(matches!(bad_flags.validate(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn concurrent_instance_calls_create_once_and_drop_runs_deleter() {
        let obj = VlcObjectHandle::new("ml-concurrent");
        let created_count = Arc::new(AtomicUsize::new(0));
        let deleted_count = Arc::new(AtomicUsize::new(0));

        let created_clone = Arc::clone(&created_count);
        let deleted_clone = Arc::clone(&deleted_count);

        let lazy = Arc::new(LazyPreparser::with_factory(
            obj.clone(),
            VlcPreparserCfg::default(),
            move |o, c| {
                created_clone.fetch_add(1, Ordering::SeqCst);
                let del = Arc::clone(&deleted_clone);
                VlcPreparser::with_delete_hook(
                    o.clone(),
                    *c,
                    Some(move |_obj: &VlcObjectHandle, _cfg: &VlcPreparserCfg| {
                        del.fetch_add(1, Ordering::SeqCst);
                    }),
                )
                .ok()
                .map(Arc::new)
            },
        ));

        let mut handles = Vec::new();
        for _ in 0..4 {
            let l = Arc::clone(&lazy);
            handles.push(std::thread::spawn(move || l.instance().unwrap()));
        }

        let instances: Vec<Arc<VlcPreparser>> =
            handles.into_iter().map(|h| h.join().unwrap()).collect();

        assert_eq!(created_count.load(Ordering::SeqCst), 1);
        for inst in &instances[1..] {
            assert!(Arc::ptr_eq(&instances[0], inst));
        }
        assert_eq!(deleted_count.load(Ordering::SeqCst), 0);

        drop(instances);
        drop(lazy);
        assert_eq!(deleted_count.load(Ordering::SeqCst), 1);
    }
}
