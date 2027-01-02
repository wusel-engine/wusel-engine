// SPDX-License-Identifier: GPL-3.0-or-later

//! The lessons of Settlers II: short matches by the usual rules in which one thing after the other
//! is tried out. Each has a land of its own ([`land`]), something more in the stores to begin with,
//! and tasks. A lesson only looks at the match: nothing here changes it once it has begun.
//!
//! The campaign is [`CAMPAIGN`], its missions are `1` to `8`.

mod land;

use std::path::{Path, PathBuf};
use wusel_formats_s2::Map;
use wusel_s2::arena::ObjId;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType as B, Good, Job, MILITARY_DEFAULT, MILITARY_SCALE, Nation, SOLDIERS, TOOLS_DEFAULT};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::object::Kind;
use wusel_s2::opening::{build_near_headquarters, connect};
use wusel_s2::roads::RoadKind;
use wusel_s2::settings::{Control, Exploration, Objective, PlayerSetup, Settings, StartWares};
use wusel_s2::{State, loader::LoadError};
use wusel_stats::Changes;

/// The campaign they are, see [`super::Setup::mission`].
pub const CAMPAIGN: &str = "s2:tutorial";
pub const COUNT: usize = LESSONS.len();
/// The ending of the names that stand for their lands. There are no such files.
pub const ENDING: &str = "s2lesson";

/// Who learns.
const PUPIL: u8 = 0;
/// The neighbour in the lesson about soldiers. Nobody gives orders there.
const NEIGHBOUR: u8 = 1;

/// What only the screen knows; see [`Need::Seen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The view is somewhere else than at the beginning.
    Moved,
    /// It shows more or less of the land than at the beginning.
    Zoomed,
    /// The map of the whole land is open.
    Map,
    /// The window of the headquarters is open.
    Store,
    /// The marks are shown that tell what can be built where.
    Aid,
}

/// When a task is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Seen(Seen),
    /// Ordered, or there already.
    Site(B),
    /// Its flag is connected with the headquarters by road.
    Road(B),
    /// It stands.
    House(B),
    /// So many flags more than there are houses and sites.
    Flags(usize),
    /// So many roads begin at the flag in front of the headquarters.
    Ways(usize),
    /// A geologist has put up a sign, or there is a mine already.
    Signs,
    /// The metalworks shall make other tools than usual.
    Tools,
    /// Somebody lives in a house for soldiers.
    Garrison,
    /// A soldier in such a house is more than a private.
    Promoted,
    /// The neighbour's barracks are ours.
    Captured,
    /// A storehouse collects something, or goods are taken out of any store of ours. (Collecting is
    /// an option of its own, without it only the second is there.)
    Collects,
    /// A road has a donkey.
    DonkeyRoad,
    /// More donkeys than at the beginning.
    Donkeys,
    /// A shipyard builds ships and not boats.
    BuildsShips,
    Ship,
}

/// One step of a lesson.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Task {
    pub need: Need,
    /// Where it is best done.
    near: (u16, u16),
}

const fn task(need: Need, x: u16, y: u16) -> Task {
    Task { need, near: (x, y) }
}

/// Where the headquarters stand, but for the lesson about soldiers.
const HOME: (u16, u16) = (32, 32);

