//! Pure-Rust port of `videolan/vlc` `src/video_output/inhibit.h`
//! (and its paired `include/vlc_inhibit.h` interface definitions).
//!
//! Upstream provenance:
//! - File: `src/video_output/inhibit.h` ("screen saver inhibition")
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// No screen-saver or power-management inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;

/// Processor is in use — do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;

/// Display is in use — do not blank or lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;

/// Inhibition flags suitable for audio-only playback (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;

/// Inhibition flags suitable for video playback (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Bitmask enum matching `enum vlc_inhibit_flags` in `vlc_inhibit.h`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum vlc_inhibit_flags {
    #[default]
    None = VLC_INHIBIT_NONE,
    Suspend = VLC_INHIBIT_SUSPEND,
    Display = VLC_INHIBIT_DISPLAY,
    Video = VLC_INHIBIT_VIDEO,
}

/// Strongly typed bitmask wrapper around `vlc_inhibit_flags`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcInhibitFlags(pub u32);

impl VlcInhibitFlags {
    pub const NONE: Self = Self(VLC_INHIBIT_NONE);
    pub const SUSPEND: Self = Self(VLC_INHIBIT_SUSPEND);
    pub const DISPLAY: Self = Self(VLC_INHIBIT_DISPLAY);
    pub const AUDIO: Self = Self(VLC_INHIBIT_AUDIO);
    pub const VIDEO: Self = Self(VLC_INHIBIT_VIDEO);

    /// Returns `true` if `bits` contains only known `VLC_INHIBIT_*` flags.
    pub const fn is_valid_bits(bits: u32) -> bool {
        (bits & !VLC_INHIBIT_VIDEO) == 0
    }

    /// Constructs flags if all bits are valid, returning `Err(VlcError::InvalidArg)` otherwise.
    pub fn from_bits(bits: u32) -> VlcResult<Self> {
        if Self::is_valid_bits(bits) {
            Ok(Self(bits))
        } else {
            Err(VlcError::InvalidArg(format!(
                "invalid vlc_inhibit_flags bitmask: 0x{bits:x}"
            )))
        }
    }

    /// Constructs flags by masking off unknown bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & VLC_INHIBIT_VIDEO)
    }

    /// Returns the raw `u32` bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` when no inhibition flags are active.
    pub const fn is_empty(self) -> bool {
        self.0 == VLC_INHIBIT_NONE
    }

    /// Returns `true` when all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for VlcInhibitFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VlcInhibitFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VlcInhibitFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VlcInhibitFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl fmt::Debug for VlcInhibitFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcInhibitFlags(0x{:x} / {self})", self.0)
    }
}

impl fmt::Display for VlcInhibitFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("NONE");
        }
        let mut first = true;
        if self.contains(Self::SUSPEND) {
            f.write_str("SUSPEND")?;
            first = false;
        }
        if self.contains(Self::DISPLAY) {
            if !first {
                f.write_str("|")?;
            }
            f.write_str("DISPLAY")?;
        }
        let unknown = self.0 & !VLC_INHIBIT_VIDEO;
        if unknown != 0 {
            if !first || self.contains(Self::DISPLAY) {
                f.write_str("|")?;
            }
            write!(f, "0x{unknown:x}")?;
        }
        Ok(())
    }
}

/// Safe descriptor representing a parent `struct vlc_window`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct vlc_window_t {
    pub id: u64,
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl vlc_window_t {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            width: 0,
            height: 0,
        }
    }
}

/// Safe descriptor representing a parent `vlc_object_t` passed to `vlc_inhibit_Create`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct vlc_object_t {
    pub name: String,
    pub window: Option<vlc_window_t>,
    pub meta: VlcMeta,
}

impl vlc_object_t {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            window: None,
            meta: VlcMeta::new(),
        }
    }

    pub fn with_window(mut self, window: vlc_window_t) -> Self {
        self.window = Some(window);
        self
    }
}

/// Backend module interface mirroring `vlc_inhibit_t::inhibit` + `p_sys`.
pub trait VlcInhibitBackend: Send + Sync {
    /// Human-readable module name (for example `"xdg"`, `"win32"`, or `"noop"`).
    fn name(&self) -> &str;

    /// Applies the requested `VLC_INHIBIT_*` bitmask on the platform backend.
    fn inhibit(&mut self, flags: u32) -> VlcResult<()>;
}

/// Default pure-Rust no-op backend used when no platform module is supplied.
#[derive(Debug, Default, Clone)]
pub struct NoopInhibitBackend {
    current_flags: u32,
}

impl NoopInhibitBackend {
    pub const fn new() -> Self {
        Self {
            current_flags: VLC_INHIBIT_NONE,
        }
    }

