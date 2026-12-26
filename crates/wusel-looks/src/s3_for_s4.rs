// SPDX-License-Identifier: GPL-3.0-or-later

//! What is the same in The Settlers IV and III: which building, settler, good and movement of a
//! people of Settlers III shows one of Settlers IV. Tables only; the engine's scene of Settlers IV
//! draws them.
//!
//! Both games tell the same story with the same trades, so nearly everything has its counterpart.
//! What a tribe of Settlers IV makes that no other one does (its drink, the crop for it, its
//! special fighters) becomes what the people of Settlers III makes in its place. Where Settlers III
//! has nothing at all there is a stand-in; [`stand_ins`] lists them.
//!
//! A people of Settlers III that is a tribe of Settlers IV itself has some things more, which are
//! numbered after the original's ([`own`]).

pub mod figures;
pub mod fit;

use std::sync::LazyLock;
use wusel_drawings::{self as drawings, Growth, Kind as Own, Manner, art};
use wusel_formats::defines::{self, BUILDING_TYPES, GOODS, MAP_OBJECT_TYPES, SETTLER_JOB_PARTS_ANIMATIONS, SETTLER_TYPES};
use wusel_formats::own;
use wusel_formats_s3::contents::{Action, Building, Direction, Good, People, Settler};
use wusel_view_s3::look::{Crop, CropPhase, NatureInfo};

/// A building of Settlers III: a drawing of our own where there is one, else `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct House {
    pub kind: Building,
    pub own: Option<Own>,
}

/// Who makes the drink, where, and what it is.
pub(crate) fn drink(people: People) -> (Building, Settler, Good) {
    match people {
        People::Roman => (Building::Winegrower, Settler::Winegrower, Good::Wine),
        People::Egyptian => (Building::Brewery, Settler::Brewer, Good::Keg),
        People::Asian => (Building::Distillery, Settler::Distiller, Good::Liquor),
        People::Amazon => (Building::MeadBrewery, Settler::MeadBrewer, Good::Mead),
    }
}

/// The same for what the drink is made of.
pub(crate) fn crop(people: People) -> (Building, Settler, Good) {
    match people {
        // (they press the grapes themselves, and beer is made of corn)
        People::Roman | People::Egyptian => (Building::Farm, Settler::Farmer, Good::Crop),
        People::Asian => (Building::RiceFarm, Settler::RiceFarmer, Good::Rice),
        People::Amazon => (Building::Beekeeping, Settler::Beekeeper, Good::Honey),
    }
}

/// Settlers IV by the number of the building. `None`: Settlers III has nothing like it (the
/// ornaments, the houses of the Dark Tribe).
pub fn building(btype: u16, people: People) -> Option<House> {
    use Building as B;
    let name = own::name(BUILDING_TYPES, own::BUILDING_TYPES, i32::from(btype))?.strip_prefix("BUILDING_")?;
    let mut own = None;
    let kind = match name {
        "WOODCUTTERHUT" => B::Lumberjack,
        "FORESTERHUT" => B::Forester,
        "SAWMILL" => B::Sawmill,
        "STONECUTTERHUT" => B::Stonecutter,
        "WATERWORKHUT" => B::Waterworks,
        "FISHERHUT" => B::Fisher,
        "HUNTERHUT" => {
            own = Some(Own::Hunter);
            B::Fisher
        }
        "SLAUGHTERHOUSE" => B::Slaughterhouse,
        "MILL" => B::Mill,
        "BAKERY" => B::Baker,
        "GRAINFARM" => B::Farm,
        "ANIMALRANCH" => B::PigFarm,
        "DONKEYRANCH" => B::DonkeyFarm,
        // stone comes from rocks only; gems are not needed here
        "STONEMINE" => {
            own = Some(Own::Stonemine);
            match people {
                People::Egyptian | People::Amazon => B::Gemsmine,
                People::Roman | People::Asian => B::Goldmine,
            }
        }
        "IRONMINE" => B::Ironmine,
        "GOLDMINE" => B::Goldmine,
        "COALMINE" => B::Coalmine,
        "SULFURMINE" => match people {
            People::Asian | People::Amazon => B::Sulfurmine,
            People::Roman | People::Egyptian => {
                own = Some(Own::SulfurMine);
                B::Coalmine
            }
        },
        "SMELTGOLD" => B::Goldmelt,
        "SMELTIRON" => B::Ironmelt,
        "TOOLSMITH" => B::Toolsmith,
        "WEAPONSMITH" => B::Weaponsmith,
        "VEHICLEHALL" => B::MachineHall,
        "BARRACKS" | "TRAININGCENTER" => B::Barrack,
        "CHARCOALMAKER" => {
            own = (people != People::Roman).then_some(Own::Charburner);
            B::CharcoalBurner
        }
        "HEALERHUT" => B::Hospital,
        "AMMOMAKERHUT" | "GUNPOWDERMAKERHUT" => {
            own = (people != People::Asian).then_some(Own::AmmoMaker);
            match people {
                People::Asian => B::PowderMaker,
                People::Amazon => B::Laboratory,
                People::Roman | People::Egyptian => B::Weaponsmith,
            }
        }
        "MARKETPLACE" => B::MarketPlace,
        "STORAGEAREA" => B::Stock,
        "VINYARD" | "TEQUILAMAKERHUT" | "MEADMAKERHUT" | "SUNFLOWEROILMAKERHUT" => drink(people).0,
        "AGAVEFARMERHUT" | "BEEKEEPERHUT" | "SUNFLOWERFARMERHUT" => {
            own = matches!(people, People::Roman | People::Egyptian).then_some(Own::DrinkFarm);
            crop(people).0
        }
        "BREWERY" => B::Brewery,
        "RICEFARM" => B::RiceFarm,
        "DISTILLERY" => B::Distillery,
        "LABORATORY" => B::Laboratory,
        "RESIDENCESMALL" => B::SmallLivinghouse,
        "RESIDENCEMEDIUM" => B::MediumLivinghouse,
        "RESIDENCEBIG" => B::BigLivinghouse,
        "SMALLTEMPLE" => B::Temple,
        "BIGTEMPLE" => B::BigTemple,
        "LOOKOUTTOWER" => B::LookoutTower,
        "GUARDTOWERSMALL" => B::Tower,
        "GUARDTOWERBIG" => B::BigTower,
        "CASTLE" => B::Castle,
        // the letters are the directions the water can lie in
        n if n.strip_prefix("SHIPYARD").is_some_and(|l| l.len() <= 1) => B::Dockyard,
        n if n.strip_prefix("PORT").is_some_and(|l| l.len() <= 1) => B::Harbor,
        // an ornament is one of our own, or stays as it is
        n => {
            let ornament = Own::Ornament(n.strip_prefix("EYECATCHER")?.parse().ok()?);
            art(ornament, manner(people))?;
            own = Some(ornament);
            B::Stock
        }
    };
    Some(House { kind, own })
}

