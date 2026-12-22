// SPDX-License-Identifier: GPL-3.0-or-later

//! Players who order whatever comes to their mind, sensible or not. The state has to stay
//! consistent, and a game saved on the way has to go on like the one it was saved from.

use wusel_s2::State;
use wusel_s2::animals::Species;
use wusel_s2::buildings::warehouse::{Item, Orders};
use wusel_s2::commands::{Command, ShipOrder, TempleMode};
use wusel_s2::data::{
    BUILDINGS, BuildingType, DISTRIBUTION, GOODS, Good, JOBS, Job, MILITARY_SCALE, Nation, Quality, TOOLS, TRANSPORT_GROUPS,
};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Ground, LEVEL, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::object::Kind;
use wusel_s2::notes::{Message, Note};
use wusel_s2::opening::{build_near_headquarters, connect};
use wusel_s2::pacts::PactKind;
use wusel_s2::path::Finder;
use wusel_s2::rng::Rng;
use wusel_s2::settings::{
    CatapultLimit, DefenderSetting, DemolitionBan, Exploration, MineBehavior, MineFallback, OnCapture, Options,
    PlayerSetup, RankStrength, Settings, StartWares, Water,
};

const SIZE: Size = Size { w: 64, h: 64 };
const PLAYERS: [Pt; 3] = [Pt { x: 12, y: 14 }, Pt { x: 32, y: 22 }, Pt { x: 50, y: 50 }];

/// Hills, mountains and lakes, all by chance. Each headquarters has a small mountain nearby,
/// and there is something under most nodes.
fn land(dice: &mut Rng) -> S2Ground {
    let mut land = S2Ground::flat(SIZE, Surface::MEADOW);
    for surface in [Surface::WATER, Surface::MOUNTAIN, Surface::WATER, Surface::DESERT] {
        let center = SIZE.point(dice.rand(SIZE.count() as u32) as usize);
        let radius = 2 + dice.rand(5);
        if PLAYERS.iter().any(|&hq| SIZE.distance(hq, center) < radius + 4) {
            continue;
        }
        for p in SIZE.around(center, radius) {
            land.set_around(p, surface);
        }
    }
    for hq in PLAYERS {
        let center = SIZE.wrap(i32::from(hq.x) + 6, i32::from(hq.y) + dice.rand(5) as i32 - 2);
        land.set_around(center, Surface::MOUNTAIN);
        for p in SIZE.around(center, 2) {
            land.set_around(p, Surface::MOUNTAIN);
        }
    }
    const KINDS: [ResourceKind; 6] = [
        ResourceKind::Iron,
        ResourceKind::Gold,
        ResourceKind::Coal,
        ResourceKind::Granite,
        ResourceKind::Water,
        ResourceKind::Fish,
    ];
    for p in SIZE.points() {
        let kind = KINDS[dice.rand(6) as usize];
        land.set_resource(p, Resource::new(kind, dice.rand(4) as u8));
    }
    for _ in 0..40 {
        let top = SIZE.point(dice.rand(SIZE.count() as u32) as usize);
        if PLAYERS.iter().all(|&hq| SIZE.distance(hq, top) > 4) {
            land.set_height(top, LEVEL + 1 + dice.rand(3) as u8);
        }
    }
    land
}

fn on_capture(dice: &mut Rng) -> OnCapture {
    [OnCapture::Keep, OnCapture::Enable, OnCapture::Disable][dice.rand(3) as usize]
}

