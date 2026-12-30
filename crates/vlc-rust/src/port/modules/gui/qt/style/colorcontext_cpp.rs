//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/colorcontext.cpp`
//! (with companion declarations from `colorcontext.hpp` and `qtthemeprovider.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2020-2023 VLC authors and VideoLAN
//! - Licensed under GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!   / GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Provides QML-style hierarchical attached theme propagation (`Theme`),
//! section-scoped color accessors (`ColorProperty`), and palette lookup/change
//! propagation (`SystemPalette`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

#[allow(unused_imports)]
use crate::prelude::*;

static NEXT_NODE_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_LISTENER_ID: AtomicU64 = AtomicU64::new(1);

/// RGBA color value mirroring Qt's `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl QColor {
    /// Fully opaque magenta (`Qt::magenta`), returned when no palette or role is defined.
    pub const MAGENTA: Self = Self::rgb(255, 0, 255);
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// Constructs an opaque RGB color (`a = 255`).
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Constructs an RGBA color.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Color set identifiers (`Theme::ColorSet` / `vlc_qt_theme_color_set`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ColorSet {
    #[default]
    ColorSetUndefined = -1,
    View = 0,
    Window = 1,
    Item = 2,
    Badge = 3,
    ButtonStandard = 4,
    ButtonAccent = 5,
    TabButton = 6,
    ToolButton = 7,
    Switch = 8,
    MenuBar = 9,
    Tooltip = 10,
    Slider = 11,
    ComboBox = 12,
    SpinBox = 13,
    TextField = 14,
}

/// Interactive state of a themed UI element (`Theme::ColorState` / `vlc_qt_theme_color_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ColorState {
    #[default]
    Normal = 0,
    Disabled = 1,
    Pressed = 2,
    Hovered = 3,
    Focused = 4,
}

/// Color section (`Theme::ColorSection` / `vlc_qt_theme_color_section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ColorSection {
    Fg = 0,
    Bg = 1,
    Decoration = 2,
}

/// Semantic color role (`Theme::ColorName` / `vlc_qt_theme_color_name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ColorName {
    Primary = 0,
    Secondary = 1,
    Highlight = 2,
    Link = 3,
    Positive = 4,
    Neutral = 5,
    Negative = 6,
    VisualFocus = 7,
    Border = 8,
    Accent = 9,
    Shadow = 10,
    Separator = 11,
    Indicator = 12,
}

/// Palette color scheme source (`ColorSchemeModel::ColorScheme`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorScheme {
    System,
    #[default]
    Day,
    Night,
}

/// Signals emitted by [`Theme`] upon property, state, or palette changes.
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

/// Cumulative count of signals emitted by a [`Theme`] instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ThemeSignalCounts {
    pub colors_changed: usize,
    pub palette_changed: usize,
    pub color_set_changed: usize,
    pub enabled_changed: usize,
    pub hovered_changed: usize,
    pub focused_changed: usize,
    pub pressed_changed: usize,
    pub initialized_changed: usize,
}

impl ThemeSignalCounts {
    fn record(&mut self, signal: ThemeSignal) {
        match signal {
            ThemeSignal::ColorsChanged => self.colors_changed += 1,
            ThemeSignal::PaletteChanged => self.palette_changed += 1,
            ThemeSignal::ColorSetChanged => self.color_set_changed += 1,
            ThemeSignal::EnabledChanged => self.enabled_changed += 1,
            ThemeSignal::HoveredChanged => self.hovered_changed += 1,
            ThemeSignal::FocusedChanged => self.focused_changed += 1,
            ThemeSignal::PressedChanged => self.pressed_changed += 1,
            ThemeSignal::InitializedChanged => self.initialized_changed += 1,
        }
    }
}

/// Identifier returned when registering a signal listener on a [`Theme`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SignalListenerId(u64);

type PaletteKey = (ColorSet, ColorSection, ColorName, ColorState);

