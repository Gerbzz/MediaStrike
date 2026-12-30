//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/objects.c`
//! ("Generic lua<->vlc object wrapper").
//!
//! Upstream provenance:
//! - Source: `modules/lua/libs/objects.c` (VideoLAN / VLC)
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers)

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::prelude::{VlcError, VlcResult};

/// Metatable name used for wrapped VLC objects in Lua (`"vlc_object"`).
pub const VLC_OBJECT_METATABLE: &str = "vlc_object";

/// Sentinel `__metatable` value hiding the `"vlc_object"` metatable from Lua scripts.
pub const VLC_OBJECT_HIDDEN_METATABLE: &str = "none of your business";

/// Field name registered by [`luaopen_object`] on the parent `vlc` Lua table.
pub const LUA_OBJECT_MODULE_NAME: &str = "object";

/// Ordered function names registered in `vlclua_object_reg[]`.
pub const VLCLUA_OBJECT_REG_NAMES: [&str; 5] = [
    "playlist",
    "player",
    "libvlc",
    "vout",
    "aout",
];

/// Type-erased, thread-safe handle to a VLC core object.
pub type VlcObjectPtr = Arc<dyn Any + Send + Sync>;

/// Release callback invoked when a wrapped VLC object is garbage-collected or
/// explicitly released (`void (*release)(void *)`).
pub type VlcObjectReleaseFn = Box<dyn FnOnce(&VlcObjectPtr) + Send>;

/// Discriminator identifying which VLC object kind a handle wraps.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcObjectKind {
    LibVlc,
    Playlist,
    Player,
    Vout,
    Aout,
    Generic,
}

/// Pure-Rust equivalent of `vlclua_object_t`.
///
/// Wraps a reference-counted VLC object and an optional one-shot release callback
/// executed during [`VlcluaObject::release_now`] or [`Drop`] (mirroring `__gc`).
pub struct VlcluaObject {
    object: VlcObjectPtr,
    kind: VlcObjectKind,
    release: Option<VlcObjectReleaseFn>,
    released: bool,
}

impl VlcluaObject {
    /// Creates a new wrapper with an optional release callback.
    pub fn new(
        object: VlcObjectPtr,
        kind: VlcObjectKind,
        release: Option<VlcObjectReleaseFn>,
    ) -> Self {
        Self {
            object,
            kind,
            release,
            released: false,
        }
    }

    /// Returns the object kind.
    pub fn kind(&self) -> VlcObjectKind {
        self.kind
    }

    /// Returns a reference to the underlying type-erased object handle.
    pub fn object(&self) -> &VlcObjectPtr {
        &self.object
    }

    /// Attempts to downcast the underlying object handle to a concrete type `T`.
    pub fn downcast_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.object.downcast_ref::<T>()
    }

    /// Returns `true` if [`VlcluaObject::release_now`] has already run.
    pub fn is_released(&self) -> bool {
        self.released
    }

    /// Returns `true` if a pending release callback is attached.
    pub fn has_release_fn(&self) -> bool {
        self.release.is_some()
    }

    /// Runs the release callback once (if present and not yet released).
    ///
    /// Returns `true` if a release callback was actually invoked.
    pub fn release_now(&mut self) -> bool {
        if self.released {
            return false;
        }
        self.released = true;
        if let Some(release_fn) = self.release.take() {
            release_fn(&self.object);
            true
        } else {
            false
        }
    }
}

impl Drop for VlcluaObject {
    fn drop(&mut self) {
        let _ = self.release_now();
    }
}

impl fmt::Debug for VlcluaObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcluaObject")
            .field("kind", &self.kind)
            .field("has_release", &self.release.is_some())
            .field("released", &self.released)
            .finish()
    }
}

/// Lua metatable descriptor created for `"vlc_object"` userdata.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaMetatable {
    pub name: String,
    pub metatable_guard: Option<String>,
    pub has_gc: bool,
}

