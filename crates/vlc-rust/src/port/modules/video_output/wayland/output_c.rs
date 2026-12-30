//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/output.c`
//! (and its companion declarations in `modules/video_output/wayland/output.h`).
//!
//! Wayland `wl_output` listener, registry binding, and VLC window output-device
//! reporting for `vlc_window_t`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/wayland/output.c` (~270 LOC)
//! - Copyright © 2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{BTreeMap, VecDeque};

use crate::prelude::*;

/// `WL_OUTPUT_DONE_SINCE_VERSION`: protocol version that introduced `wl_output.done`.
pub const WL_OUTPUT_DONE_SINCE_VERSION: u32 = 2;

/// `WL_OUTPUT_RELEASE_SINCE_VERSION`: protocol version that introduced `wl_output.release`.
pub const WL_OUTPUT_RELEASE_SINCE_VERSION: u32 = 3;

/// `WL_OUTPUT_NAME_SINCE_VERSION`: protocol version that introduced `wl_output.name`.
pub const WL_OUTPUT_NAME_SINCE_VERSION: u32 = 4;

/// `WL_OUTPUT_DESCRIPTION_SINCE_VERSION`: protocol version that introduced `wl_output.description`.
pub const WL_OUTPUT_DESCRIPTION_SINCE_VERSION: u32 = 4;

/// Maximum `wl_output` interface version bound by `output_create` (clamped to 3 in upstream).
pub const WL_OUTPUT_MAX_BIND_VERSION: u32 = 3;

/// Opaque handle representing a bound `struct wl_output *` Wayland proxy.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WlOutput(pub u64);

/// How a bound `wl_output` proxy is torn down upon destruction.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WlOutputTeardown {
    /// Sent when `version >= WL_OUTPUT_RELEASE_SINCE_VERSION` (`wl_output_release`).
    Release,
    /// Sent when `version < WL_OUTPUT_RELEASE_SINCE_VERSION` (`wl_output_destroy`).
    Destroy,
}

/// Registry abstraction corresponding to `wl_registry_bind` and `wl_output_release`/`destroy`.
pub trait WlOutputRegistry {
    /// Binds a `wl_output` global (`id`) at negotiated `version`.
    fn bind_output(&mut self, id: u32, version: u32) -> VlcResult<WlOutput>;

    /// Releases or destroys a previously bound `wl_output` proxy.
    fn teardown_output(&mut self, output: WlOutput, method: WlOutputTeardown);
}

/// Window owner sink corresponding to `vlc_window_t` (`vlc_window_ReportOutputDevice` and `msg_Dbg`).
pub trait VlcWindowOutputSink {
    /// Reports an output device addition/update (`description = Some(...)`) or removal
    /// (`description = None`), mirroring `vlc_window_ReportOutputDevice(wnd, id, desc)`.
    fn report_output_device(&mut self, id: &str, description: Option<&str>);

    /// Receives debug log messages mirroring `msg_Dbg(wnd, ...)`.
    fn msg_dbg(&mut self, _message: &str) {}
}

