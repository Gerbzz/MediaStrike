//! Pure-Rust port of `videolan/vlc` `modules/control/gestures.c`
//! ("control vlc with mouse gestures").
//!
//! Upstream provenance:
//! - Source: `modules/control/gestures.c` (Copyright (C) 2004-2009 the VideoLAN team,
//!   Author: Sigmund Augdal Helberg)
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::sync::Mutex;

use crate::prelude::*;

/// Direction sub-pattern codes (`NONE`, `UP`, `DOWN`, `LEFT`, `RIGHT`).
pub const NONE: u32 = 0;
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 3;
pub const RIGHT: u32 = 4;

/// Maximum number of 4-bit gesture segments packed into a `u32` pattern.
pub const MAX_GESTURE_SEGMENTS: u32 = 8;

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "Gestures";
pub const MODULE_DESCRIPTION: &str = "Mouse gestures control interface";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_CAPABILITY_SCORE: i32 = 0;

/// Configuration variable names and defaults.
pub const CFG_THRESHOLD: &str = "gestures-threshold";
pub const DEFAULT_THRESHOLD: i32 = 30;
pub const THRESHOLD_TEXT: &str = "Motion threshold (10-100)";
pub const THRESHOLD_LONGTEXT: &str =
    "Amount of movement required for a mouse gesture to be recorded.";

pub const CFG_BUTTON: &str = "gestures-button";
pub const BUTTON_DEFAULT: &str = "left";
pub const BUTTON_TEXT: &str = "Trigger button";
pub const BUTTON_LONGTEXT: &str = "Trigger button for mouse gestures.";

pub const CFG_SHORT_JUMP_SIZE: &str = "short-jump-size";
pub const DEFAULT_SHORT_JUMP_SIZE: i64 = 10;

pub const BUTTON_LIST: [&str; 3] = ["left", "middle", "right"];
pub const BUTTON_LIST_TEXT: [&str; 3] = ["Left", "Middle", "Right"];

/// Packs up to four directional sub-patterns into a single bit-packed gesture code,
/// equivalent to `#define GESTURE( a, b, c, d ) (a | ( b << 4 ) | ( c << 8 ) | ( d << 12 ))`.
pub const fn gesture_code(a: u32, b: u32, c: u32, d: u32) -> u32 {
    (a & 0xF) | ((b & 0xF) << 4) | ((c & 0xF) << 8) | ((d & 0xF) << 12)
}

/// Extracts the `num`-th sub-pattern (0-indexed nibble) from `pattern`,
/// equivalent to `static inline unsigned gesture( unsigned i_pattern, unsigned i_num )`.
pub const fn gesture(pattern: u32, num: u32) -> u32 {
    if num >= MAX_GESTURE_SEGMENTS {
        NONE
    } else {
        (pattern >> (num * 4)) & 0xF
    }
}

/// Direction of an individual mouse gesture stroke.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GestureDirection {
    #[default]
    None,
    Up,
    Down,
    Left,
    Right,
}

impl GestureDirection {
    /// Converts a raw `u32` direction code (`NONE`/`UP`/`DOWN`/`LEFT`/`RIGHT`) into `GestureDirection`.
    pub const fn from_code(code: u32) -> Self {
        match code {
            UP => Self::Up,
            DOWN => Self::Down,
            LEFT => Self::Left,
            RIGHT => Self::Right,
            _ => Self::None,
        }
    }

    /// Returns the raw `u32` nibble code for this direction.
    pub const fn as_code(self) -> u32 {
        match self {
            Self::None => NONE,
            Self::Up => UP,
            Self::Down => DOWN,
            Self::Left => LEFT,
            Self::Right => RIGHT,
        }
    }

    /// Returns the lowercase debug label used in `MovedEvent` logs (`"up"`, `"down"`, `"left"`, `"right"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// Mouse trigger button configuration (`"left"`, `"middle"`, `"right"`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TriggerButton {
    #[default]
    Left,
    Middle,
    Right,
}

impl TriggerButton {
    /// Parses `gestures-button` using the exact upstream fallback behavior:
    /// `"left"` -> `1`, `"middle"` -> `2`, anything else (including `"right"`) -> `4`.
    pub fn from_config_str(value: Option<&str>) -> Self {
        match value {
            Some("left") => Self::Left,
            Some("middle") => Self::Middle,
            _ => Self::Right,
        }
    }

