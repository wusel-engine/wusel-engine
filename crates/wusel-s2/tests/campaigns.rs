// SPDX-License-Identifier: GPL-3.0-or-later

//! The campaigns with the maps, texts and scripts of the game. `WUSEL_DATA_S2` names the
//! folder of the game, or several as in `PATH`; without it these tests do nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use wusel_formats_s2::script::Script;
use wusel_formats_s2::{Map, resolve};
use wusel_s2::State;
use wusel_s2::animals::Species;
use wusel_s2::campaign::{self, Campaign, Character, Mission, Outcome, PageKind, Preset, TextFile, Trigger};
use wusel_s2::data::{BuildingType as B, Good as G, Job as J, Quality};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::ground::ResourceKind;
use wusel_s2::notes::{Message, Note};
use wusel_s2::opening::{Economy, Invasion};
use wusel_s2::settings::Control;
use wusel_s2::statistics::Stat;

fn roots() -> Vec<PathBuf> {
    let Some(var) = std::env::var_os("WUSEL_DATA_S2") else {
        eprintln!("skipped: WUSEL_DATA_S2 is not set");
        return Vec::new();
    };
    std::env::split_paths(&var).collect()
}

/// The different maps of a mission in all editions, with the folder of the first that has it.
fn maps(mission: &Mission) -> Vec<(PathBuf, Map)> {
    let mut known = BTreeSet::new();
    let files = roots().into_iter().map(|root| (resolve(&root, mission.map), root));
    files
        .filter(|(path, _)| path.is_file())
        .filter(|(path, _)| known.insert(std::fs::read(path).unwrap()))
        .map(|(path, root)| (root, Map::open(&path).unwrap()))
        .collect()
}

#[track_caller]
fn sound(state: &State, what: &str) {
    let faults = state.check();
    assert!(faults.is_empty(), "{what}, frame {}:\n{}", state.now(), faults.join("\n"));
}

/// Twenty thousand frames of a mission with everybody building up an economy. In the middle
/// the match is saved and loaded; both go on the same.
fn plays(mission: &Mission) {
    const HALF: u32 = 10_000;
    let play = |state: &mut State, economies: &mut Vec<Economy>, name: &str| {
        let mut hashes = Vec::new();
        for _ in 0..HALF {
            state.step();
            if state.now().is_multiple_of(200) {
                for economy in &mut *economies {
                    economy.go_on(state);
                }
            }
            if state.now().is_multiple_of(1000) {
                sound(state, name);
                hashes.push(state.hash());
            }
        }
        hashes
    };
    for (root, map) in maps(mission) {
        let name = format!("{:?} of {root:?}", mission.id);
        let mut state = campaign::start(&map, mission, Preset::Vanilla, 7).unwrap_or_else(|e| panic!("{name}: {e}"));
        sound(&state, &name);
        let mut economies: Vec<_> = (0..mission.seats.len() as u8).map(Economy::new).collect();
        play(&mut state, &mut economies, &name);
        let mut loaded = State::load(&state.save().unwrap()).unwrap();
        let mut same = economies.clone();
        let [first, second] = std::thread::scope(|scope| {
            [(&mut state, &mut economies), (&mut loaded, &mut same)]
                .map(|(state, economies)| scope.spawn(|| play(state, economies, &name)))
                .map(|run| run.join().unwrap())
        });
        assert_eq!(first, second, "{name}");
        assert_eq!(state.diary(), loaded.diary(), "{name}");
        // Nobody attacks and nobody builds towards the gate, so nobody has won or lost.
        assert_eq!(state.mission.as_ref().unwrap().outcome, Outcome::Open, "{name}");
        let events: Vec<_> = state.mission.as_ref().unwrap().history.iter().map(|&(id, frame)| (id, frame)).collect();
        println!("{name}: events {events:?}, {} left out", economies[0].left_out.len());
    }
}

/// A test for every fifth of the missions, so that they run at the same time.
fn part(part: usize) {
    campaign::missions().skip(part).step_by(5).for_each(plays);
}

