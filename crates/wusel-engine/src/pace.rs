// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast a match goes. Every game has its own steps; for whoever looks for a fault (option
//! `debug_view`) there are more beyond the last of them, up to as fast as the machine can.

use std::time::Duration;

/// As fast as it can.
pub const MOST: f32 = 1000.0;
/// Beyond the last step of a game.
const BEYOND: [f32; 5] = [10.0, 25.0, 50.0, 100.0, MOST];
/// Up to this speed a frame has room for all ticks that belong to it. Beyond, as many pass as fit.
pub const USUAL: f32 = 16.0;
/// So much of a frame may go into ticks then.
pub const ROOM: Duration = Duration::from_millis(25);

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

/// What a frame of `ms` has to do at such a speed, in pieces no longer than `tick`, all in
/// milliseconds of the match. (A long pause between two frames is none for the match.)
pub fn pieces(ms: f32, speed: f32, tick: f32) -> impl Iterator<Item = f32> {
    let mut left = ms.min(250.0) * speed;
    std::iter::from_fn(move || {
        let piece = left.min(tick);
        left -= piece;
        (piece > 0.0).then_some(piece)
    })
}

/// The words for it.
pub fn label(speed: f32) -> String {
    if speed >= MOST { tr!("game-speed-most") } else { tr!("game-speed", speed = speed.to_string().as_str()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_steps_beyond_the_last_one() {
        // a game that ends at 4, one at 10 and one at 20
        for own in [&[1.0, 2.0, 3.0, 4.0][..], &[1.0, 2.0, 5.0, 10.0], &[1.0, 5.0, 10.0, 20.0]] {
            let next = |now: f32| own.iter().copied().find(|s| *s > now).unwrap_or(now);
            let before = |now: f32| own.iter().copied().rev().find(|s| *s < now).unwrap_or(now);
            let mut up = vec![1.0];
            while up.len() < 20 {
                let now = up[up.len() - 1];
                let to = step(now, next(now), true);
                if to == now {
                    break;
                }
                up.push(to);
            }
            assert_eq!(up[up.len() - 3..], [50.0, 100.0, MOST], "{own:?}: {up:?}");
            assert!(up.is_sorted() && own.iter().all(|s| up.contains(s)), "{own:?}: {up:?}");
            let mut now = MOST;
            for want in up.iter().rev().skip(1) {
                now = step(now, before(now), true);
                assert_eq!(now, *want, "{own:?}");
            }
            assert_eq!(step(own[3], next(own[3]), false), own[3], "without the debug view it ends there");
        }
        assert_eq!(step(100.0, 1.0, true), 1.0, "the usual speed is one step from everywhere");
    }

    #[test]
    fn a_frame_is_done_in_pieces() {
        let all: Vec<f32> = pieces(10.0, 25.0, 71.0).collect();
        assert_eq!(all.len(), 4);
        assert!((all.iter().sum::<f32>() - 250.0).abs() < 0.01);
        assert_eq!(pieces(0.0, 100.0, 71.0).count(), 0);
        assert!((pieces(60_000.0, 100.0, 71.0).sum::<f32>() - 25_000.0).abs() < 1.0);
    }
}
