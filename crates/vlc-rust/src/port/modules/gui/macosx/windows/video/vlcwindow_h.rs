//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/video/VLCWindow.h`.
//!
//! Original provenance:
//! - File: `modules/gui/macosx/windows/video/VLCWindow.h`
//! - Copyright (C) 2012-2018 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later

use std::fmt;

use crate::prelude::*;

/// Duration in seconds for `closeAndAnimate:` fade-out (`0.9` s in upstream `VLCWindow`).
pub const VLC_WINDOW_CLOSE_ANIMATION_DURATION_SEC: f64 = 0.9;

/// Duration in seconds for `orderFront:animate:` and `orderOut:animate:` (`0.5` s in upstream `VLCWindow`).
pub const VLC_WINDOW_ORDER_ANIMATION_DURATION_SEC: f64 = 0.5;

/// `NSWindowStyleMaskFullScreen` bit flag mirrored for native fullscreen detection.
pub const NS_WINDOW_STYLE_MASK_FULL_SCREEN: u64 = 1 << 14;

/// Common Cocoa window style mask constants used with `VlcWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStyleMask(pub u64);

impl WindowStyleMask {
    pub const BORDERLESS: Self = Self(0);
    pub const TITLED: Self = Self(1 << 0);
    pub const CLOSABLE: Self = Self(1 << 1);
    pub const MINIATURIZABLE: Self = Self(1 << 2);
    pub const RESIZABLE: Self = Self(1 << 3);
    pub const FULL_SCREEN: Self = Self(NS_WINDOW_STYLE_MASK_FULL_SCREEN);

    /// Returns `true` when all bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Combines two style masks with bitwise OR.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Removes the bits in `other` from `self`.
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Forward-declared reference to `VLCVoutView` (`@class VLCVoutView;`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcVoutViewRef {
    pub id: u64,
    pub label: String,
}

impl VlcVoutViewRef {
    /// Creates a new forward-declared `VLCVoutView` handle.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Kind of window visibility animation triggered by `VLCWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowAnimationKind {
    Close,
    OrderFront,
    OrderOut,
}

/// Pending or active window alpha animation descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowAnimation {
    pub kind: WindowAnimationKind,
    pub duration_ticks: VlcTick,
    pub start_alpha: f64,
    pub target_alpha: f64,
    pub sender: Option<String>,
}

impl WindowAnimation {
    /// Returns the animation duration in fractional seconds.
    pub fn duration_sec(&self) -> f64 {
        self.duration_ticks as f64 / CLOCK_FREQ as f64
    }
}

/// Rust counterpart of Cocoa's `<NSAnimationDelegate>` protocol adopted by `VLCWindow`.
pub trait NsAnimationDelegate {
    /// Called before an animation begins; returning `false` vetoes the animation.
    fn animation_should_start(&mut self, _animation: &WindowAnimation) -> bool {
        true
    }

    /// Called when an animation reaches completion or is cancelled.
    fn animation_did_end(&mut self, _animation: &WindowAnimation, _completed: bool) {}
}

/// Interface contract corresponding to `@interface VLCWindow : NSWindow <NSAnimationDelegate>`.
pub trait VlcWindowInterface: NsAnimationDelegate {
    fn can_become_key_window(&self) -> bool;
    fn set_can_become_key_window(&mut self, can_become_key: bool);

    fn can_become_main_window(&self) -> bool;
    fn set_can_become_main_window(&mut self, can_become_main: bool);

    fn has_active_video(&self) -> bool;
    fn set_has_active_video(&mut self, has_active_video: bool);

    fn fullscreen(&self) -> bool;
    fn set_fullscreen(&mut self, fullscreen: bool);

    fn is_in_native_fullscreen(&self) -> bool;

    fn close_and_animate(&mut self, animate: bool) -> VlcResult<()>;
    fn order_front(&mut self, sender: Option<&str>, animate: bool) -> VlcResult<()>;
    fn order_out(&mut self, sender: Option<&str>, animate: bool) -> VlcResult<()>;
}

/// Pure-Rust representation of `VLCWindow` (`NSWindow` extension for macOS video windows).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcWindow {
    style_mask: WindowStyleMask,
    alpha_value: f64,
    visible: bool,
    closed: bool,
    restorable: bool,
    tabbing_disallowed: bool,
    base_can_become_key: bool,
    base_can_become_main: bool,
    can_become_key_override: Option<bool>,
    can_become_main_override: Option<bool>,
    has_active_video: bool,
    fullscreen: bool,
    vout_view: Option<VlcVoutViewRef>,
    active_animation: Option<WindowAnimation>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::new(
            WindowStyleMask::TITLED
                .union(WindowStyleMask::CLOSABLE)
                .union(WindowStyleMask::MINIATURIZABLE)
                .union(WindowStyleMask::RESIZABLE),
        )
    }
}

