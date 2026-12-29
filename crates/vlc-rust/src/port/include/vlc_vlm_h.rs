//! Pure-Rust port of `videolan/vlc` `include/vlc_vlm.h` — VLM (VideoLAN Manager) core structures and interface.
//!
//! Upstream source: `videolan/vlc` `include/vlc_vlm.h`
//! Copyright (C) 2000, 2001 VLC authors and VideoLAN
//! Authors: Simon Latapie <garf@videolan.org>, Laurent Aimar <fenrir@videolan.org>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! VLM is the server core in VLC that allows streaming of multiple media streams
//! at the same time, providing broadcast features across streaming and network
//! protocols.

use std::fmt;

use crate::prelude::*;

/// Sentinel ID for an uninitialized or invalid [`VlmMedia`] item (`id = 0` in `vlm_media_Init`).
pub const VLM_MEDIA_INVALID_ID: i64 = 0;

/// Normal playback rate for [`VlmMediaInstance`] (`1.0f` in `vlm_media_instance_Init`).
pub const VLM_INSTANCE_NORMAL_RATE: f32 = 1.0_f32;

/// Broadcast-specific configuration for a [`VlmMedia`] item (`vlm_media_t::broadcast`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlmMediaBroadcast {
    /// Whether this broadcast media item should loop (`b_loop`).
    pub b_loop: bool,
}

/// VLM media description (`vlm_media_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmMedia {
    /// Numeric ID for this VLM media item (`0` means invalid/unassigned).
    pub id: i64,
    /// Whether the media item is enabled (`b_enabled`).
    pub b_enabled: bool,
    /// Descriptive name of the VLM media item (`psz_name`).
    pub psz_name: Option<String>,
    /// Input MRLs / options (`ppsz_input` / `i_input`).
    pub inputs: Vec<String>,
    /// Media options (`ppsz_option` / `i_option`).
    pub options: Vec<String>,
    /// Output chain specification (`psz_output`).
    pub psz_output: Option<String>,
    /// Broadcast-specific settings (`broadcast`).
    pub broadcast: VlmMediaBroadcast,
}

impl Default for VlmMedia {
    fn default() -> Self {
        Self::new()
    }
}

impl VlmMedia {
    /// Allocate and initialize a new [`VlmMedia`] (`vlm_media_New` + `vlm_media_Init`).
    pub fn new() -> Self {
        Self {
            id: VLM_MEDIA_INVALID_ID,
            b_enabled: false,
            psz_name: None,
            inputs: Vec::new(),
            options: Vec::new(),
            psz_output: None,
            broadcast: VlmMediaBroadcast { b_loop: false },
        }
    }

    /// Re-initialize an existing [`VlmMedia`] to its default state (`vlm_media_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Copy all fields from `src` into `self` (`vlm_media_Copy`).
    pub fn copy_from(&mut self, src: &Self) {
        self.id = src.id;
        self.b_enabled = src.b_enabled;
        self.psz_name = src.psz_name.clone();
        self.inputs = src.inputs.clone();
        self.options = src.options.clone();
        self.psz_output = src.psz_output.clone();
        self.broadcast = src.broadcast;
    }

    /// Clean and release all owned strings and arrays on this [`VlmMedia`] (`vlm_media_Clean`).
    pub fn clean(&mut self) {
        self.psz_name = None;
        self.inputs.clear();
        self.options.clear();
        self.psz_output = None;
    }

