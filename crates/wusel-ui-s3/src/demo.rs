//! A game that is none: made-up numbers for every page, for tests and for
//! pictures of the interface. Commands change its numbers as a real game
//! would, only at once.

use crate::{
    game::*,
    guest::Guest,
    kinds::{GOODS, House, Miracle, TOOLS, WEAPONS, is_made_by},
    pages::Page,
};
use std::{cell::RefCell, sync::Arc};
use wusel_formats_s3::{
    contents::{Building, ui::player_color},
    picture::Picture,
};

pub struct Demo {
    pub people: People,
    pub guest: Option<Guest>,
    pub players: Vec<Player>,
    pub status: Status,
    pub orders: [(u8, u8); 10],
    /// Target stocks, and whether the match has any.
    pub targets: Vec<(Good, u16)>,
    pub has_targets: bool,
    pub shares: Vec<(Good, Vec<(House, u8)>)>,
    pub transport: Vec<Good>,
    pub stored: Vec<Good>,
    pub professions: Professions,
    pub army: Army,
    pub selection: Selection,
    pub selection_number: u32,
    pub messages: Vec<Message>,
    pub chat: Vec<ChatLine>,
    pub saves: Vec<Save>,
    pub settings: Settings,
    pub end: Option<End>,
    pub standing: Arc<Standing>,
    /// What the bar over the land counts, if there is one.
    pub counted: Option<Vec<Counted>>,
    pub asked: Option<Asked>,
    /// The small map is drawn once.
    map: RefCell<Option<(MapShow, Arc<Picture>)>>,
}

/// What can be selected, for [`Demo::select`].
pub const SELECTIONS: [&str; 22] = [
    "nothing", "workshop", "smith", "farm", "site", "mine", "tower", "castle", "store", "market", "landing", "shipyard", "hall",
    "home", "soldiers", "specialists", "mixed", "priests", "machines", "ferry", "trader", "weaponsmith",
];

/// Every page with everything that can be on it: name, page, what is selected.
pub fn scenes() -> Vec<(&'static str, Page, &'static str)> {
    let mut all = vec![
        ("resources", Page::Build(0), "nothing"),
        ("food", Page::Build(1), "nothing"),
        ("military", Page::Build(2), "nothing"),
        ("others", Page::Build(3), "nothing"),
        ("stock", Page::Stock, "nothing"),
        ("tools", Page::Tools, "nothing"),
        ("shares", Page::Shares, "nothing"),
        ("transport", Page::Transport, "nothing"),
        ("population", Page::Population, "nothing"),
        ("jobs", Page::Jobs, "nothing"),
        ("army", Page::Army, "nothing"),
        ("output", Page::Output, "nothing"),
        ("crush", Page::Crush, "castle"),
        ("message", Page::Message, "nothing"),
        ("asked", Page::Asked, "question"),
        ("players", Page::Players, "nothing"),
        ("system", Page::System, "nothing"),
        ("quit", Page::Quit, "nothing"),
        ("saves", Page::Saves, "nothing"),
        ("settings", Page::Settings, "nothing"),
        ("letters", Page::Letters, "nothing"),
        ("map", Page::Map, "nothing"),
        ("statistics", Page::Standing, "nothing"),
        ("end", Page::End, "nothing"),
    ];
    all.extend(SELECTIONS[1..].iter().map(|s| (*s, Page::Selected, *s)));
    all
}

const fn k(b: Building) -> House {
    House(b)
}

impl Demo {
    /// The machines of the Amazons and the Vikings make do without.
    fn needs_ammo(&self) -> bool {
        self.people != People::Amazon && self.guest != Some(Guest::Viking)
    }

    /// A match with `count` players, one of them this one.
    pub fn new(people: People, count: u8) -> Self {
        Self::of(people, None, count)
    }

