// SPDX-License-Identifier: GPL-3.0-or-later

//! What is heard where: views of a world, distance, and left and right.

/// Part of a world that somebody looks at. Several people may share a screen; each has a
/// view of their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The world's number, see [`Speaker::world`](crate::speaker::Speaker::world).
    pub world: u32,
    /// Middle and size of what is seen, in the world's land pixels.
    pub centre: [f32; 2],
    pub size: [f32; 2],
    /// 0 to 1.
    pub volume: f32,
    /// Where on the screen the view begins and ends, 0 left to 1 right.
    pub screen: [f32; 2],
    pub nature: Nature,
}

/// What of the landscape is seen: for birds, the sea and so on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Nature {
    /// Points of the map in the view, and the grown trees and beehives on them.
    pub points: u32,
    pub trees: u32,
    pub hives: u32,
    /// Parts of the points, 0 to 1.
    pub water: f32,
    pub desert: f32,
    pub mountain: f32,
    pub river: f32,
}

impl View {
    /// A view that fills the screen, with nothing in it that makes a noise.
    pub fn new(world: u32, centre: [f32; 2], size: [f32; 2]) -> Self {
        let nature = Nature::default();
        Self { world, centre, size, volume: 1.0, screen: [0.0, 1.0], nature }
    }
}

/// How a game's sounds fade with the distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hearing {
    /// Full loudness up to this part of the way from the middle of the view to its edge,
    pub full: f32,
    /// silence this far behind the edge, in land pixels.
    pub beyond: f32,
    /// Views wider than this are quieter: one is far away. 0: no matter.
    pub near: f32,
    /// How far sounds move to the left and right, 0 to 1.
    pub stereo: f32,
}

/// Loudness, and place from left (0) to right (1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    pub gain: f32,
    pub pan: f32,
}

/// The shortest way from `a` to `b` in a world that goes on at its edges after `size`
/// (0: it does not).
fn way(a: f32, b: f32, size: f32) -> f32 {
    let d = b - a;
    if size > 0.0 { d - size * (d / size).round() } else { d }
}

impl Hearing {
    /// How one view hears a sound at `at`.
    pub fn of(&self, view: &View, at: [f32; 2], world: [f32; 2]) -> Heard {
        let mut gain = view.volume.clamp(0.0, 1.0);
        let mut side = 0.0;
        for i in 0..2 {
            let half = (view.size[i] / 2.0).max(1.0);
            let d = way(view.centre[i], at[i], world[i]);
            let (full, silent) = (half * self.full, half + self.beyond);
            gain *= if d.abs() <= full {
                1.0
            } else {
                ((silent - d.abs()) / (silent - full).max(1.0)).clamp(0.0, 1.0)
            };
            if i == 0 {
                side = (d / half).clamp(-1.0, 1.0);
            }
        }
        if self.near > 0.0 {
            gain *= (self.near / view.size[0].max(1.0)).min(1.0);
        }
        Heard { gain, pan: self.pan(view, side) }
    }

    /// Where a place in the view (-1 left to 1 right) is heard.
    pub fn pan(&self, view: &View, side: f32) -> f32 {
        let [from, to] = view.screen;
        let screen = from + (to - from) * (side + 1.0) / 2.0;
        (0.5 + (screen - 0.5) * self.stereo).clamp(0.0, 1.0)
    }

    /// The loudest of all views of a world; `None` if none hears it.
    pub fn best(&self, views: &[View], world: u32, size: [f32; 2], at: [f32; 2]) -> Option<Heard> {
        let views = views.iter().filter(|v| v.world == world);
        let heard = views.map(|v| self.of(v, at, size)).filter(|h| h.gain > 0.0);
        heard.max_by(|a, b| a.gain.total_cmp(&b.gain))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: Hearing = Hearing { full: 0.5, beyond: 0.0, near: 800.0, stereo: 1.0 };

    #[test]
    fn distance_and_sides() {
        let v = View::new(1, [1000.0, 1000.0], [800.0, 600.0]);
        let at = |x: f32, y: f32| EAR.of(&v, [x, y], [0.0; 2]);
        assert_eq!(at(1000.0, 1000.0), Heard { gain: 1.0, pan: 0.5 });
        assert_eq!(at(1200.0, 1000.0), Heard { gain: 1.0, pan: 0.75 });
        assert_eq!(at(700.0, 1000.0).gain, 0.5);
        assert_eq!(at(700.0, 775.0).gain, 0.25);
        assert_eq!(at(1000.0, 1300.0).gain, 0.0);
        assert_eq!(at(5000.0, 1000.0), Heard { gain: 0.0, pan: 1.0 });
        // from twice as far away
        let far = View { size: [1600.0, 1200.0], ..v };
        assert_eq!(EAR.of(&far, [1000.0, 1000.0], [0.0; 2]).gain, 0.5);
        // over the edge of the world
        let round = View { centre: [10.0, 10.0], ..v };
        assert_eq!(EAR.of(&round, [1990.0, 1500.0], [2000.0, 1500.0]).gain, 1.0);
        assert!(EAR.of(&round, [1990.0, 1500.0], [2000.0, 1500.0]).pan < 0.5);
    }

    #[test]
    fn the_loudest_view_counts() {
        let left = View { screen: [0.0, 0.5], ..View::new(1, [0.0, 0.0], [400.0, 400.0]) };
        let right = View { screen: [0.5, 1.0], ..View::new(1, [300.0, 0.0], [400.0, 400.0]) };
        let other = View::new(2, [150.0, 0.0], [400.0, 400.0]);
        let views = [left, right, other];
        let h = EAR.best(&views, 1, [0.0; 2], [20.0, 0.0]).unwrap();
        assert!(h.gain == 1.0 && h.pan < 0.5);
        let h = EAR.best(&views, 1, [0.0; 2], [310.0, 0.0]).unwrap();
        assert!(h.gain == 1.0 && h.pan > 0.7);
        assert_eq!(EAR.best(&views, 1, [0.0; 2], [900.0, 0.0]), None);
        assert_eq!(EAR.best(&views, 3, [0.0; 2], [0.0, 0.0]), None);
        let muted = [View { volume: 0.0, ..left }];
        assert_eq!(EAR.best(&muted, 1, [0.0; 2], [0.0, 0.0]), None);
    }
}