    /// Duplicate this [`VlmMedia`] into a newly allocated instance (`vlm_media_Duplicate`).
    pub fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// Initialize a [`VlmMedia`] instance (`vlm_media_Init`).
pub fn vlm_media_init(media: &mut VlmMedia) {
    media.init();
}

/// Copy `src` into `dst` (`vlm_media_Copy`).
pub fn vlm_media_copy(dst: &mut VlmMedia, src: &VlmMedia) {
    dst.copy_from(src);
}

/// Cleanup resources owned by `media` (`vlm_media_Clean`).
pub fn vlm_media_clean(media: &mut VlmMedia) {
    media.clean();
}

/// Allocate and initialize a new [`VlmMedia`] (`vlm_media_New`).
pub fn vlm_media_new() -> VlmMedia {
    VlmMedia::new()
}

/// Duplicate a [`VlmMedia`] (`vlm_media_Duplicate`).
pub fn vlm_media_duplicate(src: &VlmMedia) -> VlmMedia {
    src.duplicate()
}

/// VLM media instance runtime state (`vlm_media_instance_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaInstance {
    /// Descriptive name of this media instance (`psz_name`).
    pub psz_name: Option<String>,
    /// Current playback time in microseconds (`i_time`).
    pub i_time: VlcTick,
    /// Total media length in microseconds (`i_length`).
    pub i_length: VlcTick,
    /// Normalized position in stream `[0.0 .. 1.0]` (`d_position`).
    pub d_position: f64,
    /// Whether this instance is currently paused (`b_paused`).
    pub b_paused: bool,
    /// Playback rate; normal speed is `1.0` (`f_rate`).
    pub f_rate: f32,
}

impl Default for VlmMediaInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl VlmMediaInstance {
    /// Allocate and initialize a new [`VlmMediaInstance`] (`vlm_media_instance_New` + `vlm_media_instance_Init`).
    pub fn new() -> Self {
        Self {
            psz_name: None,
            i_time: 0,
            i_length: 0,
            d_position: 0.0,
            b_paused: false,
            f_rate: VLM_INSTANCE_NORMAL_RATE,
        }
    }

    /// Re-initialize an existing [`VlmMediaInstance`] (`vlm_media_instance_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Cleanup resources owned by this [`VlmMediaInstance`] (`vlm_media_instance_Clean`).
    pub fn clean(&mut self) {
        self.psz_name = None;
    }
}

/// Initialize a [`VlmMediaInstance`] (`vlm_media_instance_Init`).
pub fn vlm_media_instance_init(instance: &mut VlmMediaInstance) {
    instance.init();
}

/// Cleanup resources owned by `instance` (`vlm_media_instance_Clean`).
pub fn vlm_media_instance_clean(instance: &mut VlmMediaInstance) {
    instance.clean();
}

/// Allocate and initialize a new [`VlmMediaInstance`] (`vlm_media_instance_New`).
pub fn vlm_media_instance_new() -> VlmMediaInstance {
    VlmMediaInstance::new()
}

/// VLM event type (`enum vlm_event_type_e`).
///
/// Upstream callbacks listen on the `"intf-event"` variable of the VLM object,
/// which carries a [`VlmEvent`] payload.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlmEventType {
    /// A media item was added (`VLM_EVENT_MEDIA_ADDED`).
    MediaAdded = 0x100,
    /// A media item was removed (`VLM_EVENT_MEDIA_REMOVED`).
    MediaRemoved = 0x101,
    /// A media item's properties were changed (`VLM_EVENT_MEDIA_CHANGED`).
    MediaChanged = 0x102,
    /// A media instance started (`VLM_EVENT_MEDIA_INSTANCE_STARTED`).
    MediaInstanceStarted = 0x200,
    /// A media instance stopped (`VLM_EVENT_MEDIA_INSTANCE_STOPPED`).
    MediaInstanceStopped = 0x201,
    /// A media instance changed input state (`VLM_EVENT_MEDIA_INSTANCE_STATE`).
    MediaInstanceState = 0x202,
}

impl TryFrom<i32> for VlmEventType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0x100 => Ok(Self::MediaAdded),
            0x101 => Ok(Self::MediaRemoved),
            0x102 => Ok(Self::MediaChanged),
            0x200 => Ok(Self::MediaInstanceStarted),
            0x201 => Ok(Self::MediaInstanceStopped),
            0x202 => Ok(Self::MediaInstanceState),
            other => Err(VlcError::InvalidArg(format!(
                "unknown vlm_event_type_e value: 0x{other:x}"
            ))),
        }
    }
}

impl fmt::Display for VlmEventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::MediaAdded => "VLM_EVENT_MEDIA_ADDED",
            Self::MediaRemoved => "VLM_EVENT_MEDIA_REMOVED",
            Self::MediaChanged => "VLM_EVENT_MEDIA_CHANGED",
            Self::MediaInstanceStarted => "VLM_EVENT_MEDIA_INSTANCE_STARTED",
            Self::MediaInstanceStopped => "VLM_EVENT_MEDIA_INSTANCE_STOPPED",
            Self::MediaInstanceState => "VLM_EVENT_MEDIA_INSTANCE_STATE",
        };
        f.write_str(name)
    }
}