    pub fn of(people: People, guest: Option<Guest>, count: u8) -> Self {
        let people = guest.map_or(people, Guest::like);
        let names = ["Livia", "Khufu", "Tsu", "Myrina", "Marius", "Ptah", "Lin", "Kleo"];
        let player = |n: u8| Player {
            number: n,
            name: names.get(n as usize).map_or(format!("Computer {n}"), |s| s.to_string()),
            people: People::ALL[(people as usize + n as usize) % 4],
            color: player_color(n),
            team: n % 2,
            human: n < 4,
            gone: n == 5,
            hears: n % 3 == 1,
            ally: n % 2 == 0,
            offers: n == 3,
        };
        let all = |list: &[Building]| -> Vec<(House, u8)> {
            let there = list.iter().map(|b| k(*b)).filter(|h| h.whose(people, guest).is_some());
            there.enumerate().map(|(i, h)| (h, [100, 50, 80, 20, 60, 40][i % 6])).collect()
        };
        use Building::*;
        let shares = vec![
            (Good::Coal, all(&[Ironmelt, Goldmelt, Toolsmith, Weaponsmith])),
            (Good::Iron, all(&[Toolsmith, Weaponsmith, Dockyard])),
            (Good::Plank, all(&[LookoutTower, Dockyard, CharcoalBurner])),
            (Good::Crop, all(&[Mill, PigFarm, DonkeyFarm, Brewery])),
            (Good::Rice, all(&[Distillery, PigFarm, DonkeyFarm])),
            (Good::Honey, all(&[MeadBrewery, Hospital])),
            (Good::Water, all(&[Baker, PigFarm, DonkeyFarm, Brewery, MeadBrewery, Distillery])),
            (Good::Bread, all(&[Coalmine, Ironmine, Goldmine, Gemsmine])),
            (Good::Meat, all(&[Ironmine, Coalmine, Goldmine, Sulfurmine])),
            (Good::Fish, all(&[Goldmine, Coalmine, Ironmine])),
        ];
        let mine: Vec<Good> = GOODS.into_iter().filter(|g| is_made_by(*g, people, guest)).collect();
        Self {
            people,
            guest,
            players: (0..count.max(1)).map(player).collect(),
            status: Status { paused: false, alone: count < 2, tries: count < 2, can_save: true, time: 4212, left: None },
            orders: [(2, 40), (0, 60), (1, 25), (3, 50), (0, 50), (0, 10), (12, 0), (4, 100), (0, 50), (7, 30)],
            targets: vec![(Good::Plank, 20), (Good::Bread, 60), (Good::Coal, 12)],
            has_targets: false,
            shares: shares.into_iter().filter(|(g, s)| !s.is_empty() && is_made_by(*g, people, guest)).collect(),
            stored: mine.iter().enumerate().filter(|(i, _)| i % 4 != 1).map(|(_, g)| *g).collect(),
            transport: mine,
            professions: Professions { carriers: 20, diggers: 25, builders: 25 },
            army: Army {
                offensive: 50,
                levels: [1, 0, 2],
                can_promote: [true, false, false],
                promoting: None,
                promotion: 35,
                weapons: [4, 3, 3],
                ordered: [1, 0, 4],
                automatic: true,
                free: 25,
                troops: [[12, 3, 0], [128, 0, 0], [0, 7, 1]].map(|counts| {
                    let mut level = 0;
                    counts.map(|count| {
                        level += 1;
                        Troop { count, hit: 6 * level, health: 100 + 20 * level }
                    })
                }),
            },
            selection: Selection::Nothing,
            selection_number: 0,
            messages: vec![
                message(1, Topic::Resources, Words::Game(212, vec![]), true),
                message(2, Topic::General, Words::Game(203, vec![]), false),
                message(3, Topic::Battle, Words::Game(195, vec![]), false),
                message(4, Topic::Trade, Words::Game(226, vec![]), true),
            ],
            chat: Vec::new(),
            saves: (1..=14)
                .map(|n| Save { name: format!("Savegame {n}"), map: "Four Rivers".into(), date: format!("2026-12-{n:02} 20:15") })
                .collect(),
            settings: Settings { effects: 70, music: 40, messages: 3, scroll_speed: 50, edge_scroll: true, hears: Hearers::Marked },
            end: None,
            standing: Arc::new(standing(&(0..count.max(1)).map(|n| player(n)).collect::<Vec<_>>())),
            counted: None,
            asked: None,
            map: RefCell::new(None),
        }
    }

