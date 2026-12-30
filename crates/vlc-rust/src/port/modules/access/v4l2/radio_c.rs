//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/radio.c` (V4L2 analog radio receiver).
//!
//! Copyright (C) 2012 Rémi Denis-Courmont (upstream VLC `modules/access/v4l2/radio.c`).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Configuration variable prefix defined in upstream `modules/access/v4l2/v4l2.h`.
pub const CFG_PREFIX: &str = "v4l2-";

/// Variable name for the default V4L2 radio device path (`CFG_PREFIX "radio-dev"`).
pub const RADIO_DEV_VAR: &str = "v4l2-radio-dev";

/// Variable name for live caching duration in milliseconds.
pub const LIVE_CACHING_VAR: &str = "live-caching";

/// V4L2 capability flag indicating tuner support (`V4L2_CAP_TUNER` from `<linux/videodev2.h>`).
pub const V4L2_CAP_TUNER: u32 = 0x0001_0000;

/// Opaque handle representing initialized V4L2 controls (`vlc_v4l2_ctrl_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V4l2CtrlHandle {
    pub fd: i32,
}

/// Demuxer private state (`demux_sys_t` in `modules/access/v4l2/radio.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemuxSys {
    /// Open V4L2 device file descriptor.
    pub fd: i32,
    /// Initialized V4L2 control state (`vlc_v4l2_ctrl_t *`).
    pub controls: Option<V4l2CtrlHandle>,
    /// Stream start timestamp captured via `vlc_tick_now()`.
    pub start: VlcTick,
}

/// Control queries handled by `RadioControl` (`DEMUX_*` constants).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RadioControlQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    GetPtsDelay,
    GetTime,
    Other(i32),
}

/// Value returned by `radio_control` corresponding to `va_list` out-parameters in C.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RadioControlValue {
    Bool(bool),
    Tick(VlcTick),
}

/// Safe abstraction over the upstream `v4l2.h` and VLC core runtime hooks used by `radio.c`.
pub trait V4l2RadioBackend {
    /// Mirrors `var_InheritString(obj, name)`.
    fn inherit_string(&self, name: &str) -> Option<String>;

    /// Mirrors `var_InheritInteger(demux, name)`.
    fn inherit_integer(&self, name: &str) -> Option<i64>;

    /// Mirrors `var_LocationParse(obj, options, prefix)`.
    fn location_parse(&mut self, options: &str, prefix: &str);

    /// Mirrors `OpenDevice(obj, path, &caps)` returning `(fd, caps)`.
    fn open_device(&mut self, path: &str) -> VlcResult<(i32, u32)>;

    /// Mirrors `SetupTuner(obj, fd, index)`.
    fn setup_tuner(&mut self, fd: i32, index: u32) -> VlcResult<()>;

    /// Mirrors `ControlsInit(vlc_object_parent(obj), fd)`.
    fn controls_init(&mut self, fd: i32) -> Option<V4l2CtrlHandle>;

    /// Mirrors `ControlsDeinit(vlc_object_parent(obj), controls)`.
    fn controls_deinit(&mut self, controls: V4l2CtrlHandle);

    /// Mirrors `v4l2_close(fd)`.
    fn v4l2_close(&mut self, fd: i32);

    /// Mirrors `vlc_tick_now()`.
    fn tick_now(&self) -> VlcTick;

    /// Mirrors `msg_Err(obj, msg)`.
    fn log_error(&mut self, msg: &str);
}

/// Representation of the VLC `demux_t` instance for the V4L2 radio module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioDemux {
    /// Whether `demux->out` is present (`demux->out != NULL`).
    pub has_out: bool,
    /// MRL location string (`demux->psz_location`).
    pub location: String,
    /// Active demux state (`demux->p_sys`), populated by `radio_open`.
    pub sys: Option<DemuxSys>,
    /// Indicates whether `pf_demux` is attached (`false`, mirroring `demux->pf_demux = NULL`).
    pub has_demux_cb: bool,
}

impl RadioDemux {
    /// Creates a new uninitialized `RadioDemux`.
    pub fn new(location: impl Into<String>, has_out: bool) -> Self {
        Self {
            has_out,
            location: location.into(),
            sys: None,
            has_demux_cb: false,
        }
    }

    /// Opens the radio device using `radio_open`.
    pub fn open(&mut self, backend: &mut dyn V4l2RadioBackend) -> VlcResult<()> {
        radio_open(self, backend)
    }

