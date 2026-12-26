// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast a match goes. All games have the same steps ([`wusel_input::speed`]); for whoever
//! looks for a fault (option `debug_view`) there are more beyond the last of them, up to as fast as
//! the machine can.

use wusel_input::speed::{RANGE, said as usual};

/// As fast as it can.
pub const MOST: f32 = 1000.0;
/// Beyond the last step of all games.
const BEYOND: [f32; 2] = [100.0, MOST];

/// Whether there are more steps.
pub fn beyond() -> bool {
    crate::options::on("debug_view")
}

/// The speed after `now`, if the game's own next step is `asked`: the same as now at its end.
pub fn step(now: f32, asked: f32, beyond: bool) -> f32 {
    if !beyond || asked <= 1.0 {
        return asked;
    }
    if asked == now {
        BEYOND.into_iter().find(|s| *s > now).unwrap_or(now)
    } else if asked > now {
        asked
    } else {
        BEYOND.into_iter().rev().find(|s| *s < now).map_or(asked, |s| s.max(asked))
    }
}

/// How fast it may go at most.
pub fn most() -> f32 {
    if beyond() { MOST } else { RANGE.1 }
}

/// "30×", or "30× (18)" where the machine reaches only 18.
pub fn said(wanted: f32, reached: Option<f32>) -> String {
    match reached {
        _ if wanted < MOST => usual(wanted, reached),
        Some(r) => format!("∞× ({})", r.round()),
        None => "∞×".into(),
    }
}

/// The words for it.
pub fn label(speed: f32) -> String {
    if speed >= MOST { tr!("game-speed-most") } else { tr!("game-speed", speed = usual(speed, None).as_str()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_input::speed::{SPEEDS, next};

    #[test]
    fn there_are_steps_beyond_the_last_one() {
        let all = [&SPEEDS[..], &BEYOND].concat();
        for (faster, way) in [(true, all.clone()), (false, all.iter().rev().copied().collect::<Vec<_>>())] {
            // (from the usual speed on every step down is the games' own)
            for pair in way.windows(2) {
                assert_eq!(step(pair[0], next(pair[0], faster), true), pair[1], "{pair:?}");
            }
            let end = way[way.len() - 1];
            assert_eq!(step(end, next(end, faster), true), end);
        }
        assert_eq!(step(RANGE.1, next(RANGE.1, true), false), RANGE.1, "without the debug view it ends there");
        assert_eq!(step(100.0, 1.0, true), 1.0, "the usual speed is one step from everywhere");
    }

    #[test]
    fn what_is_said() {
        assert_eq!(said(30.0, Some(18.2)), "30× (18)");
        assert_eq!((said(MOST, None), said(MOST, Some(312.4))), ("∞×".into(), "∞× (312)".into()));
    }
}
