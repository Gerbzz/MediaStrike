//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromecast/chromecast_demux.cpp`
//! (with shared interface definitions from `chromecast_common.h`).
//!
//! Copyright (C) 2015-2016 VideoLAN
//! Authors: Steve Lhomme <robux4@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching the upstream VLC module provenance.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "cc_demux";
pub const MODULE_DESCRIPTION: &str = "Chromecast demux wrapper";
pub const MODULE_CAPABILITY: &str = "demux_filter";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "cc_demux";

/// Shared variable name used to look up the active Chromecast renderer handle.
pub const CC_SHARED_VAR_NAME: &str = "cc_sout";

/// Ancestor object variable name incremented/decremented when pause state changes.
pub const CORKS_VAR_NAME: &str = "corks";

/// Upstream `INPUT_TITLE_INTERACTIVE` flag (`0x02`).
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;

/// Upstream `CC_PACE_*` integer status codes.
pub const CC_PACE_ERR: i32 = -2;
pub const CC_PACE_ERR_RETRY: i32 = -1;
pub const CC_PACE_OK: i32 = 0;
pub const CC_PACE_OK_WAIT: i32 = 1;
pub const CC_PACE_OK_ENDED: i32 = 2;

/// Upstream `VLC_DEMUXER_*` integer return codes.
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// Canonical metadata key for title (`vlc_meta_Title`).
pub const VLC_META_TITLE_KEY: &str = "Title";

/// Upstream `vlc_meta_type_t` keys ordered `0..VLC_META_TYPE_COUNT`.
pub const VLC_META_TYPE_KEYS: [&str; 25] = [
    "Title",
    "Artist",
    "Genre",
    "Copyright",
    "Album",
    "TrackNumber",
    "Description",
    "Rating",
    "Date",
    "Setting",
    "URL",
    "Language",
    "NowPlaying",
    "Publisher",
    "EncodedBy",
    "ArtworkURL",
    "TrackID",
    "TrackTotal",
    "Director",
    "Season",
    "Episode",
    "ShowName",
    "Actors",
    "AlbumArtist",
    "DiscNumber",
];

/// Pacing state returned by the Chromecast sout (`CC_PACE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum CcPace {
    Err = CC_PACE_ERR,
    ErrRetry = CC_PACE_ERR_RETRY,
    Ok = CC_PACE_OK,
    OkWait = CC_PACE_OK_WAIT,
    OkEnded = CC_PACE_OK_ENDED,
}

impl TryFrom<i32> for CcPace {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            CC_PACE_ERR => Ok(Self::Err),
            CC_PACE_ERR_RETRY => Ok(Self::ErrRetry),
            CC_PACE_OK => Ok(Self::Ok),
            CC_PACE_OK_WAIT => Ok(Self::OkWait),
            CC_PACE_OK_ENDED => Ok(Self::OkEnded),
            _ => Err(VlcError::InvalidArg(format!("unknown CcPace code: {value}"))),
        }
    }
}

/// Demuxer iteration outcome (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = VLC_DEMUXER_EGENERIC,
    Eof = VLC_DEMUXER_EOF,
    Success = VLC_DEMUXER_SUCCESS,
}

impl TryFrom<i32> for DemuxStatus {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            VLC_DEMUXER_EGENERIC => Ok(Self::Error),
            VLC_DEMUXER_EOF => Ok(Self::Eof),
            VLC_DEMUXER_SUCCESS => Ok(Self::Success),
            _ => Err(VlcError::InvalidArg(format!("unknown DemuxStatus code: {value}"))),
        }
    }
}

/// Event kinds dispatched to the Chromecast sout (`enum cc_input_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CcInputEventKind {
    Eof,
    Retry,
}

/// Event payload dispatched with `CcInputEventKind` (`union cc_input_arg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CcInputArg {
    pub eof: bool,
}

/// Callback invoked by the Chromecast renderer when playback pause state changes.
pub type PausedChangedCallback = Box<dyn FnMut(bool) + Send>;

/// Minimal representation of VLC's `input_item_t` metadata and item name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub name: Option<String>,
    pub meta: VlcMeta,
}

/// Minimal representation of VLC's `input_title_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
}

/// Result payload for `DEMUX_GET_TITLE_INFO`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleInfo {
    pub titles: Vec<InputTitle>,
    pub title_offset: i32,
    pub chapter_offset: i32,
}