    /// Returns the bitmask tested against `mouse-button-down` (`1`, `2`, or `4`).
    pub const fn mask(self) -> i64 {
        match self {
            Self::Left => 1,
            Self::Middle => 2,
            Self::Right => 4,
        }
    }

    /// Returns the canonical option string (`"left"`, `"middle"`, or `"right"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }
}

/// Player vout lifecycle action (`enum vlc_player_vout_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerVoutAction {
    Started,
    Stopped,
}

/// Video output ordering (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// Configuration parameters inherited on module `Open`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GesturesConfig {
    /// Motion threshold (`gestures-threshold`, default `30`).
    pub threshold: i32,
    /// Trigger button name (`gestures-button`, default `"left"`).
    pub button: String,
    /// Short jump size in seconds (`short-jump-size`).
    pub short_jump_size: i64,
}

impl Default for GesturesConfig {
    fn default() -> Self {
        Self {
            threshold: DEFAULT_THRESHOLD,
            button: BUTTON_DEFAULT.to_string(),
            short_jump_size: DEFAULT_SHORT_JUMP_SIZE,
        }
    }
}

/// Discrete command emitted when a completed mouse gesture pattern is processed.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GestureAction {
    None,
    JumpTime(VlcTick),
    DecrementRate,
    IncrementRate,
    TogglePause,
    PlaylistPrev,
    PlaylistNext,
    IncrementVolume(i32),
    DecrementVolume(i32),
    ToggleMute,
    SelectNextTrack(EsCategory, VlcVoutOrder),
    ToggleFullscreen,
    Quit,
    SquareDrawn,
}

/// Outcome of processing a `"mouse-moved"` event while the trigger button is held.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GestureMoveOutcome {
    pub direction: GestureDirection,
    pub delta: u32,
    pub pattern: u32,
    pub num_gestures: u32,
}

/// Callback interface representing VLC player, playlist, vout, and instance operations
/// invoked by the gestures module.
pub trait GestureBackend {
    fn inherit_short_jump_size(&self) -> i64;
    fn jump_time(&mut self, offset: VlcTick);
    fn decrement_rate(&mut self);
    fn increment_rate(&mut self);
    fn toggle_pause(&mut self);
    fn playlist_prev(&mut self);
    fn playlist_next(&mut self);
    fn increment_volume(&mut self, steps: i32);
    fn decrement_volume(&mut self, steps: i32);
    fn toggle_mute(&mut self);
    fn select_next_track(&mut self, category: EsCategory, order: VlcVoutOrder);
    fn toggle_fullscreen(&mut self);
    fn quit(&mut self);
    fn on_vout_attach(&mut self, vout_id: u64);
    fn on_vout_detach(&mut self, vout_id: u64);
    fn log_debug(&mut self, _msg: &str) {}
}

#[derive(Debug, Clone)]
struct GestureState {
    button_pressed: bool,
    last_x: i32,
    last_y: i32,
    pattern: u32,
    num_gestures: u32,
    threshold: i32,
    button_mask: i64,
}

/// Pure-Rust representation of `intf_sys_t` / `intf_thread_t` for `modules/control/gestures.c`.
#[derive(Debug)]
pub struct GesturesIntf {
    state: Mutex<GestureState>,
    vout_vector: Mutex<Vec<u64>>,
    player_listener_active: Mutex<bool>,
}

impl GesturesIntf {
    /// Initializes the gestures control interface (`Open` in `gestures.c`).
    pub fn open(config: GesturesConfig) -> VlcResult<Self> {
        let button = TriggerButton::from_config_str(Some(config.button.as_str()));
        Ok(Self {
            state: Mutex::new(GestureState {
                button_pressed: false,
                last_x: 0,
                last_y: 0,
                pattern: 0,
                num_gestures: 0,
                threshold: config.threshold,
                button_mask: button.mask(),
            }),
            vout_vector: Mutex::new(Vec::new()),
            player_listener_active: Mutex::new(true),
        })
    }

    /// Shuts down the interface, removing the player listener and detaching all tracked vouts
    /// (`Close` in `gestures.c`).
    pub fn close(&self, backend: &mut dyn GestureBackend) {
        {
            let mut active = self
                .player_listener_active
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *active = false;
        }

        let vouts: Vec<u64> = {
            let mut vec = self.vout_vector.lock().unwrap_or_else(|e| e.into_inner());
            vec.drain(..).collect()
        };

        for vout_id in vouts {
            backend.on_vout_detach(vout_id);
        }
    }