/// Events delivered by `struct wl_output_listener`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WlOutputEvent<'a> {
    Geometry {
        x: i32,
        y: i32,
        width_mm: i32,
        height_mm: i32,
        subpixel: i32,
        make: &'a str,
        model: &'a str,
        transform: i32,
    },
    Mode {
        flags: u32,
        width_px: i32,
        height_px: i32,
        refresh_mhz: i32,
    },
    Done,
    Scale {
        factor: i32,
    },
    Name(&'a str),
    Description(&'a str),
}

/// Per-output state (`struct output_data`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OutputData {
    pub wl_output: WlOutput,
    pub id: u32,
    pub version: u32,
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Collection of bound Wayland outputs owned by a `vlc_window_t` (`struct output_list`).
#[derive(Debug, Clone)]
pub struct OutputList<W: VlcWindowOutputSink> {
    owner: W,
    outputs: VecDeque<OutputData>,
}

impl<W: VlcWindowOutputSink> OutputList<W> {
    /// Creates an empty output list for `owner` (`output_list_create`).
    pub fn new(owner: W) -> Self {
        Self {
            owner,
            outputs: VecDeque::new(),
        }
    }

    /// Returns a shared reference to the owning window sink.
    pub fn owner(&self) -> &W {
        &self.owner
    }

    /// Returns a mutable reference to the owning window sink.
    pub fn owner_mut(&mut self) -> &mut W {
        &mut self.owner
    }

    /// Consumes the list and returns the owning window sink.
    ///
    /// Prefer [`OutputList::destroy`] when outputs may still be bound so teardown
    /// notifications and proxy releases are emitted first.
    pub fn into_owner(self) -> W {
        self.owner
    }

    /// Returns the number of tracked `wl_output` entries.
    pub fn len(&self) -> usize {
        self.outputs.len()
    }

    /// Returns `true` if no outputs are tracked.
    pub fn is_empty(&self) -> bool {
        self.outputs.is_empty()
    }

    /// Returns a slice-like iterator over tracked outputs (most recently added first,
    /// matching `wl_list_insert` head insertion).
    pub fn iter(&self) -> impl Iterator<Item = &OutputData> {
        self.outputs.iter()
    }

    /// Binds a `wl_output` global and registers it in the list (`output_create`).
    ///
    /// The negotiated protocol version is clamped to `WL_OUTPUT_MAX_BIND_VERSION` (`3`),
    /// matching upstream `if (version > 3) version = 3;`.
    pub fn create_output<R: WlOutputRegistry>(
        &mut self,
        registry: &mut R,
        id: u32,
        version: u32,
    ) -> VlcResult<WlOutput> {
        let bound_version = version.min(WL_OUTPUT_MAX_BIND_VERSION);
        let wl_output = registry.bind_output(id, bound_version)?;

        let od = OutputData {
            wl_output,
            id,
            version: bound_version,
            name: None,
            description: None,
        };
        // Mirrors wl_list_insert(&ol->outputs, &od->node) head insertion.
        self.outputs.push_front(od);
        Ok(wl_output)
    }

    /// Destroys a single bound output (`output_destroy`).
    ///
    /// If the output has a known name, `vlc_window_ReportOutputDevice(owner, name, NULL)`
    /// is reported before removing it and issuing `Release` or `Destroy`.
    pub fn destroy_output<R: WlOutputRegistry>(
        &mut self,
        registry: &mut R,
        wl_output: WlOutput,
    ) -> VlcResult<()> {
        let pos = self
            .outputs
            .iter()
            .position(|od| od.wl_output == wl_output)
            .ok_or_else(|| {
                VlcError::NotFound(format!("wl_output handle {} not in output_list", wl_output.0))
            })?;

        let od = self
            .outputs
            .remove(pos)
            .ok_or(VlcError::NoObj)?;

        if let Some(name) = od.name.as_deref() {
            self.owner.report_output_device(name, None);
        }

        let method = if od.version >= WL_OUTPUT_RELEASE_SINCE_VERSION {
            WlOutputTeardown::Release
        } else {
            WlOutputTeardown::Destroy
        };
        registry.teardown_output(od.wl_output, method);
        Ok(())
    }

    /// Finds a tracked output by global Wayland `id` (`output_find_by_id`).
    pub fn find_by_id(&self, id: u32) -> Option<WlOutput> {
        self.outputs
            .iter()
            .find(|od| od.id == id)
            .map(|od| od.wl_output)
    }

    /// Finds a tracked output by its reported/synthesized `name` (`output_find_by_name`).
    pub fn find_by_name(&self, name: &str) -> Option<WlOutput> {
        self.outputs
            .iter()
            .find(|od| od.name.as_deref() == Some(name))
            .map(|od| od.wl_output)
    }

    /// Returns a reference to the `OutputData` for a given `WlOutput` handle.
    pub fn get(&self, wl_output: WlOutput) -> Option<&OutputData> {
        self.outputs.iter().find(|od| od.wl_output == wl_output)
    }

    /// Destroys all outputs in the list (`output_list_destroy`) and returns the owner.
    pub fn destroy<R: WlOutputRegistry>(mut self, registry: &mut R) -> WlOutputListDestroyResult<W> {
        while let Some(front) = self.outputs.front().map(|od| od.wl_output) {
            let _ = self.destroy_output(registry, front);
        }
        WlOutputListDestroyResult { owner: self.owner }
    }

    /// Dispatches a `wl_output` listener event for `wl_output`.
    pub fn dispatch_event(
        &mut self,
        wl_output: WlOutput,
        event: WlOutputEvent<'_>,
    ) -> VlcResult<()> {
        match event {
            WlOutputEvent::Geometry {
                x,
                y,
                width_mm,
                height_mm,
                subpixel,
                make,
                model,
                transform,
            } => self.on_geometry(
                wl_output, x, y, width_mm, height_mm, subpixel, make, model, transform,
            ),
            WlOutputEvent::Mode {
                flags,
                width_px,
                height_px,
                refresh_mhz,
            } => self.on_mode(wl_output, flags, width_px, height_px, refresh_mhz),
            WlOutputEvent::Done => self.on_done(wl_output),
            WlOutputEvent::Scale { factor } => self.on_scale(wl_output, factor),
            WlOutputEvent::Name(name) => self.on_name(wl_output, name),
            WlOutputEvent::Description(description) => self.on_description(wl_output, description),
        }
    }

    /// Handles `wl_output.geometry` (`output_geometry_cb`).
    #[allow(clippy::too_many_arguments)]
    pub fn on_geometry(
        &mut self,
        wl_output: WlOutput,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sp: i32,
        make: &str,
        model: &str,
        transform: i32,
    ) -> VlcResult<()> {
        let idx = self.index_of(wl_output)?;
        let id = self.outputs[idx].id;
        let version = self.outputs[idx].version;

        let msg = format!(
            "output {} geometry: {}x{}mm+{}+{}, subpixel {}, transform {}",
            id, w, h, x, y, sp, transform
        );
        self.owner.msg_dbg(&msg);

        if version < WL_OUTPUT_NAME_SINCE_VERSION {
            self.outputs[idx].name = Some(id.to_string());
        }
        if version < WL_OUTPUT_DESCRIPTION_SINCE_VERSION {
            self.outputs[idx].description = Some(format!("{make} - {model}"));
        }
        Ok(())
    }

    /// Handles `wl_output.mode` (`output_mode_cb`).
    pub fn on_mode(
        &mut self,
        wl_output: WlOutput,
        flags: u32,
        w: i32,
        h: i32,
        vr: i32,
    ) -> VlcResult<()> {
        let idx = self.index_of(wl_output)?;
        let id = self.outputs[idx].id;
        let version = self.outputs[idx].version;

        let quot = vr / 1000;
        let rem = (vr % 1000).abs();
        let msg = format!(
            "output {} mode: 0x{:x} {}x{}, {}.{:03} Hz",
            id, flags, w, h, quot, rem
        );
        self.owner.msg_dbg(&msg);

        if version < WL_OUTPUT_DONE_SINCE_VERSION {
            // Ancient display server without wl_output.done
            self.emit_done(idx);
        }
        Ok(())
    }

    /// Handles `wl_output.done` (`output_done_cb`).
    pub fn on_done(&mut self, wl_output: WlOutput) -> VlcResult<()> {
        let idx = self.index_of(wl_output)?;
        self.emit_done(idx);
        Ok(())
    }

    /// Handles `wl_output.scale` (`output_scale_cb`).
    pub fn on_scale(&mut self, wl_output: WlOutput, factor: i32) -> VlcResult<()> {
        let idx = self.index_of(wl_output)?;
        let id = self.outputs[idx].id;
        let msg = format!("output {} scale: {}", id, factor);
        self.owner.msg_dbg(&msg);
        Ok(())
    }

    /// Handles `wl_output.name` (`output_name_cb`).
    pub fn on_name(&mut self, wl_output: WlOutput, name: &str) -> VlcResult<()> {
        let idx = self.index_of(wl_output)?;
        self.outputs[idx].name = Some(name.to_owned());
        Ok(())
    }

    /// Handles `wl_output.description` (`output_description_cb`).
    pub fn on_description(&mut self, wl_output: WlOutput, description: &str) -> VlcResult<()> {
        let idx = self.index_of(wl_output)?;
        self.outputs[idx].description = Some(description.to_owned());
        Ok(())
    }

    fn index_of(&self, wl_output: WlOutput) -> VlcResult<usize> {
        self.outputs
            .iter()
            .position(|od| od.wl_output == wl_output)
            .ok_or_else(|| {
                VlcError::NotFound(format!("wl_output handle {} not in output_list", wl_output.0))
            })
    }

    fn emit_done(&mut self, idx: usize) {
        let od = &self.outputs[idx];
        if let Some(name) = od.name.as_deref() {
            let description = od.description.as_deref().unwrap_or(name);
            self.owner.report_output_device(name, Some(description));
        }
    }
}

/// Result returned by [`OutputList::destroy`], returning ownership of the window sink.
#[derive(Debug, Clone)]
pub struct WlOutputListDestroyResult<W> {
    pub owner: W,
}

/// Free-function wrapper matching `output_list_create(vlc_window_t *wnd)`.
pub fn output_list_create<W: VlcWindowOutputSink>(wnd: W) -> OutputList<W> {
    OutputList::new(wnd)
}

/// Free-function wrapper matching `output_create(ol, registry, id, version)`.
pub fn output_create<W: VlcWindowOutputSink, R: WlOutputRegistry>(
    ol: &mut OutputList<W>,
    registry: &mut R,
    id: u32,
    version: u32,
) -> VlcResult<WlOutput> {
    ol.create_output(registry, id, version)
}

/// Free-function wrapper matching `output_destroy(ol, wo)`.
pub fn output_destroy<W: VlcWindowOutputSink, R: WlOutputRegistry>(
    ol: &mut OutputList<W>,
    registry: &mut R,
    wo: WlOutput,
) -> VlcResult<()> {
    ol.destroy_output(registry, wo)
}

/// Free-function wrapper matching `output_find_by_id(ol, id)`.
pub fn output_find_by_id<W: VlcWindowOutputSink>(
    ol: &OutputList<W>,
    id: u32,
) -> Option<WlOutput> {
    ol.find_by_id(id)
}

/// Free-function wrapper matching `output_find_by_name(ol, name)`.
pub fn output_find_by_name<W: VlcWindowOutputSink>(
    ol: &OutputList<W>,
    name: &str,
) -> Option<WlOutput> {
    ol.find_by_name(name)
}

/// Free-function wrapper matching `output_list_destroy(ol)`.
pub fn output_list_destroy<W: VlcWindowOutputSink, R: WlOutputRegistry>(
    ol: OutputList<W>,
    registry: &mut R,
) -> W {
    ol.destroy(registry).owner
}

/// Concrete in-memory `VlcWindowOutputSink` recording reported devices and debug logs.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct MemoryWindowOutputSink {
    pub devices: BTreeMap<String, String>,
    pub reports: Vec<(String, Option<String>)>,
    pub debug_logs: Vec<String>,
}

