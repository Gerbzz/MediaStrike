//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/maininterface/windoweffects_module.hpp`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! Upstream license provenance: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).
//!
//! Defines the Qt main-interface window effects plugin interface (`WindowEffectsModule`)
//! used to query availability of compositor effects (such as `BlurBehind`) and
//! apply or clear them on a `QWindow` with an optional `QRegion`.

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Window compositor effect types supported by `WindowEffectsModule`.
///
/// Mirrors `WindowEffectsModule::Effect` in
/// `modules/gui/qt/maininterface/windoweffects_module.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum Effect {
    /// Translucent blur behind the window surface (`Effect::BlurBehind`).
    #[default]
    BlurBehind = 0,
}

impl Effect {
    /// Returns the canonical name of the effect.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BlurBehind => "BlurBehind",
        }
    }

    /// Parses an effect name (case-insensitive).
    pub fn parse(name: &str) -> VlcResult<Self> {
        if name.eq_ignore_ascii_case("blurbehind") || name.eq_ignore_ascii_case("blur_behind") {
            Ok(Self::BlurBehind)
        } else {
            Err(VlcError::Unsupported(format!("unknown window effect: {name}")))
        }
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Axis-aligned integer rectangle used inside [`QRegion`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RegionRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RegionRect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if the rectangle has zero or negative area.
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if `(px, py)` lies inside `[x, x + width) x [y, y + height)`.
    pub const fn contains(self, px: i32, py: i32) -> bool {
        !self.is_empty()
            && px >= self.x
            && px < self.x.saturating_add(self.width)
            && py >= self.y
            && py < self.y.saturating_add(self.height)
    }
}

/// Pure-Rust representation of Qt's `QRegion` passed to `setBlurBehind`.
///
/// Note from upstream: region boundaries are advisory and are not guaranteed to
/// be respected by every platform compositor backend.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QRegion {
    rects: Vec<RegionRect>,
}

impl QRegion {
    /// Creates an empty region.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a region containing a single rectangle if non-empty.
    pub fn from_rect(rect: RegionRect) -> Self {
        let mut region = Self::new();
        region.add_rect(rect);
        region
    }

    /// Appends a non-empty rectangle to this region.
    pub fn add_rect(&mut self, rect: RegionRect) {
        if !rect.is_empty() {
            self.rects.push(rect);
        }
    }

    /// Returns the component rectangles of this region.
    pub fn rects(&self) -> &[RegionRect] {
        &self.rects
    }

    /// Returns `true` if the region contains no non-empty rectangles.
    pub fn is_empty(&self) -> bool {
        self.rects.iter().all(|r| r.is_empty())
    }

    /// Removes all rectangles from the region.
    pub fn clear(&mut self) {
        self.rects.clear();
    }

    /// Returns `true` if `(px, py)` falls within any rectangle in the region.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        self.rects.iter().any(|r| r.contains(px, py))
    }

    /// Computes the minimal axis-aligned bounding rectangle covering all rects.
    pub fn bounding_rect(&self) -> Option<RegionRect> {
        let mut iter = self.rects.iter().copied().filter(|r| !r.is_empty());
        let first = iter.next()?;
        let mut min_x = first.x;
        let mut min_y = first.y;
        let mut max_x = first.x.saturating_add(first.width);
        let mut max_y = first.y.saturating_add(first.height);

        for rect in iter {
            min_x = min_x.min(rect.x);
            min_y = min_y.min(rect.y);
            max_x = max_x.max(rect.x.saturating_add(rect.width));
            max_y = max_y.max(rect.y.saturating_add(rect.height));
        }

        Some(RegionRect::new(
            min_x,
            min_y,
            max_x.saturating_sub(min_x),
            max_y.saturating_sub(min_y),
        ))
    }
}

/// Pure-Rust representation of a Qt `QWindow` target for window effects.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QWindow {
    pub handle: u64,
    pub title: String,
    pub platform_name: Option<String>,
    pub blur_behind_enabled: bool,
    pub blur_region: QRegion,
}

impl QWindow {
    /// Creates a new window descriptor with the given native handle and title.
    pub fn new(handle: u64, title: impl Into<String>) -> Self {
        Self {
            handle,
            title: title.into(),
            platform_name: None,
            blur_behind_enabled: false,
            blur_region: QRegion::new(),
        }
    }
}

/// Pure-Rust metadata corresponding to `vlc_object_t obj`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcObjectMeta {
    pub object_type: String,
    pub object_name: Option<String>,
    pub parent_id: Option<u64>,
}

impl Default for VlcObjectMeta {
    fn default() -> Self {
        Self {
            object_type: "window effects".to_owned(),
            object_name: None,
            parent_id: None,
        }
    }
}

