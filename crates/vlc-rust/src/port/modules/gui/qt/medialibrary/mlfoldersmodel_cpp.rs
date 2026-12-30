//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlfoldersmodel.cpp`
//! (with declarations from `mlfoldersmodel.hpp`, `mlhelper.cpp`, and `vlc_media_library.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlfoldersmodel.cpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Queue name used by `MLFoldersModel` for add/remove folder requests.
pub const ML_FOLDER_ADD_QUEUE: &str = "ML_FOLDER_ADD_QUEUE";
/// Queue name used by `MLBannedFoldersModel` for ban/unban folder requests.
pub const ML_FOLDER_BAN_QUEUE: &str = "ML_FOLDER_BAN_QUEUE";

/// Qt `Qt::DisplayRole` constant.
pub const QT_DISPLAY_ROLE: i32 = 0;
/// Qt `Qt::UserRole` constant.
pub const QT_USER_ROLE: i32 = 0x0100;

/// Item data roles exposed by `MLFoldersBaseModel` (`MLFoldersBaseModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum FolderRole {
    DisplayRole = QT_DISPLAY_ROLE,
    Banned = QT_USER_ROLE + 1,
    DisplayUrl = QT_USER_ROLE + 2,
    Mrl = QT_USER_ROLE + 3,
}

impl FolderRole {
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            QT_DISPLAY_ROLE => Some(Self::DisplayRole),
            x if x == QT_USER_ROLE + 1 => Some(Self::Banned),
            x if x == QT_USER_ROLE + 2 => Some(Self::DisplayUrl),
            x if x == QT_USER_ROLE + 3 => Some(Self::Mrl),
            _ => None,
        }
    }
}

/// Operations reported via `operationFailed` (`MLFoldersBaseModel::Operation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum FolderOperation {
    Add = 0,
    Remove = 1,
    Ban = 2,
    Unban = 3,
}

/// Medialibrary event type constants (`enum vlc_ml_event_type` subset).
pub const VLC_ML_EVENT_ENTRY_POINT_ADDED: i32 = 27;
pub const VLC_ML_EVENT_ENTRY_POINT_REMOVED: i32 = 28;
pub const VLC_ML_EVENT_ENTRY_POINT_BANNED: i32 = 29;
pub const VLC_ML_EVENT_ENTRY_POINT_UNBANNED: i32 = 30;

/// Rust representation of `vlc_ml_folder_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: String,
    pub mrl: String,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub duration_ms: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

/// Rust representation of `MLFoldersBaseModel::EntryPoint`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EntryPoint {
    pub mrl: String,
    pub banned: bool,
}

impl EntryPoint {
    pub fn from_folder(entry_point: &VlcMlFolder) -> Self {
        Self {
            mrl: entry_point.mrl.clone(),
            banned: entry_point.banned,
        }
    }
}

impl From<&VlcMlFolder> for EntryPoint {
    fn from(entry_point: &VlcMlFolder) -> Self {
        Self::from_folder(entry_point)
    }
}

/// Rust representation of `vlc_ml_event_t` for entry point notifications.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlEvent {
    EntryPointAdded {
        entry_point: String,
        success: bool,
    },
    EntryPointRemoved {
        entry_point: String,
        success: bool,
    },
    EntryPointBanned {
        entry_point: String,
        success: bool,
    },
    EntryPointUnbanned {
        entry_point: String,
        success: bool,
    },
    Other(i32),
}

impl VlcMlEvent {
    pub const fn event_type(&self) -> i32 {
        match self {
            Self::EntryPointAdded { .. } => VLC_ML_EVENT_ENTRY_POINT_ADDED,
            Self::EntryPointRemoved { .. } => VLC_ML_EVENT_ENTRY_POINT_REMOVED,
            Self::EntryPointBanned { .. } => VLC_ML_EVENT_ENTRY_POINT_BANNED,
            Self::EntryPointUnbanned { .. } => VLC_ML_EVENT_ENTRY_POINT_UNBANNED,
            Self::Other(ty) => *ty,
        }
    }
}

/// Signals emitted by folder models.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum FolderModelSignal {
    CtxChanged,
    OperationFailed {
        op: FolderOperation,
        url: String,
    },
    OnMlEntryPointModified,
    BeginResetModel,
    EndResetModel,
}

/// Parsed URL helper mirroring the subset of `QUrl` used by `mlfoldersmodel.cpp` and `mlhelper.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FolderUrl {
    raw: String,
}

