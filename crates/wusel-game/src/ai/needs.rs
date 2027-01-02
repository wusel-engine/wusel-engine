//! What a sturdy computer player ([`PlayerAi::sturdy`]) does so that it does not run out of what
//! it builds and works with: stones from the mountains as soon as there are few left on the
//! surface, new land where the raw materials are that it lacks, and food for the mines. The
//! original's stands still sooner or later on most maps.

use super::PlayerAi;
use super::desk::Desk;
use super::eco::{EXPAND_CODES, EcoAi, Entry, SiteEv, b, prod, sq_amount};
use super::steer::{SCARCE, begins};
use crate::entity::{Activity, Entity, Id, Kind};
use crate::folk;
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::ids::{good, settler};
use crate::production::mine_kind;
use std::collections::BTreeMap;

const FOODS: [u8; 3] = [good::FISH, good::MEAT, good::BREAD];
/// Raw materials, as in `EXPAND_CODES`.
pub(super) const COAL: i32 = 16;
pub(super) const IRON: i32 = 32;
pub(super) const GOLD: i32 = 48;
const SULFUR: i32 = 64;
pub(super) const MOUNTAIN_STONES: i32 = 80;
pub(super) const ROCKS: i32 = 96;
pub(super) const TREES: i32 = 112;
/// The first towers of a plan go to the rocks and the woods, so many of them.
const WOODS: usize = 3;
/// With less of something in its ground than this it goes for more.
pub(super) const LITTLE: u32 = 40;
/// Bread (meat) in the count of what the buildings can make that a mine wants for itself.
const BREAD_EACH: i32 = 14;
const MEAT_EACH: i32 = 20;
/// Fish for each mine, in the count of what its fishers can make.
const FISH_EACH: i32 = 42;
/// So much of a food is more than those need who like it best.
const SPARE_FOOD: u32 = 10;
const MOST_FISH: i32 = 160;
/// Boards it shall be able to make at least when it is short of them, whatever its tribe builds
/// with.
const BOARDS: i32 = 155;
/// Ticks after which it wants to make ten more.
const GROWS: u32 = 2000;
/// The most weapons above what the original wants to be able to make.
const MORE_WEAPONS: i32 = 200;
/// With fewer carriers without work than this it wants another house for them.
const IDLE: usize = 8;
/// While it follows a plan, carriers without work that are enough before its first weaponsmith is begun, and after that.
const FREE_AT_FIRST: usize = 25;
const FREE_LATER: usize = 80;

/// Carriers that stay carriers, however many weapons there are: with fewer of them nobody
/// brings the next house its material, and then nobody comes any more.
const KEEPS: usize = 25;
/// With fewer than this the next house comes before (almost) everything else.
const FEW: u32 = 25;
/// Digs in a hundred that bring something at a usual place, as long as nobody has dug.
const USUALLY_FOUND: i32 = 55;
/// Digs in a hundred that bring something with a whole vein around the mine: 48 cells of coal, 18 of
/// gold, 24 of the others among the 64 it reaches.
fn whole_vein(btype: u16) -> i32 {
    match btype {
        b::COALMINE => 75,
        b::GOLDMINE => 28,
        _ => 37,
    }
}
/// What a mine finds with so much in the cells it reaches, in hundredths of what it would with a whole
/// vein. (Four in a cell are found for sure, fewer not every time.)
fn of_a_vein(btype: u16, ore: impl Iterator<Item = i32>) -> i32 {
    ore.map(|n| n.min(4)).sum::<i32>() * 100 * 100 / (4 * DUG as i32 * whole_vein(btype))
}
/// With fewer than so many hundredths of that it is not worth the food.
const FINDS_LITTLE: i32 = 25;
/// And with fewer than so many it is given up.
const ALMOST_NOTHING: i32 = 10;
/// Cells around a mine where its people dig, and how far away the last of them is.
const DUG: usize = 64;
const REACHES: i32 = 4;
/// Cells in which another mine is looked for that digs there, too.
const MINES_NEAR: usize = 217;
/// What does not limit how much of a good can be made.
const PLENTY: i32 = 1000;
/// So much of what a workshop works with lies about when it cannot keep up.
const LIES_ABOUT: u32 = 6;
/// When it is short of stones after so many ticks it digs for them (in so many places).
const DIGS: [u32; 5] = [7000, 16_000, 24_000, 34_000, 44_000];

/// One kind of food, for one kind of mine.
#[derive(Clone, Copy, Default)]
struct Food {
    stock: u32,
    /// Some of it is in those mines already.
    at_table: bool,
}

/// Where the stones come from.
#[derive(Clone, Copy, PartialEq)]
enum Stones {
    LieAbout,
    Mined,
    /// There are none, and nothing goes on without them.
    Missing,
}

