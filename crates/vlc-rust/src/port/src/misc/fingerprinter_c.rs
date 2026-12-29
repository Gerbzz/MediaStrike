//! Pure-Rust port of `videolan/vlc` `src/misc/fingerprinter.c`
//! (with companion contract types from `include/vlc_fingerprinter.h`).
//!
//! Upstream copyright & license:
//! Copyright (C) 2012 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).
//!
//! Implements the audio fingerprinter lifecycle (`fingerprinter_Create` /
//! `fingerprinter_Destroy`), module binding against the `"fingerprinter"`
//! capability (e.g. AcoustID), and the `FingerprintRequest` / `FingerprinterThread`
//! request-enqueue, result-retrieval, and metadata-application interfaces.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// VLC object name passed to `vlc_custom_create(..., "fingerprinter")`.
pub const FINGERPRINTER_OBJECT_NAME: &str = "fingerprinter";

/// VLC module capability requested via `module_need(..., "fingerprinter", NULL, false)`.
pub const FINGERPRINTER_CAPABILITY: &str = "fingerprinter";

/// Diagnostic message emitted when `vlc_custom_create` fails.
pub const ERR_CREATE_FINGERPRINTER: &str = "unable to create fingerprinter";

/// Diagnostic message emitted when `module_need` finds no `"fingerprinter"` module.
pub const ERR_ACOUSTID_NOT_FOUND: &str = "AcoustID fingerprinter not found";

/// Minimal media item descriptor referenced by a [`FingerprintRequest`]
/// (corresponding to `input_item_t` in `vlc_fingerprinter.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintInputItem {
    /// Optional media URI or MRL.
    pub uri: Option<String>,
    /// Optional display name or title.
    pub name: Option<String>,
    /// Track metadata associated with the item.
    pub meta: VlcMeta,
}

impl FingerprintInputItem {
    /// Creates a new input item descriptor with an optional URI and name.
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            uri: Some(uri.into()),
            name,
            meta: VlcMeta::new(),
        }
    }
}

/// Fingerprint computation output and matched metadata candidates
/// (corresponding to the anonymous `results` struct in `fingerprint_request_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintResults {
    /// Encoded audio fingerprint string (`psz_fingerprint`), if computed.
    pub fingerprint: Option<String>,
    /// Candidate metadata records returned by the fingerprinter (`metas_array`).
    pub metas: Vec<VlcMeta>,
}

impl FingerprintResults {
    /// Creates an empty [`FingerprintResults`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of matched metadata candidate entries.
    pub fn meta_count(&self) -> usize {
        self.metas.len()
    }

    /// Retrieves a candidate metadata record by index.
    pub fn meta_at(&self, index: usize) -> Option<&VlcMeta> {
        self.metas.get(index)
    }

    /// Appends a candidate metadata record.
    pub fn push_meta(&mut self, meta: VlcMeta) {
        self.metas.push(meta);
    }
}

/// Request passed to a fingerprinter module (`fingerprint_request_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintRequest {
    /// Target input item (`p_item`).
    pub item: FingerprintInputItem,
    /// Track length hint in seconds, or `0` if unknown (`i_duration`).
    pub duration_sec: u32,
    /// Results populated by the fingerprinter module (`results`).
    pub results: FingerprintResults,
}

impl FingerprintRequest {
    /// Allocates and initializes a new request for `item` (`fingerprint_request_New`).
    pub fn new(item: FingerprintInputItem) -> Self {
        Self {
            item,
            duration_sec: 0,
            results: FingerprintResults::new(),
        }
    }

    /// Sets the track duration hint in seconds (`0` if unknown).
    pub fn with_duration_sec(mut self, duration_sec: u32) -> Self {
        self.duration_sec = duration_sec;
        self
    }

    /// Applies the candidate metadata at `result_id` onto `self.item.meta`.
    pub fn apply_result(&mut self, result_id: usize) -> VlcResult<()> {
        let candidate = self
            .results
            .metas
            .get(result_id)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "fingerprint result index {result_id} out of bounds (len={})",
                    self.results.metas.len()
                ))
            })?
            .clone();
        for (k, v) in candidate.fields {
            self.item.meta.set(k, v);
        }
        Ok(())
    }
}

/// Module descriptor metadata returned when a `"fingerprinter"` module is loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprinterModuleInfo {
    /// Module object/plugin name (e.g. `"fingerprinter"` or `"acoustid"`).
    pub name: String,
    /// Capability string (expected to match [`FINGERPRINTER_CAPABILITY`]).
    pub capability: String,
    /// Priority score used during module probing.
    pub score: i32,
}

