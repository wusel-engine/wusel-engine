// Copyright (c) 2026 Marian (meue)
//
// The numbers come from monoSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2:
// data/production.json, data/military.json, data/magic.json and data/start.json
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The balancing of monoSettlers, another remake of The Settlers III, as another
//! base of the table of numbers: [`Options::mono_economy`] and
//! [`Options::mono_military`] choose it. [`Options::fast_trails`] is a rule of its own there:
//! on a trail everybody walks 1.2 times as fast. Trails are the same here and there (7 steps
//! of carriers instead of 6, and they grow over after 3 to 5 minutes); only that nobody
//! looks for them on the way.
//!
//! The lists have what differs, by the names of [`crate::numbers::stats`]. What was measured in
//! the original (land of towers, strength by gold, bees, promotions, offerings, spells, shares,
//! armour of pikemen) is part of our rules, and here only where it is another number there.
//!
//! How the units go together: a step takes 400 ms there and 575 ms here. The time of
//! a workshop there is only the work inside, without a rest, and here it is
//! without the short things a worker does in a fixed time, so those are taken off. A
//! door here loses half of what a hit is worth. A height there is 1.8 of ours.

use crate::kinds::{Good, MovableKind};
use crate::numbers;
use crate::state::Options;
use wusel_stats::Changes;

type List = &'static [(&'static str, i32)];

/// Work, goods, ships and the start of a match.
#[rustfmt::skip]
const ECONOMY: List = &[
    // workshops
    ("sawmill.time", 6000), ("sawmill.pause", 100),
    ("mill.time", 4000),
    ("slaughterhouse.time", 5000), ("slaughterhouse.pause", 100),
    ("baker.time", 2000), ("baker.pause", 100),
    ("ironmelt.time", 8000),
    ("goldmelt.time", 8000),
    ("brewery.time", 10_000), ("brewery.pause", 100),
    ("distillery.time", 10_000), ("distillery.pause", 100),
    ("meadbrewery.time", 10_000), ("meadbrewery.pause", 100),
    ("powdermaker.time", 7000), ("powdermaker.pause", 100),
    ("charcoalburner.time", 8500), ("charcoalburner.pause", 100), ("charcoalburner.input.boards", 1),
    ("pigfarm.growth", 8000), ("pigfarm.pause", 100),
    ("toolsmith.time", 10_000), ("toolsmith.pause", 100),
    ("weaponsmith.time", 10_000), ("weaponsmith.pause", 100),
    ("bow.share", 70), ("spear.share", 45), ("weapons.stock", 8),
    // those who work outside
    ("lumberjack.time", 10_000), ("lumberjack.pause", 4000),
    ("stonecutter.time", 8000), ("stonecutter.pause", 4000),
    ("forester.time", 5000), ("forester.pause", 3000),
    ("fisher.time", 7000), ("fisher.pause", 6000),
    ("waterworks.time", 4000), ("waterworks.pause", 4000),
    ("farm.time", 4000), ("farm.time.plant", 4000), ("farm.pause", 4000),
    ("ricefarm.time", 4000), ("ricefarm.time.plant", 4000), ("ricefarm.pause", 4000),
    ("winegrower.time", 4000), ("winegrower.time.plant", 4000), ("winegrower.pause", 4000),
    // vines grow up to twice as fast on a slope there; here they stand nowhere else
    ("growth.trees", 150_000), ("growth.rice", 600_000), ("growth.wine", 300_000),
    // mines
    ("coalmine.pause", 10_000), ("ironmine.pause", 10_000), ("goldmine.pause", 10_000),
    ("gemsmine.pause", 10_000), ("sulfurmine.pause", 10_000),
    ("mines.favourite", 8), ("mines.other", 2), ("mines.free", 8), ("mines.stack", 4),
    ("mines.radius", 3), ("mines.full", 32),
    ("resources.ore", 47), ("resources.fish", 24),
    // who gets what
    ("weaponsmith.share.coal", 100), ("toolsmith.share.coal", 100), ("distillery.share.coal", 100),
    ("powdermaker.share.coal", 100), ("machinehall.share.coal", 100),
    ("dockyard.share.iron", 100), ("machinehall.share.iron", 100),
    ("charcoalburner.share.boards", 50), ("machinehall.share.stone", 100),
    ("pigfarm.share.grain", 75), ("brewery.share.grain", 75), ("donkeyfarm.share.grain", 25),
    ("brewery.share.water", 100), ("meadbrewery.share.water", 100), ("donkeyfarm.share.water", 35),
    ("meadbrewery.share.honey", 100), ("sulfurmine.share.honey", 100),
    ("sulfurmine.share.bread", 10), ("gemsmine.share.meat", 10), ("gemsmine.share.fish", 100),
    ("gold.stored", 1), ("gems.stored", 1), ("axe.stored", 1), ("pick.stored", 1), ("saw.stored", 1),
    ("hammer.stored", 1), ("blade.stored", 1), ("scythe.stored", 1), ("fishingrod.stored", 1),
    ("sword.stored", 1), ("bow.stored", 1), ("spear.stored", 1),
    // people
    ("bearers.kept", 30), ("settlers.lift", 200), ("mountains.step", 125),
    ("smalllivinghouse.pause", 1000), ("mediumlivinghouse.pause", 1000), ("biglivinghouse.pause", 1000),
    // building
    ("bricklayer.time", 1500), ("digger.time", 1060), ("sites.diggers", 3), ("buildings.gap", 1),
    ("geologist.radius", 10), ("geologist.time", 4600),
    // donkeys and ships
    ("donkeyfarm.meals", 0), ("donkeyfarm.time", 20_000), ("donkeyfarm.pause", 100), ("donkeyfarm.idle", 4),
    ("donkey.sight", 3),
    ("dockyard.time", 4000), ("dockyard.pause", 100),
    ("ferry.cost.boards", 6), ("ferry.cost.iron", 2), ("ferry.seats", 7), ("ferry.step", 500), ("ferry.sight", 16),
    ("cargoship.cost.boards", 8), ("cargoship.cost.iron", 3), ("cargoship.stacks", 3), ("cargoship.step", 500),
    ("cargoship.sight", 16),
    // the start
    ("miner.start.low", 4), ("miner.start.normal", 6), ("miner.start.high", 8),
    ("smith.start.low", 3), ("smith.start.normal", 4), ("smith.start.high", 5),
    ("bricklayer.start.low", 2), ("bricklayer.start.normal", 2), ("bricklayer.start.high", 2),
    ("digger.start.low", 2), ("digger.start.normal", 2), ("digger.start.high", 2),
    ("stonecutter.start.low", 1), ("stonecutter.start.normal", 1), ("stonecutter.start.high", 1),
    ("donkey.start.normal", 0), ("donkey.start.high", 0),
];

