// SPDX-License-Identifier: GPL-3.0-or-later

//! The same things have a type of their own in the rules and in the crates
//! that show them; this translates between the two. Both have the same numbers.

use wusel_formats_s2::{content, map};
use wusel_s2::commands::TempleMode;
use wusel_s2::{data, geometry};
use wusel_ui_s2::game as ui;
use wusel_view_s2::look;

pub fn nation(n: data::Nation) -> content::Nation {
    match n {
        data::Nation::Africans => content::Nation::Africans,
        data::Nation::Japanese => content::Nation::Japanese,
        data::Nation::Romans => content::Nation::Romans,
        data::Nation::Vikings => content::Nation::Vikings,
    }
}

/// `None`: the numbers of the rules that no building has.
pub fn building(b: data::BuildingType) -> Option<content::Building> {
    content::Building::every().find(|&c| c as usize == b as usize)
}

pub fn building_shown(b: data::BuildingType) -> content::Building {
    building(b).unwrap_or(content::Building::Woodcutter)
}

/// What has a drawing of our own, for the nations that somebody has drawn it for.
pub fn building_own(b: data::BuildingType) -> Option<wusel_view_s2::look::Own> {
    (b == data::BuildingType::Charburner).then_some(wusel_view_s2::look::Own::Charburner)
}

/// What only a match of other rules knows has no meaning here; it is never asked for.
pub fn rules_building(b: impl Into<ui::Building>) -> data::BuildingType {
    b.into().own().map_or(data::BuildingType::Woodcutter, |b| data::BuildingType::ALL[b as usize])
}

pub fn good(g: data::Good) -> content::Good {
    content::Good::every().nth(g as usize).unwrap_or(content::Good::Beer)
}

pub fn rules_good(g: impl Into<ui::Good>) -> data::Good {
    g.into().own().map_or(data::Good::Beer, |g| data::Good::ALL[g as usize])
}

/// `None`: donkeys and boats.
pub fn job(j: data::Job) -> Option<content::Job> {
    content::Job::every().find(|&c| c as usize == j as usize)
}

pub fn job_shown(j: data::Job) -> content::Job {
    job(j).unwrap_or(content::Job::Helper)
}

pub fn rules_job(j: impl Into<ui::Job>) -> data::Job {
    j.into().own().map_or(data::Job::Helper, |j| data::Job::ALL[j as usize])
}

/// Goods and people as the interface lists them. Shields and water are counted
/// once there.
pub fn kept_good(g: data::Good) -> Option<ui::Kept> {
    use data::Good as G;
    match g {
        G::ShieldVikings | G::ShieldAfricans | G::ShieldJapanese | G::WaterEmpty => None,
        _ => Some(ui::Kept::Good(good(g).into())),
    }
}

pub fn kept_job(j: data::Job) -> Option<ui::Kept> {
    match j {
        data::Job::PackDonkey => Some(ui::Kept::Donkey),
        // Boatmen are helpers in a boat.
        data::Job::BoatCarrier => None,
        _ => job(j).map(|j| ui::Kept::Job(j.into())),
    }
}

pub fn rules_item(kept: ui::Kept) -> wusel_s2::buildings::warehouse::Item {
    use wusel_s2::buildings::warehouse::Item;
    match kept {
        ui::Kept::Good(g) => Item::Good(rules_good(g)),
        ui::Kept::Job(j) => Item::Job(rules_job(j)),
        ui::Kept::Donkey => Item::Job(data::Job::PackDonkey),
    }
}

pub fn direction(d: geometry::Dir) -> look::Direction {
    look::Direction::ALL[(d as usize + 3) % 6]
}

pub fn rules_direction(d: look::Direction) -> geometry::Dir {
    geometry::Dir::ALL[(d as usize + 3) % 6]
}

pub fn point(p: geometry::Pt) -> ui::Point {
    ui::Point { x: p.x, y: p.y }
}

pub fn rules_point(p: ui::Point) -> geometry::Pt {
    geometry::Pt { x: p.x, y: p.y }
}

pub fn species(s: wusel_s2::animals::Species) -> look::Species {
    use look::Species as L;
    use wusel_s2::animals::Species as S;
    match s {
        S::PolarBear => L::PolarBear,
        S::WhiteRabbit => L::WhiteRabbit,
        S::GreyRabbit => L::GreyRabbit,
        S::Fox => L::Fox,
        S::Stag => L::Stag,
        S::Deer => L::Deer,
        S::Duck => L::Duck,
        S::Sheep => L::Sheep,
    }
}

pub fn resource(kind: wusel_s2::ground::ResourceKind) -> Option<map::Resource> {
    use wusel_s2::ground::ResourceKind as K;
    match kind {
        K::Nothing => None,
        K::Iron => Some(map::Resource::Iron),
        K::Gold => Some(map::Resource::Gold),
        K::Coal => Some(map::Resource::Coal),
        K::Granite => Some(map::Resource::Granite),
        K::Water => Some(map::Resource::Water),
        K::Fish => Some(map::Resource::Fish),
    }
}

