//! Pure-Rust port of `videolan/vlc` `modules/control/netsync.c`.
//!
//! Synchronizes PCR/system clocks across network clients over UDP: one instance
//! acts as the master clock server (`netsync-master`) and listening clients
//! (`netsync-master-ip`) periodically sample the master clock, compensate for
//! half the round-trip latency, and adjust their local PCR system clock.
//!
//! Upstream provenance: `modules/control/netsync.c`
//! Copyright (C) 2004-2009 the VideoLAN team
//! Authors: Gildas Bazin, Jean-Paul Saman
//! License: GPL-2.0-or-later (`VLC_LICENSE_GPL_2_PLUS`)

use std::io::ErrorKind;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Default UDP port used by the VLC netsync protocol (`NETSYNC_PORT`).
pub const NETSYNC_PORT: u16 = 9875;

/// Default and minimum UDP reception timeout in milliseconds (`netsync-timeout`).
pub const DEFAULT_NETSYNC_TIMEOUT_MS: i64 = 500;
pub const MIN_NETSYNC_TIMEOUT_MS: i64 = 500;

/// Wire size of a client clock request packet in bytes (`uint64_t data[1]`).
pub const NETSYNC_REQUEST_SIZE: usize = 8;

/// Wire size of a master clock reply packet in bytes (`uint64_t data[2]`).
pub const NETSYNC_REPLY_SIZE: usize = 16;

/// Idle sleep interval between slave synchronization iterations (`INTF_IDLE_SLEEP`, 50 ms).
pub const INTF_IDLE_SLEEP: VlcTick = vlc_tick_from_ms(50);

/// Module descriptor metadata mirroring `vlc_module_begin()` in `netsync.c`.
pub const MODULE_NAME: &str = "netsync";
pub const MODULE_SHORTNAME: &str = "Network Sync";
pub const MODULE_DESCRIPTION: &str = "Network synchronization";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_SCORE: i32 = 0;
pub const AUTORUN_CAPABILITY: &str = "autorun";
pub const AUTORUN_SCORE: i32 = 40;

/// VLC config variable names and help strings from `netsync.c`.
pub const CFG_NETWORK_SYNC: &str = "network-synchronisation";
pub const CFG_NETSYNC_MASTER: &str = "netsync-master";
pub const CFG_NETSYNC_MASTER_IP: &str = "netsync-master-ip";
pub const CFG_NETSYNC_TIMEOUT: &str = "netsync-timeout";

pub const NETSYNC_TEXT: &str = "Network master clock";
pub const NETSYNC_LONGTEXT: &str = "When set, this VLC instance will act as the master clock for synchronization for clients listening";
pub const MIP_TEXT: &str = "Master server IP address";
pub const MIP_LONGTEXT: &str = "The IP address of the network master clock to use for clock synchronization.";
pub const NETSYNC_TIMEOUT_TEXT: &str = "UDP timeout (in ms)";
pub const NETSYNC_TIMEOUT_LONGTEXT: &str = "Length of time (in ms) until aborting data reception.";

/// Configuration options for the `netsync` control interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetsyncConfig {
    /// Whether autorun starts the netsync interface (`network-synchronisation`).
    pub network_synchronisation: bool,
    /// When `true`, act as the master clock server (`netsync-master`).
    pub is_master: bool,
    /// Master server host/IP address when acting as a slave (`netsync-master-ip`).
    pub master_ip: Option<String>,
    /// UDP socket reception timeout in milliseconds (`netsync-timeout`, clamped >= 500).
    pub timeout_ms: i64,
    /// UDP port (defaults to [`NETSYNC_PORT`]).
    pub port: u16,
}

impl Default for NetsyncConfig {
    fn default() -> Self {
        Self {
            network_synchronisation: false,
            is_master: false,
            master_ip: None,
            timeout_ms: DEFAULT_NETSYNC_TIMEOUT_MS,
            port: NETSYNC_PORT,
        }
    }
}

impl NetsyncConfig {
    /// Creates a normalized configuration, clamping `timeout_ms` to [`MIN_NETSYNC_TIMEOUT_MS`].
    pub fn normalized(mut self) -> Self {
        if self.timeout_ms < MIN_NETSYNC_TIMEOUT_MS {
            self.timeout_ms = MIN_NETSYNC_TIMEOUT_MS;
        }
        self
    }