impl FingerprinterModuleInfo {
    /// Constructs module metadata for a fingerprinter implementation.
    pub fn new(name: impl Into<String>, score: i32) -> Self {
        Self {
            name: name.into(),
            capability: FINGERPRINTER_CAPABILITY.to_string(),
            score,
        }
    }
}

/// Backend interface implemented by concrete fingerprinter modules
/// (`pf_enqueue`, `pf_getresults`, `pf_apply` + module open/close).
pub trait FingerprinterModule: Send {
    /// Returns metadata describing this loaded module.
    fn module_info(&self) -> &FingerprinterModuleInfo;

    /// Enqueues a fingerprint request (`pf_enqueue`).
    fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()>;

    /// Dequeues the next completed fingerprint request (`pf_getresults`), if ready.
    fn get_results(&mut self) -> Option<FingerprintRequest>;

    /// Applies result `result_id` to `request` (`pf_apply`).
    ///
    /// Defaults to copying metadata fields from `request.results.metas[result_id]`
    /// onto `request.item.meta`.
    fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
        request.apply_result(result_id)
    }

    /// Invoked on `module_unneed` before the fingerprinter object is deleted.
    fn close(&mut self) {}
}

/// Factory/registry entry capable of probing and opening a `"fingerprinter"` module
/// during [`fingerprinter_create`].
pub trait FingerprinterModuleProvider {
    /// Probes and opens a module matching `capability` and optional `name`.
    ///
    /// Returning `Ok(None)` indicates the module declined to load (analogous to
    /// `module_need` returning `NULL`).
    fn open_module(
        &mut self,
        object_name: &str,
        capability: &str,
        module_name: Option<&str>,
        strict: bool,
    ) -> VlcResult<Option<Box<dyn FingerprinterModule>>>;
}

/// Null module provider representing an environment with no `"fingerprinter"`
/// plugin available (causes [`fingerprinter_create`] to fail with
/// `ERR_ACOUSTID_NOT_FOUND`).
#[derive(Debug, Default, Copy, Clone)]
pub struct EmptyModuleProvider;

impl FingerprinterModuleProvider for EmptyModuleProvider {
    fn open_module(
        &mut self,
        _object_name: &str,
        _capability: &str,
        _module_name: Option<&str>,
        _strict: bool,
    ) -> VlcResult<Option<Box<dyn FingerprinterModule>>> {
        Ok(None)
    }
}

/// Parent context passed to [`fingerprinter_create`] (`vlc_object_t *p_this`),
/// capturing diagnostic logs and object-allocation eligibility.
#[derive(Debug, Clone)]
pub struct FingerprinterParentContext {
    /// Parent object name for diagnostics.
    pub object_name: String,
    /// Diagnostic messages logged via `msg_Err`.
    pub error_logs: Vec<String>,
    /// Test/simulation toggle to emulate `vlc_custom_create` returning `NULL`.
    pub allow_object_create: bool,
}

impl Default for FingerprinterParentContext {
    fn default() -> Self {
        Self::new("libvlc")
    }
}

impl FingerprinterParentContext {
    /// Creates a new parent object context.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            error_logs: Vec::new(),
            allow_object_create: true,
        }
    }

    /// Records an error message (`msg_Err`).
    pub fn log_err(&mut self, msg: impl Into<String>) {
        self.error_logs.push(msg.into());
    }
}

/// Active fingerprinter thread instance (`fingerprinter_thread_t`).
pub struct FingerprinterThread {
    /// Object name (`"fingerprinter"`).
    pub object_name: String,
    /// Loaded module handle (`p_module` + `p_sys`).
    module: Option<Box<dyn FingerprinterModule>>,
    /// Cached descriptor of the active module.
    module_info: FingerprinterModuleInfo,
    /// Whether `fingerprinter_destroy` has already released the module.
    destroyed: bool,
}

impl fmt::Debug for FingerprinterThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FingerprinterThread")
            .field("object_name", &self.object_name)
            .field("module_info", &self.module_info)
            .field("destroyed", &self.destroyed)
            .finish()
    }
}

impl FingerprinterThread {
    /// Returns the loaded module's descriptor.
    pub fn module_info(&self) -> &FingerprinterModuleInfo {
        &self.module_info
    }