fn options(dice: &mut Rng) -> Options {
    Options {
        refund_quarters: dice.rand(5) as u8,
        refund_in_emergency: dice.rand(2) == 0,
        water: [Water::Inexhaustible, Water::Exhaustible, Water::Everywhere][dice.rand(3) as usize],
        endless_fish: dice.rand(2) == 0,
        mines: std::array::from_fn(|_| {
            [
                MineBehavior::Default,
                MineBehavior::SlowExhaustion,
                MineBehavior::Inexhaustible,
                MineBehavior::WorksEverywhere,
            ][dice.rand(4) as usize]
        }),
        mine_fallback: [
            MineFallback::Nothing,
            MineFallback::Granite25,
            MineFallback::Granite50,
            MineFallback::Granite100,
            MineFallback::LowerGrade,
        ][dice.rand(5) as usize],
        idle_metalworks: dice.rand(2) == 0,
        half_cost_weapons: dice.rand(2) == 0,
        demolish_exhausted: dice.rand(3) == 0,
        foresters_avoid_farms: dice.rand(2) == 0,
        foresters_avoid_harbors: dice.rand(2) == 0,
        forester_radius: [6, 4, 10][dice.rand(3) as usize],
        woodcutter_radius: [6, 4, 10][dice.rand(3) as usize],
        stonemason_radius: [8, 4, 12][dice.rand(3) as usize],
        trees_per_animal: [20, 5][dice.rand(2) as usize],
        sign_durability: [1, 10][dice.rand(2) as usize],
        manual_donkey_roads: dice.rand(2) == 0,
        tool_ordering: dice.rand(2) == 0,
        custom_build_order: dice.rand(2) == 0,
        charburner: dice.rand(2) == 0,
        wine: dice.rand(2) == 0,
        leather: dice.rand(2) == 0,
        auto_flags: dice.rand(2) == 0,
        waterway_length: [0, 3, 5][dice.rand(3) as usize],
        burn_percent: [5, 100, 200][dice.rand(3) as usize],
        catapults: [CatapultLimit::None, CatapultLimit::Proportional, CatapultLimit::AtMost(3)][dice.rand(3) as usize],
        max_rank: [4, 4, 2, 0][dice.rand(4) as usize],
        rank_strength: [RankStrength::Maximum, RankStrength::Medium, RankStrength::Minimum][dice.rand(3) as usize],
        defenders: [DefenderSetting::Free, DefenderSetting::Fixed, DefenderSetting::LimitsReoccupation]
            [dice.rand(3) as usize],
        demolition_ban: [DemolitionBan::Off, DemolitionBan::UnderAttack, DemolitionBan::NearBorder]
            [dice.rand(3) as usize],
        coins_on_capture: on_capture(dice),
        armor_on_capture: on_capture(dice),
        no_coins_at_first: dice.rand(4) == 0,
        no_armor_at_first: dice.rand(4) == 0,
        no_allied_push: dice.rand(2) == 0,
        battlefield_promotion: dice.rand(2) == 0,
        border_must_be_reachable: dice.rand(2) == 0,
        train_single_soldier: dice.rand(2) == 0,
        stranded_search_halves: [1, 2, 4, 8][dice.rand(4) as usize],
        ..Options::default()
    }
}

struct Player {
    number: u8,
    dice: Rng,
    /// Builds towards the others and attacks whenever it can.
    warlike: bool,
}

