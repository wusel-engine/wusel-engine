// SPDX-License-Identifier: GPL-3.0-or-later

//! Numbers a player of Settlers IV wants to have an eye on: settlers without work, soldiers,
//! goods and so on, in a bar in the upper right corner instead of the original's overview, and
//! the list to choose them from. A click with the right button leads to what is counted, or takes
//! a number of a page here; numbers can be dragged into another order. Or they and the groups are
//! one block that is the lower part of the panel ([`Block`]), and with fewer pages two boxes there
//! (`below.rs`). The option `stock_view` says which.

use super::below::{self, Part};
use super::flat;
use super::guise::Shown;
use super::panels::{Bind, Stats};
use super::sidebars::{Band, Member};
use super::signs::{self, Sign, Signs};
use super::{Ui, tables};
use crate::glance;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use wusel_formats::{defines, own};
use wusel_game::entity::{Activity, Id, Kind, Settler};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::{good, settler};
use wusel_gpu::rows;
use wusel_players::glance::{self as places, Area, Room, Sizes};

/// The page with all goods.
const GOODS: usize = 27;
/// In the settings.
const GAME: &str = "s4";

/// Under which name the numbers are kept that stand in the overview of Settlers IV (its third step), and
/// how many have room there.
pub(super) const SLOTS: &str = "s4_overview";
pub(super) const MOST_SLOTS: usize = 10;

/// Font templates: numbers, those in the list and what is free.
const NUMBER: u8 = 11;
const SMALL: u8 = 12;
/// So far a number has to be pulled before it is not a click any more.
const PULLED: f32 = 6.0;
/// From the edge of a box of the panel to what is in it.
const FRAME: i32 = 10;
const RIGHT: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Without work: carriers, diggers, builders and all other trades.
    Idle(usize),
    /// Several things together, see [`SUMS`].
    Sum(usize),
    /// All settlers of a trade.
    Trade(u16),
    Good(u8),
}

const PEOPLE: [&str; 4] = ["carriers", "diggers", "builders", "workers"];
/// Names in the settings, and the control of the overview below the panel that has the picture
/// and the name (0: none).
const SUMS: [(&str, u16); 8] =
    [("beds", 627), ("soldiers", 628), ("offence", 634), ("defence", 635), ("mana", 636), ("weapons", 620), ("tools", 0), ("food", 629)];
const SOLDIERS: usize = 1;
const TOOLS: usize = 6;
/// The goods of those that are goods.
pub(super) const WEAPONS: &[u8] = &[good::SWORD, good::BOW, good::BATTLEAXE, good::BLOWGUN, good::BACKPACKCATAPULT];
pub(super) const FOOD: &[u8] = &[good::BREAD, good::MEAT, good::FISH];
const WORK: &[u8] = &[good::AXE, good::HAMMER, good::PICKAXE, good::ROD, good::SAW, good::SCYTHE, good::SHOVEL];

/// The goods that a sum counts.
fn parts(sum: usize) -> &'static [u8] {
    match SUMS.get(sum).map(|s| s.0) {
        Some("weapons") => WEAPONS,
        Some("tools") => WORK,
        Some("food") => FOOD,
        _ => &[],
    }
}

/// Whether somebody of this kind fights: no pioneers, geologists and the like.
pub(crate) fn is_soldier(stype: u16) -> bool {
    use wusel_game::military::{self, wt};
    matches!(military::warrior_type(stype), wt::SWORD | wt::BOW | wt::SPECIAL | wt::LEADER)
}

impl What {
    /// For the settings: never change these.
    fn id(self) -> Option<String> {
        let name = |all: &[(i32, &'static str)], more: &[(i32, &'static str)], n: i32, before: &str| {
            Some(own::name(all, more, n)?.strip_prefix(before)?.to_lowercase())
        };
        match self {
            Self::Idle(n) => PEOPLE.get(n).map(|p| p.to_string()),
            Self::Sum(n) => SUMS.get(n).map(|s| s.0.to_string()),
            Self::Trade(n) => name(defines::SETTLER_TYPES, own::SETTLER_TYPES, n.into(), "SETTLER_").map(|n| format!("all_{n}")),
            Self::Good(n) => name(defines::GOODS, own::GOODS, n.into(), "GOOD_"),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let person = PEOPLE.iter().position(|p| *p == id).map(Self::Idle);
        let sum = SUMS.iter().position(|s| s.0 == id).map(Self::Sum);
        let known = defines::GOODS.iter().chain(own::GOODS);
        let mut goods = known.filter_map(|g| u8::try_from(g.0).ok()).map(Self::Good);
        let trades = defines::SETTLER_TYPES.iter().chain(own::SETTLER_TYPES);
        let mut trades = trades.filter_map(|t| u16::try_from(t.0).ok()).map(Self::Trade);
        let is = |w: &Self| w.id().as_deref() == Some(id);
        person.or(sum).or_else(|| goods.find(is)).or_else(|| trades.find(is))
    }

    fn is_good(self) -> bool {
        matches!(self, Self::Good(_))
    }

    /// Where it belongs in the block, which keeps these apart.
    fn sort(self) -> Sort {
        match self {
            Self::Good(_) => Sort::Goods,
            Self::Idle(_) | Self::Trade(_) => Sort::People,
            Self::Sum(n) => match SUMS[n].0 {
                "beds" | "soldiers" => Sort::People,
                "offence" | "defence" | "mana" => Sort::Strength,
                _ => Sort::Goods,
            },
        }
    }
}

/// The kinds of numbers in the block, in their order there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sort {
    Goods,
    People,
    Strength,
}

/// Which of [`PEOPLE`] somebody belongs to who has nothing to do.
pub(super) fn idle(s: &Settler) -> Option<usize> {
    if !matches!(s.activity, Activity::Idle) || s.carrying != 0 || s.strike {
        return None;
    }
    match s.stype {
        settler::CARRIER => Some(0),
        // (who has a site only waits for it to go on)
        settler::DIGGER if s.home == 0 => Some(1),
        settler::BUILDER if s.home == 0 => Some(2),
        4..=28 | 64..=66 | 83..=86 if s.home == 0 => Some(3),
        _ => None,
    }
}

/// How much there is of something.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Count {
    what: What,
    n: u32,
    /// Of a good: planned for nothing, if the player wants to know, and whether it gets less.
    free: Option<(u32, bool)>,
}

impl Count {
    fn text(&self) -> String {
        let percent = matches!(self.what, What::Sum(n) if matches!(SUMS[n].0, "offence" | "defence"));
        if percent { format!("{}%", self.n) } else { self.n.to_string() }
    }
}

/// A button of the list.
#[derive(Debug, Clone, PartialEq)]
enum Press {
    /// Numbers that are ready to be taken: the name, and what they count.
    Set(String, Vec<String>),
    /// They stand there: a value of the option `stock_view`.
    Stand(i32),
    /// The preset of this name keeps the numbers of now.
    Keep(String),
}

/// Where the numbers were drawn last.
#[derive(Default)]
struct Drawn {
    /// The bar or the box, and whatever of it opens the list.
    area: Area,
    cells: Vec<Area>,
    below: bool,
    /// The time is among them.
    clock: bool,
    list: Option<places::List>,
    buttons: Vec<(Area, Press)>,
    /// Of the bar: what brings the overview in the panel back instead of it.
    back: Option<Area>,
    /// Of the block: what opens the list, and the groups with their numbers.
    more: Option<Area>,
    groups: Vec<(Area, u8)>,
    /// The groups have a box of their own.
    bands: Area,
}

/// Between two parts of the block, how high a group is, and the row for the button if no other has
/// room for it.
const LINE: i32 = 9;
const GROUP: i32 = 26;
const BUTTON: i32 = 20;
/// What tells how strong one is has its picture beside the number: so large, and so high a row.
const LOW: (i32, i32) = (16, 20);

/// Where everything of the block goes: goods, people, how strong one is, and the groups, with lines
/// between them.
#[derive(Debug, Clone, PartialEq, Default)]
struct Block {
    pic: i32,
    /// The numbers stand below the pictures, as the original has them, not beside.
    under: bool,
    cells: Vec<Area>,
    /// From this one on they are small, with the picture beside.
    low: usize,
    lines: Vec<Area>,
    /// What opens the list, after the last number.
    more: Area,
    groups: Vec<Area>,
}

impl Block {
    /// Where the last of it ends.
    fn end(&self) -> i32 {
        self.cells.iter().chain([&self.more]).chain(&self.groups).map(|a| a[1] + a[3]).max().unwrap_or(0)
    }
}

