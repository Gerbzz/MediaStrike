//! Optional GStreamer `playbin3` backend preserved behind `--features gstreamer`.
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub type WakeCallback = Arc<dyn Fn() + Send + Sync>;

pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleTrack {
    pub id: String,
    pub label: String,
}

pub struct GstPlayer {
    pipeline: gst::Element,
    bus: gst::Bus,
    frames: Arc<Mutex<Option<Frame>>>,
    video_sink: gst_app::AppSink,
    frame_error: Arc<Mutex<Option<String>>>,
    pub path: PathBuf,
    pub playing: bool,
    pub volume: f64,
    pub rate: f64,
    pending_rate: Option<f64>,
    rate_warning: Option<String>,
    subtitle_tracks: Vec<SubtitleTrack>,
    selected_non_text: Vec<String>,
    selected_subtitle: Option<String>,
    subtitles_enabled: bool,
    streams_selected: bool,
    prerolled: bool,
    external_subtitle: Option<PathBuf>,
}

impl GstPlayer {
    pub fn open_with_settings(
        path: &Path,
        subtitle: Option<&Path>,
        on_frame: WakeCallback,
        volume: f64,
        muted: bool,
        rate: f64,
    ) -> Result<Self, String> {
        crate::playback::validate_rate(rate)?;
        if !path.is_file() {
            return Err(format!("File not found: {}", path.display()));
        }
        let external = subtitle.map(subtitle_uri).transpose()?;
        let absolute = path
            .canonicalize()
            .map_err(|e| format!("Cannot resolve {}: {e}", path.display()))?;
        let uri = url::Url::from_file_path(&absolute)
            .map_err(|_| format!("Cannot open this file path: {}", path.display()))?;
        let pipeline = gst::ElementFactory::make("playbin3")
            .build()
            .map_err(|e| format!("GStreamer playbin3 is unavailable: {e}"))?;
        let bus = pipeline
            .bus()
            .ok_or_else(|| "GStreamer did not provide a playback bus".to_owned())?;
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "RGBA")
            .build();
        let sink = gst_app::AppSink::builder()
            .caps(&caps)
            .sync(true)
            .max_buffers(2)
            .drop(true)
            .build();
        let frames = Arc::new(Mutex::new(None));
        let frame_error = Arc::new(Mutex::new(None));
        let preroll_frames = Arc::clone(&frames);
        let sample_frames = Arc::clone(&frames);
        let preroll_error = Arc::clone(&frame_error);
        let sample_error = Arc::clone(&frame_error);
        let preroll_wake = Arc::clone(&on_frame);
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_preroll(move |sink| {
                    let sample = sink.pull_preroll().map_err(|_| gst::FlowError::Eos)?;
                    publish_frame(sample, &preroll_frames, &preroll_error, &preroll_wake)
                })
                .new_sample(move |sink| {
                    let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    publish_frame(sample, &sample_frames, &sample_error, &on_frame)
                })
                .build(),
        );
        pipeline.set_property("uri", uri.as_str());
        if let Some((_, sub_uri)) = &external {
            pipeline.set_property("suburi", sub_uri.as_str());
        }
        pipeline.set_property("video-sink", &sink);
        pipeline.set_property("volume", volume.clamp(0.0, 1.0));
        pipeline.set_property("mute", muted);
        let initial_state = if rate == 1.0 {
            gst::State::Playing
        } else {
            gst::State::Paused
        };
        if let Err(error) = pipeline.set_state(initial_state) {
            let _ = pipeline.set_state(gst::State::Null);
            return Err(format!("Playback could not start: {error}"));
        }
        Ok(Self {
            pipeline,
            bus,
            frames,
            video_sink: sink,
            frame_error,
            path: path.to_path_buf(),
            playing: true,
            volume,
            rate,
            pending_rate: (rate != 1.0).then_some(rate),
            rate_warning: None,
            subtitle_tracks: Vec::new(),
            selected_non_text: Vec::new(),
            selected_subtitle: None,
            subtitles_enabled: true,
            streams_selected: false,
            prerolled: false,
            external_subtitle: external.map(|(p, _)| p),
        })
    }

    pub fn subtitle_tracks(&self) -> &[SubtitleTrack] {
        &self.subtitle_tracks
    }

    pub fn selected_subtitle(&self) -> Option<&str> {
        if self.subtitles_enabled {
            self.selected_subtitle.as_deref()
        } else {
            None
        }
    }

    pub fn external_subtitle(&self) -> Option<&Path> {
        self.external_subtitle.as_deref()
    }

    pub fn subtitle_selection_ready(&self) -> bool {
        self.streams_selected
    }

    pub fn prerolled(&self) -> bool {
        self.prerolled
    }

    pub fn select_subtitle(&mut self, id: Option<&str>) -> Result<(), String> {
        if !self.streams_selected {
            return Err("Subtitle tracks are still loading".to_owned());
        }
        if let Some(id) = id {
            if !self.subtitle_tracks.iter().any(|track| track.id == id) {
                return Err("This subtitle track is no longer available".to_owned());
            }
        }
        let Some(id) = id else {
            self.set_text_output(false)?;
            self.subtitles_enabled = false;
            return Ok(());
        };
        self.set_text_output(true)?;
        let mut ids = self.selected_non_text.clone();
        ids.push(id.to_owned());
        let ids: Vec<_> = ids.iter().map(String::as_str).collect();
        if !self
            .pipeline
            .send_event(gst::event::SelectStreams::new(&ids))
        {
            return Err("GStreamer did not accept the subtitle selection".to_owned());
        }
        self.subtitles_enabled = true;
        Ok(())
    }

    fn set_text_output(&self, enabled: bool) -> Result<(), String> {
        let flags = self.pipeline.property_value("flags");
        let class = gst::glib::FlagsClass::with_type(flags.type_())
            .ok_or("GStreamer does not expose playback flags")?;
        let changed = if enabled {
            class.set_by_nick(flags, "text")
        } else {
            class.unset_by_nick(flags, "text")
        }
        .map_err(|_| "GStreamer cannot change subtitle output")?;
        self.pipeline.set_property_from_value("flags", &changed);
        Ok(())
    }

    fn collect_streams(&mut self, collection: &gst::StreamCollection) {
        for index in 0..collection.size() {
            let Some(stream) = collection.stream(index) else {
                continue;
            };
            if !stream.stream_type().contains(gst::StreamType::TEXT) {
                continue;
            }
            let Some(id) = stream.stream_id().map(|id| id.to_string()) else {
                continue;
            };
            if self.subtitle_tracks.iter().any(|track| track.id == id) {
                continue;
            }
            self.subtitle_tracks.push(SubtitleTrack {
                id,
                label: format!("Subtitle track {}", self.subtitle_tracks.len() + 1),
            });
        }
    }

    fn seek_with_rate(&self, seconds: f64, rate: f64, flags: gst::SeekFlags) -> Result<(), String> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("Seek position is invalid".to_owned());
        }
        let position = gst::ClockTime::from_nseconds((seconds * 1_000_000_000.0) as u64);
        let event = gst::event::Seek::new(
            rate,
            flags,
            gst::SeekType::Set,
            position,
            gst::SeekType::None,
            gst::ClockTime::NONE,
        );
        if self.video_sink.send_event(event) {
            return Ok(());
        }
        self.pipeline
            .seek(
                rate,
                flags,
                gst::SeekType::Set,
                position,
                gst::SeekType::None,
                gst::ClockTime::NONE,
            )
            .map_err(|error| format!("This media cannot change playback speed: {error}"))
    }

    pub fn set_rate(&mut self, rate: f64) -> Result<(), String> {
        crate::playback::validate_rate(rate)?;
        if self.pending_rate.is_some() {
            self.pending_rate = Some(rate);
            self.rate = rate;
            return Ok(());
        }
        if (self.rate - rate).abs() < f64::EPSILON {
            return Ok(());
        }
        let position = self
            .position()
            .ok_or("Playback speed is unavailable until the media position is known")?;
        self.seek_with_rate(
            position,
            rate,
            gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
        )?;
        self.rate = rate;
        Ok(())
    }

    pub fn take_rate_warning(&mut self) -> Option<String> {
        self.rate_warning.take()
    }

    pub fn toggle(&mut self) -> Result<(), String> {
        if self.pending_rate.is_some() {
            self.playing = !self.playing;
            return Ok(());
        }
        let next = if self.playing {
            gst::State::Paused
        } else {
            gst::State::Playing
        };
        self.pipeline
            .set_state(next)
            .map_err(|e| format!("Could not change playback state: {e}"))?;
        self.playing = !self.playing;
        Ok(())
    }

    pub fn seek(&self, seconds: f64) -> Result<(), String> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("Seek position is invalid".to_owned());
        }
        if (self.rate - 1.0).abs() > f64::EPSILON {
            return self.seek_with_rate(
                seconds,
                self.rate,
                gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
            );
        }
        self.pipeline
            .seek_simple(
                gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                gst::ClockTime::from_nseconds((seconds * 1_000_000_000.0) as u64),
            )
            .map_err(|e| format!("This media could not be seeked: {e}"))
    }

    pub fn set_volume(&mut self, volume: f64) {
        self.volume = volume.clamp(0.0, 1.0);
        self.pipeline.set_property("volume", self.volume);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.pipeline.set_property("mute", muted);
    }

    pub fn position(&self) -> Option<f64> {
        self.pipeline
            .query_position::<gst::ClockTime>()
            .map(|t| t.nseconds() as f64 / 1_000_000_000.0)
    }

    pub fn duration(&self) -> Option<f64> {
        self.pipeline
            .query_duration::<gst::ClockTime>()
            .map(|t| t.nseconds() as f64 / 1_000_000_000.0)
    }

    pub fn take_frame(&self) -> Option<Frame> {
        self.frames.lock().ok()?.take()
    }

    pub fn poll_event(&mut self) -> Option<Result<(), String>> {
        let frame_error = self
            .frame_error
            .lock()
            .ok()
            .and_then(|mut error| error.take());
        if let Some(error) = frame_error {
            self.playing = false;
            let _ = self.pipeline.set_state(gst::State::Paused);
            return Some(Err(error));
        }
        while let Some(message) = self.bus.pop() {
            match message.view() {
                gst::MessageView::StreamCollection(collection) => {
                    self.collect_streams(&collection.stream_collection());
                }
                gst::MessageView::StreamsSelected(selected) => {
                    self.collect_streams(&selected.stream_collection());
                    self.selected_non_text.clear();
                    self.selected_subtitle = None;
                    for stream in selected.streams() {
                        let Some(id) = stream.stream_id() else {
                            continue;
                        };
                        if stream.stream_type().contains(gst::StreamType::TEXT) {
                            self.selected_subtitle = Some(id.to_string());
                        } else {
                            self.selected_non_text.push(id.to_string());
                        }
                    }
                    self.streams_selected = true;
                }
                gst::MessageView::AsyncDone(..) => {
                    self.prerolled = true;
                    if let Some(rate) = self.pending_rate.take() {
                        if (rate - 1.0).abs() > f64::EPSILON {
                            if let Err(error) = self.seek_with_rate(
                                0.0,
                                rate,
                                gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
                            ) {
                                self.rate = 1.0;
                                self.rate_warning = Some(format!(
                                    "Playback continues at 1× because this file rejected {rate:.1}×: {error}"
                                ));
                            }
                        }
                        if self.playing {
                            if let Err(error) = self.pipeline.set_state(gst::State::Playing) {
                                self.playing = false;
                                return Some(Err(format!(
                                    "Playback could not resume after speed setup: {error}"
                                )));
                            }
                        }
                    }
                }
                gst::MessageView::Error(error) => {
                    self.playing = false;
                    return Some(Err(format!("Playback failed: {}", error.error())));
                }
                gst::MessageView::Eos(..) => {
                    self.playing = false;
                    let _ = self.pipeline.set_state(gst::State::Paused);
                    let _ = self.seek(0.0);
                    return Some(Ok(()));
                }
                _ => {}
            }
        }
        None
    }
}