    /// Mirrors `AutoRun(libvlc_int_t *)`: returns `true` if `"network-synchronisation"` is enabled.
    pub fn should_autorun(&self) -> bool {
        self.network_synchronisation
    }

    /// Builds a `NetsyncConfig` from dynamic [`VlcValue`] settings matching VLC's `var_Inherit*` calls.
    pub fn from_vars(
        network_synchronisation: Option<&VlcValue>,
        is_master: Option<&VlcValue>,
        master_ip: Option<&VlcValue>,
        timeout_ms: Option<&VlcValue>,
    ) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::Bool(v)) = network_synchronisation {
            cfg.network_synchronisation = *v;
        }
        if let Some(VlcValue::Bool(v)) = is_master {
            cfg.is_master = *v;
        }
        if let Some(VlcValue::String(s)) = master_ip
            && !s.is_empty()
        {
            cfg.master_ip = Some(s.clone());
        }
        if let Some(VlcValue::Int(t)) = timeout_ms {
            cfg.timeout_ms = *t;
        }
        cfg.normalized()
    }
}

/// 8-byte request packet sent by a netsync client (`data[0] = hton64(system)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NetsyncRequest {
    pub client_system: VlcTick,
}

impl NetsyncRequest {
    /// Encodes the request in big-endian network byte order (`hton64`).
    pub const fn to_bytes(self) -> [u8; NETSYNC_REQUEST_SIZE] {
        self.client_system.to_be_bytes()
    }

    /// Decodes a request from at least 8 bytes in big-endian network byte order (`ntoh64`).
    pub fn from_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < NETSYNC_REQUEST_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "netsync request requires at least {NETSYNC_REQUEST_SIZE} bytes, got {}",
                buf.len()
            )));
        }
        let mut raw = [0u8; 8];
        raw.copy_from_slice(&buf[..8]);
        Ok(Self {
            client_system: i64::from_be_bytes(raw),
        })
    }
}

/// 16-byte reply packet sent by the netsync master (`data[0] = now`, `data[1] = master_system`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NetsyncReply {
    pub master_date: VlcTick,
    pub master_system: VlcTick,
}

impl NetsyncReply {
    /// Encodes the reply as two big-endian 64-bit ticks (`hton64`).
    pub const fn to_bytes(self) -> [u8; NETSYNC_REPLY_SIZE] {
        let d0 = self.master_date.to_be_bytes();
        let d1 = self.master_system.to_be_bytes();
        [
            d0[0], d0[1], d0[2], d0[3], d0[4], d0[5], d0[6], d0[7],
            d1[0], d1[1], d1[2], d1[3], d1[4], d1[5], d1[6], d1[7],
        ]
    }

    /// Decodes a 16-byte reply from big-endian network byte order (`ntoh64`).
    pub fn from_bytes(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < NETSYNC_REPLY_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "netsync reply requires at least {NETSYNC_REPLY_SIZE} bytes, got {}",
                buf.len()
            )));
        }
        let mut d0 = [0u8; 8];
        let mut d1 = [0u8; 8];
        d0.copy_from_slice(&buf[..8]);
        d1.copy_from_slice(&buf[8..16]);
        Ok(Self {
            master_date: i64::from_be_bytes(d0),
            master_system: i64::from_be_bytes(d1),
        })
    }
}

/// Abstraction over VLC's input PCR system clock (`input_GetPcrSystem` / `input_ModifyPcrSystem`)
/// and system tick source (`vlc_tick_now`).
pub trait PcrClock: Send + Sync {
    /// Queries the current PCR system reference tick (`input_GetPcrSystem(input, &system, NULL)`).
    fn get_pcr_system(&self) -> VlcResult<VlcTick>;

    /// Adjusts the input PCR system clock (`input_ModifyPcrSystem(input, b_absolute, i_system)`).
    fn modify_pcr_system(&self, absolute: bool, system: VlcTick) -> VlcResult<()>;

    /// Returns the current monotonic/wall tick in microseconds (`vlc_tick_now()`).
    fn now(&self) -> VlcTick {
        default_vlc_tick_now()
    }
}

