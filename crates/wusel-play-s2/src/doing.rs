// SPDX-License-Identifier: GPL-3.0-or-later

//! The time of a picture, and which picture belongs to what somebody does. The
//! rules say who does what and since when: `State::figure_look` and
//! `State::building_look`.

use wusel_s2::State;
pub use wusel_s2::appearance::{Act, BuildingLook, Doing, FigureLook};
use wusel_s2::event::Timer;
use wusel_view_s2::look::{Progress, Work};

/// The picture of an act; `side` tells where a builder stands. Nothing: he only
/// stands there.
pub fn work(act: Act, side: i8) -> Option<Work> {
    Some(match act {
        Act::Chop => Work::Chop,
        Act::Quarry => Work::Quarry,
        Act::Plant | Act::PlantVine => Work::Plant,
        Act::Sow => Work::Sow,
        Act::Harvest | Act::PickGrapes => Work::Harvest,
        Act::BuildPile | Act::UncoverPile | Act::TakeCoal | Act::Level => Work::Level,
        Act::Fish { caught } => Work::Fish { caught },
        Act::Shoot => Work::Shoot,
        Act::Gut | Act::Skin => Work::Gut,
        Act::Dig => Work::Dig,
        Act::Cheer => Work::Cheer,
        Act::Hammer => Work::Build { side },
        Act::BuildShip => Work::BuildShip,
        Act::Aim | Act::Craft => return None,
    })
}

/// The time of a picture: a game frame, and how much of the next one is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub frame: u32,
    /// 0 to 1.
    pub part: f32,
}

/// Milliseconds of a game frame.
pub const FRAME: u32 = wusel_s2::data::FRAME_MS;

impl Now {
    pub fn new(state: &State, part: f32) -> Self {
        Self { frame: state.now(), part: part.clamp(0.0, 1.0) }
    }

    pub fn ms(self) -> u32 {
        self.frame.wrapping_mul(FRAME).wrapping_add(self.within())
    }

    fn within(self) -> u32 {
        (self.part * FRAME as f32) as u32
    }

    /// How far something has got that began in frame `since`, in milliseconds.
    pub fn progress(self, since: u32, length: u32) -> Progress {
        let done = self.frame.saturating_sub(since).saturating_mul(FRAME).saturating_add(self.within());
        let length = length.max(1).saturating_mul(FRAME);
        Progress::new(done.min(length), length)
    }

    pub fn timer(self, timer: Option<Timer>) -> Progress {
        timer.map_or(Progress::new(0, 1), |t| self.progress(t.start, t.length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_runs_smoothly_from_frame_to_frame() {
        let mut last = 0.0;
        for frame in 100..120 {
            for part in [0.0, 0.25, 0.5, 0.99] {
                let done = Now { frame, part }.progress(100, 20).fraction();
                assert!(done >= last && done <= 1.0);
                last = done;
            }
        }
        assert!(last > 0.99);
        assert_eq!(Now { frame: 100, part: 1.0 }.progress(100, 20).done, 50);
        assert_eq!(Now { frame: 5, part: 0.0 }.progress(9, 20).done, 0);
    }

    #[test]
    fn every_act_that_is_seen_has_a_picture() {
        #[rustfmt::skip]
        let all = [
            Act::Chop, Act::Quarry, Act::Plant, Act::Sow, Act::Harvest, Act::PlantVine,
            Act::PickGrapes, Act::BuildPile, Act::UncoverPile, Act::TakeCoal,
            Act::Fish { caught: false }, Act::Fish { caught: true }, Act::Aim, Act::Shoot,
            Act::Gut, Act::Skin, Act::Dig, Act::Cheer, Act::Level, Act::Hammer, Act::Craft,
        ];
        for act in all {
            assert_eq!(work(act, 0).is_none(), matches!(act, Act::Aim | Act::Craft), "{act:?}");
        }
    }
}
