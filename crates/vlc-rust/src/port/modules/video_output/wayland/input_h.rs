//! Pure-Rust port of `videolan/vlc` header `modules/video_output/wayland/input.h`
//! (Wayland seat, pointer/keyboard input lifecycle, cursor hiding timeouts, and
//! window cursor surface lookup).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/wayland/input.h`
//!   (with lifecycle/timeout contract matching `modules/video_output/wayland/input.c`)
//! - Copyright © 2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Maximum `wl_seat` protocol version bound by VLC (`version > 5` is clamped to `5`).
pub const WL_SEAT_MAX_VERSION: u32 = 5;

/// Protocol version since which `wl_seat.release` is available.
pub const WL_SEAT_RELEASE_SINCE_VERSION: u32 = 5;

/// Protocol version since which `wl_pointer.release` is available.
pub const WL_POINTER_RELEASE_SINCE_VERSION: u32 = 3;

/// Protocol version since which `wl_keyboard.release` is available.
pub const WL_KEYBOARD_RELEASE_SINCE_VERSION: u32 = 3;

/// `wl_seat` capability flag for pointer devices (`WL_SEAT_CAPABILITY_POINTER`).
pub const WL_SEAT_CAPABILITY_POINTER: u32 = 1 << 0;

/// `wl_seat` capability flag for keyboard devices (`WL_SEAT_CAPABILITY_KEYBOARD`).
pub const WL_SEAT_CAPABILITY_KEYBOARD: u32 = 1 << 1;

/// `wl_seat` capability flag for touch devices (`WL_SEAT_CAPABILITY_TOUCH`).
pub const WL_SEAT_CAPABILITY_TOUCH: u32 = 1 << 2;

/// Sentinel representing an unset/infinite tick deadline (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Default VLC `mouse-hide-timeout` in milliseconds.
pub const DEFAULT_MOUSE_HIDE_TIMEOUT_MS: i64 = 1_000;

/// Returns a monotonic microsecond tick compatible with `vlc_tick_now()`.
fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = EPOCH.get_or_init(Instant::now);
    let micros = i64::try_from(epoch.elapsed().as_micros()).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(micros)
}

/// Representation of a Wayland surface (`struct wl_surface`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlSurface {
    /// Wayland object/surface identifier.
    pub id: u32,
    /// Optional human-readable label for diagnostics (e.g., `"left_ptr"`).
    pub label: String,
    /// Surface buffer width in pixels.
    pub width: u32,
    /// Surface buffer height in pixels.
    pub height: u32,
}

impl WlSurface {
    /// Creates a new surface descriptor.
    pub fn new(id: u32, label: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id,
            label: label.into(),
            width,
            height,
        }
    }
}

/// Cursor surface paired with its pointer hotspot coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorInfo {
    /// Cursor image surface.
    pub surface: WlSurface,
    /// Cursor hotspot X offset in surface-local coordinates.
    pub hotspot_x: i32,
    /// Cursor hotspot Y offset in surface-local coordinates.
    pub hotspot_y: i32,
}

impl CursorInfo {
    /// Creates a cursor descriptor with explicit surface and hotspot coordinates.
    pub fn new(surface: WlSurface, hotspot_x: i32, hotspot_y: i32) -> Self {
        Self {
            surface,
            hotspot_x,
            hotspot_y,
        }
    }
}

/// Minimal pure-Rust representation of `struct vlc_window` (`vlc_window_t`)
/// carrying the configuration and cursor state required by Wayland input handling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindow {
    /// Window identifier.
    pub id: u32,
    /// Equivalent to VLC variable `"mouse-events"`.
    pub mouse_events: bool,
    /// Equivalent to VLC variable `"keyboard-events"`.
    pub keyboard_events: bool,
    /// Equivalent to VLC variable `"mouse-hide-timeout"` in milliseconds.
    pub mouse_hide_timeout_ms: i64,
    /// Active cursor surface and hotspot returned by [`window_get_cursor`].
    pub cursor: Option<CursorInfo>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self {
            id: 0,
            mouse_events: true,
            keyboard_events: true,
            mouse_hide_timeout_ms: DEFAULT_MOUSE_HIDE_TIMEOUT_MS,
            cursor: None,
        }
    }
}

