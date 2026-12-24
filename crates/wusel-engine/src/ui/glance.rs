// SPDX-License-Identifier: GPL-3.0-or-later

//! Numbers a player of Settlers IV wants to have an eye on: settlers without work, soldiers,
//! goods and so on, in the room below the side panel or in a bar in the upper right corner, and
//! the list to choose them from. A click with the right button leads to what is counted, or takes
//! a number of a page here; numbers can be dragged into another order.

use super::guise::Shown;
use super::panels::{Bind, Stats};
use super::{Ui, tables};
use crate::glance::{self, Place};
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
/// Font templates: numbers, those in the list and what is free.
const NUMBER: u8 = 11;
const SMALL: u8 = 12;
/// So far a number has to be pulled before it is not a click any more.
const PULLED: f32 = 6.0;
/// From the edge of a box of the panel to what is in it.
const FRAME: i32 = 10;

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
const WEAPONS: &[u8] = &[good::SWORD, good::BOW, good::BATTLEAXE, good::BLOWGUN, good::BACKPACKCATAPULT];
const FOOD: &[u8] = &[good::BREAD, good::MEAT, good::FISH];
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

fn is_soldier(stype: u16) -> bool {
    matches!(stype, 29..=44 | 61..=63)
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
    Place(Place),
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
    list: Option<places::List>,
    buttons: Vec<(Area, Press)>,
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
    place: Place,
    open: bool,
    /// What somebody has gone to last.
    found: Option<(What, Id)>,
    pull: Option<Pull>,
    /// The rows of buttons of the open list.
    presses: Vec<Vec<Press>>,
    /// Of the options and settings, when they were read last.
    version: u32,
    drawn: Option<Drawn>,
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
        self.chosen.iter().flatten().filter_map(of).collect()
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
        self.drawn.as_ref().is_some_and(|d| on(&d.area, (x, y))) || self.on_list((x, y))
    }

    /// How far down the bar in the corner goes.
    pub fn height(&self) -> f32 {
        self.drawn.as_ref().filter(|d| !d.below).map_or(0.0, |d| (d.area[1] + d.area[3]) as f32)
    }

    /// They have the time with them.
    pub fn has_clock(&self) -> bool {
        self.drawn.is_some()
    }

    /// The second view of the map has to go for them.
    pub(super) fn takes_window(&self) -> bool {
        self.chosen.is_some() && self.place == Place::Window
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
        let chosen = self.chosen.get_or_insert_default();
        chosen.retain(|c| *c != what);
        chosen.extend((!was).then_some(what));
        self.keep();
    }

    fn ids(&self) -> Vec<String> {
        self.chosen.iter().flatten().filter_map(|c| c.id()).collect()
    }

    fn keep(&self) {
        glance::choose(GAME, &self.ids());
    }

    /// Something goes down on the numbers or the list; false: it is not for them.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        if !self.covers(x, y) {
            // (elsewhere in the interface the click counts for what is there)
            self.open = false;
            return false;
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
            (Some(Press::Place(place)), _) => {
                self.place = place;
                glance::put(GAME, place);
            }
            (None, Some((what, true))) => self.toggle(what),
            // (between two entries of the list nothing happens)
            (None, None) if self.on_list((x, y)) => {}
            // (a number may be pulled somewhere else: what it does comes when it is let go)
            (None, Some((what, false))) => {
                let from = self.shown().iter().position(|c| c.what == what);
                self.pull = from.map(|from| Pull { from, at: (x, y), pulled: false });
            }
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
    /// Closes the list; false if it was closed.
    pub fn close_counters(&mut self) -> bool {
        std::mem::take(&mut self.glance.open)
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

    /// Once per frame, before it is drawn.
    pub(super) fn fill_glance(&mut self, g: &Game, stats: &Stats) {
        if !glance::on() {
            self.glance = Glance::default();
            return;
        }
        // (a preset brings its own)
        let version = crate::options::version();
        if self.glance.chosen.is_none() || self.glance.version != version {
            self.glance.version = version;
            self.glance.chosen = Some(glance::chosen(GAME).iter().filter_map(|id| What::from_id(id)).collect());
            self.glance.place = glance::place(GAME);
        }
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
        let trades = self.glance.chosen.iter().flatten().filter_map(|c| if let What::Trade(t) = c { Some(one(*c, of(*t))) } else { None });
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
        let buttons = self.glance.drawn.iter().flat_map(|d| &d.buttons);
        if let Some((i, b)) = buttons.enumerate().find(|(_, b)| on(&b.0, (x, y))) {
            return Some((1 << 40 | 1 << 30 | i as u64, about(&b.1)));
        }
        let Some((what, listed)) = self.glance.at((x, y)) else {
            return Some((1 << 40, tr!("counters-choose")));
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

    fn glance_picture(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, what: What) -> Vec<(SpriteRef, [f32; 2])> {
        const SMITH: u16 = 15;
        let (shown, image) = match what {
            What::Good(good) => (Some(Shown::Good(good)), self.good_icon.get(&good).copied()),
            What::Sum(TOOLS) => (Some(Shown::Good(good::HAMMER)), self.good_icon.get(&good::HAMMER).copied()),
            What::Sum(n) => {
                let control = |c: &wusel_formats::guidat::Container| c.controls.iter().find(|k| k.id == SUMS[n].1).map(|k| k.image);
                (None, self.container(tables::OVERVIEW).and_then(control))
            }
            What::Idle(_) | What::Trade(_) => {
                let stype = if let What::Idle(n) = what { [settler::CARRIER, settler::DIGGER, settler::BUILDER, SMITH][n.min(3)] } else if let What::Trade(t) = what { t } else { 0 };
                (Some(Shown::Settler(stype)), self.figure_image(stype))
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

    /// Draws the numbers, and the list if it is open.
    pub(super) fn draw_glance(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        if self.glance.chosen.is_none() {
            return;
        }
        let gpu = (device, queue);
        let shown = self.glance.shown();
        let sizes = Sizes { pic: if self.touch { 28 } else { 22 }, gap: if self.touch { 6 } else { 3 } };
        let clock = (!self.script.clock_off).then(|| super::script::hms(super::script::game_seconds(self.script.tick)));
        let (numbers, widest, time, small_time) = {
            let mut wide = |text: &str, font: u8| self.text.line_width(text, font).ceil() as i32;
            let least = wide("00", NUMBER);
            let mut number = |c: &Count| {
                let free = c.free.map_or(0, |f| 3 + wide(&f.0.to_string(), SMALL));
                wide(&c.text(), NUMBER).max(least) + free
            };
            let numbers: Vec<i32> = shown.iter().map(&mut number).collect();
            let widest = numbers.iter().copied().max().unwrap_or(least).max(wide("000", NUMBER));
            let time = clock.as_ref().map_or(0, |c| wide(c, NUMBER).max(wide("0:00:00", NUMBER)));
            let small_time = clock.as_ref().map_or(0, |c| wide(c, SMALL).max(wide("0:00:00", SMALL)));
            (numbers, widest, time, small_time)
        };
        let (w, h) = (self.screen.0 as f32, self.screen.1 as i32);
        // in the room below the panel, if all of them fit there, with the time at the end; a little
        // smaller if that is what it takes
        let room = self.rest().filter(|_| self.glance.place != Place::Corner).map(|r| r.map(|v| v as i32));
        let last = usize::from(clock.is_some());
        let below = room.and_then(|[x, y, w, h]| {
            let (inner, edge) = ([x + FRAME, y + FRAME, w - 2 * FRAME, h - 2 * FRAME], FRAME);
            let fits = |s: Sizes, time: i32| {
                let cells = rows::grid(inner, (s.pic, s.gap), widest.max(time - s.pic));
                let all = cells.len() >= shown.len() + last && !cells.is_empty();
                (all || self.glance.takes_window() && cells.len() > last).then_some(([x, y, w, h], cells, edge, s))
            };
            let tight = Sizes { pic: sizes.pic - 6, gap: 2 };
            fits(sizes, time).map(|b| (b, NUMBER)).or_else(|| fits(tight, small_time).map(|b| (b, SMALL)))
        });
        // else in the corner, beside the buttons for fingers
        let buttons = self.touch.then(|| crate::scene::Scene::touch_buttons(self.screen.0)[0]);
        let left = (crate::minimap::W as f32).min(w / 2.0);
        let is_below = below.is_some();
        let (area, cells, at_time, sign, pic, letters) = match below {
            Some(((area, mut cells, edge, sizes), letters)) => {
                let at = (last > 0).then(|| cells.pop()).flatten();
                cells.truncate(shown.len());
                let sign = [area[0] + area[2] - edge - 8, area[1] + area[3] - edge - 5, 8, 8];
                (area, cells, at, sign, sizes.pic, letters)
            }
            None => {
                let right = buttons.map_or(w, |b| b[0] - 4.0);
                let people = shown.iter().take_while(|c| !c.what.is_good()).count();
                let room = Room { right: right as i32, top: 0, width: (right - left) as i32, height: h };
                let mut bar = places::bar(room, sizes, &numbers, people, time);
                // (below the sign of the peace, where the two would lie on each other)
                if let Some((.., sign)) = self.peace_sign().filter(|(.., r)| r[0] + r[2] > bar.area[0] as f32) {
                    bar = places::bar(Room { top: sign[3] as i32, ..room }, sizes, &numbers, people, time);
                }
                self.draw_ground(gpu, cache, sets, batch, rect(bar.area));
                (bar.area, bar.cells, bar.time, bar.sign, sizes.pic, NUMBER)
            }
        };
        for line in places::sign(sign) {
            batch.push_rect(white, rect(line), [230, 210, 160, 255]);
        }
        let pull = self.glance.pull.filter(|p| p.pulled);
        let hover = self.pointer;
        for (i, (&cell, count)) in cells.iter().zip(&shown).enumerate() {
            if pull.is_some_and(|p| p.from == i) {
                continue;
            }
            if on(&cell, hover) {
                outline(batch, white, rect(cell), if pull.is_some() { CHOSEN } else { UNDER });
            }
            self.draw_count(gpu, cache, sets, batch, rect(cell), pic as f32, count);
        }
        if let (Some(at), Some(clock)) = (at_time, clock) {
            self.text.draw(device, queue, &mut cache.atlas, batch, &clock, letters, rect(at), Align::Center, true, false);
        }
        let mut drawn = Drawn { area, cells, below: is_below, ..Drawn::default() };
        if self.glance.open {
            // beside the panel, or below the bar and the buttons for fingers
            let top = if is_below { 4 } else { buttons.map_or(0, |b| (b[1] + b[3]) as i32).max(area[3]) + 4 };
            let left = if is_below { super::edges::WIDTH } else { left };
            self.draw_list(gpu, cache, sets, batch, white, (left as i32 + 4, top), &mut drawn, sizes.pic);
        }
        if let Some(count) = pull.and_then(|p| shown.get(p.from)) {
            let at = [hover.0 - pic as f32 / 2.0, hover.1 - pic as f32 / 2.0, (pic + widest + 6) as f32, (pic + 3) as f32];
            self.draw_count(gpu, cache, sets, batch, at, pic as f32, count);
        }
        self.glance.drawn = Some(drawn);
    }

    /// A picture and its number beside it.
    #[allow(clippy::too_many_arguments)]
    fn draw_count(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4], pic: f32, count: &Count) {
        let picture = self.glance_picture((device, queue), cache, sets, count.what);
        crate::guise::into_frame(batch, &picture, [x + 2.0, y + 1.0, pic, h - 2.0]);
        let text = count.text();
        let left = x + pic + 4.0;
        self.text.draw(device, queue, &mut cache.atlas, batch, &text, NUMBER, [left, y, w, h], Align::Left, true, false);
        if let Some((free, falls)) = count.free {
            let left = left + self.text.line_width(&text, NUMBER).ceil() + 3.0;
            let font = if falls { super::wares::FALLS } else { SMALL };
            self.text.draw(device, queue, &mut cache.atlas, batch, &free.to_string(), font, [left, y + 2.0, w, h], Align::Left, true, false);
        }
    }

    /// Everything there is to choose from, ready sets and where the numbers stand. `corner`: its
    /// left and upper end if there is much room.
    #[allow(clippy::too_many_arguments)]
    fn draw_list(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, corner: (i32, i32), drawn: &mut Drawn, pic: i32) {
        const HEAD: u8 = 9;
        const GAP: i32 = 12;
        const BUTTON: i32 = 22;
        let (device, queue) = gpu;
        let (w, h) = (self.screen.0 as i32, self.screen.1 as i32);
        let all = self.glance.all.clone();
        let people = all.iter().filter(|c| !c.what.is_good()).count();
        let cell = (pic + 14, pic + 8 + TextRenderer::line_height(SMALL) as i32);
        let line = TextRenderer::line_height(HEAD) as i32;
        let presses = self.glance.presses.clone();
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
        // beside the panel, its lower end at the lower edge
        let (dx, dy) = if drawn.below { (corner.0 - list.area[0], (h - 4 - list.area[1] - list.area[3]).max(0)) } else { (0, 0) };
        let moved = |[x, y, w, h]: Area| [x + dx, y + dy, w, h];
        (list.area, list.head) = (moved(list.area), moved(list.head));
        for c in &mut list.cells {
            *c = moved(*c);
        }
        let left = list.area[0] + GAP;
        drawn.buttons = rows.into_iter().map(|([x, y, w, h], p)| (moved([left - dx + x, end + y, w, h]), p)).collect();
        self.draw_box(gpu, cache, sets, batch, rect(list.area));
        let head = self.shortened(&tr!("counters-choose"), HEAD, list.head[2] as f32);
        self.text.draw(device, queue, &mut cache.atlas, batch, &head, HEAD, rect(list.head), Align::Center, true, false);
        for (&cell, count) in list.cells.iter().zip(&all) {
            let [x, y, w, h] = rect(cell);
            let frame = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
            if self.glance.is_chosen(count.what) {
                outline(batch, white, frame, CHOSEN);
            } else if on(&cell, self.pointer) {
                outline(batch, white, frame, UNDER);
            }
            let picture = self.glance_picture(gpu, cache, sets, count.what);
            let line = TextRenderer::line_height(SMALL);
            crate::guise::into_frame(batch, &picture, [x + 3.0, y + 3.0, w - 6.0, h - line - 7.0]);
            self.text.draw(device, queue, &mut cache.atlas, batch, &count.text(), SMALL, [x, y + h - line - 3.0, w, line], Align::Center, true, false);
        }
        for (at, press) in &drawn.buttons {
            let chosen = matches!(press, Press::Place(p) if *p == self.glance.place);
            self.draw_button(gpu, cache, sets, batch, white, rect(*at), chosen, on(at, self.pointer));
            self.text.draw(device, queue, &mut cache.atlas, batch, &label(press), NUMBER, rect(*at), Align::Center, true, false);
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
    let ready = glance::SETS.iter().map(|s| Press::Set(glance::set_name(s), glance::set(GAME, s)));
    let own = glance::own_sets(GAME).into_iter().map(|(name, all)| Press::Set(name, all));
    vec![ready.chain(own).collect(), glance::keeper().map(Press::Keep).into_iter().collect(), [Place::Below, Place::Corner, Place::Window].map(Press::Place).to_vec()]
}

/// What stands on a button of the list.
fn label(press: &Press) -> String {
    match press {
        Press::Set(name, _) => name.clone(),
        Press::Keep(name) => tr!("counters-keep", name = name),
        Press::Place(Place::Below) => tr!("counters-below"),
        Press::Place(Place::Corner) => tr!("counters-corner"),
        Press::Place(Place::Window) => tr!("counters-window"),
    }
}

/// What it does.
fn about(press: &Press) -> String {
    match press {
        Press::Set(name, _) => tr!("counters-take", name = name),
        Press::Keep(name) => tr!("counters-keep-tip", name = name),
        Press::Place(Place::Below) => tr!("counters-below-tip"),
        Press::Place(Place::Corner) => tr!("counters-corner-tip"),
        Press::Place(Place::Window) => tr!("counters-window-tip"),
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