impl LuaMetatable {
    /// Creates an empty metatable entry for `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            metatable_guard: None,
            has_gc: false,
        }
    }
}

/// Entries in `vlclua_object_reg[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaObjectFn {
    Playlist,
    Player,
    LibVlc,
    Vout,
    Aout,
}

impl LuaObjectFn {
    /// Returns the Lua function name in `vlc.object`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::Player => "player",
            Self::LibVlc => "libvlc",
            Self::Vout => "vout",
            Self::Aout => "aout",
        }
    }

    /// Resolves a Lua function name in `vlc.object` to its [`LuaObjectFn`] variant.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "playlist" => Some(Self::Playlist),
            "player" => Some(Self::Player),
            "libvlc" => Some(Self::LibVlc),
            "vout" => Some(Self::Vout),
            "aout" => Some(Self::Aout),
            _ => None,
        }
    }
}

/// Pure-Rust representation of a Lua table used by `luaopen_object`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LuaTable {
    pub functions: HashMap<String, LuaObjectFn>,
    pub subtables: HashMap<String, LuaTable>,
}

impl LuaTable {
    /// Creates an empty Lua table.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Value stored on the simulated Lua stack.
#[derive(Debug)]
pub enum LuaStackValue {
    Nil,
    LightUserdata {
        kind: VlcObjectKind,
        object: VlcObjectPtr,
    },
    Userdata {
        metatable: Option<String>,
        inner: VlcluaObject,
    },
    String(String),
    Table(LuaTable),
}

/// Host bridge supplying internal VLC objects for the active Lua context.
pub trait VlcObjectHost {
    /// Equivalent of `vlc_object_instance(vlclua_get_this(L))`.
    fn get_this_libvlc(&self) -> Option<VlcObjectPtr>;

    /// Equivalent of `vlclua_get_playlist_internal(L)`.
    fn get_playlist_internal(&self) -> Option<VlcObjectPtr>;

    /// Equivalent of `vlclua_get_player_internal(L)`.
    fn get_player_internal(&self) -> Option<VlcObjectPtr>;

    /// Equivalent of `vlclua_get_vout_internal(L)` paired with `do_vout_Release`.
    fn get_vout_internal(&mut self) -> Option<(VlcObjectPtr, VlcObjectReleaseFn)>;

    /// Equivalent of `vlclua_get_aout_internal(L)` paired with `do_aout_Release`.
    fn get_aout_internal(&mut self) -> Option<(VlcObjectPtr, VlcObjectReleaseFn)>;
}

/// Minimal safe Lua VM state modeling stack, metatables, and table registration
/// required by `modules/lua/libs/objects.c`.
#[derive(Debug, Default)]
pub struct LuaState {
    stack: Vec<LuaStackValue>,
    metatables: HashMap<String, LuaMetatable>,
}

impl LuaState {
    /// Creates an empty [`LuaState`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of elements currently on the stack.
    pub fn stack_len(&self) -> usize {
        self.stack.len()
    }

    /// Peeks at the top value on the stack without removing it.
    pub fn top(&self) -> Option<&LuaStackValue> {
        self.stack.last()
    }

    /// Peeks at a stack slot by 1-based positive index.
    pub fn get(&self, index: usize) -> Option<&LuaStackValue> {
        if index == 0 {
            return None;
        }
        self.stack.get(index - 1)
    }

    /// Looks up a registered metatable by name.
    pub fn metatable(&self, name: &str) -> Option<&LuaMetatable> {
        self.metatables.get(name)
    }

    /// Pushes `nil` onto the stack (`lua_pushnil`).
    pub fn push_nil(&mut self) {
        self.stack.push(LuaStackValue::Nil);
    }

    /// Pushes light userdata onto the stack (`lua_pushlightuserdata`).
    pub fn push_light_userdata(&mut self, kind: VlcObjectKind, object: VlcObjectPtr) {
        self.stack
            .push(LuaStackValue::LightUserdata { kind, object });
    }

