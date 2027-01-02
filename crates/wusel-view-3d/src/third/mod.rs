// SPDX-License-Identifier: GPL-3.0-or-later

//! A match of The Settlers III. It is shown by the same code as one of the fourth game, whose world is like its own:
//! [`crate::view::Played::third`] is told with [`crate::fourth::Told`]. Only the numbers in it are others. Those of people,
//! houses, goods and things of the third game begin where no file of the fourth has any, so that both may come to the same place;
//! here is which is which, and what it is in the words of [`crate::terms`].

use wusel_formats_s3::contents::{Action, Building, Good, Landscape, People, Settler};
use wusel_formats_s3::map::types::{MapObject, Resource, map_object};

use crate::fourth::objects::{OWN, Shown};
use crate::fourth::words::{Act, Look, Part, dust, own, seen};
use crate::maps::{Country, Game, STUBBLE, What, made, small, third_lying};
use crate::set::Found;
use crate::terms::{Doing, Folk, House, Puff, Trade, Ware};

/// From here on they are numbers of the third game: kinds of people and houses, movements, effects, things on the map.
pub const FROM: u16 = 1000;
/// The same for peoples.
pub const TRIBES: u8 = 10;
/// And for goods.
pub const GOODS: u8 = 100;

pub fn tribe(people: People) -> u8 {
    TRIBES + people as u8
}

pub fn person(kind: Settler) -> u16 {
    FROM + kind as u16
}

pub fn building(kind: Building) -> u16 {
    FROM + kind as u16
}

/// 0 if that is nothing.
pub fn good(good: Good) -> u8 {
    if good == Good::NoMaterial { 0 } else { GOODS + good as u8 }
}

/// What somebody of this kind does in one of the actions.
pub fn movement(kind: Settler, action: Action) -> u16 {
    FROM + kind as u16 * ACTIONS + action as u16
}

const ACTIONS: u16 = 16;

/// The number that maps have for a ground, or for one that looks like it.
pub fn ground(landscape: Landscape) -> u8 {
    use Landscape::*;
    match landscape {
        Water1 => 0,
        Water2 => 1,
        Water3 => 2,
        Water4 => 3,
        Water5 => 4,
        Water6 => 5,
        Water7 => 6,
        Water8 => 7,
        Grass => 16,
        Mountainborderouter => 17,
        Desertborderouter => 20,
        Moorborderouter => 21,
        Mudborderouter => 23,
        DryGrass => 24,
        // (what has been levelled or trodden there)
        Earth | DryEarth | Flattened | Road => 28,
        Gravel => 29,
        Mountain => 32,
        Mountainborder => 33,
        Snowborderouter => 35,
        Sand => 48,
        Desert | FlattenedDesert | SharpFlattenedDesert => 64,
        Desertborder => 65,
        Moor => 80,
        Moorborder => 81,
        River1 => 96,
        River2 => 97,
        River3 => 98,
        River4 => 99,
        Snow => 128,
        Snowborder => 129,
        Mud => 144,
        Mudborder => 145,
    }
}

/// Kinds of trees.
pub const TREES: u8 = 14;
const TREE: u16 = FROM;
const BURNING: u16 = FROM + 20;
const STONE: u16 = FROM + 40;
const CORN: u16 = FROM + 60;
const RICE: u16 = FROM + 61;
const WINE: u16 = FROM + 62;
const HIVE: u16 = FROM + 63;
const SIGN: u16 = FROM + 70;
const LYING: u16 = FROM + 100;

/// Something that grows, lies or stands on the land, as [`crate::fourth::Fields::object`] has to tell it: its number, and how
/// far it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    /// Kind and how far it has grown, from 0 to 1
    Tree(u8, f32),
    /// It has been cut: how much of the time until nothing is left is over
    Felled(u8, f32),
    Burning(u8),
    /// Blocks that are left
    Stone(u8),
    /// How far they have grown; `None`: harvested
    Corn(Option<f32>),
    Rice(Option<f32>),
    Wine(Option<f32>),
    Hive,
    /// What a geologist has found, and how much of it from 0 to 1
    Sign(Option<Resource>, f32),
    /// A number of the map files
    Lying(u8),
}