    /// Maps a bit-packed gesture `pattern` and `short_jump_size` (seconds) to a `GestureAction`,
    /// mirroring the `switch (p_sys->i_pattern)` table in `ProcessGesture`.
    pub fn resolve_gesture_action(pattern: u32, short_jump_size: i64) -> GestureAction {
        const G_LEFT_UP: u32 = gesture_code(LEFT, UP, NONE, NONE);
        const G_RIGHT_UP: u32 = gesture_code(RIGHT, UP, NONE, NONE);
        const G_LEFT_RIGHT: u32 = gesture_code(LEFT, RIGHT, NONE, NONE);
        const G_RIGHT_LEFT: u32 = gesture_code(RIGHT, LEFT, NONE, NONE);
        const G_LEFT_DOWN: u32 = gesture_code(LEFT, DOWN, NONE, NONE);
        const G_RIGHT_DOWN: u32 = gesture_code(RIGHT, DOWN, NONE, NONE);
        const G_UP_DOWN: u32 = gesture_code(UP, DOWN, NONE, NONE);
        const G_DOWN_UP: u32 = gesture_code(DOWN, UP, NONE, NONE);
        const G_UP_RIGHT: u32 = gesture_code(UP, RIGHT, NONE, NONE);
        const G_DOWN_RIGHT: u32 = gesture_code(DOWN, RIGHT, NONE, NONE);
        const G_UP_LEFT: u32 = gesture_code(UP, LEFT, NONE, NONE);
        const G_DOWN_LEFT: u32 = gesture_code(DOWN, LEFT, NONE, NONE);
        const G_SQUARE_CCW: u32 = gesture_code(DOWN, LEFT, UP, RIGHT);
        const G_SQUARE_CW: u32 = gesture_code(UP, RIGHT, DOWN, LEFT);

        match pattern {
            LEFT => {
                if short_jump_size > 0 {
                    GestureAction::JumpTime(vlc_tick_from_sec(-short_jump_size))
                } else {
                    GestureAction::None
                }
            }
            RIGHT => {
                if short_jump_size > 0 {
                    GestureAction::JumpTime(vlc_tick_from_sec(short_jump_size))
                } else {
                    GestureAction::None
                }
            }
            G_LEFT_UP => GestureAction::DecrementRate,
            G_RIGHT_UP => GestureAction::IncrementRate,
            G_LEFT_RIGHT | G_RIGHT_LEFT => GestureAction::TogglePause,
            G_LEFT_DOWN => GestureAction::PlaylistPrev,
            G_RIGHT_DOWN => GestureAction::PlaylistNext,
            UP => GestureAction::IncrementVolume(1),
            DOWN => GestureAction::DecrementVolume(1),
            G_UP_DOWN | G_DOWN_UP => GestureAction::ToggleMute,
            G_UP_RIGHT => GestureAction::SelectNextTrack(EsCategory::Audio, VlcVoutOrder::Primary),
            G_DOWN_RIGHT => GestureAction::SelectNextTrack(EsCategory::Spu, VlcVoutOrder::Primary),
            G_UP_LEFT => GestureAction::ToggleFullscreen,
            G_DOWN_LEFT => GestureAction::Quit,
            G_SQUARE_CCW | G_SQUARE_CW => GestureAction::SquareDrawn,
            _ => GestureAction::None,
        }
    }

    fn process_gesture_locked(
        state: &mut GestureState,
        backend: &mut dyn GestureBackend,
    ) -> GestureAction {
        let pattern = state.pattern;
        let short_jump_size = backend.inherit_short_jump_size();
        let action = Self::resolve_gesture_action(pattern, short_jump_size);

        match action {
            GestureAction::None => {}
            GestureAction::JumpTime(offset) => {
                let dir = if pattern == LEFT { "backward" } else { "forward" };
                backend.log_debug(&format!("Go {dir} in the movie!"));
                backend.jump_time(offset);
            }
            GestureAction::DecrementRate => {
                backend.log_debug("Going slower.");
                backend.decrement_rate();
            }
            GestureAction::IncrementRate => {
                backend.log_debug("Going faster.");
                backend.increment_rate();
            }
            GestureAction::TogglePause => {
                backend.log_debug("Play/Pause");
                backend.toggle_pause();
            }
            GestureAction::PlaylistPrev => backend.playlist_prev(),
            GestureAction::PlaylistNext => backend.playlist_next(),
            GestureAction::IncrementVolume(steps) => {
                backend.log_debug("Louder");
                backend.increment_volume(steps);
            }
            GestureAction::DecrementVolume(steps) => {
                backend.log_debug("Quieter");
                backend.decrement_volume(steps);
            }
            GestureAction::ToggleMute => {
                backend.log_debug("Mute sound");
                backend.toggle_mute();
            }
            GestureAction::SelectNextTrack(cat, order) => {
                backend.select_next_track(cat, order);
            }
            GestureAction::ToggleFullscreen => backend.toggle_fullscreen(),
            GestureAction::Quit => backend.quit(),
            GestureAction::SquareDrawn => {
                backend.log_debug("a square was drawn!");
            }
        }

        state.num_gestures = 0;
        state.pattern = 0;
        action
    }

