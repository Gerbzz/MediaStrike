//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/instance_vulkan.c`.
//!
//! Vulkan-specific libplacebo GPU instance wrapper for VLC's video output.
//!
//! Upstream provenance:
//! - File: `modules/video_output/libplacebo/instance_vulkan.c`
//! - Copyright © 2021 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Vulkan surface extension name (`VK_KHR_SURFACE_EXTENSION_NAME`).
pub const VK_KHR_SURFACE_EXTENSION_NAME: &str = "VK_KHR_surface";

/// `VK_PRESENT_MODE_IMMEDIATE_KHR` (0).
pub const VK_PRESENT_MODE_IMMEDIATE_KHR: i32 = 0;
/// `VK_PRESENT_MODE_MAILBOX_KHR` (1).
pub const VK_PRESENT_MODE_MAILBOX_KHR: i32 = 1;
/// `VK_PRESENT_MODE_FIFO_KHR` (2).
pub const VK_PRESENT_MODE_FIFO_KHR: i32 = 2;
/// `VK_PRESENT_MODE_FIFO_RELAXED_KHR` (3).
pub const VK_PRESENT_MODE_FIFO_RELAXED_KHR: i32 = 3;

/// `SUBCAT_VIDEO_VOUT` placeholder constant matching VLC module subcategory.
pub const SUBCAT_VIDEO_VOUT: i32 = 301;

/// Module capability name and priority score.
pub const MODULE_CAPABILITY: &str = "libplacebo gpu";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SHORTNAME: &str = "libplacebo Vulkan";
pub const MODULE_DESCRIPTION: &str = "Vulkan-based GPU instance";
pub const MODULE_SHORTCUT: &str = "pl_vulkan";

// Option UI strings matching upstream `instance_vulkan.c`.
pub const PROVIDER_TEXT: &str = "Vulkan platform module";
pub const PROVIDER_LONGTEXT: &str = "Which platform-specific Vulkan surface module to load.";

pub const DEBUG_TEXT: &str = "Enable API debugging";
pub const DEBUG_LONGTEXT: &str = "This loads the vulkan standard validation layers, which can help catch API usage errors. Comes at a small performance penalty.";

pub const DEVICE_TEXT: &str = "Device name override";
pub const DEVICE_LONGTEXT: &str = "If set to something non-empty, only a device with this exact name will be used. To see a list of devices and their names, run vlc -v with this module active.";

pub const ALLOWSW_TEXT: &str = "Allow software devices";
pub const ALLOWSW_LONGTEXT: &str = "If enabled, allow the use of software emulation devices, which are not real devices and therefore typically very slow. (This option has no effect if forcing a specific device name)";

pub const ASYNC_XFER_TEXT: &str = "Allow asynchronous transfer";
pub const ASYNC_XFER_LONGTEXT: &str = "Allows the use of an asynchronous transfer queue if the device has one. Typically this maps to a DMA engine, which can perform texture uploads/downloads without blocking the GPU's compute units. Highly recommended for 4K and above.";

pub const ASYNC_COMP_TEXT: &str = "Allow asynchronous compute";
pub const ASYNC_COMP_LONGTEXT: &str = "Allows the use of dedicated compute queue families if the device has one. Sometimes these will schedule concurrent compute work better than the main graphics queue. Turn this off if you have any issues.";

pub const QUEUE_COUNT_TEXT: &str = "Queue count";
pub const QUEUE_COUNT_LONGTEXT: &str = "How many queues to use on the device. Increasing this might improve rendering throughput for GPUs capable of concurrent scheduling. Increasing this past the driver's limit has no effect.";

pub const QUEUE_DEPTH_TEXT: &str = "Maximum frame latency";
pub const QUEUE_DEPTH_LONGTEXT: &str = "Affects how many frames to render/present in advance. Increasing this can improve performance at the cost of latency, by allowing better pipelining between frames. May have no effect, depending on the VLC clock settings.";

pub const PRESENT_MODE_TEXT: &str = "Preferred present mode";
pub const PRESENT_MODE_LONGTEXT: &str = "Which present mode to use when creating the swapchain. If the chosen mode is not supported, VLC will fall back to using FIFO.";

/// Allowed range for `vk-queue-count` and `vk-queue-depth`.
pub const VK_QUEUE_COUNT_MIN: i64 = 1;
pub const VK_QUEUE_COUNT_MAX: i64 = 8;
pub const VK_QUEUE_DEPTH_MIN: i64 = 1;
pub const VK_QUEUE_DEPTH_MAX: i64 = 8;
pub const VK_QUEUE_DEPTH_DEFAULT: i64 = 3;

