// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players on a made-up map: at each start a wood, stones, a mountain and the
//! sea. No game files needed.

use crate::common;
use common::{MINUTE, Table, computer};
use wusel_formats_s3::map::StartGoods;
use wusel_match::ai::{Computer, Crew};
use wusel_match::{Match, Rulebook};
use wusel_s3::geo::Pos;
use wusel_s3::ground::Crop;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, Landscape, People, Resource};
use wusel_s3::land::{S3Ground, Tile};
use wusel_s3::load;
use wusel_s3::player::Player;
use wusel_s3::state::{Options, State};

const STARTS: [Pos; 2] = [Pos { x: 60, y: 60 }, Pos { x: 180, y: 60 }];

fn a_match(seed: u64, peoples: [People; 2], computers: [Computer; 2]) -> Table {
    let land = S3Ground::new(240, 120, seed, |p| {
        let (x, y) = (p.x % 120, p.y);
        let resource = if x < 60 { Resource::Coal } else { Resource::IronOre };
        match y {
            ..34 if (40..80).contains(&x) => Tile { landscape: Landscape::Mountain, resource, amount: 90, height: 0 },
            90.. => Tile { landscape: Landscape::Water1, resource: Resource::Fish, amount: 20, height: 0 },
            88.. => Tile { landscape: Landscape::Sand, ..Tile::default() },
            _ => Tile::default(),
        }
    });
    let mut players: Vec<Player> = (0..).zip(peoples).map(|(team, people)| Player::new(people, team)).collect();
    players.iter_mut().zip(STARTS).for_each(|(player, start)| player.start = start);
    let mut state = State::new(land, players, Options::default(), seed);
    state.with(|w| {
        for (player, start) in (0..).zip(STARTS) {
            load::start_with_tower(w, player, StartGoods::Medium);
            for i in 0..80 {
                let p = start.plus((-24 + i % 10 * 2, 10 + i / 10 * 2));
                if w.g.can_plant(p, Crop::Tree) {
                    w.g.plant(p, Crop::Tree, 0);
                }
            }
            for i in 0..16 {
                let p = start.plus((16 + i % 4 * 3, 8 + i / 4 * 3));
                if w.g.can_plant(p, Crop::Stone) {
                    w.g.plant(p, Crop::Stone, 0);
                }
            }
        }
    });
    let mut m = Match::from(state);
    for (i, computer) in (1..).zip(computers) {
        m.set_computer(i, Some(computer));
    }
    Table::new(m)
}

fn jsettlers(level: u8, sight: bool) -> Computer {
    computer("jsettlers", level, sight)
}

fn has(t: &Table, player: u8, kinds: &[BuildingKind]) {
    for &kind in kinds {
        assert!(t.count(player, kind).0 > 0, "player {player} has no {kind:?}");
    }
}

