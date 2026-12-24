// Copyright (c) 2015 - 2020
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What the spells do. Prices and how long influences last are in
//! [`crate::magic`]; the priest who casts them is [`crate::movable::mage`].
//!
//! Spells work on a circle around their target. If there are more people or
//! goods than a spell can move, it takes those next to the priest. A spell
//! that finds nothing to do costs its mana all the same.

use crate::arena::MovableId;
use crate::geo::{Circle, Pos, rings};
use crate::ground::{Crop, Standing};
use crate::building::{mine, tower};
use crate::kinds::{Arm, Good, HEALTH_UNIT, Landscape, MAX_RESOURCE, MovableKind, People, Resource};
use crate::magic::Spell;
use crate::movable::{Movable, units};
use crate::numbers::{Magic, influence_of};
use crate::notify::Notice;
use crate::objects::Effect;
use crate::search::Goal;
use crate::state::World;
use crate::terraform;
use crate::war::Hit;

/// One of so many places gets a stone, so that people can still pass.
const STONE_DISTANCE: usize = 10;
const EFFECT_TIME: u32 = 2000;
const GIFT_TIME: u32 = 1000;

impl Spell {
    /// The usual radius of the circle around the target; a game has its own in
    /// [`crate::numbers::Magic::radius`]. The eye that sees everything has none.
    pub fn radius(self) -> Option<i32> {
        Some(match self {
            Spell::AmazonEye => return None,
            Spell::Gifts => 3,
            Spell::Gilding | Spell::ConvertFood | Spell::MeltStone | Spell::SendGoods | Spell::CallGoods => 6,
            Spell::DrainMoor | Spell::BurnForest => 6,
            Spell::Defect | Spell::CurseBowman | Spell::DestroyArrows => 7,
            Spell::Irrigate | Spell::Desertification | Spell::MeltSnow | Spell::GreenThumb => 8,
            Spell::CurseMountain | Spell::SummonFish | Spell::FreezeFoes | Spell::RemoveGold => 8,
            Spell::Defeatism | Spell::IncreaseMorale | Spell::MotivateSwordsman => 9,
            Spell::Shield | Spell::CallHelp => 9,
            Spell::SendFoes | Spell::SummonStone => 16,
            Spell::SummonForest => 18,
            Spell::RomanEye => 32,
            // those of the peoples from The Settlers IV, like the nearest of the others
            Spell::Pacify | Spell::RaiseRank | Spell::PunishBowmen => 7,
            Spell::Fear | Spell::Lightning | Spell::MoreResources => 8,
            Spell::Bloodlust | Spell::Invisibility => 9,
            Spell::WrathOfThor | Spell::FortifyDoors | Spell::RestockMines => 10,
        })
    }
}

/// What priests of a people conjure up, each with the least and the most
/// pieces: what lay there after thirty casts in the original.
#[rustfmt::skip]
fn gift_goods(people: People) -> [(Good, u32, u32); 7] {
    use Good::*;
    match people {
        People::Roman => [(Gold, 3, 5), (Iron, 2, 5), (Coal, 4, 8), (Sword, 1, 4), (Bow, 2, 4), (FishingRod, 1, 2), (Scythe, 1, 2)],
        People::Egyptian => [(Fish, 3, 6), (Stone, 4, 8), (Meat, 1, 3), (Coal, 3, 8), (Spear, 1, 4), (Pick, 1, 2), (Gems, 2, 3)],
        People::Asian => [(Coal, 4, 8), (Sulfur, 2, 5), (Iron, 2, 5), (Meat, 1, 3), (Bow, 2, 4), (Sword, 1, 4), (Saw, 1, 2)],
        People::Amazon => [(Flour, 2, 6), (Sulfur, 2, 5), (Gems, 2, 3), (Bow, 2, 4), (Sword, 1, 4), (Pick, 1, 2), (Blade, 1, 2)],
        // (ours, in the same way: what they need most, two weapons and a tool)
        People::Viking => [(Gold, 3, 5), (Iron, 2, 5), (Coal, 4, 8), (Meat, 1, 3), (BattleAxe, 1, 4), (Sword, 1, 4), (Axe, 1, 2)],
        People::Mayan => [(Stone, 4, 8), (Iron, 2, 5), (Sulfur, 2, 5), (Flour, 2, 6), (Blowgun, 1, 4), (Bow, 2, 4), (Pick, 1, 2)],
        People::Trojan => [(Iron, 2, 5), (Sulfur, 2, 5), (Coal, 3, 8), (Fish, 3, 6), (BackpackCatapult, 1, 4), (Sword, 1, 4), (Saw, 1, 2)],
        People::RomanFour => [(Coal, 4, 8), (Gold, 3, 5), (Stone, 4, 8), (Meat, 1, 3), (MedicBag, 1, 4), (Sword, 1, 4), (Scythe, 1, 2)],
    }
}