    fn house(&self, house: House, inside: Inside, goods: &[(Good, u32)]) -> Selection {
        Selection::House(Box::new(HouseInfo {
            id: 7,
            house,
            people: house.whose(self.people, self.guest).unwrap_or(self.people),
            guest: self.guest,
            work: Work::Normal,
            can_stop: matches!(inside, Inside::Plain | Inside::Site { .. } | Inside::Mine { .. }),
            has_area: matches!(house, House(Building::Farm | Building::Forester | Building::Lumberjack)),
            goods: goods.to_vec(),
            makes: match house {
                House(Building::Sawmill) => Some((Good::Plank, 7)),
                House(Building::Farm) => Some((Good::Crop, 31)),
                House(Building::Coalmine) => Some((Good::Coal, 12)),
                _ => None,
            },
            why: match house {
                House(Building::Sawmill) => Some(Why::Enough),
                House(Building::Ironmelt) => Some(Why::NoGoods(vec![Good::Coal, Good::Ironore])),
                House(Building::Lumberjack) => Some(Why::NothingFound),
                _ => None,
            },
            runs: matches!(house, House(Building::Coalmine | Building::Fisher)).then_some([7, 5]),
            inside,
        }))
    }

    /// Selects something by its name in [`SELECTIONS`].
    pub fn select(&mut self, what: &str) {
        use Building::*;
        use Settler as S;
        let picked = |list: &[(Settler, u32, u32)]| {
            Selection::Settlers(list.iter().map(|&(kind, count, wounded)| Picked { kind, count, wounded }).collect())
        };
        let taken = |s, n| vec![Place::Taken(s); n];
        self.selection_number += 1;
        self.selection = match what {
            "workshop" => self.house(k(Sawmill), Inside::Plain, &[(Good::Trunk, 3), (Good::Plank, 1)]),
            "smith" => self.house(k(Toolsmith), Inside::Plain, &[(Good::Coal, 8), (Good::Iron, 0)]),
            "weaponsmith" => self.house(k(Weaponsmith), Inside::Plain, &[(Good::Coal, 7), (Good::Iron, 2)]),
            "farm" => self.house(k(Farm), Inside::Plain, &[(Good::Crop, 5)]),
            "home" => self.house(k(BigLivinghouse), Inside::Plain, &[]),
            "site" => {
                let goods = [(Good::Plank, 2), (Good::Stone, 2), (Good::Gold, 1)];
                self.house(k(BigTemple), Inside::Site { levelled: Some(65) }, &goods)
            }
            "mine" => {
                let food = [(Good::Bread, 2), (Good::Meat, 0), (Good::Fish, 4), (Good::Coal, 6)];
                self.house(k(Coalmine), Inside::Mine { findings: 48 }, &food)
            }
            "tower" => {
                let places = [taken(S::SwordsmanL2, 1), vec![Place::Called, Place::Empty]].concat();
                let bowmen = vec![Place::Taken(S::BowmanL1), Place::Empty];
                self.house(k(Tower), Inside::Soldiers(Garrison { bowmen, infantry: places, count: [2, 1, 0], near: [10, 2, 0] }), &[])
            }
            "castle" => {
                let bowmen = [taken(S::BowmanL1, 3), vec![Place::Called, Place::Empty]].concat();
                let infantry = [taken(S::SwordsmanL3, 3), taken(S::PikemanL1, 2), vec![Place::Empty; 3]].concat();
                self.house(k(Castle), Inside::Soldiers(Garrison { bowmen, infantry, count: [3, 4, 2], near: [0, 7, 12] }), &[])
            }
            "store" => self.house(k(Stock), Inside::Store { takes: self.stored.clone() }, &[]),
            "market" | "landing" => {
                let goods = vec![(Good::Plank, 12), (Good::Stone, UNLIMITED), (Good::Hammer, 3), (Good::Gold, 104)];
                let by_sea = what == "landing";
                let trade = Trade { by_sea, goods, places: [true, false, false, true], has_dock: true };
                self.house(k(if by_sea { Harbor } else { MarketPlace }), Inside::Trade(trade), &[])
            }
            "shipyard" => {
                let yard = Shipyard { has_dock: true, making: Some(Product::TransportShip) };
                self.house(k(Dockyard), Inside::Shipyard(yard), &[(Good::Plank, 9), (Good::Iron, 3)])
            }
            "hall" => {
                let goods = [(Good::Plank, 2), (Good::Iron, 1), (Good::Coal, 1)];
                self.house(House(Building::MachineHall), Inside::Machines { machine: true, ammo: self.needs_ammo().then_some(false) }, &goods)
            }
            "soldiers" => picked(&[
                (S::SwordsmanL1, 12, 2),
                (S::SwordsmanL2, 7, 0),
                (S::SwordsmanL3, 103, 5),
                (S::BowmanL1, 8, 0),
                (S::BowmanL2, 1, 0),
                (S::BowmanL3, 4, 0),
                (S::PikemanL1, 2, 0),
                (S::PikemanL2, 5, 1),
                (S::PikemanL3, 9, 0),
            ]),
            "specialists" => picked(&[(S::Pioneer, 20, 0), (S::Geologist, 5, 0), (S::Thief, 2, 0)]),
            "mixed" => picked(&[(S::SwordsmanL1, 12, 2), (S::BowmanL1, 7, 0), (S::Mage, 1, 0), (S::Pioneer, 4, 0)]),
            "priests" => picked(&[(S::Mage, 3, 0)]),
            "machines" => Selection::Machines { count: 3, ammo: Some(11) },
            "ferry" | "trader" => {
                let trade = what == "trader";
                let people = if trade { vec![] } else { vec![(S::SwordsmanL1, 20), (S::Pioneer, 10), (S::BowmanL2, 6)] };
                let goods = if trade { vec![(Good::Plank, 8), (Good::Stone, 8), (Good::Hammer, 1), (Good::Blade, 2), (Good::Saw, 1)] } else { vec![] };
                Selection::Ship(Box::new(ShipInfo { id: 9, trade, people, goods, can_unload: true }))
            }
            "question" => {
                self.asked = Some(Asked {
                    id: 1,
                    who: "Livia".into(),
                    text: "The bridge is open. Shall the merchants of the north come into your land, or do the guards send them away?".into(),
                    answers: ["Let them in", "Send them away", "Ask them for a toll of ten coins first"].map(String::from).into(),
                    left: Some(83),
                });
                Selection::Nothing
            }
            _ => Selection::Nothing,
        };
    }

