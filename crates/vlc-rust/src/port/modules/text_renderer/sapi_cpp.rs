//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/sapi.cpp`.
//!
//! Upstream source: `modules/text_renderer/sapi.cpp` — Simple text-to-speech
//! renderer for Windows based on Microsoft SAPI (`ISpVoice`).
//! Upstream provenance: MIT (2015 Moti Zilberman, 2023 Videolabs) within
//! `videolan/vlc` (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Upstream module description (`N_("Speech synthesis for Windows")`).
pub const MODULE_DESCRIPTION: &str = "Speech synthesis for Windows";
/// Upstream module subcategory (`SUBCAT_VIDEO_SUBPIC`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_SUBPIC";
/// Upstream module capability (`set_callback_text_renderer(Create, 0)`).
pub const MODULE_CAPABILITY: &str = "text renderer";
/// Upstream module priority (`0`).
pub const MODULE_PRIORITY: i32 = 0;

/// Configuration variable name for selecting a SAPI voice (`add_integer("sapi-voice", ...)`).
pub const CFG_SAPI_VOICE: &str = "sapi-voice";
/// Default value for `"sapi-voice"` (`-1` means use the system default voice).
pub const DEFAULT_SAPI_VOICE: i64 = -1;
/// Configuration label (`"Voice Index"`).
pub const CFG_SAPI_VOICE_TEXT: &str = "Voice Index";

/// SAPI registry category path (`SPCAT_VOICES`).
pub const SPCAT_VOICES: &str = "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech\\Voices";

/// Win32 COM initialization flag (`COINIT_MULTITHREADED`).
pub const COINIT_MULTITHREADED: u32 = 0x0;
/// Win32 COM initialization flag (`COINIT_DISABLE_OLE1DDE`).
pub const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

/// SAPI speak flag (`SPF_ASYNC`): asynchronous speech playback.
pub const SPF_ASYNC: u32 = 1 << 0;

/// Windows GUID representation matching `DEFINE_GUID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `CLSID_SpObjectTokenCategory` defined in upstream `sapi.cpp`:
/// `{A910187F-0C7A-45AC-92CC-59EDAFB77B53}`.
pub const CLSID_SP_OBJECT_TOKEN_CATEGORY: Guid = Guid {
    data1: 0xa910_187f,
    data2: 0x0c7a,
    data3: 0x45ac,
    data4: [0x92, 0xcc, 0x59, 0xed, 0xaf, 0xb7, 0x7b, 0x53],
};

/// Command sent from VLC's `RenderText`/`Destroy` thread to the dedicated MTA thread.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterCommand {
    /// Render (speak) all eligible segments in the provided region (`CMD_RENDER_TEXT`).
    RenderText,
    /// Terminate the MTA worker loop (`CMD_EXIT`).
    Exit,
}

/// Log severity matching VLC `msg_Dbg` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Diagnostic log entry emitted by the SAPI text renderer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Linked text segment (`text_segment_t`) inside a subpicture region.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextSegment {
    pub text: Option<String>,
    pub next: Option<Box<TextSegment>>,
}

impl TextSegment {
    /// Creates a single text segment node.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            next: None,
        }
    }

    /// Creates a linked list of segments from an iterator of optional strings.
    pub fn from_iter<I, S>(items: I) -> Option<Self>
    where
        I: IntoIterator<Item = Option<S>>,
        S: Into<String>,
    {
        let mut collected: Vec<Option<String>> =
            items.into_iter().map(|s| s.map(Into::into)).collect();
        let mut head: Option<TextSegment> = None;
        while let Some(text) = collected.pop() {
            head = Some(TextSegment {
                text,
                next: head.map(Box::new),
            });
        }
        head
    }

    /// Iterates sequentially across `self` and its `next` chain.
    pub fn iter(&self) -> TextSegmentIter<'_> {
        TextSegmentIter {
            current: Some(self),
        }
    }
}

/// Iterator over linked `TextSegment` nodes.
pub struct TextSegmentIter<'a> {
    current: Option<&'a TextSegment>,
}

impl<'a> Iterator for TextSegmentIter<'a> {
    type Item = &'a TextSegment;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.current?;
        self.current = node.next.as_deref();
        Some(node)
    }
}

