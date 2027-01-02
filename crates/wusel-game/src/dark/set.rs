//! The buildings of the Dark Tribe somebody plays ([`super::full`], and
//! [`super::play`] before it): the one table with their ground plans, pictures,
//! prices and garrisons. A picture of its own replaces `look`, nothing else.
//!
//! The game's files give the tribe four buildings (49, 50, 51, 80). These are
//! what it has now ([`SEATS`], the farm and the hall). In the matches from
//! before it had towers like everybody else, with the ids of the other tribes'
//! towers, so land, garrisons, capturing and losing worked the same for all
//! ([`HOUSES`]); [`extend`] adds them to a copy of the rules.

use super::bt as campaign;
use crate::grid::DIRS;
use crate::ids::house;
use crate::military::{DARK_TRIBE, bt};
use crate::rules::Rules;
use std::collections::BTreeSet;
use std::sync::Arc;
use wusel_formats::gamedata::{BuildingInfo, Mask, SoldierSpot};

pub const TOWER: u16 = bt::SMALL_TOWER;
pub const FORTRESS: u16 = bt::BIG_TOWER;
pub const TEMPLE: u16 = bt::CASTLE;
pub const FARM: u16 = campaign::MUSHROOM_FARM;
pub const HALL: u16 = campaign::KOPTER_HALL;
/// Slave camp (the number of the medium residence).
pub const CAMP: u16 = 41;

/// A building's picture: tribe, building and what it is coloured with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub tribe: u8,
    pub btype: u16,
    pub tint: [u8; 3],
}

pub struct House {
    pub id: u16,
    /// Tribe and building whose ground, door and flag it has.
    pub plan: (u8, u16),
    /// ... less a cell all around ([`trim`]).
    pub trim: bool,
    pub look: Look,
    /// Price in mana.
    pub mana: u32,
    /// Ticks it takes to rise when nobody helps.
    pub rise: u32,
    /// Stands on dark land only.
    pub on_dark: bool,
    /// The land around it turns dark by itself up to this distance.
    pub spreads: usize,
    /// Towers: hit points, and where the soldiers stand (pixels from the
    /// hotspot, direction, `true`: a bowman above).
    pub hitpoints: i32,
    pub garrison: &'static [(i32, i32, i32, bool)],
    /// Towers: pixels from the hotspot to the standard.
    pub standard: (i32, i32),
}

const PLAIN: [u8; 3] = [255; 3];
/// Borrowed stone, darkened to the slate and violet of the tribe's own houses.
const SLATE: [u8; 3] = [132, 116, 150];

const fn own(btype: u16) -> Look {
    Look { tribe: DARK_TRIBE, btype, tint: PLAIN }
}

const fn borrowed(tribe: u8, btype: u16) -> Look {
    Look { tribe, btype, tint: SLATE }
}

const MAYA: u8 = 2;

/// In the order of the building menu.
pub const HOUSES: [House; 6] = [
    House {
        id: FARM,
        plan: (DARK_TRIBE, campaign::MUSHROOM_FARM),
        trim: false,
        look: own(campaign::MUSHROOM_FARM),
        mana: 25,
        rise: 14 * 20,
        on_dark: true,
        spreads: 6,
        hitpoints: 0,
        garrison: &[],
        standard: (0, 0),
    },
    House {
        id: CAMP,
        plan: (MAYA, 41),
        trim: false,
        look: borrowed(MAYA, 41),
        mana: 35,
        rise: 14 * 25,
        on_dark: true,
        spreads: 0,
        hitpoints: 0,
        garrison: &[],
        standard: (0, 0),
    },
    House {
        id: TOWER,
        plan: (MAYA, bt::SMALL_TOWER),
        trim: false,
        look: borrowed(MAYA, bt::SMALL_TOWER),
        mana: 30,
        rise: 14 * 25,
        on_dark: false,
        spreads: 13,
        hitpoints: 300,
        garrison: &[(13, -58, 1, true), (-21, -67, 2, true), (-25, 27, 2, false)],
        standard: (-4, -99),
    },
    House {
        id: FORTRESS,
        plan: (DARK_TRIBE, campaign::FORTRESS),
        trim: true,
        look: own(campaign::FORTRESS),
        mana: 90,
        rise: 14 * 60,
        on_dark: false,
        spreads: 18,
        hitpoints: 500,
        garrison: &[
            (162, -142, 1, true),
            (-8, -40, 2, true),
            (32, -176, 2, true),
            (-24, 44, 2, false),
            (-48, 28, 2, false),
            (170, -74, 1, false),
        ],
        standard: (40, -250),
    },
    House {
        id: TEMPLE,
        plan: (DARK_TRIBE, campaign::DARK_TEMPLE),
        trim: true,
        look: own(campaign::DARK_TEMPLE),
        mana: 150,
        rise: 14 * 90,
        on_dark: false,
        spreads: 22,
        hitpoints: 700,
        garrison: &[
            (-10, 46, 2, true),
            (48, 54, 1, true),
            (100, 16, 1, true),
            (-84, -44, 2, false),
            (94, -60, 1, false),
            (112, -30, 1, false),
        ],
        standard: (0, -170),
    },
    House {
        id: HALL,
        plan: (DARK_TRIBE, campaign::KOPTER_HALL),
        trim: true,
        look: own(campaign::KOPTER_HALL),
        mana: 100,
        rise: 14 * 60,
        on_dark: true,
        spreads: 6,
        hitpoints: 0,
        garrison: &[],
        standard: (0, 0),
    },
];

