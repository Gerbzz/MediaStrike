//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/Ebml_dispatcher.hpp`.
//!
//! Original C++ header:
//! - Copyright (C) 2016 VLC authors, VideoLAN, Videolabs SAS
//! - Authors: Filip Roseen <filip@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides a sorted, binary-searched EBML element type dispatcher (`EbmlTypeDispatcher`),
//! a safe mutable variant (`EbmlWritableTypeDispatcher`) replacing `const_cast`, and
//! `EbmlProcessorEntry` ordered by `(length, value)` of `EbmlId`.

use crate::prelude::*;
use std::any::{Any, TypeId};
use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

/// EBML element identifier (`libebml::EbmlId`) consisting of its encoded value
/// and octet length (1..=4 bytes).
///
/// Ordered lexicographically by `(length, value)`, matching `operator<` on
/// `EbmlProcessorEntry` in `Ebml_dispatcher.hpp`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct EbmlId {
    value: u32,
    length: u8,
}

impl EbmlId {
    /// Creates a new `EbmlId` from raw value and octet length.
    pub const fn new(value: u32, length: u8) -> Self {
        Self { value, length }
    }

    /// Creates a validated `EbmlId`, enforcing EBML ID octet length in `1..=4`.
    pub fn try_new(value: u32, length: u8) -> VlcResult<Self> {
        if !(1..=4).contains(&length) {
            return Err(VlcError::InvalidArg(format!(
                "invalid EBML ID length {length}: expected 1..=4"
            )));
        }
        Ok(Self { value, length })
    }

    /// Returns the raw packed ID value (`EbmlId::GetValue()`).
    pub const fn get_value(&self) -> u32 {
        self.value
    }

    /// Returns the ID length in octets (`EbmlId::GetLength()`).
    pub const fn get_length(&self) -> usize {
        self.length as usize
    }
}

impl Ord for EbmlId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.length
            .cmp(&other.length)
            .then_with(|| self.value.cmp(&other.value))
    }
}

impl PartialOrd for EbmlId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Helper trait enabling safe runtime downcasting from `&dyn EbmlElement` and
/// `&mut dyn EbmlElement`.
pub trait AsAny: Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Base trait for EBML elements dispatched by [`EbmlTypeDispatcher`].
pub trait EbmlElement: Any {
    /// Returns the element's EBML identifier.
    fn ebml_id(&self) -> &EbmlId;

    /// Returns `true` if this element is an unrecognized `EbmlDummy` placeholder.
    ///
    /// In C++, `Ebml_dispatcher.hpp` checks `cit->p_ebmlid == eb.p_ebmlid` so that
    /// an `EbmlDummy` instance (whose `EbmlId` is per-instance rather than the
    /// static `EBML_ID(Type)` singleton) falls through to the default handler
    /// rather than being `static_cast` to a concrete `EbmlElement` subclass.
    fn is_dummy(&self) -> bool {
        false
    }
}

impl<T: EbmlElement> AsAny for T {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl AsAny for dyn EbmlElement {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl dyn EbmlElement {
    /// Upcasts this trait object reference to `&dyn Any` for runtime downcasting.
    pub fn as_any(&self) -> &dyn Any {
        self
    }

    /// Upcasts this mutable trait object reference to `&mut dyn Any` for runtime downcasting.
    pub fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Marker trait for concrete typed EBML elements with a static `EBML_ID`.
pub trait EbmlTypedElement: EbmlElement + Sized + 'static {
    const EBML_ID: EbmlId;
}

/// Placeholder EBML element for unrecognized IDs (`libebml::EbmlDummy`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EbmlDummy {
    pub id: EbmlId,
    pub data: Vec<u8>,
}

impl EbmlDummy {
    pub fn new(id: EbmlId, data: Vec<u8>) -> Self {
        Self { id, data }
    }
}

impl EbmlElement for EbmlDummy {
    fn ebml_id(&self) -> &EbmlId {
        &self.id
    }

    fn is_dummy(&self) -> bool {
        true
    }
}

/// Generic concrete EBML leaf element for untyped ID-based dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EbmlGenericElement {
    pub id: EbmlId,
    pub data: Vec<u8>,
}

