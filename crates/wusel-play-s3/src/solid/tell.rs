// SPDX-License-Identifier: GPL-3.0-or-later

//! What the match says for one picture in 3D. The lists are those of the flat picture ([`crate::eyes`]);
//! whatever moves is asked once more, since here it is not only drawn on whole points.

use super::{Ground, Show};
use crate::eyes::{Crowd, Eyes, Frame, Now};
use crate::names;
use crate::selection::Selection;
use wusel_formats_s3::contents::{self as shown, Direction, Settler};
use wusel_gpu::Gpu;
use wusel_gpu3d::View;
use wusel_gpu3d::camera::Edges;
use wusel_land::DEEP;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::building::{Part, tower};
use wusel_s3::geo::Pos;
use wusel_s3::kinds::Action;
use wusel_s3::movable::Movable;
use wusel_s3::state::State;
use wusel_view_3d::fourth::{Angel, Built, Changed, Craft, Critter, Effect, House, LARGEST, Missile, Person, Pier, Pile, Shot, Told, Vehicle, words};
use wusel_view_3d::maps::THIRD;
use wusel_view_3d::terms::Beast;
use wusel_view_3d::{sizes, third};
use wusel_view_s3::grid::Visible;
use wusel_view_s3::look::{EffectInfo, NatureInfo};
use wusel_view_s3::scene::{BuildingView, EXPLORED, Marks, Placement, SceneData, ShipView, VISIBLE};

/// Colour and people of each player.
pub(super) fn players(scene: &SceneData) -> Vec<([u8; 3], u8)> {
    scene.players.iter().map(|p| (p.color, third::tribe(p.people))).collect()
}

/// The land alone.
pub(super) fn nothing<'a>(ground: &'a Ground, players: &'a [([u8; 3], u8)]) -> Told<'a> {
    let (wide, high) = ground.size;
    Told {
        time: 0.0,
        size: (wide, high, None),
        fields: ground,
        changed: Changed::default(),
        players,
        houses: Vec::new(),
        people: Vec::new(),
        guards: Vec::new(),
        piles: Vec::new(),
        vehicles: Vec::new(),
        animals: Vec::new(),
        shots: Vec::new(),
        effects: Vec::new(),
        critters: Vec::new(),
        angels: Vec::new(),
        piers: Vec::new(),
        about: ([0.0; 2], 0.0),
    }
}

/// Which part of the land a picture in 3D is of.
#[derive(Clone, Copy)]
pub(crate) struct Scope {
    pub view: View,
    pub frame: Frame,
    /// Where marks on the land can still be told from each other
    pub marks: Visible,
}

impl Scope {
    pub fn new(view: &View, scene: &SceneData) -> Scope {
        /// So many fields around the middle there are marks
        const MARKS: f32 = 64.0;
        let (at, far) = Show::about(view);
        let far = (far + Show::room(view)) / THIRD.field + 4.0;
        let [wide, high] = THIRD.pixels;
        let middle = [at[0] / THIRD.field * wide, at[1] / (DEEP * THIRD.field) * high];
        let part = |far: f32| {
            let (x, y) = (far * wide, far / DEEP * high);
            Visible::with_rows([middle[0] - x, middle[1] - y, middle[0] + x, middle[1] + y], 0.0, scene.land.rows)
        };
        let whole = [-(scene.land.height as f32) * wide, -high, scene.land.width as f32 * wide, scene.land.height as f32 * high];
        let whole = Visible::with_rows(whole, 0.0, scene.land.rows);
        Scope { view: *view, frame: Frame::about(part(far), part(far * 1.25), whole), marks: part(far.min(MARKS)) }
    }
}

/// Other than that it goes by the time alone what is told.
#[derive(Clone, PartialEq)]
struct Key {
    selected: u32,
    placement: Option<Placement>,
    suggested: Vec<Placement>,
}

/// What a viewer sees in 3D.
pub(crate) struct Scenery {
    pub played: Show,
    ground: Ground,
    told: Option<Key>,
}

impl Scenery {
    pub fn new(played: Show, ground: Ground) -> Scenery {
        Scenery { played, ground, told: None }
    }

