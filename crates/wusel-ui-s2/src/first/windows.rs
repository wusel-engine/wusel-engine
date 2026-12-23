// SPDX-License-Identifier: GPL-3.0-or-later

//! The first game's windows.

use super::{GREEN, HEADS, INSIDE, SLIDER, WINDOW, entry, good, head, house};
use crate::{
    game::{
        Action, Building, Cargo, First, Garrison, Good, House, Inside, Job, Kept, Layers, Merchandise, Military,
        News, Period, Point, STEPS, Setting, Size, Statistic, Store, StoreCommand, Work,
    },
    geom::{Rect, rect},
    item::{Act, Chart, Face, Item, Kind, Show, State, text},
    layout::{Group, Layout},
    look::{Font, Pic},
    paint::{WHITE, ink},
    window::{Ctx, Leaf, Window, game},
    windows::{extras::whole_order, post::words_of},
    words::Word,
};
use wusel_formats_s1::content::icon;

/// Patterns behind the windows, by the number of their icon.
mod pattern {
    pub const STRIPES: usize = 129;
    pub const SITE: usize = 131;
    pub const ALL: usize = 132;
    pub const WAVES: usize = 310;
    pub const BROWN: usize = 311;
    pub const CHECKS: usize = 312;
}

/// Icons with a meaning, by their numbers.
mod sign {
    pub const EXIT: usize = 60;
    pub const TURN: usize = 61;
    pub const ARROW: usize = 166;
    pub const DIAL: usize = 200;
    pub const NO_DIAL: usize = 211;
    pub const MINUS: usize = 220;
    pub const PLUS: usize = 221;
    pub const ATTACK: usize = 222;
    pub const SAVE: usize = 224;
    pub const LOAD: usize = 225;
    pub const TO_TOP: usize = 237;
    pub const OPTIONS: usize = 285;
    pub const QUIT: usize = 286;
    pub const CHECK: usize = 288;
    pub const DEFAULTS: usize = 295;
    pub const GOODS_ORDERS: usize = 296;
    pub const PEOPLE_ORDERS: usize = 297;
}

/// A window that is being filled. Places: columns of 8 pixels and rows of one.
struct Sheet<'a> {
    cx: &'a Ctx<'a>,
    items: Vec<Item>,
}

impl<'a> Sheet<'a> {
    fn new(cx: &'a Ctx<'a>) -> Self {
        Self { cx, items: Vec::new() }
    }

    fn add(&mut self, item: Item) -> &mut Item {
        self.items.push(item);
        self.items.last_mut().expect("just pushed")
    }

    fn at(&self, x: i32, y: i32, pic: Pic) -> Rect {
        let s = self.cx.look.size(pic);
        rect(8 * x, y, s.w, s.h)
    }

    fn pic(&mut self, x: i32, y: i32, pic: Pic) -> &mut Item {
        let at = self.at(x, y, pic);
        self.add(Item::new(at, Kind::Pic { pic, tint: [255; 3] }))
    }

    fn button(&mut self, x: i32, y: i32, pic: Pic, act: Act) -> &mut Item {
        let at = self.at(x, y, pic);
        self.add(Item::new(at, Kind::Button { face: Face::Bare, show: Show::Pic(pic), on: false }).act(act))
    }

    fn icon(&mut self, x: i32, y: i32, n: usize) -> &mut Item {
        self.pic(x, y, entry(icon(n)))
    }

    fn press(&mut self, x: i32, y: i32, n: usize, act: Act) -> &mut Item {
        self.button(x, y, entry(icon(n)), act)
    }

    /// Makes a part of the window a button without changing how it looks.
    fn area(&mut self, at: Rect, act: Act) {
        let show = Show::Text(String::new(), Font::Small);
        self.add(Item::new(at, Kind::Button { face: Face::Bare, show, on: false }).act(act));
    }

    /// Names of things, for players who want them.
    fn tip(&mut self, tip: &str) {
        if let Some(i) = self.items.last_mut().filter(|_| self.cx.opt.direct_windows) {
            i.tip = tip.replace('\n', " ");
        }
    }

    fn good(&mut self, x: i32, y: i32, g: Good) {
        if let Some(pic) = good(g) {
            self.pic(x, y, pic);
            self.tip(self.cx.texts().good(g));
        }
    }

    fn head(&mut self, x: i32, y: i32, job: Job) {
        if let Some(pic) = head(job) {
            self.pic(x, y, pic);
            self.tip(self.cx.texts().job(job));
        }
    }

    fn write(&mut self, x: i32, y: i32, line: &str) -> &mut Item {
        self.add(text(rect(8 * x, y, 128 - 8 * x, 8), line, Font::Small).ink(ink(GREEN)))
    }

    /// Lines in the middle of the window.
    fn lines<'t>(&mut self, y: i32, lines: impl IntoIterator<Item = &'t str>) {
        for (i, line) in lines.into_iter().enumerate() {
            let at = rect(0, y + 10 * i as i32, 128, 8);
            self.add(text(at, line, Font::Small).ink(ink(GREEN)).center());
        }
    }

    /// Lines of the game's own text.
    fn own(&mut self, y: i32, numbers: impl IntoIterator<Item = u16>) {
        let texts = self.cx.look.first.as_ref();
        let lines: Vec<&str> = numbers.into_iter().filter_map(|n| Some(texts?.line(n))).collect();
        self.lines(y, lines);
    }

    fn slider(&mut self, x: i32, y: i32, setting: Setting, value: u8, max: u8) {
        let value = self.cx.now(setting, value);
        let at = rect(8 * x, y, SLIDER.0, SLIDER.1);
        self.add(Item::new(at, Kind::Slider {
            value,
            max,
            less: 0,
            more: 0,
            more_tip: String::new(),
            gap: 0,
            label: None,
            setting,
            number: false,
        }));
    }

    fn exit(&mut self) {
        self.press(14, 128, sign::EXIT, Act::Close);
    }

    fn turn(&mut self, x: i32, act: Act) {
        self.press(x, 128, sign::TURN, act);
    }

    fn done(self, background: usize) -> Layout {
        let mut l = Layout::new("", WINDOW, entry(icon(background)));
        let at = rect(INSIDE.0, INSIDE.1, 128, 144);
        l.groups.push(Group { at, items: self.items, ..Group::default() });
        l.first = true;
        l
    }
}

