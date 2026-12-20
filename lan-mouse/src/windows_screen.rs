// kvmless Windows sender. Never write monitor settings.
use crate::{crypto, screen_state::Route};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    net::IpAddr,
    path::PathBuf,
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::POINT,
    Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint},
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS},
};

#[derive(Serialize, Deserialize)]
struct Screen {
    local: u32,
    remote: u32,
}

pub fn directory() -> io::Result<PathBuf> {
    let root =
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("Missing LOCALAPPDATA"))?;
    Ok(PathBuf::from(root).join("kvmless"))
}

fn read_input() -> io::Result<u32> {
    // One logical desktop and exactly one physical monitor. Never guess an index.
    unsafe {
        if GetSystemMetrics(SM_CMONITORS) != 1 {
            return Err(io::Error::other("Connect a single monitor"));
        }
        let display = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0;
        if display.is_null()
            || GetNumberOfPhysicalMonitorsFromHMONITOR(display, &mut count) == 0
            || count != 1
        {
            return Err(io::Error::other("Expected one physical monitor"));
        }
        let mut monitor = PHYSICAL_MONITOR::default();
        if GetPhysicalMonitorsFromHMONITOR(display, 1, &mut monitor) == 0 {
            return Err(io::Error::last_os_error());
        }
        let handle = monitor.hPhysicalMonitor;
        let mut value = 0;
        let ok = GetVCPFeatureAndVCPFeatureReply(handle, 0x60, null_mut(), &mut value, null_mut());
        DestroyPhysicalMonitor(handle);
        if ok == 0 || !(1..0xffff).contains(&value) {
            return Err(io::Error::other(
                "No valid input code. Check DDC/CI and cabling",
            ));
        }
        Ok(value)
    }
}

fn stable(exclude: Option<u32>, seconds: u64) -> io::Result<u32> {
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut previous = None;
    while Instant::now() < end {
        let reading = read_input().ok();
        if let Some(code) = reading {
            if previous == reading && reading != exclude {
                return Ok(code);
            }
        }
        previous = reading;
        thread::sleep(Duration::from_millis(900));
    }
    Err(io::Error::other(
        "No stable input. Return to Windows and check DDC/CI and cabling",
    ))
}

pub fn check() -> io::Result<()> {
    read_input()?;
    println!("Current input: 0x{:02x}", stable(None, 8)?);
    Ok(())
}

pub fn pair(ip: IpAddr, edge: bool) -> io::Result<()> {
    if ip.is_loopback() || ip.is_multicast() || ip.is_unspecified() {
        return Err(io::Error::other("Supply a reachable peer LAN IP"));
    }
    let dir = directory()?;
    if dir.exists() {
        return Err(io::Error::other(
            "Existing kvmless profile. No changes made",
        ));
    }
    let screen = if edge {
        None
    } else {
        let local = stable(None, 8)?;
        println!("Switch to the other computer for 12 seconds, then return to Windows.");
        let remote = stable(Some(local), 60)?;
        if stable(Some(remote), 60)? != local {
            return Err(io::Error::other("Unexpected return input"));
        }
        Some(Screen { local, remote })
    };
    let config = crate::config::sender_profile(ip, edge);
    let cert = webrtc_dtls::crypto::Certificate::generate_self_signed(["kvmless".to_owned()])
        .map_err(io::Error::other)?;
    let profile = if let Some(s) = screen {
        toml::to_string(&s).map_err(io::Error::other)?
    } else {
        String::new()
    };
    fs::create_dir(&dir)?;
    let save = || -> io::Result<()> {
        for (name, text) in [
            ("sender.pem", cert.serialize_pem()),
            ("screen.toml", profile),
            ("sender.toml", config),
        ] {
            fs::File::create_new(dir.join(name))?.write_all(text.as_bytes())?;
        }
        Ok(())
    };
    if let Err(e) = save() {
        eprintln!(
            "Incomplete profile in {}. Move it aside before retrying.",
            dir.display()
        );
        return Err(e);
    }
    println!(
        "Verify this SHA-256 fingerprint on the receiving computer: {}",
        crypto::certificate_fingerprint(&cert)
    );
    Ok(())
}

pub fn validate() -> io::Result<()> {
    let dir = directory()?;
    let cert = crypto::load_certificate(&dir.join("sender.pem")).map_err(io::Error::other)?;
    println!("Sender SHA-256: {}", crypto::certificate_fingerprint(&cert));
    if !dir.join("sender.toml").is_file() {
        return Err(io::Error::other("Missing sender.toml"));
    }
    Ok(())
}

pub fn watch(config: &crate::config::Config) -> io::Result<mpsc::UnboundedReceiver<(u64, bool)>> {
    let (tx, rx) = mpsc::unbounded_channel();
    let Some(crate::config::Command::Start(options)) = config.command() else {
        return Ok(rx);
    };
    let text = fs::read_to_string(directory()?.join("screen.toml"))?;
    let clients = config.clients();
    if clients.len() != 1
        || clients[0].active != text.is_empty()
        || clients[0].pos != lan_mouse_ipc::Position::Right
    {
        return Err(io::Error::other("Invalid kvmless profile"));
    }
    let extras = crate::windows_bridge::start(options, &clients[0].ips, text.is_empty())?;
    if text.is_empty() {
        return Ok(rx);
    }
    let s: Screen = toml::from_str(&text).map_err(io::Error::other)?;
    if s.local == s.remote {
        return Err(io::Error::other("Ambiguous input codes"));
    }
    // Keep slow or stuck DDC calls off the input event loop.
    let (send, mut readings) = mpsc::channel(1);
    thread::Builder::new()
        .name("kvmless-ddc".into())
        .spawn(move || {
            while !send.is_closed() {
                let reading = match read_input() {
                    Ok(v) if v == s.local => Some(false),
                    Ok(v) if v == s.remote => Some(true),
                    _ => None,
                };
                if send.blocking_send(reading).is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(900));
            }
        })?;
    tokio::task::spawn_local(async move {
        let mut route = Route::default();
        loop {
            let reading = match tokio::time::timeout(Duration::from_secs(2), readings.recv()).await
            {
                Ok(Some(v)) => v,
                Ok(None) => {
                    let _ = tx.send((0, false));
                    break;
                }
                Err(_) => None,
            };
            let transition = route.update(reading);
            if let Some(sender) = &extras {
                sender.send_if_modified(|(generation, value)| {
                    if *value == route.confirmed {
                        return false;
                    }
                    *generation += 1;
                    *value = route.confirmed;
                    true
                });
            }
            if let Some(remote) = transition {
                if route.confirmed.is_none() {
                    log::warn!("Display input unavailable; releasing keyboard and mouse");
                } else {
                    log::info!("monitor: stable input remote={remote}");
                }
                if tx.send((0, remote)).is_err() {
                    break;
                }
            }
        }
    });
    Ok(rx)
}
