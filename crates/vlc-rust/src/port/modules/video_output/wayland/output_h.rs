//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/output.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright © 2018 Rémi Denis-Courmont
//! - GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).
//!
//! Provides safe Rust abstractions for managing Wayland `wl_output` objects
//! bound through a `wl_registry` for a `vlc_window` output list.

#![allow(dead_code)]

use crate::prelude::*;

/// Maximum `wl_output` protocol version supported by VLC's Wayland output helper.
pub const WL_OUTPUT_MAX_VERSION: u32 = 4;

/// Opaque window handle corresponding to upstream `struct vlc_window`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcWindow {
    pub id: u64,
    pub title: Option<String>,
}

impl VlcWindow {
    /// Creates a new `VlcWindow` descriptor with the given numeric identifier.
    pub fn new(id: u64) -> Self {
        Self { id, title: None }
    }

    /// Creates a new `VlcWindow` descriptor with an identifier and title.
    pub fn with_title(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: Some(title.into()),
        }
    }
}

/// Wayland registry binding context corresponding to upstream `struct wl_registry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlRegistry {
    pub interface_name: String,
    pub max_output_version: u32,
}

impl Default for WlRegistry {
    fn default() -> Self {
        Self {
            interface_name: "wl_output".to_string(),
            max_output_version: WL_OUTPUT_MAX_VERSION,
        }
    }
}

impl WlRegistry {
    /// Creates a default Wayland registry configured for `wl_output`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a Wayland registry context with a custom maximum `wl_output` version.
    pub fn with_max_version(max_output_version: u32) -> Self {
        Self {
            interface_name: "wl_output".to_string(),
            max_output_version,
        }
    }

    /// Computes the effective bound version for a `wl_output` global announcement.
    pub fn negotiate_version(&self, advertised_version: u32) -> VlcResult<u32> {
        if advertised_version == 0 {
            return Err(VlcError::InvalidArg(
                "wl_output version must be greater than 0".to_string(),
            ));
        }
        let bound = if self.max_output_version > 0 {
            advertised_version.min(self.max_output_version)
        } else {
            advertised_version
        };
        Ok(bound)
    }
}

/// Wayland output descriptor corresponding to upstream `struct wl_output`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlOutput {
    pub id: u32,
    pub version: u32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub width_px: i32,
    pub height_px: i32,
    pub scale: i32,
}

impl WlOutput {
    /// Constructs a new `WlOutput` bound to `id` and `version`.
    pub fn new(id: u32, version: u32) -> Self {
        Self {
            id,
            version,
            name: None,
            description: None,
            width_px: 0,
            height_px: 0,
            scale: 1,
        }
    }

    /// Sets the Wayland output name (`wl_output.name` event, version >= 4 or xdg-output).
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = Some(name.into());
    }

    /// Sets the Wayland output human-readable description.
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = Some(description.into());
    }

    /// Updates pixel dimensions and scale factor for the output.
    pub fn set_mode(&mut self, width_px: i32, height_px: i32, scale: i32) -> VlcResult<()> {
        if width_px < 0 || height_px < 0 || scale <= 0 {
            return Err(VlcError::InvalidArg(
                "output dimensions must be non-negative and scale must be positive".to_string(),
            ));
        }
        self.width_px = width_px;
        self.height_px = height_px;
        self.scale = scale;
        Ok(())
    }
}

/// Managed collection of Wayland outputs corresponding to upstream `struct output_list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputList {
    pub window: VlcWindow,
    pub outputs: Vec<WlOutput>,
}

impl OutputList {
    /// Creates an empty `OutputList` bound to `window`.
    pub fn create(window: VlcWindow) -> Self {
        Self {
            window,
            outputs: Vec::new(),
        }
    }

    /// Destroys the output list, releasing all tracked `WlOutput` entries.
    pub fn destroy(mut self) {
        self.outputs.clear();
    }

    /// Returns the number of currently tracked outputs.
    pub fn len(&self) -> usize {
        self.outputs.len()
    }

    /// Returns `true` if no outputs are currently registered.
    pub fn is_empty(&self) -> bool {
        self.outputs.is_empty()
    }

    /// Binds and registers a new `WlOutput` from `registry` with `id` and `version`.
    pub fn create_output(
        &mut self,
        registry: &WlRegistry,
        id: u32,
        version: u32,
    ) -> VlcResult<&mut WlOutput> {
        if self.outputs.iter().any(|o| o.id == id) {
            return Err(VlcError::InvalidArg(format!(
                "wl_output with id {id} already exists in output_list"
            )));
        }
        let bound_version = registry.negotiate_version(version)?;
        self.outputs.push(WlOutput::new(id, bound_version));
        self.outputs
            .last_mut()
            .ok_or_else(|| VlcError::Generic("failed to insert wl_output".to_string()))
    }

    /// Finds an immutable reference to a registered output by its Wayland global `id`.
    pub fn find_by_id(&self, id: u32) -> Option<&WlOutput> {
        self.outputs.iter().find(|o| o.id == id)
    }

    /// Finds a mutable reference to a registered output by its Wayland global `id`.
    pub fn find_by_id_mut(&mut self, id: u32) -> Option<&mut WlOutput> {
        self.outputs.iter_mut().find(|o| o.id == id)
    }

