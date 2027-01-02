// SPDX-License-Identifier: GPL-3.0-or-later

//! From a match of Widelands to a scene of Settlers II: every thing under the name that Settlers
//! II has for it, together with the pictures that Widelands has of it.
//!
//! Places, times and programs are those of Widelands. Only drawing knows of what is added here: a
//! builder who hammers at his site, a tree that falls while it is cut.

use crate::eyes::{Eyes, Stood, aside, place_sign};
use crate::pictures::Sign;
use crate::scene::{self as own_scene, LIFT, ROW, Sprite, WIDTH, road};
use crate::second::equals::{self, Heap, House, Plant, Who};
use crate::second::map::{Known, MapLook};
use crate::second::own::OwnLook;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;
use wusel_drawings::folk;
use wusel_drawings::wares::Ware;
use wusel_formats_s2::content::{Building, Good, Job, Nation};
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::model::{BuildingId, Data, ImmovableId, Item, ShipId, WareId, Worker};
use wusel_formats_wl::program::{ImmovableAction, Program, WorkerAction};
use wusel_gpu::Camera;
use wusel_s2::geometry::{Dir, Pt};
use wusel_view_s2::look::{self, *};
use wusel_view_s2::scene::{Bridge, Fog, Foreign, Grid, Land, Mark, Player, RoadKind, Scene, Thing, Way, What};
use wusel_view_s2::view::{Window, window};
use wusel_wl::bob::{self, Bob, Task};
use wusel_wl::building::Building as House_;
use wusel_wl::immovable::NO_ANIMATION;
use wusel_wl::soldier::Side;
use wusel_wl::{Id, State};

/// The land of Widelands.
pub const GRID: Grid = Grid { width: WIDTH, height: ROW, step: LIFT };

/// The first number of a tribe among the [`Folk`]s: the nations of Settlers II come before.
pub const FIRST_TRIBE: u8 = 4;

/// Milliseconds of a step in the animations of Settlers II.
const STEP: u32 = 50;
/// So long somebody works in a house before his animation begins again.
const SHIFT: u32 = 13_600;
/// A tree falls over during the last blows.
const FALLS: u32 = 1200;
/// A builder goes to another place that often, and so long he is on the way there.
const BUILDER: (u32, u32) = (3200, 700);
/// Carriers pass their time that often.
const BORED: u32 = 24_000;

/// The equals of all things of the data, by their numbers.
pub struct Tables {
    houses: Vec<Option<House>>,
    /// For the goods before a stand-in.
    heaps: Vec<[Option<WareId>; 3]>,
    workers: Vec<Who>,
    /// By kind of worker, too: whom we have drawn.
    clothes: Vec<Option<Clothes>>,
    goods: Vec<Option<Good>>,
    /// The others, if we have drawn them.
    drawn: Vec<Option<Ware>>,
    stones: Vec<bool>,
    plants: Vec<Option<Plant>>,
    /// Which of the trees it is that Settlers II has none of, see [`equals::rare`].
    rare: Vec<Option<u8>>,
    critters: Vec<[Option<Species>; 2]>,
    /// Where there are only those of Settlers II.
    nearest: Vec<Species>,
    terrains: Vec<u8>,
    landscapes: Vec<Option<Landscape>>,
    /// Milliseconds that fires burn.
    burns: HashMap<ImmovableId, u32>,
    nations: Vec<Nation>,
    /// On a map of Settlers II.
    map: Option<Known>,
}

/// The tribe and what comes after it in a name, such as `barbarians_well`.
pub fn split<'a>(data: &Data, name: &'a str) -> (&'a str, &'a str) {
    name.split_once('_').filter(|(tribe, _)| data.tribes.iter().any(|t| t.name == *tribe)).unwrap_or(("", name))
}

impl Tables {
    pub fn new(data: &Data) -> Self {
        let houses: Vec<Option<House>> = data.buildings.iter().map(|b| {
            let (tribe, name) = split(data, &b.object.name);
            equals::building(tribe, name).thing()
        }).collect();
        let ware = |name: &str| data.wares.iter().position(|w| w.object.name == name).map(|n| WareId(n as u16));
        let heaps = houses.iter().map(|h| match h.as_ref().map(|h| h.heap) {
            Some(Heap::Ware(name)) => [ware(name); 3],
            Some(Heap::Dug(name)) => [ware(name), ware(name), ware("pick")],
            _ => [None; 3],
        });
        let first_time = |program: &[ImmovableAction]| program.iter().find_map(|a| match a {
            ImmovableAction::Animate { duration, .. } => Some(*duration),
            _ => None,
        });
        let plants: Vec<Option<Plant>> = data.immovables.iter().map(|i| equals::immovable(&i.object.name).thing()).collect();
        let burns = plants.iter().zip(&data.immovables).enumerate().filter(|(_, (p, _))| matches!(p, Some(Plant::Fire))).map(|(n, (_, i))| {
            let main = i.programs.iter().find(|p| p.name == "main");
            (ImmovableId(n as u16), main.and_then(|p| first_time(&p.actions)).unwrap_or(30_000))
        });
        Self {
            heaps: heaps.collect(),
            workers: data.workers.iter().map(|w| equals::worker(split(data, &w.object.name).1).thing().unwrap_or(Who::Carrier)).collect(),
            clothes: data.workers.iter().map(|w| equals::clothes(split(data, &w.object.name).1)).collect(),
            goods: data.wares.iter().map(|w| equals::ware(&w.object.name).thing()).collect(),
            drawn: data.wares.iter().map(|w| Ware::of_widelands(&w.object.name)).collect(),
            stones: data.wares.iter().map(|w| equals::is_stone(&w.object.name)).collect(),
            burns: burns.collect(),
            critters: data.critters.iter().map(|c| [false, true].map(|winter| equals::critter(&c.object.name, winter).thing())).collect(),
            nearest: data.critters.iter().map(|c| equals::nearest_critter(&c.object.name)).collect(),
            terrains: data.terrains.iter().map(|t| equals::terrain(&t.name, t.kind)).collect(),
            landscapes: data.terrains.iter().map(|t| equals::landscape(&t.name)).collect(),
            nations: data.tribes.iter().map(|t| equals::nation(&t.name)).collect(),
            rare: data.immovables.iter().map(|i| equals::rare(&i.object.name)).collect(),
            houses,
            plants,
            map: None,
        }
    }

    /// The match is on this map of Settlers II.
    pub fn on_map(self, map: MapLook, data: &Data) -> Self {
        Self { map: Some(Known::new(map, data)), ..self }
    }

    /// Which nation of Settlers II each tribe looks like by itself.
    pub fn nations(&self) -> &[Nation] {
        &self.nations
    }

