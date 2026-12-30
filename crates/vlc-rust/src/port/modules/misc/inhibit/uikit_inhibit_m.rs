//! Pure-Rust port of `videolan/vlc` `modules/misc/inhibit/uikit-inhibit.m`.
//!
//! Copyright © 2021 Videolabs (upstream C/Objective-C implementation).
//! Licensed under GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), as published by the Free Software Foundation.
//!
//! iOS / tvOS display and idle sleep inhibitor using UIKit semantics
//! (`[UIApplication sharedApplication].idleTimerDisabled`).

use crate::prelude::*;

/// Module short name from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "UIKit sleep inhibition";
/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "UIKit screen sleep inhibition for iOS and tvOS";
/// Module capability string (`set_capability("inhibit", 10)`).
pub const MODULE_CAPABILITY: &str = "inhibit";
/// Module priority score (`set_capability("inhibit", 10)`).
pub const MODULE_SCORE: i32 = 10;
/// Module subcategory identifier (`SUBCAT_ADVANCED_MISC`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_ADVANCED_MISC";

/// No inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;
/// Processor is in use - do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// Display is in use - do not blank or lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// Audio playback inhibition alias (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// Video playback inhibition alias (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Static module descriptor mirroring `vlc_module_begin()` / `vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UiKitModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Module descriptor instance for `uikit-inhibit.m`.
pub const UIKIT_INHIBIT_MODULE: UiKitModuleDescriptor = UiKitModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: MODULE_SUBCATEGORY,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Typed wrapper around `enum vlc_inhibit_flags` bitmasks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcInhibitFlags(pub u32);

impl VlcInhibitFlags {
    pub const NONE: Self = Self(VLC_INHIBIT_NONE);
    pub const SUSPEND: Self = Self(VLC_INHIBIT_SUSPEND);
    pub const DISPLAY: Self = Self(VLC_INHIBIT_DISPLAY);
    pub const AUDIO: Self = Self(VLC_INHIBIT_AUDIO);
    pub const VIDEO: Self = Self(VLC_INHIBIT_VIDEO);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` when `VLC_INHIBIT_DISPLAY` is set in the mask.
    pub const fn inhibits_display(self) -> bool {
        (self.0 & VLC_INHIBIT_DISPLAY) == VLC_INHIBIT_DISPLAY
    }

    /// Returns `true` when `VLC_INHIBIT_SUSPEND` is set in the mask.
    pub const fn inhibits_suspend(self) -> bool {
        (self.0 & VLC_INHIBIT_SUSPEND) == VLC_INHIBIT_SUSPEND
    }
}

/// Window handle type (`enum vlc_window_type` from `include/vlc_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
    Dcomp,
    Kms,
    Mmal,
}

/// Safe descriptor of an Objective-C `NSObject` / `UIView` window handle.
///
/// Mirrors the runtime selector and class-hierarchy checks performed in
/// `OpenInhibit`:
/// - `[view respondsToSelector:@selector(isKindOfClass:)]`
/// - `[view isKindOfClass:[UIView class]]`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsObjectHandle {
    pub class_name: String,
    pub responds_to_is_kind_of_class: bool,
    pub is_uiview_kind: bool,
}

impl NsObjectHandle {
    /// Creates a valid `UIView` (or subclass) handle descriptor.
    pub fn ui_view(class_name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
            responds_to_is_kind_of_class: true,
            is_uiview_kind: true,
        }
    }

    /// Creates an `NSObject` handle that is not a `UIView` instance.
    pub fn non_view(class_name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
            responds_to_is_kind_of_class: true,
            is_uiview_kind: false,
        }
    }

    /// Creates a handle that does not respond to `isKindOfClass:`.
    pub fn unresponsive(class_name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
            responds_to_is_kind_of_class: false,
            is_uiview_kind: false,
        }
    }

    /// Evaluates `[view respondsToSelector:@selector(isKindOfClass:)]` and
    /// `[view isKindOfClass:[UIView class]]`.
    pub const fn is_valid_uiview(&self) -> bool {
        self.responds_to_is_kind_of_class && self.is_uiview_kind
    }
}

/// Minimal `vlc_window_t` projection needed by `vlc_inhibit_GetWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub nsobject: Option<NsObjectHandle>,
}

impl VlcWindow {
    pub fn new(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            nsobject: None,
        }
    }

    pub fn with_nsobject(nsobject: NsObjectHandle) -> Self {
        Self {
            window_type: VlcWindowType::NsObject,
            nsobject: Some(nsobject),
        }
    }
}

