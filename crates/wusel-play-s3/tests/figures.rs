// SPDX-License-Identifier: GPL-3.0-or-later

//! Whatever the rules do, there is something to draw for it. The worlds need
//! no files; that the pictures exist is only tested with the game.

use crate::common;
use common::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_formats_s3::contents::Action as Shown;
use wusel_formats_s3::map::MapFile;
use wusel_looks::equals::Tribe;
use wusel_looks::s4_for_s3::{S4Look, Source};
use wusel_play_s3::eyes::{Crowd, Eyes, Frame, Now};
use wusel_play_s3::selection::Selection;
use wusel_play_s3::table::ways;
use wusel_play_s3::terrain::Terrain;
use wusel_play_s3::{names, trial};
use wusel_s3::command::Command;
use wusel_s3::kinds::{BuildingKind, MovableKind, People};
use wusel_s3::load::{Setup, start};
use wusel_s3::magic::Spell;
use wusel_s3::state::{Options as Rules, State};
use wusel_view_s3::Thing;
use wusel_view_s3::grid::{self, Visible};
use wusel_view_s3::look::{
    BuildingInfo, Look, Moment, Parts, PictureId, SettlerInfo, ShipInfo, ShipLayer, Stage,
};
use wusel_view_s3::s3look::S3Look;
use wusel_view_s3::scene::{PlayerView, SceneData, SettlerView};

const PEOPLES: [People; 4] = [People::Roman, People::Egyptian, People::Asian, People::Amazon];

fn eyes(state: &State) -> Eyes {
    let color = |i: usize| wusel_formats_s3::contents::ui::player_color(i as u8);
    let view = |(i, p): (usize, &wusel_s3::player::Player)| PlayerView { color: color(i), ..PlayerView::new(0, names::people(p.people)) };
    Eyes::new(state, &Terrain::new(state), state.players.iter().enumerate().map(view).collect(), None)
}

fn everything(state: &State) -> Frame {
    let (w, h) = state.size();
    let corner = grid::to_land(w as f32, 0.0, 0.0);
    let bottom = grid::to_land(0.0, h as f32, 0.0);
    Frame::all(Visible::new([bottom[0] - 100.0, -100.0, corner[0] + 100.0, bottom[1] + 100.0], 2000.0))
}

/// The players build, trade, make war (with `war` soldiers each), and call all
/// kinds of people. `look` sees the state after every game frame, and whether
/// orders were given in it.
fn play(mut state: State, war: usize, minutes: u32, mut look: impl FnMut(&State, bool)) {
    let mut builders = trial::Builders::new(&mut state, war);
    let players = state.players.len() as u8;
    let end = state.now + minutes * 60_000;
    let units = [MovableKind::Pioneer, MovableKind::Geologist, MovableKind::Thief];
    while state.now < end {
        let mut ordered = false;
        let time = state.now;
        if time.is_multiple_of(30_000) {
            ordered = true;
            trial::trade(&mut state);
            for player in 0..players {
                let kind = units[(time / 30_000) as usize % units.len()];
                trial::train(&mut state, player, kind, 2);
                let people = state.movables.iter().filter(|m| m.player == player && m.kind == kind);
                let movables: Vec<_> = people.map(|m| m.id).collect();
                let _ = state.apply(player, &Command::Work { movables, at: None });
            }
        }
        if time % 60_000 == 45_000 {
            ordered = true;
            for player in 0..players {
                miracles(&mut state, player);
            }
        }
        for _ in 0..2 {
            ordered |= state.now.is_multiple_of(5000);
            builders.go_on(&mut state);
            state.step();
        }
        state.take_notices();
        look(&state, ordered);
    }
}

