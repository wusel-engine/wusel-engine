//! A made-up game, so that every window can be shown and tested without a
//! simulation.

use crate::{game::*, item::Act, look::Pic};
use std::sync::Arc;
use wusel_formats_s2::{Image, content::io, map::Resource};

/// Points of the demo map with something to see.
pub mod place {
    use super::Point;

    const fn at(x: u16, y: u16) -> Point {
        Point { x, y }
    }

    pub const HEADQUARTERS: Point = at(30, 30);
    pub const STOREHOUSE: Point = at(40, 30);
    pub const HARBOR: Point = at(50, 30);
    pub const BAKERY: Point = at(30, 40);
    pub const MINE: Point = at(40, 40);
    pub const SHIPYARD: Point = at(50, 40);
    pub const EMPTY_MILL: Point = at(60, 40);
    pub const LOOKOUT: Point = at(70, 40);
    pub const CATAPULT: Point = at(80, 40);
    pub const FORESTER: Point = at(90, 40);
    pub const ARMORY: Point = at(100, 40);
    pub const GUARDHOUSE: Point = at(30, 50);
    pub const FORTRESS: Point = at(40, 50);
    pub const SITE: Point = at(50, 50);
    /// Free ground for a hut, house, castle, mine, harbour.
    pub const HUT: Point = at(30, 60);
    pub const HOUSE: Point = at(40, 60);
    pub const CASTLE: Point = at(50, 60);
    pub const MINE_SITE: Point = at(60, 60);
    pub const HARBOR_SITE: Point = at(70, 60);
    pub const FLAG: Point = at(30, 70);
    pub const WATER_FLAG: Point = at(40, 70);
    pub const HOME_FLAG: Point = at(50, 70);
    pub const ROAD: Point = at(60, 70);
    pub const FREE: Point = at(70, 70);
    pub const ENEMY: Point = at(30, 80);
    pub const STRONG_ENEMY: Point = at(40, 80);
    /// Open water.
    pub const SEA: Point = at(72, 90);
    /// Only with addons.
    pub const TEMPLE: Point = at(50, 80);
    pub const VINEYARD: Point = at(60, 80);
    pub const ALLY: Point = at(70, 80);
}

#[derive(Clone)]
pub struct Demo {
    pub nation: Nation,
    pub settings: Settings,
    pub messages: Vec<Message>,
    pub ships: Vec<Ship>,
    pub players: Vec<Player>,
    pub sound: Sound,
    pub saves: Vec<Save>,
    pub center: Point,
    pub rules: Rules,
    pub build_order: BuildOrder,
    pub goal: Vec<String>,
    pub asked: Option<Asked>,
    pub lesson: Option<Lesson>,
    /// What a match has that is not The Settlers II's.
    pub kinds: Option<Arc<Kinds>>,
    outline: Arc<Image>,
}

const WIDTH: u16 = 128;
const HEIGHT: u16 = 128;

/// A small hash, for values that look arbitrary but are always the same.
fn mix(a: u32, b: u32) -> u32 {
    let x = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    let x = (x ^ x >> 15).wrapping_mul(0x2C1B_3C6D);
    x ^ x >> 13
}

impl Default for Demo {
    fn default() -> Self {
        Self::new()
    }
}

fn default_settings() -> Settings {
    let share = |good, to, value| Share { good, to, value };
    Settings {
        distribution: vec![
            share(Good::Fish, Building::GraniteMine, 3),
            share(Good::Fish, Building::CoalMine, 5),
            share(Good::Fish, Building::IronMine, 7),
            share(Good::Fish, Building::GoldMine, 10),
            share(Good::Grain, Building::Mill, 5),
            share(Good::Grain, Building::PigFarm, 3),
            share(Good::Grain, Building::DonkeyBreeding, 2),
            share(Good::Grain, Building::Brewery, 3),
            share(Good::Iron, Building::Armory, 8),
            share(Good::Iron, Building::Metalworks, 4),
            share(Good::Coal, Building::Armory, 8),
            share(Good::Coal, Building::IronSmelter, 7),
            share(Good::Coal, Building::Mint, 10),
            share(Good::Boards, Building::Headquarters, 10),
            share(Good::Boards, Building::Metalworks, 4),
            share(Good::Boards, Building::Shipyard, 2),
            share(Good::Water, Building::Bakery, 6),
            share(Good::Water, Building::Brewery, 3),
            share(Good::Water, Building::PigFarm, 2),
            share(Good::Water, Building::DonkeyBreeding, 2),
        ],
        transport: Cargo::ALL.to_vec(),
        tools: [4, 6, 2, 1, 7, 3, 5, 5, 6, 4, 4, 1],
        tool_orders: [0; 12],
        military: [10, 1, 4, 4, 1, 2, 9, 10],
    }
}