    /// Finds an immutable reference to a registered output by its `name`.
    pub fn find_by_name(&self, name: &str) -> Option<&WlOutput> {
        self.outputs
            .iter()
            .find(|o| o.name.as_deref() == Some(name))
    }

    /// Finds a mutable reference to a registered output by its `name`.
    pub fn find_by_name_mut(&mut self, name: &str) -> Option<&mut WlOutput> {
        self.outputs
            .iter_mut()
            .find(|o| o.name.as_deref() == Some(name))
    }

    /// Removes and returns the output matching `id` from the list.
    pub fn destroy_output_by_id(&mut self, id: u32) -> VlcResult<WlOutput> {
        let pos = self
            .outputs
            .iter()
            .position(|o| o.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("wl_output id {id} not found")))?;
        Ok(self.outputs.remove(pos))
    }
}

/// Port of `struct output_list *output_list_create(struct vlc_window *wnd)`.
pub fn output_list_create(wnd: VlcWindow) -> OutputList {
    OutputList::create(wnd)
}

/// Port of `void output_list_destroy(struct output_list *)`.
pub fn output_list_destroy(list: OutputList) {
    list.destroy();
}

/// Port of `struct wl_output *output_create(struct output_list *, struct wl_registry *, uint32_t id, uint32_t version)`.
pub fn output_create<'a>(
    list: &'a mut OutputList,
    registry: &WlRegistry,
    id: u32,
    version: u32,
) -> VlcResult<&'a mut WlOutput> {
    list.create_output(registry, id, version)
}

/// Port of `struct wl_output *output_find_by_id(struct output_list *, uint32_t id)`.
pub fn output_find_by_id(list: &OutputList, id: u32) -> Option<&WlOutput> {
    list.find_by_id(id)
}

/// Port of `struct wl_output *output_find_by_name(struct output_list *, const char *name)`.
pub fn output_find_by_name<'a>(list: &'a OutputList, name: &str) -> Option<&'a WlOutput> {
    list.find_by_name(name)
}

/// Port of `void output_destroy(struct output_list *, struct wl_output *)`.
pub fn output_destroy(list: &mut OutputList, output: &WlOutput) -> VlcResult<WlOutput> {
    list.destroy_output_by_id(output.id)
}

/// Convenience helper to destroy an output directly by its Wayland global `id`.
pub fn output_destroy_by_id(list: &mut OutputList, id: u32) -> VlcResult<WlOutput> {
    list.destroy_output_by_id(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_create_find_and_destroy_lifecycle() {
        let wnd = VlcWindow::with_title(1, "VLC Wayland");
        let mut list = output_list_create(wnd);
        let registry = WlRegistry::new();

        {
            let out1 = output_create(&mut list, &registry, 10, 6).expect("create output 10");
            assert_eq!(out1.id, 10);
            assert_eq!(out1.version, WL_OUTPUT_MAX_VERSION);
            out1.set_name("DP-1");
            out1.set_mode(2560, 1440, 2).expect("valid mode");
        }

        {
            let out2 = output_create(&mut list, &registry, 20, 3).expect("create output 20");
            out2.set_name("HDMI-A-1");
        }

        assert_eq!(list.len(), 2);
        assert_eq!(output_find_by_id(&list, 10).map(|o| o.version), Some(4));
        assert_eq!(output_find_by_name(&list, "HDMI-A-1").map(|o| o.id), Some(20));
        assert!(output_find_by_name(&list, "eDP-1").is_none());

        let snapshot = output_find_by_id(&list, 10).cloned().expect("output 10 present");
        let removed = output_destroy(&mut list, &snapshot).expect("destroy output 10");
        assert_eq!(removed.id, 10);
        assert!(output_find_by_id(&list, 10).is_none());
        assert_eq!(list.len(), 1);

        output_list_destroy(list);
    }

    #[test]
    fn test_output_create_validation_and_duplicate_id() {
        let mut list = output_list_create(VlcWindow::new(42));
        let registry = WlRegistry::with_max_version(4);

        let zero_ver_err = output_create(&mut list, &registry, 1, 0).unwrap_err();
        assert!(matches!(zero_ver_err, VlcError::InvalidArg(_)));

        output_create(&mut list, &registry, 7, 2).expect("initial bind succeeds");
        let dup_err = output_create(&mut list, &registry, 7, 3).unwrap_err();
        assert!(matches!(dup_err, VlcError::InvalidArg(_)));
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn test_output_destroy_missing_and_invalid_mode() {
        let mut list = output_list_create(VlcWindow::new(9));
        let missing = output_destroy_by_id(&mut list, 999).unwrap_err();
        assert!(matches!(missing, VlcError::NotFound(_)));

        let mut out = WlOutput::new(5, 2);
        assert!(matches!(out.set_mode(-1, 1080, 1), Err(VlcError::InvalidArg(_))));
        assert!(matches!(out.set_mode(1920, 1080, 0), Err(VlcError::InvalidArg(_))));
        out.set_mode(1920, 1080, 1).expect("valid mode");
        assert_eq!((out.width_px, out.height_px, out.scale), (1920, 1080, 1));
    }
}