/// Default `vlc_tick_now()` fallback in microseconds derived from `SystemTime`.
pub fn default_vlc_tick_now() -> VlcTick {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_micros().min(i64::MAX as u128)) as VlcTick,
        Err(_) => 0,
    }
}

/// Mirrors `GetPcrSystem(input_thread_t *)`: returns `-1` when the input clock is unavailable.
pub fn get_pcr_system_or_invalid(clock: &dyn PcrClock) -> VlcTick {
    clock.get_pcr_system().unwrap_or(-1)
}

/// Computes `diff_date = receive_date - ((receive_date - send_date) / 2 + master_date)`.
///
/// Represents the estimated clock offset between the slave's local time and the master's
/// `master_date` after compensating for half of the round-trip time.
pub const fn compute_diff_date(
    send_date: VlcTick,
    receive_date: VlcTick,
    master_date: VlcTick,
) -> VlcTick {
    let half_rtt = receive_date.wrapping_sub(send_date) / 2;
    receive_date.wrapping_sub(half_rtt.wrapping_add(master_date))
}

/// Outcome of a single slave clock synchronization calculation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SlaveSyncUpdate {
    /// Computed time offset (`diff_date`).
    pub diff_date: VlcTick,
    /// Difference between local and adjusted master PCR system (`diff_system`).
    pub diff_system: VlcTick,
    /// Target PCR system tick passed to `input_ModifyPcrSystem(true, target_system)`.
    pub target_system: VlcTick,
    /// Whether `input_ModifyPcrSystem` should be invoked (`diff_system != 0`).
    pub should_modify: bool,
}

/// Evaluates the slave synchronization math from `Slave()` in `netsync.c`.
///
/// Returns `None` if `reply.master_system <= 0` or `clock.get_pcr_system()` fails.
pub fn evaluate_slave_sync(
    clock: &dyn PcrClock,
    send_date: VlcTick,
    receive_date: VlcTick,
    reply: NetsyncReply,
) -> Option<SlaveSyncUpdate> {
    let diff_date = compute_diff_date(send_date, receive_date, reply.master_date);
    if reply.master_system <= 0 {
        return None;
    }
    let client_system = clock.get_pcr_system().ok()?;
    let diff_system = client_system
        .wrapping_sub(reply.master_system)
        .wrapping_sub(diff_date);
    let target_system = reply.master_system.wrapping_sub(diff_date);
    Some(SlaveSyncUpdate {
        diff_date,
        diff_system,
        target_system,
        should_modify: diff_system != 0,
    })
}

/// Processes one incoming master request buffer and builds a [`NetsyncReply`] if the
/// request is valid (`>= 8` bytes) and `GetPcrSystem(input) >= 0`.
pub fn handle_master_request(clock: &dyn PcrClock, buf: &[u8]) -> Option<NetsyncReply> {
    let _req = NetsyncRequest::from_bytes(buf).ok()?;
    let master_system = get_pcr_system_or_invalid(clock);
    if master_system < 0 {
        return None;
    }
    Some(NetsyncReply {
        master_date: clock.now(),
        master_system,
    })
}

/// Executes a single master receive-and-reply step on `socket`.
///
/// Returns `Ok(Some(peer))` if a reply was sent, or `Ok(None)` on socket timeout or
/// ignored packet (short datagram or negative master PCR system).
pub fn master_step(socket: &UdpSocket, clock: &dyn PcrClock) -> VlcResult<Option<SocketAddr>> {
    let mut buf = [0u8; NETSYNC_REPLY_SIZE];
    let (n, peer) = match socket.recv_from(&mut buf) {
        Ok(res) => res,
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(VlcError::Io(e.to_string())),
    };

    let Some(reply) = handle_master_request(clock, &buf[..n]) else {
        return Ok(None);
    };

    socket
        .send_to(&reply.to_bytes(), peer)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(Some(peer))
}

/// Outcome of a single slave UDP round-trip synchronization step.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SlaveStepOutcome {
    /// PCR system was negative; caller should sleep `INTF_IDLE_SLEEP`.
    NoInputPcr,
    /// Poll/recv timed out; in C `netsync.c`, retries immediately without idle sleep.
    TimedOut,
    /// Received fewer than 16 bytes; caller should sleep `INTF_IDLE_SLEEP`.
    ShortReply,
    /// Received a valid 16-byte reply and optionally applied `modify_pcr_system`.
    Synced(Option<SlaveSyncUpdate>),
}

