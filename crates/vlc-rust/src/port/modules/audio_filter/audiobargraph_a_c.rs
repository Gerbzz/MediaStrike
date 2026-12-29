//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/audiobargraph_a.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/audiobargraph_a.c` (audiobargraph audio plugin for VLC)
//! - Copyright (C) 2002-2014 VLC authors and VideoLAN
//! - Authors: Clement CHESNIN <clement.chesnin@gmail.com>,
//!            Philippe COENT <philippe.coent@tdf.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "audiobargraph_a-";

/// Module metadata constants matching `vlc_module_begin ()`.
pub const MODULE_DESCRIPTION: &str = "Audio part of the BarGraph function";
pub const MODULE_SHORTNAME: &str = "Audiobar Graph";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SCORE: i32 = 0;

/// Default configuration option values from `vlc_module_begin ()`.
pub const DEFAULT_BARGRAPH: i64 = 1;
pub const DEFAULT_BARGRAPH_REPETITION: i64 = 4;
pub const DEFAULT_SILENCE: i64 = 1;
pub const DEFAULT_TIME_WINDOW_MS: i64 = 5000;
pub const DEFAULT_ALARM_THRESHOLD: f32 = 0.02;
pub const DEFAULT_REPETITION_TIME_MS: i64 = 2000;

/// Option help texts.
pub const BARGRAPH_TEXT: &str = "Defines if BarGraph information should be sent";
pub const BARGRAPH_LONGTEXT: &str = "Defines if BarGraph information should be sent. 1 if the information should be sent, 0 otherwise (default 1).";
pub const BARGRAPH_REPETITION_TEXT: &str = "Sends the barGraph information every n audio packets";
pub const BARGRAPH_REPETITION_LONGTEXT: &str = "Defines how often the barGraph information should be sent. Sends the barGraph information every n audio packets (default 4).";
pub const SILENCE_TEXT: &str = "Defines if silence alarm information should be sent";
pub const SILENCE_LONGTEXT: &str = "Defines if silence alarm information should be sent. 1 if the information should be sent, 0 otherwise (default 1).";
pub const TIME_WINDOW_TEXT: &str = "Time window to use in ms";
pub const TIME_WINDOW_LONGTEXT: &str = "Time Window during when the audio level is measured in ms for silence detection. If the audio level is under the threshold during this time, an alarm is sent (default 5000).";
pub const ALARM_THRESHOLD_TEXT: &str = "Minimum Audio level to raise the alarm";
pub const ALARM_THRESHOLD_LONGTEXT: &str = "Threshold to be attained to raise an alarm. If the audio level is under the threshold during this time, an alarm is sent (default 0.1).";
pub const REPETITION_TIME_TEXT: &str = "Time between two alarm messages in ms";
pub const REPETITION_TIME_LONGTEXT: &str = "Time between two alarm messages in ms. This value is used to avoid alarm saturation (default 2000).";

/// Option names parsed by `config_ChainParse`.
pub const CONFIG_OPTIONS: [&str; 6] = [
    "bargraph",
    "bargraph_repetition",
    "silence",
    "time_window",
    "alarm_threshold",
    "repetition_time",
];

/// Shared VLC instance variable names created/updated by the filter.
pub const VAR_ALARM: &str = "audiobargraph_v-alarm";
pub const VAR_I_VALUES: &str = "audiobargraph_v-i_values";

/// Maximum channel count supported by VLC audio output (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// FourCC for 32-bit float audio (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// Maximum string buffer length used in `SendValues` (`char msg[256]`, 255 chars + NUL).
pub const SEND_VALUES_MAX_BYTES: usize = 255;

/// Timestamped squared-peak entry (`ValueDate_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueDate {
    pub value: f32,
    pub date: VlcTick,
}

/// Configuration parameters for `AudioBarGraphFilter`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBarGraphConfig {
    pub bargraph: bool,
    pub bargraph_repetition: i32,
    pub silence: bool,
    pub time_window_ms: i64,
    pub alarm_threshold: f32,
    pub repetition_time_ms: i64,
}

impl Default for AudioBarGraphConfig {
    fn default() -> Self {
        Self {
            bargraph: DEFAULT_BARGRAPH != 0,
            bargraph_repetition: DEFAULT_BARGRAPH_REPETITION as i32,
            silence: DEFAULT_SILENCE != 0,
            time_window_ms: DEFAULT_TIME_WINDOW_MS,
            alarm_threshold: DEFAULT_ALARM_THRESHOLD,
            repetition_time_ms: DEFAULT_REPETITION_TIME_MS,
        }
    }
}