    /// Processes and clears the currently accumulated gesture pattern (`ProcessGesture`).
    pub fn process_gesture(&self, backend: &mut dyn GestureBackend) -> GestureAction {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Self::process_gesture_locked(&mut state, backend)
    }

    /// Handles a `"mouse-moved"` variable callback (`MovedEvent`).
    pub fn moved_event(
        &self,
        new_val: &VlcValue,
        backend: Option<&mut dyn GestureBackend>,
    ) -> VlcResult<Option<GestureMoveOutcome>> {
        let (x, y) = match *new_val {
            VlcValue::Coords { x, y } => (x, y),
            _ => return Err(VlcError::BadVar),
        };

        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.button_pressed || state.threshold <= 0 {
            return Ok(None);
        }

        let xdelta = x.saturating_sub(state.last_x) / state.threshold;
        let ydelta = y.saturating_sub(state.last_y) / state.threshold;

        let abs_x = xdelta.unsigned_abs();
        let abs_y = ydelta.unsigned_abs();

        let (pattern, delta) = if abs_x > abs_y {
            let dir = if xdelta < 0 { LEFT } else { RIGHT };
            (dir, abs_x)
        } else if abs_y > 0 {
            let dir = if ydelta < 0 { UP } else { DOWN };
            (dir, abs_y)
        } else {
            return Ok(None);
        };

        state.last_x = x;
        state.last_y = y;

        if state.num_gestures > 0
            && gesture(state.pattern, state.num_gestures - 1) != pattern
            && state.num_gestures < MAX_GESTURE_SEGMENTS
        {
            state.pattern |= pattern << (state.num_gestures * 4);
            state.num_gestures += 1;
        } else if state.num_gestures == 0 {
            state.pattern = pattern;
            state.num_gestures = 1;
        }

        let direction = GestureDirection::from_code(pattern);
        if let Some(b) = backend {
            b.log_debug(&format!("{} gesture ({})", direction.as_str(), delta));
        }

        Ok(Some(GestureMoveOutcome {
            direction,
            delta,
            pattern: state.pattern,
            num_gestures: state.num_gestures,
        }))
    }

    /// Handles a `"mouse-button-down"` variable callback (`ButtonEvent`).
    pub fn button_event(
        &self,
        val: &VlcValue,
        current_coords: (i32, i32),
        backend: &mut dyn GestureBackend,
    ) -> VlcResult<Option<GestureAction>> {
        let buttons = match *val {
            VlcValue::Int(i) => i,
            _ => return Err(VlcError::BadVar),
        };

        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if (buttons & state.button_mask) != 0 {
            if !state.button_pressed {
                state.button_pressed = true;
                state.last_x = current_coords.0;
                state.last_y = current_coords.1;
            }
            Ok(None)
        } else if state.button_pressed {
            state.button_pressed = false;
            let action = Self::process_gesture_locked(&mut state, backend);
            Ok(Some(action))
        } else {
            Ok(None)
        }
    }

    /// Handles player vout attach/detach events (`player_on_vout_changed`).
    pub fn player_on_vout_changed(
        &self,
        action: VlcPlayerVoutAction,
        vout_id: u64,
        _order: VlcVoutOrder,
        es_cat: EsCategory,
        backend: &mut dyn GestureBackend,
    ) {
        if es_cat != EsCategory::Video {
            return;
        }

        let active = *self
            .player_listener_active
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !active {
            return;
        }

        match action {
            VlcPlayerVoutAction::Started => {
                let mut vec = self.vout_vector.lock().unwrap_or_else(|e| e.into_inner());
                vec.push(vout_id);
                drop(vec);
                backend.on_vout_attach(vout_id);
            }
            VlcPlayerVoutAction::Stopped => {
                let removed = {
                    let mut vec = self.vout_vector.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(pos) = vec.iter().position(|&id| id == vout_id) {
                        vec.remove(pos);
                        true
                    } else {
                        false
                    }
                };
                if removed {
                    backend.on_vout_detach(vout_id);
                }
            }
        }
    }

