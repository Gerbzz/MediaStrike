//! Pure-Rust port of `videolan/vlc` `src/audio_output/meter.c` (and its
//! public `vlc_audio_meter_*` contract from `include/vlc_aout.h`).
//!
//! Upstream provenance:
//! - File: `src/audio_output/meter.c`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License as published by the Free
//!   Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Category label passed to `aout_filter_Create` by `vlc_audio_meter_CreatePluginFilter`.
pub const AUDIO_METER_FILTER_TYPE: &str = "audio meter";

/// Audio loudness measurement (`struct vlc_audio_loudness` in `include/vlc_aout.h`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcAudioLoudness {
    /// Momentary loudness (last 400 ms), in LUFS.
    pub loudness_momentary: f64,
    /// Short term loudness (last 3 seconds), in LUFS.
    pub loudness_shortterm: f64,
    /// Integrated loudness (global), in LUFS.
    pub loudness_integrated: f64,
    /// Loudness range, in LU.
    pub loudness_range: f64,
    /// True Peak, in dBTP.
    pub truepeak: f64,
}

/// Audio meter callback interface (`struct vlc_audio_meter_cbs` in `include/vlc_aout.h`).
///
/// Triggered from `VlcAudioMeter::process` (`vlc_audio_meter_Process`) and
/// `VlcAudioMeter::flush` (`vlc_audio_meter_Flush`).
pub trait VlcAudioMeterCbs: Send + Sync {
    /// Called when new loudness measurements are available.
    ///
    /// `date` is the absolute timestamp (`plugin->last_date`) of the measurement.
    fn on_loudness(&self, date: VlcTick, loudness: &VlcAudioLoudness);
}

/// Closure-backed adapter implementing [`VlcAudioMeterCbs`].
pub struct ClosureAudioMeterCbs<F>(pub F);

impl<F> VlcAudioMeterCbs for ClosureAudioMeterCbs<F>
where
    F: Fn(VlcTick, &VlcAudioLoudness) + Send + Sync,
{
    fn on_loudness(&self, date: VlcTick, loudness: &VlcAudioLoudness) {
        (self.0)(date, loudness);
    }
}

/// Audio meter plugin owner (`struct vlc_audio_meter_plugin_owner` in `include/vlc_aout.h`).
///
/// Holds the callback target registered with `VlcAudioMeter::add_plugin`.
#[derive(Clone)]
pub struct VlcAudioMeterPluginOwner {
    cbs: Arc<dyn VlcAudioMeterCbs>,
}

impl VlcAudioMeterPluginOwner {
    /// Creates an owner from a shared [`VlcAudioMeterCbs`] implementation.
    pub fn new(cbs: Arc<dyn VlcAudioMeterCbs>) -> Self {
        Self { cbs }
    }

    /// Creates an owner from a closure invoked on loudness updates.
    pub fn from_fn<F>(f: F) -> Self
    where
        F: Fn(VlcTick, &VlcAudioLoudness) + Send + Sync + 'static,
    {
        Self {
            cbs: Arc::new(ClosureAudioMeterCbs(f)),
        }
    }

    /// Dispatches a loudness measurement to the registered callback.
    pub fn on_loudness(&self, date: VlcTick, loudness: &VlcAudioLoudness) {
        self.cbs.on_loudness(date, loudness);
    }
}

/// Opaque handle to a registered audio meter plugin (`vlc_audio_meter_plugin *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VlcAudioMeterPluginId(u64);

/// Audio sample format descriptor (`audio_sample_format_t` in `include/vlc_es.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub original_channels: u32,
    pub chan_mode: u16,
    pub channels: u8,
    pub bitspersample: u8,
    pub blockalign: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

/// Parsed module configuration entry (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Parses a VLC module chain string `"name{opt1=val1,opt2=val2}"` (`config_ChainCreate`).
///
/// Returns `None` if the chain has an empty module name or unmatched braces.
pub fn parse_config_chain(chain: &str) -> Option<(String, Vec<ConfigChainItem>)> {
    let trimmed = chain.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (raw_name, rest) = match trimmed.find('{') {
        Some(idx) => (&trimmed[..idx], Some(&trimmed[idx + 1..])),
        None => (trimmed, None),
    };

    let name = raw_name.trim();
    if name.is_empty() || name.contains(char::is_whitespace) {
        // VLC module names may be followed by whitespace before '{' or end.
        let token = name.split_whitespace().next().unwrap_or("");
        if token.is_empty() {
            return None;
        }
        return parse_chain_options(token.to_string(), rest);
    }

    parse_chain_options(name.to_string(), rest)
}

