// Optional read-only DDC diagnostics. Only the compositor may wake a display.
use super::*;
use std::time::Instant;

#[derive(Default)]
pub(super) struct Health {
    sampled: Option<Instant>,
    power: Option<u16>,
    failed: u32,
    off_since: Option<Instant>,
    last_attempt: Option<Instant>,
}

fn power(raw: &str) -> Option<u16> {
    u16::from_str_radix(raw.trim().strip_prefix("VCP D6 SNC x")?, 16).ok()
}

impl Health {
    fn due(&mut self, local_off: bool, now: Instant) -> bool {
        if !local_off {
            self.off_since = None;
            return false;
        }
        let start = *self.off_since.get_or_insert(now);
        if now.duration_since(start) < Duration::from_secs(5)
            || self
                .last_attempt
                .is_some_and(|t| now.duration_since(t) < Duration::from_secs(300))
        {
            return false;
        }
        self.last_attempt = Some(now);
        true
    }

    pub(super) async fn observe(
        &mut self,
        m: &Monitor,
        remote: Option<bool>,
        stable: bool,
        helper: &std::path::Path,
    ) {
        let now = Instant::now();
        if remote.is_none() {
            self.failed = self.failed.saturating_add(1);
            if self.failed == 3 {
                log::warn!("display-health: input unreadable three times");
            }
        } else if std::mem::take(&mut self.failed) >= 3 {
            log::info!("display-health: input readable again");
        }
        let off = stable
            && remote == Some(false)
            && m.bus().is_ok_and(|bus| {
                let path = format!("/sys/bus/i2c/devices/i2c-{bus}/../dpms");
                fs::read_to_string(path).is_ok_and(|v| v.trim() == "Off")
            });
        let wake = self.due(off, now);
        if !stable
            || remote.is_none()
            || (!wake
                && self
                    .sampled
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(30)))
        {
            return;
        }
        let first = self.sampled.is_none();
        self.sampled = Some(now);
        let reading = timeout(
            Duration::from_millis(1500),
            m.ddc(&["getvcp", "d6", "--terse"]),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .and_then(|v| power(&v));
        if first || self.power != reading || wake {
            log::info!("display-health: remote={remote:?} power={reading:?}");
        }
        self.power = reading;
        if wake && matches!(reading, Some(1..=3)) && matches!(m.remote_active().await, Ok(false)) {
            let result = timeout(
                Duration::from_secs(2),
                Command::new(helper)
                    .arg(&m.connector)
                    .kill_on_drop(true)
                    .output(),
            )
            .await;
            let success = matches!(result, Ok(Ok(out)) if out.status.success());
            log::info!("display-health: local wake command accepted={success}");
        }
    }
}

#[test]
fn uncertain_or_remote_input_resets_wake_delay() {
    let mut h = Health::default();
    let t = Instant::now();
    let at = |s| t + Duration::from_secs(s);
    assert!(!h.due(true, t));
    assert!(!h.due(false, at(4)));
    assert!(!h.due(true, at(6)));
    assert!(h.due(true, at(11)));
    assert!(!h.due(true, at(60)));
    assert!(h.due(true, at(311)));
}

#[test]
fn strict_power_reading() {
    assert_eq!(power("VCP D6 SNC x01\n"), Some(1));
    assert_eq!(power("VCP 60 SNC x11"), None);
    assert_eq!(power(""), None);
}
