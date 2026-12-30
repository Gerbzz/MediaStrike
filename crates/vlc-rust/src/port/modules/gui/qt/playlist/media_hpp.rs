//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/media.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/playlist/media.hpp` (Copyright (C) 2019 VLC authors and VideoLAN)
//! - Supporting helpers: `modules/gui/qt/util/qt_dirs.hpp` (`colon_unescape`),
//!   `modules/gui/qt/util/shared_input_item.hpp` (`SharedInputItem`), and
//!   `include/vlc_input_item.h` (`VLC_INPUT_OPTION_TRUSTED`, `VLC_INPUT_OPTION_UNIQUE`).
//! - Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later.

use std::sync::{Arc, RwLock};

use crate::prelude::*;

/// Allow VLC to trust the given input option (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x2;

/// Add the option only if the same option is not already present (`VLC_INPUT_OPTION_UNIQUE`).
pub const VLC_INPUT_OPTION_UNIQUE: u32 = 0x100;

/// Unescapes `\:` sequences back to `:` and trims surrounding whitespace.
///
/// Mirrors `colon_unescape` from `modules/gui/qt/util/qt_dirs.hpp`.
pub fn colon_unescape(s: &str) -> String {
    s.replace("\\:", ":").trim().to_string()
}

/// Escapes `:` characters as `\:` for VLC option/MRL serialization.
///
/// Mirrors `colon_escape` from `modules/gui/qt/util/qt_dirs.hpp`.
pub fn colon_escape(s: &str) -> String {
    s.replace(':', "\\:")
}

/// Single option entry attached to an [`InputItem`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemOption {
    pub value: String,
    pub flags: u32,
}

