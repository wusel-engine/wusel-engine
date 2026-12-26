// SPDX-License-Identifier: GPL-3.0-or-later

//! How big the town of a sturdy computer player ([`PlayerAi::sturdy`]) becomes, reckoned back from
//! its army: so many soldiers a minute, most of them of such a level, need so many weapons and
//! bars of gold; those need ore and coal, the miners need something to eat, and somebody has to
//! carry all that. No kind of building stands around for which there is no work.
//!
//! All amounts are pieces in a thousand minutes.

use super::eco::{EcoAi, b, drink};
use super::steer::dial;
use super::{PlayerAi, VARS, var};
use crate::game::Game;

/// Ticks in a thousand minutes.
const TIME: i64 = 840 * 1000;
/// Ticks for one piece with the pause after it, for a mine: for one dig, for a fisher: with his ways
/// and with what he comes home without. The tribes differ by a tenth or two.
const TICKS: [(u16, i64); 21] = [
    (b::WOODCUTTER, 400),
    (b::SAWMILL, 290),
    (b::STONECUTTER, 200),
    (b::STONEMINE, 150),
    (b::COALMINE, 125),
    (b::IRONMINE, 115),
    (b::GOLDMINE, 110),
    (b::SULFURMINE, 115),
    (b::SMELTIRON, 320),
    (b::SMELTGOLD, 330),
    (b::WEAPONSMITH, 385),
    (b::BARRACKS, 130),
    (b::GRAINFARM, 495),
    (b::MILL, 225),
    (b::BAKERY, 435),
    (b::WATERWORKS, 140),
    (b::RANCH, 435),
    (b::SLAUGHTER, 195),
    (b::FISHER, 540),
    (b::VINEYARD, 500),
    (b::SMALLTEMPLE, 300),
];
/// Pieces of meat for a hundred animals.
const HERD: i64 = 75;
/// So many more than reckoned do without another building, in percent of one.
const OVERWORK: i64 = 15;
/// Of a hundred digs so many bring coal, iron and gold: those of people, and of the computer
/// players of the original's higher levels, who look in more places.
const FINDS: [[i64; 3]; 3] = [[75, 38, 28], [94, 62, 48], [98, 76, 63]];
/// Digs after a meal they like, for the same.
const MEAL: [i64; 3] = [10, 13, 14];
/// Tools beside the weapons, in a hundred of these.
const TOOLS: i64 = 10;
/// Dry land for each player of a narrow, a usual and a wide map, in thousand cells.
const ROOM: [i64; 3] = [16, 55, 110];
/// Transports that keep a hundred carriers busy in a minute (with their ways, and some to spare).
const CARRY: i64 = 40;

/// What each level goes for, on a narrow, a usual and a wide map.
struct Goals {
    /// Soldiers in a thousand minutes.
    soldiers: [i64; 3],
    /// Soldiers with which it is content (0: with none).
    army: [i64; 3],
    /// Bars of gold for ornaments in a thousand minutes.
    ornaments: [i64; 3],
    /// Stonecutters (a mine counts as two of them) and sawmills.
    stone: [i64; 3],
    saws: [i64; 3],
    /// Small temples.
    temples: [i64; 3],
    /// Its town goes on growing to so many percent of that as long as the army is not complete.
    grows: i64,
}

const GOALS: [Goals; 3] = [
    Goals {
        soldiers: [1000, 2000, 3000],
        army: [100, 150, 250],
        ornaments: [0, 200, 300],
        stone: [3, 4, 6],
        saws: [2, 3, 4],
        temples: [1, 1, 1],
        grows: 100,
    },
    Goals {
        soldiers: [2000, 4000, 7000],
        army: [250, 400, 500],
        ornaments: [200, 500, 1000],
        stone: [6, 8, 10],
        saws: [3, 5, 6],
        temples: [1, 1, 2],
        grows: 150,
    },
    Goals {
        soldiers: [4000, 7000, 20_000],
        army: [500, 800, 0],
        ornaments: [500, 1000, 2000],
        stone: [8, 10, 13],
        saws: [5, 6, 8],
        temples: [1, 2, 4],
        grows: 300,
    },
];