impl VlcWindow {
    /// Initializes a `VLCWindow` with the given style mask.
    ///
    /// Mirrors upstream defaults: disables window restoration and disallows tabbing.
    pub fn new(style_mask: WindowStyleMask) -> Self {
        let can_become_key = !style_mask.eq(&WindowStyleMask::BORDERLESS)
            || style_mask.contains(WindowStyleMask::FULL_SCREEN);
        Self {
            style_mask,
            alpha_value: 1.0,
            visible: false,
            closed: false,
            restorable: false,
            tabbing_disallowed: true,
            base_can_become_key: can_become_key,
            base_can_become_main: style_mask.contains(WindowStyleMask::TITLED),
            can_become_key_override: None,
            can_become_main_override: None,
            has_active_video: false,
            fullscreen: style_mask.contains(WindowStyleMask::FULL_SCREEN),
            vout_view: None,
            active_animation: None,
        }
    }

    /// Returns the underlying window style mask.
    pub const fn style_mask(&self) -> WindowStyleMask {
        self.style_mask
    }

    /// Updates the underlying window style mask.
    pub fn set_style_mask(&mut self, style_mask: WindowStyleMask) {
        self.style_mask = style_mask;
    }

    /// Returns the current window alpha value in `[0.0, 1.0]`.
    pub const fn alpha_value(&self) -> f64 {
        self.alpha_value
    }

    /// Sets the window alpha value, clamping to `[0.0, 1.0]`.
    pub fn set_alpha_value(&mut self, alpha: f64) {
        self.alpha_value = if alpha.is_nan() {
            1.0
        } else {
            alpha.clamp(0.0, 1.0)
        };
    }

    /// Returns whether the window is currently visible on screen.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether the window has been closed.
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// Returns whether macOS state restoration is enabled (`false` by default in `VLCWindow`).
    pub const fn is_restorable(&self) -> bool {
        self.restorable
    }

    /// Returns whether Cocoa automatic window tabbing is disallowed (`true` by default in `VLCWindow`).
    pub const fn is_tabbing_disallowed(&self) -> bool {
        self.tabbing_disallowed
    }

    /// Attaches or clears the associated `VLCVoutView` reference.
    pub fn set_vout_view(&mut self, vout_view: Option<VlcVoutViewRef>) {
        self.vout_view = vout_view;
    }

    /// Returns the associated `VLCVoutView` reference, if any.
    pub fn vout_view(&self) -> Option<&VlcVoutViewRef> {
        self.vout_view.as_ref()
    }

    /// Returns the currently scheduled animation, if any.
    pub fn active_animation(&self) -> Option<&WindowAnimation> {
        self.active_animation.as_ref()
    }

    /// Advances or finishes any pending animation and applies its terminal window state.
    pub fn finish_active_animation(&mut self) -> Option<WindowAnimation> {
        let anim = self.active_animation.take()?;
        self.alpha_value = anim.target_alpha;
        match anim.kind {
            WindowAnimationKind::Close => {
                self.visible = false;
                self.closed = true;
            }
            WindowAnimationKind::OrderFront => {
                self.visible = true;
                self.closed = false;
            }
            WindowAnimationKind::OrderOut => {
                self.visible = false;
            }
        }
        self.animation_did_end(&anim, true);
        Some(anim)
    }

    /// Clears explicit overrides so `canBecomeKeyWindow` / `canBecomeMainWindow` fall back to `NSWindow`.
    pub fn reset_focus_overrides(&mut self) {
        self.can_become_key_override = None;
        self.can_become_main_override = None;
    }

    fn secs_to_ticks(secs: f64) -> VlcTick {
        (secs * CLOCK_FREQ as f64).round() as VlcTick
    }
}

impl NsAnimationDelegate for VlcWindow {
    fn animation_should_start(&mut self, _animation: &WindowAnimation) -> bool {
        !self.closed
    }

    fn animation_did_end(&mut self, _animation: &WindowAnimation, _completed: bool) {}
}

impl VlcWindowInterface for VlcWindow {
    fn can_become_key_window(&self) -> bool {
        self.can_become_key_override
            .unwrap_or(self.base_can_become_key)
    }

    fn set_can_become_key_window(&mut self, can_become_key: bool) {
        self.can_become_key_override = Some(can_become_key);
    }

    fn can_become_main_window(&self) -> bool {
        self.can_become_main_override
            .unwrap_or(self.base_can_become_main)
    }

    fn set_can_become_main_window(&mut self, can_become_main: bool) {
        self.can_become_main_override = Some(can_become_main);
    }

    fn has_active_video(&self) -> bool {
        self.has_active_video
    }

    fn set_has_active_video(&mut self, has_active_video: bool) {
        self.has_active_video = has_active_video;
    }

    fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    fn is_in_native_fullscreen(&self) -> bool {
        self.style_mask.contains(WindowStyleMask::FULL_SCREEN)
    }

