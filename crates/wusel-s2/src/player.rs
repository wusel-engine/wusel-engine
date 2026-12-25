// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What belongs to a player: his objects, his stock, his settings.

use crate::State;
use crate::arena::ObjId;
use crate::data::{
    BUILDINGS, BuildingType, DISTRIBUTION, GOODS, Good, JOBS, Job, MILITARY_DEFAULT, MILITARY_SCALE, Nation, RANKS,
    TOOLS, TOOLS_DEFAULT, TRANSPORT_GROUP,
};
use crate::first::{self, First};
use crate::first_charts::Charts;
use crate::geometry::Pt;
use crate::notes::Note;
use crate::pacts::Pacts;
use crate::settings::{Control, PlayerSetup};
use crate::statistics::{Stat, Statistics};
use crate::table::Table;
use serde::{Deserialize, Serialize};

/// Goods and people, of a warehouse or of a whole player.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stock {
    /// All shields count as roman ones.
    pub goods: Table<u32, GOODS>,
    pub people: Table<u32, JOBS>,
    /// How many of the soldiers wear armour, by rank.
    pub armored: [u32; RANKS],
}

impl Stock {
    pub fn change_goods(&mut self, good: Good, change: i32) {
        let entry = &mut self.goods[good.counted()];
        debug_assert!(entry.checked_add_signed(change).is_some(), "{good:?} below zero");
        *entry = entry.saturating_add_signed(change);
    }

    pub fn change_people(&mut self, job: Job, change: i32) {
        let entry = &mut self.people[job];
        debug_assert!(entry.checked_add_signed(change).is_some(), "{job:?} below zero");
        *entry = entry.saturating_add_signed(change);
    }
}

/// Where a good goes.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Distribution {
    /// 0 to 10 per kind of building. The headquarters stands for building sites.
    pub percent: Table<u8, BUILDINGS>,
    /// Kinds of buildings that get the good at all.
    pub(crate) clients: Vec<BuildingType>,
    /// Each kind as often as its percentage says; the next one in turn is preferred.
    pub(crate) goals: Vec<BuildingType>,
    pub(crate) turn: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct JobWanted {
    pub job: Job,
    /// The building (or flag) that waits for somebody.
    pub place: ObjId,
}

/// All lists are in the order in which the things were created.
#[derive(Clone, Serialize, Deserialize)]
pub struct Player {
    pub control: Control,
    pub nation: Nation,
    pub team: Option<u8>,
    /// He runs his town like in the first game.
    pub first: Option<First>,
    pub defeated: bool,
    pub hq: Option<Pt>,
    /// Boards and stones are kept for woodcutters and sawmills.
    pub emergency: bool,

    pub sites: Vec<ObjId>,
    /// Buildings that are neither warehouses nor military, by type.
    pub usual: Table<Vec<ObjId>, BUILDINGS>,
    pub military: Vec<ObjId>,
    /// Headquarters, storehouses and harbours.
    pub warehouses: Vec<ObjId>,
    pub harbors: Vec<ObjId>,
    /// Without the short pieces in front of the doors.
    pub roads: Vec<ObjId>,
    pub wares: Vec<ObjId>,
    pub jobs_wanted: Vec<JobWanted>,
    /// Geologists and scouts at a flag, or on their way there.
    pub flag_workers: Vec<ObjId>,
    pub ships: Vec<ObjId>,
    /// Where ships have seen land of enemies, so that it is reported once.
    pub(crate) enemies_seen: Vec<Pt>,

    /// Everything he has, on the way and at work included.
    pub stock: Stock,
    pub statistics: Statistics,
    pub charts: Charts,

