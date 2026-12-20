//! Optional Hyprland display handoff. Only the daemon owns DDC and changes
//! capture state. A failed read must never be interpreted as a source change.
#[path = "monitor_health.rs"]
mod health;
use serde::Deserialize;
use std::{env, fs, io, path::PathBuf, time::Duration};
use tokio::{
    process::Command,
    sync::mpsc,
    time::{sleep, timeout},
};

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Monitor {
    connector: String,
    client: u64,
    local: u16,
    remote: u16,
    local_write: Option<u16>,
    recovery_check: Option<PathBuf>,
}

fn config() -> io::Result<Monitor> {
    let path = env::var_os("LAN_MOUSE_MONITOR").ok_or(io::ErrorKind::NotFound)?;
    let settings: Monitor = toml::from_str(&fs::read_to_string(path)?).map_err(io::Error::other)?;
    if settings.local == settings.remote
        || settings.connector.is_empty()
        || !settings
            .connector
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid DDC monitor settings",
        ));
    }
    Ok(settings)
}

/// A monitored client must wait for confirmed input even after a daemon restart.
pub(crate) fn managed_client() -> Option<u64> {
    config().ok().map(|monitor| monitor.client)
}

impl Monitor {
    fn bus(&self) -> io::Result<String> {
        let suffix = format!("-{}", self.connector);
        let mut buses = Vec::new();
        for entry in fs::read_dir("/sys/class/drm")? {
            let device = entry?;
            if !device.file_name().to_string_lossy().ends_with(&suffix) {
                continue;
            }
            for child in fs::read_dir(device.path())? {
                let name = child?.file_name();
                if let Some(bus) = name.to_string_lossy().strip_prefix("i2c-") {
                    if let Ok(n) = bus.parse::<u32>() {
                        buses.push(n);
                    }
                }
            }
        }
        match buses.as_slice() {
            [bus] => Ok(bus.to_string()),
            _ => Err(io::Error::other("expected a single DDC bus for connector")),
        }
    }

