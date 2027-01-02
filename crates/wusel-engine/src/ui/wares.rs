// SPDX-License-Identifier: GPL-3.0-or-later

//! More about the goods of Settlers IV (option `ware_pages`): what of each is planned for nothing,
//! on the page with all goods; and the page with their statistics shows for the chosen one what
//! lies in stock, what is free, what was made and what was used, and who takes it. A click on a
//! good leads there.

use super::history::{Graph, PlayerSample, SLOTS};
use super::plate::Look;
use super::{Extra, Local, Ui};
use wusel_game::entity::{Kind, PileRole};
use wusel_game::game::Game;

/// The page with all goods, and the one with their statistics.
pub(super) const PAGE: usize = 27;
pub(super) const HISTORY: usize = 76;
/// Letters for something that gets less.
pub(super) const FALLS: u8 = 13;
/// What the page shows of a good: letters, and the same colour for the curve.
const CURVES: [(u8, [u8; 3]); 4] = [(11, [254, 254, 254]), (12, [254, 254, 0]), (14, [117, 193, 219]), (13, [254, 0, 0])];
/// The box beside the page: where it begins, how wide it is, and how high.
const BESIDE: (f32, f32) = (392.0, 214.0);
const HIGH: f32 = 351.0;
const EDGE: f32 = 14.0;
/// One of those who take a good.
const ROW: f32 = 38.0;

#[derive(Default)]
pub struct Wares {
    /// By good. They are asked one after another, as it takes some time.
    free: Vec<Option<u32>>,
    turn: usize,
    /// The player wants to see them everywhere; `None`: not read from the settings yet.
    pub(super) shown: Option<bool>,
    /// The minute before.
    before: Vec<u32>,
    /// The good somebody wants to see in the large window with the statistics.
    asked: Option<u8>,
    /// The line about how much shall lie in stock is open.
    pub(super) target: bool,
    /// The box beside the page with the statistics, and the houses in it.
    pub(super) beside: Option<[f32; 4]>,
    pub(super) houses: Vec<(u16, [f32; 4])>,
}

impl Wares {
    /// What is free of a good, if the player wants to see it, and whether it gets less.
    pub(super) fn free(&self, good: u8) -> Option<(u32, bool)> {
        let free = self.known(good).filter(|_| self.shown == Some(true))?;
        Some((free, self.before.get(usize::from(good)).is_some_and(|&b| free < b)))
    }

    pub(super) fn known(&self, good: u8) -> Option<u32> {
        *self.free.get(usize::from(good))?
    }
}

/// Who takes a good: a kind of house (`None`: building sites), how many of them, what lies there
/// and what is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Taker {
    house: Option<u16>,
    n: u32,
    there: u32,
    coming: u32,
}

fn takers(g: &Game, player: u8, good: u8) -> Vec<Taker> {
    let mut all: Vec<Taker> = Vec::new();
    let mut add = |house, there: u8, coming: u8| {
        let at = all.iter().position(|t| t.house == house).unwrap_or_else(|| {
            all.push(Taker { house, n: 0, there: 0, coming: 0 });
            all.len() - 1
        });
        let t = &mut all[at];
        (t.n, t.there, t.coming) = (t.n + 1, t.there + u32::from(there), t.coming + u32::from(coming));
    };
    for e in g.entities.iter().filter(|e| e.alive && e.owner == player) {
        let Kind::Building(b) = &e.kind else { continue };
        let piles = b.piles.iter().filter_map(|&p| g.entities.pile(p)).filter(|p| p.good == good);
        let (mut there, mut coming, mut takes) = (0, 0, false);
        for p in piles.filter(|p| matches!(p.role, PileRole::Deliver | PileRole::Site)) {
            (there, coming, takes) = (there + p.amount, coming + p.coming, true);
        }
        if takes {
            add(b.site.is_none().then_some(b.btype), there, coming);
        }
    }
    // (who gets most first)
    all.sort_by_key(|t| (std::cmp::Reverse(t.there + t.coming), t.house));
    all
}

/// What was used between two moments: what was made and does not lie there any more.
fn used(made: [u32; 2], stock: [u32; 2]) -> u32 {
    (made[1].saturating_sub(made[0]) + stock[0]).saturating_sub(stock[1])
}

impl Ui {
    pub(super) fn ware_pages(g: &Game) -> bool {
        crate::options::on("ware_pages") || g.tweaks.stock_targets
    }

