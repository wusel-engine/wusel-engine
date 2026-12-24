// SPDX-License-Identifier: GPL-3.0-or-later

//! The kinds of things have the same names in the rules, in the files and in
//! the pages of the interface, but each crate has its own lists. Here is what
//! belongs together.
//!
//! The files have nothing for the peoples of The Settlers IV, and pages and pictures know no
//! kinds of theirs: a [`Guest`] is shown as the people it is most like, its agaves as rice. So a
//! kind of the pages means something else for each of them, see [`own_good`] and the others.

use std::sync::LazyLock;
use wusel_formats_s3::contents::{self as shown, Direction};
use wusel_formats_s3::map::types;
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::kinds::{self as rules, Arm, BuildingKind, MovableKind};
use wusel_s3::magic::Spell;
use wusel_ui_s3::game::Point;
use wusel_ui_s3::guest::Guest;
use wusel_ui_s3::kinds::{self as page, House, Miracle};
use wusel_view_s3::look::Miracle as Drawn;

/// For each kind of the rules the one with the same name.
fn table<A: Copy, B>(all: &[A], name: impl Fn(A) -> &'static str, find: impl Fn(&str) -> Option<B>) -> Vec<Option<B>> {
    all.iter().map(|&kind| find(name(kind))).collect()
}