impl VlcWindow {
    /// Creates a `VlcWindow` with default mouse/keyboard handling enabled.
    pub fn new(id: u32) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Configures the cursor surface and hotspot coordinates for this window.
    pub fn set_cursor(&mut self, surface: Option<WlSurface>, hotspot_x: i32, hotspot_y: i32) {
        self.cursor = surface.map(|s| CursorInfo::new(s, hotspot_x, hotspot_y));
    }
}

/// Bound `wl_seat` proxy descriptor (`struct wl_seat`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlSeat {
    /// Registry global numeric name (`name`).
    pub name: u32,
    /// Negotiated Wayland interface version (clamped to `<= WL_SEAT_MAX_VERSION`).
    pub version: u32,
    /// Advertised seat label from `wl_seat.name`, if received.
    pub seat_name: Option<String>,
    /// Last advertised capability bitmask.
    pub capabilities: u32,
    /// Whether `release` (v5+) or `destroy` (<v5) has been issued.
    pub released: bool,
}

/// Wayland global registry (`struct wl_registry`) tracking advertised and bound `wl_seat` globals.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WlRegistry {
    /// Advertised `wl_seat` globals mapped from `name` -> advertised version.
    advertised_seats: BTreeMap<u32, u32>,
    /// When `true`, binding an unlisted `name` succeeds as long as `version > 0`,
    /// mirroring a live Wayland registry callback where `name` is already validated.
    allow_unlisted_binds: bool,
}

impl WlRegistry {
    /// Creates an empty registry that allows binding validated `wl_seat` global IDs.
    pub fn new() -> Self {
        Self {
            advertised_seats: BTreeMap::new(),
            allow_unlisted_binds: true,
        }
    }

    /// Creates a strict registry that only binds seats explicitly registered via
    /// [`Self::advertise_seat`].
    pub fn strict() -> Self {
        Self {
            advertised_seats: BTreeMap::new(),
            allow_unlisted_binds: false,
        }
    }

    /// Registers an advertised `wl_seat` global with `name` and `version`.
    pub fn advertise_seat(&mut self, name: u32, version: u32) {
        self.advertised_seats.insert(name, version);
    }

    /// Removes a previously advertised `wl_seat` global.
    pub fn remove_global(&mut self, name: u32) -> bool {
        self.advertised_seats.remove(&name).is_some()
    }

    /// Binds a `wl_seat` global by `name` and requested `version` (`wl_registry_bind`).
    pub fn bind_seat(&self, name: u32, requested_version: u32) -> VlcResult<WlSeat> {
        if requested_version == 0 {
            return Err(VlcError::InvalidArg(
                "wl_seat version must be >= 1".to_string(),
            ));
        }

        let effective_version = match self.advertised_seats.get(&name) {
            Some(&advertised) => {
                if advertised == 0 {
                    return Err(VlcError::InvalidArg(format!(
                        "advertised wl_seat {name} has version 0"
                    )));
                }
                requested_version.min(advertised).min(WL_SEAT_MAX_VERSION)
            }
            None if self.allow_unlisted_binds => requested_version.min(WL_SEAT_MAX_VERSION),
            None => {
                return Err(VlcError::NotFound(format!(
                    "wl_seat global {name} not present in registry"
                )));
            }
        };

        Ok(WlSeat {
            name,
            version: effective_version,
            seat_name: None,
            capabilities: 0,
            released: false,
        })
    }
}