/// Every priest tries everything his people can do.
fn miracles(state: &mut State, player: u8) {
    let mages: Vec<_> = state.movables.iter().filter(|m| m.player == player && m.kind == MovableKind::Mage).map(|m| (m.id, m.pos)).collect();
    let people = state.players[player as usize].people;
    for (i, (mage, pos)) in mages.into_iter().enumerate() {
        let spells: Vec<_> = Spell::ALL.iter().copied().filter(|s| s.is_known_to(people)).collect();
        let spell = spells[(state.now as usize / 60_000 + i) % spells.len()];
        let _ = state.apply(player, &Command::Cast { mage, spell, at: pos.plus((3, 3)) });
    }
}

/// Where somebody is drawn, in land pixels without the height.
fn place(s: &SettlerView) -> [f32; 2] {
    let (dx, dy) = if s.action == Shown::Walking { grid::step(s.direction) } else { (0, 0) };
    let back = 1.0 - s.progress;
    grid::to_land(s.x as f32 - dx as f32 * back, s.y as f32 - dy as f32 * back, 0.0)
}

/// Everybody who is not at home is drawn, and moves without jumps.
#[test]
fn nobody_is_forgotten() {
    let worlds = [(0, 14, [0, 1]), (0, 14, [2, 3]), (60, 6, [0, 2]), (60, 6, [1, 3])];
    let seen: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = worlds.iter().map(|&(war, minutes, who)| s.spawn(move || walk(war, minutes, who))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut acts = BTreeMap::new();
    let (mut steps, mut jumps) = (0, 0);
    for one in seen {
        one.0.into_iter().for_each(|(act, n)| *acts.entry(act).or_insert(0) += n);
        (steps, jumps) = (steps + one.1, jumps + one.2);
    }
    println!("{} kinds with their actions, {jumps} jumps in {steps} moves", acts.len());
    assert!(acts.len() > 60, "{acts:#?}");
    assert!(steps > 100_000);
    // Somebody who begins an action that has not been over for the picture.
    assert!(jumps * 2000 < steps, "{jumps} jumps of {steps}");
}

type Seen = (HashMap<String, u32>, usize, usize);

fn walk(war: usize, minutes: u32, who: [usize; 2]) -> Seen {
    let state = trial::meadow((190, 130), &who.map(|i| PEOPLES[i]), Rules::default());
    let (mut view, mut terrain) = (eyes(&state), Terrain::new(&state));
    let visible = everything(&state);
    let (mut crowd, chosen) = (Crowd::default(), Selection::default());
    let (mut acts, mut moves, mut jumps) = (HashMap::new(), 0, 0);
    let mut places: HashMap<u32, [f32; 2]> = HashMap::new();
    play(state, war, minutes, |state, ordered| {
        // Ten seconds of every minute are enough.
        if !(20_000..30_000).contains(&(state.now % 60_000)) {
            places.clear();
            return;
        }
        crowd.gather(state);
        terrain.look(state, std::iter::empty());
        view.look(state, &terrain, &[], (0, 1));
        view.show(state, &crowd, Now::new(state, 0.0), &visible, &chosen);
        let there = view.scene.settlers.len() + view.scene.ships.len();
        let expected = state.movables.iter().filter(|m| m.visible && m.aboard.is_none()).count();
        assert_eq!(there, expected, "at {}", state.now);
        assert_eq!(view.scene.buildings.len(), state.buildings.iter().count());
        for s in &view.scene.settlers {
            assert!((0.0..=1.0).contains(&s.progress) && s.health <= 1.0);
            *acts.entry(format!("{:?} {:?}", s.kind, s.action)).or_insert(0) += 1;
            let Some(before) = places.get(&s.id) else { continue };
            let to = place(s);
            moves += 1;
            let far = (to[0] - before[0]).abs().max((to[1] - before[1]).abs());
            if far > 3.0 && !ordered {
                jumps += 1;
                assert!(far < 40.0, "at {}: {s:?} was at {before:?}, is at {to:?}", state.now);
            }
        }
        view.show(state, &crowd, Now::new(state, 1.0), &visible, &chosen);
        places = view.scene.settlers.iter().map(|s| (s.id, place(s))).collect();
    });
    (acts, moves, jumps)
}

/// Asks a look for the picture of a thing, as the view does.
struct Album<'a> {
    look: &'a dyn Look,
    known: HashMap<PictureId, bool>,
    /// What there is no answer for.
    missing: BTreeSet<String>,
    asked: usize,
}

