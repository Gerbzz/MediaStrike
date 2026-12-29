//! Pure-Rust port of `videolan/vlc` `src/win32/specific.c` (Win32 specific initialization).
//!
//! Upstream source: `src/win32/specific.c`
//! Copyright (C) 2001-2004, 2010 VLC authors and VideoLAN
//! Authors: Samuel Hocevar <sam@zoy.org>, Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Windows message identifier for `WM_COPYDATA`.
pub const WM_COPYDATA: u32 = 0x004A;

/// Prefix for the Win32 named mutex and IPC message window (`L"VLC ipc " TEXT(VERSION)`).
pub const VLC_IPC_PREFIX: &str = "VLC ipc ";

/// Default VLC version suffix when no explicit version string is provided.
pub const DEFAULT_VLC_VERSION: &str = "4.0.0-dev";

/// Internal interface module added by the primary instance (`"win_msg,none"`).
pub const WIN_MSG_INTF: &str = "win_msg,none";

/// Configuration variable keys queried by `system_Configure`.
pub const VAR_ONE_INSTANCE: &str = "one-instance";
pub const VAR_ONE_INSTANCE_WHEN_STARTED_FROM_FILE: &str = "one-instance-when-started-from-file";
pub const VAR_STARTED_FROM_FILE: &str = "started-from-file";
pub const VAR_PLAYLIST_ENQUEUE: &str = "playlist-enqueue";

/// Win32 `MAKEWORD(low, high)` helper (`u16`).
#[inline]
pub const fn make_word(low: u8, high: u8) -> u16 {
    (low as u16) | ((high as u16) << 8)
}

/// Win32 `LOBYTE(word)` helper (`u8`).
#[inline]
pub const fn lo_byte(word: u16) -> u8 {
    (word & 0xff) as u8
}

/// Win32 `HIBYTE(word)` helper (`u8`).
#[inline]
pub const fn hi_byte(word: u16) -> u8 {
    ((word >> 8) & 0xff) as u8
}

/// Builds the Win32 named mutex / IPC window title (`"VLC ipc <version>"`).
pub fn ipc_endpoint_name(version: &str) -> String {
    format!("{VLC_IPC_PREFIX}{version}")
}

/// Mirror of Win32 `WSADATA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WsaData {
    pub version: u16,
    pub high_version: u16,
    pub description: String,
    pub system_status: String,
}

impl Default for WsaData {
    fn default() -> Self {
        Self {
            version: make_word(2, 2),
            high_version: make_word(2, 2),
            description: String::from("WinSock 2.0"),
            system_status: String::from("Running"),
        }
    }
}

/// Diagnostic log severity mirroring `msg_Info` / `msg_Err`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Err,
}

/// Structured log entry emitted by `system_Configure`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Safe pure-Rust representation of `vlc_ipc_data_t` from `src/win32/specific.c`
/// and `modules/control/win_msg.c`.
///
/// Binary layout (native `c_int` = 32-bit LE, `size_t` = `usize` LE):
/// - `argc: i32` (4 bytes, little-endian)
/// - `enqueue: i32` (4 bytes, little-endian)
/// - repeated `argc` times:
///   - `len: usize` (`strlen(arg) + 1`, little-endian)
///   - `bytes: [u8; len]` (UTF-8 string bytes terminated by `0x00`)
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcIpcData {
    pub argc: i32,
    pub enqueue: i32,
    pub args: Vec<String>,
}

impl VlcIpcData {
    /// Constructs a new IPC payload for `args` and `enqueue` flag.
    pub fn new(args: Vec<String>, enqueue: bool) -> VlcResult<Self> {
        let argc = i32::try_from(args.len())
            .map_err(|_| VlcError::InvalidArg("too many arguments for vlc_ipc_data_t".into()))?;
        for arg in &args {
            if arg.as_bytes().contains(&0) {
                return Err(VlcError::InvalidArg(
                    "IPC argument contains interior NUL byte".into(),
                ));
            }
        }
        Ok(Self {
            argc,
            enqueue: i32::from(enqueue),
            args,
        })
    }