impl EbmlGenericElement {
    pub fn new(id: EbmlId, data: Vec<u8>) -> Self {
        Self { id, data }
    }
}

impl EbmlElement for EbmlGenericElement {
    fn ebml_id(&self) -> &EbmlId {
        &self.id
    }
}

/// Container EBML element holding ordered child elements (`libebml::EbmlMaster`).
pub struct EbmlMaster {
    pub id: EbmlId,
    children: Vec<Box<dyn EbmlElement>>,
}

impl EbmlMaster {
    pub fn new(id: EbmlId) -> Self {
        Self {
            id,
            children: Vec::new(),
        }
    }

    pub fn push<E: EbmlElement + 'static>(&mut self, child: E) {
        self.children.push(Box::new(child));
    }

    pub fn push_boxed(&mut self, child: Box<dyn EbmlElement>) {
        self.children.push(child);
    }

    pub fn children(&self) -> &[Box<dyn EbmlElement>] {
        &self.children
    }

    pub fn children_mut(&mut self) -> &mut [Box<dyn EbmlElement>] {
        &mut self.children
    }

    pub fn len(&self) -> usize {
        self.children.len()
    }

    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }
}

impl EbmlElement for EbmlMaster {
    fn ebml_id(&self) -> &EbmlId {
        &self.id
    }
}

impl fmt::Debug for EbmlMaster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EbmlMaster")
            .field("id", &self.id)
            .field("children_len", &self.children.len())
            .finish()
    }
}

/// Stateless function-pointer callback matching `EbmlProcessorEntry::EbmlProcessor`.
pub type EbmlProcessor<P> = fn(&dyn EbmlElement, &mut P);

/// Callback representation supporting both zero-allocation function pointers
/// and type-erased closures for typed element dispatch.
pub enum EbmlCallback<P> {
    Fn(EbmlProcessor<P>),
    Closure(Arc<dyn Fn(&dyn EbmlElement, &mut P) + Send + Sync>),
}

impl<P> EbmlCallback<P> {
    /// Invokes the callback with the given element and mutable payload.
    pub fn call(&self, element: &dyn EbmlElement, payload: &mut P) {
        match self {
            Self::Fn(f) => f(element, payload),
            Self::Closure(c) => c(element, payload),
        }
    }
}

impl<P> Clone for EbmlCallback<P> {
    fn clone(&self) -> Self {
        match self {
            Self::Fn(f) => Self::Fn(*f),
            Self::Closure(c) => Self::Closure(Arc::clone(c)),
        }
    }
}

impl<P> fmt::Debug for EbmlCallback<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fn(_) => f.write_str("EbmlCallback::Fn(..)"),
            Self::Closure(_) => f.write_str("EbmlCallback::Closure(..)"),
        }
    }
}

impl<P> From<EbmlProcessor<P>> for EbmlCallback<P> {
    fn from(f: EbmlProcessor<P>) -> Self {
        Self::Fn(f)
    }
}

/// Entry mapping an [`EbmlId`] (and optional concrete `TypeId`) to a callback,
/// corresponding to `EbmlProcessorEntry` in `Ebml_dispatcher.hpp`.
pub struct EbmlProcessorEntry<P> {
    pub ebml_id: EbmlId,
    pub expected_type_id: Option<TypeId>,
    pub callback: EbmlCallback<P>,
}

impl<P> EbmlProcessorEntry<P> {
    /// Creates an entry dispatching any non-dummy element matching `ebml_id`.
    pub fn new(ebml_id: EbmlId, callback: EbmlProcessor<P>) -> Self {
        Self {
            ebml_id,
            expected_type_id: None,
            callback: EbmlCallback::Fn(callback),
        }
    }

    /// Creates an entry backed by a closure for elements matching `ebml_id`.
    pub fn with_closure<F>(ebml_id: EbmlId, callback: F) -> Self
    where
        F: Fn(&dyn EbmlElement, &mut P) + Send + Sync + 'static,
    {
        Self {
            ebml_id,
            expected_type_id: None,
            callback: EbmlCallback::Closure(Arc::new(callback)),
        }
    }

