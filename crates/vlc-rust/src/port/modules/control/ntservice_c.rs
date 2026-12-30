//! Pure-Rust port of `videolan/vlc` `modules/control/ntservice.c`
//! ("Windows NT/2K/XP service interface").
//!
//! Upstream provenance:
//! - File: `modules/control/ntservice.c` (~385 LOC)
//! - Copyright (C) 2004 the VideoLAN team
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Upstream `VLCSERVICENAME` default display/service name.
pub const VLC_SERVICE_NAME: &str = "VLC media player";

/// Maximum Win32 `MAX_PATH` length used by `GetModuleFileNameA`.
pub const WIN32_MAX_PATH: usize = 260;

/// Module descriptor metadata constants from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "NT Service";
pub const MODULE_DESCRIPTION: &str = "Windows Service interface";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_SCORE: i32 = 0;

pub const OPT_INSTALL: &str = "ntservice-install";
pub const OPT_UNINSTALL: &str = "ntservice-uninstall";
pub const OPT_NAME: &str = "ntservice-name";
pub const OPT_OPTIONS: &str = "ntservice-options";
pub const OPT_EXTRAINTF: &str = "ntservice-extraintf";

pub const INSTALL_TEXT: &str = "Install Windows Service";
pub const INSTALL_LONGTEXT: &str = "Install the Service and exit.";
pub const UNINSTALL_TEXT: &str = "Uninstall Windows Service";
pub const UNINSTALL_LONGTEXT: &str = "Uninstall the Service and exit.";
pub const NAME_TEXT: &str = "Display name of the Service";
pub const NAME_LONGTEXT: &str = "Change the display name of the Service.";
pub const OPTIONS_TEXT: &str = "Configuration options";
pub const OPTIONS_LONGTEXT: &str = "Configuration options that will be used by the Service (eg. --foo=bar --no-foobar). It should be specified at install time so the Service is properly configured.";
pub const EXTRAINTF_TEXT: &str = "Extra interface modules";
pub const EXTRAINTF_LONGTEXT: &str = "Additional interfaces spawned by the Service. It should be specified at install time so the Service is properly configured. Use a comma separated list of interface modules. (common values are: logger, sap, rc, http)";

/// Win32 service type flags (`SERVICE_WIN32_*`).
pub const SERVICE_WIN32_OWN_PROCESS: u32 = 0x0000_0010;
pub const SERVICE_WIN32_SHARE_PROCESS: u32 = 0x0000_0020;
pub const SERVICE_WIN32: u32 = SERVICE_WIN32_OWN_PROCESS | SERVICE_WIN32_SHARE_PROCESS;

/// Win32 service current state values (`SERVICE_*`).
pub const SERVICE_STOPPED: u32 = 0x0000_0001;
pub const SERVICE_START_PENDING: u32 = 0x0000_0002;
pub const SERVICE_STOP_PENDING: u32 = 0x0000_0003;
pub const SERVICE_RUNNING: u32 = 0x0000_0004;
pub const SERVICE_CONTINUE_PENDING: u32 = 0x0000_0005;
pub const SERVICE_PAUSE_PENDING: u32 = 0x0000_0006;
pub const SERVICE_PAUSED: u32 = 0x0000_0007;

/// Win32 service control accepted flags (`SERVICE_ACCEPT_*`).
pub const SERVICE_ACCEPT_STOP: u32 = 0x0000_0001;
pub const SERVICE_ACCEPT_PAUSE_CONTINUE: u32 = 0x0000_0002;
pub const SERVICE_ACCEPT_SHUTDOWN: u32 = 0x0000_0004;

/// Win32 SCM / CreateService constants used by `NTServiceInstall` & `NTServiceUninstall`.
pub const SERVICE_AUTO_START: u32 = 0x0000_0002;
pub const SERVICE_ERROR_IGNORE: u32 = 0x0000_0000;
pub const SC_MANAGER_ALL_ACCESS: u32 = 0x000F_003F;
pub const SERVICE_GENERIC_READ_EXECUTE: u32 = 0x8000_0000 | 0x2000_0000;
pub const SERVICE_DELETE: u32 = 0x0001_0000;
pub const ERROR_SERVICE_EXISTS: u32 = 1073;