    /// Computes the exact serialized byte size matching `specific.c` (`i_data`).
    pub fn encoded_len(&self) -> VlcResult<usize> {
        let header_size = std::mem::size_of::<i32>() * 2;
        let mut total = header_size;
        for arg in &self.args {
            let str_with_nul = arg
                .len()
                .checked_add(1)
                .ok_or_else(|| VlcError::InvalidArg("argument length overflow".into()))?;
            total = total
                .checked_add(std::mem::size_of::<usize>())
                .and_then(|v| v.checked_add(str_with_nul))
                .ok_or_else(|| VlcError::InvalidArg("IPC payload size overflow".into()))?;
        }
        Ok(total)
    }

    /// Serializes this struct into the exact `vlc_ipc_data_t` wire buffer.
    pub fn encode(&self) -> VlcResult<Vec<u8>> {
        if self.argc < 0 || self.argc as usize != self.args.len() {
            return Err(VlcError::InvalidArg(
                "argc does not match args length".into(),
            ));
        }

        let total = self.encoded_len()?;
        let mut buf = Vec::with_capacity(total);
        buf.extend_from_slice(&self.argc.to_le_bytes());
        buf.extend_from_slice(&self.enqueue.to_le_bytes());

        for arg in &self.args {
            if arg.as_bytes().contains(&0) {
                return Err(VlcError::InvalidArg(
                    "IPC argument contains interior NUL byte".into(),
                ));
            }
            let len = arg.len() + 1;
            buf.extend_from_slice(&len.to_le_bytes());
            buf.extend_from_slice(arg.as_bytes());
            buf.push(0);
        }

        Ok(buf)
    }

    /// Deserializes a `vlc_ipc_data_t` wire buffer back into `VlcIpcData`.
    pub fn decode(bytes: &[u8]) -> VlcResult<Self> {
        let header_size = std::mem::size_of::<i32>() * 2;
        if bytes.len() < header_size {
            return Err(VlcError::InvalidArg(
                "buffer shorter than vlc_ipc_data_t header".into(),
            ));
        }

        let argc = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let enqueue = i32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if argc < 0 {
            return Err(VlcError::InvalidArg(
                "negative argc in vlc_ipc_data_t".into(),
            ));
        }

        let usize_len = std::mem::size_of::<usize>();
        let mut offset = header_size;
        let mut args = Vec::with_capacity(argc as usize);

        for _ in 0..(argc as usize) {
            let end_len = offset
                .checked_add(usize_len)
                .ok_or_else(|| VlcError::InvalidArg("offset overflow reading arg len".into()))?;
            if end_len > bytes.len() {
                return Err(VlcError::InvalidArg(
                    "truncated argument length in vlc_ipc_data_t".into(),
                ));
            }
            let mut raw_len = [0u8; std::mem::size_of::<usize>()];
            raw_len.copy_from_slice(&bytes[offset..end_len]);
            let str_len = usize::from_le_bytes(raw_len);
            offset = end_len;

            if str_len == 0 {
                return Err(VlcError::InvalidArg(
                    "argument length must include NUL terminator".into(),
                ));
            }
            let end_str = offset
                .checked_add(str_len)
                .ok_or_else(|| VlcError::InvalidArg("offset overflow reading arg bytes".into()))?;
            if end_str > bytes.len() {
                return Err(VlcError::InvalidArg(
                    "truncated argument payload in vlc_ipc_data_t".into(),
                ));
            }

            let slice = &bytes[offset..end_str];
            if slice.last() != Some(&0) {
                return Err(VlcError::InvalidArg(
                    "missing NUL terminator in vlc_ipc_data_t argument".into(),
                ));
            }
            let s = std::str::from_utf8(&slice[..slice.len() - 1])
                .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in IPC arg: {e}")))?;
            args.push(s.to_owned());
            offset = end_str;
        }

        Ok(Self {
            argc,
            enqueue,
            args,
        })
    }
}

/// Mirror of Win32 `COPYDATASTRUCT`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CopyDataStruct {
    pub dw_data: usize,
    pub cb_data: u32,
    pub lp_data: Vec<u8>,
}