/// Subpicture region (`subpicture_region_t`) passed to `RenderText`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SubpictureRegion {
    pub text: Option<TextSegment>,
    pub chroma: Option<VlcFourcc>,
}

/// SAPI voice token (`ISpObjectToken`) returned by voice enumeration (`IEnumSpObjectTokens`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpObjectToken {
    pub index: usize,
    pub id: String,
    pub name: String,
}

/// Pure-Rust counting semaphore mirroring `vlc::threads::semaphore`.
#[derive(Debug)]
pub struct Semaphore {
    count: Mutex<usize>,
    cv: Condvar,
}

impl Semaphore {
    /// Creates a semaphore initialized to `initial` permits.
    pub fn new(initial: usize) -> Self {
        Self {
            count: Mutex::new(initial),
            cv: Condvar::new(),
        }
    }

    /// Releases one permit (`post()`).
    pub fn post(&self) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard += 1;
        self.cv.notify_one();
    }

    /// Blocks until a permit is available and consumes it (`wait()`).
    pub fn wait(&self) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *guard == 0 {
            guard = self.cv.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        *guard -= 1;
    }
}

/// Abstraction over a SAPI `ISpVoice` instance.
pub trait SpVoice: Send {
    /// Binds the voice output to the given token (`cpVoice->SetVoice`).
    fn set_voice(&mut self, token: &SpObjectToken) -> VlcResult<()>;

    /// Speaks a NUL-terminated UTF-16 string (`cpVoice->Speak(wideText, flags, NULL)`).
    fn speak(&mut self, wide_utf16_nul: &[u16], flags: u32) -> VlcResult<()>;
}

/// Abstraction over Windows COM MTA initialization and SAPI voice discovery.
pub trait ComRuntime: Send + Sync {
    /// Initializes COM on the current thread (`CoInitializeEx(NULL, flags)`).
    fn co_initialize_ex(&self, flags: u32) -> VlcResult<()>;

    /// Uninitializes COM on the current thread (`CoUninitialize()`).
    fn co_uninitialize(&self);

    /// Creates a new `ISpVoice` instance (`CoCreateInstance(SpVoice, ...)`).
    fn create_sp_voice(&self) -> VlcResult<Box<dyn SpVoice>>;

    /// Enumerates voices under `SPCAT_VOICES` (`SpEnumTokens`).
    fn enum_voice_tokens(&self) -> VlcResult<Vec<SpObjectToken>>;
}

/// RAII guard mirroring `MTAGuard` in `sapi.cpp`.
pub struct MtaGuard<'a> {
    runtime: &'a dyn ComRuntime,
    initialized: bool,
}

impl<'a> MtaGuard<'a> {
    /// Calls `CoInitializeEx(NULL, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE)`.
    pub fn new(runtime: &'a dyn ComRuntime) -> Self {
        let res = runtime.co_initialize_ex(COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE);
        Self {
            runtime,
            initialized: res.is_ok(),
        }
    }

    /// Returns whether COM MTA initialization succeeded (`SUCCEEDED(result_mta)`).
    pub fn is_ok(&self) -> bool {
        self.initialized
    }
}

impl Drop for MtaGuard<'_> {
    fn drop(&mut self) {
        if self.initialized {
            self.runtime.co_uninitialize();
        }
    }
}