    /// Creates a strictly typed entry for `T: EbmlTypedElement`, matching both
    /// `T::EBML_ID` and `TypeId::of::<T>()`.
    pub fn with_type<T: EbmlTypedElement>(callback: fn(&T, &mut P)) -> Self
    where
        P: 'static,
    {
        Self {
            ebml_id: T::EBML_ID,
            expected_type_id: Some(TypeId::of::<T>()),
            callback: EbmlCallback::Closure(Arc::new(move |el, payload| {
                if let Some(typed) = el.as_any().downcast_ref::<T>() {
                    callback(typed, payload);
                }
            })),
        }
    }
}

impl<P> Clone for EbmlProcessorEntry<P> {
    fn clone(&self) -> Self {
        Self {
            ebml_id: self.ebml_id,
            expected_type_id: self.expected_type_id,
            callback: self.callback.clone(),
        }
    }
}

impl<P> fmt::Debug for EbmlProcessorEntry<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EbmlProcessorEntry")
            .field("ebml_id", &self.ebml_id)
            .field("expected_type_id", &self.expected_type_id)
            .field("callback", &self.callback)
            .finish()
    }
}

impl<P> PartialEq for EbmlProcessorEntry<P> {
    fn eq(&self, other: &Self) -> bool {
        self.ebml_id == other.ebml_id
    }
}

impl<P> Eq for EbmlProcessorEntry<P> {}

impl<P> PartialOrd for EbmlProcessorEntry<P> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<P> Ord for EbmlProcessorEntry<P> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ebml_id.cmp(&other.ebml_id)
    }
}

/// Sorted binary-search EBML element dispatcher, porting `EbmlTypeDispatcher`.
pub struct EbmlTypeDispatcher<P> {
    processors: Vec<EbmlProcessorEntry<P>>,
    default_handler: Option<EbmlCallback<P>>,
    sorted: bool,
}

impl<P> Default for EbmlTypeDispatcher<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P> Clone for EbmlTypeDispatcher<P> {
    fn clone(&self) -> Self {
        Self {
            processors: self.processors.clone(),
            default_handler: self.default_handler.clone(),
            sorted: self.sorted,
        }
    }
}

impl<P> fmt::Debug for EbmlTypeDispatcher<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EbmlTypeDispatcher")
            .field("processors", &self.processors)
            .field("has_default_handler", &self.default_handler.is_some())
            .field("sorted", &self.sorted)
            .finish()
    }
}

impl<P> EbmlTypeDispatcher<P> {
    /// Creates an empty dispatcher with no default handler.
    pub fn new() -> Self {
        Self {
            processors: Vec::new(),
            default_handler: None,
            sorted: true,
        }
    }

    /// Registers a processor entry (`EbmlTypeDispatcher::insert`).
    pub fn insert(&mut self, data: EbmlProcessorEntry<P>) {
        self.processors.push(data);
        self.sorted = self.processors.len() <= 1;
    }

    /// Registers a function-pointer callback for `id`.
    pub fn insert_fn(&mut self, id: EbmlId, callback: EbmlProcessor<P>) {
        self.insert(EbmlProcessorEntry::new(id, callback));
    }

    /// Registers a strictly typed handler for `T: EbmlTypedElement` (`E_CASE` equivalent).
    pub fn insert_typed<T: EbmlTypedElement>(&mut self, callback: fn(&T, &mut P))
    where
        P: 'static,
    {
        self.insert(EbmlProcessorEntry::with_type::<T>(callback));
    }

    /// Registers the fallback handler invoked when no processor matches (`set_default_handler`).
    pub fn set_default_handler(&mut self, callback: EbmlProcessor<P>) {
        self.default_handler = Some(EbmlCallback::Fn(callback));
    }

    /// Registers a closure fallback handler (`E_CASE_DEFAULT` with closure).
    pub fn set_default_closure<F>(&mut self, callback: F)
    where
        F: Fn(&dyn EbmlElement, &mut P) + Send + Sync + 'static,
    {
        self.default_handler = Some(EbmlCallback::Closure(Arc::new(callback)));
    }

    /// Clears the default fallback handler.
    pub fn clear_default_handler(&mut self) {
        self.default_handler = None;
    }

    /// Sorts registered processors by `EbmlId` (`EbmlTypeDispatcher::on_create`).
    pub fn on_create(&mut self) {
        self.processors.sort();
        self.sorted = true;
    }