impl CopyDataStruct {
    /// Packs a `VlcIpcData` payload into a `COPYDATASTRUCT` ready for `WM_COPYDATA`.
    pub fn from_ipc_data(data: &VlcIpcData) -> VlcResult<Self> {
        let lp_data = data.encode()?;
        let cb_data = u32::try_from(lp_data.len())
            .map_err(|_| VlcError::InvalidArg("COPYDATASTRUCT payload exceeds u32".into()))?;
        Ok(Self {
            dw_data: 0,
            cb_data,
            lp_data,
        })
    }

    /// Unpacks the `VlcIpcData` payload carried by this `COPYDATASTRUCT`.
    pub fn to_ipc_data(&self) -> VlcResult<VlcIpcData> {
        if self.cb_data as usize != self.lp_data.len() {
            return Err(VlcError::InvalidArg(
                "COPYDATASTRUCT cb_data length mismatch".into(),
            ));
        }
        VlcIpcData::decode(&self.lp_data)
    }
}

/// Pure-Rust representation of `libvlc_int_t` configuration/state used by `system_Configure`.
#[derive(Debug, Clone, Default)]
pub struct LibVlcInstance {
    pub version: String,
    pub vars: HashMap<String, VlcValue>,
    pub interfaces: Vec<String>,
    pub logs: Vec<LogEntry>,
}

impl LibVlcInstance {
    /// Creates a new instance descriptor with the given VLC version string.
    pub fn new(version: impl Into<String>) -> Self {
        Self {
            version: version.into(),
            vars: HashMap::new(),
            interfaces: Vec::new(),
            logs: Vec::new(),
        }
    }

    /// Sets a boolean configuration variable (mirroring VLC config / var store).
    pub fn set_bool(&mut self, name: impl Into<String>, value: bool) {
        self.vars.insert(name.into(), VlcValue::Bool(value));
    }

    /// Mirrors `var_InheritBool(p_this, psz_name)`.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            Some(VlcValue::String(s)) => matches!(s.as_str(), "1" | "true" | "TRUE" | "yes"),
            _ => false,
        }
    }

    /// Mirrors `msg_Info(p_this, ...)`.
    pub fn msg_info(&mut self, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Info,
            message: message.into(),
        });
    }

    /// Mirrors `msg_Err(p_this, ...)`.
    pub fn msg_err(&mut self, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Err,
            message: message.into(),
        });
    }

    /// Mirrors `libvlc_InternalAddIntf(p_this, name)`.
    pub fn internal_add_intf(&mut self, name: impl Into<String>) {
        self.interfaces.push(name.into());
    }
}

/// Outcome of `system_configure` (so callers do not have to invoke `std::process::exit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigureOutcome {
    /// Single-instance mode is not enabled.
    SingleInstanceDisabled,
    /// Enabled, and this process became the primary instance (`win_msg,none` added).
    PrimaryInstance { endpoint: String },
    /// Enabled, another instance exists, and we forwarded arguments (or had 0 args) and cleaned up.
    ForwardedToPrimary {
        endpoint: String,
        forwarded_args: usize,
        exit_code: i32,
    },
    /// Enabled, but an IPC setup step failed (`mutex` or `FindWindow`), falling back to normal startup.
    FallbackNormal { reason: String },
}

/// Simulated/in-memory Win32 Winsock + single-instance IPC state for safe pure-Rust execution.
#[derive(Debug, Clone)]
pub struct Win32SystemState {
    pub wsa_refcount: usize,
    pub wsa_negotiated_version: Option<u16>,
    pub wsa_supported_versions: HashSet<u16>,
    pub fail_mutex_creation: bool,
    pub named_mutexes: HashSet<String>,
    pub held_mutexes: HashSet<String>,
    pub ipc_windows: HashMap<String, Vec<CopyDataStruct>>,
}

impl Default for Win32SystemState {
    fn default() -> Self {
        let mut supported = HashSet::new();
        supported.insert(make_word(2, 2));
        supported.insert(make_word(1, 1));
        Self {
            wsa_refcount: 0,
            wsa_negotiated_version: None,
            wsa_supported_versions: supported,
            fail_mutex_creation: false,
            named_mutexes: HashSet::new(),
            held_mutexes: HashSet::new(),
            ipc_windows: HashMap::new(),
        }
    }
}

