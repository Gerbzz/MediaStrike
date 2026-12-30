//! Pure-Rust port of `videolan/vlc` `modules/control/win_msg.c`.
//!
//! Upstream provenance:
//! - Source: `modules/control/win_msg.c` (Windows messages IPC interface)
//! - Original authors: Samuel Hocevar, Gildas Bazin (VLC authors and VideoLAN)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC module headers)
//!
//! This module implements VLC's single-instance Windows message (`WM_COPYDATA` /
//! `WM_QUIT`) IPC receiver in 100% safe, self-contained pure Rust using
//! `std` synchronization primitives and `crate::prelude::*`.

use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Short name registered by `vlc_module_begin()`.
pub const WIN_MSG_SHORTNAME: &str = "WinMsg";
/// Module description registered by `vlc_module_begin()`.
pub const WIN_MSG_DESCRIPTION: &str = "Windows messages interface";
/// Module capability string.
pub const WIN_MSG_CAPABILITY: &str = "interface";
/// Module capability priority (`0`).
pub const WIN_MSG_PRIORITY: i32 = 0;
/// Subcategory identifier (`SUBCAT_INTERFACE_CONTROL`).
pub const SUBCAT_INTERFACE_CONTROL: u32 = 602;

/// Helper thread name (`vlc_thread_set_name("vlc-ctrl-win")`).
pub const WIN_MSG_THREAD_NAME: &str = "vlc-ctrl-win";
/// Hidden IPC window class name (`"STATIC"`).
pub const WIN_MSG_WINDOW_CLASS: &str = "STATIC";
/// Prefix used for the hidden IPC window title (`"VLC ipc "` + VERSION).
pub const WIN_MSG_WINDOW_TITLE_PREFIX: &str = "VLC ipc ";

/// Win32 `WM_QUIT` message identifier.
pub const WM_QUIT: u32 = 0x0012;
/// Win32 `WM_COPYDATA` message identifier.
pub const WM_COPYDATA: u32 = 0x004A;
/// Win32 `GWLP_WNDPROC` window long index.
pub const GWLP_WNDPROC: i32 = -4;
/// Win32 `GWLP_USERDATA` window long index.
pub const GWLP_USERDATA: i32 = -21;

/// Input option trust flag (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x0002;

/// Maximum bounded wait for helper thread startup readiness.
const READY_WAIT_TIMEOUT: Duration = Duration::from_millis(500);

/// Module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinMsgModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub capability: &'static str,
    pub priority: i32,
}

/// Static module descriptor for `win_msg.c`.
pub const WIN_MSG_DESCRIPTOR: WinMsgModuleDescriptor = WinMsgModuleDescriptor {
    shortname: WIN_MSG_SHORTNAME,
    description: WIN_MSG_DESCRIPTION,
    subcategory: SUBCAT_INTERFACE_CONTROL,
    capability: WIN_MSG_CAPABILITY,
    priority: WIN_MSG_PRIORITY,
};

/// IPC payload mirrored from `vlc_ipc_data_t` (must match `src/win32/specific.c`).
///
/// Binary layout:
/// - `argc: i32` (native-endian)
/// - `enqueue: i32` (native-endian; non-zero means enqueue without immediate start)
/// - `data`: `argc` sequential entries of `[len: usize (native-endian)][bytes: len]`
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcIpcData {
    pub enqueue: bool,
    pub args: Vec<String>,
}

impl VlcIpcData {
    /// Constructs a new IPC payload.
    pub fn new(enqueue: bool, args: Vec<String>) -> Self {
        Self { enqueue, args }
    }

    /// Encodes this payload into the wire format expected by `WMCOPYWNDPROC`.
    pub fn encode(&self) -> VlcResult<Vec<u8>> {
        let argc = i32::try_from(self.args.len())
            .map_err(|_| VlcError::InvalidArg("too many IPC arguments".to_string()))?;
        let enqueue_flag: i32 = if self.enqueue { 1 } else { 0 };

        let usize_bytes = std::mem::size_of::<usize>();
        let mut total_len = 8usize;
        for arg in &self.args {
            let entry_len = arg
                .len()
                .checked_add(1)
                .and_then(|n| n.checked_add(usize_bytes))
                .ok_or_else(|| VlcError::InvalidArg("IPC payload size overflow".to_string()))?;
            total_len = total_len
                .checked_add(entry_len)
                .ok_or_else(|| VlcError::InvalidArg("IPC payload size overflow".to_string()))?;
        }

        let mut buf = Vec::with_capacity(total_len);
        buf.extend_from_slice(&argc.to_ne_bytes());
        buf.extend_from_slice(&enqueue_flag.to_ne_bytes());

        for arg in &self.args {
            // Include the trailing NUL byte like C's `strlen + 1` packing.
            let c_len = arg.len() + 1;
            buf.extend_from_slice(&c_len.to_ne_bytes());
            buf.extend_from_slice(arg.as_bytes());
            buf.push(0);
        }

        Ok(buf)
    }