/// Active `wl_pointer` state for a seat (`struct wl_pointer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlPointer {
    /// Serial of the latest pointer enter event.
    pub enter_serial: u32,
    /// Last applied cursor surface (or `None` when hidden).
    pub active_cursor: Option<CursorInfo>,
    /// Whether the pointer cursor is currently visible.
    pub cursor_visible: bool,
}

impl Default for WlPointer {
    fn default() -> Self {
        Self {
            enter_serial: 0,
            active_cursor: None,
            cursor_visible: false,
        }
    }
}

/// Active `wl_keyboard` state for a seat (`struct wl_keyboard`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WlKeyboard {
    /// Keyboard repeat rate in Hz (`repeat_info`).
    pub repeat_rate_hz: i32,
    /// Keyboard repeat delay in milliseconds (`repeat_info`).
    pub repeat_delay_ms: i32,
    /// Depressed modifier mask.
    pub depressed_mods: u32,
    /// Latched modifier mask.
    pub latched_mods: u32,
    /// Locked modifier mask.
    pub locked_mods: u32,
    /// Active keyboard layout group.
    pub group: u32,
}

/// Per-seat input state (`struct seat_data` in `modules/video_output/wayland/input.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatData {
    /// Owning window configuration snapshot.
    pub owner: VlcWindow,
    /// Bound Wayland seat proxy.
    pub seat: WlSeat,
    /// Pointer state when `WL_SEAT_CAPABILITY_POINTER` and `mouse-events` are enabled.
    pub pointer: Option<WlPointer>,
    /// Auto-hide timeout duration (`cursor_timeout`).
    pub cursor_timeout: VlcTick,
    /// Absolute deadline at which the cursor will be hidden (`cursor_deadline`).
    pub cursor_deadline: VlcTick,
    /// Latest pointer enter serial (`cursor_serial`).
    pub cursor_serial: u32,
    /// Whether keyboard events are permitted for this seat.
    pub keyboard_enabled: bool,
    /// Keyboard state when `WL_SEAT_CAPABILITY_KEYBOARD` and `keyboard-events` are enabled.
    pub keyboard: Option<WlKeyboard>,
    /// Global registry name (`name`).
    pub name: u32,
    /// Negotiated seat interface version (`version`).
    pub version: u32,
}

impl SeatData {
    /// Creates a new `SeatData` bound to `seat` on `owner`.
    pub fn new(owner: VlcWindow, seat: WlSeat) -> Self {
        let timeout_ms = owner.mouse_hide_timeout_ms.max(0);
        let cursor_timeout = vlc_tick_from_ms(timeout_ms);
        let name = seat.name;
        let version = seat.version;
        let keyboard_enabled = owner.keyboard_events;

        Self {
            owner,
            seat,
            pointer: None,
            cursor_timeout,
            cursor_deadline: VLC_TICK_MAX,
            cursor_serial: 0,
            keyboard_enabled,
            keyboard: None,
            name,
            version,
        }
    }

    /// Updates seat capabilities in response to `wl_seat.capabilities`.
    pub fn apply_capabilities(&mut self, capabilities: u32) {
        self.seat.capabilities = capabilities;

        if (capabilities & WL_SEAT_CAPABILITY_POINTER) != 0 {
            if self.owner.mouse_events && self.pointer.is_none() {
                self.pointer = Some(WlPointer::default());
                self.cursor_timeout = vlc_tick_from_ms(self.owner.mouse_hide_timeout_ms.max(0));
                self.cursor_deadline = VLC_TICK_MAX;
            }
        } else {
            self.pointer = None;
            self.cursor_deadline = VLC_TICK_MAX;
        }

        if (capabilities & WL_SEAT_CAPABILITY_KEYBOARD) != 0 {
            if self.keyboard_enabled && self.keyboard.is_none() {
                self.keyboard = Some(WlKeyboard::default());
            }
        } else {
            self.keyboard = None;
        }
    }