/// Upstream `present_values[]`.
pub const PRESENT_VALUES: [i32; 4] = [
    VK_PRESENT_MODE_IMMEDIATE_KHR,
    VK_PRESENT_MODE_MAILBOX_KHR,
    VK_PRESENT_MODE_FIFO_KHR,
    VK_PRESENT_MODE_FIFO_RELAXED_KHR,
];

/// Upstream `present_text[]`.
pub const PRESENT_TEXT: [&str; 4] = [
    "Immediate (non-blocking, tearing)",
    "Mailbox (non-blocking, non-tearing)",
    "FIFO (blocking, non-tearing)",
    "Relaxed FIFO (blocking, tearing)",
];

/// Vulkan swapchain presentation mode (`VkPresentModeKHR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VkPresentModeKhr {
    Immediate = VK_PRESENT_MODE_IMMEDIATE_KHR,
    Mailbox = VK_PRESENT_MODE_MAILBOX_KHR,
    #[default]
    Fifo = VK_PRESENT_MODE_FIFO_KHR,
    FifoRelaxed = VK_PRESENT_MODE_FIFO_RELAXED_KHR,
}

impl VkPresentModeKhr {
    /// Converts a raw integer option value into a `VkPresentModeKhr`.
    pub fn from_raw(value: i32) -> Option<Self> {
        match value {
            VK_PRESENT_MODE_IMMEDIATE_KHR => Some(Self::Immediate),
            VK_PRESENT_MODE_MAILBOX_KHR => Some(Self::Mailbox),
            VK_PRESENT_MODE_FIFO_KHR => Some(Self::Fifo),
            VK_PRESENT_MODE_FIFO_RELAXED_KHR => Some(Self::FifoRelaxed),
            _ => None,
        }
    }

    /// Returns the raw Vulkan `VkPresentModeKHR` integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the human-readable description from `present_text[]`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Immediate => PRESENT_TEXT[0],
            Self::Mailbox => PRESENT_TEXT[1],
            Self::Fifo => PRESENT_TEXT[2],
            Self::FifoRelaxed => PRESENT_TEXT[3],
        }
    }
}

impl TryFrom<i64> for VkPresentModeKhr {
    type Error = VlcError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        i32::try_from(value)
            .ok()
            .and_then(Self::from_raw)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!("unsupported vk-present-mode value: {value}"))
            })
    }
}

/// Default Vulkan device creation parameters mirroring `pl_vulkan_default_params`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlVulkanDefaultParams {
    pub allow_software: bool,
    pub async_transfer: bool,
    pub async_compute: bool,
    pub queue_count: i64,
}

/// Equivalent of libplacebo's `pl_vulkan_default_params`.
pub const PL_VULKAN_DEFAULT_PARAMS: PlVulkanDefaultParams = PlVulkanDefaultParams {
    allow_software: false,
    async_transfer: true,
    async_compute: true,
    queue_count: 1,
};

/// Opaque Vulkan handle identifiers for safe pure-Rust abstraction.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VkInstanceHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VkSurfaceKhr(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlLogHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlGpuHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlSwapchainHandle(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcWindowHandle(pub u64);

/// Minimal representation of `vout_display_cfg_t` needed by `InitInstance`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutDisplayCfg {
    pub window: VlcWindowHandle,
    pub width: u32,
    pub height: u32,
}

/// Mirrors `vlc_vk_instance_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVkInstance {
    pub instance: VkInstanceHandle,
    pub proc_resolver_id: u64,
}

/// Mirrors `vlc_vk_platform_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVkPlatform {
    pub id: u64,
    pub window: VlcWindowHandle,
    pub platform_name: String,
    pub platform_ext: String,
}

/// Mirrors `pl_vk_inst` handle and `struct pl_vk_inst_params`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlVkInstParams {
    pub debug: bool,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlVkInst {
    pub id: u64,
    pub instance: VkInstanceHandle,
    pub proc_resolver_id: u64,
}

/// Mirrors `struct pl_vulkan_params`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlVulkanParams {
    pub instance: VkInstanceHandle,
    pub surface: VkSurfaceKhr,
    pub device_name: Option<String>,
    pub allow_software: bool,
    pub async_transfer: bool,
    pub async_compute: bool,
    pub queue_count: i32,
}

/// Mirrors `pl_vulkan` handle.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlVulkan {
    pub id: u64,
    pub gpu: PlGpuHandle,
}