    /// Executes a `RadioControl` query on the open demuxer.
    pub fn control(
        &self,
        query: RadioControlQuery,
        backend: &dyn V4l2RadioBackend,
    ) -> VlcResult<RadioControlValue> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("radio demuxer is not open".into()))?;
        radio_control(sys, query, backend)
    }

    /// Closes the radio device using `radio_close`.
    pub fn close(&mut self, backend: &mut dyn V4l2RadioBackend) {
        radio_close(self, backend);
    }
}

/// Parses a V4L2 radio MRL location into `(device_path, options_tail)` matching
/// `strcspn(demux->psz_location, ":;")` in `RadioOpen`.
pub fn parse_radio_mrl(location: &str) -> (Option<&str>, Option<&str>) {
    match location.find([':', ';']) {
        Some(pathlen) => {
            let path = if pathlen != 0 {
                Some(&location[..pathlen])
            } else {
                None
            };
            let opts = Some(&location[pathlen + 1..]);
            (path, opts)
        }
        None => {
            let path = if !location.is_empty() {
                Some(location)
            } else {
                None
            };
            (path, None)
        }
    }
}

/// Handles `RadioControl` queries for an open V4L2 radio receiver (`RadioControl` in `radio.c`).
pub fn radio_control(
    sys: &DemuxSys,
    query: RadioControlQuery,
    backend: &dyn V4l2RadioBackend,
) -> VlcResult<RadioControlValue> {
    match query {
        RadioControlQuery::CanPause
        | RadioControlQuery::CanSeek
        | RadioControlQuery::CanControlPace => Ok(RadioControlValue::Bool(false)),
        RadioControlQuery::GetPtsDelay => {
            let caching_ms = backend.inherit_integer(LIVE_CACHING_VAR).unwrap_or(0);
            Ok(RadioControlValue::Tick(vlc_tick_from_ms(caching_ms)))
        }
        RadioControlQuery::GetTime => {
            Ok(RadioControlValue::Tick(backend.tick_now().saturating_sub(sys.start)))
        }
        RadioControlQuery::Other(_) => {
            Err(VlcError::Generic("unsupported radio control query".into()))
        }
    }
}

/// Opens and initializes a V4L2 analog radio tuner device (`RadioOpen` in `radio.c`).
pub fn radio_open(demux: &mut RadioDemux, backend: &mut dyn V4l2RadioBackend) -> VlcResult<()> {
    if !demux.has_out {
        return Err(VlcError::Generic("demux output stream is null".into()));
    }

    let (parsed_path, parsed_opts) = parse_radio_mrl(&demux.location);
    let path = match parsed_path {
        Some(p) => p.to_owned(),
        None => backend
            .inherit_string(RADIO_DEV_VAR)
            .ok_or(VlcError::NoMem)?,
    };

    if let Some(opts) = parsed_opts {
        backend.location_parse(opts, CFG_PREFIX);
    }

    let (fd, caps) = backend.open_device(&path)?;
    if fd < 0 {
        return Err(VlcError::Generic("failed to open V4L2 radio device".into()));
    }

    if (caps & V4L2_CAP_TUNER) == 0 {
        backend.log_error("not a radio tuner device");
        backend.v4l2_close(fd);
        return Err(VlcError::Generic("not a radio tuner device".into()));
    }

    if let Err(err) = backend.setup_tuner(fd, 0) {
        backend.v4l2_close(fd);
        return Err(err);
    }

    let controls = backend.controls_init(fd);
    let start = backend.tick_now();

    demux.sys = Some(DemuxSys {
        fd,
        controls,
        start,
    });
    demux.has_demux_cb = false;
    Ok(())
}

