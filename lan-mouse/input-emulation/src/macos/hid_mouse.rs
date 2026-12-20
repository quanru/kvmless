use input_event::{BTN_BACK, BTN_FORWARD, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, PointerEvent};
use std::{ffi::OsStr, io, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
    time::timeout,
};

#[derive(Default)]
struct State {
    buttons: u8,
    motion: [f64; 2],
    wheel: [i64; 2],
}

impl State {
    fn report(&mut self, event: PointerEvent) -> Option<[u8; 7]> {
        let mut report = [0; 7];
        match event {
            PointerEvent::Button { button, state, .. } => {
                let mask = match button {
                    BTN_LEFT => 1,
                    BTN_RIGHT => 2,
                    BTN_MIDDLE => 4,
                    BTN_BACK => 8,
                    BTN_FORWARD => 16,
                    _ => return None,
                };
                match state {
                    1 => self.buttons |= mask,
                    0 => self.buttons &= !mask,
                    _ => return None,
                }
            }
            PointerEvent::Motion { dx, dy, .. } => {
                for (i, delta) in [dx, dy].into_iter().enumerate() {
                    if !delta.is_finite() {
                        continue;
                    }
                    let total = delta + self.motion[i];
                    self.motion[i] = total.fract();
                    let value = total.clamp(-32767., 32767.) as i16;
                    report[1 + 2 * i..3 + 2 * i].copy_from_slice(&value.to_le_bytes());
                }
            }
            PointerEvent::AxisDiscrete120 { axis, value } => {
                let index = usize::from(axis);
                let pending = self.wheel.get_mut(index)?;
                *pending += i64::from(value);
                let ticks = (*pending / 120).clamp(-127, 127) as i8;
                *pending %= 120;
                // Wayland positive Y scrolls down. USB wheel positive scrolls up.
                report[5 + index] = if axis == 0 { -ticks } else { ticks } as u8;
            }
            // Continuous touchpad deltas retain their original pixel precision.
            PointerEvent::Axis { .. } => return None,
        }
        report[0] = self.buttons;
        Some(report)
    }
}

pub(super) struct Mouse {
    process: Child,
    state: State,
}

impl Mouse {
    pub async fn start(helper: &OsStr) -> io::Result<Self> {
        let mut process = Command::new(helper)
            .arg("--hid-mouse-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let mut output = process.stdout.take().unwrap();
        if timeout(Duration::from_secs(2), output.read_u8()).await?? != 1 {
            return Err(io::Error::other("invalid HID readiness response"));
        }
        Ok(Self {
            process,
            state: State::default(),
        })
    }

    pub async fn send(&mut self, event: PointerEvent) -> io::Result<bool> {
        let Some(report) = self.state.report(event) else {
            return Ok(false);
        };
        timeout(
            Duration::from_millis(250),
            self.process.stdin.as_mut().unwrap().write_all(&report),
        )
        .await??;
        Ok(true)
    }

    pub async fn stop(mut self) {
        // EOF makes the receiver release all buttons before removing the device.
        self.process.stdin.take();
        let _ = timeout(Duration::from_millis(500), self.process.wait()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_preserves_buttons_and_subpixel_motion() {
        let mut state = State::default();
        let button = |state| PointerEvent::Button {
            time: 0,
            button: BTN_RIGHT,
            state,
        };
        assert_eq!(state.report(button(1)).unwrap()[0], 2);
        let motion = PointerEvent::Motion {
            time: 0,
            dx: -0.5,
            dy: 1.5,
        };
        assert_eq!(state.report(motion).unwrap(), [2, 0, 0, 1, 0, 0, 0]);
        assert_eq!(state.report(motion).unwrap(), [2, 255, 255, 2, 0, 0, 0]);
        assert_eq!(state.report(button(0)).unwrap(), [0; 7]);
    }
    #[test]
    fn wheel_accumulates_separately_and_reverses_only_vertical_usb_sign() {
        let mut state = State::default();
        let wheel = |axis, value| PointerEvent::AxisDiscrete120 { axis, value };
        assert_eq!(state.report(wheel(0, 60)).unwrap(), [0; 7]);
        assert_eq!(state.report(wheel(1, 120)).unwrap()[6], 1);
        assert_eq!(state.report(wheel(0, 60)).unwrap()[5], 255);
        assert_eq!(state.report(wheel(0, -120)).unwrap()[5], 1);
        assert_eq!(state.report(wheel(2, 120)), None);
    }
}