    /// Once per frame, before the pages are filled.
    pub(super) fn count_free(&mut self, g: &Game) {
        (self.wares.beside, self.wares.houses) = (None, Vec::new());
        if !crate::options::on("ware_pages") {
            self.wares = Wares { target: self.wares.target, asked: self.wares.asked, ..Wares::default() };
            return;
        }
        self.wares.shown.get_or_insert_with(|| crate::settings::now().show_free);
        let goods = self.counted_goods();
        let all = goods.iter().map(|g| usize::from(*g) + 1).max().unwrap_or(0);
        self.wares.free.resize(all, None);
        // (at once in the beginning)
        let first = self.wares.free.iter().all(Option::is_none);
        for _ in 0..if first { goods.len() } else { 1 } {
            self.wares.turn = (self.wares.turn + 1) % goods.len().max(1);
            if let Some(&good) = goods.get(self.wares.turn) {
                self.wares.free[usize::from(good)] = Some(g.free_goods(self.player, good));
            }
        }
        let newest = self.history.rings[0].at(SLOTS - 1).and_then(|s| s.get(usize::from(self.player.saturating_sub(1))));
        self.wares.before = newest.map(|s| s.free.clone()).unwrap_or_default();
    }

    pub(super) fn turn_free(&mut self) {
        let on = self.wares.shown != Some(true);
        self.wares.shown = Some(on);
        crate::settings::update(|s| s.show_free = on);
    }

    /// More about a good: in the large window with the statistics, or on the original's page.
    pub(super) fn open_ware(&mut self, good: u8) {
        if self.has_only_large_statistics() {
            (self.standing, self.wares.asked) = (true, Some(good));
        } else {
            self.open_ware_page(good);
        }
    }

    /// The original's page about a good.
    pub(super) fn open_ware_page(&mut self, good: u8) {
        self.close_context();
        self.press_tooltip(0, "GUI_MAIN_STAT_TT");
        self.open_bar(super::tables::STATISTICS, HISTORY);
        self.open_page(HISTORY);
        (self.sel.stat_good, self.sel.stat_rescale) = (good, true);
    }

    /// The good for which the large window was asked for.
    pub(crate) fn take_asked_good(&mut self) -> Option<u8> {
        self.wares.asked.take()
    }

    /// The page with all goods: a click on one leads to its page, and what is free stands below
    /// how much there is.
    pub(super) fn fill_wares(&mut self, g: &Game) {
        // (with fewer pages it has another arrangement: `modern.rs`)
        if !Self::ware_pages(g) || self.is_modern() {
            return;
        }
        let Some(page) = self.container(PAGE).cloned() else { return };
        let (x, y) = (f32::from(page.x), f32::from(page.y));
        for (c, label, bind) in self.bindings.clone() {
            let super::panels::Bind::Good(good) = bind else { continue };
            let picture = page.controls.iter().find(|k| k.kind == 6 && self.tip_good.get(&k.tooltip) == Some(&good));
            let (true, Some(k)) = (c == PAGE, picture) else { continue };
            let rect = [x + f32::from(k.x) - 3.0, y + f32::from(k.y) - 3.0, 38.0, 58.0];
            self.extras.push(Extra { clear: true, ..Extra::local(rect, "", Local::Ware(good)) });
            let number = page.controls.iter().find(|k| k.id == label);
            if let (Some((free, falls)), Some(l)) = (self.wares.free(good), number) {
                let rect = [x + f32::from(l.x) - 4.0, y + f32::from(l.y) + 14.0, f32::from(l.width) + 8.0, 13.0];
                self.extras.push(Extra { center: true, font: if falls { FALLS } else { 12 }, ..Extra::label(rect, free.to_string()) });
            }
        }
        if crate::options::on("ware_pages") {
            let (x, y) = (x + 112.0, y + 306.0);
            let on = self.wares.shown == Some(true);
            self.extras.push(Extra { look: Look::Switch, on, ..Extra::local([x, y, 212.0, 20.0], tr!("ui-show-free"), Local::Free) });
        }
    }

    /// The page with the statistics of the goods. False: as the original has it.
    pub(super) fn fill_ware(&mut self, g: &Game, goods: &[u32]) -> bool {
        if !Self::ware_pages(g) {
            return false;
        }
        let good = self.sel.stat_good;
        let known = crate::options::on("ware_pages");
        if known {
            let of = |all: &[u32]| all.get(usize::from(good)).copied().unwrap_or(0);
            let made = g.players.get(usize::from(self.player.saturating_sub(1))).map_or(0, |p| of(&p.produced));
            self.ware_curves(good, [of(goods), self.wares.known(good).unwrap_or(0), made]);
        }
        let Some(page) = self.container(HISTORY) else { return true };
        self.fill_beside(g, good, [f32::from(page.x) + BESIDE.0, f32::from(page.y)]);
        known
    }

