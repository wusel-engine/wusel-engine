// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own figures among the people of Settlers IV, and of Settlers III.

use super::pictures::{Picture, own_figure};
use crate::equals::{Tribe, people_s4};
use wusel_drawings::pack::there;
use wusel_drawings::people::{self, Job, Move, Person};

/// Pictures one after the other: a movement seen from one side.
#[derive(Clone, Copy)]
pub struct Strip {
    pub first: Picture,
    pub count: u32,
}

impl Strip {
    pub fn frame(self, frame: u32) -> Picture {
        Picture { number: self.first.number + frame.min(self.count - 1), ..self.first }
    }

    /// `part`: how far the movement is, from 0 to 1.
    pub fn part(self, part: f32) -> Picture {
        self.frame((part * self.count as f32) as u32)
    }
}

#[derive(Clone, Copy)]
pub struct Figure {
    /// Its number in [`people::all`].
    number: u32,
    person: &'static Person,
}

impl Figure {
    pub fn of(job: Job, tribe: Tribe) -> Option<Self> {
        Self::among(people_s4(tribe), job)
    }

    pub fn among(people: people::Tribe, job: Job) -> Option<Self> {
        let is_it = |p: &&Person| p.job == job && p.tribe == people;
        let (number, person) = (0..).zip(people::all()).find(|(_, p)| is_it(p))?;
        Some(Self { number, person })
    }

    /// `direction`: from the east, clockwise. `None` also while the pictures are missing.
    pub fn strip(&self, what: Move, direction: u32) -> Option<Strip> {
        let act = self.person.acts.iter().position(|a| a.what == what).filter(|_| there())?;
        let count = self.person.acts[act].frames() as u32;
        Some(Strip { first: own_figure(self.number, act, direction, 0), count })
    }
}