/// Soldiers, towers, specialists, machines of war and spells.
#[rustfmt::skip]
const MILITARY: List = &[
    ("swordsmanl1.health", 100), ("swordsmanl2.health", 130), ("swordsmanl3.health", 170),
    ("swordsmanl1.damage", 12), ("swordsmanl2.damage", 16), ("swordsmanl3.damage", 20),
    ("swordsmanl1.attack.time", 1000), ("swordsmanl2.attack.time", 1000), ("swordsmanl3.attack.time", 1000),
    ("swordsmanl1.step", 364), ("swordsmanl2.step", 364), ("swordsmanl3.step", 364),
    ("pikemanl1.health", 130), ("pikemanl2.health", 169), ("pikemanl3.health", 221),
    ("pikemanl1.damage", 9), ("pikemanl2.damage", 12), ("pikemanl3.damage", 15),
    ("pikemanl1.attack.time", 1000), ("pikemanl2.attack.time", 1000), ("pikemanl3.attack.time", 1000),
    ("pikemanl1.step", 381), ("pikemanl2.step", 381), ("pikemanl3.step", 381),
    ("bowmanl1.health", 80), ("bowmanl2.health", 104), ("bowmanl3.health", 136),
    ("bowmanl1.damage", 4), ("bowmanl2.damage", 5), ("bowmanl3.damage", 7),
    ("bowmanl1.attack.time", 1500), ("bowmanl2.attack.time", 1500), ("bowmanl3.attack.time", 1500),
    ("bowmanl1.range", 14), ("bowmanl2.range", 14), ("bowmanl3.range", 14),
    ("bowmanl1.range.min", 5), ("bowmanl2.range.min", 5), ("bowmanl3.range.min", 5),
    ("bowmanl1.range.tower", 24), ("bowmanl2.range.tower", 24), ("bowmanl3.range.tower", 24),
    ("bowmanl1.step", 400), ("bowmanl2.step", 400), ("bowmanl3.step", 400),
    ("soldiers.sight", 15),
    // towers; machines break them with 4, 7, 12 and 3 hits
    ("tower.door", 65), ("bigtower.door", 65), ("castle.door", 65), ("doors.calm", 5000), ("doors.mend", 30_000),
    ("tower.sight", 34), ("bigtower.sight", 34), ("castle.sight", 36), ("lookouttower.sight", 45),
    ("tower.health", 100), ("bigtower.health", 175), ("castle.health", 300), ("lookouttower.health", 75),
    ("buildings.mend", 2400),
    ("hospital.radius", 40), ("hospital.time", 2000), ("hospital.pause", 10_000),
    // specialists and priests
    ("geologist.health", 40),
    ("thief.health", 40), ("thief.sight", 26), ("thief.radius", 5), ("thief.step", 400), ("thief.step.loaded", 200),
    ("pioneer.health", 40), ("pioneer.radius", 10), ("pioneer.time", 2000), ("pioneer.step", 400),
    ("mage.health", 60), ("mage.time", 1500), ("mage.step", 400),
    // machines; what our halls have no place for is replaced by what they have
    ("catapult.cost.boards", 6), ("catapult.cost.stone", 6), ("catapult.cost.iron", 3), ("catapult.time", 45_000),
    ("ballista.cost.boards", 5), ("ballista.cost.iron", 6), ("ballista.cost.stone", 6), ("ballista.time", 51_000),
    ("cannon.cost.coal", 3), ("cannon.cost.iron", 8), ("cannon.cost.gunpowder", 6), ("cannon.time", 51_000),
    ("gong.cost.boards", 8), ("gong.cost.iron", 4), ("gong.cost.gold", 6), ("gong.time", 54_000),
    ("catapult.ammo.cost.stone", 6), ("catapult.ammo.time", 18_000), ("catapult.ammo.output", 6), ("catapult.load", 6),
    ("ballista.ammo.cost.iron", 3), ("ballista.ammo.cost.boards", 6), ("ballista.ammo.time", 27_000),
    ("ballista.ammo.output", 6), ("ballista.load", 6),
    ("cannon.ammo.cost.iron", 3), ("cannon.ammo.cost.gunpowder", 6), ("cannon.ammo.time", 27_000),
    ("cannon.ammo.output", 6), ("cannon.load", 6),
    ("gong.ammo.cost.gold", 0), ("gong.load", 0),
    ("catapult.range", 42), ("ballista.range", 45), ("cannon.range", 48), ("gong.range", 36),
    ("catapult.hit.chance", 50), ("ballista.hit.chance", 75), ("cannon.hit.chance", 90), ("gong.hit.chance", 50),
    ("catapult.shot.step", 36), ("ballista.shot.step", 18), ("cannon.shot.step", 12), ("gong.shot.step", 0),
    // spells
    ("greenthumb.duration", 180_000),
];