/// Pure-Rust descriptor corresponding to `module_t *p_module`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub name: String,
    pub capability: String,
    pub score: i32,
}

impl ModuleDescriptor {
    /// Creates a descriptor for a loaded `"qt window effects"` module.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            capability: "qt window effects".to_owned(),
            score: 100,
        }
    }
}

/// Backend operations implemented by a VLC Qt window-effects module.
///
/// Mirrors the two function pointers in C++ `WindowEffectsModule`:
/// - `isEffectAvailable(const QWindow* window, Effect effect)`
/// - `setBlurBehind(QWindow* window, bool enable, const QRegion& region)`
///
/// Upstream warning: care must be taken for Qt library ABI compatibility when
/// integrating external backends (e.g. KWindowSystem) with the application's Qt
/// runtime.
pub trait WindowEffectsBackend: Send + Sync {
    /// Queries whether `effect` is supported for `window`.
    fn is_effect_available(&self, window: &QWindow, effect: Effect) -> bool;

    /// Enables or disables blur-behind on `window` for the advisory `region`.
    fn set_blur_behind(&mut self, window: &mut QWindow, enable: bool, region: &QRegion);
}

/// Function-pointer adapter implementing [`WindowEffectsBackend`] directly from
/// stateless Rust callbacks matching the C++ struct signature.
#[derive(Copy, Clone)]
pub struct CallbackWindowEffectsBackend {
    pub is_effect_available_fn: fn(&QWindow, Effect) -> bool,
    pub set_blur_behind_fn: fn(&mut QWindow, bool, &QRegion),
}

impl WindowEffectsBackend for CallbackWindowEffectsBackend {
    fn is_effect_available(&self, window: &QWindow, effect: Effect) -> bool {
        (self.is_effect_available_fn)(window, effect)
    }

    fn set_blur_behind(&mut self, window: &mut QWindow, enable: bool, region: &QRegion) {
        (self.set_blur_behind_fn)(window, enable, region);
    }
}

/// VLC Qt window-effects module state and dispatch table.
///
/// Mirrors `struct WindowEffectsModule` from
/// `modules/gui/qt/maininterface/windoweffects_module.hpp`.
pub struct WindowEffectsModule {
    /// Embedded VLC object metadata (`vlc_object_t obj`).
    pub obj: VlcObjectMeta,
    /// Loaded module descriptor (`module_t *p_module`, `None` when unloaded).
    pub module: Option<ModuleDescriptor>,
    /// Opaque module private state (`void *p_sys`).
    pub sys: Option<Box<dyn Any + Send + Sync>>,
    backend: Option<Box<dyn WindowEffectsBackend>>,
}

impl Default for WindowEffectsModule {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for WindowEffectsModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowEffectsModule")
            .field("obj", &self.obj)
            .field("module", &self.module)
            .field("has_sys", &self.sys.is_some())
            .field("has_backend", &self.backend.is_some())
            .finish()
    }
}

impl WindowEffectsModule {
    /// Creates an unloaded `WindowEffectsModule` (`p_module = nullptr`, `p_sys = nullptr`).
    pub fn new() -> Self {
        Self {
            obj: VlcObjectMeta::default(),
            module: None,
            sys: None,
            backend: None,
        }
    }

    /// Creates a `WindowEffectsModule` bound to a [`WindowEffectsBackend`].
    pub fn with_backend(
        module_name: impl Into<String>,
        backend: Box<dyn WindowEffectsBackend>,
    ) -> Self {
        Self {
            obj: VlcObjectMeta::default(),
            module: Some(ModuleDescriptor::new(module_name)),
            sys: None,
            backend: Some(backend),
        }
    }

    /// Creates a `WindowEffectsModule` from direct function pointers matching
    /// `isEffectAvailable` and `setBlurBehind`.
    pub fn with_callbacks(
        module_name: impl Into<String>,
        is_effect_available_fn: fn(&QWindow, Effect) -> bool,
        set_blur_behind_fn: fn(&mut QWindow, bool, &QRegion),
    ) -> Self {
        Self::with_backend(
            module_name,
            Box::new(CallbackWindowEffectsBackend {
                is_effect_available_fn,
                set_blur_behind_fn,
            }),
        )
    }

    /// Returns `true` if a module and backend are currently attached.
    pub fn is_loaded(&self) -> bool {
        self.module.is_some() && self.backend.is_some()
    }

    /// Attaches a module descriptor and backend implementation.
    pub fn load(
        &mut self,
        module: ModuleDescriptor,
        backend: Box<dyn WindowEffectsBackend>,
    ) {
        self.module = Some(module);
        self.backend = Some(backend);
    }

