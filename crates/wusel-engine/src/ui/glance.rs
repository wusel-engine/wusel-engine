// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar in the upper right corner of a match of Settlers IV: settlers without work, the
//! stocks the player has chosen and the time of the match. A click opens a list with everything
//! that can be counted, one with the right button leads to what is counted.

use super::panels::{Bind, Stats};
use super::Ui;
use crate::glance;
use super::guise::Shown;
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use wusel_formats::{defines, own};
use wusel_game::entity::{Activity, Id, Kind, Settler};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::settler;
use wusel_players::glance::{self as places, Area, Bar, List, Room, Sizes};

/// The page with all goods.
const GOODS: usize = 27;
/// In the settings.
const GAME: &str = "s4";
/// Font templates: numbers of the bar, those of the list, its head.
const NUMBER: u8 = 11;
const SMALL: u8 = 12;
const HEAD: u8 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Without work: carriers, diggers, builders and all other trades.
    Idle(usize),
    Good(u8),
}

const PEOPLE: [&str; 4] = ["carriers", "diggers", "builders", "workers"];

impl What {
    /// For the settings: never change these.
    fn id(self) -> Option<String> {
        match self {
            Self::Idle(n) => PEOPLE.get(n).map(|p| p.to_string()),
            Self::Good(good) => Some(own::name(defines::GOODS, own::GOODS, good.into())?.strip_prefix("GOOD_")?.to_lowercase()),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let person = PEOPLE.iter().position(|p| *p == id).map(Self::Idle);
        let known = defines::GOODS.iter().chain(own::GOODS);
        let mut goods = known.filter_map(|g| u8::try_from(g.0).ok()).map(Self::Good);
        person.or_else(|| goods.find(|g| g.id().as_deref() == Some(id)))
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

#[derive(Default)]
pub struct Glance {
    /// `None`: not read from the settings yet.
    chosen: Option<Vec<What>>,
    /// Everything there is to choose from, and how much of it there is.
    all: Vec<(What, u32)>,
    open: bool,
    /// What somebody has gone to last.
    found: Option<(What, Id)>,
    /// Where it was drawn last.
    drawn: Option<(Bar, Option<List>)>,
}

impl Glance {
    fn is_chosen(&self, what: What) -> bool {
        self.chosen.as_ref().is_some_and(|c| c.contains(&what))
    }

    /// What the bar shows, in the order of the list.
    fn shown(&self) -> Vec<(What, u32)> {
        self.all.iter().filter(|c| self.is_chosen(c.0)).copied().collect()
    }

    /// The entry at a point: in the bar, or in the list.
    fn at(&self, x: f32, y: f32) -> Option<(What, u32, bool)> {
        let (bar, list) = self.drawn.as_ref()?;
        let on = |c: &Area| places::contains(*c, x as i32, y as i32);
        let in_list = list.as_ref().and_then(|l| Some((*self.all.get(l.cells.iter().position(on)?)?, true)));
        let ((what, n), listed) = in_list.or_else(|| Some((*self.shown().get(bar.cells.iter().position(on)?)?, false)))?;
        Some((what, n, listed))
    }

    pub fn covers(&self, x: f32, y: f32) -> bool {
        let on = |c: Area| places::contains(c, x as i32, y as i32);
        self.drawn.as_ref().is_some_and(|(bar, list)| on(bar.area) || list.as_ref().is_some_and(|l| on(l.area)))
    }

    /// How far down the bar goes.
    pub fn height(&self) -> f32 {
        self.drawn.as_ref().map_or(0.0, |(bar, _)| (bar.area[1] + bar.area[3]) as f32)
    }

    /// Where the next settler or pile is that the number at a point counts.
    pub(super) fn find(&mut self, g: &Game, player: u8, x: f32, y: f32) -> Option<Pos> {
        let (what, ..) = self.at(x, y)?;
        let last = self.found.filter(|f| f.0 == what).map(|f| f.1);
        let counts = |kind: &Kind| match (kind, what) {
            (Kind::Settler(s), What::Idle(n)) => idle(s) == Some(n),
            (Kind::Pile(p), What::Good(good)) => p.good == good && p.amount > 0,
            _ => false,
        };
        let all = g.entities.iter().filter(|e| e.alive && e.owner == player && counts(&e.kind));
        let id = places::next(all.map(|e| e.id), last)?;
        self.found = Some((what, id));
        g.entities.get(id).map(|e| e.pos)
    }

    /// True: it was for the bar or its list.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        if !self.covers(x, y) {
            // (elsewhere in the interface the click counts for what is there)
            self.open = false;
            return false;
        }
        match self.at(x, y) {
            Some((what, _, true)) => {
                let is_on = self.is_chosen(what);
                let chosen = self.chosen.get_or_insert_default();
                chosen.retain(|c| *c != what);
                chosen.extend((!is_on).then_some(what));
                let ids: Vec<String> = self.shown().into_iter().filter_map(|c| c.0.id()).collect();
                glance::choose(GAME, &ids);
            }
            // (between two entries of the list nothing happens)
            None if self.drawn.as_ref().is_some_and(|(bar, _)| !places::contains(bar.area, x as i32, y as i32)) => {}
            _ => self.open = !self.open,
        }
        true
    }
}

impl Ui {
    /// Closes the list; false if it was closed.
    pub fn close_counters(&mut self) -> bool {
        std::mem::take(&mut self.glance.open)
    }