/// Of every machine.
#[rustfmt::skip]
const MACHINES: List = &[
    ("health", 200), ("step", 667), ("damage", 25), ("damage.people", 0), ("damage.radius", 0), ("scatter", 0),
    ("range.min", 0), ("attack.time", 5000),
];

/// The tribes of The Settlers IV, which monoSettlers does not have: these numbers are ours, as far
/// from theirs in our usual rules as those of the others are.
#[rustfmt::skip]
const ADOPTED_ECONOMY: List = &[
    ("agavedistillery.time", 10_000), ("agavedistillery.pause", 100),
    ("oilpress.time", 10_000), ("oilpress.pause", 100),
    ("agavefarm.time", 4000), ("agavefarm.time.plant", 4000), ("agavefarm.pause", 4000),
    ("sunflowerfarm.time", 4000), ("sunflowerfarm.time.plant", 4000), ("sunflowerfarm.pause", 4000),
    ("growth.agaves", 330_000), ("growth.sunflowers", 300_000),
    ("battleaxe.share", 45), ("blowgun.share", 45), ("backpackcatapult.share", 45), ("medicbag.share", 45),
    ("battleaxe.stored", 1), ("blowgun.stored", 1), ("backpackcatapult.stored", 1), ("medicbag.stored", 1),
];