/// Converts a UTF-8 string into a NUL-terminated UTF-16 buffer (matching VLC's `ToWide`).
pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decodes a NUL-terminated (or raw) UTF-16 buffer back into a `String`.
pub fn from_wide(wide: &[u16]) -> String {
    let end = wide.iter().position(|&u| u == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// Filter configuration & log sink mirroring `filter_t` variables and `msg_*` logging.
#[derive(Debug, Clone, Default)]
pub struct FilterContext {
    vars: HashMap<String, VlcValue>,
    logs: Arc<Mutex<Vec<LogEntry>>>,
}

impl FilterContext {
    /// Creates a new filter context with default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a typed VLC variable (`VlcValue`) on the filter.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads an inherited integer option (`var_InheritInteger`), falling back to `default`.
    pub fn inherit_integer(&self, name: &str, default: i64) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => default,
        }
    }

    /// Records a debug diagnostic (`msg_Dbg`).
    pub fn msg_dbg(&self, message: impl Into<String>) {
        self.logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(LogEntry {
                level: LogLevel::Debug,
                message: message.into(),
            });
    }

    /// Records an error diagnostic (`msg_Err`).
    pub fn msg_err(&self, message: impl Into<String>) {
        self.logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(LogEntry {
                level: LogLevel::Error,
                message: message.into(),
            });
    }

    /// Returns a snapshot of all recorded log entries.
    pub fn logs(&self) -> Vec<LogEntry> {
        self.logs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Selects the configured voice on `voice` according to `"sapi-voice"` (`SelectVoice`).
pub fn select_voice(
    filter: &FilterContext,
    runtime: &dyn ComRuntime,
    voice: &mut dyn SpVoice,
) -> VlcResult<i64> {
    let voice_index = filter.inherit_integer(CFG_SAPI_VOICE, DEFAULT_SAPI_VOICE);
    if voice_index < 0 {
        return Ok(0);
    }

    let tokens = runtime
        .enum_voice_tokens()
        .map_err(|_| VlcError::NotFound(SPCAT_VOICES.to_string()))?;

    let idx_usize = voice_index as usize;
    if idx_usize >= tokens.len() {
        filter.msg_err("Voice index exceeds available count");
        return Err(VlcError::InvalidArg(format!(
            "voice index {voice_index} >= available count {}",
            tokens.len()
        )));
    }

    let token = &tokens[idx_usize];
    match voice.set_voice(token) {
        Ok(()) => filter.msg_dbg(format!("Selected voice {voice_index}")),
        Err(_) => filter.msg_err(format!("Failed to set voice {voice_index}")),
    }

    Ok(voice_index)
}

/// Renders (speaks) all non-empty, non-newline, non-duplicate segments (`RenderTextMTA`).
pub fn render_text_mta(
    filter: &FilterContext,
    voice: &mut dyn SpVoice,
    last_string: &mut Option<String>,
    region_in: Option<&SubpictureRegion>,
) -> VlcResult<()> {
    let Some(region) = region_in else {
        return Ok(());
    };
    let Some(first_segment) = region.text.as_ref() else {
        return Ok(());
    };

    for segment in first_segment.iter() {
        let Some(text) = segment.text.as_deref() else {
            continue;
        };

        if text.is_empty() {
            continue;
        }

        if last_string.as_deref() == Some(text) {
            continue;
        }

        if text == "\n" {
            continue;
        }

        *last_string = Some(text.to_owned());
        filter.msg_dbg(format!("Speaking '{text}'"));

        let wide_text = to_wide(text);
        if voice.speak(&wide_text, SPF_ASYNC).is_err() {
            filter.msg_err("Speak() error");
        }
    }

    Ok(())
}

#[derive(Default)]
struct CommandSlot {
    query: Option<FilterCommand>,
    region: Option<SubpictureRegion>,
    result: Option<VlcResult<()>>,
}

struct SharedState {
    filter: FilterContext,
    runtime: Arc<dyn ComRuntime>,
    initialized: Mutex<bool>,
    sem_ready: Semaphore,
    cmd_available: Semaphore,
    cmd_ready: Semaphore,
    cmd: Mutex<CommandSlot>,
}

/// Safe pure-Rust equivalent of `filter_t` + `filter_sapi` owning the dedicated MTA thread.
pub struct SapiFilter {
    shared: Arc<SharedState>,
    call_lock: Mutex<()>,
    thread: Option<JoinHandle<()>>,
}

impl SapiFilter {
    /// Creates and starts the SAPI text renderer (`Create` in `sapi.cpp`).
    pub fn create(filter: FilterContext, runtime: Arc<dyn ComRuntime>) -> VlcResult<Self> {
        let shared = Arc::new(SharedState {
            filter,
            runtime,
            initialized: Mutex::new(false),
            sem_ready: Semaphore::new(0),
            cmd_available: Semaphore::new(0),
            cmd_ready: Semaphore::new(0),
            cmd: Mutex::new(CommandSlot::default()),
        });

        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("vlc-sapi-mta".to_string())
            .spawn(move || run_mta_thread(&worker_shared))
            .map_err(|_| VlcError::NoMem)?;

        shared.sem_ready.wait();
        let is_init = *shared.initialized.lock().unwrap_or_else(|e| e.into_inner());
        if !is_init {
            let _ = handle.join();
            return Err(VlcError::Unsupported(
                "SAPI MTA thread failed to initialize".to_string(),
            ));
        }

        Ok(Self {
            shared,
            call_lock: Mutex::new(()),
            thread: Some(handle),
        })
    }

    /// Dispatches a subpicture text region to the MTA worker (`RenderText` in `sapi.cpp`).
    ///
    /// Always returns `Ok(None)` because a speech renderer produces no visual subpicture region.
    pub fn render_text(
        &self,
        region_in: Option<&SubpictureRegion>,
        _chroma_list: &[VlcFourcc],
    ) -> VlcResult<Option<SubpictureRegion>> {
        let _call_guard = self.call_lock.lock().unwrap_or_else(|e| e.into_inner());
        if self.thread.is_none() {
            return Err(VlcError::InvalidArg(
                "SAPI filter has already been destroyed".to_string(),
            ));
        }

        {
            let mut slot = self.shared.cmd.lock().unwrap_or_else(|e| e.into_inner());
            slot.query = Some(FilterCommand::RenderText);
            slot.region = region_in.cloned();
            slot.result = None;
        }

        self.shared.cmd_available.post();
        self.shared.cmd_ready.wait();

        let result = {
            let mut slot = self.shared.cmd.lock().unwrap_or_else(|e| e.into_inner());
            slot.result.take().unwrap_or(Ok(()))
        };
        result?;
        Ok(None)
    }

    /// Returns a snapshot of logs emitted by the filter.
    pub fn logs(&self) -> Vec<LogEntry> {
        self.shared.filter.logs()
    }

    /// Shuts down the MTA thread cleanly (`Destroy` in `sapi.cpp`).
    pub fn destroy(mut self) {
        self.shutdown_internal();
    }

    fn shutdown_internal(&mut self) {
        if let Some(handle) = self.thread.take() {
            {
                let mut slot = self.shared.cmd.lock().unwrap_or_else(|e| e.into_inner());
                slot.query = Some(FilterCommand::Exit);
                slot.region = None;
            }
            self.shared.cmd_available.post();
            let _ = handle.join();
        }
    }
}

impl Drop for SapiFilter {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

fn run_mta_thread(shared: &SharedState) {
    let guard = MtaGuard::new(shared.runtime.as_ref());
    if !guard.is_ok() {
        shared.sem_ready.post();
        return;
    }

    let mut voice = match shared.runtime.create_sp_voice() {
        Ok(v) => v,
        Err(_) => {
            shared.filter.msg_err("Could not create SpVoice");
            shared.sem_ready.post();
            return;
        }
    };

    let _ = select_voice(&shared.filter, shared.runtime.as_ref(), voice.as_mut());

    {
        let mut init = shared.initialized.lock().unwrap_or_else(|e| e.into_inner());
        *init = true;
    }
    shared.sem_ready.post();

    let mut last_string: Option<String> = None;

    loop {
        shared.cmd_available.wait();
        let (query, region) = {
            let mut slot = shared.cmd.lock().unwrap_or_else(|e| e.into_inner());
            (slot.query.take(), slot.region.take())
        };

        match query {
            Some(FilterCommand::Exit) | None => return,
            Some(FilterCommand::RenderText) => {
                let res = render_text_mta(
                    &shared.filter,
                    voice.as_mut(),
                    &mut last_string,
                    region.as_ref(),
                );
                {
                    let mut slot = shared.cmd.lock().unwrap_or_else(|e| e.into_inner());
                    slot.result = Some(res);
                }
                shared.cmd_ready.post();
            }
        }
    }
}

/// Captured speech utterance recorded by [`VirtualSapiRuntime`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpokenUtterance {
    pub text: String,
    pub wide_utf16_nul: Vec<u16>,
    pub flags: u32,
    pub voice: Option<SpObjectToken>,
}

/// Shared observable state of [`VirtualSapiRuntime`].
#[derive(Debug, Default)]
pub struct VirtualSapiState {
    pub co_init_flags: Vec<u32>,
    pub co_uninit_count: usize,
    pub selected_voice: Option<SpObjectToken>,
    pub utterances: Vec<SpokenUtterance>,
}

/// In-memory pure-Rust [`ComRuntime`] implementation modeling SAPI behavior deterministically.
#[derive(Debug)]
pub struct VirtualSapiRuntime {
    pub tokens: Vec<SpObjectToken>,
    pub fail_co_init: bool,
    pub fail_create_voice: bool,
    pub fail_enum_tokens: bool,
    pub fail_set_voice: bool,
    pub fail_speak: bool,
    pub state: Arc<Mutex<VirtualSapiState>>,
}

impl Default for VirtualSapiRuntime {
    fn default() -> Self {
        Self::new(vec![SpObjectToken {
            index: 0,
            id: format!("{SPCAT_VOICES}\\Tokens\\Default"),
            name: "Default System Voice".to_string(),
        }])
    }
}

impl VirtualSapiRuntime {
    /// Creates a new virtual SAPI runtime populated with the given voice tokens.
    pub fn new(tokens: Vec<SpObjectToken>) -> Self {
        Self {
            tokens,
            fail_co_init: false,
            fail_create_voice: false,
            fail_enum_tokens: false,
            fail_set_voice: false,
            fail_speak: false,
            state: Arc::new(Mutex::new(VirtualSapiState::default())),
        }
    }

    /// Returns a snapshot of recorded utterances.
    pub fn utterances(&self) -> Vec<SpokenUtterance> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .utterances
            .clone()
    }

    /// Returns the currently selected voice token, if any.
    pub fn selected_voice(&self) -> Option<SpObjectToken> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .selected_voice
            .clone()
    }

    /// Returns the number of `CoUninitialize` calls observed.
    pub fn co_uninit_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .co_uninit_count
    }
}