    /// Returns the number of registered processor entries.
    pub fn len(&self) -> usize {
        self.processors.len()
    }

    /// Returns `true` if no processor entries are registered.
    pub fn is_empty(&self) -> bool {
        self.processors.is_empty()
    }

    /// Returns `true` if the internal processor table is sorted for binary search.
    pub fn is_sorted(&self) -> bool {
        self.sorted
    }

    /// Iterates over all direct children of `master` and dispatches each via [`Self::send`].
    pub fn iterate(&self, master: &EbmlMaster, payload: &mut P) {
        for child in master.children() {
            self.send(child.as_ref(), payload);
        }
    }

    /// Dispatches a single `element` to its matching processor or `default_handler`.
    ///
    /// Returns `true` if a processor or `default_handler` handled the element,
    /// or `false` if no match was found and no `default_handler` is installed.
    pub fn send(&self, element: &dyn EbmlElement, payload: &mut P) -> bool {
        let target_id = element.ebml_id();

        if !element.is_dummy() {
            let candidate = if self.sorted {
                let idx = self.processors.partition_point(|e| &e.ebml_id < target_id);
                self.processors.get(idx).filter(|e| &e.ebml_id == target_id)
            } else {
                self.processors.iter().find(|e| &e.ebml_id == target_id)
            };

            if let Some(entry) = candidate {
                let type_matches = match entry.expected_type_id {
                    Some(tid) => (*element.as_any()).type_id() == tid,
                    None => true,
                };
                if type_matches {
                    entry.callback.call(element, payload);
                    return true;
                }
            }
        }

        if let Some(ref default_handler) = self.default_handler {
            default_handler.call(element, payload);
            return true;
        }

        false
    }
}

/// Stateless mutable function-pointer callback for `E_CASE_WRITABLE` dispatch.
pub type EbmlWritableProcessor<P> = fn(&mut dyn EbmlElement, &mut P);

/// Mutable callback representation for [`EbmlWritableTypeDispatcher`].
pub enum EbmlWritableCallback<P> {
    Fn(EbmlWritableProcessor<P>),
    Closure(Arc<dyn Fn(&mut dyn EbmlElement, &mut P) + Send + Sync>),
}

impl<P> EbmlWritableCallback<P> {
    pub fn call(&self, element: &mut dyn EbmlElement, payload: &mut P) {
        match self {
            Self::Fn(f) => f(element, payload),
            Self::Closure(c) => c(element, payload),
        }
    }
}

impl<P> Clone for EbmlWritableCallback<P> {
    fn clone(&self) -> Self {
        match self {
            Self::Fn(f) => Self::Fn(*f),
            Self::Closure(c) => Self::Closure(Arc::clone(c)),
        }
    }
}

impl<P> fmt::Debug for EbmlWritableCallback<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fn(_) => f.write_str("EbmlWritableCallback::Fn(..)"),
            Self::Closure(_) => f.write_str("EbmlWritableCallback::Closure(..)"),
        }
    }
}

/// Mutable processor entry for [`EbmlWritableTypeDispatcher`].
pub struct EbmlWritableProcessorEntry<P> {
    pub ebml_id: EbmlId,
    pub expected_type_id: Option<TypeId>,
    pub callback: EbmlWritableCallback<P>,
}

impl<P> EbmlWritableProcessorEntry<P> {
    pub fn new(ebml_id: EbmlId, callback: EbmlWritableProcessor<P>) -> Self {
        Self {
            ebml_id,
            expected_type_id: None,
            callback: EbmlWritableCallback::Fn(callback),
        }
    }

    pub fn with_type<T: EbmlTypedElement>(callback: fn(&mut T, &mut P)) -> Self
    where
        P: 'static,
    {
        Self {
            ebml_id: T::EBML_ID,
            expected_type_id: Some(TypeId::of::<T>()),
            callback: EbmlWritableCallback::Closure(Arc::new(move |el, payload| {
                if let Some(typed) = el.as_any_mut().downcast_mut::<T>() {
                    callback(typed, payload);
                }
            })),
        }
    }
}

