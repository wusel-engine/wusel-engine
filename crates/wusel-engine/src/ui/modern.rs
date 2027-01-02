// SPDX-License-Identifier: GPL-3.0-or-later

//! The side panel with fewer pages (option `modern_panel`): what belongs together stands on one page,
//! nothing is there twice, and everything the original's pages have can still be reached.
//!
//! A page keeps its container, its controls and all that its code does with them. Here is only which
//! pages are open together ([`PAGES`]) and where each control of them is shown and clicked then
//! ([`Ui::page`]). What has no place there is not shown. Without the option nothing of this is used.

use super::below::Below;
use super::panels::Bind;
use super::plate::Look;
use super::settings_pages::OWN;
use super::wares::FALLS;
use super::{Extra, Local, Ui, can_be_pointed_at, tables};
use crate::text::TextRenderer;
use std::collections::HashMap;
use wusel_formats::guidat::{Container, Control};
use wusel_game::game::Game;

pub(super) const PEOPLE: usize = 31;
const FIND: usize = 29;
const BASIC: usize = 32;
const SPECIALISTS: usize = 30;
const GOODS: usize = 27;
const SHARES: usize = 26;
const FIGHTS: usize = 28;
const LAND: usize = 75;
const STOCK: usize = 76;
const PICTURE: usize = 36;
const SOUND: usize = 37;
const GAME: usize = 38;
const MESSAGES: usize = 39;
const TASK: usize = 35;
const PLAYERS: usize = 58;

/// The pages that are open together. The first one is the page of all of them: its tab stays, the
/// others have none.
const PAGES: [&[usize]; 8] = [
    &[PEOPLE, FIND],
    &[BASIC, SPECIALISTS],
    &[GOODS, SHARES],
    &[FIGHTS, LAND, STOCK],
    &[PICTURE, SOUND],
    &[OWN, GAME],
    &[MESSAGES, GAME],
    &[TASK, PLAYERS, GAME],
];
/// In an economic contest its goods have the tab of the task.
const PLAYERS_ALONE: &[usize] = &[PLAYERS, GAME];

/// The tabs of the panel, from the settlers on.
const BARS: std::ops::RangeInclusive<usize> = 4..=8;
/// Within the frame of a page, from the left, and how wide.
const LEFT: u16 = 16;
const WIDE: u16 = 176;
/// How high a page is within its frame.
const END: u16 = 340;
/// So far beside a button a finger still means it.
const NEAR: f32 = 8.0;

/// Where a control stands on a page. Without a place: where the game's files have it.
struct Spot {
    id: u16,
    at: Option<[u16; 4]>,
    font: Option<u8>,
    format: Option<u8>,
}

fn at(id: u16, place: [u16; 4]) -> Spot {
    Spot { id, at: Some(place), font: None, format: None }
}

fn kept(id: u16) -> Spot {
    Spot { id, at: None, font: None, format: None }
}

impl Spot {
    /// Words in these letters, set like this (the numbers are those of the game's files).
    fn words(self, font: u8, format: u8) -> Self {
        Spot { font: Some(font), format: Some(format), ..self }
    }
}

struct Laid {
    page: Container,
    /// How large its controls are in the game's files.
    sizes: HashMap<u16, [u16; 2]>,
}

/// Where the parts of the page with the task and the players are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// The first line of the task, and how high its text is.
    task: Option<[u16; 2]>,
    /// A button that opens it, or the players instead.
    folded: Option<u16>,
    unfold: Option<u16>,
    /// The buttons that turn the leaves of a task too long for the page.
    turn: Option<u16>,
    level: Option<u16>,
    /// The first row with a player.
    pub players: Option<u16>,
    leaf: u16,
}

/// From one player to the next.
pub(super) const STEP: u16 = 22;

/// What the page with the task has to show: how high the text is, and how many players there are.
#[derive(Clone, Copy, Debug)]
struct Shown {
    text: u16,
    level: bool,
    rows: u16,
    leaves: bool,
}

impl Plan {
    fn new(what: Shown, task_open: bool) -> Self {
        const TITLE: u16 = 34;
        const LEVEL: u16 = 26;
        const LEAF: u16 = 20;
        const FOLDED: u16 = 34;
        const TURN: u16 = super::task::HEIGHT + 2;
        let below = u16::from(what.level) * LEVEL + what.rows * STEP + u16::from(what.leaves) * LEAF;
        let mut plan = Plan::default();
        let mut y = 10;
        if what.text > 0 {
            let all = TITLE + what.text + 10 + below <= END;
            if all || task_open {
                const ROOM: u16 = END - TITLE - FOLDED;
                if !all && what.text > ROOM {
                    plan.turn = Some(END - FOLDED - TURN);
                }
                let high = if plan.turn.is_some() { ROOM - TURN - 2 } else { what.text.min(ROOM) };
                plan.task = Some([TITLE, high]);
                if !all {
                    // (the players come instead of it)
                    plan.unfold = Some(END - 28);
                    return plan;
                }
                y = TITLE + what.text + 10;
            } else {
                plan.folded = Some(y);
                y += FOLDED;
            }
        }
        if what.level {
            plan.level = Some(y);
            y += LEVEL;
        }
        plan.players = Some(y);
        plan.leaf = y + what.rows * STEP + 2;
        plan
    }
}