/// Their fighters, about as good as pikemen in a mixed army (`examples/duel.rs --mono 1`), and
/// their machines. Thor's hammer hits rarely, but hard, and lives on mana.
#[rustfmt::skip]
const ADOPTED_MILITARY: List = &[
    ("axewarriorl1.health", 175), ("axewarriorl2.health", 228), ("axewarriorl3.health", 290),
    ("axewarriorl1.damage", 37), ("axewarriorl2.damage", 49), ("axewarriorl3.damage", 61),
    ("axewarriorl1.attack.time", 1900), ("axewarriorl2.attack.time", 1900), ("axewarriorl3.attack.time", 1900),
    ("axewarriorl1.step", 381), ("axewarriorl2.step", 381), ("axewarriorl3.step", 381),
    ("blowgunnerl1.health", 122), ("blowgunnerl2.health", 155), ("blowgunnerl3.health", 195),
    ("blowgunnerl1.armour", 25), ("blowgunnerl2.armour", 25), ("blowgunnerl3.armour", 25),
    ("blowgunnerl1.damage", 6), ("blowgunnerl2.damage", 8), ("blowgunnerl3.damage", 10),
    ("blowgunnerl1.attack.time", 1200), ("blowgunnerl2.attack.time", 1200), ("blowgunnerl3.attack.time", 1200),
    ("blowgunnerl1.range.min", 5), ("blowgunnerl2.range.min", 5), ("blowgunnerl3.range.min", 5),
    ("blowgunnerl1.step", 381), ("blowgunnerl2.step", 381), ("blowgunnerl3.step", 381),
    ("backpackcatapultistl1.health", 110), ("backpackcatapultistl2.health", 143), ("backpackcatapultistl3.health", 187),
    ("backpackcatapultistl1.damage", 12), ("backpackcatapultistl2.damage", 16), ("backpackcatapultistl3.damage", 20),
    ("backpackcatapultistl1.attack.time", 2000), ("backpackcatapultistl2.attack.time", 2000),
    ("backpackcatapultistl3.attack.time", 2000),
    ("backpackcatapultistl1.range.min", 4), ("backpackcatapultistl2.range.min", 4), ("backpackcatapultistl3.range.min", 4),
    ("backpackcatapultistl1.step", 427), ("backpackcatapultistl2.step", 427), ("backpackcatapultistl3.step", 427),
    ("medicl1.health", 145), ("medicl2.health", 188), ("medicl3.health", 246),
    ("medicl1.armour", 50), ("medicl2.armour", 50), ("medicl3.armour", 50),
    ("medicl1.damage", 6), ("medicl2.damage", 8), ("medicl3.damage", 10),
    ("medicl1.attack.time", 1000), ("medicl2.attack.time", 1000), ("medicl3.attack.time", 1000),
    ("medicl1.heal", 3), ("medicl2.heal", 4), ("medicl3.heal", 5),
    ("medicl1.step", 381), ("medicl2.step", 381), ("medicl3.step", 381),
    ("thorshammer.cost.boards", 8), ("thorshammer.cost.iron", 6), ("thorshammer.cost.gold", 2), ("thorshammer.time", 54_000),
    ("powderthrower.cost.boards", 8), ("powderthrower.cost.iron", 6), ("powderthrower.time", 51_000),
    ("arrowthrower.cost.boards", 8), ("arrowthrower.cost.iron", 6), ("arrowthrower.time", 51_000),
    ("stonethrower.cost.boards", 7), ("stonethrower.cost.iron", 3), ("stonethrower.cost.stone", 4), ("stonethrower.time", 45_000),
    ("powderthrower.ammo.cost.gunpowder", 6), ("powderthrower.ammo.time", 27_000), ("powderthrower.ammo.output", 6),
    ("powderthrower.load", 6),
    ("arrowthrower.ammo.cost.wood", 3), ("arrowthrower.ammo.cost.coal", 3), ("arrowthrower.ammo.cost.sulfur", 3),
    ("arrowthrower.ammo.time", 27_000), ("arrowthrower.ammo.output", 6), ("arrowthrower.load", 6),
    ("stonethrower.ammo.cost.stone", 6), ("stonethrower.ammo.time", 18_000), ("stonethrower.ammo.output", 6),
    ("stonethrower.load", 6),
    ("thorshammer.range", 40), ("powderthrower.range", 44), ("arrowthrower.range", 45), ("stonethrower.range", 42),
    ("thorshammer.hit.chance", 60), ("powderthrower.hit.chance", 75), ("arrowthrower.hit.chance", 75),
    ("stonethrower.hit.chance", 50),
    ("powderthrower.shot.step", 24), ("arrowthrower.shot.step", 18), ("stonethrower.shot.step", 36),
];