pub fn site(q: data::Quality) -> Option<content::Size> {
    match q {
        data::Quality::Nothing | data::Quality::Flag => None,
        data::Quality::Mine => Some(content::Size::Mine),
        data::Quality::Hut => Some(content::Size::Hut),
        data::Quality::House => Some(content::Size::House),
        data::Quality::Castle => Some(content::Size::Castle),
        data::Quality::Harbor => Some(content::Size::Harbor),
    }
}

/// Marks of the building help.
pub fn site_mark(q: data::Quality) -> Option<look::Site> {
    match q {
        data::Quality::Nothing => None,
        data::Quality::Flag => Some(look::Site::Flag),
        data::Quality::Mine => Some(look::Site::Mine),
        data::Quality::Hut => Some(look::Site::Hut),
        data::Quality::House => Some(look::Site::House),
        data::Quality::Castle => Some(look::Site::Castle),
        data::Quality::Harbor => Some(look::Site::Harbor),
    }
}

/// The groups of the order of transport: the rules' number of each cargo the
/// interface lists.
pub fn cargo_group(c: ui::Cargo) -> u8 {
    ui::Cargo::ALL.iter().position(|&a| a == c).unwrap_or(0) as u8
}

pub fn group_cargo(group: u8) -> Option<ui::Cargo> {
    ui::Cargo::ALL.get(group as usize).copied()
}

pub fn wish(mode: TempleMode) -> ui::Wish {
    match mode {
        TempleMode::Random => ui::Wish::Anything,
        TempleMode::IronOre => ui::Wish::IronOre,
        TempleMode::Coal => ui::Wish::Coal,
        TempleMode::Stones => ui::Wish::Stones,
    }
}

pub fn rules_wish(wish: ui::Wish) -> TempleMode {
    match wish {
        ui::Wish::Anything => TempleMode::Random,
        ui::Wish::IronOre => TempleMode::IronOre,
        ui::Wish::Coal => TempleMode::Coal,
        ui::Wish::Stones => TempleMode::Stones,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_its_partner() {
        for b in content::Building::every() {
            assert_eq!(building(rules_building(b)), Some(b));
        }
        for g in content::Good::every() {
            assert_eq!(good(rules_good(g)), g);
            assert_eq!(format!("{g:?}"), format!("{:?}", rules_good(g)));
        }
        for j in content::Job::every() {
            assert_eq!(job(rules_job(j)), Some(j));
        }
        assert_eq!(rules_job(content::Job::Scout), data::Job::Scout);
        assert_eq!(rules_job(content::Job::Planer), data::Job::Planner);
        for d in geometry::Dir::ALL {
            assert_eq!(rules_direction(direction(d)), d);
        }
        assert_eq!(direction(geometry::Dir::E), look::Direction::East);
        assert_eq!(direction(geometry::Dir::NW), look::Direction::NorthWest);
        assert_eq!(rules_building(content::Building::Harbor), data::BuildingType::HarborBuilding);
        assert_eq!(rules_building(content::Building::Farm), data::BuildingType::Farm);
    }

    #[test]
    fn neighbours_are_the_same_on_both_sides() {
        let size = geometry::Size::new(16, 16);
        for (x, y) in [(5, 5), (5, 6)] {
            for d in geometry::Dir::ALL {
                let p = size.neighbour(geometry::Pt { x, y }, d);
                let q = wusel_view_s2::scene::neighbour(x as i32, y as i32, direction(d));
                assert_eq!((p.x as i32, p.y as i32), q, "{d:?}");
            }
        }
    }

    #[test]
    fn groups_of_goods() {
        for c in ui::Cargo::ALL {
            assert_eq!(group_cargo(cargo_group(c)), Some(c));
        }
        assert_eq!(cargo_group(ui::Cargo::Boards), data::TRANSPORT_GROUP[data::Good::Boards as usize]);
        assert_eq!(cargo_group(ui::Cargo::Boats), data::TRANSPORT_GROUP[data::Good::Boat as usize]);
        assert_eq!(cargo_group(ui::Cargo::Coins), data::TRANSPORT_GROUP[data::Good::Coins as usize]);
        assert_eq!(cargo_group(ui::Cargo::Leather), data::TRANSPORT_GROUP[data::Good::Skins as usize]);
        assert_eq!(ui::Cargo::ALL.len(), data::TRANSPORT_GROUPS);
        for wish in ui::Wish::ALL {
            assert_eq!(super::wish(rules_wish(wish)), wish);
        }
    }

    #[test]
    fn stand_ins_for_the_add_ons() {
        for b in data::BuildingType::ALL {
            building_shown(b);
        }
        for g in data::Good::ALL {
            assert_eq!(rules_good(good(g)), g);
        }
        for j in data::Job::ALL {
            job_shown(j);
        }
    }
}