/// Executes a single slave request/reply step on a connected UDP `socket`.
pub fn slave_step(socket: &UdpSocket, clock: &dyn PcrClock) -> VlcResult<SlaveStepOutcome> {
    let system = get_pcr_system_or_invalid(clock);
    if system < 0 {
        return Ok(SlaveStepOutcome::NoInputPcr);
    }

    let send_date = clock.now();
    let req = NetsyncRequest {
        client_system: system,
    };
    socket
        .send(&req.to_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let mut buf = [0u8; NETSYNC_REPLY_SIZE];
    let n = match socket.recv(&mut buf) {
        Ok(n) => n,
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
            ) =>
        {
            return Ok(SlaveStepOutcome::TimedOut);
        }
        Err(e) => return Err(VlcError::Io(e.to_string())),
    };

    let receive_date = clock.now();
    if n < NETSYNC_REPLY_SIZE {
        return Ok(SlaveStepOutcome::ShortReply);
    }

    let reply = NetsyncReply::from_bytes(&buf[..n])?;
    let update = evaluate_slave_sync(clock, send_date, receive_date, reply);
    if let Some(u) = update
        && u.should_modify
    {
        clock.modify_pcr_system(true, u.target_system)?;
    }

    Ok(SlaveStepOutcome::Synced(update))
}

struct NetsyncWorker {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

impl NetsyncWorker {
    fn stop_and_join(self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.handle.join();
    }
}

/// Live netsync interface instance mirroring `intf_sys_t` in `modules/control/netsync.c`.
pub struct NetsyncInterface {
    config: NetsyncConfig,
    socket: Arc<UdpSocket>,
    has_input: bool,
    worker: Option<NetsyncWorker>,
}

impl NetsyncInterface {
    /// Mirrors `Open(vlc_object_t *)`: validates config, binds/connects the UDP socket,
    /// and prepares the interface for playlist `"input-current"` events.
    pub fn open(config: NetsyncConfig) -> VlcResult<Self> {
        let config = config.normalized();
        let socket = if !config.is_master {
            let master_ip = config
                .master_ip
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VlcError::Generic("master address not specified".to_string()))?;

            let target = (master_ip, config.port)
                .to_socket_addrs()
                .map_err(|e| VlcError::Io(format!("Netsync resolve failure: {e}")))?
                .next()
                .ok_or_else(|| VlcError::Generic("Netsync socket failure".to_string()))?;

            let bind_addr = if target.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
            let sock = UdpSocket::bind(bind_addr)
                .map_err(|e| VlcError::Io(format!("Netsync socket failure: {e}")))?;
            sock.connect(target)
                .map_err(|e| VlcError::Io(format!("Netsync socket failure: {e}")))?;
            sock.set_read_timeout(Some(Duration::from_millis(config.timeout_ms as u64)))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            sock
        } else {
            let sock = UdpSocket::bind(("0.0.0.0", config.port))
                .map_err(|e| VlcError::Io(format!("Netsync socket failure: {e}")))?;
            // Bounded read timeout allows clean cooperative cancellation on Close/PlaylistEvent.
            sock.set_read_timeout(Some(Duration::from_millis(100)))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            sock
        };

        Ok(Self {
            config,
            socket: Arc::new(socket),
            has_input: false,
            worker: None,
        })
    }

    /// Returns the normalized configuration for this interface.
    pub fn config(&self) -> &NetsyncConfig {
        &self.config
    }

