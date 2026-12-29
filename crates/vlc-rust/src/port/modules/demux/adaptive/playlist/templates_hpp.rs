//! Pure-Rust port of VLC `modules/demux/adaptive/playlist/Templates.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/Templates.hpp` (videolan/vlc)
//! - Copyright (C) 2014-2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License (LGPL-2.1-or-later)

/// Owning wrapper for an optional initialisation segment (`adaptive::playlist::Initializable<T>`).
///
/// Mirrors the C++ `Initializable<T>` template, where `initialisationSegment` is
/// an owned nullable pointer (`nullptr` by default) freed on drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initializable<T> {
    /// Owned initialisation segment, or `None` if unset.
    pub initialisation_segment: Option<Box<T>>,
}

impl<T> Default for Initializable<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Initializable<T> {
    /// Creates a new `Initializable` with `initialisation_segment` set to `None`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            initialisation_segment: None,
        }
    }

    /// Creates a new `Initializable` holding the given boxed segment.
    #[must_use]
    pub fn with_segment(segment: T) -> Self {
        Self {
            initialisation_segment: Some(Box::new(segment)),
        }
    }

    /// Returns `true` if an initialisation segment is present.
    #[must_use]
    pub const fn has_segment(&self) -> bool {
        self.initialisation_segment.is_some()
    }

    /// Returns a shared reference to the initialisation segment, if present.
    #[must_use]
    pub fn segment(&self) -> Option<&T> {
        self.initialisation_segment.as_deref()
    }

    /// Returns a mutable reference to the initialisation segment, if present.
    #[must_use]
    pub fn segment_mut(&mut self) -> Option<&mut T> {
        self.initialisation_segment.as_deref_mut()
    }

    /// Replaces the initialisation segment, dropping any previously stored segment.
    pub fn set_segment(&mut self, segment: Option<T>) {
        self.initialisation_segment = segment.map(Box::new);
    }

    /// Takes ownership of the initialisation segment, leaving `None` in its place.
    #[must_use]
    pub fn take_segment(&mut self) -> Option<Box<T>> {
        self.initialisation_segment.take()
    }
}

/// Owning wrapper for an optional index segment (`adaptive::playlist::Indexable<T>`).
///
/// Mirrors the C++ `Indexable<T>` template, where `indexSegment` is an owned
/// nullable pointer (`nullptr` by default) freed on drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexable<T> {
    /// Owned index segment, or `None` if unset.
    pub index_segment: Option<Box<T>>,
}

impl<T> Default for Indexable<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Indexable<T> {
    /// Creates a new `Indexable` with `index_segment` set to `None`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            index_segment: None,
        }
    }

    /// Creates a new `Indexable` holding the given boxed segment.
    #[must_use]
    pub fn with_segment(segment: T) -> Self {
        Self {
            index_segment: Some(Box::new(segment)),
        }
    }

    /// Returns `true` if an index segment is present.
    #[must_use]
    pub const fn has_segment(&self) -> bool {
        self.index_segment.is_some()
    }

    /// Returns a shared reference to the index segment, if present.
    #[must_use]
    pub fn segment(&self) -> Option<&T> {
        self.index_segment.as_deref()
    }

    /// Returns a mutable reference to the index segment, if present.
    #[must_use]
    pub fn segment_mut(&mut self) -> Option<&mut T> {
        self.index_segment.as_deref_mut()
    }

    /// Replaces the index segment, dropping any previously stored segment.
    pub fn set_segment(&mut self, segment: Option<T>) {
        self.index_segment = segment.map(Box::new);
    }

    /// Takes ownership of the index segment, leaving `None` in its place.
    #[must_use]
    pub fn take_segment(&mut self) -> Option<Box<T>> {
        self.index_segment.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[derive(Debug)]
    struct DropCounter(Arc<AtomicUsize>);

    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn initializable_default_and_lifecycle() {
        let mut init: Initializable<String> = Initializable::default();
        assert!(!init.has_segment());
        assert!(init.segment().is_none());
        assert!(init.initialisation_segment.is_none());

        init.set_segment(Some("init.mp4".to_string()));
        assert!(init.has_segment());
        assert_eq!(init.segment().map(String::as_str), Some("init.mp4"));

        if let Some(seg) = init.segment_mut() {
            seg.push_str("?v=1");
        }
        assert_eq!(init.segment().map(String::as_str), Some("init.mp4?v=1"));

        let taken = init.take_segment();
        assert_eq!(taken.as_deref().map(String::as_str), Some("init.mp4?v=1"));
        assert!(!init.has_segment());
    }

    #[test]
    fn indexable_default_and_lifecycle() {
        let mut idx = Indexable::with_segment(42_u64);
        assert!(idx.has_segment());
        assert_eq!(idx.segment(), Some(&42));

        if let Some(v) = idx.segment_mut() {
            *v += 8;
        }
        assert_eq!(idx.segment(), Some(&50));

        idx.set_segment(None);
        assert!(!idx.has_segment());
        assert!(idx.index_segment.is_none());

        let empty: Indexable<DropCounter> = Indexable::default();
        assert!(!empty.has_segment());
    }

    #[test]
    fn drops_owned_segments_on_replace_and_drop() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let mut init = Initializable::with_segment(DropCounter(Arc::clone(&drops)));
            assert_eq!(drops.load(Ordering::SeqCst), 0);

            init.set_segment(Some(DropCounter(Arc::clone(&drops))));
            assert_eq!(drops.load(Ordering::SeqCst), 1);

            let mut idx = Indexable::with_segment(DropCounter(Arc::clone(&drops)));
            idx.set_segment(None);
            assert_eq!(drops.load(Ordering::SeqCst), 2);
        }
        assert_eq!(drops.load(Ordering::SeqCst), 3);
    }
}
