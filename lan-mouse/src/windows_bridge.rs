// Optional, per-run Windows -> Mac helpers. Keyboard routing never waits on SSH.
mod audio;
mod clip;

use crate::screen_state::{MAX_TEXT, transfer_allowed, valid_text};
use std::{collections::HashSet, io, net::IpAddr, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::watch,
    time::timeout,
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

#[derive(clap::Args, Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// SSH account on the paired Mac (requires a verified host key and key login)
    #[arg(long)]
    mac_user: Option<String>,
    /// Mirror the default Windows audio output to the Mac
    #[arg(long, requires = "mac_user")]
    speaker: bool,
    /// Copy changed plain text when the display switches
    #[arg(long, requires = "mac_user")]
    clipboard: bool,
    /// Pause supported media on the computer being left
    #[arg(long, requires = "mac_user")]
    pause: bool,
}

struct Apartment;
impl Apartment {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

fn pause_windows() -> windows::core::Result<()> {
    let _com = Apartment::new()?;
    let sessions = Manager::RequestAsync()?.get()?.GetSessions()?;
    let mut refused = false;
    for n in 0..sessions.Size()? {
        let Ok(session) = sessions.GetAt(n) else {
            continue;
        };
        if session
            .GetPlaybackInfo()
            .and_then(|p| p.PlaybackStatus())
            .ok()
            == Some(Status::Playing)
        {
            refused |= !session
                .TryPauseAsync()
                .and_then(|r| r.get())
                .unwrap_or(false);
        }
    }
    if refused {
        log::warn!("At least one Windows session declined Pause");
    }
    Ok(())
}

#[derive(Clone)]
struct Mac {
    user: String,
    ip: IpAddr,
}

const VERSION: &str = "exec /Applications/kvmless.app/Contents/MacOS/followkvm-clipboard version";
const READ: &str = "exec /Applications/kvmless.app/Contents/MacOS/followkvm-clipboard read";
const WRITE: &str = "exec /Applications/kvmless.app/Contents/MacOS/followkvm-clipboard write";
const PAUSE: &str = r#"tool=/opt/homebrew/bin/media-control
state=$("$tool" get --no-artwork --allow-missing-title) || exit 1
if [ -n "$state" ] && [ "$state" != null ]; then "$tool" pause; fi"#;

impl Mac {
    fn ssh(&self, command: &'static str) -> Command {
        let mut cmd = Command::new("ssh.exe");
        cmd.args([
            "-T",
            "-oBatchMode=yes",
            "-oStrictHostKeyChecking=yes",
            "-oConnectTimeout=4",
            "-oServerAliveInterval=5",
            "-oServerAliveCountMax=2",
            "-l",
            &self.user,
        ])
        .arg(self.ip.to_string())
        .arg(command)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        cmd
    }

    async fn call(&self, cmd: &'static str, data: &[u8]) -> Option<Vec<u8>> {
        timeout(Duration::from_secs(6), async {
            let mut child = self
                .ssh(cmd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .ok()?;
            let mut stdin = child.stdin.take()?;
            if !data.is_empty() {
                stdin.write_all(data).await.ok()?;
            }
            drop(stdin);
            let mut out = Vec::new();
            child
                .stdout
                .take()?
                .take(MAX_TEXT as u64 + 1)
                .read_to_end(&mut out)
                .await
                .ok()?;
            (out.len() <= MAX_TEXT && child.wait().await.ok()?.success()).then_some(out)
        })
        .await
        .ok()
        .flatten()
    }

    async fn mark(&self, remote: bool) -> Option<u64> {
        if !remote {
            return clip::version();
        }
        let data = self.call(VERSION, &[]).await?;
        std::str::from_utf8(&data).ok()?.trim().parse().ok()
    }

    async fn transfer(&self, from_mac: bool, expected: u64) -> Option<()> {
        if from_mac {
            let dest = clip::version()?;
            let text = self.call(READ, &[]).await?;
            if !valid_text(&text) || self.mark(true).await? != expected {
                return None;
            }
            tokio::task::spawn_blocking(move || clip::write(&text, dest))
                .await
                .ok()?
                .then_some(())
        } else {
            let data = tokio::task::spawn_blocking(move || clip::read(expected))
                .await
                .ok()??;
            self.call(WRITE, &data).await?;
            Some(())
        }
    }
}

type Event = (u64, Option<bool>);
async fn switches(mac: Mac, opts: Options, mut events: watch::Receiver<Event>) {
    let mut previous: Option<(u64, bool, Option<u64>)> = None;
    while events.changed().await.is_ok() {
        let (generation, side) = *events.borrow_and_update();
        let Some(remote) = side else {
            previous = None;
            continue;
        };
        let last = previous
            .take()
            .filter(|(g, old, _)| *g + 1 == generation && *old != remote);
        let action = async {
            let pause = async {
                if opts.pause && last.is_some() {
                    let ok = if remote {
                        matches!(tokio::task::spawn_blocking(pause_windows).await, Ok(Ok(())))
                    } else {
                        mac.call(PAUSE, &[]).await.is_some()
                    };
                    if !ok {
                        log::warn!("Media pause unavailable");
                    }
                }
            };
            let clipboard = async {
                if !opts.clipboard {
                    return None;
                }
                if let Some((g, old, Some(before))) = last {
                    let now = mac.mark(old).await;
                    if transfer_allowed(Some((g, old, before)), generation, remote, now)
                        && mac.transfer(old, now.unwrap()).await.is_none()
                    {
                        log::warn!("Text transfer skipped");
                    }
                }
                let baseline = mac.mark(remote).await;
                if baseline.is_none() {
                    log::warn!("Clipboard version unavailable; no transfer on next switch");
                }
                baseline
            };
            tokio::join!(pause, clipboard).1
        };
        // Cancel stale SSH work when another display change arrives.
        tokio::select! {
            baseline=action=>previous=Some((generation,remote,baseline)),
            change=events.changed()=>{
                if change.is_err(){break;}
                events.mark_changed();
            }
        }
    }
}

pub fn start(
    opts: Options,
    ips: &HashSet<IpAddr>,
    edge: bool,
) -> io::Result<Option<watch::Sender<Event>>> {
    if !(opts.speaker || opts.clipboard || opts.pause) {
        return Ok(None);
    }
    if edge && (opts.pause || opts.clipboard) {
        return Err(io::Error::other(
            "Clipboard and pause require display calibration",
        ));
    }
    let user = opts.mac_user.clone().unwrap_or_default();
    if ips.len() != 1
        || user.is_empty()
        || !user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(io::Error::other(
            "Specify one paired Mac IP and a valid --mac-user",
        ));
    }
    let mac = Mac {
        user,
        ip: *ips.iter().next().unwrap(),
    };
    if opts.speaker {
        tokio::task::spawn_local(audio::run(mac.clone()));
    }
    if !(opts.clipboard || opts.pause) {
        return Ok(None);
    }
    let (tx, rx) = watch::channel((0, None));
    tokio::task::spawn_local(switches(mac, opts, rx));
    Ok(Some(tx))
}
