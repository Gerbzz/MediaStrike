//! Pure-Rust port of `videolan/vlc` `include/vlc_inhibit.h` — screen-saver and
//! power-management inhibition interface.
//!
//! Upstream provenance:
//! - Source: `include/vlc_inhibit.h` (`videolan/vlc`)
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.

use std::any::Any;
use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

use crate::prelude::{VlcError, VlcResult};

/// No inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;

/// Processor is in use — do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;

/// Display is in use — do not blank or lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;

/// Inhibition flags appropriate for audio-only playback (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;

/// Inhibition flags appropriate for video playback (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Bitmask of all defined `enum vlc_inhibit_flags` bits.
const VLC_INHIBIT_ALL_MASK: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Strongly-typed wrapper around `enum vlc_inhibit_flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcInhibitFlags(pub u32);

#[allow(non_camel_case_types)]
pub type vlc_inhibit_flags = VlcInhibitFlags;

impl VlcInhibitFlags {
    pub const NONE: Self = Self(VLC_INHIBIT_NONE);
    pub const SUSPEND: Self = Self(VLC_INHIBIT_SUSPEND);
    pub const DISPLAY: Self = Self(VLC_INHIBIT_DISPLAY);
    pub const AUDIO: Self = Self(VLC_INHIBIT_AUDIO);
    pub const VIDEO: Self = Self(VLC_INHIBIT_VIDEO);

    /// Validates raw inhibition flag bits against the defined `vlc_inhibit_flags` mask.
    pub fn from_bits(bits: u32) -> VlcResult<Self> {
        if bits & !VLC_INHIBIT_ALL_MASK != 0 {
            return Err(VlcError::InvalidArg(format!(
                "unknown vlc_inhibit_flags bits: 0x{bits:x}"
            )));
        }
        Ok(Self(bits))
    }

    /// Creates `VlcInhibitFlags` by truncating any unknown bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & VLC_INHIBIT_ALL_MASK)
    }

    /// Returns the raw `unsigned` bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` when no inhibition flags are active (`VLC_INHIBIT_NONE`).
    pub const fn is_none(self) -> bool {
        self.0 == VLC_INHIBIT_NONE
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is set in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Returns `true` when system suspend inhibition is requested.
    pub const fn prevents_suspend(self) -> bool {
        self.contains(Self::SUSPEND)
    }

    /// Returns `true` when display blank/lock inhibition is requested.
    pub const fn prevents_display_blank(self) -> bool {
        self.contains(Self::DISPLAY)
    }
}

impl fmt::Display for VlcInhibitFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_none() {
            return write!(f, "NONE");
        }
        let mut first = true;
        if self.prevents_suspend() {
            write!(f, "SUSPEND")?;
            first = false;
        }
        if self.prevents_display_blank() {
            if !first {
                write!(f, "|")?;
            }
            write!(f, "DISPLAY")?;
        }
        Ok(())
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

impl BitXor for VlcInhibitFlags {
    type Output = Self;
    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for VlcInhibitFlags {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl Not for VlcInhibitFlags {
    type Output = Self;
    fn not(self) -> Self::Output {
        Self((!self.0) & VLC_INHIBIT_ALL_MASK)
    }
}

/// Safe handle describing the parent `struct vlc_window` associated with an
/// inhibition instance (`vlc_inhibit_GetWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindowRef {
    pub id: u64,
    pub title: String,
    pub window_type: u32,
}

impl VlcWindowRef {
    pub fn new(id: u64, title: impl Into<String>, window_type: u32) -> Self {
        Self {
            id,
            title: title.into(),
            window_type,
        }
    }
}

/// Lightweight object header corresponding to `struct vlc_object_t obj` inside
/// `struct vlc_inhibit`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInhibitObject {
    pub object_type: &'static str,
    pub name: String,
    pub parent_window: Option<VlcWindowRef>,
}

impl Default for VlcInhibitObject {
    fn default() -> Self {
        Self {
            object_type: "inhibit",
            name: String::new(),
            parent_window: None,
        }
    }
}