    /// Decodes a `vlc_ipc_data_t` byte buffer safely with full bounds checking.
    pub fn decode(bytes: &[u8]) -> VlcResult<Self> {
        if bytes.len() < 8 {
            return Err(VlcError::InvalidArg(
                "vlc_ipc_data_t buffer shorter than header (8 bytes)".to_string(),
            ));
        }

        let argc_raw = i32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let enqueue_raw = i32::from_ne_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if argc_raw < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative IPC argc: {argc_raw}"
            )));
        }

        let argc = argc_raw as usize;
        let data = &bytes[8..];
        let usize_bytes = std::mem::size_of::<usize>();
        let mut offset = 0usize;
        let mut args = Vec::with_capacity(argc.min(1024));

        for idx in 0..argc {
            let len_end = offset.checked_add(usize_bytes).ok_or_else(|| {
                VlcError::InvalidArg("IPC offset overflow reading length".to_string())
            })?;
            if len_end > data.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated IPC length field at arg {idx}"
                )));
            }

            let mut len_buf = [0u8; std::mem::size_of::<usize>()];
            len_buf.copy_from_slice(&data[offset..len_end]);
            let item_len = usize::from_ne_bytes(len_buf);

            let item_end = len_end.checked_add(item_len).ok_or_else(|| {
                VlcError::InvalidArg("IPC offset overflow reading argument".to_string())
            })?;
            if item_end > data.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated IPC argument payload at arg {idx}"
                )));
            }

            let raw_slice = &data[len_end..item_end];
            // Mirror C string semantics: stop at the first NUL byte if present.
            let cstr_slice = match raw_slice.iter().position(|&b| b == 0) {
                Some(nul_pos) => &raw_slice[..nul_pos],
                None => raw_slice,
            };
            args.push(String::from_utf8_lossy(cstr_slice).into_owned());
            offset = item_end;
        }

        Ok(Self {
            enqueue: enqueue_raw != 0,
            args,
        })
    }
}

/// Pure-Rust representation of Win32 `COPYDATASTRUCT`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CopyDataStruct {
    pub dw_data: usize,
    pub lp_data: Option<Vec<u8>>,
}

impl CopyDataStruct {
    /// Creates a `COPYDATASTRUCT` carrying raw IPC bytes.
    pub fn with_bytes(bytes: Vec<u8>) -> Self {
        Self {
            dw_data: 0,
            lp_data: Some(bytes),
        }
    }
}

/// Messages dispatched through the hidden IPC window loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WinMessage {
    Quit,
    CopyData(CopyDataStruct),
    Other {
        msg: u32,
        w_param: usize,
        l_param: isize,
    },
}

impl WinMessage {
    /// Returns the numeric Win32 message constant for this message.
    pub const fn message_id(&self) -> u32 {
        match self {
            Self::Quit => WM_QUIT,
            Self::CopyData(_) => WM_COPYDATA,
            Self::Other { msg, .. } => *msg,
        }
    }
}

/// Result returned by [`wm_copy_wnd_proc`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum WindowProcResult {
    Handled(isize),
    DefaultProc(isize),
}

/// Input item created by `add_to_playlist` (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub options: Vec<String>,
    pub option_flags: u32,
}

impl InputItem {
    /// Mirrors `input_item_New(uri, NULL)` + `input_item_AddOptions(..., VLC_INPUT_OPTION_TRUSTED)`.
    pub fn new_trusted(uri: impl Into<String>, options: Vec<String>) -> Self {
        Self {
            uri: uri.into(),
            options,
            option_flags: VLC_INPUT_OPTION_TRUSTED,
        }
    }
}