impl Drop for GstPlayer {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn subtitle_uri(path: &Path) -> Result<(PathBuf, String), String> {
    let absolute = crate::subtitles::validate_subtitle_path(path)?;
    let uri = url::Url::from_file_path(&absolute)
        .map_err(|_| "Cannot form a local subtitle URI".to_owned())?;
    Ok((absolute, uri.to_string()))
}

fn publish_frame(
    sample: gst::Sample,
    frames: &Mutex<Option<Frame>>,
    frame_error: &Mutex<Option<String>>,
    wake: &WakeCallback,
) -> Result<gst::FlowSuccess, gst::FlowError> {
    let caps = sample.caps().ok_or(gst::FlowError::NotNegotiated)?;
    let info = gst_video::VideoInfo::from_caps(caps).map_err(|_| gst::FlowError::NotNegotiated)?;
    let width = info.width() as usize;
    let height = info.height() as usize;
    if width == 0 || height == 0 || width > 4096 || height > 2160 {
        if let Ok(mut error) = frame_error.lock() {
            *error = Some(format!(
                "Video size {width}×{height} exceeds the current 4096×2160 preview limit"
            ));
        }
        wake();
        return Err(gst::FlowError::NotNegotiated);
    }
    let stride = usize::try_from(info.stride()[0]).map_err(|_| gst::FlowError::Error)?;
    let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
    let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
    let pixels = map
        .as_slice()
        .get(info.offset()[0] as usize..)
        .ok_or(gst::FlowError::Error)?;
    let rgba = tight_rgba(pixels, width, height, stride).ok_or(gst::FlowError::Error)?;
    if let Ok(mut slot) = frames.lock() {
        *slot = Some(Frame {
            width,
            height,
            rgba,
        });
        wake();
    }
    Ok(gst::FlowSuccess::Ok)
}

pub fn tight_rgba(source: &[u8], width: usize, height: usize, stride: usize) -> Option<Vec<u8>> {
    let row = width.checked_mul(4)?;
    if height == 0 || stride < row {
        return None;
    }
    let needed = (height - 1).checked_mul(stride)?.checked_add(row)?;
    if source.len() < needed {
        return None;
    }
    let mut output = Vec::with_capacity(row.checked_mul(height)?);
    for y in 0..height {
        let start = y.checked_mul(stride)?;
        output.extend_from_slice(&source[start..start + row]);
    }
    Some(output)
}
