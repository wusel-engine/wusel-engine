// SPDX-License-Identifier: GPL-3.0-or-later

//! The first game's windows.

use super::{GREEN, HEADS, INSIDE, SLIDER, WINDOW, entry, good, head, house};
use crate::{
    game::{
        Action, Building, First, Garrison, Good, House, Inside, Job, Kept, Layers, Military, News, Outline, Point,
        Setting, Size, Sought, Store, StoreCommand, Work,
    },
    geom::{Rect, rect},
    item::{Act, Around, Chart, Face, Item, Kind, Show, State, text},
    layout::{Group, Layout},
    look::{Font, Pic},
    paint::ink,
    window::{Ctx, Leaf, Window, game},
    windows::{extras::whole_order, post::words_of, system::ROWS},
    words::Word,
};
use std::sync::Arc;
use wusel_formats_s1::content::icon;
use wusel_formats_s2::content::io::ButtonColor;
use wusel_formats_s2::Image;

/// Patterns behind the windows, by the number of their icon.
mod pattern {
    pub const STRIPES: usize = 129;
    pub const SITE: usize = 131;
    pub const ALL: usize = 132;
    /// Of the first good; the others follow.
    pub const GOODS: usize = 138;
    pub const WAVES: usize = 310;
    pub const BROWN: usize = 311;
    pub const CHECKS: usize = 312;
}

/// Icons with a meaning, by their numbers.
pub(super) mod sign {
    pub const EXIT: usize = 60;
    pub const TURN: usize = 61;
    /// The first good.
    pub const GOODS: usize = 34;
    pub const SHARE_AXIS: usize = 88;
    pub const TIME_AXIS: usize = 89;
    pub const AXIS: usize = 90;
    pub const CHOSEN: usize = 106;
    pub const UNKNOWN: usize = 130;
    /// From empty to full, and without a needle.
    pub const FULL: usize = 188;
    /// From too little to too much, and without a needle.
    pub const BALANCE: usize = 200;
    pub const MINUS: usize = 220;
    pub const PLUS: usize = 221;
    pub const ATTACK: usize = 222;
    pub const SAVE: usize = 224;
    pub const LOAD: usize = 225;
    pub const TO_TOP: usize = 237;
    pub const DOOR: usize = 281;
    pub const OPTIONS: usize = 285;
    pub const QUIT: usize = 286;
    pub const CHECK: usize = 288;
    pub const DEFAULTS: usize = 295;
    pub const GOODS_ORDERS: usize = 296;
    pub const PEOPLE_ORDERS: usize = 297;
    pub const FACES: usize = 307;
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

