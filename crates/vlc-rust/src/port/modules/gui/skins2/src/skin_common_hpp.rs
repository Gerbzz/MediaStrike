//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/skin_common.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/skin_common.hpp` (~122 LOC)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::any::Any;
use std::fmt;
use std::marker::PhantomData;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::prelude::{VlcError, VlcResult};

/// Mathematical constant pi (`M_PI` fallback defined in `skin_common.hpp`).
pub const M_PI: f64 = std::f64::consts::PI;

/// Marker trait identifying a forward-declared `skins2` subsystem class.
pub trait SubsystemTag {
    /// Upstream C++ class name for diagnostics.
    const NAME: &'static str;
}

macro_rules! define_subsystem_tag {
    ($vis:vis enum $tag:ident, $name:literal) => {
        #[doc = concat!("Type tag for forward-declared skins2 subsystem `", $name, "`.")]
        $vis enum $tag {}

        impl SubsystemTag for $tag {
            const NAME: &'static str = $name;
        }
    };
}

define_subsystem_tag!(pub enum AsyncQueueTag, "AsyncQueue");
define_subsystem_tag!(pub enum LoggerTag, "Logger");
define_subsystem_tag!(pub enum DialogsTag, "Dialogs");
define_subsystem_tag!(pub enum InterpreterTag, "Interpreter");
define_subsystem_tag!(pub enum OSFactoryTag, "OSFactory");
define_subsystem_tag!(pub enum OSLoopTag, "OSLoop");
define_subsystem_tag!(pub enum VarManagerTag, "VarManager");
define_subsystem_tag!(pub enum VlcProcTag, "VlcProc");
define_subsystem_tag!(pub enum VoutManagerTag, "VoutManager");
define_subsystem_tag!(pub enum ArtManagerTag, "ArtManager");
define_subsystem_tag!(pub enum ThemeTag, "Theme");
define_subsystem_tag!(pub enum ThemeRepositoryTag, "ThemeRepository");

/// Type-tagged shared subsystem reference corresponding to a raw singleton pointer (`T *`)
/// in `intf_sys_t`.
pub struct SubsystemPtr<T: SubsystemTag> {
    inner: Arc<dyn Any + Send + Sync>,
    _marker: PhantomData<fn() -> T>,
}

impl<T: SubsystemTag> SubsystemPtr<T> {
    /// Wraps a concrete subsystem value in a shared reference.
    pub fn new<V: Send + Sync + 'static>(value: V) -> Self {
        Self {
            inner: Arc::new(value),
            _marker: PhantomData,
        }
    }

    /// Wraps an existing `Arc` into a typed `SubsystemPtr`.
    pub fn from_arc<V: Send + Sync + 'static>(arc: Arc<V>) -> Self {
        Self {
            inner: arc,
            _marker: PhantomData,
        }
    }

    /// Attempts to downcast the underlying subsystem instance to `V`.
    pub fn downcast_ref<V: 'static>(&self) -> Option<&V> {
        self.inner.downcast_ref::<V>()
    }

    /// Returns the upstream C++ subsystem class name.
    pub const fn subsystem_name(&self) -> &'static str {
        T::NAME
    }
}

impl<T: SubsystemTag> Clone for SubsystemPtr<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            _marker: PhantomData,
        }
    }
}

impl<T: SubsystemTag> fmt::Debug for SubsystemPtr<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubsystemPtr")
            .field("subsystem", &T::NAME)
            .finish_non_exhaustive()
    }
}

/// Type-tagged owned subsystem corresponding to `std::unique_ptr<T>` in `intf_sys_t`.
pub struct OwnedSubsystem<T: SubsystemTag> {
    inner: Box<dyn Any + Send + Sync>,
    _marker: PhantomData<fn() -> T>,
}

