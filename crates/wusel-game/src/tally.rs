//! What every player has had in the whole match: the numbers of the table
//! that ends it (economy, military, score).

use crate::entity::Kind;
use crate::game::Game;
use crate::ids::good;
use crate::military::{bt, warrior_type, wt};
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ticks between two looks at the size of the land (one game minute).
const MINUTE: u32 = 840;

/// The invisible guard at a tower's door, no person.
const DOOR: u16 = 67;

/// Counted all through the match, what is lost again stays counted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    /// People by kind: those there at the start, those that moved in, and
    /// once more everybody who took up arms.
    pub people: BTreeMap<u16, u32>,
    /// Buildings by kind.
    pub buildings: BTreeMap<u16, u32>,
    /// Goods there at the start, by kind; they count as made.
    pub stock: Vec<u32>,
    /// The largest share of the land so far, in percent.
    pub land: u32,
}

/// One line of the table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub settlers: u32,
    pub buildings: u32,
    /// Percent of the land, at its largest.
    pub land: u32,
    /// Coal, ores and sulfur dug.
    pub mined: u32,
    /// Bread, meat and fish made.
    pub food: u32,
    pub mana: u32,
    pub soldiers: u32,
    /// People of others killed, own people killed.
    pub beaten: u32,
    pub fallen: u32,
    /// Fighting strength abroad and at home, in percent.
    pub offence: u32,
    pub defence: u32,
    pub towers: u32,
    pub score: u32,
}

fn fighter(stype: u16) -> bool {
    (wt::DARK_WORKER..=wt::PRIEST).contains(&warrior_type(stype))
}

/// Coal, iron ore, gold ore, sulfur.
pub const MINED: [u8; 4] = [good::COAL, good::IRONORE, good::GOLDORE, good::SULFUR];
/// Fish, bread, meat.
pub const FOOD: [u8; 3] = [good::FISH, good::BREAD, good::MEAT];
const TOWERS: [u16; 3] = [bt::SMALL_TOWER, bt::BIG_TOWER, bt::CASTLE];

impl Game {
    fn tally(&mut self, player: u8) -> Option<&mut Tally> {
        self.player_mut(player).map(|p| &mut p.tally)
    }

    /// Counts what is on the map, at the start of a match.
    pub(crate) fn begin_tally(&mut self) {
        let fresh = Tally { stock: vec![0; good::COUNT], ..Tally::default() };
        let mut all = vec![fresh; self.players.len()];
        for e in self.entities.iter().filter(|e| e.alive) {
            let Some(t) = all.get_mut(usize::from(e.owner).wrapping_sub(1)) else { continue };
            match &e.kind {
                Kind::Settler(s) if !(DOOR..=crate::dark::MANAKOPTER).contains(&s.stype) => *t.people.entry(s.stype).or_default() += 1,
                Kind::Building(b) if b.site.is_none() => *t.buildings.entry(b.btype).or_default() += 1,
                Kind::Pile(p) => {
                    if let Some(n) = t.stock.get_mut(usize::from(p.good)) {
                        *n += u32::from(p.amount);
                    }
                }
                _ => {}
            }
        }
        for (p, t) in self.players.iter_mut().zip(all) {
            p.tally = t;
        }
        self.tally_land();
    }

    /// Somebody moved in or took up arms.
    pub(crate) fn tally_settler(&mut self, player: u8, stype: u16) {
        if let Some(t) = self.tally(player) {
            *t.people.entry(stype).or_default() += 1;
        }
    }

    /// A building was finished.
    pub(crate) fn tally_building(&mut self, player: u8, btype: u16) {
        if let Some(t) = self.tally(player) {
            *t.buildings.entry(btype).or_default() += 1;
        }
    }

    pub(crate) fn tally_tick(&mut self) {
        if self.tick % MINUTE == 1 {
            self.tally_land();
        }
    }

    fn tally_land(&mut self) {
        let shares = self.land_shares();
        for (p, share) in self.players.iter_mut().zip(shares) {
            p.tally.land = p.tally.land.max(share);
        }
    }

    /// Percent of the land each player holds: open ground of theirs against
    /// all ground that isn't water.
    pub fn land_shares(&self) -> Vec<u32> {
        let mut owned = vec![0u64; self.players.len()];
        let mut land = 0u64;
        let w = &self.world;
        for ((&o, &g), &f) in w.owner.iter().zip(&w.ground).zip(&w.flags) {
            if ground::is_water(g) {
                continue;
            }
            land += 1;
            if f & flag::BLOCKED == 0
                && let Some(n) = owned.get_mut(usize::from(o).wrapping_sub(1))
            {
                *n += 1;
            }
        }
        owned.iter().map(|n| (n * 100 / land.max(1)) as u32).collect()
    }

    /// Goods a player had at the start and made since.
    pub fn had(&self, player: u8, goods: &[u8]) -> u32 {
        let Some(p) = self.players.get(usize::from(player).wrapping_sub(1)) else { return 0 };
        let of = |all: &[u32], g: u8| all.get(usize::from(g)).copied().unwrap_or(0);
        goods.iter().map(|&g| of(&p.tally.stock, g) + of(&p.produced, g)).sum()
    }

    /// The table of the match so far, a line for every player.
    pub fn accounts(&self) -> Vec<Account> {
        let shares = self.land_shares();
        let percent = |s: i32| s.max(0) as u32 * 100 / 256;
        let one = |(i, p): (usize, &crate::game::PlayerState)| {
            let player = i as u8 + 1;
            let t = &p.tally;
            let mil = self.mil.players.get(i);
            // vehicles don't count as beaten
            let vehicles = self.veh.stats.get(i);
            let mut a = Account {
                settlers: t.people.values().sum(),
                buildings: t.buildings.values().sum(),
                land: t.land.max(shares[i]),
                mined: self.had(player, &MINED),
                food: self.had(player, &FOOD),
                mana: p.mana_total,
                soldiers: t.people.iter().filter(|(k, _)| fighter(**k)).map(|(_, n)| n).sum(),
                beaten: mil.map_or(0, |m| m.kills).saturating_sub(vehicles.map_or(0, |v| v.kills.iter().sum())),
                fallen: mil.map_or(0, |m| m.losses).saturating_sub(vehicles.map_or(0, |v| v.losses.iter().sum())),
                offence: percent(self.offence(player)),
                defence: percent(self.defence(player)),
                towers: TOWERS.iter().filter_map(|b| t.buildings.get(b)).sum(),
                score: 0,
            };
            let people = 2 * a.settlers + 2 * a.soldiers + 5 * a.beaten;
            a.score = (people + a.buildings + a.food + a.mined + 2 * self.had(player, &[good::GOLDBAR]) + a.mana) / 10;
            a
        };
        self.players.iter().enumerate().map(one).collect()
    }
}
