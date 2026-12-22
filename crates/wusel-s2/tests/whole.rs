// SPDX-License-Identifier: GPL-3.0-or-later

//! One long match with everything at once, on a world built here: four players with an
//! economy, a war on land, expeditions, attacks across the sea and trade between allies.

use std::collections::BTreeSet;
use wusel_s2::State;
use wusel_s2::animals::Species;
use wusel_s2::buildings::warehouse::Item;
use wusel_s2::commands::{Command, ShipOrder};
use wusel_s2::data::{BuildingType, Good, Job, Nation, Quality};
use wusel_s2::figures::soldier::Task;
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Ground, LEVEL, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::notes::{Message, Note};
use wusel_s2::object::Kind;
use wusel_s2::opening::{Economy, Invasion, build_near_headquarters, connect};
use wusel_s2::path::Finder;
use wusel_s2::rng::Rng;
use wusel_s2::seas::ShipDir;
use wusel_s2::settings::{Options, PlayerSetup, SeaAttack, Settings, StartWares};
use wusel_s2::ships::ShipState;

const SIZE: Size = Size { w: 128, h: 96 };
/// The first two are allies, the third is their neighbour, the fourth lives on an island.
/// The coast is near the first and the last.
const PLAYERS: [Pt; 4] = [Pt { x: 16, y: 24 }, Pt { x: 18, y: 62 }, Pt { x: 50, y: 28 }, Pt { x: 104, y: 20 }];
const SAILORS: [u8; 2] = [0, 3];

/// A continent in the west, an island in the east and an empty one south of it.
fn is_land(p: Pt) -> bool {
    let within = |x: std::ops::RangeInclusive<u16>, y: std::ops::RangeInclusive<u16>| x.contains(&p.x) && y.contains(&p.y);
    within(8..=76, 8..=88) || within(88..=120, 12..=48) || within(92..=116, 60..=84)
}

fn world(dice: &mut Rng) -> S2Ground {
    let mut land = S2Ground::flat(SIZE, Surface::WATER);
    for p in SIZE.points().filter(|&p| is_land(p)) {
        land.set_around(p, Surface::MEADOW);
    }
    for p in SIZE.points() {
        let kind = if is_land(p) { ResourceKind::Water } else { ResourceKind::Fish };
        land.set_resource(p, Resource::new(kind, 7));
    }
    for hq in PLAYERS {
        // Mountains with something of everything.
        for (n, kind) in [ResourceKind::Coal, ResourceKind::Iron, ResourceKind::Gold].into_iter().enumerate() {
            let center = SIZE.wrap(i32::from(hq.x) - 5 + 5 * n as i32, i32::from(hq.y) + 8);
            for p in std::iter::once(center).chain(SIZE.around(center, 2)) {
                land.set_around(p, Surface::MOUNTAIN);
                land.set_resource(p, Resource::new(kind, 7));
            }
        }
    }
    for _ in 0..60 {
        let top = SIZE.point(dice.rand(SIZE.count() as u32) as usize);
        if is_land(top) && PLAYERS.iter().all(|&hq| SIZE.distance(hq, top) > 4) {
            land.set_height(top, LEVEL + 1 + dice.rand(3) as u8);
        }
    }
    land
}

/// Places along the coast, not too close to each other, and one near each headquarters there.
fn harbor_places(state: &State) -> Vec<Pt> {
    let mut places: Vec<Pt> = Vec::new();
    let near = |p: &Pt| SAILORS.iter().map(|&i| SIZE.distance(*p, PLAYERS[usize::from(i)])).min();
    let mut points: Vec<Pt> = SIZE.points().filter(|p| near(p) > Some(4)).collect();
    points.sort_by_key(near);
    for p in points {
        if state.calc_quality(p) == Quality::Castle
            && SIZE.neighbours(p).into_iter().any(|n| state.world.sea_from_coast(n) != 0)
            && places.iter().all(|&other| SIZE.distance(p, other) >= 9)
        {
            places.push(p);
        }
    }
    places
}