/// In whose manner our own drawings for a people are.
pub fn manner(people: People) -> Manner {
    match people {
        People::Roman => Manner::S3Romans,
        People::Egyptian => Manner::S3Egyptians,
        People::Asian => Manner::S3Asians,
        People::Amazon => Manner::S3Amazons,
    }
}

/// Where the threshold of one of our own drawings is, in pixels from its point.
pub fn own_door(own: Own, people: People) -> Option<[f32; 2]> {
    Some(art(own, manner(people))?.yard?.door.map(f32::from))
}

/// What somebody grows on the fields around his farm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plant {
    Theirs(NatureInfo),
    /// One of our own drawings: that people grows nothing for its drink but corn.
    Ours(drawings::Crop, Growth),
}

/// A plant or hive of Settlers IV by the number of its object and its stage there: 0 to 2 while it
/// grows, 3 when it is ripe, then cut and rotten. `None`: it is neither.
pub fn plant(object: u16, stage: u8, people: People) -> Option<Plant> {
    let name = defines::name(MAP_OBJECT_TYPES, i32::from(object))?.strip_prefix("OBJECT_")?;
    let phase = match stage {
        0..=2 => CropPhase::Growing(f32::from(stage + 1) / 4.0),
        3 => CropPhase::Ripe,
        _ => CropPhase::Harvested,
    };
    let crop = |crop| Some(Plant::Theirs(NatureInfo::Crop { crop, phase }));
    match (name, people) {
        ("WHEAT1" | "WHEAT2", _) => crop(Crop::Corn),
        // the Romans of both games have vines at the house where they press the grapes
        ("GRAPE", People::Roman) => crop(Crop::Wine),
        ("GRAPE" | "AGAVE" | "SUNFLOWER" | "HIVE", _) => match people {
            People::Roman | People::Egyptian => {
                let growth = match stage {
                    // (four pictures for three stages)
                    0..=2 => Growth::Growing([0, 1, 3][stage as usize]),
                    3 => Growth::Ripe,
                    _ => Growth::Harvested,
                };
                Some(Plant::Ours(drawings::Crop::of(manner(people))?, growth))
            }
            People::Asian => crop(Crop::Rice),
            People::Amazon => {
                let fill = [0, 1, 1, 2].get(stage as usize).copied().unwrap_or(0);
                Some(Plant::Theirs(NatureInfo::Hive { fill }))
            }
        },
        _ => None,
    }
}

fn good_name(number: u8) -> Option<&'static str> {
    own::name(GOODS, own::GOODS, i32::from(number))?.strip_prefix("GOOD_")
}

/// A good as it lies on a stack or is carried, by its number in Settlers IV.
pub fn good(number: u8, people: People) -> Option<Good> {
    good_named(good_name(number)?, people)
}