impl FolderUrl {
    /// Mirrors `QUrl::fromUserInput`: accepts a URL with scheme or a local filesystem path.
    pub fn from_user_input(input: &str) -> Option<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }
        if has_url_scheme(trimmed) {
            return Some(Self {
                raw: trimmed.to_string(),
            });
        }
        // Treat bare filesystem paths (Unix `/...`, Windows `C:\...` or `\\...`) as `file://`.
        if trimmed.starts_with('/') || is_windows_drive_path(trimmed) || trimmed.starts_with("\\\\") {
            let normalized = trimmed.replace('\\', "/");
            let file_url = if normalized.starts_with('/') {
                format!("file://{normalized}")
            } else {
                format!("file:///{normalized}")
            };
            return Some(Self { raw: file_url });
        }
        None
    }

    /// Mirrors `QUrl::fromEncoded`.
    pub fn from_encoded(encoded: &str) -> Self {
        Self {
            raw: encoded.to_string(),
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.raw.is_empty() && has_url_scheme(&self.raw)
    }

    pub fn is_local_file(&self) -> bool {
        self.raw
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("file://"))
    }

    /// Mirrors `QUrl::toString(QUrl::FullyEncoded)`.
    pub fn to_fully_encoded(&self) -> String {
        percent_encode_preserving_url(&self.raw)
    }

    /// Mirrors `urlToDisplayString(const QUrl &url)` from `mlhelper.cpp`:
    /// removes password, prefers local file path, normalizes `.` and `..` segments,
    /// and converts separators on local files.
    pub fn to_display_string(&self) -> String {
        if !self.is_valid() {
            return String::new();
        }
        if self.is_local_file() {
            let rest = &self.raw[7..];
            // Strip optional empty/localhost host before path.
            let path = if let Some(stripped) = rest.strip_prefix("localhost/") {
                format!("/{stripped}")
            } else {
                rest.to_string()
            };
            let decoded = percent_decode(&path);
            let normalized = normalize_path_segments(&decoded);
            // Strip leading slash for Windows drive paths like `/C:/Users/...`.
            let local = if normalized.starts_with('/') && is_windows_drive_path(&normalized[1..]) {
                normalized[1..].to_string()
            } else {
                normalized
            };
            #[cfg(windows)]
            {
                return local.replace('/', "\\");
            }
            #[cfg(not(windows))]
            {
                return local;
            }
        }

        let without_pw = strip_url_password(&self.raw);
        let decoded = percent_decode(&without_pw);
        normalize_url_path(&decoded)
    }
}

fn has_url_scheme(s: &str) -> bool {
    let Some(colon) = s.find(':') else {
        return false;
    };
    if colon == 0 {
        return false;
    }
    let scheme = &s[..colon];
    if scheme.len() == 1 && scheme.as_bytes()[0].is_ascii_alphabetic() {
        // Windows drive letter `C:...` is not a URL scheme.
        return false;
    }
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && s[colon + 1..].starts_with("//")
}

fn is_windows_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')
}

fn strip_url_password(url: &str) -> String {
    let Some(scheme_end) = url.find("://") else {
        return url.to_string();
    };
    let after_scheme = &url[scheme_end + 3..];
    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    let Some(at_pos) = authority.rfind('@') else {
        return url.to_string();
    };
    let userinfo = &authority[..at_pos];
    let Some(pw_colon) = userinfo.find(':') else {
        return url.to_string();
    };
    let user = &userinfo[..pw_colon];
    let host_and_rest = &after_scheme[at_pos..];
    format!("{}{}{}", &url[..scheme_end + 3], user, host_and_rest)
}

fn normalize_url_path(url: &str) -> String {
    let Some(scheme_end) = url.find("://") else {
        return normalize_path_segments(url);
    };
    let after_scheme = &url[scheme_end + 3..];
    let Some(path_start) = after_scheme.find('/') else {
        return url.to_string();
    };
    let path_and_tail = &after_scheme[path_start..];
    let tail_start = path_and_tail
        .find(['?', '#'])
        .unwrap_or(path_and_tail.len());
    let path = &path_and_tail[..tail_start];
    let tail = &path_and_tail[tail_start..];
    let norm = normalize_path_segments(path);
    format!(
        "{}{}{}{}",
        &url[..scheme_end + 3],
        &after_scheme[..path_start],
        norm,
        tail
    )
}