    /// Pushes full userdata onto the stack (`lua_newuserdata`).
    pub fn push_userdata(&mut self, inner: VlcluaObject) {
        self.stack.push(LuaStackValue::Userdata {
            metatable: None,
            inner,
        });
    }

    /// Pushes a new empty table onto the stack (`lua_newtable`).
    pub fn push_new_table(&mut self) {
        self.stack.push(LuaStackValue::Table(LuaTable::new()));
    }

    /// Pops `count` values from the top of the stack (`lua_pop`).
    pub fn pop(&mut self, count: usize) -> VlcResult<()> {
        if count > self.stack.len() {
            return Err(VlcError::InvalidArg(format!(
                "cannot pop {count} items from stack of length {}",
                self.stack.len()
            )));
        }
        for _ in 0..count {
            self.stack.pop();
        }
        Ok(())
    }

    /// Pops and returns the top value from the stack.
    pub fn pop_value(&mut self) -> Option<LuaStackValue> {
        self.stack.pop()
    }

    /// Registers a metatable if absent (`luaL_newmetatable`).
    ///
    /// Returns `true` if newly created, `false` if it already existed.
    pub fn ensure_metatable(&mut self, name: &str) -> bool {
        if self.metatables.contains_key(name) {
            false
        } else {
            self.metatables
                .insert(name.to_string(), LuaMetatable::new(name));
            true
        }
    }

    /// Configures `"__metatable"` and `"__gc"` on a named metatable.
    pub fn configure_vlc_object_metatable(&mut self, name: &str) -> VlcResult<()> {
        let mt = self
            .metatables
            .get_mut(name)
            .ok_or_else(|| VlcError::NotFound(format!("metatable {name:?}")))?;
        mt.metatable_guard = Some(VLC_OBJECT_HIDDEN_METATABLE.to_string());
        mt.has_gc = true;
        Ok(())
    }

    /// Attaches a named metatable to the userdata on top of the stack (`lua_setmetatable`).
    pub fn set_top_metatable(&mut self, name: &str) -> VlcResult<()> {
        if !self.metatables.contains_key(name) {
            return Err(VlcError::NotFound(format!("metatable {name:?}")));
        }
        match self.stack.last_mut() {
            Some(LuaStackValue::Userdata { metatable, .. }) => {
                *metatable = Some(name.to_string());
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "top of stack is not userdata".to_string(),
            )),
        }
    }

    /// Validates that the stack slot at 1-based `index` is userdata tagged with
    /// `expected_metatable` (`luaL_checkudata`) and returns a mutable reference.
    pub fn check_udata_mut(
        &mut self,
        index: usize,
        expected_metatable: &str,
    ) -> VlcResult<&mut VlcluaObject> {
        if index == 0 || index > self.stack.len() {
            return Err(VlcError::InvalidArg(format!(
                "stack index {index} out of bounds (len={})",
                self.stack.len()
            )));
        }
        match &mut self.stack[index - 1] {
            LuaStackValue::Userdata {
                metatable: Some(mt),
                inner,
            } if mt == expected_metatable => Ok(inner),
            _ => Err(VlcError::BadVar),
        }
    }