/// Mirrors `struct pl_vulkan_swapchain_params`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct PlVulkanSwapchainParams {
    pub surface: VkSurfaceKhr,
    pub present_mode: VkPresentModeKhr,
    pub swapchain_depth: i32,
}

/// Inherited VLC module variables for the `pl_vulkan` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaceboVulkanConfig {
    pub vk_platform: String,
    pub vk_debug: bool,
    pub vk_device: String,
    pub vk_allow_sw: bool,
    pub vk_async_xfer: bool,
    pub vk_async_comp: bool,
    pub vk_queue_count: i32,
    pub vk_queue_depth: i32,
    pub vk_present_mode: VkPresentModeKhr,
}

impl Default for VlcPlaceboVulkanConfig {
    fn default() -> Self {
        Self {
            vk_platform: "any".to_string(),
            vk_debug: false,
            vk_device: String::new(),
            vk_allow_sw: PL_VULKAN_DEFAULT_PARAMS.allow_software,
            vk_async_xfer: PL_VULKAN_DEFAULT_PARAMS.async_transfer,
            vk_async_comp: PL_VULKAN_DEFAULT_PARAMS.async_compute,
            vk_queue_count: PL_VULKAN_DEFAULT_PARAMS.queue_count as i32,
            vk_queue_depth: VK_QUEUE_DEPTH_DEFAULT as i32,
            vk_present_mode: VkPresentModeKhr::Fifo,
        }
    }
}

impl VlcPlaceboVulkanConfig {
    /// Parses configuration options from a VLC variable map (mirroring `var_Inherit*`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();

        if let Some(val) = vars.get("vk-platform") {
            cfg.vk_platform = expect_string("vk-platform", val)?;
        }
        if let Some(val) = vars.get("vk-debug") {
            cfg.vk_debug = expect_bool("vk-debug", val)?;
        }
        if let Some(val) = vars.get("vk-device") {
            cfg.vk_device = expect_string("vk-device", val)?;
        }
        if let Some(val) = vars.get("vk-allow-sw") {
            cfg.vk_allow_sw = expect_bool("vk-allow-sw", val)?;
        }
        if let Some(val) = vars.get("vk-async-xfer") {
            cfg.vk_async_xfer = expect_bool("vk-async-xfer", val)?;
        }
        if let Some(val) = vars.get("vk-async-comp") {
            cfg.vk_async_comp = expect_bool("vk-async-comp", val)?;
        }
        if let Some(val) = vars.get("vk-queue-count") {
            let v = expect_int("vk-queue-count", val)?;
            if !(VK_QUEUE_COUNT_MIN..=VK_QUEUE_COUNT_MAX).contains(&v) {
                return Err(VlcError::InvalidArg(format!(
                    "vk-queue-count {v} out of range [{VK_QUEUE_COUNT_MIN}, {VK_QUEUE_COUNT_MAX}]"
                )));
            }
            cfg.vk_queue_count = v as i32;
        }
        if let Some(val) = vars.get("vk-queue-depth") {
            let v = expect_int("vk-queue-depth", val)?;
            if !(VK_QUEUE_DEPTH_MIN..=VK_QUEUE_DEPTH_MAX).contains(&v) {
                return Err(VlcError::InvalidArg(format!(
                    "vk-queue-depth {v} out of range [{VK_QUEUE_DEPTH_MIN}, {VK_QUEUE_DEPTH_MAX}]"
                )));
            }
            cfg.vk_queue_depth = v as i32;
        }
        if let Some(val) = vars.get("vk-present-mode") {
            let v = expect_int("vk-present-mode", val)?;
            cfg.vk_present_mode = VkPresentModeKhr::try_from(v)?;
        }

        Ok(cfg)
    }
}

fn expect_bool(name: &str, value: &VlcValue) -> VlcResult<bool> {
    match value {
        VlcValue::Bool(b) => Ok(*b),
        _ => Err(VlcError::InvalidArg(format!("expected bool for {name}"))),
    }
}

fn expect_int(name: &str, value: &VlcValue) -> VlcResult<i64> {
    match value {
        VlcValue::Int(i) => Ok(*i),
        _ => Err(VlcError::InvalidArg(format!("expected integer for {name}"))),
    }
}

fn expect_string(name: &str, value: &VlcValue) -> VlcResult<String> {
    match value {
        VlcValue::String(s) => Ok(s.clone()),
        _ => Err(VlcError::InvalidArg(format!("expected string for {name}"))),
    }
}

