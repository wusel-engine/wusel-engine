//! Steering a computer player from outside: other values for its script
//! variables, a few levers the original does not have, and buildings it shall
//! have (`Command::SteerAi`). Whoever gives these orders plays through it: it
//! finds the sites, brings the goods and leads the squads.
//!
//! Without such an order nothing here has any effect.

use super::desk::Desk;
use super::eco::{EcoAi, Entry, Goal, HOMES, b};
use super::{PlayerAi, SQ, info, sq_of, var};
use crate::entity::{Id, Kind, Site};
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::ids::{building, good};
use crate::military::{bt, warrior_type};
use crate::walk::State;
use serde::{Deserialize, Serialize};

/// Levers beyond the script variables: number, least, most, value without
/// steering. Never change a number: savegames and replays have them.
pub mod dial {
    /// Ticks between two new military buildings at the border, in percent of
    /// the usual.
    pub const EXPAND: u8 = 0;
    /// Building sites at the same time.
    pub const SITES: u8 = 1;
    /// Goods for war (weapons, gold and what the mines eat), in percent of the
    /// usual amounts.
    pub const WAR_GOODS: u8 = 2;
    /// When it begins with these goods, in percent of the usual time.
    pub const WAR_TIME: u8 = 3;
    /// What it has to do without, a sum of [`FAIR_MINES`], [`FAIR_STRENGTH`]
    /// and [`FAIR_SIGHT`].
    pub const FAIR: u8 = 4;
    /// Fighters it needs before it attacks by itself.
    pub const ARMY: u8 = 5;
    /// Squads that stay at home when it attacks, in percent.
    pub const HOME: u8 = 6;
    /// Soldiers it keeps for marching instead of putting them into new towers.
    pub const TROOP: u8 = 7;
    /// Special fighters it shall have, in percent of its swordsmen and bowmen.
    /// (Without steering only from level 2 on.)
    pub const SPECIAL: u8 = 8;
    /// How far its economy grows when all it was asked for stands, in percent of what is usual for
    /// its level.
    pub const GROWTH: u8 = 9;
    /// Whose building order it follows. 0: its own, and what it shall have besides ([`super::Steer::wants`]).
    /// [`ONLY_WANTS`]: it plays like the three levels in everything, but builds only what it shall have, and
    /// of its own mind no more than what nobody can do without: towers for land, houses for people, and
    /// something that brings boards or stones when there are none. [`AS_USUAL`]: it plays and builds like
    /// the three levels. [`ONLY_WAR`]: it leads the soldiers, and somebody
    /// else sees to the town, to weapons and training, too.
    pub const PLAN: u8 = 10;

    pub const FAIR_MINES: i32 = 1;
    pub const FAIR_STRENGTH: i32 = 2;
    pub const FAIR_SIGHT: i32 = 4;

    pub const ONLY_WANTS: i32 = 1;
    pub const AS_USUAL: i32 = 2;
    pub const ONLY_WAR: i32 = 3;

    pub const ALL: [(u8, i32, i32, i32); 11] = [
        (EXPAND, 5, 10_000, 100),
        (SITES, 1, 40, 15),
        (WAR_GOODS, 0, 400, 100),
        (WAR_TIME, 10, 1000, 100),
        (FAIR, 0, 7, 0),
        (ARMY, 5, 500, 15),
        (HOME, 0, 90, 20),
        (TROOP, 0, 200, 0),
        (SPECIAL, 0, 100, 12),
        (GROWTH, 0, 400, 100),
        (PLAN, 0, 3, 0),
    ];
}

/// What somebody wants of a computer player.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steer {
    /// Script variables (index in [`super::VARS`]) that differ from those of
    /// its level.
    pub vars: Vec<(u8, i32)>,
    /// The levers of [`dial`].
    pub dials: Vec<(u8, i32)>,
    /// Buildings it shall have, the most important first: type, number. It
    /// still builds what it needs by itself (but see [`dial::PLAN`]).
    pub wants: Vec<(u16, u16)>,
}

/// A site whose material comes first, and since when nothing has happened there.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Hurried {
    id: Id,
    uid: u32,
    /// Ground still to be levelled, work done, material used and there.
    how_far: (u32, u32, u32, u32),
    since: u32,
}

/// Longer lists are cut.
const MOST_WANTS: usize = 64;
/// A type for which there was no place is left alone this long.
const NO_PLACE: u32 = 14 * 90;
/// So long a site comes first although nothing happens there.
const STUCK: u32 = 14 * 60;
/// So long it takes to bring away what was in a building that was given up.
const PICKED_UP: u32 = 14 * 20;
/// People who have stood still so long in a crowd may change places.
const JAM: u32 = 14 * 8;
/// With fewer boards or stones in stock than this only a few sites are open at a
/// time: many of them would share the little there is, and none gets ready.
pub(super) const SCARCE: u32 = 12;
const SCARCE_SITES: usize = 5;
/// With fewer sites, and so many people who only carry, a town could build more.
const IDLE_SITES: usize = 4;
const IDLE_HANDS: u32 = 25;
/// So little of a good is nothing: what is counted may lie where nobody gets it.
const NOTHING: u32 = 3;
/// What has to stand before anything else is worth its material.
/// (Stones first: without them nothing can be built that brings new ones. The residence,
/// because its people carry everything.)
const FOUNDATION: [(u16, usize); 4] = [(b::STONECUTTER, 1), (b::SAWMILL, 1), (b::WOODCUTTER, 2), (b::RES_MEDIUM, 1)];
/// Where its first soldiers come from, one after the other.
const FIRST_SOLDIERS: [u16; 3] = [b::SMELTIRON, b::WEAPONSMITH, b::BARRACKS];
/// The mines all of these wait for.
const FIRST_MINES: [u16; 2] = [b::COALMINE, b::IRONMINE];
/// And the first bread for its mines: without it the coal runs out as soon as the smiths work.
const FIRST_BREAD: [u16; 3] = [b::MILL, b::BAKERY, b::WATERWORKS];
/// There are few diggers and builders before that, too.
const FIRST_SITES: usize = 6;
/// So many while there is plenty.
const SITES_WITH_PLENTY: usize = 12;

