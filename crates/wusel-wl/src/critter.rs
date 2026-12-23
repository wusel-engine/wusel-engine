// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Animals: they roam about, eat plants and each other, have young ones and
//! die, the sooner the more of them live together.

use crate::arena::Id;
use crate::bob::{Force, Signal, Task};
use crate::immovable::animation;
use crate::state::State;
use wusel_formats_wl::model::CritterId;

const MEAL: u32 = 2500;
const ADULT: u32 = 5 * 60_000;
const YOUNGEST: u32 = 20 * 60_000;
const OLDEST: u32 = 10 * 60 * 60_000;

/// The part of a wide bell curve, in millionths, left of `s`.
fn left_of(s: i32) -> u64 {
    const TABLE: [u32; 8] = [500_000, 750_000, 852_416, 897_584, 922_021, 937_167, 947_432, 954_833];
    let far = s.unsigned_abs();
    let part = TABLE.get(far as usize).copied().unwrap_or_else(|| 1_000_000 - 318_310 / far);
    u64::from(if s < 0 { 1_000_000 - part } else { part })
}

/// The chance, in millionths, of a hunt with so much more strength; `most` is
/// where it is certain.
fn success(more: i32, most: i32) -> u64 {
    if more <= -most {
        return 0;
    }
    if more >= most {
        return 1_000_000;
    }
    let steps = (-most..more).map(|s| (left_of(s) + left_of(s + 1)) / 2);
    (steps.sum::<u64>() / most as u64).min(1_000_000)
}

impl State {
    pub(crate) fn do_roam(&mut self, id: Id, rested: bool) {
        if self.bob(id).signal != Signal::None {
            return self.done(id);
        }
        let data = self.data.clone();
        let kind = self.as_critter(id).expect("an animal").kind;
        let me = &data.critters[kind.index()];
        let at = self.bob(id).at;
        let kind_of = |s: &State, b: Id| s.as_critter(b).map(|c| c.kind);
        let count = |s: &State, radius: u32, fits: &dyn Fn(CritterId) -> bool| s.bobs(at, radius).filter(|b| kind_of(s, *b).is_some_and(fits)).count() as u32;
        let same = |k: CritterId| k == kind;
        let mut idle = (1000, 2000);
        if rested {
            *self.top(id) = Task::Roam { rested: false };
            // farther when it is crowded
            let mut far = 24;
            if count(self, 2, &same) > 4 {
                far += 3 * count(self, 5, &same);
            }
            far += 4 * count(self, 3, &|k| {
                let other = &data.critters[k.index()];
                other.carnivore == me.carnivore && other.herbivore.is_empty() == me.herbivore.is_empty()
            });
            if !me.carnivore {
                far += 6 * count(self, 4, &|k| data.critters[k.index()].carnivore);
            }
            for far in (1..=far / 12).rev() {
                let p = self.random_place(at, far);
                if self.walk_to(id, p, far as i32, Force::No, None) {
                    return;
                }
            }
            idle = (1, 1000);
        }
        *self.top(id) = Task::Roam { rested: true };
        let age = self.time - self.bob(id).born;
        let rate = me.reproduction_rate;
        {
            let near = u64::from(count(self, 2, &|_| true));
            let crowd = near * near * u64::from(count(self, 7, &same));
            let span = u64::from(OLDEST - YOUNGEST);
            let sooner = u64::from(rate * rate).saturating_mul(age.into()).saturating_mul(crowd) / 10_000_000;
            let later = u64::from(rate).saturating_mul(age.into()).saturating_mul(crowd) / (span * span / u64::from(YOUNGEST));
            if u64::from(self.rand(YOUNGEST)) < sooner + later {
                return self.destroy_soon(id);
            }
        }
        // what there is to eat
        let plant = self.ground[at].standing.map(|s| s.id).filter(|s| self.as_immovable(*s).is_some() && me.herbivore.iter().any(|a| self.has_attribute(*s, *a)));
        let here: Vec<(Id, CritterId)> = self.ground[at].bobs.iter().filter_map(|b| Some((*b, kind_of(self, *b)?))).collect();
        let others = || here.iter().filter(|b| b.0 != id);
        let mates = others().filter(|b| b.1 == kind).count() as u32;
        let grazers = others().any(|b| !data.critters[b.1.index()].herbivore.is_empty());
        let mut food: Vec<Option<(Id, CritterId)>> = Vec::new();
        if me.carnivore {
            food.extend(others().filter(|b| b.1 != kind && (!data.critters[b.1.index()].carnivore || !grazers)).map(|b| Some(*b)));
        }
        food.extend(plant.map(|_| None));
        while !food.is_empty() {
            let i = self.rand(food.len() as u32) as usize;
            if self.rand(100) < me.appetite {
                let eats = match food[i] {
                    None => {
                        self.delay_growth(plant.expect("a plant"), me.size * 2000);
                        true
                    }
                    Some((prey, k)) => {
                        let (mut strong, mut weak) = (0, 0);
                        if data.critters[k.index()].carnivore {
                            (strong, weak) = (me.size as i32, data.critters[k.index()].size as i32);
                        } else {
                            // packs hunt, herds stand together
                            for (b, k) in &here {
                                let c = &data.critters[k.index()];
                                if *b != id && (*b == prey || !c.herbivore.is_empty()) {
                                    weak += c.size as i32;
                                } else if c.carnivore {
                                    strong += c.size as i32;
                                }
                            }
                        }
                        let most = weak * weak;
                        let chance = success(strong - weak, most);
                        let wins = u64::from(self.rand(most.max(1) as u32)) * 1_000_000 < chance * most as u64;
                        if wins {
                            self.remove(prey);
                        }
                        wins
                    }
                };
                if eats {
                    return self.wait_there(id, animation(&me.object, "eating"), MEAL as i32);
                }
            }
            food.swap_remove(i);
        }
        if age > ADULT && self.rand(100) < mates * rate {
            let crowd = (3 * count(self, 2, &same) + 2 * count(self, 5, &same) + count(self, 9, &same)) / 3;
            let full = u64::from(rate * rate);
            let luck = u64::from(self.rand(rate * rate));
            if luck << crowd.saturating_sub(mates + 1).min(40) < full * u64::from(crowd) {
                self.create_critter(at, kind);
            }
        }
        let time = idle.0 + self.rand(idle.1);
        self.wait_idle(id, time as i32);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hunts() {
        let exact = |s: i32, n: i32| {
            let (s, n, pi) = (f64::from(s), f64::from(n), std::f64::consts::PI);
            if s >= n {
                return 1.0;
            }
            -((s * s + 1.0).ln() - 2.0 * s * s.atan() - pi * s - (n * n + 1.0).ln() + n * (2.0 * n.atan() - pi)) / (2.0 * n * pi)
        };
        for n in 1..400 {
            for s in -n + 1..=n {
                let (a, b) = (super::success(s, n) as f64 / 1e6, exact(s, n));
                assert!((a - b).abs() < 0.02, "{s} of {n}: {a} instead of {b}");
            }
        }
        assert_eq!(super::success(-4, 4), 0);
    }
}
