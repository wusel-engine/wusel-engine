// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What has happened, and what follows from it.

use super::{Awaited, Mind};
use std::collections::BTreeMap;
use wusel_ai::s2::View;
use wusel_ai::s2::worth::Worth;
use wusel_s2::ObjId;
use wusel_s2::buildings::What;
use wusel_s2::commands::Command;
use wusel_s2::data::BuildingType;
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::notes::{Message, Note};

use BuildingType as B;

/// One of its finished buildings, as it was when it looked last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Building {
    pub at: Pt,
    pub typ: BuildingType,
    /// Holds land, if it is a military one.
    pub occupied: bool,
    pub exhausted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Finished(Pt, BuildingType),
    Gone(Pt, BuildingType),
    /// The first soldier has moved into a military building, or it has been captured.
    Occupied(Pt),
    LostLand(Pt),
    /// Nothing left to dig, hew or hunt for this building.
    NothingLeft(Pt, BuildingType),
    RoadFailed(Pt),
    ShipBuilt(ObjId),
    ExpeditionWaits(ObjId),
    /// An expedition has built its harbour.
    Colony(Pt),
}

/// Events in one tick.
const AT_ONCE: usize = 10;

/// By the number of their nodes.
fn own_buildings(v: View) -> BTreeMap<usize, Building> {
    let own = v.own();
    let state = v.state();
    let look = |&id: &ObjId| {
        let b = state.building(id);
        let exhausted = matches!(&b.what, What::Usual(usual) if usual.exhausted);
        let at = state.pos(id);
        (v.size().index(at), Building { at, typ: b.typ, occupied: !b.never_occupied(), exhausted })
    };
    let usual = BuildingType::ALL.into_iter().flat_map(|typ| &own.usual[typ]);
    usual.chain(&own.military).chain(&own.warehouses).map(look).collect()
}

fn needs_fields(typ: BuildingType) -> bool {
    matches!(typ, B::Farm | B::Charburner | B::Vineyard)
}

impl Mind {
    /// Takes over what is there, at the beginning or in the middle of a match.
    pub(crate) fn sit_down(&mut self, v: View) {
        self.buildings = own_buildings(v);
        // Those where nothing is left are news.
        self.buildings.values_mut().for_each(|b| b.exhausted = false);
        let state = v.state();
        let sites = v.sites().filter(|&s| needs_fields(state.site(s).typ)).map(|s| state.pos(s));
        let farms = self.buildings.values().filter(|b| needs_fields(b.typ)).map(|b| b.at);
        for p in sites.chain(farms).collect::<Vec<_>>() {
            self.set_farmed(v, p, true);
        }
    }