impl MemoryWindowOutputSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcWindowOutputSink for MemoryWindowOutputSink {
    fn report_output_device(&mut self, id: &str, description: Option<&str>) {
        self.reports
            .push((id.to_owned(), description.map(str::to_owned)));
        match description {
            Some(desc) => {
                self.devices.insert(id.to_owned(), desc.to_owned());
            }
            None => {
                self.devices.remove(id);
            }
        }
    }

    fn msg_dbg(&mut self, message: &str) {
        self.debug_logs.push(message.to_owned());
    }
}

/// Concrete in-memory `WlOutputRegistry` useful for deterministic tests and headless state.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct MemoryWlRegistry {
    next_handle: u64,
    pub live: BTreeMap<WlOutput, (u32, u32)>,
    pub teardowns: Vec<(WlOutput, WlOutputTeardown)>,
}

impl MemoryWlRegistry {
    pub fn new() -> Self {
        Self {
            next_handle: 1,
            live: BTreeMap::new(),
            teardowns: Vec::new(),
        }
    }
}

impl WlOutputRegistry for MemoryWlRegistry {
    fn bind_output(&mut self, id: u32, version: u32) -> VlcResult<WlOutput> {
        let handle = WlOutput(self.next_handle);
        self.next_handle = self
            .next_handle
            .checked_add(1)
            .ok_or(VlcError::NoMem)?;
        self.live.insert(handle, (id, version));
        Ok(handle)
    }

