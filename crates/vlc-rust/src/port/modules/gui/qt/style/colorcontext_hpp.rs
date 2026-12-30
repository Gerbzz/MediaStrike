//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/colorcontext.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/style/colorcontext.hpp` (VLC Qt theme color context)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN upstream headers)
//!
//! Provides the `Theme` attached-property inheritance hierarchy, `ColorProperty`
//! section accessor (`bg` / `fg`), `ColorSet` / `ColorState` / `ColorSection` /
//! `ColorName` enumerations, and `SystemPalette` trait abstraction in safe Rust.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

// ============================================================================
// Upstream qtthemeprovider.hpp constants referenced by colorcontext.hpp
// ============================================================================

pub const VQTC_STATE_NORMAL: i32 = 0;
pub const VQTC_STATE_DISABLED: i32 = 1;
pub const VQTC_STATE_PRESSED: i32 = 2;
pub const VQTC_STATE_HOVERED: i32 = 3;
pub const VQTC_STATE_FOCUSED: i32 = 4;
pub const VQTC_STATE_COUNT: usize = 5;

pub const VQTC_SECTION_FG: i32 = 0;
pub const VQTC_SECTION_BG: i32 = 1;
pub const VQTC_SECTION_DECORATION: i32 = 2;
pub const VQTC_SECTION_COUNT: usize = 3;

pub const VQTC_SET_VIEW: i32 = 0;
pub const VQTC_SET_WINDOW: i32 = 1;
pub const VQTC_SET_ITEM: i32 = 2;
pub const VQTC_SET_BADGE: i32 = 3;
pub const VQTC_SET_BUTTON_STANDARD: i32 = 4;
pub const VQTC_SET_BUTTON_ACCENT: i32 = 5;
pub const VQTC_SET_TAB_BUTTON: i32 = 6;
pub const VQTC_SET_TOOL_BUTTON: i32 = 7;
pub const VQTC_SET_SWITCH: i32 = 8;
pub const VQTC_SET_MENUBAR: i32 = 9;
pub const VQTC_SET_TOOLTIP: i32 = 10;
pub const VQTC_SET_SLIDER: i32 = 11;
pub const VQTC_SET_COMBOBOX: i32 = 12;
pub const VQTC_SET_SPINBOX: i32 = 13;
pub const VQTC_SET_TEXTFIELD: i32 = 14;
pub const VQTC_SET_COUNT: usize = 15;

pub const VQTC_NAME_PRIMARY: i32 = 0;
pub const VQTC_NAME_SECONDARY: i32 = 1;
pub const VQTC_NAME_HIGHLIGHT: i32 = 2;
pub const VQTC_NAME_LINK: i32 = 3;
pub const VQTC_NAME_POSITIVE: i32 = 4;
pub const VQTC_NAME_NEUTRAL: i32 = 5;
pub const VQTC_NAME_NEGATIVE: i32 = 6;
pub const VQTC_NAME_VISUAL_FOCUS: i32 = 7;
pub const VQTC_NAME_BORDER: i32 = 8;
pub const VQTC_NAME_ACCENT: i32 = 9;
pub const VQTC_NAME_SHADOW: i32 = 10;
pub const VQTC_NAME_SEPARATOR: i32 = 11;
pub const VQTC_NAME_INDICATOR: i32 = 12;
pub const VQTC_NAME_COUNT: usize = 13;

// ============================================================================
// Core Color & Palette Abstractions (replacing QColor & SystemPalette*)
// ============================================================================

/// RGBA8 color value mirroring Qt's `QColor` used across `ColorProperty` and `Theme`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub type QColor = Color;

impl Color {
    /// Fallback color returned when a `Theme` has no palette (`Qt::magenta` in VLC).
    pub const MAGENTA: Self = Self::rgb(255, 0, 255);
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgba_f(r: f64, g: f64, b: f64, a: f64) -> Self {
        let to_u8 = |v: f64| -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 };
        Self {
            r: to_u8(r),
            g: to_u8(g),
            b: to_u8(b),
            a: to_u8(a),
        }
    }
}

/// Abstract palette provider interface mirroring `SystemPalette` in `style/systempalette.hpp`.
pub trait SystemPalette: fmt::Debug + Send + Sync {
    fn get_color(
        &self,
        color_set: ColorSet,
        section: ColorSection,
        color: ColorName,
        state: ColorState,
    ) -> Color;
}

/// Pointer-identity wrapper around `Arc<dyn SystemPalette>` so `Inheritable` can
/// compare palettes by identity just like `SystemPalette*` in C++.
#[derive(Clone, Debug)]
struct PaletteRef(Arc<dyn SystemPalette>);