impl AudioBarGraphConfig {
    /// Parses configuration values from a VLC variable/config map, accepting either
    /// unprefixed option names or `audiobargraph_a-`-prefixed keys.
    pub fn from_map(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        let get_opt = |name: &str| -> Option<&VlcValue> {
            let prefixed = format!("{CFG_PREFIX}{name}");
            vars.get(&prefixed).or_else(|| vars.get(name))
        };

        if let Some(v) = get_opt("bargraph") {
            match *v {
                VlcValue::Int(n) => cfg.bargraph = n != 0,
                VlcValue::Bool(b) => cfg.bargraph = b,
                _ => {}
            }
        }
        if let Some(VlcValue::Int(n)) = get_opt("bargraph_repetition") {
            cfg.bargraph_repetition = *n as i32;
        }
        if let Some(v) = get_opt("silence") {
            match *v {
                VlcValue::Int(n) => cfg.silence = n != 0,
                VlcValue::Bool(b) => cfg.silence = b,
                _ => {}
            }
        }
        if let Some(VlcValue::Int(n)) = get_opt("time_window") {
            cfg.time_window_ms = *n;
        }
        if let Some(VlcValue::Float(f)) = get_opt("alarm_threshold") {
            cfg.alarm_threshold = *f;
        }
        if let Some(VlcValue::Int(n)) = get_opt("repetition_time") {
            cfg.repetition_time_ms = *n;
        }

        cfg
    }
}

/// Snapshot of updates emitted by a single `DoWork` call.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBarGraphUpdate {
    /// Per-channel peak values computed for the current audio buffer.
    pub channel_peaks: Vec<f32>,
    /// Newly evaluated silence alarm state, if the repetition timer elapsed.
    pub alarm_updated: Option<bool>,
    /// RMS computed when `alarm_updated` was evaluated.
    pub rms: Option<f32>,
    /// Formatted bargraph values message (`"v0:v1:...:"`), if `SendValues` fired.
    pub values_message: Option<String>,
}

/// Pure-Rust state machine corresponding to `filter_sys_t` + `Open`/`DoWork`/`Close`.
#[derive(Debug, Clone)]
pub struct AudioBarGraphFilter {
    pub bargraph: bool,
    pub bargraph_repetition: i32,
    pub silence: bool,
    pub time_window: VlcTick,
    pub alarm_threshold: f32,
    pub repetition_time: VlcTick,
    pub counter: i32,
    pub values: VecDeque<ValueDate>,
    pub started: bool,
    pub last_alarm: VlcTick,
    pub nb_channels: usize,
    pub input_format: VlcFourcc,
    pub output_format: VlcFourcc,
    pub vars: HashMap<String, VlcValue>,
    pub open: bool,
}