/// What is done in each lesson, one after the other.
pub const LESSONS: [&[Task]; 8] = {
    use Need::*;
    const X: u16 = HOME.0;
    const Y: u16 = HOME.1;
    [
        &[
            task(Seen(self::Seen::Moved), X, Y),
            task(Seen(self::Seen::Zoomed), X, Y),
            task(Seen(self::Seen::Map), X, Y),
            task(Seen(self::Seen::Store), X, Y),
            task(Seen(self::Seen::Aid), X, Y),
        ],
        &[
            task(Site(B::Woodcutter), 36, 29),
            task(Road(B::Woodcutter), 36, 29),
            task(Flags(1), 34, 31),
            task(House(B::Woodcutter), 36, 29),
            task(House(B::Sawmill), 31, 37),
            task(House(B::Forester), 38, 31),
        ],
        &[
            task(Site(B::Quarry), 28, 29),
            task(Road(B::Quarry), 28, 29),
            task(House(B::Quarry), 28, 29),
            task(Ways(2), X, Y),
            // (one road alone has no room for them)
            task(Flags(2), 30, 31),
        ],
        &[
            task(House(B::Fishery), 30, 36),
            task(House(B::Hunter), 37, 28),
            task(House(B::Well), 28, 30),
            task(House(B::Farm), 38, 34),
            task(House(B::Mill), 35, 36),
            task(House(B::Bakery), 32, 27),
        ],
        &[
            task(Signs, 37, 30),
            task(House(B::CoalMine), 37, 30),
            task(House(B::IronMine), 37, 30),
            task(House(B::IronSmelter), 30, 36),
            task(House(B::Metalworks), 27, 32),
            task(Tools, 27, 32),
        ],
        &[task(Garrison, 36, 32), task(Promoted, 36, 32), task(Captured, land::BARRACKS.0, land::BARRACKS.1)],
        &[
            task(House(B::Storehouse), 28, 29),
            task(House(B::Catapult), 29, 36),
            task(House(B::HarborBuilding), 37, 32),
            task(House(B::Shipyard), 36, 35),
            task(BuildsShips, 36, 35),
            task(Ship, 38, 34),
        ],
        &[
            task(Collects, 26, 34),
            task(House(B::DonkeyBreeder), 36, 28),
            task(Donkeys, 36, 28),
            task(DonkeyRoad, 30, 33),
        ],
    ]
};

/// The tasks of a lesson by the name of its mission.
pub fn tasks(mission: &str) -> Result<&'static [Task], String> {
    let n = mission.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    n.and_then(|n| LESSONS.get(n)).copied().ok_or_else(|| format!("there is no lesson {mission}"))
}

/// The name that stands for the land of a lesson, from 1.
pub fn path(number: usize) -> PathBuf {
    format!("lesson-{number}.{ENDING}").into()
}

/// The lesson whose land a name stands for, from 1.
pub fn number(path: &Path) -> Option<usize> {
    let name = path.file_name()?.to_str()?.strip_suffix(ENDING)?.strip_suffix('.')?;
    name.strip_prefix("lesson-")?.parse().ok().filter(|n| (1..=COUNT).contains(n))
}

/// The land of a lesson if it has such a name.
pub fn open(path: &Path) -> Option<wusel_formats_s2::Result<Map>> {
    Some(land::draw(number(path)?))
}

/// Who plays where: the pupil, and with soldiers a neighbour who does nothing.
pub(super) fn nations(mission: &str) -> Result<Vec<Nation>, String> {
    let soldiers = tasks(mission)?.iter().any(|t| t.need == Need::Captured);
    Ok(if soldiers { vec![Nation::Romans, Nation::Vikings] } else { vec![Nation::Romans] })
}

/// Begins a lesson. It is always the same: by the original's rules, with the whole land to be seen.
pub(super) fn begin(map: &Map, mission: &str, seed: u64) -> Result<State, String> {
    let all = tasks(mission)?;
    let players: Vec<_> = nations(mission)?.into_iter().map(|n| PlayerSetup::new(Control::Human, n, None)).collect();
    let settings = Settings {
        start_wares: StartWares::Normal,
        objective: Objective::None,
        exploration: Exploration::Disabled,
        seed,
        ..Settings::default()
    };
    let starts: Vec<_> = map.start_positions().into_iter().map(|p| p.map(|(x, y)| Pt::new(x, y))).collect();
    let fault = |e: LoadError| e.to_string();
    let mut state = State::from_map_at(map, &starts, &players, settings, &Changes::default()).map_err(fault)?;
    let home = state.players[usize::from(PUPIL)].hq.ok_or("a lesson without headquarters")?;
    let mut give = |goods: &[(Good, u16)]| goods.iter().all(|&(good, count)| state.put_goods(PUPIL, good, home, count));
    let has = |need: Need| all.iter().any(|t| t.need == need);
    let ready = if has(Need::Seen(Seen::Store)) {
        // something to look at
        build_near_headquarters(&mut state, PUPIL, B::Woodcutter);
        build_near_headquarters(&mut state, PUPIL, B::Quarry).is_some()
    } else if has(Need::House(B::Bakery)) {
        give(&[(Good::Boards, 20), (Good::Grain, 12), (Good::Flour, 6), (Good::Water, 6)])
    } else if has(Need::Signs) {
        let food = give(&[(Good::Fish, 20), (Good::Bread, 20), (Good::Meat, 20), (Good::Coal, 20)]);
        food && give(&[(Good::IronOre, 20), (Good::Iron, 10), (Good::Boards, 20)])
    } else if has(Need::Captured) {
        let (x, y) = land::BARRACKS;
        let ready = give(&[(Good::Coins, 12)]) && state.put_house(NEIGHBOUR, B::Barracks, Pt::new(x, y), false);
        // All but one may go: with the usual settings nobody would leave a barracks.
        let mut values = MILITARY_DEFAULT;
        values[3] = MILITARY_SCALE[3];
        ready && state.command(PUPIL, &Command::Military { values }).is_ok()
    } else if has(Need::Ship) {
        give(&[(Good::Boards, 100), (Good::Stones, 40)])
    } else if has(Need::Collects) {
        let goods = give(&[(Good::Boards, 100), (Good::Boards, 100), (Good::Stones, 100), (Good::Stones, 100), (Good::Wood, 100)]);
        let goods = goods && give(&[(Good::Grain, 40), (Good::Water, 40)]);
        goods && storehouse(&mut state, Pt::new(all[0].near.0, all[0].near.1))
    } else {
        true
    };
    if ready { Ok(state) } else { Err(format!("lesson {mission} cannot begin")) }
}