/// The houses only the tribe of `full.rs` has, temple and fortress with the numbers they have in the
/// campaigns. Everybody begins with a temple, and nobody builds one. Their prices are in
/// [`crate::numbers::DarkNumbers`], as those of its farm and hall.
pub const SEATS: [House; 2] = [
    House {
        id: campaign::FORTRESS,
        plan: (DARK_TRIBE, campaign::FORTRESS),
        trim: true,
        look: own(campaign::FORTRESS),
        mana: 150,
        rise: 14 * 60,
        on_dark: true,
        spreads: 0,
        hitpoints: 0,
        garrison: &[],
        standard: (0, 0),
    },
    House {
        id: campaign::DARK_TEMPLE,
        plan: (DARK_TRIBE, campaign::DARK_TEMPLE),
        trim: true,
        look: own(campaign::DARK_TEMPLE),
        mana: 0,
        rise: 14 * 90,
        on_dark: false,
        spreads: 0,
        hitpoints: 0,
        garrison: &[],
        standard: (0, 0),
    },
];

/// What a player of `full.rs` builds, in the order of the menu.
pub const FULL_MENU: [u16; 3] = [FARM, HALL, campaign::FORTRESS];

pub fn house(btype: u16) -> Option<&'static House> {
    HOUSES.iter().chain(&SEATS).find(|h| h.id == btype)
}

/// Somebody who plays the tribe can have it, with the rules of `full.rs` or with those before.
pub fn is_theirs(btype: u16, full: bool) -> bool {
    if full { FULL_MENU.contains(&btype) || btype == campaign::DARK_TEMPLE } else { HOUSES.iter().any(|h| h.id == btype) }
}

/// What a building looks like: tribe, building, colour. Everybody's own, but
/// for those of the table above and the tribes of our own ([`crate::folk`]).
pub fn look(tribe: u8, btype: u16) -> Look {
    match house(btype) {
        Some(h) if tribe == DARK_TRIBE => h.look,
        _ => {
            let (tribe, btype) = crate::folk::plan(tribe, btype);
            Look { tribe, btype, tint: PLAIN }
        }
    }
}

/// The big houses of the campaigns stand on half as much ground again as a
/// castle, for which the start of many a map has no room. A cell less on
/// every side makes them as big as one; their pictures still fit.
fn trim(info: &mut BuildingInfo) {
    let hot = info.hotspot;
    let cells = |m: &Mask| m.cells(hot).collect::<BTreeSet<_>>();
    let around = |c: (i32, i32)| DIRS.iter().map(move |d| (c.0 + d.0, c.1 + d.1));
    let mask = |cells: &BTreeSet<(i32, i32)>| {
        let mut rows = Vec::new();
        for &(x, y) in cells {
            let (row, bit) = ((y + hot.1).max(0) as usize, x + hot.0);
            rows.resize(rows.len().max(row + 1), 0u32);
            rows[row] |= 0x8000_0000u32.checked_shr(bit as u32).unwrap_or(0);
        }
        Mask(rows)
    };
    let old = cells(&info.block);
    let walls: BTreeSet<_> = old.iter().copied().filter(|&c| around(c).all(|n| old.contains(&n))).collect();
    // the way to the door stays
    let mut repelling = cells(&info.repelling);
    repelling.retain(|c| !old.contains(c) || walls.contains(c));
    let mut foot: BTreeSet<_> = walls.iter().copied().flat_map(around).collect();
    foot.extend(walls.iter().chain(&repelling));
    foot.insert(info.door);
    info.footprint = mask(&foot);
    info.repelling = mask(&repelling);
    info.dig = mask(&walls);
    info.block = mask(&walls);
}

/// The rules with the buildings of the table, for a match in which somebody
/// plays the tribe (`full`: with the rules of `full.rs`).
pub(crate) fn extend(rules: Arc<Rules>, full: bool) -> Arc<Rules> {
    let dark = usize::from(DARK_TRIBE);
    if rules.dark_houses || rules.data.buildings.get(dark).is_none_or(|b| b.contains_key(&i32::from(TEMPLE))) {
        return rules;
    }
    let mut r = Rules::clone(&rules);
    r.dark_houses = true;
    for h in HOUSES.iter().chain(&SEATS).filter(|h| is_theirs(h.id, full)) {
        let plan = &rules.data.buildings[usize::from(h.plan.0)];
        let Some(mut info) = plan.get(&i32::from(h.plan.1)).cloned() else {
            log::warn!("no ground plan for the Dark Tribe's building {}", h.id);
            continue;
        };
        info.id = h.id.into();
        if h.trim {
            trim(&mut info);
        }
        (info.boards, info.stone, info.gold) = (0, 0, 0);
        if !h.garrison.is_empty() {
            info.house_kind = if h.id == TEMPLE { house::CASTLE } else { house::MILITARY };
            info.hitpoints = h.hitpoints;
            info.inhabitant = 0;
            info.miniflag = h.standard;
            info.soldiers = h
                .garrison
                .iter()
                .map(|&(x, y, direction, top)| SoldierSpot { offset: (x, y), direction, top })
                .collect();
        }
        if h.id == CAMP {
            info.house_kind = house::RESIDENCE;
            info.dummy = super::play::CAMP_SLAVES;
        }
        r.data.buildings[dark].insert(h.id.into(), info);
    }
    Arc::new(r)
}
