//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/shared_input_item.hpp`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/util/shared_input_item.hpp` (GPL-2.0-or-later)
//! - `vlc::vlc_shared_data_ptr` semantics from `include/vlc_cxx_helpers.hpp` (LGPL-2.1-or-later)
//! - `input_item_t` core fields from `include/vlc_input_item.h` (LGPL-2.1-or-later)
//!
//! Provides `SharedInputItem`, a reference-counted smart handle over `InputItem`
//! with pointer-identity equality, explicit hold/release semantics, and a safe
//! pure-Rust equivalent of `Q_DECLARE_METATYPE(SharedInputItem)`.

use std::any::{Any, TypeId};
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Dummy URI used for node/directory input items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// Placeholder duration for items with no known duration at creation time (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Duration sentinel for items with a known indefinite/live duration (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Registered Qt meta-type name corresponding to `Q_DECLARE_METATYPE(SharedInputItem)`.
pub const SHARED_INPUT_ITEM_META_TYPE_NAME: &str = "SharedInputItem";

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

impl InputItemType {
    /// Total number of `input_item_type_e` variants (`ITEM_TYPE_NUMBER`).
    pub const COUNT: usize = 8;
}

/// Option flags for `InputItem` (`enum input_item_option_e`).
pub mod input_item_option {
    /// Allow VLC to trust the given option (`VLC_INPUT_OPTION_TRUSTED`).
    pub const TRUSTED: u32 = 0x002;
    /// Add the option unless the same option is already present (`VLC_INPUT_OPTION_UNIQUE`).
    pub const UNIQUE: u32 = 0x100;
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InputItemOption {
    option: String,
    flags: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InputItemInner {
    name: String,
    uri: String,
    options: Vec<InputItemOption>,
    duration: VlcTick,
    meta: VlcMeta,
    item_type: InputItemType,
    net: bool,
}

/// Pure-Rust thread-safe representation of VLC's `input_item_t`.
///
/// Mirrors the lock-protected state of `struct input_item_t` so multiple
/// `SharedInputItem` handles can share and inspect/update the item safely.
#[derive(Debug)]
pub struct InputItem {
    inner: Mutex<InputItemInner>,
}

impl InputItem {
    /// Creates a new `InputItem` with the given URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self::with_type(
            uri,
            name,
            InputItemType::Unknown,
            INPUT_DURATION_UNSET,
            false,
        )
    }

    /// Creates a new `InputItem` with explicit type, duration, and network flag.
    pub fn with_type(
        uri: impl Into<String>,
        name: impl Into<String>,
        item_type: InputItemType,
        duration: VlcTick,
        net: bool,
    ) -> Self {
        let is_net = net || item_type == InputItemType::Stream;
        Self {
            inner: Mutex::new(InputItemInner {
                name: name.into(),
                uri: uri.into(),
                options: Vec::new(),
                duration,
                meta: VlcMeta::new(),
                item_type,
                net: is_net,
            }),
        }
    }

    /// Returns the item's display name (`psz_name`).
    pub fn name(&self) -> String {
        self.lock_inner().name.clone()
    }

    /// Updates the item's display name (`input_item_SetName`).
    pub fn set_name(&self, name: impl Into<String>) {
        self.lock_inner().name = name.into();
    }

    /// Returns the item's MRL/URI (`psz_uri`).
    pub fn uri(&self) -> String {
        self.lock_inner().uri.clone()
    }

    /// Updates the item's MRL/URI.
    pub fn set_uri(&self, uri: impl Into<String>) {
        self.lock_inner().uri = uri.into();
    }

    /// Returns the item's duration in VLC ticks (`i_duration`).
    pub fn duration(&self) -> VlcTick {
        self.lock_inner().duration
    }

    /// Sets the item's duration in VLC ticks.
    pub fn set_duration(&self, duration: VlcTick) {
        self.lock_inner().duration = duration;
    }

    /// Returns the item's `InputItemType` (`i_type`).
    pub fn item_type(&self) -> InputItemType {
        self.lock_inner().item_type
    }