fn normalize_path_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode_preserving_url(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' && i + 2 < bytes.len() && hex_val(bytes[i + 1]).is_some() && hex_val(bytes[i + 2]).is_some() {
            out.push('%');
            out.push((bytes[i + 1] as char).to_ascii_uppercase());
            out.push((bytes[i + 2] as char).to_ascii_uppercase());
            i += 3;
            continue;
        }
        if b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'_' | b'.' | b'~' | b':' | b'/' | b'?' | b'#' | b'[' | b']' | b'@'
                    | b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
            )
        {
            out.push(b as char);
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
        i += 1;
    }
    out
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Callback signature for medialibrary event listeners.
pub type MlEventListener = Arc<dyn Fn(&VlcMlEvent) + Send + Sync>;

/// Abstract `MediaLib` backend mirroring `MediaLib` and `vlc_ml_*` C APIs.
pub trait MediaLibBackend: Send + Sync {
    fn register_event_listener(&mut self, listener: MlEventListener) -> u64;
    fn unregister_event_listener(&mut self, handle_id: u64);
    fn reload_folder(&mut self, mrl: &str) -> VlcResult<()>;
    fn list_entry_points(&self) -> Vec<VlcMlFolder>;
    fn list_banned_entry_points(&self) -> Vec<VlcMlFolder>;
    fn add_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()>;
    fn remove_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()>;
    fn ban_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()>;
    fn unban_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()>;
}

/// Deterministic in-memory `MediaLibBackend` supporting entry points, ban lists,
/// operation queue tracking, and event dispatch.
#[derive(Default)]
pub struct InMemoryMediaLib {
    next_listener_id: AtomicU64,
    next_folder_id: i64,
    listeners: HashMap<u64, MlEventListener>,
    folders: Vec<VlcMlFolder>,
    dispatched_queues: Vec<(String, String)>,
}

impl std::fmt::Debug for InMemoryMediaLib {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InMemoryMediaLib")
            .field("listener_count", &self.listeners.len())
            .field("folders", &self.folders)
            .field("dispatched_queues", &self.dispatched_queues)
            .finish()
    }
}

impl InMemoryMediaLib {
    pub fn new() -> Self {
        Self {
            next_listener_id: AtomicU64::new(1),
            next_folder_id: 1,
            listeners: HashMap::new(),
            folders: Vec::new(),
            dispatched_queues: Vec::new(),
        }
    }

    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    pub fn dispatched_queues(&self) -> &[(String, String)] {
        &self.dispatched_queues
    }

    pub fn emit_event(&self, event: &VlcMlEvent) {
        let listeners: Vec<MlEventListener> = self.listeners.values().cloned().collect();
        for cb in listeners {
            cb(event);
        }
    }
}

impl MediaLibBackend for InMemoryMediaLib {
    fn register_event_listener(&mut self, listener: MlEventListener) -> u64 {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        self.listeners.insert(id, listener);
        id
    }

    fn unregister_event_listener(&mut self, handle_id: u64) {
        self.listeners.remove(&handle_id);
    }