#[test]
fn missions_run_1() {
    part(0);
}

#[test]
fn missions_run_2() {
    part(1);
}

#[test]
fn missions_run_3() {
    part(2);
}

#[test]
fn missions_run_4() {
    part(3);
}

#[test]
fn missions_run_5() {
    part(4);
}

/// A mission with everybody building up an economy and, after a while, attacking each other.
#[derive(Clone)]
struct War {
    state: State,
    economies: Vec<Economy>,
    taken: u32,
}

impl War {
    const PEACE: u32 = 6000;

    /// Goes on until that frame or until the mission is over.
    fn go_on(&mut self, end: u32, name: &str) {
        let state = &mut self.state;
        while state.now() < end && state.mission.as_ref().unwrap().outcome == Outcome::Open {
            state.step();
            let notes = state.take_notes();
            let taken = |note: &&Note| matches!(note, Note::Message { message: Message::Captured(_), .. });
            self.taken += notes.iter().filter(taken).count() as u32;
            if state.now().is_multiple_of(1000) {
                sound(state, name);
            }
            if !state.now().is_multiple_of(200) {
                continue;
            }
            for economy in &mut self.economies {
                economy.go_on(state);
            }
            if state.now() > Self::PEACE {
                for (player, enemy) in [(0, 1), (1, 0)] {
                    Invasion { player, enemy }.go_on(state);
                }
            }
        }
    }
}

/// A continent with two players. The strong one has an army at home from the start and wins;
/// the mission notices it. Saved and loaded in the middle, the war goes on the same.
fn war(name: &str, strong: u8) {
    const END: u32 = 200_000;
    let mission = campaign::find("s2:world", name).unwrap();
    let Some((_, map)) = maps(mission).into_iter().next() else { return };
    let mut state = campaign::start(&map, mission, Preset::Vanilla, 7).unwrap();
    let hq = state.building_at(state.players[usize::from(strong)].hq.unwrap()).unwrap();
    state.add_to_stock(hq, &[(G::Boards, 200), (G::Stones, 200)], &[(J::General, 200), (J::Builder, 10)]);
    let mut war = War { state, economies: vec![Economy::new(0), Economy::new(1)], taken: 0 };
    war.go_on(20_000, name);
    let mut loaded = War { state: State::load(&war.state.save().unwrap()).unwrap(), ..war.clone() };
    std::thread::scope(|scope| {
        scope.spawn(|| war.go_on(END, name));
        scope.spawn(|| loaded.go_on(END, name));
    });
    assert_eq!(war.state.hash(), loaded.state.hash(), "{name}");
    let progress = war.state.mission.as_ref().unwrap();
    let land = [0, 1].map(|p| war.state.players[p].statistics.current[Stat::Country]);
    println!(
        "{name}: {:?} in frame {}, land {land:?}, {} buildings taken, events {:?}",
        progress.outcome,
        war.state.now(),
        war.taken,
        progress.history
    );
    assert!(war.taken > 0, "{name}");
    assert_eq!(progress.outcome, if strong == 0 { Outcome::Won } else { Outcome::Lost }, "{name}");
}

#[test]
fn a_continent_is_won() {
    war("austra", 0);
}

#[test]
fn a_continent_is_lost() {
    war("austra", 1);
}

