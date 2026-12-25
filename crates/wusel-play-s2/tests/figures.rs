// SPDX-License-Identifier: GPL-3.0-or-later

//! Whatever the rules do, there is something to draw for it. The worlds need
//! no files; that the pictures exist is only tested with the game.

use crate::common;
use common::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use wusel_formats_s2::content::Nation as Shown;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s2::{Map, resolve};
use wusel_looks::s4::S4Look;
use wusel_play_s2::doing::{Act, Now};
use wusel_play_s2::eyes::{self, Eyes};
use wusel_play_s2::{Terrain, names};
use wusel_s2::State;
use wusel_s2::arena::ObjId;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Job, Nation};
use wusel_s2::geometry::Pt;
use wusel_s2::object::Kind;
use wusel_s2::opening::build_near_headquarters;
use wusel_s2::rng::Rng;
use wusel_s2::settings::{Pace, PlayerSetup, Settings};
use wusel_view_s2::look::*;
use wusel_view_s2::s2look::S2Look;
use wusel_view_s2::scene::{Player, Thing, What};
use wusel_view_s2::view::Window;

/// Everything of the first game: the trades first, then houses of all kinds.
const FIRST: [BuildingType; 16] = {
    use BuildingType::*;
    [
        Woodcutter, Quarry, Forester, Sawmill, Fishery, Hunter, Farm, Well, Mill, CoalMine, GraniteMine, IronMine,
        GoldMine, PigFarm, Storehouse, Brewery,
    ]
};
const LATER: [BuildingType; 10] = {
    use BuildingType::*;
    [
        Bakery, Slaughterhouse, IronSmelter, Armory, Metalworks, Mint, DonkeyBreeder, Barracks, LookoutTower, Shipyard,
    ]
};

/// All players build, call specialists, and burn things down again. `look`
/// sees the state after every game frame.
fn play(mut state: State, seed: u64, frames: u32, mut look: impl FnMut(&State)) {
    let mut dice = Rng::new(seed * 31 + 5);
    let players = state.players.len() as u8;
    let mut built = 0;
    for player in 0..players {
        for typ in FIRST {
            built += build_near_headquarters(&mut state, player, typ).is_some() as u32;
        }
    }
    assert!(built >= 7 * players as u32, "seed {seed}: only {built} buildings");
    for frame in 0..frames {
        if frame % 150 == 149 {
            let player = dice.rand(players as u32) as u8;
            let flags: Vec<Pt> = of(&state, |k| matches!(k, Kind::Flag(f) if f.node.player == player));
            let houses: Vec<Pt> = of(&state, |k| {
                matches!(k, Kind::Building(b) if b.node.player == player && b.typ != BuildingType::Headquarters)
            });
            let mut any = |list: &[Pt]| (!list.is_empty()).then(|| list[dice.rand(list.len() as u32) as usize]);
            let command = match frame / 150 % 8 {
                0 | 4 => any(&flags).map(|flag| Command::CallSpecialist { flag, job: Job::Geologist }),
                2 => any(&flags).map(|flag| Command::CallSpecialist { flag, job: Job::Scout }),
                5 if frame > frames / 2 => any(&houses).map(|at| Command::DestroyBuilding { at }),
                7 if frame > frames / 2 => any(&flags).map(|at| Command::DestroyFlag { at }),
                _ => None,
            };
            if let Some(command) = command {
                let _ = state.command(player, &command);
            }
        }
        if frame % 400 == 399 {
            let typ = LATER[(frame / 400) as usize % LATER.len()];
            (0..players).for_each(|player| _ = build_near_headquarters(&mut state, player, typ));
        }
        state.step();
        state.take_notes();
        look(&state);
    }
}

fn of(state: &State, wanted: impl Fn(&Kind) -> bool) -> Vec<Pt> {
    state.objects().filter(|(_, o)| wanted(&o.kind)).map(|(_, o)| o.pos).collect()
}

fn eyes(state: &State, player: Option<u8>) -> Eyes {
    let colors = state.players.iter().map(|p| Player::new(names::nation(p.nation), [200, 0, 0])).collect();
    Eyes::new(state, &Terrain::guess(state, Landscape::Greenland), colors, player)
}