    /// Returns the local UDP socket address bound by this interface.
    pub fn local_addr(&self) -> VlcResult<SocketAddr> {
        self.socket
            .local_addr()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Returns `true` if a playlist input is currently attached and running a worker thread.
    pub fn has_active_input(&self) -> bool {
        self.has_input
    }

    /// Mirrors `PlaylistEvent()` on `"input-current"`: cancels any previous worker thread
    /// and starts a new `Master` or `Slave` loop if `input` is `Some`.
    pub fn playlist_event(&mut self, input: Option<Arc<dyn PcrClock>>) -> VlcResult<()> {
        if let Some(worker) = self.worker.take() {
            worker.stop_and_join();
        }
        self.has_input = false;

        if let Some(clock) = input {
            let stop = Arc::new(AtomicBool::new(false));
            let thread_stop = Arc::clone(&stop);
            let socket = Arc::clone(&self.socket);
            let is_master = self.config.is_master;
            let thread_name = if is_master {
                "vlc-netsyncboss"
            } else {
                "vlc-netsyncrecv"
            };

            let handle = thread::Builder::new()
                .name(thread_name.to_string())
                .spawn(move || {
                    if is_master {
                        run_master_loop(&socket, clock.as_ref(), &thread_stop);
                    } else {
                        run_slave_loop(&socket, clock.as_ref(), &thread_stop);
                    }
                })
                .map_err(|e| VlcError::Io(format!("failed to spawn {thread_name}: {e}")))?;

            self.has_input = true;
            self.worker = Some(NetsyncWorker { stop, handle });
        }

        Ok(())
    }

    /// Mirrors `Close(vlc_object_t *)`: cancels and joins any running worker thread and
    /// releases the socket.
    pub fn close(mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop_and_join();
        }
        self.has_input = false;
    }
}

impl Drop for NetsyncInterface {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.stop_and_join();
        }
        self.has_input = false;
    }
}

fn run_master_loop(socket: &UdpSocket, clock: &dyn PcrClock, stop: &AtomicBool) {
    while !stop.load(Ordering::Acquire) {
        let _ = master_step(socket, clock);
    }
}

fn run_slave_loop(socket: &UdpSocket, clock: &dyn PcrClock, stop: &AtomicBool) {
    let idle_sleep = Duration::from_micros(INTF_IDLE_SLEEP.max(0) as u64);
    while !stop.load(Ordering::Acquire) {
        match slave_step(socket, clock) {
            Ok(SlaveStepOutcome::TimedOut) => continue,
            Ok(SlaveStepOutcome::NoInputPcr)
            | Ok(SlaveStepOutcome::ShortReply)
            | Ok(SlaveStepOutcome::Synced(_))
            | Err(_) => {
                sleep_interruptible(idle_sleep, stop);
            }
        }
    }
}