impl AudioBarGraphFilter {
    /// Opens the audio bargraph filter (`Open`).
    pub fn open(nb_channels: usize, config: AudioBarGraphConfig) -> VlcResult<Self> {
        if nb_channels > AOUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "channel count {nb_channels} exceeds AOUT_CHAN_MAX ({AOUT_CHAN_MAX})"
            )));
        }

        let mut vars = HashMap::new();
        vars.insert(VAR_ALARM.to_string(), VlcValue::Bool(false));
        vars.insert(VAR_I_VALUES.to_string(), VlcValue::String(String::new()));

        Ok(Self {
            bargraph: config.bargraph,
            bargraph_repetition: config.bargraph_repetition,
            silence: config.silence,
            time_window: vlc_tick_from_ms(config.time_window_ms),
            alarm_threshold: config.alarm_threshold,
            repetition_time: vlc_tick_from_ms(config.repetition_time_ms),
            counter: 0,
            values: VecDeque::new(),
            started: false,
            last_alarm: 0,
            nb_channels,
            input_format: VLC_CODEC_FL32,
            output_format: VLC_CODEC_FL32,
            vars,
            open: true,
        })
    }

    /// Formats the channel peak values into `"<f>:<f>:..."` matching `SendValues`'s
    /// `char msg[256]` + `snprintf("%f:", value[i])` behavior.
    pub fn format_values_message(values: &[f32]) -> String {
        let mut msg = String::new();
        for &val in values {
            if msg.len() >= SEND_VALUES_MAX_BYTES {
                break;
            }
            let mut piece = String::new();
            let _ = write!(&mut piece, "{val:.6}:");
            let remaining = SEND_VALUES_MAX_BYTES - msg.len();
            if piece.len() <= remaining {
                msg.push_str(&piece);
            } else {
                // Truncate at UTF-8 boundary (ASCII here, so exact byte cut).
                msg.push_str(&piece[..remaining]);
                break;
            }
        }
        msg
    }

    /// Processes interleaved `f32` audio samples (`DoWork`).
    pub fn do_work_samples(
        &mut self,
        samples: &[f32],
        nb_samples: usize,
        pts: VlcTick,
    ) -> VlcResult<AudioBarGraphUpdate> {
        if !self.open {
            return Err(VlcError::Generic("filter is closed".to_string()));
        }

        let nb_channels = self.nb_channels;
        let needed = nb_samples.checked_mul(nb_channels).ok_or_else(|| {
            VlcError::InvalidArg("sample count * channel count overflow".to_string())
        })?;
        if samples.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "expected at least {needed} f32 samples, got {}",
                samples.len()
            )));
        }

        // 1 - Compute the peak values (initialized to 0.0 per upstream C loop).
        let mut i_value = vec![0.0_f32; nb_channels];
        for frame_idx in 0..nb_samples {
            let base = frame_idx * nb_channels;
            for ch_idx in 0..nb_channels {
                let ch = samples[base + ch_idx];
                if ch > i_value[ch_idx] {
                    i_value[ch_idx] = ch;
                }
            }
        }

        let mut alarm_updated = None;
        let mut rms_out = None;

        if self.silence {
            // 2 - Store the new squared maximum channel peak value.
            let mut max_peak = 0.0_f32;
            for &ch in &i_value {
                if ch > max_peak {
                    max_peak = ch;
                }
            }
            let entry = ValueDate {
                value: max_peak * max_peak,
                date: pts,
            };
            self.values.push_back(entry);

            // 3 - Delete values older than `pts - time_window`.
            let cutoff = entry.date.saturating_sub(self.time_window);
            while let Some(front) = self.values.front() {
                if front.date < cutoff {
                    self.started = true;
                    self.values.pop_front();
                } else {
                    break;
                }
            }

            // If last message was sent enough time ago.
            if self.started && pts > self.last_alarm.saturating_add(self.repetition_time) {
                // 4 - Compute the RMS.
                let count = self.values.len();
                if count > 0 {
                    let sum: f32 = self.values.iter().map(|v| v.value).sum();
                    let rms = (sum / count as f32).sqrt();

                    // 5 - Compare RMS to alarm_threshold.
                    let alarm = rms < self.alarm_threshold;
                    self.vars
                        .insert(VAR_ALARM.to_string(), VlcValue::Bool(alarm));
                    self.last_alarm = pts;

                    alarm_updated = Some(alarm);
                    rms_out = Some(rms);
                }
            }
        }

        let mut values_message = None;
        if self.bargraph && nb_channels > 0 {
            let prev_counter = self.counter;
            self.counter = self.counter.saturating_add(1);
            if prev_counter > self.bargraph_repetition {
                let msg = Self::format_values_message(&i_value);
                self.vars
                    .insert(VAR_I_VALUES.to_string(), VlcValue::String(msg.clone()));
                self.counter = 0;
                values_message = Some(msg);
            }
        }

        Ok(AudioBarGraphUpdate {
            channel_peaks: i_value,
            alarm_updated,
            rms: rms_out,
            values_message,
        })
    }

    /// Processes a `VlcFrame` containing little-endian `f32` interleaved audio (`DoWork`).
    pub fn do_work_frame(&mut self, frame: &VlcFrame) -> VlcResult<AudioBarGraphUpdate> {
        if frame.data.len() % std::mem::size_of::<f32>() != 0 {
            return Err(VlcError::InvalidArg(
                "frame byte length is not a multiple of 4 (FL32)".to_string(),
            ));
        }

        let samples: Vec<f32> = frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let nb_samples = if frame.nb_samples > 0 {
            frame.nb_samples as usize
        } else if self.nb_channels > 0 {
            samples.len() / self.nb_channels
        } else {
            0
        };

        self.do_work_samples(&samples, nb_samples, frame.pts)
    }

    /// Reads the current value of a filter-managed VLC variable.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Closes the filter (`Close`), destroying variables and freeing queued entries.
    pub fn close(&mut self) {
        self.vars.remove(VAR_I_VALUES);
        self.vars.remove(VAR_ALARM);
        self.values.clear();
        self.open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_initializes_defaults_and_variables() {
        let mut raw_cfg = HashMap::new();
        raw_cfg.insert("audiobargraph_a-bargraph".to_string(), VlcValue::Int(1));
        raw_cfg.insert(
            "audiobargraph_a-bargraph_repetition".to_string(),
            VlcValue::Int(4),
        );
        raw_cfg.insert("audiobargraph_a-time_window".to_string(), VlcValue::Int(5000));

        let cfg = AudioBarGraphConfig::from_map(&raw_cfg);
        assert!(cfg.bargraph);
        assert_eq!(cfg.bargraph_repetition, 4);
        assert_eq!(cfg.time_window_ms, 5000);
        assert!((cfg.alarm_threshold - DEFAULT_ALARM_THRESHOLD).abs() < 1e-6);

        let mut filter = AudioBarGraphFilter::open(2, cfg).expect("open should succeed");
        assert_eq!(filter.input_format, VLC_CODEC_FL32);
        assert_eq!(filter.output_format, VLC_CODEC_FL32);
        assert_eq!(filter.get_var(VAR_ALARM), Some(&VlcValue::Bool(false)));
        assert_eq!(
            filter.get_var(VAR_I_VALUES),
            Some(&VlcValue::String(String::new()))
        );

        filter.close();
        assert!(!filter.open);
        assert_eq!(filter.get_var(VAR_ALARM), None);
        assert_eq!(filter.get_var(VAR_I_VALUES), None);
    }

    #[test]
    fn peak_computation_and_bargraph_repetition_schedule() {
        let cfg = AudioBarGraphConfig {
            bargraph: true,
            bargraph_repetition: 2,
            silence: false,
            ..Default::default()
        };
        let mut filter = AudioBarGraphFilter::open(2, cfg).unwrap();

        // counter: 0 -> 1 -> 2 -> 3 (> 2 triggers send and resets counter to 0)
        for step in 0..3 {
            let update = filter
                .do_work_samples(&[0.25, -0.5, 0.75, 0.1], 2, vlc_tick_from_ms(step * 100))
                .unwrap();
            assert_eq!(update.channel_peaks, vec![0.75, 0.1]);
            assert!(update.values_message.is_none());
        }

        let fourth = filter
            .do_work_samples(&[0.5, 0.25], 1, vlc_tick_from_ms(300))
            .unwrap();
        assert_eq!(
            fourth.values_message.as_deref(),
            Some("0.500000:0.250000:")
        );
        assert_eq!(
            filter.get_var(VAR_I_VALUES),
            Some(&VlcValue::String("0.500000:0.250000:".to_string()))
        );
    }

    #[test]
    fn silence_alarm_window_and_recovery() {
        let cfg = AudioBarGraphConfig {
            bargraph: false,
            silence: true,
            time_window_ms: 1000,
            alarm_threshold: 0.1,
            repetition_time_ms: 500,
            ..Default::default()
        };
        let mut filter = AudioBarGraphFilter::open(1, cfg).unwrap();

        // Quiet samples at t = 1s and t = 1.6s: window not yet exceeded -> not started.
        let u1 = filter
            .do_work_samples(&[0.01], 1, vlc_tick_from_ms(1000))
            .unwrap();
        assert_eq!(u1.alarm_updated, None);

        let u2 = filter
            .do_work_samples(&[0.01], 1, vlc_tick_from_ms(1600))
            .unwrap();
        assert_eq!(u2.alarm_updated, None);

        // At t = 2.5s, t=1s entry is < 2.5s - 1.0s (1.5s), so window slides and started=true.
        // last_alarm=0, repetition_time=500ms -> alarm fires (RMS 0.01 < 0.1).
        let u3 = filter
            .do_work_samples(&[0.01], 1, vlc_tick_from_ms(2500))
            .unwrap();
        assert_eq!(u3.alarm_updated, Some(true));
        assert_eq!(filter.get_var(VAR_ALARM), Some(&VlcValue::Bool(true)));

        // Within repetition_time (2.8s <= 2.5s + 0.5s), no new alarm update.
        let u4 = filter
            .do_work_samples(&[0.5], 1, vlc_tick_from_ms(2800))
            .unwrap();
        assert_eq!(u4.alarm_updated, None);

        // After repetition_time (3.6s > 2.5s + 0.5s), old 0.01 entries evicted -> RMS >= 0.1 -> alarm clears.
        let u5 = filter
            .do_work_samples(&[0.5], 1, vlc_tick_from_ms(3600))
            .unwrap();
        assert_eq!(u5.alarm_updated, Some(false));
        assert_eq!(filter.get_var(VAR_ALARM), Some(&VlcValue::Bool(false)));
    }

    #[test]
    fn frame_decoding_and_validation() {
        let mut filter = AudioBarGraphFilter::open(2, AudioBarGraphConfig::default()).unwrap();
        let mut frame = VlcFrame::new(
            [0.25_f32, 0.8_f32, 0.4_f32, 0.3_f32]
                .iter()
                .flat_map(|f| f.to_le_bytes())
                .collect(),
        );
        frame.pts = vlc_tick_from_ms(100);
        frame.nb_samples = 2;

        let update = filter.do_work_frame(&frame).unwrap();
        assert_eq!(update.channel_peaks, vec![0.4, 0.8]);

        let bad_frame = VlcFrame::new(vec![1, 2, 3]);
        assert!(matches!(
            filter.do_work_frame(&bad_frame),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