/// Everybody who is not at home is drawn, and moves without jumps.
#[test]
fn nobody_is_forgotten() {
    let seeds = [1, 2, 12, 14];
    let seen: Vec<_> = std::thread::scope(|s| {
        let one = |seed| [Pace::Original, Pace::Roots].map(|pace| s.spawn(move || walk(wild_at(seed, pace), seed, 12_000)));
        let all: Vec<_> = seeds.map(one).into_iter().flatten().collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut acts = BTreeMap::new();
    seen.into_iter().flatten().for_each(|(act, n)| *acts.entry(act).or_insert(0) += n);
    println!("{acts:?}");
    let known = |act: Act| acts.keys().any(|k| format!("{act:?}").starts_with(k.as_str()));
    use Act::*;
    for act in [Chop, Plant, Sow, Harvest, Aim, Shoot, Gut, Dig, Level, Hammer, Craft] {
        assert!(known(act), "never seen: {act:?} of {acts:?}");
    }
    assert!(acts.keys().any(|k| k.starts_with("Fish")));
}

fn walk(world: State, seed: u64, frames: u32) -> HashMap<String, u32> {
    let mut acts = HashMap::new();
    let mut places: HashMap<ObjId, [f32; 2]> = HashMap::new();
    let mut view = None;
    play(world, seed, frames, |state| {
        let view = view.get_or_insert_with(|| eyes(state, None));
        view.look(state, &[]);
        let land = &view.scene.land;
        let (begin, end) = (Now::new(state, 0.0), Now::new(state, 1.0));
        let mut next = HashMap::new();
        for (id, object) in state.objects() {
            let shown = eyes::standing(state, begin, id, &object.kind, [28.0, 28.0])
                .or_else(|| eyes::moving(state, begin, id, &object.kind));
            match &object.kind {
                Kind::Extension(_) | Kind::BurnedWarehouse(_) | Kind::Road(_) | Kind::Ware(_) => {
                    assert!(shown.is_none());
                    continue;
                }
                Kind::Figure(_) => {}
                kind => {
                    assert!(shown.is_some(), "frame {}: {kind:?}", state.now());
                    continue;
                }
            }
            let look = state.figure_look(id).unwrap();
            if let Some(doing) = look.doing {
                *acts.entry(format!("{:?}", doing.act)).or_insert(0) += 1;
            }
            let at_home = look.inside || look.doing.is_some_and(|d| d.act == Act::Craft);
            assert_eq!(shown.is_none(), at_home, "frame {}: {look:?}", state.now());
            let Some(from) = eyes::whereabouts(state, land, begin, id) else { continue };
            if let Some(before) = places.get(&id) {
                let whole = land.size();
                let far = [0, 1].map(|i| {
                    let d = (from[i] - before[i]).abs();
                    d.min(whole[i] - d)
                });
                // An order given between two frames makes people start at once,
                // so they are a twentieth of a step ahead. Levelled ground
                // may move somebody up or down.
                let ordered = state.now().is_multiple_of(150) || state.now().is_multiple_of(400);
                assert!(far[0] < if ordered { 3.0 } else { 0.1 } && far[1] < 16.0, "frame {}: {before:?} to {from:?}, {object:?}", state.now());
            }
            next.extend(eyes::whereabouts(state, land, end, id).map(|to| (id, to)));
        }
        places = next;
    });
    acts
}

/// Asks a look for the picture of a thing, as the view does.
struct Album<'a> {
    look: &'a dyn Look,
    known: HashMap<PictureId, bool>,
    /// What there is no answer for.
    missing: HashSet<String>,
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

    fn thing(&mut self, thing: &Thing, nation: Shown, time: u32) {
        let at = Moment { time, x: thing.x, y: thing.y };
        match thing.what {
            What::Building(info) => {
                self.ask(|| format!("{:?} {:?} {:?}", info.kind, info.nation, info.stage), |l, o| l.building(&info, at, o))
            }
            What::Fire(info) => self.ask(|| "fire".into(), |l, o| l.fire(&info, at, o)),
            What::Flag { kind, goods } => {
                self.ask(|| format!("{kind:?} {nation:?}"), |l, o| l.flag(kind, nation, at, o));
                for good in goods.into_iter().flatten() {
                    self.ask(|| format!("{good:?}"), |l, o| l.good(good, GoodPlace::Ground, o));
                }
            }
            What::Settler(info, _) => {
                self.ask(|| format!("{:?} {:?} {:?}", info.person, info.carrying, kind_of(info.pose)), |l, o| {
                    l.settler(&info, at, o)
                })
            }
            What::Nature(info, _) => self.ask(|| format!("{info:?}"), |l, o| l.nature(&info, at, o)),
            What::Ship(info, _) => self.ask(|| format!("{info:?}"), |l, o| l.ship(&info, at, o)),
            What::ShipSite(percent) => self.ask(|| "ship".into(), |l, o| l.ship_site(percent, o)),
            // (only in matches of other games)
            What::Other { .. } => {}
        }
    }
}

fn kind_of(pose: Pose) -> String {
    match pose {
        Pose::Work(work, _) => format!("{work:?}"),
        Pose::Walk { .. } => "walks".into(),
        Pose::Idle { number, .. } => format!("idle {number}"),
        pose => format!("{pose:?}"),
    }
}

fn show_all(look: &dyn Look, state: State, seed: u64, every: u32) -> (usize, usize, Vec<String>) {
    let mut album = Album { look, known: HashMap::new(), missing: HashSet::new(), asked: 0 };
    let mut view = None;
    let mut dice = Rng::new(seed);
    let size = state.world.size();
    let whole = Window { x: 0, y: 0, columns: size.w as u32, rows: size.h as u32 };
    play(state, seed, 12_000, |state| {
        if !state.now().is_multiple_of(every) {
            return;
        }
        let view = view.get_or_insert_with(|| eyes(state, None));
        view.look(state, &[]);
        let now = Now::new(state, dice.rand(100) as f32 / 100.0);
        view.show(state, now, &whole);
        for thing in &view.scene.things {
            let nation = view.scene.players[thing.player as usize].nation;
            album.thing(thing, nation, now.ms());
        }
    });
    let mut missing: Vec<_> = album.missing.into_iter().collect();
    missing.sort();
    (album.asked, album.known.len(), missing)
}

/// Invented worlds, and maps of the game for each landscape.
#[test]
fn everything_has_a_picture_of_settlers_two() {
    let folders = folders();
    let Some(folder) = folders.first() else { return };
    let check = |folder: &Path, landscape, state, name: &str, seed| {
        let look = S2Look::open(folder, landscape).unwrap();
        let (asked, pictures, missing) = show_all(&look, state, seed, 23);
        println!("{name}: {asked} questions, {pictures} pictures");
        assert_eq!(missing, Vec::<String>::new(), "{name}");
    };
    std::thread::scope(|s| {
        for seed in 1..=2 {
            s.spawn(move || check(folder, Landscape::Greenland, wild(seed), &format!("world {seed}"), seed));
        }
        // The first two are the History Edition and the older one.
        for folder in folders.iter().take(2) {
            for name in ["MAPS/MISS200", "MAPS4/KARTE06", "MAPS4/KARTE08"] {
                let path = resolve(folder, &format!("DATA/{name}.WLD"));
                let Ok(map) = Map::open(&path) else { continue };
                let homes = map.start_positions().len();
                let nations = [Nation::Africans, Nation::Japanese, Nation::Romans, Nation::Vikings];
                let players: Vec<_> = (0..homes).map(|i| PlayerSetup::human(nations[i % 4])).collect();
                let state = State::from_map(&map, &players, Settings::default()).unwrap();
                let landscape = map.landscape().unwrap();
                s.spawn(move || check(folder, landscape, state, &path.display().to_string(), 7));
            }
        }
    });
}

/// Settlers IV has no picture for some things; the view then takes the one of
/// Settlers II. There should not be many.
#[test]
fn most_things_have_a_picture_of_settlers_four() {
    let list = std::env::var_os("WUSEL_DATA").unwrap_or_default();
    let Some(folder) = std::env::split_paths(&list).find(|p| p.join("Gfx").is_dir() || p.join("gfx").is_dir()) else {
        eprintln!("skipped: WUSEL_DATA names no folder of The Settlers IV");
        return;
    };
    let look = S4Look::open(&folder, Landscape::Greenland, None).unwrap();
    let (asked, pictures, missing) = show_all(&look, wild(2), 2, 23);
    println!("{asked} questions, {pictures} pictures, without: {missing:#?}");
    assert!(missing.len() < 40);
}