impl Win32SystemState {
    /// Creates a fresh Win32 system state with Winsock 2.2 and 1.1 supported.
    pub fn new() -> Self {
        Self::default()
    }

    /// Safe model of `WSAStartup(wVersionRequested, &data)`.
    pub fn wsa_startup(&mut self, requested_version: u16) -> Result<WsaData, i32> {
        if !self.wsa_supported_versions.contains(&requested_version) {
            return Err(-1);
        }

        // Emulate Winsock returning the highest supported version up to requested,
        // or 2.2 when 2.2 is supported and requested.
        let negotiated = if self.wsa_supported_versions.contains(&make_word(2, 2))
            && lo_byte(requested_version) >= 2
        {
            make_word(2, 2)
        } else {
            requested_version
        };

        self.wsa_refcount += 1;
        self.wsa_negotiated_version = Some(negotiated);

        Ok(WsaData {
            version: negotiated,
            high_version: make_word(2, 2),
            ..WsaData::default()
        })
    }

    /// Safe model of `WSACleanup()`.
    pub fn wsa_cleanup(&mut self) -> i32 {
        if self.wsa_refcount > 0 {
            self.wsa_refcount -= 1;
            if self.wsa_refcount == 0 {
                self.wsa_negotiated_version = None;
            }
            0
        } else {
            -1
        }
    }

    /// Faithful port of `static int system_InitWSA(int hi, int lo)` from `src/win32/specific.c`.
    ///
    /// Note: Preserves the upstream check `LOBYTE(data.wVersion) == 2 && HIBYTE(data.wVersion) == 2`.
    pub fn system_init_wsa(&mut self, hi: i32, lo: i32) -> i32 {
        let Ok(hi_u8) = u8::try_from(hi) else {
            return -1;
        };
        let Ok(lo_u8) = u8::try_from(lo) else {
            return -1;
        };

        if let Ok(data) = self.wsa_startup(make_word(hi_u8, lo_u8)) {
            if lo_byte(data.version) == 2 && hi_byte(data.version) == 2 {
                return 0;
            }
            /* Winsock DLL is not usable */
            self.wsa_cleanup();
        }
        -1
    }

    /// Faithful port of `void system_Init(void)` from `src/win32/specific.c`.
    pub fn system_init_checked(&mut self) -> VlcResult<()> {
        if self.system_init_wsa(2, 2) != 0 && self.system_init_wsa(1, 1) != 0 {
            return Err(VlcError::Io("Error: cannot initialize Winsocks".into()));
        }
        Ok(())
    }

    /// Faithful port of `void system_End(void)` from `src/win32/specific.c`.
    pub fn system_end(&mut self) {
        /* XXX: In theory, we should not call this if WSAStartup() failed. */
        self.wsa_cleanup();
    }

