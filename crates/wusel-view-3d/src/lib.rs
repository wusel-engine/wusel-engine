// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows a world of any of the games in 3D: its ground painted as in The Settlers IV, read from the player's
//! own copy, with free models of woods and rocks.
//!
//! Houses, people and wares come from a [`set::Set`], and only it knows from where; there may be several.
//! Everybody else speaks of them in the words of [`terms`].

pub mod air;
pub mod cast;
pub mod day;
pub mod detail;
pub mod free;
pub mod gait;
mod hand;
pub mod houses;
pub mod drawn;
pub mod fourth;
mod many;
pub mod maps;
pub mod pick;
pub mod pose;
pub mod second;
pub mod set;
pub mod sizes;
pub mod stage;
pub mod stock;
pub mod terms;
pub mod third;
pub mod view;
pub mod wild;

use wusel_land::Land;

/// What one walks on.
#[derive(Clone, Copy)]
pub struct Ground<'a>(pub &'a Land);

impl Ground<'_> {
    /// Height for somebody who stands there or floats.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.0.surface(x, z)
    }

    /// About the same, for much less work: how high the node next to it is.
    pub fn about(&self, x: f32, z: f32) -> f32 {
        let [column, row] = self.0.shape.grid(x, z);
        self.0.raised((column.round() as i32, row.round() as i32))
    }

    /// How far along a ray one comes to the ground or to water, unless that is further than `far`. `way`
    /// has a length of 1; nothing there is higher than `top`.
    pub fn hit(&self, from: [f32; 3], way: [f32; 3], top: f32, far: f32) -> Option<f32> {
        /// No ground is steeper than that, in height for each step to the side
        const STEEP: f32 = 2.5;
        let above = |t: f32| {
            let [x, y, z] = std::array::from_fn(|i| from[i] + way[i] * t);
            y - self.height(x, z)
        };
        let aside = way[0].hypot(way[2]).max(1e-3);
        // (from as far up as there could be anything)
        let mut before = if from[1] <= top { 0.0 } else { (from[1] - top) / -way[1].min(-1e-6) };
        let mut over = above(before);
        if over < 0.0 {
            return (before > 0.0 && before < far).then_some(before);
        }
        let step = self.0.shape.field / 4.0;
        loop {
            if before > far || way[1] >= 0.0 && from[1] + way[1] * before > top {
                return None;
            }
            // No further than where it could be
            let next = before + step.max(over / (STEEP + (-way[1] / aside).max(0.0))) / aside;
            over = above(next);
            if over > 0.0 {
                before = next;
                continue;
            }
            let (mut near, mut deep) = (before, next);
            for _ in 0..16 {
                let middle = (near + deep) / 2.0;
                if above(middle) > 0.0 { near = middle } else { deep = middle }
            }
            return (deep <= far).then_some(deep);
        }
    }

    /// How high the ground up to `reach` away from a place is: calmer than the height of a single one.
    pub fn mean(&self, x: f32, z: f32, reach: f32) -> f32 {
        let steps = || (-4..=4).map(|n| n as f32 * reach / 4.0);
        steps().flat_map(|a| steps().map(move |b| (a, b))).map(|(a, b)| self.height(x + a, z + b)).sum::<f32>() / 81.0
    }
}
