//! Pure-Rust port of `videolan/vlc` `src/input/item.h` — Input item owner & track info interface.
//!
//! Upstream source: `src/input/item.h` (~53 LOC)
//! Copyright (C) 2008 Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::any::Any;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Dummy URI used for node/directory input items (`INPUT_ITEM_URI_NOP`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// Placeholder duration for items with no known duration at creation (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Sentinel duration for live/continuous sources with indefinite duration (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub frame_rate: VlcRational,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Creates a new elementary stream format with the given category and codec FourCC.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: codec,
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            frame_rate: VlcRational::default(),
            language: None,
            description: None,
            extra: Vec::new(),
        }
    }

    /// Releases dynamic fields and resets the format (`es_format_Clean`).
    pub fn clean(&mut self) {
        self.language = None;
        self.description = None;
        self.extra.clear();
        *self = Self::default();
    }
}

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Network locality hint for input items (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemNetType {
    #[default]
    Unknown,
    Net,
    Local,
}

/// Track entry stored inside an `InputItem` (`struct input_item_es`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemEs {
    pub es: EsFormat,
    pub id: String,
    pub id_stable: bool,
}

/// Core input item descriptor (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub name: Option<String>,
    pub uri: Option<String>,
    pub options: Vec<(String, u8)>,
    pub duration: VlcTick,
    pub es_vec: Vec<InputItemEs>,
    pub meta: VlcMeta,
    pub item_type: InputItemType,
    pub net: bool,
}

impl InputItem {
    /// Creates a new `InputItem` with optional URI, name, duration, and type.
    pub fn new(
        uri: Option<String>,
        name: Option<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        let net = matches!(net_type, InputItemNetType::Net)
            || matches!(item_type, InputItemType::Stream);
        Self {
            name,
            uri,
            options: Vec::new(),
            duration,
            es_vec: Vec::new(),
            meta: VlcMeta::new(),
            item_type,
            net,
        }
    }

    /// Adds or updates an elementary stream track entry (`input_item_UpdateTracksInfo`).
    ///
    /// Matches existing tracks by `es_id` and replaces their `EsFormat` in place;
    /// otherwise appends a new `InputItemEs` entry with `id_stable = stable`.
    pub fn update_tracks_info(&mut self, fmt: &EsFormat, es_id: &str, stable: bool) {
        if let Some(existing) = self.es_vec.iter_mut().find(|entry| entry.id == es_id) {
            existing.es.clean();
            existing.es = fmt.clone();
            return;
        }

        self.es_vec.push(InputItemEs {
            es: fmt.clone(),
            id: es_id.to_owned(),
            id_stable: stable,
        });
    }

    /// Returns a slice of all tracked elementary stream entries.
    pub fn tracks(&self) -> &[InputItemEs] {
        &self.es_vec
    }
}

/// Atomic reference counter mirroring `vlc_atomic_rc_t`.
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    /// Initializes the atomic reference count to `1` (`vlc_atomic_rc_init`).
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    ///
    /// Panics in debug/release if called on a zeroed or overflowing counter.
    pub fn inc(&self) {
        let prev = self.refs.fetch_add(1, Ordering::Relaxed);
        assert!(prev > 0, "vlc_atomic_rc_inc called with zero refcount");
        assert!(prev < usize::MAX, "vlc_atomic_rc_inc overflow");
    }

    /// Decrements the reference count and returns `true` when it reaches `0`
    /// (`vlc_atomic_rc_dec`).
    pub fn dec(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        assert!(prev > 0, "vlc_atomic_rc_dec underflow on zero refcount");
        prev == 1
    }

    /// Returns the current reference count for diagnostics/assertions (`vlc_atomic_rc_get`).
    pub fn get(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }
}

/// Release callback invoked when an `InputItemOwner` with a libvlc owner hits zero refs.
pub type LibvlcOwnerReleaseFn = Box<dyn FnOnce(Box<dyn Any + Send + Sync>) + Send + Sync>;

/// Owning wrapper around `InputItem` storing the optional `libvlc_media_t` owner and
/// atomic reference count (`struct input_item_owner` / `input_item_owner_t`).
pub struct InputItemOwner {
    pub item: InputItem,
    libvlc_owner: Option<Box<dyn Any + Send + Sync>>,
    libvlc_owner_release: Option<LibvlcOwnerReleaseFn>,
    pub rc: VlcAtomicRc,
}

