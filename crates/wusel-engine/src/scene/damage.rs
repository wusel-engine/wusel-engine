// SPDX-License-Identifier: GPL-3.0-or-later

//! Smoke over damaged houses of Settlers IV: over towers and castles as in the original, over
//! every other house with the option `house_damage`.

use std::collections::HashMap;
use std::path::Path;

use wusel_formats::exe::{Pe, Puff, TowerSmoke};
use wusel_game::entity::{Entity, Id, Kind};
use wusel_game::game::Game;
use wusel_game::military::bt;

use super::{Draw, Gpu};
use crate::objects::{Sets, SpriteCache};

/// How many smokes there can be over one house.
const MOST: usize = 5;
/// With so many smokes, one more comes below the first part of the health (in percent), and one
/// goes from the second on.
const LIMITS: [(i32, i32); MOST + 1] = [(80, 100), (65, 100), (50, 80), (35, 65), (20, 50), (0, 35)];
/// All of them move in step with this one.
const LEAD: usize = 79;
/// Over houses for which the original has no places: the effect, and where over the picture of the
/// house, in parts of its width and height.
const OWN: [(u8, [f32; 2]); MOST] = [(79, [0.6, 0.4]), (79, [0.35, 0.55]), (80, [0.7, 0.6]), (80, [0.45, 0.3]), (81, [0.5, 0.5])];

#[derive(Default)]
pub struct Damage {
    towers: Option<Box<TowerSmoke>>,
    /// How many smokes are over which house.
    smokes: HashMap<Id, usize>,
}

/// How many smokes there are, when there were `n` of them.
fn smokes(mut n: usize, (now, all): (i32, i32)) -> usize {
    if now >= all {
        return 0;
    }
    while n < MOST && 100 * now < LIMITS[n].0 * all {
        n += 1;
    }
    while n > 0 && 100 * now >= LIMITS[n].1 * all {
        n -= 1;
    }
    n
}

impl Damage {
    pub fn load(data: &Path) -> Self {
        let exe = wusel_formats::install::exe_path(data).and_then(|p| std::fs::read(p).ok());
        let towers = exe.and_then(|exe| Pe::parse(&exe).ok()?.tower_smoke()).map(Box::new);
        Self { towers, smokes: HashMap::new() }
    }

    /// Forgets the houses that are gone.
    pub fn tidy(&mut self, g: &Game) {
        self.smokes.retain(|&id, _| g.entities.get(id).is_some_and(|e| e.alive));
    }

    /// The smoke over the house `e`, whose own pictures are `out[from..]`. `original`: it looks as
    /// in Settlers IV, so the original's places fit.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, (sprites, sets, gpu): (&mut SpriteCache, &mut Sets, &Gpu), g: &Game, e: &Entity, at: [f32; 2], order: (u32, u32), original: bool, from: usize, out: &mut Vec<Draw>) {
        let Kind::Building(b) = &e.kind else { return };
        let tower = bt::is_tower(b.btype);
        if !tower && !crate::table::house_damage() {
            return;
        }
        let Some(health) = g.house_health(e.id) else { return };
        let n = smokes(self.smokes.get(&e.id).copied().unwrap_or(0), health);
        if n == 0 {
            self.smokes.remove(&e.id);
            return;
        }
        self.smokes.insert(e.id, n);
        let known = self.towers.as_ref().filter(|_| tower && original);
        let known = known.and_then(|t| t.get(usize::from(e.tribe))).map(|t| t[usize::from(b.btype - bt::SMALL_TOWER)]);
        let known = known.filter(|puffs| puffs[0].effect != 0);
        let puffs = known.or_else(|| {
            let body = out[from..].iter().max_by(|a, b| area(a).total_cmp(&area(b)))?;
            let (size, corner) = (body.sprite.size, [0, 1].map(|k| body.at[k] + body.sprite.offset[k] - at[k]));
            Some(OWN.map(|(effect, part)| Puff { effect, at: [0, 1].map(|k| (corner[k] + part[k] * size[k]) as i16) }))
        });
        let Some((puffs, gfx)) = puffs.zip(sets.get(6)) else { return };
        let turn = |job: usize| (0..16).find(|&d| gfx.first_frame(job, d).is_some());
        let Some(frames) = turn(LEAD).map(|d| gfx.frame_count(LEAD, d).max(1)) else { return };
        for puff in &puffs[..n] {
            let job = usize::from(puff.effect);
            let image = turn(job).and_then(|d| gfx.frame(job, d, g.tick as usize % frames));
            let sprite = image.and_then(|i| sprites.get(&gpu.device, &gpu.queue, gfx, i, 0));
            let Some(sprite) = sprite else { continue };
            let at = [0, 1].map(|k| at[k] + f32::from(puff.at[k]));
            out.push(Draw { sprite, at, order, fraction: 1.0, tint: [255; 4] });
        }
    }
}

fn area(d: &Draw) -> f32 {
    d.sprite.size[0] * d.sprite.size[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_comes_and_goes_with_the_damage() {
        let mut n = 0;
        let mut at = |percent: i32| {
            n = smokes(n, (percent, 100));
            n
        };
        assert_eq!([100, 80, 79, 65, 64, 49, 34, 19, 1].map(&mut at), [0, 0, 1, 1, 2, 3, 4, 5, 5]);
        // it takes more to get rid of a smoke than it took to get it
        assert_eq!([20, 34, 35, 49, 50, 65, 79, 80, 99, 100].map(&mut at), [5, 5, 4, 4, 3, 2, 2, 1, 1, 0]);
        // one heavy blow
        assert_eq!(at(10), 5);
    }
}