impl<T: SubsystemTag> OwnedSubsystem<T> {
    /// Takes ownership of a concrete subsystem value.
    pub fn new<V: Send + Sync + 'static>(value: V) -> Self {
        Self {
            inner: Box::new(value),
            _marker: PhantomData,
        }
    }

    /// Attempts to borrow the underlying subsystem instance as `&V`.
    pub fn downcast_ref<V: 'static>(&self) -> Option<&V> {
        self.inner.downcast_ref::<V>()
    }

    /// Attempts to mutably borrow the underlying subsystem instance as `&mut V`.
    pub fn downcast_mut<V: 'static>(&mut self) -> Option<&mut V> {
        self.inner.downcast_mut::<V>()
    }

    /// Unboxes the owned subsystem instance if its runtime type matches `V`.
    pub fn into_inner<V: Send + Sync + 'static>(self) -> Result<Box<V>, Self> {
        match self.inner.downcast::<V>() {
            Ok(boxed) => Ok(boxed),
            Err(inner) => Err(Self {
                inner,
                _marker: PhantomData,
            }),
        }
    }

    /// Returns the upstream C++ subsystem class name.
    pub const fn subsystem_name(&self) -> &'static str {
        T::NAME
    }
}

impl<T: SubsystemTag> fmt::Debug for OwnedSubsystem<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedSubsystem")
            .field("subsystem", &T::NAME)
            .finish_non_exhaustive()
    }
}

/// Safe counting semaphore mirroring `vlc_sem_t` used for interface startup synchronization.
#[derive(Debug, Default)]
pub struct SkinSemaphore {
    state: Mutex<usize>,
    cvar: Condvar,
}

impl SkinSemaphore {
    /// Creates a new semaphore with `initial_count` permits.
    pub fn new(initial_count: usize) -> Self {
        Self {
            state: Mutex::new(initial_count),
            cvar: Condvar::new(),
        }
    }

    /// Releases one permit and wakes a waiting thread, matching `vlc_sem_post`.
    pub fn post(&self) {
        if let Ok(mut count) = self.state.lock() {
            *count = count.saturating_add(1);
            self.cvar.notify_one();
        }
    }

    /// Attempts to acquire one permit without blocking.
    pub fn try_wait(&self) -> bool {
        let Ok(mut count) = self.state.lock() else {
            return false;
        };
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }

    /// Waits up to `timeout` for a permit, returning `VlcError::Timeout` on expiration.
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<()> {
        let deadline = Instant::now() + timeout;
        let mut count = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("semaphore mutex poisoned".to_owned()))?;
        while *count == 0 {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = deadline.saturating_duration_since(now);
            let (guard, result) = self
                .cvar
                .wait_timeout(count, remaining)
                .map_err(|_| VlcError::Generic("semaphore mutex poisoned".to_owned()))?;
            count = guard;
            if *count == 0 && result.timed_out() {
                return Err(VlcError::Timeout);
            }
        }
        *count -= 1;
        Ok(())
    }

    /// Returns the current permit count snapshot.
    pub fn count(&self) -> usize {
        self.state.lock().map(|g| *g).unwrap_or(0)
    }
}

/// Description and status of the `skins2` interface (`struct intf_sys_t`).
///
/// All singleton and owned subsystem fields default to `None`, preserving the upstream
/// invariant: `"Singleton" objects: MUST be initialized to NULL !`.
pub struct IntfSys {
    /// Logger singleton (`p_logger`).
    pub p_logger: Option<SubsystemPtr<LoggerTag>>,
    /// Asynchronous command queue (`p_queue`).
    pub p_queue: Option<SubsystemPtr<AsyncQueueTag>>,
    /// Dialog provider (`p_dialogs`).
    pub p_dialogs: Option<SubsystemPtr<DialogsTag>>,
    /// Script interpreter (`p_interpreter`).
    pub p_interpreter: Option<SubsystemPtr<InterpreterTag>>,
    /// Factory for OS-specific classes (`p_osFactory`).
    pub p_os_factory: Option<SubsystemPtr<OSFactoryTag>>,
    /// Main OS-specific message loop (`std::unique_ptr<OSLoop> p_osLoop`).
    pub p_os_loop: Option<OwnedSubsystem<OSLoopTag>>,
    /// Variable manager (`p_varManager`).
    pub p_var_manager: Option<SubsystemPtr<VarManagerTag>>,
    /// VLC state handler (`p_vlcProc`).
    pub p_vlc_proc: Option<SubsystemPtr<VlcProcTag>>,
    /// Vout manager (`p_voutManager`).
    pub p_vout_manager: Option<SubsystemPtr<VoutManagerTag>>,
    /// Art manager (`p_artManager`).
    pub p_art_manager: Option<SubsystemPtr<ArtManagerTag>>,
    /// Theme repository (`p_repository`).
    pub p_repository: Option<SubsystemPtr<ThemeRepositoryTag>>,
    /// Current theme (`std::unique_ptr<Theme> p_theme`).
    pub p_theme: Option<OwnedSubsystem<ThemeTag>>,
    /// Interface worker thread handle (`vlc_thread_t thread`).
    pub thread: Option<JoinHandle<()>>,
    /// Startup synchronization semaphore (`vlc_sem_t init_wait`).
    pub init_wait: Arc<SkinSemaphore>,
    /// Startup or runtime error flag (`bool b_error`).
    pub b_error: bool,
}