/// Pure-Rust representation of VLC's core `input_item_t` fields used by the Qt playlist.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: Option<String>,
    pub name: Option<String>,
    pub options: Vec<InputItemOption>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl Default for InputItem {
    fn default() -> Self {
        Self {
            uri: None,
            name: None,
            options: Vec::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl InputItem {
    /// Creates a new input item (`input_item_New`).
    pub fn new(uri: Option<&str>, name: Option<&str>) -> Self {
        Self {
            uri: uri.map(str::to_owned),
            name: name.map(str::to_owned),
            options: Vec::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Creates an independent deep copy of this input item (`input_item_Copy`).
    pub fn copy_item(&self) -> Self {
        self.clone()
    }

    /// Appends a single option (`input_item_AddOption`).
    pub fn add_option(&mut self, option: &str, flags: u32) {
        if flags & VLC_INPUT_OPTION_UNIQUE != 0
            && self.options.iter().any(|existing| existing.value == option)
        {
            return;
        }
        self.options.push(InputItemOption {
            value: option.to_owned(),
            flags,
        });
    }

    /// Appends multiple options (`input_item_AddOptions`).
    pub fn add_options<I, S>(&mut self, options: I, flags: u32)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for opt in options {
            self.add_option(opt.as_ref(), flags);
        }
    }
}

/// Reference-counted shared handle to an [`InputItem`].
///
/// Mirrors `SharedInputItem` (`vlc_shared_data_ptr<input_item_t, input_item_Hold, input_item_Release>`).
#[derive(Debug, Clone)]
pub struct SharedInputItem {
    inner: Arc<RwLock<InputItem>>,
}

impl SharedInputItem {
    /// Wraps an [`InputItem`] in a shared reference-counted handle.
    pub fn new(item: InputItem) -> Self {
        Self {
            inner: Arc::new(RwLock::new(item)),
        }
    }

    /// Increments the reference count and returns a new shared handle (`input_item_Hold`).
    pub fn hold(&self) -> Self {
        self.clone()
    }

    /// Returns the number of live shared references to the underlying item.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Executes a read-only closure against the underlying [`InputItem`].
    pub fn with_read<R>(&self, f: impl FnOnce(&InputItem) -> R) -> R {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    /// Executes a mutable closure against the underlying [`InputItem`].
    pub fn with_write<R>(&self, f: impl FnOnce(&mut InputItem) -> R) -> R {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Returns a cloned snapshot of the underlying [`InputItem`].
    pub fn snapshot(&self) -> InputItem {
        self.with_read(InputItem::copy_item)
    }

    /// Returns the item URI, if set.
    pub fn uri(&self) -> Option<String> {
        self.with_read(|item| item.uri.clone())
    }

    /// Returns the item display name, if set.
    pub fn name(&self) -> Option<String> {
        self.with_read(|item| item.name.clone())
    }

    /// Returns a copy of all attached options.
    pub fn options(&self) -> Vec<InputItemOption> {
        self.with_read(|item| item.options.clone())
    }

    /// Appends multiple options to the shared item (`input_item_AddOptions`).
    pub fn add_options<I, S>(&self, options: I, flags: u32)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.with_write(|item| item.add_options(options, flags));
    }
}

/// Playlist media wrapper around an optional [`SharedInputItem`].
///
/// Mirrors `vlc::playlist::Media` from `modules/gui/qt/playlist/media.hpp`.
#[derive(Debug, Clone, Default)]
pub struct Media {
    ptr: Option<SharedInputItem>,
}

impl Media {
    /// Creates an empty/invalid `Media` handle (equivalent to `Media(nullptr)`).
    pub fn empty() -> Self {
        Self { ptr: None }
    }

    /// Constructs a playlist `Media` by deep-copying an existing [`InputItem`]
    /// so the media remains unique in the playlist, then applying `options`.
    ///
    /// Mirrors `Media(input_item_t *media = nullptr, const QStringList &options = {})`.
    /// When `media` is `None`, returns an empty invalid `Media` without applying options.
    pub fn from_input_item<I, S>(media: Option<&InputItem>, options: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut result = match media {
            Some(item) => Self {
                ptr: Some(SharedInputItem::new(item.copy_item())),
            },
            None => return Ok(Self::empty()),
        };
        result.set_media_options(options)?;
        Ok(result)
    }

    /// Constructs a playlist `Media` from a URI, display name, and options.
    ///
    /// Mirrors `Media(const QString &uri, const QString &name, const QStringList &options = {})`.
    pub fn new<I, S>(uri: Option<&str>, name: Option<&str>, options: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut result = Self {
            ptr: Some(SharedInputItem::new(InputItem::new(uri, name))),
        };
        result.set_media_options(options)?;
        Ok(result)
    }

    /// Convenience constructor for a URI and name without initial options.
    pub fn with_uri(uri: &str, name: &str) -> VlcResult<Self> {
        Self::new(Some(uri), Some(name), std::iter::empty::<&str>())
    }

    /// Unescapes each option with [`colon_unescape`] and adds them to the underlying
    /// input item with [`VLC_INPUT_OPTION_TRUSTED`].
    ///
    /// Mirrors `Media::setMediaOptions(const QStringList &options = {})`.
    pub fn set_media_options<I, S>(&mut self, options: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let unescaped: Vec<String> = options
            .into_iter()
            .map(|opt| colon_unescape(opt.as_ref()))
            .collect();

        if unescaped.is_empty() {
            return Ok(());
        }

        let Some(shared) = &self.ptr else {
            return Err(VlcError::NoObj);
        };

        shared.add_options(unescaped, VLC_INPUT_OPTION_TRUSTED);
        Ok(())
    }

    /// Returns `true` if this `Media` holds a valid input item (`operator bool()`).
    pub fn is_valid(&self) -> bool {
        self.ptr.is_some()
    }

    /// Returns a reference to the underlying [`SharedInputItem`], if present (`raw()`).
    pub fn raw(&self) -> Option<&SharedInputItem> {
        self.ptr.as_ref()
    }

    /// Consumes `self` and returns the inner [`SharedInputItem`], if present.
    pub fn into_shared(self) -> Option<SharedInputItem> {
        self.ptr
    }
}

impl From<&Media> for bool {
    fn from(media: &Media) -> Self {
        media.is_valid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_media_and_bool_conversion() {
        let mut media = Media::from_input_item(None, [" :start-time=10 "]).unwrap();
        assert!(!media.is_valid());
        assert!(!bool::from(&media));
        assert!(media.raw().is_none());

        // No-op on empty options, error when applying non-empty options to null media.
        assert_eq!(media.set_media_options(std::iter::empty::<&str>()), Ok(()));
        assert_eq!(
            media.set_media_options([" :no-video "]),
            Err(VlcError::NoObj)
        );
    }

    #[test]
    fn construct_from_uri_unescapes_and_trusts_options() {
        let media = Media::new(
            Some("file:///tmp/video.mkv"),
            Some("Test Video"),
            ["  :file-caching=300  ", " :sout=#std{dst=a\\:b} "],
        )
        .unwrap();

        assert!(media.is_valid());
        assert!(bool::from(&media));

        let raw = media.raw().expect("media should hold an input item");
        assert_eq!(raw.uri().as_deref(), Some("file:///tmp/video.mkv"));
        assert_eq!(raw.name().as_deref(), Some("Test Video"));
        assert_eq!(
            raw.options(),
            vec![
                InputItemOption {
                    value: ":file-caching=300".to_string(),
                    flags: VLC_INPUT_OPTION_TRUSTED,
                },
                InputItemOption {
                    value: ":sout=#std{dst=a:b}".to_string(),
                    flags: VLC_INPUT_OPTION_TRUSTED,
                },
            ]
        );
    }

    #[test]
    fn from_input_item_deep_copies_for_playlist_uniqueness() {
        let mut source = InputItem::new(Some("https://example.org/stream"), Some("Stream"));
        source.add_option(":network-caching=1000", VLC_INPUT_OPTION_TRUSTED);

        let mut playlist_media =
            Media::from_input_item(Some(&source), [":audio-track=1"]).unwrap();

        // Mutating playlist_media must not mutate the original source InputItem.
        playlist_media
            .set_media_options([" :sub-track=0 "])
            .unwrap();

        assert_eq!(source.options.len(), 1);
        let cloned_opts = playlist_media.raw().unwrap().options();
        assert_eq!(cloned_opts.len(), 3);
        assert_eq!(cloned_opts[0].value, ":network-caching=1000");
        assert_eq!(cloned_opts[1].value, ":audio-track=1");
        assert_eq!(cloned_opts[2].value, ":sub-track=0");
    }

    #[test]
    fn shared_input_item_refcount_and_unique_option_flag() {
        let media = Media::with_uri("vlc://nop", "Node").unwrap();
        let handle = media.raw().unwrap().hold();
        assert_eq!(handle.strong_count(), 2);

        handle.with_write(|item| {
            item.add_option(":repeat", VLC_INPUT_OPTION_UNIQUE);
            item.add_option(":repeat", VLC_INPUT_OPTION_UNIQUE);
        });

        assert_eq!(handle.options().len(), 1);
        drop(handle);
        assert_eq!(media.raw().unwrap().strong_count(), 1);
    }
}