    fn reload_folder(&mut self, mrl: &str) -> VlcResult<()> {
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg("mrl must not be empty".to_string()));
        }
        self.dispatched_queues
            .push(("RELOAD".to_string(), mrl.to_string()));
        Ok(())
    }

    fn list_entry_points(&self) -> Vec<VlcMlFolder> {
        self.folders
            .iter()
            .filter(|f| !f.banned)
            .cloned()
            .collect()
    }

    fn list_banned_entry_points(&self) -> Vec<VlcMlFolder> {
        self.folders
            .iter()
            .filter(|f| f.banned)
            .cloned()
            .collect()
    }

    fn add_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()> {
        self.dispatched_queues
            .push((queue.to_string(), mrl.to_string()));
        if mrl.is_empty() {
            self.emit_event(&VlcMlEvent::EntryPointAdded {
                entry_point: mrl.to_string(),
                success: false,
            });
            return Err(VlcError::InvalidArg("empty folder mrl".to_string()));
        }
        if !self.folders.iter().any(|f| f.mrl == mrl && !f.banned) {
            let id = self.next_folder_id;
            self.next_folder_id += 1;
            self.folders.push(VlcMlFolder {
                id,
                name: mrl.to_string(),
                mrl: mrl.to_string(),
                present: true,
                banned: false,
                ..VlcMlFolder::default()
            });
        }
        self.emit_event(&VlcMlEvent::EntryPointAdded {
            entry_point: mrl.to_string(),
            success: true,
        });
        Ok(())
    }

    fn remove_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()> {
        self.dispatched_queues
            .push((queue.to_string(), mrl.to_string()));
        let before = self.folders.len();
        self.folders.retain(|f| f.mrl != mrl);
        let removed = self.folders.len() < before;
        self.emit_event(&VlcMlEvent::EntryPointRemoved {
            entry_point: mrl.to_string(),
            success: removed,
        });
        if removed {
            Ok(())
        } else {
            Err(VlcError::NotFound(mrl.to_string()))
        }
    }

    fn ban_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()> {
        self.dispatched_queues
            .push((queue.to_string(), mrl.to_string()));
        if mrl.is_empty() {
            self.emit_event(&VlcMlEvent::EntryPointBanned {
                entry_point: mrl.to_string(),
                success: false,
            });
            return Err(VlcError::InvalidArg("empty folder mrl".to_string()));
        }
        if let Some(folder) = self.folders.iter_mut().find(|f| f.mrl == mrl) {
            folder.banned = true;
        } else {
            let id = self.next_folder_id;
            self.next_folder_id += 1;
            self.folders.push(VlcMlFolder {
                id,
                name: mrl.to_string(),
                mrl: mrl.to_string(),
                present: true,
                banned: true,
                ..VlcMlFolder::default()
            });
        }
        self.emit_event(&VlcMlEvent::EntryPointBanned {
            entry_point: mrl.to_string(),
            success: true,
        });
        Ok(())
    }

    fn unban_folder(&mut self, mrl: &str, queue: &str) -> VlcResult<()> {
        self.dispatched_queues
            .push((queue.to_string(), mrl.to_string()));
        let mut found = false;
        for folder in &mut self.folders {
            if folder.mrl == mrl && folder.banned {
                folder.banned = false;
                found = true;
            }
        }
        self.emit_event(&VlcMlEvent::EntryPointUnbanned {
            entry_point: mrl.to_string(),
            success: found,
        });
        if found {
            Ok(())
        } else {
            Err(VlcError::NotFound(mrl.to_string()))
        }
    }
}

/// Shared `MainCtx` handle holding the `MediaLibBackend`.
#[derive(Clone)]
pub struct MainCtx {
    media_lib: Arc<Mutex<dyn MediaLibBackend>>,
}

impl MainCtx {
    pub fn new(media_lib: Arc<Mutex<dyn MediaLibBackend>>) -> Self {
        Self { media_lib }
    }

    pub fn get_media_library(&self) -> Arc<Mutex<dyn MediaLibBackend>> {
        Arc::clone(&self.media_lib)
    }
}

/// RAII event callback handle mirroring `MLFoldersBaseModel::EventCallbackPtr`.
struct MlEventHandle {
    handle_id: u64,
    media_lib: Arc<Mutex<dyn MediaLibBackend>>,
}

impl Drop for MlEventHandle {
    fn drop(&mut self) {
        if let Ok(mut ml) = self.media_lib.lock() {
            ml.unregister_event_listener(self.handle_id);
        }
    }
}

/// List query selector replacing the C function pointer passed to `updateImpl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum FolderListKind {
    EntryPoints,
    BannedEntryPoints,
}

/// Base model state shared by `MLFoldersModel` and `MLBannedFoldersModel`
/// (`MLFoldersBaseModel`).
pub struct MLFoldersBaseModel {
    mrls: Vec<EntryPoint>,
    media_lib: Option<Arc<Mutex<dyn MediaLibBackend>>>,
    ctx: Option<MainCtx>,
    ml_event_handle: Option<MlEventHandle>,
    update_pending: bool,
    pending_events: Arc<Mutex<Vec<VlcMlEvent>>>,
    signals: Arc<Mutex<Vec<FolderModelSignal>>>,
}