/// `numbers`: goods, people, how strong one is. `widest`: the widest number of the first two. As
/// large as it can be so that all of it fits; if nothing does, then without the last groups, and
/// then without the last numbers.
fn block(area: Area, numbers: [usize; 3], widest: i32, groups: usize) -> Option<Block> {
    let [x, y, w, h] = area;
    let [goods, people, strength] = numbers;
    let letters = TextRenderer::line_height(NUMBER) as i32;
    // picture, below it, how wide, how high, how many groups in a row
    let under = |pic: i32, row: i32| (pic, true, (pic + 6).max(widest + 4), pic + letters + 3, row);
    let beside = |pic: i32, row: i32| (pic, false, pic + widest + 8, pic + 3, row);
    let rows = |n: usize, columns: i32| (n as i32 + columns - 1) / columns;
    let mut last = None;
    for (pic, under, wide, high, row) in [under(30, 1), under(28, 2), beside(22, 2), beside(16, 2)] {
        let columns = (w / wide).max(1);
        // three small rows beside the people, as high as one of theirs
        let aside = under && columns >= 5 && (1..=columns as usize - 2).contains(&people) && (1..=3).contains(&strength);
        let folk = if aside { columns - 2 } else { columns };
        let free = |n: usize, columns: i32| n > 0 && n as i32 % columns != 0;
        // (the button takes the first place that is free)
        let (after_goods, after_people) = (free(goods, columns), free(people, folk));
        let after_strength = !aside && free(strength, 3);
        let button = if after_goods || after_people || after_strength { 0 } else { BUTTON };
        let tall = rows(goods, columns) + rows(people, folk);
        let parts = [goods > 0, people > 0, strength > 0 && !aside].into_iter().filter(|p| *p).count() as i32;
        let low = if aside { 0 } else { rows(strength, 3) * LOW.1 };
        let least = tall * high + low + button + (parts - 1).max(0) * LINE;
        let need = least + if groups > 0 { LINE + rows(groups, row) * GROUP } else { 0 };
        if least > h {
            continue;
        }
        let high = high + if need <= h && tall > 0 { ((h - need) / tall).min(4) } else { 0 };

        let mut b = Block { pic, under, low: goods + people, ..Block::default() };
        let mut at = y;
        let mut more = None;
        // (places beside and below each other; the last one is the next that is free)
        let places = |n: usize, [left, top, w, h]: Area, columns: i32| {
            let place = move |i: i32| [left + i % columns * w, top + i / columns * h, w, h];
            ((0..n as i32).map(place).collect::<Vec<_>>(), place(n as i32))
        };
        let wide = w / columns;
        if goods > 0 {
            let (all, next) = places(goods, [x, at, wide, high], columns);
            b.cells.extend(all);
            more = more.or(after_goods.then_some(next));
            at += rows(goods, columns) * high;
        }
        if people > 0 {
            if at > y {
                b.lines.push([x, at + LINE / 2, w, 1]);
                at += LINE;
            }
            let (all, next) = places(people, [x, at, wide, high], folk);
            b.cells.extend(all);
            more = more.or(after_people.then_some(next));
            if aside {
                let left = x + folk * wide + LINE;
                b.lines.push([left - LINE / 2 - 1, at + 2, 1, high - 4]);
                b.cells.extend(places(strength, [left, at, x + w - left, high / 3], 1).0);
            }
            at += rows(people, folk) * high;
        }
        if strength > 0 && !aside {
            if at > y {
                b.lines.push([x, at + LINE / 2, w, 1]);
                at += LINE;
            }
            let (all, next) = places(strength, [x, at, w / 3, LOW.1], 3);
            b.cells.extend(all);
            more = more.or(after_strength.then_some(next));
            at += rows(strength, 3) * LOW.1;
        }
        b.more = more.unwrap_or([x + w - 2 * BUTTON, at, 2 * BUTTON, BUTTON]);
        at += button;
        if groups > 0 {
            let first = at + LINE;
            let all = (0..groups as i32).map(|i| [x + i % row * (w / row), first + i / row * GROUP, w / row, GROUP]);
            b.groups = all.filter(|p| p[1] + p[3] <= y + h).collect();
            if !b.groups.is_empty() {
                b.lines.push([x, at + LINE / 2, w, 1]);
            }
        }
        last = Some(b);
        if need <= h {
            break;
        }
    }
    let fewer = match numbers {
        [0, 0, 0] => return last,
        [g, 0, 0] => [g - 1, 0, 0],
        [g, p, 0] => [g, p - 1, 0],
        [g, p, s] => [g, p, s - 1],
    };
    last.or_else(|| block(area, fewer, widest, groups))
}

/// A number that somebody holds: which one, since where, and whether it was pulled.
#[derive(Clone, Copy)]
struct Pull {
    from: usize,
    at: (f32, f32),
    pulled: bool,
}

#[derive(Default)]
pub struct Glance {
    /// `None`: not read from the settings yet.
    chosen: Option<Vec<What>>,
    /// Everything there is to choose from.
    all: Vec<Count>,
    /// The groups there are, for the block.
    groups: Vec<Band>,
    open: bool,
    /// What somebody has gone to last.
    found: Option<(What, Id)>,
    pull: Option<Pull>,
    /// The rows of buttons of the open list.
    presses: Vec<Vec<Press>>,
    /// Of the options and settings, when they were read last.
    version: u32,
    drawn: Option<Drawn>,
    signs: Signs,
    /// The numbers are a block at the lower end of the panel, and the groups are there.
    block: bool,
    with_groups: bool,
    /// With fewer pages both have a box, or only one of them.
    boxes: bool,
    /// They have places in the overview.
    slots: bool,
    /// The list for them is asked for: the places are there, also if none has a number.
    editing: bool,
    /// It was open when the button went down.
    was_open: bool,
}

/// So many groups may stand beside each other in their box.
const BESIDE: [i32; 4] = [1, 2, 3, 4];

/// Where the groups are in their box, so many in a row.
fn bands([x, y, w, h]: Area, groups: usize, row: i32) -> Vec<Area> {
    let all = (0..groups as i32).map(|i| [x + i % row * (w / row), y + i / row * GROUP, w / row, GROUP]);
    all.filter(|p| p[1] + p[3] <= y + h).collect()
}

/// What a box as wide as the panel has within its frame, which is wider on the right.
fn within_box([x, y, w, h]: Area) -> Area {
    [x + FRAME, y + FRAME, w - FRAME - RIGHT, h - 2 * FRAME]
}

fn on(area: &Area, (x, y): (f32, f32)) -> bool {
    places::contains(*area, x as i32, y as i32)
}

fn rect(a: Area) -> [f32; 4] {
    a.map(|v| v as f32)
}

impl Glance {
    fn is_chosen(&self, what: What) -> bool {
        self.chosen.as_ref().is_some_and(|c| c.contains(&what))
    }

    /// What is counted, in the order of the player.
    fn shown(&self) -> Vec<Count> {
        let of = |what: &What| self.all.iter().find(|c| c.what == *what).copied();
        let mut shown: Vec<Count> = self.chosen.iter().flatten().filter_map(of).collect();
        if self.block {
            shown.sort_by_key(|c| c.what.sort());
        }
        shown
    }

    /// The entry at a point: among the numbers, or in the list.
    fn at(&self, at: (f32, f32)) -> Option<(What, bool)> {
        let drawn = self.drawn.as_ref()?;
        let in_list = drawn.list.as_ref().and_then(|l| self.all.get(l.cells.iter().position(|c| on(c, at))?));
        if let Some(c) = in_list {
            return Some((c.what, true));
        }
        self.shown().get(drawn.cells.iter().position(|c| on(c, at))?).map(|c| (c.what, false))
    }

    fn on_list(&self, at: (f32, f32)) -> bool {
        self.drawn.as_ref().and_then(|d| d.list.as_ref()).is_some_and(|l| on(&l.area, at))
    }

    pub fn covers(&self, x: f32, y: f32) -> bool {
        self.drawn.as_ref().is_some_and(|d| on(&d.area, (x, y)) || on(&d.bands, (x, y))) || self.on_list((x, y))
    }

    /// The place of the number or the button under the pointer, and what stays free around it
    /// (`None`: it is below the panel, a part of that).
    pub(super) fn pointed(&self, x: f32, y: f32) -> Option<([f32; 4], Option<[f32; 4]>)> {
        let drawn = self.drawn.as_ref()?;
        if let Some(list) = &drawn.list {
            let buttons = drawn.buttons.iter().map(|b| &b.0);
            if let Some(there) = list.cells.iter().chain(buttons).find(|c| on(c, (x, y))) {
                return Some((rect(*there), Some(rect(list.area))));
            }
        }
        let mut own = drawn.cells.iter().chain(drawn.groups.iter().map(|g| &g.0)).chain(&drawn.more).chain(&drawn.back);
        let in_bands = on(&drawn.bands, (x, y));
        let thing = own.find(|c| on(c, (x, y))).unwrap_or(if in_bands { &drawn.bands } else { &drawn.area });
        Some((rect(*thing), (!drawn.below && !in_bands).then(|| rect(drawn.area))))
    }

    /// The list to choose from, if it is open beside the panel.
    pub(super) fn list_beside(&self) -> Option<[f32; 4]> {
        let drawn = self.drawn.as_ref().filter(|d| d.below)?;
        drawn.list.as_ref().map(|l| rect(l.area))
    }

    /// On the arrow that leads back to the panel.
    fn on_back(&self, at: (f32, f32)) -> bool {
        self.drawn.as_ref().and_then(|d| d.back).is_some_and(|b| on(&b, at))
    }

    /// How far down the bar in the corner goes.
    pub fn height(&self) -> f32 {
        self.drawn.as_ref().filter(|d| !d.below).map_or(0.0, |d| (d.area[1] + d.area[3]) as f32)
    }

    /// They have the time with them.
    pub fn has_clock(&self) -> bool {
        self.drawn.as_ref().is_some_and(|d| d.clock)
    }