/// The shares of fish, meat and bread that the mines of a kind get. People in a mine work five
/// times as long for the food they like best (iron and sulfur: meat, gold: fish, coal and stone:
/// bread). They get that, and something else only while there is none of it:
///
/// - coal: fish, and meat only when there is neither bread nor fish, but plenty of meat;
/// - iron, sulfur: fish, or bread if there is plenty;
/// - gold: meat, then bread, of what there is plenty;
/// - stone: as long as stones lie about only bread that nobody else needs. Fish and meat only when
///   there are no stones left to build with.
fn meals(mine: u16, [fish, meat, bread]: [Food; 3], stones: Stones) -> [u8; 3] {
    let there = |f: Food| f.stock > 0 || f.at_table;
    let plenty = |f: Food| f.stock >= SPARE_FOOD;
    let instead = |yes: bool| match (yes, stones) {
        (false, _) => 0,
        (true, Stones::Missing) => 20,
        (true, _) => 50,
    };
    match mine {
        b::COALMINE => [instead(!there(bread)), instead(!there(bread) && !there(fish) && plenty(meat)), 100],
        b::GOLDMINE => [100, instead(!there(fish) && plenty(meat)), instead(!there(fish) && !plenty(meat) && plenty(bread))],
        b::STONEMINE => match stones {
            Stones::LieAbout => [0, 0, if plenty(bread) { 50 } else { 0 }],
            Stones::Mined => [0, 0, 50],
            Stones::Missing if there(bread) => [0, 0, 100],
            Stones::Missing => [100; 3],
        },
        _ => [instead(!there(meat)), 100, instead(!there(meat) && plenty(bread))],
    }
}

impl Game {
    /// A sturdy computer player makes no soldiers of its last carriers, and a hard one not more than somebody said
    /// (`set_ai_soldier_limit`).
    pub(crate) fn ai_spares_a_soldier(&self, player: u8) -> bool {
        if self.ai_has_its_soldiers(player) {
            return false;
        }
        let sturdy = self.ai.players.get(usize::from(player).wrapping_sub(1)).filter(|p| self.ai_level(player) > 0 && p.sturdy(self));
        sturdy.is_none_or(|p| self.carriers_left(player, None) > EcoAi::carriers_needed(p))
    }
}

impl EcoAi {
    /// How much of a raw material lies in the own ground.
    pub(super) fn in_ground(&self, g: &Game, player: u8, code: i32) -> u32 {
        self.own_squares(g, player).iter().map(|q| sq_amount(g, q.0, q.1, code)).sum()
    }

    /// The raw materials the next towers go for, one after the other: first those of which there
    /// is (almost) nothing in the own ground, then all of them in turn.
    pub(super) fn aims(&self, g: &Game, player: u8, pa: &PlayerAi) -> Vec<i32> {
        // (what lies where no mine can stand, or where hardly any of it is found, does not count)
        let mine = |code: i32| [(COAL, b::COALMINE), (IRON, b::IRONMINE), (GOLD, b::GOLDMINE), (SULFUR, b::SULFURMINE), (MOUNTAIN_STONES, b::STONEMINE)].iter().find(|m| m.0 == code).map(|m| m.1);
        let in_vain = |t: u16| Self::finds_little(g, pa, t) || pa.census.count(t) == 0 && self.no_place.iter().any(|n| n.0 == t);
        let little = |code: i32| self.in_ground(g, player, code) < LITTLE || pa.sturdy(g) && mine(code).is_some_and(in_vain);
        let mut all: Vec<i32> = [COAL, IRON].into_iter().filter(|c| little(*c)).collect();
        if self.lacks_a_wood(g, player, pa) {
            all.push(TREES);
        }
        if little(MOUNTAIN_STONES) {
            all.extend([MOUNTAIN_STONES, ROCKS]);
        }
        if Self::working(pa, b::BARRACKS) > 0 || pa.follows_a_plan() && Self::is_wanted(pa, b::GOLDMINE) {
            // (of the sulfur comes their ammunition)
            let powder = matches!(g.tribe_of(player), 2 | 4 | folk::ASIANS | folk::AMAZONS);
            all.extend([GOLD].into_iter().chain(powder.then_some(SULFUR)).filter(|c| little(*c)));
        }
        let turn = pa.census.count(b::SMALLTOWER) % EXPAND_CODES.len();
        all.extend(EXPAND_CODES[turn..].iter().chain(&EXPAND_CODES[..turn]));
        // (whoever follows a plan needs wood and stones for all of it: until it has a mine its first towers go to the
        // rocks and then to the woods, and all of them do as long as it wants none)
        let mines = [b::COALMINE, b::IRONMINE];
        if pa.follows_a_plan() && mines.iter().all(|t| pa.census.count(*t) == 0) {
            let first = usize::from(pa.skill().begins_large == 0);
            let own = pa.census.count(b::SMALLTOWER).saturating_sub(first);
            if own < WOODS || !mines.iter().any(|t| Self::is_wanted(pa, *t)) {
                all.splice(0..0, if own == 0 { [ROCKS, TREES] } else { [TREES, ROCKS] });
            }
        }
        all
    }

