// SPDX-License-Identifier: GPL-3.0-or-later

//! What all pages need: pictures, names, the buttons of the panel.

use super::About;
use super::deeds::{Deed, Screen, State};
use super::pictures::{Art, Pictures};
use crate::objects::Sets;
use crate::ui::glance::What as Counted;
use crate::ui::panels::Stats;
use crate::ui::sidebars::Member;
use crate::ui::{Extra, Ui};
use std::sync::Arc;
use wusel_formats::guidat::Control;
use wusel_game::game::{Command, Game};
use wusel_game::ids::settler;
use wusel_phone::icon::Icon;
use wusel_phone::page::{Button, Picture, Window};

pub(super) struct Make<'a> {
    pub ui: &'a mut Ui,
    pub g: &'a Game,
    pub sets: &'a mut Sets,
    pub about: &'a About<'a>,
    pub pictures: &'a mut Pictures,
    pub state: &'a mut State,
    pub stats: Arc<Stats>,
}

impl<'a> Make<'a> {
    pub fn new(ui: &'a mut Ui, g: &'a Game, sets: &'a mut Sets, about: &'a About<'a>, pictures: &'a mut Pictures, state: &'a mut State) -> Make<'a> {
        let stats = ui.counted(g, false);
        Make { ui, g, sets, about, pictures, state, stats }
    }

    // ---- pictures ----

    /// An image of the panel.
    pub fn gui(&mut self, image: u16) -> Option<Picture> {
        let set = self.ui.set;
        self.pictures.get(self.sets, Art::Of { set, image, player: 0 })
    }

    pub fn house(&mut self, btype: u16) -> Option<Picture> {
        let tribe = self.ui.tribe;
        self.pictures.get(self.sets, Art::House { tribe, btype })
    }

    pub fn good(&mut self, good: u8) -> Picture {
        let image = self.ui.good_icon.get(&good).copied().or_else(|| self.ui.good_button.get(&good).map(|b| b.0));
        image.and_then(|i| self.gui(i)).unwrap_or(Icon::Goods.into())
    }

    pub fn settler(&mut self, stype: u16) -> Picture {
        if let Some(own) = self.ui.settler_image(stype).and_then(|i| self.gui(i)) {
            return own;
        }
        // (the panel has none of a donkey: as it stands on the land)
        let set = 20 + u32::from(wusel_game::folk::person(self.ui.tribe, stype));
        let job = self.sets.get(set).and_then(|gfx| crate::objects::group_job(gfx, wusel_game::folk::moves_like(stype) as usize, 1));
        let player = self.ui.player.saturating_sub(1);
        let figure = job.and_then(|job| self.pictures.get(self.sets, Art::Figure { set, job: job as u16, player }));
        figure.unwrap_or(Icon::Settler.into())
    }

    pub fn vehicle(&mut self, tribe: u8, vtype: u8) -> Picture {
        let player = self.ui.player.saturating_sub(1);
        self.pictures.get(self.sets, Art::Vehicle { tribe, vtype, player }).unwrap_or(Icon::Cart.into())
    }

    pub fn member(&mut self, who: Member) -> Picture {
        match who {
            Member::Settler(stype) => self.settler(stype),
            Member::Vehicle(vtype) => self.vehicle(self.ui.tribe, vtype),
        }
    }

    // ---- names ----

    pub fn person(&self, stype: u16) -> String {
        let special = self.ui.tip_spec.iter().filter(|t| *t.1 == stype).map(|t| *t.0).min();
        special.map(|t| self.ui.text_id(t)).filter(|t| !t.is_empty()).unwrap_or_else(|| self.ui.name_of(Counted::Trade(stype)))
    }

    pub fn name(&self, who: Member) -> String {
        match who {
            Member::Settler(settler::DONKEY) => tr!("ui-donkeys"),
            Member::Settler(wusel_game::dark::MANAKOPTER) => tr!("ui-manakopter"),
            Member::Settler(stype) => self.person(stype),
            Member::Vehicle(vtype) => self.ui.vehicle_name(self.ui.tribe, vtype),
        }
    }

    // ---- the panel behind ----

    /// How many of a trade the player has.
    pub fn count(&self, stype: u16) -> u32 {
        self.stats.settlers.get(&(self.ui.player, stype)).copied().unwrap_or(0)
    }

    pub fn goods(&self, good: u8) -> u32 {
        let all = self.stats.goods.get(usize::from(self.ui.player.saturating_sub(1)));
        all.and_then(|g| g.get(usize::from(good) % 64)).copied().unwrap_or(0)
    }

    /// A button that an open page of the panel has, if it is to be seen there.
    pub fn panel(&self, page: usize, name: &str) -> Option<Control> {
        let k = self.ui.by_tip(page, name).filter(|_| self.ui.is_open(page))?;
        (k.state & 0x08 == 0 && !self.ui.ctl_ref(page, k.id).is_some_and(|s| s.hidden)).then_some(k)
    }

    /// The same as one of ours.
    pub fn pressing(&self, page: usize, name: &str, text: String, icon: Icon) -> Option<Button<Deed>> {
        let k = self.panel(page, name)?;
        let state = self.ui.ctl_ref(page, k.id);
        let dim = state.is_some_and(|s| s.disabled) || !self.ui.control_allowed(page, k.kind, k.id);
        Some(Button::new(Deed::Press(page, k.id), text, icon).on(state.is_some_and(|s| s.pressed)).dim(dim))
    }

    /// A line of the panel that does this.
    pub fn line(&self, does: impl Fn(&Command) -> bool) -> Option<&Extra> {
        self.ui.extras.iter().find(|e| !e.off && e.act.iter().any(&does))
    }

    // ---- windows ----

    pub fn window(&self, screen: Screen, title: impl Into<wusel_phone::page::Words>) -> Window<Deed> {
        let back = (!self.state.back.is_empty()).then_some(Deed::Back);
        Window { title: title.into(), back, ..Window::new(super::name(screen)) }
    }
}

/// A button that opens another window.
pub(super) fn leads(screen: Screen, text: String, picture: impl Into<Picture>) -> Button<Deed> {
    Button::new(Deed::Open(screen), text, picture)
}
