//! Pure-Rust port of `videolan/vlc` `lib/dialog.c` (LibVLC dialog API).
//!
//! Upstream source: `lib/dialog.c` (~182 LOC)
//!
//! # License / Provenance
//! Copyright © 2016 VLC authors and VideoLAN.
//! Ported from `videolan/vlc` under the GNU Lesser General Public License
//! version 2.1 or later (LGPL-2.1-or-later) / GNU General Public License
//! version 2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::sync::{Arc, Mutex};

use crate::prelude::{VlcError, VlcResult};

/// Type-erased opaque user/context pointer equivalent to C `void *`.
pub type OpaqueData = Arc<dyn Any + Send + Sync>;

/// LibVLC question dialog severity (`libvlc_dialog_question_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDialogQuestionType {
    #[default]
    Normal = 0,
    Warning = 1,
    Critical = 2,
}

pub const LIBVLC_DIALOG_QUESTION_NORMAL: LibvlcDialogQuestionType =
    LibvlcDialogQuestionType::Normal;
pub const LIBVLC_DIALOG_QUESTION_WARNING: LibvlcDialogQuestionType =
    LibvlcDialogQuestionType::Warning;
pub const LIBVLC_DIALOG_QUESTION_CRITICAL: LibvlcDialogQuestionType =
    LibvlcDialogQuestionType::Critical;

/// Core VLC question dialog severity (`vlc_dialog_question_type`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDialogQuestionType {
    #[default]
    Normal = 0,
    Warning = 1,
    Critical = 2,
}

pub const VLC_DIALOG_QUESTION_NORMAL: VlcDialogQuestionType = VlcDialogQuestionType::Normal;
pub const VLC_DIALOG_QUESTION_WARNING: VlcDialogQuestionType = VlcDialogQuestionType::Warning;
pub const VLC_DIALOG_QUESTION_CRITICAL: VlcDialogQuestionType = VlcDialogQuestionType::Critical;

/// Converts a core `vlc_dialog_question_type` into a `libvlc_dialog_question_type`.
pub const fn vlc_to_libvlc_dialog_question_type(
    i_type: VlcDialogQuestionType,
) -> LibvlcDialogQuestionType {
    match i_type {
        VlcDialogQuestionType::Normal => LibvlcDialogQuestionType::Normal,
        VlcDialogQuestionType::Warning => LibvlcDialogQuestionType::Warning,
        VlcDialogQuestionType::Critical => LibvlcDialogQuestionType::Critical,
    }
}

/// Kind of active dialog associated with a `VlcDialogId`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDialogKind {
    Login,
    Question,
    Progress,
}

/// Recorded response or dismissal for a `VlcDialogId`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcDialogAnswer {
    Login {
        username: String,
        password: String,
        store: bool,
    },
    Action(i32),
    Dismissed,
}

#[derive(Debug)]
struct VlcDialogIdState {
    kind: VlcDialogKind,
    cancelled: bool,
    context: Option<OpaqueData>,
    answer: Option<VlcDialogAnswer>,
}

/// Opaque handle representing an active core VLC dialog (`vlc_dialog_id`).
#[derive(Debug, Clone)]
pub struct VlcDialogId {
    state: Arc<Mutex<VlcDialogIdState>>,
}

/// Opaque handle representing a LibVLC dialog (`libvlc_dialog_id`).
pub type LibvlcDialogId = VlcDialogId;

impl VlcDialogId {
    /// Creates a new active dialog identifier of the given kind.
    pub fn new(kind: VlcDialogKind) -> Self {
        Self {
            state: Arc::new(Mutex::new(VlcDialogIdState {
                kind,
                cancelled: false,
                context: None,
                answer: None,
            })),
        }
    }

    /// Returns the dialog kind (`Login`, `Question`, or `Progress`).
    pub fn kind(&self) -> VlcDialogKind {
        self.state.lock().expect("dialog id mutex poisoned").kind
    }

    /// Marks the dialog as cancelled by the core.
    pub fn mark_cancelled(&self) {
        self.state.lock().expect("dialog id mutex poisoned").cancelled = true;
    }