/// One that stands from the beginning, with its road.
fn storehouse(state: &mut State, near: Pt) -> bool {
    let Some(&at) = state.places_for(PUPIL, B::Storehouse, near, 6).first() else { return false };
    let flag = state.world.next(at, Dir::SE);
    state.put_house(PUPIL, B::Storehouse, at, false) && connect(state, PUPIL, flag)
}

/// All finished houses and all sites of the pupil.
fn houses(state: &State) -> impl Iterator<Item = (ObjId, B, Pt, bool)> + '_ {
    state.objects().filter_map(|(id, o)| match &o.kind {
        Kind::Building(b) if b.node.player == PUPIL => Some((id, b.typ, o.pos, true)),
        Kind::Site(s) if s.node.player == PUPIL => Some((id, s.typ, o.pos, false)),
        _ => None,
    })
}

/// Can one walk from this flag to the headquarters by road?
fn connected(state: &State, flag: ObjId) -> bool {
    let Some(home) = home_flag(state) else { return false };
    let mut seen = vec![flag];
    let mut i = 0;
    while let Some(&node) = seen.get(i) {
        if node == home {
            return true;
        }
        for road in state.node(node).routes.into_iter().flatten() {
            let next = state.other_end(road, node);
            if !seen.contains(&next) {
                seen.push(next);
            }
        }
        i += 1;
    }
    false
}

fn home_flag(state: &State) -> Option<ObjId> {
    state.flag_at(state.world.next(state.players[usize::from(PUPIL)].hq?, Dir::SE))
}

fn flags(state: &State) -> impl Iterator<Item = ObjId> + '_ {
    state.objects().filter_map(|(id, o)| matches!(&o.kind, Kind::Flag(f) if f.node.player == PUPIL).then_some(id))
}