#[derive(Default)]
pub(super) struct Modern {
    /// The pages are ours: fewer, each with all that belongs together.
    on: bool,
    /// What stands below the panel is ours.
    boxes: bool,
    laid: HashMap<usize, Laid>,
    /// The page whose trade is chosen: its arrows are there.
    trade: usize,
    /// Which of the pages with statistics is shown.
    figures: usize,
    /// The good whose shares are shown.
    good: u8,
    /// The task gives way to the players, where there is no room for both.
    folded: bool,
    pub plan: Plan,
    /// What stands below the panel.
    pub below: Below,
}

#[cfg(test)]
thread_local! {
    /// The tests of the original's pages go without, whatever else is switched on.
    pub(super) static TRIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn wanted() -> bool {
    TRIED.get()
}

#[cfg(not(test))]
fn wanted() -> bool {
    crate::options::on("modern_panel")
}

fn rect(k: &Control) -> [u16; 4] {
    [k.x, k.y, k.width, k.height]
}

/// The five rows of the page with all trades, closer together than in the game's files: below them
/// is one more, with donkeys and vehicles (`finder.rs`).
fn closer([x, y, w, h]: [u16; 4]) -> [u16; 4] {
    let row = y.saturating_sub(10) / 65;
    let down = match y.saturating_sub(11 + 65 * row) {
        0..=2 => 0,
        // how many there are, right below the picture
        45.. => 44,
        // the button for the land in view: free of the row below it
        down @ 30..45 => down - 5,
        down => down,
    };
    [x, 8 + 59 * row + down, w, h]
}

impl Ui {
    /// The panel has fewer pages.
    pub(super) fn is_modern(&self) -> bool {
        self.modern.on
    }

    /// What is below the panel is ours (`below.rs`): also in a lesson, whose pages are the original's.
    pub(super) fn has_boxes(&self) -> bool {
        self.modern.boxes
    }

    /// The pages that are open together with this one, itself among them, and first the one that has
    /// the tab.
    fn together(&self, page: usize) -> Option<&'static [usize]> {
        if !self.modern.on {
            return None;
        }
        if self.economy && page == PLAYERS {
            return Some(PLAYERS_ALONE);
        }
        PAGES.into_iter().find(|all| all.contains(&page))
    }

    pub(super) fn parts(&self, page: usize) -> Vec<usize> {
        self.together(page).filter(|all| all[0] == page).map_or_else(|| vec![page], <[usize]>::to_vec)
    }

    /// The page that has what was on this one.
    pub(super) fn lead(&self, page: usize) -> usize {
        self.together(page).map_or(page, |all| all[0])
    }

    /// This one of the pages of the original was asked for: what it was about comes first.
    pub(super) fn turn_to(&mut self, page: usize) {
        match page {
            _ if !self.modern.on => {}
            BASIC | SPECIALISTS => self.modern.trade = page,
            FIGHTS | LAND | STOCK if self.modern.figures != page => {
                self.modern.figures = page;
                self.sel.stat_rescale = true;
            }
            TASK => self.modern.folded = false,
            PLAYERS => self.modern.folded = true,
            _ => {}
        }
    }

    /// Its parts have just opened.
    pub(super) fn modern_opened(&mut self, page: usize) {
        match page {
            // (the one that looks chosen is)
            PEOPLE => self.sel.find = self.sought(1240).unwrap_or(0),
            FIGHTS => self.open_statistics(self.modern.figures),
            _ => {}
        }
    }

    /// Of pages that share a place only one is shown.
    pub(super) fn awake(&self, page: usize) -> bool {
        match page {
            _ if !self.modern.on => true,
            BASIC | SPECIALISTS => page == self.modern.trade,
            FIGHTS | LAND | STOCK => page == self.modern.figures,
            _ => true,
        }
    }

    /// A control was clicked: its page is the one that is shown now.
    pub(super) fn wake(&mut self, page: usize, k: &Control) {
        if self.modern.on && (matches!(page, FIGHTS | LAND) && k.kind == 2 || matches!(page, BASIC | SPECIALISTS) && k.height == 47) {
            self.turn_to(page);
        }
    }

    /// Once per frame, first of all: the option may have changed, also during a match. (The texts of
    /// a lesson name the pages and buttons of the original.)
    pub(super) fn settle_modern(&mut self) {
        let boxes = wanted() && !self.on_phone;
        let on = boxes && !self.script.tutorial_game;
        if (on, boxes) == (self.modern.on, self.modern.boxes) {
            return self.settle_below();
        }
        let page = self.pages.get(&self.bar).copied().filter(|page| self.is_open(*page) && self.asked.is_none());
        self.modern = Modern { on, boxes, trade: BASIC, figures: FIGHTS, ..Modern::default() };
        if let Some(page) = page {
            if let Some(slot) = self.container(page).map(|c| c.slot) {
                self.close_slot(slot);
            }
            self.open_page(page);
        }
        self.settle_below();
        self.open_below();
    }

    /// A page as it is shown and clicked.
    pub(super) fn page(&self, c: usize) -> Option<&Container> {
        self.modern.laid.get(&c).map(|l| &l.page).or_else(|| self.container(c))
    }

    /// The controls of this page have other places, and pages below it may have some there, too.
    pub(super) fn is_laid(&self, c: usize) -> bool {
        self.modern.laid.contains_key(&c)
    }

    /// How large a control is in the game's files.
    pub(super) fn file_size(&self, c: usize, k: &Control) -> [u16; 2] {
        self.modern.laid.get(&c).and_then(|l| l.sizes.get(&k.id).copied()).unwrap_or_else(|| super::units::size_in_file(c, k))
    }

    /// The button that a finger beside it means.
    pub(super) fn button_near(&self, x: f32, y: f32) -> Option<(usize, Control)> {
        let mut best: Option<(f32, usize, &Control)> = None;
        for d in &self.open {
            let Some(l) = self.modern.laid.get(&d.container) else { continue };
            for k in l.page.controls.iter().filter(|k| can_be_pointed_at(k.kind) && k.kind != 5) {
                if d.ctl.get(&k.id).is_some_and(|s| s.hidden || s.disabled) || k.state & 0x08 != 0 {
                    continue;
                }
                let (left, top) = (f32::from(l.page.x + k.x), f32::from(l.page.y + k.y));
                let beside = |at: f32, from: f32, long: u16| (from - at).max(at - from - f32::from(long)).max(0.0);
                let far = beside(x, left, k.width).hypot(beside(y, top, k.height));
                if far <= NEAR && best.is_none_or(|b| far < b.0) {
                    best = Some((far, d.container, k));
                }
            }
        }
        best.map(|(_, c, k)| (c, k.clone()))
    }

    /// The controls of a page that have a place, on the ground of a narrow or a wide page.
    fn lay(&mut self, c: usize, wide: bool, spots: &[Spot]) {
        // (two pages with nothing but their ground)
        let Some(like) = self.container(if wide { PEOPLE } else { SPECIALISTS }) else { return };
        let (frame, ground) = ([like.x, like.y, like.width, like.height], like.background);
        let Some(own) = self.container(c) else { return };
        let first = self.lead(c) == c;
        let ground = if c == FIGHTS { own.background } else { ground };
        let mut page = Container {
            x: frame[0],
            y: frame[1],
            width: frame[2],
            height: frame[3],
            background: if first { ground } else { 0 },
            controls: Vec::with_capacity(spots.len()),
            index: own.index,
            slot: own.slot,
            flags: own.flags,
        };
        let mut sizes = HashMap::new();
        for k in &own.controls {
            let Some(spot) = spots.iter().find(|s| s.id == k.id) else { continue };
            let [x, y, width, height] = spot.at.unwrap_or([k.x, (own.y + k.y).saturating_sub(frame[1]), k.width, k.height]);
            sizes.insert(k.id, [k.width, k.height]);
            page.controls.push(Control {
                x,
                y,
                width,
                height,
                font: spot.font.unwrap_or(k.font),
                text_format: spot.format.unwrap_or(k.text_format),
                ..k.clone()
            });
        }
        self.modern.laid.insert(c, Laid { page, sizes });
    }

    /// Once per frame, when the pages are filled: where everything stands.
    pub(super) fn arrange(&mut self, g: &Game) {
        self.modern.laid.clear();
        if self.modern.on {
            self.arrange_pages(g);
        }
        if self.modern.boxes {
            self.arrange_below();
        } else {
            self.arrange_overview();
        }
    }

    fn arrange_pages(&mut self, g: &Game) {
        for bar in BARS {
            if self.is_open(bar) {
                self.lay_tabs(bar);
            }
        }
        let first = self.open.iter().map(|d| d.container).find(|c| self.lead(*c) == *c && self.together(*c).is_some());
        match first {
            Some(PEOPLE) => self.lay_people(),
            Some(BASIC) => self.lay_trades(),
            Some(GOODS) => self.lay_goods(g),
            Some(FIGHTS) => self.lay_statistics(),
            Some(PICTURE) => self.lay_picture(),
            Some(OWN) => self.lay_surface(),
            Some(MESSAGES) => self.lay_messages(),
            Some(TASK | PLAYERS) => self.lay_match(),
            _ => {}
        }
    }

    /// The same page at another place.
    pub(super) fn lay_as_it_is(&mut self, c: usize, page: Container) {
        self.modern.laid.insert(c, Laid { page, sizes: HashMap::new() });
    }

    /// Only the tabs that lead to a page of its own, as far apart as there is room.
    fn lay_tabs(&mut self, bar: usize) {
        let Some(all) = self.container(bar).map(|b| b.controls.clone()) else { return };
        let page_of = |k: &Control| match tables::SUB_TABS.iter().find(|t| t.0 == self.tname(k.tooltip)) {
            Some(&(_, page)) => Some(page),
            None => (bar == 7).then_some(OWN),
        };
        let hidden = |k: &Control| self.ctl_ref(bar, k.id).is_some_and(|s| s.hidden);
        let mut tabs: Vec<Control> = all.into_iter().filter(|k| !hidden(k) && page_of(k).is_some_and(|p| self.lead(p) == p)).collect();
        tabs.sort_by_key(|k| k.x);
        // (one page alone needs none)
        if tabs.len() == 1 {
            tabs.clear();
        }
        let Some(frame) = self.container(bar).map(|b| [b.x, b.y, b.width, b.height]) else { return };
        let each = frame[2] / tabs.len().max(1) as u16;
        let mut sizes = HashMap::new();
        for (i, k) in tabs.iter_mut().enumerate() {
            k.x = each * i as u16 + (each - k.width.min(each)) / 2;
            sizes.insert(k.id, [k.width, k.height]);
        }
        let Some(own) = self.container(bar) else { return };
        let page = Container { controls: tabs, index: own.index, slot: own.slot, flags: own.flags, x: frame[0], y: frame[1], width: frame[2], height: frame[3], background: own.background };
        self.modern.laid.insert(bar, Laid { page, sizes });
    }

    /// All trades. Those that one can look for are buttons, and what looks for them stands below.
    fn lay_people(&mut self) {
        let (Some(all), Some(find)) = (self.container(PEOPLE).cloned(), self.container(FIND).cloned()) else { return };
        let place: fn([u16; 4]) -> [u16; 4] = if self.finds_vehicles() { closer } else { |place| place };
        let mut buttons: Vec<Spot> = Vec::new();
        let mut instead: Vec<u16> = Vec::new();
        for k in &find.controls {
            let Some(who) = self.sought(k.id) else { continue };
            let shows = |i: &&Control| i.kind == 6 && self.tip_jobs.get(&i.tooltip).is_some_and(|j| j.contains(&who)) && !instead.contains(&i.id);
            if let Some(i) = all.controls.iter().find(shows) {
                buttons.push(at(k.id, place(rect(i))));
                instead.push(i.id);
            }
        }
        // one, those in the picture, all of them
        for (i, id) in [1245, 1246, 1247].into_iter().enumerate() {
            buttons.push(at(id, place([286 + 32 * i as u16, 283, 31, 31])));
        }
        let there = |k: &Control| match at(k.id, place(rect(k))) {
            // (one of the Romans' and Trojans' numbers has larger letters than all the others)
            spot if k.kind == 4 && k.font == 1 => spot.words(3, k.text_format),
            spot => spot,
        };
        let rest: Vec<Spot> = all.controls.iter().filter(|k| !instead.contains(&k.id)).map(there).collect();
        self.lay(PEOPLE, true, &rest);
        self.lay(FIND, true, &buttons);
    }

    /// All that carriers can become: how many may, below it the trades, and the arrows of the chosen
    /// one.
    fn lay_trades(&mut self) {
        /// A trade: its page, its picture, how many there are, how many more are wanted, its tool and
        /// how many of that lie there.
        type Trade = (usize, u16, u16, u16, Option<(u16, u16)>);
        const TRADES: [Trade; 7] = [
            (BASIC, 761, 762, 772, Some((754, 775))),
            (BASIC, 760, 763, 773, Some((753, 774))),
            (SPECIALISTS, 1251, 1256, 1275, Some((1264, 1278))),
            (SPECIALISTS, 1252, 1257, 1274, Some((1263, 1279))),
            (SPECIALISTS, 1254, 1259, 1273, Some((1265, 1280))),
            (SPECIALISTS, 1255, 1258, 1276, None),
            (SPECIALISTS, 1253, 1260, 1277, Some((1266, 1282))),
        ];
        /// Their pictures, their numbers and the signs between them.
        const FREE: [(u16, u16, u16); 3] = [(764, 766, 22), (765, 767, 88), (751, 752, 154)];
        let mut basic = vec![at(769, [60, 30, 21, 8]), at(770, [125, 27, 21, 15]), at(749, [LEFT, 78, WIDE, 5]), at(750, [LEFT, 276, WIDE, 5])];
        for (picture, number, x) in FREE {
            basic.push(at(picture, [x, 9, 30, 47]));
            basic.push(at(number, [x - 12, 57, 54, 20]).words(3, 1));
        }
        let mut others = Vec::new();
        for (i, (page, picture, number, more, tool)) in TRADES.into_iter().enumerate() {
            let (x, y) = (10 + 60 * (i as u16 % 3), 83 + 65 * (i as u16 / 3));
            let spots = if page == BASIC { &mut basic } else { &mut others };
            spots.extend([at(picture, [x, y, 30, 47]), at(number, [x, y + 46, 30, 18]), at(more, [x + 31, y + 46, 30, 18])]);
            if let Some((tool, there)) = tool {
                // (between two pictures there are 30, and above them is a line)
                spots.extend([at(tool, [x + 30, y, 29, 29]), at(there, [x + 31, y + 27, 30, 18])]);
            }
        }
        let arrows = match self.modern.trade {
            SPECIALISTS => (&mut others, 1268..=1272),
            _ => (&mut basic, 755..=759),
        };
        arrows.0.extend(arrows.1.map(kept));
        for (page, picture, ..) in TRADES {
            if page != self.modern.trade {
                self.set_pressed(page, picture, false);
            }
        }
        if self.modern.trade != BASIC {
            self.set_pressed(BASIC, 765, false);
        }
        self.lay(BASIC, false, &basic);
        self.lay(SPECIALISTS, false, &others);
    }

    /// Whether the player decides who gets this good.
    fn is_shared(&self, good: u8) -> bool {
        let all = self.container(SHARES).into_iter().flat_map(|c| &c.controls);
        let mut its = all.filter(|k| k.kind == 2 && k.width == 32 && self.button_good.get(&k.image) == Some(&good));
        its.any(|k| self.ctl_ref(SHARES, k.id).is_some_and(|s| !s.disabled))
    }

    /// A click on a good.
    pub(super) fn choose_good(&mut self, good: u8) {
        self.modern.good = good;
        if self.is_shared(good) {
            self.sel.dist_good = good;
        }
    }

    /// All goods, and below them who gets how much of the chosen one.
    fn lay_goods(&mut self, g: &Game) {
        /// Goods beside each other, from one to the next.
        const ROW: usize = 7;
        const APART: [u16; 2] = [26, 36];
        const FROM: [u16; 2] = [14, 9];
        const SHARED: u16 = 206;
        const EACH: u16 = 27;
        let Some(all) = self.container(GOODS).cloned() else { return };
        let mut goods: Vec<(u16, u16, u8, u16, u16)> = Vec::new();
        for (c, label, bind) in &self.bindings {
            let Bind::Good(good) = bind else { continue };
            let picture = all.controls.iter().find(|k| k.kind == 6 && self.tip_good.get(&k.tooltip) == Some(good));
            if let Some(k) = picture.filter(|_| *c == GOODS) {
                goods.push((k.y / 10, k.x, *good, k.id, *label));
            }
        }
        // (in the order of the original's page)
        goods.sort_unstable();
        let free = Self::ware_pages(g) && self.wares.shown == Some(true);
        if !goods.iter().any(|x| x.2 == self.modern.good) {
            self.modern.good = self.sel.dist_good;
        }
        let Some((left, top)) = self.container(SPECIALISTS).map(|c| (f32::from(c.x), f32::from(c.y))) else { return };
        let mut spots = Vec::new();
        for (i, &(_, _, good, picture, label)) in goods.iter().enumerate() {
            let (x, y) = (FROM[0] + APART[0] * (i % ROW) as u16, FROM[1] + APART[1] * (i / ROW) as u16);
            spots.push(at(picture, [x + 2, y, 22, 22]));
            spots.push(at(label, [x - 1, y + 21, 28, 15]).words(9, 1));
            let place = [left + f32::from(x), top + f32::from(y) - 1.0, 26.0, 36.0];
            let on = good == self.modern.good;
            self.extras.push(Extra { clear: true, on, tip: Some(self.good_name(good)), ..Extra::local(place, "", Local::Good(good)) });
            if let Some((n, falls)) = self.wares.free(good).filter(|_| free) {
                self.set_text(GOODS, label, n.to_string());
                if let Some(k) = self.ctl(GOODS, label) {
                    k.font = Some(if falls { FALLS } else { 12 });
                }
            } else if let Some(k) = self.ctl(GOODS, label) {
                k.font = None;
            }
        }
        // what is left of the last row: this good over the time, what is free, only here or everywhere
        let y = FROM[1] + APART[1] * 4;
        if let Some(globe) = all.controls.iter().find(|k| k.kind == 3) {
            spots.push(at(globe.id, [164, y + 2, 30, 30]));
        }
        let sign = self.by_tip(6, "GUI_SUB_STGOOD_TT").map_or((0, 0), |k| (k.image, k.pressed_image));
        let good = self.modern.good;
        let over_time = Extra { look: Look::Picture(sign.0, sign.1), tip: Some(tr!("ui-good-figures")), ..Extra::local([left + 130.0, top + f32::from(y), 32.0, 35.0], "", Local::Ware(good)) };
        self.extras.push(over_time);
        if crate::options::on("ware_pages") {
            let place = [left + 105.0, top + f32::from(y) + 6.0, 22.0, 22.0];
            self.extras.push(Extra { look: Look::Switch, on: free, tip: Some(tr!("ui-show-free")), ..Extra::local(place, "", Local::Free) });
        }
        // (who takes it and how much shall lie in stock has no room on the page)
        self.fill_beside(g, good, [super::edges::WIDTH + 4.0, top]);
        self.lay(GOODS, false, &spots);
        let shared = self.is_shared(good);
        let title = [left + f32::from(LEFT), top + 189.0, f32::from(WIDE), 16.0];
        if shared {
            self.extras.push(Extra { center: true, font: 9, ..Extra::label(title, tr!("ui-good-goes-to", good = &self.good_name(good))) });
        } else {
            let text = tr!("ui-good-not-shared", good = &self.good_name(good));
            self.extras.push(Extra { wrap: true, ..Extra::label([title[0], title[1] + 6.0, title[2], 100.0], text) });
        }
        let mut shares = Vec::new();
        if let Some(page) = self.container(SHARES).filter(|_| shared) {
            let ids = |kind: u8, width: u16| {
                let mut all: Vec<&Control> = page.controls.iter().filter(|k| k.kind == kind && (width == 0 || k.width == width)).collect();
                all.sort_by_key(|k| k.y);
                all.into_iter().map(|k| k.id).enumerate().map(|(i, id)| (SHARED + EACH * i as u16, id)).collect::<Vec<_>>()
            };
            shares.extend(ids(6, 64).into_iter().map(|(y, id)| at(id, [14, y, 34, 26])));
            shares.extend(ids(16, 0).into_iter().map(|(y, id)| at(id, [78, y + 10, 91, 16])));
            shares.extend(ids(8, 0).into_iter().map(|(y, id)| at(id, [78, y + 10, 13, 16])));
            shares.extend(ids(4, 0).into_iter().map(|(y, id)| at(id, [50, y - 2, 146, 14])));
        }
        self.lay(SHARES, false, &shares);
    }

    /// One page for all statistics: what it can show stands below the chart.
    fn lay_statistics(&mut self) {
        /// The signs: the first one, how many, where, and how large.
        const SIGNS: [(usize, u16, u16, [u16; 4]); 2] = [(FIGHTS, 1597, 4, [20, 220, 68, 24]), (LAND, 1555, 3, [20, 244, 77, 20])];
        const PLAYERS_FROM: u16 = 267;
        let shown = self.modern.figures;
        for page in [FIGHTS, LAND, STOCK] {
            let mut spots = Vec::new();
            for (of, first, many, [x, y, w, h]) in SIGNS.into_iter().filter(|s| s.0 == page) {
                for i in 0..many {
                    spots.push(at(first + i, [x + (w + 2) * i, y, w, h]));
                    if of != shown {
                        self.set_pressed(of, first + i, false);
                    }
                }
            }
            let Some(all) = self.container(page).filter(|_| page == shown).map(|c| c.controls.clone()) else {
                self.lay(page, true, &spots);
                continue;
            };
            let mut goods: Vec<&Control> = all.iter().filter(|k| k.kind == 2 && k.width == 32 && k.height == 32).collect();
            goods.sort_by_key(|k| (k.y, k.x));
            let rows = Self::stat_rows(page);
            // (closer together where a line below them turns to the others)
            let each: u16 = if self.many_players() { 14 } else { 18 };
            let line = each.min(17);
            for k in &all {
                if spots.iter().any(|s| s.id == k.id) {
                    continue;
                }
                if let Some(i) = goods.iter().position(|g| g.id == k.id) {
                    let i = i as u16;
                    spots.push(at(k.id, [15 + 25 * (i % 15), PLAYERS_FROM + 2 + 25 * (i / 15), 24, 24]));
                } else if let Some((column, i)) = rows.and_then(|r| r.iter().enumerate().find_map(|(c, first)| k.id.checked_sub(*first).filter(|i| *i < 8).map(|i| (c, i)))) {
                    let (x, y) = (190 * (i / 4), PLAYERS_FROM + each * (i % 4));
                    spots.push(at(
                        k.id,
                        match column {
                            0 => [40 + x, y, 120, line],
                            1 => [20 + x, y, line, line],
                            _ => [161 + x, y, 40, line],
                        },
                    ));
                } else if k.kind == 6 && k.y > 220 {
                    // (what stands between the goods)
                } else {
                    spots.push(kept(k.id));
                }
            }
            self.lay(page, true, &spots);
        }
        let Some((left, top)) = self.container(FIGHTS).map(|c| (f32::from(c.x), f32::from(c.y))) else { return };
        let Some(sign) = self.by_tip(6, "GUI_SUB_STGOOD_TT") else { return };
        let (up, tip) = (if shown == STOCK { sign.pressed_image } else { sign.image }, self.text_id(sign.tooltip));
        self.extras.push(Extra { look: Look::Picture(up, sign.pressed_image), tip: Some(tip), ..Extra::local([left + 310.0, top + 223.0, 44.0, 40.0], "", Local::Page(STOCK)) });
    }

    /// The pictures and the sounds.
    fn lay_picture(&mut self) {
        self.lay(PICTURE, false, &[]);
        let row = |[tick, words, track, knob]: [u16; 4], y: u16| {
            [at(tick, [LEFT, y, 30, 30]), at(words, [52, y - 3, 140, 20]).words(7, 3), at(track, [52, y + 17, 138, 23]), at(knob, [52, y + 17, 12, 21])]
        };
        let mut sounds = vec![at(1226, [LEFT, 142, WIDE, 5])];
        sounds.extend(row([1219, 1220, 1215, 1217], 156));
        sounds.extend(row([1218, 1221, 1214, 1216], 202));
        self.lay(SOUND, false, &sounds);
        let Some((x, y)) = self.container(SPECIALISTS).map(|c| (f32::from(c.x + LEFT), f32::from(c.y))) else { return };
        self.extras.push(Extra { center: true, font: 1, ..Extra::label([x, y + 8.0, WIDE.into(), 20.0], tr!("ui-picture-and-sound")) });
        self.extras.push(Extra { look: Look::Line, ..Extra::label([x, y + 252.0, WIDE.into(), 4.0], "") });
        self.ways(PICTURE, 266.0);
    }

    /// What the land shows, and how it is moved.
    fn lay_surface(&mut self) {
        self.lay(OWN, false, &[]);
        let game = [
            at(1146, [LEFT, 174, 20, 20]),
            at(1147, [35, 174, 160, 20]),
            at(1148, [21, 197, 170, 29]),
            at(1149, [21, 197, 15, 26]),
        ];
        self.lay(GAME, false, &game);
        let Some((x, y)) = self.container(SPECIALISTS).map(|c| (f32::from(c.x + LEFT), f32::from(c.y))) else { return };
        let line = |top: f32, high: f32| [x, y + top, WIDE.into(), high];
        self.extras.push(Extra { center: true, font: 1, ..Extra::label(line(6.0, 20.0), tr!("ui-surface")) });
        self.extras.push(Extra::label(line(30.0, 15.0), tr!("ui-surface-land")));
        let edits = self.modern.below.changes && !self.modern.below.editing;
        for top in [132.0, 166.0].into_iter().chain(edits.then_some(230.0)) {
            self.extras.push(Extra { look: Look::Line, ..Extra::label(line(top, 4.0), "") });
        }
        let there = self.modern.below.corner || self.modern.below.looks;
        let corner = Extra::local(line(48.0, 20.0), tr!("opt-second-view"), Local::Corner { open: !there });
        self.extras.push(Extra { look: Look::Switch, on: there, tip: Some(tr!("ui-view-tip")), ..corner });
        if crate::options::may_open_settings() {
            let (clock, names, bar) = (crate::options::value("clock"), crate::options::on("menu_names"), crate::glance::bar());
            // (where the time is always there, the others have its room)
            let without = crate::options::may_be("clock", 0);
            let [first, last] = if without { [68.0, 108.0] } else { [74.0, 100.0] };
            let time = without.then(|| (88.0, clock > 0, tr!("ui-surface-time"), "clock", i32::from(clock == 0)));
            for (top, on, words, key, to) in time.into_iter().chain([
                (first, bar, tr!("ui-surface-bar"), "stock_view", 0),
                (last, clock > 1, tr!("ui-surface-rate"), "clock", if clock > 1 { 1 } else { 2 }),
                (142.0, names, tr!("opt-menu-names"), "menu_names", i32::from(!names)),
            ]) {
                self.extras.push(Extra { look: Look::Switch, on, ..Extra::local(line(top, 20.0), words, Local::Turn { key, to }) });
            }
        }
        if edits {
            self.extras.push(Extra { tip: Some(tr!("ui-below-edit-tip")), ..Extra::local(line(242.0, 26.0), tr!("ui-below-edit"), Local::Customise) });
        }
    }

    /// What is told, and first of all whether anything is.
    fn lay_messages(&mut self) {
        let all: Vec<Spot> = self.container(MESSAGES).into_iter().flat_map(|c| &c.controls).filter(|k| k.id != 1180).map(|k| kept(k.id)).collect();
        self.lay(MESSAGES, false, &all);
        self.lay(GAME, false, &[]);
    }

    /// The parts of the page with the task and the players, before the players are listed.
    pub(super) fn plan_match(&mut self, rows: usize) {
        let font = self.container(TASK).and_then(|c| c.controls.iter().find(|k| k.kind == 21)).map_or(3, |k| k.font);
        let lines = if self.is_open(TASK) { self.task_lines(font, 176.0).len() } else { 0 };
        let text = (lines as f32 * TextRenderer::line_height(font)).ceil() as u16;
        let what = Shown { text, level: self.level_words().is_some(), rows: rows as u16, leaves: self.many_players() };
        self.modern.plan = Plan::new(what, !self.modern.folded);
    }

    /// The task, how strong the computers are, and who plays.
    fn lay_match(&mut self) {
        let plan = self.modern.plan;
        let Some((x, y)) = self.container(SPECIALISTS).map(|c| (f32::from(c.x + LEFT), f32::from(c.y))) else { return };
        let mut task = Vec::new();
        if let Some([top, high]) = plan.task {
            task.extend([at(369, [13, 5, 184, 24]), at(370, [13, top, 180, high]), at(371, [LEFT, 29, WIDE, 5])]);
            if plan.unfold.is_none() {
                task.push(at(372, [LEFT, top + high + 3, WIDE, 5]));
            }
            if let Some(y) = plan.turn {
                task.extend(super::task::buttons(y).map(|(id, place)| at(id, place)));
            }
        }
        for (top, words) in [(plan.folded, tr!("ui-match-task")), (plan.unfold, tr!("ui-match-players"))] {
            if let Some(top) = top {
                self.extras.push(Extra::local([x, y + f32::from(top), WIDE.into(), 26.0], words, Local::Fold));
            }
        }
        self.lay(TASK, false, &task);
        let level = plan.level.map(|y| [at(1141, [LEFT, y, 104, 20]).words(7, 3), at(1142, [112, y, 82, 20]).words(11, 5)]);
        self.lay(GAME, false, level.as_ref().map_or(&[][..], |l| &l[..]));
        let mut players = Vec::new();
        if plan.players.is_some() {
            for k in self.container(PLAYERS).into_iter().flat_map(|c| &c.controls).filter(|k| !super::people::WRITES.contains(&k.id)) {
                players.push(if k.id >= super::leaves::FIRST { at(k.id, [k.x, plan.leaf, k.width, k.height]) } else { kept(k.id) });
            }
        }
        self.lay(PLAYERS, false, &players);
    }

    /// The task instead of the players, or they instead of it.
    pub(super) fn fold_task(&mut self) {
        self.modern.folded = !self.modern.folded;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything stands below each other and on the page; where both have no room, the task is a
    /// button and the players come, or they are one and the task comes.
    #[test]
    fn the_task_and_the_players_share_a_page() {
        for text in [0, 20, 120, 250, 900] {
            for rows in 0..=8 {
                for (level, leaves) in [(false, false), (true, false), (true, true)] {
                    if leaves && rows < 8 {
                        continue;
                    }
                    let what = Shown { text, level, rows, leaves };
                    let [open, folded] = [true, false].map(|open| Plan::new(what, open));
                    for plan in [open, folded] {
                        let tops: Vec<u16> = [plan.folded, plan.level, plan.players].into_iter().flatten().collect();
                        assert!(tops.windows(2).all(|t| t[1] >= t[0] + 26), "{what:?}: {plan:?}");
                        let first = plan.task.map_or(0, |[top, high]| top + high);
                        assert!(tops.iter().all(|t| *t >= first), "{what:?}: {plan:?}");
                        if let Some(first) = plan.players {
                            let end = first + rows * STEP + if leaves { 18 } else { 0 };
                            assert!(end <= END, "{what:?}: {plan:?} ends at {end}");
                        }
                        // the whole text has room, or there are buttons for the rest of it
                        if let Some([top, high]) = plan.task {
                            assert_eq!(high < text, plan.turn.is_some(), "{what:?}: {plan:?}");
                            let end = plan.unfold.unwrap_or(END);
                            assert!(top + high <= plan.turn.unwrap_or(end) && plan.turn.is_none_or(|y| y + 16 <= end), "{what:?}: {plan:?}");
                        }
                        // whatever is not there has a button that brings it
                        assert_eq!(plan.task.is_none() && text > 0, plan.folded.is_some(), "{what:?}: {plan:?}");
                        assert_eq!(plan.players.is_none(), plan.unfold.is_some(), "{what:?}: {plan:?}");
                    }
                    assert!(open.task.is_some() == (text > 0) && folded.players.is_some());
                    // (nothing folded where nothing has to be)
                    assert!(open == folded || text >= 120, "{what:?}");
                }
            }
        }
    }

    #[test]
    fn a_page_leads_once() {
        let mut first: Vec<usize> = PAGES.iter().map(|all| all[0]).collect();
        first.sort_unstable();
        first.dedup();
        assert_eq!(first.len(), PAGES.len());
        for all in PAGES {
            let others = |page: &usize| PAGES.iter().filter(|p| p.contains(page)).count();
            assert!(all.iter().all(|page| *page == GAME || others(page) == 1), "{all:?}");
        }
    }
}