    /// Returns `true` if the dialog has been marked cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.state.lock().expect("dialog id mutex poisoned").cancelled
    }

    /// Returns a clone of the posted answer or dismissal, if any.
    pub fn answer(&self) -> Option<VlcDialogAnswer> {
        self.state
            .lock()
            .expect("dialog id mutex poisoned")
            .answer
            .clone()
    }
}

/// Callback invoked when a login dialog needs to be displayed (`libvlc_dialog_cbs::pf_display_login`).
pub type LibvlcDisplayLoginCb =
    Arc<dyn Fn(Option<&OpaqueData>, &LibvlcDialogId, &str, &str, &str, bool) + Send + Sync>;

/// Callback invoked when a question dialog needs to be displayed (`libvlc_dialog_cbs::pf_display_question`).
pub type LibvlcDisplayQuestionCb = Arc<
    dyn Fn(
            Option<&OpaqueData>,
            &LibvlcDialogId,
            &str,
            &str,
            LibvlcDialogQuestionType,
            &str,
            Option<&str>,
            Option<&str>,
        ) + Send
        + Sync,
>;

/// Callback invoked when a progress dialog needs to be displayed (`libvlc_dialog_cbs::pf_display_progress`).
pub type LibvlcDisplayProgressCb =
    Arc<dyn Fn(Option<&OpaqueData>, &LibvlcDialogId, &str, &str, bool, f32, Option<&str>) + Send + Sync>;

/// Callback invoked when a displayed dialog needs to be cancelled (`libvlc_dialog_cbs::pf_cancel`).
pub type LibvlcCancelCb = Arc<dyn Fn(Option<&OpaqueData>, &LibvlcDialogId) + Send + Sync>;

/// Callback invoked when a progress dialog needs to be updated (`libvlc_dialog_cbs::pf_update_progress`).
pub type LibvlcUpdateProgressCb =
    Arc<dyn Fn(Option<&OpaqueData>, &LibvlcDialogId, f32, &str) + Send + Sync>;

/// Callback invoked when an error message needs to be displayed (`libvlc_dialog_error_cbs`).
pub type LibvlcDialogErrorCb = Arc<dyn Fn(Option<&OpaqueData>, &str, &str) + Send + Sync>;

/// Dialog callbacks to be implemented by a LibVLC consumer (`libvlc_dialog_cbs`).
#[derive(Clone, Default)]
pub struct LibvlcDialogCbs {
    /// Version of struct `libvlc_dialog_cbs` (must be `0`).
    pub version: u32,
    pub pf_display_login: Option<LibvlcDisplayLoginCb>,
    pub pf_display_question: Option<LibvlcDisplayQuestionCb>,
    pub pf_display_progress: Option<LibvlcDisplayProgressCb>,
    pub pf_cancel: Option<LibvlcCancelCb>,
    pub pf_update_progress: Option<LibvlcUpdateProgressCb>,
}

/// Core VLC login display callback (`vlc_dialog_cbs::pf_display_login`).
pub type VlcDisplayLoginCb =
    Arc<dyn Fn(Option<&OpaqueData>, &VlcDialogId, &str, &str, &str, bool) + Send + Sync>;

/// Core VLC question display callback (`vlc_dialog_cbs::pf_display_question`).
pub type VlcDisplayQuestionCb = Arc<
    dyn Fn(
            Option<&OpaqueData>,
            &VlcDialogId,
            &str,
            &str,
            VlcDialogQuestionType,
            &str,
            Option<&str>,
            Option<&str>,
        ) + Send
        + Sync,
>;

/// Core VLC progress display callback (`vlc_dialog_cbs::pf_display_progress`).
pub type VlcDisplayProgressCb =
    Arc<dyn Fn(Option<&OpaqueData>, &VlcDialogId, &str, &str, bool, f32, Option<&str>) + Send + Sync>;

/// Core VLC cancel callback (`vlc_dialog_cbs::pf_cancel`).
pub type VlcCancelCb = Arc<dyn Fn(Option<&OpaqueData>, &VlcDialogId) + Send + Sync>;

/// Core VLC progress update callback (`vlc_dialog_cbs::pf_update_progress`).
pub type VlcUpdateProgressCb =
    Arc<dyn Fn(Option<&OpaqueData>, &VlcDialogId, f32, &str) + Send + Sync>;