/// Releases V4L2 controls and closes the radio device (`RadioClose` in `radio.c`).
pub fn radio_close(demux: &mut RadioDemux, backend: &mut dyn V4l2RadioBackend) {
    if let Some(sys) = demux.sys.take() {
        if let Some(controls) = sys.controls {
            backend.controls_deinit(controls);
        }
        backend.v4l2_close(sys.fd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        default_dev: Option<String>,
        live_caching_ms: i64,
        now: VlcTick,
        caps: u32,
        next_fd: i32,
        tuner_ok: bool,
        parsed_locations: Vec<(String, String)>,
        opened_paths: Vec<String>,
        closed_fds: Vec<i32>,
        deinit_controls: Vec<V4l2CtrlHandle>,
        errors: Vec<String>,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self {
                default_dev: Some("/dev/radio0".into()),
                live_caching_ms: 300,
                now: 5_000_000,
                caps: V4L2_CAP_TUNER,
                next_fd: 42,
                tuner_ok: true,
                parsed_locations: Vec::new(),
                opened_paths: Vec::new(),
                closed_fds: Vec::new(),
                deinit_controls: Vec::new(),
                errors: Vec::new(),
            }
        }
    }

    impl V4l2RadioBackend for MockBackend {
        fn inherit_string(&self, name: &str) -> Option<String> {
            if name == RADIO_DEV_VAR {
                self.default_dev.clone()
            } else {
                None
            }
        }

        fn inherit_integer(&self, name: &str) -> Option<i64> {
            if name == LIVE_CACHING_VAR {
                Some(self.live_caching_ms)
            } else {
                None
            }
        }

        fn location_parse(&mut self, options: &str, prefix: &str) {
            self.parsed_locations
                .push((options.to_owned(), prefix.to_owned()));
        }

        fn open_device(&mut self, path: &str) -> VlcResult<(i32, u32)> {
            self.opened_paths.push(path.to_owned());
            Ok((self.next_fd, self.caps))
        }

        fn setup_tuner(&mut self, _fd: i32, _index: u32) -> VlcResult<()> {
            if self.tuner_ok {
                Ok(())
            } else {
                Err(VlcError::Generic("tuner setup failed".into()))
            }
        }

        fn controls_init(&mut self, fd: i32) -> Option<V4l2CtrlHandle> {
            Some(V4l2CtrlHandle { fd })
        }

        fn controls_deinit(&mut self, controls: V4l2CtrlHandle) {
            self.deinit_controls.push(controls);
        }

        fn v4l2_close(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn tick_now(&self) -> VlcTick {
            self.now
        }

        fn log_error(&mut self, msg: &str) {
            self.errors.push(msg.to_owned());
        }
    }

    #[test]
    fn mrl_parsing_covers_path_and_options() {
        assert_eq!(parse_radio_mrl(""), (None, None));
        assert_eq!(parse_radio_mrl("/dev/radio1"), (Some("/dev/radio1"), None));
        assert_eq!(
            parse_radio_mrl("/dev/radio1:tuner-frequency=101100"),
            (Some("/dev/radio1"), Some("tuner-frequency=101100"))
        );
        assert_eq!(
            parse_radio_mrl(";tuner=0"),
            (None, Some("tuner=0"))
        );
    }

    #[test]
    fn open_control_and_close_lifecycle() {
        let mut backend = MockBackend::default();
        let mut demux = RadioDemux::new("/dev/radio2:tuner=0", true);

        radio_open(&mut demux, &mut backend).expect("open should succeed");
        assert_eq!(backend.opened_paths, vec!["/dev/radio2"]);
        assert_eq!(
            backend.parsed_locations,
            vec![("tuner=0".into(), "v4l2-".into())]
        );
        assert!(!demux.has_demux_cb);

        assert_eq!(
            demux.control(RadioControlQuery::CanPause, &backend),
            Ok(RadioControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(RadioControlQuery::CanSeek, &backend),
            Ok(RadioControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(RadioControlQuery::CanControlPace, &backend),
            Ok(RadioControlValue::Bool(false))
        );
        assert_eq!(
            demux.control(RadioControlQuery::GetPtsDelay, &backend),
            Ok(RadioControlValue::Tick(vlc_tick_from_ms(300)))
        );

        backend.now = 7_500_000;
        assert_eq!(
            demux.control(RadioControlQuery::GetTime, &backend),
            Ok(RadioControlValue::Tick(2_500_000))
        );
        assert!(demux.control(RadioControlQuery::Other(99), &backend).is_err());

        radio_close(&mut demux, &mut backend);
        assert!(demux.sys.is_none());
        assert_eq!(backend.deinit_controls, vec![V4l2CtrlHandle { fd: 42 }]);
        assert_eq!(backend.closed_fds, vec![42]);
    }

    #[test]
    fn open_rejects_missing_tuner_cap_and_closes_fd() {
        let mut backend = MockBackend {
            caps: 0,
            ..MockBackend::default()
        };
        let mut demux = RadioDemux::new("", true);

        let err = radio_open(&mut demux, &mut backend).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(backend.opened_paths, vec!["/dev/radio0"]);
        assert_eq!(backend.errors, vec!["not a radio tuner device"]);
        assert_eq!(backend.closed_fds, vec![42]);
        assert!(demux.sys.is_none());
    }

    #[test]
    fn open_requires_out_and_handles_tuner_setup_failure() {
        let mut backend = MockBackend {
            tuner_ok: false,
            ..MockBackend::default()
        };
        let mut no_out = RadioDemux::new("/dev/radio0", false);
        assert!(radio_open(&mut no_out, &mut backend).is_err());
        assert!(backend.opened_paths.is_empty());

        let mut demux = RadioDemux::new("/dev/radio0", true);
        assert!(radio_open(&mut demux, &mut backend).is_err());
        assert_eq!(backend.closed_fds, vec![42]);
        assert!(demux.sys.is_none());
    }
}