    /// The landscape of Settlers II that most of the land belongs to.
    pub fn landscape(&self, state: &State) -> Landscape {
        if let Some(map) = &self.map {
            return map.landscape;
        }
        let mut count = [0u32; 3];
        for p in state.ground.size.points() {
            for t in state.ground[p].terrains {
                if let Some(l) = self.landscapes[usize::from(t)] {
                    count[l as usize] += 1;
                }
            }
        }
        // (the first one if there are as many)
        [Landscape::Greenland, Landscape::Wasteland, Landscape::Winterworld]
            .into_iter().rev().max_by_key(|l| count[*l as usize]).unwrap_or(Landscape::Greenland)
    }
}

fn direction(d: Dir) -> Direction {
    match d {
        Dir::W => Direction::West,
        Dir::NW => Direction::NorthWest,
        Dir::NE => Direction::NorthEast,
        Dir::E => Direction::East,
        Dir::SE => Direction::SouthEast,
        Dir::SW => Direction::SouthWest,
    }
}

/// Any number that stays the same as long as the thing exists.
fn fixed(id: Id) -> u32 {
    id.number.wrapping_mul(0x9e37_79b1).rotate_left(9)
}

/// Where a builder hammers in this turn, from the door: he goes along the wall and back, no
/// further at a time than he gets at a walk.
fn beside_the_wall(who: u32, turn: u32) -> [f32; 2] {
    let along = 4 - (4 - (turn.wrapping_add(who) % 8) as i32).abs();
    let away = (turn ^ who).wrapping_mul(0x9e37_79b1) >> 16;
    [along as f32 * 14.0 - 28.0, (away % 3) as f32 * 8.0]
}

/// What a player of Widelands sees, as Settlers II would call it.
pub struct Stage {
    own: Arc<OwnLook>,
    tables: Arc<Tables>,
    scene: Scene,
    time: Option<u32>,
    /// Of the small numbers of things, see [`Self::landscape`].
    winter: bool,
    scratch: own_scene::Scene,
    sprites: Vec<Sprite>,
    /// Pixels of the screen for one of the land.
    zoom: f32,
    /// For whoever shows all of it in a way of their own, as in 3D.
    solid: bool,
    kept: Kept,
}

/// What [`Stage::whole`] has told.
#[derive(Default)]
struct Kept {
    /// What stands on each node, and whether it is marked.
    stood: Vec<(Option<Stood>, bool)>,
    /// Where something stands that is told for every picture.
    always: BTreeSet<u32>,
    /// The next rows to be told of.
    rows: usize,
    /// Counts the pictures.
    turn: usize,
}

/// The first number of [`equals::rare`] trees among the kinds of trees, for [`Stage::solid`].
const RARE: u8 = look::RARE_TREES;

/// So many nodes are looked at for each picture, and of the land in front of the eyes one row of so many. What stands
/// still there is told a moment later than in the flat picture.
const NODES: usize = 4096;
const NEAR: usize = 8;

impl Stage {
    pub fn new(state: &State, eyes: &Eyes, own: Arc<OwnLook>, tables: Arc<Tables>, landscape: Landscape) -> Self {
        let size = eyes.land.size;
        let mut land = Land::new(landscape, size.w, size.h, 0);
        land.grid = GRID;
        land.heights = state.ground.size.points().map(|p| state.ground[p].height).collect();
        land.shade_all();
        // (whoever conquers a house has one of the other tribe)
        let tribes: BTreeSet<&str> = state.players.iter().skip(1).map(|p| state.data.tribes[usize::from(p.tribe)].name.as_str()).collect();
        let theirs = state.data.buildings.iter().zip(&tables.houses).filter(|(b, _)| {
            let tribe = split(&state.data, &b.object.name).0;
            tribe.is_empty() || tribes.contains(tribe)
        });
        land.drawings = theirs.filter_map(|(_, house)| house.as_ref()?.own).collect();
        // (player 1 is the first one)
        let players = state.players.iter().enumerate().skip(1).map(|(n, p)| {
            let tribe = usize::from(p.tribe);
            let nation = tables.nations.get(tribe).copied().unwrap_or(Nation::Romans);
            let player = n as u8;
            let stone = Sprite {
                animation: own.index().tribe(tribe, "frontier"),
                time: 0,
                place: [0.0; 2],
                player,
                alpha: 255,
                part: 100,
                id: None,
                node: Pt::default(),
            };
            Player {
                folk: Folk(FIRST_TRIBE + p.tribe as u8),
                stone: own.part(&stone, 1.0),
                ..Player::new(nation, own.index().color(player))
            }
        });
        let scene = Scene::new(land, players.collect());
        let mut stage = Self {
            own,
            tables,
            scene,
            time: None,
            winter: landscape.is_winter(),
            scratch: own_scene::Scene::default(),
            sprites: Vec::new(),
            zoom: 1.0,
            solid: false,
            kept: Kept::default(),
        };
        stage.look(state, eyes);
        stage
    }

    /// The same for [`Self::whole`]: without any picture of Widelands, and with the nearest of Settlers II for everything.
    pub fn solid(state: &State, eyes: &Eyes, own: Arc<OwnLook>, tables: Arc<Tables>, landscape: Landscape) -> Self {
        let mut stage = Self { solid: true, ..Self::new(state, eyes, own, tables, landscape) };
        stage.look(state, eyes);
        stage
    }

    pub fn land(&self) -> &Land {
        &self.scene.land
    }

    /// What was told last.
    pub fn told(&self) -> &Scene {
        &self.scene
    }

    /// The colour of each terrain of Widelands on the small map if the land has this ground.
    pub fn colors(&self, ground: &Ground) -> Vec<[u8; 3]> {
        let color = |t: &u8| ground.terrains.iter().find(|g| g.terrain == *t).map_or([128; 3], |g| g.minimap);
        self.tables.terrains.iter().map(color).collect()
    }