/// Everybody sits where he should, with what he should have, and the first page comes.
#[test]
fn missions_start_as_written() {
    for mission in campaign::missions() {
        for (root, map) in maps(mission) {
            let name = format!("{:?} of {root:?}", mission.id);
            // The first map has room for seven, only one plays.
            let players = if mission.map.ends_with("MISS200.WLD") { 7 } else { mission.seats.len() };
            assert_eq!(usize::from(map.header.players), players, "{name}");
            let mut state = campaign::start(&map, mission, Preset::Vanilla, 1).unwrap();
            for (i, (player, seat)) in state.players.iter().zip(mission.seats).enumerate() {
                let control = if i == 0 { Control::Human } else { Control::Computer };
                assert_eq!((player.control, player.nation), (control, seat.character.nation()), "{name}");
                assert_eq!(player.forbidden, mission.forbidden, "{name}");
                let place = map.start_positions().get(i).copied().flatten().or(seat.hq);
                assert_eq!(player.hq.map(|p| (p.x, p.y)), place, "{name}");
                if let Some(stock) = &seat.stock {
                    for (good, count) in stock.goods {
                        assert_eq!(player.stock.goods[*good], *count, "{name}: {good:?} of {i}");
                    }
                    let sum = |list: &[u32]| list.iter().sum::<u32>();
                    let people: Vec<u32> = stock.people.iter().map(|p| p.1).collect();
                    assert_eq!(sum(&player.stock.people.0), sum(&people), "{name}: people of {i}");
                }
                for &(typ, (x, y)) in seat.houses {
                    let at = Pt::new(x, y);
                    let id = state.building_at(at).unwrap_or_else(|| panic!("{name}: no {typ:?}"));
                    assert_eq!((state.building(id).typ, state.building(id).node.player), (typ, i as u8), "{name}");
                    assert!(state.is_connected(id), "{name}: no road to {typ:?}");
                }
            }
            for a in 1..mission.seats.len() as u8 {
                assert!(state.can_attack(0, a) && state.can_attack(a, 0), "{name}");
                for b in 1..mission.seats.len() as u8 {
                    let friends = mission.seats[usize::from(a)].friends.contains(&b);
                    assert_eq!(state.is_ally(a, b), friends || a == b, "{name}: {a} and {b}");
                }
            }
            if let Some((x, y)) = mission.gate {
                let object = map.object(x, y);
                assert!(format!("{object:?}").contains("Map(560)"), "{name}: {object:?} is no closed gate");
            }
            state.step();
            let first: Vec<_> = state.take_notes().into_iter().filter(|n| matches!(n, Note::Mission(_))).collect();
            match &first[..] {
                [] => assert_eq!(mission.id.campaign, Campaign::World, "{name}"),
                [Note::Mission(page)] => {
                    assert_eq!((page.kind, page.frame), (PageKind::Briefing, 1), "{name}");
                    assert_eq!(state.mission_task(), page.hint, "{name}");
                    assert!(page.hint.is_some(), "{name}");
                }
                other => panic!("{name}: {other:?}"),
            }
            let goals = state.mission_goals();
            assert!(goals.last().is_some_and(|goal| goal.main && !goal.done), "{name}: {goals:?}");
        }
    }
}

/// The map of another mission is refused.
#[test]
fn another_map_is_refused() {
    let [first, sixth] = ["1", "6"].map(|n| campaign::find("s2:roman", n).unwrap());
    if let Some((_, map)) = maps(first).into_iter().next() {
        assert!(campaign::start(&map, sixth, Preset::Vanilla, 1).is_err());
    }
}

/// All text files of an installation by name, one entry per language.
fn texts(root: &Path, name: &str) -> Vec<(String, Vec<Option<String>>)> {
    let mut found = Vec::new();
    for language in ["ENG", "GER", "FRE"] {
        for path in [format!("LOCA/{language}/{name}.ENG"), format!("DATA/TXT/{name}.{language}")] {
            let file = resolve(root, &path);
            if file.is_file() {
                found.push((path, wusel_formats_s2::text::open(&file).unwrap()));
            }
        }
    }
    found
}