/// Playlist state updated by `add_to_playlist` (`vlc_playlist_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Playlist {
    pub items: Vec<InputItem>,
    pub started: bool,
    pub start_count: usize,
}

impl Playlist {
    /// Creates an empty playlist.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlc_playlist_AppendOne`.
    pub fn append_one(&mut self, item: InputItem) {
        self.items.push(item);
    }

    /// Mirrors `vlc_playlist_Start`.
    pub fn start(&mut self) {
        self.started = true;
        self.start_count += 1;
    }
}

/// One grouped item + options extracted from `vlc_ipc_data_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDispatchItem {
    pub uri: String,
    pub play_now: bool,
    pub options: Vec<String>,
}

/// Converts a local filesystem path to a `file://` URI, mirroring `vlc_path2uri(path, NULL)`.
///
/// Handles Windows drive paths (`C:\foo\bar`), UNC paths (`\\server\share\file`),
/// and POSIX paths (`/foo/bar`), percent-encoding URI-unsafe bytes.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let scheme = scheme.unwrap_or("file");
    let normalized = path.replace('\\', "/");

    let mut out = String::with_capacity(scheme.len() + 4 + normalized.len() * 2);
    out.push_str(scheme);
    out.push_str("://");

    let bytes = normalized.as_bytes();
    if normalized.starts_with("//") {
        // UNC path: `\\server\share\path` -> `file://server/share/path`
        encode_uri_path(&bytes[2..], &mut out, false);
    } else if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        // Windows drive path: `C:\dir\file` -> `file:///C:/dir/file`
        out.push('/');
        out.push(bytes[0] as char);
        out.push(':');
        encode_uri_path(&bytes[2..], &mut out, true);
    } else if normalized.starts_with('/') {
        // POSIX path: `/dir/file` -> `file:///dir/file`
        out.push('/');
        encode_uri_path(&bytes[1..], &mut out, false);
    } else {
        // Relative path fallback
        encode_uri_path(bytes, &mut out, false);
    }

    Some(out)
}