/// What of the foundation is missing. (A town with mines has used up the rocks around it: its
/// stones come out of the mountains now, and a stonecutter would have nothing to do.)
fn missing(pa: &PlayerAi) -> impl Iterator<Item = (u16, usize)> {
    let has_mines = [b::COALMINE, b::STONEMINE].iter().any(|t| pa.census.built(*t) > 0);
    FOUNDATION.into_iter().filter(move |f| pa.census.built(f.0) < f.1 && !(f.0 == b::STONECUTTER && has_mines))
}

/// So many woodcutters of a plan bring wood before one makes room.
const FIRST_CUTTERS: usize = 4;

/// It still lacks what brings wood and stones.
pub(super) fn begins(pa: &PlayerAi) -> bool {
    missing(pa).any(|f| f.0 != b::RES_MEDIUM)
}

pub(super) fn is_scarce(pa: &PlayerAi) -> bool {
    [good::BOARD, good::STONE].iter().any(|k| pa.census.stock(*k) < SCARCE)
}

/// The tribe number of the Vikings.
const VIKINGS: u8 = 1;

/// So many boards and stones that only its people are missing to build more. (Vikings need theirs for something else:
/// in six series of four matches they had a fifth fewer soldiers of level 3 after 90 minutes with it, the others as many.)
pub(super) fn has_plenty(g: &Game, player: u8, pa: &PlayerAi, skill: super::skill::Skill) -> bool {
    skill.full > 0 && g.tribe_of(player) != VIKINGS && [good::BOARD, good::STONE].iter().all(|k| pa.census.stock(*k) >= skill.full)
}