/// Who casts a spell where.
#[derive(Clone, Copy)]
struct Cast {
    mage: MovableId,
    player: u8,
    from: Pos,
    at: Pos,
    /// The numbers of the spell.
    magic: Magic,
}

impl World<'_> {
    /// A priest casts a spell, if they are close enough, there is mana and no peace to break.
    pub(crate) fn cast(&mut self, mage: MovableId, spell: Spell, at: Pos) -> bool {
        let Some((player, from)) = self.s.movables.get(mage).map(|m| (m.player, m.pos)) else { return false };
        let is_near = !spell.needs_presence() || from.distance(at) <= self.s.numbers.mage_range;
        let is_peace = self.breaks_peace(player, spell, at);
        if !is_near || is_peace || !self.s.players[player as usize].mana.pay(spell, &self.s.numbers) {
            self.notify(Notice::CastFailed { player, movable: mage, spell, at });
            return false;
        }
        let magic = *self.s.numbers.spell(spell);
        let places = self.work_wonder(Cast { mage, player, from, at, magic }, spell);
        let time = if spell == Spell::Gifts { GIFT_TIME } else { EFFECT_TIME };
        for p in places {
            self.put_effect(p, Effect::Spell(spell), player, time);
        }
        self.notify(Notice::SpellCast { player, spell, at });
        true
    }

    /// Returns where something is to be seen.
    fn work_wonder(&mut self, c: Cast, spell: Spell) -> Vec<Pos> {
        let Cast { player, from, at, magic, .. } = c;
        let foe = |w: &Self, m: &Movable| !w.same_team(m.player, player);
        let friend = |w: &Self, m: &Movable| w.same_team(m.player, player);
        let soldier = |m: &Movable| m.kind.is_soldier();
        let bowman = |m: &Movable| m.kind.shoots();
        let hit = Hit { strength: magic.damage * HEALTH_UNIT, magic: 100, player, from, by: None };
        match spell {
            // --- goods ---
            Spell::SendGoods => self.move_goods(c, from, at, |_, _| true),
            Spell::CallGoods => self.move_goods(c, at, from, |w, p| w.is_land_of_team(p, player)),
            Spell::RemoveGold => return self.convert_goods(c, Good::Gold, Good::Stone),
            Spell::Gilding => return self.convert_goods(c, Good::Iron, Good::Gold),
            Spell::ConvertFood => return self.convert_goods(c, Good::Fish, Good::Meat),
            Spell::MeltStone => return self.convert_goods(c, Good::Stone, Good::Iron),
            Spell::Gifts => return self.make_gifts(c),

            // --- people ---
            Spell::GreenThumb => {
                use MovableKind::*;
                let plants = |_: &Self, m: &Movable| {
                    matches!(m.kind, Farmer | Forester | RiceFarmer | Winegrower | AgaveFarmer | SunflowerFarmer)
                };
                let one = self.people_near(c, at, plants);
                self.influence(one, spell);
            }
            Spell::Defeatism => {
                let them = self.units_near(c, at, |w, m| foe(w, m) && soldier(m));
                self.influence(them, spell);
            }
            Spell::IncreaseMorale => {
                let them = self.units_near(c, at, |w, m| friend(w, m) && soldier(m));
                self.influence(them, spell);
            }
            Spell::MotivateSwordsman => {
                let sword = |m: &Movable| m.kind.arm() == Some(Arm::Swordsman);
                let them = self.units_near(c, at, |w, m| friend(w, m) && sword(m));
                self.influence(them, spell);
            }
            Spell::Shield => {
                let them = self.units_near(c, at, |w, m| friend(w, m) && soldier(m));
                self.influence(them, spell);
            }
            Spell::DestroyArrows => {
                let them = self.units_near(c, at, |w, m| friend(w, m) && soldier(m));
                self.influence(them, spell);
            }
            Spell::FreezeFoes => {
                let them = self.units_near(c, at, foe);
                self.influence(them, spell);
            }
            Spell::SendFoes => {
                let them = self.units_near(c, from, foe);
                return self.displace_all(c, them, at);
            }
            Spell::CallHelp => {
                let them = self.units_near(c, at, |w, m| friend(w, m) && m.id != c.mage);
                return self.displace_all(c, them, from);
            }
            Spell::CurseBowman => {
                let them = self.units_near(c, at, |w, m| foe(w, m) && bowman(m));
                return self.for_each(them, |w, id| w.change_kind(id, MovableKind::Pioneer));
            }
            Spell::Defect => {
                let them = self.units_near(c, at, foe);
                return self.for_each(them, |w, id| {
                    if let Some(p) = w.s.movables.get(id).map(|m| m.pos) {
                        w.displace(id, player, p);
                    }
                });
            }

            Spell::Bloodlust => {
                let them = self.units_near(c, at, |w, m| friend(w, m) && soldier(m) && !bowman(m));
                self.influence(them, spell);
            }
            Spell::Fear => {
                let them = self.units_near(c, at, |w, m| foe(w, m) && soldier(m));
                self.influence(them, spell);
            }
            Spell::Invisibility => {
                let them = self.units_near(c, at, |_, m| m.player == player && soldier(m));
                self.influence(them, spell);
            }
            Spell::Pacify => {
                let them = self.units_near(c, at, |w, m| foe(w, m) && soldier(m));
                return self.for_each(them, |w, id| w.change_kind(id, MovableKind::Pioneer));
            }
            Spell::RaiseRank => {
                let them = self.units_near(c, at, |w, m| friend(w, m) && soldier(m) && m.kind.level() < 2);
                return self.for_each(them, |w, id| {
                    if let Some(kind) = w.s.movables.get(id).map(|m| m.kind) {
                        w.change_kind(id, kind.with_level(kind.level() + 1));
                        w.heal(id);
                    }
                });
            }
            Spell::PunishBowmen => {
                let them = self.units_near(c, at, |w, m| foe(w, m) && bowman(m));
                return self.for_each(them, |w, id| w.hit_movable(id, hit));
            }
            Spell::Lightning => {
                let them = self.units_near(c, at, |w, m| foe(w, m) && soldier(m));
                return self.for_each(them, |w, id| w.hit_movable(id, hit));
            }

            // --- buildings ---
            Spell::WrathOfThor => {
                let near = self.s.buildings.iter().filter(|b| !self.same_team(b.player, player));
                let near = near.map(|b| (b.pos.distance(at), b.id, b.pos)).filter(|b| b.0 <= magic.radius);
                let Some((_, id, place)) = near.min_by_key(|b| (b.0, b.1)) else { return vec![at] };
                self.break_building(id, hit);
                return vec![place];
            }
            Spell::FortifyDoors => {
                let own = |b: &&crate::building::Building| b.player == player && b.kind.is_military() && b.is_finished();
                let mut near: Vec<_> = self.s.buildings.iter().filter(own).map(|b| (b.pos.distance(at), b.id, b.door())).collect();
                near.retain(|b| b.0 <= magic.radius);
                near.sort_by_key(|b| (b.0, b.1));
                near.truncate(magic.limit as usize);
                near.iter().for_each(|b| tower::fortify(self, b.1, magic.percent as i32));
                return near.into_iter().map(|b| b.2).collect();
            }
            Spell::RestockMines => {
                let own = |b: &&crate::building::Building| b.player == player && b.kind.is_mine() && b.is_finished();
                let mines = self.s.buildings.iter().filter(own).filter(|b| b.pos.distance(at) <= magic.radius);
                let mines: Vec<_> = mines.map(|b| (b.id, b.door())).take(magic.limit as usize).collect();
                mines.iter().for_each(|b| mine::feed(self, b.0, magic.percent));
                return mines.into_iter().map(|b| b.1).collect();
            }

            // --- the land ---
            Spell::MoreResources => {
                for p in self.circle(at, magic.radius) {
                    let (resource, amount) = self.g.resource(p);
                    if self.g.landscape(p) == Landscape::Mountain && resource != Resource::Nothing && amount > 0 {
                        let more = amount as u32 * (100 + magic.percent) / 100 + 1;
                        self.g.set_resource(p, resource, more.min(MAX_RESOURCE as u32) as u8);
                    }
                }
            }
            Spell::Irrigate => {
                use Landscape::*;
                let flat = |l| matches!(l, FlattenedDesert | SharpFlattenedDesert);
                let desert = |l| flat(l) || matches!(l, Desert | DesertBorder | DesertBorderOuter);
                self.change_land(c, desert, Grass, flat, Flattened);
            }
            Spell::Desertification => {
                use Landscape::*;
                self.change_land(c, Landscape::is_grass, Desert, |l| l == Flattened, FlattenedDesert);
            }
            Spell::DrainMoor => {
                self.change_land(c, Landscape::is_moor, Landscape::Grass, |_| false, Landscape::Grass);
            }
            Spell::MeltSnow => {
                let snow = |l| matches!(l, Landscape::Snow | Landscape::SnowBorder | Landscape::SnowBorderOuter);
                self.change_land(c, snow, Landscape::Mountain, |_| false, Landscape::Mountain);
            }
            Spell::CurseMountain => {
                for p in self.circle(at, magic.radius) {
                    if self.g.landscape(p) == Landscape::Mountain && !self.is_land_of_team(p, player) {
                        let (resource, amount) = self.g.resource(p);
                        let rest = amount as u32 * magic.percent / 100;
                        self.g.set_resource(p, resource, rest as u8);
                    }
                }
            }
            Spell::SummonFish => {
                let mut places = self.circle(at, magic.radius);
                places.retain(|&p| self.g.landscape(p) == Landscape::Water1);
                for &p in &places {
                    // one to four parts of the most
                    let more = MAX_RESOURCE as u32 * magic.percent * (1 + self.s.rng.below(4)) / 400;
                    let more = more.clamp(1, MAX_RESOURCE as u32) as u8;
                    let fish = if let (Resource::Fish, amount) = self.g.resource(p) { amount } else { 0 };
                    self.g.set_resource(p, Resource::Fish, fish.saturating_add(more).min(MAX_RESOURCE));
                }
                return places;
            }
            Spell::BurnForest => {
                let trees = self.open_circle(c, at).into_iter().filter(|&p| self.g.burn_tree(p));
                return trees.take(magic.limit as usize).collect();
            }
            Spell::SummonStone => {
                let places = self.circle(at, magic.radius).into_iter().step_by(STONE_DISTANCE);
                let places = places.filter(|&p| !self.spared(player, p)).collect::<Vec<_>>().into_iter();
                let is_free = |w: &Self, p| {
                    w.g.can_plant(p, Crop::Stone) && rings(p, 0, 1).all(|q| w.g.standing(q) == Standing::Nobody)
                };
                return places.filter(|&p| is_free(self, p) && self.g.plant(p, Crop::Stone, 100)).collect();
            }
            Spell::SummonForest => {
                let is_free = |w: &Self, p: Pos| {
                    w.g.can_plant(p, Crop::Tree)
                        && !p.neighbours().any(|n| w.g.is_protected(n))
                        && w.g.standing(p) == Standing::Nobody
                };
                let mut places = self.circle(at, magic.radius);
                places.retain(|&p| !self.spared(player, p));
                let places = places.into_iter();
                let time = self.s.numbers.growth(Crop::Tree);
                return places.filter(|&p| is_free(self, p) && self.g.plant(p, Crop::Tree, time)).collect();
            }

            // --- the fog ---
            Spell::RomanEye => {
                let circle = Circle::new(at, magic.radius);
                self.s.fog.open_eye(player, Some(circle), self.s.now + magic.duration);
            }
            Spell::AmazonEye => {
                self.s.fog.open_eye(player, None, self.s.now + magic.duration);
                return vec![from];
            }
        }
        vec![at]
    }

    fn is_land_of_team(&self, p: Pos, player: u8) -> bool {
        self.g.owner(p).is_some_and(|o| self.same_team(o, player))
    }

    /// The places of a circle that are on the map, row by row.
    fn circle(&self, center: Pos, radius: i32) -> Vec<Pos> {
        Circle::new(center, radius).places().filter_map(|p| self.g.wrap(p)).collect()
    }

    /// The same, those next to `from` first.
    fn circle_from(&self, center: Pos, radius: i32, from: Pos) -> Vec<Pos> {
        let mut places = self.circle(center, radius);
        places.sort_by_key(|p| p.distance(from));
        places
    }

    /// Those of them where the priest may change something: not on the land of enemies in peace.
    fn open_circle(&self, c: Cast, center: Pos) -> Vec<Pos> {
        let mut places = self.circle_from(center, c.magic.radius, c.from);
        places.retain(|&p| !self.spared(c.player, p));
        places
    }

    // --- goods ---

    /// Moves what everybody may fetch around `source` to `target`.
    fn move_goods(&mut self, c: Cast, source: Pos, target: Pos, fits: impl Fn(&Self, Pos) -> bool) {
        let mut left = c.magic.limit;
        for p in self.open_circle(c, source) {
            if !fits(self, p) {
                continue;
            }
            for good in self.stacks_at(p).map(|s| s.0).collect::<Vec<_>>() {
                while left > 0 && self.take_offered(p, good) {
                    left -= 1;
                    self.drop_good_near(target, good);
                }
            }
        }
    }

    fn convert_goods(&mut self, c: Cast, from: Good, to: Good) -> Vec<Pos> {
        let mut left = c.magic.limit;
        let mut places = Vec::new();
        for p in self.open_circle(c, c.at) {
            let before = left;
            while left > 0 && self.take_offered(p, from) {
                left -= 1;
            }
            for _ in left..before {
                self.drop_good_near(p, to);
            }
            if left < before {
                places.push(p);
            }
        }
        places
    }

    /// A few heaps on neighbouring places, on the own land or that of nobody.
    fn make_gifts(&mut self, c: Cast) -> Vec<Pos> {
        let is_open = |w: &Self, p: Pos| {
            let is_free = !w.g.is_blocked(p) && !w.g.is_protected(p);
            is_free && (w.g.owner(p).is_none() || w.is_land_of_team(p, c.player))
        };
        let near = self.circle_from(c.at, c.magic.radius, c.at);
        let Some(center) = near.into_iter().find(|&p| is_open(self, p)) else { return Vec::new() };
        let goods = gift_goods(self.s.players[c.player as usize].people);
        let mut places = Vec::new();
        for _ in 0..c.magic.limit {
            // the first of them comes twice as often
            let nth = self.s.rng.below(goods.len() as u32 + 1).saturating_sub(1);
            let (good, least, most) = goods[nth as usize];
            for _ in 0..least + self.s.rng.below(most - least + 1) {
                if let Some(p) = self.drop_good_near(center, good).filter(|p| !places.contains(p)) {
                    places.push(p);
                }
            }
        }
        places
    }

    // --- people ---

    fn people_near(&self, c: Cast, center: Pos, fits: impl Fn(&Self, &Movable) -> bool) -> Vec<MovableId> {
        let places = self.circle_from(center, c.magic.radius, c.from).into_iter();
        let people = places.filter_map(|p| self.movable_at(p)).filter(|m| fits(self, m));
        people.map(|m| m.id).take(c.magic.limit as usize).collect()
    }

    /// Soldiers and specialists.
    fn units_near(&self, c: Cast, center: Pos, fits: impl Fn(&Self, &Movable) -> bool) -> Vec<MovableId> {
        self.people_near(c, center, |w, m| units::is_person(m) && w.is_target(m) && fits(w, m))
    }

    fn influence(&mut self, people: Vec<MovableId>, spell: Spell) {
        let (now, time) = (self.s.now, self.s.numbers.spell(spell).duration);
        let Some(influence) = influence_of(spell) else { return };
        for id in people {
            if let Some(m) = self.s.movables.get_mut(id) {
                m.influences.begin(influence, now, time);
            }
        }
    }

    /// Returns where they are.
    fn for_each(&mut self, people: Vec<MovableId>, change: impl Fn(&mut Self, MovableId)) -> Vec<Pos> {
        let mut places = Vec::new();
        for id in people {
            change(self, id);
            places.extend(self.s.movables.get(id).map(|m| m.pos));
        }
        places
    }

    /// Everybody is around `to` at once, as far as there is room. Returns
    /// where they were.
    fn displace_all(&mut self, c: Cast, people: Vec<MovableId>, to: Pos) -> Vec<Pos> {
        let Some(who) = self.s.movables.get(c.mage).map(|m| m.walker()) else { return Vec::new() };
        let mut free = self.circle_from(to, c.magic.radius, c.from);
        free.retain(|&p| self.fits(Goal::OpenPlace, p, who));
        let mut places = Vec::new();
        for (id, p) in people.into_iter().zip(free) {
            let Some((player, from)) = self.s.movables.get(id).map(|m| (m.player, m.pos)) else { continue };
            places.push(from);
            self.displace(id, player, p);
        }
        places
    }

    // --- the land ---

    /// Changes the places whose landscape is `old`; those which are `flat`
    /// are flat in the end, too.
    fn change_land(
        &mut self,
        c: Cast,
        old: impl Fn(Landscape) -> bool,
        new: Landscape,
        flat: impl Fn(Landscape) -> bool,
        new_flat: Landscape,
    ) {
        let mut places = self.circle(c.at, c.magic.radius);
        places.retain(|&p| old(self.g.landscape(p)) && !self.spared(c.player, p));
        let flat: Vec<Pos> = places.iter().copied().filter(|&p| flat(self.g.landscape(p))).collect();
        terraform::fill(self.g, new, &places);
        terraform::fill(self.g, new_flat, &flat);
    }
}