impl Need {
    /// Is it so now? `seen` answers for the screen.
    pub fn is_met(self, state: &State, seen: impl Fn(Seen) -> bool) -> bool {
        let Some(pupil) = state.players.get(usize::from(PUPIL)) else { return false };
        match self {
            Need::Seen(what) => seen(what),
            Need::Site(typ) => houses(state).any(|(_, t, ..)| t == typ),
            Need::Road(typ) => {
                let flag = |at| state.flag_at(state.world.next(at, Dir::SE));
                houses(state).filter(|h| h.1 == typ).any(|(_, _, at, _)| flag(at).is_some_and(|f| connected(state, f)))
            }
            Need::House(typ) => houses(state).any(|(_, t, _, done)| t == typ && done),
            Need::Flags(more) => flags(state).count() >= houses(state).count() + more,
            Need::Ways(count) => home_flag(state).is_some_and(|flag| {
                let roads = state.node(flag).routes.into_iter().flatten();
                // (the way to the door is no road)
                roads.filter(|&r| state.flag_at(state.pos(state.other_end(r, flag))).is_some()).count() >= count
            }),
            Need::Signs => {
                let sign = |o: &wusel_s2::object::Object| matches!(o.kind, Kind::Sign(..));
                state.objects().any(|(_, o)| sign(o)) || houses(state).any(|(_, t, ..)| t.is_mine())
            }
            Need::Tools => pupil.tools != TOOLS_DEFAULT,
            Need::Garrison => pupil.military.iter().any(|&id| !state.military(id).troops.is_empty()),
            Need::Promoted => {
                let better = |&s: &ObjId| state.fig(s).job != SOLDIERS[0];
                pupil.military.iter().any(|&id| state.military(id).troops.iter().any(better))
            }
            Need::Captured => {
                let (x, y) = land::BARRACKS;
                let ours = state.building_at(Pt::new(x, y)).is_some_and(|id| state.node(id).player == PUPIL);
                ours || state.players.get(usize::from(NEIGHBOUR)).is_none_or(|n| n.military.is_empty())
            }
            Need::Collects => pupil.warehouses.iter().any(|&id| {
                let orders = |&g: &Good| state.warehouse(id).good_orders(g);
                let other = state.building(id).typ == B::Storehouse;
                Good::ALL.iter().any(|g| orders(g).send || other && orders(g).collect)
            }),
            Need::DonkeyRoad => pupil.roads.iter().map(|&id| state.road(id)).any(|r| r.kind == RoadKind::Donkey && r.carriers[1].is_some()),
            Need::Donkeys => {
                let first = state.numbers().start(StartWares::Normal).people[Job::PackDonkey];
                pupil.stock.people[Job::PackDonkey] > first
            }
            Need::BuildsShips => pupil.usual[B::Shipyard].iter().any(|&id| state.usual(id).ships),
            Need::Ship => !pupil.ships.is_empty(),
        }
    }
}

/// The storehouses besides the headquarters.
fn stores(state: &State) -> impl Iterator<Item = ObjId> + '_ {
    let all = state.players[usize::from(PUPIL)].warehouses.iter().copied();
    all.filter(|&id| state.building(id).typ == B::Storehouse)
}

impl Task {
    /// Where there is something to do or to look at now; `None` if it is nowhere on the land.
    pub fn place(&self, state: &State) -> Option<Pt> {
        let near = Pt::new(self.near.0, self.near.1);
        let home = state.players.get(usize::from(PUPIL))?.hq?;
        let there = |typ| houses(state).find(|h| h.1 == typ).map(|h| h.2);
        // the nearest good place, else what stands in the way is there
        let room = |typ: B| {
            let all = state.places_for(PUPIL, typ, near, 8);
            let good = |&&p: &&Pt| !typ.is_mine() || state.mine_yield(typ, p) > 0;
            all.iter().find(good).copied()
        };
        match self.need {
            Need::Seen(Seen::Store) => Some(home),
            Need::Seen(_) => None,
            Need::Site(typ) | Need::House(typ) => there(typ).or_else(|| room(typ)),
            // the flag it begins at
            Need::Road(typ) => there(typ).map(|p| state.world.next(p, Dir::SE)),
            Need::Flags(_) | Need::Ways(_) => Some(state.world.next(home, Dir::SE)),
            Need::Signs => {
                let size = state.world.size();
                flags(state).map(|f| state.pos(f)).filter(|&f| size.distance(f, near) <= 4).min_by_key(|&f| (size.distance(f, near), f.y, f.x)).or(Some(near))
            }
            Need::Tools => there(B::Metalworks),
            Need::Garrison | Need::Promoted => {
                let stands = houses(state).find(|h| h.1.is_military()).map(|h| h.2);
                stands.or_else(|| room(B::Guardhouse))
            }
            Need::Captured => Some(near),
            Need::Collects => stores(state).next().map(|id| state.pos(id)),
            Need::Donkeys => there(B::DonkeyBreeder),
            Need::DonkeyRoad => {
                let busiest = flags(state).filter(|&f| connected(state, f)).map(|f| state.pos(f));
                let size = state.world.size();
                busiest.min_by_key(|&f| (size.distance(f, near), f.y, f.x))
            }
            Need::BuildsShips | Need::Ship => there(B::Shipyard),
        }
    }
}