impl Demo {
    pub fn new() -> Self {
        let player = |name: &str, color, nation, portrait, computer, ally| Player {
            name: name.into(),
            color,
            nation,
            portrait,
            computer,
            ally,
            alive: true,
            ping: (!computer).then_some(23),
            alliance: Treaty::None,
            peace: Treaty::None,
        };
        let mut players = vec![
            player("Octavianus", [0x10, 0x64, 0xD8], Nation::Romans, 12, false, false),
            player("Mnga Tscha", [0xF7, 0xF7, 0x00], Nation::Africans, 6, true, true),
            player("Yamauchi", [0xE0, 0x20, 0x10], Nation::Japanese, 3, true, true),
            player("Erik", [0x30, 0xC0, 0x30], Nation::Vikings, 10, true, false),
        ];
        players[1].alliance = Treaty::Valid(None);
        players[2].peace = Treaty::Valid(Some(1234));
        players[3].alliance = Treaty::Offered;
        let news = |id: u32, kind, news, at| Message { id, kind, time: 600 + id * 431, news, at };
        let messages = vec![
            news(1, MessageKind::Military, News::Occupied(Building::Guardhouse), Some(place::GUARDHOUSE)),
            news(2, MessageKind::Geologist, News::Found(Some(Resource::Coal)), Some(place::MINE_SITE)),
            news(3, MessageKind::Economy, News::MineExhausted(Building::GraniteMine), Some(place::MINE)),
            news(4, MessageKind::Economy, News::StoreReady(Building::Storehouse), Some(place::STOREHOUSE)),
            news(5, MessageKind::Economy, News::ShipReady, Some(place::HARBOR)),
            news(6, MessageKind::Other, News::NotSaved(1), None),
            news(7, MessageKind::Other, News::Offer { from: 3, alliance: true }, None),
            news(8, MessageKind::Military, News::Attacked, Some(place::GUARDHOUSE)),
        ];
        let ship = |name: &str, cargo, target, expedition| Ship {
            name: name.into(),
            at: place::HARBOR,
            cargo,
            target,
            expedition,
        };
        let ships = vec![
            ship(
                "Concordia",
                vec![(Kept::Good(Good::Boards), 4), (Kept::Good(Good::Stones), 6), (Kept::Job(Job::Builder), 1)],
                None,
                Some(Expedition { ways: [true, true, false, true, true, true], can_land: true }),
            ),
            ship("Minerva", vec![(Kept::Good(Good::Fish), 9), (Kept::Job(Job::Private), 14)], Some(place::HARBOR), None),
            ship("Fortuna", Vec::new(), None, None),
        ];
        let save = |name: &str, map: &str, date: &str, time| Save {
            name: name.into(),
            map: map.into(),
            date: date.into(),
            time,
        };
        Self {
            nation: Nation::Romans,
            settings: default_settings(),
            messages,
            ships,
            players,
            sound: Sound { effects: true, effect_volume: 70, music: true, music_volume: 40 },
            saves: (0..18)
                .map(|i| {
                    let date = format!("{:02}.11.2026 - 20:{:02}", 28 - i, 59 - i);
                    save(&format!("Game {}", 18 - i), "The Green Island", &date, 9000 - 400 * i)
                })
                .collect(),
            center: place::HEADQUARTERS,
            rules: Rules::default(),
            build_order: BuildOrder::default(),
            goal: Vec::new(),
            asked: None,
            lesson: None,
            kinds: None,
            outline: Arc::new(outline()),
        }
    }

    /// Computer players until there are `count` players.
    pub fn crowd(&mut self, count: usize) {
        for n in self.players.len()..count {
            let like = self.players[n % 4].clone();
            self.players.push(Player { name: format!("Computer {n}"), color: wusel_players::color::color(n), computer: true, ..like });
        }
    }