/// Every text a mission can show is there in every language of every edition that has texts,
/// and there are hints where the tables say so and nowhere else.
#[test]
fn all_texts_exist() {
    let mut checked = 0;
    for root in roots() {
        for mission in campaign::missions() {
            let name = match mission.id.campaign {
                Campaign::Roman => format!("MISS_{:03}", mission.id.number),
                Campaign::World => "ONGAME".to_string(),
            };
            for (path, texts) in texts(&root, &name) {
                let there = |n: u16| texts.get(usize::from(n)).cloned().flatten().is_some_and(|t| !t.trim().is_empty());
                let mut used = BTreeSet::new();
                for event in mission.events {
                    let Some(n) = event.text else { continue };
                    assert!(there(n), "{root:?} {path}: no text {n}");
                    used.insert(n);
                    if mission.id.campaign == Campaign::Roman {
                        assert_eq!(there(n + 1), event.hint, "{root:?} {path}: hint {}", n + 1);
                        used.insert(n + 1);
                    }
                    checked += 1;
                }
                if mission.id.campaign == Campaign::Roman {
                    let left: Vec<_> = (0..texts.len() as u16).filter(|&n| there(n) && !used.contains(&n)).collect();
                    assert_eq!(left, [0u16; 0], "{root:?} {path}: texts nobody shows");
                }
            }
        }
        for id in [campaign::CHAPTER_COMPLETED, campaign::NEW_BUILDING_TYPE, campaign::WORLD_CONQUERED] {
            assert_eq!(id.file, TextFile::Game);
            for (path, texts) in texts(&root, &id.file()) {
                assert!(texts[usize::from(id.number)].is_some(), "{root:?} {path}: no text {}", id.number);
            }
        }
    }
    println!("{checked} texts");
}

// The game's own scripts

const GOODS: [G; 31] = [
    G::Wood, G::Boards, G::Stones, G::Ham, G::Grain, G::Flour, G::Fish, G::Meat, G::Bread, G::Water, G::Beer, G::Coal,
    G::IronOre, G::Gold, G::Iron, G::Coins, G::Tongs, G::Axe, G::Saw, G::PickAxe, G::Hammer, G::Shovel, G::Crucible,
    G::RodAndLine, G::Scythe, G::Cleaver, G::RollingPin, G::Bow, G::Sword, G::ShieldRomans, G::Boat,
];

const PEOPLE: [J; 30] = [
    J::Helper, J::Woodcutter, J::Fisher, J::Forester, J::Carpenter, J::Stonemason, J::Hunter, J::Farmer, J::Miller,
    J::Baker, J::Butcher, J::Miner, J::Brewer, J::PigBreeder, J::DonkeyBreeder, J::IronFounder, J::Minter,
    J::Metalworker, J::Armorer, J::Builder, J::Planner, J::Geologist, J::Private, J::PrivateFirstClass, J::Sergeant,
    J::Officer, J::General, J::Scout, J::Shipwright, J::PackDonkey,
];

const HOUSES: [B; 32] = [
    B::Woodcutter, B::Forester, B::Quarry, B::Fishery, B::Hunter, B::Sawmill, B::Farm, B::PigFarm, B::DonkeyBreeder,
    B::Slaughterhouse, B::Mill, B::Bakery, B::IronSmelter, B::Metalworks, B::Armory, B::Mint, B::Shipyard, B::Brewery,
    B::GoldMine, B::IronMine, B::CoalMine, B::GraniteMine, B::Storehouse, B::HarborBuilding, B::Headquarters,
    B::Barracks, B::Guardhouse, B::Watchtower, B::Fortress, B::LookoutTower, B::Well, B::Catapult,
];

/// No event, no text.
const NONE: i32 = 255;
const NO_TEXT: i32 = -1;

/// An event of a script: what has to happen, and how often.
#[derive(Clone, Debug, Default)]
struct Told {
    trigger: Option<Trigger>,
    /// The event that is told about it.
    tells: Option<u8>,
    /// Events that begin to wait.
    starts: Vec<u8>,
    text: Option<u16>,
    houses: Vec<B>,
    gate: Option<(u16, u16)>,
}

fn place(x: i32, y: i32) -> (u16, u16) {
    (x as u16, y as u16)
}

