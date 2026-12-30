//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/video/VLCWindow.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/video/VLCWindow.m` (and `VLCWindow.h`)
//! - Copyright (C) 2012-2018 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::{CLOCK_FREQ, VlcError, VlcResult, VlcTick};

/// Fade-out duration in seconds used by `closeAndAnimate:`.
pub const CLOSE_ANIMATION_DURATION_SEC: f64 = 0.9;

/// Fade-in / fade-out duration in seconds used by `orderFront:animate:` and `orderOut:animate:`.
pub const ORDER_ANIMATION_DURATION_SEC: f64 = 0.5;

/// Fade-out duration in VLC ticks used by `closeAndAnimate:`.
pub const CLOSE_ANIMATION_DURATION_TICKS: VlcTick = 900_000;

/// Fade-in / fade-out duration in VLC ticks used by `orderFront:animate:` and `orderOut:animate:`.
pub const ORDER_ANIMATION_DURATION_TICKS: VlcTick = CLOCK_FREQ / 2;

/// 2D point matching AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size matching AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle matching AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Window style bitmask matching AppKit `NSWindowStyleMask`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsWindowStyleMask(u64);

impl NsWindowStyleMask {
    pub const BORDERLESS: Self = Self(0);
    pub const TITLED: Self = Self(1 << 0);
    pub const CLOSABLE: Self = Self(1 << 1);
    pub const MINIATURIZABLE: Self = Self(1 << 2);
    pub const RESIZABLE: Self = Self(1 << 3);
    pub const UNIFIED_TITLE_AND_TOOLBAR: Self = Self(1 << 12);
    pub const HUD_WINDOW: Self = Self(1 << 13);
    pub const FULL_SCREEN: Self = Self(1 << 14);
    pub const FULL_SIZE_CONTENT_VIEW: Self = Self(1 << 15);

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl BitOr for NsWindowStyleMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for NsWindowStyleMask {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for NsWindowStyleMask {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for NsWindowStyleMask {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// Window backing store mode matching AppKit `NSBackingStoreType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsBackingStoreType {
    Retained,
    Nonretained,
    #[default]
    Buffered,
}

/// Window tabbing mode matching AppKit `NSWindowTabbingMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsWindowTabbingMode {
    #[default]
    Automatic,
    Preferred,
    Disallowed,
}

/// Identifies the `sender` argument passed to `orderFront:animate:` / `orderOut:animate:`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum WindowSender {
    #[default]
    None,
    SelfWindow,
    Named(String),
}

/// Completion callback action executed when a window alpha animation finishes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AnimationCompletion {
    None,
    Close,
    OrderOut,
}

/// Active alpha transition scheduled via `NSAnimationContext` preferences helper.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowAnimation {
    pub start_alpha: f64,
    pub target_alpha: f64,
    pub duration: VlcTick,
    pub elapsed: VlcTick,
    pub completion: AnimationCompletion,
}

impl WindowAnimation {
    /// Returns the interpolated alpha value for the current elapsed time.
    pub fn current_alpha(&self) -> f64 {
        if self.duration <= 0 || self.elapsed >= self.duration {
            return self.target_alpha;
        }
        if self.elapsed <= 0 {
            return self.start_alpha;
        }
        let progress = (self.elapsed as f64) / (self.duration as f64);
        let alpha = self.start_alpha + (self.target_alpha - self.start_alpha) * progress;
        clamp_alpha(alpha)
    }

    pub fn is_finished(&self) -> bool {
        self.duration <= 0 || self.elapsed >= self.duration
    }
}

fn clamp_alpha(alpha: f64) -> f64 {
    if alpha.is_nan() {
        0.0
    } else {
        alpha.clamp(0.0, 1.0)
    }
}