    /// The match is over.
    pub fn finish(&mut self) {
        let row = |p: &Player| {
            let n = 10 - p.number as u32 % 10;
            Score { name: p.name.clone(), color: p.color, values: [n * 1234, n * 131, n * 17, n * 240, n * 96, n * 31, n * 160, n * 44, n * 12] }
        };
        self.end = Some(End { outcome: Outcome::Won, rows: self.players.iter().map(row).collect() });
    }

    fn info(&mut self) -> Option<&mut HouseInfo> {
        match &mut self.selection {
            Selection::House(h) => Some(h),
            _ => None,
        }
    }

    /// Does what the player ordered, as far as it can be seen in the
    /// interface.
    pub fn apply(&mut self, action: &Action) {
        match action {
            Action::Set(setting, value) => self.set(*setting, *value),
            Action::SetTransport(order) => self.transport = order.clone(),
            Action::Count { what, shown } => {
                let counted = self.counted.get_or_insert_default();
                counted.retain(|c| c != what);
                counted.extend(shown.then_some(*what));
            }
            Action::CountAll(all) => self.counted = Some(all.clone()),
            Action::SetStored { store, good, on } => {
                let change = |list: &mut Vec<Good>| {
                    list.retain(|g| g != good);
                    if *on {
                        list.push(*good);
                    }
                };
                match (store, self.info().map(|h| &mut h.inside)) {
                    (Some(_), Some(Inside::Store { takes })) => change(takes),
                    _ => change(&mut self.stored),
                }
            }
            Action::SetWork { work, .. } => {
                if let Some(h) = self.info() {
                    h.work = *work;
                }
            }
            Action::Make { product, on, .. } => match self.info().map(|h| &mut h.inside) {
                Some(Inside::Shipyard(y)) => y.making = on.then_some(*product),
                Some(Inside::Machines { machine, .. }) if *product == Product::Machine => *machine = *on,
                Some(Inside::Machines { ammo, .. }) => *ammo = Some(*on),
                _ => {}
            },
            Action::Promote(arm) => self.army.promoting = Some(*arm),
            Action::CancelPromotion => self.army.promoting = None,
            Action::RecruitAutomatically(on) => self.army.automatic = *on,
            Action::SetHearers(to) => self.settings.hears = *to,
            Action::SetHears { player, on } => {
                self.players.iter_mut().filter(|p| p.number == *player).for_each(|p| p.hears = *on);
            }
            Action::SetAlly { player, on } => {
                self.players.iter_mut().filter(|p| p.number == *player).for_each(|p| p.ally = *on);
            }
            Action::ReadMessage(id) => self.messages.iter_mut().filter(|m| m.id == *id).for_each(|m| m.read = true),
            Action::SetEdgeScroll(on) => self.settings.edge_scroll = *on,
            Action::Say { text, .. } => {
                self.chat.push(ChatLine { from: Some(self.players[0].number), text: Words::Plain(text.clone()) });
            }
            Action::TogglePause => self.status.paused = !self.status.paused,
            Action::Crush(_) | Action::Deselect => self.select("nothing"),
            Action::Save(_) => self.chat.push(ChatLine { from: None, text: Words::Game(285, vec![]) }),
            _ => {}
        }
    }