    /// Gets a picture ready. Where nobody can have moved by a pixel since the last one, nobody is looked at.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        gpu: &Gpu,
        size: (u32, u32),
        scope: &Scope,
        eyes: &mut Eyes,
        (state, crowd, now): (&State, &Crowd, Now),
        selection: &Selection,
        marks: &Marks,
    ) {
        let (view, time) = (&scope.view, (now.0 / 1000.0) as f32);
        let key = Key { selected: selection.number(), placement: marks.placement, suggested: marks.suggested.clone() };
        if !(self.played.holds(view, time) && self.told.as_ref() == Some(&key)) {
            eyes.show(state, crowd, now, &scope.frame, selection);
            self.ground.look(state, &eyes.scene);
            let clear = self.played.seen_from(view, LARGEST);
            let changed = self.ground.changed();
            let around = Around::new(view, clear, &eyes.scene);
            let players = players(&eyes.scene);
            let mut told = Told { time, changed, about: Show::about(view), ..nothing(&self.ground, &players) };
            Teller { state, now, eyes, around }.tell(&mut told, &key);
            self.played.tell(&told);
            self.told = Some(key);
        }
        self.played.prepare(gpu, size, view);
    }
}

/// What can be in the picture, or throw a shadow into it.
struct Around<'a> {
    scene: &'a SceneData,
    view: View,
    edges: Edges,
    /// How far from the eye people and animals are still large enough to be seen
    clear: [f32; 2],
    /// Units around the picture that are told of as well
    room: f32,
    /// Column and row, and how many fields around them matter at all
    middle: [f32; 2],
    far: f32,
}

impl<'a> Around<'a> {
    fn new(view: &View, clear: [f32; 2], scene: &'a SceneData) -> Around<'a> {
        let ((at, far), room) = (Show::about(view), Show::room(view));
        let row = at[1] / (DEEP * THIRD.field);
        let middle = [at[0] / THIRD.field + row / 2.0, row];
        Around { scene, view: *view, edges: view.edges(), clear, room, middle, far: (far + room) / THIRD.field + 4.0 }
    }

    /// For what is large, or goes on while nobody looks.
    fn has(&self, [column, row]: [f32; 2]) -> bool {
        let (dc, dr) = (column - self.middle[0], row - self.middle[1]);
        (dc - dr / 2.0).hypot(dr * DEEP) < self.far
    }

    /// For somebody between two places who can be made out so far from the eye.
    fn passes(&self, from: [f32; 2], to: [f32; 2], clear: f32) -> bool {
        /// Units around a place: somebody, what they carry, and a long shadow
        const ROOM: f32 = 9.0;
        let land = &self.scene.land;
        let place = |[column, row]: [f32; 2]| {
            let height = land.index(column as i32, row as i32).map_or(0, |i| land.heights[i]);
            [(column - row / 2.0) * THIRD.field, f32::from(height) * THIRD.rise(), row * DEEP * THIRD.field]
        };
        let (from, to) = (place(from), place(to));
        let way = [0, 1, 2].map(|i| to[i] - from[i]);
        self.view.distance(from, ROOM + way[0].hypot(way[2])) <= clear && self.edges.pass(from, ROOM + self.room, way)
    }

    fn knows(&self, p: Pos) -> bool {
        let (x, y) = p.xy();
        self.scene.land.fog(x, y) >= EXPLORED
    }

    fn sees(&self, p: Pos) -> bool {
        let (x, y) = p.xy();
        self.scene.land.fog(x, y) >= VISIBLE
    }
}

fn place(p: Pos) -> [f32; 2] {
    let (x, y) = p.xy();
    [x as f32, y as f32]
}

/// The directions as the picture counts them: the first one is east.
fn way(direction: Direction) -> u8 {
    let all = Direction::ALL;
    let east = all.iter().position(|d| *d == Direction::East).unwrap_or(0);
    let own = all.iter().position(|d| *d == direction).unwrap_or(0);
    ((own + all.len() - east) % all.len()) as u8
}

/// A number for what has none, always the same one.
fn mixed(of: &[i64]) -> u64 {
    let all = of.iter().fold(0xcbf2_9ce4_8422_2325u64, |n, v| (n ^ *v as u64).wrapping_mul(0x100_0000_01b3));
    all >> 8 & 0xff_ffff_ffff
}

/// The same for what began somewhere at some time.
fn whence(p: Pos, since: u32, more: i64) -> u64 {
    let (x, y) = p.xy();
    mixed(&[x.into(), y.into(), since.into(), more])
}

fn seconds(since: f64, now: Now) -> f32 {
    ((now.0 - since).max(0.0) / 1000.0) as f32
}

/// Where somebody is, and how far they still have to go.
fn walking(m: &Movable, now: Now) -> ([f32; 2], [f32; 2]) {
    let to = place(m.pos);
    if m.action != Action::Walking || m.action_time == 0 {
        return (to, to);
    }
    let part = ((now.0 - f64::from(m.action_since)) / f64::from(m.action_time)).clamp(0.0, 1.0) as f32;
    let from = place(m.comes_from());
    (std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part), to)
}

