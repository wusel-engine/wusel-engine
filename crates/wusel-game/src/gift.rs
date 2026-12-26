//! Goods and people for nothing: what a computer player may be allowed as a
//! cheat (`wusel_match::ai::Cheat`). The match gives them on every machine
//! alike. They appear beside the player's first building; what finds no room
//! is lost.

use crate::entity::{Kind, PileRole};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{good, settler};
use crate::military::DARK_TRIBE;
use crate::world::{flag, ground};

/// What comes in turn: mostly what buildings are made of.
const GOODS: [u8; 12] = [
    good::BOARD,
    good::STONE,
    good::BOARD,
    good::FISH,
    good::STONE,
    good::BOARD,
    good::IRONBAR,
    good::COAL,
    good::BREAD,
    good::STONE,
    good::BOARD,
    good::MEAT,
];
/// What somebody who begins with more gets, in turn: things to build with, and tools, for which
/// there is no smith for a long time.
const AT_START: [u8; 20] = [
    good::BOARD,
    good::STONE,
    good::HAMMER,
    good::BOARD,
    good::STONE,
    good::SHOVEL,
    good::BOARD,
    good::STONE,
    good::BOARD,
    good::FISH,
    good::STONE,
    good::PICKAXE,
    good::BOARD,
    good::STONE,
    good::BREAD,
    good::BOARD,
    good::IRONBAR,
    good::STONE,
    good::COAL,
    good::AXE,
];
/// And of five people so many carry; one digs, one builds.
const CARRIERS: u16 = 3;
/// Swordsman and bowman of the first level.
const SOLDIERS: [u16; 3] = [29, 29, 32];
/// Goods, people and soldiers with which a hard computer player begins besides what a middle one has.
const HARD: [u16; 3] = [40, 10, 5];
/// As far as things are put, in rings of cells.
const FAR: usize = 24;

impl Game {
    /// Different things at different times, the same on every machine.
    fn gift_turn(&self) -> usize {
        (self.tick / 14) as usize
    }

    /// Where gifts arrive; `None`: the player has nothing left.
    fn gift_place(&self, player: u8) -> Option<Pos> {
        if player == 0 || usize::from(player) > self.players.len() || self.defeated(player) {
            return None;
        }
        let first = || self.entities.of(player).find(|e| e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if b.site.is_none()));
        self.ai_pick_base(player).or_else(|| first().map(|e| e.pos))
    }

    pub fn gift_goods(&mut self, player: u8, amount: u16) {
        let Some(at) = self.gift_place(player) else { return };
        // (the Dark Tribe builds without any)
        if self.dark_playable(player) {
            // it pays with mana
            if let Some(p) = self.player_mut(player) {
                p.mana += u32::from(amount);
                p.mana_total += u32::from(amount);
            }
            return;
        }
        if self.tribe_of(player) == DARK_TRIBE {
            return;
        }
        let turn = self.gift_turn();
        for n in 0..usize::from(amount) {
            self.put_gift(player, at, GOODS[(turn + n) % GOODS.len()]);
        }
    }

    /// Somebody begins with so much more than the others.
    pub fn gift_start(&mut self, player: u8, goods: u16, people: u16, soldiers: u16) {
        let Some(at) = self.gift_place(player) else { return };
        if self.tribe_of(player) == DARK_TRIBE {
            self.gift_goods(player, goods);
        } else {
            for n in 0..usize::from(goods) {
                self.put_gift(player, at, AT_START[n % AT_START.len()]);
            }
            for n in 0..people {
                let who = match n % 5 {
                    n if n < CARRIERS => settler::CARRIER,
                    n if n == CARRIERS => settler::DIGGER,
                    _ => settler::BUILDER,
                };
                self.gift_person(player, who);
            }
            if let Some(p) = self.player_mut(player) {
                p.beds += u32::from(people);
            }
        }
        self.gift_soldiers(player, soldiers);
    }

    /// The hard computer players that play better than the original's begin with a little more than
    /// the others.
    pub fn hard_ones_begin_with_more(&mut self) {
        let hard: Vec<u8> = (1u8..).zip(&self.ai.players).filter(|(_, p)| p.level >= 3 && p.has_ways_of_its_own(self)).map(|p| p.0).collect();
        let [goods, people, soldiers] = HARD;
        hard.into_iter().for_each(|p| self.gift_start(p, goods, people, soldiers));
    }

    fn put_gift(&mut self, player: u8, at: Pos, good: u8) {
        for e in Spiral::get().up_to(FAR) {
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) || self.world.owner_at(c) != player {
                continue;
            }
            let i = self.world.idx(c);
            if let Some(pile) = self.entities.pile_mut(self.world.pile[i]) {
                if pile.role == PileRole::Anywhere && pile.good == good && pile.amount + pile.coming < 8 {
                    pile.amount += 1;
                    return;
                }
                continue;
            }
            let closed = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK | flag::REPELLING;
            let free = self.world.deco[i] == 0 && self.world.map_obj[i] == 0 && self.world.flags[i] & closed == 0;
            // every third cell: people have to get through
            if free && (c.x + c.y) % 3 == 0 && !ground::is_water(self.world.ground[i]) {
                self.create_pile(c, good, 1, PileRole::Anywhere, 0);
                return;
            }
        }
    }

    pub fn gift_soldiers(&mut self, player: u8, amount: u16) {
        let turn = self.gift_turn();
        for n in 0..usize::from(amount) {
            let Some(id) = self.gift_person(player, SOLDIERS[(turn + n) % SOLDIERS.len()]) else { return };
            self.make_unit(id);
        }
    }

    pub fn gift_settlers(&mut self, player: u8, amount: u16) {
        for _ in 0..amount {
            if self.gift_person(player, settler::CARRIER).is_none() {
                return;
            }
        }
    }

    fn gift_person(&mut self, player: u8, kind: u16) -> Option<crate::entity::Id> {
        let at = self.gift_place(player)?;
        if self.settler_total(player) >= self.settler_limit() {
            return None;
        }
        let cell = self.free_cell_near(at)?;
        self.spawn_settler(player, kind, cell)
    }
}