impl Default for MLFoldersBaseModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MLFoldersBaseModel {
    pub fn new() -> Self {
        Self {
            mrls: Vec::new(),
            media_lib: None,
            ctx: None,
            ml_event_handle: None,
            update_pending: false,
            pending_events: Arc::new(Mutex::new(Vec::new())),
            signals: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.ctx.as_ref()
    }

    pub fn is_update_pending(&self) -> bool {
        self.update_pending
    }

    pub fn entry_points(&self) -> &[EntryPoint] {
        &self.mrls
    }

    /// Drains recorded signals emitted by the model.
    pub fn take_signals(&self) -> Vec<FolderModelSignal> {
        let mut guard = self.signals.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    fn emit_signal(&self, sig: FolderModelSignal) {
        let mut guard = self.signals.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(sig);
    }

    /// Sets or clears the `MainCtx`, updating the medialibrary listener handle
    /// in the exact order required by `MLFoldersBaseModel::setCtx`.
    fn set_ctx_internal(&mut self, ctx: Option<MainCtx>, list_kind: FolderListKind) {
        if let Some(new_ctx) = ctx {
            let ml = new_ctx.get_media_library();
            self.ctx = Some(new_ctx);
            self.media_lib = Some(Arc::clone(&ml));

            let pending = Arc::clone(&self.pending_events);
            let handle_id = {
                let mut guard = ml.lock().unwrap_or_else(|e| e.into_inner());
                guard.register_event_listener(Arc::new(move |ev| {
                    let mut q = pending.lock().unwrap_or_else(|e| e.into_inner());
                    q.push(ev.clone());
                }))
            };
            self.ml_event_handle = Some(MlEventHandle {
                handle_id,
                media_lib: ml,
            });
        } else {
            self.ctx = None;
            // Reset *before* setting media_lib to None.
            self.ml_event_handle = None;
            self.media_lib = None;
        }
        self.update_impl(list_kind);
        self.emit_signal(FolderModelSignal::CtxChanged);
    }

    /// `MLFoldersBaseModel::rowCount`.
    pub fn row_count(&self) -> usize {
        self.mrls.len()
    }

    /// `MLFoldersBaseModel::data`.
    pub fn data(&self, row: usize, role: i32) -> Option<VlcValue> {
        let entry = self.mrls.get(row)?;
        match FolderRole::from_raw(role)? {
            FolderRole::Banned => Some(VlcValue::Bool(entry.banned)),
            FolderRole::Mrl => Some(VlcValue::String(entry.mrl.clone())),
            FolderRole::DisplayRole | FolderRole::DisplayUrl => {
                let url = FolderUrl::from_user_input(&entry.mrl)?;
                if !url.is_valid() {
                    return None;
                }
                Some(VlcValue::String(url.to_display_string()))
            }
        }
    }

    /// `MLFoldersBaseModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(3);
        roles.insert(FolderRole::DisplayUrl as i32, "display_url");
        roles.insert(FolderRole::Banned as i32, "banned");
        roles.insert(FolderRole::Mrl as i32, "url");
        roles
    }

    /// `MLFoldersBaseModel::reload`.
    pub fn reload(&self, row: usize) -> VlcResult<()> {
        let entry = self
            .mrls
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of range")))?;
        let ml = self.media_lib.as_ref().ok_or(VlcError::NoObj)?;
        let mut guard = ml.lock().unwrap_or_else(|e| e.into_inner());
        guard.reload_folder(&entry.mrl)
    }

    /// `MLFoldersBaseModel::updateImpl`.
    fn update_impl(&mut self, list_kind: FolderListKind) {
        if self.update_pending {
            return;
        }
        self.update_pending = true;

        let new_entries = if let Some(ml) = &self.media_lib {
            let guard = ml.lock().unwrap_or_else(|e| e.into_inner());
            let folders = match list_kind {
                FolderListKind::EntryPoints => guard.list_entry_points(),
                FolderListKind::BannedEntryPoints => guard.list_banned_entry_points(),
            };
            folders.iter().map(EntryPoint::from_folder).collect()
        } else {
            Vec::new()
        };

        self.emit_signal(FolderModelSignal::BeginResetModel);
        self.mrls = new_entries;
        self.update_pending = false;
        self.emit_signal(FolderModelSignal::EndResetModel);
    }

    /// Drains any events queued by the medialibrary callback listener and runs `on_ml_event`.
    fn process_pending_events_with<F>(&mut self, list_kind: FolderListKind, failed_fn: F)
    where
        F: Fn(&Self, &VlcMlEvent) -> bool,
    {
        let events: Vec<VlcMlEvent> = {
            let mut guard = self
                .pending_events
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *guard)
        };
        for ev in &events {
            self.on_ml_event_with(ev, list_kind, &failed_fn);
        }
    }