impl PartialEq for PaletteRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for PaletteRef {}

// ============================================================================
// Theme Enumerations (Theme::ColorSet, ColorState, ColorSection, ColorName)
// ============================================================================

/// Control color-set category (`Theme::ColorSet`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSet {
    View = VQTC_SET_VIEW,
    Window = VQTC_SET_WINDOW,
    Item = VQTC_SET_ITEM,
    Badge = VQTC_SET_BADGE,
    ButtonStandard = VQTC_SET_BUTTON_STANDARD,
    ButtonAccent = VQTC_SET_BUTTON_ACCENT,
    TabButton = VQTC_SET_TAB_BUTTON,
    ToolButton = VQTC_SET_TOOL_BUTTON,
    Switch = VQTC_SET_SWITCH,
    MenuBar = VQTC_SET_MENUBAR,
    Tooltip = VQTC_SET_TOOLTIP,
    Slider = VQTC_SET_SLIDER,
    ComboBox = VQTC_SET_COMBOBOX,
    SpinBox = VQTC_SET_SPINBOX,
    TextField = VQTC_SET_TEXTFIELD,
    #[default]
    ColorSetUndefined = -1,
}

impl TryFrom<i32> for ColorSet {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VQTC_SET_VIEW => Ok(Self::View),
            VQTC_SET_WINDOW => Ok(Self::Window),
            VQTC_SET_ITEM => Ok(Self::Item),
            VQTC_SET_BADGE => Ok(Self::Badge),
            VQTC_SET_BUTTON_STANDARD => Ok(Self::ButtonStandard),
            VQTC_SET_BUTTON_ACCENT => Ok(Self::ButtonAccent),
            VQTC_SET_TAB_BUTTON => Ok(Self::TabButton),
            VQTC_SET_TOOL_BUTTON => Ok(Self::ToolButton),
            VQTC_SET_SWITCH => Ok(Self::Switch),
            VQTC_SET_MENUBAR => Ok(Self::MenuBar),
            VQTC_SET_TOOLTIP => Ok(Self::Tooltip),
            VQTC_SET_SLIDER => Ok(Self::Slider),
            VQTC_SET_COMBOBOX => Ok(Self::ComboBox),
            VQTC_SET_SPINBOX => Ok(Self::SpinBox),
            VQTC_SET_TEXTFIELD => Ok(Self::TextField),
            -1 => Ok(Self::ColorSetUndefined),
            _ => Err(VlcError::InvalidArg(format!("invalid ColorSet value: {value}"))),
        }
    }
}

/// Interactive state resolved by `Theme::get_color` (`Theme::ColorState`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorState {
    #[default]
    Normal = VQTC_STATE_NORMAL,
    Disabled = VQTC_STATE_DISABLED,
    Pressed = VQTC_STATE_PRESSED,
    Hovered = VQTC_STATE_HOVERED,
    Focused = VQTC_STATE_FOCUSED,
}

impl TryFrom<i32> for ColorState {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VQTC_STATE_NORMAL => Ok(Self::Normal),
            VQTC_STATE_DISABLED => Ok(Self::Disabled),
            VQTC_STATE_PRESSED => Ok(Self::Pressed),
            VQTC_STATE_HOVERED => Ok(Self::Hovered),
            VQTC_STATE_FOCUSED => Ok(Self::Focused),
            _ => Err(VlcError::InvalidArg(format!("invalid ColorState value: {value}"))),
        }
    }
}

/// Color section (`Theme::ColorSection`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSection {
    #[default]
    Fg = VQTC_SECTION_FG,
    Bg = VQTC_SECTION_BG,
    Decoration = VQTC_SECTION_DECORATION,
}

impl TryFrom<i32> for ColorSection {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VQTC_SECTION_FG => Ok(Self::Fg),
            VQTC_SECTION_BG => Ok(Self::Bg),
            VQTC_SECTION_DECORATION => Ok(Self::Decoration),
            _ => Err(VlcError::InvalidArg(format!("invalid ColorSection value: {value}"))),
        }
    }
}