    /// Returns whether this item is a network/stream item (`b_net`).
    pub fn is_net(&self) -> bool {
        self.lock_inner().net
    }

    /// Adds an option string with `input_item_option` flags.
    pub fn add_option(&self, option: impl Into<String>, flags: u32) {
        let option = option.into();
        let mut inner = self.lock_inner();
        if (flags & input_item_option::UNIQUE) != 0
            && inner.options.iter().any(|existing| existing.option == option)
        {
            return;
        }
        inner.options.push(InputItemOption { option, flags });
    }

    /// Returns a snapshot of all `(option, flags)` pairs attached to the item.
    pub fn options(&self) -> Vec<(String, u32)> {
        self.lock_inner()
            .options
            .iter()
            .map(|o| (o.option.clone(), o.flags))
            .collect()
    }

    /// Copies options from `parent` into `self` (`input_item_CopyOptions`).
    pub fn copy_options_from(&self, parent: &InputItem) {
        if std::ptr::eq(self, parent) {
            return;
        }
        let parent_opts = parent.lock_inner().options.clone();
        let mut inner = self.lock_inner();
        inner.options.extend(parent_opts);
    }

    /// Sets a metadata key/value on the item's `VlcMeta`.
    pub fn set_meta(&self, key: impl Into<String>, value: impl Into<String>) {
        self.lock_inner().meta.set(key, value);
    }

    /// Gets a metadata value by key from the item's `VlcMeta`.
    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.lock_inner().meta.get(key).map(str::to_owned)
    }

    /// Returns a cloned snapshot of the item's metadata map.
    pub fn meta(&self) -> VlcMeta {
        self.lock_inner().meta.clone()
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, InputItemInner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Safe pure-Rust RAII wrapper mirroring `::vlc::vlc_shared_data_ptr<T, Hold, Release>`.
///
/// Cloning increments the shared reference count (`Hold`), and dropping
/// decrements it (`Release`). Equality compares shared pointer identity,
/// matching `vlc_shared_data_ptr::operator==`.
pub struct VlcSharedDataPtr<T> {
    ptr: Option<Arc<T>>,
}

impl<T> VlcSharedDataPtr<T> {
    /// Creates an empty/null shared pointer (`vlc_shared_data_ptr(nullptr)`).
    pub const fn null() -> Self {
        Self { ptr: None }
    }

    /// Allocates and wraps a newly owned `T` with initial reference count 1.
    pub fn new(value: T) -> Self {
        Self {
            ptr: Some(Arc::new(value)),
        }
    }

    /// Wraps an optional `Arc<T>`, mirroring `vlc_shared_data_ptr(T *ptr, bool hold)`.
    ///
    /// When `hold` is `true`, increments the reference count (preserves caller's
    /// ownership). When `hold` is `false`, takes ownership from `slot` (leaving
    /// `slot` as `None`).
    pub fn from_shared(slot: &mut Option<Arc<T>>, hold: bool) -> Self {
        if hold {
            Self { ptr: slot.clone() }
        } else {
            Self { ptr: slot.take() }
        }
    }

    /// Wraps an existing `Arc<T>` directly (ownership transferred into the handle).
    pub fn from_arc(arc: Arc<T>) -> Self {
        Self { ptr: Some(arc) }
    }

    /// Returns `true` if this handle is empty/null.
    pub fn is_null(&self) -> bool {
        self.ptr.is_none()
    }

    /// Returns `true` if this handle points to a resource (`explicit operator bool()`).
    pub fn is_valid(&self) -> bool {
        self.ptr.is_some()
    }

    /// Borrows the underlying resource (`get()`).
    pub fn get(&self) -> Option<&T> {
        self.ptr.as_deref()
    }

    /// Borrows the underlying `Arc<T>`.
    pub fn as_arc(&self) -> Option<&Arc<T>> {
        self.ptr.as_ref()
    }

    /// Returns the current strong reference count (`0` when null).
    pub fn strong_count(&self) -> usize {
        self.ptr.as_ref().map_or(0, Arc::strong_count)
    }

    /// Resets the held resource (`reset(newptr, hold)`).
    ///
    /// If `hold` is `true`, clones the handle from `new_slot`. If `hold` is `false`,
    /// transfers ownership out of `new_slot` into `self` and releases the previous
    /// resource if any.
    pub fn reset(&mut self, new_slot: &mut Option<Arc<T>>, hold: bool) {
        let next = if hold {
            new_slot.clone()
        } else {
            new_slot.take()
        };
        self.ptr = next;
    }

    /// Releases the currently held resource, resetting the handle to null.
    pub fn clear(&mut self) {
        self.ptr = None;
    }

    /// Detaches and returns the inner `Option<Arc<T>>`, leaving `self` null.
    pub fn take(&mut self) -> Option<Arc<T>> {
        self.ptr.take()
    }
}

impl<T> Default for VlcSharedDataPtr<T> {
    fn default() -> Self {
        Self::null()
    }
}

impl<T> Clone for VlcSharedDataPtr<T> {
    fn clone(&self) -> Self {
        Self {
            ptr: self.ptr.clone(),
        }
    }
}

impl<T> PartialEq for VlcSharedDataPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.ptr, &other.ptr) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl<T> Eq for VlcSharedDataPtr<T> {}

