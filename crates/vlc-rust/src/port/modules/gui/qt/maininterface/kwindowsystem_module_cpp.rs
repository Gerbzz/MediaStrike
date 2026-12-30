//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/kwindowsystem_module.cpp`
//! (with companion interface definitions from `windoweffects_module.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later workspace)
//! - Upstream path: `modules/gui/qt/maininterface/kwindowsystem_module.cpp`
//!
//! Provides the `qtwindoweffects` module (`QtKWindowSystem`, score `10`) backed by
//! a safe pure-Rust `KWindowEffects` abstraction for querying and applying window
//! blur-behind effects.

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// Upstream `add_shortcut("QtKWindowSystem")`.
pub const MODULE_SHORTCUT: &str = "QtKWindowSystem";
/// Upstream `set_description("Provides window effects through KWindowSystem.")`.
pub const MODULE_DESCRIPTION: &str = "Provides window effects through KWindowSystem.";
/// Upstream `set_capability("qtwindoweffects", 10)`.
pub const MODULE_CAPABILITY: &str = "qtwindoweffects";
/// Upstream capability priority score (`10`).
pub const MODULE_SCORE: i32 = 10;

/// Static descriptor mirroring the `vlc_module_begin()` .. `vlc_module_end()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortcut: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Returns the VLC plugin descriptor for `kwindowsystem_module`.
pub const fn module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        shortcut: MODULE_SHORTCUT,
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
    }
}

/// Window effects exposed by `WindowEffectsModule::Effect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum WindowEffect {
    BlurBehind,
}

/// Corresponding `KWindowEffects::Effect` enum variants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum KWindowEffect {
    BlurBehind,
}

impl KWindowEffect {
    /// Maps a `WindowEffectsModule::Effect` to `KWindowEffects::Effect`.
    /// Mirrors the `switch (effect)` mapping in `isEffectAvailable`.
    pub const fn from_window_effect(effect: WindowEffect) -> Option<Self> {
        match effect {
            WindowEffect::BlurBehind => Some(Self::BlurBehind),
        }
    }
}

/// Rectangular area in logical window pixels, used by [`Region`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl WindowRect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Pure-Rust representation of `QRegion` passed to `setBlurBehind`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Region {
    rects: Vec<WindowRect>,
}

impl Region {
    /// Constructs an empty region (matching `const QRegion& region = {}`).
    pub const fn empty() -> Self {
        Self { rects: Vec::new() }
    }

    /// Constructs a region from a list of rectangles, filtering empty rects.
    pub fn from_rects(rects: impl IntoIterator<Item = WindowRect>) -> Self {
        let rects = rects.into_iter().filter(|r| !r.is_empty()).collect();
        Self { rects }
    }

    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    pub fn rects(&self) -> &[WindowRect] {
        &self.rects
    }
}

/// Pure-Rust handle representing a target `QWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowHandle {
    pub id: u64,
    pub blur_behind_enabled: bool,
    pub blur_region: Region,
}

impl WindowHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            blur_behind_enabled: false,
            blur_region: Region::empty(),
        }
    }
}

/// Pure-Rust model of the `KWindowEffects` runtime environment.
#[derive(Debug, Clone, Default)]
pub struct KWindowEffectsContext {
    available_effects: BTreeSet<KWindowEffect>,
    applied_calls: Vec<(u64, bool, Region)>,
}

impl KWindowEffectsContext {
    /// Creates an environment where no `KWindowEffects` features are available.
    pub fn unavailable() -> Self {
        Self::default()
    }

    /// Creates an environment with `BlurBehind` enabled.
    pub fn with_blur_behind() -> Self {
        let mut available_effects = BTreeSet::new();
        available_effects.insert(KWindowEffect::BlurBehind);
        Self {
            available_effects,
            applied_calls: Vec::new(),
        }
    }

    /// Enables or disables a specific `KWindowEffect` in this environment.
    pub fn set_effect_available(&mut self, effect: KWindowEffect, available: bool) {
        if available {
            self.available_effects.insert(effect);
        } else {
            self.available_effects.remove(&effect);
        }
    }

    /// Mirrors `KWindowEffects::isEffectAvailable(kWindowEffect)`.
    pub fn is_kwindow_effect_available(&self, effect: KWindowEffect) -> bool {
        self.available_effects.contains(&effect)
    }

    /// Mirrors `KWindowEffects::enableBlurBehind(window, enable, region)`.
    pub fn enable_blur_behind(
        &mut self,
        window: Option<&mut WindowHandle>,
        enable: bool,
        region: &Region,
    ) {
        if let Some(win) = window {
            win.blur_behind_enabled = enable;
            win.blur_region = if enable {
                region.clone()
            } else {
                Region::empty()
            };
            self.applied_calls.push((win.id, enable, win.blur_region.clone()));
        }
    }

    /// History of `enableBlurBehind` invocations for inspection/testing.
    pub fn applied_calls(&self) -> &[(u64, bool, Region)] {
        &self.applied_calls
    }
}