    /// After [`Eyes::look`], and when a planned road has changed.
    pub fn look(&mut self, state: &State, eyes: &Eyes) {
        self.time = Some(state.time);
        let size = eyes.land.size;
        let land = &mut self.scene.land;
        land.bridges.clear();
        let mut bent = Vec::new();
        for (i, node) in eyes.land.nodes.iter().enumerate() {
            let p = size.point(i);
            if land.heights[i] != node.height {
                land.heights[i] = node.height;
                bent.push(p);
            }
            let [right, below] = [0, 1].map(|t| {
                let ground = u16::from_le_bytes(node.terrains[t]);
                let on_map = self.tables.map.as_ref().and_then(|m| m.ground(i, t, ground));
                on_map.unwrap_or_else(|| self.tables.terrains[usize::from(ground)])
            });
            land.terrains[i] = [below, right];
            land.roads[i] = [0, 2, 4].map(|shift| match node.roads >> shift & 3 {
                road::USUAL => Some(RoadKind::Normal),
                road::BUSY => Some(RoadKind::Upgraded),
                road::WATER => Some(RoadKind::Boat),
                _ => None,
            });
            if self.solid && eyes.sees(p) {
                land.bridges.extend(eyes.bridges_of(p).map(|(way, busy)| Bridge { x: p.x, y: p.y, way, busy }));
            }
            let sees = eyes.sees(p);
            land.fog[i] = match sees {
                true => Fog::Visible,
                false if eyes.knows(p) => Fog::Seen,
                false => Fog::Unseen,
            };
            let (owner, edge) = if land.fog[i] == Fog::Unseen { (0, false) } else { eyes.border(state, p) };
            land.owners[i] = owner;
            land.stones[i] = [0; 4];
            if edge && owner > 0 {
                let halfway = |d| {
                    let (o, e) = eyes.border(state, state.ground.next(p, d));
                    if e && (o == owner || o == 0) { owner } else { 0 }
                };
                land.stones[i] = [owner, halfway(Dir::E), halfway(Dir::SE), halfway(Dir::SW)];
            }
        }
        for p in bent {
            land.shade_around(p.x, p.y);
        }
    }

    /// What there is to be drawn. `ahead`: milliseconds since the last step.
    pub fn scene(&mut self, state: &State, eyes: &Eyes, camera: &Camera, size: (u32, u32), ahead: u32) -> &Scene {
        self.zoom = camera.zoom;
        let now = self.begin(state, eyes, ahead);
        let all = eyes.land.size;
        let seen = window(&self.scene.land, camera, size);
        // (the view repeats what is there more than once)
        let (columns, rows) = (seen.columns.min(all.w.into()), seen.rows.min(all.h.into()));
        for y in 0..rows as i32 {
            for x in 0..columns as i32 {
                let p = all.wrap(seen.x + x, seen.y + y);
                self.node(state, eyes, p, now);
            }
        }
        for (p, sign) in &eyes.signs {
            self.sign(eyes, *p, *sign, 255);
        }
        &self.scene
    }

    /// The whole map for somebody who keeps in mind what stands there: houses, flags, fires and ships being built, and
    /// in the windows `near` whoever moves; but of what stands still only that in some rows, in others for each
    /// picture, and what is another thing than before. Which rows is the answer; after [`Self::forget`] it is all of
    /// them. No node may be in two windows, and none beyond the edge of the map. `marked`: where it matters what can
    /// be built, if that is to be shown.
    pub fn whole(&mut self, state: &State, eyes: &Eyes, near: &[Window], marked: impl Iterator<Item = Pt>, ahead: u32) -> (&Scene, Range<usize>) {
        let now = self.begin(state, eyes, ahead);
        let all = eyes.land.size;
        let (wide, high) = (usize::from(all.w), usize::from(all.h));
        let mut kept = std::mem::take(&mut self.kept);
        let rows = if kept.stood.is_empty() {
            kept.stood.resize(all.count(), (None, false));
            0..high
        } else {
            kept.rows..(kept.rows + NODES.div_ceil(wide)).min(high)
        };
        kept.rows = if rows.end < high { rows.end } else { 0 };
        kept.turn = kept.turn.wrapping_add(1);
        for i in rows.start * wide..rows.end * wide {
            self.keep(&mut kept, state, eyes, i, true, now);
        }
        for window in near {
            for y in window.y as usize..window.y as usize + window.rows as usize {
                for i in (y * wide + window.x as usize..).take(window.columns as usize) {
                    let p = all.point(i);
                    let worked_on = !state.ground[p].bobs.is_empty();
                    if !rows.contains(&y) && (worked_on || y % NEAR == kept.turn % NEAR) {
                        // (a tree falls while somebody cuts it)
                        self.keep(&mut kept, state, eyes, i, worked_on, now);
                    }
                    if worked_on && eyes.sees(p) {
                        self.all_there(state, eyes, p, now);
                    }
                }
            }
        }
        for i in &kept.always {
            self.stands(state, eyes, all.point(*i as usize), now);
        }
        self.kept = kept;
        if eyes.show.places {
            marked.for_each(|p| self.place_at(state, eyes, p));
        }
        for (p, sign) in &eyes.signs {
            self.sign(eyes, *p, *sign, 255);
        }
        (&self.scene, rows)
    }

    /// Looks what stands on a node, for [`Self::whole`]: that is told if it is something else than before, or if it is
    /// its `turn`. What does not stand still is told for every picture from then on.
    fn keep(&mut self, kept: &mut Kept, state: &State, eyes: &Eyes, i: usize, turn: bool, now: u32) {
        let p = eyes.land.size.point(i);
        let known = eyes.known(state, p);
        let marked = known.is_some_and(|k| k.2) && eyes.player.is_some_and(|player| {
            let there = state.ground[p].standing.and_then(|s| state.as_immovable(s.id));
            there.is_some_and(|i| i.marked.contains(&player))
        });
        let stood = (known.map(|k| k.1), marked);
        let still = match stood {
            (None, _) => true,
            (Some(Stood::Immovable(kind)), false) => !matches!(self.tables.plants[kind.index()], Some(Plant::Ship | Plant::Fire)),
            _ => false,
        };
        let before = std::mem::replace(&mut kept.stood[i], stood);
        if still {
            kept.always.remove(&(i as u32));
            if turn || before != stood {
                self.stands(state, eyes, p, now);
            }
        } else {
            kept.always.insert(i as u32);
        }
    }

    /// Whoever kept in mind what stands there has not looked for a while: the next [`Self::whole`] tells everything.
    /// (The eyes may be others, too, so the land and its fog are looked at anew even if no time has passed.)
    pub fn forget(&mut self) {
        (self.kept, self.time) = (Kept::default(), None);
    }

    /// Takes away what the last picture had. The answer is the time of the new one.
    fn begin(&mut self, state: &State, eyes: &Eyes, ahead: u32) -> u32 {
        for (player, n) in self.scene.players.iter_mut().zip(1..) {
            let color = self.own.index().color(n);
            if player.color != color {
                (player.color, player.shades) = (color, Player::new(player.nation, color).shades);
            }
        }
        if self.time != Some(state.time) {
            self.look(state, eyes);
        }
        self.scene.time = state.time + ahead;
        self.scene.things.clear();
        self.scene.others.clear();
        self.scene.marks.clear();
        self.scene.time
    }

