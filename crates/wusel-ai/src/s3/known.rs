// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player who does not see everything has found out.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wusel_s3::fog::View;
use wusel_s3::geo::{Pos, rings};
use wusel_s3::kinds::Resource;
use wusel_s3::objects::Object;
use wusel_s3::state::State;

/// Signs of geologists last some minutes only; this remembers them, where a fisher has found
/// nothing any more, and how many enemies there were.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Known {
    ore: BTreeMap<Pos, (Resource, u8)>,
    fished_out: BTreeSet<Pos>,
    /// By player, in hundredths.
    soldiers: Vec<u32>,
}

impl Known {
    /// Looks at all signs and soldiers the player sees. To be called every now and then, about
    /// every ten seconds: what was seen of soldiers is slowly forgotten.
    pub fn look(&mut self, state: &State, me: u8) {
        let Some(r) = state.read() else { return };
        for (tile, object) in state.objects.things.iter() {
            if let Object::Sign { resource, amount } = *object {
                let p = r.place(tile);
                if r.view(me, p) != View::Unknown {
                    self.ore.insert(p, (resource, amount));
                }
            }
        }
        let mut seen = vec![0; state.players.len()];
        for m in r.enemy_soldiers(me).filter(|m| r.view(me, m.pos) == View::Visible) {
            seen[usize::from(m.player)] += 1;
        }
        self.soldiers.resize(seen.len(), 0);
        for (old, now) in self.soldiers.iter_mut().zip(seen) {
            // half of them after six minutes
            *old = (now * 100).max(*old / 100 * 98 + *old % 100 * 98 / 100);
        }
    }

    pub fn ore(&self, p: Pos) -> Option<(Resource, u8)> {
        self.ore.get(&p).copied()
    }

    pub fn soldiers(&self, player: u8) -> u32 {
        self.soldiers.get(usize::from(player)).map_or(0, |n| n.div_ceil(100))
    }

    pub fn is_fished_out(&self, p: Pos) -> bool {
        self.fished_out.contains(&p)
    }

    /// A fisher at this place finds nothing up to so far away.
    pub fn fished_out(&mut self, center: Pos, radius: i32) {
        self.fished_out.extend(rings(center, 0, radius));
    }

    /// A mine at this place is empty.
    pub fn mined_out(&mut self, tiles: impl Iterator<Item = Pos>, resource: Resource) {
        for p in tiles {
            if let Some(ore) = self.ore.get_mut(&p).filter(|o| o.0 == resource) {
                *ore = (Resource::Nothing, 0);
            }
        }
    }
}
