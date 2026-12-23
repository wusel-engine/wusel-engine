// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses, their sites, and what moves on them: smoke, sails, lifts, pigs, the flags that tell
//! how many knights are inside.

use super::{PICTURE, S1Look, id, put, running, same};
use crate::look::*;
use wusel_formats_s1::content::{
    self as first, BOAT_PLACE, Building, CORNER_STONE, Good, MILL_PICTURES, MINE_BASKET_PLACE,
    SITE_CROSS, effect,
};

/// Our own places for the pigs in their yard.
const PIGS: [[f32; 2]; 8] = [
    [2.0, 2.0],
    [-11.0, 5.0],
    [13.0, 6.0],
    [-2.0, 9.0],
    [20.0, 1.0],
    [-19.0, 0.0],
    [8.0, 12.0],
    [-12.0, 12.0],
];

/// Our own places for flames, from the middle outwards.
const FLAMES: [[f32; 2]; 9] = [
    [0.0, 0.0],
    [-9.0, -4.0],
    [10.0, -5.0],
    [2.0, -13.0],
    [-14.0, 3.0],
    [15.0, 4.0],
    [-6.0, -20.0],
    [9.0, -19.0],
    [1.0, 6.0],
];

impl S1Look {
    pub(super) fn draw_building(
        &self,
        what: &BuildingInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let kind = same::building(what.kind)?;
        match what.stage {
            Stage::Levelling => out.push(id(SITE_CROSS)),
            Stage::Construction { boards, stones, frame, walls } => {
                out.push(id(CORNER_STONE));
                for i in (0..stones.min(8)).rev().map(f32::from) {
                    out.push(id(Good::Stone.picture())).at(10.0 - 3.0 * i, -8.0 + i);
                }
                for i in (0..boards.min(8)).rev().map(f32::from) {
                    out.push(id(Good::Plank.picture())).at(12.0 - 3.0 * i, -6.0 + i);
                }
                let mut part = |entry: usize, percent: u8| {
                    let visible = percent as f32 / 100.0;
                    if percent > 0 {
                        out.shadow(id(first::shadow(entry))).visible(visible);
                        out.push(id(entry)).visible(visible);
                    }
                };
                if let Some(scaffold) = kind.scaffold() {
                    part(scaffold, frame);
                }
                part(kind.picture(), walls);
                return Some(());
            }
            Stage::Finished | Stage::Tent => return self.finished(kind, what, at, out),
        };
        Some(())
    }

    fn finished(
        &self,
        kind: Building,
        what: &BuildingInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let works = what.work.is_some();
        let entry = match kind {
            Building::Mill if works => {
                MILL_PICTURES[at.frame(4, 4 * 2 * PICTURE, at.x as u32) as usize]
            }
            _ => kind.picture(),
        };
        let is_mine = matches!(
            kind,
            Building::StoneMine | Building::CoalMine | Building::IronMine | Building::GoldMine
        );
        if is_mine && let Some(work) = what.work {
            // Down and up again, behind the house.
            let deep = (work.fraction() * 2.0 - 1.0).abs();
            let (x, y) = MINE_BASKET_PLACE;
            let y = y as f32 + 22.0 * (1.0 - deep);
            out.push(id(effect::MINE_ROPE)).at(x as f32, MINE_BASKET_PLACE.1 as f32);
            out.push(id(effect::MINE_BASKET)).at(x as f32, y);
        }
        put(out, entry, [0.0; 2]);
        if works && let Some(smoke) = kind.smoke() {
            let picture = smoke.first + running(at, 8, at.x as u32 * 5);
            out.push(id(picture)).at(smoke.x as f32, smoke.y as f32);
        }
        match kind {
            Building::PigFarm => {
                let pigs = (what.productivity as usize * 8).div_ceil(100).min(8);
                for (i, [x, y]) in PIGS.into_iter().take(pigs).enumerate() {
                    // Most of the time they stand.
                    let step = at.time / PICTURE / 4 + i as u32 * 7 + at.x as u32;
                    let picture = if step % 16 < 6 { step % 4 } else { 0 } + (i as u32 % 3) * 4;
                    out.push(id(effect::PIG + picture as usize)).at(x, y);
                }
            }
            Building::BoatBuilder => {
                if let Some(work) = what.work {
                    let (x, y) = BOAT_PLACE;
                    let stage = work.step(8) as usize;
                    out.push(id(effect::BOAT + stage)).at(x as f32, y as f32);
                }
            }
            Building::Hut | Building::Tower | Building::Fortress if what.soldiers > 0 => {
                let threat = match what.border {
                    None | Some(BorderDistance::Far) => 0,
                    Some(BorderDistance::Middle) => 1,
                    Some(BorderDistance::Near | BorderDistance::Harbor) => 3,
                };
                let mut flag = |x: f32, y: f32, ahead: u32| {
                    let picture = effect::GARRISON_FLAG + threat * 4 + running(at, 4, ahead);
                    out.push(id(picture)).at(x, y);
                };
                // The more knights, the higher.
                let n = what.soldiers as f32;
                match kind {
                    Building::Hut => flag(-14.0, 2.0 - 2.0 * n, 0),
                    Building::Tower => flag(13.0, -18.0 - n, 0),
                    _ => {
                        flag(-12.0, -21.0 - (n / 2.0).floor(), 0);
                        flag(22.0, -34.0 - ((n + 1.0) / 2.0).floor(), 2);
                    }
                }
            }
            _ => {}
        }
        Some(())
    }

    pub(super) fn draw_fire(&self, what: &FireInfo, at: Moment, out: &mut Parts) {
        let part = what.progress.fraction();
        let count = if what.large { 9 } else { 5 };
        // It grows quickly and dies slowly.
        let burning = ((part / 0.1).min((1.0 - part) / 0.5).min(1.0) * count as f32).ceil();
        let order = |a: &[f32; 2], b: &[f32; 2]| a[1].total_cmp(&b[1]);
        let mut flames: Vec<_> = FLAMES[..count.min(burning.max(0.0) as usize)].to_vec();
        flames.sort_by(order);
        for (i, [x, y]) in flames.into_iter().enumerate() {
            let first = match part {
                0.08..0.6 => effect::LARGE_FLAME,
                _ => effect::SMALL_FLAME,
            };
            out.push(id(first + running(at, 8, i as u32 * 3))).at(x, y);
        }
    }
}