/// VLM input instance state (`vlm_state_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlmState {
    #[default]
    Init = 0,
    Opening = 1,
    Playing = 2,
    Pause = 3,
    End = 4,
    Error = 5,
}

impl VlmState {
    /// Returns `true` if the state is terminal (`End` or `Error`).
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::End | Self::Error)
    }

    /// Returns `true` if the instance is actively running or paused (`Opening`, `Playing`, or `Pause`).
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Opening | Self::Playing | Self::Pause)
    }
}

impl TryFrom<i32> for VlmState {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, VlcError> {
        match value {
            0 => Ok(Self::Init),
            1 => Ok(Self::Opening),
            2 => Ok(Self::Playing),
            3 => Ok(Self::Pause),
            4 => Ok(Self::End),
            5 => Ok(Self::Error),
            other => Err(VlcError::InvalidArg(format!(
                "unknown vlm_state_e value: {other}"
            ))),
        }
    }
}

impl fmt::Display for VlmState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Init => "VLM_INIT_S",
            Self::Opening => "VLM_OPENING_S",
            Self::Playing => "VLM_PLAYING_S",
            Self::Pause => "VLM_PAUSE_S",
            Self::End => "VLM_END_S",
            Self::Error => "VLM_ERROR_S",
        };
        f.write_str(name)
    }
}

/// VLM event payload (`vlm_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmEvent {
    /// Event kind (`i_type`).
    pub i_type: VlmEventType,
    /// Target media ID (`id`).
    pub id: i64,
    /// Media name (`psz_name`).
    pub psz_name: Option<String>,
    /// Instance name, or `None` for media-level events (`psz_instance_name`).
    pub psz_instance_name: Option<String>,
    /// Input instance state (`input_state`).
    pub input_state: VlmState,
}

impl VlmEvent {
    /// Construct a media-level VLM event.
    pub fn media(event_type: VlmEventType, id: i64, name: Option<String>) -> Self {
        Self {
            i_type: event_type,
            id,
            psz_name: name,
            psz_instance_name: None,
            input_state: VlmState::Init,
        }
    }

    /// Construct a media-instance-level VLM event.
    pub fn instance(
        event_type: VlmEventType,
        id: i64,
        name: Option<String>,
        instance_name: Option<String>,
        input_state: VlmState,
    ) -> Self {
        Self {
            i_type: event_type,
            id,
            psz_name: name,
            psz_instance_name: instance_name,
            input_state,
        }
    }
}

/// Numeric query identifiers matching `enum vlm_query_e`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlmQuery {
    /// Get all medias (`VLM_GET_MEDIAS`).
    GetMedias = 0,
    /// Delete all medias (`VLM_CLEAR_MEDIAS`).
    ClearMedias = 1,
    /// Add a new media (`VLM_ADD_MEDIA`).
    AddMedia = 2,
    /// Delete an existing media (`VLM_DEL_MEDIA`).
    DelMedia = 3,
    /// Change properties of an existing media (all fields except `id`) (`VLM_CHANGE_MEDIA`).
    ChangeMedia = 4,
    /// Get 1 media by its ID (`VLM_GET_MEDIA`).
    GetMedia = 5,
    /// Get media ID from its name (`VLM_GET_MEDIA_ID`).
    GetMediaId = 6,
    /// Get all media instances (`VLM_GET_MEDIA_INSTANCES`).
    GetMediaInstances = 7,
    /// Delete all media instances (`VLM_CLEAR_MEDIA_INSTANCES`).
    ClearMediaInstances = 8,
    /// Start a broadcast media instance (`VLM_START_MEDIA_BROADCAST_INSTANCE`).
    StartMediaBroadcastInstance = 9,
    /// Stop a media instance (`VLM_STOP_MEDIA_INSTANCE`).
    StopMediaInstance = 10,
    /// Pause a media instance (`VLM_PAUSE_MEDIA_INSTANCE`).
    PauseMediaInstance = 11,
    /// Get instance position time in microseconds (`VLM_GET_MEDIA_INSTANCE_TIME`).
    GetMediaInstanceTime = 12,
    /// Set instance position time in microseconds (`VLM_SET_MEDIA_INSTANCE_TIME`).
    SetMediaInstanceTime = 13,
    /// Get instance normalized position `[0.0 .. 1.0]` (`VLM_GET_MEDIA_INSTANCE_POSITION`).
    GetMediaInstancePosition = 14,
    /// Set instance normalized position `[0.0 .. 1.0]` (`VLM_SET_MEDIA_INSTANCE_POSITION`).
    SetMediaInstancePosition = 15,
}