    /// With everything the addons bring.
    pub fn with_addons() -> Self {
        let mut demo = Self::new();
        demo.rules = Rules {
            charburner: true,
            wine: true,
            leather: true,
            donkey_roads: true,
            build_order: true,
            trade: true,
            economy: true,
            tries: true,
            fixed_defenders: false,
            troops: Troops::Ranks,
        };
        // The ship at the harbour is ready for its expedition.
        demo.messages[4].news = News::ExpeditionReady;
        let order: Vec<Building> = Building::every().filter(|b| *b != Building::Headquarters).collect();
        demo.build_order = BuildOrder { custom: true, usual: order.clone(), order };
        let more = [
            (Good::Fish, Building::Temple, 8),
            (Good::Grain, Building::Charburner, 3),
            (Good::Wood, Building::Charburner, 3),
            (Good::Wood, Building::Vineyard, 2),
            (Good::Wood, Building::Sawmill, 8),
            (Good::Boards, Building::Tannery, 1),
            (Good::Water, Building::Vineyard, 2),
            (Good::Ham, Building::Skinner, 3),
            (Good::Ham, Building::Slaughterhouse, 8),
        ];
        demo.settings.distribution.extend(more.map(|(good, to, value)| Share { good, to, value }));
        demo.goal = ["Livia: the hill 14:32", "Bjarne: the hill 09:05"].map(String::from).into();
        demo.ask(1);
        demo.learn(2);
        demo
    }

    /// A lesson with so many tasks done.
    pub fn learn(&mut self, done: usize) {
        let tasks = [
            "Build a woodcutter at the edge of the forest",
            "Connect him to the headquarters with a road",
            "Set another flag on the road, so that two carriers share it",
            "Wait until the woodcutter is finished",
            "Build a sawmill beside the headquarters and connect it, too",
        ]
        .map(String::from);
        let over = done >= tasks.len();
        self.lesson = Some(Lesson {
            id: done as u64,
            title: "Lesson 2: wood and roads".into(),
            done,
            text: "Between two flags walks one carrier, and he carries one thing at a time. With more flags there are more carriers on the same road, and the goods arrive sooner.".into(),
            at: (!over).then_some(place::FLAG),
            show: "Show me".into(),
            ways: if over { ["Next lesson", "Play again", "To the menu"].map(String::from).into() } else { Vec::new() },
            tasks: tasks.into(),
        });
    }

    /// With none of the buildings, goods and professions of The Settlers II, and more of them.
    pub fn foreign() -> Self {
        let houses = |all: std::ops::Range<u16>| all.map(Building::Other).collect::<Vec<_>>();
        let entry = |n: u16| Entry { pic: 173, name: format!("Adjust {n}"), page: Extra { kind: n, ..Extra::default() } };
        let kinds = Kinds {
            huts: houses(0..21),
            houses: houses(21..44),
            castles: houses(44..52),
            harbors: houses(52..53),
            mines: houses(53..62),
            buildings: houses(0..64),
            producers: houses(0..43),
            goods: (0..61).map(Good::Other).collect(),
            people: (0..47).map(|n| Kept::Job(Job::Other(n))).collect(),
            adjust: [entry(0), entry(1), entry(2), entry(3)],
        };
        Self { kinds: Some(Arc::new(kinds)), ..Self::new() }
    }

    /// A page with every sort of line, longer than any window.
    fn page(at: Point) -> Page {
        let order = |what, value| Act::Game(Action::Other(Order { kind: 1, at, what, value }));
        let press = |pic, on, act| Press { pic: Pic::Io(pic), name: "Do this".into(), on, act };
        let mut lines = vec![Line { name: "A headline that is far too long for a line of this window".into(), ..Line::default() }];
        for n in 0..27 {
            let good = Good::Other(n);
            lines.push(Line {
                pic: Some(Pic::good(good)),
                name: format!("Good number {n} with a long name"),
                words: if n % 2 == 0 { "3 of 8, wanted".into() } else { String::new() },
                tone: [Tone::Usual, Tone::Good, Tone::Middle, Tone::Bad][usize::from(n % 4)],
                count: (n % 3 != 0).then(|| {
                    let less = if n == 1 { Act::Nothing } else { order(u32::from(n), -1) };
                    (format!("{n}/{}", n + 40), less, order(u32::from(n), 1))
                }),
                presses: (0..n % 4).map(|i| press(196 + i, i == 1, if i == 2 { Act::Nothing } else { order(u32::from(i), 0) })).collect(),
                write: None,
            });
        }
        Page { title: "More".into(), lines }
    }