pub fn build(window: Window, cx: &Ctx, state: &State) -> Layout {
    let mut s = Sheet::new(cx);
    let own = cx.game.first().unwrap_or_default();
    let background = match window {
        Window::Node(at) => place(&mut s, at, state),
        Window::House(at) => match cx.game.house(at) {
            Some(house) => inside(&mut s, &house, state),
            None => pattern::CHECKS,
        },
        Window::Demolish(at) => demolish(&mut s, at),
        Window::Map => return map(s, state),
        Window::MainMenu => settings_menu(&mut s),
        Window::Tools => tools(&mut s),
        Window::Transport => transport(&mut s, state),
        Window::Distribution | Window::First(Leaf::Food) => shares(&mut s, &FOOD),
        Window::First(Leaf::Boards) => shares(&mut s, &BOARDS),
        Window::First(Leaf::Coal) => shares(&mut s, &COAL),
        Window::Military => garrisons(&mut s),
        Window::First(Leaf::Knights) => knights(&mut s, own),
        Window::First(Leaf::Statistics) => statistics_menu(&mut s),
        Window::Stock => goods(&mut s, |g| cx.game.stock().count(Kept::Good(g))),
        Window::First(Leaf::Settlers) => people(&mut s, |j| cx.game.everybody(j)),
        Window::First(Leaf::Idle) => {
            let stock = cx.game.stock();
            people(&mut s, |j| stock.count(Kept::Job(j)))
        }
        Window::Buildings | Window::Productivity => buildings(&mut s, state),
        Window::First(Leaf::FoodChain) => chain(&mut s, &FOOD_CHAIN),
        Window::First(Leaf::MaterialChain) => chain(&mut s, &MATERIAL_CHAIN),
        Window::Statistics => comparison(&mut s, state),
        Window::Merchandise => production(&mut s, state),
        Window::Post => message(&mut s),
        Window::First(Leaf::Ground(at)) => ground(&mut s, at),
        Window::GameMenu | Window::Music => options(&mut s),
        Window::Save => save(&mut s, state),
        Window::Load => load(&mut s, state),
        Window::EndGame => end(&mut s),
        Window::Letters => letters(&mut s, state),
        Window::Mission => page(&mut s, &cx.game.mission().map_or(String::new(), |m| m.whole())),
        Window::Keyboard => page(&mut s, &cx.texts().keys),
        Window::ReadMe => page(&mut s, &cx.texts().read_me),
        Window::BuildOrder => build_order(&mut s, state),
        Window::Thoughts => {
            let all = cx.game.thoughts();
            let lines: Vec<String> = all.into_iter().flat_map(|t| [vec![t.name], t.lines].concat()).collect();
            page(&mut s, &lines.join("\n"))
        }
        Window::Help(_)
        | Window::Road
        | Window::Ships(_)
        | Window::World(_)
        | Window::Diplomacy
        | Window::Trade(_)
        | Window::Economy => {
            s.exit();
            pattern::WAVES
        }
    };
    let modal = window == Window::EndGame;
    let mut l = s.done(background);
    l.modal = modal;
    l
}

// --- Places on the map ---

type Site = (Building, i32, i32);
const SMALL: [Site; 7] = [
    (Building::Quarry, 2, 13),
    (Building::Barracks, 10, 13),
    (Building::Woodcutter, 0, 58),
    (Building::Forester, 6, 56),
    (Building::Fishery, 12, 55),
    (Building::Mill, 2, 85),
    (Building::Shipyard, 10, 87),
];
const LARGE: [Site; 6] = [
    (Building::Slaughterhouse, 0, 15),
    (Building::Armory, 8, 15),
    (Building::IronSmelter, 0, 50),
    (Building::Sawmill, 8, 50),
    (Building::Bakery, 2, 100),
    (Building::Mint, 10, 96),
];
const LARGEST: [Site; 6] = [
    (Building::Metalworks, 0, 1),
    (Building::Farm, 8, 1),
    (Building::Storehouse, 0, 46),
    (Building::PigFarm, 8, 45),
    (Building::Watchtower, 2, 99),
    (Building::Fortress, 8, 84),
];
const MINES: [Site; 4] = [
    (Building::GraniteMine, 2, 4),
    (Building::CoalMine, 10, 4),
    (Building::IronMine, 2, 68),
    (Building::GoldMine, 10, 68),
];

fn place(s: &mut Sheet, at: Point, state: &State) -> usize {
    let node = s.cx.game.node(at);
    if let Some(attack) = node.attack {
        let most = attack.soldiers as i32;
        let count = if state.count == 0 { most.min(1) } else { state.count.clamp(most.min(1), most) };
        s.pic(4, 14, house(Building::Barracks).unwrap_or(Pic::White));
        s.pic(9, 6, house(Building::Woodcutter).unwrap_or(Pic::White));
        for (i, share) in [4, 2, 1].into_iter().enumerate() {
            let n = (most + share - 1) / share;
            let x = 1 + 5 * i as i32;
            s.press(x, 62, 216 + i, Act::Count(n)).off = most == 0;
            s.write(x, 82, &n.to_string());
        }
        s.press(3, 102, sign::MINUS, Act::Count((count - 1).max(1))).off = count <= 1;
        s.lines(106, [count.to_string().as_str()]);
        s.press(11, 102, sign::PLUS, Act::Count(count + 1)).off = count >= most;
        let action = Action::Attack { at, soldiers: count as u16, strong: true, by_sea: false };
        s.press(0, 128, sign::ATTACK, Act::All(vec![Act::Close, game(action)])).off = most == 0;
        s.exit();
        return pattern::WAVES;
    }
    if let Some(flag) = node.flag {
        let me = s.cx.game.me() % 4;
        s.pic(7, 36, entry(1378 + 4 * me));
        s.press(1, 112, 28, Act::All(vec![Act::Close, game(Action::CallGeologist(at))]));
        s.tip(s.cx.texts().job(Job::Geologist));
        s.button(6, 86, entry(1758), Act::StartRoad { at, water: false });
        if !flag.headquarters {
            s.button(11, 86, entry(1756), Act::All(vec![Act::Close, game(Action::PullDownFlag(at))]));
        }
        s.exit();
        return pattern::CHECKS;
    }
    let pages: &[&[Site]] = match node.site {
        Some(Size::Mine) => &[&MINES],
        Some(Size::Hut) => &[&SMALL],
        Some(_) => &[&LARGE, &LARGEST, &SMALL],
        None => &[],
    };
    let page = state.page.min(pages.len().saturating_sub(1));
    for &(kind, x, y) in pages.get(page).copied().unwrap_or_default() {
        let Some(pic) = house(kind).filter(|_| s.cx.game.may_build(kind)) else { continue };
        s.button(x, y, pic, Act::All(vec![Act::Close, game(Action::Build(at, kind))]));
        s.tip(s.cx.texts().building(kind));
    }
    if node.free_for_flag && !matches!(node.site, Some(Size::House | Size::Castle | Size::Harbor) if page < 2) {
        let me = s.cx.game.me() % 4;
        let y = if node.site == Some(Size::Mine) { 122 } else { 108 };
        s.button(8, y, entry(1378 + 4 * me), Act::All(vec![Act::Close, game(Action::SetFlag(at))]));
    }
    if pages.len() > 1 {
        s.turn(0, Act::Page((page + 1) % pages.len()));
    }
    s.exit();
    pattern::CHECKS
}