    /// The block is there and has all groups, so that no column has to come for them.
    pub(super) fn has_groups(&self) -> bool {
        self.drawn.as_ref().is_some_and(|d| (d.more.is_some() || d.bands[3] > 0) && d.groups.len() == self.groups.len())
    }

    /// The group in the block at a point.
    pub(super) fn group_at(&self, x: f32, y: f32) -> Option<u8> {
        self.drawn.as_ref()?.groups.iter().find(|g| on(&g.0, (x, y))).map(|g| g.1)
    }

    /// The second view of the map has to go for them.
    pub(super) fn takes_window(&self) -> bool {
        !self.boxes && self.block
    }

    /// Which of them stand at the lower end of the panel. `boxes`: each in a box of its own.
    pub(super) fn settle(&mut self, block: bool, with_groups: bool, boxes: bool) {
        if block != self.block {
            // (the block has numbers of its own)
            (self.chosen, self.open) = (None, false);
        }
        (self.block, self.with_groups, self.boxes) = (block, with_groups, boxes);
    }

    /// The overview has places for them, or has not any more.
    pub(super) fn settle_slots(&mut self, slots: bool) {
        if slots != self.slots && !self.block {
            (self.chosen, self.open) = (None, slots && self.editing);
            self.presses = if self.open { presses() } else { Vec::new() };
        } else if slots {
            self.editing = self.open;
        }
        self.slots = slots;
    }

    /// The overview may have places for them. (The bar at the top right has the player's numbers else.)
    pub(super) fn may_have_slots(&self) -> bool {
        !self.block && !glance::bar()
    }

    /// There are numbers for them, or somebody is about to choose some.
    pub(super) fn needs_slots(&self) -> bool {
        self.may_have_slots() && (self.editing || cfg!(not(test)) && crate::settings::get().counters.get(SLOTS).is_some_and(|all| !all.is_empty()))
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// The button beside the overview's name: the list is opened or closed.
    pub(super) fn edit_slots(&mut self) {
        self.editing = !std::mem::take(&mut self.was_open) && !self.open;
        self.open = self.editing;
        self.presses = if self.open { presses() } else { Vec::new() };
    }

    /// The goods among them, for what is left of each.
    pub(super) fn goods_in_slots(&self) -> Vec<u8> {
        let chosen = self.chosen.iter().flatten().take(if self.in_slots() { MOST_SLOTS } else { 0 });
        chosen.filter_map(|what| if let What::Good(good) = what { Some(*good) } else { None }).collect()
    }

    /// They are nowhere but in the overview. (With the bar at the top right both have the same ones.)
    fn in_slots(&self) -> bool {
        self.slots && !self.block && !glance::bar()
    }

    /// Under which name the numbers are kept: the block has its own, and begins with those that belong
    /// there whatever somebody had in the corner before.
    fn kept(&self) -> &'static str {
        if self.block {
            glance::BLOCK
        } else if self.in_slots() {
            SLOTS
        } else {
            GAME
        }
    }

    /// The numbers are a block of the panel.
    pub(super) fn in_block(&self) -> bool {
        self.block
    }

    /// There are any numbers of one's choice.
    pub(super) fn counts(&self) -> bool {
        glance::bar() || self.block || self.slots
    }

    pub(super) fn has_no_groups(&self) -> bool {
        self.groups.is_empty()
    }

    /// Where the next settler or pile is that the number at a point counts.
    pub(super) fn find(&mut self, g: &Game, player: u8, x: f32, y: f32) -> Option<Pos> {
        let (what, _) = self.at((x, y))?;
        let last = self.found.filter(|f| f.0 == what).map(|f| f.1);
        let counts = |kind: &Kind| match (kind, what) {
            (Kind::Settler(s), What::Idle(n)) => idle(s) == Some(n),
            (Kind::Settler(s), What::Trade(t)) => s.stype == t,
            (Kind::Settler(s), What::Sum(SOLDIERS)) => is_soldier(s.stype),
            (Kind::Pile(p), What::Good(good)) => p.good == good && p.amount > 0,
            (Kind::Pile(p), What::Sum(n)) => parts(n).contains(&p.good) && p.amount > 0,
            _ => false,
        };
        let all = g.entities.iter().filter(|e| e.alive && e.owner == player && counts(&e.kind));
        let id = places::next(all.map(|e| e.id), last)?;
        self.found = Some((what, id));
        g.entities.get(id).map(|e| e.pos)
    }

    /// Takes something in, or out again.
    pub(super) fn toggle(&mut self, what: What) {
        let was = self.is_chosen(what);
        if !was && self.in_slots() && self.chosen.as_ref().is_some_and(|c| c.len() >= MOST_SLOTS) {
            return;
        }
        let chosen = self.chosen.get_or_insert_default();
        chosen.retain(|c| *c != what);
        chosen.extend((!was).then_some(what));
        self.keep();
    }

    fn ids(&self) -> Vec<String> {
        self.chosen.iter().flatten().filter_map(|c| c.id()).collect()
    }

    fn keep(&self) {
        glance::choose(self.kept(), &self.ids());
    }

    /// Something goes down on the numbers or the list; false: it is not for them.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        self.was_open = self.open;
        if !self.covers(x, y) {
            // (elsewhere in the interface the click counts for what is there)
            self.open = false;
            return false;
        }
        if self.on_back((x, y)) {
            self.open = false;
            crate::options::choose([("stock_view", glance::PANEL)]);
            return true;
        }
        let button = self.drawn.as_ref().and_then(|d| d.buttons.iter().find(|b| on(&b.0, (x, y)))).map(|b| b.1.clone());
        match (button, self.at((x, y))) {
            (Some(Press::Set(_, all)), _) => {
                self.chosen = Some(all.iter().filter_map(|id| What::from_id(id)).collect());
                self.keep();
            }
            (Some(Press::Keep(_)), _) => {
                glance::keep(GAME, &self.ids());
                self.presses = presses();
            }
            (Some(Press::Stand(view)), _) => {
                self.open = false;
                crate::options::choose([("stock_view", view)]);
            }
            (None, Some((what, true))) => self.toggle(what),
            // (between two entries of the list nothing happens)
            (None, None) if self.on_list((x, y)) => {}
            // (nor between two groups)
            (None, None) if self.drawn.as_ref().is_some_and(|d| on(&d.bands, (x, y))) => {}
            // (a number may be pulled somewhere else: what it does comes when it is let go)
            (None, Some((what, false))) => {
                let from = self.shown().iter().position(|c| c.what == what);
                self.pull = from.map(|from| Pull { from, at: (x, y), pulled: false });
            }
            // (in the block there is a button for it, and much room beside)
            (None, None) if self.drawn.as_ref().and_then(|d| d.more).is_some_and(|m| !on(&m, (x, y))) => self.open = false,
            // (a place without a number)
            (None, None) if self.in_slots() => {}
            (None, None) => self.turn_list(),
        }
        true
    }

    pub(super) fn pulled(&mut self, x: f32, y: f32) {
        if let Some(pull) = &mut self.pull {
            pull.pulled |= (x - pull.at.0).abs().max((y - pull.at.1).abs()) > PULLED;
        }
    }

    /// A number is let go: it takes the place of the one there; and what it is if it was not pulled.
    pub(super) fn let_go(&mut self, x: f32, y: f32) -> Option<What> {
        let pull = self.pull.take()?;
        let shown = self.shown();
        let from = shown.get(pull.from)?.what;
        if !pull.pulled {
            return Some(from);
        }
        let to = self.at((x, y)).filter(|to| !to.1)?.0;
        // (there may be some between them that this tribe does not have)
        let chosen = self.chosen.as_mut()?;
        let place = |what| chosen.iter().position(|c| *c == what);
        let (from, to) = (place(from)?, place(to)?);
        rows::put(chosen, from, to);
        self.keep();
        None
    }

    pub(super) fn turn_list(&mut self) {
        self.open = !self.open;
        self.presses = if self.open { presses() } else { Vec::new() };
    }
}

impl Ui {
    /// The numbers are a block of the panel.
    pub fn has_number_block(&self) -> bool {
        self.glance.block
    }

    /// Closes the list, and the box about the numbers in the corner; false if both were closed.
    pub fn close_counters(&mut self) -> bool {
        std::mem::take(&mut self.glance.open) | std::mem::take(&mut self.pulse_open)
    }

    /// The goods of the page with all goods, as they stand there.
    pub(super) fn counted_goods(&self) -> Vec<u8> {
        let Some(page) = self.container(GOODS) else { return Vec::new() };
        let place = |good: u8| page.controls.iter().find(|k| k.kind == 6 && self.tip_good.get(&k.tooltip) == Some(&good)).map(|k| (k.y, k.x));
        let bound = self.bindings.iter().filter(|b| b.0 == GOODS);
        let goods = bound.filter_map(|b| if let Bind::Good(good) = b.2 { Some(good) } else { None });
        let mut goods: Vec<_> = goods.map(|good| (place(good), good)).collect();
        goods.sort_unstable();
        goods.dedup();
        goods.into_iter().map(|g| g.1).collect()
    }