    /// A question of a window.
    fn question(at: Point) -> Page {
        let yes = Act::All(vec![Act::Close, Act::Game(Action::Other(Order { kind: 2, at, what: 0, value: 0 }))]);
        let press = |pic, name: &str, act| Press { pic: Pic::io(pic), name: name.into(), on: false, act };
        let lines = vec![
            Line { pic: Some(Pic::good(Good::Other(1))), name: "Take down".into(), ..Line::default() },
            Line { words: "Shall the building be taken down? A builder comes and saves a part of the material. This cannot be undone.".into(), ..Line::default() },
            Line { presses: vec![press(io::YES, "Yes", yes), press(io::NO, "No", Act::Close)], ..Line::default() },
        ];
        Page { title: "A house".into(), lines }
    }

    /// The match asks something.
    pub fn ask(&mut self, id: u64) {
        self.asked = Some(Asked {
            id,
            who: "Livia".into(),
            text: "The bridge is open. Shall the merchants of the north come into your land, or do the guards send them away?".into(),
            answers: ["Let them in", "Send them away", "Ask them for a toll of ten coins first"].map(String::from).into(),
            left: Some(83),
        });
    }

    /// Does what the player ordered as far as the windows show it.
    pub fn apply(&mut self, action: &Action) {
        match action {
            Action::Set(s, v) => match s {
                Setting::Share(good, to) => {
                    let shares = &mut self.settings.distribution;
                    shares.iter_mut().filter(|x| x.good == *good && x.to == *to).for_each(|x| x.value = *v);
                }
                Setting::Tool(n) => self.settings.tools[*n as usize % 12] = *v,
                Setting::ToolOrder(n) => self.settings.tool_orders[*n as usize % 12] = *v,
                Setting::Military(m) => self.settings.military[*m as usize] = *v,
                Setting::EffectVolume => self.sound.effect_volume = *v,
                Setting::MusicVolume => self.sound.music_volume = *v,
                Setting::Reserve(..) | Setting::Troops(..) => {}
            },
            Action::SetTransport(order) => self.settings.transport = order.clone(),
            Action::SetBuildOrder { custom, order } => {
                (self.build_order.custom, self.build_order.order) = (*custom, order.clone());
            }
            Action::DeleteMessage(id) => self.messages.retain(|m| m.id != *id),
            Action::ToggleEffects => self.sound.effects ^= true,
            Action::ToggleMusic => self.sound.music ^= true,
            Action::GoTo(p) => self.center = *p,
            _ => {}
        }
    }

    fn count(kept: Kept) -> u32 {
        let n = match kept {
            Kept::Good(g) => g.number(),
            Kept::Job(j) => 40 + j.number(),
            Kept::Donkey => 80,
        };
        match mix(n, 7) % 9 {
            0 | 1 => 0,
            2..=6 => mix(n, 9) % 60,
            _ => 100 + mix(n, 3) % 1500,
        }
    }

    fn garrison(&self, room: u8, ranks: &[u8], coins: u8, coin_room: u8) -> Inside {
        let armored = self.rules.leather;
        let soldier = |(i, &rank): (usize, &u8)| {
            let full_health = 3 + rank;
            Soldier { rank, health: full_health - i as u8 % 3, full_health, armor: armored && i % 2 == 0 }
        };
        let soldiers = ranks.iter().enumerate().map(soldier).collect();
        let armor = armored.then_some(Armor { stored: 1, room: coin_room, wanted: true });
        Inside::Soldiers(Garrison { soldiers, room, coins, coin_room, gold: true, armor, limits: [room; 5] })
    }
}

/// An island with some colours of land, water and mountains.
fn outline() -> Image {
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 / w as f32 - 0.5, y as f32 / h as f32 - 0.5);
            let wave = (x as f32 * 0.21).sin() + (y as f32 * 0.17).cos() + (x as f32 * 0.07 + y as f32 * 0.11).sin();
            let land = 0.42 + wave * 0.03 - (dx * dx + dy * dy).sqrt();
            let grain = mix(x, y) % 16;
            let c = match land {
                ..0.0 => [16, 40, 120 + grain],
                ..0.03 => [150 + grain, 130 + grain, 70],
                0.3.. => [96 + grain, 80 + grain, 64 + grain],
                _ => [40 + grain, 96 + grain * 2, 24],
            };
            rgba.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    Image { width: w, height: h, origin_x: 0, origin_y: 0, rgba }
}