/// Semantic color role (`Theme::ColorName`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorName {
    #[default]
    Primary = VQTC_NAME_PRIMARY,
    Secondary = VQTC_NAME_SECONDARY,
    Highlight = VQTC_NAME_HIGHLIGHT,
    Link = VQTC_NAME_LINK,
    Positive = VQTC_NAME_POSITIVE,
    Neutral = VQTC_NAME_NEUTRAL,
    Negative = VQTC_NAME_NEGATIVE,
    VisualFocus = VQTC_NAME_VISUAL_FOCUS,
    Border = VQTC_NAME_BORDER,
    Accent = VQTC_NAME_ACCENT,
    Shadow = VQTC_NAME_SHADOW,
    Separator = VQTC_NAME_SEPARATOR,
    Indicator = VQTC_NAME_INDICATOR,
}

impl TryFrom<i32> for ColorName {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VQTC_NAME_PRIMARY => Ok(Self::Primary),
            VQTC_NAME_SECONDARY => Ok(Self::Secondary),
            VQTC_NAME_HIGHLIGHT => Ok(Self::Highlight),
            VQTC_NAME_LINK => Ok(Self::Link),
            VQTC_NAME_POSITIVE => Ok(Self::Positive),
            VQTC_NAME_NEUTRAL => Ok(Self::Neutral),
            VQTC_NAME_NEGATIVE => Ok(Self::Negative),
            VQTC_NAME_VISUAL_FOCUS => Ok(Self::VisualFocus),
            VQTC_NAME_BORDER => Ok(Self::Border),
            VQTC_NAME_ACCENT => Ok(Self::Accent),
            VQTC_NAME_SHADOW => Ok(Self::Shadow),
            VQTC_NAME_SEPARATOR => Ok(Self::Separator),
            VQTC_NAME_INDICATOR => Ok(Self::Indicator),
            _ => Err(VlcError::InvalidArg(format!("invalid ColorName value: {value}"))),
        }
    }
}

// ============================================================================
// ColorProperty
// ============================================================================

/// Read-only color-section facade exposed as `Theme::bg` and `Theme::fg`.
///
/// Mirrors C++ `ColorProperty` (`Q_GADGET`, `QML_VALUE_TYPE(colorProperty)`).
#[derive(Debug, Copy, Clone, Default)]
pub struct ColorProperty<'a> {
    context: Option<&'a Theme>,
    section: ColorSection,
}

impl<'a> ColorProperty<'a> {
    /// Constructs a `ColorProperty` bound to `context` and `section`.
    pub fn new(context: &'a Theme, section: ColorSection) -> Self {
        Self {
            context: Some(context),
            section,
        }
    }

    /// Constructs a `ColorProperty` from a raw `VQTC_SECTION_*` integer.
    pub fn from_raw_section(context: &'a Theme, section: i32) -> VlcResult<Self> {
        Ok(Self::new(context, ColorSection::try_from(section)?))
    }

    pub fn section(&self) -> ColorSection {
        self.section
    }

    fn resolve(&self, name: ColorName) -> Color {
        match self.context {
            Some(ctx) => ctx.get_color(self.section, name),
            None => Color::MAGENTA,
        }
    }

    pub fn primary(&self) -> Color {
        self.resolve(ColorName::Primary)
    }

    pub fn secondary(&self) -> Color {
        self.resolve(ColorName::Secondary)
    }

    pub fn highlight(&self) -> Color {
        self.resolve(ColorName::Highlight)
    }

    pub fn link(&self) -> Color {
        self.resolve(ColorName::Link)
    }

    pub fn positive(&self) -> Color {
        self.resolve(ColorName::Positive)
    }

    pub fn neutral(&self) -> Color {
        self.resolve(ColorName::Neutral)
    }

    pub fn negative(&self) -> Color {
        self.resolve(ColorName::Negative)
    }
}

// ============================================================================
// Theme State, Inheritance Metadata & Signals
// ============================================================================

/// Interaction state inherited as a unit across `Theme` contexts (`Theme::State`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ThemeState {
    pub enabled: bool,
    pub hovered: bool,
    pub focused: bool,
    pub pressed: bool,
}

impl Default for ThemeState {
    fn default() -> Self {
        Self {
            enabled: true,
            hovered: false,
            focused: false,
            pressed: false,
        }
    }
}

/// Wrapper tracking whether a property was explicitly set on this `Theme` or
/// inherited from its parent (`Theme::Inheritable<T>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Inheritable<T> {
    pub value: T,
    pub is_explicit: bool,
}

impl<T> Inheritable<T> {
    pub const fn new(value: T) -> Self {
        Self {
            value,
            is_explicit: false,
        }
    }
}

/// Provenance of a property assignment (`Theme::Origin`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Origin {
    Explicit,
    Inherited,
}