    /// Goes through the notes of the match.
    pub(crate) fn hear<'a>(&mut self, v: View, notes: impl Iterator<Item = &'a Note>) {
        for note in notes {
            match note {
                Note::Message { player, message: Message::LostLand, at: Some(at) } if *player == self.me => {
                    self.events.push_back(Event::LostLand(*at));
                }
                Note::RoadFailed { player, at, .. } if *player == self.me => {
                    self.underway.retain(|u| !(u.at == *at && matches!(u.what, Awaited::Road(_))));
                    self.events.push_back(Event::RoadFailed(*at));
                }
                Note::NothingToDo { building, .. } => {
                    let own = v.state().obj(*building).and_then(|o| o.node()).is_some_and(|n| n.player == self.me);
                    if own {
                        let event = Event::NothingLeft(v.state().pos(*building), v.state().building_type(*building));
                        if !self.events.contains(&event) {
                            self.events.push_back(event);
                        }
                    }
                }
                Note::ShipBuilt { player, ship } if *player == self.me => {
                    self.events.push_back(Event::ShipBuilt(*ship));
                }
                Note::ExpeditionWaits { player, ship } if *player == self.me => {
                    self.events.push_back(Event::ExpeditionWaits(*ship));
                }
                Note::ColonyFounded { player, at } if *player == self.me => {
                    self.events.push_back(Event::Colony(*at));
                }
                _ => {}
            }
        }
    }

    /// Finds out what has been finished, occupied, used up or lost.
    pub(crate) fn compare_buildings(&mut self, v: View) {
        let now = own_buildings(v);
        self.budget.spend(now.len());
        for (i, &b) in &now {
            let p = b.at;
            let before = self.buildings.get(i).filter(|old| old.typ == b.typ);
            if before.is_none() {
                self.events.push_back(Event::Finished(p, b.typ));
            }
            if b.typ.is_military() && b.occupied && before.is_none_or(|old| !old.occupied) {
                self.events.push_back(Event::Occupied(p));
            }
            if b.exhausted && before.is_none_or(|old| !old.exhausted) {
                self.events.push_back(Event::NothingLeft(p, b.typ));
            }
        }
        for (i, &b) in &self.buildings {
            if now.get(i).is_none_or(|new| new.typ != b.typ) {
                self.events.push_back(Event::Gone(b.at, b.typ));
            }
        }
        self.buildings = now;
    }

    pub(crate) fn handle_events(&mut self, v: View) {
        for _ in 0..AT_ONCE {
            if !self.budget.is_left() {
                return;
            }
            let Some(event) = self.events.pop_front() else { return };
            match event {
                Event::Finished(p, B::Woodcutter) => self.want(B::Sawmill, p),
                Event::Finished(p, typ) => self.finished(v, p, typ),
                Event::Gone(p, typ) => self.gone(v, p, typ),
                Event::Occupied(p) => self.occupied(v, p),
                Event::LostLand(p) => self.remove_all_unused(v, p),
                Event::NothingLeft(p, typ) => self.nothing_left(v, p, typ),
                Event::RoadFailed(p) => self.road_failed(v, p),
                Event::ShipBuilt(ship) => self.ship_built(v, ship),
                Event::ExpeditionWaits(ship) => self.guide_expedition(v, ship),
                Event::Colony(p) => self.want_connection(v.size().neighbour(p, Dir::SE)),
            }
        }
    }

    fn finished(&mut self, v: View, p: Pt, typ: BuildingType) {
        match typ {
            B::HarborBuilding => {
                self.update_reach(v, p, 8);
                // A colony needs its roads joined to the new harbour.
                self.remove_all_unused(v, p);
                self.harbor_finished(v, p);
            }
            B::Shipyard => self.order(Command::ShipyardMode { at: p, ships: true }),
            _ => {}
        }
    }

    fn gone(&mut self, v: View, p: Pt, typ: BuildingType) {
        match typ {
            typ if needs_fields(typ) => self.set_farmed(v, p, false),
            typ if typ.is_military() => self.remove_all_unused(v, p),
            B::HarborBuilding => {
                // Everything else around the place goes, so that there is room for a new one.
                for q in v.size().around(p, 2) {
                    if v.own_building(q).is_some() && !self.is_going(q) {
                        self.order(Command::DestroyBuilding { at: q });
                        self.wait_for(v, q, Awaited::Gone);
                    }
                }
            }
            _ => {}
        }
    }

    /// New land: what can be done with it?
    fn occupied(&mut self, v: View, p: Pt) {
        self.remove_all_unused(v, p);
        self.update_wanted(v);
        let Some(id) = v.state().building_at(p).filter(|_| v.own_building(p).is_some_and(|b| b.is_military())) else {
            return;
        };
        self.allow_coins(v, id);
        self.want(B::HarborBuilding, p);
        if self.is_good_for_ships(v, p) {
            self.want(B::Shipyard, p);
        }
        if v.soldiers_in_stock() > 0 {
            self.want_military(v, p);
        }
        let state = v.state();
        let near = |id: ObjId| v.distance(state.pos(id), p) < 20;
        if !v.warehouses().any(near) && !v.sites().any(|s| state.site(s).typ.is_warehouse() && near(s)) {
            self.want(B::Storehouse, p);
        }
        let gatherers = [
            B::Woodcutter, B::Quarry, B::GoldMine, B::CoalMine, B::IronMine, B::GraniteMine, B::Fishery, B::Farm,
            B::Hunter, B::Forester,
        ];
        for typ in gatherers {
            if self.is_wanted(v, typ) {
                self.want(typ, p);
            }
        }
    }

    /// The building goes, and something else may come.
    fn nothing_left(&mut self, v: View, p: Pt, typ: BuildingType) {
        if v.own_building(p) != Some(typ) || self.is_going(p) || (typ == B::Woodcutter && self.is_foresters_help(v, p)) {
            return;
        }
        self.learn_exhausted(v, p, typ);
        self.tear_down(v, p);
        self.update_reach(v, p, 11);
        // Perhaps something is behind what was in the way.
        self.want_military(v, p);
        if typ != B::Hunter {
            self.want(typ, p);
        }
        // Farms are always good.
        self.want(B::Farm, p);
    }

    /// Tears down a building and the roads that only it needs.
    pub(crate) fn tear_down(&mut self, v: View, p: Pt) {
        self.order(Command::DestroyBuilding { at: p });
        self.wait_for(v, p, Awaited::Gone);
        if let Some(flag) = v.own_flag(v.size().neighbour(p, Dir::SE)) {
            self.remove_unused(v, flag, Some(Dir::NW), true);
        }
    }

    /// Each forester keeps its two nearest woodcutters, even if they sometimes have nothing
    /// to do.
    fn is_foresters_help(&self, v: View, woodcutter: Pt) -> bool {
        let near = Worth::Wood.radius();
        let places = |typ| v.workplaces(typ).iter().map(|&id| v.state().pos(id));
        places(B::Forester).filter(|&f| v.distance(f, woodcutter) <= near).any(|forester| {
            let far = v.distance(forester, woodcutter);
            let better = |&w: &Pt| {
                w != woodcutter && v.distance(w, woodcutter) <= near && v.distance(w, forester) <= far
            };
            places(B::Woodcutter).filter(better).count() < 2
        })
    }
}