/// Pure-Rust representation of `VLCWindow` (`NSWindow` subclass).
///
/// Mirrors the state, overrides, and animated visibility/close state machine
/// from `modules/gui/macosx/windows/video/VLCWindow.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcWindow {
    content_rect: NsRect,
    style_mask: NsWindowStyleMask,
    backing_type: NsBackingStoreType,
    defer: bool,
    restorable: bool,
    tabbing_mode: NsWindowTabbingMode,
    b_can_become_key_window: bool,
    b_isset_can_become_key_window: bool,
    b_can_become_main_window: bool,
    b_isset_can_become_main_window: bool,
    has_active_video: bool,
    fullscreen: bool,
    visible: bool,
    closed: bool,
    alpha_value: f64,
    reduce_motion: bool,
    active_animation: Option<WindowAnimation>,
    last_order_sender: WindowSender,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self::init_with_content_rect(
            NsRect::default(),
            NsWindowStyleMask::TITLED
                | NsWindowStyleMask::CLOSABLE
                | NsWindowStyleMask::MINIATURIZABLE
                | NsWindowStyleMask::RESIZABLE,
            NsBackingStoreType::Buffered,
            false,
        )
    }
}

impl fmt::Display for VlcWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcWindow(visible={}, closed={}, alpha={:.2}, native_fs={})",
            self.visible,
            self.closed,
            self.alpha_value,
            self.is_in_native_fullscreen()
        )
    }
}

impl VlcWindow {
    /// Port of `-[VLCWindow initWithContentRect:styleMask:backing:defer:]`.
    ///
    /// Disables macOS relaunch window restoration and disallows automatic window tabbing.
    pub fn init_with_content_rect(
        content_rect: NsRect,
        style_mask: NsWindowStyleMask,
        backing_type: NsBackingStoreType,
        defer: bool,
    ) -> Self {
        Self {
            content_rect,
            style_mask,
            backing_type,
            defer,
            restorable: false,
            tabbing_mode: NsWindowTabbingMode::Disallowed,
            b_can_become_key_window: false,
            b_isset_can_become_key_window: false,
            b_can_become_main_window: false,
            b_isset_can_become_main_window: false,
            has_active_video: false,
            fullscreen: false,
            visible: false,
            closed: false,
            alpha_value: 1.0,
            reduce_motion: false,
            active_animation: None,
            last_order_sender: WindowSender::None,
        }
    }

    /// Port of `-[VLCWindow setCanBecomeKeyWindow:]`.
    pub fn set_can_become_key_window(&mut self, can_become_key: bool) {
        self.b_isset_can_become_key_window = true;
        self.b_can_become_key_window = can_become_key;
    }

    /// Port of `-[VLCWindow canBecomeKeyWindow]`.
    ///
    /// Returns the explicit override if set; otherwise mirrors `NSWindow`
    /// default behavior (`YES` if titled or resizable).
    pub fn can_become_key_window(&self) -> bool {
        if self.b_isset_can_become_key_window {
            return self.b_can_become_key_window;
        }
        self.super_can_become_key_window()
    }

    /// Port of `-[VLCWindow setCanBecomeMainWindow:]`.
    pub fn set_can_become_main_window(&mut self, can_become_main: bool) {
        self.b_isset_can_become_main_window = true;
        self.b_can_become_main_window = can_become_main;
    }

    /// Port of `-[VLCWindow canBecomeMainWindow]`.
    ///
    /// Returns the explicit override if set; otherwise mirrors `NSWindow`
    /// default behavior (`YES` if titled or resizable).
    pub fn can_become_main_window(&self) -> bool {
        if self.b_isset_can_become_main_window {
            return self.b_can_become_main_window;
        }
        self.super_can_become_main_window()
    }

    /// Port of `-[VLCWindow closeAndAnimate:]`.
    ///
    /// When `animate` is `false`, closes the window immediately (`[super close]`).
    /// When `animate` is `true`, resets alpha to `1.0` and schedules a 0.9s
    /// fade-out to `0.0` whose completion handler closes the window.
    pub fn close_and_animate(&mut self, animate: bool) {
        if !animate {
            self.active_animation = None;
            self.super_close();
            return;
        }

        self.set_alpha_value(1.0);
        self.run_animation(
            CLOSE_ANIMATION_DURATION_TICKS,
            0.0,
            AnimationCompletion::Close,
        );
    }