fn goals(pa: &PlayerAi) -> &'static Goals {
    &GOALS[usize::from(pa.level.clamp(1, 3)) - 1]
}

/// Between a narrow, a usual and a wide map.
fn by_room(room: i64, [narrow, usual, wide]: [i64; 3]) -> i64 {
    let between = |(from, low): (i64, i64), (to, high): (i64, i64)| low + (high - low) * (room.clamp(from, to) - from) / (to - from);
    let [a, b, c] = ROOM;
    if room <= b { between((a, narrow), (b, usual)) } else { between((b, usual), (c, wide)) }
}

/// So many buildings of a type make that many pieces.
fn houses(btype: u16, pieces: i64) -> usize {
    let ticks = TICKS.iter().find(|t| t.0 == btype).map_or(0, |t| t.1);
    let hundredths = pieces.max(0) * ticks * 100 / TIME;
    (hundredths + 99 - OVERWORK).div_euclid(100).max(1) as usize
}

/// The kinds of a town, in the order in which a tenth of it is built after the other.
pub(super) type Town = Vec<(u16, usize)>;

impl PlayerAi {
    /// Bars of gold for a hundred soldiers; one in twenty leads the others.
    fn gold_for_a_hundred(&self) -> i64 {
        let [_, second, third] = self.skill().mix.map(i64::from);
        (second + 2 * third) * 95 / 100 + 15
    }

    /// Of a hundred bars of gold so many are for ornaments.
    pub(super) fn gold_for_ornaments(&self, room: u16) -> i64 {
        let of = |of: [i64; 3]| by_room(room.into(), of);
        let (ornaments, soldiers) = (of(goals(self).ornaments), of(goals(self).soldiers) * self.gold_for_a_hundred() / 100);
        100 * ornaments / (ornaments + soldiers)
    }

    /// Who finds and eats like people in the mines (0), or as well as the original's.
    fn miners(&self, g: &Game) -> usize {
        if self.digs_like_people(g) { 0 } else { usize::from(self.level.clamp(1, 3)) - 1 }
    }

    /// How far its town grows, in percent of what it wants at first. 0: it has what was asked for,
    /// and that is all.
    pub(super) fn grows_to(&self, g: &Game) -> i64 {
        if self.sturdy(g) { goals(self).grows * i64::from(self.dial(dial::GROWTH).unwrap_or(100)) / 100 } else { 0 }
    }

    /// Soldiers with which it is content on a map with so much room, 0: with none. What a script says
    /// counts, and campaigns have the original's numbers.
    pub(super) fn enough_soldiers(&self, g: &Game, room: u16) -> i32 {
        let (said, army) = (self.var(var::SOLDIER_LIMIT_ABSOLUTE), goals(self).army);
        let usual = VARS[var::SOLDIER_LIMIT_ABSOLUTE].3[usize::from(self.level.clamp(1, 3)) - 1];
        if room == 0 || said != usual || !self.sturdy(g) || self.steer.is_some() || g.script.setup.campaign {
            return said;
        }
        match army {
            [_, _, 0] if i64::from(room) >= ROOM[2] => 0,
            // (more and more towards the wide map)
            [narrow, usual, 0] => by_room(room.into(), [narrow, usual, 2 * usual]) as i32,
            _ => by_room(room.into(), army) as i32,
        }
    }
}

