//! Target stocks (`wusel_game::targets`): on the page of the goods in stock a good is chosen by
//! a click on it, and a row below the goods sets how much of it shall lie in stock. The panel of
//! whoever makes only one good has the same row.

use super::panels::Pend;
use super::plate::{self, Look};
use super::{Extra, Local, Ui};
use wusel_game::entity::{Id, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::ids::house;
use wusel_game::targets::MAX;

/// The page with the goods in stock.
const PAGE: usize = 27;
/// Where the row is on a page (x, y).
const ON_PAGE: (f32, f32) = (110.0, 282.0);
/// How wide the row is, with a button for "no target" or without.
const WIDE: [f32; 2] = [166.0, 196.0];

impl Ui {
    /// A new target, shown at once and sent.
    pub(super) fn set_target(&mut self, good: u8, amount: u8) {
        self.commands.push(Command::SetTarget { player: self.player, good, amount });
        self.snap.set(Pend::Target(good), amount.into());
    }

    fn target_of(&self, good: u8) -> u8 {
        self.snap.targets.get(good as usize).copied().unwrap_or(0)
    }

    /// What is free of a good, in the sector in the middle of the screen or altogether.
    fn free_here(&self, g: &Game, good: u8) -> u32 {
        let here = self.view_center.map_or(0, |p| g.eco_of(p));
        if self.sel.local { g.free_stock(self.player, here, good) } else { g.free_goods(self.player, good) }
    }

    /// The page with the goods in stock.
    pub(super) fn fill_targets(&mut self, g: &Game) {
        if !g.tweaks.stock_targets {
            return;
        }
        let Some(page) = self.container(PAGE).cloned() else { return };
        let goods: Vec<(u8, [f32; 2], u16)> = (self.bindings.iter())
            .filter(|b| b.0 == PAGE)
            .filter_map(|(_, label, bind)| {
                let super::panels::Bind::Good(good) = bind else { return None };
                let k = page.controls.iter().find(|k| k.kind == 6 && self.tip_good.get(&k.tooltip) == Some(good))?;
                Some((*good, [f32::from(page.x + k.x), f32::from(page.y + k.y)], *label))
            })
            .collect();
        if !goods.iter().any(|x| x.0 == self.sel.target_good) {
            self.sel.target_good = goods.first().map_or(0, |x| x.0);
        }
        for &(good, [x, y], label) in &goods {
            let target = self.target_of(good);
            // (smaller, or it runs into the next number)
            if let Some(l) = page.controls.iter().find(|k| target != 0 && k.id == label) {
                self.set_text(PAGE, label, String::new());
                let text = format!("{}/{target}", self.free_here(g, good));
                let rect = [f32::from(page.x + l.x) - 4.0, f32::from(page.y + l.y), f32::from(l.width) + 8.0, l.height.into()];
                self.extras.push(Extra { center: true, font: 12, ..Extra::label(rect, text) });
            }
            let rect = [x - 3.0, y - 3.0, 38.0, 56.0];
            let on = good == self.sel.target_good;
            self.extras.push(Extra { on, clear: true, ..Extra::local(rect, "", Local::TargetGood(good)) });
        }
        let good = self.sel.target_good;
        if good != 0 {
            let (x, y) = (f32::from(page.x) + ON_PAGE.0, f32::from(page.y) + ON_PAGE.1);
            let name = self.good_name(good);
            let text = tr!("ui-target-of", good = &name, n = self.free_here(g, good));
            self.target_row((x, y), good, text, true);
        }
    }

    /// The panel `c` of a building.
    pub(super) fn update_target(&mut self, g: &Game, id: Id, c: usize) {
        let (Some(page), Some(b)) = (self.container(c), g.entities.building(id)) else { return };
        // (the smiths, who make several goods, have theirs on the page with the goods)
        let top = match c {
            18 => 252.0,
            19 => 330.0,
            _ => return,
        };
        let (x, y) = (f32::from(page.x) + 14.0, f32::from(page.y) + top);
        let kind = g.building_info(self.tribe, b.btype).map_or(-1, |i| i.house_kind);
        let mut made = b.piles.iter().filter_map(|&p| g.entities.pile(p)).filter(|p| p.role == PileRole::Production);
        let (Some(good), None) = (made.next().map(|p| p.good), made.next()) else { return };
        if !g.tweaks.stock_targets || b.site.is_some() || kind == house::PRODUCTION || good == 0 {
            return;
        }
        let free = g.free_stock(self.player, g.entity_eco(id), good);
        self.target_row((x, y), good, tr!("ui-target", n = free), false);
    }

    /// The text, and below it the number between its buttons.
    fn target_row(&mut self, (x, y): (f32, f32), good: u8, text: String, none: bool) {
        let now = self.target_of(good);
        self.extras.push(Extra::label([x, y, WIDE[none as usize], 18.0], text));
        let to = |by: i32| (i32::from(now) + by).clamp(0, MAX.into()) as u8;
        let mut at = x;
        let mut place = |w: f32| {
            let rect = [at, y + 19.0, w, 24.0];
            at += w + 4.0;
            rect
        };
        let button = |ui: &Ui, rect: [f32; 4], look: Look, tip: &str, amount: u8| Extra {
            look,
            tip: Some(ui.text_by_name(tip)).filter(|t| !t.is_empty()),
            ..Extra::local(rect, "", Local::Target { good, amount })
        };
        let row = [
            Some((plate::FIVE_LESS, "GUI_JB_5LESS_TT", to(-5))),
            Some((plate::LESS, "GUI_JB_1LESS_TT", to(-1))),
            None,
            Some((plate::MORE, "GUI_JB_1MOR_TT", to(1))),
            Some((plate::FIVE_MORE, "GUI_JB_5MOR_TT", to(5))),
        ];
        for one in row {
            let Some((look, tip, amount)) = one else {
                let text = if now == 0 { tr!("ui-target-none") } else { now.to_string() };
                self.extras.push(Extra { center: true, font: 11, ..Extra::label(place(46.0), text) });
                continue;
            };
            let one = button(self, place(26.0), look, tip, amount);
            self.extras.push(one);
        }
        if none && now != 0 {
            let zero = button(self, place(26.0), plate::ZERO, "GUI_JB_ZERO_TT", 0);
            self.extras.push(zero);
        }
    }
}