    /// Returns `true` if a module is currently bound (`p_module != NULL`).
    pub fn has_module(&self) -> bool {
        self.module.is_some() && !self.destroyed
    }

    /// Enqueues a fingerprint request (`pf_enqueue`).
    pub fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
        let module = self
            .module
            .as_mut()
            .filter(|_| !self.destroyed)
            .ok_or_else(|| VlcError::NoObj)?;
        module.enqueue(request)
    }

    /// Retrieves the next completed fingerprint request (`pf_getresults`).
    pub fn get_results(&mut self) -> Option<FingerprintRequest> {
        if self.destroyed {
            return None;
        }
        self.module.as_mut()?.get_results()
    }

    /// Applies the candidate metadata at `result_id` to `request` (`pf_apply`).
    pub fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
        let module = self
            .module
            .as_mut()
            .filter(|_| !self.destroyed)
            .ok_or_else(|| VlcError::NoObj)?;
        module.apply(request, result_id)
    }
}

impl Drop for FingerprinterThread {
    fn drop(&mut self) {
        if !self.destroyed {
            if let Some(mut module) = self.module.take() {
                module.close();
            }
            self.destroyed = true;
        }
    }
}

/// Creates and initializes a [`FingerprinterThread`] (`fingerprinter_Create`).
///
/// Mirrors `src/misc/fingerprinter.c`:
/// 1. Allocates the `"fingerprinter"` custom object (`vlc_custom_create`).
/// 2. Probes `provider` via `module_need(..., "fingerprinter", NULL, false)`.
/// 3. On failure, deletes the partially created object and logs the exact
///    diagnostic message to `parent.error_logs`.
pub fn fingerprinter_create(
    parent: &mut FingerprinterParentContext,
    provider: &mut dyn FingerprinterModuleProvider,
) -> VlcResult<FingerprinterThread> {
    if !parent.allow_object_create {
        parent.log_err(ERR_CREATE_FINGERPRINTER);
        return Err(VlcError::NoMem);
    }

    let object_name = FINGERPRINTER_OBJECT_NAME.to_string();
    let module = match provider.open_module(&object_name, FINGERPRINTER_CAPABILITY, None, false) {
        Ok(Some(module)) => module,
        Ok(None) => {
            parent.log_err(ERR_ACOUSTID_NOT_FOUND);
            return Err(VlcError::NotFound(ERR_ACOUSTID_NOT_FOUND.to_string()));
        }
        Err(err) => {
            parent.log_err(ERR_ACOUSTID_NOT_FOUND);
            return Err(err);
        }
    };

    if module.module_info().capability != FINGERPRINTER_CAPABILITY {
        let mut rejected = module;
        rejected.close();
        parent.log_err(ERR_ACOUSTID_NOT_FOUND);
        return Err(VlcError::NotFound(ERR_ACOUSTID_NOT_FOUND.to_string()));
    }

    let module_info = module.module_info().clone();
    Ok(FingerprinterThread {
        object_name,
        module: Some(module),
        module_info,
        destroyed: false,
    })
}

/// Unloads the bound module (`module_unneed`) and destroys `fingerprint`
/// (`fingerprinter_Destroy`).
pub fn fingerprinter_destroy(mut fingerprint: FingerprinterThread) {
    if !fingerprint.destroyed {
        if let Some(mut module) = fingerprint.module.take() {
            module.close();
        }
        fingerprint.destroyed = true;
    }
    drop(fingerprint);
}

/// Simple in-memory queue-backed fingerprinter module useful for deterministic
/// testing and local pipeline wiring.
#[derive(Debug)]
pub struct InMemoryFingerprinterModule {
    info: FingerprinterModuleInfo,
    queue: VecDeque<FingerprintRequest>,
    closed: bool,
}