fn begin() -> State {
    let mut dice = Rng::new(7);
    let mut setup = [Nation::Romans, Nation::Vikings, Nation::Japanese, Nation::Africans].map(PlayerSetup::human);
    setup[0].team = Some(1);
    setup[1].team = Some(1);
    let options = Options { trade: true, sea_attack: SeaAttack::Free, ..Options::default() };
    let settings = Settings { seed: 7, start_wares: StartWares::Alot, options, ..Settings::default() };
    let mut state = State::new(Land::S2(world(&mut dice)), &setup, settings).unwrap();
    let harbors = harbor_places(&state);
    state.set_harbors(&harbors);
    state.start(&PLAYERS.map(Some)).unwrap();
    for _ in 0..900 {
        let p = SIZE.point(dice.rand(SIZE.count() as u32) as usize);
        let free = |places: &[Pt], radius| places.iter().all(|&place| SIZE.distance(place, p) > radius);
        if is_land(p) && state.world.object(p).is_none() && free(&PLAYERS, 3) && free(&harbors, 2) {
            if dice.rand(9) == 0 {
                state.place_granite(p, dice.rand(2) as u8, 5);
                continue;
            }
            state.plant_tree(p, dice.rand(5) as u8, 3);
            if dice.rand(8) == 0 {
                state.spawn_animal(p, [Species::Deer, Species::Sheep][dice.rand(2) as usize]);
            }
        }
    }
    for player in 0..4 {
        let hq = state.building_at(PLAYERS[player]).unwrap();
        let people = [(Job::Private, 40), (Job::Sergeant, 10), (Job::General, 5), (Job::Builder, 10), (Job::Helper, 60)];
        state.add_to_stock(hq, &[(Good::Boards, 200), (Good::Stones, 200)], &people);
    }
    state
}

/// Ships, colonies and attacks across the sea.
fn sail(state: &mut State, player: u8) {
    let own = usize::from(player);
    if state.now() == 200 {
        let harbor = build_near_headquarters(state, player, BuildingType::HarborBuilding).expect("a harbour");
        // The coast has to be near the shipyard too.
        let places = state.places_for(player, BuildingType::Shipyard, harbor, 7);
        let built = places.into_iter().any(|at| {
            state.command(player, &Command::Build { building: BuildingType::Shipyard, at }).is_ok()
                && connect(state, player, state.world.next(at, Dir::SE))
        });
        assert!(built, "a shipyard");
        return;
    }
    for shipyard in state.players[own].usual[BuildingType::Shipyard].clone() {
        let ships = state.players[own].ships.len() < 2;
        if state.usual(shipyard).ships != ships {
            let at = state.pos(shipyard);
            let _ = state.command(player, &Command::ShipyardMode { at, ships });
        }
    }
    for (number, ship) in state.players[own].ships.clone().into_iter().enumerate() {
        if state.ship(ship).state != ShipState::ExpeditionWaiting {
            continue;
        }
        let further = ShipDir::ALL.into_iter().find(|&dir| state.next_harbor_place(ship, dir).is_some());
        let order = match further {
            _ if state.can_settle(ship) => ShipOrder::Settle,
            Some(dir) => ShipOrder::Sail(dir),
            None => ShipOrder::Cancel,
        };
        state.command(player, &Command::Ship { ship: number as u32, order }).unwrap();
    }
    if let Some(&harbor) = state.players[own].harbors.first()
        && !state.players[own].ships.is_empty()
        && state.now() % 5000 == 0
        && !state.colonies_from(harbor).is_empty()
    {
        let _ = state.command(player, &Command::Expedition { harbor: state.pos(harbor), start: true });
    }
    fortify(state, player);
    // The building where the odds are best.
    let targets = state.attack_targets(&mut Finder::default(), player).into_iter();
    let best = targets.filter(|t| t.by_sea.soldiers >= 3).max_by_key(|t| {
        (i64::from(t.by_sea.strength) - i64::from(t.inside.strength), t.building)
    });
    if let Some(target) = best {
        state.command(player, &Command::SeaAttack { at: target.at, soldiers: 5, strong: true }).unwrap();
    }
}

/// Soldiers near the harbours, who can go aboard there. In a colony they come by ship.
fn fortify(state: &mut State, player: u8) {
    const TYPE: BuildingType = BuildingType::Watchtower;
    if state.count_buildings(player, TYPE).1 > 0 {
        return;
    }
    for harbor in state.players[usize::from(player)].harbors.clone() {
        let at = state.pos(harbor);
        if state.has_near(player, TYPE, at, 9) {
            continue;
        }
        for place in state.places_for(player, TYPE, at, 8) {
            if state.command(player, &Command::Build { building: TYPE, at: place }).is_ok() {
                let flag = state.world.next(place, Dir::SE);
                let end = state.flag_at(state.world.next(at, Dir::SE)).expect("the harbour's flag");
                let mut finder = Finder::default();
                let route = state.route_with_flags(&mut finder, flag, state.pos(end), 30);
                let road = route.map(|route| Command::BuildRoad { from: flag, route, boats: false });
                if road.is_some_and(|road| state.command(player, &road).is_ok()) {
                    return;
                }
                state.command(player, &Command::DestroyFlag { at: flag }).unwrap();
            }
        }
    }
}