fn demolish(s: &mut Sheet, at: Point) -> usize {
    if let Some(h) = s.cx.game.house(at) {
        let pic = house(h.kind).unwrap_or(Pic::White);
        let size = s.cx.look.size(pic);
        s.pic((16 - size.w / 8) / 2, 4, pic);
    }
    s.own(76, [150, 151, 152]);
    let act = Act::All(vec![Act::Close, game(Action::Demolish(at))]);
    s.button(6, 106, entry(1756), act);
    s.exit();
    pattern::CHECKS
}

/// How much of the ores and stone lies in the ground, in the game's own words.
fn ground(s: &mut Sheet, at: Point) -> usize {
    s.own(4, [0]);
    let found = s.cx.game.deposits(at);
    let ores = [Good::Gold, Good::IronOre, Good::Coal, Good::Stones];
    for (i, (g, amount)) in ores.into_iter().zip(found).enumerate() {
        let y = 20 + 26 * i as i32;
        s.good(0, y, g);
        let line = s.cx.look.first.as_ref().map_or(String::new(), |t| t.line(1 + amount.min(9) as u16).to_string());
        s.write(2, y + 5, &line);
    }
    s.exit();
    pattern::WAVES
}

// --- Buildings ---

fn inside(s: &mut Sheet, h: &House, state: &State) -> usize {
    let pic = house(h.kind).unwrap_or(Pic::White);
    let size = s.cx.look.size(pic);
    let middle = (16 - size.w / 8) / 2;
    let background = match &h.inside {
        Inside::Site { boards, stones } => {
            s.own(4, [56, 57]);
            s.pic(middle, 26, pic);
            for (i, (g, m)) in [(Good::Boards, boards), (Good::Stones, stones)].into_iter().enumerate() {
                let y = 88 + 18 * i as i32;
                for n in 0..m.stored.min(8) as i32 {
                    s.good(2 * n, y, g);
                }
            }
            pattern::SITE
        }
        Inside::Work(work) => {
            workshop(s, h.kind, work, middle, pic);
            pattern::CHECKS
        }
        Inside::Soldiers(g) => {
            garrison(s, g, middle, pic);
            pattern::CHECKS
        }
        Inside::Store(store) => return stock(s, h.at, store, state),
    };
    s.exit();
    background
}

fn workshop(s: &mut Sheet, kind: Building, work: &Work, middle: i32, pic: Pic) {
    let mine = matches!(
        kind,
        Building::GraniteMine | Building::CoalMine | Building::IronMine | Building::GoldMine
    );
    s.pic(middle, 26, pic);
    if work.occupied {
        let worker = worker(kind);
        s.head(1, 4, worker);
    }
    let mut y = 90;
    for need in work.needs.iter().filter(|n| n.stored > 0 || !mine) {
        for n in 0..need.stored.min(8) as i32 {
            s.good(2 * n, y, need.good);
        }
        y += 17;
    }
    if let Some(percent) = work.productivity {
        if mine {
            s.own(110, [58, 59]);
        }
        s.lines(132, [format!("{percent}%").as_str()]);
    }
}

/// Who works in a building.
fn worker(kind: Building) -> Job {
    use Building::*;
    match kind {
        Woodcutter => Job::Woodcutter,
        Forester => Job::Forester,
        Quarry => Job::Stonemason,
        Fishery => Job::Fisher,
        Sawmill => Job::Carpenter,
        Farm => Job::Farmer,
        PigFarm => Job::PigBreeder,
        Slaughterhouse => Job::Butcher,
        Mill => Job::Miller,
        Bakery => Job::Baker,
        IronSmelter | Mint => Job::IronFounder,
        Metalworks => Job::Metalworker,
        Armory => Job::Armorer,
        Shipyard => Job::Shipwright,
        GoldMine | IronMine | CoalMine | GraniteMine => Job::Miner,
        _ => Job::Helper,
    }
}

fn garrison(s: &mut Sheet, g: &Garrison, middle: i32, pic: Pic) {
    s.pic(middle, 2, pic);
    for (i, soldier) in g.soldiers.iter().take(12).enumerate() {
        let (x, y) = (4 + 2 * (i as i32 % 4), 68 + 16 * (i as i32 / 4));
        s.icon(x, y, 29 + soldier.rank.min(4) as usize);
    }
    for i in 0..g.coins.min(8) as i32 {
        s.good(if i % 2 == 0 { 0 } else { 14 }, 60 + 16 * (i / 2), Good::Coins);
    }
    s.own(118, [61]);
    s.lines(130, [format!("{}/{}", g.soldiers.len(), g.room).as_str()]);
}