impl TryFrom<i32> for VlmQuery {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::GetMedias),
            1 => Ok(Self::ClearMedias),
            2 => Ok(Self::AddMedia),
            3 => Ok(Self::DelMedia),
            4 => Ok(Self::ChangeMedia),
            5 => Ok(Self::GetMedia),
            6 => Ok(Self::GetMediaId),
            7 => Ok(Self::GetMediaInstances),
            8 => Ok(Self::ClearMediaInstances),
            9 => Ok(Self::StartMediaBroadcastInstance),
            10 => Ok(Self::StopMediaInstance),
            11 => Ok(Self::PauseMediaInstance),
            12 => Ok(Self::GetMediaInstanceTime),
            13 => Ok(Self::SetMediaInstanceTime),
            14 => Ok(Self::GetMediaInstancePosition),
            15 => Ok(Self::SetMediaInstancePosition),
            other => Err(VlcError::InvalidArg(format!(
                "unknown vlm_query_e value: {other}"
            ))),
        }
    }
}

/// Strongly-typed VLM control request carrying the arguments documented in `enum vlm_query_e`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlmControlRequest {
    GetMedias,
    ClearMedias,
    AddMedia(VlmMedia),
    DelMedia {
        id: i64,
    },
    ChangeMedia(VlmMedia),
    GetMedia {
        id: i64,
    },
    GetMediaId {
        name: String,
    },
    GetMediaInstances {
        id: i64,
    },
    ClearMediaInstances {
        id: i64,
    },
    StartMediaBroadcastInstance {
        id: i64,
        instance_name: Option<String>,
        input_index: usize,
    },
    StopMediaInstance {
        id: i64,
        instance_name: Option<String>,
    },
    PauseMediaInstance {
        id: i64,
        instance_name: Option<String>,
    },
    GetMediaInstanceTime {
        id: i64,
        instance_name: Option<String>,
    },
    SetMediaInstanceTime {
        id: i64,
        instance_name: Option<String>,
        time: VlcTick,
    },
    GetMediaInstancePosition {
        id: i64,
        instance_name: Option<String>,
    },
    SetMediaInstancePosition {
        id: i64,
        instance_name: Option<String>,
        position: f64,
    },
}

impl VlmControlRequest {
    /// Returns the corresponding [`VlmQuery`] discriminant for this request.
    pub const fn query_code(&self) -> VlmQuery {
        match self {
            Self::GetMedias => VlmQuery::GetMedias,
            Self::ClearMedias => VlmQuery::ClearMedias,
            Self::AddMedia(_) => VlmQuery::AddMedia,
            Self::DelMedia { .. } => VlmQuery::DelMedia,
            Self::ChangeMedia(_) => VlmQuery::ChangeMedia,
            Self::GetMedia { .. } => VlmQuery::GetMedia,
            Self::GetMediaId { .. } => VlmQuery::GetMediaId,
            Self::GetMediaInstances { .. } => VlmQuery::GetMediaInstances,
            Self::ClearMediaInstances { .. } => VlmQuery::ClearMediaInstances,
            Self::StartMediaBroadcastInstance { .. } => VlmQuery::StartMediaBroadcastInstance,
            Self::StopMediaInstance { .. } => VlmQuery::StopMediaInstance,
            Self::PauseMediaInstance { .. } => VlmQuery::PauseMediaInstance,
            Self::GetMediaInstanceTime { .. } => VlmQuery::GetMediaInstanceTime,
            Self::SetMediaInstanceTime { .. } => VlmQuery::SetMediaInstanceTime,
            Self::GetMediaInstancePosition { .. } => VlmQuery::GetMediaInstancePosition,
            Self::SetMediaInstancePosition { .. } => VlmQuery::SetMediaInstancePosition,
        }
    }
}

