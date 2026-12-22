//! Steering a computer player from outside: other values for its script
//! variables, a few levers the original does not have, and buildings it shall
//! have (`Command::SteerAi`). Whoever gives these orders plays through it: it
//! finds the sites, brings the goods and leads the squads.
//!
//! Without such an order nothing here has any effect.

use super::eco::{EcoAi, ExpEv, Goal, b};
use super::{PlayerAi, SQ, info, sq_of, var};
use crate::entity::{Id, Kind};
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::ids::good;
use crate::military::{bt, warrior_type};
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

    pub const FAIR_MINES: i32 = 1;
    pub const FAIR_STRENGTH: i32 = 2;
    pub const FAIR_SIGHT: i32 = 4;

    pub const ALL: [(u8, i32, i32, i32); 7] = [
        (EXPAND, 5, 10_000, 100),
        (SITES, 1, 40, 15),
        (WAR_GOODS, 0, 400, 100),
        (WAR_TIME, 10, 1000, 100),
        (FAIR, 0, 7, 0),
        (ARMY, 5, 500, 15),
        (HOME, 0, 90, 20),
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
    /// still builds what it needs by itself.
    pub wants: Vec<(u16, u16)>,
}

/// Longer lists are cut.
const MOST_WANTS: usize = 64;
/// A type for which there was no place is left alone this long.
const NO_PLACE: u32 = 14 * 90;
/// So long no tower is tried again towards a square.
const IN_VAIN: u32 = 14 * 300;
/// With fewer boards or stones in stock than this only a few sites are open at a
/// time: many of them would share the little there is, and none gets ready.
const SCARCE: u32 = 12;
const SCARCE_SITES: usize = 5;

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
    matches!(btype, 23 | 27 | 33 | 34 | bt::LOOKOUT | bt::CASTLE | bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST)
}

/// Buildings the site search can find a place for.
pub fn can_want(btype: u16) -> bool {
    super::eco::prod(btype).is_some() || matches!(btype, bt::SMALL_TOWER | bt::BIG_TOWER) || is_extra(btype)
}

impl PlayerAi {
    /// A lever's value, `None` without steering.
    pub(crate) fn dial(&self, d: u8) -> Option<i32> {
        self.steer.as_ref()?.dials.iter().find(|x| x.0 == d).map(|x| x.1)
    }

    fn fair(&self, what: i32) -> bool {
        self.dial(dial::FAIR).is_some_and(|f| f & what != 0)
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
        if i >= self.players.len() || level == 0 || self.tribe_of(player) == crate::military::DARK_TRIBE {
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
            Some(p) if !p.fair(what) => p.level,
            _ => 0,
        }
    }

    /// Mark the squares that a player's people see now.
    pub(crate) fn ai_look_around(&mut self, player: u8) {
        let (w, h) = (self.ai.res.w, self.ai.res.h);
        let i = usize::from(player) - 1;
        let mut seen = std::mem::take(&mut self.ai.players[i].seen);
        seen.resize((w * h).max(0) as usize, false);
        self.ai_squares_in_sight(player, |x, y| seen[(y * w + x) as usize] = true);
        self.ai.players[i].seen = seen;
    }

