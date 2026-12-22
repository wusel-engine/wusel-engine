// SPDX-License-Identifier: GPL-3.0-or-later

//! The names of all units, known before any of them is read: they refer to
//! each other in circles.

use crate::model::{
    AttributeId, BuildingId, CritterId, ImmovableId, Item, ResourceId, ShipId, TerrainId, WareId,
    WorkerId,
};

/// Each list is sorted; the positions are the ids.
#[derive(Debug, Default)]
pub struct Names {
    pub wares: Vec<String>,
    pub workers: Vec<String>,
    pub buildings: Vec<String>,
    pub immovables: Vec<String>,
    pub ships: Vec<String>,
    pub critters: Vec<String>,
    pub terrains: Vec<String>,
    pub resources: Vec<String>,
    pub attributes: Vec<String>,
}

fn find(list: &[String], name: &str) -> Option<u16> {
    let at = list.binary_search_by(|n| n.as_str().cmp(name)).ok()?;
    Some(at as u16)
}

impl Names {
    pub fn ware(&self, name: &str) -> Option<WareId> {
        find(&self.wares, name).map(WareId)
    }

    pub fn worker(&self, name: &str) -> Option<WorkerId> {
        find(&self.workers, name).map(WorkerId)
    }

    pub fn building(&self, name: &str) -> Option<BuildingId> {
        find(&self.buildings, name).map(BuildingId)
    }

    pub fn immovable(&self, name: &str) -> Option<ImmovableId> {
        find(&self.immovables, name).map(ImmovableId)
    }

    pub fn ship(&self, name: &str) -> Option<ShipId> {
        find(&self.ships, name).map(ShipId)
    }

    pub fn critter(&self, name: &str) -> Option<CritterId> {
        find(&self.critters, name).map(CritterId)
    }

    pub fn terrain(&self, name: &str) -> Option<TerrainId> {
        find(&self.terrains, name).map(TerrainId)
    }

    pub fn resource(&self, name: &str) -> Option<ResourceId> {
        find(&self.resources, name).map(ResourceId)
    }

    pub fn attribute(&self, name: &str) -> Option<AttributeId> {
        find(&self.attributes, name).map(AttributeId)
    }

    pub fn item(&self, name: &str) -> Option<Item> {
        let ware = self.ware(name).map(Item::Ware);
        ware.or_else(|| self.worker(name).map(Item::Worker))
    }
}