/// Mutable state passed to an inhibition backend callback (`obj`, `p_sys`, and
/// the most recently applied flags).
pub struct VlcInhibitContext {
    pub obj: VlcInhibitObject,
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    pub current_flags: VlcInhibitFlags,
}

impl VlcInhibitContext {
    /// Returns a reference to the parent window handle, if attached.
    pub fn window(&self) -> Option<&VlcWindowRef> {
        self.obj.parent_window.as_ref()
    }

    /// Downcasts `p_sys` immutably to the concrete backend state type `T`.
    pub fn sys_ref<T: 'static>(&self) -> Option<&T> {
        self.sys.as_deref().and_then(|s| s.downcast_ref::<T>())
    }

    /// Downcasts `p_sys` mutably to the concrete backend state type `T`.
    pub fn sys_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.sys.as_deref_mut().and_then(|s| s.downcast_mut::<T>())
    }
}

/// Screen-saver inhibition instance (`struct vlc_inhibit` / `vlc_inhibit_t`).
pub struct VlcInhibit {
    inner: VlcInhibitContext,
    inhibit_fn: Box<dyn FnMut(&mut VlcInhibitContext, u32) + Send + Sync>,
}

#[allow(non_camel_case_types)]
pub type vlc_inhibit_t = VlcInhibit;

impl fmt::Debug for VlcInhibit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcInhibit")
            .field("obj", &self.inner.obj)
            .field("has_sys", &self.inner.sys.is_some())
            .field("current_flags", &self.inner.current_flags)
            .finish()
    }
}

impl VlcInhibit {
    /// Creates a new `VlcInhibit` instance with an optional parent window,
    /// module-private `sys` state (`p_sys`), and backend `inhibit` callback.
    pub fn new<F>(
        parent_window: Option<VlcWindowRef>,
        sys: Option<Box<dyn Any + Send + Sync>>,
        inhibit_fn: F,
    ) -> Self
    where
        F: FnMut(&mut VlcInhibitContext, u32) + Send + Sync + 'static,
    {
        Self {
            inner: VlcInhibitContext {
                obj: VlcInhibitObject {
                    object_type: "inhibit",
                    name: String::new(),
                    parent_window,
                },
                sys,
                current_flags: VlcInhibitFlags::NONE,
            },
            inhibit_fn: Box::new(inhibit_fn),
        }
    }

    /// Creates a no-op `VlcInhibit` instance that only tracks `current_flags`.
    pub fn noop(parent_window: Option<VlcWindowRef>) -> Self {
        Self::new(parent_window, None, |_ctx, _flags| {})
    }

    /// Sets the object module name on `obj`.
    pub fn set_object_name(&mut self, name: impl Into<String>) {
        self.inner.obj.name = name.into();
    }

    /// Returns the parent window associated with this inhibition module
    /// (`vlc_inhibit_GetWindow`).
    pub fn get_window(&self) -> Option<&VlcWindowRef> {
        self.inner.window()
    }

    /// Requests screen-saver/power-management inhibition (`vlc_inhibit_Set`).
    pub fn set(&mut self, flags: u32) {
        (self.inhibit_fn)(&mut self.inner, flags);
        self.inner.current_flags = VlcInhibitFlags::from_bits_truncate(flags);
    }

    /// Requests inhibition using typed `VlcInhibitFlags`.
    pub fn set_flags(&mut self, flags: VlcInhibitFlags) {
        self.set(flags.bits());
    }

    /// Validates `flags` strictly before invoking the inhibition backend.
    pub fn set_checked(&mut self, flags: u32) -> VlcResult<()> {
        let validated = VlcInhibitFlags::from_bits(flags)?;
        self.set(validated.bits());
        Ok(())
    }

    /// Returns the most recently applied inhibition flags.
    pub const fn current_flags(&self) -> VlcInhibitFlags {
        self.inner.current_flags
    }

    /// Returns an immutable reference to the underlying context (`obj`, `sys`).
    pub const fn context(&self) -> &VlcInhibitContext {
        &self.inner
    }

    /// Returns a mutable reference to the underlying context (`obj`, `sys`).
    pub fn context_mut(&mut self) -> &mut VlcInhibitContext {
        &mut self.inner
    }
}