/// Win32 `SERVICE_CONTROL_*` constants handled by `ServiceCtrlHandler`.
pub const SERVICE_CONTROL_STOP: u32 = 0x0000_0001;
pub const SERVICE_CONTROL_PAUSE: u32 = 0x0000_0002;
pub const SERVICE_CONTROL_CONTINUE: u32 = 0x0000_0003;
pub const SERVICE_CONTROL_INTERROGATE: u32 = 0x0000_0004;
pub const SERVICE_CONTROL_SHUTDOWN: u32 = 0x0000_0005;

/// Typed representation of Win32 `SERVICE_CONTROL_*` codes handled by `ServiceCtrlHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ServiceControl {
    Stop,
    Pause,
    Continue,
    Interrogate,
    Shutdown,
    Custom(u32),
}

impl From<u32> for ServiceControl {
    fn from(code: u32) -> Self {
        match code {
            SERVICE_CONTROL_STOP => Self::Stop,
            SERVICE_CONTROL_PAUSE => Self::Pause,
            SERVICE_CONTROL_CONTINUE => Self::Continue,
            SERVICE_CONTROL_INTERROGATE => Self::Interrogate,
            SERVICE_CONTROL_SHUTDOWN => Self::Shutdown,
            other => Self::Custom(other),
        }
    }
}

impl From<ServiceControl> for u32 {
    fn from(ctrl: ServiceControl) -> Self {
        match ctrl {
            ServiceControl::Stop => SERVICE_CONTROL_STOP,
            ServiceControl::Pause => SERVICE_CONTROL_PAUSE,
            ServiceControl::Continue => SERVICE_CONTROL_CONTINUE,
            ServiceControl::Interrogate => SERVICE_CONTROL_INTERROGATE,
            ServiceControl::Shutdown => SERVICE_CONTROL_SHUTDOWN,
            ServiceControl::Custom(v) => v,
        }
    }
}

/// Opaque handle mirroring Win32 `SERVICE_STATUS_HANDLE` (`0` = invalid/unregistered).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ServiceStatusHandle(pub u64);