/// Option descriptor metadata mirroring the `vlc_module_begin()` declarations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModuleOptionDefault {
    Module { capability: &'static str, name: &'static str },
    Bool(bool),
    String(&'static str),
    Int {
        default: i64,
        range: Option<(i64, i64)>,
        choices: Option<&'static [(i32, &'static str)]>,
    },
}

/// Static definition of a single VLC configuration option.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleOptionSpec {
    pub section: Option<&'static str>,
    pub name: &'static str,
    pub text: &'static str,
    pub longtext: &'static str,
    pub default: ModuleOptionDefault,
}

/// Static descriptor for the `pl_vulkan` VLC plugin module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: i32,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub options: Vec<ModuleOptionSpec>,
}

const PRESENT_MODE_CHOICES: [(i32, &str); 4] = [
    (VK_PRESENT_MODE_IMMEDIATE_KHR, PRESENT_TEXT[0]),
    (VK_PRESENT_MODE_MAILBOX_KHR, PRESENT_TEXT[1]),
    (VK_PRESENT_MODE_FIFO_KHR, PRESENT_TEXT[2]),
    (VK_PRESENT_MODE_FIFO_RELAXED_KHR, PRESENT_TEXT[3]),
];

/// Returns the complete VLC module descriptor for `modules/video_output/libplacebo/instance_vulkan.c`.
pub fn vlc_module_descriptor() -> VlcModuleDescriptor {
    VlcModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: SUBCAT_VIDEO_VOUT,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        shortcut: MODULE_SHORTCUT,
        options: vec![
            ModuleOptionSpec {
                section: None,
                name: "vk-platform",
                text: PROVIDER_TEXT,
                longtext: PROVIDER_LONGTEXT,
                default: ModuleOptionDefault::Module {
                    capability: "vulkan platform",
                    name: "any",
                },
            },
            ModuleOptionSpec {
                section: Some("Device selection"),
                name: "vk-debug",
                text: DEBUG_TEXT,
                longtext: DEBUG_LONGTEXT,
                default: ModuleOptionDefault::Bool(false),
            },
            ModuleOptionSpec {
                section: Some("Device selection"),
                name: "vk-device",
                text: DEVICE_TEXT,
                longtext: DEVICE_LONGTEXT,
                default: ModuleOptionDefault::String(""),
            },
            ModuleOptionSpec {
                section: Some("Device selection"),
                name: "vk-allow-sw",
                text: ALLOWSW_TEXT,
                longtext: ALLOWSW_LONGTEXT,
                default: ModuleOptionDefault::Bool(PL_VULKAN_DEFAULT_PARAMS.allow_software),
            },
            ModuleOptionSpec {
                section: Some("Performance tuning"),
                name: "vk-async-xfer",
                text: ASYNC_XFER_TEXT,
                longtext: ASYNC_XFER_LONGTEXT,
                default: ModuleOptionDefault::Bool(PL_VULKAN_DEFAULT_PARAMS.async_transfer),
            },
            ModuleOptionSpec {
                section: Some("Performance tuning"),
                name: "vk-async-comp",
                text: ASYNC_COMP_TEXT,
                longtext: ASYNC_COMP_LONGTEXT,
                default: ModuleOptionDefault::Bool(PL_VULKAN_DEFAULT_PARAMS.async_compute),
            },
            ModuleOptionSpec {
                section: Some("Performance tuning"),
                name: "vk-queue-count",
                text: QUEUE_COUNT_TEXT,
                longtext: QUEUE_COUNT_LONGTEXT,
                default: ModuleOptionDefault::Int {
                    default: PL_VULKAN_DEFAULT_PARAMS.queue_count,
                    range: Some((VK_QUEUE_COUNT_MIN, VK_QUEUE_COUNT_MAX)),
                    choices: None,
                },
            },
            ModuleOptionSpec {
                section: Some("Performance tuning"),
                name: "vk-queue-depth",
                text: QUEUE_DEPTH_TEXT,
                longtext: QUEUE_DEPTH_LONGTEXT,
                default: ModuleOptionDefault::Int {
                    default: VK_QUEUE_DEPTH_DEFAULT,
                    range: Some((VK_QUEUE_DEPTH_MIN, VK_QUEUE_DEPTH_MAX)),
                    choices: None,
                },
            },
            ModuleOptionSpec {
                section: Some("Performance tuning"),
                name: "vk-present-mode",
                text: PRESENT_MODE_TEXT,
                longtext: PRESENT_MODE_LONGTEXT,
                default: ModuleOptionDefault::Int {
                    default: VK_PRESENT_MODE_FIFO_KHR as i64,
                    range: None,
                    choices: Some(&PRESENT_MODE_CHOICES),
                },
            },
        ],
    }
}

