// SPDX-License-Identifier: GPL-3.0-or-later

//! The kinds of things have the same names in the rules, in the files and in
//! the pages of the interface, but each crate has its own lists. Here is what
//! belongs together.

use std::sync::LazyLock;
use wusel_formats_s3::contents::{self as shown, Direction};
use wusel_formats_s3::map::types;
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::kinds::{self as rules, Arm, BuildingKind, MovableKind};
use wusel_s3::magic::Spell;
use wusel_ui_s3::game::Point;
use wusel_ui_s3::kinds::{self as page, House, Miracle};

/// For each kind of the rules the one with the same name.
fn table<A: Copy, B>(all: &[A], name: impl Fn(A) -> &'static str, find: impl Fn(&str) -> Option<B>) -> Vec<Option<B>> {
    all.iter().map(|&kind| find(name(kind))).collect()
}

macro_rules! pairs {
    ($(#[$doc:meta])* $to:ident, $back:ident: $rules:ty, $shown:ty, $else:expr;) => {
        $(#[$doc])*
        pub fn $to(kind: $rules) -> $shown {
            static TABLE: LazyLock<Vec<Option<$shown>>> =
                LazyLock::new(|| table(<$rules>::ALL, <$rules>::name, <$shown>::from_name));
            TABLE[kind.index()].unwrap_or($else)
        }

        pub fn $back(kind: $shown) -> Option<$rules> {
            static TABLE: LazyLock<Vec<Option<$rules>>> =
                LazyLock::new(|| table(<$shown>::ALL, <$shown>::name, <$rules>::from_name));
            TABLE[kind as usize]
        }
    };
}

pairs! { people, rules_people: rules::People, shown::People, shown::People::Roman; }
pairs! { good, rules_good: rules::Good, shown::Good, shown::Good::NoMaterial; }
pairs! { settler, rules_settler: MovableKind, shown::Settler, shown::Settler::Bearer; }
pairs! { building, rules_building: BuildingKind, shown::Building, shown::Building::Stock; }
pairs! { landscape, rules_landscape: rules::Landscape, shown::Landscape, shown::Landscape::Grass; }

pub fn carried(good: Option<rules::Good>) -> shown::Good {
    good.map_or(shown::Good::NoMaterial, self::good)
}

pub fn action(action: rules::Action) -> shown::Action {
    use rules::Action as R;
    use shown::Action as S;
    match action {
        R::None => S::NoAction,
        R::Walking => S::Walking,
        R::Action1 => S::Action1,
        R::Action2 => S::Action2,
        R::Action3 => S::Action3,
        R::BendDown => S::BendDown,
        R::RaiseUp => S::RaiseUp,
        R::Homeless1 => S::Homeless1,
        R::Homeless2 => S::Homeless2,
        R::Homeless3 => S::Homeless3,
        R::Homeless4 => S::Homeless4,
        R::HomelessIdle => S::HomelessIdle,
    }
}

/// Both lists begin in the north-east and go round clockwise.
pub fn direction(dir: Dir) -> Direction {
    Direction::ALL[Dir::ALL.iter().position(|&d| d == dir).unwrap_or(0)]
}

pub fn resource(resource: rules::Resource) -> Option<types::Resource> {
    use rules::Resource as R;
    use types::Resource as S;
    Some(match resource {
        R::Coal => S::Coal,
        R::GoldOre => S::GoldOre,
        R::IronOre => S::IronOre,
        R::Fish => S::Fish,
        R::Gemstone => S::Gems,
        R::Brimstone => S::Sulfur,
        R::Nothing => return None,
    })
}

pub fn point(p: Pos) -> Point {
    Point { x: p.x.max(0) as u16, y: p.y.max(0) as u16 }
}

pub fn pos(p: Point) -> Pos {
    Pos::new(p.x as i32, p.y as i32)
}

pub fn house(kind: BuildingKind) -> House {
    match kind {
        BuildingKind::MachineHall => House::MachineHall,
        BuildingKind::PowderMaker => House::PowderMaker,
        _ => House::Known(building(kind)),
    }
}

pub fn rules_house(house: House) -> Option<BuildingKind> {
    match house {
        House::Known(kind) => rules_building(kind),
        House::MachineHall => Some(BuildingKind::MachineHall),
        House::PowderMaker => Some(BuildingKind::PowderMaker),
    }
}

/// The arms in the order of the interface's pages.
pub const ARMS: [Arm; 3] = [Arm::Swordsman, Arm::Bowman, Arm::Pikeman];

pub fn arm(arm: page::Arm) -> Arm {
    ARMS[arm as usize]
}

pub fn arm_shown(arm: Arm) -> page::Arm {
    let place = ARMS.iter().position(|&a| a == arm).unwrap_or(0);
    page::Arm::ALL[place]
}

/// The spell behind a miracle of the interface's page.
pub fn spell(miracle: Miracle) -> Option<Spell> {
    let name = miracle.spell().0.replace('_', "");
    let known = rules_people(miracle.people)?;
    let mut spells = Spell::ALL.iter().copied().filter(|s| s.is_known_to(known));
    spells.find(|s| format!("{s:?}").eq_ignore_ascii_case(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nobody has found their pictures in the files yet, like those of the
    /// machines of war.
    const WITHOUT: [MovableKind; 2] = [MovableKind::PowderMaker, MovableKind::MachineBuilder];

    /// Every kind of the rules has a picture and a name of its own.
    #[test]
    fn everything_has_its_partner() {
        for &kind in rules::People::ALL {
            assert_eq!(rules_people(people(kind)), Some(kind));
        }
        for &kind in rules::Good::ALL {
            assert_eq!(rules_good(good(kind)), Some(kind), "{kind:?}");
        }
        for &kind in MovableKind::ALL.iter().filter(|k| !k.is_machine() && !WITHOUT.contains(k)) {
            assert_eq!(rules_settler(settler(kind)), Some(kind), "{kind:?}");
        }
        for &kind in BuildingKind::ALL {
            let shown = matches!(house(kind), House::Known(_));
            assert!(!shown || rules_building(building(kind)) == Some(kind), "{kind:?}");
            assert_eq!(rules_house(house(kind)), Some(kind), "{kind:?}");
        }
        for &kind in rules::Landscape::ALL {
            assert_eq!(rules_landscape(landscape(kind)), Some(kind), "{kind:?}");
        }
    }

    #[test]
    fn directions_agree() {
        for dir in Dir::ALL {
            assert_eq!(dir.delta(), wusel_view_s3::grid::step(direction(dir)), "{dir:?}");
        }
    }

    #[test]
    fn miracles_are_spells() {
        for &kind in shown::People::ALL {
            let mut prices = Vec::new();
            for miracle in Miracle::all(kind) {
                let spell = spell(miracle).unwrap_or_else(|| panic!("{miracle:?} {:?}", miracle.spell()));
                assert_eq!(spell.base_price(), miracle.spell().1 as u32, "{spell:?}");
                prices.push(spell);
            }
            prices.sort_by_key(|s| format!("{s:?}"));
            prices.dedup();
            assert_eq!(prices.len(), 8, "{kind:?}");
        }
    }

    #[test]
    fn soldiers_agree() {
        for shown in page::Arm::ALL {
            for level in 0..3 {
                let soldier = MovableKind::soldier(arm(shown), level as u8);
                assert_eq!(settler(soldier), shown.soldier(level));
                assert_eq!(arm_shown(arm(shown)), shown);
            }
        }
    }
}