struct SystemPaletteInner {
    source: ColorScheme,
    destroyed: bool,
    color_map: HashMap<PaletteKey, QColor>,
    observers: HashMap<u64, Weak<Mutex<ThemeInner>>>,
}

/// Thread-safe handle to a theme color palette (`SystemPalette`).
///
/// Equality compares underlying palette identity (matching C++ `SystemPalette*`
/// pointer comparison in `Theme::assign`).
#[derive(Clone)]
pub struct SystemPalette {
    inner: Arc<Mutex<SystemPaletteInner>>,
}

impl std::fmt::Debug for SystemPalette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("SystemPalette")
            .field("source", &guard.source)
            .field("destroyed", &guard.destroyed)
            .field("entries", &guard.color_map.len())
            .finish()
    }
}

impl PartialEq for SystemPalette {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for SystemPalette {}

impl Default for SystemPalette {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemPalette {
    /// Creates an empty palette defaulting to [`ColorScheme::Day`].
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(SystemPaletteInner {
                source: ColorScheme::Day,
                destroyed: false,
                color_map: HashMap::new(),
                observers: HashMap::new(),
            })),
        }
    }

    /// Returns the active [`ColorScheme`] source.
    pub fn source(&self) -> ColorScheme {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).source
    }

    /// Updates the color scheme source and notifies attached [`Theme`] contexts.
    pub fn set_source(&self, source: ColorScheme) {
        let observers = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.destroyed || guard.source == source {
                return;
            }
            guard.source = source;
            Self::snapshot_observers(&mut guard)
        };
        for theme in observers {
            theme.emit(ThemeSignal::ColorsChanged);
        }
    }

    /// Registers or overwrites a color entry in the palette.
    pub fn set_color(
        &self,
        color_set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
        color: QColor,
    ) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.color_map.insert((color_set, section, name, state), color);
    }

    /// Resolves a color with fallback to `ColorState::Normal` and `ColorSet::View`,
    /// returning [`QColor::MAGENTA`] if no entry is present.
    pub fn get_color(
        &self,
        color_set: ColorSet,
        section: ColorSection,
        name: ColorName,
        state: ColorState,
    ) -> QColor {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&c) = guard.color_map.get(&(color_set, section, name, state)) {
            return c;
        }
        if state != ColorState::Normal {
            if let Some(&c) = guard.color_map.get(&(color_set, section, name, ColorState::Normal)) {
                return c;
            }
        }
        if color_set != ColorSet::View && color_set != ColorSet::ColorSetUndefined {
            if let Some(&c) = guard.color_map.get(&(ColorSet::View, section, name, state)) {
                return c;
            }
            if state != ColorState::Normal {
                if let Some(&c) = guard.color_map.get(&(ColorSet::View, section, name, ColorState::Normal)) {
                    return c;
                }
            }
        }
        QColor::MAGENTA
    }

    /// Returns whether [`SystemPalette::destroy`] has been called.
    pub fn is_destroyed(&self) -> bool {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).destroyed
    }

    /// Emits `paletteChanged` to all subscribed [`Theme`] contexts, triggering `colorsChanged`.
    pub fn emit_palette_changed(&self) {
        let observers = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.destroyed {
                return;
            }
            Self::snapshot_observers(&mut guard)
        };
        for theme in observers {
            theme.emit(ThemeSignal::ColorsChanged);
        }
    }

    /// Simulates QObject destruction: resets any [`Theme`] that explicitly set this palette.
    pub fn destroy(&self) {
        let observers = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.destroyed {
                return;
            }
            guard.destroyed = true;
            let list = Self::snapshot_observers(&mut guard);
            guard.observers.clear();
            list
        };
        for theme in observers {
            theme.on_palette_destroyed();
        }
    }

    fn connect_theme(&self, theme: &Theme) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.destroyed {
            guard.observers.insert(theme.id(), Arc::downgrade(&theme.inner));
        }
    }

    fn disconnect_theme(&self, theme_id: u64) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.observers.remove(&theme_id);
    }

    fn snapshot_observers(guard: &mut SystemPaletteInner) -> Vec<Theme> {
        let mut alive = Vec::with_capacity(guard.observers.len());
        guard.observers.retain(|_, weak| {
            if let Some(arc) = weak.upgrade() {
                alive.push(Theme { inner: arc });
                true
            } else {
                false
            }
        });
        alive
    }
}

