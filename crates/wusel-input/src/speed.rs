//! How fast a match runs that one machine alone decides about: the steps of + and −, and what
//! the machine really reaches.

use std::time::{Duration, Instant};

/// Times the normal speed.
pub const SPEEDS: [f32; 14] = [0.1, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 30.0, 60.0];
/// The slowest and the fastest.
pub const RANGE: (f32, f32) = (SPEEDS[0], SPEEDS[SPEEDS.len() - 1]);

/// The next step.
pub fn next(now: f32, faster: bool) -> f32 {
    let next = match faster {
        true => SPEEDS.into_iter().find(|&s| s > now * 1.01),
        false => SPEEDS.into_iter().rev().find(|&s| s < now * 0.99),
    };
    next.unwrap_or(now)
}

/// How fast the match really is, measured again and again.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    wanted: f32,
    since: Option<(Instant, u32)>,
    reached: Option<f32>,
}

impl Pace {
    const LONG: Duration = Duration::from_millis(1500);

    /// The match is at `tick`, each of them being so many milliseconds long. `wanted`: how fast
    /// it should be; 0 while it stands.
    pub fn look(&mut self, now: Instant, tick: u32, tick_ms: u32, wanted: f32) {
        let begun = self.since.filter(|&(_, from)| self.wanted == wanted && tick >= from);
        let Some((since, from)) = begun else {
            *self = Self { wanted, since: Some((now, tick)), reached: None };
            return;
        };
        let passed = now.saturating_duration_since(since);
        if passed >= Self::LONG {
            let ms = f64::from(tick - from) * f64::from(tick_ms);
            self.reached = Some((ms / 1000.0 / passed.as_secs_f64()) as f32);
            self.since = Some((now, tick));
        }
    }

    /// What it reaches, if that is clearly less than what is wanted.
    pub fn short(&self) -> Option<f32> {
        self.reached.filter(|&r| self.wanted > 1.0 && r < self.wanted * 0.93)
    }
}

/// "30×", or "30× (18)" where the machine reaches only 18.
pub fn said(wanted: f32, reached: Option<f32>) -> String {
    let short = |s: f32| ((s * 10.0).round() / 10.0).to_string();
    match reached {
        Some(r) if r >= 10.0 => format!("{}× ({})", short(wanted), r.round()),
        Some(r) => format!("{}× ({})", short(wanted), short(r)),
        None => format!("{}×", short(wanted)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_up_and_down_the_same_way() {
        let mut speed = 1.0;
        let mut up = vec![];
        while next(speed, true) != speed {
            speed = next(speed, true);
            up.push(speed);
        }
        assert_eq!(up, SPEEDS[3..]);
        for want in SPEEDS.into_iter().rev().skip(1) {
            speed = next(speed, false);
            assert_eq!(speed, want);
        }
        assert_eq!(next(speed, false), 0.1);
        // (from something between two of them, as other games' matches had it)
        assert_eq!((next(1.5, true), next(1.5, false)), (2.0, 1.0));
    }

    #[test]
    fn a_machine_that_is_too_slow_is_told() {
        let (start, mut pace) = (Instant::now(), Pace::default());
        let at = |ms: u64| start + Duration::from_millis(ms);
        // 71 ms a tick: 18 times the normal speed are 253.5 ticks a second
        for n in 0..=20 {
            pace.look(at(n * 100), 1000 + (n as f32 * 25.35) as u32, 71, 30.0);
        }
        assert_eq!(said(30.0, pace.short()), "30× (18)");
        // another speed is measured anew, and one that is reached says nothing more
        pace.look(at(2100), 2000, 71, 4.0);
        assert_eq!(said(4.0, pace.short()), "4×");
        pace.look(at(4100), 2000 + 8000 / 71, 71, 4.0);
        assert_eq!(said(4.0, pace.short()), "4×");
        assert_eq!(said(0.1, None), "0.1×");
    }
}