impl Album<'_> {
    fn ask(&mut self, what: impl Fn() -> String, question: impl Fn(&dyn Look, &mut Parts) -> bool) {
        self.asked += 1;
        let mut parts = Parts::default();
        let answer = question(self.look, &mut parts);
        let look = self.look;
        let pictures = parts.list.iter().filter(|p| !p.shadow);
        let there = pictures.map(|p| *self.known.entry(p.picture).or_insert_with(|| look.image(p.picture).is_some()));
        // A house may be made of several, of which some do not exist.
        if !answer || !there.fold(false, |any, one| any | one) {
            self.missing.insert(what());
        }
    }

    fn scene(&mut self, scene: &SceneData) {
        let moment = |x: u16, y: u16| Moment { time: scene.time, x, y };
        for b in &scene.buildings {
            if let Some(stage) = Stage::from_progress(b.progress) {
                let info = BuildingInfo { kind: b.kind, own: b.own, people: b.people, stage, working: b.working, metal: b.metal };
                self.ask(|| format!("{:?} {:?} {stage:?}", b.people, b.kind), |l, o| l.building(&info, moment(b.x, b.y), o));
            }
            let soldiers = self.look.places(b.kind, b.people).map_or(Vec::new(), |p| p.soldiers.clone());
            for guard in &b.guards {
                let Some(place) = soldiers.get(guard.place as usize) else {
                    self.missing.insert(format!("place {} of {:?} {:?}", guard.place, b.people, b.kind));
                    continue;
                };
                assert_eq!(place.roof, format!("{:?}", guard.kind).contains("Bowman"), "{:?} {:?}: {guard:?}", b.people, b.kind);
                if !place.roof {
                    self.ask(|| format!("{:?} {:?} in a window", b.people, guard.kind), |l, o| {
                        l.guard(guard.kind, b.people, place.right, o)
                    });
                }
            }
        }
        for s in &scene.settlers {
            let info = SettlerInfo {
                kind: s.kind,
                people: s.people,
                action: s.action,
                direction: s.direction,
                good: s.good,
                progress: s.progress,
            };
            let name = || format!("{:?} {:?} {:?} with {:?}", s.people, s.kind, s.action, s.good);
            self.ask(name, |l, o| l.settler(&info, o));
        }
        for s in &scene.ships {
            let info = ShipInfo { kind: s.kind, people: s.people, direction: s.direction, sailing: s.sailing.is_some() };
            self.ask(|| format!("{:?} {:?}", s.people, s.kind), |l, o| l.ship(&info, ShipLayer::Hull, o));
        }
        for s in &scene.ship_sites {
            let info = ShipInfo { kind: s.kind, people: s.people, direction: s.direction, sailing: false };
            self.ask(|| format!("{:?} {:?} being built", s.people, s.kind), |l, o| l.ship_site(&info, s.progress, o));
        }
        for s in &scene.stacks {
            self.ask(|| format!("{} {:?}", s.count, s.good), |l, o| l.stack(s.good, s.count, o));
        }
        for n in &scene.nature {
            self.ask(|| format!("{:?}", n.what), |l, o| l.nature(&n.what, moment(n.x, n.y), o));
        }
        if !scene.docks.is_empty() {
            self.ask(|| "dock".into(), |l, o| l.dock(o));
        }
        for s in &scene.shots {
            self.ask(|| format!("{:?} {:?}", s.kind, s.direction), |l, o| l.shot(s.kind, s.direction, s.progress, o));
        }
        for e in &scene.effects {
            self.ask(|| format!("{:?}", e.what), |l, o| l.effect(e.what, e.progress, o));
        }
    }
}