/// Core VLC error callback (`vlc_dialog_error_cbs`).
pub type VlcDialogErrorCb = Arc<dyn Fn(Option<&OpaqueData>, &str, &str) + Send + Sync>;

/// Core VLC dialog callback table (`vlc_dialog_cbs`).
#[derive(Clone, Default)]
pub struct VlcDialogCbs {
    pub pf_display_login: Option<VlcDisplayLoginCb>,
    pub pf_display_question: Option<VlcDisplayQuestionCb>,
    pub pf_display_progress: Option<VlcDisplayProgressCb>,
    pub pf_cancel: Option<VlcCancelCb>,
    pub pf_update_progress: Option<VlcUpdateProgressCb>,
}

/// Registered LibVLC dialog callbacks and user data (`libvlc_instance_t::dialog`).
#[derive(Clone, Default)]
pub struct LibvlcDialogState {
    pub cbs: LibvlcDialogCbs,
    pub data: Option<OpaqueData>,
}

/// Core dialog provider registry stored on `LibvlcInt`.
#[derive(Clone, Default)]
pub struct VlcDialogProvider {
    pub cbs: Option<VlcDialogCbs>,
    pub data: Option<OpaqueData>,
    pub error_cb: Option<VlcDialogErrorCb>,
    pub error_data: Option<OpaqueData>,
}

/// Internal core VLC instance handle (`libvlc_int_t`).
#[derive(Default)]
pub struct LibvlcInt {
    provider: Mutex<VlcDialogProvider>,
}

impl LibvlcInt {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a snapshot of the registered dialog provider state.
    pub fn dialog_provider(&self) -> VlcDialogProvider {
        self.provider
            .lock()
            .expect("dialog provider mutex poisoned")
            .clone()
    }

    /// Dispatches a login dialog through the registered core callbacks.
    pub fn trigger_login(
        &self,
        title: &str,
        text: &str,
        default_username: &str,
        ask_store: bool,
    ) -> Option<VlcDialogId> {
        let (cb, data) = {
            let guard = self.provider.lock().expect("dialog provider mutex poisoned");
            let cb = guard
                .cbs
                .as_ref()
                .and_then(|c| c.pf_display_login.clone())?;
            (cb, guard.data.clone())
        };
        let id = VlcDialogId::new(VlcDialogKind::Login);
        cb(data.as_ref(), &id, title, text, default_username, ask_store);
        Some(id)
    }

    /// Dispatches a question dialog through the registered core callbacks.
    pub fn trigger_question(
        &self,
        title: &str,
        text: &str,
        qtype: VlcDialogQuestionType,
        cancel: &str,
        action1: Option<&str>,
        action2: Option<&str>,
    ) -> Option<VlcDialogId> {
        let (cb, data) = {
            let guard = self.provider.lock().expect("dialog provider mutex poisoned");
            let cb = guard
                .cbs
                .as_ref()
                .and_then(|c| c.pf_display_question.clone())?;
            (cb, guard.data.clone())
        };
        let id = VlcDialogId::new(VlcDialogKind::Question);
        cb(data.as_ref(), &id, title, text, qtype, cancel, action1, action2);
        Some(id)
    }

    /// Dispatches a progress dialog through the registered core callbacks.
    pub fn trigger_progress(
        &self,
        title: &str,
        text: &str,
        indeterminate: bool,
        position: f32,
        cancel: Option<&str>,
    ) -> Option<VlcDialogId> {
        let (cb, data) = {
            let guard = self.provider.lock().expect("dialog provider mutex poisoned");
            let cb = guard
                .cbs
                .as_ref()
                .and_then(|c| c.pf_display_progress.clone())?;
            (cb, guard.data.clone())
        };
        let id = VlcDialogId::new(VlcDialogKind::Progress);
        cb(
            data.as_ref(),
            &id,
            title,
            text,
            indeterminate,
            position,
            cancel,
        );
        Some(id)
    }