/// Strongly-typed VLM control response matching [`VlmControlRequest`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlmControlResponse {
    Ack,
    Medias(Vec<VlmMedia>),
    Media(VlmMedia),
    MediaId(i64),
    Instances(Vec<VlmMediaInstance>),
    Time(VlcTick),
    Position(f64),
}

/// Hierarchical VLM command response message (`struct vlm_message_t`).
///
/// Upstream invariant documented in `vlc_vlm.h`:
/// - The parent node is `(name_of_the_command, None)` on success, or
///   `(name_of_the_command, Some(error_message))` on error.
/// - If a node has children, it must not have a value (`psz_value == None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmMessage {
    /// Message / node name (`psz_name`).
    pub psz_name: String,
    /// Optional scalar value or error message (`psz_value`).
    pub psz_value: Option<String>,
    /// Child message nodes (`child` / `i_child`).
    pub child: Vec<VlmMessage>,
}

impl VlmMessage {
    /// Create a node with a name and no value (`vlm_MessageSimpleNew`).
    pub fn simple_new(name: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            psz_value: None,
            child: Vec::new(),
        }
    }

    /// Create a node with a name and formatted/string value (`vlm_MessageNew`).
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            psz_value: Some(value.into()),
            child: Vec::new(),
        }
    }

    /// Append a child message (`vlm_MessageAdd`).
    ///
    /// Enforces the upstream `vlc_vlm.h` invariant: a node with children does
    /// not carry a scalar value (`psz_value` is cleared to `None`).
    /// Returns a mutable reference to the newly inserted child.
    pub fn add_child(&mut self, child: VlmMessage) -> &mut VlmMessage {
        self.psz_value = None;
        self.child.push(child);
        self.child
            .last_mut()
            .expect("child was just pushed into VlmMessage::child")
    }

    /// Returns `true` if this root message represents an error (`child.is_empty()` and `psz_value.is_some()`).
    pub fn is_error(&self) -> bool {
        self.child.is_empty() && self.psz_value.is_some()
    }

    /// Look up the first direct child with the given name.
    pub fn find_child(&self, name: &str) -> Option<&VlmMessage> {
        self.child.iter().find(|c| c.psz_name == name)
    }

    fn fmt_indented(&self, f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
        for _ in 0..depth {
            f.write_str("  ")?;
        }
        match &self.psz_value {
            Some(val) => writeln!(f, "{}: {}", self.psz_name, val)?,
            None => writeln!(f, "{}", self.psz_name)?,
        }
        for c in &self.child {
            c.fmt_indented(f, depth + 1)?;
        }
        Ok(())
    }
}

impl fmt::Display for VlmMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_indented(f, 0)
    }
}

/// Create a simple [`VlmMessage`] node with no value (`vlm_MessageSimpleNew`).
pub fn vlm_message_simple_new(name: impl Into<String>) -> VlmMessage {
    VlmMessage::simple_new(name)
}

/// Create a [`VlmMessage`] node with a value (`vlm_MessageNew`).
pub fn vlm_message_new(name: impl Into<String>, value: impl Into<String>) -> VlmMessage {
    VlmMessage::new(name, value)
}

/// Append a child [`VlmMessage`] to `parent` (`vlm_MessageAdd`).
pub fn vlm_message_add(parent: &mut VlmMessage, child: VlmMessage) -> &mut VlmMessage {
    parent.add_child(child)
}

/// Abstract VLM control and command execution interface (`vlm_ExecuteCommand`, `vlm_Control`).
pub trait VlmController {
    /// Execute a textual VLM command and return the resulting [`VlmMessage`] tree (`vlm_ExecuteCommand`).
    fn execute_command(&mut self, command: &str) -> VlcResult<VlmMessage>;