/// Safe abstraction over the Vulkan platform and libplacebo runtime operations
/// invoked by `InitInstance` and `CloseInstance`.
pub trait VulkanPlaceboBackend {
    fn create_platform(
        &mut self,
        window: VlcWindowHandle,
        platform_name: &str,
    ) -> VlcResult<VlcVkPlatform>;

    fn release_platform(&mut self, platform: VlcVkPlatform);

    fn create_vk_instance(
        &mut self,
        log: PlLogHandle,
        params: &PlVkInstParams,
    ) -> VlcResult<PlVkInst>;

    fn destroy_vk_instance(&mut self, instance: PlVkInst);

    fn create_surface(
        &mut self,
        platform: &VlcVkPlatform,
        instance: &VlcVkInstance,
    ) -> VlcResult<VkSurfaceKhr>;

    fn destroy_surface(&mut self, instance: &VlcVkInstance, surface: VkSurfaceKhr);

    fn create_vulkan(
        &mut self,
        log: PlLogHandle,
        params: &PlVulkanParams,
    ) -> VlcResult<PlVulkan>;

    fn destroy_vulkan(&mut self, vulkan: PlVulkan);

    fn create_swapchain(
        &mut self,
        vulkan: &PlVulkan,
        params: &PlVulkanSwapchainParams,
    ) -> VlcResult<PlSwapchainHandle>;

    fn destroy_swapchain(&mut self, swapchain: PlSwapchainHandle);
}

/// Mirrors `struct vlc_placebo_system_t`.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct VlcPlaceboSystem {
    pub platform: Option<VlcVkPlatform>,
    pub surface: Option<VkSurfaceKhr>,
    pub instance: Option<PlVkInst>,
    pub vulkan: Option<PlVulkan>,
}

/// Mirrors `struct vlc_placebo_operations` (`instance_opts`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaceboOperations {
    pub has_close: bool,
}

pub const INSTANCE_OPTS: VlcPlaceboOperations = VlcPlaceboOperations { has_close: true };

/// Mirrors `vlc_placebo_t` for the Vulkan libplacebo GPU instance.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlacebo {
    pub sys: Option<VlcPlaceboSystem>,
    pub log: PlLogHandle,
    pub gpu: Option<PlGpuHandle>,
    pub swapchain: Option<PlSwapchainHandle>,
    pub ops: Option<VlcPlaceboOperations>,
    pub vars: HashMap<String, VlcValue>,
}

impl VlcPlacebo {
    /// Creates an uninitialized `VlcPlacebo` instance ready for `init_instance`.
    pub fn new(log: PlLogHandle, vars: HashMap<String, VlcValue>) -> Self {
        Self {
            sys: None,
            log,
            gpu: None,
            swapchain: None,
            ops: None,
            vars,
        }
    }
}

impl fmt::Display for VkPresentModeKhr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Initializes the Vulkan-backed libplacebo instance (`InitInstance`).
///
/// On any failure after partial setup, performs full reverse-order teardown via
/// `close_instance` and returns `VlcError::Generic`.
pub fn init_instance<B: VulkanPlaceboBackend>(
    pl: &mut VlcPlacebo,
    cfg: &VoutDisplayCfg,
    backend: &mut B,
) -> VlcResult<()> {
    let options = VlcPlaceboVulkanConfig::from_vars(&pl.vars)?;
    pl.sys = Some(VlcPlaceboSystem::default());

    if let Err(err) = init_instance_inner(pl, cfg, &options, backend) {
        close_instance(pl, backend);
        return Err(err);
    }

    Ok(())
}