    fn set(&mut self, setting: Setting, value: u16) {
        let small = value.min(255) as u8;
        let order = |good: Good| TOOLS.iter().chain(&WEAPONS).position(|g| *g == good).unwrap_or(0);
        match setting {
            Setting::Share(good, house) => {
                let all = self.shares.iter_mut().filter(|s| s.0 == good).flat_map(|s| &mut s.1);
                all.filter(|s| s.0 == house).for_each(|s| s.1 = small);
            }
            Setting::Production(good) => self.orders[order(good)].1 = small,
            Setting::Ordered(good) => self.orders[order(good)].0 = small,
            Setting::Target(_, good) => {
                self.targets.retain(|t| t.0 != good);
                self.targets.push((good, value));
            }
            Setting::Recruit(arm) => self.army.ordered[arm as usize] = small,
            Setting::Carriers => self.professions.carriers = small,
            Setting::Diggers => self.professions.diggers = small,
            Setting::Builders => self.professions.builders = small,
            Setting::Trade(_, good) => {
                if let Some(Inside::Trade(t)) = self.info().map(|h| &mut h.inside) {
                    t.goods.retain(|g| g.0 != good);
                    t.goods.push((good, value));
                }
            }
            Setting::Garrison(_, arm) => {
                if let Some(Inside::Soldiers(g)) = self.info().map(|h| &mut h.inside) {
                    g.count[arm as usize] = small;
                }
            }
            Setting::Effects => self.settings.effects = small,
            Setting::Music => self.settings.music = small,
            Setting::Messages => self.settings.messages = small,
            Setting::ScrollSpeed => self.settings.scroll_speed = small,
        }
    }