    /// Detaches the module, backend, and private `sys` state.
    pub fn unload(&mut self) {
        self.module = None;
        self.backend = None;
        self.sys = None;
    }

    /// Stores typed private module state (`p_sys`).
    pub fn set_sys<T: Any + Send + Sync>(&mut self, sys: T) {
        self.sys = Some(Box::new(sys));
    }

    /// Returns an immutable reference to typed private state if present and matching `T`.
    pub fn sys_ref<T: Any>(&self) -> Option<&T> {
        self.sys.as_deref().and_then(|s| s.downcast_ref::<T>())
    }

    /// Returns a mutable reference to typed private state if present and matching `T`.
    pub fn sys_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.sys.as_deref_mut().and_then(|s| s.downcast_mut::<T>())
    }

    /// Invokes `isEffectAvailable(window, effect)` on the loaded backend.
    /// Returns `false` when no backend is loaded.
    pub fn is_effect_available(&self, window: &QWindow, effect: Effect) -> bool {
        match &self.backend {
            Some(backend) => backend.is_effect_available(window, effect),
            None => false,
        }
    }

    /// Invokes `setBlurBehind(window, enable, region)` on the loaded backend.
    ///
    /// Returns `Err(VlcError::NoObj)` if no backend module is currently loaded.
    pub fn set_blur_behind(
        &mut self,
        window: &mut QWindow,
        enable: bool,
        region: &QRegion,
    ) -> VlcResult<()> {
        match &mut self.backend {
            Some(backend) => {
                backend.set_blur_behind(window, enable, region);
                Ok(())
            }
            None => Err(VlcError::NoObj),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_is_effect_available(window: &QWindow, effect: Effect) -> bool {
        effect == Effect::BlurBehind && window.handle != 0
    }

    fn test_set_blur_behind(window: &mut QWindow, enable: bool, region: &QRegion) {
        window.blur_behind_enabled = enable;
        window.blur_region = if enable {
            region.clone()
        } else {
            QRegion::new()
        };
    }

    #[test]
    fn effect_enum_and_parsing() {
        assert_eq!(Effect::default(), Effect::BlurBehind);
        assert_eq!(Effect::BlurBehind.to_string(), "BlurBehind");
        assert_eq!(Effect::parse("blurbehind"), Ok(Effect::BlurBehind));
        assert_eq!(Effect::parse("blur_behind"), Ok(Effect::BlurBehind));
        assert!(matches!(
            Effect::parse("unknown"),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn qregion_ignores_empty_rects_and_computes_bounds() {
        let mut region = QRegion::new();
        assert!(region.is_empty());
        assert_eq!(region.bounding_rect(), None);

        region.add_rect(RegionRect::new(0, 0, 0, 10));
        assert!(region.is_empty());

        region.add_rect(RegionRect::new(10, 20, 30, 40));
        region.add_rect(RegionRect::new(25, 5, 50, 20));

        assert!(!region.is_empty());
        assert!(region.contains(15, 30));
        assert!(!region.contains(0, 0));
        assert_eq!(
            region.bounding_rect(),
            Some(RegionRect::new(10, 5, 65, 55))
        );
    }

    #[test]
    fn module_callbacks_and_sys_state() {
        let mut module = WindowEffectsModule::with_callbacks(
            "qt_windoweffects_test",
            test_is_effect_available,
            test_set_blur_behind,
        );
        module.set_sys(42_u32);

        assert!(module.is_loaded());
        assert_eq!(module.sys_ref::<u32>(), Some(&42));
        if let Some(val) = module.sys_mut::<u32>() {
            *val = 99;
        }
        assert_eq!(module.sys_ref::<u32>(), Some(&99));

        let mut win = QWindow::new(0x1234, "VLC media player");
        assert!(module.is_effect_available(&win, Effect::BlurBehind));

        let region = QRegion::from_rect(RegionRect::new(0, 0, 800, 600));
        module
            .set_blur_behind(&mut win, true, &region)
            .expect("loaded backend should succeed");
        assert!(win.blur_behind_enabled);
        assert_eq!(win.blur_region, region);

        module
            .set_blur_behind(&mut win, false, &QRegion::new())
            .expect("disabling blur should succeed");
        assert!(!win.blur_behind_enabled);
        assert!(win.blur_region.is_empty());
    }

    #[test]
    fn unloaded_module_returns_no_obj_and_false() {
        let mut module = WindowEffectsModule::new();
        let mut win = QWindow::new(1, "Test");
        assert!(!module.is_loaded());
        assert!(!module.is_effect_available(&win, Effect::BlurBehind));
        assert_eq!(
            module.set_blur_behind(&mut win, true, &QRegion::new()),
            Err(VlcError::NoObj)
        );
    }
}
