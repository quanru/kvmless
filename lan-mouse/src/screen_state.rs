// Pure state machine. Only two matching, known readings may arm a handoff.
#[derive(Default)]
pub struct Route {
    previous: Option<bool>,
    // Unknown is distinct from a confirmed return to Windows. Never transfer
    // clipboard data or pause a player on a fallback caused by a DDC error.
    pub confirmed: Option<bool>,
    remote: bool,
    failures: u8,
}

impl Route {
    pub fn update(&mut self, reading: Option<bool>) -> Option<bool> {
        let next = match reading {
            Some(value) => {
                self.failures = 0;
                let confirmed = self.previous == Some(value);
                self.previous = Some(value);
                if !confirmed {
                    return None;
                }
                value
            }
            None => {
                self.previous = None;
                self.failures = self.failures.saturating_add(1);
                if self.failures < 3 {
                    return None;
                }
                false
            }
        };
        self.confirmed = reading;
        if self.remote == next {
            return None;
        }
        self.remote = next;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn transitions(samples: &str) -> Vec<(usize, bool)> {
        let mut state = Route::default();
        samples
            .bytes()
            .enumerate()
            .filter_map(|(i, b)| {
                state
                    .update(match b {
                        b'M' => Some(true),
                        b'W' => Some(false),
                        _ => None,
                    })
                    .map(|v| (i, v))
            })
            .collect()
    }
    #[test]
    fn stable() {
        assert_eq!(transitions("WWMMMWWW"), [(3, true), (6, false)]);
    }
    #[test]
    fn noisy() {
        assert!(transitions("MWM?M?WMW").is_empty());
    }
    #[test]
    fn fail_local() {
        assert_eq!(transitions("MM???MM"), [(1, true), (4, false), (6, true)]);
    }
    #[test]
    fn single_error() {
        assert_eq!(transitions("MM??MWW"), [(1, true), (6, false)]);
    }
}

pub const MAX_TEXT: usize = 256 * 1024;
pub fn valid_text(bytes: &[u8]) -> bool {
    !bytes.is_empty()
        && bytes.len() <= MAX_TEXT
        && !bytes.contains(&0)
        && std::str::from_utf8(bytes).is_ok()
}

pub fn retry_delay(seconds_offline: u64) -> u64 {
    if seconds_offline >= 3600 { 1800 } else { 180 }
}

pub fn transfer_allowed(
    previous: Option<(u64, bool, u64)>,
    generation: u64,
    mac: bool,
    now: Option<u64>,
) -> bool {
    matches!((previous,now), (Some((g,side,before)),Some(after)) if g+1==generation && side!=mac && before!=after)
}

#[cfg(test)]
mod extras {
    use super::*;
    #[test]
    fn unknown_is_not_a_return() {
        let mut route = Route::default();
        let observed: Vec<_> = [
            Some(false),
            Some(false),
            Some(true),
            Some(true),
            None,
            None,
            None,
            Some(false),
            Some(false),
        ]
        .into_iter()
        .map(|sample| {
            route.update(sample);
            route.confirmed
        })
        .collect();
        assert_eq!(
            observed,
            [
                None,
                Some(false),
                Some(false),
                Some(true),
                Some(true),
                Some(true),
                None,
                None,
                Some(false)
            ]
        );
    }
    #[test]
    fn no_stale_or_initial_clipboard() {
        let old = Some((2, true, 17));
        assert!(transfer_allowed(old, 3, false, Some(18)));
        assert!(!transfer_allowed(None, 1, false, Some(18)));
        assert!(!transfer_allowed(old, 3, false, Some(17)));
        assert!(!transfer_allowed(old, 4, false, Some(18)));
        assert!(!transfer_allowed(old, 3, true, Some(18)));
        assert!(!transfer_allowed(old, 3, false, None));
    }
    #[test]
    fn text_boundaries() {
        assert!(valid_text("多行\n🖥".as_bytes()));
        assert!(valid_text(&vec![b'x'; MAX_TEXT]));
        for value in [vec![], vec![0], vec![255], vec![b'x'; MAX_TEXT + 1]] {
            assert!(!valid_text(&value));
        }
    }
    #[test]
    fn backoff() {
        assert_eq!(retry_delay(3599), 180);
        assert_eq!(retry_delay(3600), 1800);
    }
}