/// What the original has no picture for either.
fn is_known_gap(what: &str) -> bool {
    // Fish jump only now and then; waves are not everywhere. Of the dead one sees nothing but the soul.
    what == "Fish" || what == "Waves" || what.starts_with("Dying")
}

fn show_all(folder: &Path, name: &str, state: State, war: usize, minutes: u32) -> BTreeSet<String> {
    show(&S3Look::open(folder).unwrap(), name, state, war, minutes)
}

fn show(look: &dyn Look, name: &str, state: State, war: usize, minutes: u32) -> BTreeSet<String> {
    let mut album = Album { look, known: HashMap::new(), missing: BTreeSet::new(), asked: 0 };
    let mut view = eyes(&state);
    let visible = everything(&state);
    let (mut crowd, chosen) = (Crowd::default(), Selection::default());
    let mut kinds: BTreeSet<BuildingKind> = BTreeSet::new();
    let mut picture = 0;
    play(state, war, minutes, |state, _| {
        // Now and then, never in step with anything.
        if !(state.now / 50).is_multiple_of(37) {
            return;
        }
        picture += 1;
        crowd.gather(state);
        view.look_everywhere(state, &Terrain::new(state));
        view.show(state, &crowd, Now::new(state, picture as f32 * 0.37 % 1.0), &visible, &chosen);
        album.scene(&view.scene);
        kinds.extend(state.buildings.iter().filter(|b| b.is_finished()).map(|b| b.kind));
    });
    println!("{name}: {} questions, {} pictures, {} kinds of buildings", album.asked, album.known.len(), kinds.len());
    album.missing.retain(|what| !is_known_gap(what));
    album.missing
}

