// SPDX-License-Identifier: GPL-3.0-or-later

//! Minds in Settlers II, on a made-up map: meadows, a wood, stones and a mountain at each
//! headquarters. No game files needed.

use std::time::{Duration, Instant};
use wusel_match::ai::{Cheat, Computer, Crew};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_mind::play::{install, make, usual};
use wusel_mind::preview::numbers;
use wusel_mind::recipe::Recipe;
use wusel_mind::styles;
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Nation};
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Ground, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::settings::{Exploration, PlayerSetup, Settings};

const SIZE: Size = Size::new(112, 64);
const HQS: [Pt; 2] = [Pt { x: 28, y: 32 }, Pt { x: 84, y: 32 }];
const MINUTE: u32 = 1200;

fn a_match(computers: [Computer; 2]) -> Match {
    install();
    let mut ground = S2Ground::flat(SIZE, Surface::MEADOW);
    for p in SIZE.points() {
        ground.set_resource(p, Resource::new(ResourceKind::Water, 7));
    }
    for hq in HQS {
        let top = Pt::new(hq.x + 1, hq.y - 9);
        for p in std::iter::once(top).chain(SIZE.around(top, 3)) {
            ground.set_around(p, Surface::MOUNTAIN);
            ground.set_resource(p, Resource::new(ResourceKind::Coal, 7));
        }
    }
    let players = [PlayerSetup::human(Nation::Romans), PlayerSetup::human(Nation::Vikings)];
    let settings = Settings { seed: 7, exploration: Exploration::FogOfWar, ..Settings::default() };
    let mut state = State::new(Land::S2(ground), &players, settings).unwrap();
    for hq in HQS {
        let wood = Pt::new(hq.x - 6, hq.y + 4);
        for p in SIZE.around(wood, 3).into_iter().filter(|p| (p.x + p.y) % 2 == 0) {
            state.plant_tree(p, 0, 3);
        }
    }
    state.start(&HQS.map(Some)).unwrap();
    let mut m = Match::from(state);
    for (i, computer) in computers.into_iter().enumerate() {
        assert!(computer.is_possible());
        m.set_computer(i as u8 + 1, Some(computer));
    }
    m
}

fn mind(text: &str) -> Computer {
    let (recipe, problems) = Recipe::read(text).unwrap();
    assert_eq!(problems, []);
    install();
    Computer::of(&*make(&recipe.to_text()).unwrap(), 3)
}

fn run(m: &mut Match, crew: &mut Crew, orders: &mut Vec<(u8, Order)>, ticks: u32) -> Vec<Order> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        m.step(orders);
        *orders = crew.think(m);
        all.extend(orders.iter().filter(|o| o.0 == 1).map(|o| o.1.clone()));
    }
    all
}

fn count(m: &Match, typ: BuildingType) -> usize {
    let (done, sites) = m.s2().unwrap().count_buildings(0, typ);
    done + sites
}

/// What the plan and the rules say can be seen in the match, and the gifts arrive.
#[test]
fn it_follows_its_recipe() {
    let otter = mind(
        r#"{ "id": "mind-otter", "name": "Otter", "games": ["s2"],
             "character": { "expansion": 0, "attack": 0 },
             "plan": [ { "key": 1, "minutes": 1, "want": [{ "what": "sawmill", "count": 1 }, { "what": "land", "count": 100 }] },
                       { "key": 2, "want": [{ "what": "well", "count": 3 }, { "what": "land", "count": 100 }] } ],
             "rules": [ { "when": [{ "ask": "time", "is": "min", "than": 2 }], "then": [{ "do": "first", "of": "stone" }], "times": 1 } ],
             "cheats": { "soldiers": { "amount": 2, "every": 60 } } }"#,
    );
    assert_eq!(otter.cheats, [Cheat::Soldiers]);
    let mut m = a_match([otter, usual(GameId::S2, 2)]);
    let begin = numbers(&m, 1);
    let mut crew = Crew::default();
    let orders = run(&mut m, &mut crew, &mut Vec::new(), 12 * MINUTE);
    let plans = crew.plans(1, &m).unwrap();
    assert!(plans[0].starts_with("stage 2 of 2") && plans.iter().any(|l| l.starts_with("shall have: ")), "{plans:?}");
    let now = numbers(&m, 1);
    let all = |m: &Match| BuildingType::ALL.into_iter().map(|b| (b, count(m, b))).filter(|b| b.1 > 0).collect::<Vec<_>>();
    assert!(count(&m, BuildingType::Well) >= 2, "{now:?} {:?}", all(&m));
    // two a minute, and whom it trains itself
    assert!(now.soldiers >= begin.soldiers + 24, "{begin:?} {now:?}");
    let towers = [BuildingType::Barracks, BuildingType::Guardhouse, BuildingType::Watchtower, BuildingType::Fortress];
    assert_eq!(towers.map(|b| count(&m, b)), [0; 4], "it has the land that it wants");
    let first = orders.iter().filter_map(|o| if let Order::S2(Command::Transport { places }) = o { Some(places) } else { None });
    assert_eq!(first.count(), 1, "stones come first, once");
    let other = numbers(&m, 2);
    assert!(now.buildings > begin.buildings && other.buildings > now.buildings, "{now:?} {other:?}");
}