/// Retrieves the parent `vlc_window` of an inhibition module
/// (`vlc_inhibit_GetWindow`).
#[allow(non_snake_case)]
pub fn vlc_inhibit_GetWindow(ih: &VlcInhibit) -> Option<&VlcWindowRef> {
    ih.get_window()
}

/// Sets the active screen-saver inhibition flags (`vlc_inhibit_Set`).
#[allow(non_snake_case)]
pub fn vlc_inhibit_Set(ih: &mut VlcInhibit, flags: u32) {
    ih.set(flags);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inhibit_flag_constants_and_masks() {
        assert_eq!(VLC_INHIBIT_NONE, 0);
        assert_eq!(VLC_INHIBIT_SUSPEND, 0x1);
        assert_eq!(VLC_INHIBIT_DISPLAY, 0x2);
        assert_eq!(VLC_INHIBIT_AUDIO, VLC_INHIBIT_SUSPEND);
        assert_eq!(VLC_INHIBIT_VIDEO, VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY);

        let audio = VlcInhibitFlags::AUDIO;
        assert!(audio.prevents_suspend());
        assert!(!audio.prevents_display_blank());
        assert_eq!(audio.to_string(), "SUSPEND");

        let video = VlcInhibitFlags::SUSPEND | VlcInhibitFlags::DISPLAY;
        assert_eq!(video, VlcInhibitFlags::VIDEO);
        assert!(video.prevents_suspend());
        assert!(video.prevents_display_blank());
        assert_eq!(video.to_string(), "SUSPEND|DISPLAY");
        assert_eq!((!video).bits(), VLC_INHIBIT_NONE);
    }

    #[test]
    fn test_inhibit_flags_validation() {
        assert_eq!(VlcInhibitFlags::from_bits(0), Ok(VlcInhibitFlags::NONE));
        assert_eq!(
            VlcInhibitFlags::from_bits(VLC_INHIBIT_VIDEO),
            Ok(VlcInhibitFlags::VIDEO)
        );
        assert!(matches!(
            VlcInhibitFlags::from_bits(0x4),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            VlcInhibitFlags::from_bits_truncate(0xFF),
            VlcInhibitFlags::VIDEO
        );
    }

    #[test]
    fn test_vlc_inhibit_get_window_and_set() {
        #[derive(Default)]
        struct MockSys {
            history: Vec<u32>,
        }

        let win = VlcWindowRef::new(42, "Main Playback", 1);
        let mut ih = VlcInhibit::new(
            Some(win.clone()),
            Some(Box::new(MockSys::default())),
            |ctx, flags| {
                if let Some(sys) = ctx.sys_mut::<MockSys>() {
                    sys.history.push(flags);
                }
            },
        );
        ih.set_object_name("dbus");

        assert_eq!(vlc_inhibit_GetWindow(&ih), Some(&win));
        assert_eq!(ih.current_flags(), VlcInhibitFlags::NONE);

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_AUDIO);
        assert_eq!(ih.current_flags(), VlcInhibitFlags::AUDIO);

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_VIDEO);
        assert_eq!(ih.current_flags(), VlcInhibitFlags::VIDEO);

        vlc_inhibit_Set(&mut ih, VLC_INHIBIT_NONE);
        assert_eq!(ih.current_flags(), VlcInhibitFlags::NONE);

        let sys = ih.context().sys_ref::<MockSys>().expect("mock sys present");
        assert_eq!(
            sys.history,
            vec![VLC_INHIBIT_AUDIO, VLC_INHIBIT_VIDEO, VLC_INHIBIT_NONE]
        );
    }

    #[test]
    fn test_set_checked_rejects_unknown_flags() {
        let mut ih = VlcInhibit::noop(None);
        assert!(vlc_inhibit_GetWindow(&ih).is_none());

        assert!(ih.set_checked(VLC_INHIBIT_DISPLAY).is_ok());
        assert_eq!(ih.current_flags(), VlcInhibitFlags::DISPLAY);

        let err = ih.set_checked(0x10).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(ih.current_flags(), VlcInhibitFlags::DISPLAY);
    }
}