/// Signals emitted by `Theme` upon property, state, or initialization changes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThemeSignal {
    ColorsChanged,
    PaletteChanged,
    ColorSetChanged,
    EnabledChanged,
    HoveredChanged,
    FocusedChanged,
    PressedChanged,
    InitializedChanged,
}

#[derive(Debug)]
struct ThemeInner {
    parent: Option<Weak<Mutex<ThemeInner>>>,
    children: Vec<Weak<Mutex<ThemeInner>>>,
    palette: Inheritable<Option<PaletteRef>>,
    color_set: Inheritable<ColorSet>,
    state: Inheritable<ThemeState>,
    /// Whether the parent context is enabled; inherited even when `state` is explicit.
    parent_enabled: bool,
    initialized: bool,
    signals: Vec<ThemeSignal>,
}

impl Default for ThemeInner {
    fn default() -> Self {
        Self {
            parent: None,
            children: Vec::new(),
            palette: Inheritable::new(None),
            color_set: Inheritable::new(ColorSet::ColorSetUndefined),
            state: Inheritable::new(ThemeState::default()),
            parent_enabled: true,
            initialized: false,
            signals: Vec::new(),
        }
    }
}

impl ThemeInner {
    fn enabled(&self) -> bool {
        self.parent_enabled && self.state.value.enabled
    }

    fn update_initialized(&mut self) {
        let initialized =
            self.palette.value.is_some() && self.color_set.value != ColorSet::ColorSetUndefined;
        if initialized != self.initialized {
            self.initialized = initialized;
            self.signals.push(ThemeSignal::InitializedChanged);
        }
    }

    fn live_children(&mut self) -> Vec<Theme> {
        let mut live = Vec::with_capacity(self.children.len());
        self.children.retain(|weak| {
            if let Some(arc) = weak.upgrade() {
                live.push(Theme { inner: arc });
                true
            } else {
                false
            }
        });
        live
    }
}

// ============================================================================
// Theme Attached Property Context
// ============================================================================

/// Hierarchical theme context propagating palette, color set, and interaction
/// state down an item/window tree, mirroring C++ `Theme`
/// (`QQuickAttachedPropertyPropagator`).
#[derive(Debug, Clone)]
pub struct Theme {
    inner: Arc<Mutex<ThemeInner>>,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Theme {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Theme {}

impl Theme {
    /// Creates a detached root `Theme` context.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(ThemeInner::default())),
        }
    }

    /// Creates a `Theme` attached to `parent` and immediately inherits from it.
    pub fn with_parent(parent: &Theme) -> Self {
        let child = Self::new();
        child.attached_parent_change(Some(parent));
        child
    }

    /// Equivalent to `Theme::qmlAttachedProperties`.
    pub fn qml_attached_properties(parent: Option<&Theme>) -> Self {
        match parent {
            Some(p) => Self::with_parent(p),
            None => Self::new(),
        }
    }

    /// Returns the current attached parent context, if still alive.
    pub fn parent_context(&self) -> Option<Theme> {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard
            .parent
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(|inner| Theme { inner })
    }

    /// Re-attaches this context to `new_parent` (or detaches if `None`),
    /// propagating inherited values to this context and its subtree.
    ///
    /// Ignores self-parenting or cyclic ancestor links.
    pub fn attached_parent_change(&self, new_parent: Option<&Theme>) {
        if let Some(np) = new_parent {
            if self.would_create_cycle(np) {
                return;
            }
        }

        let old_parent = {
            let mut guard = self.inner.lock().expect("Theme mutex poisoned");
            let prev = guard.parent.take();
            guard.parent = new_parent.map(|p| Arc::downgrade(&p.inner));
            prev
        };

        if let Some(old_arc) = old_parent.and_then(|w| w.upgrade()) {
            let mut old_guard = old_arc.lock().expect("Theme mutex poisoned");
            old_guard.children.retain(|w| {
                w.upgrade()
                    .map(|c| !Arc::ptr_eq(&c, &self.inner))
                    .unwrap_or(false)
            });
        }

        if let Some(np) = new_parent {
            let mut new_guard = np.inner.lock().expect("Theme mutex poisoned");
            let already_present = new_guard.children.iter().any(|w| {
                w.upgrade()
                    .map(|c| Arc::ptr_eq(&c, &self.inner))
                    .unwrap_or(false)
            });
            if !already_present {
                new_guard.children.push(Arc::downgrade(&self.inner));
            }
        }

        self.inherit_from(new_parent);
    }