/// Two savegames of the same moment go on alike: what a mind remembers is in there.
#[test]
fn a_saved_mind_goes_on() {
    install();
    let made = styles::of(GameId::S2)[0].recipe();
    let mut m = a_match([mind(&Recipe { id: "mind-1".into(), ..made }.to_text()), usual(GameId::S2, 2)]);
    let (mut crew, mut orders) = (Crew::default(), Vec::new());
    run(&mut m, &mut crew, &mut orders, 5 * MINUTE);
    let mut again = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
    let (mut its_crew, mut its_orders) = (Crew::from_bytes(&crew.to_bytes()), orders.clone());
    run(&mut m, &mut crew, &mut orders, 5 * MINUTE);
    run(&mut again, &mut its_crew, &mut its_orders, 5 * MINUTE);
    let (a, b) = (numbers(&m, 1), numbers(&again, 1));
    assert!(a.buildings.abs_diff(b.buildings) <= 3 && a.land.abs_diff(b.land) * 4 < a.land, "{a:?} {b:?}");
    assert!(a.buildings > 6, "{a:?}");
}

/// A program builds and gives orders like plan and rules, and goes on after loading.
#[test]
fn a_program_plays() {
    const SCRIPT: &str = r#"
        me:want("well", 3)
        me:want("land", 100)
        memory.begun = (memory.begun or 0) + 1
        if memory.begun == 1 then after(2 * minute, function() me:first("stone") end) end
        every(minute, function()
          print(me.soldiers, me.land, me:count("well"), #enemies, me:count("board"), memory.begun)
        end)
    "#;
    let beaver = Recipe { id: "mind-beaver".into(), name: "Beaver".into(), games: vec!["s2".into()], script: SCRIPT.into(), ..Recipe::default() };
    let mut m = a_match([mind(&beaver.to_text()), usual(GameId::S2, 2)]);
    let (mut crew, mut orders) = (Crew::default(), Vec::new());
    let given = run(&mut m, &mut crew, &mut orders, 6 * MINUTE);
    let first = |all: &[Order]| all.iter().filter(|o| matches!(o, Order::S2(Command::Transport { .. }))).count();
    assert_eq!(first(&given), 1, "stones come first, once");
    let said = |crew: &Crew, m: &Match| crew.plans(1, m).unwrap().into_iter().filter(|l| l.starts_with("script, ")).collect::<Vec<_>>();
    let last = said(&crew, &m).pop().unwrap();
    let numbers: Vec<i64> = last.split_once(": ").unwrap().1.split('\t').map(|n| n.parse().unwrap()).collect();
    assert!(numbers[0] > 0 && numbers[1] > 0 && numbers[3..] == [1, numbers[4], 1], "{last}");
    let mut again = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
    let mut its_crew = Crew::from_bytes(&crew.to_bytes());
    let given = run(&mut again, &mut its_crew, &mut orders, 6 * MINUTE);
    assert_eq!(first(&given), 0);
    let last = said(&its_crew, &again).pop().unwrap();
    assert!(last.ends_with("\t2"), "it knows that it began before: {last}");
    assert!(count(&again, BuildingType::Well) >= 2, "{:?}", its_crew.plans(1, &again));
}

/// The notes of a program are in the savegame for every later version, those of its plan are not.
#[test]
fn a_program_remembers_after_an_update() {
    let text = |more: &str| {
        let script = format!("memory.begun = (memory.begun or 0) + 1  print('begun', memory.begun){more}");
        let r = Recipe { id: "mind-owl".into(), name: "Owl".into(), games: vec!["s2".into()], script, ..Recipe::default() };
        mind(&r.to_text())
    };
    let mut m = a_match([text(""), usual(GameId::S2, 2)]);
    let mut crew = Crew::default();
    run(&mut m, &mut crew, &mut Vec::new(), MINUTE);
    let mut bytes = crew.to_bytes();
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(&bytes[8..8 + version.len()], version.as_bytes());
    bytes[8..8 + version.len()].fill(b'9');
    let goes_on = |m: &Match, crew: &mut Crew| {
        let mut m = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
        run(&mut m, crew, &mut Vec::new(), MINUTE);
        (crew.plans(1, &m).unwrap(), crew.take_faults())
    };
    // also if it is saved again before anybody has sat down
    for bytes in [bytes.clone(), Crew::from_bytes(&bytes).to_bytes()] {
        let (plans, faults) = goes_on(&m, &mut Crew::from_bytes(&bytes));
        assert!(plans.iter().any(|l| l.ends_with("begun\t2")) && faults.is_empty(), "{plans:?} {faults:?}");
    }
    // the player is another one now
    m.set_computer(1, Some(text("  ")));
    let (plans, faults) = goes_on(&m, &mut Crew::from_bytes(&bytes));
    assert!(plans.iter().any(|l| l.ends_with("begun\t1")), "{plans:?}");
    assert!(faults.len() == 1 && faults[0].1.contains("`memory` begins empty"), "{faults:?}");
    // damaged ones
    for end in 0..bytes.len() {
        Crew::from_bytes(&bytes[..end]);
        Crew::from_bytes(&bytes[end..]);
    }
}

/// Whatever somebody writes for a computer player costs that program alone, never the match: it
/// plays on by plan and rules, the other one does not notice, and nobody waits for it.
#[test]
fn a_bad_program_costs_nobody_the_match() {
    const GOOD: &str = "every(10, function() print('still here') end)\n";
    let bad = [
        ("ends", "while true do end", "without waiting"),
        ("starts", "every(1, function() while true do end end)", "without waiting"),
        ("throws", "every(1, function() error('no') end)", "line 2: no"),
        ("new ones", "every(1, function() error(tostring(random())) end)", "line 2: 0."),
        ("again", "function again() after(1, again)  error('no') end  again()", "line 2: no"),
        ("many", "every(1, function() for i = 1, 1000 do after(1, function() error('no') end) end end)", "lines wait"),
        ("texts", "while true do local s = ('a'):rep(1000000):upper() end", ""),
        ("search", "local s = ('a'):rep(100000)  while true do s:find('.-.-.-b') end", ""),
        ("memory", "local t = {}  while true do t[#t + 1] = { #t } end", ""),
        ("deep", "local function f() return 1 + f() end  f()", ""),
        ("keeps", "memory.all = {}  every(1, function() for i = 1, 1000 do memory.all[#memory.all + 1] = i end end)", "memory"),
        ("text", "this is no program", "line 2: "),
    ];
    const TICKS: u32 = 8 * MINUTE;
    let play = |script: String| {
        let r = Recipe { id: "mind-bad".into(), name: "Bad".into(), games: vec!["s2".into()], script, ..Recipe::default() };
        // (not by `mind`: some are known to be wrong before)
        install();
        let mut m = a_match([Computer::of(&*make(&r.to_text()).unwrap(), 3), usual(GameId::S2, 2)]);
        let (mut crew, mut orders, mut faults, mut took) = (Crew::default(), Vec::new(), Vec::new(), Vec::new());
        for _ in 0..TICKS {
            m.step(&orders);
            let begun = Instant::now();
            orders = crew.think(&m);
            took.push(begun.elapsed());
            faults.extend(crew.take_faults());
        }
        let here = crew.plans(1, &m).unwrap().iter().filter(|l| l.ends_with(": still here")).count();
        // (the ten longest thoughts may be the fault of a machine under load)
        took.sort();
        (numbers(&m, 1), numbers(&m, 2), faults, took[took.len() - 11], here)
    };
    let all: Vec<_> = std::thread::scope(|s| {
        let play = &play;
        let runs = bad.map(|(_, script, _)| s.spawn(move || play(format!("{GOOD}{script}"))));
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let usual = play(GOOD.into());
    assert!(usual.2.is_empty() && usual.0.buildings > 6 && usual.4 > 0, "{usual:?}");
    for ((name, _, why), (own, other, faults, long, here)) in bad.iter().zip(all) {
        println!("{name}: {long:?}, {faults:?}");
        assert!(
            own.buildings * 2 > usual.0.buildings && other.buildings * 2 > usual.1.buildings,
            "{name}: {own:?} {other:?}, usually {usual:?}"
        );
        assert!((1..=3).contains(&faults.len()), "{name}: the people hear of it, and not for ever: {faults:?}");
        assert!(faults.iter().any(|(player, text)| *player == 1 && text.contains(why)), "{name}: {faults:?}");
        if !["text", "memory"].contains(name) && faults.iter().all(|f| !f.1.contains("lines wait")) {
            assert!(here > 0, "{name}: what works goes on");
        }
        assert!(long < Duration::from_millis(500), "{name}: {long:?}");
    }
}

/// Every style builds and none of them breaks down.
#[test]
fn every_style_builds() {
    install();
    let all = styles::of(GameId::S2);
    assert!(all.len() >= 5);
    std::thread::scope(|s| {
        for pair in all.chunks(2) {
            s.spawn(move || {
                let of = |n: usize| Computer::new(pair[n % pair.len()].id, 2);
                let mut m = a_match([of(0), of(1)]);
                run(&mut m, &mut Crew::default(), &mut Vec::new(), 15 * MINUTE);
                for n in 0..2 {
                    let now = numbers(&m, n as u8 + 1);
                    assert!(now.buildings > 8 && now.soldiers > 0, "{}: {now:?}", pair[n % pair.len()].id);
                }
            });
        }
    });
}

/// Whoever is told to attack does, as soon as there is somebody within reach.
#[test]
fn it_goes_to_war() {
    let wolf = mind(
        r#"{ "id": "mind-wolf", "name": "Wolf", "games": ["s2"], "character": { "expansion": 100 },
             "rules": [ { "when": [{ "ask": "time", "is": "min", "than": 1 }], "then": [{ "do": "attack", "of": "nearest", "n": 100 }], "pause": 3 },
                        { "when": [{ "ask": "attacking", "is": "yes" }], "then": [{ "do": "build", "of": "well", "n": 1 }], "times": 1 },
                        { "when": [{ "ask": "time", "is": "min", "than": 1 }], "then": [{ "do": "expand", "n": 2 }], "pause": 2 } ],
             "cheats": { "soldiers": { "amount": 10, "every": 60 } } }"#,
    );
    let mut m = a_match([wolf, mind(r#"{ "id": "mind-lamb", "name": "Lamb", "games": ["s2"], "character": { "attack": 0 } }"#)]);
    // (when their borders meet is a matter of luck)
    let (mut crew, mut orders, mut attacks) = (Crew::default(), Vec::new(), 0);
    while m.tick() < 120 * MINUTE && (attacks == 0 || count(&m, BuildingType::Well) == 0) {
        let given = run(&mut m, &mut crew, &mut orders, 5 * MINUTE);
        attacks += given.iter().filter(|o| matches!(o, Order::S2(Command::Attack { .. }))).count();
    }
    let (now, other) = (numbers(&m, 1), numbers(&m, 2));
    assert!(attacks > 0, "{now:?} {other:?}");
    assert!(count(&m, BuildingType::Well) > 0, "it sees that it is attacking");
}