    /// Dispatches a progress update through the registered core callbacks.
    pub fn trigger_update_progress(&self, id: &VlcDialogId, position: f32, text: &str) -> bool {
        let (cb, data) = {
            let guard = self.provider.lock().expect("dialog provider mutex poisoned");
            let Some(cb) = guard
                .cbs
                .as_ref()
                .and_then(|c| c.pf_update_progress.clone())
            else {
                return false;
            };
            (cb, guard.data.clone())
        };
        cb(data.as_ref(), id, position, text);
        true
    }

    /// Marks `id` cancelled and invokes the registered cancel callback.
    pub fn trigger_cancel(&self, id: &VlcDialogId) -> bool {
        id.mark_cancelled();
        let (cb, data) = {
            let guard = self.provider.lock().expect("dialog provider mutex poisoned");
            let Some(cb) = guard.cbs.as_ref().and_then(|c| c.pf_cancel.clone()) else {
                return false;
            };
            (cb, guard.data.clone())
        };
        cb(data.as_ref(), id);
        true
    }

    /// Dispatches an error message through the registered error callback.
    pub fn trigger_error(&self, title: &str, text: &str) -> bool {
        let (cb, data) = {
            let guard = self.provider.lock().expect("dialog provider mutex poisoned");
            let Some(cb) = guard.error_cb.clone() else {
                return false;
            };
            (cb, guard.error_data.clone())
        };
        cb(data.as_ref(), title, text);
        true
    }
}

/// Public LibVLC instance handle (`libvlc_instance_t`).
#[derive(Clone, Default)]
pub struct LibvlcInstance {
    pub p_libvlc_int: Arc<LibvlcInt>,
    pub dialog: Arc<Mutex<LibvlcDialogState>>,
}

impl LibvlcInstance {
    pub fn new() -> Self {
        Self::default()
    }
}

fn downcast_dialog_state(p_data: Option<&OpaqueData>) -> Option<LibvlcDialogState> {
    let opaque = p_data?;
    let slot = opaque.downcast_ref::<Arc<Mutex<LibvlcDialogState>>>()?;
    Some(slot.lock().expect("libvlc dialog mutex poisoned").clone())
}

fn display_login_cb(
    p_data: Option<&OpaqueData>,
    p_id: &VlcDialogId,
    psz_title: &str,
    psz_text: &str,
    psz_default_username: &str,
    b_ask_store: bool,
) {
    if let Some(state) = downcast_dialog_state(p_data) {
        if let Some(cb) = state.cbs.pf_display_login {
            cb(
                state.data.as_ref(),
                p_id,
                psz_title,
                psz_text,
                psz_default_username,
                b_ask_store,
            );
        }
    }
}

fn display_question_cb(
    p_data: Option<&OpaqueData>,
    p_id: &VlcDialogId,
    psz_title: &str,
    psz_text: &str,
    i_type: VlcDialogQuestionType,
    psz_cancel: &str,
    psz_action1: Option<&str>,
    psz_action2: Option<&str>,
) {
    if let Some(state) = downcast_dialog_state(p_data) {
        if let Some(cb) = state.cbs.pf_display_question {
            let i_ltype = vlc_to_libvlc_dialog_question_type(i_type);
            cb(
                state.data.as_ref(),
                p_id,
                psz_title,
                psz_text,
                i_ltype,
                psz_cancel,
                psz_action1,
                psz_action2,
            );
        }
    }
}

fn display_progress_cb(
    p_data: Option<&OpaqueData>,
    p_id: &VlcDialogId,
    psz_title: &str,
    psz_text: &str,
    b_indeterminate: bool,
    f_position: f32,
    psz_cancel: Option<&str>,
) {
    if let Some(state) = downcast_dialog_state(p_data) {
        if let Some(cb) = state.cbs.pf_display_progress {
            cb(
                state.data.as_ref(),
                p_id,
                psz_title,
                psz_text,
                b_indeterminate,
                f_position,
                psz_cancel,
            );
        }
    }
}

fn cancel_cb(p_data: Option<&OpaqueData>, p_id: &VlcDialogId) {
    if let Some(state) = downcast_dialog_state(p_data) {
        if let Some(cb) = state.cbs.pf_cancel {
            cb(state.data.as_ref(), p_id);
        }
    }
}