/// The allies help each other out with what the other one has less of.
fn trade(state: &mut State) {
    for (from, to) in [(0, 1), (1, 0)] {
        let Some(hq) = state.players[to].hq else { continue };
        for good in [Good::Boards, Good::Stones, Good::Coal, Good::Bread, Good::Coins] {
            let has = [from, to].map(|player| state.goods_in_warehouses(player as u8, good));
            if has[0] > has[1] + 10 {
                // Nobody may be free to go.
                let _ = state.command(from as u8, &Command::Trade { to: hq, item: Item::Good(good), count: 5 });
            }
        }
    }
}

#[derive(Debug, Default, PartialEq)]
struct Story {
    hashes: Vec<u64>,
    goods: Vec<BTreeSet<String>>,
    finished: usize,
    destroyed: usize,
    fights: usize,
    captured: usize,
    /// Soldiers who went ashore.
    landed: usize,
    ships: usize,
    colonies: usize,
    caravans: usize,
}

fn play(frames: u32, reload: Option<u32>) -> Story {
    let mut state = begin();
    let mut economies = [0, 1, 2, 3].map(Economy::new);
    let invasions = [Invasion { player: 0, enemy: 2 }, Invasion { player: 2, enemy: 0 }];
    let mut story = Story { goods: vec![BTreeSet::new(); 4], ..Story::default() };
    let (mut fights, mut landed) = (BTreeSet::new(), BTreeSet::new());
    for frame in 1..=frames {
        state.step();
        for note in state.take_notes() {
            match note {
                Note::Produced { player, good, .. } => {
                    story.goods[usize::from(player)].insert(format!("{:?}", good.counted()));
                }
                Note::BuildingFinished { .. } => story.finished += 1,
                Note::BuildingDestroyed { .. } => story.destroyed += 1,
                Note::ShipBuilt { .. } => story.ships += 1,
                Note::ColonyFounded { .. } => story.colonies += 1,
                Note::Message { message: Message::Captured(_), .. } => story.captured += 1,
                Note::Message { message: Message::Caravan { .. }, .. } => story.caravans += 1,
                _ => {}
            }
        }
        if frame % 200 == 0 {
            for economy in &mut economies {
                economy.go_on(&mut state);
            }
            for player in SAILORS {
                sail(&mut state, player);
            }
            if frame % 2000 == 0 {
                trade(&mut state);
            }
            if frame > 12_000 {
                for invasion in invasions {
                    invasion.go_on(&mut state);
                }
            }
            let faults = state.check();
            assert!(faults.is_empty(), "frame {frame}:\n{}", faults.join("\n"));
        }
        if frame % 10 == 0 {
            fights.extend(state.objects().filter(|(_, o)| matches!(o.kind, Kind::Fight(_))).map(|(id, _)| id));
            let by_ship = |id| state.mission(id).is_some_and(|m| matches!(&m.task, Task::Attack(a) if a.ship.is_some()));
            landed.extend(state.objects().map(|(id, _)| id).filter(|&id| by_ship(id)));
        }
        if frame % 2500 == 0 {
            story.hashes.push(state.hash());
        }
        if reload.is_some_and(|n| frame % n == 0) {
            state = State::load(&state.save().unwrap()).unwrap();
        }
    }
    (story.fights, story.landed) = (fights.len(), landed.len());
    story
}

/// Twice the same, and once saved and loaded every now and then.
#[test]
fn a_match_with_everything() {
    let frames = std::env::var("WUSEL_S2_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(60_000);
    let [first, second, reloaded] = std::thread::scope(|scope| {
        [None, None, Some(1777)].map(|n| scope.spawn(move || play(frames, n))).map(|run| run.join().unwrap())
    });
    println!("{first:?}");
    assert_eq!(first, second, "two runs");
    assert_eq!(first, reloaded, "saved and loaded on the way");
    for good in ["Boards", "Stones", "Bread", "Coal", "Iron", "Coins", "Sword"] {
        assert!(first.goods.iter().any(|goods| goods.contains(good)), "nobody has made {good}");
    }
    assert!(first.finished > 80 && first.fights >= 10 && first.captured >= 1, "{first:?}");
    assert!(first.ships >= 2 && first.colonies >= 1 && first.landed >= 3 && first.caravans >= 1, "{first:?}");
}