    /// Stone mines it shall have: none as long as there are rocks for one stonecutter more. The rocks on
    /// the surface are few on most maps; whoever builds the first mine when they are gone has no
    /// stones left for it. One there is always as soon as it makes weapons, and as many as its tribe
    /// builds with stones when they are short for long.
    pub(super) fn stone_mines(&self, g: &Game, player: u8, pa: &PlayerAi) -> usize {
        if begins(pa) || self.wants_stonecutter(g, player, pa) {
            return 0;
        }
        let enough = self.target(g, pa, g.tribe_of(player), good::STONE).max(0) as u32;
        let left = self.in_ground(g, player, ROCKS) + pa.census.stock(good::STONE);
        if pa.follows_a_plan() {
            // (only when the rocks are used up; a second one as soon as there is bread for its people)
            let hungry = Self::working(pa, b::BAKERY) == 0;
            return usize::from(left < enough) + usize::from(left < enough && !hungry && pa.census.stock(good::STONE) < SCARCE);
        }
        let few = usize::from(left < 2 * enough) + usize::from(left < enough);
        let short = pa.census.stock(good::STONE) < SCARCE;
        let digs = DIGS.iter().filter(|t| short && g.tick > **t).count();
        let most = match folk::kin(g.tribe_of(player)) {
            0 => 4,
            1 => 3,
            _ => 5,
        };
        few.max(digs).max(usize::from(Self::working(pa, b::WEAPONSMITH) > 0)).min(most)
    }

    /// What it shall be able to make of a good: `v` at first, and more and more as long as the
    /// match goes on, first what it is short of and with enough of that to build with for the
    /// war. The original's always stop at the same number.
    pub(super) fn grown(g: &Game, pa: &PlayerAi, good_: u8, t: u32, v: i32) -> i32 {
        let later = |from: u32, most: i32| ((t.saturating_sub(from) / GROWS).min(100) as i32 * 10).min(most);
        let short = |k: u8| pa.census.stock(k) < SCARCE;
        let few = |k: u8| pa.census.stock(k) < pa.skill().enough;
        let war = Self::working(pa, b::BARRACKS) > 0 && !short(good::BOARD) && !short(good::STONE);
        let v = match good_ {
            good::BOARD => v * pa.skill().wood / 100,
            good::STONE => v * pa.skill().rocks / 100,
            _ => v,
        };
        match good_ {
            good::BOARD if few(good::BOARD) => v.max(BOARDS) + later(20_000, 100),
            good::STONE if few(good::STONE) => v + later(6000, 60),
            good::SWORD if war => v + later(10_000, MORE_WEAPONS),
            good::GOLDBAR if war => v.max(pa.skill().first_gold) + later(16_000, pa.skill().gold),
            good::GOLDBAR if Self::gold_first(g, pa) && Self::working(pa, b::SMELTIRON) > 0 => v.max(pa.skill().first_gold),
            _ if t > 5000 => v.max(Self::food_for_mines(g, pa, good_)),
            _ => v,
        }
    }

    /// It wants gold as soon as it makes iron, before there is a barracks: whoever trains nobody but the
    /// best has no use for a weapon without gold.
    pub(super) fn gold_first(g: &Game, pa: &PlayerAi) -> bool {
        pa.has_ways_of_its_own(g) && pa.skill().first_gold > 0
    }