    /// Port of `-[VLCWindow orderOut:animate:]`.
    ///
    /// When `animate` is `false`, hides immediately with `sender`.
    /// When `alpha_value == 0.0`, hides immediately with `WindowSender::SelfWindow`.
    /// Otherwise schedules a 0.5s fade-out to `0.0` that calls `orderOut:self` on completion.
    pub fn order_out(&mut self, sender: WindowSender, animate: bool) {
        if !animate {
            self.active_animation = None;
            self.super_order_out(sender);
            return;
        }

        if self.alpha_value == 0.0 {
            self.active_animation = None;
            self.super_order_out(WindowSender::SelfWindow);
            return;
        }

        self.run_animation(
            ORDER_ANIMATION_DURATION_TICKS,
            0.0,
            AnimationCompletion::OrderOut,
        );
    }

    /// Port of `-[VLCWindow orderFront:animate:]`.
    ///
    /// When `animate` is `false`, shows immediately with `sender` and sets alpha to `1.0`.
    /// When `animate` is `true`:
    /// - If currently hidden, sets alpha to `0.0` and orders front with `sender` before fading in.
    /// - Else if `alpha_value == 1.0`, orders front with `WindowSender::SelfWindow` and returns.
    /// - Schedules a 0.5s fade-in to `1.0` with no completion action.
    pub fn order_front(&mut self, sender: WindowSender, animate: bool) {
        if !animate {
            self.active_animation = None;
            self.super_order_front(sender);
            self.set_alpha_value(1.0);
            return;
        }

        if !self.is_visible() {
            self.set_alpha_value(0.0);
            self.super_order_front(sender);
        } else if self.alpha_value == 1.0 {
            self.active_animation = None;
            self.super_order_front(WindowSender::SelfWindow);
            return;
        }

        self.run_animation(
            ORDER_ANIMATION_DURATION_TICKS,
            1.0,
            AnimationCompletion::None,
        );
    }

    /// Port of `-[VLCWindow isInNativeFullscreen]`.
    pub const fn is_in_native_fullscreen(&self) -> bool {
        (self.style_mask.bits() & NsWindowStyleMask::FULL_SCREEN.bits())
            == NsWindowStyleMask::FULL_SCREEN.bits()
    }

    /// Advances any active fade animation by `delta_ticks`.
    ///
    /// Returns `Ok(true)` if an active animation finished during this step.
    pub fn step_animation(&mut self, delta_ticks: VlcTick) -> VlcResult<bool> {
        if delta_ticks < 0 {
            return Err(VlcError::InvalidArg(
                "animation delta_ticks must be non-negative".to_string(),
            ));
        }

        let Some(mut anim) = self.active_animation.take() else {
            return Ok(false);
        };

        anim.elapsed = anim.elapsed.saturating_add(delta_ticks);
        self.alpha_value = anim.current_alpha();

        if anim.is_finished() {
            self.apply_completion(anim.completion);
            return Ok(true);
        }

        self.active_animation = Some(anim);
        Ok(false)
    }

    /// Advances any active fade animation by `delta_sec` seconds.
    pub fn step_animation_sec(&mut self, delta_sec: f64) -> VlcResult<bool> {
        if !delta_sec.is_finite() || delta_sec < 0.0 {
            return Err(VlcError::InvalidArg(
                "animation delta_sec must be finite and non-negative".to_string(),
            ));
        }
        let ticks = (delta_sec * CLOCK_FREQ as f64).round() as VlcTick;
        self.step_animation(ticks)
    }

    /// Immediately finishes any active animation, applying its target alpha and completion handler.
    pub fn complete_animation(&mut self) {
        if let Some(anim) = self.active_animation.take() {
            self.alpha_value = clamp_alpha(anim.target_alpha);
            self.apply_completion(anim.completion);
        }
    }

    pub const fn content_rect(&self) -> NsRect {
        self.content_rect
    }

    pub fn set_content_rect(&mut self, rect: NsRect) {
        self.content_rect = rect;
    }

    pub const fn style_mask(&self) -> NsWindowStyleMask {
        self.style_mask
    }

    pub fn set_style_mask(&mut self, style_mask: NsWindowStyleMask) {
        self.style_mask = style_mask;
    }

    pub const fn backing_type(&self) -> NsBackingStoreType {
        self.backing_type
    }