impl<P> Clone for EbmlWritableProcessorEntry<P> {
    fn clone(&self) -> Self {
        Self {
            ebml_id: self.ebml_id,
            expected_type_id: self.expected_type_id,
            callback: self.callback.clone(),
        }
    }
}

impl<P> fmt::Debug for EbmlWritableProcessorEntry<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EbmlWritableProcessorEntry")
            .field("ebml_id", &self.ebml_id)
            .field("expected_type_id", &self.expected_type_id)
            .field("callback", &self.callback)
            .finish()
    }
}

impl<P> PartialEq for EbmlWritableProcessorEntry<P> {
    fn eq(&self, other: &Self) -> bool {
        self.ebml_id == other.ebml_id
    }
}

impl<P> Eq for EbmlWritableProcessorEntry<P> {}

impl<P> PartialOrd for EbmlWritableProcessorEntry<P> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<P> Ord for EbmlWritableProcessorEntry<P> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ebml_id.cmp(&other.ebml_id)
    }
}

/// Safe mutable EBML element dispatcher corresponding to `E_CASE_WRITABLE`
/// without requiring `const_cast`.
pub struct EbmlWritableTypeDispatcher<P> {
    processors: Vec<EbmlWritableProcessorEntry<P>>,
    default_handler: Option<EbmlWritableCallback<P>>,
    sorted: bool,
}

impl<P> Default for EbmlWritableTypeDispatcher<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P> Clone for EbmlWritableTypeDispatcher<P> {
    fn clone(&self) -> Self {
        Self {
            processors: self.processors.clone(),
            default_handler: self.default_handler.clone(),
            sorted: self.sorted,
        }
    }
}

impl<P> fmt::Debug for EbmlWritableTypeDispatcher<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EbmlWritableTypeDispatcher")
            .field("processors", &self.processors)
            .field("has_default_handler", &self.default_handler.is_some())
            .field("sorted", &self.sorted)
            .finish()
    }
}

impl<P> EbmlWritableTypeDispatcher<P> {
    pub fn new() -> Self {
        Self {
            processors: Vec::new(),
            default_handler: None,
            sorted: true,
        }
    }

    pub fn insert(&mut self, data: EbmlWritableProcessorEntry<P>) {
        self.processors.push(data);
        self.sorted = self.processors.len() <= 1;
    }

    pub fn insert_fn(&mut self, id: EbmlId, callback: EbmlWritableProcessor<P>) {
        self.insert(EbmlWritableProcessorEntry::new(id, callback));
    }

    pub fn insert_typed<T: EbmlTypedElement>(&mut self, callback: fn(&mut T, &mut P))
    where
        P: 'static,
    {
        self.insert(EbmlWritableProcessorEntry::with_type::<T>(callback));
    }

    pub fn set_default_handler(&mut self, callback: EbmlWritableProcessor<P>) {
        self.default_handler = Some(EbmlWritableCallback::Fn(callback));
    }

    pub fn set_default_closure<F>(&mut self, callback: F)
    where
        F: Fn(&mut dyn EbmlElement, &mut P) + Send + Sync + 'static,
    {
        self.default_handler = Some(EbmlWritableCallback::Closure(Arc::new(callback)));
    }

    pub fn on_create(&mut self) {
        self.processors.sort();
        self.sorted = true;
    }

    pub fn iterate_mut(&self, master: &mut EbmlMaster, payload: &mut P) {
        for child in master.children_mut() {
            self.send_mut(child.as_mut(), payload);
        }
    }

    pub fn send_mut(&self, element: &mut dyn EbmlElement, payload: &mut P) -> bool {
        let target_id = *element.ebml_id();

        if !element.is_dummy() {
            let candidate = if self.sorted {
                let idx = self.processors.partition_point(|e| e.ebml_id < target_id);
                self.processors.get(idx).filter(|e| e.ebml_id == target_id)
            } else {
                self.processors.iter().find(|e| e.ebml_id == target_id)
            };

            if let Some(entry) = candidate {
                let type_matches = match entry.expected_type_id {
                    Some(tid) => (*element.as_any()).type_id() == tid,
                    None => true,
                };
                if type_matches {
                    entry.callback.call(element, payload);
                    return true;
                }
            }
        }

        if let Some(ref default_handler) = self.default_handler {
            default_handler.call(element, payload);
            return true;
        }

        false
    }
}