fn curve(seed: u32, growth: u32, period: Period) -> Vec<u32> {
    let mut v = 3 + seed % 5;
    (0..STEPS as u32)
        .map(|i| {
            let step = mix(seed, i + 100 * period as u32) % (2 * growth + 3);
            v = (v + step).saturating_sub(growth / 2);
            if i < 6 { 0 } else { v }
        })
        .collect()
}

impl Game for Demo {
    fn nation(&self) -> Nation {
        self.nation
    }

    fn time(&self) -> u32 {
        7384
    }

    fn headquarters(&self) -> Option<Point> {
        Some(place::HEADQUARTERS)
    }

    fn rules(&self) -> Rules {
        self.rules
    }

    fn kinds(&self) -> Option<&Kinds> {
        self.kinds.as_deref()
    }

    fn extra(&self, page: Extra) -> Option<Page> {
        self.kinds.as_ref()?;
        if page.kind == Extra::QUESTION + 1 {
            let line = Line { name: "Rename".into(), words: "Livia".into(), write: Some(Order { kind: 3, at: page.at, ..Order::default() }), ..Line::default() };
            return Some(Page { title: "A ship".into(), lines: vec![line] });
        }
        // (there is nothing to ask about beside the map)
        if page.is_question() { (page.at.x < 1000).then(|| Self::question(page.at)) } else { Some(Self::page(page.at)) }
    }

    fn more(&self, at: Point) -> Vec<Page> {
        if self.kinds.is_some() { vec![Self::page(at), Page::default()] } else { Vec::new() }
    }

    fn besides(&self, at: Point) -> Vec<Press> {
        let act = Act::All(vec![Act::Close, Act::Game(Action::Other(Order { kind: 4, at, ..Order::default() }))]);
        self.kinds.iter().map(|_| Press { pic: Pic::io(io::DEMOLISH), name: "With its dead ends".into(), on: false, act: act.clone() }).collect()
    }

    fn gives_up(&self) -> Option<Entry> {
        let page = Extra { kind: Extra::QUESTION, ..Extra::default() };
        self.kinds.as_ref().map(|_| Entry { pic: io::DEMOLISH, name: "Give up this match".into(), page })
    }

    fn attackers(&self, at: Point) -> Option<Entry> {
        let page = Extra { kind: 9, number: 0, at };
        self.kinds.as_ref().map(|_| Entry { pic: 77, name: "Choose the soldiers".into(), page })
    }

    fn range(&self, of: Building) -> u16 {
        [0, 0, 6, 8, 11][mix(of.number(), 6) as usize % 5]
    }

    fn build_order(&self) -> BuildOrder {
        self.build_order.clone()
    }

    fn trade(&self, at: Point) -> Option<Trade> {
        let there = self.rules.trade && at == place::ALLY;
        there.then(|| Trade {
            with: self.players[1].name.clone(),
            kind: Building::Storehouse,
            nation: Nation::Africans,
            items: self.stock().items.into_iter().filter(|i| i.0 != Kept::Good(Good::WaterEmpty)).collect(),
        })
    }

    fn economy(&self) -> Option<Economy> {
        let goods = vec![Good::Beer, Good::Coins, Good::Wine, Good::Iron, Good::Bread, Good::Boat, Good::Hammer];
        self.rules.economy.then(|| Economy {
            own: vec![12, 3, 40, 7, 102, 0, 9],
            teams: vec![
                Collected {
                    colors: vec![self.players[0].color, self.players[1].color],
                    amounts: Some(vec![20, 9, 41, 7, 180, 1, 21]),
                    leads: vec![true, false, false, false, true, true, false],
                },
                Collected { colors: vec![self.players[2].color], ..Collected::default() },
                Collected { colors: vec![self.players[3].color], ..Collected::default() },
            ],
            left: Some(4321),
            goods,
        })
    }

    fn shows_statistics(&self, player: usize) -> bool {
        !self.rules.economy || player != 3
    }

    fn thoughts(&self) -> Vec<Thoughts> {
        let of = |p: &Player| Thoughts {
            name: p.name.clone(),
            lines: (0..30).map(|i| format!("{i}. Sawmill: 2 of 3, needs boards")).collect(),
        };
        let computer = self.players.iter().filter(|p| p.computer && self.rules.build_order);
        computer.map(of).collect()
    }