/// The good that a people has in the place of one of Settlers IV, if it is another one: what they
/// drink and what they make it of, the weapon of their fighter and what their machine shoots.
pub fn other_good(number: u8, people: People) -> Option<Good> {
    let name = good_name(number)?;
    let other = match name {
        "BEER" | "RICE" | "LIQUOR" => true,
        "AGAVE" | "SUNFLOWER" | "HONEY" | "MEAD" | "TEQUILA" | "SUNFLOWEROIL" => true,
        "WINE" => people != People::Roman,
        "GOAT" | "SHEEP" | "GOOSE" => true,
        "AMMO" | "GUNPOWDER" | "EXPLOSIVEARROW" | "ARMOR" | "BATTLEAXE" | "BLOWGUN" | "BACKPACKCATAPULT" => true,
        "SLING" | "FIRELANCE" | "NET" | "BOLT" => true,
        _ => false,
    };
    good_named(name, people).filter(|_| other)
}

fn good_named(name: &str, people: People) -> Option<Good> {
    Some(match name {
        // mead and honey belong together; whoever drinks something else has something else here
        "AGAVE" | "SUNFLOWER" | "HONEY" => match people {
            People::Roman => Good::Grapes,
            _ => crop(people).2,
        },
        "WINE" | "MEAD" | "TEQUILA" | "SUNFLOWEROIL" => drink(people).2,
        "BEER" => Good::Keg,
        "RICE" => Good::Rice,
        "LIQUOR" => Good::Liquor,
        "BOLT" => Good::BallistaAmmo,
        "SLING" => Good::Sling,
        "FIRELANCE" => Good::FireLance,
        "NET" => Good::Net,
        "AMMO" | "GUNPOWDER" | "EXPLOSIVEARROW" => match people {
            People::Roman => Good::CatapultAmmo,
            People::Egyptian => Good::BallistaAmmo,
            People::Asian => Good::GunPowder,
            People::Amazon => Good::FirePots,
        },
        // what their fighter hits, or heals, with
        "ARMOR" | "BATTLEAXE" | "BLOWGUN" | "BACKPACKCATAPULT" => match people {
            People::Roman => Good::Standard,
            People::Egyptian => Good::Sling,
            People::Asian => Good::FireLance,
            People::Amazon => Good::Net,
        },
        "AXE" => Good::Axe,
        "BOARD" => Good::Plank,
        "BOW" => Good::Bow,
        "BREAD" => Good::Bread,
        "COAL" => Good::Coal,
        "FISH" => Good::Fish,
        "FLOUR" => Good::Flour,
        "GOAT" | "PIG" | "SHEEP" | "GOOSE" => Good::Pig,
        "GOLDBAR" => Good::Gold,
        "GOLDORE" => Good::Goldore,
        "GRAIN" => Good::Crop,
        "HAMMER" => Good::Hammer,
        "IRONBAR" => Good::Iron,
        "IRONORE" => Good::Ironore,
        "LOG" => Good::Trunk,
        "MEAT" => Good::Meat,
        "PICKAXE" => Good::Pick,
        "ROD" => Good::Fishingrod,
        "SAW" => Good::Saw,
        "SCYTHE" => Good::Scythe,
        "SHOVEL" => Good::Blade,
        "STONE" => Good::Stone,
        "SULFUR" => Good::Sulfur,
        "SWORD" => Good::Sword,
        "WATER" => Good::Water,
        _ => return None,
    })
}