/// Control queries handled or forwarded by the Chromecast demux filter (`DEMUX_*`).
#[derive(Debug)]
pub enum DemuxControl<'a> {
    GetPosition(&'a mut f64),
    GetTime(&'a mut VlcTick),
    GetLength(&'a mut VlcTick),
    CanSeek(&'a mut bool),
    SetPosition { pos: f64, precise: bool },
    SetTime { time: VlcTick, precise: bool },
    SetPauseState(bool),
    SetEs(i32),
    SetEsList(&'a [i32]),
    FilterEnable,
    FilterDisable,
    GetMeta(&'a mut VlcMeta),
    GetTitle(&'a mut i32),
    GetTitleInfo(&'a mut TitleInfo),
    SetTitle(i32),
    Other(i32),
}

/// Elementary stream output control surface (`es_out_Control` subset).
pub trait EsOutControl {
    fn reset_pcr(&mut self) -> VlcResult<()>;
    fn drain(&mut self) -> VlcResult<()>;
    fn is_empty(&mut self) -> VlcResult<bool>;
}

/// Chromecast sout renderer interface (`chromecast_common` in `chromecast_common.h`).
pub trait ChromecastRenderer {
    fn set_demux_enabled(
        &mut self,
        enabled: bool,
        on_paused_changed: Option<PausedChangedCallback>,
    );
    fn get_time(&mut self) -> VlcTick;
    fn pace(&mut self) -> CcPace;
    fn send_input_event(&mut self, event: CcInputEventKind, arg: CcInputArg);
    fn set_pause_state(&mut self, paused: bool);
    fn set_meta(&mut self, meta: Option<VlcMeta>);
    fn set_input_length(&mut self, length: VlcTick);
}

/// Upstream wrapped demuxer interface (`p_demux->s`).
pub trait UpstreamDemux {
    type Renderer: ChromecastRenderer;
    type EsOut: EsOutControl;

    fn input_item(&self) -> Option<&InputItem>;
    fn es_out(&mut self) -> &mut Self::EsOut;
    fn demux(&mut self) -> DemuxStatus;
    fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()>;
    fn inherit_renderer(&mut self, var_name: &str) -> Option<Self::Renderer>;
    fn paused_changed_callback(&self) -> Option<PausedChangedCallback>;
}

/// Object node in a VLC object parent chain (`vlc_object_t`) supporting `"corks"` updates.
#[derive(Debug, Default)]
pub struct VlcObjectNode {
    pub vars: HashMap<String, VlcValue>,
    pub parent: Option<Arc<Mutex<VlcObjectNode>>>,
}

impl VlcObjectNode {
    pub fn new(parent: Option<Arc<Mutex<VlcObjectNode>>>) -> Self {
        Self {
            vars: HashMap::new(),
            parent,
        }
    }

    pub fn with_corks(initial_corks: i64, parent: Option<Arc<Mutex<VlcObjectNode>>>) -> Self {
        let mut vars = HashMap::new();
        vars.insert(CORKS_VAR_NAME.to_string(), VlcValue::Int(initial_corks));
        Self { vars, parent }
    }
}

/// Walks the ancestor chain starting at `start` to find the first object owning
/// the `"corks"` integer variable, then increments (`paused == true`) or
/// decrements (`paused == false`) it. Mirrors `on_paused_changed_cb`.
pub fn on_paused_changed_cb(start: Option<&Arc<Mutex<VlcObjectNode>>>, paused: bool) -> bool {
    let mut current = start.cloned();
    while let Some(node_arc) = current {
        let next = {
            let Ok(mut node) = node_arc.lock() else {
                return false;
            };
            if let Some(VlcValue::Int(corks)) = node.vars.get_mut(CORKS_VAR_NAME) {
                *corks = if paused {
                    corks.saturating_add(1)
                } else {
                    corks.saturating_sub(1)
                };
                return true;
            }
            node.parent.clone()
        };
        current = next;
    }
    false
}

/// Chromecast demux filter state machine (`struct demux_cc`).
pub struct DemuxCc<D: UpstreamDemux> {
    demux: D,
    renderer: Option<D::Renderer>,
    length: VlcTick,
    can_seek: bool,
    enabled: bool,
    demux_eof: bool,
    start_pos: f64,
    last_pos: f64,
    start_time: VlcTick,
    last_time: VlcTick,
}

impl<D: UpstreamDemux> DemuxCc<D> {
    /// Constructs and initializes a Chromecast demux filter around `demux` and `renderer`.
    pub fn new(demux: D, renderer: D::Renderer) -> Self {
        let mut this = Self {
            demux,
            renderer: Some(renderer),
            length: -1,
            can_seek: false,
            enabled: true,
            demux_eof: false,
            start_pos: -1.0,
            last_pos: -1.0,
            start_time: -1,
            last_time: -1,
        };
        this.init();
        this
    }

    /// Initializes renderer metadata, length, seek capability, interactive title
    /// selection, PCR reset, and paused-change callback registration.
    pub fn init(&mut self) {
        self.reset_demux_eof();

        let mut meta = VlcMeta::new();
        if let Some(item) = self.demux.input_item() {
            // Favor Meta from the input item since it is pre-processed by the meta fetcher.
            for key in VLC_META_TYPE_KEYS {
                if let Some(val) = item.meta.get(key) {
                    meta.set(key, val);
                }
            }
            for (k, v) in &item.meta.fields {
                if meta.get(k).is_none() {
                    meta.set(k.as_str(), v.as_str());
                }
            }
            if meta.get(VLC_META_TITLE_KEY).is_none()
                && let Some(name) = item.name.as_deref()
            {
                meta.set(VLC_META_TITLE_KEY, name);
            }
            if let Some(renderer) = self.renderer.as_mut() {
                renderer.set_meta(Some(meta));
            }
        } else if self.demux.control(DemuxControl::GetMeta(&mut meta)).is_ok()
            && let Some(renderer) = self.renderer.as_mut()
        {
            renderer.set_meta(Some(meta));
        }

        let mut can_seek = false;
        if self.demux.control(DemuxControl::CanSeek(&mut can_seek)).is_err() {
            can_seek = false;
        }
        self.can_seek = can_seek;

        let mut length: VlcTick = -1;
        if self.demux.control(DemuxControl::GetLength(&mut length)).is_err() {
            length = -1;
        }
        self.length = length;
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_input_length(self.length);
        }

        let mut current_title: i32 = 0;
        if self.demux.control(DemuxControl::GetTitle(&mut current_title)).is_ok() {
            let mut title_info = TitleInfo::default();
            if self
                .demux
                .control(DemuxControl::GetTitleInfo(&mut title_info))
                .is_ok()
            {
                let mut longest_duration: VlcTick = 0;
                let mut longest_title: i32 = 0;
                let mut is_interactive = false;
                for (i, title) in title_info.titles.iter().enumerate() {
                    if title.length > longest_duration {
                        longest_duration = title.length;
                        longest_title = i as i32;
                    }
                    if current_title == i as i32 && (title.flags & INPUT_TITLE_INTERACTIVE) != 0 {
                        is_interactive = true;
                    }
                }
                if is_interactive {
                    let _ = self.demux.control(DemuxControl::SetTitle(longest_title));
                }
            }
        }

        let _ = self.demux.es_out().reset_pcr();

        let cb = self.demux.paused_changed_callback();
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_demux_enabled(true, cb);
        }

        self.reset_times();
    }

    /// Detaches state from the active Chromecast renderer.
    pub fn deinit(&mut self) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_meta(None);
            renderer.set_input_length(VLC_TICK_INVALID);
            renderer.set_demux_enabled(false, None);
        }
    }

    /// Resets tracked start and last-known timestamps and positions.
    pub fn reset_times(&mut self) {
        self.start_time = -1;
        self.last_time = -1;
        self.start_pos = -1.0;
        self.last_pos = -1.0;
    }

    /// Captures the initial demuxer timestamp and normalized position.
    pub fn init_times(&mut self) {
        let mut start_time: VlcTick = -1;
        if self.demux.control(DemuxControl::GetTime(&mut start_time)).is_err() {
            start_time = -1;
        }
        self.start_time = start_time;

        let mut start_pos: f64 = -1.0;
        if self
            .demux
            .control(DemuxControl::GetPosition(&mut start_pos))
            .is_err()
        {
            start_pos = -1.0;
        }
        self.start_pos = start_pos;

        self.last_time = self.start_time;
        self.last_pos = self.start_pos;
    }

    /// Clears the local demux EOF flag and notifies the renderer (`CC_INPUT_EVENT_EOF(false)`).
    pub fn reset_demux_eof(&mut self) {
        self.demux_eof = false;
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.send_input_event(CcInputEventKind::Eof, CcInputArg { eof: false });
        }
    }

    /// Forwards pause state updates to the Chromecast renderer.
    pub fn set_pause_state(&mut self, paused: bool) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_pause_state(paused);
        }
    }

    /// Queries the playback elapsed time reported by the Chromecast renderer.
    pub fn get_cc_time(&mut self) -> VlcTick {
        self.renderer
            .as_mut()
            .map_or(VLC_TICK_INVALID, |r| r.get_time())
    }

    /// Returns the combined playback timestamp (`start_time + cc_time`), or `-1` if uninitialized.
    pub fn get_time(&mut self) -> VlcTick {
        if self.start_time < 0 {
            return -1;
        }

        let mut time = self.start_time;
        let cc_time = self.get_cc_time();
        if cc_time != VLC_TICK_INVALID {
            time = time.saturating_add(cc_time);
        }
        self.last_time = time;
        time
    }

    /// Returns the normalized playback position `[0.0, 1.0]` computed from `cc_time / length + start_pos`,
    /// or `-1.0` when unavailable.
    pub fn get_position(&mut self) -> f64 {
        if self.length > 0 && self.start_pos >= 0.0 {
            let cc_time = self.get_cc_time();
            self.last_pos = (cc_time as f64 / self.length as f64) + self.start_pos;
            self.last_pos
        } else {
            -1.0
        }
    }

    /// Resets PCR and seeks the upstream demuxer back to `(time, pos)` if seekable.
    pub fn seek_back(&mut self, time: VlcTick, pos: f64) {
        let _ = self.demux.es_out().reset_pcr();

        if self.can_seek {
            let mut seek_ok = false;
            if time >= 0 {
                seek_ok = self
                    .demux
                    .control(DemuxControl::SetTime {
                        time,
                        precise: false,
                    })
                    .is_ok();
            }

            if !seek_ok && pos >= 0.0 {
                let _ = self.demux.control(DemuxControl::SetPosition {
                    pos,
                    precise: false,
                });
            }
        }
    }

    /// Executes one paced demux cycle (`demux_cc::Demux`).
    pub fn demux(&mut self) -> DemuxStatus {
        if !self.enabled {
            return self.demux.demux();
        }

        // The CC sout is not pacing, so we pace here.
        let Some(pace) = self.renderer.as_mut().map(|r| r.pace()) else {
            return DemuxStatus::Error;
        };

        match pace {
            CcPace::Err => return DemuxStatus::Error,
            CcPace::ErrRetry => {
                // Seek back to started position.
                self.seek_back(self.start_time, self.start_pos);
                self.reset_demux_eof();
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.send_input_event(CcInputEventKind::Retry, CcInputArg { eof: false });
                }
            }
            CcPace::OkWait => {
                // Yield: return to let the input thread handle controls.
                return DemuxStatus::Success;
            }
            CcPace::Ok | CcPace::OkEnded => {}
        }

        let mut ret = DemuxStatus::Success;
        if !self.demux_eof {
            ret = self.demux.demux();
            if ret != DemuxStatus::Error && (self.start_time < 0 || self.start_pos < 0.0) {
                self.init_times();
            }
            if ret == DemuxStatus::Eof {
                self.demux_eof = true;
            }
        }

        if self.demux_eof {
            // Signal EOF to the sout when the es_out is empty (DecoderThread fifos drained).
            let mut is_empty = true;
            if self.demux.es_out().drain().is_ok()
                && let Ok(empty) = self.demux.es_out().is_empty()
            {
                is_empty = empty;
            }
            if is_empty && let Some(renderer) = self.renderer.as_mut() {
                renderer.send_input_event(CcInputEventKind::Eof, CcInputArg { eof: true });
            }

            // Don't return EOF until Chromecast reaches EOF so seek/track/error controls remain active.
            ret = if pace == CcPace::Ok {
                DemuxStatus::Success
            } else {
                DemuxStatus::Eof
            };
        }

        ret
    }

    /// Handles or forwards demux control queries (`demux_cc::Control`).
    pub fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()> {
        if !self.enabled && !matches!(query, DemuxControl::FilterEnable) {
            return self.demux.control(query);
        }

        match query {
            DemuxControl::GetPosition(out_pos) => {
                let pos = self.get_position();
                if pos >= 0.0 {
                    *out_pos = pos;
                    Ok(())
                } else {
                    Err(VlcError::Generic("chromecast position unavailable".into()))
                }
            }
            DemuxControl::GetTime(out_time) => {
                let time = self.get_time();
                if time >= 0 {
                    *out_time = time;
                    Ok(())
                } else {
                    Err(VlcError::Generic("chromecast time unavailable".into()))
                }
            }
            DemuxControl::GetLength(out_len) => {
                let res = self.demux.control(DemuxControl::GetLength(out_len));
                if res.is_ok() {
                    self.length = *out_len;
                }
                res
            }
            DemuxControl::CanSeek(out_can_seek) => {
                let res = self.demux.control(DemuxControl::CanSeek(out_can_seek));
                if res.is_ok() {
                    self.can_seek = *out_can_seek;
                }
                res
            }
            DemuxControl::SetPosition { pos, .. } => {
                // Force imprecise seek.
                self.demux
                    .control(DemuxControl::SetPosition { pos, precise: false })?;
                self.reset_times();
                self.reset_demux_eof();
                Ok(())
            }
            DemuxControl::SetTime { time, .. } => {
                // Force imprecise seek.
                self.demux
                    .control(DemuxControl::SetTime { time, precise: false })?;
                self.reset_times();
                self.reset_demux_eof();
                Ok(())
            }
            DemuxControl::SetPauseState(paused) => {
                self.set_pause_state(paused);
                self.demux.control(DemuxControl::SetPauseState(paused))
            }
            DemuxControl::SetEs(es_id) => {
                // Seek back to the last known pos when changing tracks so sout streams flush
                // and Chromecast buffers clear immediately.
                self.seek_back(self.last_time, self.last_pos);
                self.reset_times();
                self.reset_demux_eof();
                self.demux.control(DemuxControl::SetEs(es_id))
            }
            DemuxControl::SetEsList(es_ids) => {
                self.seek_back(self.last_time, self.last_pos);
                self.reset_times();
                self.reset_demux_eof();
                self.demux.control(DemuxControl::SetEsList(es_ids))
            }
            DemuxControl::FilterEnable => {
                let renderer = self
                    .demux
                    .inherit_renderer(CC_SHARED_VAR_NAME)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("missing Chromecast renderer on FilterEnable".into())
                    })?;
                self.renderer = Some(renderer);
                self.enabled = true;
                self.init();
                Ok(())
            }
            DemuxControl::FilterDisable => {
                self.deinit();
                // Seek back to last known position rather than resuming far ahead in the buffer.
                self.seek_back(self.last_time, self.last_pos);
                self.enabled = false;
                self.renderer = None;
                Ok(())
            }
            other => self.demux.control(other),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn is_demux_eof(&self) -> bool {
        self.demux_eof
    }

    pub fn can_seek(&self) -> bool {
        self.can_seek
    }

    pub fn length(&self) -> VlcTick {
        self.length
    }

    pub fn start_time(&self) -> VlcTick {
        self.start_time
    }

    pub fn last_time(&self) -> VlcTick {
        self.last_time
    }

    pub fn start_pos(&self) -> f64 {
        self.start_pos
    }

    pub fn last_pos(&self) -> f64 {
        self.last_pos
    }

    pub fn renderer(&self) -> Option<&D::Renderer> {
        self.renderer.as_ref()
    }

    pub fn renderer_mut(&mut self) -> Option<&mut D::Renderer> {
        self.renderer.as_mut()
    }

    pub fn demuxer(&self) -> &D {
        &self.demux
    }

    pub fn demuxer_mut(&mut self) -> &mut D {
        &mut self.demux
    }
}