    fn would_create_cycle(&self, candidate_parent: &Theme) -> bool {
        let mut cursor = Some(candidate_parent.clone());
        // Walk up the ancestor chain without holding more than one lock at a time.
        for _ in 0..4096 {
            let Some(node) = cursor else {
                return false;
            };
            if Arc::ptr_eq(&node.inner, &self.inner) {
                return true;
            }
            cursor = node.parent_context();
        }
        true
    }

    // ------------------------------------------------------------------------
    // Color Lookup
    // ------------------------------------------------------------------------

    /// Resolves a semantic color for `(section, color)` using the current
    /// palette, color set, and effective interactive state.
    pub fn get_color(&self, section: ColorSection, color: ColorName) -> Color {
        let (palette, color_set, state, is_enabled) = {
            let guard = self.inner.lock().expect("Theme mutex poisoned");
            (
                guard.palette.value.clone(),
                guard.color_set.value,
                guard.state.value,
                guard.enabled(),
            )
        };

        let Some(palette_ref) = palette else {
            return Color::MAGENTA;
        };

        let effective_state = if !is_enabled {
            ColorState::Disabled
        } else if state.pressed {
            ColorState::Pressed
        } else if state.focused {
            ColorState::Focused
        } else if state.hovered {
            ColorState::Hovered
        } else {
            ColorState::Normal
        };

        palette_ref
            .0
            .get_color(color_set, section, color, effective_state)
    }

    // ------------------------------------------------------------------------
    // Property Getters
    // ------------------------------------------------------------------------

    pub fn palette(&self) -> Option<Arc<dyn SystemPalette>> {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.palette.value.as_ref().map(|p| Arc::clone(&p.0))
    }

    pub fn color_set(&self) -> ColorSet {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.color_set.value
    }

    pub fn enabled(&self) -> bool {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.enabled()
    }

    pub fn hovered(&self) -> bool {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.state.value.hovered
    }

    pub fn focused(&self) -> bool {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.state.value.focused
    }

    pub fn pressed(&self) -> bool {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.state.value.pressed
    }