impl IntfSys {
    /// Creates a zeroed/null-initialized `IntfSys` matching upstream `intf_sys_t` startup state.
    pub fn new() -> Self {
        Self {
            p_logger: None,
            p_queue: None,
            p_dialogs: None,
            p_interpreter: None,
            p_os_factory: None,
            p_os_loop: None,
            p_var_manager: None,
            p_vlc_proc: None,
            p_vout_manager: None,
            p_art_manager: None,
            p_repository: None,
            p_theme: None,
            thread: None,
            init_wait: Arc::new(SkinSemaphore::new(0)),
            b_error: false,
        }
    }

    /// Clears all singleton references and owned objects back to `None`.
    pub fn reset_subsystems(&mut self) {
        self.p_logger = None;
        self.p_queue = None;
        self.p_dialogs = None;
        self.p_interpreter = None;
        self.p_os_factory = None;
        self.p_os_loop = None;
        self.p_var_manager = None;
        self.p_vlc_proc = None;
        self.p_vout_manager = None;
        self.p_art_manager = None;
        self.p_repository = None;
        self.p_theme = None;
    }

    /// Returns `true` when all core singleton slots and the OS loop have been initialized.
    pub fn all_singletons_initialized(&self) -> bool {
        self.p_logger.is_some()
            && self.p_queue.is_some()
            && self.p_dialogs.is_some()
            && self.p_interpreter.is_some()
            && self.p_os_factory.is_some()
            && self.p_os_loop.is_some()
            && self.p_var_manager.is_some()
            && self.p_vlc_proc.is_some()
            && self.p_vout_manager.is_some()
            && self.p_art_manager.is_some()
            && self.p_repository.is_some()
    }

    /// Returns `true` if a theme is currently loaded.
    pub fn has_theme(&self) -> bool {
        self.p_theme.is_some()
    }

    /// Returns `true` if the OS message loop is attached.
    pub fn has_os_loop(&self) -> bool {
        self.p_os_loop.is_some()
    }

    /// Signals `init_wait` once startup initialization completes.
    pub fn signal_init(&self) {
        self.init_wait.post();
    }

    /// Waits up to `timeout` for `init_wait` to be signaled.
    pub fn wait_init_timeout(&self, timeout: Duration) -> VlcResult<()> {
        self.init_wait.wait_timeout(timeout)
    }

    /// Updates `b_error`.
    pub fn set_error(&mut self, error: bool) {
        self.b_error = error;
    }

    /// Returns the `b_error` flag.
    pub const fn has_error(&self) -> bool {
        self.b_error
    }
}

impl Default for IntfSys {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for IntfSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntfSys")
            .field("p_logger", &self.p_logger.is_some())
            .field("p_queue", &self.p_queue.is_some())
            .field("p_dialogs", &self.p_dialogs.is_some())
            .field("p_interpreter", &self.p_interpreter.is_some())
            .field("p_os_factory", &self.p_os_factory.is_some())
            .field("p_os_loop", &self.p_os_loop.is_some())
            .field("p_var_manager", &self.p_var_manager.is_some())
            .field("p_vlc_proc", &self.p_vlc_proc.is_some())
            .field("p_vout_manager", &self.p_vout_manager.is_some())
            .field("p_art_manager", &self.p_art_manager.is_some())
            .field("p_repository", &self.p_repository.is_some())
            .field("p_theme", &self.p_theme.is_some())
            .field("has_thread", &self.thread.is_some())
            .field("b_error", &self.b_error)
            .finish()
    }
}