    /// The trades of the page with all settlers, as they stand there. (Who has no work is counted by itself.)
    fn listed_trades(&self) -> Vec<u16> {
        const SETTLERS: usize = 31;
        let Some(page) = self.container(SETTLERS) else { return Vec::new() };
        let mut all: Vec<(u16, u16, u16)> = Vec::new();
        for k in page.controls.iter().filter(|k| k.kind == 6 && k.height > k.width) {
            if let Some([t]) = self.tip_jobs.get(&k.tooltip).map(Vec::as_slice)
                && ![settler::CARRIER, settler::DIGGER, settler::BUILDER].contains(t)
                && !is_soldier(*t)
                && !all.iter().any(|a| a.2 == *t)
            {
                all.push((k.y, k.x, *t));
            }
        }
        all.sort_unstable();
        all.into_iter().map(|a| a.2).collect()
    }

    /// Once per frame, before it is drawn.
    pub(super) fn fill_glance(&mut self, g: &Game, stats: &Stats) {
        if !self.glance.counts() && !self.glance.with_groups {
            self.glance = Glance { boxes: self.glance.boxes, slots: self.glance.slots, editing: self.glance.editing, open: self.glance.open, was_open: self.glance.was_open, ..Glance::default() };
            return;
        }
        // (a preset brings its own)
        let version = crate::options::version();
        if self.glance.chosen.is_none() || self.glance.version != version {
            self.glance.version = version;
            self.glance.chosen = Some(glance::chosen_or(self.glance.kept(), if self.glance.in_slots() { Vec::new() } else { glance::set(GAME, glance::OVERVIEW) }).iter().filter_map(|id| What::from_id(id)).collect());
        }
        self.glance.groups = if self.glance.with_groups { self.banded(g) } else { Vec::new() };
        let player = self.player;
        let empty = Vec::new();
        let mine = stats.goods.get(player.saturating_sub(1) as usize).unwrap_or(&empty);
        let there = |good: &u8| mine.get(usize::from(*good)).copied().unwrap_or(0);
        let state = g.players.get(player.saturating_sub(1) as usize);
        let of = |stype: u16| stats.settlers.get(&(player, stype)).copied().unwrap_or(0);
        let sum = |n: usize| match SUMS[n].0 {
            "beds" => state.map_or(0, |p| u32::try_from(p.beds).unwrap_or(0)),
            "soldiers" => (0..100).filter(|t| is_soldier(*t)).map(of).sum(),
            "offence" => (g.offence(player) * 100 / 256).max(0) as u32,
            "defence" => (g.defence(player) * 100 / 256).max(0) as u32,
            "mana" => state.map_or(0, |p| u32::try_from(p.mana).unwrap_or(0)),
            _ => parts(n).iter().map(there).sum(),
        };
        let one = |what: What, n: u32| Count { what, n, free: None };
        let idle = stats.waiting.iter().enumerate().map(|(i, &n)| one(What::Idle(i), n));
        let sums = (0..SUMS.len()).map(|i| one(What::Sum(i), sum(i)));
        // (in the places of the overview there is room for any trade; else those that somebody has added)
        let mut wanted: Vec<u16> = if self.glance.in_slots() { self.listed_trades() } else { Vec::new() };
        let added = self.glance.chosen.iter().flatten().filter_map(|c| if let What::Trade(t) = c { Some(*t) } else { None });
        added.for_each(|t| if !wanted.contains(&t) { wanted.push(t) });
        let trades = wanted.into_iter().map(|t| one(What::Trade(t), of(t)));
        let goods = self.counted_goods().into_iter().map(|good| Count { free: self.wares.free(good), ..one(What::Good(good), there(&good)) });
        self.glance.all = idle.chain(sums).chain(trades).chain(goods).collect();
    }

    fn name_of(&self, what: What) -> String {
        let tip = |id: u16| self.container(tables::OVERVIEW).and_then(|c| c.controls.iter().find(|k| k.id == id)).map(|k| self.text_id(k.tooltip));
        match what {
            What::Idle(0) => tr!("counters-carriers"),
            What::Idle(1) => tr!("counters-diggers"),
            What::Idle(2) => tr!("counters-builders"),
            What::Idle(_) => tr!("counters-workers"),
            What::Sum(TOOLS) => tr!("counters-tools"),
            What::Sum(n) => tip(SUMS[n].1).unwrap_or_default(),
            What::Trade(stype) => {
                let text = self.tip_jobs.iter().filter(|t| t.1.as_slice() == [stype]).map(|t| *t.0).min();
                text.map(|t| self.text_id(t)).unwrap_or_default()
            }
            What::Good(good) => self.good_name(good),
        }
    }

    /// The name of what is under the pointer, and a number for it.
    pub(super) fn glance_tip(&self, x: f32, y: f32) -> Option<(u64, String)> {
        if !self.glance.covers(x, y) {
            return None;
        }
        if self.glance.on_back((x, y)) {
            return Some((1 << 40 | 1 << 29, tr!("counters-back")));
        }
        let buttons = self.glance.drawn.iter().flat_map(|d| &d.buttons);
        if let Some((i, b)) = buttons.enumerate().find(|(_, b)| on(&b.0, (x, y))) {
            return Some((1 << 40 | 1 << 30 | i as u64, about(&b.1)));
        }
        if let Some(band) = self.glance.group_at(x, y).and_then(|n| self.glance.groups.iter().find(|b| b.n == n)) {
            return Some((1 << 40 | 1 << 31 | u64::from(band.n), tr!("counters-group", number = band.n, count = band.count, percent = band.percent)));
        }
        if self.glance.drawn.as_ref().is_some_and(|d| on(&d.bands, (x, y))) {
            return None;
        }
        let Some((what, listed)) = self.glance.at((x, y)) else {
            let more = self.glance.drawn.as_ref().and_then(|d| d.more);
            return more.is_none_or(|m| on(&m, (x, y))).then(|| (1 << 40, tr!("counters-choose")));
        };
        let n = match what {
            What::Idle(n) => n as u64,
            What::Sum(n) => 50 + n as u64,
            What::Good(good) => 100 + u64::from(good),
            What::Trade(t) => 1000 + u64::from(t),
        };
        let count = self.glance.all.iter().find(|c| c.what == what);
        let name = match count.and_then(|c| c.free) {
            Some((free, _)) => tr!("counters-free", what = &self.name_of(what), n = free),
            None => self.name_of(what),
        };
        Some((1 << 40 | 1 << 20 | u64::from(listed) << 19 | n, name))
    }

    /// What a number or a picture of a page counts, to have it here too.
    pub(super) fn counted_at(&self, x: f32, y: f32) -> Option<What> {
        if let Some(what) = self.overview_counts(x, y) {
            return Some(what);
        }
        let (c, k) = self.control_at(x, y)?;
        let bound = self.bindings.iter().find(|b| b.0 == c && b.1 == k.id).map(|b| match &b.2 {
            Bind::Good(good) => Some(What::Good(*good)),
            Bind::Jobs(of) => of.first().filter(|_| of.len() == 1).map(|t| What::Trade(*t)),
            Bind::Free => Some(What::Idle(0)),
            Bind::Beds => Some(What::Sum(0)),
            Bind::Working | Bind::Strike => None,
        });
        if let Some(what) = bound {
            return what;
        }
        if c == tables::OVERVIEW {
            // (the numbers have their pictures' order, but not their distance)
            let number = match k.id {
                622 => return Some(What::Good(good::BOARD)),
                618 => return Some(What::Good(good::BOARD)),
                619 | 623 => return Some(What::Good(good::STONE)),
                621 | 625 => return Some(What::Good(good::GOLDBAR)),
                626 | 631 => return Some(What::Idle(0)),
                624 => 620,
                630 => 629,
                632 => 627,
                633 => 628,
                637 => 634,
                638 => 635,
                639 => 636,
                id => id,
            };
            return SUMS.iter().position(|s| s.1 != 0 && s.1 == number).map(What::Sum);
        }
        if k.tooltip == 0xFFFF {
            return self.static_good.get(&k.image).filter(|_| k.kind == 6).map(|g| What::Good(*g));
        }
        let good = self.tip_good.get(&k.tooltip).map(|g| What::Good(*g));
        good.or_else(|| self.tip_jobs.get(&k.tooltip).filter(|t| t.len() == 1).map(|t| What::Trade(t[0])))
    }

    /// The picture of a settler in one of the pages.
    fn figure_image(&self, stype: u16) -> Option<u16> {
        let of = |c: usize| {
            let page = self.container(c)?;
            page.controls.iter().find(|k| k.image > 0 && self.is_figure(c, k, stype)).map(|k| k.image)
        };
        [32, 31, 30].into_iter().find_map(of)
    }

    /// The game's own picture of somebody: the one with orders, or that of a page.
    pub(super) fn settler_image(&self, stype: u16) -> Option<u16> {
        self.member_image(stype).or_else(|| self.figure_image(stype))
    }

