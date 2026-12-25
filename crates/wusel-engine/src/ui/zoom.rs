//! The zoom of the main view, and where the knob above the small map stands for it.
//!
//! In the original the slider goes from 0 (far away, a step of the map is 14 pixels wide) to 100
//! (near, 72 pixels), and a step of the wheel is the same number of pixels everywhere. With the
//! option `free_zoom` the view goes much further out and nearer. The slider then stands for all of
//! that, the same way for every doubling: else the knob would lie at its left end most of the time.

use crate::landscape::TILE_W;

const FAR: f32 = 14.0;
const NEAR: f32 = 72.0;
/// Pixels a step of the original's wheel makes a step of the map wider.
const NOTCH: f32 = 5.0 * 20000.0 / 65536.0;

/// How far one gets with the free zoom.
const FARTHEST: f32 = 0.05;
const NEAREST: f32 = 8.0;
/// Times as large with a step of the wheel.
const STEP: f32 = 1.15;

/// How far the zoom goes, and how the slider divides that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    Original,
    Free,
}

impl Reach {
    /// What the player has chosen.
    pub fn now() -> Self {
        if crate::options::on("free_zoom") { Self::Free } else { Self::Original }
    }

    /// The zoom at a place of the slider. Where a whole number is as good, it is one: the pictures
    /// are sharp then.
    pub fn of_slider(self, value: i32) -> f32 {
        let whole = (1..=8).map(|z| z as f32).find(|z| self.held(*z) == *z && self.to_slider(*z) == value);
        let part = value.clamp(0, 100) as f32 / 100.0;
        whole.unwrap_or(match self {
            Self::Original => (FAR + (NEAR - FAR) * part) / TILE_W,
            Self::Free => FARTHEST * (NEAREST / FARTHEST).powf(part),
        })
    }

    pub fn to_slider(self, zoom: f32) -> i32 {
        let part = match self {
            Self::Original => (zoom * TILE_W - FAR) / (NEAR - FAR),
            Self::Free => (zoom.max(FARTHEST) / FARTHEST).ln() / (NEAREST / FARTHEST).ln(),
        };
        (part * 100.0).round().clamp(0.0, 100.0) as i32
    }

    /// No further than it goes.
    pub fn held(self, zoom: f32) -> f32 {
        match self {
            Self::Original => zoom.clamp(FAR / TILE_W, NEAR / TILE_W),
            Self::Free => zoom.clamp(FARTHEST, NEAREST),
        }
    }

    /// So many steps of the wheel nearer. `fingers`: they hold two places of the map, which go apart
    /// as they do.
    pub fn stepped(self, zoom: f32, steps: f32, fingers: bool) -> f32 {
        self.held(match self {
            Self::Original if !fingers => zoom + steps * NOTCH / TILE_W,
            _ => zoom * STEP.powf(steps),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Reach::{Free, Original};

    #[test]
    fn there_and_back() {
        assert_eq!([0.05, 1.0, 2.0, 3.0, 8.0].map(|z| Original.to_slider(z)), [0, 17, 59, 100, 100]);
        assert_eq!([17, 59, 100].map(|v| Original.of_slider(v)), [1.0, 2.0, 3.0]);
        assert!((Original.of_slider(0) - 14.0 / 24.0).abs() < 1e-6);
        assert_eq!([0.01, 0.05, 1.0, 2.0, 8.0].map(|z| Free.to_slider(z)), [0, 0, 59, 73, 100]);
        assert_eq!([59, 73, 100].map(|v| Free.of_slider(v)), [1.0, 2.0, 8.0]);
        for reach in [Original, Free] {
            assert!((0..=100).all(|v| reach.to_slider(reach.of_slider(v)) == v), "{reach:?}");
        }
    }

    /// A step of the wheel moves the knob, wherever it stands, and it ends at its ends.
    #[test]
    fn the_wheel_moves_the_knob() {
        for reach in [Original, Free] {
            let mut zoom = reach.of_slider(0);
            let mut places = vec![reach.to_slider(zoom)];
            while places.last() != Some(&100) {
                zoom = reach.stepped(zoom, 1.0, false);
                places.push(reach.to_slider(zoom));
            }
            assert!(places.windows(2).all(|p| p[0] < p[1]), "{reach:?}: {places:?}");
            assert_eq!(reach.stepped(zoom, 5.0, false), reach.of_slider(100));
        }
    }
}