    /// Registers a list of `(name, fn)` pairs into the table on top of the stack (`luaL_register`).
    pub fn register_object_fns(&mut self, entries: &[(&str, LuaObjectFn)]) -> VlcResult<()> {
        match self.stack.last_mut() {
            Some(LuaStackValue::Table(table)) => {
                for &(name, func) in entries {
                    table.functions.insert(name.to_string(), func);
                }
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "top of stack is not a Lua table".to_string(),
            )),
        }
    }

    /// Pops the table at the top of the stack and assigns it as `field` on the table
    /// immediately below it (`lua_setfield(L, -2, field)`).
    pub fn set_subtable_field(&mut self, field: &str) -> VlcResult<()> {
        if self.stack.len() < 2 {
            return Err(VlcError::InvalidArg(
                "stack requires parent table and child table for setfield".to_string(),
            ));
        }
        let child = match self.stack.pop() {
            Some(LuaStackValue::Table(t)) => t,
            other => {
                if let Some(v) = other {
                    self.stack.push(v);
                }
                return Err(VlcError::InvalidArg(
                    "top of stack is not a table".to_string(),
                ));
            }
        };
        match self.stack.last_mut() {
            Some(LuaStackValue::Table(parent)) => {
                parent.subtables.insert(field.to_string(), child);
                Ok(())
            }
            _ => Err(VlcError::InvalidArg(
                "target at index -2 is not a Lua table".to_string(),
            )),
        }
    }
}

/// Static registration table equivalent to `vlclua_object_reg[]`.
pub const VLCLUA_OBJECT_REG: [(&str, LuaObjectFn); 5] = [
    ("playlist", LuaObjectFn::Playlist),
    ("player", LuaObjectFn::Player),
    ("libvlc", LuaObjectFn::LibVlc),
    ("vout", LuaObjectFn::Vout),
    ("aout", LuaObjectFn::Aout),
];

/// Releases a wrapped `vlc_object` userdata at stack index 1 and pops it
/// (`vlclua_release_vlc_object`).
pub fn vlclua_release_vlc_object(state: &mut LuaState) -> VlcResult<usize> {
    {
        let luaobj = state.check_udata_mut(1, VLC_OBJECT_METATABLE)?;
        let _ = luaobj.release_now();
    }
    state.pop(1)?;
    Ok(0)
}

/// Pushes a wrapped `vlc_object` userdata onto the Lua stack with its hidden
/// `"vlc_object"` metatable (`vlclua_push_vlc_object`).
pub fn vlclua_push_vlc_object(
    state: &mut LuaState,
    p_obj: VlcObjectPtr,
    kind: VlcObjectKind,
    release: Option<VlcObjectReleaseFn>,
) -> VlcResult<usize> {
    state.push_userdata(VlcluaObject::new(p_obj, kind, release));
    if state.ensure_metatable(VLC_OBJECT_METATABLE) {
        state.configure_vlc_object_metatable(VLC_OBJECT_METATABLE)?;
    }
    state.set_top_metatable(VLC_OBJECT_METATABLE)?;
    Ok(1)
}

/// Pushes the `libvlc` instance wrapped as a `vlc_object` with no release callback
/// (`vlclua_get_libvlc`).
pub fn vlclua_get_libvlc(state: &mut LuaState, host: &dyn VlcObjectHost) -> VlcResult<usize> {
    let libvlc = host.get_this_libvlc().ok_or(VlcError::NoObj)?;
    vlclua_push_vlc_object(state, libvlc, VlcObjectKind::LibVlc, None)
}

/// Pushes the active playlist pointer as light userdata, or `nil` if unavailable
/// (`vlclua_get_playlist`).
pub fn vlclua_get_playlist(state: &mut LuaState, host: &dyn VlcObjectHost) -> usize {
    if let Some(playlist) = host.get_playlist_internal() {
        state.push_light_userdata(VlcObjectKind::Playlist, playlist);
    } else {
        state.push_nil();
    }
    1
}

/// Pushes the active player pointer as light userdata, or `nil` if unavailable
/// (`vlclua_get_player`).
pub fn vlclua_get_player(state: &mut LuaState, host: &dyn VlcObjectHost) -> usize {
    if let Some(player) = host.get_player_internal() {
        state.push_light_userdata(VlcObjectKind::Player, player);
    } else {
        state.push_nil();
    }
    1
}