    fn sign(&mut self, eyes: &Eyes, p: Pt, sign: Sign, alpha: u8) {
        let what = match sign {
            Sign::Flag => MarkInfo::Site(Site::Flag),
            Sign::Small => MarkInfo::Site(Site::Hut),
            Sign::Medium => MarkInfo::Site(Site::House),
            Sign::Big => MarkInfo::Site(Site::Castle),
            Sign::Mine => MarkInfo::Site(Site::Mine),
            Sign::Port => MarkInfo::Site(Site::Harbor),
            Sign::Area | Sign::Special | Sign::Target => MarkInfo::Range,
            Sign::Even | Sign::WaterEven => MarkInfo::RoadNext(0),
            Sign::Up | Sign::WaterUp => MarkInfo::RoadNext(1),
            Sign::SteepUp | Sign::WaterSteepUp => MarkInfo::RoadNext(3),
            Sign::Down | Sign::WaterDown => MarkInfo::RoadNext(-1),
            Sign::SteepDown | Sign::WaterSteepDown => MarkInfo::RoadNext(-3),
        };
        let picture = Sprite { alpha, ..still(self.own.index().sign(sign), 0, p) };
        // (the time of signs that move)
        let picture = Sprite { time: if eyes.sees(p) { self.scene.time } else { 0 }, ..picture };
        let other = self.own.part(&picture, self.zoom);
        self.scene.marks.push(Mark { other, ..Mark::new(p.x, p.y, what) });
    }

    fn push(&mut self, p: Pt, player: u8, what: What, other: Foreign) {
        // (whoever belongs to nobody has no place in the list of players)
        self.scene.things.push(Thing { x: p.x, y: p.y, player: player.wrapping_sub(1), number: 0, what });
        self.scene.others.push(other);
    }

    /// The last thing is this one.
    fn number(&mut self, id: Id) {
        if let Some(thing) = self.scene.things.last_mut() {
            thing.number = id.number;
        }
    }

    /// Widelands' own pictures of something.
    fn parts(&self, sprites: &[Sprite]) -> Vec<Part> {
        if self.solid { Vec::new() } else { self.above(sprites) }
    }

    /// The same for what lies above everything else.
    fn above(&self, sprites: &[Sprite]) -> Vec<Part> {
        sprites.iter().filter_map(|s| self.own.part(s, self.zoom)).collect()
    }

    fn node(&mut self, state: &State, eyes: &Eyes, p: Pt, now: u32) {
        let sees = eyes.sees(p);
        if sees {
            for bridge in eyes.bridges_at(p) {
                let picture = Sprite { time: now, ..still(*bridge, state.ground[p].owner, p) };
                let whole = self.parts(&[picture]);
                self.push(p, state.ground[p].owner, What::Other { group: Group::Buildings, way: None }, Foreign { whole, ..Default::default() });
            }
        }
        self.stands(state, eyes, p, now);
        if sees {
            self.all_there(state, eyes, p, now);
        }
        if eyes.show.places {
            self.place_at(state, eyes, p);
        }
    }

    /// What stands there.
    fn stands(&mut self, state: &State, eyes: &Eyes, p: Pt, now: u32) {
        let sees = eyes.sees(p);
        if let Some((owner, stood, there)) = eyes.known(state, p) {
            if there && !sees {
                // a large building of which somebody sees another part
                let i = self.scene.land.index(p.x, p.y);
                self.scene.land.fog[i] = Fog::Seen;
            }
            let mut sprites = std::mem::take(&mut self.sprites);
            sprites.clear();
            eyes.whole(state, p, there, &mut sprites);
            self.standing(state, eyes, p, (owner, stood), there && sees, now, &sprites);
            self.sprites = sprites;
        } else if let Some(map) = &self.tables.map
            && let Some(picture) = map.only_there(eyes.land.size.index(p))
            && state.ground[p].standing.is_none()
            && eyes.knows(p)
        {
            self.push(p, 0, What::Nature(NatureInfo::Decoration(picture), None), Foreign::default());
        }
    }

    /// Everybody who is there.
    fn all_there(&mut self, state: &State, eyes: &Eyes, p: Pt, now: u32) {
        // (whoever lets an animal go stands before it)
        let animal = |id: &Id| state.as_bob(*id).is_some_and(|b| matches!(b.job, bob::Job::Critter(_)));
        for animals in [true, false] {
            for id in state.ground[p].bobs.iter().filter(|id| animal(id) == animals) {
                self.somebody(state, eyes, *id, now);
            }
        }
    }

    fn place_at(&mut self, state: &State, eyes: &Eyes, p: Pt) {
        if let Some(player) = eyes.player
            && let Some(sign) = place_sign(state.ground.caps_for(player, p))
        {
            self.sign(eyes, p, sign, if eyes.sees(p) { 255 } else { 77 });
        }
    }

    /// `sprites`: the same thing as Widelands shows it.
    #[allow(clippy::too_many_arguments)]
    fn standing(&mut self, state: &State, eyes: &Eyes, p: Pt, (owner, stood): (u8, Stood), live: bool, now: u32, sprites: &[Sprite]) {
        let id = state.ground[p].standing.map(|s| s.id);
        match stood {
            Stood::Flag => {
                let flag = id.filter(|_| live).and_then(|id| state.as_flag(id));
                let mut goods = [None; 8];
                let mut drawn = Vec::new();
                let mut kind = FlagKind::Normal;
                if let Some(f) = flag {
                    for (good, w) in goods.iter_mut().zip(&f.wares) {
                        let kind = state.as_ware(w.ware).map(|w| w.kind.index());
                        *good = kind.and_then(|n| self.tables.goods[n]);
                        drawn.push(kind.and_then(|n| self.tables.drawn[n]));
                    }
                    for r in f.roads.iter().flatten().filter_map(|r| state.as_road(*r)) {
                        kind = match (kind, r.waterway, r.busy) {
                            (_, true, _) => FlagKind::Water,
                            (FlagKind::Normal, _, true) => FlagKind::Large,
                            _ => kind,
                        };
                    }
                }
                let (flag, wares) = sprites.split_at(sprites.len().min(1));
                let wares: &[Sprite] = if self.solid { &[] } else { wares };
                let wares: Vec<Part> = wares.iter().take(8).filter_map(|s| self.own.part(&Sprite { place: [0.0; 2], ..*s }, self.zoom)).collect();
                let whole = self.parts(flag);
                self.push(p, owner, What::Flag { kind, goods }, Foreign { whole, goods: wares, wares: drawn, ..Default::default() });
            }
            Stood::Immovable(kind) => self.immovable(state, eyes, p, (owner, kind), id.filter(|_| live), now, sprites),
            Stood::Building(kind) => {
                let b = id.filter(|_| live).and_then(|id| state.as_building(id));
                let whole = self.parts(sprites);
                let Some((mut info, goods)) = self.house(state, owner, kind) else {
                    return self.push(p, owner, What::Other { group: Group::Buildings, way: None }, Foreign { whole, ..Default::default() });
                };
                if let (Some(b), Some(id)) = (b, id) {
                    self.life(state, id, b, now, &mut info);
                }
                let wares = self.tables.heaps[kind.index()].map(|w| self.tables.drawn[w?.index()]).to_vec();
                self.push(p, owner, What::Building(info), Foreign { whole, goods, wares, ..Default::default() });
            }
            Stood::Site { becomes, was, done, goes } => {
                let b = id.filter(|_| live).and_then(|id| state.as_building(id));
                let whole = self.parts(sprites);
                let Some((info, _)) = self.house(state, owner, becomes) else {
                    return self.push(p, owner, What::Other { group: Group::Buildings, way: None }, Foreign { whole, ..Default::default() });
                };
                // the old house stands until the new one has grown over it
                let old = was.and_then(|was| self.house(state, owner, was)).filter(|_| done < 1 << 16);
                let enhances = old.is_some();
                if self.solid
                    && done < 1 << 15
                    && let Some((info, _)) = old
                {
                    // (two houses cannot stand in the same place: there the new one comes when it is half done)
                    self.push(p, owner, What::Building(info), Foreign::default());
                    if let (Some(b), Some(id)) = (b, id) {
                        self.builder(state, eyes, id, b, owner, now);
                    }
                    return;
                }
                let old = old.filter(|_| !self.solid);
                let before = Foreign { whole, ..Default::default() };
                let mut other = Foreign::default();
                match old {
                    Some((info, _)) => self.push(p, owner, What::Building(info), before),
                    None => other = before,
                }
                let stage = self.stage(b, done, goes, enhances && !self.solid);
                self.push(p, owner, What::Building(BuildingInfo { stage, ..info }), other);
                if let (Some(b), Some(id)) = (b, id) {
                    self.builder(state, eyes, id, b, owner, now);
                }
            }
        }
    }