impl Thing {
    pub fn told(self) -> (u16, u8) {
        // (in steps, so that nobody has to look at a field for each picture)
        let grown = |far: f32| if far >= 1.0 { 3 } else { (far.max(0.0) * 3.0) as u8 };
        let plant = |number, far: Option<f32>| (number, far.map_or(4, grown));
        match self {
            Thing::Tree(kind, far) => (TREE + u16::from(kind % TREES), grown(far)),
            // It falls within a moment, and rots slowly
            Thing::Felled(kind, over) => (TREE + u16::from(kind % TREES), if over < 0.1 { 4 } else { 5 + ((over * 5.0) as u8).min(4) }),
            Thing::Burning(kind) => (BURNING + u16::from(kind % TREES), 3),
            Thing::Stone(left) => (STONE + u16::from(left.min(12)), 3),
            Thing::Corn(far) => plant(CORN, far),
            Thing::Rice(far) => plant(RICE, far),
            Thing::Wine(far) => plant(WINE, far),
            Thing::Hive => (HIVE, 3),
            Thing::Sign(found, much) => (SIGN + found.map_or(0, |found| 1 + found as u16), ((much.clamp(0.0, 1.0) * 3.0) as u8).min(2)),
            Thing::Lying(number) => (LYING + u16::from(number), 3),
        }
    }
}

/// How one of them is shown: see [`crate::fourth::objects::object`].
pub(crate) fn object(number: u16, stage: u8) -> Shown {
    let grown = (f32::from(stage.min(3)) + 0.5) / 4.0;
    let field = |grown| Game::Third.field(false, grown);
    Shown::Stands(match number {
        TREE..BURNING if number < TREE + u16::from(TREES) => {
            let what = Game::Third.tree((number - TREE) as u8, Country::Green);
            return match stage {
                0..=2 => Shown::Stands(What { size: what.size * (0.25 + 0.2 * f32::from(stage)), ..what }),
                3 => Shown::Stands(what),
                4 => Shown::Falls(what),
                5..=9 => Shown::Lies(what),
                _ => Shown::Stands(small("stump", 1.0)),
            };
        }
        BURNING..STONE if number < BURNING + u16::from(TREES) => Game::Third.tree((number - BURNING) as u8, Country::Green),
        STONE..CORN if number <= STONE + 12 => Game::Third.granite(f32::from(number - STONE) / 12.0),
        CORN | RICE => match stage {
            0..=3 if number == RICE => What { left: Some(grown), ..small("rice", 0.75) },
            0..=3 => field(grown),
            _ => small(STUBBLE, 0.75),
        },
        WINE => What { left: Some(grown), ..small("vine", 1.3) },
        HIVE => made("hive", OWN),
        SIGN..LYING => {
            let found = match number - SIGN {
                n if n == 1 + Resource::Coal as u16 => Found::Coal,
                n if n == 1 + Resource::IronOre as u16 => Found::Iron,
                n if n == 1 + Resource::GoldOre as u16 => Found::Gold,
                n if n == 1 + Resource::Gems as u16 => Found::Gems,
                n if n == 1 + Resource::Sulfur as u16 => Found::Sulfur,
                _ => Found::Nothing,
            };
            return Shown::Sign(found, if found == Found::Nothing { 0 } else { stage.min(2) });
        }
        LYING.. => match u8::try_from(number - LYING).ok().and_then(map_object) {
            Some(MapObject::Decoration(name, which)) => match third_lying(name, which) {
                Some(what) => what,
                None => return Shown::Unknown,
            },
            _ => return Shown::Unknown,
        },
        _ => return Shown::Unknown,
    })
}

/// Where flames are on something that burns.
pub(crate) fn fires(number: u16) -> &'static [[f32; 3]] {
    match number {
        BURNING..STONE => &[[0.0, 2.2, 0.1], [0.7, 3.4, 0.3], [-0.6, 4.2, 0.2], [0.1, 5.2, 0.0]],
        _ => &[],
    }
}

/// What may come to any map while a match runs.
pub(crate) fn sown() -> impl Iterator<Item = u16> {
    (TREE..TREE + u16::from(TREES)).chain(BURNING..BURNING + u16::from(TREES)).chain(CORN..=HIVE).chain([STONE, STONE + 12])
}

pub(crate) fn grows(number: u16) -> bool {
    (TREE..TREE + u16::from(TREES)).contains(&number)
}

pub(crate) fn folk(tribe: u8) -> Folk {
    match tribe - TRIBES {
        1 => Folk::Egyptian,
        2 => Folk::Chinese,
        3 => Folk::Amazon,
        _ => Folk::Roman,
    }
}

fn settler(kind: u16) -> Option<Settler> {
    Settler::ALL.get(usize::from(kind.checked_sub(FROM)?)).copied()
}