/// Interactive boolean state flags (`Theme::State`), inherited as a single unit.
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

#[derive(Debug, Clone, Eq, PartialEq)]
struct Inheritable<T> {
    value: T,
    is_explicit: bool,
}

impl<T> Inheritable<T> {
    fn new(value: T) -> Self {
        Self {
            value,
            is_explicit: false,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum Origin {
    Explicit,
    Inherited,
}

type SignalCallback = Box<dyn FnMut(ThemeSignal) + Send>;

struct ThemeInner {
    id: u64,
    parent: Option<Weak<Mutex<ThemeInner>>>,
    children: Vec<(u64, Weak<Mutex<ThemeInner>>)>,
    palette: Inheritable<Option<SystemPalette>>,
    color_set: Inheritable<ColorSet>,
    state: Inheritable<ThemeState>,
    parent_enabled: bool,
    initialized: bool,
    signal_counts: ThemeSignalCounts,
    listeners: Vec<(u64, SignalCallback)>,
}

/// Section-scoped color accessor (`ColorProperty`), exposing `primary`,
/// `secondary`, `highlight`, `link`, `positive`, `neutral`, and `negative`.
#[derive(Debug, Clone, Default)]
pub struct ColorProperty {
    context: Option<Theme>,
    section: Option<ColorSection>,
}

impl ColorProperty {
    /// Creates a `ColorProperty` bound to `context` and `section`.
    pub fn new(context: &Theme, section: ColorSection) -> Self {
        Self {
            context: Some(context.clone()),
            section: Some(section),
        }
    }

    fn resolve(&self, name: ColorName) -> QColor {
        match (&self.context, self.section) {
            (Some(ctx), Some(sec)) => ctx.get_color(sec, name),
            _ => QColor::MAGENTA,
        }
    }

    pub fn primary(&self) -> QColor {
        self.resolve(ColorName::Primary)
    }

    pub fn secondary(&self) -> QColor {
        self.resolve(ColorName::Secondary)
    }

    pub fn highlight(&self) -> QColor {
        self.resolve(ColorName::Highlight)
    }

    pub fn link(&self) -> QColor {
        self.resolve(ColorName::Link)
    }

    pub fn positive(&self) -> QColor {
        self.resolve(ColorName::Positive)
    }

    pub fn neutral(&self) -> QColor {
        self.resolve(ColorName::Neutral)
    }

    pub fn negative(&self) -> QColor {
        self.resolve(ColorName::Negative)
    }
}

/// Hierarchical attached theme context (`Theme` / `QQuickAttachedPropertyPropagator`).
///
/// Palette, color set, and state propagate down to child contexts unless
/// overridden explicitly. Resetting an explicit property restores inheritance
/// from the parent context.
#[derive(Clone)]
pub struct Theme {
    inner: Arc<Mutex<ThemeInner>>,
}

impl std::fmt::Debug for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("Theme")
            .field("id", &guard.id)
            .field("color_set", &guard.color_set)
            .field("state", &guard.state)
            .field("parent_enabled", &guard.parent_enabled)
            .field("initialized", &guard.initialized)
            .finish()
    }
}

impl PartialEq for Theme {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Theme {}

impl Default for Theme {
    fn default() -> Self {
        Self::new()
    }
}

impl Theme {
    /// Creates a detached root [`Theme`] context (`Theme::Theme(nullptr)`).
    pub fn new() -> Self {
        Self::qml_attached_properties(None)
    }