macro_rules! pairs {
    ($(#[$doc:meta])* $to:ident, $back:ident: $rules:ty, $shown:ty, $else:expr;) => {
        $(#[$doc])*
        pub fn $to(kind: $rules) -> $shown {
            static TABLE: LazyLock<Vec<Option<$shown>>> =
                LazyLock::new(|| table(<$rules>::ALL, |kind| like(kind).name(), <$shown>::from_name));
            TABLE[kind.index()].unwrap_or($else)
        }

        pub fn $back(kind: $shown) -> Option<$rules> {
            static TABLE: LazyLock<Vec<Option<$rules>>> =
                LazyLock::new(|| table(<$shown>::ALL, <$shown>::name, <$rules>::from_name));
            TABLE[kind as usize]
        }
    };
}

/// The kind of The Settlers III that shows one; most are their own.
trait Like: Copy {
    fn like(self) -> Self {
        self
    }
}

fn like<K: Like>(kind: K) -> K {
    kind.like()
}

impl Like for rules::Landscape {}

impl Like for rules::People {
    fn like(self) -> Self {
        match self {
            Self::Viking => Self::Amazon,
            Self::Mayan => Self::Asian,
            Self::Trojan => Self::Egyptian,
            Self::RomanFour => Self::Roman,
            own => own,
        }
    }
}

impl Like for rules::Good {
    fn like(self) -> Self {
        match self {
            Self::BattleAxe | Self::Blowgun | Self::BackpackCatapult | Self::MedicBag => Self::Spear,
            Self::Agave | Self::Sunflower => Self::Rice,
            Self::AgaveSpirit => Self::Liquor,
            Self::SunflowerOil => Self::Keg,
            own => own,
        }
    }
}

impl Like for MovableKind {
    fn like(self) -> Self {
        match self {
            Self::AgaveFarmer | Self::SunflowerFarmer => Self::RiceFarmer,
            Self::AgaveDistiller => Self::Distiller,
            Self::OilPresser => Self::Brewer,
            Self::ThorsHammer => Self::Gong,
            Self::PowderThrower => Self::Cannon,
            Self::ArrowThrower => Self::Ballista,
            Self::StoneThrower => Self::Catapult,
            own => own.arm().map_or(own, |arm| Self::soldier(arm, own.level())),
        }
    }
}

impl Like for BuildingKind {
    fn like(self) -> Self {
        match self {
            Self::AgaveFarm | Self::SunflowerFarm => Self::RiceFarm,
            Self::AgaveDistillery => Self::Distillery,
            Self::OilPress => Self::Brewery,
            own => own,
        }
    }
}

pairs! { people, rules_people: rules::People, shown::People, shown::People::Roman; }
pairs! { good, rules_good: rules::Good, shown::Good, shown::Good::NoMaterial; }
pairs! { settler, rules_settler: MovableKind, shown::Settler, shown::Settler::Bearer; }
pairs! { building, rules_building: BuildingKind, shown::Building, shown::Building::Stock; }
pairs! { landscape, rules_landscape: rules::Landscape, shown::Landscape, shown::Landscape::Grass; }

pub fn guest(people: rules::People) -> Option<Guest> {
    use rules::People as P;
    Some(match people {
        P::Viking => Guest::Viking,
        P::Mayan => Guest::Mayan,
        P::Trojan => Guest::Trojan,
        P::RomanFour => Guest::Roman,
        P::Roman | P::Egyptian | P::Asian | P::Amazon => return None,
    })
}

/// What a good of the pages is for somebody of the people: the Vikings' spear is an axe.
pub fn own_good(kind: shown::Good, people: rules::People) -> Option<rules::Good> {
    use rules::{Good as G, People as P};
    let kind = rules_good(kind)?;
    Some(match (kind, people) {
        (G::Spear, _) => people.weapon(Arm::Pikeman),
        (G::Rice, P::Mayan) => G::Agave,
        (G::Rice, P::Trojan) => G::Sunflower,
        (G::Liquor, P::Mayan) => G::AgaveSpirit,
        (G::Keg, P::Trojan) => G::SunflowerOil,
        _ => kind,
    })
}

/// The same for the kinds of settlers.
pub fn own_settler(kind: shown::Settler, people: rules::People) -> Option<MovableKind> {
    use rules::People as P;
    use MovableKind as M;
    let kind = rules_settler(kind)?;
    Some(match (kind, people) {
        (M::RiceFarmer, P::Mayan) => M::AgaveFarmer,
        (M::RiceFarmer, P::Trojan) => M::SunflowerFarmer,
        (M::Distiller, P::Mayan) => M::AgaveDistiller,
        (M::Brewer, P::Trojan) => M::OilPresser,
        _ if kind.is_machine() && guest(people).is_some() => M::machine_of(people),
        _ => kind.arm().map_or(kind, |arm| people.soldier(arm, kind.level())),
    })
}

/// The same for the kinds of buildings.
pub fn own_building(kind: shown::Building, people: rules::People) -> Option<BuildingKind> {
    use rules::People as P;
    use BuildingKind as B;
    let kind = rules_building(kind)?;
    Some(match (kind, people) {
        (B::RiceFarm, P::Mayan) => B::AgaveFarm,
        (B::RiceFarm, P::Trojan) => B::SunflowerFarm,
        (B::Distillery, P::Mayan) => B::AgaveDistillery,
        (B::Brewery, P::Trojan) => B::OilPress,
        _ => kind,
    })
}

/// Whose pictures show a building of the people.
pub fn whose(kind: BuildingKind, people: rules::People) -> shown::People {
    let whose = guest(people).and_then(|g| g.whose(building(kind)));
    whose.unwrap_or_else(|| self::people(people))
}

/// Whose pictures show somebody of the people.
pub fn whose_settler(kind: MovableKind, people: rules::People) -> shown::People {
    guest(people).map_or_else(|| self::people(people), |g| g.whose_settler(settler(kind)))
}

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
    House(building(kind))
}

pub fn own_house(house: House, people: rules::People) -> Option<BuildingKind> {
    own_building(house.0, people)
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
    let is_it = |p: &rules::People| guest(*p) == miracle.guest && people(*p) == miracle.people;
    let known = rules::People::ALL.iter().copied().find(is_it)?;
    let mut spells = Spell::ALL.iter().copied().filter(|s| s.is_known_to(known));
    spells.find(|s| format!("{s:?}").eq_ignore_ascii_case(&name))
}

/// What we have drawn of a spell that The Settlers III does not have; `None`: it is in the game.
pub fn own_miracle(spell: Spell) -> Option<Drawn> {
    Some(match spell {
        Spell::Bloodlust => Drawn::Bloodlust,
        Spell::Fear => Drawn::Fear,
        Spell::WrathOfThor => Drawn::WrathOfThor,
        Spell::PunishBowmen => Drawn::PunishBowmen,
        Spell::RaiseRank => Drawn::RaiseRank,
        Spell::RestockMines => Drawn::RestockMines,
        Spell::FortifyDoors => Drawn::FortifyDoors,
        Spell::Invisibility => Drawn::Invisibility,
        Spell::Pacify => Drawn::Pacify,
        Spell::Lightning => Drawn::Lightning,
        Spell::MoreResources => Drawn::MoreResources,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s3::magic::Influence;
    use wusel_view_s3::look::Spell as Sign;
    use wusel_view_s3::s3look::has_picture;

    /// The spells of the tribes from Settlers IV show no effect and no sign of another one.
    #[test]
    fn spells_of_the_guests_look_like_nobody_elses() {
        for &spell in Spell::ALL {
            let native = rules::People::ALL.iter().any(|&p| p.is_native() && spell.is_known_to(p));
            assert_eq!(own_miracle(spell).is_none(), native, "{spell:?}");
            assert!(own_miracle(spell).is_none_or(|m| Drawn::named(&format!("{spell:?}")) == Some(m)), "{spell:?}");
        }
        assert_eq!(Influence::ALL.len(), Sign::ALL.len());
        for (influence, sign) in Influence::ALL.into_iter().zip(Sign::ALL) {
            let (a, b) = (format!("{influence:?}"), format!("{sign:?}"));
            assert!(a == b || (a.as_str(), b.as_str()) == ("Shielded", "Shield"), "{a} shows {b}");
        }
    }

    /// Every kind of the rules has a picture and a name of its own.
    #[test]
    fn everything_has_its_partner() {
        for &kind in rules::People::ALL {
            assert_eq!(rules_people(people(kind)), Some(kind.like()));
            assert_eq!(guest(kind).map(|g| g.like()), (!kind.is_native()).then(|| people(kind)));
        }
        for &kind in rules::Good::ALL {
            assert_eq!(rules_good(good(kind)), Some(kind.like()), "{kind:?}");
        }
        for &kind in MovableKind::ALL {
            assert_eq!(rules_settler(settler(kind)), Some(kind.like()), "{kind:?}");
        }
        for &kind in BuildingKind::ALL {
            assert_eq!(rules_building(building(kind)), Some(kind.like()), "{kind:?}");
        }
        for &kind in rules::Landscape::ALL {
            assert_eq!(rules_landscape(landscape(kind)), Some(kind), "{kind:?}");
        }
    }

    /// What the peoples of Settlers IV build and who works there looks as it does at home, but for
    /// this list, which waits for drawings: `cargo test -p wusel-play-s3 stand_ins -- --nocapture`.
    #[test]
    fn stand_ins_of_the_guests() {
        use wusel_looks::s4_for_s3::table;
        let mut all = Vec::new();
        for (&p, tribe) in rules::People::ALL.iter().filter_map(|p| Some((p, crate::table::home(*p)?))) {
            for &kind in BuildingKind::ALL {
                let Some(data) = wusel_s3::data::building(p, kind) else { continue };
                let worker = data.worker.map(|w| (format!("{w:?}"), table::settler(settler(w), tribe)));
                let house = (format!("{kind:?}"), table::building(building(kind), None, tribe));
                for (thing, found) in worker.into_iter().chain([house]) {
                    if found.tribe != tribe || !found.wanted.is_empty() {
                        println!("{p:?}: {thing} is {} of the {:?}s ({}); wanted: {}", found.name, found.tribe, found.note, found.wanted);
                        all.push(thing);
                    }
                }
            }
        }
        assert_eq!(all, ["Stock"; 4], "nothing may be added to the list unnoticed");
    }

    /// With the pictures of Settlers III alone nobody builds in the manner of a third people, but
    /// for this list, which waits for drawings.
    #[test]
    fn houses_of_the_guests_are_of_one_manner() {
        let mut others = Vec::new();
        for &p in rules::People::ALL {
            let has = |k: &BuildingKind| wusel_s3::data::building(p, *k).is_some();
            for &kind in BuildingKind::ALL.iter().filter(|k| has(k)) {
                if whose(kind, p) != people(p) {
                    others.push((p, building(kind)));
                }
            }
        }
        assert_eq!(others, [(rules::People::Trojan, shown::Building::RiceFarm)]);
    }

    /// The pages lead back to what each people has of its own.
    #[test]
    fn everybody_finds_their_own_things() {
        for &p in rules::People::ALL {
            for &kind in BuildingKind::ALL {
                let Some(data) = wusel_s3::data::building(p, kind) else { continue };
                assert_eq!(own_building(building(kind), p), Some(kind), "{p:?}");
                assert!(has_picture(building(kind), whose(kind, p)), "{p:?} {kind:?}: no picture");
                let worker = data.worker.into_iter();
                worker.for_each(|w| assert_eq!(own_settler(settler(w), p), Some(w), "{p:?} {kind:?}"));
                let stacks = data.wants.iter().chain(&data.gives).filter_map(|s| s.good);
                stacks.for_each(|g| assert_eq!(own_good(good(g), p), Some(g), "{p:?} {kind:?}"));
            }
            let shown = |tab| House::menu(tab, people(p), guest(p)).into_iter().map(|h| own_house(h, p).unwrap());
            let menus: Vec<BuildingKind> = (0..4).flat_map(shown).collect();
            for &kind in BuildingKind::ALL {
                let has = wusel_s3::data::building(p, kind).is_some();
                // (some matches add it, `Ctx`'s page asks)
                let has = has && kind != BuildingKind::StoneMine;
                assert_eq!(menus.contains(&kind), has, "{p:?} {kind:?}: in the building menus");
            }
            for arm in ARMS {
                assert_eq!(own_good(good(p.weapon(arm)), p), Some(p.weapon(arm)));
                for level in 0..3 {
                    let kind = p.soldier(arm, level);
                    assert_eq!(own_settler(settler(kind), p), Some(kind));
                }
            }
            let machine = MovableKind::machine_of(p);
            assert_eq!(own_settler(settler(machine), p), Some(machine));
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
        for &p in rules::People::ALL {
            let mut prices = Vec::new();
            for miracle in Miracle::all(people(p), guest(p)) {
                let spell = spell(miracle).unwrap_or_else(|| panic!("{miracle:?} {:?}", miracle.spell()));
                assert_eq!(spell.base_price(), miracle.spell().1 as u32, "{spell:?}");
                assert!(spell.is_known_to(p), "{p:?} {spell:?}");
                prices.push(spell);
            }
            prices.sort_by_key(|s| format!("{s:?}"));
            prices.dedup();
            assert_eq!(prices.len(), 8, "{p:?}");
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