    /// The box beside a page: who takes this good, and how much of it shall lie in stock.
    pub(super) fn fill_beside(&mut self, g: &Game, good: u8, [x, y]: [f32; 2]) {
        let known = crate::options::on("ware_pages");
        if !Self::ware_pages(g) {
            return;
        }
        let area = [x, y, BESIDE.1, HIGH];
        self.wares.beside = Some(area);
        let (left, wide) = (area[0] + EDGE, BESIDE.1 - 2.0 * EDGE);
        let mut top = y + EDGE;
        self.extras.push(Extra { center: true, font: 11, ..Extra::label([left, top, wide, 18.0], self.good_name(good)) });
        top += 24.0;
        let end = y + HIGH - EDGE - if g.tweaks.stock_targets { self.target_height() } else { 0.0 };
        if known {
            self.extras.push(Extra::label([left, top, wide, 18.0], tr!("ui-takers")));
            top += 20.0;
            let all = takers(g, self.player, good);
            if all.is_empty() {
                self.extras.push(Extra { wrap: true, ..Extra::label([left, top, wide, 40.0], tr!("ui-takers-none")) });
            }
            for t in all {
                if top + ROW > end {
                    break;
                }
                let name = t.house.map_or_else(|| tr!("ui-takers-sites"), |b| self.building_name(b));
                if let Some(house) = t.house {
                    self.wares.houses.push((house, [left, top, 40.0, ROW - 4.0]));
                }
                let (at, room) = (left + 44.0, wide - 44.0);
                let name = self.shortened(&format!("{}× {name}", t.n), 9, room - 6.0);
                self.extras.push(Extra::label([at, top, room, 17.0], name));
                let there = tr!("ui-takers-there", there = t.there, coming = t.coming);
                self.extras.push(Extra { font: 12, ..Extra::label([at, top + 17.0, room, 15.0], there) });
                top += ROW;
            }
        }
        if g.tweaks.stock_targets {
            self.target_line(g, [left, end, wide], good);
        }
    }

    /// Four curves over each other, and beside their names the numbers at the cursor. They end with
    /// what there is `now`: in stock, free, and made since the beginning.
    fn ware_curves(&mut self, good: u8, now: [u32; 3]) {
        let me = usize::from(self.player.saturating_sub(1));
        let of = |all: &Vec<u32>| all.get(usize::from(good)).copied().unwrap_or(0);
        let known = self.history.points(self.sel.stat_range);
        let xs: Vec<i32> = known.iter().map(|p| p.0).collect();
        // (what the match itself remembers says nothing of goods)
        let one = |s: &PlayerSample| (!s.goods.is_empty()).then(|| [of(&s.goods), of(&s.free), of(&s.made)]);
        let mut samples: Vec<Option<[u32; 3]>> = known.iter().map(|p| p.1.and_then(|s| s.get(me)).and_then(one)).collect();
        let Some(newest) = samples.last_mut() else { return };
        *newest = Some(now);
        let points: Vec<[u32; 4]> = (0..samples.len())
            .map(|k| {
                let Some([stock, free, made]) = samples[k] else { return [0; 4] };
                let before = k.checked_sub(1).and_then(|k| samples[k]);
                let [stock0, _, made0] = before.unwrap_or([stock, free, made]);
                [stock, free, made.saturating_sub(made0), used([made0, made], [stock0, stock])]
            })
            .collect();
        let biggest = points.iter().flatten().copied().max().unwrap_or(0);
        if std::mem::take(&mut self.sel.stat_rescale) {
            self.sel.stat_max = (biggest as f32).max(10.0);
        }
        let (max, cursor) = (self.sel.stat_max, (xs.len() - 1).saturating_sub(self.sel.stat_back.into()));
        let place = |k: usize, v: u32| (xs[k], (178.0 - v as f32 * 178.0 / max).trunc() as i32);
        // (what lies in stock above the others)
        let curve = |i: usize| (CURVES[i].1, points.iter().enumerate().map(|(k, p)| place(k, p[i])).collect());
        let graph = Graph { curves: [3, 2, 1, 0].map(curve).to_vec(), cursor: Some(place(cursor, 0).0), own: None };
        let Some(page) = self.container(HISTORY) else { return };
        let Some(chart) = page.controls.iter().find(|k| k.kind == 9).cloned() else { return };
        let (x, y) = (f32::from(page.x + chart.x) + 5.0, f32::from(page.y + chart.y) + 3.0);
        if let Some(st) = self.ctl(HISTORY, chart.id) {
            (st.graph, st.chart) = (Some(graph), None);
        }
        let [stock, free, made, used] = points[cursor];
        let lines = [tr!("ui-ware-stock", n = stock), tr!("ui-ware-free", n = free), tr!("ui-ware-made", n = made), tr!("ui-ware-used", n = used)];
        for (i, line) in lines.into_iter().enumerate() {
            self.extras.push(Extra { font: CURVES[i].0, ..Extra::label([x, y + 15.0 * i as f32, 200.0, 15.0], line) });
        }
    }

    /// Whether the box beside the page is under a point.
    pub(super) fn on_ware(&self, x: f32, y: f32) -> bool {
        self.wares.beside.is_some_and(|[l, t, w, h]| x >= l && y >= t && x < l + w && y < t + h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made_and_gone_was_used() {
        // 10 lay there, 7 were made, 12 are left
        assert_eq!(used([100, 107], [10, 12]), 5);
        // found somewhere: nothing was used
        assert_eq!(used([100, 100], [10, 30]), 0);
        assert_eq!(used([0, 0], [4, 0]), 4);
    }
}