fn sleep_interruptible(duration: Duration, stop: &AtomicBool) {
    let step = Duration::from_millis(10);
    let mut remaining = duration;
    while !remaining.is_zero() && !stop.load(Ordering::Acquire) {
        let chunk = remaining.min(step);
        thread::sleep(chunk);
        remaining = remaining.saturating_sub(chunk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockClock {
        now_tick: Mutex<VlcTick>,
        pcr_system: Mutex<VlcResult<VlcTick>>,
        modifications: Mutex<Vec<(bool, VlcTick)>>,
    }

    impl MockClock {
        fn new(now_tick: VlcTick, pcr_system: VlcResult<VlcTick>) -> Self {
            Self {
                now_tick: Mutex::new(now_tick),
                pcr_system: Mutex::new(pcr_system),
                modifications: Mutex::new(Vec::new()),
            }
        }

        fn set_now(&self, tick: VlcTick) {
            *self.now_tick.lock().expect("lock poisoned") = tick;
        }
    }

    impl PcrClock for MockClock {
        fn get_pcr_system(&self) -> VlcResult<VlcTick> {
            self.pcr_system.lock().expect("lock poisoned").clone()
        }

        fn modify_pcr_system(&self, absolute: bool, system: VlcTick) -> VlcResult<()> {
            self.modifications
                .lock()
                .expect("lock poisoned")
                .push((absolute, system));
            Ok(())
        }

        fn now(&self) -> VlcTick {
            *self.now_tick.lock().expect("lock poisoned")
        }
    }

    #[test]
    fn packet_roundtrip_big_endian() {
        let req = NetsyncRequest {
            client_system: 1_234_567_890_123,
        };
        let req_bytes = req.to_bytes();
        assert_eq!(req_bytes, 1_234_567_890_123i64.to_be_bytes());
        assert_eq!(NetsyncRequest::from_bytes(&req_bytes).unwrap(), req);
        assert!(NetsyncRequest::from_bytes(&[0u8; 7]).is_err());

        let reply = NetsyncReply {
            master_date: 9_000_000,
            master_system: 42_000_500,
        };
        let reply_bytes = reply.to_bytes();
        assert_eq!(reply_bytes.len(), NETSYNC_REPLY_SIZE);
        assert_eq!(NetsyncReply::from_bytes(&reply_bytes).unwrap(), reply);
        assert!(NetsyncReply::from_bytes(&[0u8; 15]).is_err());
    }

    #[test]
    fn config_validation_and_timeout_clamp() {
        let cfg = NetsyncConfig::from_vars(
            Some(&VlcValue::Bool(true)),
            Some(&VlcValue::Bool(false)),
            None,
            Some(&VlcValue::Int(120)),
        );
        assert!(cfg.should_autorun());
        assert_eq!(cfg.timeout_ms, MIN_NETSYNC_TIMEOUT_MS);
        assert_eq!(cfg.port, NETSYNC_PORT);

        // Slave mode without master IP must fail like Open() -> VLC_EGENERIC.
        let err = NetsyncInterface::open(cfg).err().expect("missing master ip");
        assert_eq!(
            err,
            VlcError::Generic("master address not specified".to_string())
        );
    }

    #[test]
    fn diff_date_and_slave_sync_adjustment() {
        // send_date = 1_000, receive_date = 1_400 -> half_rtt = 200
        // master_date = 5_000 -> diff_date = 1_400 - (200 + 5_000) = -3_800
        let diff_date = compute_diff_date(1_000, 1_400, 5_000);
        assert_eq!(diff_date, -3_800);

        let clock = MockClock::new(1_400, Ok(10_000));
        let reply = NetsyncReply {
            master_date: 5_000,
            master_system: 20_000,
        };
        let update = evaluate_slave_sync(&clock, 1_000, 1_400, reply).unwrap();
        assert_eq!(update.diff_date, -3_800);
        // target_system = master_system - diff_date = 20_000 - (-3_800) = 23_800
        assert_eq!(update.target_system, 23_800);
        assert_eq!(update.diff_system, 10_000 - 20_000 - (-3_800));
        assert!(update.should_modify);

        // When client_system already equals master_system + diff_date (20_000 + (-3_800) = 16_200),
        // diff_system == 0 and should_modify is false (matching upstream netsync.c).
        let synced_clock = MockClock::new(1_400, Ok(16_200));
        let no_op = evaluate_slave_sync(&synced_clock, 1_000, 1_400, reply).unwrap();
        assert_eq!(no_op.diff_system, 0);
        assert!(!no_op.should_modify);
    }

    #[test]
    fn udp_master_slave_step_roundtrip() {
        let master_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        master_sock
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let master_addr = master_sock.local_addr().unwrap();

        let slave_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        slave_sock.connect(master_addr).unwrap();
        slave_sock
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();

        let master_clock = MockClock::new(50_000, Ok(80_000));
        let slave_clock = MockClock::new(10_000, Ok(12_000));

        // Simulate client sending request, master responding, and client processing reply.
        let req = NetsyncRequest {
            client_system: get_pcr_system_or_invalid(&slave_clock),
        };
        slave_sock.send(&req.to_bytes()).unwrap();

        let peer = master_step(&master_sock, &master_clock)
            .unwrap()
            .expect("master should reply");
        assert_eq!(peer, slave_sock.local_addr().unwrap());

        let mut buf = [0u8; NETSYNC_REPLY_SIZE];
        let n = slave_sock.recv(&mut buf).unwrap();
        assert_eq!(n, NETSYNC_REPLY_SIZE);
        let reply = NetsyncReply::from_bytes(&buf).unwrap();
        assert_eq!(reply.master_date, 50_000);
        assert_eq!(reply.master_system, 80_000);

        slave_clock.set_now(10_200);
        let update = evaluate_slave_sync(&slave_clock, 10_000, 10_200, reply).unwrap();
        assert!(update.should_modify);
        slave_clock
            .modify_pcr_system(true, update.target_system)
            .unwrap();

        let mods = slave_clock.modifications.lock().unwrap();
        assert_eq!(mods.as_slice(), &[(true, update.target_system)]);
    }
}