    async fn ddc(&self, args: &[&str]) -> io::Result<String> {
        let output = timeout(
            Duration::from_secs(4),
            Command::new("ddcutil")
                .args(["--bus", &self.bus()?])
                .args(args)
                .kill_on_drop(true)
                .output(),
        )
        .await??;
        if !output.status.success() {
            return Err(io::Error::other("ddcutil failed"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    async fn remote_active(&self) -> io::Result<bool> {
        let text = self.ddc(&["getvcp", "60", "--terse"]).await?;
        self.parse_source(text.trim())
    }

    fn parse_source(&self, text: &str) -> io::Result<bool> {
        let source = text
            .strip_prefix("VCP 60 SNC x")
            .and_then(|s| u16::from_str_radix(s, 16).ok());
        if source == Some(self.remote) {
            Ok(true)
        } else if source == Some(self.local) {
            Ok(false)
        } else {
            Err(io::Error::other("unrecognized monitor input"))
        }
    }

    async fn switch(&self, remote: bool) -> io::Result<()> {
        let code = if remote {
            self.remote
        } else {
            self.local_write.unwrap_or(self.local)
        };
        self.ddc(&["setvcp", "60", &format!("x{code:02x}"), "--noverify"])
            .await?;
        Ok(())
    }

    async fn confirm_recovery(&self) -> bool {
        let Some(check) = &self.recovery_check else { return true };
        matches!(timeout(Duration::from_secs(3), Command::new(check)
            .kill_on_drop(true).output()).await, Ok(Ok(out)) if out.status.success())
    }

    async fn enter(&self) {
        // Move across the right edge after the layer shell barrier has mapped.
        let command = format!(
            r#"local m=hl.get_monitor("{}"); if m then
            local x=m.x+math.floor(m.width/m.scale)-1
            local y=m.y+math.floor(m.height/m.scale/2)
            hl.dispatch(hl.dsp.cursor.move({{x=x-32,y=y}}))
            hl.dispatch(hl.dsp.cursor.move({{x=x,y=y}})) end"#,
            self.connector
        );
        let _ = timeout(
            Duration::from_secs(2),
            Command::new("hyprctl")
                .args(["-q", "eval", &command])
                .kill_on_drop(true)
                .output(),
        )
        .await;
    }
}

#[derive(Default)]
struct Recovery {
    connected: bool,
    handshake: bool,
    paused: bool,
    next: Option<std::time::Instant>,
    attempts: u32,
}

impl Recovery {
    fn lost(&mut self, now: std::time::Instant) {
        if self.connected {
            self.next = Some(now + Duration::from_secs(4));
            self.connected = false;
        }
    }

    fn due(&self, now: std::time::Instant) -> bool {
        !self.paused && !self.connected && self.next.is_none_or(|at| now >= at)
    }

    fn retry(&mut self, now: std::time::Instant) {
        let seconds = (5u64 << self.attempts.min(4)).min(60);
        self.attempts = self.attempts.saturating_add(1);
        self.next = Some(now + Duration::from_secs(seconds));
    }

    fn pause(&mut self) {
        *self = Self { paused: true, ..Self::default() };
    }

    fn acknowledged(&mut self) {
        if !self.paused {
            *self = Self { connected: true, ..Self::default() };
        }
    }
}

pub(crate) enum Request {
    Toggle,
    Return(u64),
    Connected(u64),
    Disconnected(u64),
}

fn control_path() -> io::Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?)
            .join("lan-mouse-monitor.sock"),
    )
}

pub fn toggle() -> io::Result<()> {
    std::os::unix::net::UnixDatagram::unbound()?.send_to(b"toggle", control_path()?)?;
    Ok(())
}

pub(crate) fn start() -> (
    mpsc::UnboundedSender<Request>,
    mpsc::UnboundedReceiver<(u64, bool)>,
) {
    let (events, mut requests) = mpsc::unbounded_channel();
    let (route, updates) = mpsc::unbounded_channel();
    if env::var_os("LAN_MOUSE_MONITOR").is_none() {
        return (events, updates);
    }
    tokio::task::spawn_local(async move {
        if let Err(error) = run(&mut requests, route).await {
            log::warn!("monitor handoff stopped: {error}");
        }
    });
    (events, updates)
}

async fn run(
    requests: &mut mpsc::UnboundedReceiver<Request>,
    route: mpsc::UnboundedSender<(u64, bool)>,
) -> io::Result<()> {
    let monitor = config()?;
    let path = control_path()?;
    if std::os::unix::net::UnixDatagram::unbound()?
        .connect(&path)
        .is_ok()
    {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "monitor already managed",
        ));
    }
    if path.exists() {
        fs::remove_file(&path)?;
    }
    let socket = tokio::net::UnixDatagram::bind(path)?;
    let mut buffer = [0; 16];
    let mut previous = None;
    let mut applied = None;
    let mut recovery = Recovery::default();
    let helper = env::var_os("LAN_MOUSE_DISPLAY_GUARD").map(PathBuf::from).filter(|p| p.is_absolute());
    let mut health = health::Health::default();
    let mut ticker = tokio::time::interval(Duration::from_millis(850));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_switch = None;
    loop {
        let request = tokio::select! {
            result = socket.recv(&mut buffer) => {
                if &buffer[..result?] != b"toggle" { continue; }
                Request::Toggle
            }
            event = requests.recv() => match event {
                Some(event) => event,
                None => return Ok(()),
            },
            _ = ticker.tick() => {
                let result = monitor.remote_active().await;
                if let Some(path) = &helper {
                    let input = result.as_ref().ok().copied();
                    health.observe(&monitor, input, input == previous && input == applied, path).await;
                }
                // DDC reads can take longer than the polling interval. Leave
                // the bus available for brightness controls between reads.
                ticker.reset();
                let Ok(remote) = result else {
                    previous = None;
                    continue;
                };
                if previous == Some(remote) {
                    if remote && recovery.paused { continue; }
                    if applied != Some(remote) {
                        if route.send((monitor.client, remote)).is_err() { return Ok(()); }
                        applied = Some(remote);
                        log::info!("monitor: stable input remote={remote}");
                        if !remote { recovery = Recovery::default(); }
                        sleep(Duration::from_millis(200)).await;
                    }
                    if remote && recovery.due(std::time::Instant::now()) && requests.is_empty() {
                        if recovery.next.is_none() {
                            // Preserve the normal two-step connection handshake.
                            monitor.enter().await;
                            recovery.next = Some(std::time::Instant::now());
                            recovery.handshake = true;
                        } else if recovery.handshake {
                            recovery.handshake = false;
                            monitor.enter().await;
                            recovery.retry(std::time::Instant::now());
                        } else {
                            let confirmed = monitor.confirm_recovery().await;
                            // Recheck after the asynchronous probe. Never cross
                            // while an ACK or manual release is pending.
                            if !requests.is_empty() {
                                previous = None;
                                continue;
                            }
                            if confirmed && matches!(monitor.remote_active().await, Ok(true))
                                && requests.is_empty() {
                                log::info!("monitor: retrying remote capture");
                                monitor.enter().await;
                            } else {
                                log::info!("monitor: recovery deferred, input not confirmed");
                            }
                            recovery.retry(std::time::Instant::now());
                        }
                    }
                }
                previous = Some(remote);
                continue;
            }
        };
        match request {
            Request::Connected(id) if id == monitor.client => recovery.acknowledged(),
            Request::Disconnected(id) if id == monitor.client => recovery.lost(std::time::Instant::now()),
            Request::Return(id) if id != monitor.client => continue,
            Request::Toggle | Request::Return(_) => {
                if matches!(request, Request::Return(_)) {
                    recovery.pause();
                    if route.send((monitor.client, false)).is_err() { return Ok(()); }
                    // Even if the DDC write fails, keep the edge disabled
                    // until two reads confirm the local input.
                    previous = None;
                    applied = None;
                    log::info!("monitor: manual release, waiting for local input");
                }
                if last_switch
                    .is_some_and(|t: std::time::Instant| t.elapsed() < Duration::from_secs(2))
                {
                    continue;
                }
                let target = match request {
                    Request::Return(_) => false,
                    _ => match monitor.remote_active().await {
                        Ok(remote) => !remote,
                        Err(e) => {
                            log::warn!("monitor: {e}");
                            continue;
                        }
                    },
                };
                if let Err(e) = monitor.switch(target).await {
                    log::warn!("monitor: {e}");
                    continue;
                }
                last_switch = Some(std::time::Instant::now());
                previous = None;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loss_after_ack_waits_and_recovers_only_once() {
        let now = std::time::Instant::now();
        let mut state = Recovery::default();
        state.acknowledged();
        state.lost(now);
        state.lost(now + Duration::from_secs(2));
        assert!(!state.due(now + Duration::from_secs(3)));
        assert!(state.due(now + Duration::from_secs(4)));
        state.acknowledged();
        assert!(!state.due(now + Duration::from_secs(100)));
    }

    #[test]
    fn spontaneous_reconnect_cancels_retry() {
        let mut state = Recovery::default();
        let now = std::time::Instant::now();
        state.acknowledged();
        state.lost(now);
        state.acknowledged();
        assert!(!state.due(now + Duration::from_secs(5)));
    }

    #[test]
    fn manual_release_beats_late_ack_and_disconnect() {
        let now = std::time::Instant::now();
        let mut state = Recovery::default();
        state.acknowledged();
        state.pause();
        state.acknowledged();
        state.lost(now);
        assert!(!state.due(now + Duration::from_secs(3600)));
        assert!(Recovery::default().due(now));
    }

    #[test]
    fn reconnect_backoff_is_bounded() {
        let now = std::time::Instant::now();
        let mut state = Recovery::default();
        for secs in [5,10,20,40,60,60] {
            state.retry(now);
            assert!(!state.due(now + Duration::from_secs(secs - 1)));
            assert!(state.due(now + Duration::from_secs(secs)));
        }
    }
    #[test]
    fn unknown_inputs_never_route_to_a_peer() {
        let monitor = Monitor {
            connector: "DP-2".into(),
            client: 0,
            local: 2,
            remote: 17,
            local_write: Some(0x3102),
            recovery_check: None,
        };
        assert!(!monitor.parse_source("VCP 60 SNC x02").unwrap());
        assert!(monitor.parse_source("VCP 60 SNC x11").unwrap());
        assert!(monitor.parse_source("VCP 60 SNC x12").is_err());
        assert!(monitor.parse_source("").is_err());
    }
}