    pub distribution: Table<Distribution, GOODS>,
    pub custom_build_order: bool,
    pub build_order: Vec<BuildingType>,
    /// Goods with a smaller number are carried first.
    pub transport: Table<u8, GOODS>,
    /// Recruiting, defence, defenders, attackers, and occupation from inland to the border.
    pub military_settings: [u8; MILITARY_SCALE.len()],
    /// Defenders sent or not, drawn at random and used up from the end.
    pub(crate) defenders: Vec<bool>,
    /// Priority per tool, 0 to 10.
    pub tools: [u8; TOOLS],
    /// Single tools ordered on top of that.
    pub tools_ordered: [u8; TOOLS],
    /// Kinds of buildings a map script has forbidden.
    pub forbidden: Vec<BuildingType>,
    /// A script says so: nobody becomes a soldier.
    pub no_recruits: bool,
    /// The match says so (its cheats), again after every loading: nothing is forbidden.
    #[serde(skip)]
    pub all_buildings: bool,
    pub(crate) pacts: Pacts,
}

impl Player {
    /// The kinds of building sites, the most urgent first, before somebody changes it.
    pub fn usual_build_order() -> Vec<BuildingType> {
        let is_built = |b: &BuildingType| !matches!(b, BuildingType::Headquarters | BuildingType::Unused);
        BuildingType::ALL.into_iter().filter(is_built).collect()
    }

    pub(crate) fn new(setup: &PlayerSetup) -> Self {
        let mut distribution = Table::<Distribution, GOODS>::default();
        for (good, clients) in [
            (Good::Flour, &[BuildingType::Bakery][..]),
            (Good::Gold, &[BuildingType::Mint]),
            (Good::IronOre, &[BuildingType::IronSmelter]),
            (Good::Stones, &[BuildingType::Headquarters, BuildingType::Catapult]),
            (Good::Grapes, &[BuildingType::Winery]),
            (Good::Wine, &[BuildingType::Temple]),
            (Good::Skins, &[BuildingType::Tannery]),
            (Good::Leather, &[BuildingType::LeatherWorks]),
        ] {
            distribution[good].clients = clients.to_vec();
        }
        let is_first = setup.first.is_some();
        let shares = if is_first { &first::DISTRIBUTION[..] } else { &DISTRIBUTION };
        for &(good, building, percent) in shares {
            distribution[good].percent[building] = percent;
        }
        let mut player = Self {
            control: setup.control,
            nation: setup.nation,
            team: setup.team,
            first: setup.first.map(First::new),
            defeated: false,
            hq: None,
            emergency: false,
            sites: Vec::new(),
            usual: Table::default(),
            military: Vec::new(),
            warehouses: Vec::new(),
            harbors: Vec::new(),
            roads: Vec::new(),
            wares: Vec::new(),
            jobs_wanted: Vec::new(),
            flag_workers: Vec::new(),
            ships: Vec::new(),
            enemies_seen: Vec::new(),
            stock: Stock::default(),
            statistics: Statistics::default(),
            charts: Charts::default(),
            distribution,
            custom_build_order: false,
            build_order: Self::usual_build_order(),
            transport: if is_first { first::places(&first::TRANSPORT_ORDER) } else { Table(TRANSPORT_GROUP) },
            military_settings: if is_first { first::MILITARY_DEFAULT } else { MILITARY_DEFAULT },
            defenders: Vec::new(),
            tools: if is_first { first::TOOLS_DEFAULT } else { TOOLS_DEFAULT },
            tools_ordered: [0; TOOLS],
            forbidden: Vec::new(),
            no_recruits: false,
            all_buildings: false,
            pacts: Vec::new(),
        };
        player.update_distribution();
        player
    }

    pub fn is_allowed(&self, typ: BuildingType) -> bool {
        self.all_buildings || !self.forbidden.contains(&typ)
    }

    pub fn is_used(&self) -> bool {
        self.control != Control::Nobody
    }

    pub(crate) fn change_goods(&mut self, good: Good, change: i32) {
        self.stock.change_goods(good, change);
    }

    pub(crate) fn change_people(&mut self, job: Job, change: i32) {
        self.stock.change_people(job, change);
    }