    pub const fn is_defer(&self) -> bool {
        self.defer
    }

    pub const fn is_restorable(&self) -> bool {
        self.restorable
    }

    pub fn set_restorable(&mut self, restorable: bool) {
        self.restorable = restorable;
    }

    pub const fn tabbing_mode(&self) -> NsWindowTabbingMode {
        self.tabbing_mode
    }

    pub fn set_tabbing_mode(&mut self, mode: NsWindowTabbingMode) {
        self.tabbing_mode = mode;
    }

    pub const fn has_active_video(&self) -> bool {
        self.has_active_video
    }

    pub fn set_has_active_video(&mut self, has_active_video: bool) {
        self.has_active_video = has_active_video;
    }

    pub const fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    pub const fn alpha_value(&self) -> f64 {
        self.alpha_value
    }

    pub fn set_alpha_value(&mut self, alpha: f64) {
        self.alpha_value = clamp_alpha(alpha);
    }

    /// Validated setter for `alpha_value` ensuring a finite `[0.0, 1.0]` value.
    pub fn set_alpha_value_checked(&mut self, alpha: f64) -> VlcResult<()> {
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(VlcError::InvalidArg(format!(
                "alpha_value must be within [0.0, 1.0], got {alpha}"
            )));
        }
        self.alpha_value = alpha;
        Ok(())
    }

    pub const fn reduce_motion(&self) -> bool {
        self.reduce_motion
    }

    /// Configures accessibility reduce-motion preference honored by `NSAnimationContext`.
    pub fn set_reduce_motion(&mut self, reduce_motion: bool) {
        self.reduce_motion = reduce_motion;
    }

    pub const fn active_animation(&self) -> Option<&WindowAnimation> {
        self.active_animation.as_ref()
    }

    pub const fn last_order_sender(&self) -> &WindowSender {
        &self.last_order_sender
    }

    fn super_can_become_key_window(&self) -> bool {
        self.style_mask
            .intersects(NsWindowStyleMask::TITLED | NsWindowStyleMask::RESIZABLE)
    }

    fn super_can_become_main_window(&self) -> bool {
        self.style_mask
            .intersects(NsWindowStyleMask::TITLED | NsWindowStyleMask::RESIZABLE)
    }

    fn super_close(&mut self) {
        self.closed = true;
        self.visible = false;
    }

    fn super_order_out(&mut self, sender: WindowSender) {
        self.visible = false;
        self.last_order_sender = sender;
    }

    fn super_order_front(&mut self, sender: WindowSender) {
        self.visible = true;
        self.closed = false;
        self.last_order_sender = sender;
    }

    fn run_animation(
        &mut self,
        duration: VlcTick,
        target_alpha: f64,
        completion: AnimationCompletion,
    ) {
        let effective_duration = if self.reduce_motion { 0 } else { duration };
        let anim = WindowAnimation {
            start_alpha: self.alpha_value,
            target_alpha: clamp_alpha(target_alpha),
            duration: effective_duration,
            elapsed: 0,
            completion,
        };

        if anim.is_finished() {
            self.active_animation = None;
            self.alpha_value = anim.target_alpha;
            self.apply_completion(anim.completion);
        } else {
            self.active_animation = Some(anim);
        }
    }

    fn apply_completion(&mut self, completion: AnimationCompletion) {
        match completion {
            AnimationCompletion::None => {}
            AnimationCompletion::Close => self.super_close(),
            AnimationCompletion::OrderOut => self.super_order_out(WindowSender::SelfWindow),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_non_restorable_and_disallowed_tabbing() {
        let rect = NsRect::new(10.0, 20.0, 1280.0, 720.0);
        let win = VlcWindow::init_with_content_rect(
            rect,
            NsWindowStyleMask::BORDERLESS,
            NsBackingStoreType::Buffered,
            true,
        );

        assert!(!win.is_restorable());
        assert_eq!(win.tabbing_mode(), NsWindowTabbingMode::Disallowed);
        assert_eq!(win.content_rect(), rect);
        assert_eq!(win.alpha_value(), 1.0);
        assert!(!win.is_visible());
        assert!(!win.is_closed());
        assert!(!win.is_in_native_fullscreen());
    }

    #[test]
    fn key_and_main_window_overrides_work() {
        let mut win = VlcWindow::init_with_content_rect(
            NsRect::default(),
            NsWindowStyleMask::BORDERLESS,
            NsBackingStoreType::Buffered,
            false,
        );

        // Borderless NSWindow defaults to false for key and main window eligibility.
        assert!(!win.can_become_key_window());
        assert!(!win.can_become_main_window());

        win.set_can_become_key_window(true);
        win.set_can_become_main_window(true);
        assert!(win.can_become_key_window());
        assert!(win.can_become_main_window());

        win.set_can_become_key_window(false);
        assert!(!win.can_become_key_window());
        assert!(win.can_become_main_window());
    }

    #[test]
    fn close_and_animate_transitions_alpha_and_closes() {
        let mut win = VlcWindow::default();
        win.order_front(WindowSender::Named("app".to_string()), false);
        assert!(win.is_visible());
        assert_eq!(win.alpha_value(), 1.0);

        win.set_alpha_value(0.25);
        win.close_and_animate(true);
        // closeAndAnimate: resets alpha to 1.0 before fading out over 0.9s.
        assert_eq!(win.alpha_value(), 1.0);
        let anim = win.active_animation().expect("close animation scheduled");
        assert_eq!(anim.duration, CLOSE_ANIMATION_DURATION_TICKS);
        assert_eq!(anim.target_alpha, 0.0);

        // Halfway through 0.9s -> alpha ~0.5, still open.
        assert!(!win.step_animation(CLOSE_ANIMATION_DURATION_TICKS / 2).unwrap());
        assert!((win.alpha_value() - 0.5).abs() < 1e-6);
        assert!(!win.is_closed());

        // Remaining half -> alpha 0.0, closed and hidden.
        assert!(win.step_animation(CLOSE_ANIMATION_DURATION_TICKS / 2).unwrap());
        assert_eq!(win.alpha_value(), 0.0);
        assert!(win.is_closed());
        assert!(!win.is_visible());
    }

    #[test]
    fn order_front_and_order_out_animation_edges() {
        let mut win = VlcWindow::default();

        // Hidden -> orderFront:animate:YES sets alpha 0.0, orders front, and fades to 1.0.
        win.order_front(WindowSender::Named("menu".to_string()), true);
        assert!(win.is_visible());
        assert_eq!(win.alpha_value(), 0.0);
        assert_eq!(win.last_order_sender(), &WindowSender::Named("menu".to_string()));
        assert_eq!(
            win.active_animation().map(|a| a.duration),
            Some(ORDER_ANIMATION_DURATION_TICKS)
        );

        win.complete_animation();
        assert_eq!(win.alpha_value(), 1.0);

        // Visible with alpha 1.0 -> orderFront:animate:YES skips animation and calls self sender.
        win.order_front(WindowSender::Named("ignored".to_string()), true);
        assert!(win.active_animation().is_none());
        assert_eq!(win.last_order_sender(), &WindowSender::SelfWindow);

        // Reduce motion completes orderOut:animate:YES immediately.
        win.set_reduce_motion(true);
        win.order_out(WindowSender::Named("hide".to_string()), true);
        assert!(!win.is_visible());
        assert_eq!(win.alpha_value(), 0.0);
        assert_eq!(win.last_order_sender(), &WindowSender::SelfWindow);
        assert!(win.active_animation().is_none());
    }

    #[test]
    fn native_fullscreen_flag_and_validation_checks() {
        let mut win = VlcWindow::init_with_content_rect(
            NsRect::default(),
            NsWindowStyleMask::TITLED | NsWindowStyleMask::FULL_SCREEN,
            NsBackingStoreType::Buffered,
            false,
        );
        assert!(win.is_in_native_fullscreen());

        win.set_style_mask(win.style_mask().difference(NsWindowStyleMask::FULL_SCREEN));
        assert!(!win.is_in_native_fullscreen());

        assert!(win.set_alpha_value_checked(1.5).is_err());
        assert!(win.step_animation(-1).is_err());
        assert!(win.step_animation_sec(f64::NAN).is_err());
    }
}