    fn close_and_animate(&mut self, animate: bool) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("window is already closed".into()));
        }
        if !animate {
            self.active_animation = None;
            self.visible = false;
            self.closed = true;
            return Ok(());
        }

        self.set_alpha_value(1.0);
        let anim = WindowAnimation {
            kind: WindowAnimationKind::Close,
            duration_ticks: Self::secs_to_ticks(VLC_WINDOW_CLOSE_ANIMATION_DURATION_SEC),
            start_alpha: 1.0,
            target_alpha: 0.0,
            sender: None,
        };
        if !self.animation_should_start(&anim) {
            return Err(VlcError::Generic("close animation vetoed by delegate".into()));
        }
        self.active_animation = Some(anim);
        Ok(())
    }

    fn order_front(&mut self, sender: Option<&str>, animate: bool) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("cannot order front a closed window".into()));
        }
        if !animate {
            self.active_animation = None;
            self.visible = true;
            self.set_alpha_value(1.0);
            return Ok(());
        }

        if !self.visible {
            self.set_alpha_value(0.0);
            self.visible = true;
        } else if (self.alpha_value - 1.0).abs() <= f64::EPSILON {
            return Ok(());
        }

        let anim = WindowAnimation {
            kind: WindowAnimationKind::OrderFront,
            duration_ticks: Self::secs_to_ticks(VLC_WINDOW_ORDER_ANIMATION_DURATION_SEC),
            start_alpha: self.alpha_value,
            target_alpha: 1.0,
            sender: sender.map(str::to_owned),
        };
        if !self.animation_should_start(&anim) {
            return Err(VlcError::Generic(
                "orderFront animation vetoed by delegate".into(),
            ));
        }
        self.active_animation = Some(anim);
        Ok(())
    }

    fn order_out(&mut self, sender: Option<&str>, animate: bool) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("cannot order out a closed window".into()));
        }
        if !animate {
            self.active_animation = None;
            self.visible = false;
            return Ok(());
        }

        if self.alpha_value == 0.0 {
            self.visible = false;
            return Ok(());
        }

        let anim = WindowAnimation {
            kind: WindowAnimationKind::OrderOut,
            duration_ticks: Self::secs_to_ticks(VLC_WINDOW_ORDER_ANIMATION_DURATION_SEC),
            start_alpha: self.alpha_value,
            target_alpha: 0.0,
            sender: sender.map(str::to_owned),
        };
        if !self.animation_should_start(&anim) {
            return Err(VlcError::Generic(
                "orderOut animation vetoed by delegate".into(),
            ));
        }
        self.active_animation = Some(anim);
        Ok(())
    }
}

impl fmt::Display for VlcWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcWindow(visible={}, closed={}, fullscreen={}, native_fullscreen={}, has_active_video={}, alpha={:.2})",
            self.visible,
            self.closed,
            self.fullscreen,
            self.is_in_native_fullscreen(),
            self.has_active_video,
            self.alpha_value
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_native_fullscreen_flag() {
        let mut win = VlcWindow::default();
        assert!(!win.is_restorable());
        assert!(win.is_tabbing_disallowed());
        assert!(!win.is_in_native_fullscreen());
        assert!(win.can_become_key_window());
        assert!(win.can_become_main_window());

        win.set_style_mask(win.style_mask().union(WindowStyleMask::FULL_SCREEN));
        assert!(win.is_in_native_fullscreen());
    }

    #[test]
    fn key_and_main_window_overrides_and_video_flags() {
        let mut win = VlcWindow::new(WindowStyleMask::BORDERLESS);
        assert!(!win.can_become_key_window());
        assert!(!win.can_become_main_window());

        win.set_can_become_key_window(true);
        win.set_can_become_main_window(true);
        win.set_has_active_video(true);
        win.set_fullscreen(true);

        assert!(win.can_become_key_window());
        assert!(win.can_become_main_window());
        assert!(win.has_active_video());
        assert!(win.fullscreen());

        win.reset_focus_overrides();
        assert!(!win.can_become_key_window());
        assert!(!win.can_become_main_window());
    }

    #[test]
    fn order_front_out_and_close_animations() {
        let mut win = VlcWindow::default();

        win.order_front(Some("VLCMain"), true)
            .expect("orderFront should schedule fade-in");
        assert!(win.is_visible());
        assert_eq!(win.alpha_value(), 0.0);
        let front_anim = win
            .finish_active_animation()
            .expect("orderFront animation should be pending");
        assert_eq!(front_anim.kind, WindowAnimationKind::OrderFront);
        assert_eq!(front_anim.duration_ticks, vlc_tick_from_ms(500));
        assert_eq!(win.alpha_value(), 1.0);

        win.order_out(Some("VLCMain"), true)
            .expect("orderOut should schedule fade-out");
        let out_anim = win
            .finish_active_animation()
            .expect("orderOut animation should be pending");
        assert_eq!(out_anim.kind, WindowAnimationKind::OrderOut);
        assert!(!win.is_visible());
        assert_eq!(win.alpha_value(), 0.0);

        win.close_and_animate(true)
            .expect("closeAndAnimate should schedule fade-out");
        let close_anim = win
            .finish_active_animation()
            .expect("close animation should be pending");
        assert_eq!(close_anim.kind, WindowAnimationKind::Close);
        assert_eq!(close_anim.duration_ticks, vlc_tick_from_ms(900));
        assert!(win.is_closed());
        assert!(win.order_front(None, false).is_err());
    }
}