    /// Execute a typed VLM control query (`vlm_Control`).
    fn control(&mut self, request: VlmControlRequest) -> VlcResult<VlmControlResponse>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_init_copy_duplicate_and_clean() {
        let mut src = vlm_media_new();
        assert_eq!(src.id, VLM_MEDIA_INVALID_ID);
        assert!(!src.b_enabled);
        assert!(!src.broadcast.b_loop);

        src.id = 42;
        src.b_enabled = true;
        src.psz_name = Some("Channel1".to_string());
        src.inputs.push("file:///video1.ts".to_string());
        src.inputs.push("file:///video2.ts".to_string());
        src.options.push("sout-keep".to_string());
        src.psz_output = Some("#standard{access=http,mux=ts,dst=:8080}".to_string());
        src.broadcast.b_loop = true;

        let mut dst = vlm_media_new();
        vlm_media_copy(&mut dst, &src);
        assert_eq!(dst, src);

        let dup = vlm_media_duplicate(&src);
        assert_eq!(dup, src);

        vlm_media_clean(&mut dst);
        assert!(dst.psz_name.is_none());
        assert!(dst.inputs.is_empty());
        assert!(dst.options.is_empty());
        assert!(dst.psz_output.is_none());
        // Original src remains untouched.
        assert_eq!(src.inputs.len(), 2);
    }

    #[test]
    fn media_instance_defaults_and_init() {
        let mut inst = vlm_media_instance_new();
        assert!(inst.psz_name.is_none());
        assert_eq!(inst.i_time, 0);
        assert_eq!(inst.i_length, 0);
        assert_eq!(inst.d_position, 0.0);
        assert!(!inst.b_paused);
        assert_eq!(inst.f_rate, 1.0_f32);

        inst.psz_name = Some("default".to_string());
        inst.i_time = vlc_tick_from_sec(10);
        inst.b_paused = true;
        inst.f_rate = 2.0_f32;

        vlm_media_instance_clean(&mut inst);
        assert!(inst.psz_name.is_none());

        vlm_media_instance_init(&mut inst);
        assert_eq!(inst.i_time, 0);
        assert!(!inst.b_paused);
        assert_eq!(inst.f_rate, VLM_INSTANCE_NORMAL_RATE);
    }

    #[test]
    fn message_tree_enforces_children_clear_value_invariant() {
        let mut root = vlm_message_new("show", "temporary error");
        assert!(root.is_error());

        {
            let child = vlm_message_add(&mut root, vlm_message_simple_new("media"));
            vlm_message_add(child, vlm_message_new("type", "broadcast"));
            vlm_message_add(child, vlm_message_new("enabled", "yes"));
        }

        // Adding children clears parent's scalar value per vlc_vlm.h invariant.
        assert!(root.psz_value.is_none());
        assert!(!root.is_error());
        assert_eq!(root.child.len(), 1);
        let media = root.find_child("media").expect("media child exists");
        assert_eq!(
            media.find_child("type").and_then(|m| m.psz_value.as_deref()),
            Some("broadcast")
        );
    }

    #[test]
    fn event_state_and_query_roundtrip() {
        assert_eq!(VlmEventType::try_from(0x100), Ok(VlmEventType::MediaAdded));
        assert_eq!(
            VlmEventType::try_from(0x202),
            Ok(VlmEventType::MediaInstanceState)
        );
        assert!(VlmEventType::try_from(0x999).is_err());

        assert_eq!(VlmState::try_from(2), Ok(VlmState::Playing));
        assert!(VlmState::Playing.is_active());
        assert!(!VlmState::Playing.is_terminal());
        assert!(VlmState::Error.is_terminal());
        assert!(VlmState::try_from(99).is_err());

        assert_eq!(VlmQuery::try_from(0), Ok(VlmQuery::GetMedias));
        assert_eq!(
            VlmQuery::try_from(15),
            Ok(VlmQuery::SetMediaInstancePosition)
        );
        assert!(VlmQuery::try_from(16).is_err());

        let req = VlmControlRequest::SetMediaInstanceTime {
            id: 7,
            instance_name: Some("default".to_string()),
            time: vlc_tick_from_ms(500),
        };
        assert_eq!(req.query_code(), VlmQuery::SetMediaInstanceTime);
    }
}