/// Reads the events of a script.
fn told(script: &Script) -> BTreeMap<u8, Told> {
    let mut events = BTreeMap::<u8, Told>::new();
    for command in &script.commands {
        let Some(name) = command.name.strip_prefix("MET_") else { continue };
        let a = &command.args[..];
        let event = events.entry(a[0] as u8).or_default();
        let mut set = |trigger: Option<Trigger>, text: i32| {
            event.trigger = trigger;
            event.tells = (a[1] != NONE).then_some(a[1] as u8);
            event.text = (text != NO_TEXT).then_some(text as u16);
        };
        match name {
            "DIRECT_EVENT" => set(None, a[2]),
            "END_EVENT" => {
                set(None, a[7]);
                event.starts = a[3..7].iter().filter(|&&n| n != NONE).map(|&n| n as u8).collect();
            }
            "HOUSE_AMOUNT" => {
                assert_eq!(a[3], 1);
                set(Some(Trigger::Built(HOUSES[a[2] as usize])), a[4]);
            }
            "POSITION_OCCUPIED" => set(Some(Trigger::Occupied(place(a[2], a[3]))), a[4]),
            "POSITION_EXPLORED" => set(Some(Trigger::Explored(place(a[2], a[3]))), a[4]),
            "CONTACT_TO_PLAYER" => set(Some(Trigger::Contact(a[2] as u8)), a[3]),
            "LAND_SIZE" => set(Some(Trigger::Land(a[2] as u32)), a[3]),
            "WARE_AMOUNT" => set(Some(Trigger::Stock(GOODS[a[2] as usize], a[3] as u32)), a[4]),
            "FOUND_IRON" => set(Some(Trigger::Found(ResourceKind::Iron)), a[2]),
            "FOUND_GOLD" => set(Some(Trigger::Found(ResourceKind::Gold)), a[2]),
            "FOUND_COAL" => set(Some(Trigger::Found(ResourceKind::Coal)), a[2]),
            "FOUND_GRANITE" => set(Some(Trigger::Found(ResourceKind::Granite)), a[2]),
            "FOUND_WATER" => set(Some(Trigger::Found(ResourceKind::Water)), a[2]),
            "HOUSE_ENABLING" => {
                event.houses = a[1..].iter().filter(|&&n| n != NONE).map(|&n| HOUSES[n as usize]).collect();
            }
            // One script has the numbers in another order.
            "SET_MAP_ELEMENT" => event.gate = Some(if a[3] == 23 { place(a[1], a[2]) } else { place(a[2], a[3]) }),
            "SET_FINAL_EVENT" | "ADD_AS_ACT_EVENT" => {}
            other => panic!("line {}: {other}", command.line),
        }
    }
    events
}

/// The tables say the same as the scripts of the latest edition, and the others differ in two
/// known lines.
#[test]
fn the_tables_match_the_scripts() {
    for root in roots() {
        let latest = resolve(&root, "LOCA").is_dir();
        for mission in Campaign::Roman.missions() {
            let file = format!("DATA/MISSIONS/MIS_{:04}.RTX", mission.id.number - 1);
            let path = resolve(&root, &file);
            if !path.is_file() {
                eprintln!("{root:?} has no scripts");
                break;
            }
            let script = Script::open(&path).unwrap();
            let name = format!("{root:?} {file}");
            compare_setup(mission, &script, &name);
            compare_events(mission, &script, &name, latest);
        }
    }
}

