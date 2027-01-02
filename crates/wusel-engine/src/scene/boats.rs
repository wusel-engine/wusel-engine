// SPDX-License-Identifier: GPL-3.0-or-later

//! Ferries and manakopters somebody selected can get into: which one an order means, and the sign
//! that tells who of them comes along (the rule `seats_count`). And where ferries let them out again.

use wusel_game::entity::{Id, Kind};
use wusel_game::game::Command;
use wusel_game::grid::Pos;
use wusel_game::vehicle::{is_ship, vt};

use super::hand::Mods;
use super::{Gpu, Scene};
use crate::mil_view::{SelKind, sel_kind, selectable_kopter};

impl Scene {
    /// What at a cell the selected would get into: an own manakopter (only soldiers and shamans, but gardeners, too, with
    /// the rules of `Tweaks::dark_full`), else a ferry that takes them.
    pub(super) fn boat_at(&self, kind: SelKind, ids: &[Id], to: Pos) -> Option<Id> {
        let g = self.session.game();
        let player = self.player;
        if kind == SelKind::Units || kind == SelKind::Specialists && g.dark_full(player) {
            let here = |k: Id| selectable_kopter(g, player, k) && g.entities.get(k).is_some_and(|e| e.pos.dist(to) <= 2);
            if let Some(kopter) = g.dark.kopters.keys().copied().find(|&k| here(k)) {
                return Some(kopter);
            }
        }
        let sails = |id: &Id| g.entities.vehicle(*id).is_some_and(|v| is_ship(v.vtype));
        if kind == SelKind::Kopter || ids.iter().any(sails) {
            return None;
        }
        self.entity_near(to, 2, |e| matches!(&e.kind, Kind::Vehicle(v) if v.vtype == vt::FERRY && v.ready()) && g.takes_aboard(e.id, player))
    }

    /// The selected ferries sail to the shore at a place, the manakopters fly there, and everybody gets out
    /// ([`Command::UnloadAt`]).
    /// False: none of them can.
    pub(super) fn unload_there(&mut self, to: Pos) -> bool {
        let g = self.session.game();
        let (player, ids) = (self.player, self.mil.selected.clone());
        let flies = |id: Id| g.dark_full(player) && !g.kopter_passengers(id).is_empty() && g.kopter_lands(id, to).is_some();
        if !ids.iter().any(|&id| flies(id) || g.ferry_load(id) > 0 && g.landing_for(id, to, &[]).is_some()) {
            return false;
        }
        self.player_command(Command::UnloadAt { player, ids, to });
        self.audio.gui_sound(3);
        true
    }

    /// Somebody is aboard one of the selected ferries or manakopters.
    pub(super) fn carries_people(&self) -> bool {
        let g = self.session.game();
        self.mil.selected.iter().any(|&id| g.ferry_load(id) > 0 || !g.kopter_passengers(id).is_empty())
    }

    /// The sign at the one the pointer is on, or the ring of orders of a finger or a controller.
    pub(super) fn draw_ride(&mut self, gpu: &Gpu) {
        let choosing = self.ui.in_mode() || self.ui.selected_building.is_some();
        // (the Dark Tribe has the sign without the rule, too)
        let counts = self.game().tweaks.seats_count || self.game().dark_full(self.player);
        if self.mil.selected.is_empty() || choosing || self.bare || !counts || self.viewer() != Some(self.player) {
            return;
        }
        let (at, top) = match self.ring_end() {
            Some((at, top)) => (at, Some(top)),
            None if self.finger || self.scrolling => return,
            None => (self.cursor, None),
        };
        let (x, y) = at;
        if self.ui.covers(x, y) || self.cell_on_map(x, y).is_some() {
            return;
        }
        let Some(to) = self.ordered_at(x, y, self.view, Mods::default()) else { return };
        let g = self.session.game();
        let (player, ids) = (self.player, &self.mil.selected);
        let kind = ids.iter().find_map(|&id| sel_kind(g, player, id));
        let boat = kind.and_then(|kind| self.boat_at(kind, ids, to));
        let boat = boat.filter(|b| g.tweaks.seats_count || g.dark.kopters.contains_key(b));
        let Some(ride) = boat.and_then(|boat| g.ride(player, boat, ids)) else { return };
        self.ui.draw_ride((&gpu.device, &gpu.queue), &mut self.sprites, &mut self.sets, &mut self.ui_batch, g, &ride, at, top);
    }
}