fn init_instance_inner<B: VulkanPlaceboBackend>(
    pl: &mut VlcPlacebo,
    cfg: &VoutDisplayCfg,
    options: &VlcPlaceboVulkanConfig,
    backend: &mut B,
) -> VlcResult<()> {
    let platform = backend
        .create_platform(cfg.window, &options.vk_platform)
        .map_err(|e| VlcError::Generic(format!("vk platform creation failed: {e}")))?;

    let platform_ext = platform.platform_ext.clone();
    if let Some(sys) = pl.sys.as_mut() {
        sys.platform = Some(platform);
    }

    let inst_params = PlVkInstParams {
        debug: options.vk_debug,
        extensions: vec![VK_KHR_SURFACE_EXTENSION_NAME.to_string(), platform_ext],
    };
    let pl_inst = backend
        .create_vk_instance(pl.log, &inst_params)
        .map_err(|e| VlcError::Generic(format!("pl_vk_inst_create failed: {e}")))?;

    let vlc_inst = VlcVkInstance {
        instance: pl_inst.instance,
        proc_resolver_id: pl_inst.proc_resolver_id,
    };
    if let Some(sys) = pl.sys.as_mut() {
        sys.instance = Some(pl_inst);
    }

    let surface = {
        let platform_ref = pl
            .sys
            .as_ref()
            .and_then(|s| s.platform.as_ref())
            .ok_or_else(|| VlcError::Generic("missing platform state".to_string()))?;
        backend
            .create_surface(platform_ref, &vlc_inst)
            .map_err(|e| VlcError::Generic(format!("vlc_vk_CreateSurface failed: {e}")))?
    };
    if let Some(sys) = pl.sys.as_mut() {
        sys.surface = Some(surface);
    }

    let device_name = if options.vk_device.is_empty() {
        None
    } else {
        Some(options.vk_device.clone())
    };
    let vulkan_params = PlVulkanParams {
        instance: vlc_inst.instance,
        surface,
        device_name,
        allow_software: options.vk_allow_sw,
        async_transfer: options.vk_async_xfer,
        async_compute: options.vk_async_comp,
        queue_count: options.vk_queue_count,
    };
    let vulkan = backend
        .create_vulkan(pl.log, &vulkan_params)
        .map_err(|e| VlcError::Generic(format!("pl_vulkan_create failed: {e}")))?;
    let gpu = vulkan.gpu;
    if let Some(sys) = pl.sys.as_mut() {
        sys.vulkan = Some(vulkan);
    }

    let swap_params = PlVulkanSwapchainParams {
        surface,
        present_mode: options.vk_present_mode,
        swapchain_depth: options.vk_queue_depth,
    };
    let swapchain = {
        let vulkan_ref = pl
            .sys
            .as_ref()
            .and_then(|s| s.vulkan.as_ref())
            .ok_or_else(|| VlcError::Generic("missing vulkan state".to_string()))?;
        backend
            .create_swapchain(vulkan_ref, &swap_params)
            .map_err(|e| VlcError::Generic(format!("pl_vulkan_create_swapchain failed: {e}")))?
    };

    pl.swapchain = Some(swapchain);
    pl.gpu = Some(gpu);
    pl.ops = Some(INSTANCE_OPTS);
    Ok(())
}