/// Registers an immutable typed EBML handler (`E_CASE` macro equivalent).
#[macro_export]
macro_rules! e_case {
    ($dispatcher:expr, $ebml_ty:ty, $handler:expr) => {
        $dispatcher.insert_typed::<$ebml_ty>($handler)
    };
}

/// Registers a mutable typed EBML handler (`E_CASE_WRITABLE` macro equivalent).
#[macro_export]
macro_rules! e_case_writable {
    ($dispatcher:expr, $ebml_ty:ty, $handler:expr) => {
        $dispatcher.insert_typed::<$ebml_ty>($handler)
    };
}

/// Registers a fallback EBML handler (`E_CASE_DEFAULT` macro equivalent).
#[macro_export]
macro_rules! e_case_default {
    ($dispatcher:expr, $handler:expr) => {
        $dispatcher.set_default_closure($handler)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    struct KaxTitle(String);
    impl EbmlElement for KaxTitle {
        fn ebml_id(&self) -> &EbmlId {
            &Self::EBML_ID
        }
    }
    impl EbmlTypedElement for KaxTitle {
        const EBML_ID: EbmlId = EbmlId::new(0x7BA9, 2);
    }

    struct KaxTimecodeScale(u64);
    impl EbmlElement for KaxTimecodeScale {
        fn ebml_id(&self) -> &EbmlId {
            &Self::EBML_ID
        }
    }
    impl EbmlTypedElement for KaxTimecodeScale {
        const EBML_ID: EbmlId = EbmlId::new(0x2AD7B1, 3);
    }

    struct KaxVoid;
    impl EbmlElement for KaxVoid {
        fn ebml_id(&self) -> &EbmlId {
            &Self::EBML_ID
        }
    }
    impl EbmlTypedElement for KaxVoid {
        const EBML_ID: EbmlId = EbmlId::new(0xEC, 1);
    }

    #[derive(Default)]
    struct TestPayload {
        title: Option<String>,
        scale: Option<u64>,
        voids: usize,
        defaults: usize,
    }

    #[test]
    fn ebml_id_ordering_matches_upstream_operator_lt() {
        let len1_high = EbmlId::new(0xEC, 1);
        let len2_low = EbmlId::new(0x4286, 2);
        let len2_high = EbmlId::new(0x7BA9, 2);
        let len3 = EbmlId::new(0x2AD7B1, 3);

        assert!(len1_high < len2_low);
        assert!(len2_low < len2_high);
        assert!(len2_high < len3);

        assert!(EbmlId::try_new(0xEC, 1).is_ok());
        assert!(EbmlId::try_new(0, 0).is_err());
        assert!(EbmlId::try_new(0, 5).is_err());
    }

    #[test]
    fn dispatcher_sorts_binary_searches_and_rejects_dummy() {
        let mut dispatcher = EbmlTypeDispatcher::<TestPayload>::new();
        e_case!(dispatcher, KaxTimecodeScale, |el, p| {
            p.scale = Some(el.0);
        });
        e_case!(dispatcher, KaxVoid, |_el, p| {
            p.voids += 1;
        });
        e_case!(dispatcher, KaxTitle, |el, p| {
            p.title = Some(el.0.clone());
        });

        assert!(!dispatcher.is_sorted());
        dispatcher.on_create();
        assert!(dispatcher.is_sorted());

        let mut master = EbmlMaster::new(EbmlId::new(0x1549A966, 4));
        master.push(KaxTitle("Sample".to_string()));
        master.push(KaxTimecodeScale(1_000_000));
        master.push(KaxVoid);
        // Dummy sharing KaxTitle's EBML ID must NOT dispatch to KaxTitle handler.
        master.push(EbmlDummy::new(KaxTitle::EBML_ID, vec![1, 2, 3]));
        // Unknown element with no default handler installed yet returns false.
        let unknown = EbmlGenericElement::new(EbmlId::new(0x4286, 2), vec![4]);
        let mut payload = TestPayload::default();
        assert!(!dispatcher.send(&unknown, &mut payload));

        e_case_default!(dispatcher, |_el, p: &mut TestPayload| {
            p.defaults += 1;
        });

        dispatcher.iterate(&master, &mut payload);
        assert_eq!(payload.title.as_deref(), Some("Sample"));
        assert_eq!(payload.scale, Some(1_000_000));
        assert_eq!(payload.voids, 1);
        assert_eq!(payload.defaults, 1);
        assert!(dispatcher.send(&unknown, &mut payload));
        assert_eq!(payload.defaults, 2);
    }

    #[test]
    fn writable_dispatcher_mutates_typed_elements() {
        let mut dispatcher = EbmlWritableTypeDispatcher::<TestPayload>::new();
        e_case_writable!(dispatcher, KaxTimecodeScale, |el, p| {
            el.0 *= 2;
            p.scale = Some(el.0);
        });
        e_case_default!(dispatcher, |_el, p: &mut TestPayload| {
            p.defaults += 1;
        });
        dispatcher.on_create();

        let mut master = EbmlMaster::new(EbmlId::new(0x1549A966, 4));
        master.push(KaxTimecodeScale(500_000));
        master.push(KaxVoid);

        let mut payload = TestPayload::default();
        dispatcher.iterate_mut(&mut master, &mut payload);

        assert_eq!(payload.scale, Some(1_000_000));
        assert_eq!(payload.defaults, 1);
        let updated = master.children()[0]
            .as_any()
            .downcast_ref::<KaxTimecodeScale>()
            .unwrap();
        assert_eq!(updated.0, 1_000_000);
    }

    #[test]
    fn unsorted_fallback_and_type_mismatch_guard() {
        let mut dispatcher = EbmlTypeDispatcher::<TestPayload>::new();
        dispatcher.insert_typed::<KaxTitle>(|el, p| {
            p.title = Some(el.0.clone());
        });
        dispatcher.insert_typed::<KaxVoid>(|_el, p| {
            p.voids += 1;
        });
        // Intentionally do NOT call on_create() to verify unsorted fallback works.
        assert!(!dispatcher.is_sorted());

        let mut payload = TestPayload::default();
        // Generic element sharing KaxTitle's EBML ID must not falsely match typed KaxTitle.
        let spoofed = EbmlGenericElement::new(KaxTitle::EBML_ID, b"spoof".to_vec());
        assert!(!dispatcher.send(&spoofed, &mut payload));
        assert!(payload.title.is_none());

        assert!(dispatcher.send(&KaxVoid, &mut payload));
        assert_eq!(payload.voids, 1);
    }

    #[test]
    fn writable_dispatcher_rejects_dummy_and_type_mismatch() {
        let mut dispatcher = EbmlWritableTypeDispatcher::<TestPayload>::new();
        dispatcher.insert_typed::<KaxTimecodeScale>(|el, p| {
            el.0 += 1;
            p.scale = Some(el.0);
        });
        dispatcher.insert_typed::<KaxTitle>(|el, p| {
            el.0.push('!');
            p.title = Some(el.0.clone());
        });
        // Verify unsorted fallback and type mismatch guard on mutable dispatch.
        let mut payload = TestPayload::default();
        let mut dummy = EbmlDummy::new(KaxTitle::EBML_ID, vec![1]);
        let mut spoofed = EbmlGenericElement::new(KaxTitle::EBML_ID, b"spoof".to_vec());
        let mut title = KaxTitle("ok".to_string());

        assert!(!dispatcher.send_mut(&mut dummy, &mut payload));
        assert!(!dispatcher.send_mut(&mut spoofed, &mut payload));
        assert!(payload.title.is_none());

        assert!(dispatcher.send_mut(&mut title, &mut payload));
        assert_eq!(title.0, "ok!");
        assert_eq!(payload.title.as_deref(), Some("ok!"));

        // Verify non-'static payload still works with function-pointer handlers.
        let mut count = 0usize;
        {
            let mut borrowed_dispatcher = EbmlTypeDispatcher::<&mut usize>::new();
            borrowed_dispatcher.insert_fn(KaxVoid::EBML_ID, |_el, p| {
                **p += 1;
            });
            let mut count_ref = &mut count;
            assert!(borrowed_dispatcher.send(&KaxVoid, &mut count_ref));
        }
        assert_eq!(count, 1);
    }
}