/// Safe representation of `vlc_playlist_t` accessed through `SkinObject::get_pl`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlaylist {
    pub id: u64,
    pub items: Vec<String>,
    pub current_index: Option<usize>,
}

impl VlcPlaylist {
    /// Creates an empty playlist with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            items: Vec::new(),
            current_index: None,
        }
    }

    /// Appends a media MRL/title to the playlist, selecting it if the playlist was empty.
    pub fn push(&mut self, item: impl Into<String>) {
        self.items.push(item.into());
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    /// Returns the number of playlist items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when the playlist contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the currently selected item, if any.
    pub fn current(&self) -> Option<&str> {
        self.current_index
            .and_then(|idx| self.items.get(idx))
            .map(String::as_str)
    }
}

/// Safe representation of `intf_thread_t` owning interface state and main playlist handle.
#[derive(Debug, Clone)]
pub struct IntfThread {
    pub module_name: String,
    pub p_sys: Option<Arc<Mutex<IntfSys>>>,
    pub main_playlist: Option<Arc<Mutex<VlcPlaylist>>>,
}

impl IntfThread {
    /// Creates a new `IntfThread` handle with no attached `IntfSys` or playlist.
    pub fn new(module_name: impl Into<String>) -> Self {
        Self {
            module_name: module_name.into(),
            p_sys: None,
            main_playlist: None,
        }
    }

    /// Creates a new `IntfThread` bound to an existing main playlist.
    pub fn with_playlist(
        module_name: impl Into<String>,
        playlist: Arc<Mutex<VlcPlaylist>>,
    ) -> Self {
        Self {
            module_name: module_name.into(),
            p_sys: None,
            main_playlist: Some(playlist),
        }
    }

    /// Attaches an `IntfSys` instance to this interface thread.
    pub fn attach_sys(&mut self, sys: Arc<Mutex<IntfSys>>) {
        self.p_sys = Some(sys);
    }
}

/// Safe equivalent of `vlc_intf_GetMainPlaylist(intf_thread_t *)`.
pub fn vlc_intf_get_main_playlist(p_intf: &IntfThread) -> Option<Arc<Mutex<VlcPlaylist>>> {
    p_intf.main_playlist.as_ref().map(Arc::clone)
}

/// Base class for all skin classes (`class SkinObject` in `skin_common.hpp`).
#[derive(Debug, Clone)]
pub struct SkinObject {
    m_p_intf: Arc<IntfThread>,
}

impl SkinObject {
    /// Constructs a `SkinObject` bound to `p_intf` (`SkinObject(intf_thread_t *pIntf)`).
    pub fn new(p_intf: Arc<IntfThread>) -> Self {
        Self { m_p_intf: p_intf }
    }

    /// Returns the interface handle (`getIntf()`).
    pub fn get_intf(&self) -> &Arc<IntfThread> {
        &self.m_p_intf
    }

    /// Returns the main playlist associated with the interface (`getPL()`).
    pub fn get_pl(&self) -> Option<Arc<Mutex<VlcPlaylist>>> {
        vlc_intf_get_main_playlist(&self.m_p_intf)
    }

    /// Returns the main playlist or `VlcError::NoObj` if none is attached.
    pub fn require_pl(&self) -> VlcResult<Arc<Mutex<VlcPlaylist>>> {
        self.get_pl().ok_or(VlcError::NoObj)
    }
}

/// Trait implemented by skin types that compose `SkinObject` to inherit `get_intf()` / `get_pl()`.
pub trait SkinObjectExt {
    /// Returns the embedded `SkinObject` base.
    fn skin_object(&self) -> &SkinObject;