/// Pushes the active video output wrapped as `vlc_object` with its release callback,
/// or `nil` if unavailable (`vlclua_get_vout`).
pub fn vlclua_get_vout(state: &mut LuaState, host: &mut dyn VlcObjectHost) -> VlcResult<usize> {
    if let Some((vout, release_fn)) = host.get_vout_internal() {
        vlclua_push_vlc_object(state, vout, VlcObjectKind::Vout, Some(release_fn))
    } else {
        state.push_nil();
        Ok(1)
    }
}

/// Pushes the active audio output wrapped as `vlc_object` with its release callback,
/// or `nil` if unavailable (`vlclua_get_aout`).
pub fn vlclua_get_aout(state: &mut LuaState, host: &mut dyn VlcObjectHost) -> VlcResult<usize> {
    if let Some((aout, release_fn)) = host.get_aout_internal() {
        vlclua_push_vlc_object(state, aout, VlcObjectKind::Aout, Some(release_fn))
    } else {
        state.push_nil();
        Ok(1)
    }
}

/// Dispatches a registered [`LuaObjectFn`] against `state` and `host`.
pub fn vlclua_dispatch_object_fn(
    func: LuaObjectFn,
    state: &mut LuaState,
    host: &mut dyn VlcObjectHost,
) -> VlcResult<usize> {
    match func {
        LuaObjectFn::Playlist => Ok(vlclua_get_playlist(state, host)),
        LuaObjectFn::Player => Ok(vlclua_get_player(state, host)),
        LuaObjectFn::LibVlc => vlclua_get_libvlc(state, host),
        LuaObjectFn::Vout => vlclua_get_vout(state, host),
        LuaObjectFn::Aout => vlclua_get_aout(state, host),
    }
}