    /// `MLFoldersBaseModel::onMlEvent`.
    fn on_ml_event_with<F>(&mut self, event: &VlcMlEvent, list_kind: FolderListKind, failed_fn: &F)
    where
        F: Fn(&Self, &VlcMlEvent) -> bool,
    {
        let ty = event.event_type();
        if ty == VLC_ML_EVENT_ENTRY_POINT_ADDED
            || ty == VLC_ML_EVENT_ENTRY_POINT_REMOVED
            || ty == VLC_ML_EVENT_ENTRY_POINT_UNBANNED
            || ty == VLC_ML_EVENT_ENTRY_POINT_BANNED
        {
            if !failed_fn(self, event) {
                self.emit_signal(FolderModelSignal::OnMlEntryPointModified);
                self.update_impl(list_kind);
            }
        }
    }
}

/// Shared trait implemented by `MLFoldersModel` and `MLBannedFoldersModel`.
pub trait FoldersModelOps {
    fn base(&self) -> &MLFoldersBaseModel;
    fn base_mut(&mut self) -> &mut MLFoldersBaseModel;
    fn set_ctx(&mut self, ctx: Option<MainCtx>);
    fn update(&mut self);
    fn failed(&self, event: &VlcMlEvent) -> bool;
    fn add(&mut self, mrl: &FolderUrl) -> VlcResult<()>;
    fn remove(&mut self, mrl: &FolderUrl) -> VlcResult<()>;

    fn row_count(&self) -> usize {
        self.base().row_count()
    }

    fn data(&self, row: usize, role: i32) -> Option<VlcValue> {
        self.base().data(row, role)
    }

    fn role_names(&self) -> HashMap<i32, &'static str> {
        self.base().role_names()
    }

    fn reload(&self, row: usize) -> VlcResult<()> {
        self.base().reload(row)
    }

    /// `MLFoldersBaseModel::removeAt`.
    fn remove_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.row_count() {
            return Err(VlcError::InvalidArg(format!(
                "index {index} out of bounds (len={})",
                self.row_count()
            )));
        }
        let Some(VlcValue::String(mrl)) = self.data(index, FolderRole::Mrl as i32) else {
            return Err(VlcError::NotFound("missing MRL at index".to_string()));
        };
        let url = FolderUrl::from_user_input(&mrl).unwrap_or_else(|| FolderUrl::from_encoded(&mrl));
        self.remove(&url)
    }
}

/// Model managing active (non-banned) medialibrary entry points (`MLFoldersModel`).
#[derive(Default)]
pub struct MLFoldersModel {
    base: MLFoldersBaseModel,
}

impl MLFoldersModel {
    pub fn new() -> Self {
        Self {
            base: MLFoldersBaseModel::new(),
        }
    }

    pub fn on_ml_event(&mut self, event: &VlcMlEvent) {
        self.base
            .on_ml_event_with(event, FolderListKind::EntryPoints, &Self::failed_on_base);
    }

    pub fn process_pending_events(&mut self) {
        self.base
            .process_pending_events_with(FolderListKind::EntryPoints, Self::failed_on_base);
    }

    fn failed_on_base(base: &MLFoldersBaseModel, event: &VlcMlEvent) -> bool {
        match event {
            VlcMlEvent::EntryPointAdded {
                entry_point,
                success,
            } if !success => {
                let url = FolderUrl::from_encoded(entry_point).to_fully_encoded();
                base.emit_signal(FolderModelSignal::OperationFailed {
                    op: FolderOperation::Add,
                    url,
                });
                true
            }
            VlcMlEvent::EntryPointRemoved {
                entry_point,
                success,
            } if !success => {
                let url = FolderUrl::from_encoded(entry_point).to_fully_encoded();
                base.emit_signal(FolderModelSignal::OperationFailed {
                    op: FolderOperation::Remove,
                    url,
                });
                true
            }
            _ => false,
        }
    }
}

impl FoldersModelOps for MLFoldersModel {
    fn base(&self) -> &MLFoldersBaseModel {
        &self.base
    }

    fn base_mut(&mut self) -> &mut MLFoldersBaseModel {
        &mut self.base
    }

    fn set_ctx(&mut self, ctx: Option<MainCtx>) {
        self.base.set_ctx_internal(ctx, FolderListKind::EntryPoints);
    }

    fn update(&mut self) {
        self.base.update_impl(FolderListKind::EntryPoints);
    }