    fn glance_picture(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, what: What) -> Vec<(SpriteRef, [f32; 2])> {
        const SMITH: u16 = 15;
        let (shown, image) = match what {
            What::Good(good) => (Some(Shown::Good(good)), self.good_icon.get(&good).copied()),
            What::Sum(TOOLS) => (Some(Shown::Good(good::HAMMER)), self.good_icon.get(&good::HAMMER).copied()),
            What::Sum(n) => {
                let control = |c: &wusel_formats::guidat::Container| c.controls.iter().find(|k| k.id == SUMS[n].1).map(|k| k.image);
                ((n == SOLDIERS).then_some(Shown::Settler(super::guise::SWORDSMAN)), self.container(tables::OVERVIEW).and_then(control))
            }
            What::Idle(_) | What::Trade(_) => {
                let stype = if let What::Idle(n) = what { [settler::CARRIER, settler::DIGGER, settler::BUILDER, SMITH][n.min(3)] } else if let What::Trade(t) = what { t } else { 0 };
                (Some(Shown::Settler(stype)), self.sunken_image(stype).or_else(|| self.figure_image(stype)))
            }
        };
        if let (Some(people), Some(shown)) = (self.guise, shown) {
            let own = cache.icon((device, queue), shown, people, self.player.saturating_sub(1), false);
            if !own.is_empty() {
                return own;
            }
        }
        let sprite = image.zip(sets.get(self.set)).and_then(|(i, gfx)| cache.get(device, queue, gfx, i as usize, 0));
        sprite.map(|s| (s, [0.0; 2])).into_iter().collect()
    }

    /// The parts of a good's picture, and where they are.
    pub(crate) fn good_picture(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, good: u8) -> Vec<(SpriteRef, [f32; 2])> {
        self.glance_picture(gpu, cache, sets, What::Good(good))
    }

    /// The picture of somebody in a group.
    pub(super) fn member_picture(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, who: Member) -> Vec<(SpriteRef, [f32; 2])> {
        let (device, queue) = gpu;
        let player = self.player.saturating_sub(1);
        let own = self.guise.map(|people| match who {
            Member::Settler(stype) => cache.icon(gpu, Shown::Settler(stype), people, player, false),
            Member::Vehicle(vtype) => cache.machine(gpu, vtype, people, player),
        });
        if let Some(own) = own.filter(|o| !o.is_empty()) {
            return own;
        }
        let sprite = match who {
            Member::Settler(stype) => {
                // (those of the Dark Tribe look different from the others, whom the interface shows)
                let image = if self.tribe == wusel_game::military::DARK_TRIBE { None } else { self.settler_image(stype) };
                match image {
                    Some(i) => sets.get(self.set).and_then(|gfx| cache.get(device, queue, gfx, i as usize, 0)),
                    // (the interface has none of a donkey: as it stands on the map)
                    None => sets.get(20 + u32::from(wusel_game::folk::person(self.tribe, stype))).and_then(|gfx| {
                        let job = crate::objects::group_job(gfx, wusel_game::folk::moves_like(stype) as usize, 1)?;
                        cache.get(device, queue, gfx, gfx.frame(job, 1, 0)?, player)
                    }),
                }
            }
            Member::Vehicle(vtype) => sets.get(crate::scene::vehicle_set(self.tribe)).and_then(|gfx| {
                let job = crate::scene::vehicle_job(vtype);
                let frame = gfx.frame(job, 1, 0).or_else(|| gfx.frame(job, 2, 0))?;
                cache.get(device, queue, gfx, frame, player)
            }),
        };
        sprite.map(|s| (s, [0.0; 2])).into_iter().collect()
    }

    /// How wide a number is, and what stands beside it.
    fn number_width(&mut self, c: &Count, font: u8) -> i32 {
        let mut wide = |text: &str, font: u8| self.text.line_width(text, font).ceil() as i32;
        let free = c.free.map_or(0, |f| 3 + wide(&f.0.to_string(), SMALL));
        wide(&c.text(), font).max(wide("00", font)) + free
    }

    /// How many numbers of each kind there are, and how wide the widest of the large ones is.
    fn sorts(&mut self, shown: &[Count]) -> ([usize; 3], i32) {
        let numbers = [Sort::Goods, Sort::People, Sort::Strength].map(|sort| shown.iter().filter(|c| c.what.sort() == sort).count());
        let large = shown.iter().filter(|c| c.what.sort() != Sort::Strength);
        (numbers, large.map(|c| self.number_width(c, NUMBER)).max().unwrap_or(0).max(self.text.line_width("000", NUMBER).ceil() as i32))
    }

    /// How high a box with the numbers is with this much room, and how high at least if all of them
    /// are to be there.
    pub(super) fn numbers_high(&mut self, room: i32) -> [i32; 2] {
        let shown = self.glance.shown();
        let (numbers, widest) = self.sorts(&shown);
        let inner = |high: i32| within_box([0, 0, super::edges::WIDTH as i32, high]);
        let end = |high: i32| {
            let b = block(inner(high), numbers, widest, 0)?;
            Some((b.cells.len(), b.end() + FRAME))
        };
        let Some((there, all)) = end(room) else { return [0; 2] };
        if there < shown.len() {
            return [all; 2];
        }
        let (mut few, mut enough) = (0, all);
        while few + 1 < enough {
            let middle = (few + enough) / 2;
            if end(middle).is_some_and(|e| e.0 == shown.len()) { enough = middle } else { few = middle }
        }
        [all, enough]
    }

    /// The same of the groups: a line with up to four of them, and more lines for more. Nothing at all
    /// while there are none.
    pub(super) fn groups_high(&self) -> [i32; 2] {
        let rows = self.glance.groups.len().div_ceil(BESIDE.len());
        [rows, rows.min(1)].map(|rows| if rows > 0 { rows as i32 * GROUP + 2 * FRAME } else { 0 })
    }

    /// The box with the groups: where it is, and where they are.
    fn draw_groups(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) -> Option<(Area, Vec<(Area, u8)>)> {
        let p = self.below_at(Part::Groups)?;
        let area = [0, p.y, super::edges::WIDTH as i32, p.high];
        let (rows, many) = ((p.high - 2 * FRAME) / GROUP, self.glance.groups.len() as i32);
        let row = BESIDE.into_iter().find(|row| (many + row - 1) / row <= rows).unwrap_or(BESIDE[3]);
        let groups = self.glance.groups.clone();
        let all = bands(within_box(area), groups.len(), row);
        for (&at, band) in all.iter().zip(&groups) {
            if on(&at, self.pointer) {
                outline(batch, white, rect(at), UNDER);
            }
            self.draw_band(gpu, cache, sets, batch, white, rect(at), band);
        }
        Some((area, all.into_iter().zip(groups.iter().map(|b| b.n)).collect()))
    }

    /// The option `stock_view` puts something below the panel, but the window ends before it.
    pub(super) fn no_room_below(&self) -> bool {
        // (the original's overview begins where the panel ends; with fewer pages it can be elsewhere)
        let Some(k) = self.container(tables::OVERVIEW) else { return false };
        let left = self.screen.1 as i32 - if self.has_boxes() { self.pages_end() } else { i32::from(k.y) };
        if below::is_asked(Part::Numbers) {
            // (one number is the least)
            let inner = [0, 0, super::edges::WIDTH as i32 - FRAME - RIGHT, left - 2 * FRAME];
            block(inner, [1, 0, 0], 0, 0).is_none()
        } else {
            below::is_asked(Part::Overview) && left < i32::from(k.height)
        }
    }

    /// The places in the overview, one after the other, and a sign on the next free one.
    fn draw_slots(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        let Some(places) = self.slot_places() else {
            self.glance.drawn = None;
            return;
        };
        let area = |r: [f32; 4]| r.map(|v| v.round() as i32);
        let shown: Vec<Count> = self.glance.shown().into_iter().take(MOST_SLOTS).collect();
        let cells: Vec<Area> = places.iter().take(shown.len()).map(|p| area(*p)).collect();
        let (hover, pull) = (self.pointer, self.glance.pull.filter(|p| p.pulled));
        for (i, (&cell, count)) in cells.iter().zip(&shown).enumerate() {
            if on(&cell, hover) {
                outline(batch, white, rect(cell), if pull.is_some() { CHOSEN } else { UNDER });
            }
            if pull.is_none_or(|p| p.from != i) {
                self.draw_slot(gpu, cache, sets, batch, rect(cell), count);
            }
        }
        // (only while there is a list to choose from)
        let more = places.get(shown.len()).filter(|_| self.glance.open).map(|p| area(*p));
        if let Some(at) = more {
            let [x, y, w, _] = rect(at);
            let plate = [x + ((w - 24.0) / 2.0).round(), y + 6.0, 24.0, 24.0];
            self.draw_button(gpu, cache, sets, batch, white, plate, self.glance.open, on(&at, hover));
            self.glance.signs.draw(gpu, cache, batch, Sign::More, signs::GOLD, [plate[0] + 4.0, plate[1] + 4.0, 16.0, 16.0]);
        }
        let (first, last) = (area(places[0]), area(places[places.len() - 1]));
        let mut drawn = Drawn { area: [first[0], first[1], last[0] + last[2] - first[0], last[1] + last[3] - first[1]], cells, below: true, more, ..Drawn::default() };
        if self.glance.open {
            let pic = if self.touch { 28 } else { 24 };
            self.draw_list(gpu, cache, sets, batch, (super::edges::WIDTH as i32 + 4, 4), &mut drawn, pic);
        }
        if let Some(count) = pull.and_then(|p| shown.get(p.from)) {
            self.draw_slot(gpu, cache, sets, batch, [hover.0 - 17.0, hover.1 - 16.0, 35.0, 58.0], count);
        }
        self.glance.drawn = Some(drawn);
    }

