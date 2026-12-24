//! The computer player of the Dark Tribe on campaign maps. It has no economy of goods: its
//! gardeners turn the land dark, square by square around the temple, dark squares get mushroom
//! farms, soldiers guard the farms and go along with gardeners and shamans, and from time to time
//! shamans set out, on foot or in the manakopter, to enslave the enemy's people, to let fields rot
//! and to steal boards and iron. (What its temple makes: `dark/ai.rs`.)

use super::{PlayerAi, SQ, mil::MilAi, sq_of, var};
use crate::dark::{DARK_GARDENER, SHAMAN, bt};
use crate::entity::{Id, Kind};
use crate::game::{Command, Game, TICKS_PER_SECOND};
use crate::grid::{DIRS, Pos, Spiral};
use crate::ids::good;
use crate::military::{warrior_type, wt};
use crate::world::flag;
use serde::{Deserialize, Serialize};
use wusel_players::Players;

const MINUTE: u32 = 60 * TICKS_PER_SECOND;
/// Ticks between two looks of an agent.
const PERIOD: u32 = 100;
/// Gardeners or shamans in a group.
const GROUP: usize = 3;
/// Swordsmen and bowmen a squad takes at a time.
const SWORDSMEN: usize = 10;
const BOWMEN: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupKind {
    Squad,
    Gardeners,
    Shamans,
}