impl fmt::Debug for InputItemOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputItemOwner")
            .field("item", &self.item)
            .field("has_libvlc_owner", &self.libvlc_owner.is_some())
            .field("has_release_cb", &self.libvlc_owner_release.is_some())
            .field("rc", &self.rc.get())
            .finish()
    }
}

impl Default for InputItemOwner {
    fn default() -> Self {
        Self::new(InputItem::default())
    }
}

impl Deref for InputItemOwner {
    type Target = InputItem;

    fn deref(&self) -> &Self::Target {
        &self.item
    }
}

impl DerefMut for InputItemOwner {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.item
    }
}

impl Drop for InputItemOwner {
    fn drop(&mut self) {
        self.invoke_libvlc_release();
    }
}

impl InputItemOwner {
    /// Creates a new `InputItemOwner` wrapping `item` with reference count initialized to `1`.
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            libvlc_owner: None,
            libvlc_owner_release: None,
            rc: VlcAtomicRc::new(),
        }
    }

    /// Increments the atomic reference count (`input_item_Hold`).
    pub fn hold(&self) {
        self.rc.inc();
    }

    /// Decrements the atomic reference count (`input_item_Release`).
    ///
    /// When the count reaches `0`, invokes the registered `libvlc_owner_release` callback
    /// (if any) and returns `true`.
    pub fn release(&mut self) -> bool {
        if !self.rc.dec() {
            return false;
        }
        self.invoke_libvlc_release();
        true
    }

    /// Sets the libvlc owner (`libvlc_media_t *`) with an optional release callback
    /// (`input_item_SetLibvlcOwner`).
    ///
    /// Enforces the upstream contract that the owner can only be set right after creation
    /// (`rc == 1` and no prior owner assigned).
    pub fn set_libvlc_owner<T, F>(&mut self, owner: T, release: Option<F>) -> VlcResult<()>
    where
        T: Any + Send + Sync,
        F: FnOnce(Box<dyn Any + Send + Sync>) + Send + Sync + 'static,
    {
        if self.rc.get() != 1 {
            return Err(VlcError::InvalidArg(
                "libvlc owner can only be set immediately after item creation (rc == 1)".into(),
            ));
        }
        if self.libvlc_owner.is_some() {
            return Err(VlcError::InvalidArg(
                "libvlc owner has already been set on this input item".into(),
            ));
        }
        self.libvlc_owner = Some(Box::new(owner));
        self.libvlc_owner_release = release.map(|cb| Box::new(cb) as LibvlcOwnerReleaseFn);
        Ok(())
    }

    /// Returns a reference to the opaque libvlc owner (`input_item_GetLibvlcOwner`).
    pub fn get_libvlc_owner(&self) -> Option<&(dyn Any + Send + Sync)> {
        self.libvlc_owner.as_deref()
    }

    /// Returns a typed reference to the libvlc owner if its concrete type matches `T`.
    pub fn get_libvlc_owner_as<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.libvlc_owner
            .as_deref()
            .and_then(|owner| owner.downcast_ref::<T>())
    }

    fn invoke_libvlc_release(&mut self) {
        if let Some(owner) = self.libvlc_owner.take() {
            if let Some(release_fn) = self.libvlc_owner_release.take() {
                release_fn(owner);
            }
        } else {
            self.libvlc_owner_release = None;
        }
    }
}

// ---------------------------------------------------------------------------
// C-style free-function wrappers matching `src/input/item.h` symbols
// ---------------------------------------------------------------------------

/// Updates or inserts track format metadata on an `InputItem` (`input_item_UpdateTracksInfo`).
pub fn input_item_update_tracks_info(
    item: &mut InputItem,
    fmt: &EsFormat,
    es_id: &str,
    stable: bool,
) {
    item.update_tracks_info(fmt, es_id, stable);
}

/// Sets the libvlc owner and release callback on an `InputItemOwner` (`input_item_SetLibvlcOwner`).
pub fn input_item_set_libvlc_owner<T, F>(
    owner: &mut InputItemOwner,
    libvlc_owner: T,
    release: Option<F>,
) -> VlcResult<()>
where
    T: Any + Send + Sync,
    F: FnOnce(Box<dyn Any + Send + Sync>) + Send + Sync + 'static,
{
    owner.set_libvlc_owner(libvlc_owner, release)
}

