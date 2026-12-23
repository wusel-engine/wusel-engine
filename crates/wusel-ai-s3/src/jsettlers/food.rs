// SPDX-License-Identifier: GPL-3.0-or-later

//! What the miners eat.
//!
//! The plan counts on miners who eat whatever there is, as in the original: it has many
//! fishers and bakers and one slaughterhouse, and that one late. With other numbers a mine may
//! get only its favourite food, and then the iron mines starve while bread lies around.

use super::{Mind, Scene};
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::kinds::BuildingKind::{CoalMine, IronMine};
use wusel_s3::kinds::Good;

/// As much as the original gives to everybody.
const SHARE: u32 = 100;

impl Mind {
    /// Gives coal and iron mines some of every food if they would get none of it.
    pub(super) fn share_food(&self, s: &Scene, commands: &mut Vec<Command>) {
        let c = s.census;
        let Some(partition) = s.v.reader().partition(c.base).filter(|_| self.fixes.quick_start) else { return };
        for good in [Good::Fish, Good::Bread, Good::Meat] {
            let Some(shares) = partition.settings.distribution(good) else { continue };
            let eats = |mine| data::users_of(s.v.people(), good).any(|kind| kind == mine);
            for building in [CoalMine, IronMine].into_iter().filter(|&mine| eats(mine) && shares.get(mine) == 0) {
                commands.push(Command::SetShare { at: c.center, good, building, share: SHARE });
            }
        }
    }
}