/// Invented worlds with all peoples, at peace and at war.
#[test]
fn everything_has_a_picture() {
    let Some(folder) = folder() else { return };
    let folder = &folder;
    let missing: BTreeSet<String> = std::thread::scope(|s| {
        let world = |i: usize, war: usize, minutes: u32| {
            let who = [PEOPLES[i], PEOPLES[(i + 1) % 4]];
            let state = trial::meadow((190, 130), &who, Rules::default());
            s.spawn(move || show_all(folder, &format!("{who:?}, {war} soldiers"), state, war, minutes))
        };
        let all = [world(0, 0, 30), world(2, 0, 30), world(1, 80, 6), world(3, 80, 6)];
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(missing.is_empty(), "no pictures of {missing:#?}");
}

/// What Settlers IV has no picture for, so that Settlers III's stays.
fn is_left_to_three(what: &str) -> bool {
    ["dock", "Ghost", "Spell", "Miracle", "Blow", "Dying", "Tree { kind: "].iter().any(|start| what.starts_with(start) && !what.contains("Grown"))
        || what.contains("Burning")
        || what.contains("Fish")
}

/// The same worlds with each tribe of Settlers IV.
#[test]
fn everything_has_a_picture_of_settlers_four() {
    let Some(folder) = folder() else { return };
    let Some(four) = folder4() else { return };
    let source = Source::open(&four, Arc::new(S3Look::open(&folder).unwrap()), ways).unwrap();
    let source = &source;
    let missing: BTreeSet<String> = std::thread::scope(|s| {
        let world = |tribe: Tribe, i: usize, war: usize, minutes: u32| {
            let who = [PEOPLES[i], PEOPLES[(i + 1) % 4]];
            let state = trial::meadow((190, 130), &who, Rules::default());
            let name = format!("{tribe:?} for {who:?}, {war} soldiers");
            s.spawn(move || show(&S4Look::new(source.clone(), tribe), &name, state, war, minutes))
        };
        let peace = [world(Tribe::Roman, 0, 0, 30), world(Tribe::Viking, 2, 0, 30)];
        let war = [world(Tribe::Mayan, 1, 80, 6), world(Tribe::Trojan, 3, 80, 6)];
        peace.into_iter().chain(war).flat_map(|t| t.join().unwrap()).collect()
    });
    let missing: Vec<_> = missing.into_iter().filter(|what| !is_left_to_three(what)).collect();
    assert!(missing.is_empty(), "no pictures of {missing:#?}");
}

/// Maps of the game itself: their trees, stones, buildings and goods.
#[test]
fn everything_on_maps_has_a_picture() {
    let Some(folder) = folder() else { return };
    let folder = &folder;
    let maps: Vec<PathBuf> = ["Italy", "Egypt", "M640-Goldrush", "Nomad"]
        .map(|name| folder.join(format!("Map/SINGLE/{name}.map")))
        .into_iter()
        .filter(|p| p.is_file())
        .collect();
    let missing: BTreeSet<String> = std::thread::scope(|s| {
        let one = |path: &PathBuf| {
            let map = MapFile::open(path).unwrap();
            let (state, _) = start(&map, &Setup::of_map(&map).unwrap()).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            s.spawn(move || show_all(folder, &name, state, 0, 2))
        };
        let all: Vec<_> = maps.iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(missing.is_empty(), "no pictures of {missing:#?}");
}

/// What the view gives back from picking is something of the state.
#[test]
fn ids_come_back() {
    let state = trial::meadow((120, 100), &PEOPLES[..1], Rules::default());
    let mut view = eyes(&state);
    let mut crowd = Crowd::default();
    crowd.gather(&state);
    view.show(&state, &crowd, Now::new(&state, 0.5), &everything(&state), &Selection::default());
    let things = view.scene.settlers.iter().map(|s| Thing::Settler(s.id));
    let things: Vec<_> = things.chain(view.scene.buildings.iter().map(|b| Thing::Building(b.id))).collect();
    assert!(things.len() > 10);
    for thing in things {
        match thing {
            Thing::Settler(id) => assert!(state.movables.get(wusel_s3::arena::MovableId(id)).is_some()),
            Thing::Building(id) => assert!(state.buildings.get(wusel_s3::arena::BuildingId(id)).is_some()),
            _ => unreachable!(),
        }
    }
}

/// People and houses of a tribe of Settlers IV have one size, so that nobody is as high as a door
/// beside a small house and half as high beside the next. Only what has no room is smaller.
#[test]
fn guests_have_one_size() {
    use wusel_formats_s3::contents::{Building, People};
    use wusel_looks::s4_for_s3::SCALE;
    let (Some(three), Some(four)) = (folder(), folder4()) else { return };
    let source = Source::open(&four, Arc::new(S3Look::open(&three).unwrap()), ways).unwrap();
    let size = |look: &S4Look, kind, people| {
        let mut parts = Parts::default();
        look.building(&BuildingInfo::new(kind, people), Moment::default(), &mut parts).then_some(())?;
        parts.list.iter().find(|p| !p.shadow).map(|p| p.scale / SCALE)
    };
    for tribe in [Tribe::Roman, Tribe::Viking, Tribe::Mayan, Tribe::Trojan] {
        let look = S4Look::new(source.clone(), tribe);
        for &people in People::ALL {
            let all: Vec<f32> = Building::ALL.iter().filter_map(|&b| size(&look, b, people)).collect();
            let smaller = all.iter().filter(|&&s| s < 0.99).count();
            assert!(all.len() > 40 && all.iter().all(|s| (0.79..1.4).contains(s)), "{tribe:?} for {people:?}: {all:?}");
            assert!(smaller * 3 < all.len(), "{tribe:?} for {people:?}: {smaller} of {}", all.len());
            assert!(all.iter().filter(|&&s| s > 1.01).count() <= 1, "{tribe:?} for {people:?}: only the yard of our storehouse");
        }
        // with its own ground plans
        let look = look.at_home(wusel_play_s3::table::plan);
        let all: Vec<f32> = Building::ALL.iter().filter_map(|&b| size(&look, b, People::Roman)).collect();
        let others = all.iter().filter(|&s| (s - 1.0).abs() > 0.01).count();
        assert!(all.iter().all(|s| (0.79..1.4).contains(s)) && others * 4 < all.len(), "{tribe:?} at home: {all:?}");
    }
}