/// Mirrors `static bool isEffectAvailable(const QWindow*, const WindowEffectsModule::Effect effect)`.
pub fn is_effect_available(
    ctx: &KWindowEffectsContext,
    _window: Option<&WindowHandle>,
    effect: WindowEffect,
) -> bool {
    let Some(k_effect) = KWindowEffect::from_window_effect(effect) else {
        return false;
    };
    ctx.is_kwindow_effect_available(k_effect)
}

/// Mirrors `static void setBlurBehind(QWindow* const window, const bool enable = true, const QRegion& region = {})`.
pub fn set_blur_behind(
    ctx: &mut KWindowEffectsContext,
    window: Option<&mut WindowHandle>,
    enable: bool,
    region: &Region,
) {
    ctx.enable_blur_behind(window, enable, region);
}

/// Pure-Rust representation of `struct WindowEffectsModule` bound to the
/// `QtKWindowSystem` implementation.
#[derive(Debug, Clone)]
pub struct WindowEffectsModule {
    context: KWindowEffectsContext,
    is_effect_available_fn: fn(&KWindowEffectsContext, Option<&WindowHandle>, WindowEffect) -> bool,
    set_blur_behind_fn: fn(&mut KWindowEffectsContext, Option<&mut WindowHandle>, bool, &Region),
}

impl fmt::Display for WindowEffectsModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "WindowEffectsModule({}, capability={}, score={})",
            MODULE_SHORTCUT, MODULE_CAPABILITY, MODULE_SCORE
        )
    }
}

impl WindowEffectsModule {
    /// Checks whether `effect` is available on the underlying `KWindowEffects` backend.
    pub fn is_effect_available(
        &self,
        window: Option<&WindowHandle>,
        effect: WindowEffect,
    ) -> bool {
        (self.is_effect_available_fn)(&self.context, window, effect)
    }

    /// Enables or disables blur-behind for `window` with an optional `region`.
    /// Defaults in upstream C++ are `enable = true`, `region = {}`.
    pub fn set_blur_behind(
        &mut self,
        window: Option<&mut WindowHandle>,
        enable: bool,
        region: &Region,
    ) {
        (self.set_blur_behind_fn)(&mut self.context, window, enable, region);
    }

    /// Convenience helper matching the C++ default parameters (`enable = true`, `region = {}`).
    pub fn enable_blur_behind_default(&mut self, window: Option<&mut WindowHandle>) {
        let empty = Region::empty();
        self.set_blur_behind(window, true, &empty);
    }

    /// Returns a read-only reference to the underlying `KWindowEffectsContext`.
    pub fn context(&self) -> &KWindowEffectsContext {
        &self.context
    }
}

/// Mirrors `static int Open(vlc_object_t* const p_this)`.
///
/// Fails with `VlcError::Generic` (upstream `VLC_EGENERIC`) when `BlurBehind` is
/// unavailable in `KWindowEffects`, allowing VLC to probe another `qtwindoweffects` module.
pub fn open(context: KWindowEffectsContext) -> VlcResult<WindowEffectsModule> {
    if !is_effect_available(&context, None, WindowEffect::BlurBehind) {
        return Err(VlcError::Generic(
            "KWindowEffects BlurBehind is unavailable in the current environment".to_string(),
        ));
    }

    Ok(WindowEffectsModule {
        context,
        is_effect_available_fn: is_effect_available,
        set_blur_behind_fn: set_blur_behind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_matches_upstream_vlc_module() {
        let desc = module_descriptor();
        assert_eq!(desc.shortcut, "QtKWindowSystem");
        assert_eq!(
            desc.description,
            "Provides window effects through KWindowSystem."
        );
        assert_eq!(desc.capability, "qtwindoweffects");
        assert_eq!(desc.score, 10);
    }

    #[test]
    fn open_fails_when_blur_behind_is_unavailable() {
        let ctx = KWindowEffectsContext::unavailable();
        let err = open(ctx).expect_err("open must fail with VLC_EGENERIC equivalent");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn open_succeeds_and_reports_effect_availability() {
        let ctx = KWindowEffectsContext::with_blur_behind();
        let module = open(ctx).expect("open must succeed when BlurBehind is available");
        assert!(module.is_effect_available(None, WindowEffect::BlurBehind));

        let win = WindowHandle::new(42);
        assert!(module.is_effect_available(Some(&win), WindowEffect::BlurBehind));
    }

    #[test]
    fn set_blur_behind_updates_window_and_clears_on_disable() {
        let ctx = KWindowEffectsContext::with_blur_behind();
        let mut module = open(ctx).expect("open should succeed");
        let mut win = WindowHandle::new(7);

        let region = Region::from_rects([
            WindowRect::new(0, 0, 1280, 720),
            WindowRect::new(10, 10, 0, 50), // empty rect filtered out
        ]);
        assert_eq!(region.rects().len(), 1);

        module.set_blur_behind(Some(&mut win), true, &region);
        assert!(win.blur_behind_enabled);
        assert_eq!(win.blur_region, region);

        module.set_blur_behind(Some(&mut win), false, &Region::empty());
        assert!(!win.blur_behind_enabled);
        assert!(win.blur_region.is_empty());
        assert_eq!(module.context().applied_calls().len(), 2);
    }
}