    pub fn bg(&self) -> ColorProperty<'_> {
        ColorProperty::new(self, ColorSection::Bg)
    }

    pub fn fg(&self) -> ColorProperty<'_> {
        ColorProperty::new(self, ColorSection::Fg)
    }

    pub fn visual_focus(&self) -> Color {
        self.get_color(ColorSection::Decoration, ColorName::VisualFocus)
    }

    pub fn border(&self) -> Color {
        self.get_color(ColorSection::Decoration, ColorName::Border)
    }

    pub fn separator(&self) -> Color {
        self.get_color(ColorSection::Decoration, ColorName::Separator)
    }

    pub fn indicator(&self) -> Color {
        self.get_color(ColorSection::Decoration, ColorName::Indicator)
    }

    pub fn shadow(&self) -> Color {
        self.get_color(ColorSection::Decoration, ColorName::Shadow)
    }

    pub fn accent(&self) -> Color {
        self.get_color(ColorSection::Decoration, ColorName::Accent)
    }

    pub fn initialized(&self) -> bool {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.initialized
    }

    // ------------------------------------------------------------------------
    // Property Setters & Resetters
    // ------------------------------------------------------------------------

    pub fn set_palette(&self, palette: Option<Arc<dyn SystemPalette>>) {
        self.assign_palette(palette.map(PaletteRef), Origin::Explicit);
    }

    pub fn reset_palette(&self) {
        let parent = {
            let mut guard = self.inner.lock().expect("Theme mutex poisoned");
            if !guard.palette.is_explicit {
                return;
            }
            guard.palette.is_explicit = false;
            guard.parent.as_ref().and_then(|w| w.upgrade())
        };
        let parent_val = parent.and_then(|arc| {
            let g = arc.lock().expect("Theme mutex poisoned");
            g.palette.value.clone()
        });
        self.assign_palette(parent_val, Origin::Inherited);
    }

    pub fn set_color_set(&self, color_set: ColorSet) {
        self.assign_color_set(color_set, Origin::Explicit);
    }

    pub fn reset_color_set(&self) {
        let parent = {
            let mut guard = self.inner.lock().expect("Theme mutex poisoned");
            if !guard.color_set.is_explicit {
                return;
            }
            guard.color_set.is_explicit = false;
            guard.parent.as_ref().and_then(|w| w.upgrade())
        };
        let parent_val = parent
            .map(|arc| {
                let g = arc.lock().expect("Theme mutex poisoned");
                g.color_set.value
            })
            .unwrap_or(ColorSet::ColorSetUndefined);
        self.assign_color_set(parent_val, Origin::Inherited);
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.set_state_flag(|s| s.enabled = enabled);
    }

    pub fn set_hovered(&self, hovered: bool) {
        self.set_state_flag(|s| s.hovered = hovered);
    }

    pub fn set_focused(&self, focused: bool) {
        self.set_state_flag(|s| s.focused = focused);
    }

    pub fn set_pressed(&self, pressed: bool) {
        self.set_state_flag(|s| s.pressed = pressed);
    }

    pub fn reset_state(&self) {
        let parent = {
            let mut guard = self.inner.lock().expect("Theme mutex poisoned");
            if !guard.state.is_explicit {
                return;
            }
            guard.state.is_explicit = false;
            guard.parent.as_ref().and_then(|w| w.upgrade())
        };
        let parent_val = parent
            .map(|arc| {
                let g = arc.lock().expect("Theme mutex poisoned");
                g.state.value
            })
            .unwrap_or_default();
        self.assign_state(parent_val, Origin::Inherited);
    }

    // ------------------------------------------------------------------------
    // Signal Inspection Helpers
    // ------------------------------------------------------------------------

    /// Drains and returns all signals emitted on this `Theme` since the last call.
    pub fn take_signals(&self) -> Vec<ThemeSignal> {
        let mut guard = self.inner.lock().expect("Theme mutex poisoned");
        std::mem::take(&mut guard.signals)
    }

    /// Returns a snapshot of queued signals without draining them.
    pub fn signals(&self) -> Vec<ThemeSignal> {
        let guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.signals.clone()
    }

    /// Clears all queued signals on this `Theme`.
    pub fn clear_signals(&self) {
        let mut guard = self.inner.lock().expect("Theme mutex poisoned");
        guard.signals.clear();
    }

    // ------------------------------------------------------------------------
    // Internal Propagation Helpers
    // ------------------------------------------------------------------------

    fn inherit_from(&self, parent: Option<&Theme>) {
        let (p_palette, p_color_set, p_state, p_enabled) = match parent {
            Some(p) => {
                let g = p.inner.lock().expect("Theme mutex poisoned");
                (
                    g.palette.value.clone(),
                    g.color_set.value,
                    g.state.value,
                    g.enabled(),
                )
            }
            None => (
                None,
                ColorSet::ColorSetUndefined,
                ThemeState::default(),
                true,
            ),
        };

        self.assign_palette(p_palette, Origin::Inherited);
        self.assign_color_set(p_color_set, Origin::Inherited);
        self.assign_state(p_state, Origin::Inherited);
        self.propagate_parent_enabled(p_enabled);
    }

    fn set_state_flag(&self, mutator: impl FnOnce(&mut ThemeState)) {
        // The first explicit assignment starts from a default state.
        let mut state = {
            let guard = self.inner.lock().expect("Theme mutex poisoned");
            if guard.state.is_explicit {
                guard.state.value
            } else {
                ThemeState::default()
            }
        };
        mutator(&mut state);
        self.assign_state(state, Origin::Explicit);
    }

    fn assign_palette(&self, value: Option<PaletteRef>, origin: Origin) {
        let mut queue = VecDeque::new();
        queue.push_back((self.clone(), value, origin));

        while let Some((node, val, orig)) = queue.pop_front() {
            let children = {
                let mut guard = node.inner.lock().expect("Theme mutex poisoned");
                if orig == Origin::Explicit {
                    guard.palette.is_explicit = true;
                } else if guard.palette.is_explicit {
                    continue;
                }

                if guard.palette.value == val {
                    continue;
                }

                guard.palette.value = val.clone();
                guard.update_initialized();
                guard.signals.push(ThemeSignal::PaletteChanged);
                guard.signals.push(ThemeSignal::ColorsChanged);
                guard.live_children()
            };

            for child in children {
                queue.push_back((child, val.clone(), Origin::Inherited));
            }
        }
    }

    fn assign_color_set(&self, value: ColorSet, origin: Origin) {
        let mut queue = VecDeque::new();
        queue.push_back((self.clone(), value, origin));

        while let Some((node, val, orig)) = queue.pop_front() {
            let children = {
                let mut guard = node.inner.lock().expect("Theme mutex poisoned");
                if orig == Origin::Explicit {
                    guard.color_set.is_explicit = true;
                } else if guard.color_set.is_explicit {
                    continue;
                }

                if guard.color_set.value == val {
                    continue;
                }

                guard.color_set.value = val;
                guard.update_initialized();
                guard.signals.push(ThemeSignal::ColorSetChanged);
                guard.signals.push(ThemeSignal::ColorsChanged);
                guard.live_children()
            };

            for child in children {
                queue.push_back((child, val, Origin::Inherited));
            }
        }
    }

    fn assign_state(&self, value: ThemeState, origin: Origin) {
        let mut state_queue = VecDeque::new();
        let mut parent_enabled_queue = VecDeque::new();
        state_queue.push_back((self.clone(), value, origin));

        while let Some((node, val, orig)) = state_queue.pop_front() {
            let (children, propagated_enabled) = {
                let mut guard = node.inner.lock().expect("Theme mutex poisoned");
                if orig == Origin::Explicit {
                    guard.state.is_explicit = true;
                } else if guard.state.is_explicit {
                    continue;
                }

                if guard.state.value == val {
                    continue;
                }

                let old_state = guard.state.value;
                guard.state.value = val;

                if old_state.hovered != val.hovered {
                    guard.signals.push(ThemeSignal::HoveredChanged);
                }
                if old_state.focused != val.focused {
                    guard.signals.push(ThemeSignal::FocusedChanged);
                }
                if old_state.pressed != val.pressed {
                    guard.signals.push(ThemeSignal::PressedChanged);
                }

                let was_enabled = guard.parent_enabled && old_state.enabled;
                let now_enabled = guard.enabled();
                let mut next_parent_enabled = None;
                if was_enabled != now_enabled {
                    guard.signals.push(ThemeSignal::EnabledChanged);
                    next_parent_enabled = Some(now_enabled);
                }

                guard.signals.push(ThemeSignal::ColorsChanged);
                (guard.live_children(), next_parent_enabled)
            };

            if let Some(en) = propagated_enabled {
                for child in &children {
                    parent_enabled_queue.push_back((child.clone(), en));
                }
            }
            for child in children {
                state_queue.push_back((child, val, Origin::Inherited));
            }
        }

        Self::drain_parent_enabled_queue(&mut parent_enabled_queue);
    }

    fn propagate_parent_enabled(&self, parent_enabled: bool) {
        let mut queue = VecDeque::new();
        queue.push_back((self.clone(), parent_enabled));
        Self::drain_parent_enabled_queue(&mut queue);
    }

    fn drain_parent_enabled_queue(queue: &mut VecDeque<(Theme, bool)>) {
        while let Some((node, parent_enabled)) = queue.pop_front() {
            let (children, now_enabled) = {
                let mut guard = node.inner.lock().expect("Theme mutex poisoned");
                if guard.parent_enabled == parent_enabled {
                    continue;
                }

                let was_enabled = guard.enabled();
                guard.parent_enabled = parent_enabled;
                let now_enabled = guard.enabled();
                if was_enabled == now_enabled {
                    continue;
                }

                guard.signals.push(ThemeSignal::EnabledChanged);
                guard.signals.push(ThemeSignal::ColorsChanged);
                (guard.live_children(), now_enabled)
            };

            for child in children {
                queue.push_back((child, now_enabled));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestPalette {
        tag: u8,
    }

    impl SystemPalette for TestPalette {
        fn get_color(
            &self,
            color_set: ColorSet,
            section: ColorSection,
            color: ColorName,
            state: ColorState,
        ) -> Color {
            Color::rgba(
                self.tag,
                (color_set as i32).max(0) as u8,
                ((section as i32) * 16 + (color as i32)) as u8,
                state as u8,
            )
        }
    }

    #[test]
    fn default_uninitialized_returns_magenta_and_enum_discriminants() {
        let theme = Theme::new();
        assert!(!theme.initialized());
        assert_eq!(theme.color_set(), ColorSet::ColorSetUndefined);
        assert!(theme.enabled());
        assert_eq!(theme.bg().primary(), Color::MAGENTA);
        assert_eq!(theme.fg().negative(), Color::MAGENTA);
        assert_eq!(theme.border(), Color::MAGENTA);

        assert_eq!(ColorSet::try_from(VQTC_SET_TOOL_BUTTON).unwrap(), ColorSet::ToolButton);
        assert_eq!(ColorSet::try_from(-1).unwrap(), ColorSet::ColorSetUndefined);
        assert!(ColorSet::try_from(999).is_err());
        assert_eq!(ColorSection::try_from(VQTC_SECTION_DECORATION).unwrap(), ColorSection::Decoration);
        assert_eq!(ColorName::try_from(VQTC_NAME_INDICATOR).unwrap(), ColorName::Indicator);
        assert_eq!(ColorState::try_from(VQTC_STATE_FOCUSED).unwrap(), ColorState::Focused);
    }

    #[test]
    fn palette_and_colorset_inheritance_and_reset() {
        let p1: Arc<dyn SystemPalette> = Arc::new(TestPalette { tag: 10 });
        let p2: Arc<dyn SystemPalette> = Arc::new(TestPalette { tag: 20 });

        let root = Theme::new();
        let child = Theme::with_parent(&root);
        let grandchild = Theme::with_parent(&child);

        root.set_palette(Some(Arc::clone(&p1)));
        assert!(!root.initialized());
        root.set_color_set(ColorSet::ToolButton);

        assert!(root.initialized());
        assert!(child.initialized());
        assert!(grandchild.initialized());
        assert_eq!(grandchild.color_set(), ColorSet::ToolButton);
        assert_eq!(
            grandchild.bg().primary(),
            Color::rgba(10, VQTC_SET_TOOL_BUTTON as u8, 16, VQTC_STATE_NORMAL as u8)
        );

        // Explicit override on child blocks parent updates, then reset restores inheritance.
        child.set_palette(Some(Arc::clone(&p2)));
        child.set_color_set(ColorSet::Badge);
        root.set_color_set(ColorSet::MenuBar);
        assert_eq!(child.color_set(), ColorSet::Badge);
        assert_eq!(grandchild.color_set(), ColorSet::Badge);
        assert_eq!(grandchild.fg().link().r, 20);

        child.reset_palette();
        child.reset_color_set();
        assert_eq!(child.color_set(), ColorSet::MenuBar);
        assert_eq!(grandchild.color_set(), ColorSet::MenuBar);
        assert_eq!(grandchild.fg().link().r, 10);
    }

    #[test]
    fn state_inheritance_explicit_override_and_parent_enabled_propagation() {
        let pal: Arc<dyn SystemPalette> = Arc::new(TestPalette { tag: 42 });
        let root = Theme::new();
        root.set_palette(Some(pal));
        root.set_color_set(ColorSet::ButtonStandard);

        let child = Theme::with_parent(&root);
        root.set_hovered(true);
        assert!(child.hovered());
        assert_eq!(child.bg().highlight().a, VQTC_STATE_HOVERED as u8);

        // Setting any state flag on child makes the whole state explicit starting from default.
        child.set_pressed(true);
        assert!(child.pressed());
        assert!(!child.hovered());
        assert_eq!(child.accent().a, VQTC_STATE_PRESSED as u8);

        // Disabling parent still disables child even with explicit state.
        root.set_enabled(false);
        assert!(!root.enabled());
        assert!(!child.enabled());
        assert_eq!(child.fg().primary().a, VQTC_STATE_DISABLED as u8);

        // Resetting child state restores parent's hovered + enabled state once re-enabled.
        root.set_enabled(true);
        root.set_hovered(true);
        child.reset_state();
        assert!(child.enabled());
        assert!(!child.pressed());
        assert!(child.hovered());
    }

    #[test]
    fn reparenting_and_signal_emission() {
        let p1: Arc<dyn SystemPalette> = Arc::new(TestPalette { tag: 1 });
        let p2: Arc<dyn SystemPalette> = Arc::new(TestPalette { tag: 2 });

        let parent_a = Theme::new();
        parent_a.set_palette(Some(p1));
        parent_a.set_color_set(ColorSet::Window);

        let parent_b = Theme::new();
        parent_b.set_palette(Some(p2));
        parent_b.set_color_set(ColorSet::Tooltip);

        let node = Theme::with_parent(&parent_a);
        assert_eq!(node.color_set(), ColorSet::Window);
        let sigs = node.take_signals();
        assert!(sigs.contains(&ThemeSignal::PaletteChanged));
        assert!(sigs.contains(&ThemeSignal::ColorSetChanged));
        assert!(sigs.contains(&ThemeSignal::InitializedChanged));
        assert!(sigs.contains(&ThemeSignal::ColorsChanged));

        // Reparent to parent_b.
        node.attached_parent_change(Some(&parent_b));
        assert_eq!(node.color_set(), ColorSet::Tooltip);
        assert_eq!(node.shadow().r, 2);

        // Cycle attempt is safely ignored.
        parent_b.attached_parent_change(Some(&node));
        assert!(parent_b.parent_context().is_none());

        // Detach resets inherited properties to defaults.
        node.attached_parent_change(None);
        assert!(!node.initialized());
        assert_eq!(node.color_set(), ColorSet::ColorSetUndefined);
    }
}