struct VirtualSpVoice {
    state: Arc<Mutex<VirtualSapiState>>,
    active_voice: Option<SpObjectToken>,
    fail_set_voice: bool,
    fail_speak: bool,
}

impl SpVoice for VirtualSpVoice {
    fn set_voice(&mut self, token: &SpObjectToken) -> VlcResult<()> {
        if self.fail_set_voice {
            return Err(VlcError::Generic("SetVoice failed".to_string()));
        }
        self.active_voice = Some(token.clone());
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .selected_voice = Some(token.clone());
        Ok(())
    }

    fn speak(&mut self, wide_utf16_nul: &[u16], flags: u32) -> VlcResult<()> {
        if self.fail_speak {
            return Err(VlcError::Generic("Speak failed".to_string()));
        }
        let text = from_wide(wide_utf16_nul);
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .utterances
            .push(SpokenUtterance {
                text,
                wide_utf16_nul: wide_utf16_nul.to_vec(),
                flags,
                voice: self.active_voice.clone(),
            });
        Ok(())
    }
}

impl ComRuntime for VirtualSapiRuntime {
    fn co_initialize_ex(&self, flags: u32) -> VlcResult<()> {
        if self.fail_co_init {
            return Err(VlcError::Unsupported(
                "CoInitializeEx MTA failed".to_string(),
            ));
        }
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .co_init_flags
            .push(flags);
        Ok(())
    }

