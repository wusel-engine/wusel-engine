// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! A ware on its way: on a flag or in somebody's hands. In buildings there
//! are only numbers.

use crate::arena::Id;
use crate::economy::Supply;
use crate::state::{Class, State, What};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingKind, WareId};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ware {
    pub kind: WareId,
    /// A flag, a worker, a dock or a ship.
    pub location: Option<Id>,
    pub economy: Option<Id>,
    pub transfer: Option<Id>,
    pub next: Option<Id>,
    /// Nobody asked for it yet, so it is on offer.
    supply: bool,
}

impl State {
    pub(crate) fn create_ware(&mut self, kind: WareId) -> Id {
        self.add(0, What::Ware(Ware { kind, location: None, economy: None, transfer: None, next: None, supply: false }))
    }

    pub(crate) fn clean_ware(&mut self, id: Id) {
        if let Some(flag) = self.ware(id).location.filter(|l| self.as_flag(*l).is_some()) {
            self.flag_remove_ware(flag, id);
        }
        self.offer(id, false);
        self.ware_stop(id);
        self.set_ware_location(id, None);
    }

    fn offer(&mut self, id: Id, on: bool) {
        if self.ware(id).supply == on {
            return;
        }
        self.ware_mut(id).supply = on;
        if let Some(e) = self.ware(id).economy {
            if on { self.add_supply(e, Supply::Ware(id)) } else { self.remove_supply(e, Supply::Ware(id)) }
        }
    }

    pub(crate) fn set_ware_economy(&mut self, id: Id, economy: Option<Id>) {
        let (old, kind, supply) = (self.ware(id).economy, self.ware(id).kind, self.ware(id).supply);
        if old == economy {
            return;
        }
        if let Some(e) = old {
            self.economy_remove(e, kind.index(), 1);
            if supply {
                self.remove_supply(e, Supply::Ware(id));
            }
        }
        self.ware_mut(id).economy = economy;
        if let Some(e) = economy {
            if supply {
                self.add_supply(e, Supply::Ware(id));
            }
            self.economy_add(e, kind.index(), 1, None);
        }
    }

    pub(crate) fn set_ware_location(&mut self, id: Id, location: Option<Id>) {
        if self.ware(id).location == location {
            return;
        }
        self.ware_mut(id).location = location;
        let economy = location.and_then(|l| match self.as_worker(l) {
            Some(w) => w.economies[Class::Wares as usize],
            None => self.economy_of(l, Class::Wares),
        });
        self.set_ware_economy(id, economy);
    }

    /// Something changed: where does it go now?
    pub(crate) fn update_ware(&mut self, id: Id) {
        let Some(w) = self.as_ware(id) else { return };
        let (transfer, location) = (w.transfer, w.location);
        if w.economy.is_none() {
            return self.ware_stop(id);
        }
        let Some(location) = location else { return };
        let asked = transfer.is_some_and(|t| self.transfers.get(t).is_some_and(|t| t.request.is_some()));
        self.offer(id, !asked);
        let Some(transfer) = transfer else { return };
        if self.as_dock(location).is_some() {
            let next = self.next_step(transfer, location);
            self.ware_mut(id).next = next.ok().flatten();
            if matches!(next, Ok(Some(_))) {
                return self.update_load(location, id);
            }
            self.ware_mut(id).transfer = None;
            self.transfer_failed(transfer);
            return self.update_ware(id);
        }
        if self.as_flag(location).is_none() {
            return;
        }
        let next = self.next_step(transfer, location);
        self.ware_mut(id).next = next.ok().flatten();
        match next {
            Ok(Some(to)) => {
                let call = match self.as_building(to) {
                    Some(b) if b.flag != location => b.flag,
                    _ => to,
                };
                self.call_carrier(location, id, Some(call));
            }
            Ok(None) => {
                self.call_carrier(location, id, None);
                self.ware_mut(id).transfer = None;
                self.transfer_finished(transfer);
            }
            Err(()) => {
                self.call_carrier(location, id, None);
                self.ware_mut(id).transfer = None;
                self.transfer_failed(transfer);
                self.ware_stop(id);
                self.update_ware(id);
            }
        }
    }

    /// A worker brought it into a building.
    pub(crate) fn ware_enters(&mut self, id: Id, building: Id) {
        let kind = self.ware(id).kind;
        let Some(transfer) = self.ware(id).transfer else {
            self.receive_ware(building, kind);
            return self.remove(id);
        };
        if self.transfers.get(transfer).is_some_and(|t| t.destination == building) {
            let w = self.ware_mut(id);
            (w.transfer, w.next) = (None, None);
            return self.transfer_finished(transfer);
        }
        let warehouse = matches!(self.data.buildings[self.building(building).kind.index()].kind, BuildingKind::Warehouse(_));
        let next = self.next_step(transfer, building);
        self.ware_mut(id).next = next.ok().flatten();
        if let Ok(Some(dock)) = next
            && self.as_dock(dock).is_some()
        {
            return self.dock_gets(dock, id);
        }
        if next.is_ok() && warehouse {
            self.launch(building, id);
            return;
        }
        let w = self.ware_mut(id);
        (w.transfer, w.next) = (None, None);
        self.transfer_failed(transfer);
        self.ware_stop(id);
        if warehouse {
            self.receive_ware(building, kind);
            self.remove(id);
        } else {
            self.update_ware(id);
        }
    }

    pub(crate) fn ware_transfer(&mut self, id: Id, transfer: Id) {
        self.ware_stop(id);
        self.ware_mut(id).transfer = Some(transfer);
        self.offer(id, false);
        self.act_in(id, 1);
    }

    pub(crate) fn ware_transfer_cancelled(&mut self, id: Id) {
        if let Some(What::Ware(w)) = self.things.get_mut(id).map(|t| &mut t.what) {
            (w.transfer, w.next) = (None, None);
            self.update_ware(id);
        }
    }

    pub(crate) fn ware_stop(&mut self, id: Id) {
        if let Some(t) = self.ware_mut(id).transfer.take() {
            self.ware_mut(id).next = None;
            self.transfer_failed(t);
        }
    }

    /// The next stop, for who carries it.
    pub(crate) fn ware_next(&self, id: Id) -> Option<Id> {
        let w = self.ware(id);
        w.transfer.and(w.next).filter(|n| self.things.get(*n).is_some())
    }
}