fn parse_chain_options(
    name: String,
    rest: Option<&str>,
) -> Option<(String, Vec<ConfigChainItem>)> {
    let Some(opts_str) = rest else {
        return Some((name, Vec::new()));
    };

    let body = opts_str.trim();
    let body = body.strip_suffix('}')?;

    let mut items = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in body.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            ',' => {
                push_chain_item(&mut items, &current);
                current.clear();
            }
            _ => current.push(ch),
        }
    }

    if quote.is_some() || escaped {
        return None;
    }
    push_chain_item(&mut items, &current);

    Some((name, items))
}

fn push_chain_item(items: &mut Vec<ConfigChainItem>, raw: &str) {
    let entry = raw.trim();
    if entry.is_empty() {
        return;
    }
    if let Some((k, v)) = entry.split_once('=') {
        let key = k.trim();
        if !key.is_empty() {
            items.push(ConfigChainItem {
                name: key.to_string(),
                value: Some(v.trim().to_string()),
            });
        }
    } else {
        items.push(ConfigChainItem {
            name: entry.to_string(),
            value: None,
        });
    }
}

/// Filter-side owner bridge passed to created audio meter filter instances
/// (`filter_owner_t` in `vlc_audio_meter_CreatePluginFilter`).
#[derive(Clone)]
pub struct FilterAudioOwner {
    last_date: Arc<AtomicI64>,
    owner: VlcAudioMeterPluginOwner,
}

impl FilterAudioOwner {
    /// Emits a loudness measurement using the plugin's most recent block end date
    /// (`vlc_audio_meter_OnLoudnessChanged`).
    pub fn notify_loudness_changed(&self, loudness: &VlcAudioLoudness) {
        let date = self.last_date.load(Ordering::Acquire);
        self.owner.on_loudness(date, loudness);
    }
}

/// Safe pure-Rust interface representing an instantiated audio meter filter (`filter_t`).
pub trait AudioMeterFilter: Send {
    /// Mirrors `filter->ops->filter_audio(filter, block)`.
    ///
    /// Audio meter filters inspect `block` without modifying or consuming it.
    fn filter_audio(&mut self, block: &VlcFrame, owner: &FilterAudioOwner) -> VlcResult<()>;

    /// Mirrors `filter_Flush(filter)`.
    fn flush(&mut self, _owner: &FilterAudioOwner) {}

    /// Mirrors `filter->ops->drain_audio != NULL`.
    ///
    /// Upstream `vlc_audio_meter_AddPlugin` rejects filters that implement `drain_audio`.
    fn supports_drain(&self) -> bool {
        false
    }
}

/// Request parameters passed to [`AudioMeterFilterFactory`] (`aout_filter_Create`).
#[derive(Debug, Clone)]
pub struct AudioMeterFilterRequest<'a> {
    pub filter_type: &'a str,
    pub name: &'a str,
    pub fmt_in: &'a AudioSampleFormat,
    pub fmt_out: &'a AudioSampleFormat,
    pub cfg: &'a [ConfigChainItem],
    pub const_fmt: bool,
}

/// Factory trait simulating VLC's `aout_filter_Create` for audio meter plugins.
pub trait AudioMeterFilterFactory: Send + Sync {
    fn create_filter(
        &self,
        req: AudioMeterFilterRequest<'_>,
        owner: FilterAudioOwner,
    ) -> VlcResult<Box<dyn AudioMeterFilter>>;
}