    /// Creates a [`Theme`] attached to an optional parent context (`Theme::qmlAttachedProperties`).
    pub fn qml_attached_properties(parent: Option<&Theme>) -> Self {
        let id = NEXT_NODE_ID.fetch_add(1, Ordering::Relaxed);
        let theme = Self {
            inner: Arc::new(Mutex::new(ThemeInner {
                id,
                parent: None,
                children: Vec::new(),
                palette: Inheritable::new(None),
                color_set: Inheritable::new(ColorSet::ColorSetUndefined),
                state: Inheritable::new(ThemeState::default()),
                parent_enabled: true,
                initialized: false,
                signal_counts: ThemeSignalCounts::default(),
                listeners: Vec::new(),
            })),
        };
        if let Some(p) = parent {
            theme.set_parent(Some(p));
        }
        theme
    }

    fn id(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).id
    }

    /// Returns the attached parent [`Theme`], if one is still alive.
    pub fn parent_context(&self) -> Option<Theme> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .parent
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(|arc| Theme { inner: arc })
    }

    /// Returns live attached child [`Theme`] contexts.
    pub fn attached_children(&self) -> Vec<Theme> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::with_capacity(guard.children.len());
        guard.children.retain(|(_, weak)| {
            if let Some(arc) = weak.upgrade() {
                out.push(Theme { inner: arc });
                true
            } else {
                false
            }
        });
        out
    }

    /// Reparents this [`Theme`] context and triggers `attachedParentChange` / `inheritFrom`.
    pub fn set_parent(&self, new_parent: Option<&Theme>) {
        let self_id = self.id();
        let old_parent = self.parent_context();

        if old_parent.as_ref() == new_parent {
            return;
        }

        if let Some(old_p) = old_parent {
            let mut old_guard = old_p.inner.lock().unwrap_or_else(|e| e.into_inner());
            old_guard.children.retain(|(cid, _)| *cid != self_id);
        }

        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.parent = new_parent.map(|p| Arc::downgrade(&p.inner));
        }

        if let Some(new_p) = new_parent {
            let mut new_guard = new_p.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !new_guard.children.iter().any(|(cid, _)| *cid == self_id) {
                new_guard
                    .children
                    .push((self_id, Arc::downgrade(&self.inner)));
            }
        }

        self.attached_parent_change();
    }

    fn attached_parent_change(&self) {
        let parent = self.parent_context();
        self.inherit_from(parent.as_ref());
    }

    fn inherit_from(&self, parent: Option<&Theme>) {
        let palette = parent.and_then(|p| p.palette());
        let color_set = parent.map_or(ColorSet::ColorSetUndefined, |p| p.color_set());
        let state = parent.map_or_else(ThemeState::default, |p| p.raw_state());
        let parent_enabled = parent.map_or(true, |p| p.enabled());

        self.assign_palette(palette, Origin::Inherited);
        self.assign_color_set(color_set, Origin::Inherited);
        self.assign_state(state, Origin::Inherited);
        self.set_parent_enabled(parent_enabled);
    }

    fn assign_field<T, FGet, FChanged>(
        &self,
        value: T,
        origin: Origin,
        mut access: FGet,
        on_changed: FChanged,
    ) where
        T: PartialEq + Clone,
        FGet: FnMut(&mut ThemeInner) -> &mut Inheritable<T> + Copy,
        FChanged: Fn(&Theme, &T) + Copy,
    {
        let old_value = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let prop = access(&mut guard);
            if origin == Origin::Explicit {
                prop.is_explicit = true;
            } else if prop.is_explicit {
                return;
            }

            if prop.value == value {
                return;
            }

            std::mem::replace(&mut prop.value, value.clone())
        };

        on_changed(self, &old_value);

        for child in self.attached_children() {
            child.assign_field(value.clone(), Origin::Inherited, access, on_changed);
        }
    }

    fn reset_field<T, FGet, FReadParent, FChanged>(
        &self,
        default_value: T,
        mut access: FGet,
        read_parent: FReadParent,
        on_changed: FChanged,
    ) where
        T: PartialEq + Clone,
        FGet: FnMut(&mut ThemeInner) -> &mut Inheritable<T> + Copy,
        FReadParent: Fn(&Theme) -> T,
        FChanged: Fn(&Theme, &T) + Copy,
    {
        let parent = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let prop = access(&mut guard);
            if !prop.is_explicit {
                return;
            }
            prop.is_explicit = false;
            guard
                .parent
                .as_ref()
                .and_then(|w| w.upgrade())
                .map(|arc| Theme { inner: arc })
        };

        let inherited = match parent {
            Some(p) => read_parent(&p),
            None => default_value,
        };
        self.assign_field(inherited, Origin::Inherited, access, on_changed);
    }

    // --- Signals ---

    /// Subscribes a callback to signals emitted by this [`Theme`].
    pub fn connect_signal<F>(&self, cb: F) -> SignalListenerId
    where
        F: FnMut(ThemeSignal) + Send + 'static,
    {
        let id = NEXT_LISTENER_ID.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.listeners.push((id, Box::new(cb)));
        SignalListenerId(id)
    }

    /// Removes a previously registered signal listener.
    pub fn disconnect_signal(&self, listener_id: SignalListenerId) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.listeners.retain(|(id, _)| *id != listener_id.0);
    }

    /// Returns a snapshot of signal emission counts on this [`Theme`].
    pub fn signal_counts(&self) -> ThemeSignalCounts {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .signal_counts
    }

    fn emit(&self, signal: ThemeSignal) {
        // Move listeners out briefly so callbacks can safely inspect `Theme` without deadlocking.
        let mut listeners = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.signal_counts.record(signal);
            std::mem::take(&mut guard.listeners)
        };

        for (_, cb) in &mut listeners {
            cb(signal);
        }

        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        // Preserve any listeners added during callback dispatch.
        listeners.append(&mut guard.listeners);
        guard.listeners = listeners;
    }

    // --- Palette ---

    pub fn palette(&self) -> Option<SystemPalette> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .palette
            .value
            .clone()
    }

    pub fn set_palette(&self, palette: Option<SystemPalette>) {
        self.assign_palette(palette, Origin::Explicit);
    }

    pub fn reset_palette(&self) {
        self.reset_field(
            None,
            |inner| &mut inner.palette,
            |p| p.palette(),
            Self::on_palette_changed,
        );
    }

    fn assign_palette(&self, palette: Option<SystemPalette>, origin: Origin) {
        self.assign_field(
            palette,
            origin,
            |inner| &mut inner.palette,
            Self::on_palette_changed,
        );
    }

    fn on_palette_changed(&self, old_palette: &Option<SystemPalette>) {
        if let Some(old) = old_palette {
            old.disconnect_theme(self.id());
        }
        if let Some(current) = self.palette() {
            current.connect_theme(self);
        }
        self.update_initialized();
        self.emit(ThemeSignal::PaletteChanged);
        self.emit(ThemeSignal::ColorsChanged);
    }

    fn on_palette_destroyed(&self) {
        let is_explicit = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .palette
            .is_explicit;
        if is_explicit {
            self.reset_palette();
        }
    }

    // --- Color set ---

    pub fn color_set(&self) -> ColorSet {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .color_set
            .value
    }

    pub fn set_color_set(&self, color_set: ColorSet) {
        self.assign_color_set(color_set, Origin::Explicit);
    }

    pub fn reset_color_set(&self) {
        self.reset_field(
            ColorSet::ColorSetUndefined,
            |inner| &mut inner.color_set,
            |p| p.color_set(),
            Self::on_color_set_changed,
        );
    }

    fn assign_color_set(&self, color_set: ColorSet, origin: Origin) {
        self.assign_field(
            color_set,
            origin,
            |inner| &mut inner.color_set,
            Self::on_color_set_changed,
        );
    }

    fn on_color_set_changed(&self, _old_color_set: &ColorSet) {
        self.update_initialized();
        self.emit(ThemeSignal::ColorSetChanged);
        self.emit(ThemeSignal::ColorsChanged);
    }

    pub fn initialized(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .initialized
    }

    fn update_initialized(&self) {
        let changed = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let initialized =
                guard.palette.value.is_some() && guard.color_set.value != ColorSet::ColorSetUndefined;
            if initialized == guard.initialized {
                false
            } else {
                guard.initialized = initialized;
                true
            }
        };
        if changed {
            self.emit(ThemeSignal::InitializedChanged);
        }
    }

    // --- State ---

    fn raw_state(&self) -> ThemeState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .value
    }

    pub fn enabled(&self) -> bool {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.parent_enabled && guard.state.value.enabled
    }

    pub fn hovered(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .value
            .hovered
    }

    pub fn focused(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .value
            .focused
    }

    pub fn pressed(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .state
            .value
            .pressed
    }

    fn set_state_flag<F>(&self, update: F)
    where
        F: FnOnce(&mut ThemeState),
    {
        // The first explicit assignment starts from a default state.
        let mut state = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.state.is_explicit {
                guard.state.value
            } else {
                ThemeState::default()
            }
        };
        update(&mut state);
        self.assign_state(state, Origin::Explicit);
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
        self.reset_field(
            ThemeState::default(),
            |inner| &mut inner.state,
            |p| p.raw_state(),
            Self::on_state_changed,
        );
    }

    fn assign_state(&self, state: ThemeState, origin: Origin) {
        self.assign_field(
            state,
            origin,
            |inner| &mut inner.state,
            Self::on_state_changed,
        );
    }

    fn on_state_changed(&self, old_state: &ThemeState) {
        let (state, parent_enabled) = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (guard.state.value, guard.parent_enabled)
        };

        if old_state.hovered != state.hovered {
            self.emit(ThemeSignal::HoveredChanged);
        }
        if old_state.focused != state.focused {
            self.emit(ThemeSignal::FocusedChanged);
        }
        if old_state.pressed != state.pressed {
            self.emit(ThemeSignal::PressedChanged);
        }

        let was_enabled = parent_enabled && old_state.enabled;
        let now_enabled = parent_enabled && state.enabled;
        if was_enabled != now_enabled {
            self.emit(ThemeSignal::EnabledChanged);
            // The enabled state is propagated to every child, even ones with an explicit state.
            for child in self.attached_children() {
                child.set_parent_enabled(now_enabled);
            }
        }

        self.emit(ThemeSignal::ColorsChanged);
    }

    fn set_parent_enabled(&self, parent_enabled: bool) {
        let now_enabled = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if guard.parent_enabled == parent_enabled {
                return;
            }
            let was_enabled = guard.parent_enabled && guard.state.value.enabled;
            guard.parent_enabled = parent_enabled;
            let now_enabled = guard.parent_enabled && guard.state.value.enabled;
            if was_enabled == now_enabled {
                return;
            }
            now_enabled
        };

        self.emit(ThemeSignal::EnabledChanged);
        self.emit(ThemeSignal::ColorsChanged);
        for child in self.attached_children() {
            child.set_parent_enabled(now_enabled);
        }
    }

    // --- Colors ---

    /// Resolves a semantic color for the active palette, color set, and state.
    pub fn get_color(&self, section: ColorSection, color: ColorName) -> QColor {
        let (palette, color_set, enabled, state) = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (
                guard.palette.value.clone(),
                guard.color_set.value,
                guard.parent_enabled && guard.state.value.enabled,
                guard.state.value,
            )
        };

        let Some(palette) = palette else {
            return QColor::MAGENTA;
        };

        let color_state = if !enabled {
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

        palette.get_color(color_set, section, color, color_state)
    }

    pub fn bg(&self) -> ColorProperty {
        ColorProperty::new(self, ColorSection::Bg)
    }

    pub fn fg(&self) -> ColorProperty {
        ColorProperty::new(self, ColorSection::Fg)
    }

    pub fn visual_focus(&self) -> QColor {
        self.get_color(ColorSection::Decoration, ColorName::VisualFocus)
    }

    pub fn border(&self) -> QColor {
        self.get_color(ColorSection::Decoration, ColorName::Border)
    }

    pub fn separator(&self) -> QColor {
        self.get_color(ColorSection::Decoration, ColorName::Separator)
    }

    pub fn indicator(&self) -> QColor {
        self.get_color(ColorSection::Decoration, ColorName::Indicator)
    }

    pub fn shadow(&self) -> QColor {
        self.get_color(ColorSection::Decoration, ColorName::Shadow)
    }

    pub fn accent(&self) -> QColor {
        self.get_color(ColorSection::Decoration, ColorName::Accent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_and_initialization_gate() {
        let theme = Theme::new();
        assert!(theme.enabled());
        assert!(!theme.hovered());
        assert!(!theme.focused());
        assert!(!theme.pressed());
        assert_eq!(theme.color_set(), ColorSet::ColorSetUndefined);
        assert!(!theme.initialized());
        assert_eq!(theme.bg().primary(), QColor::MAGENTA);
        assert_eq!(theme.accent(), QColor::MAGENTA);

        let palette = SystemPalette::new();
        theme.set_palette(Some(palette));
        assert!(!theme.initialized());
        assert_eq!(theme.signal_counts().initialized_changed, 0);

        theme.set_color_set(ColorSet::ToolButton);
        assert!(theme.initialized());
        assert_eq!(theme.signal_counts().initialized_changed, 1);

        theme.reset_color_set();
        assert!(!theme.initialized());
        assert_eq!(theme.signal_counts().initialized_changed, 2);
    }

    #[test]
    fn test_inheritance_override_and_reset() {
        let root = Theme::new();
        let child = Theme::qml_attached_properties(Some(&root));
        let grandchild = Theme::qml_attached_properties(Some(&child));

        let p1 = SystemPalette::new();
        p1.set_color(
            ColorSet::Window,
            ColorSection::Bg,
            ColorName::Primary,
            ColorState::Normal,
            QColor::rgb(10, 20, 30),
        );
        p1.set_color(
            ColorSet::Badge,
            ColorSection::Bg,
            ColorName::Primary,
            ColorState::Normal,
            QColor::rgb(40, 50, 60),
        );

        root.set_palette(Some(p1));
        root.set_color_set(ColorSet::Window);
        assert_eq!(grandchild.color_set(), ColorSet::Window);
        assert_eq!(grandchild.bg().primary(), QColor::rgb(10, 20, 30));

        // Explicit color_set on child stops inheritance for child + grandchild.
        child.set_color_set(ColorSet::Badge);
        assert_eq!(child.color_set(), ColorSet::Badge);
        assert_eq!(grandchild.color_set(), ColorSet::Badge);
        assert_eq!(grandchild.bg().primary(), QColor::rgb(40, 50, 60));

        root.set_color_set(ColorSet::Item);
        assert_eq!(child.color_set(), ColorSet::Badge);
        assert_eq!(grandchild.color_set(), ColorSet::Badge);

        // Resetting restores inheritance from root.
        child.reset_color_set();
        assert_eq!(child.color_set(), ColorSet::Item);
        assert_eq!(grandchild.color_set(), ColorSet::Item);
    }

    #[test]
    fn test_state_priority_and_first_explicit_flag_resets_inherited() {
        let parent = Theme::new();
        let child = Theme::qml_attached_properties(Some(&parent));
        let palette = SystemPalette::new();

        let states = [
            (ColorState::Normal, QColor::rgb(1, 1, 1)),
            (ColorState::Hovered, QColor::rgb(2, 2, 2)),
            (ColorState::Focused, QColor::rgb(3, 3, 3)),
            (ColorState::Pressed, QColor::rgb(4, 4, 4)),
            (ColorState::Disabled, QColor::rgb(5, 5, 5)),
        ];
        for (st, c) in states {
            palette.set_color(ColorSet::ButtonStandard, ColorSection::Fg, ColorName::Primary, st, c);
        }
        palette.set_color(
            ColorSet::ButtonStandard,
            ColorSection::Decoration,
            ColorName::Accent,
            ColorState::Normal,
            QColor::rgb(255, 136, 0),
        );

        parent.set_palette(Some(palette));
        parent.set_color_set(ColorSet::ButtonStandard);
        parent.set_hovered(true);
        assert!(child.hovered());

        // First explicit assignment on child starts from default state, clearing inherited hovered.
        child.set_focused(true);
        assert!(!child.hovered());
        assert!(child.focused());
        assert_eq!(child.fg().primary(), QColor::rgb(3, 3, 3));

        // Priority: Disabled > Pressed > Focused > Hovered > Normal.
        child.set_hovered(true);
        assert_eq!(child.fg().primary(), QColor::rgb(3, 3, 3));
        child.set_pressed(true);
        assert_eq!(child.fg().primary(), QColor::rgb(4, 4, 4));
        child.set_enabled(false);
        assert_eq!(child.fg().primary(), QColor::rgb(5, 5, 5));
        assert_eq!(child.accent(), QColor::rgb(255, 136, 0));
    }

    #[test]
    fn test_parent_enabled_overrides_explicit_child_state_and_reparenting() {
        let root = Theme::new();
        let child = Theme::qml_attached_properties(Some(&root));
        let grandchild = Theme::qml_attached_properties(Some(&child));

        // Even with explicit enabled=true on child, disabling root disables child and grandchild.
        child.set_enabled(true);
        child.set_hovered(true);
        root.set_enabled(false);
        assert!(!child.enabled());
        assert!(!grandchild.enabled());

        root.set_enabled(true);
        assert!(child.enabled());
        assert!(grandchild.enabled());

        // Reparenting grandchild onto a disabled theme updates its inherited enabled state.
        let disabled_parent = Theme::new();
        disabled_parent.set_color_set(ColorSet::Tooltip);
        disabled_parent.set_enabled(false);

        grandchild.set_parent(Some(&disabled_parent));
        assert!(!grandchild.enabled());
        assert_eq!(grandchild.color_set(), ColorSet::Tooltip);
    }

    #[test]
    fn test_palette_signals_and_destruction_reset() {
        let root = Theme::new();
        let child = Theme::qml_attached_properties(Some(&root));
        let palette = SystemPalette::new();

        let events = Arc::new(Mutex::new(Vec::<ThemeSignal>::new()));
        let events_clone = Arc::clone(&events);
        let listener = root.connect_signal(move |sig| {
            events_clone.lock().unwrap().push(sig);
        });

        root.set_palette(Some(palette.clone()));
        root.set_color_set(ColorSet::View);
        palette.set_source(ColorScheme::Night);
        palette.emit_palette_changed();

        {
            let recorded = events.lock().unwrap();
            assert_eq!(
                *recorded,
                vec![
                    ThemeSignal::PaletteChanged,
                    ThemeSignal::ColorsChanged,
                    ThemeSignal::InitializedChanged,
                    ThemeSignal::ColorSetChanged,
                    ThemeSignal::ColorsChanged,
                    ThemeSignal::ColorsChanged,
                    ThemeSignal::ColorsChanged,
                ]
            );
        }

        root.disconnect_signal(listener);
        palette.destroy();
        assert!(palette.is_destroyed());
        assert!(root.palette().is_none());
        assert!(child.palette().is_none());
        assert!(!root.initialized());
    }
}