    /// Faithful port of `system_Configure(libvlc_int_t *p_this, int i_argc, const char *const ppsz_argv[])`.
    pub fn system_configure(
        &mut self,
        instance: &mut LibVlcInstance,
        argv: &[&str],
    ) -> VlcResult<ConfigureOutcome> {
        let one_instance = instance.var_inherit_bool(VAR_ONE_INSTANCE)
            || (instance.var_inherit_bool(VAR_ONE_INSTANCE_WHEN_STARTED_FROM_FILE)
                && instance.var_inherit_bool(VAR_STARTED_FROM_FILE));

        if !one_instance {
            return Ok(ConfigureOutcome::SingleInstanceDisabled);
        }

        instance.msg_info("one instance mode ENABLED");

        let version = if instance.version.is_empty() {
            DEFAULT_VLC_VERSION
        } else {
            instance.version.as_str()
        };
        let endpoint = ipc_endpoint_name(version);

        if self.fail_mutex_creation {
            instance.msg_err("one instance mode DISABLED (mutex couldn't be created)");
            return Ok(ConfigureOutcome::FallbackNormal {
                reason: "mutex couldn't be created".into(),
            });
        }

        let already_exists = !self.named_mutexes.insert(endpoint.clone());

        if !already_exists {
            self.held_mutexes.insert(endpoint.clone());
            instance.internal_add_intf(WIN_MSG_INTF);
            self.ipc_windows.entry(endpoint.clone()).or_default();
            /* Initialization done. Release the mutex to unblock other instances */
            self.held_mutexes.remove(&endpoint);

            Ok(ConfigureOutcome::PrimaryInstance { endpoint })
        } else {
            /* Another instance is running */
            /* Wait until the 1st instance is initialized */
            self.held_mutexes.insert(endpoint.clone());

            if !self.ipc_windows.contains_key(&endpoint) {
                instance.msg_err("one instance mode DISABLED (couldn't find 1st instance of program)");
                self.held_mutexes.remove(&endpoint);
                return Ok(ConfigureOutcome::FallbackNormal {
                    reason: "couldn't find 1st instance of program".into(),
                });
            }

            let forwarded_args = argv.len();
            if !argv.is_empty() {
                let args: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
                let enqueue = instance.var_inherit_bool(VAR_PLAYLIST_ENQUEUE);
                let ipc_data = VlcIpcData::new(args, enqueue)?;
                let wm_data = CopyDataStruct::from_ipc_data(&ipc_data)?;

                if let Some(queue) = self.ipc_windows.get_mut(&endpoint) {
                    queue.push(wm_data);
                }
            }

            /* Initialization done. Release the mutex to unblock other instances */
            self.held_mutexes.remove(&endpoint);

            /* Bye bye */
            self.system_end();

            Ok(ConfigureOutcome::ForwardedToPrimary {
                endpoint,
                forwarded_args,
                exit_code: 0,
            })
        }
    }
}

static GLOBAL_WIN32_STATE: OnceLock<Mutex<Win32SystemState>> = OnceLock::new();

fn global_state() -> &'static Mutex<Win32SystemState> {
    GLOBAL_WIN32_STATE.get_or_init(|| Mutex::new(Win32SystemState::new()))
}

/// Initializes Winsock using the process-global Win32 system state.
///
/// Mirrors `void system_Init(void)` in `src/win32/specific.c`.
pub fn system_init() {
    if let Ok(mut guard) = global_state().lock() {
        if let Err(err) = guard.system_init_checked() {
            let _ = writeln!(std::io::stderr(), "{err}");
        }
    }
}

/// Checks for Win32-specific configuration options (single-instance IPC forwarding).
///
/// Mirrors `void system_Configure(libvlc_int_t *p_this, int i_argc, const char *const ppsz_argv[])`
/// in `src/win32/specific.c`, returning the lifecycle outcome instead of calling `exit(0)`.
pub fn system_configure(
    instance: &mut LibVlcInstance,
    argv: &[&str],
) -> VlcResult<ConfigureOutcome> {
    let mut guard = global_state()
        .lock()
        .map_err(|_| VlcError::Generic("Win32 system state lock poisoned".into()))?;
    guard.system_configure(instance, argv)
}