impl<T: fmt::Debug> fmt::Debug for VlcSharedDataPtr<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcSharedDataPtr")
            .field("is_valid", &self.is_valid())
            .field("strong_count", &self.strong_count())
            .field("value", &self.ptr)
            .finish()
    }
}

impl<T> From<Arc<T>> for VlcSharedDataPtr<T> {
    fn from(arc: Arc<T>) -> Self {
        Self::from_arc(arc)
    }
}

impl<T> From<Option<Arc<T>>> for VlcSharedDataPtr<T> {
    fn from(ptr: Option<Arc<T>>) -> Self {
        Self { ptr }
    }
}

/// Shared reference-counted handle to an `InputItem`.
///
/// Direct port of:
/// ```cpp
/// using SharedInputItem = ::vlc::vlc_shared_data_ptr<input_item_t,
///                                                    &input_item_Hold,
///                                                    &input_item_Release>;
/// ```
pub type SharedInputItem = VlcSharedDataPtr<InputItem>;

/// Explicit `input_item_Hold` counterpart returning an incremented handle.
pub fn input_item_hold(item: &SharedInputItem) -> SharedInputItem {
    item.clone()
}

/// Explicit `input_item_Release` counterpart dropping one handle reference.
pub fn input_item_release(item: SharedInputItem) {
    drop(item);
}

/// Type-erased container mirroring Qt `QVariant` storage for `Q_DECLARE_METATYPE` types.
#[derive(Debug)]
pub struct MetaVariant {
    type_name: &'static str,
    value: Box<dyn Any + Send + Sync>,
}

impl MetaVariant {
    /// Wraps a `QtMetaType` value into a `MetaVariant`.
    pub fn from_value<T: QtMetaType>(value: T) -> Self {
        Self {
            type_name: T::META_TYPE_NAME,
            value: Box::new(value),
        }
    }

    /// Returns the registered meta-type name.
    pub const fn type_name(&self) -> &'static str {
        self.type_name
    }

    /// Returns the runtime `TypeId` of the stored value.
    pub fn type_id(&self) -> TypeId {
        (*self.value).type_id()
    }

    /// Attempts to borrow the contained value as `T`.
    pub fn downcast_ref<T: QtMetaType>(&self) -> Option<&T> {
        self.value.downcast_ref::<T>()
    }

    /// Clones out the contained value if it matches `T`.
    pub fn to_value<T: QtMetaType>(&self) -> Option<T> {
        self.downcast_ref::<T>().cloned()
    }
}