impl Player {
    fn one<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.dice.rand(from.len() as u32) as usize]
    }

    fn often(&mut self, percent: u32) -> bool {
        self.dice.rand(100) < percent
    }

    /// Mostly around the own headquarters, sometimes anywhere, seldom off the map.
    fn place(&mut self) -> Pt {
        match self.dice.rand(50) {
            0 => Pt::new(60 + self.dice.rand(9) as u16, 60 + self.dice.rand(9) as u16),
            1..5 => SIZE.point(self.dice.rand(SIZE.count() as u32) as usize),
            _ => {
                let near: Vec<Pt> = SIZE.around(PLAYERS[usize::from(self.number)], 11).collect();
                self.one(&near)
            }
        }
    }

    /// Something of the own things on the map.
    fn thing(&mut self, state: &State, what: impl Fn(&Kind) -> bool) -> Pt {
        let all: Vec<Pt> = state.objects().filter(|(_, o)| what(&o.kind)).map(|(_, o)| o.pos).collect();
        if all.is_empty() || self.often(5) { self.place() } else { self.one(&all) }
    }

    fn flag(&mut self, state: &State) -> Pt {
        let number = self.number;
        self.thing(state, |k| matches!(k, Kind::Flag(f) if f.node.player == number))
    }

    fn building(&mut self, state: &State) -> Pt {
        let number = self.number;
        self.thing(state, |k| matches!(k, Kind::Building(b) if b.node.player == number))
    }

    /// The place closest to somebody else's land of a few on the own land.
    fn outpost(&mut self, state: &State) -> Pt {
        let own = u8::from(self.number) + 1;
        let own: Vec<Pt> = SIZE.points().filter(|&p| state.world.owner(p) == own).collect();
        if own.is_empty() {
            return self.place();
        }
        let enemies = PLAYERS.into_iter().enumerate().filter(|&(i, _)| i != usize::from(self.number));
        let enemies: Vec<Pt> = enemies.map(|(_, hq)| hq).collect();
        let tries: Vec<Pt> = (0..12).map(|_| self.one(&own)).collect();
        let good = tries.iter().filter(|&&p| state.quality(p, self.number) >= Quality::Hut);
        let best = good.min_by_key(|&&p| enemies.iter().map(|&hq| SIZE.distance(p, hq)).min());
        *best.unwrap_or(&tries[0])
    }

    /// Mostly something that can be attacked, with as many soldiers as there are, or fewer.
    fn attack(&mut self, state: &State) -> Command {
        let number = self.number;
        let at = self.thing(state, |k| {
            matches!(k, Kind::Building(b) if b.node.player != number && (b.typ.is_military() || b.typ.is_warehouse()))
        });
        let can = if SIZE.contains(at) { state.attackers_for(&mut Finder::default(), number, at) } else { 0 };
        let soldiers = if self.often(60) { can } else { self.dice.rand(20) };
        Command::Attack { at, soldiers, strong: self.often(50) }
    }

    fn route(&mut self, state: &mut State, from: Pt, boats: bool) -> Vec<Dir> {
        if self.often(80) {
            let to = if self.often(60) { self.flag(state) } else { self.place() };
            if SIZE.contains(to) && SIZE.contains(from) && from != to
                && let Some(route) = state.way_for_road(from, to, boats, 40)
            {
                return route;
            }
        }
        (0..self.dice.rand(7)).map(|_| Dir::from_index(self.dice.rand(6))).collect()
    }

    fn orders(&mut self) -> Orders {
        Orders { stop: self.often(30), send: self.often(30), collect: self.often(20) }
    }

    fn item(&mut self) -> Item {
        if self.often(50) { Item::Good(self.one(&Good::ALL)) } else { Item::Job(self.one(&Job::ALL)) }
    }

    fn settings(&mut self, state: &State) -> Command {
        match self.dice.rand(12) {
            0 => Command::Distribution { shares: DISTRIBUTION.iter().map(|_| self.dice.rand(12) as u8).collect() },
            1 => {
                let mut order = state.players[usize::from(self.number)].build_order.clone();
                self.dice.shuffle(&mut order);
                if self.often(10) {
                    order.pop();
                }
                Command::BuildOrder { custom: self.often(50), order }
            }
            2 => {
                let mut places = [0; TRANSPORT_GROUPS];
                places.fill_with(|| self.dice.rand(TRANSPORT_GROUPS as u32) as u8);
                Command::Transport { places }
            }
            3 => {
                let (mut priorities, mut orders) = ([0; TOOLS], [0; TOOLS]);
                priorities.fill_with(|| self.dice.rand(11) as u8);
                orders.fill_with(|| self.dice.rand(256) as u8 as i8);
                Command::Tools { priorities, orders }
            }
            4 => Command::Production { at: self.building(state), on: self.often(50) },
            5 | 6 => Command::Inventory { at: self.building(state), item: self.item(), orders: self.orders() },
            7 => Command::AllGoods { at: self.building(state), orders: (0..GOODS).map(|_| self.orders()).collect() },
            8 => Command::AllPeople { at: self.building(state), orders: (0..JOBS).map(|_| self.orders()).collect() },
            9 => Command::Reserve {
                at: self.building(state),
                rank: self.dice.rand(6) as u8,
                count: self.one(&[0, 1, 7, 100, u32::MAX]),
            },
            10 => {
                let mut values = [0; MILITARY_SCALE.len()];
                values.fill_with(|| self.dice.rand(256) as u8);
                Command::Military { values }
            }
            _ => {
                let kind = self.one(&PactKind::ALL);
                let other = self.dice.rand(4) as u8;
                match self.dice.rand(3) {
                    0 => Command::OfferPact { to: other, kind, frames: self.one(&[None, Some(500), Some(u32::MAX)]) },
                    1 => Command::AcceptPact { by: other, kind, id: state.now().saturating_sub(self.dice.rand(30)) },
                    _ => Command::CancelPact { with: other, kind },
                }
            }
        }
    }

    /// The rest; some of it is for parts of the game which are still to come.
    fn other(&mut self, state: &State) -> Command {
        let at = self.building(state);
        match self.dice.rand(10) {
            0 => Command::ShipyardMode { at, ships: self.often(50) },
            1 => {
                let mode =
                    self.one(&[TempleMode::Random, TempleMode::IronOre, TempleMode::Coal, TempleMode::Stones]);
                Command::TempleMode { at, mode }
            }
            2 => self.attack(state),
            3 => Command::TroopLimit { at, rank: self.dice.rand(6) as u8, count: self.dice.rand(12) },
            4 => Command::CoinsAllowed { at, on: self.often(50) },
            5 => Command::Expedition { harbor: at, start: true },
            6 => Command::Ship { ship: self.dice.rand(3), order: ShipOrder::Settle },
            7 => Command::Trade { to: self.place(), item: self.item(), count: self.dice.rand(200) },
            8 => Command::ArmorAllowed { at, on: self.often(50) },
            _ => Command::ShowAllies { at: self.place() },
        }
    }

    fn order(&mut self, state: &mut State) -> Command {
        if self.warlike {
            const STRONGHOLDS: [BuildingType; 5] = [
                BuildingType::Barracks,
                BuildingType::Guardhouse,
                BuildingType::Watchtower,
                BuildingType::Fortress,
                BuildingType::Catapult,
            ];
            // Strongholds first, and later not only nonsense either, or nobody would ever have
            // soldiers near the others.
            let opening = state.now() < 4000;
            match self.dice.rand(100) {
                0..15 => return Command::Build { building: self.one(&STRONGHOLDS), at: self.outpost(state) },
                15..60 if !opening => return self.attack(state),
                60..75 if !opening => {
                    let at = self.building(state);
                    return match self.dice.rand(3) {
                        0 => Command::TroopLimit { at, rank: self.dice.rand(5) as u8, count: self.dice.rand(10) },
                        1 => Command::CoinsAllowed { at, on: self.often(70) },
                        _ => Command::ArmorAllowed { at, on: self.often(70) },
                    };
                }
                _ if opening => return Command::ShowAllies { at: self.place() },
                _ => {}
            }
        }
        match self.dice.rand(1000) {
            0..60 => Command::SetFlag { at: self.place() },
            60..90 => Command::DestroyFlag { at: self.flag(state) },
            90..400 => {
                let (from, boats) = (self.flag(state), self.often(10));
                Command::BuildRoad { from, route: self.route(state, from, boats), boats }
            }
            400..470 => Command::DestroyRoad { flag: self.flag(state), dir: Dir::from_index(self.dice.rand(6)) },
            470..500 => Command::UpgradeRoad { flag: self.flag(state), dir: Dir::from_index(self.dice.rand(6)) },
            500..700 => Command::Build { building: self.one(&BuildingType::ALL), at: self.place() },
            700..740 => {
                let number = self.number;
                let site = self.often(50);
                let at = self.thing(state, |k| match k {
                    Kind::Building(b) => !site && b.node.player == number,
                    Kind::Site(s) => site && s.node.player == number,
                    _ => false,
                });
                // The headquarters goes seldom, or the game would be over soon.
                let hq = state.players[usize::from(self.number)].hq;
                if hq == Some(at) && !self.often(3) { self.settings(state) } else { Command::DestroyBuilding { at } }
            }
            740..780 => Command::CallSpecialist {
                flag: self.flag(state),
                job: self.one(&[Job::Geologist, Job::Scout, Job::Miller]),
            },
            780..950 => self.settings(state),
            950..998 => self.other(state),
            998 if self.often(20) => Command::Surrender,
            999 if self.often(20) => Command::DestroyAll,
            _ => self.settings(state),
        }
    }
}