#[test]
fn builds_an_economy_with_few_mistakes() {
    let mut t = a_match(1, [People::Roman, People::Egyptian], [jsettlers(4, false), jsettlers(4, true)]);
    t.play(25 * MINUTE);
    for player in [1, 2] {
        // the few stones may be used up, and their cutters gone; the huts at the sea come and go
        has(&t, player, &[Lumberjack, Sawmill, Forester, MediumResidence]);
        for good in [Good::Trunk, Good::Plank, Good::Stone, Good::Fish] {
            assert!(t.made(player, &[good]) > 0, "player {player} made no {good:?}");
        }
    }
    assert!(t.refusals() * 50 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
    // each mine gets what its miners like best, but never nothing at all
    let r = t.m.s3().unwrap().read().unwrap();
    let shares = |good| r.partitions_of(0).next().unwrap().1.settings.distribution(good).unwrap().clone();
    for mine in [CoalMine, IronMine] {
        let foods = [Good::Bread, Good::Meat, Good::Fish].map(|food| shares(food).get(mine));
        assert!(foods.iter().any(|&share| share > 0), "{mine:?}: {foods:?}");
    }
}

/// The match above with other seeds, to see what is chance when it fails:
/// `cargo test -p wusel-ai-s3 --test all flat:: -- --ignored --nocapture`
#[test]
#[ignore = "prints what each of twelve seeds comes to"]
fn seeds() {
    std::thread::scope(|threads| {
        for part in 0..3 {
            threads.spawn(move || {
                for seed in (1..=12).filter(|seed| seed % 3 == part) {
                    let mut t = a_match(seed, [People::Roman, People::Egyptian], [jsettlers(4, false), jsettlers(4, true)]);
                    t.play(25 * MINUTE);
                    let of = |p| [Lumberjack, Sawmill, Forester, Fisher, MediumResidence].map(|kind| t.count(p, kind));
                    println!("seed {seed}: {:?} fish {}, {:?} fish {}", of(1), t.made(1, &[Good::Fish]), of(2), t.made(2, &[Good::Fish]));
                }
            });
        }
    });
}

/// The same for everybody of monoSettlers.
#[test]
fn mono_builds_an_economy_with_few_mistakes() {
    for ids in [["monosettlers", "hothead"], ["legion", "skirmisher"], ["unyielding", "general"]] {
        let mut t = a_match(1, [People::Roman, People::Egyptian], ids.map(|id| computer(id, 3, false)));
        t.play(20 * MINUTE);
        for player in [1, 2] {
            has(&t, player, &[Lumberjack, Forester]);
            // some give their first sawmill up and build it anew where there is more room, or lose it to an enemy
            assert_ne!(t.count(player, Sawmill), (0, 0), "{ids:?}: player {player} has no sawmill");
            // (whoever had none of them for long would not have made so many)
            for (good, least) in [(Good::Trunk, 40), (Good::Plank, 20), (Good::Stone, 40)] {
                let made = t.made(player, &[good]);
                assert!(made >= least, "{ids:?}: player {player} made only {made} {good:?}");
            }
        }
        assert!(t.refusals() * 50 < t.ordered.max(50), "{ids:?}: {} of {}: {:?}", t.refusals(), t.ordered, t.refused);
    }
}

/// Who may not see everything has to send geologists.
#[test]
fn finds_ore_without_the_cheat() {
    let mut t = a_match(2, [People::Asian, People::Amazon], [jsettlers(4, false), jsettlers(3, false)]);
    t.play(25 * MINUTE);
    for player in [1, 2] {
        let mines = [CoalMine, IronMine].map(|mine| t.count(player, mine)).map(|(done, sites)| done + sites);
        assert!(mines.iter().sum::<usize>() > 0, "player {player} never found any ore");
    }
}

/// For the debug view: only words, and only where it thinks.
#[test]
fn they_tell_their_plans() {
    let mut t = a_match(1, [People::Roman, People::Egyptian], [jsettlers(3, false), computer("monosettlers", 3, false)]);
    assert_eq!(t.crew.plans(1, &t.m), None);
    let (mut wants, mut sites) = ([0; 2], [0; 2]);
    for _ in 0..60 {
        t.play(MINUTE / 12);
        for (i, player) in (0..).zip([1, 2]) {
            let plans = t.crew.plans(player, &t.m).unwrap();
            assert!(!plans.is_empty() && plans.iter().all(|l| !l.is_empty()), "{plans:?}");
            wants[i] += usize::from(plans.iter().any(|l| l.starts_with("wants: ")));
            sites[i] += t.m.sites(player).len();
        }
    }
    assert!(wants.iter().chain(&sites).all(|n| *n > 0), "{wants:?} {sites:?}");
    assert_eq!(t.m.own_plans(1), Vec::<String>::new());
}

#[test]
fn same_seed_same_match() {
    is_repeated("jsettlers");
}

#[test]
fn same_seed_same_match_of_mono() {
    is_repeated("legion");
}

fn is_repeated(id: &str) {
    let hash = |seed| {
        let peoples = [People::Roman, People::Amazon];
        let mut t = a_match(seed, peoples, [computer(id, 4, false), computer(id, 2, true)]);
        t.play(8 * MINUTE);
        t.m.state_hash()
    };
    let first = hash(7);
    assert_eq!(first, hash(7));
    assert_ne!(first, hash(8));
}

/// Saved in the middle of its work it goes on exactly as if nothing had happened. When its
/// memory is damaged, it goes on with what it finds.
#[test]
fn plays_on_after_loading() {
    goes_on("jsettlers");
}

#[test]
fn mono_plays_on_after_loading() {
    goes_on("monosettlers");
}

fn goes_on(id: &str) {
    let mut t = a_match(3, [People::Asian, People::Roman], [computer(id, 4, false), computer(id, 4, true)]);
    // not a round number: one of them is thinking
    t.play(6 * MINUTE + 7);
    let before = t.buildings(1);
    let (state, memory) = (t.m.to_bytes(), t.crew.to_bytes());
    // orders that were given but not carried out yet belong to the saved game, too
    let orders = t.orders.clone();
    t.play(6 * MINUTE);
    let load = |memory: &[u8]| {
        let mut again = Table::new(Match::from_bytes(&state, &Rulebook::default()).unwrap());
        again.crew = Crew::from_bytes(memory);
        again.orders = orders.clone();
        again.play(6 * MINUTE);
        again
    };
    assert_eq!(load(&memory).m.state_hash(), t.m.state_hash());
    for damaged in [[&memory[..memory.len() / 2], &[0xff; 40]].concat(), Vec::new()] {
        let again = load(&damaged);
        let after = again.buildings(1);
        assert!(after > before, "{before} buildings before, {after} after");
        assert!(again.refusals() * 20 < again.ordered.max(20), "{:?} of {}", again.refused, again.ordered);
    }
}

/// The weakest leaves people time: it builds less, and never more than they have.
#[test]
fn weaker_levels_build_less() {
    builds_less("jsettlers");
}

#[test]
fn weaker_levels_of_mono_build_less() {
    builds_less("standard");
}

fn builds_less(id: &str) {
    let mut t = a_match(4, [People::Roman; 2], [computer(id, 1, true), computer(id, 4, true)]);
    // later the little land is full for both
    t.play(10 * MINUTE);
    let (weak, strong) = (t.buildings(1), t.buildings(2));
    assert!(weak >= 5 && weak < strong, "{weak} against {strong}");
}

/// Each repair can be switched off, and without them it still builds.
#[test]
fn the_original_plays_too() {
    let mut t = a_match(5, [People::Roman; 2], [jsettlers(4, true), computer("original", 4, true)]);
    t.play(15 * MINUTE);
    for player in [1, 2] {
        has(&t, player, &[Lumberjack, Sawmill, Stonecutter]);
    }
    let towers = |player| t.count(player, Tower);
    assert!(towers(1).0 > towers(2).0, "{:?} and {:?} towers", towers(1), towers(2));
}

/// Whoever takes over a seat plays alone from then on.
#[test]
fn leaves_people_alone_when_they_take_over() {
    let mut t = a_match(6, [People::Roman; 2], [jsettlers(4, false), jsettlers(4, false)]);
    t.play(2 * MINUTE);
    t.m.set_computer(1, None);
    for _ in 0..MINUTE {
        t.play(1);
        assert!(t.orders.iter().all(|order| order.0 == 2));
    }
    assert!(t.m.guest_computer(2).is_some());
}