    fn stock(&self) -> Stock {
        let goods = Good::every().map(Kept::Good);
        let jobs = Job::every().map(Kept::Job);
        let more = self.kinds.iter().flat_map(|k| k.goods.iter().map(|g| Kept::Good(*g)).chain(k.people.iter().copied()));
        let items = goods.chain(jobs).chain([Kept::Donkey]).chain(more).map(|k| (k, Self::count(k))).collect();
        Stock { items }
    }

    fn buildings(&self, kind: Building) -> (u32, u32) {
        (mix(kind.number(), 1) % 14, mix(kind.number(), 2) % 3)
    }

    fn productivity(&self, kind: Building) -> Option<u8> {
        (mix(kind.number(), 4) % 6 > 0).then(|| (mix(kind.number(), 5) % 101) as u8)
    }

    fn settings(&self) -> Settings {
        self.settings.clone()
    }

    fn default_settings(&self) -> Settings {
        default_settings()
    }

    fn node(&self, at: Point) -> Node {
        let mut n = Node { free_for_flag: true, ..Node::default() };
        match at {
            place::HUT => n.site = Some(Size::Hut),
            place::HOUSE => (n.site, n.no_military) = (Some(Size::House), true),
            place::CASTLE => n.site = Some(Size::Castle),
            place::MINE_SITE => n.site = Some(Size::Mine),
            place::HARBOR_SITE => n.site = Some(Size::Harbor),
            place::FLAG => n.flag = Some(Flag::default()),
            place::WATER_FLAG => (n.flag, n.water) = (Some(Flag::default()), true),
            place::HOME_FLAG => n.flag = Some(Flag { headquarters: true, ..Flag::default() }),
            place::ROAD => (n.road, n.donkeys) = (true, self.rules.donkey_roads),
            place::FREE => {}
            place::SEA => n.free_for_flag = false,
            place::BAKERY => (n.free_for_flag, n.instead) = (false, Some(Size::House)),
            place::ENEMY | place::STRONG_ENEMY => {
                let strong = at == place::STRONG_ENEMY;
                n.free_for_flag = false;
                let soldiers = if strong { 26 } else { 0 };
                n.attack = Some(Attack {
                    soldiers,
                    by_sea: if strong { 9 } else { 0 },
                    groups: if strong { [6, 8, 0, 12] } else { [0; 4] },
                    offer: soldiers.min(12),
                });
            }
            _ => {}
        }
        n
    }