    fn failed(&self, event: &VlcMlEvent) -> bool {
        Self::failed_on_base(&self.base, event)
    }

    fn remove(&mut self, mrl: &FolderUrl) -> VlcResult<()> {
        let res = {
            let ml = self.base.media_lib.as_ref().ok_or(VlcError::NoObj)?;
            let encoded = mrl.to_fully_encoded();
            let mut guard = ml.lock().unwrap_or_else(|e| e.into_inner());
            guard.remove_folder(&encoded, ML_FOLDER_ADD_QUEUE)
        };
        self.process_pending_events();
        res
    }

    fn add(&mut self, mrl: &FolderUrl) -> VlcResult<()> {
        let res = {
            let ml = self.base.media_lib.as_ref().ok_or(VlcError::NoObj)?;
            let encoded = mrl.to_fully_encoded();
            let mut guard = ml.lock().unwrap_or_else(|e| e.into_inner());
            guard.add_folder(&encoded, ML_FOLDER_ADD_QUEUE)
        };
        self.process_pending_events();
        res
    }
}

/// Model managing banned medialibrary entry points (`MLBannedFoldersModel`).
#[derive(Default)]
pub struct MLBannedFoldersModel {
    base: MLFoldersBaseModel,
}

impl MLBannedFoldersModel {
    pub fn new() -> Self {
        Self {
            base: MLFoldersBaseModel::new(),
        }
    }

    pub fn on_ml_event(&mut self, event: &VlcMlEvent) {
        self.base.on_ml_event_with(
            event,
            FolderListKind::BannedEntryPoints,
            &Self::failed_on_base,
        );
    }

    pub fn process_pending_events(&mut self) {
        self.base
            .process_pending_events_with(FolderListKind::BannedEntryPoints, Self::failed_on_base);
    }

    fn failed_on_base(base: &MLFoldersBaseModel, event: &VlcMlEvent) -> bool {
        match event {
            VlcMlEvent::EntryPointBanned {
                entry_point,
                success,
            } if !success => {
                let url = FolderUrl::from_encoded(entry_point).to_fully_encoded();
                base.emit_signal(FolderModelSignal::OperationFailed {
                    op: FolderOperation::Ban,
                    url,
                });
                true
            }
            VlcMlEvent::EntryPointUnbanned {
                entry_point,
                success,
            } if !success => {
                let url = FolderUrl::from_encoded(entry_point).to_fully_encoded();
                base.emit_signal(FolderModelSignal::OperationFailed {
                    op: FolderOperation::Unban,
                    url,
                });
                true
            }
            _ => false,
        }
    }
}

impl FoldersModelOps for MLBannedFoldersModel {
    fn base(&self) -> &MLFoldersBaseModel {
        &self.base
    }

    fn base_mut(&mut self) -> &mut MLFoldersBaseModel {
        &mut self.base
    }

    fn set_ctx(&mut self, ctx: Option<MainCtx>) {
        self.base
            .set_ctx_internal(ctx, FolderListKind::BannedEntryPoints);
    }

    fn update(&mut self) {
        self.base.update_impl(FolderListKind::BannedEntryPoints);
    }

    fn failed(&self, event: &VlcMlEvent) -> bool {
        Self::failed_on_base(&self.base, event)
    }

    fn remove(&mut self, mrl: &FolderUrl) -> VlcResult<()> {
        let res = {
            let ml = self.base.media_lib.as_ref().ok_or(VlcError::NoObj)?;
            let encoded = mrl.to_fully_encoded();
            let mut guard = ml.lock().unwrap_or_else(|e| e.into_inner());
            guard.unban_folder(&encoded, ML_FOLDER_BAN_QUEUE)
        };
        self.process_pending_events();
        res
    }