    /// Icons by their numbers, with their places in pixels.
    fn icons(&mut self, list: &[(usize, i32, i32)]) {
        for &(n, x, y) in list {
            let pic = entry(icon(n));
            let size = self.cx.look.size(pic);
            self.add(Item::new(rect(x, y, size.w, size.h), Kind::Pic { pic, tint: [255; 3] }));
        }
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

    /// Lines of the game's own text from a column on, with the blanks they begin with.
    fn own(&mut self, x: i32, y: i32, numbers: impl IntoIterator<Item = u16>) {
        let texts = self.cx.look.first.as_ref();
        for (i, n) in numbers.into_iter().enumerate() {
            let line = texts.map_or(String::new(), |t| t.raw_line(n).to_string());
            self.write(x, y + 10 * i as i32, &line);
        }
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

/// What windows are filled with, brown.
pub fn filling() -> Pic {
    entry(icon(pattern::BROWN))
}

pub fn build(window: Window, cx: &Ctx, state: &State) -> Layout {
    let mut s = Sheet::new(cx);
    let own = || cx.game.first().unwrap_or_default();
    let background = match window {
        Window::Node(at) => place(&mut s, at, state),
        Window::House(at) => match cx.game.house(at) {
            Some(house) => inside(&mut s, &house, state),
            None => pattern::CHECKS,
        },
        Window::Demolish(at) => demolish(&mut s, at),
        Window::Map => return map(s, state),
        Window::Letters if cx.is_small() => return board(cx, state),
        Window::Asked => return asked(cx),
        Window::MainMenu => settings_menu(&mut s),
        Window::Tools => tools(&mut s),
        Window::Transport => order_of_goods(&mut s, state, own().transport, false),
        Window::First(Leaf::Evacuation) => order_of_goods(&mut s, state, own().evacuation, true),
        Window::Distribution | Window::First(Leaf::Food) => shares(&mut s, &FOOD),
        Window::First(Leaf::Boards) => shares(&mut s, &BOARDS),
        Window::First(Leaf::Coal) => shares(&mut s, &COAL),
        Window::Military => garrisons(&mut s, &own()),
        Window::First(Leaf::Knights) => knights(&mut s, &own()),
        Window::First(Leaf::Statistics) => statistics_menu(&mut s),
        Window::Stock => goods(&mut s, |g| cx.game.stock().count(Kept::Good(g))),
        Window::First(Leaf::Settlers) => settlers(&mut s, own().sailors),
        Window::First(Leaf::Idle) => idle(&mut s, own().knights),
        Window::Buildings | Window::Productivity => buildings(&mut s, state),
        Window::First(Leaf::FoodChain) => chain(&mut s, FOOD_CHAIN, &FOOD_DIALS),
        Window::First(Leaf::MaterialChain) => chain(&mut s, MATERIAL_CHAIN, &MATERIAL_DIALS),
        Window::Statistics => comparison(&mut s, state),
        Window::First(Leaf::Faces) => faces(&mut s, state),
        Window::First(Leaf::Seek) => seek(&mut s, state),
        Window::Merchandise => production(&mut s, state),
        Window::Post => message(&mut s),
        Window::First(Leaf::Ground(at)) => ground(&mut s, at),
        Window::GameMenu | Window::Music => options(&mut s),
        Window::Save => save(&mut s, state),
        Window::Load => load(&mut s, state),
        Window::EndGame => end(&mut s),
        Window::Letters => letters(&mut s, state),
        Window::Mission => page(&mut s, &cx.game.mission().map_or(String::new(), |m| m.whole())),
        Window::Keyboard => page(&mut s, cx.key_help),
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
        | Window::Lesson
        | Window::Economy
        | Window::Extra(_) => {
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
    (Building::GraniteMine, 2, 8),
    (Building::CoalMine, 8, 8),
    (Building::IronMine, 4, 77),
    (Building::GoldMine, 10, 77),
];

fn place(s: &mut Sheet, at: Point, state: &State) -> usize {
    let node = s.cx.game.node(at);
    if let Some(attack) = node.attack {
        let most = attack.soldiers as i32;
        let offer = i32::from(attack.offer.max(1)).min(most);
        let count = if state.count == 0 { offer } else { state.count.clamp(most.min(1), most) };
        s.pic(4, 14, house(Building::Barracks).unwrap_or(Pic::White));
        s.pic(9, 6, house(Building::Woodcutter).unwrap_or(Pic::White));
        // Those near, and with them those far, very far and farthest away.
        let mut n = 0;
        for (i, more) in attack.groups.into_iter().enumerate() {
            n += i32::from(more);
            let x = 4 * i as i32;
            s.press(x, 62, 216 + i, Act::Count(n)).off = n == 0;
            s.write(x + 1, 82, &more.to_string());
        }
        s.press(3, 102, sign::MINUS, Act::Count((count - 1).max(1))).off = count <= 1;
        s.lines(106, [count.to_string().as_str()]);
        s.press(11, 102, sign::PLUS, Act::Count(count + 1)).off = count >= most;
        let strong = s.cx.game.settings().military[Military::Defence as usize] >= 2;
        let action = Action::Attack { at, soldiers: count as u16, strong, by_sea: false };
        s.press(0, 128, sign::ATTACK, Act::All(vec![Act::Close, game(action)])).off = most == 0;
        s.exit();
        return pattern::WAVES;
    }
    if let Some(flag) = node.flag {
        let me = s.cx.game.me() % 4;
        s.own(0, 4, [62]);
        s.pic(8, 40, entry(1378 + 4 * me));
        // Where roads begin: west, northwest and so on.
        const ENDS: [(i32, i32); 6] = [(3, 44), (5, 24), (9, 24), (11, 44), (9, 64), (5, 64)];
        for ((x, y), _) in ENDS.into_iter().zip(flag.roads).filter(|(_, road)| *road) {
            s.icon(x, y, sign::CHECK);
        }
        s.press(7, 100, 28, Act::All(vec![Act::Close, game(Action::CallGeologist(at))]));
        s.tip(s.cx.texts().job(Job::Geologist));
        s.exit();
        return pattern::CHECKS;
    }
    // In place of a building of his own the player builds with a special click only, so that none burns by mistake.
    let instead = node.site.is_none() && node.instead.is_some();
    let pages: &[&[Site]] = match node.site.or(node.instead) {
        Some(Size::Mine) => &[&MINES],
        Some(Size::Hut) => &[&SMALL],
        Some(_) if s.cx.opt.largest_first => &[&LARGE, &LARGEST, &SMALL],
        Some(_) => &[&SMALL, &LARGE, &LARGEST],
        None => &[],
    };
    let small = if s.cx.opt.largest_first { 2 } else { 0 };
    let page = state.page.min(pages.len().saturating_sub(1));
    for &(kind, x, y) in pages.get(page).copied().unwrap_or_default() {
        let Some(pic) = house(kind).filter(|_| s.cx.game.may_build(kind)) else { continue };
        let act = Act::All(vec![Act::Close, game(Action::Build(at, kind))]);
        let item = s.button(x, y, pic, if instead { Act::Nothing } else { act.clone() });
        item.special = act;
        s.tip(s.cx.texts().building(kind));
    }
    let mine = node.site == Some(Size::Mine);
    if node.free_for_flag && (mine || pages.len() < 2 || page == small) {
        let me = s.cx.game.me() % 4;
        let (x, y) = if mine { (2, 114) } else { (8, 108) };
        s.button(x, y, entry(1378 + 4 * me), Act::All(vec![Act::Close, game(Action::SetFlag(at))]));
    }
    if pages.len() > 1 {
        s.turn(0, Act::Page((page + 1) % pages.len()));
    }
    // The original has the panel's button for that only.
    if s.cx.opt.direct_windows {
        s.exit();
    }
    pattern::SITE
}

fn demolish(s: &mut Sheet, at: Point) -> usize {
    if let Some(h) = s.cx.game.house(at) {
        let pic = house(h.kind).unwrap_or(Pic::White);
        let size = s.cx.look.size(pic);
        s.pic((16 - size.w / 8) / 2, 4, pic);
    }
    s.own(0, 76, [150, 151, 152]);
    let act = Act::All(vec![Act::Close, game(Action::Demolish(at))]);
    s.button(6, 106, entry(1756), act);
    s.exit();
    pattern::CHECKS
}

/// How much of the ores and stone lies in the ground, in the game's own words.
fn ground(s: &mut Sheet, at: Point) -> usize {
    s.icon(7, 10, 28);
    s.own(0, 30, [0]);
    let found = s.cx.game.deposits(at);
    let ores = [Good::Gold, Good::IronOre, Good::Coal, Good::Stones];
    for (i, (g, amount)) in ores.into_iter().zip(found).enumerate() {
        let y = 50 + 20 * i as i32;
        s.good(1, y, g);
        s.own(3, y + 4, [1 + amount.min(9) as u16]);
    }
    s.exit();
    pattern::STRIPES
}

// --- Buildings ---

fn inside(s: &mut Sheet, h: &House, state: &State) -> usize {
    let pic = house(h.kind).unwrap_or(Pic::White);
    let size = s.cx.look.size(pic);
    let middle = (16 - size.w / 8) / 2;
    match &h.inside {
        Inside::Site { boards, stones } => {
            s.own(2, 4, [56, 57]);
            s.pic(middle, 40, pic);
            for (i, (g, m)) in [(Good::Boards, boards), (Good::Stones, stones)].into_iter().enumerate() {
                let y = 92 + 18 * i as i32;
                for n in 0..m.stored.min(8) as i32 {
                    s.good(2 * n, y, g);
                }
            }
        }
        // (only in matches with others than its own goods)
        Inside::Materials(_) => {}
        Inside::Work(work) => workshop(s, h.kind, work, middle, pic),
        Inside::Soldiers(g) => garrison(s, g, middle, pic),
        Inside::Store(store) => return stock(s, h.at, store, state),
    }
    if s.cx.opt.chains {
        s.press(0, 128, sign::UNKNOWN, game(Action::Chains(Some(h.kind))));
        s.tip(s.cx.own(Word::Chains));
    }
    s.exit();
    pattern::CHECKS
}

fn workshop(s: &mut Sheet, kind: Building, work: &Work, middle: i32, pic: Pic) {
    let mine = matches!(
        kind,
        Building::GraniteMine | Building::CoalMine | Building::IronMine | Building::GoldMine
    );
    if mine {
        s.own(1, 14, [58, 59]);
        s.write(6, 38, &format!("{}%", work.productivity.unwrap_or(0)));
        s.pic(middle, 60, pic);
        if work.occupied {
            s.head(10, 75, worker(kind));
        }
        // What there is to eat stands on both sides.
        let food = work.needs.iter().flat_map(|n| (0..n.stored).map(|_| n.good));
        for (i, g) in food.take(8).enumerate() {
            let i = i as i32;
            s.good(if i % 2 == 0 { 1 } else { 13 }, 74 + 16 * (i / 2), g);
        }
        return;
    }
    s.own(1, 4, [63, 64]);
    let size = s.cx.look.size(pic);
    s.pic(middle, (54 - size.h / 2).max(30), pic);
    if work.occupied {
        s.head(1, 36, worker(kind));
    }
    // A row for each good, in the middle; a line where there is nothing.
    for (row, need) in work.needs.iter().enumerate() {
        let (n, y) = (need.stored.min(8) as i32, 90 + 20 * row as i32);
        for i in 0..n {
            s.good(8 - n + 2 * i, y, need.good);
        }
        if n == 0 {
            s.icon(7, y, sign::MINUS);
        }
    }
    if let Some(percent) = work.productivity.filter(|_| s.cx.opt.percentages) {
        s.lines(132, [format!("{percent}%").as_str()]);
    }
}

/// Who works in a building.
fn worker(kind: Building) -> Job {
    use wusel_formats_s2::content::Building::*;
    let Some(kind) = kind.own() else { return Job::Helper };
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
    let size = s.cx.look.size(pic);
    s.pic(middle, (46 - size.h).max(0), pic);
    for i in 0..g.coins.min(8) as i32 {
        s.good(if i % 2 == 0 { 1 } else { 13 }, 24 + 16 * (i / 2), Good::Coins);
    }
    s.own(3, 58, [61]);
    for (i, soldier) in g.soldiers.iter().take(12).enumerate() {
        let i = i as i32;
        s.icon(3 + 4 * (i % 3), 72 + 16 * (i / 3), 29 + soldier.rank.min(4) as usize);
    }
}

/// Goods, settlers, and what comes in or goes out: three pages.
fn stock(s: &mut Sheet, at: Point, store: &Store, state: &State) -> usize {
    let page = state.page % 3;
    match page {
        0 => _ = goods(s, |g| store.stock.count(Kept::Good(g))),
        1 => {
            // Those who stay for the castle's defence stand on the next page.
            let stay = stay(s, store);
            let count = |job| store.stock.count(Kept::Job(job));
            people(s, |job| match HEADS[RANKS..].iter().position(|j| *j == job) {
                Some(rank) => count(job) - stay[rank],
                None if job == Job::Helper => 0,
                None => count(job),
            });
            s.icon(11, 112, sign::UNKNOWN);
            s.write(13, 116, &count(Job::Helper).to_string());
            s.exit();
        }
        _ => orders(s, at, store),
    }
    s.turn(12, Act::Page((page + 1) % 3));
    pattern::CHECKS
}

/// Where the knights begin among the [`HEADS`].
const RANKS: usize = 20;

/// How many knights of each rank guard the castle, the weakest first.
fn stay(s: &Sheet, store: &Store) -> [u32; 5] {
    let mut left = if store.reserve.is_some() { s.cx.game.first().map_or(0, |f| f.castle_knights.into()) } else { 0 };
    std::array::from_fn(|rank| {
        let n = store.stock.count(Kept::Job(HEADS[RANKS + rank])).min(left);
        left -= n;
        n
    })
}

/// What comes into a store, stays out or leaves it, and who guards the castle.
fn orders(s: &mut Sheet, at: Point, store: &Store) {
    let goods = store.stock.items.iter().filter(|i| matches!(i.0, Kept::Good(_)));
    let goods: Vec<Kept> = goods.map(|i| i.0).collect();
    let people = store.stock.items.iter().filter(|i| matches!(i.0, Kept::Job(_)));
    let people: Vec<Kept> = people.map(|i| i.0).collect();
    for (y, sheet, list) in [(16, sign::GOODS_ORDERS, goods), (80, sign::PEOPLE_ORDERS, people)] {
        s.icon(4, y, sheet);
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
            let y = y + 16 * way as i32;
            let act = if way == now { Act::Nothing } else { Act::All(acts) };
            let switch = s.press(9, y, if way == now { sign::CHECK } else { sign::MINUS }, act.clone());
            switch.special = act;
        }
    }
    if store.reserve.is_some() {
        for (rank, n) in stay(s, store).into_iter().enumerate() {
            let y = 96 - 20 * rank as i32;
            s.icon(12, y, 29 + rank);
            s.write(14, y + 4, &n.to_string());
        }
    }
    s.exit();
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
    let columns: [&[Good]; 3] = [
        &[
            Good::Wood,
            Good::Boards,
            Good::Boat,
            Good::Stones,
            Good::Coal,
            Good::IronOre,
            Good::Iron,
            Good::Gold,
            Good::Coins,
        ],
        &[
            Good::Shovel,
            Good::Hammer,
            Good::Axe,
            Good::Saw,
            Good::Scythe,
            Good::PickAxe,
            Good::Tongs,
            Good::Cleaver,
            Good::RodAndLine,
        ],
        &[
            Good::Sword,
            Good::ShieldRomans,
            Good::Fish,
            Good::Ham,
            Good::Meat,
            Good::Grain,
            Good::Flour,
            Good::Bread,
        ],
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

/// Heads in three columns, as their icons: carrier, sailor, digger, builder and knights, those
/// who gather and work, those who make food and more.
const PEOPLE: [&[usize]; 3] = [
    &[9, 10, 11, 12, 33, 32, 31, 30, 29],
    &[13, 14, 18, 15, 16, 17, 25, 26, 27],
    &[19, 20, 21, 22, 23, 24, 28],
];

/// Each head with its place in columns and rows.
fn heads() -> impl Iterator<Item = (usize, i32, i32)> {
    let column = |(c, list): (usize, &'static [usize])| {
        list.iter().enumerate().map(move |(i, &n)| (n, [1, 6, 11][c], 16 * i as i32))
    };
    PEOPLE.into_iter().enumerate().flat_map(column)
}

const SAILOR: usize = 10;

fn people(s: &mut Sheet, count: impl Fn(Job) -> u32) {
    for (n, x, y) in heads() {
        let job = HEADS[n - 9];
        s.icon(x, y, n);
        let sum = match job {
            _ if n == SAILOR => 0,
            Job::IronFounder => count(job) + count(Job::Minter),
            _ => count(job),
        };
        s.tip(s.cx.texts().job(job));
        s.write(x + 2, y + 4, &sum.min(999).to_string());
    }
}

/// Everybody, at work or not.
fn settlers(s: &mut Sheet, sailors: u32) -> usize {
    let all = |job| s.cx.game.everybody(job);
    let free = s.cx.game.stock().count(Kept::Job(Job::Helper));
    let sum: u32 = HEADS.iter().skip(1).map(|&job| all(job)).sum::<u32>() + all(Job::Minter);
    let carriers = all(Job::Helper).saturating_sub(free + sailors);
    let game = s.cx.game;
    people(s, |job| if job == Job::Helper { carriers } else { game.everybody(job) });
    if sailors > 0
        && let Some(Item { kind: Kind::Text { text, .. }, .. }) = s.items.get_mut(3)
    {
        *text = sailors.to_string();
    }
    s.icon(11, 112, sign::UNKNOWN);
    s.write(13, 116, &free.to_string());
    s.write(11, 132, &sum.to_string());
    s.exit();
    pattern::STRIPES
}

/// Who could go to work at once: those of the trade, and free people there are tools for.
fn idle(s: &mut Sheet, knights: u32) -> usize {
    let stock = s.cx.game.stock();
    let free = stock.count(Kept::Job(Job::Helper));
    let have = |tools: &[Good]| tools.iter().map(|&g| stock.count(Kept::Good(g))).min().unwrap_or(free).min(free);
    for (n, x, y) in heads() {
        let job = HEADS[n - 9];
        let ready = match n {
            9 => free,
            SAILOR => have(&[Good::Boat]),
            18 => stock.count(Kept::Job(job)) + stock.count(Kept::Job(Job::Minter)) + free,
            29 => stock.count(Kept::Job(job)) + knights,
            30.. => stock.count(Kept::Job(job)),
            _ => stock.count(Kept::Job(job)) + have(tools_of(job)),
        };
        s.icon(x, y, n);
        s.tip(s.cx.texts().job(job));
        let dial = match ready {
            0 => 0,
            1..=3 => 1 + ready,
            4 => 6,
            5..=6 => 7,
            7..=10 => 8,
            11..=27 => 9,
            _ => 10,
        };
        s.icon(x + 2, y, sign::FULL + dial as usize);
    }
    s.icon(11, 112, sign::UNKNOWN);
    s.write(13, 116, &free.to_string());
    s.exit();
    pattern::STRIPES
}

/// What somebody needs to learn a trade.
fn tools_of(job: Job) -> &'static [Good] {
    match job {
        Job::Planer => &[Good::Shovel],
        Job::Builder | Job::Shipwright | Job::Geologist => &[Good::Hammer],
        Job::Woodcutter => &[Good::Axe],
        Job::Carpenter => &[Good::Saw],
        Job::Stonemason | Job::Miner => &[Good::PickAxe],
        Job::Fisher => &[Good::RodAndLine],
        Job::Butcher => &[Good::Cleaver],
        Job::Farmer => &[Good::Scythe],
        Job::Metalworker => &[Good::Hammer, Good::Saw],
        Job::Armorer => &[Good::Hammer, Good::Tongs],
        _ => &[],
    }
}

/// The pages with the numbers of buildings: a building, its place, and that of its number.
type Counted = (Building, (i32, i32), (i32, i32));
const COUNTED: [&[Counted]; 4] = [
    &[
        (Building::Storehouse, (0, 5), (32, 61)),
        (Building::Watchtower, (8, 7), (80, 53)),
        (Building::Barracks, (2, 77), (16, 105)),
        (Building::Fortress, (6, 69), (72, 130)),
    ],
    &[
        (Building::Metalworks, (0, 4), (24, 54)),
        (Building::Sawmill, (8, 6), (80, 48)),
        (Building::Armory, (0, 68), (24, 95)),
        (Building::Quarry, (8, 65), (64, 95)),
        (Building::Shipyard, (12, 57), (96, 95)),
        (Building::Forester, (4, 105), (40, 132)),
        (Building::Woodcutter, (8, 107), (72, 132)),
    ],
    &[
        (Building::PigFarm, (0, 2), (24, 48)),
        (Building::Farm, (8, 3), (88, 48)),
        (Building::Fishery, (0, 61), (0, 92)),
        (Building::Slaughterhouse, (8, 60), (88, 87)),
        (Building::Mill, (4, 75), (40, 134)),
        (Building::Bakery, (8, 100), (80, 134)),
    ],
    &[
        (Building::GraniteMine, (0, 4), (0, 71)),
        (Building::CoalMine, (4, 4), (32, 71)),
        (Building::IronMine, (8, 4), (64, 71)),
        (Building::GoldMine, (12, 4), (96, 71)),
        (Building::IronSmelter, (2, 90), (32, 130)),
        (Building::Mint, (8, 90), (72, 130)),
    ],
];

/// How many there are of each building.
fn buildings(s: &mut Sheet, state: &State) -> usize {
    let page = state.page % COUNTED.len();
    for &(kind, (x, y), (left, under)) in COUNTED[page] {
        let Some(pic) = house(kind) else { continue };
        let (done, sites) = s.cx.game.buildings(kind);
        match s.cx.game.first_house(kind).filter(|_| s.cx.opt.find_buildings) {
            Some(at) => s.button(x, y, pic, game(Action::GoTo(at))),
            None => s.pic(x, y, pic),
        };
        s.tip(s.cx.texts().building(kind));
        let more = sites > 0 && s.cx.opt.building_counts;
        s.write(left / 8, under, &if more { format!("{done}+{sites}") } else { done.to_string() });
    }
    s.turn(0, Act::Page((page + 1) % COUNTED.len()));
    s.exit();
    pattern::STRIPES
}

/// The same page of buildings to choose what the map shows, and the flags where goods do not go on.
fn seek(s: &mut Sheet, state: &State) -> usize {
    let page = state.page % COUNTED.len();
    for &(kind, (x, y), _) in COUNTED[page] {
        let Some(pic) = house(kind) else { continue };
        s.button(x, y, pic, Act::Seek(Some(Sought::Kind(kind))));
        s.tip(s.cx.texts().building(kind));
    }
    let me = s.cx.game.me() % 4;
    s.button(2, 128, entry(1378 + 4 * me), Act::Seek(Some(Sought::Jams)));
    s.turn(0, Act::Page((page + 1) % COUNTED.len()));
    s.exit();
    pattern::STRIPES
}

/// Heads, goods and the ways between them: icons with their places in pixels.
const FOOD_CHAIN: &[(usize, i32, i32)] = &[
    (24, 0, 0),
    (174, 32, 4),
    (38, 48, 0),
    (23, 64, 0),
    (186, 96, 8),
    (22, 112, 0),
    (37, 112, 16),
    (179, 0, 24),
    (178, 0, 32),
    (179, 0, 40),
    (178, 0, 48),
    (179, 0, 56),
    (178, 0, 64),
    (179, 0, 72),
    (178, 0, 80),
    (179, 0, 88),
    (174, 32, 36),
    (35, 48, 32),
    (20, 64, 32),
    (21, 16, 48),
    (180, 16, 64),
    (181, 48, 64),
    (166, 64, 64),
    (17, 96, 56),
    (47, 112, 56),
    (179, 16, 72),
    (212, 16, 80),
    (166, 32, 80),
    (36, 48, 76),
    (17, 96, 80),
    (46, 112, 80),
    (171, 64, 88),
    (39, 48, 92),
    (212, 0, 96),
    (164, 16, 96),
    (166, 32, 96),
    (171, 64, 104),
    (17, 96, 104),
    (44, 112, 104),
    (34, 48, 108),
    (177, 0, 112),
    (164, 16, 112),
    (166, 32, 112),
    (19, 0, 120),
    (182, 48, 124),
    (166, 64, 128),
    (17, 96, 128),
    (43, 112, 128),
];
const MATERIAL_CHAIN: &[(usize, i32, i32)] = &[
    (17, 0, 0),
    (47, 16, 0),
    (170, 32, 4),
    (48, 64, 0),
    (170, 80, 4),
    (33, 112, 0),
    (18, 64, 16),
    (17, 0, 24),
    (46, 16, 24),
    (171, 32, 24),
    (185, 80, 24),
    (27, 112, 28),
    (173, 32, 32),
    (164, 48, 32),
    (165, 64, 32),
    (176, 16, 40),
    (168, 32, 40),
    (45, 64, 40),
    (171, 80, 40),
    (183, 80, 48),
    (17, 0, 56),
    (44, 16, 56),
    (18, 64, 56),
    (172, 32, 60),
    (26, 112, 64),
    (13, 0, 80),
    (40, 16, 80),
    (184, 64, 80),
    (166, 80, 80),
    (170, 32, 84),
    (25, 112, 92),
    (14, 48, 96),
    (41, 64, 96),
    (169, 80, 96),
    (17, 0, 104),
    (43, 16, 104),
    (187, 32, 108),
    (175, 64, 112),
    (166, 80, 112),
    (12, 112, 120),
    (179, 32, 120),
    (15, 0, 128),
    (43, 16, 128),
    (165, 48, 132),
    (165, 64, 132),
    (167, 80, 132),
];

/// A dial tells how well buildings of a kind are supplied with a good: whether it is enough, or
/// (`true`) how full they are.
type Dial = (i32, i32, bool, Building, Good);
const FOOD_DIALS: [Dial; 8] = [
    (16, 0, false, Building::Bakery, Good::Flour),
    (80, 0, false, Building::Mill, Good::Grain),
    (16, 32, false, Building::Slaughterhouse, Good::Ham),
    (80, 32, true, Building::PigFarm, Good::Grain),
    (80, 56, true, Building::GoldMine, Good::Fish),
    (80, 80, true, Building::CoalMine, Good::Fish),
    (80, 104, true, Building::IronMine, Good::Fish),
    (80, 128, true, Building::GraniteMine, Good::Fish),
];
const MATERIAL_DIALS: [Dial; 13] = [
    (48, 0, false, Building::Mint, Good::Gold),
    (48, 16, false, Building::Mint, Good::Coal),
    // Gold in the houses of the knights.
    (96, 0, true, Building::Barracks, Good::Coins),
    (96, 20, false, Building::Armory, Good::Coal),
    (96, 36, false, Building::Armory, Good::Iron),
    (48, 40, false, Building::IronSmelter, Good::Coal),
    (48, 56, false, Building::IronSmelter, Good::IronOre),
    (96, 56, false, Building::Metalworks, Good::Iron),
    (96, 72, false, Building::Metalworks, Good::Boards),
    (48, 80, false, Building::Sawmill, Good::Wood),
    (96, 92, false, Building::Shipyard, Good::Boards),
    // The building sites.
    (96, 112, true, Building::Headquarters, Good::Boards),
    (96, 128, true, Building::Headquarters, Good::Stones),
];

fn chain(s: &mut Sheet, pictures: &[(usize, i32, i32)], dials: &[Dial]) -> usize {
    s.icons(pictures);
    for &(x, y, full, kind, good) in dials {
        let from = if full { sign::FULL } else { sign::BALANCE };
        let needle = s.cx.game.supply(kind, good).map_or(11, |percent| percent.min(100) as usize / 10);
        s.icons(&[(from + needle, x, y)]);
        s.tip(s.cx.texts().good(good));
    }
    // A click anywhere goes back; the original has no button for it.
    s.area(rect(0, 0, 128, 144), Act::Close);
    pattern::STRIPES
}

/// The players' shares of land, buildings and strength.
fn comparison(s: &mut Sheet, state: &State) -> usize {
    let players = s.cx.game.players();
    let (aspect, span) = (state.tab % 4, state.sub % 4);
    s.add(Item::new(rect(0, 0, 112, 100), Kind::Texture { pic: entry(icon(pattern::ALL + aspect)) }));
    let score: Vec<Vec<[u32; 3]>> = (0..players.len()).map(|p| s.cx.game.score(p, span)).collect();
    let steps = score.iter().map(Vec::len).max().unwrap_or(0);
    let shown = match aspect {
        0 => 0..3,
        n => n - 1..n,
    };
    let share = |p: usize, step: usize| {
        let shares = shown.clone().map(|of| {
            let sum: u32 = score.iter().filter_map(|v| v.get(step)).map(|v| v[of]).sum();
            score[p].get(step).map_or(0, |v| v[of]) as u64 * 1000 / sum.max(1) as u64
        });
        shares.sum::<u64>() as u32 / shown.len() as u32
    };
    let curves = players.iter().enumerate().map(|(p, player)| {
        (player.color, (0..steps).map(|step| share(p, step)).collect())
    });
    let chart = Chart { curves: curves.collect(), min: 0, max: 1000, labels: Vec::new(), font: Font::Small };
    s.add(Item::new(rect(0, 0, 112, 100), Kind::Chart(Box::new(chart))));
    if s.cx.opt.standing {
        // (no button has room here: the curves lead to those with numbers)
        s.area(rect(0, 0, 112, 100), game(Action::Standing));
        s.tip(s.cx.own(Word::Standing));
    }
    s.icons(&[(sign::SHARE_AXIS, 112, 0), (sign::TIME_AXIS, 0, 100)]);
    for (i, x) in [16, 48, 80].into_iter().enumerate() {
        s.icons(&[(94 + 3 * span + i, x, 103)]);
    }
    for (i, n) in [69, 64, 62, 63].into_iter().enumerate() {
        // The game's order: everything, land, buildings, strength.
        let (x, y) = (2 + 2 * (i as i32 % 2), 112 + 16 * (i as i32 / 2));
        s.press(x, y, n, Act::Tab(i));
        s.press(x + 6, y, 65 + i, Act::Sub(i));
        let mark = |on: bool, x: i32| if on { Some((sign::CHOSEN, x + 40 * (i as i32 % 2), y + 4)) } else { None };
        let marks: Vec<_> = mark(aspect == i, 8).into_iter().chain(mark(span == i, 56)).collect();
        s.icons(&marks);
    }
    s.press(14, 112, sign::FACES, Act::Open(Window::First(Leaf::Faces)));
    s.exit();
    pattern::STRIPES
}

/// Who has which colour, four at a time.
fn faces(s: &mut Sheet, state: &State) -> usize {
    let players = s.cx.game.players();
    let pages = players.len().div_ceil(4).max(1);
    let page = state.page % pages;
    for n in 0..4 {
        let (i, x, y) = (page * 4 + n, 64 * (n as i32 % 2), 72 * (n as i32 / 2));
        let player = players.get(i).filter(|p| p.alive);
        let [r, g, b] = players.get(i).map_or(super::COLORS[n], |p| p.color);
        s.add(crate::item::fill(rect(x, y, 64, 72), [r, g, b, 255]));
        let face = player.map_or(sign::DOOR, |p| super::face(p.computer.then_some(p.portrait)));
        s.icons(&[(face, x + 16, y + 4)]);
        if let Some(p) = player {
            let name = p.name.clone();
            s.tip(&name);
        }
    }
    s.area(rect(0, 0, 128, 144), Act::Open(Window::Statistics));
    if pages > 1 {
        s.turn(0, Act::Page((page + 1) % pages));
    }
    pattern::STRIPES
}

/// Where the goods stand below the curve, in pixels.
const PRODUCED: [(i32, i32); 26] = [
    (8, 125),
    (24, 125),
    (40, 125),
    (56, 125),
    (72, 125),
    (88, 125),
    (0, 75),
    (16, 75),
    (0, 107),
    (32, 75),
    (16, 91),
    (16, 107),
    (0, 91),
    (32, 91),
    (32, 107),
    (80, 75),
    (96, 75),
    (112, 107),
    (80, 107),
    (112, 91),
    (112, 75),
    (80, 91),
    (96, 91),
    (96, 107),
    (56, 83),
    (56, 99),
];

/// What was made of a good, per minute and over two hours.
fn production(s: &mut Sheet, state: &State) -> usize {
    // The first one shown is the trunks.
    const TRUNKS: usize = 6;
    let chosen = (state.tab + TRUNKS) % PRODUCED.len();
    let good = super::GOODS[chosen];
    s.add(Item::new(rect(0, 0, 112, 64), Kind::Texture { pic: entry(icon(pattern::GOODS + chosen)) }));
    // A thousandth of a good per minute, smoothed.
    let values = smooth(&s.cx.game.made(good));
    // The labels: four steps up to the largest value.
    const SCALES: [(u32, [usize; 4]); 8] = [
        (1, [107, 108, 109, 110]),
        (2, [108, 110, 111, 112]),
        (4, [110, 112, 113, 114]),
        (8, [112, 114, 116, 117]),
        (20, [115, 118, 119, 120]),
        (40, [118, 120, 121, 122]),
        (80, [120, 122, 124, 125]),
        (200, [123, 126, 127, 128]),
    ];
    let most = values.iter().copied().max().unwrap_or(0);
    let (top, labels) = SCALES.into_iter().find(|s| s.0 * 1000 >= most).unwrap_or(SCALES[7]);
    for (i, v) in values.iter().rev().take(112).enumerate() {
        let h = (v * 64 / (top * 1000)).min(64) as i32;
        s.add(crate::item::fill(rect(111 - i as i32, 64 - h, 1, h), [0xB3, 0x34, 0x34, 255]));
    }
    s.icons(&[(sign::AXIS, 112, 0), (sign::TIME_AXIS, 0, 64)]);
    for (i, n) in labels.into_iter().enumerate() {
        s.icons(&[(n, 112, 48 - 16 * i as i32)]);
    }
    for (n, (x, y)) in PRODUCED.into_iter().enumerate() {
        let act = Act::Tab((n + PRODUCED.len() - TRUNKS) % PRODUCED.len());
        s.press(x / 8, y, sign::GOODS + n, act);
        s.tip(s.cx.texts().good(super::GOODS[n]));
    }
    s.exit();
    pattern::STRIPES
}

/// Thousandths, each value from those of the last eight minutes.
fn smooth(made: &[u32]) -> Vec<u32> {
    const WEIGHTS: [u32; 8] = [4, 8, 10, 10, 10, 10, 8, 4];
    let one = |i: usize| {
        let sum: u32 = WEIGHTS.iter().enumerate().filter(|(k, _)| *k <= i).map(|(k, w)| w * made[i - k]).sum();
        sum * 1000 / WEIGHTS.iter().sum::<u32>()
    };
    (0..made.len()).map(one).collect()
}

// --- Settings ---

fn settings_menu(s: &mut Sheet) -> usize {
    for (x, y, n, window) in [
        (1, 8, 230, Window::First(Leaf::Food)),
        (6, 8, 231, Window::First(Leaf::Boards)),
        (11, 8, 232, Window::First(Leaf::Coal)),
        (1, 48, 234, Window::Tools),
        (6, 48, 235, Window::Transport),
        (11, 48, 299, Window::First(Leaf::Evacuation)),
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
        s.button(12, 86, pic, Act::Open(Window::BuildOrder));
        s.tip(s.cx.own(Word::BuildingSequence));
    }
    s.press(12, 104, sign::TURN, Act::Open(Window::First(Leaf::Statistics)));
    s.exit();
    pattern::BROWN
}

/// A page with sliders for who gets how much of some goods: its pictures and sliders with
/// their places in pixels, and that of the button for the usual values.
struct Shares {
    icons: &'static [(usize, i32, i32)],
    houses: &'static [(Building, i32, i32)],
    sliders: &'static [(Good, Building, i32, i32)],
    usual: (i32, i32),
}
const FOOD: Shares = Shares {
    icons: &[(34, 32, 1), (36, 56, 1), (39, 80, 1)],
    houses: &[
        (Building::GraniteMine, 96, 21),
        (Building::CoalMine, 64, 41),
        (Building::IronMine, 32, 61),
        (Building::GoldMine, 0, 81),
    ],
    sliders: &[
        (Good::Fish, Building::GraniteMine, 32, 21),
        (Good::Fish, Building::CoalMine, 0, 41),
        (Good::Fish, Building::IronMine, 64, 114),
        (Good::Fish, Building::GoldMine, 32, 133),
    ],
    usual: (8, 8),
};
/// The picture for all building sites, which is no building of its own.
const SITES: (usize, i32, i32) = (566, 16, 0);
const BOARDS: Shares = Shares {
    icons: &[SITES, (41, 72, 25), (45, 72, 119)],
    houses: &[(Building::Shipyard, 16, 41), (Building::Metalworks, 64, 54), (Building::Armory, 0, 102)],
    sliders: &[
        (Good::Boards, Building::Headquarters, 0, 26),
        (Good::Boards, Building::Shipyard, 0, 36),
        (Good::Boards, Building::Metalworks, 64, 44),
        (Good::Iron, Building::Metalworks, 64, 103),
        (Good::Iron, Building::Armory, 0, 130),
    ],
    usual: (104, 8),
};
const COAL: Shares = Shares {
    icons: &[(46, 56, 19), (37, 64, 101)],
    houses: &[
        (Building::IronSmelter, 0, 1),
        (Building::Mint, 80, 0),
        (Building::Armory, 32, 56),
        (Building::Mill, 96, 61),
        (Building::PigFarm, 0, 101),
    ],
    sliders: &[
        (Good::Coal, Building::IronSmelter, 0, 39),
        (Good::Coal, Building::Mint, 64, 39),
        (Good::Coal, Building::Armory, 32, 47),
        (Good::Grain, Building::PigFarm, 0, 92),
        (Good::Grain, Building::Mill, 64, 118),
    ],
    usual: (8, 60),
};

fn shares(s: &mut Sheet, page: &Shares) -> usize {
    let settings = s.cx.game.settings();
    let normal = s.cx.game.default_settings();
    s.icons(page.icons);
    for &(kind, x, y) in page.houses {
        if let Some(pic) = house(kind) {
            s.pic(x / 8, y, pic);
            s.tip(s.cx.texts().building(kind));
        }
    }
    let mut acts = Vec::new();
    for &(good, to, x, y) in page.sliders {
        let find = |list: &crate::game::Settings| {
            list.distribution.iter().find(|x| (x.good, x.to) == (good, to)).map_or(0, |x| x.value)
        };
        s.slider(x / 8, y, Setting::Share(good, to), find(&settings), 10);
        acts.push(game(Action::Set(Setting::Share(good, to), find(&normal))));
    }
    s.press(page.usual.0 / 8, page.usual.1, sign::DEFAULTS, Act::All(acts));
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
        let y = 16 * i as i32;
        s.good(1, y, g);
        s.slider(4, y + 4, Setting::Tool(n as u8), now[n], 10);
        acts.push(game(Action::Set(Setting::Tool(n as u8), normal[n])));
    }
    s.press(13, 8, sign::DEFAULTS, Act::All(acts));
    s.exit();
    pattern::BROWN
}

/// What is carried first, or leaves a store first when it is emptied, stands at the beginning of a
/// winding stair.
fn order_of_goods(s: &mut Sheet, state: &State, order: Vec<Good>, stores: bool) -> usize {
    const STEPS: [(i32, i32); 26] = [
        (40, 4),
        (56, 6),
        (72, 8),
        (88, 10),
        (104, 12),
        (104, 28),
        (88, 30),
        (72, 32),
        (56, 34),
        (40, 36),
        (24, 38),
        (8, 40),
        (8, 56),
        (24, 58),
        (40, 60),
        (56, 62),
        (72, 64),
        (88, 66),
        (104, 68),
        (104, 84),
        (88, 86),
        (72, 88),
        (56, 90),
        (40, 92),
        (24, 94),
        (8, 96),
    ];
    // The tab is the chosen good; at first the one in front.
    let number = |g: &Good| super::GOODS.iter().position(|o| o == g).unwrap_or(0);
    let chosen = match state.tab {
        0 => order.first().copied(),
        n => super::GOODS.get(n - 1).copied(),
    };
    for (g, (x, y)) in order.iter().zip(STEPS) {
        let Some(pic) = good(*g) else { continue };
        s.button(x / 8, y, pic, Act::Tab(1 + number(g)));
        s.tip(s.cx.texts().good(*g));
    }
    if let Some(g) = chosen {
        let place = order.iter().position(|o| *o == g).unwrap_or(0);
        let last = order.len().saturating_sub(1);
        let to = [0, place.saturating_sub(1), (place + 1).min(last), last];
        for (i, (x, to)) in [1, 3, 9, 11].into_iter().zip(to).enumerate() {
            let act = game(Action::MoveGood { good: g, to: to as u8, stores });
            let act = Act::All(vec![act, Act::Tab(1 + number(&g))]);
            s.press(x, 120, sign::TO_TOP + i, if to == place { Act::Nothing } else { act });
        }
        s.good(6, 120, g);
    }
    s.press(1, 4, sign::DEFAULTS, game(Action::UsualOrder { stores }));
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

/// The most and the least knights of the houses, those nearest to an enemy first. The game has
/// five words for it.
fn garrisons(s: &mut Sheet, own: &First) -> usize {
    for (i, y) in [2, 36, 70, 104].into_iter().enumerate() {
        let threat = 3 - i;
        s.icon(0, y, 226 + i);
        for (n, y) in [y, y + 16].into_iter().enumerate() {
            let step = own.garrisons[threat][n];
            let to = |more| game(Action::Garrison { threat: threat as u8, least: n == 1, more });
            s.press(4, y, sign::MINUS, to(false));
            s.press(6, y, sign::PLUS, to(true));
            let words = s.cx.look.first.as_ref().and_then(|t| t.0.get(&format!("CASTLETEXT{step}")));
            let word = words.map_or(format!("{}/5", step + 1), |w| w.trim().to_string());
            s.write(8, y + if n == 0 { 6 } else { 1 }, &word);
        }
    }
    s.exit();
    pattern::BROWN
}

fn knights(s: &mut Sheet, own: &First) -> usize {
    let settings = s.cx.game.settings();
    // How many of the new settlers become knights.
    s.icon(2, 8, 9);
    let setting = Setting::Military(Military::Recruits);
    s.slider(4, 12, setting, settings.military[Military::Recruits as usize], 10);
    s.icon(12, 8, 29);
    // Train 1, 5, 20 or 100.
    s.icon(2, 28, 300);
    for (i, n) in [1, 5, 20, 100].into_iter().enumerate() {
        let (x, y) = (2 + 2 * (i as i32 % 2), 28 + 16 * (i as i32 / 2));
        let act = if own.knights > 0 { game(Action::CallKnights(n)) } else { Act::Nothing };
        s.area(rect(8 * x, y, 16, 16), act);
    }
    s.icons(&[(sign::UNKNOWN, 64, 28), (59, 56, 44), (58, 72, 44)]);
    s.write(12, 40, &own.knights.to_string());
    s.icons(&[(304, 24, 64), (303, 88, 64)]);
    s.write(6, 63, &format!("{}%", own.morale));
    s.write(6, 73, &own.gold.to_string());
    // Who goes first into an attack.
    let which = Setting::Military(Military::Defence);
    let strong = s.cx.now(which, settings.military[Military::Defence as usize]) >= 2;
    s.icon(2, 84, 302);
    for (y, on, value) in [(84, !strong, 0), (100, strong, 4)] {
        let n = if on { sign::CHECK } else { sign::MINUS };
        s.press(6, y, n, if on { Act::Nothing } else { game(Action::Set(which, value)) });
    }
    s.press(10, 84, 301, game(Action::RelieveKnights));
    // Those who stay in the castle: how many shall, and how many do.
    s.press(3, 120, sign::MINUS, game(Action::KeepKnights { more: false }));
    s.press(9, 120, sign::PLUS, game(Action::KeepKnights { more: true }));
    s.write(6, 119, &own.castle_knights.to_string());
    s.write(6, 129, &own.castle_now.to_string());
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
        Some(lines) => s.own(0, 10, lines),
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
    // The land, with its owners or only these; roads, houses, the world's edges, small.
    let mode = state.tab % 3;
    let (roads, houses) = (state.flag(2), state.flag(1));
    let outline = s.cx.game.outline(Layers { territory: false, houses: false, roads: false, square: 0 });
    let (edges, small) = (state.flag(3), state.flag(4));
    let sought = s.cx.sought;
    let image = Arc::new(around(s.cx, &outline, mode, roads, houses, edges, !small));
    let look = Around { large: !small, edges, image };
    let kind = Kind::Around { outline, look };
    s.add(Item::new(rect(0, 0, 128, 128), kind));
    s.press(0, 128, mode, Act::Tab(mode + 1));
    s.press(4, 128, if roads { 3 } else { 4 }, Act::Flip(2));
    // A special click asks which houses are to be seen, the next click shows all of them again.
    let all = if sought.is_some() { Act::Seek(None) } else { Act::Flip(1) };
    s.press(8, 128, if houses || sought.is_some() { 5 } else { 6 }, all).special = Act::Open(Window::First(Leaf::Seek));
    s.press(12, 128, if edges { 7 } else { 8 }, Act::Flip(3));
    s.press(14, 128, if small { 92 } else { 91 }, Act::Flip(4));
    s.done(pattern::STRIPES)
}

/// The pixels of the map. `mode`: the land, the land with dots for its owners, only these.
fn around(cx: &Ctx, o: &Outline, mode: usize, roads: bool, houses: bool, edges: bool, large: bool) -> Image {
    const SIDE: i32 = 128;
    let colors: Vec<[u8; 3]> = cx.game.players().iter().map(|p| p.color).collect();
    let land = |at: Point| {
        let (column, row) = o.place(at);
        let across = o.image.width as i32 / o.columns().max(1);
        let i = (row * o.image.width as i32 + column * across) as usize * 4;
        o.image.rgba.get(i..i + 3).map_or([0; 3], |c| [c[0], c[1], c[2]])
    };
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (dx, dy) = (x - SIDE / 2, y - SIDE / 2);
            let at = if large { o.around(dx, dy.div_euclid(2)) } else { o.around(2 * dx, dy) };
            let Some(at) = at else {
                rgba.extend([0, 0, 0, 255]);
                continue;
            };
            let sight = cx.game.sight(at);
            let owner = sight.owner.and_then(|p| colors.get(p as usize).copied());
            let (house, houses) = match cx.sought {
                None => (sight.house, houses),
                Some(Sought::Kind(kind)) => (sight.kind == Some(kind), true),
                Some(Sought::Jams) => (sight.jam, true),
            };
            // The first of a node's pixels.
            let corner = !large || dy & 1 == 0 && (dx + o.center.y as i32 + at.y as i32) & 1 == 0;
            let edge = at.y == 0 && corner && at.x & 1 == 0 || o.place(at).0 == at.y as i32 / 2 && corner;
            let color = match () {
                _ if edges && edge => [255; 3],
                _ if houses && house && (mode == 2 || cx.sought.is_some()) => [255; 3],
                _ if houses && house => owner.unwrap_or([255; 3]),
                _ if roads && sight.road && (!large || dy & 1 == 0) => [0; 3],
                _ if mode == 2 => owner.unwrap_or([0; 3]),
                _ if mode == 1 && corner && (large || (dx + dy) & 1 == 0) => owner.unwrap_or_else(|| land(at)),
                _ => land(at),
            };
            rgba.extend([color[0], color[1], color[2], 255]);
        }
    }
    Image { width: SIDE as u32, height: SIDE as u32, origin_x: 0, origin_y: 0, rgba }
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
    if s.cx.game.rules().tries {
        // (a hammer: things are changed by hand there, and the question mark is the help's)
        if let Some(hammer) = good(Good::Hammer) {
            s.button(10, 82, hammer, Act::All(vec![Act::Close, game(Action::TryThings)]));
            s.tip(&s.cx.simulation());
        }
    }
    let keys = !s.cx.texts().keys.is_empty();
    let ours = s.cx.has_settings();
    // (closer together with a fourth one)
    let report = s.cx.opt.report;
    let step = if report { 10 } else { 13 };
    for (_, row, name, act) in [
        (s.cx.opt.chains, 0, s.cx.own(Word::ChainsShort), game(Action::Chains(None))),
        (keys, 1, s.cx.t(182), Act::Open(Window::Keyboard)),
        (ours, 2, s.cx.own(Word::Settings), game(Action::Settings)),
        (report, 3, s.cx.own(Word::ReportShort), Act::All(vec![Act::Close, game(Action::Report)])),
    ]
    .into_iter()
    .filter(|e| e.0)
    {
        let y = 98 + step * row;
        let show = Show::Text(name.to_string(), Font::Small);
        s.add(Item::new(rect(16, y, 96, step.min(14)), Kind::Button { face: Face::Bare, show, on: false })).act = act;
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
        // (a line has room for sixteen letters: a longer date has the time below it)
        match g.date.rsplit_once(' ').filter(|_| g.date.chars().count() > 16) {
            Some((day, time)) => {
                s.write(0, 108, day);
                s.write(0, 118, time);
            }
            None => {
                s.write(0, 110, &g.date);
            }
        }
    }
    let act = pick.map_or(Act::Nothing, |g| Act::All(vec![Act::Close, game(Action::Load(g.name))]));
    let off = act == Act::Nothing;
    s.press(0, 128, sign::LOAD, act).off = off;
    s.exit();
    pattern::WAVES
}

fn end(s: &mut Sheet) -> usize {
    s.own(0, 4, [37, 38, 39]);
    s.own(0, 39, [40]);
    s.area(rect(0, 35, 56, 16), Act::All(vec![Act::Close, game(Action::Quit)]));
    s.area(rect(72, 35, 56, 16), Act::Close);
    s.press(0, 128, sign::SAVE, Act::Open(Window::Save));
    pattern::WAVES
}

/// Wider than all others, for longer texts and for fingers.
const WIDE: i32 = 272;

fn wide(s: Sheet) -> Layout {
    let mut l = s.done(pattern::WAVES);
    l.size.0 += WIDE - 128;
    l.groups[0].at.w = WIDE;
    l
}

/// What the match asks, and the answers below it.
fn asked(cx: &Ctx) -> Layout {
    let mut s = Sheet::new(cx);
    let a = cx.game.asked().unwrap_or_default();
    let step = if (cx.touch || cx.is_small()) && a.answers.len() < 4 { 17 } else { 14 };
    let top = 126 - step * a.answers.len() as i32;
    let who = cx.look.shorten(Font::Small, &a.who, WIDE);
    s.add(text(rect(0, 0, WIDE, 8), who, Font::Small).ink(ink(GREEN)).center());
    let lines = cx.look.wrap(Font::Small, a.text.trim_end(), WIDE - 24);
    s.add(Item::new(rect(0, 10, WIDE, top - 12), Kind::Page { lines, font: Font::Small, ink: ink(GREEN), even: None }));
    for (n, label) in (0..).zip(&a.answers) {
        let at = rect(0, top + step * n, WIDE, step - 1);
        let show = Show::Text(cx.look.shorten(Font::Small, label, WIDE - 8), Font::Small);
        let act = game(Action::Answer { question: a.id, choice: n as u8 });
        s.add(Item::new(at, Kind::Button { face: Face::Raised(ButtonColor::Grey), show, on: false }).act(act));
        s.tip(label);
    }
    if let Some(left) = a.left {
        s.write(0, 132, &crate::windows::system::clock(left));
    }
    s.press(WIDE / 8 - 2, 128, sign::EXIT, Act::Close);
    wide(s)
}

/// Letters that are large enough for fingers. The first game has only capitals.
fn board(cx: &Ctx, state: &State) -> Layout {
    let mut s = Sheet::new(cx);
    s.add(Item::new(rect(0, 0, WIDE, 20), Kind::Edit { text: state.text.clone() }));
    let key = |s: &mut Sheet, at: Rect, color: ButtonColor, text: &str, act: Act| {
        let show = Show::Text(text.to_string(), Font::Small);
        s.add(Item::new(at, Kind::Button { face: Face::Raised(color), show, on: false }).act(act));
    };
    for (y, row) in ROWS.iter().enumerate() {
        for (x, c) in row.chars().map(|c| c.to_ascii_uppercase()).enumerate() {
            let at = rect(1 + 27 * x as i32, 23 + 24 * y as i32, 26, 23);
            key(&mut s, at, ButtonColor::Grey, &c.to_string(), Act::Letter(c));
        }
    }
    key(&mut s, rect(1, 120, 107, 23), ButtonColor::Grey, cx.own(Word::Space), Act::Letter(' '));
    key(&mut s, rect(109, 120, 80, 23), ButtonColor::Grey, cx.own(Word::Erase), Act::Erase);
    key(&mut s, rect(190, 120, 80, 23), ButtonColor::Grey, cx.own(Word::Done), Act::Done);
    wide(s)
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