    /// Shows the window cursor on pointer activity and schedules the hide deadline.
    pub fn show_pointer_at(&mut self, serial: u32, now: VlcTick) -> bool {
        self.cursor_serial = serial;
        let Some(pointer) = self.pointer.as_mut() else {
            return false;
        };

        let mut hsx = 0;
        let mut hsy = 0;
        if let Some(surface) = window_get_cursor(&self.owner, &mut hsx, &mut hsy) {
            pointer.enter_serial = serial;
            pointer.active_cursor = Some(CursorInfo::new(surface, hsx, hsy));
            pointer.cursor_visible = true;
            self.cursor_deadline = now.saturating_add(self.cursor_timeout);
            true
        } else {
            false
        }
    }

    /// Returns the next cursor hide deadline for this seat (`seat_next_deadline`).
    pub const fn next_deadline(&self) -> VlcTick {
        if self.pointer.is_some() {
            self.cursor_deadline
        } else {
            VLC_TICK_MAX
        }
    }

    /// Hides the cursor if `self.cursor_deadline <= now` (`seat_refresh`).
    pub fn refresh_at(&mut self, now: VlcTick) -> bool {
        if let Some(pointer) = self.pointer.as_mut() {
            if self.cursor_deadline <= now {
                pointer.active_cursor = None;
                pointer.cursor_visible = false;
                self.cursor_deadline = VLC_TICK_MAX;
                return true;
            }
        }
        false
    }

    /// Releases seat, pointer, and keyboard objects cleanly on destruction.
    fn release_resources(&mut self) {
        self.keyboard = None;
        self.pointer = None;
        self.cursor_deadline = VLC_TICK_MAX;
        self.seat.released = true;
    }
}

/// Safe pure-Rust container modeling Wayland's `struct wl_list` of nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlList<T> {
    nodes: Vec<T>,
}

impl<T> Default for WlList<T> {
    fn default() -> Self {
        Self { nodes: Vec::new() }
    }
}

impl<T> WlList<T> {
    /// Creates an empty `WlList` (`wl_list_init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when the list contains no elements (`wl_list_empty`).
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Returns the number of elements in the list (`wl_list_length`).
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Inserts an element at the head of the list (`wl_list_insert`).
    pub fn insert_front(&mut self, item: T) {
        self.nodes.insert(0, item);
    }

    /// Appends an element to the tail of the list.
    pub fn push_back(&mut self, item: T) {
        self.nodes.push(item);
    }

    /// Iterates immutably over list elements.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.nodes.iter()
    }

    /// Iterates mutably over list elements.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.nodes.iter_mut()
    }

    /// Removes and returns the first element matching `predicate`.
    pub fn remove_first<F>(&mut self, mut predicate: F) -> Option<T>
    where
        F: FnMut(&T) -> bool,
    {
        let idx = self.nodes.iter().position(|item| predicate(item))?;
        Some(self.nodes.remove(idx))
    }

    /// Pops an element from the front of the list.
    pub fn pop_front(&mut self) -> Option<T> {
        if self.nodes.is_empty() {
            None
        } else {
            Some(self.nodes.remove(0))
        }
    }

    /// Clears all elements from the list.
    pub fn clear(&mut self) {
        self.nodes.clear();
    }
}

/// Convenience alias for a `WlList` of Wayland input seats (`SeatData`).
pub type SeatList = WlList<SeatData>;

/// Binds a `wl_seat` global from `registry`, allocates a [`SeatData`] associated
/// with `wnd`, and inserts it into `list` (`seat_create`).
///
/// Matches the upstream contract where `version` is clamped to
/// [`WL_SEAT_MAX_VERSION`] (`5`) and binding failure returns an error without
/// modifying `list`.
pub fn seat_create(
    wnd: &VlcWindow,
    registry: &mut WlRegistry,
    name: u32,
    version: u32,
    list: &mut WlList<SeatData>,
) -> VlcResult<()> {
    let clamped_version = version.min(WL_SEAT_MAX_VERSION);
    let seat = registry.bind_seat(name, clamped_version)?;
    let sd = SeatData::new(wnd.clone(), seat);
    list.insert_front(sd);
    Ok(())
}