/// Donkeys have none, and neither has what floats or rolls.
pub(crate) fn trade(kind: u16) -> Option<Trade> {
    use Settler as S;
    Some(match settler(kind)? {
        S::Bearer => Trade::Carrier,
        S::Smith => Trade::Armorer,
        S::Lumberjack => Trade::Woodcutter,
        S::Stonecutter => Trade::Stonemason,
        S::Sawmiller => Trade::Carpenter,
        S::Forester => Trade::Forester,
        S::Melter => Trade::IronFounder,
        S::Miner => Trade::Miner,
        S::Fisherman => Trade::Fisher,
        S::Farmer | S::RiceFarmer => Trade::Farmer,
        S::Miller => Trade::Miller,
        S::Baker => Trade::Baker,
        S::PigFarmer => Trade::PigBreeder,
        S::DonkeyFarmer => Trade::DonkeyBreeder,
        S::Slaughterer => Trade::Butcher,
        S::CharcoalBurner => Trade::CharBurner,
        S::Waterworker => Trade::Helper,
        S::Winegrower => Trade::Winegrower,
        S::Healer => Trade::Healer,
        S::Dockworker => Trade::Shipwright,
        S::Bricklayer => Trade::Builder,
        S::Digger => Trade::Digger,
        S::Thief => Trade::Thief,
        S::Pioneer => Trade::Pioneer,
        S::Geologist => Trade::Geologist,
        S::Mage => Trade::Priest,
        S::SwordsmanL1 => Trade::Private,
        S::SwordsmanL2 => Trade::Sergeant,
        S::SwordsmanL3 => Trade::Officer,
        S::PikemanL1 | S::PikemanL2 | S::PikemanL3 => Trade::Warrior,
        S::BowmanL1 | S::BowmanL2 | S::BowmanL3 => Trade::Bowman,
        S::Brewer | S::Distiller | S::MeadBrewer => Trade::Brewer,
        S::Beekeeper => Trade::Beekeeper,
        S::Alchemist => Trade::Medic,
        S::PowderMaker => Trade::AmmoMaker,
        S::MachineBuilder => Trade::VehicleMaker,
        S::Donkey | S::WhiteflaggedDonkey | S::Ferry | S::CargoShip => return None,
        S::Catapult | S::Ballista | S::Cannon | S::Gong => return None,
    })
}

pub(crate) fn weapon(kind: u16) -> Option<Ware> {
    Some(match trade(kind)? {
        Trade::Private | Trade::Sergeant | Trade::Officer => Ware::Sword,
        Trade::Bowman => Ware::Longbow,
        Trade::Warrior => Ware::Lance,
        _ => return None,
    })
}

pub(crate) fn rank(kind: u16) -> u8 {
    use Settler as S;
    match settler(kind) {
        Some(S::SwordsmanL1 | S::PikemanL1 | S::BowmanL1) => 1,
        Some(S::SwordsmanL2 | S::PikemanL2 | S::BowmanL2) => 2,
        Some(S::SwordsmanL3 | S::PikemanL3 | S::BowmanL3) => 3,
        _ => 0,
    }
}

/// What somebody does in the movement with this number.
pub(crate) fn act(number: u16) -> Act {
    let number = number - FROM;
    let Some(kind) = Settler::ALL.get(usize::from(number / ACTIONS)).copied() else { return Act::default() };
    let Some(action) = Action::ALL.get(usize::from(number % ACTIONS)).copied() else { return Act::default() };
    Act { doing: doing(kind, action), holds: None }
}