    /// The goods of the page with all goods, as they stand there.
    fn counted_goods(&self) -> Vec<u8> {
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
    pub(super) fn fill_glance(&mut self, stats: &Stats) {
        if !glance::on() {
            self.glance = Glance::default();
            return;
        }
        if self.glance.chosen.is_none() {
            self.glance.chosen = Some(glance::chosen(GAME).iter().filter_map(|id| What::from_id(id)).collect());
        }
        let people = stats.waiting.iter().enumerate().map(|(i, &n)| (What::Idle(i), n));
        let mine = stats.goods.get(self.player.saturating_sub(1) as usize);
        let there = |good: u8| mine.and_then(|m| m.get(good as usize)).copied().unwrap_or(0);
        let goods = self.counted_goods().into_iter().map(|good| (What::Good(good), there(good)));
        self.glance.all = people.chain(goods).collect();
    }

    /// The name of what is under the pointer, and a number for it.
    pub(super) fn glance_tip(&self, x: f32, y: f32) -> Option<(u64, String)> {
        if !self.glance.covers(x, y) {
            return None;
        }
        let Some((what, _, listed)) = self.glance.at(x, y) else {
            return Some((1 << 40, tr!("counters-choose")));
        };
        let (n, name) = match what {
            What::Idle(0) => (0, tr!("counters-carriers")),
            What::Idle(1) => (1, tr!("counters-diggers")),
            What::Idle(2) => (2, tr!("counters-builders")),
            What::Idle(n) => (n as u64, tr!("counters-workers")),
            What::Good(good) => (100 + u64::from(good), self.good_name(good)),
        };
        Some((1 << 40 | 1 << 20 | u64::from(listed) << 19 | n, name))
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
            What::Good(good) => (Shown::Good(good), self.good_icon.get(&good).copied()),
            What::Idle(n) => {
                let stype = [settler::CARRIER, settler::DIGGER, settler::BUILDER, SMITH][n.min(3)];
                (Shown::Settler(stype), self.figure_image(stype))
            }
        };
        if let Some(people) = self.guise {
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

    /// Draws the bar, and the list if it is open.
    pub(super) fn draw_glance(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        if self.glance.chosen.is_none() {
            return;
        }
        let shown = self.glance.shown();
        let pic = if self.touch { 28 } else { 22 };
        let sizes = Sizes { pic, gap: if self.touch { 6 } else { 3 } };
        let mut wide = |text: &str, font: u8| self.text.line_width(text, font).ceil() as i32;
        let least = wide("00", NUMBER);
        let numbers: Vec<i32> = shown.iter().map(|c| wide(&c.1.to_string(), NUMBER).max(least)).collect();
        let people = shown.iter().filter(|c| matches!(c.0, What::Idle(_))).count();
        let clock = (!self.script.clock_off).then(|| super::script::hms(super::script::game_seconds(self.script.tick)));
        let time = clock.as_ref().map_or(0, |c| wide(c, NUMBER).max(wide("0:00:00", NUMBER)));
        // (beside the buttons for fingers)
        let (w, h) = (self.screen.0 as f32, self.screen.1 as i32);
        let buttons = self.touch.then(|| crate::scene::Scene::touch_buttons(self.screen.0)[0]);
        let right = buttons.map_or(w, |b| b[0] - 4.0);
        let left = (crate::minimap::W as f32).min(w / 2.0);
        let room = Room { right: right as i32, top: 0, width: (right - left) as i32, height: h };
        let bar = places::bar(room, sizes, &numbers, people, time);
        let list = self.glance.open.then(|| {
            let all = &self.glance.all;
            let people = all.iter().filter(|c| matches!(c.0, What::Idle(_))).count();
            // (and below them)
            let top = buttons.map_or(0, |b| (b[1] + b[3]) as i32).max(bar.area[3]) + 4;
            let below = Room { top, right: w as i32 - 4, width: (w - left) as i32 - 8, height: h - top - 4 };
            let cell = (pic + 14, pic + 10 + TextRenderer::line_height(SMALL) as i32);
            places::list(below, Sizes { gap: 5, ..sizes }, cell, TextRenderer::line_height(HEAD) as i32, people, all.len() - people)
        });
        let rect = |a: Area| a.map(|v| v as f32);
        let hover = self.pointer;
        let over = |a: Area| places::contains(a, hover.0 as i32, hover.1 as i32);
        // (about half as bright as the land)
        batch.push_rect(white, rect(bar.area), [0, 0, 0, 200]);
        for line in places::sign(bar.sign) {
            batch.push_rect(white, rect(line), [230, 210, 160, 255]);
        }
        let text = |ui: &mut Self, cache: &mut SpriteCache, batch: &mut Batch, s: &str, font: u8, r: [f32; 4], align: Align| {
            ui.text.draw(device, queue, &mut cache.atlas, batch, s, font, r, align, true, false);
        };
        for (&cell, &(what, n)) in bar.cells.iter().zip(&shown) {
            let [x, y, w, h] = rect(cell);
            if over(cell) {
                batch.push_rect(white, [x, y, w, h], [255, 240, 190, 50]);
            }
            let picture = self.glance_picture((device, queue), cache, sets, what);
            crate::guise::into_frame(batch, &picture, [x + 2.0, y + 1.0, pic as f32, h - 2.0]);
            text(self, cache, batch, &n.to_string(), NUMBER, [x + pic as f32 + 4.0, y, w, h], Align::Left);
        }
        if let (Some(at), Some(clock)) = (bar.time, clock) {
            text(self, cache, batch, &clock, NUMBER, rect(at), Align::Center);
        }
        if let Some(list) = &list {
            let [x, y, w, h] = rect(list.area);
            batch.push_rect(white, [x - 1.0, y - 1.0, w + 2.0, h + 2.0], [140, 120, 90, 255]);
            batch.push_rect(white, [x, y, w, h], [30, 26, 18, 235]);
            let head = self.shortened(&tr!("counters-choose"), HEAD, list.head[2] as f32);
            text(self, cache, batch, &head, HEAD, rect(list.head), Align::Center);
            let all = self.glance.all.clone();
            for (&cell, (what, n)) in list.cells.iter().zip(all) {
                let [x, y, w, h] = rect(cell);
                let color = match (self.glance.is_chosen(what), over(cell)) {
                    (true, true) => [150, 118, 48, 255],
                    (true, false) => [120, 92, 36, 255],
                    (false, true) => [70, 60, 40, 255],
                    (false, false) => [44, 38, 26, 255],
                };
                batch.push_rect(white, [x + 1.0, y + 1.0, w - 2.0, h - 2.0], color);
                let picture = self.glance_picture((device, queue), cache, sets, what);
                let line = TextRenderer::line_height(SMALL);
                crate::guise::into_frame(batch, &picture, [x + 3.0, y + 3.0, w - 6.0, h - line - 7.0]);
                text(self, cache, batch, &n.to_string(), SMALL, [x, y + h - line - 3.0, w, line], Align::Center);
            }
        }
        self.glance.drawn = Some((bar, list));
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