    fn stage(&self, b: Option<&House_>, done: u32, goes: bool, enhances: bool) -> look::Stage {
        let left = if goes { (1u32 << 16).saturating_sub(done) } else { done };
        let half = |from: u32| ((u64::from(left.saturating_sub(from)) * 200) >> 16).min(100) as u8;
        let site = b.and_then(|b| b.site());
        let mut heaps = [0u32; 2];
        for q in b.iter().flat_map(|b| &b.queues) {
            if let Item::Ware(w) = q.item {
                heaps[usize::from(self.tables.stones[w.index()])] += q.filled();
            }
        }
        if done == 0 && !goes && !enhances && site.is_some_and(|s| s.builder.is_none()) && heaps == [0; 2] {
            return look::Stage::Levelling;
        }
        let [boards, stones] = heaps.map(|n| n.min(8) as u8);
        // (nobody takes the frame down again: the new house grows out of the old one)
        let (frame, walls) = if enhances { (0, ((u64::from(done) * 100) >> 16) as u8) } else { (half(0), half(1 << 15)) };
        look::Stage::Construction { boards, stones, frame, walls }
    }

    /// A house as Settlers II knows it, and the good before its door.
    fn house(&self, state: &State, owner: u8, kind: BuildingId) -> Option<(BuildingInfo, Vec<Part>)> {
        let house = match self.tables.houses[kind.index()] {
            None if self.solid => House { like: Building::Storehouse, own: None, heap: Heap::Nothing, busy: false, tent: false },
            house => house?,
        };
        // Whoever conquers a house has one in the manner of those who built it.
        let name = &state.data.buildings[kind.index()].object.name;
        let tribe = split(&state.data, name).0;
        let own = || state.players.get(usize::from(owner)).map_or(0, |p| usize::from(p.tribe));
        let tribe = state.data.tribes.iter().position(|t| t.name == tribe).unwrap_or_else(own);
        let mut info = BuildingInfo::new(house.like, self.tables.nations[tribe]);
        info.folk = Folk(FIRST_TRIBE + tribe as u8);
        info.own = house.own;
        if house.tent {
            info.stage = look::Stage::Tent;
        }
        let mut goods = Vec::new();
        if let Heap::Good(good) = house.heap {
            info.heap = [Some(good); 3];
        }
        for (n, ware) in self.tables.heaps[kind.index()].into_iter().enumerate() {
            let Some(ware) = ware else { continue };
            info.heap[n] = self.tables.goods[ware.index()];
            if self.solid {
                continue;
            }
            let idle = wusel_wl::immovable::animation(&state.data.wares[ware.index()].object, "idle");
            goods.extend(self.own.part(&still(self.own.index().ware(ware, idle), 0, Pt::default()), self.zoom));
        }
        Some((info, goods))
    }

    /// What goes on in and at a house.
    fn life(&self, state: &State, id: Id, b: &House_, now: u32, info: &mut BuildingInfo) {
        let busy = self.tables.houses[b.kind.index()].is_some_and(|h| h.busy);
        info.door_open = !b.leaving.is_empty() || self.passes(state, b);
        if let Some(production) = b.production() {
            info.staffed = busy && production.complete();
            info.stopped = production.stopped;
            info.productivity = production.percent().min(100) as u8;
            let animation = state.data.buildings[b.kind.index()].object.animations.get(usize::from(b.animation));
            if busy && production.complete() && animation.is_some_and(|a| a.name.starts_with("working")) {
                info.work = Some(Progress::new(now.saturating_sub(b.since) % SHIFT, SHIFT));
            }
        }
        if b.military().is_some() {
            info.soldiers = state.present_soldiers(id).len().min(255) as u8;
            info.staffed = info.soldiers > 0;
        }
    }

    /// Whether somebody is between a house and its flag.
    fn passes(&self, state: &State, b: &House_) -> bool {
        let walks = |p: Pt, d: Dir| state.ground[p].bobs.iter().any(|id| {
            state.as_bob(*id).is_some_and(|x| x.walking == Some(d) && x.animation != NO_ANIMATION)
        });
        walks(b.at, Dir::NW) || walks(state.ground.next(b.at, Dir::SE), Dir::SE)
    }

    /// Whether this is the builder of a site who is there: [`Self::builder`] shows him.
    fn builds(&self, state: &State, id: Id, b: &Bob) -> bool {
        let site = state.ground[b.at].standing.and_then(|s| state.as_building(s.id)).filter(|h| h.at == b.at);
        b.walking.is_none() && site.and_then(|h| h.site()).is_some_and(|s| s.builder == Some(id))
    }