    /// Returns the interface handle (`SkinObject::getIntf()`).
    fn get_intf(&self) -> &Arc<IntfThread> {
        self.skin_object().get_intf()
    }

    /// Returns the main playlist (`SkinObject::getPL()`).
    fn get_pl(&self) -> Option<Arc<Mutex<VlcPlaylist>>> {
        self.skin_object().get_pl()
    }
}

impl SkinObjectExt for SkinObject {
    fn skin_object(&self) -> &SkinObject {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_m_pi_constant() {
        assert!((M_PI - 3.14159265358979323846_f64).abs() <= f64::EPSILON);
    }

    #[test]
    fn test_intf_sys_default_initializes_null_and_tracks_error() {
        let mut sys = IntfSys::default();
        assert!(!sys.all_singletons_initialized());
        assert!(!sys.has_theme());
        assert!(!sys.has_os_loop());
        assert!(!sys.has_error());
        assert!(sys.thread.is_none());

        sys.p_logger = Some(SubsystemPtr::new("logger".to_owned()));
        sys.p_theme = Some(OwnedSubsystem::new(42_u32));
        assert!(sys.has_theme());

        sys.set_error(true);
        assert!(sys.has_error());

        sys.reset_subsystems();
        assert!(sys.p_logger.is_none());
        assert!(!sys.has_theme());
    }

    #[test]
    fn test_skin_semaphore_post_and_zero_timeout() {
        let sys = IntfSys::new();
        assert_eq!(sys.init_wait.count(), 0);
        assert!(!sys.init_wait.try_wait());
        assert_eq!(sys.wait_init_timeout(Duration::ZERO), Err(VlcError::Timeout));

        sys.signal_init();
        assert_eq!(sys.init_wait.count(), 1);
        assert_eq!(sys.wait_init_timeout(Duration::from_millis(1)), Ok(()));
        assert_eq!(sys.init_wait.count(), 0);
    }

    #[test]
    fn test_skin_object_intf_and_playlist_accessors() {
        struct DummyWidget {
            base: SkinObject,
        }
        impl SkinObjectExt for DummyWidget {
            fn skin_object(&self) -> &SkinObject {
                &self.base
            }
        }

        let mut playlist = VlcPlaylist::new(7);
        playlist.push("file:///media/clip.mkv");
        let pl_arc = Arc::new(Mutex::new(playlist));

        let intf_without_pl = Arc::new(IntfThread::new("skins2"));
        let obj_no_pl = SkinObject::new(intf_without_pl);
        assert_eq!(obj_no_pl.require_pl().unwrap_err(), VlcError::NoObj);

        let intf = Arc::new(IntfThread::with_playlist("skins2", Arc::clone(&pl_arc)));
        let widget = DummyWidget {
            base: SkinObject::new(Arc::clone(&intf)),
        };

        assert_eq!(widget.get_intf().module_name, "skins2");
        let resolved_pl = widget.get_pl().expect("playlist should be attached");
        let guard = resolved_pl.lock().expect("playlist mutex should not be poisoned");
        assert_eq!(guard.id, 7);
        assert_eq!(guard.len(), 1);
        assert_eq!(guard.current(), Some("file:///media/clip.mkv"));
    }

    #[test]
    fn test_subsystem_ptr_and_owned_subsystem_downcast() {
        let logger: SubsystemPtr<LoggerTag> = SubsystemPtr::new(vec!["init".to_owned()]);
        assert_eq!(logger.subsystem_name(), "Logger");
        assert_eq!(
            logger.downcast_ref::<Vec<String>>().map(Vec::as_slice),
            Some(&["init".to_owned()][..])
        );
        assert!(logger.downcast_ref::<u64>().is_none());

        let mut theme: OwnedSubsystem<ThemeTag> = OwnedSubsystem::new(String::from("default"));
        assert_eq!(theme.subsystem_name(), "Theme");
        if let Some(name) = theme.downcast_mut::<String>() {
            name.push_str("-dark");
        }
        let unboxed = theme.into_inner::<String>().expect("theme type should match");
        assert_eq!(*unboxed, "default-dark");
    }
}