    fn co_uninitialize(&self) {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .co_uninit_count += 1;
    }

    fn create_sp_voice(&self) -> VlcResult<Box<dyn SpVoice>> {
        if self.fail_create_voice {
            return Err(VlcError::Unsupported("CoCreateInstance(SpVoice) failed".to_string()));
        }
        Ok(Box::new(VirtualSpVoice {
            state: Arc::clone(&self.state),
            active_voice: None,
            fail_set_voice: self.fail_set_voice,
            fail_speak: self.fail_speak,
        }))
    }

    fn enum_voice_tokens(&self) -> VlcResult<Vec<SpObjectToken>> {
        if self.fail_enum_tokens {
            return Err(VlcError::NotFound("SpEnumTokens failed".to_string()));
        }
        Ok(self.tokens.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tokens() -> Vec<SpObjectToken> {
        vec![
            SpObjectToken {
                index: 0,
                id: "voice-0".to_string(),
                name: "David".to_string(),
            },
            SpObjectToken {
                index: 1,
                id: "voice-1".to_string(),
                name: "Zira".to_string(),
            },
        ]
    }

    #[test]
    fn test_constants_and_wide_conversion() {
        assert_eq!(CLSID_SP_OBJECT_TOKEN_CATEGORY.data1, 0xa910_187f);
        assert_eq!(CLSID_SP_OBJECT_TOKEN_CATEGORY.data2, 0x0c7a);
        assert_eq!(CLSID_SP_OBJECT_TOKEN_CATEGORY.data3, 0x45ac);
        assert_eq!(
            CLSID_SP_OBJECT_TOKEN_CATEGORY.data4,
            [0x92, 0xcc, 0x59, 0xed, 0xaf, 0xb7, 0x7b, 0x53]
        );
        assert_eq!(MODULE_DESCRIPTION, "Speech synthesis for Windows");
        assert_eq!(CFG_SAPI_VOICE, "sapi-voice");
        assert_eq!(DEFAULT_SAPI_VOICE, -1);
        assert_eq!(SPF_ASYNC, 1);

        let sample = "Hello VLC 🎵";
        let wide = to_wide(sample);
        assert_eq!(wide.last().copied(), Some(0));
        assert_eq!(from_wide(&wide), sample);
    }

    #[test]
    fn test_select_voice_bounds_and_default() {
        let runtime = VirtualSapiRuntime::new(sample_tokens());
        let mut voice = runtime.create_sp_voice().expect("create voice");

        let default_ctx = FilterContext::new();
        assert_eq!(select_voice(&default_ctx, &runtime, voice.as_mut()), Ok(0));
        assert_eq!(runtime.selected_voice(), None);

        let mut valid_ctx = FilterContext::new();
        valid_ctx.set_var(CFG_SAPI_VOICE, VlcValue::Int(1));
        assert_eq!(select_voice(&valid_ctx, &runtime, voice.as_mut()), Ok(1));
        assert_eq!(
            runtime.selected_voice().as_ref().map(|t| t.name.as_str()),
            Some("Zira")
        );

        let mut oob_ctx = FilterContext::new();
        oob_ctx.set_var(CFG_SAPI_VOICE, VlcValue::Int(5));
        assert!(matches!(
            select_voice(&oob_ctx, &runtime, voice.as_mut()),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_sapi_filter_lifecycle_and_render_dedup() {
        let runtime = Arc::new(VirtualSapiRuntime::new(sample_tokens()));
        let mut ctx = FilterContext::new();
        ctx.set_var(CFG_SAPI_VOICE, VlcValue::Int(1));

        let filter = SapiFilter::create(ctx, Arc::clone(&runtime) as Arc<dyn ComRuntime>)
            .expect("SapiFilter::create");

        let segs = TextSegment::from_iter([
            None,
            Some(""),
            Some("\n"),
            Some("First line"),
            Some("First line"),
            Some("Second line"),
        ]);
        let region = SubpictureRegion {
            text: segs,
            chroma: Some(VlcFourcc::from_bytes(*b"TEXT")),
        };

        let rendered = filter
            .render_text(Some(&region), &[])
            .expect("render_text");
        assert!(rendered.is_none());

        // Sending the exact same single segment again must also be deduplicated.
        let repeat_region = SubpictureRegion {
            text: Some(TextSegment::new("Second line")),
            chroma: None,
        };
        assert_eq!(filter.render_text(Some(&repeat_region), &[]), Ok(None));

        let utterances = runtime.utterances();
        assert_eq!(utterances.len(), 2);
        assert_eq!(utterances[0].text, "First line");
        assert_eq!(utterances[0].flags, SPF_ASYNC);
        assert_eq!(utterances[0].wide_utf16_nul, to_wide("First line"));
        assert_eq!(
            utterances[0].voice.as_ref().map(|v| v.index),
            Some(1)
        );
        assert_eq!(utterances[1].text, "Second line");

        filter.destroy();
        assert_eq!(runtime.co_uninit_count(), 1);
    }

    #[test]
    fn test_create_fails_when_mta_or_spvoice_unavailable() {
        let mut mta_fail = VirtualSapiRuntime::default();
        mta_fail.fail_co_init = true;
        let mta_runtime = Arc::new(mta_fail);
        let res = SapiFilter::create(
            FilterContext::new(),
            Arc::clone(&mta_runtime) as Arc<dyn ComRuntime>,
        );
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert_eq!(mta_runtime.co_uninit_count(), 0);

        let mut voice_fail = VirtualSapiRuntime::default();
        voice_fail.fail_create_voice = true;
        let voice_runtime = Arc::new(voice_fail);
        let res = SapiFilter::create(
            FilterContext::new(),
            Arc::clone(&voice_runtime) as Arc<dyn ComRuntime>,
        );
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert_eq!(voice_runtime.co_uninit_count(), 1);
    }
}