/// Goods, settlers, and what comes in or goes out: three pages.
fn stock(s: &mut Sheet, at: Point, store: &Store, state: &State) -> usize {
    let page = state.page % 3;
    match page {
        0 => _ = goods(s, |g| store.stock.count(Kept::Good(g))),
        1 => _ = people(s, |j| store.stock.count(Kept::Job(j))),
        _ => {
            let goods = store.stock.items.iter().filter(|i| matches!(i.0, Kept::Good(_)));
            let goods: Vec<Kept> = goods.map(|i| i.0).collect();
            let people = store.stock.items.iter().filter(|i| matches!(i.0, Kept::Job(_)));
            let people: Vec<Kept> = people.map(|i| i.0).collect();
            for (x, sheet, list) in [(1, sign::GOODS_ORDERS, goods), (9, sign::PEOPLE_ORDERS, people)] {
                s.icon(x, 16, sheet);
                let order = list.first().and_then(|k| store.orders.iter().find(|o| o.0 == *k)).map(|o| o.1);
                let now = order.map_or(0, |o| if o.take_out { 2 } else { o.stop as usize });
                for way in 0..3 {
                    let mut acts = Vec::new();
                    for &item in &list {
                        let store = |command, on| game(Action::Store { at, item, command, on });
                        match way {
                            0 if now == 2 => acts.push(store(StoreCommand::TakeOut, false)),
                            0 => acts.push(store(StoreCommand::Stop, false)),
                            1 => acts.push(store(StoreCommand::Stop, true)),
                            _ => acts.push(store(StoreCommand::TakeOut, true)),
                        }
                    }
                    let y = 16 + 16 * way as i32;
                    if way != now {
                        s.area(rect(8 * x, y, 32, 16), Act::All(acts));
                    } else {
                        s.icon(x + 4, y, sign::CHECK);
                    }
                }
            }
        }
    }
    // The pages of goods and settlers have their own exit.
    if page == 2 {
        s.exit();
    }
    s.turn(12, Act::Page((page + 1) % 3));
    pattern::CHECKS
}

// --- Statistics ---

fn statistics_menu(s: &mut Sheet) -> usize {
    for (x, y, n, window) in [
        (1, 12, 72, Window::First(Leaf::FoodChain)),
        (6, 12, 73, Window::First(Leaf::MaterialChain)),
        (11, 12, 77, Window::First(Leaf::Idle)),
        (1, 56, 74, Window::Stock),
        (6, 56, 76, Window::Buildings),
        (11, 56, 75, Window::First(Leaf::Settlers)),
        (1, 100, 71, Window::Merchandise),
        (6, 100, 70, Window::Statistics),
    ] {
        s.press(x, y, n, Act::Open(window));
    }
    s.press(12, 104, sign::TURN, Act::Open(Window::MainMenu));
    s.exit();
    pattern::STRIPES
}

fn goods(s: &mut Sheet, count: impl Fn(Good) -> u32) -> usize {
    use Good::*;
    let columns: [&[Good]; 3] = [
        &[Wood, Boards, Stones, Coal, IronOre, Iron, Gold, Coins, Boat],
        &[Shovel, Hammer, Axe, Saw, Scythe, PickAxe, Tongs, Cleaver, RodAndLine],
        &[Fish, Ham, Meat, Grain, Flour, Bread, Sword, ShieldRomans],
    ];
    for (c, column) in columns.into_iter().enumerate() {
        for (i, &g) in column.iter().enumerate() {
            let (x, y) = ([1, 6, 11][c], 16 * i as i32);
            s.good(x, y, g);
            s.write(x + 2, y + 4, &count(g).min(999).to_string());
        }
    }
    s.exit();
    pattern::STRIPES
}

fn people(s: &mut Sheet, count: impl Fn(Job) -> u32) -> usize {
    // Without the sailor, whom the rules do not know.
    let known = HEADS.iter().enumerate().filter(|(i, _)| *i != 1);
    for (n, (i, &job)) in known.enumerate() {
        let (x, y) = ([1, 6, 11][n / 9], 16 * (n as i32 % 9));
        let sum = if job == Job::IronFounder { count(job) + count(Job::Minter) } else { count(job) };
        s.icon(x, y, 9 + i);
        s.tip(s.cx.texts().job(job));
        s.write(x + 2, y + 4, &sum.min(999).to_string());
    }
    s.exit();
    pattern::STRIPES
}

/// How many there are of each building: the pages of the building window with numbers.
fn buildings(s: &mut Sheet, state: &State) -> usize {
    let pages: [&[Site]; 4] = [&SMALL, &LARGE, &LARGEST, &MINES];
    let page = state.page % pages.len();
    for &(kind, x, y) in pages[page] {
        let Some(pic) = house(kind) else { continue };
        let (done, sites) = s.cx.game.buildings(kind);
        match s.cx.game.first_house(kind).filter(|_| s.cx.opt.find_buildings) {
            Some(at) => s.button(x, y, pic, game(Action::GoTo(at))),
            None => s.pic(x, y, pic),
        };
        s.tip(s.cx.texts().building(kind));
        let count = if sites > 0 { format!("{done}+{sites}") } else { done.to_string() };
        let under = s.cx.look.size(pic).h.min(44) - 2;
        let at = rect(8 * x, y + under, 128 - 8 * x, 8);
        s.add(text(at, count, Font::Small).ink(ink(WHITE)));
    }
    s.turn(0, Act::Page((page + 1) % pages.len()));
    s.exit();
    pattern::STRIPES
}