    pub const fn current_flags(&self) -> u32 {
        self.current_flags
    }
}

impl VlcInhibitBackend for NoopInhibitBackend {
    fn name(&self) -> &str {
        "noop"
    }

    fn inhibit(&mut self, flags: u32) -> VlcResult<()> {
        self.current_flags = flags;
        Ok(())
    }
}

/// Screen-saver inhibition handle mirroring `struct vlc_inhibit` (`vlc_inhibit_t`).
pub struct vlc_inhibit_t {
    parent_name: String,
    window: Option<vlc_window_t>,
    flags: u32,
    active: bool,
    last_updated: VlcTick,
    backend: Box<dyn VlcInhibitBackend>,
}

/// Idiomatic PascalCase alias for [`vlc_inhibit_t`].
pub type VlcInhibit = vlc_inhibit_t;

impl fmt::Debug for vlc_inhibit_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vlc_inhibit_t")
            .field("parent_name", &self.parent_name)
            .field("window", &self.window)
            .field("flags", &VlcInhibitFlags(self.flags))
            .field("active", &self.active)
            .field("last_updated", &self.last_updated)
            .field("backend", &self.backend.name())
            .finish()
    }
}

impl vlc_inhibit_t {
    /// Returns the name of the parent `vlc_object_t`.
    pub fn parent_name(&self) -> &str {
        &self.parent_name
    }

    /// Returns the active backend module name.
    pub fn backend_name(&self) -> &str {
        self.backend.name()
    }

    /// Returns the currently applied inhibition flags.
    pub const fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns the currently applied typed [`VlcInhibitFlags`].
    pub const fn typed_flags(&self) -> VlcInhibitFlags {
        VlcInhibitFlags(self.flags)
    }

    /// Returns `true` while the inhibitor has not been destroyed.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the tick recorded on the last `vlc_inhibit_Set` transition.
    pub const fn last_updated(&self) -> VlcTick {
        self.last_updated
    }

    /// Updates inhibition flags (`vlc_inhibit_Set`).
    pub fn set(&mut self, flags: u32) -> VlcResult<()> {
        vlc_inhibit_Set(self, flags)
    }

    /// Returns the associated parent window if one was attached (`vlc_inhibit_GetWindow`).
    pub fn window(&self) -> Option<&vlc_window_t> {
        vlc_inhibit_GetWindow(self)
    }

    fn release_internal(&mut self) {
        if self.active {
            if self.flags != VLC_INHIBIT_NONE {
                let _ = self.backend.inhibit(VLC_INHIBIT_NONE);
                self.flags = VLC_INHIBIT_NONE;
            }
            self.active = false;
        }
    }
}

impl Drop for vlc_inhibit_t {
    fn drop(&mut self) {
        self.release_internal();
    }
}

/// Creates and initializes a screen-saver inhibitor attached to `parent`
/// (`vlc_inhibit_Create`).
pub fn vlc_inhibit_Create(parent: Option<&vlc_object_t>) -> VlcResult<vlc_inhibit_t> {
    vlc_inhibit_CreateWithBackend(parent, Box::new(NoopInhibitBackend::new()))
}

/// Creates and initializes a screen-saver inhibitor using an explicit backend module.
pub fn vlc_inhibit_CreateWithBackend(
    parent: Option<&vlc_object_t>,
    backend: Box<dyn VlcInhibitBackend>,
) -> VlcResult<vlc_inhibit_t> {
    let parent = parent.ok_or(VlcError::NoObj)?;
    Ok(vlc_inhibit_t {
        parent_name: parent.name.clone(),
        window: parent.window.clone(),
        flags: VLC_INHIBIT_NONE,
        active: true,
        last_updated: VLC_TICK_INVALID,
        backend,
    })
}

/// Destroys a screen-saver inhibitor, releasing any active inhibition
/// (`vlc_inhibit_Destroy`).
pub fn vlc_inhibit_Destroy(mut ih: vlc_inhibit_t) {
    ih.release_internal();
}

/// Returns the parent `vlc_window_t` associated with `ih`, if any
/// (`vlc_inhibit_GetWindow`).
pub fn vlc_inhibit_GetWindow(ih: &vlc_inhibit_t) -> Option<&vlc_window_t> {
    ih.window.as_ref()
}

