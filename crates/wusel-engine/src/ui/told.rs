// SPDX-License-Identifier: GPL-3.0-or-later

//! What the interface of The Settlers IV says of itself, for the page with all help: the buttons
//! that can be seen and what the game's own texts say about them, the goal and the messages.

use super::{Context, Extra, Local, Ui};
use wusel_game::game::Game;
use wusel_game::ids::building;
use wusel_input::lookup::Asked;

/// Where the "?" stands: at the panel, below the two buttons left of the small map.
pub(super) const PLACE: [f32; 4] = [9.0, 84.0, 24.0, 24.0];

impl Ui {
    /// The button, if the options have one.
    pub(super) fn help_button(&mut self) {
        if crate::options::may_ask_for_help() {
            self.extras.push(Extra::local(PLACE, "?", Local::Help));
        }
    }

    /// Where a text of this size about something in the panel stands, at which the pointer is: beside it, below the label
    /// at the pointer, or in the corner of the original.
    pub(super) fn place_of_explanation(&self, (px, py): (f32, f32), w: f32, h: f32) -> (f32, f32) {
        let corner = (self.screen.0 as f32 - w, self.screen.1 as f32 - h);
        if !crate::options::on("explain_beside") {
            return corner;
        }
        let columns = self.open.iter().filter_map(|d| self.container(d.container)).filter(|c| px >= f32::from(c.x) && px < f32::from(c.x) + f32::from(c.width));
        let right = columns.map(|c| f32::from(c.x) + f32::from(c.width)).fold(0.0, f32::max);
        // (a label is about 20 high and hangs below the pointer)
        let at = (right + 6.0, (py + 48.0).min(corner.1).max(0.0));
        if at.0 + w <= self.screen.0 as f32 { at } else { corner }
    }

    /// What our own buttons are called that are no more than a sign.
    pub(super) fn name_of(&self, local: Local) -> Option<String> {
        match local {
            Local::Chains(Some(_)) => Some(tr!("ui-chains-house")),
            Local::Help => Some(tr!("ui-help")),
            _ => None,
        }
    }

    /// `area`: the part of the window that this is drawn in, `scale` times as large as it counts.
    pub fn asked(&self, g: &Game, area: [u32; 4], scale: f32) -> Asked {
        let mut out = Asked { player: (self.player > 0).then_some(self.player), area, ..Asked::default() };
        if let Context::Building { id } = self.context
            && let Some(b) = g.entities.building(id)
        {
            out.open = self.building_name(b.btype);
            out.house = super::rule_name(building::plain(b.btype));
        }
        // what was opened last comes first: that is what somebody asks about
        for d in self.open.iter().rev() {
            let Some(c) = self.container(d.container) else { continue };
            for k in &c.controls {
                let own = d.ctl.get(&k.id);
                if own.is_some_and(|s| s.hidden) || k.state & 0x08 != 0 || !super::can_be_pointed_at(k.kind) {
                    continue;
                }
                let custom = own.and_then(|s| s.tip.clone()).or_else(|| self.own_tip(d.container, k));
                let about = own.and_then(|s| s.about.clone());
                let name = custom.clone().unwrap_or_else(|| self.text_id(k.tooltip));
                let note = about.unwrap_or_else(|| if custom.is_some() { String::new() } else { self.text_id(k.tooltip_extra) });
                let at = [f32::from(c.x) + f32::from(k.x), f32::from(c.y) + f32::from(k.y), f32::from(k.width), f32::from(k.height)];
                out.see(at, scale, &name, &note);
            }
        }
        for e in self.extras.iter().filter(|e| e.clickable()) {
            let name = e.local.and_then(|l| self.name_of(l)).unwrap_or_else(|| e.text.clone());
            out.see(e.rect, scale, &name, "");
        }
        out.goal.extend(self.script.briefing.clone());
        if !self.script.goal.is_empty() {
            out.goal.push((String::new(), self.script.goal.join("\n")));
        }
        out.log = self.script.messages.iter().map(|m| (None, m.text.clone())).collect();
        out
    }
}