    /// Returns the number of currently tracked vouts.
    pub fn vout_count(&self) -> usize {
        self.vout_vector
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Returns the current bit-packed gesture pattern.
    pub fn current_pattern(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pattern
    }

    /// Returns the number of distinct directional strokes in the current pattern.
    pub fn current_num_gestures(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .num_gestures
    }

    /// Returns whether the configured trigger mouse button is currently pressed.
    pub fn is_button_pressed(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .button_pressed
    }

    /// Returns the configured motion threshold.
    pub fn threshold(&self) -> i32 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .threshold
    }

    /// Returns the configured button bitmask (`1`, `2`, or `4`).
    pub fn button_mask(&self) -> i64 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .button_mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockBackend {
        short_jump_size: i64,
        events: Vec<String>,
        attached_vouts: Vec<u64>,
        detached_vouts: Vec<u64>,
    }

    impl GestureBackend for MockBackend {
        fn inherit_short_jump_size(&self) -> i64 {
            self.short_jump_size
        }

        fn jump_time(&mut self, offset: VlcTick) {
            self.events.push(format!("jump:{offset}"));
        }

        fn decrement_rate(&mut self) {
            self.events.push("rate:-".to_string());
        }

        fn increment_rate(&mut self) {
            self.events.push("rate:+".to_string());
        }

        fn toggle_pause(&mut self) {
            self.events.push("pause".to_string());
        }

        fn playlist_prev(&mut self) {
            self.events.push("prev".to_string());
        }

        fn playlist_next(&mut self) {
            self.events.push("next".to_string());
        }

        fn increment_volume(&mut self, steps: i32) {
            self.events.push(format!("vol:+{steps}"));
        }

        fn decrement_volume(&mut self, steps: i32) {
            self.events.push(format!("vol:-{steps}"));
        }

        fn toggle_mute(&mut self) {
            self.events.push("mute".to_string());
        }

        fn select_next_track(&mut self, category: EsCategory, _order: VlcVoutOrder) {
            self.events.push(format!("track:{category:?}"));
        }

        fn toggle_fullscreen(&mut self) {
            self.events.push("fullscreen".to_string());
        }

        fn quit(&mut self) {
            self.events.push("quit".to_string());
        }

        fn on_vout_attach(&mut self, vout_id: u64) {
            self.attached_vouts.push(vout_id);
        }

        fn on_vout_detach(&mut self, vout_id: u64) {
            self.detached_vouts.push(vout_id);
        }
    }

    #[test]
    fn gesture_encoding_and_decoding() {
        let square = gesture_code(DOWN, LEFT, UP, RIGHT);
        assert_eq!(gesture(square, 0), DOWN);
        assert_eq!(gesture(square, 1), LEFT);
        assert_eq!(gesture(square, 2), UP);
        assert_eq!(gesture(square, 3), RIGHT);
        assert_eq!(gesture(square, 4), NONE);
        assert_eq!(gesture(square, 99), NONE);
    }

    #[test]
    fn trigger_button_masks_match_upstream() {
        assert_eq!(TriggerButton::from_config_str(Some("left")).mask(), 1);
        assert_eq!(TriggerButton::from_config_str(Some("middle")).mask(), 2);
        assert_eq!(TriggerButton::from_config_str(Some("right")).mask(), 4);
        assert_eq!(TriggerButton::from_config_str(None).mask(), 4);
    }