/// Who shows a settler, by his number in Settlers IV. `None`: nobody (the Dark Tribe's servants,
/// the souls of the dead).
pub fn settler(stype: u16, people: People) -> Option<Settler> {
    use Settler as S;
    let name = own::name(SETTLER_TYPES, own::SETTLER_TYPES, i32::from(stype))?.strip_prefix("SETTLER_")?;
    Some(match name {
        "CARRIER" => S::Bearer,
        "DIGGER" => S::Digger,
        "BUILDER" => S::Bricklayer,
        "WOODCUTTER" => S::Lumberjack,
        "STONECUTTER" => S::Stonecutter,
        "FORESTER" | "GARDENER" => S::Forester,
        "FARMERGRAIN" => S::Farmer,
        "FARMERANIMALS" => S::PigFarmer,
        "FISHER" => S::Fisherman,
        "WATERWORKER" => S::Waterworker,
        // in plain clothes and with a bow
        "HUNTER" => S::BowmanL1,
        "SAWMILLWORKER" => S::Sawmiller,
        "SMELTER" => S::Melter,
        "MINEWORKER" => S::Miner,
        "SMITH" => S::Smith,
        "MILLER" => S::Miller,
        "BAKER" => S::Baker,
        "BUTCHER" => S::Slaughterer,
        "SHIPYARDWORKER" => S::Dockworker,
        "HEALER" => S::Healer,
        "CHARCOALMAKER" => S::CharcoalBurner,
        "AMMOMAKER" => match people {
            People::Asian => S::PowderMaker,
            People::Amazon => S::Alchemist,
            People::Roman | People::Egyptian => S::Smith,
        },
        "VEHICLEMAKER" => S::MachineBuilder,
        "VINTNER" | "MEADMAKER" | "TEQUILAMAKER" | "SUNFLOWEROILMAKER" => drink(people).1,
        "BEEKEEPER" | "AGAVEFARMER" | "SUNFLOWERFARMER" => crop(people).1,
        "SWORDSMAN_01" => S::SwordsmanL1,
        "SWORDSMAN_02" => S::SwordsmanL2,
        "SWORDSMAN_03" => S::SwordsmanL3,
        "BOWMAN_01" => S::BowmanL1,
        "BOWMAN_02" => S::BowmanL2,
        "BOWMAN_03" => S::BowmanL3,
        // the third kind of soldiers
        "MEDIC_01" | "AXEWARRIOR_01" | "BLOWGUNWARRIOR_01" | "BACKPACKCATAPULTIST_01" => S::PikemanL1,
        "MEDIC_02" | "AXEWARRIOR_02" | "BLOWGUNWARRIOR_02" | "BACKPACKCATAPULTIST_02" => S::PikemanL2,
        "MEDIC_03" | "AXEWARRIOR_03" | "BLOWGUNWARRIOR_03" | "BACKPACKCATAPULTIST_03" => S::PikemanL3,
        "SLINGER_01" | "FIRELANCER_01" | "NETTHROWER_01" | "STANDARDBEARER_01" => S::PikemanL1,
        "SLINGER_02" | "FIRELANCER_02" | "NETTHROWER_02" | "STANDARDBEARER_02" => S::PikemanL2,
        "SLINGER_03" | "FIRELANCER_03" | "NETTHROWER_03" | "STANDARDBEARER_03" => S::PikemanL3,
        "BREWER" => S::Brewer,
        "RICEFARMER" => S::RiceFarmer,
        "DISTILLER" => S::Distiller,
        "ALCHEMIST" => S::Alchemist,
        "SQUADLEADER" => S::SwordsmanL3,
        "PRIEST" | "TEMPLE_SERVANT" => S::Mage,
        // who tears down what others built
        "SABOTEUR" => S::Digger,
        "PIONEER" => S::Pioneer,
        "THIEF" => S::Thief,
        "GEOLOGIST" => S::Geologist,
        "DONKEY" => S::Donkey,
        _ => return None,
    })
}