/// What a building needs, and what it makes.
type Link = (Building, &'static [Good], Good);
const FOOD_CHAIN: [Link; 6] = [
    (Building::Fishery, &[], Good::Fish),
    (Building::Farm, &[], Good::Grain),
    (Building::PigFarm, &[Good::Grain], Good::Ham),
    (Building::Slaughterhouse, &[Good::Ham], Good::Meat),
    (Building::Mill, &[Good::Grain], Good::Flour),
    (Building::Bakery, &[Good::Flour], Good::Bread),
];
const MATERIAL_CHAIN: [Link; 8] = [
    (Building::Woodcutter, &[], Good::Wood),
    (Building::Sawmill, &[Good::Wood], Good::Boards),
    (Building::Quarry, &[], Good::Stones),
    (Building::IronSmelter, &[Good::Coal, Good::IronOre], Good::Iron),
    (Building::Mint, &[Good::Coal, Good::Gold], Good::Coins),
    (Building::Metalworks, &[Good::Boards, Good::Iron], Good::Hammer),
    (Building::Armory, &[Good::Coal, Good::Iron], Good::Sword),
    (Building::Shipyard, &[Good::Boards], Good::Boat),
];

fn chain(s: &mut Sheet, links: &[Link]) -> usize {
    let step = 126 / links.len() as i32;
    for (i, &(kind, needs, makes)) in links.iter().enumerate() {
        let y = step * i as i32;
        for (n, &g) in needs.iter().enumerate() {
            s.good(2 * (n + 2 - needs.len()) as i32, y, g);
        }
        if !needs.is_empty() {
            s.icon(4, y + 4, sign::ARROW);
        }
        s.head(6, y, worker(kind));
        // How well they work: from red to green.
        let work = s.cx.game.productivity(kind).filter(|_| s.cx.game.buildings(kind).0 > 0);
        s.icon(8, y, work.map_or(sign::NO_DIAL, |w| sign::DIAL + (10 - w.min(100) as usize / 10)));
        s.icon(10, y + 4, sign::ARROW);
        s.good(12, y, makes);
    }
    s.exit();
    pattern::STRIPES
}

/// The players' shares of land, buildings and strength.
fn comparison(s: &mut Sheet, state: &State) -> usize {
    let aspects = [Statistic::Country, Statistic::Buildings, Statistic::Military];
    let players = s.cx.game.players();
    let period = Period::ALL[state.sub % 4];
    let aspect = state.tab % 4;
    let mut shares = vec![vec![0; STEPS]; players.len()];
    let shown = match aspect {
        0 => &aspects[..],
        n => &aspects[n - 1..n],
    };
    for &of in shown {
        let all: Vec<Vec<u32>> = (0..players.len()).map(|p| s.cx.game.statistics(p, of, period)).collect();
        for step in 0..STEPS {
            let sum: u32 = all.iter().filter_map(|v| v.get(step)).sum();
            for (to, from) in shares.iter_mut().zip(&all) {
                let value = from.get(step).copied().unwrap_or(0) as u64;
                to[step] += (value * 1000 / sum.max(1) as u64) as u32 / shown.len() as u32;
            }
        }
    }
    let pattern = entry(icon(pattern::ALL + aspect));
    s.add(Item::new(rect(0, 0, 112, 100), Kind::Texture { pic: pattern }));
    let curves = players.iter().map(|p| p.color).zip(shares).collect();
    let chart = Chart { curves, min: 0, max: 1000, labels: Vec::new(), font: Font::Small };
    s.add(Item::new(rect(0, 0, 112, 100), Kind::Chart(Box::new(chart))));
    s.icon(14, 0, 88);
    for (i, n) in [69, 64, 62, 63].into_iter().enumerate() {
        // The game's order: everything, land, buildings, strength.
        let i = i as i32;
        s.press(2 * (i % 2), 112 + 16 * (i / 2), n, Act::Tab(i as usize));
        frame_if(s, aspect == i as usize);
    }
    for (i, p) in Period::ALL.into_iter().enumerate() {
        let label = if p.minutes() < 60 { format!("{}M", p.minutes()) } else { format!("{}H", p.minutes() / 60) };
        let at = rect(40 + 32 * (i as i32 % 2), 112 + 16 * (i as i32 / 2), 30, 14);
        let on = state.sub % 4 == i;
        let show = Show::Text(label, Font::Small);
        s.add(Item::new(at, Kind::Button { face: Face::Bare, show, on: false }).act(Act::Sub(i)));
        frame_if(s, on);
    }
    s.exit();
    pattern::STRIPES
}

/// Marks what is chosen.
fn frame_if(s: &mut Sheet, on: bool) {
    if let Some(Item { kind: Kind::Button { on: chosen, .. }, .. }) = s.items.last_mut() {
        *chosen = on;
    }
}

fn production(s: &mut Sheet, state: &State) -> usize {
    use Merchandise as M;
    let kinds = [
        (M::Wood, Good::Wood),
        (M::Boards, Good::Boards),
        (M::Stones, Good::Stones),
        (M::Food, Good::Bread),
        (M::Coal, Good::Coal),
        (M::IronOre, Good::IronOre),
        (M::GoldOre, Good::Gold),
        (M::Iron, Good::Iron),
        (M::Coins, Good::Coins),
        (M::Tools, Good::Hammer),
        (M::Weapons, Good::Sword),
        (M::Boats, Good::Boat),
    ];
    let chosen = state.tab % kinds.len();
    let values = s.cx.game.merchandise(kinds[chosen].0, Period::Hour);
    let most = values.iter().copied().max().unwrap_or(0).max(4);
    let color = [0xC8, 0x30, 0x28];
    let chart = Chart { curves: vec![(color, values)], min: 0, max: most, labels: Vec::new(), font: Font::Small };
    s.add(Item::new(rect(0, 4, 104, 92), Kind::Chart(Box::new(chart))));
    s.write(13, 2, &most.to_string());
    s.write(13, 90, "0");
    s.write(0, 100, "1H");
    for (i, (_, g)) in kinds.into_iter().enumerate() {
        let Some(pic) = good(g) else { continue };
        let i = i as i32;
        s.button(2 * (i % 7), 112 + 16 * (i / 7), pic, Act::Tab(i as usize));
        frame_if(s, chosen == i as usize);
        s.tip(s.cx.texts().good(g));
    }
    s.exit();
    pattern::STRIPES
}

// --- Settings ---

fn settings_menu(s: &mut Sheet) -> usize {
    for (x, y, n, window) in [
        (1, 8, 230, Window::First(Leaf::Food)),
        (6, 8, 231, Window::First(Leaf::Boards)),
        (11, 8, 232, Window::First(Leaf::Coal)),
        (1, 48, 234, Window::Tools),
        (6, 48, 235, Window::Transport),
        (1, 88, 233, Window::Military),
        (6, 88, 298, Window::First(Leaf::Knights)),
        (0, 128, sign::QUIT, Window::EndGame),
        (4, 128, sign::OPTIONS, Window::GameMenu),
        (8, 128, sign::SAVE, Window::Save),
    ] {
        s.press(x, y, n, Act::Open(window));
    }
    // The original has no such window: a builder leads there.
    if let Some(pic) = head(Job::Builder).filter(|_| s.cx.game.rules().build_order) {
        s.button(12, 56, pic, Act::Open(Window::BuildOrder));
        s.tip(s.cx.own(Word::BuildingSequence));
    }
    s.press(12, 104, sign::TURN, Act::Open(Window::First(Leaf::Statistics)));
    s.exit();
    pattern::BROWN
}

/// A slider for how much of a good goes to a building.
type Goes = (Good, Building);
const FOOD: [Goes; 4] = [
    (Good::Fish, Building::GraniteMine),
    (Good::Fish, Building::CoalMine),
    (Good::Fish, Building::IronMine),
    (Good::Fish, Building::GoldMine),
];
const BOARDS: [Goes; 5] = [
    (Good::Boards, Building::Headquarters),
    (Good::Boards, Building::Shipyard),
    (Good::Boards, Building::Metalworks),
    (Good::Iron, Building::Metalworks),
    (Good::Iron, Building::Armory),
];
const COAL: [Goes; 5] = [
    (Good::Coal, Building::IronSmelter),
    (Good::Coal, Building::Mint),
    (Good::Coal, Building::Armory),
    (Good::Grain, Building::PigFarm),
    (Good::Grain, Building::Mill),
];

/// What a building makes, or stands for.
fn sign_of(kind: Building) -> Good {
    match kind {
        Building::GraniteMine => Good::Stones,
        Building::CoalMine => Good::Coal,
        Building::IronMine => Good::IronOre,
        Building::GoldMine => Good::Gold,
        Building::Shipyard => Good::Boat,
        Building::Metalworks => Good::Hammer,
        Building::Armory => Good::Sword,
        Building::IronSmelter => Good::Iron,
        Building::Mint => Good::Coins,
        Building::PigFarm => Good::Ham,
        Building::Mill => Good::Flour,
        _ => Good::Shovel,
    }
}

fn shares(s: &mut Sheet, list: &[Goes]) -> usize {
    let settings = s.cx.game.settings();
    let normal = s.cx.game.default_settings();
    let mut y = 4;
    let mut last = None;
    for &(g, to) in list {
        if last != Some(g) {
            y += if last.is_some() { 8 } else { 0 };
            if g == Good::Fish {
                for (i, food) in [Good::Fish, Good::Meat, Good::Bread].into_iter().enumerate() {
                    s.good(2 * i as i32, 0, food);
                }
                y = 24;
            } else {
                s.good(0, y, g);
            }
        }
        last = Some(g);
        if to == Building::Headquarters {
            s.icon(3, y, 12);
        } else {
            s.head(3, y, worker(to));
            s.good(5, y, sign_of(to));
        }
        let value = settings.distribution.iter().find(|x| (x.good, x.to) == (g, to)).map_or(0, |x| x.value);
        s.slider(8, y + 4, Setting::Share(g, to), value, 10);
        y += 20;
    }
    let all = normal.distribution.iter().filter(|x| list.contains(&(x.good, x.to)));
    let acts = all.map(|x| game(Action::Set(Setting::Share(x.good, x.to), x.value))).collect();
    s.press(0, 128, sign::DEFAULTS, Act::All(acts));
    s.exit();
    pattern::BROWN
}

fn tools(s: &mut Sheet) -> usize {
    use crate::game::TOOLS;
    let order = [
        Good::Shovel,
        Good::Hammer,
        Good::Axe,
        Good::Saw,
        Good::Scythe,
        Good::PickAxe,
        Good::Tongs,
        Good::Cleaver,
        Good::RodAndLine,
    ];
    let (now, normal) = (s.cx.game.settings().tools, s.cx.game.default_settings().tools);
    let mut acts = Vec::new();
    for (i, g) in order.into_iter().enumerate() {
        let Some(n) = TOOLS.iter().position(|t| *t == g) else { continue };
        let y = 14 * i as i32;
        s.good(1, y, g);
        s.slider(4, y + 4, Setting::Tool(n as u8), now[n], 10);
        acts.push(game(Action::Set(Setting::Tool(n as u8), normal[n])));
    }
    s.press(0, 128, sign::DEFAULTS, Act::All(acts));
    s.exit();
    pattern::BROWN
}

/// The cargo that is carried first stands at the top of a winding stair.
fn transport(s: &mut Sheet, state: &State) -> usize {
    let picture = |c: Cargo| {
        Some(match c {
            Cargo::Coins => Good::Coins,
            Cargo::Weapons => Good::Sword,
            Cargo::Iron => Good::Iron,
            Cargo::Gold => Good::Gold,
            Cargo::IronOre => Good::IronOre,
            Cargo::Coal => Good::Coal,
            Cargo::Boards => Good::Boards,
            Cargo::Stones => Good::Stones,
            Cargo::Wood => Good::Wood,
            Cargo::Food => Good::Bread,
            Cargo::Tools => Good::Hammer,
            Cargo::Boats => Good::Boat,
            Cargo::Beer | Cargo::Water | Cargo::Leather => return None,
        })
    };
    let all: Vec<Cargo> =
        s.cx.pending_order.map_or_else(|| s.cx.game.settings().transport, |o| o.to_vec());
    // What the first game lacks keeps its place unseen.
    let known: Vec<Cargo> = all.iter().copied().filter(|&c| picture(c).is_some()).collect();
    let chosen = state.pick.filter(|&n| n < known.len());
    for (i, &c) in known.iter().enumerate() {
        let (step, i) = (10 * i as i32, i as i32);
        let x = [4, 6, 8, 10, 12, 10, 8, 6][i as usize % 8];
        let Some((g, pic)) = picture(c).and_then(|g| Some((g, good(g)?))) else { continue };
        s.button(x, step, pic, Act::Pick(i as usize));
        frame_if(s, chosen == Some(i as usize));
        s.tip(s.cx.texts().good(g));
    }
    let last = known.len().saturating_sub(1);
    let moved = |from: usize, to: usize| {
        let mut order = known.clone();
        let c = order.remove(from);
        order.insert(to, c);
        let mut order = order.into_iter();
        let whole = all.iter().map(|&c| picture(c).and_then(|_| order.next()).unwrap_or(c)).collect();
        Act::All(vec![game(Action::SetTransport(whole)), Act::Pick(to)])
    };
    for (i, y) in [16, 36, 56, 76].into_iter().enumerate() {
        let act = chosen.map(|n| match i {
            0 => (n, 0),
            1 => (n, n.saturating_sub(1)),
            2 => (n, (n + 1).min(last)),
            _ => (n, last),
        });
        let act = act.filter(|(from, to)| from != to).map_or(Act::Nothing, |(from, to)| moved(from, to));
        s.press(1, y, sign::TO_TOP + i, act);
    }
    let normal = s.cx.game.default_settings().transport;
    s.press(0, 128, sign::DEFAULTS, game(Action::SetTransport(normal)));
    s.exit();
    pattern::BROWN
}

/// Lines of the list of buildings that fit on a page.
const ORDER_LINES: usize = 10;

/// The order in which building sites get their material. The original has no such window; it is
/// like the one for the transport.
fn build_order(s: &mut Sheet, state: &State) -> usize {
    let now = s.cx.pending_sites.cloned().unwrap_or_else(|| s.cx.game.build_order());
    let known: Vec<Building> = now.order.iter().copied().filter(|b| s.cx.game.may_build(*b)).collect();
    let set = |custom: bool, order: &[Building]| {
        game(Action::SetBuildOrder { custom, order: whole_order(order, &now) })
    };
    let word = if now.custom { Word::ByList } else { Word::ByAge };
    let words = s.cx.look.wrap(Font::Small, s.cx.own(word), 120);
    s.lines(2, words.iter().map(String::as_str).take(2));
    s.area(rect(0, 0, 128, 22), set(!now.custom, &known));
    let pages = known.len().div_ceil(ORDER_LINES).max(1);
    let page = state.page % pages;
    let chosen = state.pick.filter(|&n| n < known.len());
    for (i, b) in known.iter().enumerate().skip(page * ORDER_LINES).take(ORDER_LINES) {
        let y = 25 + 10 * (i - page * ORDER_LINES) as i32;
        let mark = if chosen == Some(i) { ">" } else { "" };
        s.write(4, y, &format!("{mark}{}", s.cx.texts().building(*b)));
        s.area(rect(32, y - 1, 96, 10), Act::Pick(i));
    }
    let last = known.len().saturating_sub(1);
    let moved = |from: usize, to: usize| {
        let mut order = known.clone();
        let b = order.remove(from);
        order.insert(to, b);
        Act::All(vec![set(now.custom, &order), Act::Page(to / ORDER_LINES), Act::Pick(to)])
    };
    for (i, y) in [26, 46, 66, 86].into_iter().enumerate() {
        let act = chosen.map(|n| match i {
            0 => (n, 0),
            1 => (n, n.saturating_sub(1)),
            2 => (n, (n + 1).min(last)),
            _ => (n, last),
        });
        let act = act.filter(|(from, to)| from != to).map_or(Act::Nothing, |(from, to)| moved(from, to));
        s.press(1, y, sign::TO_TOP + i, act);
    }
    s.press(0, 128, sign::DEFAULTS, set(now.custom, &now.usual));
    if pages > 1 {
        s.turn(8, Act::Page((page + 1) % pages));
    }
    s.exit();
    pattern::BROWN
}

/// How strong the houses are held, from the border inwards. The game has five words for it.
fn garrisons(s: &mut Sheet) -> usize {
    let settings = s.cx.game.settings();
    let zones = [Military::Border, Military::Harbors, Military::Center, Military::Interior];
    // The middle of each word's share of the scale.
    const STEPS: [u8; 5] = [0, 3, 5, 8, 10];
    for (i, zone) in zones.into_iter().enumerate() {
        let y = 4 + 30 * i as i32;
        let value = s.cx.now(Setting::Military(zone), settings.military[zone as usize]);
        let step = (0..STEPS.len()).min_by_key(|&n| STEPS[n].abs_diff(value)).unwrap_or(0);
        s.icon(0, y, 229 - i);
        let to = |n: usize| game(Action::Set(Setting::Military(zone), STEPS[n]));
        s.press(5, y + 1, sign::MINUS, if step > 0 { to(step - 1) } else { Act::Nothing });
        s.press(8, y + 1, sign::PLUS, if step < 4 { to(step + 1) } else { Act::Nothing });
        let words = s.cx.look.first.as_ref().and_then(|t| t.0.get(&format!("CASTLETEXT{step}")));
        let word = words.map_or(format!("{}/5", step + 1), |w| w.trim().to_string());
        s.write(5, y + 19, &word);
    }
    s.exit();
    pattern::BROWN
}

fn knights(s: &mut Sheet, own: First) -> usize {
    let settings = s.cx.game.settings();
    // How many of the new settlers become knights.
    s.icon(1, 4, 29);
    let setting = Setting::Military(Military::Recruits);
    s.slider(4, 8, setting, settings.military[Military::Recruits as usize], 10);
    // Train 1, 5, 20 or 100.
    s.icon(1, 28, 300);
    let y = 28;
    for (i, n) in [1, 5, 20, 100].into_iter().enumerate() {
        let (x, y) = (1 + 2 * (i as i32 % 2), y + 16 * (i as i32 / 2));
        let act = if own.knights > 0 { game(Action::CallKnights(n)) } else { Act::Nothing };
        s.area(rect(8 * x, y, 16, 16), act);
    }
    s.write(6, 40, &own.knights.to_string());
    // How many of a house take part in an attack.
    let attackers = Setting::Military(Military::Attackers);
    s.icon(1, 68, 301);
    s.slider(6, 80, attackers, settings.military[Military::Attackers as usize], 4);
    s.icon(1, 108, 33);
    s.write(3, 112, &format!("{}%", own.morale));
    s.good(8, 108, Good::Coins);
    s.write(10, 112, &own.gold.to_string());
    s.exit();
    pattern::BROWN
}

// --- Messages and the program ---

/// One message at a time, the oldest first.
fn message(s: &mut Sheet) -> usize {
    let Some(m) = s.cx.game.messages().into_iter().next() else {
        s.exit();
        return pattern::WAVES;
    };
    let lines: Option<Vec<u16>> = match &m.news {
        News::Attacked => Some(vec![100, 101]),
        News::Lost(_) => Some(vec![102, 103, 104]),
        News::Captured(_) => Some(vec![105, 106]),
        News::MineExhausted(_) => Some(vec![107, 108, 109]),
        News::Occupied(_) => Some(vec![110, 111, 112]),
        News::StoreReady(_) => Some(vec![113, 114]),
        News::LandLost(_) => Some(vec![115, 116, 117, 118, 119]),
        News::Emergency(true) => Some(vec![121, 122, 123]),
        News::Emergency(false) => Some(vec![125, 126, 127]),
        News::NotSaved(1) => Some(vec![140, 142, 143]),
        News::NotSaved(_) => Some(vec![141, 142, 143]),
        News::Found(Some(what)) => {
            use wusel_formats_s2::map::Resource::*;
            match what {
                Gold => Some(vec![128, 129]),
                Iron => Some(vec![128, 130]),
                Coal => Some(vec![128, 131]),
                Granite => Some(vec![128, 132]),
                _ => None,
            }
        }
        _ => None,
    };
    let picture = match &m.news {
        News::Occupied(b)
        | News::Captured(b)
        | News::Lost(b)
        | News::LandLost(b)
        | News::StoreReady(b)
        | News::MineExhausted(b)
        | News::NewBuilding(b) => house(*b),
        News::Found(_) => head(Job::Geologist),
        News::NoFish => house(Building::Fishery),
        News::NoStone => house(Building::Quarry),
        _ => None,
    };
    match lines {
        Some(lines) => s.own(10, lines),
        None => {
            let text = words_of(s.cx, &m.news);
            let lines = s.cx.look.wrap(Font::Small, &text, 124);
            s.lines(10, lines.iter().take(7).map(String::as_str));
        }
    }
    if let Some(pic) = picture {
        let size = s.cx.look.size(pic);
        s.pic((16 - size.w / 8) / 2, 66 + (56 - size.h).max(0) / 2, pic);
    }
    if let Some(at) = m.at {
        s.press(0, 128, 91, game(Action::GoTo(at)));
    }
    s.press(14, 128, sign::CHECK, Act::All(vec![Act::Close, game(Action::DeleteMessage(m.id))]));
    pattern::WAVES
}

fn map(mut s: Sheet, state: &State) -> Layout {
    let layers = Layers { territory: state.flag(0), houses: state.flag(1), roads: state.flag(2), square: 0 };
    let outline = s.cx.game.outline(layers);
    // As large as fits, with the world's own proportions; a node is 32 wide and 20 high.
    let (w, h) = (outline.columns() * 32, outline.height.max(1) as i32 * 20);
    let (w, h) = if w * 128 > h * 128 { (128, h * 128 / w) } else { (w * 128 / h, 128) };
    s.add(crate::item::fill(rect(0, 0, 128, 128), [0, 0, 0, 255]));
    s.add(Item::new(rect((128 - w) / 2, (128 - h) / 2, w, h), Kind::Map { outline, square: false }));
    s.press(0, 128, if layers.territory { 1 } else { 0 }, Act::Flip(0));
    s.press(4, 128, if layers.roads { 3 } else { 4 }, Act::Flip(2));
    s.press(8, 128, if layers.houses { 5 } else { 6 }, Act::Flip(1));
    s.exit();
    s.done(pattern::STRIPES)
}

fn options(s: &mut Sheet) -> usize {
    let sound = s.cx.game.sound();
    let music = s.cx.look.first.as_ref().map_or(String::new(), |t| {
        t.0.get("STATTEXT55A").map_or(String::new(), |t| t.trim().to_string())
    });
    let volumes = [
        (music, sound.music, Action::ToggleMusic, Setting::MusicVolume, sound.music_volume),
        (s.cx.own(Word::Sounds).into(), sound.effects, Action::ToggleEffects, Setting::EffectVolume, sound.effect_volume),
    ];
    for (i, (name, on, act, setting, value)) in volumes.into_iter().enumerate() {
        let y = 8 + 36 * i as i32;
        s.write(0, y + 4, &name);
        let check = s.press(13, y, sign::CHECK, game(act));
        if !on && let Kind::Button { show, .. } = &mut check.kind {
            *show = Show::Pic(entry(icon(sign::MINUS)));
        }
        s.slider(4, y + 20, setting, value.min(100), 100);
    }
    s.press(6, 82, sign::LOAD, Act::Open(Window::Load));
    if !s.cx.texts().keys.is_empty() {
        s.add(Item::new(rect(16, 108, 96, 14), Kind::Button {
            face: Face::Bare,
            show: Show::Text(s.cx.t(182).to_string(), Font::Small),
            on: false,
        }))
        .act = Act::Open(Window::Keyboard);
    }
    s.turn(0, Act::Open(Window::MainMenu));
    s.exit();
    pattern::WAVES
}

fn saves(s: &mut Sheet, h: i32) {
    let rows: Vec<_> = s.cx.game.saves().into_iter().map(|g| vec![g.name]).collect();
    if rows.is_empty() {
        s.lines(h / 2, [s.cx.own(Word::NoSaves)]);
        return;
    }
    let list = Kind::List { head: Vec::new(), widths: vec![124], rows };
    s.add(Item::new(rect(0, 0, 128, h), list));
}

fn save(s: &mut Sheet, state: &State) -> usize {
    saves(s, 92);
    s.add(Item::new(rect(0, 98, 128, 16), Kind::Edit { text: state.text.clone() }));
    let name = state.text.trim().to_string();
    let act = Act::All(vec![Act::Close, game(Action::Save(name.clone()))]);
    s.press(0, 128, sign::SAVE, act).off = name.is_empty();
    s.exit();
    pattern::WAVES
}

fn load(s: &mut Sheet, state: &State) -> usize {
    saves(s, 92);
    let pick = state.pick.and_then(|i| s.cx.game.saves().into_iter().nth(i));
    if let Some(g) = &pick {
        s.write(0, 98, &g.map);
        s.write(0, 110, &g.date);
    }
    let act = pick.map_or(Act::Nothing, |g| Act::All(vec![Act::Close, game(Action::Load(g.name))]));
    let off = act == Act::Nothing;
    s.press(0, 128, sign::LOAD, act).off = off;
    s.exit();
    pattern::WAVES
}

fn end(s: &mut Sheet) -> usize {
    s.own(20, [37, 38, 39]);
    s.press(6, 66, sign::QUIT, Act::All(vec![Act::Close, game(Action::Quit)]));
    s.press(0, 128, sign::SAVE, Act::Open(Window::Save));
    s.exit();
    pattern::WAVES
}

/// Keys on the screen, for controllers.
fn letters(s: &mut Sheet, state: &State) -> usize {
    s.add(Item::new(rect(0, 0, 128, 16), Kind::Edit { text: state.text.clone() }));
    let key = |s: &mut Sheet, x: i32, y: i32, w: i32, text: &str, act: Act| {
        let show = Show::Text(text.to_string(), Font::Small);
        s.add(Item::new(rect(x, y, w, 14), Kind::Button { face: Face::Bare, show, on: false }).act(act));
    };
    for (i, c) in ('A'..='Z').chain('0'..='9').enumerate() {
        let i = i as i32;
        key(s, 18 * (i % 7) + 1, 22 + 16 * (i / 7), 16, &c.to_string(), Act::Letter(c));
    }
    key(s, 20, 118, 40, "-", Act::Letter(' '));
    key(s, 64, 118, 40, "UNDO", Act::Erase);
    s.press(14, 128, sign::CHECK, Act::Done);
    pattern::WAVES
}

fn page(s: &mut Sheet, body: &str) -> usize {
    let lines = s.cx.look.wrap(Font::Small, body.trim_end(), 104);
    let kind = Kind::Page { lines, font: Font::Small, ink: ink(GREEN), even: None };
    s.add(Item::new(rect(0, 0, 128, 124), kind));
    s.exit();
    pattern::WAVES
}