    /// Widelands' builders hammer in one place. Those of Settlers II walk about on their site.
    fn builder(&mut self, state: &State, eyes: &Eyes, id: Id, b: &House_, owner: u8, now: u32) {
        let Some(site) = b.site() else { return };
        let Some(builder) = site.builder else { return };
        let Some(nation) = state.players.get(usize::from(owner)).map(|p| self.tables.nations[usize::from(p.tribe)]) else { return };
        let (turn, walks) = BUILDER;
        let time = now.wrapping_add(fixed(id) % turn);
        let place = |turn: u32| beside_the_wall(fixed(id), turn);
        let (from, to, since) = (place(time / turn), place(time / turn + 1), time % turn);
        let side = if from[0] < -5.0 { -1 } else { i8::from(from[0] > 5.0) };
        let steps = turn - walks;
        let (pose, at) = match since.checked_sub(steps) {
            Some(gone) => {
                let t = gone as f32 / walks as f32;
                (Pose::Walk { cycle: t * 1.5 }, [0, 1].map(|i| from[i] + (to[i] - from[i]) * t))
            }
            None if site.working => (Pose::Work(Work::Build { side }, Progress::new(since % (28 * STEP), 28 * STEP)), from),
            None => (Pose::Stand, from),
        };
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let direction = match (dx > 0.0, dy) {
            (true, 0.0) => Direction::East,
            (false, 0.0) => Direction::West,
            (true, ..0.0) => Direction::NorthEast,
            (false, ..0.0) => Direction::NorthWest,
            (true, _) => Direction::SouthEast,
            (false, _) => Direction::SouthWest,
        };
        let info = SettlerInfo { person: Person::Worker(Job::Builder), nation, carrying: None, direction, pose, armored: false, clothes: None, load: None };
        // (Widelands' own picture of him stays where it is)
        let closer = GRID.width as f32 / Grid::SECOND.width as f32;
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.sprites.clear();
        if !self.solid && state.as_bob(builder).is_some_and(|b| b.animation != NO_ANIMATION) {
            eyes.figure(state, builder, now, &mut scratch, at.map(|v| -v * closer));
        }
        let whole = self.parts(&scratch.sprites);
        self.scratch = scratch;
        self.push(b.at, owner, What::Settler(info, Some(Way::FromDoor(at))), Foreign { whole, ..Default::default() });
        self.number(builder);
    }

    #[allow(clippy::too_many_arguments)]
    fn immovable(&mut self, state: &State, eyes: &Eyes, p: Pt, (owner, kind): (u8, ImmovableId), live: Option<Id>, now: u32, sprites: &[Sprite]) {
        let thing = live.and_then(|id| state.as_immovable(id));
        let marked = thing.is_some_and(|i| eyes.player.is_some_and(|x| i.marked.contains(&x)));
        let (own, over) = sprites.split_at(sprites.len() - usize::from(marked && sprites.len() > 1));
        let other = Foreign { whole: self.parts(own), over: self.above(over), ..Default::default() };
        let mut plant = self.tables.plants[kind.index()];
        if let (Some(map), None | Some(Plant::Nature(_))) = (&self.tables.map, plant) {
            let nature = plant.and_then(|p| if let Plant::Nature(n) = p { Some(n) } else { None });
            plant = map.as_on_map(eyes.land.size.index(p), kind, nature).map(Plant::Nature);
        }
        let what = match plant {
            Some(Plant::Nature(mut nature)) => {
                if let NatureInfo::Tree { phase, .. } = &mut nature
                    && let Some(left) = live.and_then(|id| self.cuts(state, id, p, now))
                    && left < FALLS
                {
                    *phase = TreePhase::Falling(Progress::new(FALLS - left, FALLS));
                }
                if let NatureInfo::Tree { kind: tree, .. } = &mut nature
                    && let Some(rare) = self.tables.rare[kind.index()].filter(|_| self.solid)
                {
                    *tree = RARE + rare;
                }
                What::Nature(nature, None)
            }
            Some(Plant::Ship) => {
                let done = thing.and_then(|i| eyes.built(state, i)).unwrap_or(0);
                What::ShipSite((done * 100 >> 16).clamp(3, 100) as u8)
            }
            Some(Plant::Fire) => match thing {
                Some(i) => {
                    let length = self.tables.burns.get(&kind).copied().unwrap_or(1);
                    What::Fire(FireInfo { large: true, progress: Progress::new(now.saturating_sub(i.since).min(length), length) })
                }
                None => return,
            },
            None => What::Other { group: Group::Nature, way: None },
        };
        self.push(p, owner, what, other);
    }

    /// How many milliseconds somebody who cuts this tree still needs.
    fn cuts(&self, state: &State, tree: Id, p: Pt, now: u32) -> Option<u32> {
        state.ground[p].bobs.iter().find_map(|id| {
            let b = state.as_bob(*id)?;
            let object = b.tasks.iter().rev().find_map(|t| match t {
                Task::Program { object, .. } => Some(*object),
                _ => None,
            })?;
            let (work, progress) = self.at_work(state, b, now).filter(|_| object == Some(tree))?;
            (work == Work::Chop).then_some(progress.length - progress.done)
        })
    }

    /// What a worker does out in the land, and how far he is with it: all pictures of the same
    /// work that come one after another in his program.
    fn at_work(&self, state: &State, b: &Bob, now: u32) -> Option<(Work, Progress)> {
        let bob::Job::Worker(w) = &b.job else { return None };
        let Who::Worker(job) = self.tables.workers[w.kind.index()] else { return None };
        let (data, program, line) = program_of(state, b)?;
        let step = |n: usize| match program.actions.get(n)? {
            WorkerAction::Animate { animation, duration } => {
                let name = &data.object.animations.get(usize::from(*animation))?.name;
                Some((*animation, *duration, equals::work(job, name, &program.name)?))
            }
            _ => None,
        };
        let (animation, _, work) = step(line).filter(|s| s.0 == b.animation)?;
        let sounds = |n: usize| matches!(program.actions.get(n), Some(WorkerAction::PlaySound(_)));
        let same = |n: &usize| sounds(*n) || step(*n).is_some_and(|s| s.2 == work);
        let first = (0..line).rev().take_while(same).last().unwrap_or(line);
        let last = (line + 1..program.actions.len()).take_while(same).last().unwrap_or(line);
        let time = |a: std::ops::Range<usize>| a.filter_map(step).map(|s| s.1).sum::<u32>();
        // his picture began with the first of the same ones
        let began = (first..line).rev().take_while(|n| sounds(*n) || step(*n).is_some_and(|s| s.0 == animation)).last().unwrap_or(line);
        let length = time(first..last + 1);
        let done = time(first..began) + now.saturating_sub(b.since);
        Some((work, Progress::new(done.min(length), length)))
    }