    /// An island with a colony, once in the shape of the small map.
    fn draw_map(&self, show: MapShow, w: u32, h: u32) -> Picture {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let down = y as f32 / h as f32;
                let along = x as f32 / w as f32 * 1.5 - 0.5 * (1.0 - down);
                if !(0.0..1.0).contains(&along) {
                    rgba.extend([0; 4]);
                    continue;
                }
                let (dx, dy) = (along - 0.5, down - 0.5);
                let wave = 0.06 * ((along * 17.0).sin() + (down * 13.0).cos());
                let far = (dx * dx + dy * dy).sqrt() + wave;
                let home = ((along - 0.42).powi(2) + (down - 0.45).powi(2)).sqrt();
                let dot = |n: u32| (x * 7 + y * 13) % n == 0;
                let [r, g, b] = match () {
                    _ if far > 0.42 => [16, 60, 140],
                    _ if show.settlers == Dots::All && home < 0.16 && dot(11) => [255, 255, 255],
                    _ if show.buildings && home < 0.16 && dot(23) => [255, 230, 0],
                    _ if show.land == Land::Players && home < 0.18 && home > 0.17 => player_color(0),
                    _ if show.land == Land::Simple => [40, 90, 30],
                    _ if far > 0.38 => [150, 130, 70],
                    _ if wave > 0.05 => [110, 105, 95],
                    _ => [50, 105, 35],
                };
                rgba.extend([r, g, b, 255]);
            }
        }
        Picture { width: w, height: h, rgba, ..Picture::default() }
    }
}

/// Numbers of a match of an hour and a quarter.
fn standing(players: &[Player]) -> Standing {
    let course = |name: &str, shares: bool, most: u32| {
        let line = |p: &Player| {
            let of = |m: u32| (most * m * (12 - p.number as u32 % 12) + (m * m * 7 + p.number as u32 * 31) % 90 * most / 4) / 900;
            Line { color: p.color, name: p.name.clone(), points: (0..=75).map(|m| (60 * m, of(m))).collect() }
        };
        Course { name: name.into(), shares, lines: players.iter().map(line).collect() }
    };
    let courses = vec![
        course("Land", false, 9000),
        course("Share of land", true, 9000),
        course("Buildings", false, 90),
        course("Settlers", false, 400),
        course("Soldiers", false, 160),
        course("Goods made", false, 3000),
        course("Goods per minute", false, 60),
        course("Gold", false, 40),
        course("Defeated", false, 70),
    ];
    let row = |columns: usize| {
        move |p: &Player| {
            let of = |c: usize| (12 - p.number as u32 % 12) * [810, 9, 41, 12, 230, 4, 6][c % 7] / 5;
            (p.color, p.name.clone(), (0..columns).map(|c| of(c).to_string()).collect())
        }
    };
    let table = |name: &str, columns: &[&str]| Sums {
        name: name.into(),
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows: players.iter().map(row(columns.len())).collect(),
    };
    let tables = vec![
        table("Numbers", &["Land", "Buildings", "Settlers", "Soldiers", "Goods made", "Gold", "Defeated"]),
        table("Occupations", &["Carriers", "Workers", "Specialists", "Priests"]),
        table("Kinds of soldiers", &["Swordsmen", "Archers", "Other soldiers"]),
    ];
    Standing { tables, courses }
}

fn message(id: u32, topic: Topic, text: Words, read: bool) -> Message {
    Message { id, topic, text, at: Some(Point { x: 100 + 10 * id as u16, y: 90 }), read }
}

impl Game for Demo {
    fn people(&self) -> People {
        self.people
    }

    fn guest(&self) -> Option<Guest> {
        self.guest
    }

    fn me(&self) -> u8 {
        0
    }

    fn players(&self) -> Vec<Player> {
        self.players.clone()
    }

    fn status(&self) -> Status {
        self.status
    }

    fn asked(&self) -> Option<Asked> {
        self.asked.clone()
    }

    fn counters(&self) -> Option<Vec<Counter>> {
        let counted = self.counted.as_ref()?;
        let there = |what: &Counted| !matches!(what, Counted::Good(good) if !is_made_by(*good, self.people, self.guest));
        let number = |i: usize| (i * i * 7 % 113) as u32;
        let all = Counted::all().filter(there).enumerate();
        Some(all.map(|(i, what)| Counter { what, n: number(i), shown: counted.iter().position(|c| *c == what) }).collect())
    }