#[track_caller]
fn sound(state: &State, seed: u64, last: &[(u32, u8, Command)]) {
    let faults = state.check();
    let from = last.len().saturating_sub(8);
    assert!(faults.is_empty(), "seed {seed}, frame {}: {faults:#?}\nafter {:#?}", state.now(), &last[from..]);
}

/// Collects the different things people are seen doing.
fn watch(state: &State, seen: &mut Vec<String>) {
    for (id, object) in state.objects() {
        if let Kind::Figure(_) = object.kind
            && let Some(doing) = state.figure_look(id).and_then(|look| look.doing)
        {
            let act = format!("{:?}", doing.act);
            if !seen.contains(&act) {
                seen.push(act);
            }
        }
        if let Kind::Building(_) = object.kind {
            assert!(state.building_look(id).is_some());
        }
    }
}

/// What happened in the wars of several matches.
#[derive(Debug, Default)]
struct War {
    attacks: u32,
    fights: u32,
    captured: u32,
    destroyed: u32,
    shots: u32,
    defeated: u32,
}

/// One match; answers with the number of orders that were carried out. Every other match is
/// one with many soldiers and players who want to use them.
fn play(seed: u64, frames: u32, seen: &mut Vec<String>, war: &mut War) -> u32 {
    let warlike = seed % 8 >= 4;
    let frames = if warlike { frames * 3 } else { frames };
    let mut dice = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let nations = [Nation::Romans, Nation::Vikings, Nation::Japanese];
    let settings = Settings {
        seed,
        options: options(&mut dice),
        start_wares: [StartWares::VeryLow, StartWares::Normal, StartWares::Alot][dice.rand(3) as usize],
        exploration: [Exploration::FogOfWar, Exploration::Classic, Exploration::Disabled][dice.rand(3) as usize],
        shared_view: dice.rand(2) == 0,
        ..Settings::default()
    };
    let mut state = State::new(Land::S2(land(&mut dice)), &nations.map(PlayerSetup::human), settings).unwrap();
    state.start(&PLAYERS.map(Some)).unwrap();
    for _ in 0..60 {
        let p = SIZE.point(dice.rand(SIZE.count() as u32) as usize);
        if state.world.object(p).is_none() && !state.world.is_water(p) {
            state.plant_tree(p, dice.rand(9) as u8, dice.rand(4) as u8);
            state.spawn_animal(p, [Species::Deer, Species::Sheep, Species::Duck][dice.rand(3) as usize]);
        }
    }
    let mut players = [0, 1, 2].map(|number| Player {
        number,
        dice: Rng::new(seed * 7 + u64::from(number) + 1),
        warlike,
    });
    for number in 0..3 {
        // Something of everything, other things in every match.
        for _ in 0..8 {
            build_near_headquarters(&mut state, number, BuildingType::ALL[dice.rand(BUILDINGS as u32) as usize]);
        }
    }
    if warlike {
        for number in 0..3 {
            let hq = state.building_at(state.players[number].hq.unwrap()).unwrap();
            let goods = [Good::Boards, Good::Stones, Good::Coins, Good::Armor, Good::Beer, Good::Sword, Good::ShieldRomans];
            let ranks = [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];
            let mut some = |most| dice.rand(most);
            state.add_to_stock(hq, &goods.map(|good| (good, some(90))), &ranks.map(|job| (job, some(20))));
            state.add_to_stock(hq, &[(Good::Boards, 60), (Good::Stones, 60)], &[(Job::Builder, 6), (Job::Private, 15)]);
        }
    }
    let mut last = Vec::new();
    let (mut done, mut refused) = (0, 0);
    // A second game, loaded from the first now and then, gets the same orders.
    let mut twin = state.clone();
    let mut fights = Vec::new();
    for frame in 0..frames {
        for player in &mut players {
            if player.often(4) {
                let command = player.order(&mut state);
                let answer = state.command(player.number, &command);
                assert_eq!(answer, twin.command(player.number, &command), "{command:?}");
                *if answer.is_ok() { &mut done } else { &mut refused } += 1;
                if let (true, true, &Command::Build { at, .. }) = (player.warlike, answer.is_ok(), &command) {
                    let flag = SIZE.neighbour(at, Dir::SE);
                    let reached = connect(&mut state, player.number, flag);
                    assert_eq!(reached, connect(&mut twin, player.number, flag));
                }
                if let (true, Command::Attack { .. }) = (answer.is_ok(), &command) {
                    war.attacks += 1;
                }
                last.push((frame, player.number, command));
                sound(&state, seed, &last);
            }
        }
        state.step();
        twin.step();
        for note in state.take_notes() {
            match note {
                Note::Message { message: Message::Captured(_), .. } => war.captured += 1,
                Note::Message { message: Message::Destroyed(_), .. } => war.destroyed += 1,
                Note::Message { message: Message::CatapultFires, .. } => war.shots += 1,
                Note::Defeated { .. } => war.defeated += 1,
                _ => {}
            }
        }
        for (id, _) in state.objects().filter(|(_, o)| matches!(o.kind, Kind::Fight(_))) {
            if !fights.contains(&id) {
                fights.push(id);
            }
        }
        if frame % 20 == 0 {
            watch(&state, seen);
            sound(&state, seed, &last);
        }
        if frame % 500 == 499 {
            assert_eq!(state.hash(), twin.hash(), "seed {seed}, frame {frame}");
            twin = State::load(&state.save().unwrap()).unwrap();
        }
    }
    war.fights += fights.len() as u32;
    println!("seed {seed}: {done} orders carried out, {refused} refused, {} objects", state.objects().count());
    done
}