fn compare_setup(mission: &Mission, script: &Script, name: &str) {
    const SPECIES: [Option<Species>; 9] = [
        Some(Species::PolarBear), Some(Species::WhiteRabbit), Some(Species::GreyRabbit), Some(Species::Fox),
        Some(Species::Stag), Some(Species::Deer), Some(Species::Duck), None, Some(Species::Sheep),
    ];
    const CHARACTERS: [Character; 12] = {
        use Character::*;
        [
            Octavius, Julius, Brutus, Erik, Knut, Olof, Yamauchi, Tsunami, Hakirawashi, Shaka, Todo, MngaTscha,
        ]
    };
    let mut player = 0;
    let seats = mission.seats.len();
    let mut goods = vec![BTreeMap::<G, u32>::new(); seats];
    let mut people = vec![BTreeMap::<J, u32>::new(); seats];
    let mut houses = vec![Vec::new(); seats];
    let mut friends = vec![BTreeSet::new(); seats];
    let mut characters = vec![Character::Octavius];
    let (mut open, mut animals, mut barriers) = (BTreeSet::new(), Vec::new(), Vec::new());
    for command in &script.commands {
        let a = &command.args[..];
        match command.name.as_str() {
            "SET_ACT_PLAYER" => player = a[0] as usize,
            "GLOBAL_SET_MAP" => assert!(mission.map.contains(&format!("MISS{}.", a[0])), "{name}"),
            "GLOBAL_ADD_COMPUTER_PLAYER" => {
                assert_eq!(a[0] as usize, characters.len(), "{name}");
                characters.push(CHARACTERS[a[1] as usize]);
            }
            "GLOBAL_SET_COMPUTER_ALLIANCE" => _ = friends[a[0] as usize].insert(a[1] as u8),
            "GLOBAL_SET_COMPUTER_BARRIER" => barriers.push((a[0] as u8, place(a[1], a[2]))),
            "GLOBAL_SET_HQ_BOBS" => assert!(mission.tent, "{name}"),
            "LOAD_MISSION_TEXTS" => assert_eq!(a[0], i32::from(mission.id.number), "{name}"),
            "SET_HOUSE" => houses[player].push((HOUSES[a[0] as usize], place(a[1], a[2]))),
            "ADD_WARE" => *goods[player].entry(GOODS[a[0] as usize]).or_default() += a[1] as u32,
            "ADD_PEOPLE" => *people[player].entry(PEOPLE[a[0] as usize]).or_default() += a[1] as u32,
            "ADD_ANIMAL" => animals.push((SPECIES[a[0] as usize].unwrap(), a[1] as u8, place(a[2], a[3]))),
            "ENABLE_HOUSE" => _ = open.insert(HOUSES[a[0] as usize]),
            "ENABLE_ALL_HOUSES" => open.extend(HOUSES),
            "DISABLE_HOUSE" => _ = open.remove(&HOUSES[a[0] as usize]),
            other => assert!(other.starts_with("GLOBAL_SET_") || other.starts_with("MET_"), "{name}: {other}"),
        }
    }
    let ours: Vec<_> = mission.seats.iter().map(|s| s.character).collect();
    assert_eq!(ours, characters, "{name}");
    let forbidden = HOUSES.into_iter().filter(|h| *h != B::Headquarters && !open.contains(h));
    assert_eq!(mission.forbidden, forbidden.collect::<Vec<_>>(), "{name}");
    assert_eq!((mission.animals, mission.barriers), (&animals[..], &barriers[..]), "{name}");
    for (i, seat) in mission.seats.iter().enumerate() {
        let stock = seat.stock.as_ref().unwrap();
        goods[i].retain(|_, n| *n > 0);
        people[i].retain(|_, n| *n > 0);
        assert_eq!(stock.goods.iter().copied().collect::<BTreeMap<_, _>>(), goods[i], "{name}: player {i}");
        assert_eq!(stock.people.iter().copied().collect::<BTreeMap<_, _>>(), people[i], "{name}: player {i}");
        assert_eq!(seat.friends.iter().copied().collect::<BTreeSet<_>>(), friends[i], "{name}: player {i}");
        assert_eq!(houses[i].remove(0), (B::Headquarters, seat.hq.unwrap()), "{name}: player {i}");
        assert_eq!(seat.houses, houses[i], "{name}: player {i}");
    }
}