/// Sets the active screen-saver / suspend inhibition flags on `ih`
/// (`vlc_inhibit_Set`).
pub fn vlc_inhibit_Set(ih: &mut vlc_inhibit_t, flags: u32) -> VlcResult<()> {
    if !ih.active {
        return Err(VlcError::NoObj);
    }
    if !VlcInhibitFlags::is_valid_bits(flags) {
        return Err(VlcError::InvalidArg(format!(
            "unsupported vlc_inhibit_Set flags: 0x{flags:x}"
        )));
    }
    ih.backend.inhibit(flags)?;
    ih.flags = flags;
    ih.last_updated = if ih.last_updated == VLC_TICK_INVALID {
        VLC_TICK_0
    } else {
        ih.last_updated.saturating_add(1)
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    struct RecordingBackend {
        history: Arc<Mutex<Vec<u32>>>,
        fail_on: Option<u32>,
    }

    impl VlcInhibitBackend for RecordingBackend {
        fn name(&self) -> &str {
            "recording"
        }

        fn inhibit(&mut self, flags: u32) -> VlcResult<()> {
            if self.fail_on == Some(flags) {
                return Err(VlcError::Generic("backend rejected flags".into()));
            }
            self.history.lock().unwrap().push(flags);
            Ok(())
        }
    }

    #[test]
    fn inhibit_flag_constants_and_bitmask_ops() {
        assert_eq!(VLC_INHIBIT_NONE, 0);
        assert_eq!(VLC_INHIBIT_SUSPEND, 0x1);
        assert_eq!(VLC_INHIBIT_DISPLAY, 0x2);
        assert_eq!(VLC_INHIBIT_AUDIO, VLC_INHIBIT_SUSPEND);
        assert_eq!(VLC_INHIBIT_VIDEO, VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY);

        let mut flags = VlcInhibitFlags::AUDIO;
        assert!(flags.contains(VlcInhibitFlags::SUSPEND));
        assert!(!flags.contains(VlcInhibitFlags::DISPLAY));
        flags |= VlcInhibitFlags::DISPLAY;
        assert_eq!(flags, VlcInhibitFlags::VIDEO);
        assert_eq!(flags.to_string(), "SUSPEND|DISPLAY");
        assert_eq!(VlcInhibitFlags::NONE.to_string(), "NONE");
        assert!(VlcInhibitFlags::from_bits(0x4).is_err());
    }

    #[test]
    fn create_requires_parent_and_exposes_window() {
        assert_eq!(vlc_inhibit_Create(None).unwrap_err(), VlcError::NoObj);

        let parent = vlc_object_t::new("vout window")
            .with_window(vlc_window_t::new(42, "MediaStrike Video"));
        let ih = vlc_inhibit_Create(Some(&parent)).unwrap();
        assert!(ih.is_active());
        assert_eq!(ih.flags(), VLC_INHIBIT_NONE);
        assert_eq!(ih.parent_name(), "vout window");
        assert_eq!(ih.backend_name(), "noop");

        let win = vlc_inhibit_GetWindow(&ih).expect("window should be attached");
        assert_eq!(win.id, 42);
        assert_eq!(win.title, "MediaStrike Video");
        vlc_inhibit_Destroy(ih);
    }

    #[test]
    fn set_transitions_and_preserves_state_on_error() {
        let history = Arc::new(Mutex::new(Vec::new()));
        let backend = Box::new(RecordingBackend {
            history: Arc::clone(&history),
            fail_on: Some(VLC_INHIBIT_DISPLAY),
        });
        let parent = vlc_object_t::new("vout");
        let mut ih = vlc_inhibit_CreateWithBackend(Some(&parent), backend).unwrap();

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_VIDEO).unwrap();
        assert_eq!(ih.flags(), VLC_INHIBIT_VIDEO);
        assert_eq!(ih.last_updated(), VLC_TICK_0);

        // Invalid bitmask should fail without touching state or backend.
        let err = vlc_inhibit_Set(&mut ih, 0x80).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(ih.flags(), VLC_INHIBIT_VIDEO);

        // Backend failure should also keep prior flags intact.
        let err = vlc_inhibit_Set(&mut ih, VLC_INHIBIT_DISPLAY).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(ih.flags(), VLC_INHIBIT_VIDEO);

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_AUDIO).unwrap();
        assert_eq!(ih.flags(), VLC_INHIBIT_AUDIO);
        assert_eq!(*history.lock().unwrap(), vec![VLC_INHIBIT_VIDEO, VLC_INHIBIT_AUDIO]);

        vlc_inhibit_Destroy(ih);
    }

    #[test]
    fn destroy_resets_active_inhibition() {
        let history = Arc::new(Mutex::new(Vec::new()));
        let backend = Box::new(RecordingBackend {
            history: Arc::clone(&history),
            fail_on: None,
        });
        let parent = vlc_object_t::new("vout");
        let mut ih = vlc_inhibit_CreateWithBackend(Some(&parent), backend).unwrap();

        ih.set(VLC_INHIBIT_VIDEO).unwrap();
        vlc_inhibit_Destroy(ih);

        assert_eq!(*history.lock().unwrap(), vec![VLC_INHIBIT_VIDEO, VLC_INHIBIT_NONE]);
    }
}