    #[test]
    fn motion_state_machine_records_square_and_dedups_consecutive_strokes() {
        let intf = GesturesIntf::open(GesturesConfig {
            threshold: 30,
            button: "left".to_string(),
            short_jump_size: 10,
        })
        .expect("open succeeds");
        let mut backend = MockBackend {
            short_jump_size: 10,
            ..Default::default()
        };

        // Press left button at (100, 100)
        let press = intf
            .button_event(&VlcValue::Int(1), (100, 100), &mut backend)
            .unwrap();
        assert_eq!(press, None);
        assert!(intf.is_button_pressed());

        // Move below threshold: ignored
        let small = intf
            .moved_event(&VlcValue::Coords { x: 110, y: 120 }, Some(&mut backend))
            .unwrap();
        assert_eq!(small, None);

        // Move down (+40), then down again (+35 -> deduplicated)
        let d1 = intf
            .moved_event(&VlcValue::Coords { x: 100, y: 140 }, Some(&mut backend))
            .unwrap()
            .unwrap();
        assert_eq!(d1.direction, GestureDirection::Down);
        assert_eq!(d1.num_gestures, 1);

        let d2 = intf
            .moved_event(&VlcValue::Coords { x: 100, y: 175 }, Some(&mut backend))
            .unwrap()
            .unwrap();
        assert_eq!(d2.direction, GestureDirection::Down);
        assert_eq!(d2.num_gestures, 1);

        // Left, Up, Right to complete DOWN -> LEFT -> UP -> RIGHT square
        intf.moved_event(&VlcValue::Coords { x: 60, y: 175 }, None)
            .unwrap();
        intf.moved_event(&VlcValue::Coords { x: 60, y: 140 }, None)
            .unwrap();
        let last = intf
            .moved_event(&VlcValue::Coords { x: 100, y: 140 }, None)
            .unwrap()
            .unwrap();
        assert_eq!(last.pattern, gesture_code(DOWN, LEFT, UP, RIGHT));
        assert_eq!(last.num_gestures, 4);

        // Release button -> SquareDrawn and state reset
        let action = intf
            .button_event(&VlcValue::Int(0), (100, 140), &mut backend)
            .unwrap();
        assert_eq!(action, Some(GestureAction::SquareDrawn));
        assert!(!intf.is_button_pressed());
        assert_eq!(intf.current_pattern(), 0);
        assert_eq!(intf.current_num_gestures(), 0);
    }

    #[test]
    fn process_gesture_dispatches_expected_player_and_playlist_commands() {
        let intf = GesturesIntf::open(GesturesConfig::default()).unwrap();
        let mut backend = MockBackend {
            short_jump_size: 15,
            ..Default::default()
        };

        // LEFT jump backward (-15s)
        intf.button_event(&VlcValue::Int(1), (200, 200), &mut backend)
            .unwrap();
        intf.moved_event(&VlcValue::Coords { x: 160, y: 200 }, None)
            .unwrap();
        let act = intf
            .button_event(&VlcValue::Int(0), (160, 200), &mut backend)
            .unwrap();
        assert_eq!(act, Some(GestureAction::JumpTime(vlc_tick_from_sec(-15))));

        // UP -> RIGHT selects next audio track
        intf.button_event(&VlcValue::Int(1), (200, 200), &mut backend)
            .unwrap();
        intf.moved_event(&VlcValue::Coords { x: 200, y: 160 }, None)
            .unwrap();
        intf.moved_event(&VlcValue::Coords { x: 240, y: 160 }, None)
            .unwrap();
        let act2 = intf
            .button_event(&VlcValue::Int(0), (240, 160), &mut backend)
            .unwrap();
        assert_eq!(
            act2,
            Some(GestureAction::SelectNextTrack(
                EsCategory::Audio,
                VlcVoutOrder::Primary
            ))
        );
        assert_eq!(
            backend.events,
            vec![
                format!("jump:{}", vlc_tick_from_sec(-15)),
                "track:Audio".to_string()
            ]
        );
    }

    #[test]
    fn vout_lifecycle_ignores_non_video_and_detaches_on_stop_and_close() {
        let intf = GesturesIntf::open(GesturesConfig::default()).unwrap();
        let mut backend = MockBackend::default();

        intf.player_on_vout_changed(
            VlcPlayerVoutAction::Started,
            10,
            VlcVoutOrder::Primary,
            EsCategory::Audio,
            &mut backend,
        );
        assert_eq!(intf.vout_count(), 0);

        intf.player_on_vout_changed(
            VlcPlayerVoutAction::Started,
            1,
            VlcVoutOrder::Primary,
            EsCategory::Video,
            &mut backend,
        );
        intf.player_on_vout_changed(
            VlcPlayerVoutAction::Started,
            2,
            VlcVoutOrder::Secondary,
            EsCategory::Video,
            &mut backend,
        );
        assert_eq!(intf.vout_count(), 2);
        assert_eq!(backend.attached_vouts, vec![1, 2]);

        intf.player_on_vout_changed(
            VlcPlayerVoutAction::Stopped,
            1,
            VlcVoutOrder::Primary,
            EsCategory::Video,
            &mut backend,
        );
        assert_eq!(intf.vout_count(), 1);
        assert_eq!(backend.detached_vouts, vec![1]);

        intf.close(&mut backend);
        assert_eq!(intf.vout_count(), 0);
        assert_eq!(backend.detached_vouts, vec![1, 2]);
    }
}