/// The town that makes `percent` of what it shall make in the end, on a map with so much room and
/// with such miners ([`FINDS`]).
pub(super) fn town(pa: &PlayerAi, tribe: u8, (room, of): (u16, usize), percent: i64) -> Town {
    let (goals, room) = (goals(pa), i64::from(room));
    // (what it builds with comes first, and does not grow with the army for ever)
    let early = |of: [i64; 3]| (by_room(room, of) * (2 * percent).min(80 + percent / 5) / 100).max(1) as usize;
    // what so much of the town makes, and how often its miners dig for that
    let part = |percent: i64| {
        let of_all = |of: [i64; 3]| by_room(room, of) * percent / 100;
        let soldiers = of_all(goals.soldiers);
        let gold = soldiers * pa.gold_for_a_hundred() / 100 + of_all(goals.ornaments);
        let iron = soldiers * (100 + TOOLS) / 100;
        let digs = [(2 * iron + gold, 0), (iron, 1), (gold, 2)].map(|(n, k): (i64, usize)| n * 100 / FINDS[of][k]);
        (soldiers, gold, iron, digs)
    };
    let (soldiers, gold, iron, [coal_digs, iron_digs, gold_digs]) = part(percent);
    let (_, _, _, [hungry_coal, hungry_iron, _]) = part(percent + i64::from(pa.skill().ahead));
    let (stone, saws) = (early(goals.stone), early(goals.saws));
    let pits = stone / 4;
    let bread = (hungry_coal + pits as i64 * TIME / 150) / MEAL[of];
    let (meat, fish) = (hungry_iron / MEAL[of], gold_digs / MEAL[of]);
    let animals = meat * 100 / HERD;
    let grain = bread + animals;
    let mut town = vec![
        (b::WOODCUTTER, 2 * saws + 2),
        (b::SAWMILL, saws),
        (b::STONECUTTER, stone - 2 * pits),
        (b::FORESTER, saws),
        (b::STONEMINE, pits),
        (b::GRAINFARM, houses(b::GRAINFARM, grain)),
        (b::WATERWORKS, houses(b::WATERWORKS, grain)),
        (b::MILL, houses(b::MILL, bread)),
        (b::BAKERY, houses(b::BAKERY, bread)),
        (b::FISHER, houses(b::FISHER, fish)),
        (b::RANCH, houses(b::RANCH, animals)),
        (b::SLAUGHTER, houses(b::SLAUGHTER, meat)),
        (b::COALMINE, houses(b::COALMINE, coal_digs)),
        (b::IRONMINE, houses(b::IRONMINE, iron_digs)),
        (b::SMELTIRON, houses(b::SMELTIRON, iron)),
        (b::TOOLSMITH, 1),
        (b::WEAPONSMITH, houses(b::WEAPONSMITH, soldiers)),
        (b::BARRACKS, houses(b::BARRACKS, soldiers)),
        (b::GOLDMINE, houses(b::GOLDMINE, gold_digs)),
        (b::SMELTGOLD, houses(b::SMELTGOLD, gold)),
    ];
    // (mana for the priests, however big the army becomes)
    let temples = (by_room(room, goals.temples) * percent.min(100) / 100).max(1);
    town.extend([(b::SMALLTEMPLE, temples as usize), (b::BIGTEMPLE, temples.div_euclid(4).max(1) as usize)]);
    let drinks = temples * TIME / TICKS[20].1;
    for t in super::eco::chain(drink(tribe).0, tribe) {
        // (whoever brews needs as long as whoever grows it, or less)
        let n = if t == drink(tribe).1 && t != b::VINEYARD { houses(b::SMALLTEMPLE, drinks) } else { houses(b::VINEYARD, drinks) };
        match town.iter_mut().find(|k| k.0 == t) {
            Some(k) => k.1 += n,
            None => town.push((t, n)),
        }
    }
    town
}

impl EcoAi {
    /// Dry land for each of those who have land here, in thousand cells.
    pub(super) fn measure_room(&mut self, g: &Game) {
        if self.room > 0 {
            return;
        }
        let (mut dry, mut owners) = (0, vec![false; g.players.len() + 1]);
        for q in &g.ai.res.sq {
            dry += q.ground.iter().skip(1).map(|n| i64::from(*n)).sum::<i64>();
            for o in q.owners().map(usize::from).filter(|o| *o < g.players.len() + 1) {
                owners[o] = true;
            }
        }
        let players = owners.iter().filter(|o| **o).count().max(1) as i64;
        self.room = (dry / players / 1000).clamp(1, u16::MAX.into()) as u16;
    }

    /// What its town depends on besides itself: see [`town`].
    pub(super) fn place(&self, g: &Game, pa: &PlayerAi) -> (u16, usize) {
        (self.room, pa.miners(g))
    }