fn update_progress_cb(
    p_data: Option<&OpaqueData>,
    p_id: &VlcDialogId,
    f_position: f32,
    psz_text: &str,
) {
    if let Some(state) = downcast_dialog_state(p_data) {
        if let Some(cb) = state.cbs.pf_update_progress {
            cb(state.data.as_ref(), p_id, f_position, psz_text);
        }
    }
}

/// Core dialog provider registration (`vlc_dialog_provider_set_callbacks`).
pub fn vlc_dialog_provider_set_callbacks(
    p_obj: &LibvlcInt,
    p_cbs: Option<VlcDialogCbs>,
    p_data: Option<OpaqueData>,
) {
    let mut provider = p_obj.provider.lock().expect("dialog provider mutex poisoned");
    provider.cbs = p_cbs;
    provider.data = p_data;
}

/// Core error dialog callback registration (`vlc_dialog_provider_set_error_callback`).
pub fn vlc_dialog_provider_set_error_callback(
    p_obj: &LibvlcInt,
    p_cbs: Option<VlcDialogErrorCb>,
    p_data: Option<OpaqueData>,
) {
    let mut provider = p_obj.provider.lock().expect("dialog provider mutex poisoned");
    provider.error_cb = p_cbs;
    provider.error_data = p_data;
}

/// Associates opaque context data with a core dialog id (`vlc_dialog_id_set_context`).
pub fn vlc_dialog_id_set_context(p_id: &VlcDialogId, p_context: Option<OpaqueData>) {
    p_id.state
        .lock()
        .expect("dialog id mutex poisoned")
        .context = p_context;
}

/// Returns the opaque context data associated with a core dialog id (`vlc_dialog_id_get_context`).
pub fn vlc_dialog_id_get_context(p_id: &VlcDialogId) -> Option<OpaqueData> {
    p_id.state
        .lock()
        .expect("dialog id mutex poisoned")
        .context
        .clone()
}

/// Posts a login answer to a core dialog id (`vlc_dialog_id_post_login`).
pub fn vlc_dialog_id_post_login(
    p_id: &VlcDialogId,
    psz_username: &str,
    psz_password: &str,
    b_store: bool,
) -> VlcResult<()> {
    if psz_username.is_empty() {
        return Err(VlcError::InvalidArg(
            "login username must be non-empty".to_owned(),
        ));
    }
    let mut state = p_id.state.lock().expect("dialog id mutex poisoned");
    if state.kind != VlcDialogKind::Login {
        return Err(VlcError::InvalidArg(
            "dialog is not a login dialog".to_owned(),
        ));
    }
    if state.cancelled || state.answer.is_some() {
        return Err(VlcError::Generic(
            "dialog is already resolved or cancelled".to_owned(),
        ));
    }
    state.answer = Some(VlcDialogAnswer::Login {
        username: psz_username.to_owned(),
        password: psz_password.to_owned(),
        store: b_store,
    });
    Ok(())
}

/// Posts a question action answer (`1` or `2`) to a core dialog id (`vlc_dialog_id_post_action`).
pub fn vlc_dialog_id_post_action(p_id: &VlcDialogId, i_action: i32) -> VlcResult<()> {
    if i_action != 1 && i_action != 2 {
        return Err(VlcError::InvalidArg(
            "dialog action must be 1 or 2".to_owned(),
        ));
    }
    let mut state = p_id.state.lock().expect("dialog id mutex poisoned");
    if state.kind != VlcDialogKind::Question {
        return Err(VlcError::InvalidArg(
            "dialog is not a question dialog".to_owned(),
        ));
    }
    if state.cancelled || state.answer.is_some() {
        return Err(VlcError::Generic(
            "dialog is already resolved or cancelled".to_owned(),
        ));
    }
    state.answer = Some(VlcDialogAnswer::Action(i_action));
    Ok(())
}

/// Dismisses a core dialog id (`vlc_dialog_id_dismiss`).
pub fn vlc_dialog_id_dismiss(p_id: &VlcDialogId) -> VlcResult<()> {
    let mut state = p_id.state.lock().expect("dialog id mutex poisoned");
    if state.answer.is_some() {
        return Err(VlcError::Generic("dialog is already dismissed or answered".to_owned()));
    }
    state.answer = Some(VlcDialogAnswer::Dismissed);
    Ok(())
}