impl InMemoryFingerprinterModule {
    /// Creates a new in-memory fingerprinter module with the given plugin name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            info: FingerprinterModuleInfo::new(name, 100),
            queue: VecDeque::new(),
            closed: false,
        }
    }

    /// Returns whether `close` has been invoked.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl FingerprinterModule for InMemoryFingerprinterModule {
    fn module_info(&self) -> &FingerprinterModuleInfo {
        &self.info
    }

    fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::NoObj);
        }
        self.queue.push_back(request);
        Ok(())
    }

    fn get_results(&mut self) -> Option<FingerprintRequest> {
        if self.closed {
            return None;
        }
        self.queue.pop_front()
    }

    fn close(&mut self) {
        self.closed = true;
        self.queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct FlagModule {
        inner: InMemoryFingerprinterModule,
        closed_flag: Arc<AtomicBool>,
    }

    impl FingerprinterModule for FlagModule {
        fn module_info(&self) -> &FingerprinterModuleInfo {
            self.inner.module_info()
        }

        fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
            self.inner.enqueue(request)
        }

        fn get_results(&mut self) -> Option<FingerprintRequest> {
            self.inner.get_results()
        }

        fn close(&mut self) {
            self.inner.close();
            self.closed_flag.store(true, Ordering::SeqCst);
        }
    }

    struct SingleProvider {
        module: Option<Box<dyn FingerprinterModule>>,
    }

    impl FingerprinterModuleProvider for SingleProvider {
        fn open_module(
            &mut self,
            object_name: &str,
            capability: &str,
            module_name: Option<&str>,
            strict: bool,
        ) -> VlcResult<Option<Box<dyn FingerprinterModule>>> {
            assert_eq!(object_name, FINGERPRINTER_OBJECT_NAME);
            assert_eq!(capability, FINGERPRINTER_CAPABILITY);
            assert_eq!(module_name, None);
            assert!(!strict);
            Ok(self.module.take())
        }
    }

    #[test]
    fn create_fails_when_object_allocation_fails() {
        let mut parent = FingerprinterParentContext::new("libvlc");
        parent.allow_object_create = false;
        let mut provider = EmptyModuleProvider;

        let err = fingerprinter_create(&mut parent, &mut provider).unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert_eq!(parent.error_logs, vec![ERR_CREATE_FINGERPRINTER]);
    }

    #[test]
    fn create_fails_when_no_module_found() {
        let mut parent = FingerprinterParentContext::new("libvlc");
        let mut provider = EmptyModuleProvider;

        let err = fingerprinter_create(&mut parent, &mut provider).unwrap_err();
        assert_eq!(
            err,
            VlcError::NotFound(ERR_ACOUSTID_NOT_FOUND.to_string())
        );
        assert_eq!(parent.error_logs, vec![ERR_ACOUSTID_NOT_FOUND]);
    }

    #[test]
    fn create_and_destroy_lifecycle_calls_module_close() {
        let closed_flag = Arc::new(AtomicBool::new(false));
        let module = FlagModule {
            inner: InMemoryFingerprinterModule::new("acoustid"),
            closed_flag: Arc::clone(&closed_flag),
        };
        let mut parent = FingerprinterParentContext::new("playlist");
        let mut provider = SingleProvider {
            module: Some(Box::new(module)),
        };

        let fp = fingerprinter_create(&mut parent, &mut provider).expect("create succeeds");
        assert!(parent.error_logs.is_empty());
        assert!(fp.has_module());
        assert_eq!(fp.module_info().name, "acoustid");
        assert_eq!(fp.module_info().capability, FINGERPRINTER_CAPABILITY);
        assert!(!closed_flag.load(Ordering::SeqCst));

        fingerprinter_destroy(fp);
        assert!(closed_flag.load(Ordering::SeqCst));
    }

    #[test]
    fn enqueue_get_results_and_apply_metadata() {
        let mut parent = FingerprinterParentContext::new("playlist");
        let mut provider = SingleProvider {
            module: Some(Box::new(InMemoryFingerprinterModule::new("acoustid"))),
        };
        let mut fp = fingerprinter_create(&mut parent, &mut provider).expect("create succeeds");

        let mut req = FingerprintRequest::new(FingerprintInputItem::new(
            "file:///music/track.flac",
            Some("track.flac".to_string()),
        ))
        .with_duration_sec(215);

        let mut meta = VlcMeta::new();
        meta.set("title", "Example Song");
        meta.set("artist", "Example Artist");
        req.results.fingerprint = Some("AQADtEmy...".to_string());
        req.results.push_meta(meta);

        fp.enqueue(req).expect("enqueue succeeds");
        let mut completed = fp.get_results().expect("result available");
        assert_eq!(completed.duration_sec, 215);
        assert_eq!(completed.results.meta_count(), 1);

        fp.apply(&mut completed, 0).expect("apply succeeds");
        assert_eq!(completed.item.meta.get("title"), Some("Example Song"));
        assert_eq!(completed.item.meta.get("artist"), Some("Example Artist"));
        assert!(fp.apply(&mut completed, 1).is_err());

        fingerprinter_destroy(fp);
    }
}