/// Opens the `vlc.object` submodule on the parent table at the top of `state`
/// (`luaopen_object`).
pub fn luaopen_object(state: &mut LuaState) -> VlcResult<()> {
    state.push_new_table();
    state.register_object_fns(&VLCLUA_OBJECT_REG)?;
    state.set_subtable_field(LUA_OBJECT_MODULE_NAME)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug, Default)]
    struct MockHost {
        libvlc: Option<VlcObjectPtr>,
        playlist: Option<VlcObjectPtr>,
        player: Option<VlcObjectPtr>,
        vout: Option<VlcObjectPtr>,
        aout: Option<VlcObjectPtr>,
        vout_releases: Arc<AtomicUsize>,
        aout_releases: Arc<AtomicUsize>,
    }

    impl VlcObjectHost for MockHost {
        fn get_this_libvlc(&self) -> Option<VlcObjectPtr> {
            self.libvlc.clone()
        }

        fn get_playlist_internal(&self) -> Option<VlcObjectPtr> {
            self.playlist.clone()
        }

        fn get_player_internal(&self) -> Option<VlcObjectPtr> {
            self.player.clone()
        }

        fn get_vout_internal(&mut self) -> Option<(VlcObjectPtr, VlcObjectReleaseFn)> {
            let vout = self.vout.clone()?;
            let counter = Arc::clone(&self.vout_releases);
            Some((
                vout,
                Box::new(move |_| {
                    counter.fetch_add(1, Ordering::SeqCst);
                }),
            ))
        }

        fn get_aout_internal(&mut self) -> Option<(VlcObjectPtr, VlcObjectReleaseFn)> {
            let aout = self.aout.clone()?;
            let counter = Arc::clone(&self.aout_releases);
            Some((
                aout,
                Box::new(move |_| {
                    counter.fetch_add(1, Ordering::SeqCst);
                }),
            ))
        }
    }

    #[test]
    fn luaopen_object_registers_all_five_functions() {
        let mut state = LuaState::new();
        state.push_new_table(); // parent `vlc` table
        luaopen_object(&mut state).expect("luaopen_object should succeed");

        assert_eq!(state.stack_len(), 1);
        match state.top() {
            Some(LuaStackValue::Table(vlc_table)) => {
                let obj_table = vlc_table
                    .subtables
                    .get(LUA_OBJECT_MODULE_NAME)
                    .expect("vlc.object subtable must exist");
                assert_eq!(obj_table.functions.len(), VLCLUA_OBJECT_REG_NAMES.len());
                for name in VLCLUA_OBJECT_REG_NAMES {
                    let expected = LuaObjectFn::from_name(name).unwrap();
                    assert_eq!(obj_table.functions.get(name), Some(&expected));
                }
            }
            other => panic!("expected parent LuaTable, got {other:?}"),
        }
    }

    #[test]
    fn push_and_release_vlc_object_invokes_release_once_and_sets_hidden_metatable() {
        let releases = Arc::new(AtomicUsize::new(0));
        let releases_clone = Arc::clone(&releases);
        let obj: VlcObjectPtr = Arc::new(42_u32);

        let mut state = LuaState::new();
        let pushed = vlclua_push_vlc_object(
            &mut state,
            obj,
            VlcObjectKind::Vout,
            Some(Box::new(move |ptr| {
                assert_eq!(ptr.downcast_ref::<u32>(), Some(&42));
                releases_clone.fetch_add(1, Ordering::SeqCst);
            })),
        )
        .expect("push should succeed");
        assert_eq!(pushed, 1);

        let mt = state
            .metatable(VLC_OBJECT_METATABLE)
            .expect("vlc_object metatable must be registered");
        assert_eq!(
            mt.metatable_guard.as_deref(),
            Some(VLC_OBJECT_HIDDEN_METATABLE)
        );
        assert!(mt.has_gc);

        let ret = vlclua_release_vlc_object(&mut state).expect("release should succeed");
        assert_eq!(ret, 0);
        assert_eq!(state.stack_len(), 0);
        assert_eq!(releases.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn getters_return_nil_or_expected_object_wrappers() {
        let mut host = MockHost {
            libvlc: Some(Arc::new("libvlc-inst")),
            playlist: Some(Arc::new("playlist-inst")),
            player: None,
            vout: Some(Arc::new("vout-inst")),
            aout: None,
            ..Default::default()
        };
        let mut state = LuaState::new();

        assert_eq!(vlclua_get_player(&mut state, &host), 1);
        assert!(matches!(state.pop_value(), Some(LuaStackValue::Nil)));

        assert_eq!(vlclua_get_playlist(&mut state, &host), 1);
        assert!(matches!(
            state.pop_value(),
            Some(LuaStackValue::LightUserdata {
                kind: VlcObjectKind::Playlist,
                ..
            })
        ));

        assert_eq!(
            vlclua_get_libvlc(&mut state, &host).expect("libvlc present"),
            1
        );
        match state.pop_value() {
            Some(LuaStackValue::Userdata { metatable, inner }) => {
                assert_eq!(metatable.as_deref(), Some(VLC_OBJECT_METATABLE));
                assert_eq!(inner.kind(), VlcObjectKind::LibVlc);
                assert!(!inner.has_release_fn());
            }
            other => panic!("expected Userdata for libvlc, got {other:?}"),
        }

        assert_eq!(
            vlclua_get_aout(&mut state, &mut host).expect("aout check"),
            1
        );
        assert!(matches!(state.pop_value(), Some(LuaStackValue::Nil)));

        assert_eq!(
            vlclua_get_vout(&mut state, &mut host).expect("vout present"),
            1
        );
        assert_eq!(host.vout_releases.load(Ordering::SeqCst), 0);
        // Dropping the popped userdata triggers __gc release automatically.
        drop(state.pop_value());
        assert_eq!(host.vout_releases.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn release_rejects_missing_or_wrong_userdata() {
        let mut state = LuaState::new();
        assert_eq!(vlclua_release_vlc_object(&mut state), Err(VlcError::InvalidArg(
            "stack index 1 out of bounds (len=0)".to_string()
        )));

        state.push_nil();
        assert_eq!(vlclua_release_vlc_object(&mut state), Err(VlcError::BadVar));
    }
}