fn doing(kind: Settler, action: Action) -> Option<Doing> {
    use Settler as S;
    Some(match action {
        Action::Walking => return None,
        Action::NoAction => Doing::Stand,
        Action::BendDown => Doing::PutDown,
        Action::RaiseUp => Doing::Pickup,
        Action::Homeless1 => Doing::Idle(1),
        Action::Homeless2 => Doing::Idle(2),
        Action::Homeless3 => Doing::Idle(3),
        Action::Homeless4 => Doing::Idle(4),
        Action::HomelessIdle => Doing::Idle(0),
        Action::Action1 | Action::Action2 | Action::Action3 => match (kind, action) {
            (S::Lumberjack, _) => Doing::Chop,
            (S::Stonecutter, _) => Doing::Quarry,
            (S::Forester, _) => Doing::Plant,
            (S::Fisherman, Action::Action1) => Doing::Fish,
            (S::Fisherman, Action::Action2) => Doing::Shrug,
            (S::Fisherman, _) => Doing::Pickup,
            (S::Farmer, Action::Action2) => Doing::Sow,
            (S::Farmer, _) => Doing::Harvest,
            (S::RiceFarmer | S::Winegrower, _) => Doing::Plant,
            (S::Geologist, Action::Action1) => Doing::Prospect,
            (S::Geologist, _) => Doing::Cheer,
            (S::Digger | S::Pioneer, _) => Doing::Level,
            (S::Bricklayer, _) => Doing::Build,
            (S::Dockworker, _) => Doing::BuildShip,
            (S::Mage | S::Healer, _) => Doing::Cheer,
            (S::BowmanL1 | S::BowmanL2 | S::BowmanL3, _) => Doing::Shoot,
            (S::Thief, _) => Doing::Attack,
            (S::SwordsmanL1 | S::SwordsmanL2 | S::SwordsmanL3, _) => Doing::Attack,
            (S::PikemanL1 | S::PikemanL2 | S::PikemanL3, _) => Doing::Attack,
            (S::Catapult | S::Ballista | S::Cannon | S::Gong, _) => Doing::Shoot,
            (S::Bearer | S::Donkey | S::WhiteflaggedDonkey | S::Ferry | S::CargoShip, _) => Doing::Stand,
            _ => Doing::Craft,
        },
    })
}

pub(crate) fn ware(good: u8) -> Option<Ware> {
    Some(match *Good::ALL.get(usize::from(good.checked_sub(GOODS)?))? {
        Good::Axe => Ware::Axe,
        Good::Bow => Ware::Longbow,
        Good::Blade => Ware::Shovel,
        Good::Bread | Good::WhiteBread => Ware::Bread,
        Good::Coal => Ware::Coal,
        Good::Crop | Good::Plant => Ware::Grain,
        Good::Fish => Ware::Fish,
        Good::Fishingrod => Ware::RodAndLine,
        Good::Flour => Ware::Flour,
        Good::Gold => Ware::GoldBar,
        Good::Goldore => Ware::Gold,
        Good::Hammer => Ware::Hammer,
        Good::Iron => Ware::Iron,
        Good::Metals => Ware::Metals,
        Good::Ironore => Ware::IronOre,
        Good::Meat => Ware::Meat,
        Good::Pick => Ware::PickAxe,
        Good::Pig => Ware::Pig,
        Good::Plank => Ware::Boards,
        Good::Saw => Ware::Saw,
        Good::Scythe => Ware::Scythe,
        Good::Spear | Good::FireLance => Ware::Lance,
        Good::Stone => Ware::Stones,
        Good::Sword => Ware::Sword,
        Good::Trunk | Good::Tree => Ware::Wood,
        Good::Water => Ware::Water,
        Good::EmptyBucket | Good::Basket => Ware::EmptyBucket,
        Good::Wine => Ware::Wine,
        Good::Mead => Ware::Mead,
        Good::Honey => Ware::Honey,
        Good::Gems => Ware::Gems,
        Good::Sulfur => Ware::Sulfur,
        Good::Chemicals => Ware::Chemicals,
        Good::Rice => Ware::Rice,
        Good::Keg => Ware::Beer,
        Good::Liquor => Ware::Liquor,
        Good::GunPowder => Ware::Gunpowder,
        Good::CannonAmmo => Ware::CannonBalls,
        Good::BallistaAmmo => Ware::Bolts,
        Good::CatapultAmmo => Ware::Ammo,
        Good::FirePots => Ware::FirePots,
        Good::Grapes => Ware::Grapes,
        // (weapons of guests, whom nobody sees in 3D)
        Good::Sling => Ware::BackpackCatapult,
        Good::Net | Good::Standard => Ware::Lance,
        Good::NoMaterial => return None,
    })
}