/// Sink representing the UIKit main-queue application target for
/// `[UIApplication sharedApplication].idleTimerDisabled`.
pub trait MainQueueTarget {
    /// Applies the idle-timer-disabled state on the main queue.
    fn set_idle_timer_disabled(&mut self, disabled: bool);
}

/// Pure-Rust model of `UIApplication.sharedApplication` idle timer state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct UiApplicationState {
    pub idle_timer_disabled: bool,
    pub dispatch_count: u64,
}

impl UiApplicationState {
    pub const fn new() -> Self {
        Self {
            idle_timer_disabled: false,
            dispatch_count: 0,
        }
    }
}

impl MainQueueTarget for UiApplicationState {
    fn set_idle_timer_disabled(&mut self, disabled: bool) {
        self.idle_timer_disabled = disabled;
        self.dispatch_count = self.dispatch_count.saturating_add(1);
    }
}

/// Computes whether UIKit `idleTimerDisabled` should be `true` for `mask`.
///
/// Mirrors `(mask & VLC_INHIBIT_DISPLAY) == VLC_INHIBIT_DISPLAY`.
#[inline]
pub const fn should_disable_idle_timer(mask: u32) -> bool {
    (mask & VLC_INHIBIT_DISPLAY) == VLC_INHIBIT_DISPLAY
}

/// UIKit screen sleep inhibitor (`vlc_inhibit_t` instance bound to `UpdateInhibit`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UiKitInhibit<T: MainQueueTarget = UiApplicationState> {
    current_mask: u32,
    idle_timer_disabled: bool,
    target: T,
}

impl UiKitInhibit<UiApplicationState> {
    /// Convenience constructor matching `OpenInhibit` using a default
    /// [`UiApplicationState`] target.
    pub fn open_default(window: Option<&VlcWindow>) -> VlcResult<Self> {
        Self::open(window, UiApplicationState::new())
    }
}

impl<T: MainQueueTarget> UiKitInhibit<T> {
    /// Opens the UIKit sleep inhibitor (`OpenInhibit`).
    ///
    /// Validates:
    /// 1. Parent window exists (`vlc_inhibit_GetWindow(ih)`)
    /// 2. `wnd->type == VLC_WINDOW_TYPE_NSOBJECT`
    /// 3. `wnd->handle.nsobject` is present, responds to `isKindOfClass:`,
    ///    and is an instance of `UIView`.
    pub fn open(window: Option<&VlcWindow>, target: T) -> VlcResult<Self> {
        let wnd = window.ok_or_else(|| {
            VlcError::Generic("uikit-inhibit: missing parent vlc_window".to_owned())
        })?;

        if wnd.window_type != VlcWindowType::NsObject {
            return Err(VlcError::Generic(format!(
                "uikit-inhibit: unsupported window type {:?}",
                wnd.window_type
            )));
        }

        let view = wnd.nsobject.as_ref().ok_or_else(|| {
            VlcError::Generic("uikit-inhibit: null nsobject window handle".to_owned())
        })?;

        if !view.responds_to_is_kind_of_class {
            return Err(VlcError::Generic(format!(
                "uikit-inhibit: object '{}' does not respond to isKindOfClass:",
                view.class_name
            )));
        }

        if !view.is_uiview_kind {
            return Err(VlcError::Generic(format!(
                "uikit-inhibit: object '{}' is not a UIView",
                view.class_name
            )));
        }

        Ok(Self {
            current_mask: VLC_INHIBIT_NONE,
            idle_timer_disabled: false,
            target,
        })
    }

    /// Updates inhibition flags (`UpdateInhibit` / `vlc_inhibit_Set`).
    ///
    /// Dispatches `idleTimerDisabled = (mask & VLC_INHIBIT_DISPLAY) == VLC_INHIBIT_DISPLAY`
    /// to the main-queue target.
    pub fn update_inhibit(&mut self, mask: u32) {
        let disabled = should_disable_idle_timer(mask);
        self.current_mask = mask;
        self.idle_timer_disabled = disabled;
        self.target.set_idle_timer_disabled(disabled);
    }

    /// Typed convenience wrapper around [`Self::update_inhibit`].
    pub fn set_flags(&mut self, flags: VlcInhibitFlags) {
        self.update_inhibit(flags.bits());
    }

    /// Returns the most recently applied inhibition mask.
    pub const fn current_mask(&self) -> u32 {
        self.current_mask
    }

    /// Returns the most recently computed `idleTimerDisabled` boolean.
    pub const fn is_idle_timer_disabled(&self) -> bool {
        self.idle_timer_disabled
    }

    /// Returns a shared reference to the main-queue target.
    pub const fn target(&self) -> &T {
        &self.target
    }

