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
    /// What at a cell the selected would get into: an own manakopter (only soldiers and shamans), else a ferry that
    /// takes them.
    pub(super) fn boat_at(&self, kind: SelKind, ids: &[Id], to: Pos) -> Option<Id> {
        let g = self.session.game();
        let player = self.player;
        if kind == SelKind::Units {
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

    /// The selected ferries sail to the shore at a place and let everybody out there ([`Command::UnloadAt`]).
    /// False: none of them can.
    pub(super) fn unload_there(&mut self, to: Pos) -> bool {
        let g = self.session.game();
        let (player, ids) = (self.player, self.mil.selected.clone());
        if !ids.iter().any(|&id| g.ferry_load(id) > 0 && g.landing_for(id, to, &[]).is_some()) {
            return false;
        }
        self.player_command(Command::UnloadAt { player, ids, to });
        self.audio.gui_sound(3);
        true
    }

    /// Somebody is aboard one of the selected ferries.
    pub(super) fn carries_people(&self) -> bool {
        self.mil.selected.iter().any(|&id| self.session.game().ferry_load(id) > 0)
    }

    /// The sign at the one the pointer is on, or the ring of orders of a finger or a controller.
    pub(super) fn draw_ride(&mut self, gpu: &Gpu) {
        let choosing = self.ui.in_mode() || self.ui.selected_building.is_some();
        if self.mil.selected.is_empty() || choosing || self.bare || !self.game().tweaks.seats_count || self.viewer() != Some(self.player) {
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
        let Some(ride) = boat.and_then(|boat| g.ride(player, boat, ids)) else { return };
        self.ui.draw_ride((&gpu.device, &gpu.queue), &mut self.sprites, &mut self.sets, &mut self.ui_batch, g, &ride, at, top);
    }
}
