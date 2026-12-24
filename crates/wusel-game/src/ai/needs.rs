//! What a sturdy computer player ([`PlayerAi::sturdy`]) does so that it does not run out of what
//! it builds and works with: stones from the mountains as soon as there are few left on the
//! surface, new land where the raw materials are that it lacks, and food for the mines. The
//! original's stands still sooner or later on most maps.

use super::PlayerAi;
use super::eco::{EXPAND_CODES, EcoAi, b, sq_amount};
use super::steer::begins;
use crate::folk;
use crate::game::{Command, Game};
use crate::ids::good;
use crate::production::mine_kind;

/// Raw materials, as in `EXPAND_CODES`.
const COAL: i32 = 16;
const IRON: i32 = 32;
const GOLD: i32 = 48;
const SULFUR: i32 = 64;
const MOUNTAIN_STONES: i32 = 80;
pub(super) const ROCKS: i32 = 96;
/// With less of something in its ground than this it goes for more.
const LITTLE: u32 = 40;
/// Bread (meat) in the count of what the buildings can make that a mine wants for itself.
const BREAD_EACH: i32 = 14;
const MEAT_EACH: i32 = 20;
/// So much of a food is more than those need who like it best.
const SPARE_FOOD: u32 = 10;

impl EcoAi {
    /// How much of a raw material lies in the own ground.
    pub(super) fn in_ground(&self, g: &Game, player: u8, code: i32) -> u32 {
        self.own_squares(g, player).iter().map(|q| sq_amount(g, q.0, q.1, code)).sum()
    }

    /// The raw materials the next towers go for, one after the other: first those of which there
    /// is (almost) nothing in the own ground, then all of them in turn.
    pub(super) fn aims(&self, g: &Game, player: u8, pa: &PlayerAi) -> Vec<i32> {
        let little = |code: i32| self.in_ground(g, player, code) < LITTLE;
        let mut all: Vec<i32> = [COAL, IRON].into_iter().filter(|c| little(*c)).collect();
        if little(MOUNTAIN_STONES) {
            all.extend([MOUNTAIN_STONES, ROCKS]);
        }
        if Self::working(pa, b::BARRACKS) > 0 {
            // (of the sulfur comes their ammunition)
            let powder = matches!(g.tribe_of(player), 2 | 4 | folk::ASIANS | folk::AMAZONS);
            all.extend([GOLD].into_iter().chain(powder.then_some(SULFUR)).filter(|c| little(*c)));
        }
        let turn = pa.census.count(b::SMALLTOWER) % EXPAND_CODES.len();
        all.extend(EXPAND_CODES[turn..].iter().chain(&EXPAND_CODES[..turn]));
        all
    }

    /// Stone mines it shall have. The rocks on the surface are few on most maps; whoever builds
    /// the first mine when they are gone has no stones left for it.
    pub(super) fn stone_mines(&self, g: &Game, player: u8, pa: &PlayerAi) -> usize {
        if begins(pa) {
            return 0;
        }
        let enough = self.target(g, pa, g.tribe_of(player), good::STONE).max(0) as u32;
        let left = self.in_ground(g, player, ROCKS) + pa.census.stock(good::STONE);
        let few = usize::from(left < 2 * enough) + usize::from(left < enough);
        few.max(usize::from(Self::working(pa, b::WEAPONSMITH) > 0))
    }

    /// Food its mines want: how much more of one its buildings should be able to make.
    pub(super) fn food_for_mines(pa: &PlayerAi, food: u8) -> i32 {
        let has = |t: u16| Self::working(pa, t) as i32;
        match food {
            good::BREAD => BREAD_EACH * (has(b::COALMINE) + has(b::STONEMINE)),
            good::MEAT => MEAT_EACH * has(b::IRONMINE),
            _ => 0,
        }
    }

    /// People in a mine work five times as long for the food they like best: they get only that
    /// as long as somebody makes it, and others what is left over.
    pub(super) fn feed(g: &mut Game, player: u8, pa: &PlayerAi, mine: u16) {
        let Some((_, foods)) = mine_kind(mine) else { return };
        let makes = |food: u8| match food {
            good::BREAD => Self::working(pa, b::BAKERY) > 0,
            good::MEAT => Self::working(pa, b::SLAUGHTER) > 0,
            _ => Self::working(pa, b::FISHER) > 0,
        };
        let there = |food: u8| makes(food) || pa.census.stock(food) >= SPARE_FOOD;
        for food in foods {
            let weight = match food == foods[0] {
                true => 100,
                false if !there(foods[0]) => 50,
                false if pa.census.stock(food) >= SPARE_FOOD => 20,
                false => 0,
            };
            let now = g.players.get(usize::from(player) - 1).and_then(|p| p.supply.get(&(mine, food))).copied();
            if now != Some(weight) {
                g.ai_cmd(player, Command::SetSupplyWeight { player, btype: mine, good: food, weight });
            }
        }
    }
}