    /// A picture as the others of the overview, how many there are, and below it what of a good is left.
    fn draw_slot(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, _]: [f32; 4], count: &Count) {
        const SMITH: u16 = 15;
        let at = [x + (w - 32.0) / 2.0, y + 1.0, 32.0, 33.0];
        let who = match count.what {
            What::Idle(n) => Some([settler::CARRIER, settler::DIGGER, settler::BUILDER, SMITH][n.min(3)]),
            What::Trade(t) => Some(t),
            _ => None,
        };
        match who {
            Some(stype) => self.draw_sunken(gpu, cache, sets, batch, at, Some(Member::Settler(stype))),
            None => {
                let picture = self.glance_picture(gpu, cache, sets, count.what);
                crate::guise::into_frame(batch, &picture, at);
            }
        }
        self.write_slot(gpu, cache, batch, [x, y + 33.0, w, 18.0], count.n, matches!(count.what, What::Sum(n) if matches!(SUMS[n].0, "offence" | "defence")), if let What::Good(good) = count.what { Some(good) } else { None });
    }

    /// The lower part of the panel: the numbers, and below them the groups there are. False: there is
    /// no room for it.
    fn draw_block(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) -> bool {
        let boxes = self.glance.boxes;
        let place = if boxes {
            self.below_at(Part::Numbers).map(|p| [0, p.y, super::edges::WIDTH as i32, p.high])
        } else {
            self.rest().map(|r| r.map(|v| v as i32))
        };
        let Some(mut area) = place else { return false };
        let shown = self.glance.shown();
        let groups = if boxes { Vec::new() } else { self.glance.groups.clone() };
        let (numbers, widest) = self.sorts(&shown);
        let Some(all) = block(within_box(area), numbers, widest, groups.len()) else { return false };
        // (where the panel goes on to the lower edge it has its ground already)
        if boxes || self.ground().is_none() {
            area[3] = all.end() + FRAME - area[1];
            self.draw_panel_box(gpu, cache, sets, batch, rect(area));
        }
        let hover = self.pointer;
        let pull = self.glance.pull.filter(|p| p.pulled);
        for (i, (&cell, count)) in all.cells.iter().zip(&shown).enumerate() {
            if pull.is_some_and(|p| p.from == i) {
                continue;
            }
            if on(&cell, hover) {
                outline(batch, white, rect(cell), if pull.is_some() { CHOSEN } else { UNDER });
            }
            if i >= all.low {
                self.draw_count(gpu, cache, sets, batch, rect(cell), LOW.0 as f32, count, NUMBER);
            } else if all.under {
                self.draw_count_below(gpu, cache, sets, batch, rect(cell), all.pic as f32, count);
            } else {
                self.draw_count(gpu, cache, sets, batch, rect(cell), all.pic as f32, count, NUMBER);
            }
        }
        for &line in &all.lines {
            let [x, y, w, h] = rect(line);
            // (dark, and light beside it, like the edges of the panel's stone)
            let beside = if w > h { [x, y + 1.0, w, h] } else { [x + 1.0, y, w, h] };
            batch.push_rect(white, [x, y, w, h], [20, 20, 10, 160]);
            batch.push_rect(white, beside, [220, 215, 180, 110]);
        }
        // a plate as large as a picture
        let [x, y, w, h] = rect(all.more);
        let side = (all.pic.min(26) as f32).min(h - 2.0);
        let plate = if h <= BUTTON as f32 { [x + w - side - 2.0, y + 1.0, side, side] } else if all.under { [x + ((w - side) / 2.0).round(), y + 4.0, side, side] } else { [x + 2.0, y + ((h - side) / 2.0).round(), side, side] };
        self.draw_button(gpu, cache, sets, batch, white, plate, self.glance.open, on(&all.more, hover));
        let [px, py, pw, ph] = plate;
        self.glance.signs.draw(gpu, cache, batch, Sign::More, signs::GOLD, [px + 4.0, py + 4.0, pw - 8.0, ph - 8.0]);
        for (&at, band) in all.groups.iter().zip(&groups) {
            if on(&at, hover) {
                outline(batch, white, rect(at), UNDER);
            }
            self.draw_band(gpu, cache, sets, batch, white, rect(at), band);
        }
        let shown_groups = all.groups.iter().copied().zip(groups.iter().map(|b| b.n)).collect();
        let mut drawn = Drawn { area, cells: all.cells, below: true, more: Some(all.more), groups: shown_groups, ..Drawn::default() };
        if self.glance.open {
            let pic = if self.touch { 28 } else { 24 };
            self.draw_list(gpu, cache, sets, batch, (super::edges::WIDTH as i32 + 4, 4), &mut drawn, pic);
        }
        if let Some(count) = pull.and_then(|p| shown.get(p.from)) {
            let pic = all.pic as f32;
            self.draw_count(gpu, cache, sets, batch, [hover.0 - pic / 2.0, hover.1 - pic / 2.0, pic + widest as f32 + 6.0, pic + 3.0], pic, count, NUMBER);
        }
        self.glance.drawn = Some(drawn);
        true
    }

    /// A group: its number, who, how many, and their health.
    #[allow(clippy::too_many_arguments)]
    fn draw_band(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, h]: [f32; 4], band: &Band) {
        const HIGH: f32 = 7.0;
        const LONG: f32 = 72.0;
        let (device, queue) = gpu;
        // (three and four beside each other have the bar below the number, and no picture)
        let narrow = w < 80.0;
        self.text.draw(device, queue, &mut cache.atlas, batch, &band.n.to_string(), SMALL, [x + 3.0, y, 12.0, if narrow { h - 7.0 } else { h }], Align::Left, true, false);
        if let Some(who) = band.who.filter(|_| !narrow) {
            let picture = self.member_picture(gpu, cache, sets, who);
            crate::guise::into_frame(batch, &picture, [x + 15.0, y + 1.0, 24.0, h - 2.0]);
        }
        let count = if narrow { [x + if w < 50.0 { 13.0 } else { 20.0 }, y, w - 14.0, h - 7.0] } else { [x + 42.0, y, 26.0, h] };
        self.text.draw(device, queue, &mut cache.atlas, batch, &band.count.to_string(), NUMBER, count, Align::Left, true, false);
        let bar = if narrow { [x + 3.0, y + h - 8.0, w - 7.0, HIGH] } else { [x + 66.0, y + ((h - HIGH) / 2.0).round(), (w - 70.0).min(LONG), HIGH] };
        let full = ((bar[2] - 2.0) * band.percent.min(100) as f32 / 100.0).round();
        batch.push_rect(white, bar, [20, 14, 8, 255]);
        let within = |from: f32, wide: f32| [bar[0] + 1.0 + from, bar[1] + 1.0, wide, HIGH - 2.0];
        for (at, dark, light) in [(within(0.0, full), [10, 130, 3, 255], [90, 220, 70, 255]), (within(full, bar[2] - 2.0 - full), [120, 4, 12, 255], [190, 50, 40, 255])] {
            if at[2] > 0.0 {
                batch.push_rect(white, at, dark);
                batch.push_rect(white, [at[0], at[1], at[2], 2.0], light);
            }
        }
    }

    /// A picture with its number below, as the original's overview has them.
    #[allow(clippy::too_many_arguments)]
    fn draw_count_below(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, _]: [f32; 4], pic: f32, count: &Count) {
        let picture = self.glance_picture(gpu, cache, sets, count.what);
        crate::guise::into_frame(batch, &picture, [x + 1.0, y + 1.0, w - 2.0, pic]);
        let text = count.text();
        let line = TextRenderer::line_height(NUMBER);
        let free = count.free.map(|(n, falls)| (n.to_string(), if falls { super::wares::FALLS } else { SMALL }));
        let wide = self.text.line_width(&text, NUMBER).ceil();
        let more = free.as_ref().map_or(0.0, |f| 3.0 + self.text.line_width(&f.0, f.1).ceil());
        let left = x + ((w - wide - more) / 2.0).round();
        self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &text, NUMBER, [left, y + pic + 1.0, w, line], Align::Left, true, false);
        if let Some((free, font)) = free {
            self.text.draw(gpu.0, gpu.1, &mut cache.atlas, batch, &free, font, [left + wide + 3.0, y + pic + 3.0, w, line], Align::Left, true, false);
        }
    }

    /// Draws the numbers, and the list if it is open; and the groups if they have a box.
    pub(super) fn draw_glance(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        if self.glance.chosen.is_none() {
            return;
        }
        let groups = self.draw_groups((device, queue), cache, sets, batch, white);
        self.draw_numbers((device, queue), cache, sets, batch, white);
        if let Some((bands, groups)) = groups {
            let drawn = self.glance.drawn.get_or_insert_default();
            (drawn.bands, drawn.groups) = (bands, groups);
        }
    }

    fn draw_numbers(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        let (device, queue) = gpu;
        if self.glance.block && self.draw_block(gpu, cache, sets, batch, white) {
            return;
        }
        if self.glance.in_slots() {
            return self.draw_slots(gpu, cache, sets, batch, white);
        }
        if !glance::bar() {
            self.glance.drawn = None;
            return;
        }
        let shown = self.glance.shown();
        let clock = self.bar_has_time().then(|| super::script::hms(super::script::game_seconds(self.script.tick)));
        let (w, h) = (self.screen.0 as f32, self.screen.1 as i32);
        // beside the buttons for fingers, and at the other end the way back to the panel
        let buttons = self.finger_row();
        let left = (self.map_shape().w as f32).min(w / 2.0);
        let right = buttons.map_or(w, |b| b[0] - 4.0);
        let people = shown.iter().take_while(|c| !c.what.is_good()).count();
        // (larger, if all of them have room like that)
        let usual = Sizes { pic: if self.touch { 28 } else { 22 }, gap: if self.touch { 6 } else { 3 } };
        let large = Sizes { pic: usual.pic.max(26), ..usual };
        let mut laid = None;
        for (sizes, font, clock_px) in [(large, crate::text::IN_BAR, 20.0), (usual, NUMBER, 16.0)] {
            let numbers: Vec<i32> = shown.iter().map(|c| self.number_width(c, font)).collect();
            let time = clock.as_ref().map_or(0, |c| self.text.wide(c, clock_px, true).max(self.text.wide("0:00:00", clock_px, true)).ceil() as i32);
            let back = sizes.pic + sizes.gap;
            let room = Room { right: right as i32, top: 0, width: (right - left) as i32 - back, height: h };
            let mut bar = places::bar(room, sizes, &numbers, people, time);
            // (below the signs at the top, where the two would lie on each other)
            if let Some((_, sign)) = self.top_sign().filter(|(_, r)| r[0] + r[2] > (bar.area[0] - back) as f32) {
                bar = places::bar(Room { top: (sign[1] + sign[3]) as i32, ..room }, sizes, &numbers, people, time);
            }
            let all = bar.cells.len() == shown.len();
            laid = Some((bar, sizes, font, clock_px, back, numbers));
            if all {
                break;
            }
        }
        let Some((bar, sizes, font, clock_px, back, numbers)) = laid else { return };
        let widest = numbers.iter().copied().max().unwrap_or(0).max(self.text.line_width("000", font).ceil() as i32);
        let places::Bar { area: [x, y, wide, high], cells, time: at_time, sign } = bar;
        let (area, pic) = ([x - back, y, wide + back, high], sizes.pic);
        let sides = flat::Sides { left: true, top: area[1] > 0, right: right < w, bottom: true };
        self.draw_sign(gpu, cache, batch, rect(area), sides);
        let [r, g, b, _] = flat::coat().around;
        for line in places::sign(sign) {
            batch.push_rect(white, rect(line), [r, g, b, 0xff]);
        }
        let to_panel = [x - back, y, back, high];
        let [px, py, pw, ph] = rect(to_panel);
        let plate = [px + 2.0, py + 2.0, pw - 4.0, ph - 4.0];
        self.draw_flat(gpu, cache, batch, plate, false, on(&to_panel, self.pointer));
        self.glance.signs.draw(gpu, cache, batch, Sign::Back, flat::coat().sign_ink, [px + 5.0, py + 5.0, pw - 10.0, ph - 10.0]);
        let pull = self.glance.pull.filter(|p| p.pulled);
        let hover = self.pointer;
        for (i, (&cell, count)) in cells.iter().zip(&shown).enumerate() {
            if pull.is_some_and(|p| p.from == i) {
                continue;
            }
            if on(&cell, hover) {
                outline(batch, white, rect(cell), if pull.is_some() { CHOSEN } else { UNDER });
            }
            self.draw_count(gpu, cache, sets, batch, rect(cell), pic as f32, count, font);
        }
        if let (Some(at), Some(clock)) = (at_time, clock) {
            self.say_amid((device, queue), cache, batch, &clock, (clock_px, true), flat::coat().ink, rect(at));
        }
        let mut drawn = Drawn { area, cells, clock: true, back: Some(to_panel), ..Drawn::default() };
        if self.glance.open {
            // below the bar and the buttons for fingers
            let top = buttons.map_or(0, |b| (b[1] + b[3]) as i32).max(area[1] + area[3]) + 4;
            self.draw_list(gpu, cache, sets, batch, (left as i32 + 4, top), &mut drawn, usual.pic);
        }
        if let Some(count) = pull.and_then(|p| shown.get(p.from)) {
            let at = [hover.0 - pic as f32 / 2.0, hover.1 - pic as f32 / 2.0, (pic + widest + 6) as f32, (pic + 3) as f32];
            self.draw_count(gpu, cache, sets, batch, at, pic as f32, count, font);
        }
        self.glance.drawn = Some(drawn);
    }

    /// A picture and its number beside it.
    #[allow(clippy::too_many_arguments)]
    fn draw_count(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4], pic: f32, count: &Count, font: u8) {
        let picture = self.glance_picture((device, queue), cache, sets, count.what);
        crate::guise::into_frame(batch, &picture, [x + 2.0, y + 1.0, pic, h - 2.0]);
        let text = count.text();
        let left = x + pic + 4.0;
        self.text.draw(device, queue, &mut cache.atlas, batch, &text, font, [left, y, w, h], Align::Left, true, false);
        if let Some((free, falls)) = count.free {
            let left = left + self.text.line_width(&text, font).ceil() + 3.0;
            let small = if falls { super::wares::FALLS } else { SMALL };
            self.text.draw(device, queue, &mut cache.atlas, batch, &free.to_string(), small, [left, y + 2.0, w, h], Align::Left, true, false);
        }
    }

    /// Everything there is to choose from, ready sets and where the numbers stand. `corner`: its
    /// left and upper end if there is much room.
    #[allow(clippy::too_many_arguments)]
    fn draw_list(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, corner: (i32, i32), drawn: &mut Drawn, pic: i32) {
        const HEAD: u8 = 9;
        const GAP: i32 = 12;
        const BUTTON: i32 = 22;
        let (device, queue) = gpu;
        let (w, h) = (self.screen.0 as i32, self.screen.1 as i32);
        let all = self.glance.all.clone();
        let people = all.iter().filter(|c| !c.what.is_good()).count();
        let cell = (pic + 14, pic + 8 + TextRenderer::line_height(SMALL) as i32);
        let line = TextRenderer::line_height(HEAD) as i32;
        // (the places of the overview are few: no ready sets, and it is not asked where the numbers stand)
        let presses = if self.glance.in_slots() { Vec::new() } else { self.glance.presses.clone() };
        // (with a row for each kind of button, and more if there are many)
        let foot = |width: i32, ui: &mut Self| {
            let mut y = 0;
            let mut rows = Vec::new();
            for kind in &presses {
                let words: Vec<i32> = kind.iter().map(|p| ui.text.line_width(&label(p), NUMBER).ceil() as i32 + 12).collect();
                let (at, high) = rows::flow((0, y), width, &words, BUTTON, 4);
                rows.extend(at.into_iter().zip(kind.iter().cloned()));
                y += high + 6;
            }
            (rows, y)
        };
        let least = 6 * cell.0;
        let (_, most) = foot(least, self);
        let below = Room { top: corner.1, right: w - 4, width: w - 4 - corner.0, height: h - corner.1 - 4 - most };
        let mut list = places::list(below, Sizes { pic, gap: GAP }, cell, line, people, all.len() - people);
        let (rows, high) = foot(list.area[2] - 2 * GAP, self);
        let end = list.area[1] + list.area[3];
        list.area[3] += high;
        // beside the panel, its lower end at the lower edge; that of the overview begins where its box does
        let lowest = h - 4 - list.area[1] - list.area[3];
        let beside = self.page(tables::OVERVIEW).filter(|_| self.glance.in_slots()).map_or(lowest, |c| i32::from(c.y) - list.area[1]);
        let (dx, dy) = if drawn.below { (corner.0 - list.area[0], beside.min(lowest).max(0)) } else { (0, 0) };
        let moved = |[x, y, w, h]: Area| [x + dx, y + dy, w, h];
        (list.area, list.head) = (moved(list.area), moved(list.head));
        for c in &mut list.cells {
            *c = moved(*c);
        }
        let left = list.area[0] + GAP;
        drawn.buttons = rows.into_iter().map(|([x, y, w, h], p)| (moved([left - dx + x, end + y, w, h]), p)).collect();
        self.draw_sign(gpu, cache, batch, rect(list.area), flat::ALL);
        self.say_amid(gpu, cache, batch, &tr!("counters-choose"), flat::TITLE, flat::coat().name, rect(list.head));
        for (&cell, count) in list.cells.iter().zip(&all) {
            let [x, y, w, h] = rect(cell);
            let frame = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
            let (chosen, over) = (self.glance.is_chosen(count.what), on(&cell, self.pointer));
            if chosen || over {
                self.draw_flat(gpu, cache, batch, frame, chosen, over);
            }
            let picture = self.glance_picture(gpu, cache, sets, count.what);
            let line = TextRenderer::line_height(SMALL);
            crate::guise::into_frame(batch, &picture, [x + 3.0, y + 3.0, w - 6.0, h - line - 7.0]);
            self.text.draw(device, queue, &mut cache.atlas, batch, &count.text(), SMALL, [x, y + h - line - 3.0, w, line], Align::Center, true, false);
        }
        for (at, press) in &drawn.buttons {
            let chosen = matches!(press, Press::Stand(v) if *v == glance::view());
            self.draw_flat(gpu, cache, batch, rect(*at), chosen, on(at, self.pointer));
            self.say_amid(gpu, cache, batch, &label(press), (14.0, true), if chosen { flat::coat().name } else { flat::coat().ink }, rect(*at));
        }
        drawn.list = Some(list);
    }
}

