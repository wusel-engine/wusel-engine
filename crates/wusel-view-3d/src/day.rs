// SPDX-License-Identifier: GPL-3.0-or-later

//! Day and night over the land. Only its light: nothing in a match knows of it, and it goes by nothing but the time
//! of the match, so everybody in it sees the same, and a match that waits stays as light as it is.
//!
//! The sun stays where it is, also as the moon: then the coarse picture of the shadows can be used again and again, and
//! no shadow crawls over the land.

use wusel_gpu3d::Light;

use crate::wild::LIGHT;

/// Seconds of a match from one morning to the next.
pub const LONG: f32 = 30.0 * 60.0;
/// The hour at which each match begins.
pub const BEGINS: f32 = 9.0;

/// The colours of an hour.
#[derive(Clone, Copy)]
struct Mood {
    sun: [f32; 3],
    sky: [f32; 3],
    ground: [f32; 3],
    haze: [f32; 3],
}

const DAY: Mood = Mood { sun: LIGHT.sun, sky: LIGHT.sky, ground: LIGHT.ground, haze: LIGHT.haze };
const MORNING: Mood = Mood { sun: [1.0, 0.9, 0.8], sky: [0.25, 0.27, 0.33], ground: [0.11, 0.11, 0.07], haze: [0.66, 0.68, 0.76] };
const EVENING: Mood = Mood { sun: [1.1, 0.9, 0.7], sky: [0.25, 0.25, 0.32], ground: [0.12, 0.11, 0.07], haze: [0.74, 0.6, 0.6] };
/// A full moon that is brighter than any real one: everything can still be told apart, and so can the colours of the players.
const NIGHT: Mood = Mood { sun: [0.4, 0.47, 0.62], sky: [0.18, 0.21, 0.29], ground: [0.06, 0.07, 0.08], haze: [0.09, 0.15, 0.27] };

/// From which hour on it is like that; between two it changes from one to the other.
const HOURS: [(f32, Mood); 8] =
    [(0.0, NIGHT), (4.0, NIGHT), (5.25, MORNING), (6.5, DAY), (19.5, DAY), (20.75, EVENING), (22.0, NIGHT), (24.0, NIGHT)];

/// From 0 to 24, after so many seconds of a match.
pub fn hour(time: f32) -> f32 {
    (BEGINS + time.rem_euclid(LONG) / LONG * 24.0).rem_euclid(24.0)
}

/// The light after so many seconds of a match.
pub fn light(time: f32) -> Light {
    at(hour(time))
}

fn at(hour: f32) -> Light {
    let next = HOURS.iter().position(|(from, _)| *from > hour).unwrap_or(HOURS.len() - 1);
    let ((from, old), (to, new)) = (HOURS[next - 1], HOURS[next]);
    let part = ((hour - from) / (to - from)).clamp(0.0, 1.0);
    let part = part * part * (3.0 - 2.0 * part);
    let mix = |old: [f32; 3], new: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| if old[i] == new[i] { old[i] } else { old[i] + (new[i] - old[i]) * part }) };
    Light { sun: mix(old.sun, new.sun), sky: mix(old.sky, new.sky), ground: mix(old.ground, new.ground), haze: mix(old.haze, new.haze), ..LIGHT }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What level ground gets.
    fn level(light: &Light) -> [f32; 3] {
        let [x, y, z] = light.to;
        let high = y / (x * x + y * y + z * z).sqrt();
        std::array::from_fn(|i| light.sun[i] * high + light.sky[i])
    }

    #[test]
    fn a_match_begins_by_day() {
        for time in [0.0, 300.0, LONG, LONG * 20.0 + 60.0] {
            assert_eq!(light(time), LIGHT, "{time}");
        }
        assert_eq!(hour(0.0), BEGINS);
        assert!((hour(LONG / 2.0) - 21.0).abs() < 0.01 && hour(LONG * 0.75) < 4.0);
    }

    #[test]
    fn one_can_play_at_night() {
        let day = level(&LIGHT);
        for step in 0..240 {
            let hour = step as f32 / 10.0;
            let light = at(hour);
            let here = level(&light);
            for i in 0..3 {
                assert!(here[i] > day[i] * 0.38, "{hour}: {here:?}");
            }
            // (never so blue or so red that one takes one player for another)
            let [least, most] = [f32::min as fn(f32, f32) -> f32, f32::max].map(|of| here.into_iter().reduce(of).unwrap());
            assert!(most < least * 1.7, "{hour}: {here:?}");
            // What the renderer would have to make anew
            assert_eq!((light.to, light.vivid, light.reach), (LIGHT.to, LIGHT.vivid, LIGHT.reach));
        }
        assert!(level(&at(1.0))[1] < day[1] * 0.6, "it is a night");
    }

    /// Nobody sees a step between two pictures.
    #[test]
    fn it_changes_slowly() {
        let mut before = light(0.0);
        for second in 1..=LONG as u32 {
            let now = light(second as f32);
            for (a, b) in [(before.sun, now.sun), (before.sky, now.sky), (before.haze, now.haze)] {
                assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.015), "{second}");
            }
            before = now;
        }
    }
}