    fn house(&self, at: Point) -> Option<House> {
        let work = |productivity, needs: &[(Good, u8, u8)]| Work {
            occupied: true,
            productivity,
            needs: needs.iter().map(|n| Need { good: n.0, stored: n.1, room: n.2 }).collect(),
            ..Work::default()
        };
        let store = || Store { stock: self.stock(), ..Store::default() };
        let foreign = self.kinds.is_some();
        let (kind, inside) = match at {
            place::BAKERY if foreign => {
                let needs: Vec<_> = (0..7).map(|n| (Good::Other(n), 3, 4 + 2 * n as u8)).collect();
                let w = Work { worker: Some(Job::Other(3)), makes: Some(Good::Other(9)), ..work(Some(77), &needs) };
                (Building::Other(5), Inside::Work(w))
            }
            place::SITE if foreign => {
                let goods = (0..6).map(|n| (Good::Other(n), Material { needed: 1 + 2 * n as u8, stored: 1, used: n as u8 }));
                (Building::Other(45), Inside::Materials(goods.collect()))
            }
            place::FORTRESS if foreign => (Building::Other(46), self.garrison(12, &[0, 4, 1, 0, 2, 2, 3, 1, 1, 2, 4], 0, 0)),
            place::STOREHOUSE if foreign => (Building::Other(30), Inside::Store(store())),
            place::HEADQUARTERS => {
                let reserve = Some([(4, 30), (0, 12), (1, 9), (0, 4), (0, 2)]);
                (Building::Headquarters, Inside::Store(Store { reserve, ..store() }))
            }
            place::STOREHOUSE => {
                let stop = StoreOrder { stop: true, ..StoreOrder::default() };
                let out = StoreOrder { take_out: true, stop: true, collect: false };
                let orders = vec![
                    (Kept::Good(Good::Wood), stop),
                    (Kept::Good(Good::Fish), out),
                    (Kept::Job(Job::Helper), stop),
                ];
                (Building::Storehouse, Inside::Store(Store { orders, ..store() }))
            }
            place::HARBOR => {
                let s = Store {
                    reserve: Some([(2, 14), (0, 3), (0, 0), (0, 0), (0, 0)]),
                    expedition: Some(true),
                    exploration: Some(false),
                    ..store()
                };
                (Building::Harbor, Inside::Store(s))
            }
            place::BAKERY => {
                (Building::Bakery, Inside::Work(work(Some(83), &[(Good::Flour, 5, 6), (Good::Water, 2, 6)])))
            }
            place::MINE => {
                let food = [(Good::Fish, 2, 2), (Good::Meat, 1, 2), (Good::Bread, 0, 2)];
                (Building::CoalMine, Inside::Work(Work { stopped: true, ..work(Some(41), &food) }))
            }
            place::SHIPYARD => {
                let w = Work { ships: Some(true), ..work(Some(64), &[(Good::Boards, 4, 6)]) };
                (Building::Shipyard, Inside::Work(w))
            }
            place::EMPTY_MILL => {
                let w = Work { occupied: false, ..work(Some(0), &[(Good::Grain, 1, 6)]) };
                (Building::Mill, Inside::Work(w))
            }
            place::LOOKOUT => (Building::LookoutTower, Inside::Work(work(None, &[]))),
            place::CATAPULT => (Building::Catapult, Inside::Work(work(None, &[(Good::Stones, 3, 4)]))),
            place::FORESTER => (Building::Forester, Inside::Work(work(Some(100), &[]))),
            place::ARMORY => {
                (Building::Armory, Inside::Work(work(Some(22), &[(Good::Iron, 1, 6), (Good::Coal, 6, 6)])))
            }
            place::GUARDHOUSE => (Building::Guardhouse, self.garrison(3, &[1, 0], 1, 2)),
            place::FORTRESS => (Building::Fortress, self.garrison(9, &[0, 4, 1, 0, 2, 2, 3], 2, 4)),
            place::TEMPLE => {
                let needs = [(Good::Wine, 3, 6), (Good::Meat, 6, 6), (Good::Bread, 0, 6)];
                let w = Work { temple: Some(Wish::Coal), ..work(Some(57), &needs) };
                (Building::Temple, Inside::Work(w))
            }
            place::VINEYARD => {
                (Building::Vineyard, Inside::Work(work(Some(90), &[(Good::Wood, 4, 6), (Good::Water, 5, 6)])))
            }
            place::SITE => {
                let boards = Material { needed: 4, stored: 1, used: 2 };
                let stones = Material { needed: 3, stored: 2, used: 0 };
                (Building::Storehouse, Inside::Site { boards, stones })
            }
            _ => return None,
        };
        Some(House { at, kind, nation: self.nation, inside })
    }

    fn first_house(&self, kind: Building) -> Option<Point> {
        let all = (0..WIDTH).flat_map(|x| (0..HEIGHT).map(move |y| Point { x, y }));
        all.filter(|p| p.x % 10 == 0 && p.y % 10 == 0)
            .find(|p| self.house(*p).is_some_and(|h| h.kind == kind))
    }

    fn next_house(&self, at: Point) -> Option<Point> {
        Some(at)
    }

    fn me(&self) -> usize {
        0
    }

    fn players(&self) -> Vec<Player> {
        self.players.clone()
    }

    fn statistics(&self, player: usize, of: Statistic, period: Period) -> Vec<u32> {
        curve(17 * player as u32 + of as u32, 4 + 3 * of as u32, period)
    }

    fn merchandise(&self, of: Merchandise, period: Period) -> Vec<u32> {
        curve(500 + of as u32, 2 + of as u32 % 5, period)
    }

    fn messages(&self) -> Vec<Message> {
        self.messages.clone()
    }

    fn ships(&self) -> Vec<Ship> {
        self.ships.clone()
    }

    fn outline(&self, _layers: Layers) -> Outline {
        Outline { image: self.outline.clone(), width: WIDTH, height: HEIGHT, center: self.center, view: (18, 27), leaning: false, shift: 0 }
    }

    fn road(&self, road: &Road, to: Point) -> Option<Vec<(Direction, Point)>> {
        // Straight to the east or west only.
        let from = *road.points.last()?;
        if from.y != to.y {
            return None;
        }
        let (dir, step) = if to.x > from.x { (Direction::East, 1) } else { (Direction::West, -1) };
        let mut way = Vec::new();
        let mut x = from.x;
        while x != to.x {
            x = x.checked_add_signed(step)?;
            way.push((dir, Point { x, y: to.y }));
        }
        Some(way)
    }