/// Lines around something that is chosen, and around what is under the pointer.
pub(super) const CHOSEN: [u8; 4] = [230, 190, 90, 255];
pub(super) const UNDER: [u8; 4] = [140, 120, 90, 255];

pub(super) fn outline(batch: &mut Batch, white: &SpriteRef, [x, y, w, h]: [f32; 4], color: [u8; 4]) {
    for side in [[x, y, w, 1.0], [x, y + h - 1.0, w, 1.0], [x, y, 1.0, h], [x + w - 1.0, y, 1.0, h]] {
        batch.push_rect(white, side, color);
    }
}

/// The buttons of the list: ready sets and those of the player's presets, and where the numbers
/// stand.
fn presses() -> Vec<Vec<Press>> {
    let ready = std::iter::once(&glance::OVERVIEW).chain(&glance::SETS).map(|s| Press::Set(glance::set_name(s), glance::set(GAME, s)));
    let own = glance::own_sets(GAME).into_iter().map(|(name, all)| Press::Set(name, all));
    let places = [glance::PANEL, glance::CORNER, glance::BOTH, glance::NUMBERS].map(Press::Stand);
    vec![ready.chain(own).collect(), glance::keeper().map(Press::Keep).into_iter().collect(), places.to_vec()]
}

/// What stands on a button of the list.
fn label(press: &Press) -> String {
    match press {
        Press::Set(name, _) => name.clone(),
        Press::Keep(name) => tr!("counters-keep", name = name),
        Press::Stand(view) => crate::options::find("stock_view").map_or_else(String::new, |o| crate::options::label(o, *view)),
    }
}