    fn somebody(&mut self, state: &State, eyes: &Eyes, id: Id, now: u32) {
        let Some(b) = state.as_bob(id).filter(|b| b.animation != NO_ANIMATION && !self.builds(state, id, b)) else { return };
        let owner = state.owner(id);
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.sprites.clear();
        scratch.bars.clear();
        eyes.figure(state, id, now, &mut scratch, [0.0; 2]);
        // health is drawn over everybody, whoever has made the picture
        let first_bar = scratch.bars.first().map_or(scratch.sprites.len(), |b| b.after);
        let whole = self.parts(&scratch.sprites[..first_bar]);
        let mut over: Vec<Part> = scratch.bars.iter().map(OwnLook::bar).collect();
        over.extend(self.above(&scratch.sprites[first_bar..]));
        self.scratch = scratch;
        let mut other = Foreign { whole, over, ..Default::default() };

        let (mut from, mut way, mut dir) = (b.at, None, None);
        if let Some(d) = b.walking {
            from = state.ground.next(b.at, d.opposite());
            let done = (now.saturating_sub(b.walk.0) as f32 / (b.walk.1.saturating_sub(b.walk.0)).max(1) as f32).min(1.0);
            (way, dir) = (Some(Way::ToNext(done)), Some(direction(d)));
            other.shift[1] = -eyes.on_bridge(state, from, d, done);
        }
        let nation = |owner: u8| state.players.get(usize::from(owner)).map_or(Nation::Romans, |p| self.tables.nations[usize::from(p.tribe)]);
        let what = match &b.job {
            bob::Job::Worker(w) => {
                let mut info = SettlerInfo {
                    person: Person::Carrier { fat: false },
                    nation: nation(owner),
                    carrying: None,
                    direction: dir.unwrap_or(if fixed(id) & 2 == 0 { Direction::SouthEast } else { Direction::SouthWest }),
                    pose: if way.is_some() { Pose::Walk { cycle: 0.0 } } else { Pose::Stand },
                    armored: false,
                    clothes: self.tables.clothes[w.kind.index()].map(|c| match c {
                        Clothes::Trade { trade, .. } => Clothes::Trade { trade, tool: w.ware.is_none() },
                        beast => beast,
                    }),
                    load: None,
                };
                if let Some(ware) = w.ware.and_then(|w| state.as_ware(w)) {
                    info.carrying = self.tables.goods[ware.kind.index()];
                    if info.carrying.is_none() {
                        info.load = self.tables.drawn[ware.kind.index()];
                    }
                    if info.carrying.is_none() && !self.solid {
                        other.beside.extend(self.in_arms(eyes, ware.kind, info.direction));
                    }
                }
                self.who(state, id, b, w, now, &mut info);
                What::Settler(info, way)
            }
            bob::Job::Ship(ship) => {
                let direction = dir.unwrap_or_else(|| self.heading(state, b, ship.kind));
                let expedition = ship.voyage.is_some();
                let info = ShipInfo { nation: nation(owner), direction, sailing: way.is_some(), loaded: !ship.loads.is_empty(), expedition };
                What::Ship(info, way)
            }
            bob::Job::Critter(c) => match self.tables.critters[c.kind.index()][usize::from(self.winter)].or_else(|| self.solid.then(|| self.tables.nearest[c.kind.index()])) {
                Some(species) => {
                    let pose = match way {
                        Some(_) => AnimalPose::Walk { cycle: 0.0 },
                        None if self.is_shot(state, id, b.at) => AnimalPose::Dead,
                        None => AnimalPose::Stand,
                    };
                    let direction = dir.unwrap_or(Direction::ALL[fixed(id) as usize % 6]);
                    What::Nature(NatureInfo::Animal { species, direction, pose, fading: None }, way)
                }
                None => What::Other { group: Group::Nature, way: dir.zip(way).or(Some((Direction::East, Way::ToNext(0.0)))) },
            },
        };
        self.push(from, owner, what, other);
        self.number(id);
    }

    /// Where the ship looked when it stood still.
    fn heading(&self, state: &State, b: &Bob, _: ShipId) -> Direction {
        // away from the land
        Dir::ALL.into_iter().find(|d| !state.ground.swimmable(state.ground.next(b.at, d.opposite()))).map_or(Direction::East, direction)
    }

    /// A hunter is with it.
    fn is_shot(&self, state: &State, animal: Id, p: Pt) -> bool {
        state.ground[p].bobs.iter().filter_map(|id| state.as_bob(*id)).any(|b| {
            b.walking.is_none() && b.tasks.iter().any(|t| matches!(t, Task::Program { object: Some(o), .. } if *o == animal))
        })
    }

    /// A ware that Settlers II does not know, before whoever carries it.
    fn in_arms(&self, eyes: &Eyes, ware: WareId, direction: Direction) -> Option<Part> {
        let place = match direction {
            Direction::East | Direction::SouthEast | Direction::NorthEast => [3.0, -9.0],
            _ => [-3.0, -9.0],
        };
        let mut part = self.own.part(&Sprite { place, ..still(eyes.ware(ware), 0, Pt::default()) }, self.zoom)?;
        // (smaller than on the ground, as the goods in the hands of Settlers II's people)
        part.scale *= 0.75;
        Some(part)
    }

    fn who(&self, state: &State, id: Id, b: &Bob, w: &bob::Worker, now: u32, info: &mut SettlerInfo) {
        let fat = fixed(id) & 1 != 0;
        info.person = match self.tables.workers[w.kind.index()] {
            Who::Worker(job) => Person::Worker(job),
            Who::Carrier => Person::Carrier { fat },
            Who::Donkey => Person::Donkey,
            Who::Ferry => Person::Boat,
            Who::Soldier => Person::Worker(Job::Private),
        };
        if let Some(s) = &w.soldier {
            let most = state.data.workers[w.kind.index()].soldier.as_ref().map_or(1, |d| {
                [&d.health, &d.attack, &d.defense, &d.evade].iter().map(|l| l.max_level).sum::<u32>()
            });
            const RANKS: [Job; 5] = [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];
            info.person = Person::Worker(RANKS[(s.total() * 4 / most.max(1)).min(4) as usize]);
            if b.walking.is_none() {
                self.fight(state, id, b, s, now, info);
            }
            return;
        }
        if b.walking.is_some() {
            return;
        }
        if !self.solid
            && let Some(Clothes::Trade { trade, .. }) = info.clothes
            && let Some(busy) = busy(state, b, trade, now)
        {
            info.clothes = Some(busy);
        }
        if let Some((work, progress)) = self.at_work(state, b, now) {
            info.pose = Pose::Work(work, paced(work, progress));
            if let Work::Fish { .. } = work {
                let water = Dir::ALL.into_iter().find(|d| state.ground.swimmable(state.ground.next(b.at, *d)));
                info.direction = water.map_or(info.direction, direction);
            }
            return;
        }
        // Whoever waits on a road for a long time passes it with something.
        let waits = now.saturating_sub(b.since);
        if let (Person::Carrier { .. }, None) = (info.person, info.carrying) {
            let turn = waits.wrapping_add(fixed(id) % (BORED / 2));
            let (round, since) = (turn / BORED, turn % BORED);
            const LONG: u32 = 5250;
            if waits > BORED / 2 && since < LONG {
                info.pose = Pose::Idle { number: round.wrapping_add(fixed(id) >> 8), progress: Progress::new(since, LONG) };
            }
        }
    }