/// Finds and destroys the seat with registry `name` in `list` (`seat_destroy_one`).
///
/// Returns `Ok(())` if found and removed, or `Err(VlcError::NotFound)` if no
/// seat in `list` has `name`.
pub fn seat_destroy_one(list: &mut WlList<SeatData>, name: u32) -> VlcResult<()> {
    match list.remove_first(|sd| sd.name == name) {
        Some(mut sd) => {
            sd.release_resources();
            Ok(())
        }
        None => Err(VlcError::NotFound(format!(
            "wl_seat with name {name} not found"
        ))),
    }
}

/// Destroys and removes all seats from `list` (`seat_destroy_all`).
pub fn seat_destroy_all(list: &mut WlList<SeatData>) {
    while let Some(mut sd) = list.pop_front() {
        sd.release_resources();
    }
}

/// Computes the next poll timeout in milliseconds across all seats in `list`
/// using an explicit timestamp `now` (`seat_next_timeout` core logic).
///
/// Returns:
/// - `-1` when no seat has an active cursor deadline (`VLC_TICK_MAX`)
/// - `0` when the earliest deadline has already arrived (`now >= deadline`)
/// - positive milliseconds `(deadline - now) / 1000 + 1` (saturated to `i32::MAX`)
pub fn seat_next_timeout_at(list: &WlList<SeatData>, now: VlcTick) -> i32 {
    let mut deadline = VLC_TICK_MAX;

    for sd in list.iter() {
        let d = sd.next_deadline();
        if deadline > d {
            deadline = d;
        }
    }

    if deadline == VLC_TICK_MAX {
        return -1;
    }

    if now >= deadline {
        return 0;
    }

    let delta_ms = (deadline - now) / 1_000 + 1;
    i32::try_from(delta_ms).unwrap_or(i32::MAX)
}

/// Computes the next poll timeout in milliseconds across all seats in `list`
/// relative to the current monotonic clock (`seat_next_timeout`).
pub fn seat_next_timeout(list: &WlList<SeatData>) -> i32 {
    seat_next_timeout_at(list, vlc_tick_now())
}

/// Processes cursor hide timeouts for all seats in `list` at timestamp `now`
/// (`seat_timeout` core logic).
pub fn seat_timeout_at(list: &mut WlList<SeatData>, now: VlcTick) {
    for sd in list.iter_mut() {
        sd.refresh_at(now);
    }
}

/// Processes cursor hide timeouts for all seats in `list` at the current
/// monotonic clock (`seat_timeout`).
pub fn seat_timeout(list: &mut WlList<SeatData>) {
    seat_timeout_at(list, vlc_tick_now());
}