/// What a settler does in an animation of Settlers IV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deed {
    /// Walks or stands with something in his hands.
    Walk(&'static str),
    /// Picks it up, or puts it down.
    Take(&'static str),
    /// Works; with something.
    Work(Action, Good),
    /// Works in the clothes of another one, as this trade has no such pictures.
    As(Settler, Action, Good),
}

/// What the animations are called, by their beginning: the settler. Those of the soldiers have
/// their rank in it, that of the squad leader has none.
fn deed(name: &'static str) -> Option<Deed> {
    use Action::{Action1, Action2, Action3, HomelessIdle};
    use Deed::{As, Take, Walk, Work};
    use Good::NoMaterial;
    let (who, what) = name.split_once('_')?;
    if let Some(good) = what.strip_prefix("PICKUP") {
        return Some(Take(good.trim_start_matches('_')));
    }
    Some(match (who, what) {
        (_, "WALK" | "INVISIBLEWALK" | "STAND") => Walk(""),
        ("C", "DOWN_NONE") => Take(""),
        ("C", "IDLE1" | "IDLE2" | "IDLE3") => Walk(""),
        ("C", "STRIKE1" | "STRIKE2") => Work(HomelessIdle, NoMaterial),
        ("ST", "HACK") | ("D" | "B" | "SW" | "SYW" | "SME", "WORK") => Work(Action1, NoMaterial),
        ("WC", "CUT_TREE") => Work(Action1, NoMaterial),
        ("F", "PLANT_SMALLTREE") => Work(Action1, Good::Tree),
        ("GA", _) => Work(Action1, Good::Tree),
        ("FG", "SEED_PLANTS") => Work(Action2, NoMaterial),
        ("FG", "CUT_GRAIN") => Work(Action1, NoMaterial),
        ("FA", "FEED") => Work(Action1, Good::Basket),
        ("FI", "THROW_ROD") => Work(Action1, NoMaterial),
        ("FI", "WORK") => Work(Action2, NoMaterial),
        ("FI", "CATCH_FISH") => Work(Action3, NoMaterial),
        ("W", "GET_WATER") => Work(Action1, NoMaterial),
        ("H", "SHOOT") => Work(Action1, NoMaterial),
        ("S", "COOL_STEEL") => Work(Action2, NoMaterial),
        ("S", "WORK") => Work(Action1, NoMaterial),
        ("BA", "WORK_BREAD") => Work(Action1, Good::Bread),
        ("BA", "WORK_DOUGH") => Work(Action1, Good::WhiteBread),
        ("BA", "SHOVEL_UP") => Take("BREAD"),
        // there he only walks about
        ("VM", "WORK") => As(Settler::Dockworker, Action1, NoMaterial),
        ("V" | "AF", "WORK_PLANT" | "PLANT_SMALLAGAVE") => Work(Action1, Good::Plant),
        ("V", "FILL_GRAPE") => Take("WINE"),
        ("BK", "WORK") => Work(Action1, Good::EmptyBucket),
        ("AF", "WORK_MACHETE") => Work(Action1, Good::Rice),
        ("SFF", "WORK" | "WORK_WATER" | "WORK_PLANT") => Work(Action1, Good::Plant),
        ("HE", "CONJURE") => Work(Action1, NoMaterial),
        ("PR", "CASTSPELL" | "DUEL") | ("TS", "WORK" | "ANIM") => Work(Action1, NoMaterial),
        ("SA", "GET_AXE" | "GET_PICKAXE" | "GET_SHOVEL") => Take(""),
        ("SA", _) => Work(Action1, NoMaterial),
        ("P", "SHOVEL" | "WORK") => Work(Action1, NoMaterial),
        ("TH", "WALK_GOOD") => Walk(""),
        ("TH", "STEAL" | "DROP_GOOD") => Take(""),
        ("G", "WORK") => Work(Action1, NoMaterial),
        ("G", "SEARCH") => Work(Action2, NoMaterial),
        ("DONKEY", "WALK_EMPTYBASKET" | "DROP_GOODS") => Walk(""),
        ("DONKEY", "WALK_FULLBASKET") => Walk("LOAD"),
        // the basket of the miners
        ("M", _) if what.starts_with("PUSHIN_") => Walk("BASKET"),
        ("M", _) if what.starts_with("PUSHOUT_") => Walk(&what["PUSHOUT_".len()..]),
        ("M", _) if what.starts_with("TIP_") => Take(&what["TIP_".len()..]),
        // soldiers
        (_, "PUTAWAY_BOW") => Walk(""),
        (_, "FIGHT" | "SHOOT" | "THROW_STONE" | "HEAL") => Work(Action1, NoMaterial),
        (_, _) if what.starts_with("WALK_") => Walk(&what["WALK_".len()..]),
        _ => return None,
    })
}

static DEEDS: LazyLock<Vec<Option<Deed>>> =
    LazyLock::new(|| SETTLER_JOB_PARTS_ANIMATIONS.iter().map(|&(_, name)| deed(name)).collect());

/// What an animation calls the things in it: goods, and some that are none.
fn held(name: &str, kind: Settler, people: People) -> Good {
    match name {
        "" => Good::NoMaterial,
        "TREE" => Good::Tree,
        "SEED" | "PLANT" | "SMALL_PLANT" | "SMALLAGAVE" => Good::Plant,
        "BASKET" | "EMPTY_FOOD" | "GRAPE" | "EMPTYGRAPE" => Good::Basket,
        "FULL_FOOD" => Good::Crop,
        "EMPTY_WATER" | "EMPTYHONEY" | "BEEHIVE" => Good::EmptyBucket,
        "FULL_WATER" => Good::Water,
        "ANIMAL" => Good::Pig,
        "GLOWSTEEL" => Good::Iron,
        "STEEL" => Good::Sword,
        "DOUGH" => Good::WhiteBread,
        // (the baker's, not the diggers')
        "SHOVEL" if kind == Settler::Baker => Good::Blade,
        "FIRSTGOOD" => Good::Coal,
        "SECONDGOOD" => Good::Sulfur,
        "THIRDGOOD" => Good::Iron,
        "OIL" => drink(people).2,
        // whatever a donkey carries: only that it does
        "LOAD" => Good::Plank,
        _ => good_named(name, people).unwrap_or(Good::NoMaterial),
    }
}

/// How far a settler is with what he does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// On his way to another point.
    pub moving: bool,
    /// Part of the two steps that make one round of walking, 0 to 1.
    pub steps: f32,
    /// Part of the animation, 0 to 1.
    pub done: f32,
    /// The animation runs (else he stands about).
    pub works: bool,
    /// He puts down what the animation shows in his hands.
    pub down: bool,
}

/// What to draw for a settler: the settler of Settlers III, what he does and with what.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub kind: Settler,
    pub action: Action,
    pub good: Good,
    pub progress: f32,
}

/// `anim`: his animation in Settlers IV by its number, 0 for none; `carrying`: the number of the
/// good that a carrier has.
pub fn pose(stype: u16, anim: u16, carrying: u8, people: People, at: Moment) -> Option<Pose> {
    let kind = settler(stype, people)?;
    let deed = DEEDS.get(anim as usize).copied().flatten().unwrap_or(Deed::Walk(""));
    let carried = || match carrying {
        0 => Good::NoMaterial,
        n => good(n, people).unwrap_or(Good::NoMaterial),
    };
    // hunters bring meat home; bowmen cannot
    let kind = match deed {
        Deed::Walk("MEAT") | Deed::Take("MEAT" | "ANIMAL") if kind == Settler::BowmanL1 => Settler::Slaughterer,
        _ => kind,
    };
    let stands = |good| match at.moving {
        true => Pose { kind, action: Action::Walking, good, progress: at.steps },
        false => Pose { kind, action: Action::NoAction, good, progress: 0.0 },
    };
    let bearer = matches!(kind, Settler::Bearer | Settler::Donkey);
    Some(match deed {
        Deed::Walk(name) if bearer && name.is_empty() => stands(carried()),
        Deed::Walk(name) => stands(held(name, kind, people)),
        // who takes something bends down with empty hands
        Deed::Take(name) if at.works && !at.moving => {
            let good = if name.is_empty() && bearer { carried() } else { held(name, kind, people) };
            let (before, after) = if at.down { (good, Good::NoMaterial) } else { (Good::NoMaterial, good) };
            let twice = at.done.clamp(0.0, 0.999) * 2.0;
            match twice < 1.0 {
                true => Pose { kind, action: Action::BendDown, good: before, progress: twice },
                false => Pose { kind, action: Action::RaiseUp, good: after, progress: twice - 1.0 },
            }
        }
        Deed::Work(action, good) if at.works && !at.moving => Pose { kind, action, good, progress: at.done },
        Deed::As(kind, action, good) if at.works && !at.moving => Pose { kind, action, good, progress: at.done },
        Deed::Take(_) | Deed::Work(..) | Deed::As(..) => stands(Good::NoMaterial),
    })
}