    fn fight(&self, state: &State, id: Id, b: &Bob, s: &wusel_wl::soldier::Soldier, now: u32, info: &mut SettlerInfo) {
        let Some(data) = state.data.workers.get(match &b.job {
            bob::Job::Worker(w) => w.kind.index(),
            _ => return,
        }).and_then(|w| w.soldier.as_ref()) else { return };
        let has = |all: &[Vec<(u16, wusel_formats_wl::model::Levels)>; 2]| all.iter().flatten().any(|a| a.0 == b.animation);
        let act = match () {
            _ if has(&data.attack_success) || has(&data.attack_failure) => Fight::Attack,
            _ if has(&data.evade_success) => Fight::Parry((fixed(id) ^ b.since) as u8 % 3),
            _ if has(&data.evade_failure) => Fight::Hit { by: 0 },
            _ if has(&data.die) => Fight::Die,
            _ => return,
        };
        let left = match s.side {
            Side::West | Side::ToWest | Side::FromWest => true,
            Side::East | Side::ToEast | Side::FromEast => false,
            Side::Middle => aside(s, now) <= 0.0,
        };
        info.pose = Pose::Fight { left, act, progress: Progress::new(now.saturating_sub(b.since).min(999), 1000) };
    }
}

/// What a worker who stands still does, and the line of his program that he is at.
fn program_of<'a>(state: &'a State, b: &Bob) -> Option<(&'a Worker, &'a Program<WorkerAction>, usize)> {
    let bob::Job::Worker(w) = &b.job else { return None };
    if b.walking.is_some() {
        return None;
    }
    let (program, line) = b.tasks.iter().rev().find_map(|t| match t {
        Task::Program { program, line, .. } => Some((usize::from(*program), usize::from(*line))),
        _ => None,
    })?;
    let data = state.data.workers.get(w.kind.index())?;
    // (the line is already the next one)
    Some((data, data.programs.get(program)?, line.checked_sub(1)?))
}

/// Our drawing of what somebody of this trade does just now, if there is one.
fn busy(state: &State, b: &Bob, trade: folk::Trade, now: u32) -> Option<Clothes> {
    let (data, program, line) = program_of(state, b)?;
    let Some(WorkerAction::Animate { animation, .. }) = program.actions.get(line) else { return None };
    let shown = data.object.animations.get(usize::from(*animation)).filter(|_| *animation == b.animation)?;
    let work = trade.work(&shown.name, &program.name)?;
    let number = folk::Work::all().iter().position(|w| std::ptr::eq(w, work))?;
    let step = now.saturating_sub(b.since) / work.step_ms.max(1) % work.pictures.len().max(1) as u32;
    // Fish and stakes belong into the water, which is drawn on the left.
    let wet = |d: &Dir| state.ground.swimmable(state.ground.next(b.at, *d));
    let mirrored = (matches!(trade, folk::Trade::FishBreeder | folk::Trade::Diker) || work.program == "breed_fish")
        && [Dir::W, Dir::E, Dir::SW, Dir::SE, Dir::NW, Dir::NE].iter().position(wet).is_some_and(|n| n % 2 == 1);
    Some(Clothes::Busy { work: u8::try_from(number).ok()?, step: u8::try_from(step).ok()?, mirrored })
}

/// Settlers II's own pace: what takes longer in Widelands is done again and again, only the
/// beginning and the end come once.
fn paced(work: Work, p: Progress) -> Progress {
    // Steps of the whole animation, and which of them are repeated.
    let (steps, again) = match work {
        Work::Chop => (118, 10..82),
        Work::Quarry => (64, 0..64),
        Work::Sow | Work::Harvest => (88, 0..88),
        Work::Fish { .. } => (232, 16..216),
        Work::Dig => (84, 0..84),
        Work::BuildShip => (42, 0..42),
        Work::Level => (69, 0..69),
        // once, as slowly as it takes
        _ => return p,
    };
    let (step, left) = (p.done / STEP, p.length.saturating_sub(p.done).div_ceil(STEP));
    let end = steps - again.end;
    let n = match () {
        // (too short for all of it)
        _ if p.length < (again.start + end) * STEP => return p,
        _ if step < again.start => step,
        _ if left < end => steps - left,
        _ => again.start + (step - again.start) % (again.end - again.start),
    };
    Progress::new(n, steps)
}

fn still(animation: u32, player: u8, node: Pt) -> Sprite {
    Sprite { animation, time: 0, place: [0.0; 2], player, alpha: 255, part: 100, id: None, node }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_builder_goes_from_place_to_place_at_a_walk() {
        for who in [0, 3, 77_777, u32::MAX] {
            let places: Vec<_> = (0..200).map(|turn| beside_the_wall(who, turn)).collect();
            for w in places.windows(2) {
                let far = [0, 1].map(|i| (w[1][i] - w[0][i]).abs());
                assert!(far[0] == 14.0 && far[1] <= 16.0, "{who}: {w:?}");
            }
            // He gets everywhere where the builders of Settlers II are
            assert!([-28.0, 28.0].iter().all(|x| places.iter().any(|p| p[0] == *x)));
            assert!([0.0, 16.0].iter().all(|y| places.iter().any(|p| p[1] == *y)));
        }
    }

    #[test]
    fn work_has_its_own_pace() {
        // a woodcutter of 25 seconds steps aside, chops for a long time and steps back
        let at = |done| paced(Work::Chop, Progress::new(done, 25_000)).done;
        assert_eq!([at(0), at(450), at(500)], [0, 9, 10]);
        let middle: Vec<u32> = (600..23_000).step_by(50).map(at).collect();
        assert!(middle.iter().all(|n| (10..82).contains(n)));
        assert!(middle.windows(2).all(|w| w[1] == w[0] + 1 || (w[0], w[1]) == (81, 10)));
        assert_eq!([at(25_000 - 36 * 50 + 50), at(25_000)], [83, 118]);
        // what is over soon goes on evenly
        assert_eq!(paced(Work::Chop, Progress::new(500, 1000)), Progress::new(500, 1000));
        assert_eq!(paced(Work::Plant, Progress::new(1, 9000)), Progress::new(1, 9000));
    }
}