/// Destroys the Vulkan-backed libplacebo instance in reverse creation order (`CloseInstance`).
pub fn close_instance<B: VulkanPlaceboBackend>(pl: &mut VlcPlacebo, backend: &mut B) {
    if let Some(swapchain) = pl.swapchain.take() {
        backend.destroy_swapchain(swapchain);
    }

    if let Some(mut sys) = pl.sys.take() {
        if let Some(surface) = sys.surface.take() {
            if let Some(inst) = sys.instance.as_ref() {
                let vlc_inst = VlcVkInstance {
                    instance: inst.instance,
                    proc_resolver_id: inst.proc_resolver_id,
                };
                backend.destroy_surface(&vlc_inst, surface);
            }
        }

        if let Some(vulkan) = sys.vulkan.take() {
            backend.destroy_vulkan(vulkan);
        }

        if let Some(instance) = sys.instance.take() {
            backend.destroy_vk_instance(instance);
        }

        if let Some(platform) = sys.platform.take() {
            backend.release_platform(platform);
        }
    }

    pl.gpu = None;
    pl.ops = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Eq, PartialEq)]
    enum FailAt {
        None,
        Platform,
        VkInstance,
        Surface,
        Vulkan,
        Swapchain,
    }

    struct MockBackend {
        fail_at: FailAt,
        events: Vec<String>,
        captured_inst_params: Option<PlVkInstParams>,
        captured_vulkan_params: Option<PlVulkanParams>,
        captured_swap_params: Option<PlVulkanSwapchainParams>,
    }

    impl MockBackend {
        fn new(fail_at: FailAt) -> Self {
            Self {
                fail_at,
                events: Vec::new(),
                captured_inst_params: None,
                captured_vulkan_params: None,
                captured_swap_params: None,
            }
        }
    }

    impl VulkanPlaceboBackend for MockBackend {
        fn create_platform(
            &mut self,
            window: VlcWindowHandle,
            platform_name: &str,
        ) -> VlcResult<VlcVkPlatform> {
            self.events.push(format!("create_platform:{platform_name}"));
            if self.fail_at == FailAt::Platform {
                return Err(VlcError::NotFound("platform".into()));
            }
            Ok(VlcVkPlatform {
                id: 1,
                window,
                platform_name: platform_name.to_string(),
                platform_ext: "VK_KHR_win32_surface".to_string(),
            })
        }

        fn release_platform(&mut self, platform: VlcVkPlatform) {
            self.events.push(format!("release_platform:{}", platform.id));
        }

        fn create_vk_instance(
            &mut self,
            _log: PlLogHandle,
            params: &PlVkInstParams,
        ) -> VlcResult<PlVkInst> {
            self.events.push("create_vk_instance".into());
            self.captured_inst_params = Some(params.clone());
            if self.fail_at == FailAt::VkInstance {
                return Err(VlcError::Generic("instance failed".into()));
            }
            Ok(PlVkInst {
                id: 2,
                instance: VkInstanceHandle(0x1000),
                proc_resolver_id: 0x2000,
            })
        }

        fn destroy_vk_instance(&mut self, instance: PlVkInst) {
            self.events.push(format!("destroy_vk_instance:{}", instance.id));
        }

        fn create_surface(
            &mut self,
            _platform: &VlcVkPlatform,
            _instance: &VlcVkInstance,
        ) -> VlcResult<VkSurfaceKhr> {
            self.events.push("create_surface".into());
            if self.fail_at == FailAt::Surface {
                return Err(VlcError::Generic("surface failed".into()));
            }
            Ok(VkSurfaceKhr(0x3000))
        }

        fn destroy_surface(&mut self, _instance: &VlcVkInstance, surface: VkSurfaceKhr) {
            self.events.push(format!("destroy_surface:{}", surface.0));
        }

        fn create_vulkan(
            &mut self,
            _log: PlLogHandle,
            params: &PlVulkanParams,
        ) -> VlcResult<PlVulkan> {
            self.events.push("create_vulkan".into());
            self.captured_vulkan_params = Some(params.clone());
            if self.fail_at == FailAt::Vulkan {
                return Err(VlcError::Generic("vulkan failed".into()));
            }
            Ok(PlVulkan {
                id: 4,
                gpu: PlGpuHandle(0x4000),
            })
        }

        fn destroy_vulkan(&mut self, vulkan: PlVulkan) {
            self.events.push(format!("destroy_vulkan:{}", vulkan.id));
        }

        fn create_swapchain(
            &mut self,
            _vulkan: &PlVulkan,
            params: &PlVulkanSwapchainParams,
        ) -> VlcResult<PlSwapchainHandle> {
            self.events.push("create_swapchain".into());
            self.captured_swap_params = Some(*params);
            if self.fail_at == FailAt::Swapchain {
                return Err(VlcError::Generic("swapchain failed".into()));
            }
            Ok(PlSwapchainHandle(0x5000))
        }

        fn destroy_swapchain(&mut self, swapchain: PlSwapchainHandle) {
            self.events.push(format!("destroy_swapchain:{}", swapchain.0));
        }
    }

    #[test]
    fn module_descriptor_and_present_modes_match_upstream() {
        let desc = vlc_module_descriptor();
        assert_eq!(desc.shortname, "libplacebo Vulkan");
        assert_eq!(desc.capability, "libplacebo gpu");
        assert_eq!(desc.score, 50);
        assert_eq!(desc.shortcut, "pl_vulkan");
        assert_eq!(desc.options.len(), 9);

        assert_eq!(PRESENT_VALUES, [0, 1, 2, 3]);
        assert_eq!(
            VkPresentModeKhr::try_from(2).unwrap(),
            VkPresentModeKhr::Fifo
        );
        assert_eq!(
            VkPresentModeKhr::Mailbox.label(),
            "Mailbox (non-blocking, non-tearing)"
        );
        assert!(VkPresentModeKhr::try_from(99).is_err());
    }

    #[test]
    fn config_parsing_validates_ranges_and_overrides() {
        let mut vars = HashMap::new();
        vars.insert("vk-platform".into(), VlcValue::String("win32".into()));
        vars.insert("vk-debug".into(), VlcValue::Bool(true));
        vars.insert("vk-device".into(), VlcValue::String("RTX 4090".into()));
        vars.insert("vk-allow-sw".into(), VlcValue::Bool(true));
        vars.insert("vk-async-xfer".into(), VlcValue::Bool(false));
        vars.insert("vk-async-comp".into(), VlcValue::Bool(false));
        vars.insert("vk-queue-count".into(), VlcValue::Int(4));
        vars.insert("vk-queue-depth".into(), VlcValue::Int(2));
        vars.insert(
            "vk-present-mode".into(),
            VlcValue::Int(VK_PRESENT_MODE_MAILBOX_KHR as i64),
        );

        let cfg = VlcPlaceboVulkanConfig::from_vars(&vars).unwrap();
        assert_eq!(cfg.vk_platform, "win32");
        assert!(cfg.vk_debug);
        assert_eq!(cfg.vk_device, "RTX 4090");
        assert!(cfg.vk_allow_sw);
        assert!(!cfg.vk_async_xfer);
        assert!(!cfg.vk_async_comp);
        assert_eq!(cfg.vk_queue_count, 4);
        assert_eq!(cfg.vk_queue_depth, 2);
        assert_eq!(cfg.vk_present_mode, VkPresentModeKhr::Mailbox);

        vars.insert("vk-queue-count".into(), VlcValue::Int(9));
        assert!(VlcPlaceboVulkanConfig::from_vars(&vars).is_err());
    }

    #[test]
    fn init_and_close_instance_lifecycle_and_reverse_teardown() {
        let mut vars = HashMap::new();
        vars.insert("vk-debug".into(), VlcValue::Bool(true));
        vars.insert("vk-queue-depth".into(), VlcValue::Int(4));
        vars.insert(
            "vk-present-mode".into(),
            VlcValue::Int(VK_PRESENT_MODE_IMMEDIATE_KHR as i64),
        );

        let mut pl = VlcPlacebo::new(PlLogHandle(7), vars);
        let cfg = VoutDisplayCfg {
            window: VlcWindowHandle(99),
            width: 1920,
            height: 1080,
        };
        let mut backend = MockBackend::new(FailAt::None);

        init_instance(&mut pl, &cfg, &mut backend).unwrap();

        assert_eq!(pl.gpu, Some(PlGpuHandle(0x4000)));
        assert_eq!(pl.swapchain, Some(PlSwapchainHandle(0x5000)));
        assert_eq!(pl.ops, Some(INSTANCE_OPTS));
        assert_eq!(
            backend.captured_inst_params.as_ref().unwrap().extensions,
            vec![
                "VK_KHR_surface".to_string(),
                "VK_KHR_win32_surface".to_string(),
            ]
        );
        assert_eq!(
            backend.captured_vulkan_params.as_ref().unwrap().device_name,
            None
        );
        assert_eq!(
            backend.captured_swap_params.unwrap(),
            PlVulkanSwapchainParams {
                surface: VkSurfaceKhr(0x3000),
                present_mode: VkPresentModeKhr::Immediate,
                swapchain_depth: 4,
            }
        );

        close_instance(&mut pl, &mut backend);
        assert!(pl.sys.is_none());
        assert!(pl.gpu.is_none());
        assert!(pl.swapchain.is_none());
        assert!(pl.ops.is_none());

        assert_eq!(
            backend.events,
            vec![
                "create_platform:any",
                "create_vk_instance",
                "create_surface",
                "create_vulkan",
                "create_swapchain",
                "destroy_swapchain:20480",
                "destroy_surface:12288",
                "destroy_vulkan:4",
                "destroy_vk_instance:2",
                "release_platform:1",
            ]
        );
    }

    #[test]
    fn partial_failure_rolls_back_created_resources_in_reverse_order() {
        let mut pl = VlcPlacebo::new(PlLogHandle(1), HashMap::new());
        let cfg = VoutDisplayCfg {
            window: VlcWindowHandle(10),
            width: 1280,
            height: 720,
        };
        let mut backend = MockBackend::new(FailAt::Swapchain);

        let res = init_instance(&mut pl, &cfg, &mut backend);
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert!(pl.sys.is_none());
        assert!(pl.gpu.is_none());
        assert!(pl.swapchain.is_none());

        assert_eq!(
            backend.events,
            vec![
                "create_platform:any",
                "create_vk_instance",
                "create_surface",
                "create_vulkan",
                "create_swapchain",
                "destroy_surface:12288",
                "destroy_vulkan:4",
                "destroy_vk_instance:2",
                "release_platform:1",
            ]
        );
    }
}