/// Gets the libvlc owner from an `InputItemOwner` (`input_item_GetLibvlcOwner`).
pub fn input_item_get_libvlc_owner(owner: &InputItemOwner) -> Option<&(dyn Any + Send + Sync)> {
    owner.get_libvlc_owner()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    #[test]
    fn atomic_rc_lifecycle() {
        let rc = VlcAtomicRc::new();
        assert_eq!(rc.get(), 1);

        rc.inc();
        assert_eq!(rc.get(), 2);

        assert!(!rc.dec());
        assert_eq!(rc.get(), 1);

        assert!(rc.dec());
        assert_eq!(rc.get(), 0);
    }

    #[test]
    fn update_tracks_info_inserts_and_replaces_by_es_id() {
        let mut item = InputItem::new(
            Some("file:///media/clip.mkv".into()),
            Some("clip.mkv".into()),
            vlc_tick_from_sec(120),
            InputItemType::File,
            InputItemNetType::Local,
        );

        let mut video_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        video_fmt.bitrate = 4_000_000;
        input_item_update_tracks_info(&mut item, &video_fmt, "video/0", true);
        assert_eq!(item.tracks().len(), 1);
        assert_eq!(item.tracks()[0].id, "video/0");
        assert!(item.tracks()[0].id_stable);
        assert_eq!(item.tracks()[0].es.bitrate, 4_000_000);

        let mut updated_video = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"hevc"));
        updated_video.bitrate = 6_500_000;
        input_item_update_tracks_info(&mut item, &updated_video, "video/0", false);
        assert_eq!(item.tracks().len(), 1);
        assert_eq!(item.tracks()[0].es.codec, VlcFourcc::from_bytes(*b"hevc"));
        assert_eq!(item.tracks()[0].es.bitrate, 6_500_000);
        // Upstream `item.c` replaces `es` in place without mutating `id_stable`.
        assert!(item.tracks()[0].id_stable);

        let audio_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        input_item_update_tracks_info(&mut item, &audio_fmt, "audio/1", false);
        assert_eq!(item.tracks().len(), 2);
        assert_eq!(item.tracks()[1].id, "audio/1");
        assert!(!item.tracks()[1].id_stable);
    }

    #[test]
    fn libvlc_owner_set_get_and_release_once() {
        #[derive(Debug, PartialEq, Eq)]
        struct FakeLibvlcMedia {
            media_id: u64,
        }

        let released = Arc::new(AtomicBool::new(false));
        let released_flag = Arc::clone(&released);

        let mut owner = InputItemOwner::new(InputItem::default());
        assert!(input_item_get_libvlc_owner(&owner).is_none());

        input_item_set_libvlc_owner(
            &mut owner,
            FakeLibvlcMedia { media_id: 42 },
            Some(move |boxed: Box<dyn Any + Send + Sync>| {
                let media = boxed.downcast::<FakeLibvlcMedia>().expect("media type");
                assert_eq!(media.media_id, 42);
                released_flag.store(true, Ordering::SeqCst);
            }),
        )
        .expect("fresh item accepts libvlc owner");

        let fetched = owner
            .get_libvlc_owner_as::<FakeLibvlcMedia>()
            .expect("owner present");
        assert_eq!(fetched.media_id, 42);

        owner.hold();
        assert!(!owner.release());
        assert!(!released.load(Ordering::SeqCst));

        assert!(owner.release());
        assert!(released.load(Ordering::SeqCst));
        assert!(input_item_get_libvlc_owner(&owner).is_none());
    }

    #[test]
    fn set_libvlc_owner_rejects_non_fresh_or_duplicate_owner() {
        let mut owner = InputItemOwner::default();
        owner.hold();

        let err = input_item_set_libvlc_owner(
            &mut owner,
            123_u32,
            None::<fn(Box<dyn Any + Send + Sync>)>,
        )
        .expect_err("cannot set owner when rc > 1");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        assert!(!owner.release());

        input_item_set_libvlc_owner(
            &mut owner,
            123_u32,
            None::<fn(Box<dyn Any + Send + Sync>)>,
        )
        .expect("rc is back to 1");

        let dup_err = input_item_set_libvlc_owner(
            &mut owner,
            456_u32,
            None::<fn(Box<dyn Any + Send + Sync>)>,
        )
        .expect_err("cannot overwrite existing owner");
        assert!(matches!(dup_err, VlcError::InvalidArg(_)));
    }
}