fn encode_uri_path(bytes: &[u8], out: &mut String, ensure_leading_slash: bool) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    if ensure_leading_slash && !bytes.starts_with(b"/") {
        out.push('/');
    }
    for &b in bytes {
        let safe = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/' | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'=' | b'@');
        if safe {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

/// Resolves an IPC argument to a media URI, preserving existing `scheme://` URIs
/// and converting local paths via [`vlc_path2uri`].
pub fn resolve_media_uri(arg: &str) -> String {
    if arg.contains("://") {
        arg.to_string()
    } else {
        vlc_path2uri(arg, None).unwrap_or_else(|| arg.to_string())
    }
}

/// Groups `vlc_ipc_data_t` arguments into media entries and trailing `:option` flags,
/// matching the exact loop in `WMCOPYWNDPROC`.
pub fn parse_ipc_playlist_items(data: &VlcIpcData) -> Vec<PlaylistDispatchItem> {
    let mut items = Vec::new();
    let argc = data.args.len();
    let mut i_opt = 0usize;

    while i_opt < argc {
        let mut i_options = 0usize;
        while i_opt + i_options + 1 < argc && data.args[i_opt + i_options + 1].starts_with(':') {
            i_options += 1;
        }

        let uri = resolve_media_uri(&data.args[i_opt]);
        let play_now = i_opt == 0 && !data.enqueue;
        let options = if i_options > 0 {
            data.args[i_opt + 1..=i_opt + i_options].to_vec()
        } else {
            Vec::new()
        };

        items.push(PlaylistDispatchItem {
            uri,
            play_now,
            options,
        });
        i_opt += i_options + 1;
    }

    items
}

/// Appends one media item with trusted options to the playlist and starts playback if `play_now`.
///
/// Mirrors `add_to_playlist(intf_thread_t *, const char *, bool, int, const char *const *)`.
pub fn add_to_playlist(
    playlist: &Arc<Mutex<Playlist>>,
    uri: &str,
    play_now: bool,
    options: &[String],
) -> VlcResult<()> {
    let media = InputItem::new_trusted(uri, options.to_vec());
    let mut guard = playlist
        .lock()
        .map_err(|_| VlcError::Generic("playlist mutex poisoned".to_string()))?;
    guard.append_one(media);
    if play_now {
        guard.start();
    }
    Ok(())
}

/// Interface runtime state referenced by [`wm_copy_wnd_proc`] (`intf_thread_t` / `intf_sys_t`).
#[derive(Debug)]
pub struct WinMsgState {
    pub window_class: &'static str,
    pub window_title: String,
    pub playlist: Arc<Mutex<Playlist>>,
    pub quit_posted: bool,
    pub last_error: Option<VlcError>,
}

impl WinMsgState {
    /// Creates a new `WinMsgState` bound to `playlist` and VLC `version`.
    pub fn new(playlist: Arc<Mutex<Playlist>>, version: &str) -> Self {
        Self {
            window_class: WIN_MSG_WINDOW_CLASS,
            window_title: format!("{WIN_MSG_WINDOW_TITLE_PREFIX}{version}"),
            playlist,
            quit_posted: false,
            last_error: None,
        }
    }
}

/// Pure-Rust equivalent of `WMCOPYWNDPROC`.
///
/// - On `WinMessage::Quit`: marks `quit_posted = true` (`PostQuitMessage(0)`) and falls
///   through to `DefaultProc(0)`.
/// - On `WinMessage::CopyData`: if `intf` is `None`, returns `Handled(0)`; otherwise
///   decodes `VlcIpcData`, resolves URIs, groups `:option` args, and adds items to the
///   playlist via [`add_to_playlist`].
/// - On any other message: returns `DefaultProc(0)`.
pub fn wm_copy_wnd_proc(
    intf: Option<&mut WinMsgState>,
    msg: &WinMessage,
) -> WindowProcResult {
    match msg {
        WinMessage::Quit => {
            if let Some(state) = intf {
                state.quit_posted = true;
            }
            WindowProcResult::DefaultProc(0)
        }
        WinMessage::CopyData(copy_data) => {
            let Some(state) = intf else {
                return WindowProcResult::Handled(0);
            };

            if let Some(raw) = copy_data.lp_data.as_deref() {
                match VlcIpcData::decode(raw) {
                    Ok(ipc) => {
                        for item in parse_ipc_playlist_items(&ipc) {
                            if let Err(err) = add_to_playlist(
                                &state.playlist,
                                &item.uri,
                                item.play_now,
                                &item.options,
                            ) {
                                state.last_error = Some(err);
                            }
                        }
                    }
                    Err(err) => {
                        state.last_error = Some(err);
                    }
                }
            }
            WindowProcResult::DefaultProc(0)
        }
        WinMessage::Other { .. } => WindowProcResult::DefaultProc(0),
    }
}

/// Internal `intf_sys_t` holding the IPC channel endpoint and helper thread handle.
#[derive(Debug)]
pub struct IntfSys {
    pub window_title: String,
    tx: Option<mpsc::Sender<WinMessage>>,
    thread: Option<JoinHandle<WinMsgState>>,
}

/// Opened `WinMsg` control interface mirroring `Open` / `Close` / `HelperThread`.
#[derive(Debug)]
pub struct WinMsgInterface {
    sys: IntfSys,
    playlist: Arc<Mutex<Playlist>>,
}

impl WinMsgInterface {
    /// Opens the Windows messages interface (`Open(vlc_object_t *)`).
    ///
    /// Spawns the `"vlc-ctrl-win"` helper thread, waits up to [`READY_WAIT_TIMEOUT`]
    /// for the event loop to become ready (`WaitForSingleObject(sys->ready, ...)`),
    /// and returns the active interface handle.
    pub fn open(playlist: Arc<Mutex<Playlist>>, version: &str) -> VlcResult<Self> {
        let window_title = format!("{WIN_MSG_WINDOW_TITLE_PREFIX}{version}");
        let (tx, rx) = mpsc::channel::<WinMessage>();
        let ready = Arc::new((Mutex::new(false), Condvar::new()));
        let ready_worker = Arc::clone(&ready);
        let playlist_worker = Arc::clone(&playlist);
        let version_owned = version.to_string();

        let join = thread::Builder::new()
            .name(WIN_MSG_THREAD_NAME.to_string())
            .spawn(move || helper_thread(playlist_worker, &version_owned, ready_worker, rx))
            .map_err(|_| VlcError::NoMem)?;

        let (lock, cvar) = &*ready;
        let guard = lock
            .lock()
            .map_err(|_| VlcError::Generic("ready mutex poisoned".to_string()))?;
        let (guard, timeout_res) = cvar
            .wait_timeout_while(guard, READY_WAIT_TIMEOUT, |is_ready| !*is_ready)
            .map_err(|_| VlcError::Generic("ready condvar poisoned".to_string()))?;

        if !*guard && timeout_res.timed_out() {
            let _ = tx.send(WinMessage::Quit);
            let _ = join.join();
            return Err(VlcError::Timeout);
        }

        Ok(Self {
            sys: IntfSys {
                window_title,
                tx: Some(tx),
                thread: Some(join),
            },
            playlist,
        })
    }

    /// Sends a `WM_COPYDATA` message containing raw `vlc_ipc_data_t` bytes to the helper thread.
    pub fn send_copy_data(&self, bytes: Vec<u8>) -> VlcResult<()> {
        self.send_message(WinMessage::CopyData(CopyDataStruct::with_bytes(bytes)))
    }

    /// Sends a [`WinMessage`] to the helper thread's message queue.
    pub fn send_message(&self, msg: WinMessage) -> VlcResult<()> {
        let tx = self
            .sys
            .tx
            .as_ref()
            .ok_or_else(|| VlcError::Generic("WinMsg interface already closed".to_string()))?;
        tx.send(msg)
            .map_err(|_| VlcError::Generic("WinMsg helper thread exited".to_string()))
    }

    /// Returns the IPC window title (`"VLC ipc <version>"`).
    pub fn window_title(&self) -> &str {
        &self.sys.window_title
    }

    /// Returns a shared reference to the target playlist.
    pub fn playlist(&self) -> &Arc<Mutex<Playlist>> {
        &self.playlist
    }

    /// Closes the interface (`Close(vlc_object_t *)`), posting `WM_QUIT` and joining the thread.
    pub fn close(mut self) -> VlcResult<WinMsgState> {
        self.shutdown_inner()
            .ok_or_else(|| VlcError::Generic("WinMsg helper thread panicked".to_string()))
    }

    fn shutdown_inner(&mut self) -> Option<WinMsgState> {
        if let Some(tx) = self.sys.tx.take() {
            let _ = tx.send(WinMessage::Quit);
        }
        if let Some(handle) = self.sys.thread.take() {
            return handle.join().ok();
        }
        None
    }
}

impl Drop for WinMsgInterface {
    fn drop(&mut self) {
        let _ = self.shutdown_inner();
    }
}

/// Helper thread message pump mirroring `HelperThread(void *data)`.
fn helper_thread(
    playlist: Arc<Mutex<Playlist>>,
    version: &str,
    ready: Arc<(Mutex<bool>, Condvar)>,
    rx: mpsc::Receiver<WinMessage>,
) -> WinMsgState {
    let mut state = WinMsgState::new(playlist, version);

    // Signal readiness (`SetEvent(sys->ready)`).
    {
        let (lock, cvar) = &*ready;
        if let Ok(mut guard) = lock.lock() {
            *guard = true;
            cvar.notify_all();
        }
    }

    // Message pump (`while (GetMessage(&message, NULL, 0, 0))`).
    while let Ok(msg) = rx.recv() {
        let _ = wm_copy_wnd_proc(Some(&mut state), &msg);
        if state.quit_posted {
            break;
        }
    }

    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_metadata_and_constants_match_upstream() {
        assert_eq!(WIN_MSG_DESCRIPTOR.shortname, "WinMsg");
        assert_eq!(WIN_MSG_DESCRIPTOR.description, "Windows messages interface");
        assert_eq!(WIN_MSG_DESCRIPTOR.capability, "interface");
        assert_eq!(WIN_MSG_DESCRIPTOR.priority, 0);
        assert_eq!(WIN_MSG_DESCRIPTOR.subcategory, SUBCAT_INTERFACE_CONTROL);
        assert_eq!(WIN_MSG_THREAD_NAME, "vlc-ctrl-win");
        assert_eq!(WIN_MSG_WINDOW_CLASS, "STATIC");
        assert_eq!(WM_QUIT, 0x0012);
        assert_eq!(WM_COPYDATA, 0x004A);
    }

    #[test]
    fn ipc_data_encode_decode_roundtrip_and_validation() {
        let ipc = VlcIpcData::new(
            false,
            vec![
                "C:\\Media\\clip.mp4".to_string(),
                ":start-time=12".to_string(),
                "https://example.com/live.ts".to_string(),
            ],
        );
        let encoded = ipc.encode().expect("encode should succeed");
        let decoded = VlcIpcData::decode(&encoded).expect("decode should succeed");
        assert_eq!(decoded, ipc);

        // Short header is rejected safely.
        assert!(matches!(
            VlcIpcData::decode(&[1, 2, 3]),
            Err(VlcError::InvalidArg(_))
        ));

        // Negative argc is rejected safely.
        let mut neg_buf = Vec::new();
        neg_buf.extend_from_slice(&(-1i32).to_ne_bytes());
        neg_buf.extend_from_slice(&0i32.to_ne_bytes());
        assert!(matches!(
            VlcIpcData::decode(&neg_buf),
            Err(VlcError::InvalidArg(_))
        ));

        // Truncated payload is rejected safely.
        assert!(matches!(
            VlcIpcData::decode(&encoded[..encoded.len() - 2]),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn path_to_uri_and_option_grouping() {
        assert_eq!(
            vlc_path2uri("C:\\Videos\\my movie.mp4", None).as_deref(),
            Some("file:///C:/Videos/my%20movie.mp4")
        );
        assert_eq!(
            vlc_path2uri("\\\\nas\\share\\clip#1.mkv", None).as_deref(),
            Some("file://nas/share/clip%231.mkv")
        );
        assert_eq!(
            vlc_path2uri("/tmp/test file.webm", None).as_deref(),
            Some("file:///tmp/test%20file.webm")
        );
        assert_eq!(
            resolve_media_uri("https://stream.example/a?x=1"),
            "https://stream.example/a?x=1"
        );

        let playlist = Arc::new(Mutex::new(Playlist::new()));
        let mut state = WinMsgState::new(Arc::clone(&playlist), "4.0.0");

        let ipc = VlcIpcData::new(
            false,
            vec![
                "/media/first.mp4".to_string(),
                ":sub-file=/media/first.srt".to_string(),
                ":start-time=5".to_string(),
                "http://example.com/second.mp4".to_string(),
            ],
        );
        let raw = ipc.encode().unwrap();

        // Missing intf returns Handled(0) just like `if (intf == NULL) return 0;`
        let res_null = wm_copy_wnd_proc(None, &WinMessage::CopyData(CopyDataStruct::with_bytes(raw.clone())));
        assert_eq!(res_null, WindowProcResult::Handled(0));

        let res = wm_copy_wnd_proc(
            Some(&mut state),
            &WinMessage::CopyData(CopyDataStruct::with_bytes(raw)),
        );
        assert_eq!(res, WindowProcResult::DefaultProc(0));
        assert!(state.last_error.is_none());

        let guard = playlist.lock().unwrap();
        assert!(guard.started);
        assert_eq!(guard.start_count, 1);
        assert_eq!(guard.items.len(), 2);
        assert_eq!(guard.items[0].uri, "file:///media/first.mp4");
        assert_eq!(
            guard.items[0].options,
            vec![":sub-file=/media/first.srt", ":start-time=5"]
        );
        assert_eq!(guard.items[0].option_flags, VLC_INPUT_OPTION_TRUSTED);
        assert_eq!(guard.items[1].uri, "http://example.com/second.mp4");
        assert!(guard.items[1].options.is_empty());
    }

    #[test]
    fn open_dispatch_enqueue_and_close_lifecycle() {
        let playlist = Arc::new(Mutex::new(Playlist::new()));
        let intf = WinMsgInterface::open(Arc::clone(&playlist), "4.0.0-dev").expect("open");
        assert_eq!(intf.window_title(), "VLC ipc 4.0.0-dev");

        let ipc = VlcIpcData::new(
            true,
            vec![
                "C:\\Music\\track1.flac".to_string(),
                ":gain=0.8".to_string(),
            ],
        );
        intf.send_copy_data(ipc.encode().unwrap()).unwrap();

        let final_state = intf.close().expect("close should join helper thread");
        assert!(final_state.quit_posted);
        assert!(final_state.last_error.is_none());

        let guard = playlist.lock().unwrap();
        assert!(!guard.started);
        assert_eq!(guard.start_count, 0);
        assert_eq!(guard.items.len(), 1);
        assert_eq!(guard.items[0].uri, "file:///C:/Music/track1.flac");
        assert_eq!(guard.items[0].options, vec![":gain=0.8"]);
    }
}