/// What a group was told last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupOrder {
    #[default]
    None,
    /// Go to `goal`.
    Walk,
    /// Gardeners: work around `goal`. Shamans: do harm there.
    Work,
    /// Shamans: gather out of the enemy's sight.
    Sneak,
    /// Squad: go along with the group it belongs to.
    Escort,
    /// Get into the manakopter.
    Board,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: u32,
    pub kind: GroupKind,
    pub members: Vec<(Id, u32)>,
    /// The squad that goes along with it, or the group a squad goes along with (0: none).
    pub with: u32,
    pub order: GroupOrder,
    pub goal: Pos,
    /// When it got its last order, and (gardeners) its last place from the list.
    pub ordered: u32,
    pub placed: u32,
    /// Somebody joined it since.
    pub fresh: bool,
    /// On an attack.
    pub mission: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Raid {
    #[default]
    Idle,
    /// Looks for a target; the manakopter waits for its passengers.
    Prepare,
    /// On the way.
    Go,
    /// The manakopter lets them out.
    Land,
    AtWork,
    /// Back into the manakopter.
    Board,
    Return,
    Home,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TribeAi {
    pub groups: Vec<Group>,
    pub next_group: u32,
    /// When the agents look again: squads, gardeners, shamans, farms, halls, attack.
    pub due: [u32; 6],
    /// Places to turn dark, and which squares they come from: only those within `radius` squares
    /// of the temple's, one after the other.
    pub places: Vec<Pos>,
    pub cursor: u32,
    pub radius: i32,
    /// Dark squares without room for a farm, and how many squares were dark then.
    pub full: Vec<(i32, i32)>,
    pub dark_squares: u32,
    /// The attack: how far it is, on whom (player numbers less one), with how many groups, where,
    /// by air, and when the next one may begin.
    pub raid: Raid,
    pub against: Players,
    pub strength: u32,
    pub target: Pos,
    pub flies: bool,
    pub next_raid: u32,
    /// When the last manakopter was made.
    pub kopter_made: u32,
}

/// A square's land.
#[derive(Clone, Copy, Default)]
struct Land {
    dark: u16,
    /// Green land that can turn dark.
    green: u16,
}

mod agent {
    pub const SQUADS: usize = 0;
    pub const GARDENERS: usize = 1;
    pub const SHAMANS: usize = 2;
    pub const FARMS: usize = 3;
    pub const HALLS: usize = 4;
    pub const ATTACK: usize = 5;
}

impl Game {
    /// A computer player leads this Dark Tribe (its people do nothing on their own).
    pub(crate) fn tribe_is_led(&self, player: u8) -> bool {
        self.ai.players.get(usize::from(player.wrapping_sub(1))).is_some_and(|p| p.tribe.is_some())
    }
}

impl TribeAi {
    pub fn new(g: &mut Game, pa: &PlayerAi) -> Self {
        let mut t = TribeAi { next_group: 1, ..Default::default() };
        t.end_raid(g, pa);
        t
    }

    pub fn execute(&mut self, g: &mut Game, player: u8, pa: &mut PlayerAi) {
        // everything hangs on the temple (or the fortress)
        let seats = [bt::DARK_TEMPLE, bt::FORTRESS];
        let Some(seat) = seats.iter().find_map(|&t| g.dark_buildings_of(player, &[t]).first().copied()) else {
            return;
        };
        let Some(base) = super::building_offset(g, seat, false) else {
            return;
        };
        pa.base = base;
        for k in 0..self.due.len() {
            if self.due[k] > g.tick {
                continue;
            }
            let wait = match k {
                agent::SQUADS => self.squads(g, player, pa),
                agent::GARDENERS => self.gardeners(g, player, seat),
                agent::SHAMANS => self.shamans(g, player, pa),
                agent::FARMS => self.farms(g, player, pa, seat),
                agent::HALLS => self.halls(g, player, pa),
                _ => self.attack(g, player, pa),
            };
            self.due[k] = g.tick + if wait == 0 { PERIOD } else { wait };
        }
        if g.tick % 16 == u32::from(player) % 16 {
            self.escort(g, player);
        }
    }

    // ------------------------------------------------------------ groups

    fn index(&self, id: u32) -> Option<usize> {
        self.groups.iter().position(|x| x.id == id && id != 0)
    }

    fn new_group(&mut self, g: &Game, kind: GroupKind) -> usize {
        let id = self.next_group;
        self.next_group += 1;
        self.groups.push(Group {
            id,
            kind,
            members: Vec::new(),
            with: 0,
            order: GroupOrder::None,
            goal: Pos::default(),
            ordered: g.tick,
            placed: 0,
            fresh: false,
            mission: false,
        });
        self.groups.len() - 1
    }

    /// Take out who is gone; groups without anybody are given up.
    fn tidy(&mut self, g: &Game, player: u8) {
        for x in &mut self.groups {
            x.members.retain(|&(id, uid)| {
                g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid && e.owner == player)
            });
        }
        self.groups.retain(|x| !x.members.is_empty());
        let ids: Vec<u32> = self.groups.iter().map(|x| x.id).collect();
        for x in &mut self.groups {
            if !ids.contains(&x.with) {
                x.with = 0;
                if x.kind == GroupKind::Squad && x.order == GroupOrder::Escort {
                    x.order = GroupOrder::None;
                }
            }
        }
    }

    fn ids(x: &Group) -> Vec<Id> {
        x.members.iter().map(|m| m.0).collect()
    }

    /// Where a group is: its first member's place.
    fn place(g: &Game, x: &Group) -> Option<Pos> {
        let id = x.members.iter().map(|m| m.0).find(|&id| g.on_map(id))?;
        g.entities.get(id).map(|e| e.pos)
    }

    fn walking(g: &Game, x: &Group) -> bool {
        x.members.iter().any(|m| g.unit(m.0).is_some_and(|u| !u.inside && u.dest.is_some()))
    }

    fn tell(&mut self, g: &mut Game, player: u8, i: usize, order: GroupOrder, goal: Pos) {
        let ids = Self::ids(&self.groups[i]);
        if !g.world.inside(goal) {
            return;
        }
        let x = &mut self.groups[i];
        (x.order, x.goal, x.ordered) = (order, goal, g.tick);
        let command = match (x.kind, order) {
            (GroupKind::Gardeners, _) => Command::DarkWork { player, ids, at: goal },
            (GroupKind::Shamans, GroupOrder::Work) => {
                // a pile or a field there: they know what to do with it
                if let Some((spell, at)) = g.shaman_task(player, goal) {
                    for shaman in ids {
                        g.ai_cmd(player, Command::DarkShamanCast { shaman, spell, at });
                    }
                    return;
                }
                Command::MoveUnits { player, ids, to: goal, flags: 0 }
            }
            _ => Command::MoveUnits { player, ids, to: goal, flags: 0 },
        };
        g.ai_cmd(player, command);
    }

    /// Its people who are in no group yet, by kind.
    fn free_people(&self, g: &Game, player: u8, f: impl Fn(u16) -> bool) -> Vec<(Id, u32, Pos)> {
        let kept = g.has_script_units(player) && g.script_calls_units();
        g.entities
            .of(player)
            .filter(|e| e.alive && e.owner == player)
            .filter(|e| matches!(&e.kind, Kind::Settler(s) if s.visible && f(s.stype)))
            .filter(|e| g.on_map(e.id) && g.unit(e.id).is_none_or(|u| u.free()))
            .filter(|e| !(kept && g.is_script_new_unit(player, e.id)))
            .filter(|e| !self.groups.iter().any(|x| x.members.contains(&(e.id, e.uid))))
            .map(|e| (e.id, e.uid, e.pos))
            .collect()
    }

    /// Gardeners or shamans fill the groups there are, then new ones.
    fn fill(&mut self, g: &Game, player: u8, kind: GroupKind, stype: u16) {
        for (id, uid, _) in self.free_people(g, player, |t| t == stype) {
            let room = |x: &Group| x.kind == kind && x.members.len() < GROUP && !x.mission;
            let i = self.groups.iter().position(room).unwrap_or_else(|| self.new_group(g, kind));
            self.groups[i].members.push((id, uid));
            self.groups[i].fresh = true;
        }
    }

    /// The nearest free swordsmen and bowmen join a squad.
    fn recruit(&mut self, g: &Game, player: u8, i: usize, at: Pos) {
        for (kind, n) in [(wt::SWORD, SWORDSMEN), (wt::BOW, BOWMEN)] {
            let mut free = self.free_people(g, player, |t| warrior_type(t) == kind);
            free.sort_by_key(|u| (u.2.dist(at), u.0));
            self.groups[i].members.extend(free.iter().take(n).map(|u| (u.0, u.1)));
        }
    }

    fn squads(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) -> u32 {
        self.tidy(g, player);
        self.fill(g, player, GroupKind::Gardeners, DARK_GARDENER);
        self.fill(g, player, GroupKind::Shamans, SHAMAN);
        let soldier = |t: u16| matches!(warrior_type(t), wt::SWORD | wt::BOW);
        if !self.free_people(g, player, soldier).is_empty() {
            let squads = self.groups.iter().filter(|x| x.kind == GroupKind::Squad).count();
            let others = self.groups.len() - squads;
            if squads < others + 1 {
                let i = self.new_group(g, GroupKind::Squad);
                self.recruit(g, player, i, pa.base);
            } else {
                let small = (0..self.groups.len())
                    .filter(|&i| self.groups[i].kind == GroupKind::Squad && !self.groups[i].mission)
                    .min_by_key(|&i| self.groups[i].members.len());
                if let Some(i) = small {
                    let at = Self::place(g, &self.groups[i]).unwrap_or(pa.base);
                    self.recruit(g, player, i, at);
                }
            }
            self.groups.retain(|x| !x.members.is_empty());
        }
        if g.dark_player_ref(player).is_some_and(|p| p.ignore_fighters) {
            return 0;
        }
        for kind in [GroupKind::Gardeners, GroupKind::Shamans] {
            loop {
                let alone = |x: &Group, k: GroupKind| x.kind == k && x.with == 0 && !x.mission;
                let charge = self.groups.iter().position(|x| alone(x, kind));
                let squad = self.groups.iter().position(|x| alone(x, GroupKind::Squad));
                let (Some(c), Some(s)) = (charge, squad) else {
                    break;
                };
                self.groups[c].with = self.groups[s].id;
                self.groups[s].with = self.groups[c].id;
                self.groups[s].order = GroupOrder::Escort;
                self.groups[s].goal = Pos::default();
            }
        }
        for i in 0..self.groups.len() {
            let x = &self.groups[i];
            if x.kind != GroupKind::Squad || x.with != 0 {
                continue;
            }
            if x.ordered + g.rng.next() % 512 + 500 > g.tick {
                continue;
            }
            let Some(at) = Self::place(g, &self.groups[i]) else {
                continue;
            };
            if let Some(farm) = Self::choose_farm(g, player, pa.base, at, 50) {
                self.tell(g, player, i, GroupOrder::Walk, farm);
            }
        }
        0
    }

    /// The farm that needs somebody most: one with enemies and no friends near, not far from
    /// home, not the one they stand at. Its ensign.
    fn choose_farm(g: &mut Game, player: u8, base: Pos, from: Pos, away: i32) -> Option<Pos> {
        const NEAR: i32 = 15;
        let sector = g.tiling().sector(&g.world, from);
        if sector == 0 {
            return None;
        }
        let units = MilAi::units(g);
        let mut best: Option<(i32, Pos)> = None;
        for farm in g.dark_buildings_of(player, &[bt::MUSHROOM_FARM]) {
            let Some(at) = super::building_offset(g, farm, false) else {
                continue;
            };
            if g.tiling().sector(&g.world, at) != sector {
                continue;
            }
            let friends = MilAi::influence(&units, at, 32, |o| !g.enemies(player, o));
            let foes = MilAi::influence(&units, at, 32, |o| g.enemies(player, o));
            let (d, home) = (at.dist(from), at.dist(base));
            let mut v = (g.rng.next() % 32) as i32 - d - friends / 2 + 4 * foes - home / 8;
            if d < NEAR {
                v -= 8 * (NEAR - d);
            }
            if friends <= 16 && foes > 0 {
                v += 50 + (50 - home).max(0);
            }
            if home > away {
                v -= 32 * (home - away);
            }
            if best.is_none_or(|b| v > b.0) {
                best = Some((v, at));
            }
        }
        best.map(|b| b.1)
    }

    /// Squads stay with those they protect.
    fn escort(&mut self, g: &mut Game, player: u8) {
        let mut units = None;
        for i in 0..self.groups.len() {
            let x = &self.groups[i];
            if x.kind != GroupKind::Squad || x.order != GroupOrder::Escort {
                continue;
            }
            let Some(c) = self.index(x.with) else {
                continue;
            };
            let (Some(at), Some(to)) = (Self::place(g, x), Self::place(g, &self.groups[c])) else {
                continue;
            };
            let sector = |p: Pos| g.tiling().sector(&g.world, p);
            if sector(at) != sector(to) {
                continue;
            }
            if x.goal != Pos::default() {
                let d = x.goal.dist(to);
                let foes = |units: &mut Option<Vec<_>>| {
                    let u = units.get_or_insert_with(|| MilAi::units(g));
                    MilAi::influence(u, to, 32, |o| g.enemies(player, o)) > 0
                };
                if d <= 6 || d <= 12 && !foes(&mut units) {
                    continue;
                }
            }
            self.tell(g, player, i, GroupOrder::Escort, to);
        }
    }

    // ------------------------------------------------------------ land

    fn land(g: &Game, sx: i32, sy: i32) -> Land {
        let mut l = Land::default();
        for y in sy * SQ..(sy + 1) * SQ {
            for x in sx * SQ..(sx + 1) * SQ {
                let p = Pos::new(x, y);
                if g.is_dark(p) {
                    l.dark += 1;
                } else if g.may_darken(p) && !beach(g, p) {
                    l.green += 1;
                }
            }
        }
        l
    }

    /// The land of all squares.
    fn squares(g: &Game) -> (i32, Vec<Land>) {
        let (w, h) = g.world.squares(SQ);
        (w, (0..w * h).map(|k| Self::land(g, k % w, k / w)).collect())
    }

    /// Squares with dark and with green land, and green ones next to one that is all dark.
    fn work_squares(w: i32, land: &[Land]) -> Vec<(i32, i32)> {
        let h = land.len() as i32 / w.max(1);
        let at = |x: i32, y: i32| (0..w).contains(&x).then(|| land.get((y * w + x) as usize)).flatten();
        (0..w * h)
            .map(|k| (k % w, k / w))
            .filter(|&(x, y)| {
                let l = land[(y * w + x) as usize];
                let done = |&(dx, dy): &(i32, i32)| {
                    y + dy >= 0 && at(x + dx, y + dy).is_some_and(|n| n.dark > 0 && n.green == 0)
                };
                l.green > 0 && (l.dark > 0 || DIRS.iter().any(done))
            })
            .collect()
    }

    /// Keep the list of places to turn dark filled.
    fn find_places(&mut self, g: &Game, seat: Id) {
        const MANY: usize = 20;
        self.places.retain(|&p| !g.is_dark(p));
        if self.places.len() >= MANY / 2 {
            return;
        }
        let Some(home) = g.entities.get(seat).map(|e| sq_of(e.pos)) else {
            return;
        };
        let (w, land) = Self::squares(g);
        let work = Self::work_squares(w, &land);
        if work.is_empty() {
            return;
        }
        let far = |s: (i32, i32)| Pos::new(s.0, s.1).dist(Pos::new(home.0, home.1));
        while self.places.len() < MANY {
            // the next square near enough, else a little further
            let n = work.len() as u32;
            let next = (1..=n).map(|k| (self.cursor + k) % n).find(|&k| far(work[k as usize]) <= self.radius);
            let Some(next) = next else {
                if self.radius >= 100 {
                    return;
                }
                self.radius += 1;
                continue;
            };
            self.cursor = next;
            let Some(p) = self.place_in(g, work[next as usize]) else {
                return;
            };
            self.places.push(p);
        }
    }

    /// The first green cell of a square with more than four dark ones around it, else with one.
    fn place_in(&self, g: &Game, (sx, sy): (i32, i32)) -> Option<Pos> {
        let mut some = None;
        for y in sy * SQ..(sy + 1) * SQ {
            for x in sx * SQ..(sx + 1) * SQ {
                let p = Pos::new(x, y);
                if !g.world.inside(p) || g.world.flag(p, flag::DARK | flag::BLOCKED) || self.places.contains(&p) {
                    continue;
                }
                let dark = DIRS.iter().filter(|&&(dx, dy)| g.is_dark(p.offset(dx, dy))).count();
                if dark > 4 {
                    return Some(p);
                }
                if dark > 0 && some.is_none() {
                    some = Some(p);
                }
            }
        }
        some
    }

    fn gardeners(&mut self, g: &mut Game, player: u8, seat: Id) -> u32 {
        for i in 0..self.groups.len() {
            if self.groups[i].kind != GroupKind::Gardeners {
                continue;
            }
            let Some(at) = Self::place(g, &self.groups[i]) else {
                continue;
            };
            let x = &self.groups[i];
            if !x.fresh && x.placed != 0 && x.placed + 1000 > g.tick && x.order == GroupOrder::Work {
                if x.placed + 250 <= g.tick && x.ordered + 250 <= g.tick {
                    if let Some(p) = green_border(g, x.goal) {
                        self.tell(g, player, i, GroupOrder::Work, p);
                    }
                }
                continue;
            }
            self.groups[i].fresh = false;
            self.groups[i].placed = g.tick;
            self.find_places(g, seat);
            if self.places.is_empty() {
                continue;
            }
            let p = self.places.remove(0);
            let d = green_border(g, p).unwrap_or(p).dist(at);
            if d > 5 {
                self.groups[i].placed += 12 * d as u32;
            }
            self.tell(g, player, i, GroupOrder::Work, p);
        }
        0
    }

    fn farms(&mut self, g: &mut Game, player: u8, pa: &PlayerAi, seat: Id) -> u32 {
        let farms = g.mushroom_farms(player) as i64;
        if farms == 0 {
            return 1000;
        }
        let per_hour = i64::from(pa.var(var::DT_MAX_FARMS_PER_HOUR));
        let most = i64::from(pa.var(var::DT_MAX_FARMS_BASE)) + per_hour * i64::from(g.tick) / i64::from(60 * MINUTE);
        if per_hour > 0 && most > 0 && farms >= most {
            return 0;
        }
        let Some(at) = self.farm_place(g, player, pa, seat) else {
            return 0;
        };
        g.ai_cmd(player, Command::Build { player, btype: bt::MUSHROOM_FARM, at });
        let delay = g.ai_cfg("DTMushroomFarmDelay", 300).clamp(1, 3600) as u32;
        TICKS_PER_SECOND * delay + g.rng.next() % 128
    }

    /// Room for a farm: in the dark square nearest to the temple that has none yet.
    fn farm_place(&mut self, g: &Game, player: u8, pa: &PlayerAi, seat: Id) -> Option<Pos> {
        #[derive(Clone, Copy, PartialEq)]
        enum Use {
            Nothing,
            Free,
            Farm,
            Taken,
        }
        let (w, land) = Self::squares(g);
        let is_dark = |l: &Land| l.dark > 0 && l.green == 0;
        let dark = land.iter().filter(|l| is_dark(l)).count() as u32;
        if dark != self.dark_squares {
            self.dark_squares = dark;
            self.full.clear();
        }
        let mut uses: Vec<Use> = land.iter().map(|l| if is_dark(l) { Use::Nothing } else { Use::Free }).collect();
        let index = |(x, y): (i32, i32)| (y * w + x) as usize;
        let home = g.entities.get(seat).map(|e| e.pos)?;
        for id in g.dark_buildings_of(player, &[bt::MUSHROOM_FARM]) {
            let (x, y) = sq_of(g.entities.get(id)?.pos);
            uses[index((x, y))] = Use::Taken;
            if let Some(below) = uses.get_mut(index((x, y + 1))).filter(|u| **u != Use::Taken) {
                *below = Use::Free;
            }
        }
        uses[index(sq_of(home))] = Use::Taken;
        let busy = |u: Option<&Use>| u.is_some_and(|&u| u == Use::Farm || u == Use::Taken);
        for k in 0..uses.len() {
            let above = k.checked_sub(w as usize).and_then(|k| uses.get(k));
            if uses[k] == Use::Nothing && !busy(above) && !busy(uses.get(k + w as usize)) {
                uses[k] = Use::Farm;
            }
        }
        let sq = |k: usize| (k as i32 % w, k as i32 / w);
        let halls = g.dark_player_ref(player).map(|p| p.halls.clone()).unwrap_or_default();
        let (hx, hy) = sq_of(home);
        let best = (0..uses.len())
            .filter(|&k| uses[k] == Use::Farm && !self.full.contains(&sq(k)))
            .filter(|&k| {
                let corner = Pos::new(sq(k).0 * SQ, sq(k).1 * SQ);
                halls.iter().all(|h| h.dist(corner) >= 25)
            })
            .min_by_key(|&k| Pos::new(sq(k).0, sq(k).1).dist(Pos::new(hx, hy)))?;
        let (sx, sy) = sq(best);
        self.full.push((sx, sy));
        // far enough from the temples and from every other building
        let mut near: Vec<(Pos, i32)> = Vec::new();
        for e in g.entities.iter().filter(|e| e.alive) {
            let Kind::Building(b) = &e.kind else {
                continue;
            };
            if let Some(ensign) = super::building_offset(g, e.id, false) {
                near.push((ensign, 23));
            }
            if crate::dark::is_dark_temple(e.tribe, b.btype) {
                near.push((e.pos, if e.owner == player { 40 } else { 60 }));
            }
        }
        let sector = g.tiling().sector(&g.world, pa.base);
        let cells = (0..SQ * SQ).map(|k| Pos::new(sx * SQ + k % SQ, sy * SQ + k / SQ));
        cells
            .filter(|&p| g.world.inside(p) && g.tiling().sector(&g.world, p) == sector)
            .filter(|p| near.iter().all(|(q, d)| q.dist(*p) >= *d))
            .find(|&p| g.check_build_dark(player, bt::MUSHROOM_FARM, p).is_some())
    }

    /// A lost manakopter hall is built again, and the hall makes a manakopter.
    fn halls(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) -> u32 {
        let seconds = |k: usize| pa.var(k).max(0) as u32 * TICKS_PER_SECOND;
        let Some(&hall) = g.dark_buildings_of(player, &[bt::KOPTER_HALL]).first() else {
            let Some(p) = g.dark_player_ref(player) else {
                return 0;
            };
            if g.tick > p.hall_lost + seconds(var::DT_MANAKOPTER_HALL_DELAY) {
                let at = p.halls.iter().copied().find(|&h| g.check_build_dark(player, bt::KOPTER_HALL, h).is_some());
                if let Some(at) = at {
                    g.ai_cmd(player, Command::Build { player, btype: bt::KOPTER_HALL, at });
                }
            }
            return 0;
        };
        let wait = seconds(var::DT_MANAKOPTER_DELAY);
        if !g.kopters_of(player).is_empty() || g.tick <= self.kopter_made + wait {
            return 0;
        }
        if g.hall_makes_kopter(hall) {
            self.kopter_made = g.tick;
            return wait;
        }
        // it lacks something: a gift, if the shamans have nobody to steal from
        let all = (1..=g.players.len() as u8).filter(|&p| g.enemies(player, p)).map(|p| p - 1).collect();
        let at = super::building_offset(g, hall, false).unwrap_or(pa.base);
        if Self::find_target(g, player, &all, at, false).is_none() {
            g.dark_fill_hall(hall);
            g.hall_makes_kopter(hall);
        }
        0
    }

    // ------------------------------------------------------------ shamans

    fn shamans(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) -> u32 {
        for i in 0..self.groups.len() {
            let x = &self.groups[i];
            if x.kind != GroupKind::Shamans || x.mission || matches!(x.order, GroupOrder::Sneak | GroupOrder::Work) {
                continue;
            }
            if !x.fresh && x.order == GroupOrder::Walk && x.ordered + g.rng.next() % 512 + 200 > g.tick {
                continue;
            }
            self.groups[i].fresh = false;
            let Some(at) = Self::place(g, &self.groups[i]) else {
                continue;
            };
            if let Some(farm) = Self::choose_farm(g, player, pa.base, at, 120) {
                self.tell(g, player, i, GroupOrder::Walk, farm);
            }
        }
        0
    }

    /// `AI.AttackNow`: `n` groups (0: two) set out against `target` (0: the first player).
    pub fn attack_now(&mut self, g: &Game, player: u8, target: u8, n: u32) {
        let against = Players::one(target.max(1) - 1);
        self.begin_raid(g, player, against, if n == 0 { 2 } else { n });
        self.due[agent::ATTACK] = g.tick;
    }

    fn begin_raid(&mut self, g: &Game, player: u8, against: Players, strength: u32) {
        if self.raid != Raid::Idle {
            return;
        }
        (self.against, self.strength) = (against, strength);
        if g.kopters_of(player).is_empty() || self.board(g, player, true) {
            self.raid = Raid::Prepare;
        }
    }

    fn end_raid(&mut self, g: &mut Game, pa: &PlayerAi) {
        for x in &mut self.groups {
            x.mission = false;
        }
        (self.raid, self.flies, self.target) = (Raid::Idle, false, Pos::default());
        self.next_raid = g.tick + pa.var(var::DT_ATTACK_CHECK_DELAY).max(0) as u32 * MINUTE + (g.rng.next() & 255);
    }

    /// Shaman groups that can go: with somebody to protect them.
    fn ready(&self) -> bool {
        self.groups.iter().any(|x| x.kind == GroupKind::Shamans && x.with != 0)
    }

    fn on_mission(&self) -> Vec<usize> {
        let on = |x: &Group| x.kind == GroupKind::Shamans && x.mission;
        (0..self.groups.len()).filter(|&i| on(&self.groups[i])).collect()
    }

    /// The strongest group of shamans and its squad get into the manakopter (`first`), or those
    /// who came with it.
    fn board(&mut self, g: &Game, player: u8, first: bool) -> bool {
        let kopters = g.kopters_of(player);
        let strong = |x: &Group| x.members.len() + if self.index(x.with).is_some() { 10 } else { 0 };
        let shamans = (0..self.groups.len()).filter(|&i| {
            let x = &self.groups[i];
            x.kind == GroupKind::Shamans && x.mission != first
        });
        let Some(i) = shamans.max_by_key(|&i| (strong(&self.groups[i]), usize::MAX - i)) else {
            return false;
        };
        let landed = |id: &&Id| g.dark.kopters.get(*id).is_some_and(|k| k.landed && k.dest.is_none());
        let Some(&kopter) = kopters.iter().find(landed) else {
            return false;
        };
        self.commands_board(g, i, kopter);
        if let Some(s) = self.index(self.groups[i].with) {
            let most = g.ai_cfg("DTMaxSoldiersPerTaskForce", 16).max(0) as usize;
            let n = self.groups[s].members.len();
            self.groups[s].members.drain(..n.saturating_sub(most));
            self.commands_board(g, s, kopter);
        }
        true
    }

    fn commands_board(&mut self, g: &Game, i: usize, kopter: Id) {
        let x = &mut self.groups[i];
        (x.order, x.ordered, x.mission) = (GroupOrder::Board, g.tick, true);
        x.goal = g.entities.get(kopter).map_or(x.goal, |e| e.pos);
    }

    /// Everybody on the mission is in the manakopter; who is not is told again.
    fn on_board(&self, g: &mut Game, player: u8) -> bool {
        let Some(&kopter) = g.kopters_of(player).first() else {
            return false;
        };
        let inside = g.kopter_passengers(kopter);
        let missing: Vec<Id> = self
            .groups
            .iter()
            .filter(|x| x.mission && x.order == GroupOrder::Board)
            .flat_map(Self::ids)
            .filter(|id| !inside.contains(id) && g.entities.get(*id).is_some_and(|e| e.alive))
            .collect();
        if missing.is_empty() {
            return !inside.is_empty();
        }
        g.ai_cmd(player, Command::DarkBoard { player, kopter, ids: missing });
        false
    }

    fn fly(&self, g: &mut Game, player: u8, to: Pos) -> bool {
        let Some(&kopter) = g.kopters_of(player).first() else {
            return false;
        };
        g.ai_cmd(player, Command::DarkFly { kopter, to });
        true
    }

    fn landed(g: &Game, player: u8, at: Pos) -> bool {
        g.kopters_of(player).iter().all(|k| {
            g.dark.kopters.get(k).is_some_and(|k| k.landed && k.dest.is_none())
                && g.entities.get(*k).is_some_and(|e| e.pos == at)
        })
    }

    /// The attack goes on, step by step.
    fn attack(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) -> u32 {
        self.tidy(g, player);
        let air = !g.kopters_of(player).is_empty();
        match self.raid {
            Raid::Idle => {
                if pa.var(var::ATTACK_MODE) > 0
                    && g.tick > self.next_raid
                    && g.tick > pa.var(var::ATTACK_DELAY).max(0) as u32 * MINUTE
                    && self.ready()
                {
                    self.begin_raid(g, player, Players::one(0u8), 1);
                    return 10;
                }
            }
            Raid::Prepare => {
                if air && self.on_mission().is_empty() {
                    // (made or free since)
                    self.board(g, player, true);
                }
                if !self.ready() {
                    return 0;
                }
                if air && !self.on_board(g, player) {
                    return 0;
                }
                let Some(target) = Self::find_target(g, player, &self.against, pa.base, air) else {
                    return 0;
                };
                self.target = target;
                if air {
                    let to = landing_place(g, target);
                    if self.fly(g, player, to) {
                        (self.flies, self.raid, self.target) = (true, Raid::Go, target);
                    }
                    return 0;
                }
                self.sneak(g, player, pa);
                self.raid = Raid::Go;
                if self.on_mission().is_empty() {
                    self.end_raid(g, pa);
                }
            }
            Raid::Go if self.flies && air => {
                let Some(&kopter) = g.kopters_of(player).first() else {
                    return 0;
                };
                if g.dark.kopters.get(&kopter).is_some_and(|k| k.landed && k.dest.is_none()) {
                    g.ai_cmd(player, Command::DarkUnload { kopter });
                    self.raid = Raid::Land;
                    return 16;
                }
            }
            Raid::Go => {
                let groups = self.on_mission();
                if groups.iter().any(|&i| Self::walking(g, &self.groups[i])) {
                    return 0;
                }
                if groups.is_empty() {
                    self.end_raid(g, pa);
                    return 0;
                }
                for i in groups {
                    self.tell(g, player, i, GroupOrder::Work, self.target);
                }
                self.raid = Raid::AtWork;
            }
            Raid::Land => {
                for i in self.on_mission() {
                    self.tell(g, player, i, GroupOrder::Work, self.target);
                    if let Some(s) = self.index(self.groups[i].with) {
                        (self.groups[s].order, self.groups[s].goal) = (GroupOrder::Escort, Pos::default());
                    }
                }
                self.raid = Raid::AtWork;
            }
            Raid::AtWork => {
                self.flies &= air;
                self.work(g, player, pa);
            }
            Raid::Board => {
                if !self.flies || !air || self.on_mission().is_empty() {
                    self.raid = Raid::Return;
                    self.flies = false;
                    for i in self.on_mission() {
                        self.tell(g, player, i, GroupOrder::Walk, pa.base);
                    }
                } else if self.on_board(g, player) {
                    self.target = open_near(g, pa.base);
                    self.fly(g, player, self.target);
                    self.raid = Raid::Return;
                }
            }
            Raid::Return => {
                if self.flies && air {
                    if Self::landed(g, player, self.target) {
                        if let Some(&kopter) = g.kopters_of(player).first() {
                            g.ai_cmd(player, Command::DarkUnload { kopter });
                        }
                        self.raid = Raid::Home;
                        return 16;
                    }
                } else if !self.on_mission().iter().any(|&i| Self::walking(g, &self.groups[i])) {
                    self.release();
                    self.end_raid(g, pa);
                }
            }
            Raid::Home => {
                self.release();
                self.end_raid(g, pa);
            }
        }
        0
    }

    /// Everybody does again what they did before the attack.
    fn release(&mut self) {
        for x in self.groups.iter_mut().filter(|x| x.mission) {
            (x.order, x.goal) = match x.kind {
                GroupKind::Squad if x.with != 0 => (GroupOrder::Escort, Pos::default()),
                _ => (GroupOrder::None, x.goal),
            };
        }
    }

    /// On foot they first gather out of sight.
    fn sneak(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) {
        let sector = g.tiling().sector(&g.world, pa.base);
        let near = |p: Pos| {
            let cells = Spiral::get().up_to(15).iter().map(|e| p.offset(e.dx as i32, e.dy as i32));
            let mut cells = cells.filter(|&c| g.world.inside(c));
            cells.find(|&c| g.tiling().sector(&g.world, c) == sector)
        };
        let Some(target) = near(self.target) else {
            return;
        };
        self.target = target;
        let mut n = 0;
        for i in 0..self.groups.len() {
            let x = &self.groups[i];
            if x.kind != GroupKind::Shamans || x.with == 0 || n >= self.strength {
                continue;
            }
            let Some(from) = Self::place(g, x) else {
                continue;
            };
            if let Some(p) = super::mil::sneak_position(g, player, from, target) {
                self.tell(g, player, i, GroupOrder::Sneak, p);
                self.groups[i].mission = true;
                n += 1;
            }
        }
    }

    /// Shamans at work look for the next victim, or have enough.
    fn work(&mut self, g: &mut Game, player: u8, pa: &PlayerAi) {
        let groups = self.on_mission();
        let empty = |i: &usize| self.groups[*i].members.iter().all(|m| g.shaman_mana(m.0).is_some_and(|m| m <= 0));
        let mut busy = 0;
        if !groups.iter().all(empty) {
            for i in groups {
                let x = &self.groups[i];
                let Some(at) = Self::place(g, x) else {
                    continue;
                };
                busy += 1;
                let goal = x.goal;
                let patient = x.ordered + g.rng.next() % 128 + 185 >= g.tick;
                if self.flies && patient && g.shaman_task(player, goal).is_some() {
                    continue;
                }
                let next = g
                    .hall_wants(player)
                    .and_then(|good| nearest_pile(g, player, at, good))
                    .or_else(|| nearest_victim(g, player, at, 32))
                    .or_else(|| (goal.dist(at) > 8).then(|| nearest_victim(g, player, goal, 32)).flatten());
                if let Some(p) = next {
                    self.tell(g, player, i, GroupOrder::Work, p);
                } else {
                    busy -= 1;
                }
            }
        }
        if busy > 0 {
            return;
        }
        if self.flies && self.board(g, player, false) {
            self.raid = Raid::Board;
            return;
        }
        for i in self.on_mission() {
            self.tell(g, player, i, GroupOrder::Walk, pa.base);
        }
        self.flies = false;
        self.raid = Raid::Return;
    }

    /// Where shamans can do the most harm to one of `against`: near a building
    /// where many people come together, a pile their hall needs or a field.
    fn find_target(g: &mut Game, player: u8, against: &Players, from: Pos, anywhere: bool) -> Option<Pos> {
        const HOMES: [u16; 4] = [41, 42, 4, 1];
        const BOARDS: [u16; 4] = [3, 34, 31, 23];
        const IRON: [u16; 4] = [22, 20, 34, 21];
        const FIELDS: [u16; 4] = [11, 36, 82, 35];
        let wants = g.hall_wants(player);
        let field = wants.is_none() && g.rng.next() < super::pct(70);
        let list = match wants {
            Some(good::BOARD) => BOARDS,
            Some(_) => IRON,
            None if field => FIELDS,
            None => HOMES,
        };
        let sector = g.tiling().sector(&g.world, from);
        if sector == 0 {
            return None;
        }
        let start = g.rng.next() as usize % list.len();
        let units = MilAi::units(g);
        let victims = victims(g, player);
        let mut best: Option<(i32, Pos)> = None;
        for p in (1..=g.players.len() as u8).filter(|&p| against.contains(p - 1)) {
            for k in 0..list.len() {
                if k == list.len() - 1 && best.is_some() {
                    break;
                }
                let btype = list[(start + k) % list.len()];
                for e in g.entities.of(p).filter(|e| e.alive && e.owner == p) {
                    if !matches!(&e.kind, Kind::Building(b) if b.btype == btype) {
                        continue;
                    }
                    let Some(at) = super::building_offset(g, e.id, false) else {
                        continue;
                    };
                    let here = g.tiling().sector(&g.world, at);
                    if here != sector && !anywhere {
                        continue;
                    }
                    let n = victims.iter().filter(|v| v.0.dist(at) <= 24 && v.1 == here).count() as i32;
                    let foes = MilAi::influence(&units, at, 32, |o| g.enemies(player, o));
                    let v = 100 * n.min(1) + 8 * n + foes;
                    if v > best.map_or(0, |b| b.0) {
                        best = Some((v, at));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        let at = best?.1;
        let closer = match wants {
            Some(good) => nearest_pile(g, player, at, good),
            None if field => g.field_near(at, 25),
            None => None,
        };
        Some(closer.unwrap_or(at))
    }
}

/// Beaches are left alone.
fn beach(g: &Game, p: Pos) -> bool {
    g.world.ground[g.world.idx(p)] & 0xF0 == 0x30
}

/// The green cell next to dark land that is nearest to `p`, at most ten cells away; without one
/// any green cell.
fn green_border(g: &Game, p: Pos) -> Option<Pos> {
    if !g.world.inside(p) {
        return None;
    }
    let sector = g.tiling().sector(&g.world, p);
    let free = |&c: &Pos| {
        g.may_darken(c)
            && !beach(g, c)
            && !g.world.flag(c, flag::DARK | flag::BLOCKED | flag::WORK)
            && g.tiling().sector(&g.world, c) == sector
    };
    let cells = || Spiral::get().up_to(10).iter().map(|e| p.offset(e.dx as i32, e.dy as i32)).filter(free);
    cells().find(|c| DIRS.iter().any(|&(dx, dy)| g.is_dark(c.offset(dx, dy)))).or_else(|| cells().next())
}

/// Civilians a shaman could enslave, and their land sectors.
fn victims(g: &Game, player: u8) -> Vec<(Pos, u32)> {
    g.entities
        .iter()
        .filter(|e| e.alive && matches!(e.kind, Kind::Settler(_)) && g.enslaveable(player, e.id))
        .map(|e| (e.pos, g.tiling().sector(&g.world, e.pos)))
        .collect()
}

fn nearest_victim(g: &Game, player: u8, at: Pos, r: i32) -> Option<Pos> {
    let sector = g.tiling().sector(&g.world, at);
    let near = |v: &(Pos, u32)| v.1 == sector && v.0.dist(at) <= r;
    victims(g, player).into_iter().filter(near).min_by_key(|v| v.0.dist(at)).map(|v| v.0)
}

/// The nearest enemy pile with such goods on the land where `at` is.
fn nearest_pile(g: &Game, player: u8, at: Pos, what: u8) -> Option<Pos> {
    let owner = g.world.owner_at(at);
    if owner == 0 || !g.enemies(player, owner) {
        return None;
    }
    g.entities
        .iter()
        .filter(|e| e.alive && g.world.owner_at(e.pos) == owner)
        .filter(|e| matches!(&e.kind, Kind::Pile(p) if p.good == what && p.available() > 0))
        .min_by_key(|e| e.pos.dist(at))
        .map(|e| e.pos)
}

/// Where the manakopter comes down near `target`: not on top of it, with room around.
fn landing_place(g: &mut Game, target: Pos) -> Pos {
    let target = open_near(g, target);
    let (dx, dy) = ((g.rng.next() & 15) as i32, (g.rng.next() & 15) as i32);
    let start = target.offset(-dx, dy);
    let sector = g.tiling().sector(&g.world, target);
    let same = |p: Pos| g.world.inside(p) && g.tiling().sector(&g.world, p) == sector;
    let room = [(-4, -2), (2, -2), (-4, 4), (2, 4)];
    let fits = |&p: &Pos| {
        same(p) && !g.world.flag(p, flag::BUILDING) && room.iter().all(|&(x, y)| same(p.offset(x, y)))
    };
    let mut cells = Spiral::get().up_to(17).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    cells.find(fits).unwrap_or(target)
}

fn open_near(g: &Game, p: Pos) -> Pos {
    let mut cells = Spiral::get().up_to(15).iter().map(|e| p.offset(e.dx as i32, e.dy as i32));
    cells.find(|&c| !g.world.blocked(c)).unwrap_or(p)
}
