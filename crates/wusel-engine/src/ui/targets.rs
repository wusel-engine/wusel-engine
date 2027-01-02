// SPDX-License-Identifier: GPL-3.0-or-later

//! Target stocks of Settlers IV (`wusel_game::targets`): how much of a good shall lie in stock. A
//! line in the box beside the page about a good says what is set; a click opens it.

use super::panels::Pend;
use super::plate::Look;
use super::{Extra, Local, Ui};
use wusel_game::game::{Command, Game};
use wusel_game::targets::MAX;

/// The bar with the tools, whose buttons these are.
const TOOLS: usize = 47;
const LINE: f32 = 20.0;
const BUTTON: (f32, f32) = (26.0, 28.0);

impl Ui {
    /// A new target, shown at once and sent.
    pub(super) fn set_target(&mut self, good: u8, amount: u8) {
        self.commands.push(Command::SetTarget { player: self.player, good, amount });
        self.snap.set(Pend::Target(good), amount.into());
    }

    pub(super) fn target_of(&self, good: u8) -> u8 {
        self.snap.targets.get(good as usize).copied().unwrap_or(0)
    }

    /// What is free of a good, in the sector in the middle of the screen or altogether.
    pub(super) fn free_here(&self, g: &Game, good: u8) -> u32 {
        let here = self.view_center.map_or(0, |p| g.eco_of(p));
        if self.sel.local { g.free_stock(self.player, here, good) } else { g.free_goods(self.player, good) }
    }

    /// How high the line is, or all that it opens.
    pub(super) fn target_height(&self) -> f32 {
        if self.wares.target { 4.0 * LINE + BUTTON.1 + 40.0 } else { LINE }
    }

    /// The line at a place with a width, and what it opens.
    pub(super) fn target_line(&mut self, g: &Game, [x, y, w]: [f32; 3], good: u8) {
        let now = self.target_of(good);
        let amount = if now == 0 { tr!("ui-target-any") } else { now.to_string() };
        let line = self.shortened(&tr!("ui-target-keep", amount = &amount), 9, w - 6.0);
        self.extras.push(Extra { clear: true, on: self.wares.target, font: 9, ..Extra::local([x, y, w, LINE], line, Local::Targets) });
        if !self.wares.target {
            return;
        }
        let free = self.free_here(g, good);
        let name = self.good_name(good);
        let text = if free == 0 { tr!("ui-target-none-free", good = &name) } else { tr!("ui-target-free", good = &name, n = free) };
        let top = y + LINE + 4.0;
        self.extras.push(Extra::label([x, top, w, LINE], text));
        let to = |by: i32| (i32::from(now) + by).clamp(0, MAX.into()) as u8;
        let buttons = [("GUI_CTT_5LESS_TT", to(-5)), ("GUI_CTT_1LESS_TT", to(-1)), ("GUI_CTT_1MOR_TT", to(1)), ("GUI_CTT_5MOR_TT", to(5)), ("GUI_CTT_INFIN_TT", 0)];
        let step = (w - BUTTON.0) / (buttons.len() - 1) as f32;
        for (i, (tip, amount)) in buttons.into_iter().enumerate() {
            let rect = [(x + step * i as f32).round(), top + LINE, BUTTON.0, BUTTON.1];
            let Some(k) = self.by_tip(TOOLS, tip) else { continue };
            self.extras.push(Extra { look: Look::Picture(k.image, k.pressed_image), ..Extra::local(rect, "", Local::Target { good, amount }) });
        }
        let about = if now == 0 { tr!("ui-target-about-any") } else { tr!("ui-target-about", n = now) };
        self.extras.push(Extra { wrap: true, font: 9, ..Extra::label([x, top + LINE + BUTTON.1 + 4.0, w, 60.0], about) });
    }
}