    /// Carriers without work, and those who are about to leave a new house; counted up to `most`.
    /// (Whoever has no bed is on strike and does nothing until there is one.)
    fn idle(g: &Game, player: u8, pa: &PlayerAi, most: usize) -> usize {
        let coming = Self::to_come(g, pa);
        let idle = |e: &Entity| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == settler::CARRIER && s.is_idle() && !s.strike);
        coming + g.entities.iter().filter(|e| idle(e)).take(most.saturating_sub(coming)).count()
    }

    /// So many carriers its town keeps busy: about as many as it has buildings. They do not become
    /// soldiers.
    pub(super) fn carriers_needed(pa: &PlayerAi) -> usize {
        match pa.skill().crew {
            0 => KEEPS,
            percent => (pa.census.buildings.iter().filter(|x| x.built).count() * percent as usize / 100).max(KEEPS),
        }
    }

    /// So many people it lacks: for its town, for the weapons there are, and to have some to spare.
    pub(super) fn people_short(g: &Game, player: u8, pa: &PlayerAi) -> usize {
        let weapons = (pa.census.stock(good::SWORD) + pa.census.stock(good::BOW)).min(50) as usize;
        let spare = weapons + Self::spare_people(g, pa);
        // (a house takes ten minutes, and its town goes on growing until then)
        let many = spare * 3 / 2;
        let idle = Self::idle(g, player, pa, many);
        let there = pa.census.settlers(settler::CARRIER) as usize + Self::to_come(g, pa);
        let town = match pa.skill().people {
            0 => Self::carriers_needed(pa),
            _ if idle >= many => 0,
            percent => pa.census.buildings.len() * percent as usize / 100,
        };
        spare.saturating_sub(idle).max((town + spare / 2).saturating_sub(there))
    }

    /// Those who are about to leave a new house.
    fn to_come(g: &Game, pa: &PlayerAi) -> usize {
        let homes = pa.census.buildings.iter().filter(|x| matches!(x.btype, 40..=b::RES_BIG));
        homes.filter_map(|x| g.entities.building(x.id)).map(|h| usize::from(h.to_release)).sum()
    }

    /// Goods lie about because nobody has time to carry them.
    pub(super) fn all_busy(g: &Game, player: u8, pa: &PlayerAi) -> bool {
        Self::idle(g, player, pa, IDLE) < IDLE
    }

    /// So many without work it wants to have. (While a plan is followed the buildings in it come first: no more than
    /// good players keep.)
    fn spare_people(g: &Game, pa: &PlayerAi) -> usize {
        match pa.follows_a_plan() {
            false => pa.skill_if_sturdy(g).spare as usize,
            true if pa.census.count(b::WEAPONSMITH) == 0 => FREE_AT_FIRST,
            true => FREE_LATER,
        }
    }

    /// It could do with another house: soon nobody will be left for the weapons there are. (What a
    /// house takes is worth more elsewhere as long as many carriers have nothing to do.)
    pub(super) fn wants_people(g: &Game, player: u8, pa: &PlayerAi) -> bool {
        let weapons = (pa.census.stock(good::SWORD) + pa.census.stock(good::BOW)).min(50) as usize;
        let enough = weapons + Self::spare_people(g, pa);
        Self::idle(g, player, pa, enough) < enough
    }

    /// It has too few people to carry things, or to make soldiers of.
    pub(super) fn few_people(g: &Game, player: u8, pa: &PlayerAi) -> bool {
        pa.census.settlers(settler::CARRIER) < FEW || Self::all_busy(g, player, pa)
    }

    /// What a building of a type can make. The people of a computer player without the
    /// advantages of the original's dig in vain where little lies: their mines count as much as
    /// they have found lately.
    pub(super) fn makes(g: &Game, pa: &PlayerAi, btype: u16) -> i32 {
        let usual = prod(btype).map_or(0, |p| p.cap);
        if Self::has_no_work(pa, btype) {
            return PLENTY;
        }
        if mine_kind(btype).is_none() || !pa.sturdy(g) || !pa.digs_like_people(g) {
            return usual;
        }
        if Self::is_starving(g, pa, btype) {
            return PLENTY;
        }
        let (sum, n) = Self::mines(pa, btype).fold((0, 0), |(sum, n), id| (sum + Self::finds(g, id).unwrap_or(USUALLY_FOUND), n + 1));
        usual * (if n > 0 { sum / n } else { USUALLY_FOUND }).max(10) / 100
    }

    /// What there is of a kind of workshop is not ready, or does not have enough to work with: another one
    /// would only cost stones, and fill its shelves with what the first one lacks. (Not so a sawmill:
    /// boards are what everything waits for, and its logs hardly ever lie about.)
    fn has_no_work(pa: &PlayerAi, btype: u16) -> bool {
        pa.steer.is_some() && pa.miners_are_people() && Self::lacks_work(pa, btype)
    }

    /// The same, whoever plays.
    pub(super) fn lacks_work(pa: &PlayerAi, btype: u16) -> bool {
        Self::work_for(pa, btype, 1) == 0
    }

    /// So many more of a kind of workshop would have something to work with, if `at_once` of them
    /// may be planned and built at the same time.
    pub(super) fn work_for(pa: &PlayerAi, btype: u16, at_once: usize) -> usize {
        let (all, built) = (pa.census.count(btype), pa.census.built(btype));
        if !matches!(btype, b::MILL | b::BAKERY | b::SMELTIRON | b::SMELTGOLD | b::TOOLSMITH | b::WEAPONSMITH) || all == 0 {
            return at_once;
        }
        let inputs = prod(btype).map_or([0; 2], |p| p.inputs);
        let lies = inputs.iter().filter(|k| !matches!(**k, 0 | good::WATER)).map(|k| (pa.census.stock(*k) / LIES_ABOUT) as usize).min();
        lies.unwrap_or(at_once).min(at_once).saturating_sub(all - built)
    }

    /// There is hardly anything to eat for the people of one more mine of a kind.
    pub(super) fn lacks_food(pa: &PlayerAi, btype: u16) -> bool {
        Self::food_for(pa, btype, 1) == 0
    }

    /// The people of so many more mines of a kind would find something to eat, at most `most`.
    pub(super) fn food_for(pa: &PlayerAi, btype: u16, most: usize) -> usize {
        if mine_kind(btype).is_none() || pa.census.count(btype) == 0 {
            return most;
        }
        most.min((FOODS.iter().map(|f| pa.census.stock(*f)).sum::<u32>() / SPARE_FOOD) as usize)
    }

    /// The people in its mines of a kind have nothing to eat: another one is of no use.
    fn is_starving(g: &Game, pa: &PlayerAi, btype: u16) -> bool {
        if mine_kind(btype).is_none() || !pa.digs_like_people(g) || Self::working(pa, btype) == 0 || FOODS.iter().any(|f| pa.census.stock(*f) > 0) {
            return false;
        }
        let food = |id: Id| -> u32 {
            let piles = g.entities.building(id).map_or(&[][..], |m| &m.piles);
            piles.iter().filter_map(|p| g.entities.pile(*p)).filter(|p| FOODS.contains(&p.good)).map(|p| u32::from(p.amount)).sum()
        };
        Self::mines(pa, btype).all(|id| food(id) < 2)
    }

    /// The mines of one that plays as the original's easy one, whose miners eat, have hardly anything left to eat. Without them there is
    /// no iron and no weaponsmith, and if its bakery and its slaughterhouse waited for him there would never be any of it.
    pub(super) fn mines_go_hungry(g: &Game, pa: &PlayerAi) -> bool {
        let mines = [b::COALMINE, b::IRONMINE].into_iter().any(|t| Self::working(pa, t) > 0);
        let food = || FOODS.iter().map(|f| pa.census.stock(*f)).sum::<u32>();
        mines && pa.is_original() && pa.sturdy(g) && pa.digs_like_people(g) && food() < SPARE_FOOD
    }

    /// Finished houses nobody works in: there is no tool for them.
    pub(super) fn empty_houses<'a>(g: &'a Game, pa: &'a PlayerAi) -> impl Iterator<Item = &'a super::Bld> {
        pa.census.buildings.iter().filter(|x| x.built && g.entities.building(x.id).is_some_and(|h| h.worker == 0))
    }

    /// So many more buildings of a type would find somebody to work in them: those who have learnt
    /// it and have no work, and the tools, without what is meant for the sites and empty houses
    /// there are, those just ordered as well, and without the tools somebody is on the way to.
    /// Before there is a toolsmith the last pickaxes are for coal and iron, and the last
    /// hammer is his: without them there will never be another tool.
    pub(super) fn hands_left(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> i32 {
        let tool_of = |t: u16| prod(t).map_or(0, |p| p.tool);
        let tool = tool_of(btype);
        if tool == 0 {
            return i32::MAX;
        }
        let who = |t: u16| super::info(g, g.tribe_of(player), t).map_or(0, |i| i.inhabitant);
        // (all commands of a moment are given by the same census: what is ordered in it is not there yet)
        let known = |s: &SiteEv| pa.census.buildings.iter().any(|x| x.pos == s.pos && x.btype == s.btype);
        let ordered = self.entries.iter().filter_map(|(_, e)| match e {
            Entry::Site(s) if s.state >= 2 && !known(s) => Some(s.btype),
            _ => None,
        });
        let sites = pa.census.buildings.iter().filter(|x| !x.built).map(|x| x.btype);
        let first = [b::COALMINE, b::IRONMINE, b::TOOLSMITH];
        let there = |t: u16| pa.census.count(t) > 0;
        let lasts = pa.census.built(b::TOOLSMITH) > 0 && pa.census.stock(good::IRONBAR) > 0;
        let keeps = !lasts && (there(btype) || !first.contains(&btype));
        let kept = first.into_iter().filter(|&t| keeps && t != btype && !there(t));
        // each trade by itself: a miner without work is of no use to a stonecutter's hut
        let mut trades: BTreeMap<i32, (i32, i32)> = BTreeMap::from([(who(btype), (0, 0))]);
        for t in sites.chain(Self::empty_houses(g, pa).map(|x| x.btype)).chain(ordered).chain(kept).filter(|t| tool_of(*t) == tool) {
            trades.entry(who(t)).or_default().0 += 1;
        }
        let mut fetched = 0;
        for e in g.entities.of(player).filter(|e| e.alive && e.owner == player) {
            let Kind::Settler(s) = &e.kind else { continue };
            if let Some(t) = trades.get_mut(&i32::from(s.stype)).filter(|_| s.home == 0 && s.is_idle()) {
                t.1 += 1;
            }
            fetched += i32::from(matches!(s.activity, Activity::Convert { tool_pile, .. } if g.entities.pile(tool_pile).is_some_and(|p| p.good == tool)));
        }
        let tools = pa.census.stock(tool) as i32 - fetched - trades.values().map(|(wanted, idle)| (wanted - idle).max(0)).sum::<i32>();
        let (wanted, idle) = trades[&who(btype)];
        tools.max(0) + (idle - wanted).max(0)
    }

    /// Nobody could work in another one, and nobody makes tools yet.
    pub(super) fn lacks_a_tool(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> bool {
        pa.census.built(b::TOOLSMITH) == 0 && self.hands_left(g, player, pa, btype) <= 0
    }

    /// Another one of a type would have something to do.
    pub(super) fn is_of_use(g: &Game, pa: &PlayerAi, btype: u16) -> bool {
        !Self::has_no_work(pa, btype) && !Self::is_starving(g, pa, btype)
    }

    fn mines(pa: &PlayerAi, btype: u16) -> impl Iterator<Item = Id> {
        pa.census.buildings.iter().filter(move |x| x.btype == btype).map(|x| x.id)
    }

    /// Of a hundred digs in a mine so many have brought something lately, if it has dug at all.
    fn finds(g: &Game, id: Id) -> Option<i32> {
        g.entities.building(id).filter(|m| m.history_len >= 15).map(|_| g.mine_productivity(id) as i32)
    }

    /// What the people of a mine can still find, in hundredths of what they would with a whole vein
    /// around it. (What the last digs brought is no measure: of fifteen in the best gold mine there
    /// is, three or fewer find something every third time.)
    fn left_in(g: &Game, btype: u16, id: Id) -> i32 {
        let (Some(at), Some((kind, _))) = (g.entities.get(id).map(|e| e.pos), mine_kind(btype)) else { return 0 };
        let cells = Spiral::get().entries.iter().take(DUG).map(|e| at.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c));
        let ore = cells.map(|c| g.world.resource[g.world.idx(c)]).filter(|r| r >> 4 == kind).map(|r| i32::from(r & 15));
        // (with the option every dig finds what there is)
        if g.tweaks.agreed.mines & 1 != 0 { if ore.sum::<i32>() > 0 { 100 } else { 0 } } else { of_a_vein(btype, ore) }
    }

    /// Hardly anything is left around any of its mines of a kind.
    fn finds_little(g: &Game, pa: &PlayerAi, btype: u16) -> bool {
        pa.digs_like_people(g) && Self::mines(pa, btype).next().is_some() && Self::mines(pa, btype).all(|id| Self::left_in(g, btype, id) < FINDS_LITTLE)
    }

    /// A mine where hardly anything is left eats as much as a good one: it goes when there is a
    /// better one, or when there is nothing left at all. (A gold mine only then: nothing is worth more.)
    pub(super) fn gives_up(g: &Game, pa: &PlayerAi, btype: u16, mine: Id) -> bool {
        let better = |id: Id| id != mine && g.entities.building(id).is_some_and(|m| m.site.is_none()) && Self::left_in(g, btype, id) >= 2 * FINDS_LITTLE;
        let left = Self::left_in(g, btype, mine);
        pa.digs_like_people(g) && (left == 0 || left < ALMOST_NOTHING && btype != b::GOLDMINE && Self::mines(pa, btype).any(better))
    }

    /// What a mine at a place would dig up, and for how long: where the miners look
    /// (`production.rs`), without what another mine of the kind takes away already.
    pub(super) fn digs_up(&self, g: &Game, btype: u16, kind: u8, at: Pos) -> i64 {
        let around = |n: usize| Spiral::get().entries.iter().take(n).map(|e| at.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c));
        let mut others: Vec<Pos> = Vec::new();
        for c in around(MINES_NEAR) {
            let id = g.world.map_obj[g.world.idx(c)];
            if id != 0
                && let Some(e) = g.entities.get(id).filter(|e| matches!(&e.kind, Kind::Building(x) if x.btype == btype))
                && !others.contains(&e.pos)
            {
                others.push(e.pos);
            }
        }
        let cells = around(DUG);
        let sum: i64 = cells
            .filter_map(|c| {
                let r = g.world.resource[g.world.idx(c)];
                let n = i64::from(r & 15);
                let taken = others.iter().any(|o| o.dist(c) <= REACHES);
                (r >> 4 == kind).then_some(if taken { n / 4 } else { 8 * n.min(4) + n })
            })
            .sum();
        sum / 4
    }

    /// Food its mines want: how much more of one its buildings should be able to make.
    pub(super) fn food_for_mines(g: &Game, pa: &PlayerAi, food: u8) -> i32 {
        let has = |t: u16| Self::working(pa, t) as i32;
        // (with the advantages of the original's they work without any food)
        let must_eat = pa.digs_like_people(g);
        match food {
            good::BREAD => BREAD_EACH * (has(b::COALMINE) + has(b::STONEMINE)),
            good::MEAT => MEAT_EACH * has(b::IRONMINE),
            // (there long before any bread)
            good::FISH if must_eat => {
                let mines = has(b::COALMINE) + has(b::IRONMINE) + has(b::GOLDMINE) + has(b::SULFURMINE);
                (FISH_EACH * (1 + mines)).min(MOST_FISH)
            }
            _ => 0,
        }
    }

    /// Who gets what to eat, by what there is ([`meals`]). This is settled before the first mine
    /// stands, or whoever carries takes the few provisions of the start wherever somebody asks for
    /// them.
    pub(super) fn feed_mines(&self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let short = pa.digs_like_people(g) && pa.census.stock(good::STONE) < SCARCE && Self::working(pa, b::STONEMINE) > 0;
        let stones = match (self.in_ground(g, player, ROCKS) >= LITTLE, short) {
            // (without stones there will be no farm and no mine more)
            (false, true) => Stones::Missing,
            // (or the stonecutters do not bring enough)
            (false, false) | (true, true) => Stones::Mined,
            (true, false) => Stones::LieAbout,
        };
        for mine in [b::COALMINE, b::IRONMINE, b::STONEMINE, b::GOLDMINE, b::SULFURMINE] {
            let holds = |food: u8| {
                let piles = Self::mines(pa, mine).filter_map(|id| g.entities.building(id)).flat_map(|m| &m.piles);
                piles.filter_map(|p| g.entities.pile(*p)).any(|p| p.good == food && p.amount > 0)
            };
            let there = FOODS.map(|food| Food { stock: pa.census.stock(food), at_table: holds(food) });
            for (food, weight) in FOODS.into_iter().zip(meals(mine, there, stones)) {
                let now = g.players.get(usize::from(player) - 1).and_then(|p| p.supply.get(&(mine, food))).copied();
                if now != Some(weight) {
                    g.ai_cmd(player, Command::SetSupplyWeight { player, btype: mine, good: food, weight });
                }
            }
        }
    }

    /// Water for what there is and what is planned: a waterworks does not supply two of them.
    pub(super) fn enough_water(&self, pa: &PlayerAi) -> bool {
        let thirsty = [b::BAKERY, b::RANCH, b::MEAD, b::TEQUILA, b::BREWERY];
        let drink: usize = thirsty.iter().map(|t| pa.census.count(*t)).sum();
        2 * self.count_all(pa, b::WATERWORKS) > drink
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Bld, steer::{Steer, dial}};
    use super::*;

    /// A computer player as fair as people who has these buildings (or sites), and so many of
    /// every good.
    fn town(buildings: &[(u16, bool)], each: u32) -> PlayerAi {
        let steer = Steer { dials: vec![(dial::FAIR, dial::FAIR_MINES)], ..Steer::default() };
        let mut pa = PlayerAi { level: 3, steer: Some(steer), ..PlayerAi::default() };
        let one = |(uid, &(btype, built)): (u32, &(u16, bool))| {
            let progress = if built { 100 } else { 0 };
            Bld { id: uid as Id, uid, btype, pos: Pos::new(0, 0), built, progress, working: true, manned: built }
        };
        pa.census.buildings = (1..).zip(buildings).map(one).collect();
        pa.census.stock = vec![each; 64];
        pa
    }

    #[test]
    fn another_workshop_only_with_work_for_it() {
        let idle = |buildings: &[(u16, bool)], each: u32, btype: u16| EcoAi::has_no_work(&town(buildings, each), btype);
        assert!(!idle(&[], 0, b::SMELTIRON), "the first one is always of use");
        assert!(idle(&[(b::SMELTIRON, true)], 0, b::SMELTIRON), "there is no ore");
        assert!(!idle(&[(b::SMELTIRON, true)], 20, b::SMELTIRON), "ore lies about");
        assert!(idle(&[(b::SMELTIRON, false)], 20, b::SMELTIRON), "one is being built");
        assert!(!idle(&[(b::SAWMILL, true)], 0, b::SAWMILL), "boards are always short");
        let mut original = town(&[(b::SMELTIRON, true)], 0);
        original.steer = None;
        assert!(!EcoAi::has_no_work(&original, b::SMELTIRON), "only steered ones think of it");
    }

    #[test]
    fn several_workshops_at_once_with_work_for_them() {
        let more = |buildings: &[(u16, bool)], each: u32| EcoAi::work_for(&town(buildings, each), b::SMELTIRON, 4);
        assert_eq!(more(&[], 0), 4, "nobody knows yet");
        let (one, two) = ([(b::SMELTIRON, true)], [(b::SMELTIRON, true), (b::SMELTIRON, false)]);
        assert_eq!([0, 11, 12, 100].map(|n| more(&one, n)), [0, 1, 2, 4]);
        assert_eq!([6, 12, 100].map(|n| more(&two, n)), [0, 1, 3], "one is being built");
        assert_eq!([9, 10, 35].map(|n| EcoAi::food_for(&town(&[(b::COALMINE, true)], n), b::COALMINE, 4)), [2, 3, 4], "three kinds of food");
    }

    /// The best gold mine finds something with every fourth dig only, and is a good one all the same.
    #[test]
    fn a_whole_vein_is_a_good_mine_whatever_lies_in_it() {
        for (mine, cells) in [(b::COALMINE, 48), (b::GOLDMINE, 18), (b::IRONMINE, 24), (b::SULFURMINE, 24), (b::STONEMINE, 24)] {
            let of = |cells: usize, each: i32| of_a_vein(mine, std::iter::repeat_n(each, cells));
            assert!((99..=101).contains(&of(cells, 15)) && of(cells, 4) == of(cells, 15), "{mine}: {}", of(cells, 15));
            assert!(of(cells / 2, 15) >= 2 * FINDS_LITTLE - 1, "{mine}: with half a vein it stays");
            assert!(of(cells / 5, 15) < FINDS_LITTLE && of(cells, 0) == 0);
        }
    }

    #[test]
    fn everybody_gets_what_they_like() {
        let some = |stock| Food { stock, at_table: false };
        let plenty = some(2 * SPARE_FOOD);
        let table = |mine, there: [Food; 3]| [Stones::LieAbout, Stones::Mined, Stones::Missing].map(|s| meals(mine, there, s));
        assert_eq!(table(b::COALMINE, [plenty; 3]), [[0, 0, 100]; 3]);
        assert_eq!(table(b::COALMINE, [some(1), plenty, some(0)])[0], [50, 0, 100], "no meat while there is a fish");
        let eating = Food { stock: 0, at_table: true };
        assert_eq!(table(b::COALMINE, [eating, plenty, some(0)])[0], [50, 0, 100], "nor while they have one");
        assert_eq!(table(b::COALMINE, [some(0), plenty, some(0)])[0], [50, 50, 100]);
        assert_eq!(table(b::COALMINE, [some(0), some(3), some(0)])[0], [50, 0, 100], "the iron mines need it");
        assert_eq!(table(b::IRONMINE, [plenty; 3]), [[0, 100, 0]; 3]);
        assert_eq!(table(b::IRONMINE, [plenty, some(0), some(3)])[0], [50, 100, 0]);
        assert_eq!(table(b::GOLDMINE, [plenty; 3]), [[100, 0, 0]; 3]);
        assert_eq!(table(b::GOLDMINE, [some(0), plenty, plenty])[0], [100, 50, 0]);
        assert_eq!(table(b::STONEMINE, [plenty; 3]), [[0, 0, 50], [0, 0, 50], [0, 0, 100]]);
        assert_eq!(table(b::STONEMINE, [plenty, plenty, some(3)])[0], [0; 3], "stones lie about: the bread is for the coal");
        assert_eq!(table(b::STONEMINE, [plenty, plenty, some(0)]), [[0; 3], [0, 0, 50], [100; 3]]);
    }

    #[test]
    fn a_town_with_mines_needs_no_rocks() {
        let wood = [(b::SAWMILL, true), (b::WOODCUTTER, true), (b::WOODCUTTER, true)];
        assert!(begins(&town(&wood, 0)), "without a stonecutter it has not begun");
        let mines = [&wood[..], &[(b::COALMINE, true)]].concat();
        assert!(!begins(&town(&mines, 0)), "its rocks are used up: it digs for stones");
        assert!(begins(&town(&mines[1..], 0)), "but nothing goes on without a sawmill");
    }
}