    fn mission(&self) -> Option<Mission> {
        let text = "We have found a gate on this island. It must lead to another place in this \
                    world. But the land around it belongs to the Vikings, and they are not friendly.";
        let hint = "Build up a good economy, train soldiers and conquer the gate!";
        Some(Mission { text: text.into(), hint: Some(hint.into()), portrait: Some(241), diary: false, gate: true })
    }

    fn goal(&self) -> Vec<String> {
        self.goal.clone()
    }

    fn asked(&self) -> Option<Asked> {
        self.asked.clone()
    }

    fn lesson(&self) -> Option<Lesson> {
        self.lesson.clone()
    }

    fn saves(&self) -> Vec<Save> {
        self.saves.clone()
    }

    fn sound(&self) -> Sound {
        self.sound
    }

    fn tracks(&self) -> (Vec<String>, Option<usize>) {
        ((1..=11).map(|n| format!("Track {n}")).collect(), Some(2))
    }
}

use crate::window::{Topic, Window};

impl Demo {
    /// Every window there is, some with different contents, and its name.
    pub fn windows() -> Vec<(&'static str, Window)> {
        vec![
            ("main", Window::MainMenu),
            ("distribution", Window::Distribution),
            ("transport", Window::Transport),
            ("tools", Window::Tools),
            ("stock", Window::Stock),
            ("buildings", Window::Buildings),
            ("productivity", Window::Productivity),
            ("military", Window::Military),
            ("ships", Window::Ships(1)),
            ("expedition", Window::Ships(0)),
            ("statistics", Window::Statistics),
            ("merchandise", Window::Merchandise),
            ("post", Window::Post),
            ("map", Window::Map),
            ("game", Window::GameMenu),
            ("save", Window::Save),
            ("load", Window::Load),
            ("end", Window::EndGame),
            ("keyboard", Window::Keyboard),
            ("music", Window::Music),
            ("help", Window::Help(Topic::Building(Building::Bakery))),
            ("help-window", Window::Help(Topic::Number(1003))),
            ("mission", Window::Mission),
            ("asked", Window::Asked),
            ("lesson", Window::Lesson),
            ("diplomacy", Window::Diplomacy),
            ("letters", Window::Letters),
            ("world", Window::World(1)),
            ("road", Window::Road),
            ("node-hut", Window::Node(place::HUT)),
            ("node-house", Window::Node(place::HOUSE)),
            ("node-castle", Window::Node(place::CASTLE)),
            ("node-mine", Window::Node(place::MINE_SITE)),
            ("node-harbor", Window::Node(place::HARBOR_SITE)),
            ("node-flag", Window::Node(place::FLAG)),
            ("node-water", Window::Node(place::WATER_FLAG)),
            ("node-home", Window::Node(place::HOME_FLAG)),
            ("node-road", Window::Node(place::ROAD)),
            ("node-free", Window::Node(place::FREE)),
            ("attack", Window::Node(place::STRONG_ENEMY)),
            ("no-attack", Window::Node(place::ENEMY)),
            ("headquarters", Window::House(place::HEADQUARTERS)),
            ("storehouse", Window::House(place::STOREHOUSE)),
            ("harbor", Window::House(place::HARBOR)),
            ("bakery", Window::House(place::BAKERY)),
            ("mine", Window::House(place::MINE)),
            ("shipyard", Window::House(place::SHIPYARD)),
            ("empty", Window::House(place::EMPTY_MILL)),
            ("lookout", Window::House(place::LOOKOUT)),
            ("catapult", Window::House(place::CATAPULT)),
            ("forester", Window::House(place::FORESTER)),
            ("armory", Window::House(place::ARMORY)),
            ("guardhouse", Window::House(place::GUARDHOUSE)),
            ("fortress", Window::House(place::FORTRESS)),
            ("site", Window::House(place::SITE)),
            ("demolish", Window::Demolish(place::BAKERY)),
            ("temple", Window::House(place::TEMPLE)),
            ("vineyard", Window::House(place::VINEYARD)),
            ("build-order", Window::BuildOrder),
            ("trade", Window::Trade(place::ALLY)),
            ("economy", Window::Economy),
            ("help-economy", Window::Help(Topic::Economy)),
            ("thoughts", Window::Thoughts),
        ]
    }
}