/// Cleans up after `system_init()` and `system_configure()`.
///
/// Mirrors `void system_End(void)` in `src/win32/specific.c`.
pub fn system_end() {
    if let Ok(mut guard) = global_state().lock() {
        guard.system_end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_byte_helpers_match_win32_macros() {
        let w = make_word(2, 2);
        assert_eq!(w, 0x0202);
        assert_eq!(lo_byte(w), 2);
        assert_eq!(hi_byte(w), 2);

        let w2 = make_word(1, 2);
        assert_eq!(lo_byte(w2), 1);
        assert_eq!(hi_byte(w2), 2);
    }

    #[test]
    fn winsock_init_and_end_lifecycle() {
        let mut state = Win32SystemState::new();
        assert_eq!(state.wsa_refcount, 0);

        state.system_init_checked().expect("Winsock 2.2 should init");
        assert_eq!(state.wsa_refcount, 1);
        assert_eq!(state.wsa_negotiated_version, Some(make_word(2, 2)));

        state.system_end();
        assert_eq!(state.wsa_refcount, 0);
        assert_eq!(state.wsa_negotiated_version, None);

        // When only 1.1 is supported, upstream checks LOBYTE==2 && HIBYTE==2 so init fails.
        let mut only_v1 = Win32SystemState::new();
        only_v1.wsa_supported_versions.clear();
        only_v1.wsa_supported_versions.insert(make_word(1, 1));
        assert!(only_v1.system_init_checked().is_err());
        assert_eq!(only_v1.wsa_refcount, 0);
    }

    #[test]
    fn ipc_data_wire_roundtrip_matches_c_layout() {
        let payload = VlcIpcData::new(
            vec!["movie.mkv".into(), "--fullscreen".into()],
            true,
        )
        .expect("valid IPC payload");

        let copy_data = CopyDataStruct::from_ipc_data(&payload).expect("pack COPYDATASTRUCT");
        assert_eq!(copy_data.dw_data, 0);
        assert_eq!(
            copy_data.cb_data as usize,
            payload.encoded_len().expect("encoded_len")
        );

        let decoded = copy_data.to_ipc_data().expect("roundtrip decode");
        assert_eq!(decoded, payload);
        assert_eq!(decoded.argc, 2);
        assert_eq!(decoded.enqueue, 1);
        assert_eq!(decoded.args, vec!["movie.mkv", "--fullscreen"]);
    }

    #[test]
    fn single_instance_primary_and_secondary_forwarding() {
        let mut sys = Win32SystemState::new();
        sys.system_init_checked().unwrap();

        let mut primary = LibVlcInstance::new("3.0.21");
        primary.set_bool(VAR_ONE_INSTANCE, true);

        let first = sys
            .system_configure(&mut primary, &[])
            .expect("primary configure");
        assert_eq!(
            first,
            ConfigureOutcome::PrimaryInstance {
                endpoint: "VLC ipc 3.0.21".into()
            }
        );
        assert_eq!(primary.interfaces, vec![WIN_MSG_INTF]);
        assert!(sys.held_mutexes.is_empty());

        let mut secondary = LibVlcInstance::new("3.0.21");
        secondary.set_bool(VAR_ONE_INSTANCE_WHEN_STARTED_FROM_FILE, true);
        secondary.set_bool(VAR_STARTED_FROM_FILE, true);
        secondary.set_bool(VAR_PLAYLIST_ENQUEUE, true);

        let second = sys
            .system_configure(&mut secondary, &["track1.mp3", "track2.flac"])
            .expect("secondary configure");
        assert_eq!(
            second,
            ConfigureOutcome::ForwardedToPrimary {
                endpoint: "VLC ipc 3.0.21".into(),
                forwarded_args: 2,
                exit_code: 0,
            }
        );
        assert_eq!(sys.wsa_refcount, 0);

        let msgs = sys.ipc_windows.get("VLC ipc 3.0.21").expect("window queue");
        assert_eq!(msgs.len(), 1);
        let received = msgs[0].to_ipc_data().unwrap();
        assert_eq!(received.enqueue, 1);
        assert_eq!(received.args, vec!["track1.mp3", "track2.flac"]);
    }

    #[test]
    fn single_instance_error_fallbacks_preserve_state() {
        let mut sys = Win32SystemState::new();
        sys.fail_mutex_creation = true;

        let mut inst = LibVlcInstance::new("4.0.0");
        inst.set_bool(VAR_ONE_INSTANCE, true);

        let outcome = sys.system_configure(&mut inst, &["a.mp4"]).unwrap();
        assert_eq!(
            outcome,
            ConfigureOutcome::FallbackNormal {
                reason: "mutex couldn't be created".into()
            }
        );
        assert_eq!(inst.logs.last().unwrap().level, LogLevel::Err);

        // Now mutex succeeds as secondary, but IPC window is absent.
        sys.fail_mutex_creation = false;
        sys.named_mutexes.insert(ipc_endpoint_name("4.0.0"));
        let outcome2 = sys.system_configure(&mut inst, &["a.mp4"]).unwrap();
        assert_eq!(
            outcome2,
            ConfigureOutcome::FallbackNormal {
                reason: "couldn't find 1st instance of program".into()
            }
        );
        assert!(sys.held_mutexes.is_empty());
    }
}