impl<D: UpstreamDemux> Drop for DemuxCc<D> {
    fn drop(&mut self) {
        if self.renderer.is_some() {
            self.deinit();
        }
    }
}

/// Module entry point mirroring `Open(vlc_object_t *)`.
pub fn open<D: UpstreamDemux>(mut demux: D) -> VlcResult<DemuxCc<D>> {
    let Some(renderer) = demux.inherit_renderer(CC_SHARED_VAR_NAME) else {
        return Err(VlcError::InvalidArg(
            "using Chromecast demuxer with no sout".into(),
        ));
    };
    Ok(DemuxCc::new(demux, renderer))
}

/// Module teardown entry point mirroring `Close(vlc_object_t *)`.
pub fn close<D: UpstreamDemux>(demux_cc: DemuxCc<D>) {
    drop(demux_cc);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct MockRendererState {
        demux_enabled: bool,
        events: Vec<(CcInputEventKind, CcInputArg)>,
        paused_states: Vec<bool>,
        meta_history: Vec<Option<VlcMeta>>,
        input_lengths: Vec<VlcTick>,
        cc_time: VlcTick,
        pace_queue: VecDeque<CcPace>,
        default_pace: Option<CcPace>,
        paused_cb: Option<PausedChangedCallback>,
    }

    impl std::fmt::Debug for MockRendererState {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("MockRendererState")
                .field("demux_enabled", &self.demux_enabled)
                .field("events", &self.events)
                .field("paused_states", &self.paused_states)
                .field("meta_history", &self.meta_history)
                .field("input_lengths", &self.input_lengths)
                .field("cc_time", &self.cc_time)
                .field("pace_queue", &self.pace_queue)
                .field("default_pace", &self.default_pace)
                .field("paused_cb", &self.paused_cb.as_ref().map(|_| "<callback>"))
                .finish()
        }
    }

    #[derive(Clone)]
    struct MockRenderer(Arc<Mutex<MockRendererState>>);

    impl MockRenderer {
        fn new(cc_time: VlcTick) -> Self {
            Self(Arc::new(Mutex::new(MockRendererState {
                cc_time,
                default_pace: Some(CcPace::Ok),
                ..Default::default()
            })))
        }
    }

    impl ChromecastRenderer for MockRenderer {
        fn set_demux_enabled(
            &mut self,
            enabled: bool,
            on_paused_changed: Option<PausedChangedCallback>,
        ) {
            let mut st = self.0.lock().unwrap();
            st.demux_enabled = enabled;
            st.paused_cb = on_paused_changed;
        }

        fn get_time(&mut self) -> VlcTick {
            self.0.lock().unwrap().cc_time
        }

        fn pace(&mut self) -> CcPace {
            let mut st = self.0.lock().unwrap();
            st.pace_queue
                .pop_front()
                .or(st.default_pace)
                .unwrap_or(CcPace::Ok)
        }

        fn send_input_event(&mut self, event: CcInputEventKind, arg: CcInputArg) {
            self.0.lock().unwrap().events.push((event, arg));
        }

        fn set_pause_state(&mut self, paused: bool) {
            self.0.lock().unwrap().paused_states.push(paused);
        }

        fn set_meta(&mut self, meta: Option<VlcMeta>) {
            self.0.lock().unwrap().meta_history.push(meta);
        }

        fn set_input_length(&mut self, length: VlcTick) {
            self.0.lock().unwrap().input_lengths.push(length);
        }
    }

    #[derive(Debug, Default)]
    struct MockEsOut {
        pcr_resets: usize,
        drains: usize,
        empty: bool,
    }

    impl EsOutControl for MockEsOut {
        fn reset_pcr(&mut self) -> VlcResult<()> {
            self.pcr_resets += 1;
            Ok(())
        }

        fn drain(&mut self) -> VlcResult<()> {
            self.drains += 1;
            Ok(())
        }

        fn is_empty(&mut self) -> VlcResult<bool> {
            Ok(self.empty)
        }
    }

    struct MockDemux {
        item: Option<InputItem>,
        es_out: MockEsOut,
        renderer: Option<MockRenderer>,
        demux_queue: VecDeque<DemuxStatus>,
        can_seek: bool,
        length: VlcTick,
        time: VlcTick,
        pos: f64,
        current_title: i32,
        titles: Vec<InputTitle>,
        set_title_calls: Vec<i32>,
        set_time_calls: Vec<(VlcTick, bool)>,
        set_pos_calls: Vec<(f64, bool)>,
        corks_leaf: Option<Arc<Mutex<VlcObjectNode>>>,
    }

    impl Default for MockDemux {
        fn default() -> Self {
            Self {
                item: None,
                es_out: MockEsOut {
                    pcr_resets: 0,
                    drains: 0,
                    empty: true,
                },
                renderer: None,
                demux_queue: VecDeque::new(),
                can_seek: true,
                length: vlc_tick_from_sec(100),
                time: vlc_tick_from_sec(10),
                pos: 0.1,
                current_title: 0,
                titles: Vec::new(),
                set_title_calls: Vec::new(),
                set_time_calls: Vec::new(),
                set_pos_calls: Vec::new(),
                corks_leaf: None,
            }
        }
    }

    impl UpstreamDemux for MockDemux {
        type Renderer = MockRenderer;
        type EsOut = MockEsOut;

        fn input_item(&self) -> Option<&InputItem> {
            self.item.as_ref()
        }

        fn es_out(&mut self) -> &mut Self::EsOut {
            &mut self.es_out
        }

        fn demux(&mut self) -> DemuxStatus {
            self.demux_queue.pop_front().unwrap_or(DemuxStatus::Success)
        }

        fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()> {
            match query {
                DemuxControl::CanSeek(out) => {
                    *out = self.can_seek;
                    Ok(())
                }
                DemuxControl::GetLength(out) => {
                    *out = self.length;
                    Ok(())
                }
                DemuxControl::GetTime(out) => {
                    *out = self.time;
                    Ok(())
                }
                DemuxControl::GetPosition(out) => {
                    *out = self.pos;
                    Ok(())
                }
                DemuxControl::SetTime { time, precise } => {
                    self.set_time_calls.push((time, precise));
                    self.time = time;
                    Ok(())
                }
                DemuxControl::SetPosition { pos, precise } => {
                    self.set_pos_calls.push((pos, precise));
                    self.pos = pos;
                    Ok(())
                }
                DemuxControl::GetTitle(out) => {
                    *out = self.current_title;
                    Ok(())
                }
                DemuxControl::GetTitleInfo(out) => {
                    out.titles = self.titles.clone();
                    Ok(())
                }
                DemuxControl::SetTitle(idx) => {
                    self.set_title_calls.push(idx);
                    self.current_title = idx;
                    Ok(())
                }
                DemuxControl::SetPauseState(_)
                | DemuxControl::SetEs(_)
                | DemuxControl::SetEsList(_)
                | DemuxControl::Other(_) => Ok(()),
                DemuxControl::GetMeta(_) => Err(VlcError::NotFound("no meta".into())),
                DemuxControl::FilterEnable | DemuxControl::FilterDisable => Ok(()),
            }
        }

        fn inherit_renderer(&mut self, var_name: &str) -> Option<Self::Renderer> {
            if var_name == CC_SHARED_VAR_NAME {
                self.renderer.clone()
            } else {
                None
            }
        }

        fn paused_changed_callback(&self) -> Option<PausedChangedCallback> {
            let leaf = self.corks_leaf.clone()?;
            Some(Box::new(move |paused| {
                on_paused_changed_cb(Some(&leaf), paused);
            }))
        }
    }

    #[test]
    fn open_requires_renderer_and_init_selects_longest_non_interactive_title() {
        let no_renderer = MockDemux::default();
        assert!(matches!(open(no_renderer), Err(VlcError::InvalidArg(_))));

        let renderer = MockRenderer::new(vlc_tick_from_sec(5));
        let mut item = InputItem {
            name: Some("Fallback Title".into()),
            meta: VlcMeta::new(),
        };
        item.meta.set("Artist", "VideoLAN");

        let mut demux = MockDemux {
            item: Some(item),
            renderer: Some(renderer.clone()),
            current_title: 0,
            titles: vec![
                InputTitle {
                    name: Some("Menu".into()),
                    length: vlc_tick_from_sec(2),
                    flags: INPUT_TITLE_INTERACTIVE,
                },
                InputTitle {
                    name: Some("Feature".into()),
                    length: vlc_tick_from_sec(120),
                    flags: 0,
                },
            ],
            ..Default::default()
        };
        demux.length = vlc_tick_from_sec(120);

        let cc = open(demux).unwrap();
        assert_eq!(cc.demuxer().set_title_calls, vec![1]);
        assert_eq!(cc.demuxer().es_out.pcr_resets, 1);

        let st = renderer.0.lock().unwrap();
        assert!(st.demux_enabled);
        let meta = st.meta_history[0].as_ref().unwrap();
        assert_eq!(meta.get(VLC_META_TITLE_KEY), Some("Fallback Title"));
        assert_eq!(meta.get("Artist"), Some("VideoLAN"));
        assert_eq!(st.input_lengths, vec![vlc_tick_from_sec(120)]);
        drop(st);

        close(cc);
        let st = renderer.0.lock().unwrap();
        assert!(!st.demux_enabled);
        assert_eq!(st.meta_history.last().unwrap(), &None);
        assert_eq!(*st.input_lengths.last().unwrap(), VLC_TICK_INVALID);
    }

    #[test]
    fn time_position_and_eof_pacing_behave_as_upstream() {
        let renderer = MockRenderer::new(vlc_tick_from_sec(5));
        let mut demux = MockDemux {
            renderer: Some(renderer.clone()),
            length: vlc_tick_from_sec(100),
            time: vlc_tick_from_sec(20),
            pos: 0.20,
            ..Default::default()
        };
        demux.demux_queue.push_back(DemuxStatus::Success);
        demux.demux_queue.push_back(DemuxStatus::Eof);

        let mut cc = open(demux).unwrap();

        // First demux initializes start_time (20s) and start_pos (0.20).
        assert_eq!(cc.demux(), DemuxStatus::Success);
        let mut reported_time = 0;
        cc.control(DemuxControl::GetTime(&mut reported_time)).unwrap();
        assert_eq!(reported_time, vlc_tick_from_sec(25));

        let mut reported_pos = 0.0;
        cc.control(DemuxControl::GetPosition(&mut reported_pos)).unwrap();
        assert!((reported_pos - 0.25).abs() < 1e-9);

        // Upstream hits EOF while CC_PACE_OK is active: demux_eof is set, EOF event
        // is emitted (es_out is empty), but Demux() suppresses EOF until CC_PACE_OK_ENDED.
        assert_eq!(cc.demux(), DemuxStatus::Success);
        assert!(cc.is_demux_eof());

        renderer.0.lock().unwrap().pace_queue.push_back(CcPace::OkEnded);
        assert_eq!(cc.demux(), DemuxStatus::Eof);

        let events = &renderer.0.lock().unwrap().events;
        assert!(events.contains(&(CcInputEventKind::Eof, CcInputArg { eof: false })));
        assert!(events.contains(&(CcInputEventKind::Eof, CcInputArg { eof: true })));
    }

    #[test]
    fn pace_err_retry_and_filter_disable_seek_back_and_restore_state() {
        let renderer = MockRenderer::new(vlc_tick_from_sec(4));
        let mut demux = MockDemux {
            renderer: Some(renderer.clone()),
            length: vlc_tick_from_sec(100),
            time: vlc_tick_from_sec(30),
            pos: 0.30,
            ..Default::default()
        };
        demux.demux_queue.push_back(DemuxStatus::Success);
        demux.demux_queue.push_back(DemuxStatus::Success);

        let mut cc = open(demux).unwrap();
        assert_eq!(cc.demux(), DemuxStatus::Success);
        assert_eq!(cc.get_time(), vlc_tick_from_sec(34));

        // Simulate CC_PACE_ERR_RETRY: seeks back to start_time (30s) with imprecise seek
        // and emits CC_INPUT_EVENT_RETRY.
        renderer.0.lock().unwrap().pace_queue.push_back(CcPace::ErrRetry);
        assert_eq!(cc.demux(), DemuxStatus::Success);
        assert_eq!(cc.demuxer().set_time_calls, vec![(vlc_tick_from_sec(30), false)]);
        assert!(
            renderer
                .0
                .lock()
                .unwrap()
                .events
                .contains(&(CcInputEventKind::Retry, CcInputArg { eof: false }))
        );

        // Disable filter: deinit and seek back to last_time (34s).
        cc.control(DemuxControl::FilterDisable).unwrap();
        assert!(!cc.is_enabled());
        assert!(cc.renderer().is_none());
        assert_eq!(
            *cc.demuxer().set_time_calls.last().unwrap(),
            (vlc_tick_from_sec(34), false)
        );

        // Re-enable filter: re-acquires renderer and resets start_time.
        cc.control(DemuxControl::FilterEnable).unwrap();
        assert!(cc.is_enabled());
        assert!(cc.renderer().is_some());
        assert_eq!(cc.start_time(), -1);
    }

    #[test]
    fn paused_changed_cb_walks_parent_chain_and_updates_corks() {
        let root = Arc::new(Mutex::new(VlcObjectNode::with_corks(1, None)));
        let mid = Arc::new(Mutex::new(VlcObjectNode::new(Some(root.clone()))));
        let leaf = Arc::new(Mutex::new(VlcObjectNode::new(Some(mid))));

        assert!(on_paused_changed_cb(Some(&leaf), true));
        assert_eq!(root.lock().unwrap().vars.get(CORKS_VAR_NAME), Some(&VlcValue::Int(2)));

        assert!(on_paused_changed_cb(Some(&leaf), false));
        assert_eq!(root.lock().unwrap().vars.get(CORKS_VAR_NAME), Some(&VlcValue::Int(1)));

        let orphan = Arc::new(Mutex::new(VlcObjectNode::new(None)));
        assert!(!on_paused_changed_cb(Some(&orphan), true));
    }
}