/// Retrieves the window's cursor surface and writes its hotspot coordinates
/// (`window_get_cursor`).
///
/// Returns `None` if no cursor surface is configured on `wnd`.
pub fn window_get_cursor(
    wnd: &VlcWindow,
    hotspot_x: &mut i32,
    hotspot_y: &mut i32,
) -> Option<WlSurface> {
    let cursor = wnd.cursor.as_ref()?;
    *hotspot_x = cursor.hotspot_x;
    *hotspot_y = cursor.hotspot_y;
    Some(cursor.surface.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seat_create_clamps_version_and_destroys_by_name() {
        let mut wnd = VlcWindow::new(1);
        wnd.mouse_hide_timeout_ms = 500;
        let mut registry = WlRegistry::strict();
        registry.advertise_seat(42, 7);
        registry.advertise_seat(99, 3);

        let mut seats = SeatList::new();
        assert!(seat_create(&wnd, &mut registry, 42, 9, &mut seats).is_ok());
        assert!(seat_create(&wnd, &mut registry, 99, 5, &mut seats).is_ok());
        assert!(seat_create(&wnd, &mut registry, 123, 1, &mut seats).is_err());

        assert_eq!(seats.len(), 2);
        let seat42 = seats.iter().find(|s| s.name == 42).expect("seat 42 present");
        assert_eq!(seat42.version, WL_SEAT_MAX_VERSION);
        assert_eq!(seat42.cursor_timeout, vlc_tick_from_ms(500));

        assert!(seat_destroy_one(&mut seats, 42).is_ok());
        assert_eq!(seats.len(), 1);
        assert!(seat_destroy_one(&mut seats, 42).is_err());

        seat_destroy_all(&mut seats);
        assert!(seats.is_empty());
    }

    #[test]
    fn cursor_lookup_and_timeout_lifecycle() {
        let mut wnd = VlcWindow::new(7);
        wnd.mouse_hide_timeout_ms = 250;
        wnd.set_cursor(Some(WlSurface::new(10, "left_ptr", 24, 24)), 4, 6);

        let mut hsx = -1;
        let mut hsy = -1;
        let surf = window_get_cursor(&wnd, &mut hsx, &mut hsy).expect("cursor surface");
        assert_eq!(surf.id, 10);
        assert_eq!((hsx, hsy), (4, 6));

        let mut registry = WlRegistry::new();
        let mut seats = SeatList::new();
        seat_create(&wnd, &mut registry, 1, 5, &mut seats).unwrap();

        // No pointer capability yet -> infinite timeout (-1)
        assert_eq!(seat_next_timeout_at(&seats, 1_000), -1);

        let sd = seats.iter_mut().next().unwrap();
        sd.apply_capabilities(WL_SEAT_CAPABILITY_POINTER | WL_SEAT_CAPABILITY_KEYBOARD);
        assert!(sd.pointer.is_some());
        assert!(sd.keyboard.is_some());
        assert_eq!(seat_next_timeout_at(&seats, 1_000), -1);

        let now = 10_000_000;
        assert!(seats.iter_mut().next().unwrap().show_pointer_at(77, now));
        assert!(seats.iter().next().unwrap().pointer.as_ref().unwrap().cursor_visible);

        // 250 ms = 250_000 us -> at now + 100_000 us, remaining is 150_000 us -> 151 ms
        assert_eq!(seat_next_timeout_at(&seats, now + 100_000), 151);
        // At deadline, timeout is 0 and seat_timeout_at hides cursor.
        assert_eq!(seat_next_timeout_at(&seats, now + 250_000), 0);

        seat_timeout_at(&mut seats, now + 250_000);
        let ptr = seats.iter().next().unwrap().pointer.as_ref().unwrap();
        assert!(!ptr.cursor_visible);
        assert!(ptr.active_cursor.is_none());
        assert_eq!(seat_next_timeout_at(&seats, now + 250_000), -1);
    }

    #[test]
    fn window_get_cursor_none_preserves_out_params() {
        let wnd = VlcWindow::new(2);
        let mut hsx = 11;
        let mut hsy = 22;
        assert!(window_get_cursor(&wnd, &mut hsx, &mut hsy).is_none());
        assert_eq!((hsx, hsy), (11, 22));
    }

    #[test]
    fn seat_capabilities_respect_disabled_input_flags() {
        let mut wnd = VlcWindow::new(3);
        wnd.mouse_events = false;
        wnd.keyboard_events = false;

        let mut registry = WlRegistry::new();
        let mut seats = SeatList::new();
        seat_create(&wnd, &mut registry, 5, 4, &mut seats).unwrap();

        let sd = seats.iter_mut().next().unwrap();
        sd.apply_capabilities(WL_SEAT_CAPABILITY_POINTER | WL_SEAT_CAPABILITY_KEYBOARD);
        assert!(sd.pointer.is_none());
        assert!(sd.keyboard.is_none());
        assert!(!sd.show_pointer_at(1, 5_000));
    }
}