/// Trait equivalent of Qt's `Q_DECLARE_METATYPE(T)` registration contract.
pub trait QtMetaType: Default + Clone + Send + Sync + 'static {
    /// Symbolic C++ / Qt meta-type name.
    const META_TYPE_NAME: &'static str;

    /// Returns the Rust `TypeId` acting as the unique meta-type identifier.
    fn meta_type_id() -> TypeId {
        TypeId::of::<Self>()
    }

    /// Boxes `self` into a type-erased `MetaVariant`.
    fn into_meta_variant(self) -> MetaVariant {
        MetaVariant::from_value(self)
    }

    /// Extracts a cloned `Self` from a `MetaVariant` if types match.
    fn from_meta_variant(variant: &MetaVariant) -> Option<Self> {
        variant.to_value::<Self>()
    }
}

impl QtMetaType for SharedInputItem {
    const META_TYPE_NAME: &'static str = SHARED_INPUT_ITEM_META_TYPE_NAME;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_default_and_hold_release_refcounting() {
        let empty = SharedInputItem::default();
        assert!(empty.is_null());
        assert!(!empty.is_valid());
        assert_eq!(empty.strong_count(), 0);
        assert_eq!(empty, SharedInputItem::null());

        let item = SharedInputItem::new(InputItem::with_type(
            "file:///media/clip.mkv",
            "clip.mkv",
            InputItemType::File,
            vlc_tick_from_sec(120),
            false,
        ));
        assert!(item.is_valid());
        assert_eq!(item.strong_count(), 1);

        let held = input_item_hold(&item);
        assert_eq!(item.strong_count(), 2);
        assert_eq!(held, item);

        input_item_release(held);
        assert_eq!(item.strong_count(), 1);
    }

    #[test]
    fn pointer_identity_equality_and_reset_semantics() {
        let a = SharedInputItem::new(InputItem::new("file:///a.mp4", "a"));
        let b = SharedInputItem::new(InputItem::new("file:///a.mp4", "a"));
        assert_ne!(a, b);

        let mut slot = a.as_arc().cloned();
        let mut target = SharedInputItem::null();
        target.reset(&mut slot, true);
        assert_eq!(target, a);
        assert!(slot.is_some());
        assert_eq!(a.strong_count(), 3);

        target.reset(&mut slot, false);
        assert!(slot.is_none());
        assert_eq!(target, a);
        assert_eq!(a.strong_count(), 2);

        target.clear();
        assert!(target.is_null());
        assert_eq!(a.strong_count(), 1);
    }

    #[test]
    fn input_item_shared_mutation_and_options() {
        let primary = SharedInputItem::new(InputItem::new(INPUT_ITEM_URI_NOP, "Root"));
        let secondary = primary.clone();

        let inner_ref = primary.get().expect("valid item");
        inner_ref.set_name("Playlist Node");
        inner_ref.set_duration(INPUT_DURATION_INDEFINITE);
        inner_ref.set_meta("title", "Live Radio");
        inner_ref.add_option(":no-video", input_item_option::UNIQUE);
        inner_ref.add_option(":no-video", input_item_option::UNIQUE);

        let view = secondary.get().expect("shared item");
        assert_eq!(view.name(), "Playlist Node");
        assert_eq!(view.duration(), INPUT_DURATION_INDEFINITE);
        assert_eq!(view.get_meta("title").as_deref(), Some("Live Radio"));
        assert_eq!(view.options().len(), 1);
    }

    #[test]
    fn qt_metatype_registration_and_variant_roundtrip() {
        assert_eq!(SharedInputItem::META_TYPE_NAME, "SharedInputItem");
        assert_eq!(
            SharedInputItem::meta_type_id(),
            TypeId::of::<SharedInputItem>()
        );

        let item = SharedInputItem::new(InputItem::with_type(
            "https://example.org/stream.m3u8",
            "Stream",
            InputItemType::Stream,
            INPUT_DURATION_INDEFINITE,
            false,
        ));
        assert!(item.get().expect("stream item").is_net());

        let variant = item.clone().into_meta_variant();
        assert_eq!(variant.type_name(), SHARED_INPUT_ITEM_META_TYPE_NAME);
        assert_eq!(variant.type_id(), SharedInputItem::meta_type_id());

        let restored = SharedInputItem::from_meta_variant(&variant)
            .expect("variant should downcast to SharedInputItem");
        assert_eq!(restored, item);
        assert_eq!(item.strong_count(), 3);
    }
}