fn number(name: &str, usual: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual)
}

/// More and longer matches with `WUSEL_S2_SEEDS=1000 WUSEL_S2_FRAMES=20000`; each of the four
/// tests takes a quarter.
fn plays(part: u64) {
    let (first, seeds) = (number("WUSEL_S2_FIRST", 1), number("WUSEL_S2_SEEDS", 16));
    let frames = number("WUSEL_S2_FRAMES", 6000) as u32;
    let (mut done, mut seen, mut war) = (Vec::new(), Vec::new(), War::default());
    for seed in (first..first + seeds).filter(|s| s % 4 == part) {
        done.push(play(seed, frames, &mut seen, &mut war));
    }
    println!("seen: {}", seen.join(", "));
    println!("{war:?}");
    assert!(seen.len() >= 5, "hardly anybody works: {seen:?}");
    // Some give up early, but not all of them.
    let enough = done.iter().filter(|&&n| n > frames / 100).count();
    assert!(war.attacks > 0 && war.fights > 0, "nobody fights: {war:?}");
    assert!(enough * 2 >= done.len(), "hardly anything happens: {done:?}");
}

#[test]
fn random_orders_1() {
    plays(0);
}

#[test]
fn random_orders_2() {
    plays(1);
}

#[test]
fn random_orders_3() {
    plays(2);
}

#[test]
fn random_orders_4() {
    plays(3);
}