impl ServiceStatusHandle {
    pub const INVALID: Self = Self(0);

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Mirror of Win32 `SERVICE_STATUS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ServiceStatus {
    pub dw_service_type: u32,
    pub dw_current_state: u32,
    pub dw_controls_accepted: u32,
    pub dw_win32_exit_code: u32,
    pub dw_service_specific_exit_code: u32,
    pub dw_check_point: u32,
    pub dw_wait_hint: u32,
}

/// Log severity levels mirroring VLC's `msg_Err` / `msg_Warn` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Error,
    Warn,
    Debug,
}

/// Captured diagnostic message from `ntservice` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Result of `NTServiceInstall`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum InstallOutcome {
    Created,
    AlreadyExists,
}

/// Configuration variables read by `ntservice.c` via `var_InheritBool` / `var_InheritString`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NtServiceConfig {
    pub install: bool,
    pub uninstall: bool,
    pub service_name: Option<String>,
    pub options: Option<String>,
    pub extraintf: Option<String>,
    /// Path returned by `GetModuleFileNameA(NULL, ...)`.
    pub module_file_name: String,
}

impl Default for NtServiceConfig {
    fn default() -> Self {
        Self {
            install: false,
            uninstall: false,
            service_name: Some(VLC_SERVICE_NAME.to_string()),
            options: None,
            extraintf: None,
            module_file_name: String::from(r"C:\Program Files\VideoLAN\VLC\vlc.exe"),
        }
    }
}

impl NtServiceConfig {
    /// Populate configuration from a VLC variable map (`VlcValue`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>, module_file_name: impl Into<String>) -> Self {
        let mut cfg = Self {
            module_file_name: module_file_name.into(),
            ..Self::default()
        };

        if let Some(VlcValue::Bool(b)) = vars.get(OPT_INSTALL) {
            cfg.install = *b;
        }
        if let Some(VlcValue::Bool(b)) = vars.get(OPT_UNINSTALL) {
            cfg.uninstall = *b;
        }
        if let Some(VlcValue::String(s)) = vars.get(OPT_NAME) {
            cfg.service_name = Some(s.clone());
        }
        if let Some(VlcValue::String(s)) = vars.get(OPT_OPTIONS) {
            cfg.options = Some(s.clone());
        }
        if let Some(VlcValue::String(s)) = vars.get(OPT_EXTRAINTF) {
            cfg.extraintf = Some(s.clone());
        }
        cfg
    }

    /// Resolve effective service name (`psz_service`), defaulting to `VLC_SERVICE_NAME`.
    pub fn resolved_service_name(&self) -> &str {
        self.service_name.as_deref().unwrap_or(VLC_SERVICE_NAME)
    }
}

/// Parameters passed to `CreateServiceA` by `NTServiceInstall`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ServiceCreateParams {
    pub service_name: String,
    pub display_name: String,
    pub desired_access: u32,
    pub service_type: u32,
    pub start_type: u32,
    pub error_control: u32,
    pub binary_path_name: String,
}

/// Error returned by the Win32 SCM abstraction.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ScmError {
    ConnectFailed(String),
    ServiceExists,
    OpenFailed(String),
    DeleteFailed(String),
    CreateFailed { code: u32, detail: String },
    RegisterHandlerFailed,
    DispatcherFailed,
    InvalidHandle,
}

impl fmt::Display for ScmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConnectFailed(m) => write!(f, "SCM connect failed: {m}"),
            Self::ServiceExists => write!(f, "service already exists (ERROR_SERVICE_EXISTS)"),
            Self::OpenFailed(m) => write!(f, "could not open service: {m}"),
            Self::DeleteFailed(m) => write!(f, "could not delete service: {m}"),
            Self::CreateFailed { code, detail } => {
                write!(f, "CreateService failed ({code}): {detail}")
            }
            Self::RegisterHandlerFailed => write!(f, "RegisterServiceCtrlHandler failed"),
            Self::DispatcherFailed => write!(f, "StartServiceCtrlDispatcher failed"),
            Self::InvalidHandle => write!(f, "invalid service handle"),
        }
    }
}

/// Abstraction over Windows Service Control Manager (SCM) APIs used in `ntservice.c`.
pub trait ServiceControlBackend {
    type ScManagerHandle;
    type ServiceHandle;

    fn open_sc_manager(&mut self, desired_access: u32) -> Result<Self::ScManagerHandle, ScmError>;
    fn close_sc_manager(&mut self, handle: Self::ScManagerHandle);

    fn create_service(
        &mut self,
        scm: &Self::ScManagerHandle,
        params: &ServiceCreateParams,
    ) -> Result<Self::ServiceHandle, ScmError>;

    fn open_service(
        &mut self,
        scm: &Self::ScManagerHandle,
        service_name: &str,
        desired_access: u32,
    ) -> Result<Self::ServiceHandle, ScmError>;

    fn delete_service(&mut self, service: &Self::ServiceHandle) -> Result<(), ScmError>;
    fn close_service_handle(&mut self, service: Self::ServiceHandle);

    fn register_service_ctrl_handler(&mut self, service_name: &str) -> ServiceStatusHandle;
    fn set_service_status(&mut self, handle: ServiceStatusHandle, status: &ServiceStatus) -> bool;

    /// Mirrors `StartServiceCtrlDispatcherA(dispatchTable)`.
    /// Implementations typically invoke the service dispatch entry point synchronously.
    fn start_service_ctrl_dispatcher(
        &mut self,
        service_name: &str,
        sys: &mut NtServiceIntf,
        host: &mut dyn InterfaceHost,
    ) -> Result<(), ScmError>;
}

/// Abstraction over VLC core interface spawning and quit signaling.
pub trait InterfaceHost {
    /// Mirrors `intf_Create(vlc_object_instance(p_intf), psz_temp)` (returns `Ok(())` on 0).
    fn intf_create(&mut self, module_chain: &str) -> VlcResult<()>;

    /// Mirrors `libvlc_Quit(vlc_object_instance(p_intf))`.
    fn libvlc_quit(&mut self);
}

/// Build the service command line exactly as `NTServiceInstall` does with `vlc_memstream`:
/// `"\"{module_file_name}\" -I ntservice[ --ntservice-extraintf {extra}][ {options}]"`.
///
/// Mirrors lines 207–229 of `modules/control/ntservice.c`, returning `VlcError::NoMem`
/// when `GetModuleFileNameA` yields `0` or truncates at `WIN32_MAX_PATH`.
pub fn build_service_command_line(
    module_file_name: &str,
    extraintf: Option<&str>,
    options: Option<&str>,
) -> VlcResult<String> {
    if module_file_name.is_empty() || module_file_name.len() >= WIN32_MAX_PATH {
        return Err(VlcError::NoMem);
    }

    let mut cmd = format!("\"{module_file_name}\" -I ntservice");

    if let Some(extra) = extraintf.filter(|s| !s.is_empty()) {
        cmd.push_str(" --ntservice-extraintf ");
        cmd.push_str(extra);
    }

    if let Some(opts) = options.filter(|s| !s.is_empty()) {
        cmd.push(' ');
        cmd.push_str(opts);
    }

    Ok(cmd)
}

/// Parse the comma-separated `ntservice-extraintf` string and format each entry as `"{mod},none"`,
/// matching the `strchr(..., ',')` + `asprintf("%s,none", ...)` loop in `ServiceDispatch`.
pub fn parse_extra_interfaces(extraintf: &str) -> Vec<String> {
    if extraintf.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut rest = extraintf;
    while !rest.is_empty() {
        let token = match rest.find(',') {
            Some(idx) => {
                let head = &rest[..idx];
                rest = &rest[idx + 1..];
                head
            }
            None => {
                let head = rest;
                rest = "";
                head
            }
        };
        out.push(format!("{token},none"));
    }
    out
}

/// Pure-Rust representation of `struct intf_sys_t` and `intf_thread_t` state for `ntservice.c`.
#[derive(Debug, Clone)]
pub struct NtServiceIntf {
    pub h_status: ServiceStatusHandle,
    pub status: ServiceStatus,
    pub psz_service: String,
    pub config: NtServiceConfig,
    pub active: bool,
    pub logs: Vec<LogEntry>,
}

impl NtServiceIntf {
    /// Mirrors `Activate(vlc_object_t *p_this)`.
    pub fn activate(config: NtServiceConfig) -> VlcResult<Self> {
        let psz_service = config.resolved_service_name().to_string();
        Ok(Self {
            h_status: ServiceStatusHandle::INVALID,
            status: ServiceStatus::default(),
            psz_service,
            config,
            active: true,
            logs: Vec::new(),
        })
    }

    /// Mirrors `Close(vlc_object_t *p_this)`.
    pub fn close(mut self) {
        self.active = false;
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }

    /// Mirrors `Run(void *data)` entry sequence.
    pub fn run<B: ServiceControlBackend>(
        &mut self,
        backend: &mut B,
        host: &mut dyn InterfaceHost,
    ) -> VlcResult<()> {
        self.psz_service = self.config.resolved_service_name().to_string();

        if self.config.install {
            let _ = self.nt_service_install(backend);
            return Ok(());
        }

        if self.config.uninstall {
            let _ = self.nt_service_uninstall(backend);
            return Ok(());
        }

        let service_name = VLC_SERVICE_NAME.to_string();
        if backend
            .start_service_ctrl_dispatcher(&service_name, self, host)
            .is_err()
        {
            self.log(LogLevel::Error, "StartServiceCtrlDispatcher failed");
        }

        host.libvlc_quit();
        Ok(())
    }

    /// Mirrors `NTServiceInstall(intf_thread_t *p_intf)`.
    pub fn nt_service_install<B: ServiceControlBackend>(
        &mut self,
        backend: &mut B,
    ) -> VlcResult<InstallOutcome> {
        let scm = match backend.open_sc_manager(SC_MANAGER_ALL_ACCESS) {
            Ok(h) => h,
            Err(_) => {
                self.log(
                    LogLevel::Error,
                    "could not connect to Services Control Manager database",
                );
                return Err(VlcError::Generic(
                    "could not connect to Services Control Manager database".to_string(),
                ));
            }
        };

        let cmd_line = match build_service_command_line(
            &self.config.module_file_name,
            self.config.extraintf.as_deref(),
            self.config.options.as_deref(),
        ) {
            Ok(cmd) => cmd,
            Err(e) => {
                backend.close_sc_manager(scm);
                return Err(e);
            }
        };

        let params = ServiceCreateParams {
            service_name: self.psz_service.clone(),
            display_name: self.psz_service.clone(),
            desired_access: SERVICE_GENERIC_READ_EXECUTE,
            service_type: SERVICE_WIN32_OWN_PROCESS,
            start_type: SERVICE_AUTO_START,
            error_control: SERVICE_ERROR_IGNORE,
            binary_path_name: cmd_line.clone(),
        };

        let outcome = match backend.create_service(&scm, &params) {
            Ok(service) => {
                self.log(LogLevel::Warn, "service successfully created");
                backend.close_service_handle(service);
                Ok(InstallOutcome::Created)
            }
            Err(ScmError::ServiceExists) => {
                let svc_name = self.psz_service.clone();
                self.log(LogLevel::Warn, format!("service \"{svc_name}\" already exists"));
                Ok(InstallOutcome::AlreadyExists)
            }
            Err(_) => {
                let svc_name = self.psz_service.clone();
                self.log(
                    LogLevel::Error,
                    format!("could not create new service: \"{svc_name}\" ({cmd_line})"),
                );
                Err(VlcError::Generic(format!(
                    "could not create new service: \"{svc_name}\""
                )))
            }
        };

        backend.close_sc_manager(scm);
        outcome
    }

    /// Mirrors `NTServiceUninstall(intf_thread_t *p_intf)`.
    pub fn nt_service_uninstall<B: ServiceControlBackend>(
        &mut self,
        backend: &mut B,
    ) -> VlcResult<()> {
        let scm = match backend.open_sc_manager(SC_MANAGER_ALL_ACCESS) {
            Ok(h) => h,
            Err(_) => {
                self.log(
                    LogLevel::Error,
                    "could not connect to Services Control Manager database",
                );
                return Err(VlcError::Generic(
                    "could not connect to Services Control Manager database".to_string(),
                ));
            }
        };

        let service = match backend.open_service(&scm, &self.psz_service, SERVICE_DELETE) {
            Ok(s) => s,
            Err(_) => {
                self.log(LogLevel::Error, "could not open service");
                backend.close_sc_manager(scm);
                return Err(VlcError::Generic("could not open service".to_string()));
            }
        };

        if backend.delete_service(&service).is_err() {
            let svc_name = self.psz_service.clone();
            self.log(
                LogLevel::Error,
                format!("could not delete service \"{svc_name}\""),
            );
        } else {
            self.log(LogLevel::Debug, "service deleted successfully");
        }

        backend.close_service_handle(service);
        backend.close_sc_manager(scm);
        Ok(())
    }

    /// Mirrors `ServiceDispatch(DWORD numArgs, char **args)`.
    pub fn service_dispatch<B: ServiceControlBackend + ?Sized>(
        &mut self,
        backend: &mut B,
        host: &mut dyn InterfaceHost,
    ) -> VlcResult<()> {
        self.status = ServiceStatus {
            dw_service_type: SERVICE_WIN32,
            dw_current_state: SERVICE_START_PENDING,
            dw_controls_accepted: SERVICE_ACCEPT_STOP,
            dw_win32_exit_code: 0,
            dw_service_specific_exit_code: 0,
            dw_check_point: 0,
            dw_wait_hint: 0,
        };

        let handle = backend.register_service_ctrl_handler(&self.psz_service);
        self.h_status = handle;
        if !handle.is_valid() {
            self.log(LogLevel::Error, "failed to register service control handler");
            return Err(VlcError::Generic(
                "failed to register service control handler".to_string(),
            ));
        }

        if let Some(modules_str) = self.config.extraintf.clone() {
            for spec in parse_extra_interfaces(&modules_str) {
                if host.intf_create(&spec).is_err() {
                    self.log(
                        LogLevel::Error,
                        format!("interface \"{spec}\" initialization failed"),
                    );
                }
            }
        }

        self.status.dw_current_state = SERVICE_RUNNING;
        self.status.dw_check_point = 0;
        self.status.dw_wait_hint = 0;

        backend.set_service_status(self.h_status, &self.status);
        Ok(())
    }

    /// Mirrors `ServiceCtrlHandler(DWORD control)`.
    pub fn service_ctrl_handler<B: ServiceControlBackend + ?Sized>(
        &mut self,
        control: ServiceControl,
        backend: &mut B,
    ) {
        match control {
            ServiceControl::Shutdown | ServiceControl::Stop => {
                self.status.dw_current_state = SERVICE_STOPPED;
                self.status.dw_win32_exit_code = 0;
                self.status.dw_check_point = 0;
                self.status.dw_wait_hint = 0;
            }
            ServiceControl::Interrogate => {
                // Just report the current state unchanged.
            }
            ServiceControl::Pause | ServiceControl::Continue | ServiceControl::Custom(_) => {}
        }

        backend.set_service_status(self.h_status, &self.status);
    }
}

/// Deterministic in-memory Windows SCM & service registry for pure-Rust execution and testing.
#[derive(Debug, Default)]
pub struct InMemoryScm {
    pub scm_available: bool,
    pub allow_register_handler: bool,
    pub allow_dispatcher: bool,
    pub fail_delete: bool,
    pub services: HashMap<String, ServiceCreateParams>,
    pub status_history: Vec<(ServiceStatusHandle, ServiceStatus)>,
    pub next_handle: u64,
}

impl InMemoryScm {
    pub fn new() -> Self {
        Self {
            scm_available: true,
            allow_register_handler: true,
            allow_dispatcher: true,
            fail_delete: false,
            services: HashMap::new(),
            status_history: Vec::new(),
            next_handle: 1,
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_handle.max(1);
        self.next_handle = id + 1;
        id
    }
}

impl ServiceControlBackend for InMemoryScm {
    type ScManagerHandle = u64;
    type ServiceHandle = String;

    fn open_sc_manager(&mut self, _desired_access: u32) -> Result<Self::ScManagerHandle, ScmError> {
        if self.scm_available {
            Ok(self.alloc_id())
        } else {
            Err(ScmError::ConnectFailed("SCM offline".to_string()))
        }
    }

    fn close_sc_manager(&mut self, _handle: Self::ScManagerHandle) {}

    fn create_service(
        &mut self,
        _scm: &Self::ScManagerHandle,
        params: &ServiceCreateParams,
    ) -> Result<Self::ServiceHandle, ScmError> {
        if self.services.contains_key(&params.service_name) {
            return Err(ScmError::ServiceExists);
        }
        self.services
            .insert(params.service_name.clone(), params.clone());
        Ok(params.service_name.clone())
    }

    fn open_service(
        &mut self,
        _scm: &Self::ScManagerHandle,
        service_name: &str,
        _desired_access: u32,
    ) -> Result<Self::ServiceHandle, ScmError> {
        if self.services.contains_key(service_name) {
            Ok(service_name.to_string())
        } else {
            Err(ScmError::OpenFailed(service_name.to_string()))
        }
    }

    fn delete_service(&mut self, service: &Self::ServiceHandle) -> Result<(), ScmError> {
        if self.fail_delete {
            return Err(ScmError::DeleteFailed(service.clone()));
        }
        if self.services.remove(service).is_some() {
            Ok(())
        } else {
            Err(ScmError::DeleteFailed(service.clone()))
        }
    }

    fn close_service_handle(&mut self, _service: Self::ServiceHandle) {}

    fn register_service_ctrl_handler(&mut self, _service_name: &str) -> ServiceStatusHandle {
        if self.allow_register_handler {
            ServiceStatusHandle(self.alloc_id())
        } else {
            ServiceStatusHandle::INVALID
        }
    }

    fn set_service_status(&mut self, handle: ServiceStatusHandle, status: &ServiceStatus) -> bool {
        if !handle.is_valid() {
            return false;
        }
        self.status_history.push((handle, *status));
        true
    }

    fn start_service_ctrl_dispatcher(
        &mut self,
        _service_name: &str,
        sys: &mut NtServiceIntf,
        host: &mut dyn InterfaceHost,
    ) -> Result<(), ScmError> {
        if !self.allow_dispatcher {
            return Err(ScmError::DispatcherFailed);
        }
        sys.service_dispatch(self, host)
            .map_err(|_| ScmError::DispatcherFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockHost {
        spawned: Vec<String>,
        failing_modules: Vec<String>,
        quit_count: usize,
    }

    impl InterfaceHost for MockHost {
        fn intf_create(&mut self, module_chain: &str) -> VlcResult<()> {
            if self.failing_modules.iter().any(|m| m == module_chain) {
                return Err(VlcError::Generic("init failed".to_string()));
            }
            self.spawned.push(module_chain.to_string());
            Ok(())
        }

        fn libvlc_quit(&mut self) {
            self.quit_count += 1;
        }
    }

    #[test]
    fn command_line_builder_matches_upstream_memstream() {
        let cmd = build_service_command_line(
            r"C:\VLC\vlc.exe",
            Some("logger,rc"),
            Some("--foo=bar --no-foobar"),
        )
        .expect("valid command line");
        assert_eq!(
            cmd,
            r#""C:\VLC\vlc.exe" -I ntservice --ntservice-extraintf logger,rc --foo=bar --no-foobar"#
        );

        assert_eq!(
            build_service_command_line("", None, None),
            Err(VlcError::NoMem)
        );
        let too_long = "a".repeat(WIN32_MAX_PATH);
        assert_eq!(
            build_service_command_line(&too_long, None, None),
            Err(VlcError::NoMem)
        );
    }

    #[test]
    fn install_exists_and_uninstall_lifecycle() {
        let mut scm = InMemoryScm::new();
        let cfg = NtServiceConfig {
            service_name: Some("CustomVLC".to_string()),
            extraintf: Some("http,rc".to_string()),
            module_file_name: r"C:\vlc.exe".to_string(),
            ..NtServiceConfig::default()
        };

        let mut intf = NtServiceIntf::activate(cfg).expect("activate");
        assert_eq!(
            intf.nt_service_install(&mut scm).expect("install"),
            InstallOutcome::Created
        );
        assert!(scm.services.contains_key("CustomVLC"));
        assert_eq!(
            scm.services["CustomVLC"].binary_path_name,
            r#""C:\vlc.exe" -I ntservice --ntservice-extraintf http,rc"#
        );

        // Second install reports AlreadyExists and returns Ok(AlreadyExists) like VLC_SUCCESS.
        assert_eq!(
            intf.nt_service_install(&mut scm).expect("second install"),
            InstallOutcome::AlreadyExists
        );

        intf.nt_service_uninstall(&mut scm).expect("uninstall");
        assert!(!scm.services.contains_key("CustomVLC"));
        intf.close();
    }

    #[test]
    fn dispatch_and_control_handler_state_transitions() {
        let mut scm = InMemoryScm::new();
        let mut host = MockHost {
            failing_modules: vec!["bad,none".to_string()],
            ..MockHost::default()
        };
        let cfg = NtServiceConfig {
            extraintf: Some("logger,bad,http".to_string()),
            ..NtServiceConfig::default()
        };

        let mut intf = NtServiceIntf::activate(cfg).expect("activate");
        intf.run(&mut scm, &mut host).expect("run");

        assert_eq!(host.spawned, vec!["logger,none", "http,none"]);
        assert_eq!(host.quit_count, 1);
        assert_eq!(intf.status.dw_service_type, SERVICE_WIN32);
        assert_eq!(intf.status.dw_controls_accepted, SERVICE_ACCEPT_STOP);
        assert_eq!(intf.status.dw_current_state, SERVICE_RUNNING);

        // Interrogate preserves RUNNING state while emitting status update.
        intf.service_ctrl_handler(ServiceControl::Interrogate, &mut scm);
        assert_eq!(intf.status.dw_current_state, SERVICE_RUNNING);

        // Stop transitions to STOPPED.
        intf.service_ctrl_handler(ServiceControl::Stop, &mut scm);
        assert_eq!(intf.status.dw_current_state, SERVICE_STOPPED);
        assert_eq!(scm.status_history.len(), 3);
        assert_eq!(scm.status_history[0].1.dw_current_state, SERVICE_RUNNING);
        assert_eq!(scm.status_history[2].1.dw_current_state, SERVICE_STOPPED);
    }

    #[test]
    fn error_paths_when_scm_or_handler_unavailable() {
        let mut scm = InMemoryScm::new();
        scm.scm_available = false;

        let mut intf = NtServiceIntf::activate(NtServiceConfig::default()).expect("activate");
        assert!(intf.nt_service_install(&mut scm).is_err());
        assert!(intf.nt_service_uninstall(&mut scm).is_err());

        scm.scm_available = true;
        scm.allow_register_handler = false;
        let mut host = MockHost::default();
        assert!(intf.service_dispatch(&mut scm, &mut host).is_err());
        assert!(!intf.h_status.is_valid());
    }
}