/// Registers callbacks in order to handle VLC dialogs (`libvlc_dialog_set_callbacks`).
///
/// Pass `None` for `p_cbs` to unregister callbacks.
pub fn libvlc_dialog_set_callbacks(
    p_instance: &LibvlcInstance,
    p_cbs: Option<&LibvlcDialogCbs>,
    p_data: Option<OpaqueData>,
) {
    let p_libvlc = &p_instance.p_libvlc_int;

    if let Some(cbs) = p_cbs {
        // No different versions to handle for now (matches C `assert(p_cbs->version <= 0)`).
        assert!(cbs.version == 0, "unsupported libvlc_dialog_cbs version");

        let dialog_cbs = VlcDialogCbs {
            pf_display_login: cbs
                .pf_display_login
                .as_ref()
                .map(|_| Arc::new(display_login_cb) as VlcDisplayLoginCb),
            pf_display_question: cbs
                .pf_display_question
                .as_ref()
                .map(|_| Arc::new(display_question_cb) as VlcDisplayQuestionCb),
            pf_display_progress: cbs
                .pf_display_progress
                .as_ref()
                .map(|_| Arc::new(display_progress_cb) as VlcDisplayProgressCb),
            pf_cancel: cbs
                .pf_cancel
                .as_ref()
                .map(|_| Arc::new(cancel_cb) as VlcCancelCb),
            pf_update_progress: cbs
                .pf_update_progress
                .as_ref()
                .map(|_| Arc::new(update_progress_cb) as VlcUpdateProgressCb),
        };

        {
            let mut slot = p_instance.dialog.lock().expect("libvlc dialog mutex poisoned");
            slot.cbs = cbs.clone();
            slot.data = p_data;
        }

        let bridge_data: OpaqueData = Arc::new(Arc::clone(&p_instance.dialog));
        vlc_dialog_provider_set_callbacks(p_libvlc, Some(dialog_cbs), Some(bridge_data));
    } else {
        {
            let mut slot = p_instance.dialog.lock().expect("libvlc dialog mutex poisoned");
            slot.cbs = LibvlcDialogCbs::default();
            slot.data = None;
        }
        vlc_dialog_provider_set_callbacks(p_libvlc, None, None);
    }
}

/// Registers a callback in order to handle VLC error messages (`libvlc_dialog_set_error_callback`).
pub fn libvlc_dialog_set_error_callback(
    p_instance: &LibvlcInstance,
    p_cbs: Option<LibvlcDialogErrorCb>,
    p_data: Option<OpaqueData>,
) {
    vlc_dialog_provider_set_error_callback(&p_instance.p_libvlc_int, p_cbs, p_data);
}

/// Associates an opaque value with the dialog id (`libvlc_dialog_set_context`).
pub fn libvlc_dialog_set_context(p_id: &LibvlcDialogId, p_context: Option<OpaqueData>) {
    vlc_dialog_id_set_context(p_id, p_context);
}

/// Returns the opaque value associated with the dialog id (`libvlc_dialog_get_context`).
pub fn libvlc_dialog_get_context(p_id: &LibvlcDialogId) -> Option<OpaqueData> {
    vlc_dialog_id_get_context(p_id)
}