pub(crate) fn house(kind: u16) -> Option<House> {
    use Building as B;
    Some(match *Building::ALL.get(usize::from(kind.checked_sub(FROM)?))? {
        B::Stonecutter => House::Quarry,
        B::Forester => House::Forester,
        B::Lumberjack => House::Woodcutter,
        B::Sawmill => House::Sawmill,
        B::Coalmine => House::CoalMine,
        B::Ironmine => House::IronMine,
        B::Goldmine => House::GoldMine,
        B::Goldmelt => House::Mint,
        B::Ironmelt => House::IronSmelter,
        B::Toolsmith => House::Metalworks,
        B::Weaponsmith => House::Armory,
        B::Farm => House::Farm,
        B::PigFarm => House::PigFarm,
        B::Mill => House::Mill,
        B::Waterworks => House::Well,
        B::Slaughterhouse => House::Slaughterhouse,
        B::Baker => House::Bakery,
        B::Fisher => House::Fishery,
        B::Winegrower => House::Winery,
        B::CharcoalBurner => House::Charburner,
        B::DonkeyFarm => House::DonkeyBreeding,
        B::SmallLivinghouse => House::SmallResidence,
        B::MediumLivinghouse => House::Residence,
        B::BigLivinghouse => House::LargeResidence,
        B::LookoutTower => House::LookoutTower,
        B::Tower => House::Guardhouse,
        B::BigTower => House::Watchtower,
        B::Castle => House::Castle,
        B::Hospital => House::Healer,
        B::Barrack => House::Training,
        B::Dockyard => House::Shipyard,
        B::Harbor => House::Harbor,
        B::Stock => House::Storehouse,
        B::Temple => House::SmallTemple,
        B::BigTemple => House::LargeTemple,
        B::MarketPlace => House::Market,
        B::Sulfurmine => House::SulfurMine,
        B::Gemsmine => House::GemMine,
        B::Brewery => House::Brewery,
        B::RiceFarm => House::RiceFarm,
        B::Beekeeping => House::Beekeeper,
        B::Distillery => House::Distillery,
        B::Laboratory => House::Laboratory,
        B::MeadBrewery => House::Meadery,
        B::MachineHall => House::VehicleHall,
        B::PowderMaker => House::AmmoMaker,
        B::Stonemine => House::GraniteMine,
    })
}

pub(crate) fn houses() -> impl Iterator<Item = House> {
    (FROM..FROM + Building::ALL.len() as u16).filter_map(house).collect::<std::collections::BTreeSet<_>>().into_iter()
}

/// The effects, which the fourth game has other numbers for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A house falls in
    Collapse,
    /// The stone of a machine arrives
    Blow,
    /// Something that is no longer there, or has come by magic
    Magic,
    /// A priest's spell, by the number of its animation
    Spell(u16),
}

const SPELL: u16 = FROM + 10;

impl Event {
    pub fn told(self) -> u16 {
        match self {
            Event::Collapse => FROM,
            Event::Blow => FROM + 1,
            Event::Magic => FROM + 2,
            Event::Spell(number) => SPELL + number.min(999),
        }
    }
}

const SAND: [f32; 3] = [0.86, 0.72, 0.42];
const BLUE: [f32; 3] = [0.5, 0.72, 1.0];
const GOLD: [f32; 3] = [1.0, 0.85, 0.3];
const DARK: [f32; 3] = [0.36, 0.3, 0.42];
const RED: [f32; 3] = [1.0, 0.45, 0.35];

/// Sparks of a colour, as large as the picture of the spell.
const fn sparks(colour: [f32; 3], late: f32) -> Part {
    Part { puff: Puff::Glitter, size: 1.0, late, look: Look::Of(colour) }
}