/// The machine of war of a people.
pub fn machine(people: People) -> Settler {
    match people {
        People::Roman => Settler::Catapult,
        People::Egyptian => Settler::Ballista,
        People::Asian => Settler::Cannon,
        People::Amazon => Settler::Gong,
    }
}

/// The directions of Settlers IV: clockwise from the east.
pub fn direction(dir: u8) -> Direction {
    use Direction::*;
    [East, SouthEast, SouthWest, West, NorthWest, NorthEast][dir as usize % 6]
}

/// The number of a tribe of Settlers III.
pub fn people(tribe: u8) -> Option<People> {
    People::ALL.get(tribe as usize).copied()
}

/// Something of Settlers IV that a people of Settlers III shows with a picture made for something
/// else, as nobody has drawn one of its own yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandIn {
    /// As Settlers IV calls it.
    pub what: String,
    pub people: People,
    /// What is seen instead.
    pub shown: String,
}

/// People without a picture of their own, and what shows them until there is one: for all
/// four peoples, or for some. (The medics stand for the fighters of all tribes, in three ranks, the
/// beekeepers for all who grow something for a drink.)
const FIGURES: [(&str, &[People], &str); 13] = {
    use People::*;
    const ALL: &[People] = &[Roman, Egyptian, Asian, Amazon];
    [
        ("SETTLER_HUNTER", ALL, "a bowman; a slaughterer brings the meat home"),
        ("SETTLER_CHARCOALMAKER", &[Egyptian, Asian, Amazon], "the charcoal burner of the Romans"),
        ("SETTLER_AMMOMAKER", &[Roman, Egyptian], "a smith"),
        ("SETTLER_AMMOMAKER", &[Amazon], "an alchemist"),
        ("SETTLER_BEEKEEPER", &[Roman, Egyptian], "a farmer"),
        ("SETTLER_VEHICLEMAKER", ALL, "a settler without tools"),
        ("SETTLER_SABOTEUR", ALL, "a digger"),
        ("SETTLER_GARDENER", ALL, "a forester"),
        ("SETTLER_SQUADLEADER", ALL, "a swordsman of the third rank"),
        ("SETTLER_TEMPLE_SERVANT", ALL, "a mage"),
        ("SETTLER_MEDIC_01", ALL, "pikemen"),
        ("trade cart", ALL, "the one of the tribe of Settlers IV"),
        ("warship", ALL, "a cargo ship with a machine of war on it"),
    ]
};