    /// Every square within sight of a player's people, some more than once:
    /// own land, and as far as military buildings and soldiers look.
    pub(crate) fn ai_squares_in_sight(&self, player: u8, mut f: impl FnMut(i32, i32)) {
        let (w, h) = (self.ai.res.w, self.ai.res.h);
        for y in 0..h {
            for x in 0..w {
                if self.ai.res.sq[(y * w + x) as usize].owner[usize::from(player)] > 0 {
                    f(x, y);
                }
            }
        }
        for e in self.entities.iter().filter(|e| e.alive && e.owner == player) {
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

    /// Buildings it was told to have ([`Steer::wants`]) and has just found no place for.
    pub fn without_place(&self) -> impl Iterator<Item = u16> {
        self.eco.iter().flat_map(|e| e.no_place.iter().map(|x| x.0))
    }
}

impl EcoAi {
    /// Ask the planner for the next building that is wanted, one at a time.
    pub(super) fn want_buildings(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) {
        self.hurry(g, player, pa);
        if let Some((btype, id)) = self.wanted {
            let Some(found) = self.take_result(id) else { return };
            self.wanted = None;
            if !found {
                self.no_place.push((btype, g.tick));
                // more land may have what this land has not
                if !self.expansion_running() {
                    self.start_expansion(-5, 0);
                }
            }
        }
        self.no_place.retain(|x| x.1 + NO_PLACE > g.tick);
        let Some(steer) = &pa.steer else { return };
        let scarce = [good::BOARD, good::STONE].iter().any(|k| pa.census.stock(*k) < SCARCE);
        let most = pa.dial(dial::SITES).unwrap_or(15) as usize;
        if pa.census.sites() + self.unplaced() >= if scarce { most.min(SCARCE_SITES) } else { most } {
            return;
        }
        let tribe = g.tribe_of(player);
        let next = steer.wants.iter().find(|&&(t, n)| {
            self.count_all(pa, t) < usize::from(n) && !self.no_place.iter().any(|x| x.0 == t) && info(g, tribe, t).is_some()
        });
        let Some(&(btype, _)) = next else { return };
        if btype == bt::SMALL_TOWER {
            // these are for the border: that is what expansion does
            if !self.expansion_running() {
                self.start_expansion(-5, 0);
            }
            return;
        }
        let of = match btype {
            b::FORESTER => b::WOODCUTTER,
            b::SAWMILL => b::WOODCUTTER,
            b::MILL | b::RANCH => b::GRAINFARM,
            b::BAKERY => b::MILL,
            b::SLAUGHTER => b::RANCH,
            b::SMELTIRON | b::SMELTGOLD => b::COALMINE,
            b::WEAPONSMITH | b::TOOLSMITH => b::SMELTIRON,
            b::BARRACKS => b::WEAPONSMITH,
            _ => btype,
        };
        let at = Self::mean_pos(pa, of).unwrap_or(pa.base);
        self.wanted = Some((btype, self.request(Goal::Near { btype, at })));
    }

    /// New land and the building it wants most get their material first, as a
    /// person would order it.
    fn hurry(&self, g: &mut Game, player: u8, pa: &PlayerAi) {
        let site = |t: u16| pa.census.buildings.iter().filter(move |x| x.btype == t && !x.built);
        let want = pa.steer.iter().flat_map(|s| &s.wants).find(|w| pa.census.built(w.0) < usize::from(w.1) && site(w.0).next().is_some());
        let first = want.and_then(|w| site(w.0).max_by_key(|x| (x.progress, std::cmp::Reverse(x.uid))));
        let waits = |id: &Id| g.entities.building(*id).is_some_and(|x| x.site.is_some() && !x.priority);
        let ids: Vec<Id> = site(bt::SMALL_TOWER).chain(first).map(|x| x.id).filter(waits).collect();
        for id in ids {
            // (the order switches it over: never twice in a tick)
            if !g.ai.queue.iter().any(|q| matches!(q.1, Command::SitePriority { id: other } if other == id)) {
                g.ai_cmd(player, Command::SitePriority { id });
            }
        }
    }

    /// No tower fits towards the square an expansion aims at: on to the next one.
    /// `false`: there is none.
    pub(super) fn elsewhere(&mut self, g: &Game, x: &mut ExpEv) -> bool {
        self.in_vain.retain(|v| v.1 + IN_VAIN > g.tick);
        self.in_vain.extend(x.aim.take().map(|s| (s, g.tick)));
        self.leave_out_vain(g, &mut x.conc);
        !x.conc.is_empty()
    }

    /// Neighbours of such a square have the same border squares.
    pub(super) fn leave_out_vain(&self, g: &Game, conc: &mut Vec<((i32, i32), u32)>) {
        let near = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1;
        conc.retain(|c| !self.in_vain.iter().any(|v| v.1 + IN_VAIN > g.tick && near(v.0, c.0)));
    }

    /// A building somebody wants need not wait until the usual order of things
    /// allows it.
    pub(super) fn is_wanted(pa: &PlayerAi, btype: u16) -> bool {
        pa.steer.as_ref().is_some_and(|s| s.wants.iter().any(|w| w.0 == btype && usize::from(w.1) >= pa.census.count(btype)))
    }
}

/// Side of a square, for whoever draws or counts with them.
pub const SQUARE: i32 = SQ;
