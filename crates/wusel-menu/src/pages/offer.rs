// SPDX-License-Identifier: GPL-3.0-or-later

//! The program on its own has matches in the local network and by address. Where one opens or
//! joins one, a small button tells of the Warpzone build of the same engine, which finds players
//! all over the internet. Quietly, and never again once it was refused: the option
//! `offer_warpzone`, which clients that need no such offer don't have.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
};
use wusel_ui::{
    node::Sign,
    page::Item,
    ui::{Place, Ui},
};

const KEY: &str = "offer_warpzone";
/// Its page says how to get it, on every system.
pub const PAGE: &str = "https://warpzone.gg/games/wusel-engine";

impl Menu {
    pub(crate) fn offer(&self) -> Option<Item> {
        let on = self.world.options.iter().any(|o| o.key == KEY && o.off.is_none() && o.value != 0);
        on.then(|| self.small("offer", "offer", Some(Sign::Globe)))
    }

    pub(crate) fn show_offer(&mut self, ui: &mut Ui) {
        let mut lines = vec![self.t("offer-text")];
        // (it looks for what is the player's in the usual folder only)
        if !self.world.keeping.is_beside {
            lines.push(self.t("offer-along"));
        }
        lines.push(self.t("offer-how"));
        let q = Question { text: lines.join("\n\n"), ..self.question("offer", "", &["later", "offer-never", "offer-open"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Offer));
    }

    pub(crate) fn offer_answered(&mut self, ui: &mut Ui, answer: usize) {
        if answer > 1 {
            return self.out(Out::Web(PAGE.into()));
        }
        self.set_option(ui, KEY, 0);
        ui.notify(&self.t("offer-gone"), 5.0);
        self.refresh(ui);
    }
}