    fn add(&mut self, mrl: &FolderUrl) -> VlcResult<()> {
        let res = {
            let ml = self.base.media_lib.as_ref().ok_or(VlcError::NoObj)?;
            let encoded = mrl.to_fully_encoded();
            let mut guard = ml.lock().unwrap_or_else(|e| e.into_inner());
            guard.ban_folder(&encoded, ML_FOLDER_BAN_QUEUE)
        };
        self.process_pending_events();
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_and_constants_match_upstream() {
        let model = MLFoldersModel::new();
        let names = model.role_names();
        assert_eq!(names.get(&(FolderRole::DisplayUrl as i32)), Some(&"display_url"));
        assert_eq!(names.get(&(FolderRole::Banned as i32)), Some(&"banned"));
        assert_eq!(names.get(&(FolderRole::Mrl as i32)), Some(&"url"));
        assert_eq!(ML_FOLDER_ADD_QUEUE, "ML_FOLDER_ADD_QUEUE");
        assert_eq!(ML_FOLDER_BAN_QUEUE, "ML_FOLDER_BAN_QUEUE");
    }

    #[test]
    fn folders_model_add_remove_at_and_ctx_lifecycle() {
        let ml = Arc::new(Mutex::new(InMemoryMediaLib::new()));
        let ctx = MainCtx::new(ml.clone());

        let mut model = MLFoldersModel::new();
        model.set_ctx(Some(ctx));
        assert_eq!(ml.lock().unwrap().listener_count(), 1);
        assert_eq!(model.row_count(), 0);

        let url = FolderUrl::from_user_input("file:///media/music%20lib/../music%20lib").unwrap();
        model.add(&url).unwrap();
        assert_eq!(model.row_count(), 1);
        assert_eq!(
            model.data(0, FolderRole::Banned as i32),
            Some(VlcValue::Bool(false))
        );
        assert_eq!(
            model.data(0, FolderRole::Mrl as i32),
            Some(VlcValue::String("file:///media/music%20lib/../music%20lib".to_string()))
        );
        assert!(matches!(
            model.data(0, FolderRole::DisplayUrl as i32),
            Some(VlcValue::String(ref s)) if s.contains("music lib") && !s.contains("..")
        ));

        model.reload(0).unwrap();
        model.remove_at(0).unwrap();
        assert_eq!(model.row_count(), 0);

        model.set_ctx(None);
        assert_eq!(ml.lock().unwrap().listener_count(), 0);
        let signals = model.base().take_signals();
        assert!(signals.contains(&FolderModelSignal::CtxChanged));
        assert!(signals.contains(&FolderModelSignal::OnMlEntryPointModified));
    }

    #[test]
    fn banned_folders_model_ban_unban_and_failure_signals() {
        let ml = Arc::new(Mutex::new(InMemoryMediaLib::new()));
        let ctx = MainCtx::new(ml.clone());

        let mut banned_model = MLBannedFoldersModel::new();
        banned_model.set_ctx(Some(ctx));

        let url = FolderUrl::from_user_input("smb://user:secret@nas/videos/./clips").unwrap();
        assert_eq!(
            url.to_display_string(),
            "smb://user@nas/videos/clips".to_string()
        );

        banned_model.add(&url).unwrap();
        assert_eq!(banned_model.row_count(), 1);
        assert_eq!(
            banned_model.data(0, FolderRole::Banned as i32),
            Some(VlcValue::Bool(true))
        );

        banned_model.remove(&url).unwrap();
        assert_eq!(banned_model.row_count(), 0);

        // Removing a non-existent banned folder triggers EntryPointUnbanned(false) -> OperationFailed(Unban).
        let missing = FolderUrl::from_encoded("file:///nonexistent");
        assert!(banned_model.remove(&missing).is_err());
        let signals = banned_model.base().take_signals();
        assert!(signals.iter().any(|s| matches!(
            s,
            FolderModelSignal::OperationFailed {
                op: FolderOperation::Unban,
                url
            } if url == "file:///nonexistent"
        )));
    }

    #[test]
    fn folders_model_failure_events_and_queue_tracking() {
        let ml = Arc::new(Mutex::new(InMemoryMediaLib::new()));
        let ctx = MainCtx::new(ml.clone());
        let mut model = MLFoldersModel::new();
        model.set_ctx(Some(ctx));

        let empty = FolderUrl::from_encoded("");
        assert!(model.add(&empty).is_err());
        let signals = model.base().take_signals();
        assert!(signals.iter().any(|s| matches!(
            s,
            FolderModelSignal::OperationFailed {
                op: FolderOperation::Add,
                url
            } if url.is_empty()
        )));

        let remove_fail = VlcMlEvent::EntryPointRemoved {
            entry_point: "file:///missing%20dir".to_string(),
            success: false,
        };
        assert!(model.failed(&remove_fail));
        let signals = model.base().take_signals();
        assert!(signals.iter().any(|s| matches!(
            s,
            FolderModelSignal::OperationFailed {
                op: FolderOperation::Remove,
                url
            } if url == "file:///missing%20dir"
        )));
    }
}