struct Teller<'a> {
    state: &'a State,
    now: Now,
    eyes: &'a Eyes,
    around: Around<'a>,
}

impl Teller<'_> {
    fn tell(&self, told: &mut Told, key: &Key) {
        let scene = &self.eyes.scene;
        for b in &scene.buildings {
            told.houses.push(self.house(b));
            if self.around.has([b.x.into(), b.y.into()]) {
                self.guards(b, &mut told.guards);
            }
        }
        let planned = key.suggested.iter().chain(key.placement.iter().filter(|p| p.fits));
        told.houses.extend(planned.map(planned_house));
        for s in &scene.settlers {
            let Some(m) = self.state.movables.get(MovableId(s.id)) else { continue };
            let (at, to) = walking(m, self.now);
            if !self.around.passes(at, to, self.around.clear[0]) {
                continue;
            }
            if s.kind.is_machine() || m.kind.is_machine() {
                // (it has one action only besides driving)
                let fired = (m.action == Action::Action1).then(|| seconds(m.action_since.into(), self.now));
                let vehicle = self.vehicle(u64::from(s.id), Craft::Machine, (s.people, s.player), at, s.direction);
                told.vehicles.push(Vehicle { walks: m.action == Action::Walking, fired, ..vehicle });
                continue;
            }
            told.people.push(Person {
                id: s.id.into(),
                kind: third::person(s.kind),
                tribe: third::tribe(s.people),
                owner: s.player + 1,
                at,
                aside: [0.0; 2],
                dir: way(s.direction),
                movement: third::movement(s.kind, s.action),
                walks: m.action == Action::Walking,
                works: !matches!(m.action, Action::None | Action::Walking),
                since: seconds(m.action_since.into(), self.now),
                good: third::good(s.good),
                home: m.workplace().map(|b| b.0),
                falls: false,
                caught: None,
            });
        }
        for s in &scene.ships {
            self.ship(s, &mut told.vehicles);
        }
        for s in scene.ship_sites.iter().filter(|s| self.around.has([s.x.into(), s.y.into()])) {
            let id = mixed(&[s.x.into(), s.y.into(), 1]) | 1 << 43;
            let vehicle = self.vehicle(id, craft(s.kind), (s.people, s.player), [s.x.into(), s.y.into()], s.direction);
            told.vehicles.push(Vehicle { done: s.progress.clamp(0.0, 1.0), ..vehicle });
        }
        for s in scene.stacks.iter().filter(|s| self.around.has([s.x.into(), s.y.into()])) {
            told.piles.push(Pile { node: (s.x, s.y), aside: [0.0; 2], good: third::good(s.good), amount: s.count });
        }
        for b in self.state.buildings.iter() {
            let Some(dock) = b.dock().filter(|d| self.around.has(place(d.at)) && self.around.knows(d.at)) else { continue };
            let (x, y) = dock.at.xy();
            told.piers.push(Pier { id: b.id.0.into(), node: (x as u16, y as u16), dir: way(names::direction(dock.dir)), owner: b.player + 1 });
        }
        self.nature(told);
        self.shots(&mut told.shots);
        self.happening(told);
    }

    fn house(&self, b: &BuildingView) -> House {
        let kind = third::building(b.kind);
        let seen = self.eyes.scene.land.fog(b.x.into(), b.y.into()) >= VISIBLE;
        let real = self.state.buildings.get(BuildingId(b.id)).filter(|_| seen);
        // (first the frame grows, then the walls)
        let built = match b.progress {
            p if p >= 0.99 => Built::Done,
            p if p >= 0.5 => Built::Rising([1.0, 2.0 * p - 1.0]),
            p if p >= 0.01 => Built::Rising([2.0 * p, 0.0]),
            _ => Built::Levelling,
        };
        let worker = real.filter(|b| b.busy).and_then(|b| self.state.movables.get(b.worker?));
        let soldiers = real.and_then(|b| match &b.part {
            Part::Tower(t) => Some(t.places.iter().filter(|p| matches!(p, tower::Place::Inside(_))).count() as u8),
            _ => None,
        });
        /// So many smokes rise from a house that is about to fall
        const SMOKES: f32 = 4.0;
        House {
            id: b.id,
            node: (b.x, b.y),
            tribe: third::tribe(b.people),
            kind,
            owner: b.player + 1,
            picture: picture(kind),
            built,
            work: worker.map(|m| (seconds(m.action_since.into(), self.now), m.action_time.max(1) as f32 / 1000.0)),
            stopped: false,
            soldiers,
            hurt: if seen && b.soundness < 1.0 { ((1.0 - b.soundness) * SMOKES).ceil().clamp(1.0, SMOKES) as u8 } else { 0 },
            sphere: None,
            seen,
        }
    }

    /// Those on the roof first: in the rules' lists they come after those behind the windows.
    fn guards(&self, b: &BuildingView, guards: &mut Vec<Person>) {
        let Some(Part::Tower(t)) = self.state.buildings.get(BuildingId(b.id)).map(|b| &b.part) else { return };
        // (they are not in the list of a building that is only remembered)
        if b.guards.is_empty() {
            return;
        }
        for taken in t.places.iter().rev() {
            let tower::Place::Inside(id) = taken else { continue };
            let Some(m) = self.state.movables.get(*id) else { continue };
            let (kind, action) = (names::settler(m.kind), names::action(m.action));
            guards.push(Person {
                id: m.id.0.into(),
                kind: third::person(kind),
                tribe: third::tribe(b.people),
                owner: b.player + 1,
                at: [b.x.into(), b.y.into()],
                aside: [0.0; 2],
                dir: way(names::direction(m.dir)),
                movement: third::movement(kind, action),
                walks: false,
                works: !matches!(m.action, Action::None | Action::Walking),
                since: seconds(m.action_since.into(), self.now),
                good: 0,
                home: Some(b.id),
                falls: false,
                caught: None,
            });
        }
    }

    fn vehicle(&self, id: u64, kind: Craft, (people, player): (shown::People, u8), at: [f32; 2], direction: Direction) -> Vehicle {
        Vehicle {
            id,
            kind,
            tribe: third::tribe(people),
            owner: player + 1,
            at,
            dir: way(direction).into(),
            walks: false,
            loaded: false,
            done: 1.0,
            fired: None,
            flies: false,
        }
    }

    fn ship(&self, s: &ShipView, vehicles: &mut Vec<Vehicle>) {
        let Some(m) = self.state.movables.get(MovableId(s.id)) else { return };
        let (at, _) = walking(m, self.now);
        if self.around.has(at) {
            let loaded = !(s.passengers.is_empty() && s.cargo.is_empty());
            let vehicle = self.vehicle(s.id.into(), craft(s.kind), (s.people, s.player), at, s.direction);
            vehicles.push(Vehicle { walks: s.sailing.is_some(), loaded, ..vehicle });
        }
    }

    /// What moves and belongs to nobody, or to a farm.
    fn nature(&self, told: &mut Told) {
        /// So many seconds lie between two jumps of a fish, and so many it takes
        const WAITS: f64 = 12.0;
        const JUMPS: f32 = 2.0;
        for n in &self.eyes.scene.nature {
            let at = [n.x.into(), n.y.into()];
            let id = mixed(&[n.x.into(), n.y.into(), 2]);
            match n.what {
                NatureInfo::Fish => {
                    let since = (self.now.0 / 1000.0 + (id % 1200) as f64 / 100.0) % WAITS;
                    let since = since as f32;
                    if since < JUMPS && self.around.has(at) {
                        let way = [at, [at[0] + 0.8, at[1]]];
                        told.critters.push(Critter { id, beast: Beast::Fish, way, part: since / JUMPS, since, once: Some(JUMPS) });
                    }
                }
                NatureInfo::Pig if self.around.passes(at, at, self.around.clear[1]) => {
                    let looks = (id % 628) as f32 / 100.0;
                    let way = [at, [at[0] + looks.cos(), at[1] + looks.sin()]];
                    told.critters.push(Critter { id, beast: Beast::Pig, way, part: 0.0, since: 0.0, once: None });
                }
                NatureInfo::Donkey if self.around.passes(at, at, self.around.clear[1]) => told.people.push(Person {
                    id: id | 1 << 42,
                    kind: third::person(Settler::Donkey),
                    tribe: third::tribe(shown::People::Roman),
                    owner: 0,
                    at,
                    aside: [0.0; 2],
                    dir: (id % 6) as u8,
                    movement: 0,
                    walks: false,
                    works: false,
                    since: seconds(0.0, self.now),
                    good: 0,
                    home: None,
                    falls: false,
                    caught: None,
                }),
                _ => {}
            }
        }
    }

    fn shots(&self, shots: &mut Vec<Shot>) {
        let war = &self.state.war;
        let arrows = war.arrows.iter().map(|(_, a)| (Missile::Arrow, a.from, a.to, a.since, a.lands));
        // (nothing is seen of the sound of a gong)
        let stones = war.shots.iter().filter(|(_, s)| s.good().is_some()).map(|(_, s)| (Missile::Stone, s.from, s.to, s.since, s.lands));
        for (kind, from, to, since, lands) in arrows.chain(stones) {
            if !(self.around.has(place(from)) || self.around.has(place(to))) || !(self.around.sees(from) || self.around.sees(to)) {
                continue;
            }
            let long = lands.saturating_sub(since).max(1) as f32 / 1000.0;
            let part = (seconds(since.into(), self.now) / long).min(1.0);
            let (x, y) = to.xy();
            let id = whence(from, since, i64::from(x) << 16 | i64::from(y));
            shots.push(Shot { id, kind, from: place(from), to: place(to), part, long, size: 1.0 });
        }
    }

    fn happening(&self, told: &mut Told) {
        /// How large it is, in units of the world: a house that falls in, and all else
        const LARGE: f32 = 5.0;
        const SMALL: f32 = 2.5;
        /// Seconds a soul rises
        const RISES: f32 = 2.0;
        let effect = |p: Pos, since: f32, began: u32, what: third::Event, size: f32| {
            let kind = what.told();
            Effect { id: whence(p, began, kind.into()), kind, at: place(p), since, colour: [1.0; 3], size }
        };
        for (p, what, player, began) in self.eyes.passing() {
            if !self.around.has(place(p)) || !self.around.sees(p) {
                continue;
            }
            let since = seconds(began.into(), self.now);
            let (event, size) = match what {
                EffectInfo::Collapse => (third::Event::Collapse, LARGE),
                EffectInfo::Smoke { .. } | EffectInfo::Miracle(_) => (third::Event::Magic, SMALL),
                EffectInfo::Spell(number) => (third::Event::Spell(number), SMALL),
                EffectInfo::Blow => (third::Event::Blow, SMALL),
                EffectInfo::Ghost => {
                    if since < RISES {
                        told.angels.push(Angel { id: whence(p, began, 3), at: place(p), part: since / RISES });
                    }
                    continue;
                }
                EffectInfo::Dying { kind, people, direction } => {
                    // (what drives or floats does not fall down)
                    if !kind.is_machine() && !matches!(kind, Settler::Ferry | Settler::CargoShip) {
                        told.people.push(Person {
                            id: whence(p, began, 4) | 1 << 44,
                            kind: third::person(kind),
                            tribe: third::tribe(people),
                            owner: player + 1,
                            at: place(p),
                            aside: [0.0; 2],
                            dir: way(direction),
                            movement: 0,
                            walks: false,
                            works: false,
                            since,
                            good: 0,
                            home: None,
                            falls: true,
                            caught: None,
                        });
                    }
                    continue;
                }
            };
            told.effects.push(effect(p, since, began, event, size));
        }
        for (p, age) in self.eyes.blows(self.now) {
            if self.around.has(place(p)) && self.around.sees(p) {
                told.effects.push(effect(p, age / 1000.0, 0, third::Event::Blow, SMALL));
            }
        }
    }
}

fn craft(kind: Settler) -> Craft {
    if kind == Settler::Ferry { Craft::Ferry } else { Craft::Transport }
}

/// Where the flat picture of a house is, for models that go by it.
fn picture(kind: u16) -> ([i16; 2], [i16; 2]) {
    words::house(kind).and_then(sizes::third).unwrap_or(([-20, -40], [40, 50]))
}

/// A house where somebody may build it.
fn planned_house(p: &Placement) -> House {
    let kind = third::building(p.kind);
    House {
        id: 1 << 31 | u32::from(p.y) << 15 | u32::from(p.x),
        node: (p.x, p.y),
        tribe: third::tribe(p.people),
        kind,
        owner: p.player + 1,
        picture: picture(kind),
        built: Built::Planned,
        work: None,
        stopped: false,
        soldiers: None,
        hurt: 0,
        sphere: None,
        seen: true,
    }
}