    fn teardown_output(&mut self, output: WlOutput, method: WlOutputTeardown) {
        self.live.remove(&output);
        self.teardowns.push((output, method));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_clamping_and_teardown_method() {
        let mut reg = MemoryWlRegistry::new();
        let mut ol = output_list_create(MemoryWindowOutputSink::new());

        let wo_v4 = output_create(&mut ol, &mut reg, 10, 4).expect("bind v4->v3");
        let wo_v2 = output_create(&mut ol, &mut reg, 20, 2).expect("bind v2");

        assert_eq!(ol.get(wo_v4).unwrap().version, WL_OUTPUT_MAX_BIND_VERSION);
        assert_eq!(reg.live.get(&wo_v4), Some(&(10, 3)));
        assert_eq!(reg.live.get(&wo_v2), Some(&(20, 2)));

        output_destroy(&mut ol, &mut reg, wo_v4).unwrap();
        output_destroy(&mut ol, &mut reg, wo_v2).unwrap();

        assert_eq!(
            reg.teardowns,
            vec![
                (wo_v4, WlOutputTeardown::Release),
                (wo_v2, WlOutputTeardown::Destroy),
            ]
        );
        assert!(ol.is_empty());
    }

    #[test]
    fn ancient_v1_mode_triggers_done_and_formats_refresh() {
        let mut reg = MemoryWlRegistry::new();
        let mut ol = output_list_create(MemoryWindowOutputSink::new());

        let wo = output_create(&mut ol, &mut reg, 7, 1).unwrap();
        ol.dispatch_event(
            wo,
            WlOutputEvent::Geometry {
                x: 0,
                y: 0,
                width_mm: 527,
                height_mm: 296,
                subpixel: 1,
                make: "Dell",
                model: "U2415",
                transform: 0,
            },
        )
        .unwrap();

        assert!(ol.owner().devices.is_empty());

        ol.dispatch_event(
            wo,
            WlOutputEvent::Mode {
                flags: 0x3,
                width_px: 1920,
                height_px: 1200,
                refresh_mhz: 59_950,
            },
        )
        .unwrap();

        assert_eq!(
            ol.owner().devices.get("7").map(String::as_str),
            Some("Dell - U2415")
        );
        assert!(
            ol.owner()
                .debug_logs
                .iter()
                .any(|l| l.contains("59.950 Hz") && l.contains("0x3"))
        );
    }

    #[test]
    fn done_fallback_description_and_find_and_destroy_unregisters() {
        let mut reg = MemoryWlRegistry::new();
        let mut ol = output_list_create(MemoryWindowOutputSink::new());

        let wo = output_create(&mut ol, &mut reg, 42, 3).unwrap();
        ol.dispatch_event(wo, WlOutputEvent::Name("DP-1")).unwrap();
        ol.dispatch_event(wo, WlOutputEvent::Scale { factor: 2 })
            .unwrap();
        ol.dispatch_event(wo, WlOutputEvent::Done).unwrap();

        assert_eq!(
            ol.owner().devices.get("DP-1").map(String::as_str),
            Some("DP-1")
        );
        assert_eq!(output_find_by_id(&ol, 42), Some(wo));
        assert_eq!(output_find_by_name(&ol, "DP-1"), Some(wo));
        assert_eq!(output_find_by_name(&ol, "HDMI-1"), None);

        ol.dispatch_event(wo, WlOutputEvent::Description("Primary 4K"))
            .unwrap();
        ol.dispatch_event(wo, WlOutputEvent::Done).unwrap();
        assert_eq!(
            ol.owner().devices.get("DP-1").map(String::as_str),
            Some("Primary 4K")
        );

        output_destroy(&mut ol, &mut reg, wo).unwrap();
        assert!(!ol.owner().devices.contains_key("DP-1"));
        assert_eq!(
            ol.owner().reports.last(),
            Some(&("DP-1".to_owned(), None))
        );
    }

    #[test]
    fn list_destroy_clears_all_outputs() {
        let mut reg = MemoryWlRegistry::new();
        let mut ol = output_list_create(MemoryWindowOutputSink::new());

        let wo1 = output_create(&mut ol, &mut reg, 1, 3).unwrap();
        let wo2 = output_create(&mut ol, &mut reg, 2, 2).unwrap();
        ol.on_name(wo1, "eDP-1").unwrap();
        ol.on_done(wo1).unwrap();
        ol.on_name(wo2, "HDMI-A-1").unwrap();
        ol.on_done(wo2).unwrap();

        let sink = output_list_destroy(ol, &mut reg);
        assert!(sink.devices.is_empty());
        assert!(reg.live.is_empty());
        assert_eq!(reg.teardowns.len(), 2);
    }
}