/// Posts a login answer (`libvlc_dialog_post_login`).
///
/// Returns `0` on success, or `-1` on error.
pub fn libvlc_dialog_post_login(
    p_id: &LibvlcDialogId,
    psz_username: &str,
    psz_password: &str,
    b_store: bool,
) -> i32 {
    match vlc_dialog_id_post_login(p_id, psz_username, psz_password, b_store) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Posts a question answer (`1` for action1, `2` for action2) (`libvlc_dialog_post_action`).
///
/// Returns `0` on success, or `-1` on error.
pub fn libvlc_dialog_post_action(p_id: &LibvlcDialogId, i_action: i32) -> i32 {
    match vlc_dialog_id_post_action(p_id, i_action) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Dismisses a dialog (`libvlc_dialog_dismiss`).
///
/// Returns `0` on success, or `-1` on error.
pub fn libvlc_dialog_dismiss(p_id: &LibvlcDialogId) -> i32 {
    match vlc_dialog_id_dismiss(p_id) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn question_type_mapping_matches_upstream() {
        assert_eq!(
            vlc_to_libvlc_dialog_question_type(VLC_DIALOG_QUESTION_NORMAL),
            LIBVLC_DIALOG_QUESTION_NORMAL
        );
        assert_eq!(
            vlc_to_libvlc_dialog_question_type(VLC_DIALOG_QUESTION_WARNING),
            LIBVLC_DIALOG_QUESTION_WARNING
        );
        assert_eq!(
            vlc_to_libvlc_dialog_question_type(VLC_DIALOG_QUESTION_CRITICAL),
            LIBVLC_DIALOG_QUESTION_CRITICAL
        );
        assert_eq!(LIBVLC_DIALOG_QUESTION_NORMAL as i32, 0);
        assert_eq!(LIBVLC_DIALOG_QUESTION_WARNING as i32, 1);
        assert_eq!(LIBVLC_DIALOG_QUESTION_CRITICAL as i32, 2);
    }

    #[test]
    fn set_callbacks_registers_only_present_handlers_and_clears_on_none() {
        let instance = LibvlcInstance::new();
        let cbs = LibvlcDialogCbs {
            version: 0,
            pf_display_login: Some(Arc::new(|_, _, _, _, _, _| {})),
            pf_display_question: None,
            pf_display_progress: None,
            pf_cancel: Some(Arc::new(|_, _| {})),
            pf_update_progress: None,
        };

        libvlc_dialog_set_callbacks(&instance, Some(&cbs), None);
        let reg = instance.p_libvlc_int.dialog_provider();
        let vlc_cbs = reg.cbs.expect("callbacks should be registered");
        assert!(vlc_cbs.pf_display_login.is_some());
        assert!(vlc_cbs.pf_display_question.is_none());
        assert!(vlc_cbs.pf_display_progress.is_none());
        assert!(vlc_cbs.pf_cancel.is_some());
        assert!(vlc_cbs.pf_update_progress.is_none());

        libvlc_dialog_set_callbacks(&instance, None, None);
        let cleared = instance.p_libvlc_int.dialog_provider();
        assert!(cleared.cbs.is_none());
        assert!(cleared.data.is_none());
    }

    #[test]
    fn login_and_question_trampolines_forward_context_and_validate_posts() {
        let instance = LibvlcInstance::new();
        let log: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let user_data: OpaqueData = Arc::clone(&log) as OpaqueData;

        let cbs = LibvlcDialogCbs {
            version: 0,
            pf_display_login: Some(Arc::new(|data, id, title, text, def_user, ask_store| {
                let events = data.and_then(|d| d.downcast_ref::<Mutex<Vec<String>>>());
                if let Some(ev) = events {
                    ev.lock().unwrap().push(format!(
                        "login:{title}:{text}:{def_user}:{ask_store}"
                    ));
                }
                let tag: OpaqueData = Arc::new(42u32);
                libvlc_dialog_set_context(id, Some(tag));
            })),
            pf_display_question: Some(Arc::new(
                |data, _id, title, _text, qtype, cancel, a1, a2| {
                    let events = data.and_then(|d| d.downcast_ref::<Mutex<Vec<String>>>());
                    if let Some(ev) = events {
                        ev.lock().unwrap().push(format!(
                            "question:{title}:{:?}:{cancel}:{:?}:{:?}",
                            qtype, a1, a2
                        ));
                    }
                },
            )),
            ..Default::default()
        };

        libvlc_dialog_set_callbacks(&instance, Some(&cbs), Some(user_data));

        let login_id = instance
            .p_libvlc_int
            .trigger_login("Auth", "Enter creds", "alice", true)
            .expect("login callback should run");
        let ctx = libvlc_dialog_get_context(&login_id)
            .and_then(|c| c.downcast_ref::<u32>().copied());
        assert_eq!(ctx, Some(42));

        assert_eq!(libvlc_dialog_post_login(&login_id, "", "secret", false), -1);
        assert_eq!(
            libvlc_dialog_post_login(&login_id, "alice", "secret", true),
            0
        );
        assert_eq!(
            login_id.answer(),
            Some(VlcDialogAnswer::Login {
                username: "alice".to_owned(),
                password: "secret".to_owned(),
                store: true,
            })
        );

        let q_id = instance
            .p_libvlc_int
            .trigger_question(
                "Certificate",
                "Trust host?",
                VLC_DIALOG_QUESTION_CRITICAL,
                "Cancel",
                Some("Once"),
                Some("Always"),
            )
            .expect("question callback should run");
        assert_eq!(libvlc_dialog_post_action(&q_id, 3), -1);
        assert_eq!(libvlc_dialog_post_action(&q_id, 2), 0);
        assert_eq!(libvlc_dialog_post_action(&q_id, 1), -1);
        assert_eq!(q_id.answer(), Some(VlcDialogAnswer::Action(2)));

        let recorded = log.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                "login:Auth:Enter creds:alice:true".to_owned(),
                "question:Certificate:Critical:Cancel:Some(\"Once\"):Some(\"Always\")".to_owned(),
            ]
        );
    }

    #[test]
    fn progress_cancel_dismiss_and_error_callback() {
        let instance = LibvlcInstance::new();
        let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let user_data: OpaqueData = Arc::clone(&events) as OpaqueData;

        let cbs = LibvlcDialogCbs {
            version: 0,
            pf_display_progress: Some(Arc::new(
                |data, _id, title, text, indet, pos, cancel| {
                    let ev = data.unwrap().downcast_ref::<Mutex<Vec<String>>>().unwrap();
                    ev.lock().unwrap().push(format!(
                        "progress:{title}:{text}:{indet}:{pos:.2}:{cancel:?}"
                    ));
                },
            )),
            pf_update_progress: Some(Arc::new(|data, _id, pos, text| {
                let ev = data.unwrap().downcast_ref::<Mutex<Vec<String>>>().unwrap();
                ev.lock().unwrap().push(format!("update:{pos:.2}:{text}"));
            })),
            pf_cancel: Some(Arc::new(|data, id| {
                let ev = data.unwrap().downcast_ref::<Mutex<Vec<String>>>().unwrap();
                ev.lock().unwrap().push("cancel".to_owned());
                assert_eq!(libvlc_dialog_dismiss(id), 0);
                assert_eq!(libvlc_dialog_dismiss(id), -1);
            })),
            ..Default::default()
        };

        let err_cb: LibvlcDialogErrorCb = Arc::new(|data, title, text| {
            let ev = data.unwrap().downcast_ref::<Mutex<Vec<String>>>().unwrap();
            ev.lock().unwrap().push(format!("error:{title}:{text}"));
        });

        libvlc_dialog_set_callbacks(&instance, Some(&cbs), Some(Arc::clone(&user_data)));
        libvlc_dialog_set_error_callback(&instance, Some(err_cb), Some(user_data));

        let prog_id = instance
            .p_libvlc_int
            .trigger_progress("Loading", "Buffering", false, 0.25, Some("Stop"))
            .expect("progress callback should run");
        assert!(instance.p_libvlc_int.trigger_update_progress(&prog_id, 0.75, "Almost done"));
        assert!(instance.p_libvlc_int.trigger_cancel(&prog_id));
        assert!(prog_id.is_cancelled());
        assert_eq!(prog_id.answer(), Some(VlcDialogAnswer::Dismissed));
        assert!(instance.p_libvlc_int.trigger_error("Playback", "Codec missing"));

        let recorded = events.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                "progress:Loading:Buffering:false:0.25:Some(\"Stop\")".to_owned(),
                "update:0.75:Almost done".to_owned(),
                "cancel".to_owned(),
                "error:Playback:Codec missing".to_owned(),
            ]
        );
    }

    #[test]
    #[should_panic(expected = "unsupported libvlc_dialog_cbs version")]
    fn set_callbacks_rejects_nonzero_version() {
        let instance = LibvlcInstance::new();
        let cbs = LibvlcDialogCbs {
            version: 1,
            ..Default::default()
        };
        libvlc_dialog_set_callbacks(&instance, Some(&cbs), None);
    }
}