/// What it does.
fn about(press: &Press) -> String {
    match press {
        Press::Set(name, _) => tr!("counters-take", name = name),
        Press::Keep(name) => tr!("counters-keep-tip", name = name),
        Press::Stand(_) => format!("{}: {}", tr!("opt-stock-view"), label(press)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_good_has_a_name_of_its_own() {
        for &(n, name) in defines::GOODS.iter().chain(own::GOODS).filter(|g| g.0 > 0 && g.1.starts_with("GOOD_")) {
            let what = What::Good(n as u8);
            let id = what.id().expect(name);
            assert_eq!(What::from_id(&id), Some(what), "{name}");
        }
        assert_eq!(What::from_id("diggers"), Some(What::Idle(1)));
        assert_eq!(What::from_id("nothing"), None);
    }

    /// Everything is within, nothing on anything else; all groups where there is room.
    #[test]
    fn numbers_and_groups_in_one_block() {
        let over = |a: &Area, b: &Area| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
        let count = |n: [usize; 3]| n.iter().sum::<usize>();
        let cases = [
            (465, [5, 3, 3], 9),
            (465, [17, 7, 3], 9),
            (465, [0, 0, 0], 0),
            (300, [5, 3, 3], 4),
            (300, [0, 3, 2], 4),
            (300, [4, 0, 3], 4),
            (300, [0, 0, 3], 0),
            (153, [5, 3, 3], 0),
            (153, [5, 3, 3], 3),
            (100, [5, 3, 3], 9),
            (100, [17, 7, 3], 9),
            (30, [17, 7, 3], 2),
        ];
        for (high, numbers, groups) in cases {
            let room = [10, 600, 184, high];
            let b = block(room, numbers, 30, groups).unwrap();
            let all: Vec<Area> = b.cells.iter().chain([&b.more]).chain(&b.groups).copied().collect();
            let what = format!("{high}, {numbers:?}, {groups}: {b:?}");
            assert!(all.iter().chain(&b.lines).all(|a| a[0] >= 10 && a[1] >= 600 && a[0] + a[2] <= 194 && a[1] + a[3] <= 600 + high), "{what}");
            assert!(all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().chain(&b.lines).all(|b| !over(a, b))), "{what}");
            // from the upper end of its room on, and no longer than what is in it
            assert_eq!(b.cells.first().unwrap_or(&b.more)[1], 600, "{what}");
            assert_eq!(b.end(), all.iter().map(|a| a[1] + a[3]).max().unwrap(), "{what}");
            if high >= 300 {
                assert_eq!((b.cells.len(), b.groups.len()), (count(numbers), groups), "{what}");
            }
        }
        // goods in a row, below them the people, and beside these how strong one is
        let b = block([10, 600, 184, 153], [5, 3, 3], 30, 0).unwrap();
        let top = |i: usize| b.cells[i][1];
        assert!(b.under && (0..5).all(|i| top(i) == 600) && (5..8).all(|i| top(i) == top(5)), "{b:?}");
        assert!(top(5) > 600 && top(8) == top(5) && top(8) < top(9) && top(9) < top(10) && b.cells[8][0] > b.cells[7][0], "{b:?}");
        assert_eq!((b.lines.len(), b.low), (2, 8), "{b:?}");
        assert_eq!(block([10, 600, 184, 12], [5, 3, 3], 30, 0), None);
    }

    /// While the bar is there the panel has no box with the same, unless somebody wants both (the box
    /// itself with the installed game only).
    #[test]
    fn the_stocks_are_there_once() {
        let mut ui = wusel_formats::install::find().map(|dir| {
            let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
            let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
            ui.screen = (1920, 1080);
            ui
        });
        for (view, panel, bar) in [(glance::PANEL, true, false), (glance::CORNER, false, true), (glance::BOTH, true, true), (3, false, false), (glance::NUMBERS, false, false)] {
            crate::options::EVERY.set(Some(view));
            assert_eq!((below::is_asked(Part::Overview), glance::bar(), below::is_asked(Part::Numbers)), (panel, bar, view == glance::NUMBERS), "{view}");
            if let Some(ui) = &mut ui {
                ui.fit_window();
                assert_eq!(ui.is_open(tables::OVERVIEW), panel, "{view}");
            }
        }
        crate::options::EVERY.set(None);
    }

    /// What the original shows below the open page is there in every kind of match, whatever ready
    /// preset somebody has: in a campaign, the tutorial, on a single map, and for guests, whose goods
    /// have pictures of their own (with the installed game only).
    #[test]
    fn every_match_has_the_overview() {
        for key in ["stock_view", "second_view"] {
            assert_eq!(crate::options::find(key).unwrap().presets, [glance::PANEL; 3], "{key}");
        }
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
        let sound = crate::audio::Settings::default();
        crate::options::EVERY.set(Some(0));
        let mut seen = 0;
        for name in ["Campaign/roman01", "Campaign/AO_maya1", "Tutorial/Tutorial01", "Singleplayer/Aeneas"] {
            let Ok(map) = wusel_formats::map::MapFile::open(&dir.join(format!("Map/{name}.map"))) else { continue };
            let g = Game::from_map(&map, rules.clone()).unwrap();
            for guise in [None, Some(wusel_formats_s3::contents::People::Roman)] {
                let mut ui = Ui::new(&dir, g.players[0].tribe, g.rules().names()).unwrap();
                (ui.screen, ui.guise) = ((1280, 1024), guise);
                for _ in 0..2 {
                    ui.fit_window();
                    ui.update(&g, 1, &sound);
                }
                assert!(ui.is_open(tables::OVERVIEW) && ui.window_rect().is_some(), "{name}, {guise:?}");
                let page = ui.container(tables::OVERVIEW).unwrap();
                for id in [622, 623, 625, 624, 630, 631, 632, 633, 637, 638, 639] {
                    let text = ui.ctl_ref(tables::OVERVIEW, id).and_then(|k| k.text.clone()).unwrap_or_default();
                    assert!(text.starts_with(|c: char| c.is_ascii_digit()), "{name}, {guise:?}, number {id}: {text}");
                }
                let blank = super::super::Ctl::default();
                let shown: Vec<Shown> = page.controls.iter().filter_map(|k| ui.shown(tables::OVERVIEW, k, &blank)).collect();
                for one in [settler::CARRIER, super::super::guise::SWORDSMAN].map(Shown::Settler) {
                    assert!(shown.contains(&one), "{one:?} is not in {shown:?}");
                }
                seen += 1;
            }
        }
        crate::options::EVERY.set(None);
        assert!(seen > 0, "no map to look at");
    }

    /// What somebody chooses in the list comes to its own kind.
    #[test]
    fn kinds_of_numbers() {
        let kinds: Vec<Sort> = glance::set(GAME, glance::OVERVIEW).iter().map(|id| What::from_id(id).unwrap().sort()).collect();
        assert!(kinds.is_sorted(), "{kinds:?}");
        assert_eq!([Sort::Goods, Sort::People, Sort::Strength].map(|k| kinds.iter().filter(|o| **o == k).count()), [5, 3, 3]);
        for (id, sort) in [("tools", Sort::Goods), ("sword", Sort::Goods), ("diggers", Sort::People), ("mana", Sort::Strength)] {
            assert_eq!(What::from_id(id).unwrap().sort(), sort, "{id}");
        }
    }

    #[test]
    fn who_waits() {
        let mut s = Settler::new(settler::CARRIER);
        s.activity = Activity::Idle;
        assert_eq!(idle(&s), Some(0));
        s.carrying = 7;
        assert_eq!(idle(&s), None);
        for (stype, home, group) in [(settler::BUILDER, 0, Some(2)), (settler::BUILDER, 5, None), (15, 0, Some(3)), (29, 0, None), (settler::PRIEST, 0, None)] {
            let s = Settler { stype, home, activity: Activity::Idle, ..Settler::new(stype) };
            assert_eq!(idle(&s), group, "{stype}");
        }
    }
}