/// What they are in the air.
pub(crate) fn effect(number: u16) -> &'static [Part] {
    if number < SPELL {
        return match number - FROM {
            0 => const { &[own(Puff::Collapse, 1.1)] },
            1 => const { &[own(Puff::Hit, 1.2)] },
            _ => const { &[seen(Puff::Glitter, 1.0), seen(Puff::Mist, 0.6)] },
        };
    }
    match number - SPELL {
        // Gifts
        114 => const { &[sparks(GOLD, 0.0), dust(GOLD, 0.6, 0.1)] },
        // Courage
        115 => const { &[sparks(RED, 0.0), sparks(GOLD, 0.25)] },
        // Fear, a shield, frost
        116 => const { &[sparks(BLUE, 0.0), dust(BLUE, 0.8, 0.0)] },
        // Somebody goes over to the priest
        119 => const { &[dust(DARK, 0.9, 0.0), sparks(GOLD, 0.3)] },
        // A curse out of the sky
        120 => const { &[own(Puff::Lightning, 1.0), Part { late: 0.1, ..own(Puff::Burst, 0.5) }] },
        // One thing becomes another
        121 => const { &[sparks(GOLD, 0.0), dust([0.9, 0.9, 0.95], 0.7, 0.1)] },
        // Water for dry land
        125 => const { &[own(Puff::Splash, 1.0), sparks(BLUE, 0.1)] },
        // An eye for what is far away
        126 => const { &[sparks([1.0; 3], 0.0)] },
        // And land that becomes dry
        127 => const { &[dust(SAND, 1.0, 0.0), dust(SAND, 0.7, 0.4)] },
        _ => const { &[seen(Puff::Glitter, 1.0), seen(Puff::Mist, 0.6)] },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fourth::{objects, words};
    use crate::sizes;

    /// A word that is forgotten here is a hole in somebody's match.
    #[test]
    fn everybody_and_everything_has_a_word() {
        for &kind in Settler::ALL {
            let goes_or_floats = matches!(kind, Settler::Donkey | Settler::WhiteflaggedDonkey | Settler::Ferry | Settler::CargoShip) || kind.is_machine();
            assert_eq!(words::trade(person(kind)).is_none(), goes_or_floats, "{kind:?}");
        }
        for &kind in Building::ALL {
            let house = words::house(building(kind));
            assert!(house.is_some_and(|house| sizes::third(house).is_some()), "{kind:?}");
            assert!(words::monument(tribe(People::Roman), building(kind)).is_none());
        }
        for &one in Good::ALL {
            assert_eq!(words::ware(good(one)).is_none(), one == Good::NoMaterial, "{one:?}");
        }
        for &people in People::ALL {
            assert!(words::monuments(tribe(people)).is_empty());
        }
        let peoples: std::collections::BTreeSet<_> = People::ALL.iter().map(|people| words::folk(tribe(*people))).collect();
        assert_eq!(peoples.len(), 4);
    }

    #[test]
    fn movements_say_what_is_done() {
        let doing = |kind, action| words::movement(movement(kind, action)).doing;
        assert_eq!(doing(Settler::Lumberjack, Action::Action1), Some(Doing::Chop));
        assert_eq!(doing(Settler::Bearer, Action::Walking), None);
        assert_eq!(doing(Settler::Gong, Action::Action1), Some(Doing::Shoot));
        assert_eq!(doing(Settler::Farmer, Action::Action2), Some(Doing::Sow));
        assert_eq!(doing(Settler::Gong, Action::HomelessIdle), Some(Doing::Idle(0)));
        assert_eq!(words::rank(person(Settler::PikemanL3)), 3);
    }

    /// Whatever may be told of the land has a look, and nothing else's.
    #[test]
    fn all_that_grows_and_lies_is_known() {
        let mut things: Vec<Thing> = (0..TREES).flat_map(|kind| [Thing::Tree(kind, 0.2), Thing::Tree(kind, 1.0), Thing::Felled(kind, 0.5), Thing::Burning(kind)]).collect();
        things.extend((0..=12).map(Thing::Stone));
        things.extend([None, Some(0.1), Some(1.0)].into_iter().flat_map(|far| [Thing::Corn(far), Thing::Rice(far), Thing::Wine(far)]));
        things.extend([None, Some(Resource::Coal), Some(Resource::Sulfur), Some(Resource::Gems)].map(|found| Thing::Sign(found, 0.5)));
        things.push(Thing::Hive);
        things.extend((0..=255).filter(|n| matches!(map_object(*n), Some(MapObject::Decoration(..)))).map(Thing::Lying));
        for thing in things {
            let (number, stage) = thing.told();
            assert_ne!(objects::object(number, stage), Shown::Unknown, "{thing:?}");
        }
        let (number, stage) = Thing::Sign(Some(Resource::IronOre), 1.0).told();
        assert_eq!(objects::object(number, stage), Shown::Sign(Found::Iron, 2));
        let (number, stage) = Thing::Felled(3, 0.01).told();
        assert!(matches!(objects::object(number, stage), Shown::Falls(_)));
        assert!(!objects::fires(Thing::Burning(3).told().0, "").is_empty());
        assert!(objects::files(Thing::Tree(0, 1.0).told().0).any(|file| file == "stump"));
    }

    /// The ground of every kind is the one that the map file's number has.
    #[test]
    fn grounds_have_the_numbers_of_the_maps() {
        for number in 0..=255 {
            if let Some(landscape) = Landscape::from_map_id(number) {
                assert_eq!(ground(landscape), number, "{landscape:?}");
            }
        }
        for &landscape in Landscape::ALL {
            assert!(crate::maps::numbered(ground(landscape)).is_some(), "{landscape:?}");
        }
    }

    #[test]
    fn spells_are_seen() {
        for event in [Event::Collapse, Event::Blow, Event::Magic, Event::Spell(114), Event::Spell(127), Event::Spell(3)] {
            assert!(!words::effect(event.told()).is_empty(), "{event:?}");
        }
    }
}