    /// Works out the lists after the percentages have changed.
    pub(crate) fn update_distribution(&mut self) {
        let mut last = None;
        for (good, _, _) in DISTRIBUTION {
            if last == Some(good) {
                continue;
            }
            last = Some(good);
            let entry = &mut self.distribution[good];
            let wanted = |b: &BuildingType| entry.percent[*b] > 0;
            entry.clients = BuildingType::ALL.into_iter().filter(wanted).collect();
            let turns = |&b: &BuildingType| std::iter::repeat_n(b, usize::from(entry.percent[b]));
            entry.goals = entry.clients.iter().flat_map(turns).collect();
            entry.turn = 0;
        }
    }
}

impl State {
    pub(crate) fn player(&self, player: u8) -> &Player {
        &self.players[usize::from(player)]
    }

    pub(crate) fn player_mut(&mut self, player: u8) -> &mut Player {
        &mut self.players[usize::from(player)]
    }

    pub fn transport_priority(&self, player: u8, good: Good) -> u8 {
        self.player(player).transport[good]
    }

    // The register of buildings

    pub(crate) fn register_site(&mut self, id: ObjId) {
        let player = self.node(id).player;
        self.player_mut(player).sites.push(id);
    }

    pub(crate) fn unregister_site(&mut self, id: ObjId) {
        let player = self.node(id).player;
        self.player_mut(player).sites.retain(|&s| s != id);
    }

    /// Enters a finished building and asks for its worker.
    pub(crate) fn register_building(&mut self, id: ObjId) {
        let (typ, player, pos) = (self.building(id).typ, self.node(id).player, self.pos(id));
        let own = self.player_mut(player);
        if typ.is_military() {
            own.military.push(id);
        } else if typ.is_warehouse() {
            own.warehouses.push(id);
        } else {
            own.usual[typ].push(id);
        }
        if typ == BuildingType::HarborBuilding {
            own.harbors.push(id);
        }
        if typ == BuildingType::Headquarters && own.hq.is_none() {
            own.hq = Some(pos);
        }
        self.change_stat(player, Stat::Buildings, 1);
        if let Some(job) = typ.info().job
            && !job.is_soldier()
        {
            self.want_worker(player, job, id);
        }
        if typ == BuildingType::HarborBuilding {
            self.harbor_built(id);
        } else if typ.is_military() && self.building(id).never_occupied() {
            self.look_for_enemies(id);
        }
    }

    /// Takes a building off the lists; `player` because it may have been captured.
    pub(crate) fn unregister_building(&mut self, id: ObjId, player: u8) {
        let (typ, pos) = (self.building(id).typ, self.pos(id));
        let own = self.player_mut(player);
        for list in [&mut own.military, &mut own.warehouses, &mut own.harbors, &mut own.usual[typ]] {
            list.retain(|&b| b != id);
        }
        self.change_stat(player, Stat::Buildings, -1);
        if typ == BuildingType::HarborBuilding {
            self.harbor_gone(id);
        } else if typ == BuildingType::Headquarters && self.player(player).hq == Some(pos) {
            let other = self
                .player(player)
                .warehouses
                .iter()
                .find(|&&w| self.building(w).typ == BuildingType::Headquarters)
                .map(|&w| self.pos(w));
            self.player_mut(player).hq = other;
        }
        if typ.is_warehouse() || typ.is_military() {
            self.test_defeat(player);
        }
    }

    /// A player without warehouses and military buildings is out.
    fn test_defeat(&mut self, player: u8) {
        let own = self.player(player);
        if !self.script_decides && !self.is_guest(player) && own.military.is_empty() && own.warehouses.is_empty() {
            self.defeat(player);
        }
    }

    pub(crate) fn defeat(&mut self, player: u8) {
        if !std::mem::replace(&mut self.player_mut(player).defeated, true) {
            self.note(Note::Defeated { player });
        }
    }

    /// Finished buildings and sites of a type.
    pub fn count_buildings(&self, player: u8, typ: BuildingType) -> (usize, usize) {
        let own = self.player(player);
        let of_type = |list: &[ObjId]| list.iter().filter(|&&b| self.building(b).typ == typ).count();
        let done = own.usual[typ].len() + of_type(&own.warehouses) + of_type(&own.military);
        (done, own.sites.iter().filter(|&&s| self.site(s).typ == typ).count())
    }
}