fn compare_events(mission: &Mission, script: &Script, name: &str, latest: bool) {
    let mut theirs = told(script);
    if !latest && mission.id.number == 1 {
        // The land around the barracks instead of the building.
        assert_eq!(theirs[&15].trigger, Some(Trigger::Occupied((34, 29))), "{name}");
        theirs.get_mut(&15).unwrap().trigger = Some(Trigger::Built(B::Barracks));
    }
    if !latest && mission.id.number == 9 {
        // There is no such text.
        assert_eq!(theirs[&99].text, Some(6), "{name}");
        theirs.get_mut(&99).unwrap().text = Some(2);
    }
    let gates: Vec<_> = theirs.values().filter_map(|e| e.gate).collect();
    assert_eq!(gates, mission.gate.into_iter().collect::<Vec<_>>(), "{name}");
    // Ours put together what theirs tell each other.
    for event in mission.events {
        let there = &theirs[&event.id];
        let parts: Vec<_> = theirs.values().filter(|e| e.tells == Some(event.id)).collect();
        let houses = parts.iter().chain([&there]).flat_map(|e| e.houses.clone()).collect::<Vec<_>>();
        assert_eq!((there.text, &houses[..]), (event.text, event.allows), "{name}: {event:?}");
        let when: Vec<_> = match &there.trigger {
            Some(own) => vec![*own],
            None => parts.iter().filter_map(|e| e.trigger).collect(),
        };
        assert_eq!(when, event.when, "{name}: {event:?}");
        // In the script an event starts the first part of the next one, or the next one.
        let part = |id: u8| theirs[&id].tells.filter(|_| theirs[&id].text.is_none()).unwrap_or(id);
        let before = theirs.iter().find(|(_, e)| e.starts.iter().any(|&id| part(id) == event.id));
        assert_eq!(before.map(|(id, _)| *id), event.after, "{name}: {event:?}");
    }
    let shown: BTreeSet<_> = mission.events.iter().filter_map(|e| e.text).collect();
    assert_eq!(shown, theirs.values().filter_map(|e| e.text).collect(), "{name}");
    let houses = |e: Vec<&[B]>| e.concat().into_iter().collect::<BTreeSet<_>>();
    let ours = houses(mission.events.iter().map(|e| e.allows).collect());
    assert_eq!(ours, houses(theirs.values().map(|e| &e.houses[..]).collect()), "{name}");
}

/// The first chapter as a person would play it: everything the hints ask for can be done with
/// what there is at the start. Soldiers are not needed until the hint after the barracks.
#[test]
fn the_first_chapter_begins_as_told() {
    let mission = campaign::find("s2:roman", "1").unwrap();
    for (root, map) in maps(mission) {
        let mut state = campaign::start(&map, mission, Preset::Vanilla, 3).unwrap();
        let mut next = [B::Woodcutter, B::Quarry, B::Sawmill, B::Forester, B::Barracks].into_iter().peekable();
        let mut shown = Vec::new();
        while state.now() < 40_000 && next.peek().is_some() {
            if state.now().is_multiple_of(100)
                && let Some(&typ) = next.peek()
                && wusel_s2::opening::build_near_headquarters(&mut state, 0, typ).is_some()
            {
                next.next();
            }
            state.step();
            shown.extend(state.take_notes().into_iter().filter_map(|n| match n {
                Note::Mission(page) => page.text.map(|t| t.number),
                _ => None,
            }));
        }
        assert_eq!(next.next(), None, "{root:?}: at frame {} after the texts {shown:?}", state.now());
        while state.now() < 60_000 && !state.mission.as_ref().unwrap().has_happened(16) {
            state.step();
        }
        let history = &state.mission.as_ref().unwrap().history;
        println!("{root:?}: {history:?}");
        assert!([8, 3, 7, 16].iter().all(|id| history.iter().any(|(e, _)| e == id)), "{root:?}: {history:?}");
        // The barracks could not be ordered before the forester stood.
        let site = state.count_buildings(0, B::Barracks);
        assert_eq!(site, (1, 0), "{root:?}");
    }
}

/// Buildings that stand at the start are on ground that is good for them, but for some.
#[test]
fn houses_of_the_start_stand_on_good_ground() {
    for mission in campaign::missions() {
        for (_, map) in maps(mission) {
            let state = campaign::start(&map, mission, Preset::Vanilla, 1).unwrap();
            for &(typ, at) in mission.seats.iter().flat_map(|s| s.houses) {
                let flag = state.world.next(at.into(), Dir::SE);
                assert_ne!(state.world.owner(flag), 0);
                assert!(typ.info().needs != Quality::Mine);
            }
        }
    }
}