    /// Carriers for what its town makes now, and for its sites. (Every piece is carried once on its way
    /// to the next workshop.)
    pub(super) fn carriers_needed(g: &Game, pa: &PlayerAi) -> usize {
        let of = pa.miners(g);
        let made = |t: u16| {
            let ticks = TICKS.iter().find(|x| x.0 == t).map_or(0, |x| x.1);
            let share = match t {
                b::SMALLTEMPLE | b::BARRACKS => 0,
                b::COALMINE | b::SULFURMINE | b::STONEMINE => FINDS[of][0],
                b::IRONMINE => FINDS[of][1],
                b::GOLDMINE => FINDS[of][2],
                _ => 80,
            };
            if ticks > 0 { TIME * share / 100 / ticks } else { 0 }
        };
        let works = pa.census.buildings.iter().filter(|x| x.built && x.working && x.manned);
        let moves: i64 = works.map(|x| made(x.btype)).sum();
        (moves / 10 / CARRY) as usize + pa.census.sites()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(level: u8) -> PlayerAi {
        PlayerAi { level, ..PlayerAi::default() }
    }

    fn town(level: u8, room: u16, percent: i64) -> impl Fn(u16) -> usize {
        let town = super::town(&player(level), 0, (room, 0), percent);
        move |t| town.iter().filter(|k| k.0 == t).map(|k| k.1).sum()
    }

    #[test]
    fn a_town_grows_with_its_army() {
        for level in 1..=3 {
            for room in [5, 16, 40, 55, 80, 200] {
                let pa = player(level);
                let mut before = super::town(&pa, 0, (room, 0), 10);
                assert!(before.iter().all(|k| k.1 > 0 || matches!(k.0, b::STONECUTTER | b::STONEMINE)), "one of each at first: {before:?}");
                for percent in (20..=300).step_by(10) {
                    let now = super::town(&pa, 0, (room, 0), percent);
                    // (a mine takes the place of two who break stones)
                    let less = |(a, b): (&(u16, usize), &(u16, usize))| a.1 < b.1 && a.0 != b::STONECUTTER;
                    assert!(!now.iter().zip(&before).any(less), "level {level}, room {room}, {percent} %");
                    before = now;
                }
            }
        }
    }

    #[test]
    fn gold_and_food_follow_from_the_soldiers() {
        let hard = town(3, 110, 100);
        // twenty of the third level a minute: forty bars, twenty-two of iron, over eighty of coal
        assert!((16..=18).contains(&hard(b::SMELTGOLD)), "{}", hard(b::SMELTGOLD));
        assert!((8..=10).contains(&hard(b::SMELTIRON)) && (8..=10).contains(&hard(b::WEAPONSMITH)));
        assert!(hard(b::GOLDMINE) > hard(b::COALMINE), "gold is found less often than coal");
        let easy = town(1, 55, 100);
        assert_eq!([b::SMELTGOLD, b::SMELTIRON, b::WEAPONSMITH, b::GOLDMINE].map(easy), [1; 4]);
        // more of everything from level to level, and with more land
        for t in [b::COALMINE, b::IRONMINE, b::GOLDMINE, b::SMELTGOLD, b::SAWMILL, b::WOODCUTTER, b::GRAINFARM] {
            let of = |level, room| town(level, room, 100)(t);
            assert!(of(1, 55) <= of(2, 55) && of(2, 55) <= of(3, 55), "{t}");
            assert!(of(3, 16) <= of(3, 55) && of(3, 55) <= of(3, 110), "{t}");
        }
    }

    #[test]
    fn some_of_the_gold_is_for_ornaments() {
        let share = |level, room| player(level).gold_for_ornaments(room);
        for level in 1..=3 {
            assert!([16, 55, 110].iter().all(|room| share(level, *room) <= 45), "level {level}");
        }
        assert_eq!(share(1, 16), 0);
        assert!(share(3, 110) > 0 && share(2, 55) > 0);
    }

    #[test]
    fn between_two_maps() {
        assert_eq!([1, 16, 55, 110, 900].map(|room| by_room(room, [4, 7, 20])), [4, 4, 7, 20, 20]);
        assert!((8..20).contains(&by_room(80, [4, 7, 20])));
    }
}