/// The step of everybody who works on the own land, of donkeys and geologists.
const STEP: i32 = 400;

/// Which goods are carried first.
const TRANSPORT: [Good; Good::DROPPABLE] = {
    use Good::*;
    [
        Plank, Stone, Trunk, Iron, Coal, IronOre, Pig, Crop, Flour, Meat, Fish, Bread, Water, Sword, Bow, Spear,
        BattleAxe, Blowgun, BackpackCatapult, MedicBag,
        Blade, Hammer, GoldOre, Scythe, FishingRod, Saw, Pick, Axe, Gold, Keg, Gems, Wine, Mead, Honey, Rice,
        Liquor, Sulfur, GunPowder, Agave, AgaveSpirit, Sunflower, SunflowerOil,
    ]
};

fn economy() -> Changes {
    let walks = |k: &MovableKind| k.needs_own_ground() || matches!(k, MovableKind::Donkey | MovableKind::Geologist);
    let kinds = MovableKind::ALL.iter().filter(|k| **k != MovableKind::WhiteflaggedDonkey && walks(k));
    let steps = kinds.map(|&k| (format!("{}.step", numbers::word(k.name())), STEP));
    let list = ECONOMY.iter().chain(ADOPTED_ECONOMY);
    Changes(list.map(|&(name, value)| (name.to_owned(), value)).chain(steps).collect())
}

fn military() -> Changes {
    let machines =
        ["catapult", "ballista", "cannon", "gong", "thorshammer", "powderthrower", "arrowthrower", "stonethrower"];
    let of_machines = machines.into_iter().flat_map(|m| MACHINES.iter().map(move |&(field, value)| (format!("{m}.{field}"), value)));
    let list = MILITARY.iter().chain(ADOPTED_MILITARY);
    Changes(list.map(|&(name, value)| (name.to_owned(), value)).chain(of_machines).collect())
}

/// Everybody as fast as in the first versions of these rules ([`Options::quick_steps`]).
fn quick_steps() -> Changes {
    let kinds = MovableKind::ALL.iter().filter(|k| **k != MovableKind::WhiteflaggedDonkey);
    Changes(kinds.map(|&k| (format!("{}.step", numbers::word(k.name())), numbers::brisk_step(k))).collect())
}

/// What the options change: the base of a match. Nothing if all are off.
pub fn base(options: &Options) -> Changes {
    let mut base = Changes::default();
    // (first: who has a pace of his own in the other balancing keeps it)
    if options.quick_steps {
        base.0.extend(quick_steps().0);
    }
    if options.mono_economy {
        base.0.extend(economy().0);
    }
    if options.mono_military {
        base.0.extend(military().0);
    }
    if options.fast_trails {
        base.0.insert("trails.step".into(), 83);
    }
    base
}

/// The order in which goods are carried until the player changes it.
pub(crate) fn transport(options: &Options) -> &'static [Good] {
    if options.mono_economy { &TRANSPORT } else { &Good::DEFAULT_PRIORITIES }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numbers::stats;

    /// What is the same in the original is part of our rules, so it is not in the lists, except
    /// for a few numbers they have in common by chance.
    #[test]
    fn the_lists_have_only_what_differs() {
        const BY_CHANCE: [&str; 9] = [
            "farm.time", "winegrower.time.plant", "mines.other", "gold.stored", "swordsmanl3.damage", "bowmanl3.damage",
            "tower.health", "cannon.cost.coal", "cannon.load",
        ];
        let usual = stats();
        let differs = |name: &str, value: i32| usual.iter().any(|s| s.name == name && s.original != value);
        let same: Vec<_> = ECONOMY.iter().chain(MILITARY).filter(|(name, value)| !differs(name, *value)).map(|l| l.0).collect();
        assert_eq!(same, BY_CHANCE);
    }
}