/// The same for one of this type: while the stores are full there may be more sites for what brings boards, which run
/// out within minutes and are what everything else waits for then. (More of everything, homes most of all,
/// used up the first boards: fewer soldiers after an hour.)
pub(super) fn most_sites_for(g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> usize {
    let usual = most_sites(g, pa);
    if pa.sturdy(g) && brings_material(btype) && has_plenty(g, player, pa, pa.skill()) { usual.max(SITES_WITH_PLENTY) } else { usual }
}

fn brings_material(btype: u16) -> bool {
    matches!(btype, b::WOODCUTTER | b::SAWMILL)
}

/// Building sites at the same time.
pub(super) fn most_sites(g: &Game, pa: &PlayerAi) -> usize {
    let most = pa.dial(dial::SITES).unwrap_or(pa.skill_if_sturdy(g).sites) as usize;
    match pa.sturdy(g) {
        true if is_scarce(pa) => most.min(SCARCE_SITES),
        true if begins(pa) => most.min(FIRST_SITES),
        _ => most,
    }
}

impl Steer {
    /// Only what exists, inside the limits: an order may contain anything.
    fn limited(&self) -> Steer {
        let vars = self.vars.iter().filter_map(|&(i, v)| {
            let (_, least, most, _) = *super::VARS.get(usize::from(i))?;
            Some((i, v.clamp(least, most)))
        });
        let dials = self.dials.iter().filter_map(|&(d, v)| {
            let (_, least, most, _) = *dial::ALL.iter().find(|x| x.0 == d)?;
            Some((d, v.clamp(least, most)))
        });
        Steer {
            vars: vars.take(var::COUNT).collect(),
            dials: dials.take(dial::ALL.len()).collect(),
            wants: self.wants.iter().filter(|w| can_want(w.0)).map(|&(t, n)| (t, n.min(200))).take(MOST_WANTS).collect(),
        }
    }
}

/// Types the site search never looks for by itself.
pub(super) fn is_extra(btype: u16) -> bool {
    matches!(btype, 23 | 27 | 33 | 34 | building::LABORATORY | bt::LOOKOUT | bt::CASTLE | bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST)
}

/// Buildings the site search can find a place for.
pub fn can_want(btype: u16) -> bool {
    super::eco::prod(btype).is_some() || matches!(btype, bt::SMALL_TOWER | bt::BIG_TOWER) || is_extra(btype)
}

impl PlayerAi {
    /// It does something about it when it is stuck: brings what it has begun to an end, gives
    /// up a building for the goods in it, looks for land all around. The original's computer
    /// players then stand still for the rest of the match. (The hard one of a free match is ours, whatever the rules say of the
    /// others: `Tweaks::sturdy_computers`.)
    pub(super) fn sturdy(&self, g: &Game) -> bool {
        self.steer.is_some() || !self.classic && (g.tweaks.sturdy_computers || self.level > 2 && !g.script.setup.campaign)
    }

    /// A lever's value, `None` without steering.
    pub(crate) fn dial(&self, d: u8) -> Option<i32> {
        self.steer.as_ref()?.dials.iter().find(|x| x.0 == d).map(|x| x.1)
    }

    pub(super) fn fair(&self, what: i32) -> bool {
        self.dial(dial::FAIR).or(self.trial.map(|t| t.fair)).is_some_and(|f| f & what != 0)
    }

    /// Its miners are no better than those of people: the original's are from the middle level on.
    pub(super) fn miners_are_people(&self) -> bool {
        self.level < 2 || self.fair(dial::FAIR_MINES)
    }

    /// Its miners find no more than those of people, and only when they have eaten. For those who
    /// play better than the original's that is all the help they get: their mines never run dry.
    pub(super) fn digs_like_people(&self, g: &Game) -> bool {
        self.miners_are_people() || self.has_ways_of_its_own(g)
    }

    /// It is one of the three levels of a free match, not steered by somebody but for what it builds, and
    /// not in a mission, which is made for the original's.
    pub(super) fn has_ways_of_its_own(&self, g: &Game) -> bool {
        !self.is_led() && self.sturdy(g) && !g.script.setup.campaign && !self.is_original()
    }

    /// The easy and the middle one of the three levels: they play as the original's easy and normal one do, but they do not get
    /// stuck. (One that builds by a plan is as good at its level as it can be with it.)
    pub(super) fn is_original(&self) -> bool {
        self.level < 3 && self.steer.is_none()
    }

    /// Somebody else says how it plays, not only what it builds.
    pub(super) fn is_led(&self) -> bool {
        self.steer.is_some() && self.dial(dial::PLAN).unwrap_or(0) == 0
    }

    /// It builds what it was told to, and nothing beside it.
    pub(super) fn follows_a_plan(&self) -> bool {
        self.dial(dial::PLAN) == Some(dial::ONLY_WANTS)
    }

    /// Its town is somebody else's work: it neither builds nor looks after people, tools and goods.
    pub fn only_fights(&self) -> bool {
        self.dial(dial::PLAN) == Some(dial::ONLY_WAR)
    }

    /// It knows only what its people have seen.
    pub fn blind(&self) -> bool {
        self.fair(dial::FAIR_SIGHT)
    }

    /// Whether its people have ever seen a square.
    pub fn has_seen(&self, g: &Game, sq: (i32, i32)) -> bool {
        !self.blind() || sq.0 >= 0 && sq.1 >= 0 && sq.0 < g.ai.res.w && self.seen.get((sq.1 * g.ai.res.w + sq.0) as usize).is_some_and(|s| *s)
    }
}

impl Game {
    /// `Command::SteerAi`: let the computer player of these rules play for
    /// `player` the way somebody wants. It starts if it is not playing yet.
    pub(crate) fn steer_ai(&mut self, player: u8, level: u8, steer: &Steer) {
        let i = usize::from(player).wrapping_sub(1);
        if i >= self.players.len() || level == 0 {
            return;
        }
        // the Dark Tribe of a campaign has a computer player of its own
        if self.tribe_of(player) == crate::military::DARK_TRIBE && !self.dark_playable(player) {
            if self.ai_level(player) == 0 {
                self.set_ai(player, level);
            }
            return;
        }
        // before it begins: its first look at the land is a look already
        if self.ai.players.len() < self.players.len() {
            self.set_ai(player, 0);
        }
        let new = steer.limited();
        if self.ai.players[i].steer.as_ref() != Some(&new) {
            self.ai.players[i].steer = Some(new);
        }
        if self.ai.players[i].level != level.min(super::MAX_LEVEL) {
            self.set_ai(player, level);
        }
        if self.ai.players[i].blind() {
            self.ai_look_around(player);
        }
    }

    /// The level that counts for what the original gives its computer players
    /// (`what`: one of `dial::FAIR_…`); 0: nothing, like people.
    pub(crate) fn ai_bonus_level(&self, player: u8, what: i32) -> u8 {
        match self.ai.players.get(usize::from(player).wrapping_sub(1)) {
            Some(p) if what == dial::FAIR_MINES && p.level > 1 && !p.fair(what) && p.digs_like_people(self) => 1,
            Some(p) if !p.fair(what) => p.level,
            _ => 0,
        }
    }

    /// People of a player change places where they would stand in each other's way: those of
    /// steered players, and all with `Tweaks::make_way`.
    pub(crate) fn makes_way(&self, owner: u8) -> bool {
        self.tweaks.make_way || self.ai.players.get(usize::from(owner).wrapping_sub(1)).is_some_and(|p| p.steer.is_some())
    }

    /// What a carrier has in his hands when his player stops a building site he still brings there.
    /// Computer players stop and go on with their sites all the time: one transport in ten ended
    /// on the way, and boards lay all over their towns. The original's do that to this day.
    pub(crate) fn brings_on(&self, owner: u8) -> bool {
        self.ai.players.get(usize::from(owner).wrapping_sub(1)).is_some_and(|p| p.level > 0 && p.sturdy(self))
    }

    /// Two people of a player have both stood in each other's crowd for a long time: people who
    /// walk in a ring wait for each other for ever unless two of them change places.
    pub(crate) fn in_a_jam(&self, id: Id, other: Id) -> bool {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        let stands = |id: Id| self.entities.settler(id).is_some_and(|s| s.step_start + JAM < self.tick);
        // whoever works on his cell stays there
        let may_go = |id: Id| self.entities.settler(id).is_some_and(|s| s.is_idle() || !matches!(s.walker.state, State::Idle | State::Arrived | State::Failed));
        self.makes_way(owner) && self.entities.get(other).is_some_and(|e| e.alive && e.owner == owner) && stands(id) && stands(other) && may_go(other)
    }

    /// Mark the squares that a player's people see now.
    pub(crate) fn ai_look_around(&mut self, player: u8) {
        let i = usize::from(player) - 1;
        let mut seen = std::mem::take(&mut self.ai.players[i].seen);
        self.ai_see(player, &mut seen);
        self.ai.players[i].seen = seen;
    }

    pub(super) fn ai_see(&self, player: u8, seen: &mut Vec<bool>) {
        let (w, h) = (self.ai.res.w, self.ai.res.h);
        seen.resize((w * h).max(0) as usize, false);
        self.ai_squares_in_sight(player, |x, y| seen[(y * w + x) as usize] = true);
    }

    /// Every square within sight of a player's people, some more than once:
    /// own land, and as far as military buildings and soldiers look.
    pub(crate) fn ai_squares_in_sight(&self, player: u8, mut f: impl FnMut(i32, i32)) {
        let (w, h) = (self.ai.res.w, self.ai.res.h);
        for y in 0..h {
            for x in 0..w {
                if self.ai.res.sq[(y * w + x) as usize].owned_by(player) > 0 {
                    f(x, y);
                }
            }
        }
        for e in self.entities.of(player).filter(|e| e.alive && e.owner == player) {
            let sight = match &e.kind {
                Kind::Settler(s) if !matches!(warrior_type(s.stype), 0 | crate::military::wt::DOOR) && self.on_map(e.id) => 15,
                Kind::Building(b) if b.site.is_none() => match b.btype {
                    bt::LOOKOUT => 45,
                    bt::SMALL_TOWER | bt::BIG_TOWER | bt::CASTLE if self.mil.towers.get(&e.id).is_some_and(|t| t.occupied) => {
                        [35, 40, 45][usize::from(b.btype - bt::SMALL_TOWER)]
                    }
                    _ => continue,
                },
                _ => continue,
            };
            // the middle of a square has to be in sight
            let far = Pos::new(sight, sight);
            let (from, to) = (sq_of(Pos::new(e.pos.x - far.x, e.pos.y - far.y)), sq_of(Pos::new(e.pos.x + far.x, e.pos.y + far.y)));
            for y in from.1.max(0)..=to.1.min(h - 1) {
                for x in from.0.max(0)..=to.0.min(w - 1) {
                    if super::sq_center(x, y).dist(e.pos) <= sight {
                        f(x, y);
                    }
                }
            }
        }
    }

    /// Fighters of `owner` (as in the evaluation of the players) that the
    /// people of `player` see at this moment.
    pub(crate) fn ai_fighters_in_sight(&self, player: u8, owner: u8) -> i32 {
        self.ai_soldiers_in_sight(player).get(usize::from(owner)).map_or(0, |s| s.1)
    }

    /// Soldiers that the people of `player` see at this moment, by owner: how
    /// many, and their weight in the evaluation of the players.
    pub fn ai_soldiers_in_sight(&self, player: u8) -> Vec<(u32, i32)> {
        let w = self.ai.res.w;
        let mut now = vec![false; self.ai.res.sq.len()];
        self.ai_squares_in_sight(player, |x, y| now[(y * w + x) as usize] = true);
        let mut sum = vec![(0, 0); self.players.len() + 1];
        for (&id, u) in self.mil.units.iter().filter(|(_, u)| u.recruit.is_none()) {
            let Some(e) = self.entities.get(id).filter(|e| e.alive && e.uid == u.uid) else { continue };
            let (x, y) = sq_of(e.pos);
            let weight = self.entities.settler(id).map_or(0, |s| super::mil::weight(s.stype));
            if weight > 0 && now.get((y * w + x) as usize) == Some(&true)
                && let Some(s) = sum.get_mut(usize::from(e.owner))
            {
                *s = (s.0 + 1, s.1 + weight);
            }
        }
        sum
    }
}

/// What whoever steers it wants to know about it.
impl PlayerAi {
    /// Its soldiers are on their way to an enemy, or fight there.
    pub fn is_attacking(&self) -> bool {
        self.mil.as_ref().is_some_and(|m| m.attack.state != 0)
    }

    /// Buildings of a type that have a place but nobody who could work in them yet, as long as there is so much to
    /// build with that a plan need not wait for their tools: it goes on, and they come when the tools are there.
    pub fn put_off(&self, btype: u16) -> usize {
        let c = &self.census;
        let plenty = [good::BOARD, good::STONE].iter().all(|k| c.stock(*k) >= SCARCE) && c.settlers(crate::ids::settler::CARRIER) >= IDLE_HANDS;
        let few = c.buildings.iter().filter(|x| !x.built && !bt::is_tower(x.btype)).count() < IDLE_SITES;
        if plenty && few { self.eco.as_ref().map_or(0, |e| e.planned(btype)) } else { 0 }
    }

    /// Buildings it was told to have ([`Steer::wants`]) and has just found no place for.
    pub fn without_place(&self) -> impl Iterator<Item = u16> {
        self.eco.iter().flat_map(|e| e.no_place.iter().map(|x| x.0))
    }
}

impl EcoAi {
    /// Ask the planner for the next building that is wanted, one at a time.
    pub(super) fn want_buildings(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        self.hurry(g, player, pa);
        self.give_back(g, player, pa);
        if let Some((btype, id)) = self.wanted {
            let Some(found) = self.take_result(id) else { return };
            self.wanted = None;
            if !found {
                self.no_place.push((btype, g.tick));
                // more land may have what this land has not
                if pa.steer.is_some() || !(bt::is_tower(btype) || btype == b::STONECUTTER) {
                    self.look_for_land(pa, btype);
                }
            }
        }
        self.no_place.retain(|x| x.1 + NO_PLACE > g.tick);
        if let Some((btype, goal)) = self.next_wanted(g, player, pa) {
            self.wanted = Some((btype, self.request(goal)));
        }
    }

    /// The building it asks for next, and where.
    fn next_wanted(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<(u16, Goal)> {
        let near = |btype: u16, at: Option<Pos>| Some((btype, Goal::Near { btype, at: at.unwrap_or(pa.base) }));
        // (nobody would ever make the tools the rest waits for)
        if let Some(btype) = self.next_of_the_poor(g, player, pa) {
            return near(btype, Self::between(pa, btype));
        }
        self.tell_the_store(g, player, pa);
        if let Some(at) = self.next_store(g, pa) {
            return near(crate::ids::building::STORAGEAREA, Some(at));
        }
        if let Some((btype, at)) = self.comes_first(g, player, pa) {
            return near(btype, at);
        }
        let plan = pa.follows_a_plan();
        let next = self.next_it_was_told(g, player, pa)?;
        // (a plan asks for more stonecutters than there are rocks: they would use up the last stones for nothing)
        if plan && next == Some(b::STONECUTTER) && !self.has_rocks_for_more(g, player, pa) {
            self.no_place.push((b::STONECUTTER, g.tick));
            self.look_for_land(pa, b::STONECUTTER);
            return None;
        }
        if plan && next == Some(b::WOODCUTTER) && self.count_all(pa, b::WOODCUTTER) >= FIRST_CUTTERS {
            // (and for more woodcutters than there are trees: a tower at the next wood, and they come all the same)
            if self.lacks_a_wood(g, player, pa) {
                self.look_for_land(pa, b::WOODCUTTER);
            }
            // (two of its next woodcutters make room in the middle of the town, before that grows)
            if let Some(at) = self.next_clearing(g, player, pa) {
                return near(b::WOODCUTTER, Some(at));
            }
        }
        let btype = match next {
            Some(btype) => btype,
            None => match self.clearing_or_fort(g, player, pa) {
                Some((btype, at)) => return near(btype, Some(at)),
                None => self.next_to_grow(g, player, pa)?,
            },
        };
        if btype == bt::SMALL_TOWER {
            // these are for the border: that is what expansion does
            if !self.tower_underway(pa) {
                self.start_expansion(-5, 0);
            }
            return None;
        }
        // the first ones of a brewery stand together where the ground is good for its farm
        let tribe = g.tribe_of(player);
        let (drink, _) = super::eco::drink(tribe);
        let brewing = super::eco::chain(drink, tribe);
        if btype != b::GRAINFARM && brewing.contains(&btype) && brewing.iter().filter(|t| **t != b::GRAINFARM).all(|t| self.count_all(pa, *t) == 0) {
            return Some((btype, Goal::Chain { good: drink, target: None }));
        }
        near(btype, Self::between(pa, btype).or_else(|| Self::beside(tribe, btype).into_iter().find_map(|t| Self::mean_pos(pa, t))))
    }

    /// What comes before everything it was told to have: stones, those that lie about first, and without a plan also
    /// its mines, its barracks and its first castle.
    fn comes_first(&self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<(u16, Option<Pos>)> {
        let begun = |t: u16| self.planned(t) > 0 || pa.census.buildings.iter().any(|x| !x.built && x.btype == t);
        // (a plan says when it is time for the next one, unless there is nothing left to build with)
        let plan = pa.follows_a_plan();
        let waits = plan && pa.census.stock(good::STONE) >= NOTHING;
        if !begins(pa) && !begun(b::STONECUTTER) && !waits && self.wants_stonecutter(g, player, pa) {
            return Some((b::STONECUTTER, None));
        }
        let near_one_of = |types: &[u16]| types.iter().find_map(|t| Self::mean_pos(pa, *t));
        if self.count_all(pa, b::STONEMINE) < self.stone_mines(g, player, pa) && !self.no_place.iter().any(|x| x.0 == b::STONEMINE) {
            return Some((b::STONEMINE, near_one_of(&[b::IRONMINE, b::COALMINE])));
        }
        if plan {
            return None;
        }
        if let Some(mine) = self.next_mine(g, pa) {
            if self.hands_left(g, player, pa, mine) > 0 {
                return Some((mine, near_one_of(&[mine, b::COALMINE, b::IRONMINE])));
            }
            // (its people need a pickaxe first)
            if pa.census.built(b::TOOLSMITH) > 0 && g.players[usize::from(player) - 1].tool_orders[usize::from(good::PICKAXE)] == 0 {
                g.ai_cmd(player, Command::SetToolOrder { player, good: good::PICKAXE, count: 1 });
            }
        }
        // (a busy town always has as many sites as it may have: its next barracks and its first castle would never
        // have their turn)
        if self.wants_barracks(g, pa) {
            return Some((b::BARRACKS, Self::mean_pos(pa, b::WEAPONSMITH)));
        }
        let fort = if self.forts(pa) == [0; 2] { self.next_fort(g, player, pa) } else { None };
        fort.map(|(btype, at)| (btype, Some(at)))
    }

    /// The next of the buildings it was told to have, or what the town needs before that. `Some(None)`: something of
    /// its own can have its turn; `None`: nothing now.
    fn next_it_was_told(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> Option<Option<u16>> {
        let plan = pa.follows_a_plan();
        // (what an easy or a normal one has planned for tools that nobody makes yet does not keep everything else waiting, too)
        let in_vain = |e: &Entry| matches!(e, Entry::Site(s) if s.state == 1 && self.lacks_a_tool(g, player, pa, s.btype));
        let waiting = if pa.is_original() { self.entries.iter().filter(|(_, e)| in_vain(e)).count() } else { 0 };
        let sites = pa.census.sites() + self.unplaced() - waiting;
        if sites >= most_sites_for(g, player, pa, b::WOODCUTTER) {
            return None;
        }
        let only_material = sites >= most_sites(g, pa);
        let tribe = g.tribe_of(player);
        let spent = self.spent(g, player, pa);
        let there = |t: u16| self.count_all(pa, t).saturating_sub(if t == b::STONECUTTER { spent } else { 0 });
        let lacks = |t: u16, n: u16| there(t) < usize::from(n) && !self.no_place.iter().any(|x| x.0 == t) && info(g, tribe, t).is_some();
        let lacking: Vec<u16> = pa.steer.iter().flat_map(|s| &s.wants).filter(|w| lacks(w.0, w.1) && (!only_material || brings_material(w.0))).map(|w| w.0).collect();
        if only_material && lacking.is_empty() {
            return None;
        }
        // (what is short in a town with a plan comes first, and what lies about in heaps can wait)
        let need = if only_material { None } else { self.next_ornament(g, player, pa).or_else(|| self.next_by_need(g, player, pa)) };
        let can_begin = |t: u16| Self::is_of_use(g, pa, t) && !pa.has_heaps(t) && !(plan && self.lacks_a_tool(g, player, pa, t));
        let next = need.or_else(|| lacking.iter().copied().find(|&t| can_begin(t)));
        if next.is_none() && (only_material || plan && self.pass_over(g, player, pa, &lacking)) {
            return None;
        }
        Some(next)
    }

    /// What cannot be begun now does not hold up the rest of the plan: what lacks a tool before there is a toolsmith,
    /// and when hardly anything is being built also what would have nothing to do. Whether there was any of it.
    fn pass_over(&mut self, g: &Game, player: u8, pa: &PlayerAi, lacking: &[u16]) -> bool {
        let sites = pa.census.buildings.iter().filter(|x| !x.built && !bt::is_tower(x.btype)).count();
        let idle = pa.census.stock(good::BOARD) >= SCARCE && sites < 2;
        let before = self.no_place.len();
        for &t in lacking {
            if (idle || pa.has_heaps(t) || self.lacks_a_tool(g, player, pa, t)) && !self.no_place.iter().any(|x| x.0 == t) {
                self.no_place.push((t, g.tick));
            }
        }
        self.no_place.len() > before
    }

    /// Room in the middle of the town, or a castle. Whoever follows a plan makes room only for what has no place.
    fn clearing_or_fort(&self, g: &Game, player: u8, pa: &PlayerAi) -> Option<(u16, Pos)> {
        let room = self.next_clearing(g, player, pa).map(|at| (b::WOODCUTTER, at));
        if pa.follows_a_plan() {
            return room.filter(|_| self.no_place.iter().any(|x| Self::is_of_use(g, pa, x.0) && self.hands_left(g, player, pa, x.0) > 0));
        }
        room.or_else(|| self.next_fort(g, player, pa))
    }

    /// The next tower goes where that building would have a place.
    pub(super) fn look_for_land(&mut self, pa: &PlayerAi, btype: u16) {
        if !self.tower_underway(pa) {
            self.start_expansion(Self::land_for(pa, btype), 0);
        }
    }

    /// What the next land is for when a building of this type has found no place.
    fn land_for(pa: &PlayerAi, btype: u16) -> i32 {
        match btype {
            b::STONEMINE => 80,
            b::COALMINE if pa.follows_a_plan() => 16,
            b::IRONMINE if pa.follows_a_plan() => 32,
            b::GOLDMINE if pa.follows_a_plan() => 48,
            b::STONECUTTER if pa.follows_a_plan() => super::needs::ROCKS,
            b::WOODCUTTER if pa.follows_a_plan() => super::needs::TREES,
            _ => -5,
        }
    }

    /// When boards or stones are short, new land and the building it wants most get theirs
    /// first, as a person would order it; before that whatever everything else depends on.
    ///
    /// As long as a site that comes first has not used up its material nobody else gets any: so
    /// it is never one that stands still, is still being levelled or has got all it needs, and
    /// there is none if there is enough for everybody.
    fn hurry(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        self.look_at_hurried(g, player, pa);
        let sites = || pa.census.buildings.iter().filter(|x| !x.built);
        let stuck = |id: &Id| self.hurried.iter().any(|h| h.id == *id && h.since + STUCK < g.tick);
        let orders = |s: &Site| s.stage >= 3 && Self::lacks(g, s, 0).max(Self::lacks(g, s, 1)) > 0;
        let working = |id: &Id| g.entities.building(*id).is_some_and(|x| x.working && x.site.as_ref().is_some_and(orders)) && !stuck(id);
        let furthest = |t: u16| sites().filter(|x| x.btype == t && working(&x.id)).max_by_key(|x| (x.progress, std::cmp::Reverse(x.uid))).map(|x| x.id);
        let source = Self::source_site(pa);
        self.starved = match self.starved {
            _ if source.is_none() => 0,
            0 => g.tick,
            since => since,
        };
        // (an ornament makes all its soldiers stronger at once: it never waits for its goods)
        let ornaments = || sites().filter(|x| (bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST).contains(&x.btype) && working(&x.id)).map(|x| x.id);
        let first: Vec<Id> = if !is_scarce(pa) {
            ornaments().collect()
        } else if self.alert != 0 {
            furthest(self.alert).into_iter().collect()
        } else if let Some(t) = source {
            furthest(t).into_iter().collect()
        } else if let Some(id) = missing(pa).find_map(|f| furthest(f.0)) {
            vec![id]
        } else if let Some(id) = furthest(b::STONEMINE).filter(|_| pa.census.stock(good::STONE) < SCARCE) {
            vec![id]
        } else if let Some(id) = FIRST_MINES.into_iter().chain(FIRST_SOLDIERS).filter(|t| pa.skill().soon > 0 && pa.census.built(*t) == 0).find_map(furthest) {
            furthest(bt::SMALL_TOWER).into_iter().chain([id]).collect()
        } else if let Some(id) = HOMES.into_iter().rev().find_map(furthest).filter(|_| Self::few_people(g, player, pa)) {
            vec![id]
        } else if let Some(id) = FIRST_BREAD.into_iter().filter(|t| Self::is_one_of_the_first(g, pa, *t)).find_map(furthest) {
            furthest(bt::SMALL_TOWER).into_iter().chain([id]).collect()
        } else {
            let wants = pa.steer.iter().flat_map(|s| &s.wants);
            let want = wants.filter(|w| pa.census.built(w.0) < usize::from(w.1)).find_map(|w| furthest(w.0));
            furthest(bt::SMALL_TOWER).into_iter().chain(ornaments()).chain(want).collect()
        };
        let differs = |id: &Id| g.entities.building(*id).is_some_and(|x| x.site.is_some() && x.priority != first.contains(id));
        let ids: Vec<Id> = sites().map(|x| x.id).filter(differs).collect();
        for id in ids {
            // (the order switches it over: never twice in a tick)
            if !g.ordered().any(|c| matches!(c, Command::SitePriority { id: other } if *other == id)) {
                g.ai_cmd(player, Command::SitePriority { id });
            }
        }
    }

    /// Boards (0), stones (1) or gold (2) that a site still needs and that nobody brings yet.
    pub(super) fn lacks(g: &Game, s: &Site, k: usize) -> u8 {
        let (there, coming) = g.entities.pile(s.piles[k]).map_or((0, 0), |p| (p.amount, p.coming));
        s.cost[k].saturating_sub(s.consumed[k].saturating_add(there).saturating_add(coming))
    }

    /// A site that lacks nothing of what the building against the emergency shall bring.
    pub(super) fn is_no_burden(&self, g: &Game, id: Id) -> bool {
        let scarce = usize::from(matches!(self.alert, b::STONECUTTER | b::STONEMINE));
        g.entities.building(id).and_then(|x| x.site.as_ref()).is_some_and(|s| Self::lacks(g, s, scarce) == 0)
    }

    /// There are no stones (boards) left, and what would bring new ones is a site and lacks
    /// them: its type.
    fn source_site(pa: &PlayerAi) -> Option<u16> {
        let site = |t: &u16| pa.census.buildings.iter().any(|x| !x.built && x.btype == *t);
        if pa.census.stock(good::STONE) < NOTHING
            && let Some(t) = [b::STONEMINE, b::STONECUTTER].into_iter().find(site)
        {
            return Some(t);
        }
        let wood = [b::SAWMILL, b::WOODCUTTER, b::FORESTER];
        let missing = || missing(pa).map(|f| f.0).filter(|t| wood.contains(t));
        let next = if missing().next().is_some() { missing().find(site) } else { [b::FORESTER, b::WOODCUTTER].into_iter().find(site) };
        next.filter(|_| pa.census.stock(good::BOARD) < NOTHING && pa.census.stock(good::LOG) < NOTHING)
    }

    /// It brings what all the other sites wait for: their number does not matter.
    pub(super) fn is_urgent(g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> bool {
        match btype {
            b::STONECUTTER | b::STONEMINE => {
                let site = pa.census.buildings.iter().any(|x| !x.built && matches!(x.btype, b::STONECUTTER | b::STONEMINE));
                pa.census.stock(good::STONE) < SCARCE && !site
            }
            _ if HOMES.contains(&btype) => Self::few_people(g, player, pa),
            bt::CASTLE => pa.has_ways_of_its_own(g) && pa.census.count(btype) == 0,
            _ => Self::is_one_of_the_first(g, pa, btype) && pa.census.count(btype) == 0,
        }
    }

    /// One of the houses its first soldiers and its first bread come from, and none of its kind stands
    /// yet.
    fn is_one_of_the_first(g: &Game, pa: &PlayerAi, btype: u16) -> bool {
        let soon = pa.skill_if_sturdy(g).soon;
        (soon > 0 && FIRST_SOLDIERS.contains(&btype) || soon > 1 && FIRST_BREAD.contains(&btype)) && pa.census.built(btype) == 0
    }

    /// All material of a site is there: whoever finishes it takes nothing from others, and its
    /// builders are out of the way.
    pub(super) fn has_all(g: &Game, id: Id) -> bool {
        let there = |s: &Site, k: usize| s.consumed[k].saturating_add(g.entities.pile(s.piles[k]).map_or(0, |p| p.amount));
        g.entities.building(id).and_then(|b| b.site.as_ref()).is_some_and(|s| s.level_left == 0 && (0..3).all(|k| there(s, k) >= s.cost[k]))
    }

    /// The building against an emergency lacks something that lies in other buildings only: the
    /// one that has most of it is given up, a site if there is one, or else one of many that
    /// bring wood. (Half of what is built in comes back.)
    fn give_back(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let what = match () {
            _ if self.alert != 0 && self.alert_since + STUCK <= g.tick => self.alert,
            _ if self.starved != 0 && self.starved + 2 * STUCK <= g.tick => match Self::source_site(pa) {
                Some(t) => t,
                None => return,
            },
            _ => return,
        };
        let site = |id: Id| g.entities.building(id).and_then(|b| b.site.as_ref());
        let pile = |s: &Site, k: usize| g.entities.pile(s.piles[k]).map_or((0, 0), |p| (p.amount, p.coming));
        let sites = || pa.census.buildings.iter().filter(|x| !x.built).filter_map(|x| Some((x, site(x.id)?)));
        // (without a place for one, the way to such a place is a tower)
        let what = if sites().any(|(x, _)| x.btype == what) { what } else { bt::SMALL_TOWER };
        let furthest = sites().filter(|(x, _)| x.btype == what).max_by_key(|(x, _)| (x.progress, std::cmp::Reverse(x.uid)));
        let needed = furthest.and_then(|(x, s)| {
            let goods = [good::BOARD, good::STONE];
            let lacks = |k: usize| {
                let (there, coming) = pile(s, k);
                s.cost[k] > s.consumed[k].saturating_add(there) && coming == 0 && pa.census.stock(goods[k]) < NOTHING
            };
            (0..2).find(|&k| lacks(k)).map(|k| (x.id, k))
        });
        let Some((needed, k)) = needed else { return };
        let gives = sites().filter(|(x, _)| x.id != needed).map(|(x, s)| (pile(s, k).0 + s.consumed[k] / 2, x.id)).max();
        let tribe = g.tribe_of(player);
        // what comes back of such a building
        let back = |t: u16| info(g, tribe, t).map_or(0, |i| [i.boards, i.stone][k].max(0) / 2);
        let spare = || {
            let many = [b::WOODCUTTER, b::FORESTER, b::SAWMILL].into_iter().map(|t| (pa.census.built(t), t)).max().filter(|m| m.0 > 2 && back(m.1) > 0);
            let second = [b::SAWMILL, b::RES_BIG, b::RES_MEDIUM, b::WOODCUTTER].into_iter().filter(|&t| pa.census.built(t) > 1 && back(t) > 0);
            let what = many.map(|m| m.1).or_else(|| second.max_by_key(|&t| back(t)))?;
            pa.census.buildings.iter().filter(|x| x.built && x.btype == what).max_by_key(|x| x.uid).map(|x| x.id)
        };
        if let Some(id) = gives.filter(|x| x.0 > 0).map(|x| x.1).or_else(spare) {
            g.ai_cmd(player, Command::Demolish { id });
            // (somebody has to pick up what is in it before the next one)
            self.starved = 0;
            self.alert_since = self.alert_since.max((g.tick + PICKED_UP).saturating_sub(STUCK));
        }
    }

    /// How far the sites are that come first. The people who carry something there may be stuck
    /// in a crowd: then it is time for another one, until something happens there again.
    fn look_at_hurried(&mut self, g: &Game, player: u8, pa: &PlayerAi) {
        let look = |s: &Site| {
            let there = |k: usize| g.entities.pile(s.piles[k]).map_or(0, |p| p.amount);
            let piles = (0..3).map(|k| u32::from(there(k))).sum();
            let used = s.consumed.iter().map(|&c| u32::from(c)).sum();
            // waiting for something that nobody has is no reason
            let goods = [good::BOARD, good::STONE, good::GOLDBAR];
            let waits = (0..3).any(|k| s.cost[k] > s.consumed[k].saturating_add(there(k)) && pa.census.stock(goods[k]) < NOTHING);
            ((s.level_left, s.work_done, used, piles), waits)
        };
        self.hurried.retain_mut(|h| {
            let b = g.entities.get(h.id).filter(|e| e.alive && e.uid == h.uid).and_then(|_| g.entities.building(h.id));
            let Some((b, site)) = b.and_then(|b| Some((b, b.site.as_ref()?))) else { return false };
            let (now, waits) = look(site);
            if b.priority && waits || now != h.how_far {
                (h.how_far, h.since) = (now, g.tick);
            }
            b.priority || h.since + STUCK < g.tick
        });
        for x in pa.census.buildings.iter().filter(|x| !x.built && self.hurried.iter().all(|h| h.id != x.id)).collect::<Vec<_>>() {
            if let Some(site) = g.entities.building(x.id).filter(|b| b.priority).and_then(|b| b.site.as_ref())
                && g.entities.get(x.id).is_some_and(|e| e.owner == player && e.uid == x.uid)
            {
                self.hurried.push(Hurried { id: x.id, uid: x.uid, how_far: look(site).0, since: g.tick });
            }
        }
    }

    /// It has begun as many small towers as it can finish and man; more of them
    /// would only take the material from each other.
    pub(super) fn enough_towers(&self, pa: &PlayerAi) -> bool {
        let c = &pa.census;
        let soldiers: u32 = (0u16..).zip(&c.settlers).filter(|(t, _)| super::mil::weight(*t) > 0).map(|(_, n)| n).sum();
        let towers = || c.buildings.iter().filter(|x| x.btype == bt::SMALL_TOWER);
        let open = towers().filter(|x| !c.occupied.iter().any(|o| o.0 == x.id)).count();
        let most = match pa.dial(dial::EXPAND).unwrap_or(100) {
            _ if is_scarce(pa) || begins(pa) => pa.skill().short_towers as usize,
            ..=30 => 4,
            ..=100 => 3,
            _ => 2,
        };
        let troop = pa.dial(dial::TROOP).unwrap_or(0) as usize;
        self.alert != 0 || open >= most || towers().count() + 1 + troop >= soldiers as usize
    }

    /// A building somebody wants need not wait until the usual order of things
    /// allows it.
    pub(super) fn is_wanted(pa: &PlayerAi, btype: u16) -> bool {
        pa.steer.as_ref().is_some_and(|s| s.wants.iter().any(|w| w.0 == btype && usize::from(w.1) > pa.census.built(btype)))
    }
}

/// Side of a square, for whoever draws or counts with them.
pub const SQUARE: i32 = SQ;