impl<F> AudioMeterFilterFactory for F
where
    F: Fn(AudioMeterFilterRequest<'_>, FilterAudioOwner) -> VlcResult<Box<dyn AudioMeterFilter>>
        + Send
        + Sync,
{
    fn create_filter(
        &self,
        req: AudioMeterFilterRequest<'_>,
        owner: FilterAudioOwner,
    ) -> VlcResult<Box<dyn AudioMeterFilter>> {
        (self)(req, owner)
    }
}

/// Lightweight parent object context (`vlc_object_t *`) holding the filter factory.
#[derive(Clone)]
pub struct VlcMeterParent {
    factory: Arc<dyn AudioMeterFilterFactory>,
}

impl VlcMeterParent {
    /// Creates a parent context backed by the given filter factory.
    pub fn new(factory: Arc<dyn AudioMeterFilterFactory>) -> Self {
        Self { factory }
    }

    /// Creates a parent context from a closure implementing `aout_filter_Create`.
    pub fn from_fn<F>(f: F) -> Self
    where
        F: Fn(AudioMeterFilterRequest<'_>, FilterAudioOwner) -> VlcResult<Box<dyn AudioMeterFilter>>
            + Send
            + Sync
            + 'static,
    {
        Self {
            factory: Arc::new(f),
        }
    }
}

/// Internal per-plugin state (`struct vlc_audio_meter_plugin`).
struct VlcAudioMeterPlugin {
    id: VlcAudioMeterPluginId,
    name: String,
    cfg: Vec<ConfigChainItem>,
    filter: Option<Box<dyn AudioMeterFilter>>,
    last_date: Arc<AtomicI64>,
    owner: VlcAudioMeterPluginOwner,
}

impl VlcAudioMeterPlugin {
    fn filter_owner(&self) -> FilterAudioOwner {
        FilterAudioOwner {
            last_date: Arc::clone(&self.last_date),
            owner: self.owner.clone(),
        }
    }
}

struct MeterState {
    fmt: Option<AudioSampleFormat>,
    plugins: Vec<VlcAudioMeterPlugin>,
}

/// Audio meter coordinator (`struct vlc_audio_meter`).
///
/// Manages a thread-safe list of `"audio meter"` filter plugins, reloads them
/// when the audio format changes, feeds audio frames to each active plugin,
/// and forwards loudness measurements with `date + block.length` timestamps.
pub struct VlcAudioMeter {
    lock: Mutex<MeterState>,
    parent: VlcMeterParent,
    next_id: AtomicU64,
}

impl VlcAudioMeter {
    /// Initializes a new audio meter (`vlc_audio_meter_Init`).
    pub fn init(parent: VlcMeterParent) -> Self {
        Self {
            lock: Mutex::new(MeterState {
                fmt: None,
                plugins: Vec::new(),
            }),
            parent,
            next_id: AtomicU64::new(1),
        }
    }

    /// Destroys all registered plugins and resets format state (`vlc_audio_meter_Destroy`).
    pub fn destroy(&mut self) {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.plugins.clear();
        guard.fmt = None;
    }

    fn create_plugin_filter(
        parent: &VlcMeterParent,
        fmt: &AudioSampleFormat,
        plugin: &VlcAudioMeterPlugin,
    ) -> VlcResult<Box<dyn AudioMeterFilter>> {
        let filter_owner = plugin.filter_owner();
        let req = AudioMeterFilterRequest {
            filter_type: AUDIO_METER_FILTER_TYPE,
            name: &plugin.name,
            fmt_in: fmt,
            fmt_out: fmt,
            cfg: &plugin.cfg,
            const_fmt: true,
        };
        let filter = parent.factory.create_filter(req, filter_owner)?;
        if filter.supports_drain() {
            return Err(VlcError::Unsupported(
                "audio meter filter must not implement drain_audio".to_string(),
            ));
        }
        Ok(filter)
    }

    /// Adds an `"audio meter"` plugin (`vlc_audio_meter_AddPlugin`).
    ///
    /// `chain` follows VLC's `"name{option1=a,option2=b}"` convention. If a format
    /// has already been configured via [`Self::reset`], the filter is created immediately;
    /// otherwise it is loaded on the next [`Self::reset`].
    pub fn add_plugin(
        &self,
        chain: &str,
        owner: VlcAudioMeterPluginOwner,
    ) -> VlcResult<VlcAudioMeterPluginId> {
        let (name, cfg) = parse_config_chain(chain)
            .ok_or_else(|| VlcError::InvalidArg("invalid audio meter plugin chain".to_string()))?;

        let id = VlcAudioMeterPluginId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let mut plugin = VlcAudioMeterPlugin {
            id,
            name,
            cfg,
            filter: None,
            last_date: Arc::new(AtomicI64::new(VLC_TICK_INVALID)),
            owner,
        };

        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(fmt) = guard.fmt {
            let filter = Self::create_plugin_filter(&self.parent, &fmt, &plugin)?;
            plugin.filter = Some(filter);
        }
        guard.plugins.push(plugin);
        Ok(id)
    }

    /// Removes and drops an `"audio meter"` plugin (`vlc_audio_meter_RemovePlugin`).
    pub fn remove_plugin(&self, plugin_id: VlcAudioMeterPluginId) -> bool {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(idx) = guard.plugins.iter().position(|p| p.id == plugin_id) {
            guard.plugins.remove(idx);
            true
        } else {
            false
        }
    }

    /// Sets or resets the audio sample format and reloads all plugins (`vlc_audio_meter_Reset`).
    ///
    /// Passing `None` unloads all active filters. Passing `Some(fmt)` reloads every
    /// registered plugin with the new format; if any plugin fails to create, stops
    /// loading subsequent plugins and returns `Err(VlcError::Generic(_))` matching
    /// upstream `VLC_EGENERIC`.
    pub fn reset(&self, fmt: Option<&AudioSampleFormat>) -> VlcResult<()> {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.fmt = fmt.copied();
        let active_fmt = guard.fmt;

        for plugin in &mut guard.plugins {
            plugin.filter = None;
            plugin.last_date.store(VLC_TICK_INVALID, Ordering::Release);

            if let Some(ref f) = active_fmt {
                match Self::create_plugin_filter(&self.parent, f, plugin) {
                    Ok(filter) => plugin.filter = Some(filter),
                    Err(err) => {
                        return Err(VlcError::Generic(format!(
                            "failed to load audio meter plugin '{}': {err}",
                            plugin.name
                        )));
                    }
                }
            }
        }

        Ok(())
    }

    /// Processes an audio block through every active meter plugin (`vlc_audio_meter_Process`).
    ///
    /// Updates each active plugin's `last_date` to `date + block.length` before invoking
    /// `filter_audio`.
    pub fn process(&self, block: &VlcFrame, date: VlcTick) -> VlcResult<()> {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let end_date = date.saturating_add(block.length);

        for plugin in &mut guard.plugins {
            let filter_owner = plugin.filter_owner();
            if let Some(filter) = plugin.filter.as_mut() {
                plugin.last_date.store(end_date, Ordering::Release);
                filter.filter_audio(block, &filter_owner)?;
            }
        }

        Ok(())
    }

    /// Flushes all active meter plugins (`vlc_audio_meter_Flush`).
    pub fn flush(&self) {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());

        for plugin in &mut guard.plugins {
            let filter_owner = plugin.filter_owner();
            if let Some(filter) = plugin.filter.as_mut() {
                filter.flush(&filter_owner);
            }
        }
    }

    /// Returns the number of registered plugins.
    pub fn plugin_count(&self) -> usize {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.plugins.len()
    }

    /// Returns the currently configured audio format, if any.
    pub fn format(&self) -> Option<AudioSampleFormat> {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.fmt
    }
}

impl Drop for VlcAudioMeter {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// C-style alias for [`VlcAudioMeter::init`] (`vlc_audio_meter_Init`).
pub fn vlc_audio_meter_init(parent: VlcMeterParent) -> VlcAudioMeter {
    VlcAudioMeter::init(parent)
}

/// C-style alias for [`VlcAudioMeter::destroy`] (`vlc_audio_meter_Destroy`).
pub fn vlc_audio_meter_destroy(meter: &mut VlcAudioMeter) {
    meter.destroy();
}

/// C-style alias for [`VlcAudioMeter::add_plugin`] (`vlc_audio_meter_AddPlugin`).
pub fn vlc_audio_meter_add_plugin(
    meter: &VlcAudioMeter,
    chain: &str,
    owner: VlcAudioMeterPluginOwner,
) -> VlcResult<VlcAudioMeterPluginId> {
    meter.add_plugin(chain, owner)
}

/// C-style alias for [`VlcAudioMeter::remove_plugin`] (`vlc_audio_meter_RemovePlugin`).
pub fn vlc_audio_meter_remove_plugin(
    meter: &VlcAudioMeter,
    plugin: VlcAudioMeterPluginId,
) -> bool {
    meter.remove_plugin(plugin)
}

/// C-style alias for [`VlcAudioMeter::reset`] (`vlc_audio_meter_Reset`).
pub fn vlc_audio_meter_reset(
    meter: &VlcAudioMeter,
    fmt: Option<&AudioSampleFormat>,
) -> VlcResult<()> {
    meter.reset(fmt)
}

/// C-style alias for [`VlcAudioMeter::process`] (`vlc_audio_meter_Process`).
pub fn vlc_audio_meter_process(
    meter: &VlcAudioMeter,
    block: &VlcFrame,
    date: VlcTick,
) -> VlcResult<()> {
    meter.process(block, date)
}

/// C-style alias for [`VlcAudioMeter::flush`] (`vlc_audio_meter_Flush`).
pub fn vlc_audio_meter_flush(meter: &VlcAudioMeter) {
    meter.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockLoudnessFilter {
        loudness: VlcAudioLoudness,
        drain_supported: bool,
        flush_emits: bool,
        dropped: Arc<AtomicUsize>,
    }

    impl AudioMeterFilter for MockLoudnessFilter {
        fn filter_audio(&mut self, _block: &VlcFrame, owner: &FilterAudioOwner) -> VlcResult<()> {
            owner.notify_loudness_changed(&self.loudness);
            Ok(())
        }

        fn flush(&mut self, owner: &FilterAudioOwner) {
            if self.flush_emits {
                owner.notify_loudness_changed(&self.loudness);
            }
        }

        fn supports_drain(&self) -> bool {
            self.drain_supported
        }
    }

    impl Drop for MockLoudnessFilter {
        fn drop(&mut self) {
            self.dropped.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn sample_fmt(rate: u32) -> AudioSampleFormat {
        AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"f32l"),
            rate,
            physical_channels: 0x3,
            original_channels: 0x3,
            chan_mode: 0,
            channels: 2,
            bitspersample: 32,
            blockalign: 8,
            bytes_per_frame: 8,
            frame_length: 1,
        }
    }

    #[test]
    fn parse_config_chain_variants() {
        assert_eq!(parse_config_chain(""), None);
        assert_eq!(parse_config_chain("   "), None);
        assert_eq!(parse_config_chain("{a=1}"), None);
        assert_eq!(parse_config_chain("ebur128{a='unclosed}"), None);

        let (name, cfg) = parse_config_chain("ebur128").unwrap();
        assert_eq!(name, "ebur128");
        assert!(cfg.is_empty());

        let (name, cfg) =
            parse_config_chain(r#"ebur128{dualmono=true, truepeak, label="L,R"}"#).unwrap();
        assert_eq!(name, "ebur128");
        assert_eq!(
            cfg,
            vec![
                ConfigChainItem {
                    name: "dualmono".to_string(),
                    value: Some("true".to_string()),
                },
                ConfigChainItem {
                    name: "truepeak".to_string(),
                    value: None,
                },
                ConfigChainItem {
                    name: "label".to_string(),
                    value: Some("L,R".to_string()),
                },
            ]
        );
    }

    #[test]
    fn add_reset_process_and_flush_forward_dates_and_loudness() {
        let created = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let created_c = Arc::clone(&created);
        let dropped_c = Arc::clone(&dropped);

        let parent = VlcMeterParent::from_fn(move |req, _owner| {
            assert_eq!(req.filter_type, AUDIO_METER_FILTER_TYPE);
            assert_eq!(req.name, "ebur128");
            assert!(req.const_fmt);
            assert_eq!(req.cfg.len(), 1);
            created_c.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(MockLoudnessFilter {
                loudness: VlcAudioLoudness {
                    loudness_momentary: -14.0,
                    loudness_shortterm: -15.5,
                    loudness_integrated: -16.0,
                    loudness_range: 4.2,
                    truepeak: -1.1,
                },
                drain_supported: false,
                flush_emits: true,
                dropped: Arc::clone(&dropped_c),
            }))
        });

        let meter = vlc_audio_meter_init(parent);
        let events = Arc::new(Mutex::new(Vec::<(VlcTick, VlcAudioLoudness)>::new()));
        let events_c = Arc::clone(&events);
        let owner = VlcAudioMeterPluginOwner::from_fn(move |date, loudness| {
            events_c.lock().unwrap().push((date, *loudness));
        });

        // Added before format is set -> filter not created yet.
        let plugin_id = vlc_audio_meter_add_plugin(&meter, "ebur128{dualmono=1}", owner).unwrap();
        assert_eq!(created.load(Ordering::SeqCst), 0);
        assert_eq!(meter.plugin_count(), 1);

        // Reset with format instantiates the filter.
        let fmt = sample_fmt(48_000);
        vlc_audio_meter_reset(&meter, Some(&fmt)).unwrap();
        assert_eq!(created.load(Ordering::SeqCst), 1);
        assert_eq!(meter.format(), Some(fmt));

        let mut frame = VlcFrame::new(vec![0u8; 64]);
        frame.length = vlc_tick_from_ms(20);
        let pts = VLC_TICK_0 + vlc_tick_from_sec(1);
        vlc_audio_meter_process(&meter, &frame, pts).unwrap();
        vlc_audio_meter_flush(&meter);

        let recorded = events.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0].0, pts + frame.length);
        assert_eq!(recorded[1].0, pts + frame.length);
        assert_eq!(recorded[0].1.loudness_integrated, -16.0);
        drop(recorded);

        // Resetting with None unloads the filter, and removing cleans up the plugin.
        vlc_audio_meter_reset(&meter, None).unwrap();
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        assert_eq!(meter.format(), None);
        assert!(vlc_audio_meter_remove_plugin(&meter, plugin_id));
        assert!(!vlc_audio_meter_remove_plugin(&meter, plugin_id));
        assert_eq!(meter.plugin_count(), 0);
    }

    #[test]
    fn reset_reloads_filters_and_stops_on_failure() {
        let created = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let created_c = Arc::clone(&created);
        let dropped_c = Arc::clone(&dropped);

        let parent = VlcMeterParent::from_fn(move |req, _owner| {
            if req.name == "bad_meter" && req.fmt_in.rate == 96_000 {
                return Err(VlcError::NotFound("unsupported rate".to_string()));
            }
            created_c.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(MockLoudnessFilter {
                loudness: VlcAudioLoudness::default(),
                drain_supported: false,
                flush_emits: false,
                dropped: Arc::clone(&dropped_c),
            }))
        });

        let mut meter = VlcAudioMeter::init(parent);
        let owner = VlcAudioMeterPluginOwner::from_fn(|_, _| {});
        meter.add_plugin("good_meter", owner.clone()).unwrap();
        meter.add_plugin("bad_meter", owner).unwrap();

        let fmt_48k = sample_fmt(48_000);
        assert_eq!(meter.reset(Some(&fmt_48k)), Ok(()));
        assert_eq!(created.load(Ordering::SeqCst), 2);

        let fmt_96k = sample_fmt(96_000);
        let res = meter.reset(Some(&fmt_96k));
        assert!(matches!(res, Err(VlcError::Generic(_))));
        // Both previous filters were dropped before reloading; only good_meter reloaded.
        assert_eq!(dropped.load(Ordering::SeqCst), 2);
        assert_eq!(created.load(Ordering::SeqCst), 3);

        vlc_audio_meter_destroy(&mut meter);
        assert_eq!(meter.plugin_count(), 0);
        assert_eq!(dropped.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn rejects_filter_supporting_drain_audio() {
        let dropped = Arc::new(AtomicUsize::new(0));
        let dropped_c = Arc::clone(&dropped);

        let parent = VlcMeterParent::from_fn(move |_req, _owner| {
            Ok(Box::new(MockLoudnessFilter {
                loudness: VlcAudioLoudness::default(),
                drain_supported: true,
                flush_emits: false,
                dropped: Arc::clone(&dropped_c),
            }))
        });

        let meter = VlcAudioMeter::init(parent);
        let fmt = sample_fmt(44_100);
        meter.reset(Some(&fmt)).unwrap();

        let owner = VlcAudioMeterPluginOwner::from_fn(|_, _| {});
        let res = meter.add_plugin("ebur128", owner);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert_eq!(meter.plugin_count(), 0);
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
    }
}