    fn counter_sets(&self) -> (Vec<CounterSet>, Option<String>) {
        let set = |name: &str, all: &[Counted]| CounterSet { name: name.into(), all: all.to_vec() };
        let some = [Counted::Carriers, Counted::Soldiers, Counted::Good(Good::Coal)];
        (vec![set("Little", &some[..1]), set("War", &some), set("Everything", &some[1..])], Some("Keep".into()))
    }

    fn map_size(&self) -> (u16, u16) {
        (384, 384)
    }

    fn minimap(&self, show: MapShow, width: u32, height: u32) -> Option<Minimap> {
        let mut kept = self.map.borrow_mut();
        let image = match &*kept {
            Some((s, image)) if *s == show && (image.width, image.height) == (width, height) => image.clone(),
            _ => {
                let image = Arc::new(self.draw_map(show, width, height));
                *kept = Some((show, image.clone()));
                image
            }
        };
        Some(Minimap { image, view: [0.38, 0.36, 0.52, 0.5] })
    }

    fn can_build(&self, _: House) -> bool {
        true
    }

    fn count(&self, house: House) -> (u32, u32) {
        let n = house.name(self.people) as u32;
        (n % 5, n % 3 / 2)
    }

    fn stock(&self, good: Good) -> u32 {
        if is_made_by(good, self.people, self.guest) { good as u32 * 37 % 113 } else { 0 }
    }

    fn is_stored(&self, good: Good) -> bool {
        self.stored.contains(&good)
    }

    fn shares(&self, good: Good) -> Vec<(House, u8)> {
        self.shares.iter().find(|s| s.0 == good).map_or(Vec::new(), |s| s.1.clone())
    }

    fn transport(&self) -> Vec<Good> {
        self.transport.clone()
    }

    fn production(&self, good: Good) -> (u8, u8) {
        let at = TOOLS.iter().chain(&WEAPONS).position(|g| *g == good);
        at.map_or((0, 0), |i| self.orders[i])
    }

    fn target(&self, _: Option<Id>, good: Good) -> Option<u16> {
        let set = self.targets.iter().find(|t| t.0 == good);
        self.has_targets.then(|| set.map_or(0, |t| t.1))
    }

    fn produced(&self, good: Good) -> Vec<u32> {
        (0..60).map(|m| (((m * m + good as u32 * 7) % 17) / 5).min(m / 6)).collect()
    }

    fn settlers(&self, kind: Settler) -> u32 {
        match kind {
            Settler::Bearer => 64,
            Settler::Digger => 9,
            Settler::Bricklayer => 12,
            Settler::SwordsmanL1 => 23,
            Settler::SwordsmanL2 | Settler::BowmanL1 => 11,
            Settler::PikemanL1 => 4,
            Settler::Mage => 3,
            Settler::Geologist | Settler::Pioneer => 5,
            Settler::Thief => 1,
            Settler::Donkey => 7,
            _ => 0,
        }
    }

    fn beds(&self) -> Beds {
        Beds { beds: 30, civilians: 171, soldiers: 49 }
    }

    fn professions(&self) -> Professions {
        self.professions
    }

    fn army(&self) -> Army {
        self.army
    }

    fn manna(&self, miracle: Miracle) -> u8 {
        [100, 100, 80, 80, 55, 80, 55, 40][miracle.number as usize % 8]
    }

    fn selection(&self) -> Selection {
        self.selection.clone()
    }

    fn selection_number(&self) -> u32 {
        self.selection_number
    }

    fn messages(&self) -> Vec<Message> {
        self.messages.clone()
    }

    fn chat(&self) -> Vec<ChatLine> {
        self.chat.clone()
    }

    fn saves(&self) -> Vec<Save> {
        self.saves.clone()
    }

    fn settings(&self) -> Settings {
        self.settings
    }

    fn end(&self) -> Option<End> {
        self.end.clone()
    }

    fn standing(&self) -> Option<Arc<Standing>> {
        Some(self.standing.clone())
    }
}