    /// Returns a mutable reference to the main-queue target.
    pub fn target_mut(&mut self) -> &mut T {
        &mut self.target
    }

    /// Consumes the inhibitor and returns the underlying target.
    pub fn into_target(self) -> T {
        self.target
    }
}

/// Functional alias matching `OpenInhibit(vlc_object_t *)`.
pub fn open_inhibit<T: MainQueueTarget>(
    window: Option<&VlcWindow>,
    target: T,
) -> VlcResult<UiKitInhibit<T>> {
    UiKitInhibit::open(window, target)
}

/// Functional alias matching `UpdateInhibit(vlc_inhibit_t *, unsigned)`.
pub fn update_inhibit<T: MainQueueTarget>(inhibit: &mut UiKitInhibit<T>, mask: u32) {
    inhibit.update_inhibit(mask);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_flag_constants() {
        assert_eq!(UIKIT_INHIBIT_MODULE.shortname, "UIKit sleep inhibition");
        assert_eq!(
            UIKIT_INHIBIT_MODULE.description,
            "UIKit screen sleep inhibition for iOS and tvOS"
        );
        assert_eq!(UIKIT_INHIBIT_MODULE.capability, "inhibit");
        assert_eq!(UIKIT_INHIBIT_MODULE.score, 10);

        assert_eq!(VLC_INHIBIT_NONE, 0);
        assert_eq!(VLC_INHIBIT_AUDIO, VLC_INHIBIT_SUSPEND);
        assert_eq!(
            VLC_INHIBIT_VIDEO,
            VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY
        );
        assert!(!should_disable_idle_timer(VLC_INHIBIT_NONE));
        assert!(!should_disable_idle_timer(VLC_INHIBIT_AUDIO));
        assert!(should_disable_idle_timer(VLC_INHIBIT_DISPLAY));
        assert!(should_disable_idle_timer(VLC_INHIBIT_VIDEO));
    }

    #[test]
    fn open_inhibit_rejects_invalid_windows_and_non_uiviews() {
        let err_missing = UiKitInhibit::open_default(None).unwrap_err();
        assert!(matches!(err_missing, VlcError::Generic(_)));

        let wrong_type = VlcWindow::new(VlcWindowType::Wayland);
        assert!(matches!(
            UiKitInhibit::open_default(Some(&wrong_type)),
            Err(VlcError::Generic(_))
        ));

        let null_handle = VlcWindow::new(VlcWindowType::NsObject);
        assert!(matches!(
            UiKitInhibit::open_default(Some(&null_handle)),
            Err(VlcError::Generic(_))
        ));

        let unresponsive = VlcWindow::with_nsobject(NsObjectHandle::unresponsive("NSProxy"));
        assert!(matches!(
            UiKitInhibit::open_default(Some(&unresponsive)),
            Err(VlcError::Generic(_))
        ));

        let non_view = VlcWindow::with_nsobject(NsObjectHandle::non_view("NSWindow"));
        assert!(matches!(
            UiKitInhibit::open_default(Some(&non_view)),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn update_inhibit_toggles_idle_timer_on_display_flag() {
        let wnd = VlcWindow::with_nsobject(NsObjectHandle::ui_view("VLCVideoUIView"));
        let mut ih = open_inhibit(Some(&wnd), UiApplicationState::new()).expect("valid UIView");

        assert!(!ih.is_idle_timer_disabled());
        assert_eq!(ih.target().dispatch_count, 0);

        // Audio-only inhibition does not disable the display idle timer.
        update_inhibit(&mut ih, VLC_INHIBIT_AUDIO);
        assert_eq!(ih.current_mask(), VLC_INHIBIT_AUDIO);
        assert!(!ih.is_idle_timer_disabled());
        assert!(!ih.target().idle_timer_disabled);
        assert_eq!(ih.target().dispatch_count, 1);

        // Video inhibition sets VLC_INHIBIT_DISPLAY -> idleTimerDisabled = true.
        ih.set_flags(VlcInhibitFlags::VIDEO);
        assert_eq!(ih.current_mask(), VLC_INHIBIT_VIDEO);
        assert!(ih.is_idle_timer_disabled());
        assert!(ih.target().idle_timer_disabled);
        assert_eq!(ih.target().dispatch_count, 2);

        // Clearing inhibition restores idleTimerDisabled = false.
        update_inhibit(&mut ih, VLC_INHIBIT_NONE);
        assert_eq!(ih.current_mask(), VLC_INHIBIT_NONE);
        assert!(!ih.is_idle_timer_disabled());
        assert!(!ih.target().idle_timer_disabled);
        assert_eq!(ih.target().dispatch_count, 3);
    }
}