/// Every stand-in that is used now: a building or a figure goes from this list as soon as
/// [`wusel_drawings`] has a drawing for the people.
pub fn stand_ins() -> Vec<StandIn> {
    let mut all = Vec::new();
    for &people in People::ALL {
        let drawn = |own| art(own, manner(people)).is_some();
        for &(n, name) in BUILDING_TYPES.iter().filter(|b| b.0 > 0) {
            let shown = match building(n as u16, people) {
                Some(House { kind, own: Some(own) }) if !drawn(own) => format!("{kind:?}"),
                None if name.contains("EYECATCHER") => "the one of the tribe of Settlers IV".into(),
                _ => continue,
            };
            all.push(StandIn { what: name.into(), people, shown });
        }
        let figures = FIGURES.iter().filter(|f| f.1.contains(&people) && figures::drawn(f.0, people).is_none());
        all.extend(figures.map(|f| StandIn { what: f.0.into(), people, shown: f.2.into() }));
        // the same thing for two goods of a tribe is a stand-in for one of them
        let own = |name: &str| good_named(name.strip_prefix("GOOD_")?, people);
        let kinds: [(&str, &[Good]); 3] = [
            ("GOOD_ARMOR", &[Good::Spear, Good::Sword, Good::Bow]),
            ("GOOD_AMMO", &[Good::Stone, Good::Sulfur, Good::Coal]),
            ("GOOD_AGAVE", if people == People::Roman { &[Good::Crop] } else { &[] }),
        ];
        let powder = |what, good| what == "GOOD_AMMO" && people != People::Asian && good == Good::GunPowder;
        all.extend(kinds.into_iter().filter_map(|(what, others)| {
            let good = own(what)?;
            let stands_in = others.contains(&good) || powder(what, good);
            stands_in.then(|| StandIn { what: what.into(), people, shown: format!("{good:?}") })
        }));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(list: &'static [(i32, &'static str)], name: &str) -> u16 {
        wusel_formats::defines::value(list, name).unwrap_or_else(|| panic!("{name}")) as u16
    }

    #[test]
    fn every_building_to_build_has_a_picture() {
        for people in People::ALL.iter().copied() {
            for &(n, name) in BUILDING_TYPES.iter().filter(|b| b.0 > 0) {
                let nothing = [
                    "EYECATCHER", "MUSHROOMFARM", "DARKTEMPLE", "FORTRESS", "MANACOPTERHALL", "LANDSCAPEMAKERHUT",
                ];
                let found = building(n as u16, people);
                // (an ornament that somebody has drawn)
                let drawn = found.is_some_and(|h| matches!(h.own, Some(Own::Ornament(_))));
                assert_eq!(found.is_some(), drawn || !nothing.iter().any(|b| name.contains(b)), "{name}");
            }
        }
        assert!(own::BUILDING_TYPES.iter().all(|b| building(b.0 as u16, People::Asian).is_some()));
        assert!(own::SETTLER_TYPES.iter().all(|s| settler(s.0 as u16, People::Asian).is_some()));
        let of = |name, people| building(number(BUILDING_TYPES, name), people).unwrap().kind;
        assert_eq!(of("BUILDING_SHIPYARDC", People::Asian), Building::Dockyard);
        assert_eq!(of("BUILDING_PORT", People::Asian), Building::Harbor);
        assert_eq!(of("BUILDING_SUNFLOWEROILMAKERHUT", People::Egyptian), Building::Brewery);
        assert_eq!(of("BUILDING_BEEKEEPERHUT", People::Amazon), Building::Beekeeping);
    }

    #[test]
    fn fields_belong_to_the_farm() {
        let at = |name, stage, people| plant(number(MAP_OBJECT_TYPES, name), stage, people);
        for people in People::ALL.iter().copied() {
            for stage in 0..=5 {
                let corn = at("OBJECT_WHEAT2", stage, people);
                assert!(matches!(corn, Some(Plant::Theirs(NatureInfo::Crop { crop: Crop::Corn, .. }))), "{people:?} {stage}");
                for name in ["OBJECT_GRAPE", "OBJECT_AGAVE", "OBJECT_SUNFLOWER", "OBJECT_HIVE"] {
                    assert!(at(name, stage, people).is_some(), "{people:?} {name} {stage}");
                }
            }
            assert_eq!(at("OBJECT_TREE01A", 3, people), None);
        }
        let ripe = |crop| Some(Plant::Theirs(NatureInfo::Crop { crop, phase: CropPhase::Ripe }));
        assert_eq!(at("OBJECT_GRAPE", 3, People::Roman), ripe(Crop::Wine));
        assert_eq!(at("OBJECT_SUNFLOWER", 3, People::Asian), ripe(Crop::Rice));
        assert_eq!(at("OBJECT_AGAVE", 2, People::Roman), Some(Plant::Ours(drawings::Crop::Vine, Growth::Growing(3))));
        assert_eq!(at("OBJECT_AGAVE", 4, People::Egyptian), Some(Plant::Ours(drawings::Crop::Barley, Growth::Harvested)));
        assert_eq!(at("OBJECT_HIVE", 3, People::Amazon), Some(Plant::Theirs(NatureInfo::Hive { fill: 2 })));
    }

    #[test]
    fn every_good_lies_somewhere() {
        for people in People::ALL.iter().copied() {
            for &(n, name) in GOODS.iter().chain(own::GOODS).filter(|g| g.0 > 0) {
                let good = good(n as u8, people).unwrap_or_else(|| panic!("{name}"));
                let has = good.stack(1).is_some() || Good::GUESTS.contains(&good);
                assert!(has, "{name}: {good:?} has no stack");
            }
        }
    }

    #[test]
    fn every_movement_is_known() {
        let dark = ["LS", "DG", "MF", "SHM", "SS", "MCM", "A01", "A02", "A03", "DUMMY"];
        for &(n, name) in SETTLER_JOB_PARTS_ANIMATIONS {
            let who = name.split('_').next().unwrap();
            assert!(dark.contains(&who) || DEEDS[n as usize].is_some(), "{name}");
        }
        for &(n, name) in SETTLER_TYPES.iter().filter(|s| s.0 > 0) {
            let nobody = ["ANGEL", "DARKGARDENER", "MUSHROOM", "SHAMAN", "SLAVED", "MANACOPTER", "LANDSCAPER"];
            let expected = !nobody.iter().any(|b| name.contains(b));
            assert_eq!(settler(n as u16, People::Roman).is_some(), expected, "{name}");
        }
    }

    #[test]
    fn a_carrier_and_a_woodcutter() {
        let who = |name| number(SETTLER_TYPES, name);
        let anim = |name| number(SETTLER_JOB_PARTS_ANIMATIONS, name);
        let log = number(GOODS, "GOOD_LOG") as u8;
        let still = Moment { moving: false, steps: 0.0, done: 0.25, works: true, down: false };
        let walks = Moment { moving: true, steps: 0.75, ..still };
        let carrier = |anim, carrying, at| pose(who("SETTLER_CARRIER"), anim, carrying, People::Egyptian, at).unwrap();
        let p = carrier(anim("C_WALK_LOG"), log, walks);
        assert_eq!((p.action, p.good, p.progress), (Action::Walking, Good::Trunk, 0.75));
        // without an animation of his own: what he has
        assert_eq!(carrier(0, log, walks).good, Good::Trunk);
        assert_eq!(carrier(0, 0, Moment { works: false, ..still }).action, Action::NoAction);
        // he bends down with empty hands and comes up with the log, or the other way round
        let cutter = |at| pose(who("SETTLER_WOODCUTTER"), anim("WC_PICKUP_LOG"), 0, People::Asian, at).unwrap();
        let (first, then) = (cutter(still), cutter(Moment { done: 0.75, ..still }));
        assert_eq!((first.action, first.good, first.progress), (Action::BendDown, Good::NoMaterial, 0.5));
        assert_eq!((then.action, then.good, then.progress), (Action::RaiseUp, Good::Trunk, 0.5));
        let down = cutter(Moment { down: true, ..still });
        assert_eq!((down.action, down.good), (Action::BendDown, Good::Trunk));
        let chops = pose(who("SETTLER_WOODCUTTER"), anim("WC_CUT_TREE"), 0, People::Asian, still).unwrap();
        assert_eq!((chops.kind, chops.action), (Settler::Lumberjack, Action::Action1));
        // a hunter with his prey
        let meat = pose(who("SETTLER_HUNTER"), anim("H_WALK_MEAT"), 0, People::Roman, walks).unwrap();
        assert_eq!((meat.kind, meat.good), (Settler::Slaughterer, Good::Meat));
    }

    /// `cargo test -p wusel-looks stand_ins -- --nocapture` prints what is still to be drawn.
    #[test]
    fn stand_ins_are_listed_until_somebody_draws_them() {
        let all = stand_ins();
        for &people in People::ALL {
            println!("{people:?}:");
            for s in all.iter().filter(|s| s.people == people) {
                println!("  {} ({})", s.what, s.shown);
            }
        }
        // nothing waits for a drawing, and nothing may be added to the list unnoticed
        assert!(all.is_empty(), "{all:?}");
        let count = |what: &str, people| all.iter().filter(|s| s.what == what && s.people == people).count();
        // the Romans' hunter is drawn, the others' are if they are not in the list
        assert_eq!(count("BUILDING_HUNTERHUT", People::Roman), 0);
        for &people in People::ALL {
            let drawn = art(Own::Stonemine, manner(people)).is_some();
            assert_eq!(count("BUILDING_STONEMINE", people), usize::from(!drawn));
            // what Settlers III has itself is none
            assert_eq!(count("BUILDING_SAWMILL", people), 0);
        }
        assert_eq!(count("BUILDING_CHARCOALMAKER", People::Roman), 0);
    }

    #[test]
    fn panels_show_what_a_people_drinks() {
        let good = |name: &str| GOODS.iter().find(|g| g.1 == name).map(|g| g.0 as u8).unwrap();
        assert_eq!(other_good(good("GOOD_WINE"), People::Roman), None);
        assert_eq!(other_good(good("GOOD_WINE"), People::Egyptian), Some(Good::Keg));
        assert_eq!(other_good(good("GOOD_TEQUILA"), People::Asian), Some(Good::Liquor));
        assert_eq!(other_good(good("GOOD_BOARD"), People::Asian), None);
        assert_eq!(other_good(good("GOOD_HONEY"), People::Roman), Some(Good::Grapes));
        assert_eq!(other_good(good("GOOD_ARMOR"), People::Egyptian), Some(Good::Sling));
        assert_eq!(other_good(good("GOOD_AMMO"), People::Amazon), Some(Good::FirePots));
        // those that only the tribes of Settlers III have here
        let own = |name| own::GOODS.iter().find(|g| g.1 == name).unwrap().0 as u8;
        assert_eq!(other_good(own("GOOD_SLING"), People::Egyptian), Some(Good::Sling));
        assert_eq!(other_good(own("GOOD_FIRELANCE"), People::Asian), Some(Good::FireLance));
        assert_eq!(other_good(own("GOOD_NET"), People::Amazon), Some(Good::Net));
        assert_eq!(other_good(own("GOOD_BOLT"), People::Egyptian), Some(Good::BallistaAmmo));
    }

    #[test]
    fn directions_go_round_clockwise() {
        assert_eq!(direction(0), Direction::East);
        assert_eq!(direction(2), Direction::SouthWest);
        assert_eq!(direction(5), Direction::NorthEast);
    }
}
