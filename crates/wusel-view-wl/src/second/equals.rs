// SPDX-License-Identifier: GPL-3.0-or-later

//! What Settlers II has that is most like a thing of Widelands: tables by the names in its data.
//!
//! Each entry is the same thing under any name, or the nearest there is and why ([`Equal::Near`]).
//! Where nothing fits, Widelands' own picture stays ([`Equal::None`]). Widelands' data stays the
//! rule: no stand-in is larger than the ground its building has, and no two wares of a tribe look
//! alike.

use wusel_drawings::{folk, land};
use wusel_formats_s2::content::{Building, Good, Job, MapPicture, Nation, map};
use wusel_formats_s2::map::Resource;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_wl::model::TerrainKind;
use wusel_view_s2::look::{Clothes, NatureInfo, Own, PileInfo, Species, TreePhase, Work};

/// How well a thing of Settlers II fits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Equal<T> {
    Same(T),
    /// Another thing that does the same job or looks alike; why.
    Near(T, &'static str),
    /// Widelands' own picture stays. What a drawing would have to show.
    None(&'static str),
}

impl<T> Equal<T> {
    pub fn thing(self) -> Option<T> {
        match self {
            Self::Same(t) | Self::Near(t, _) => Some(t),
            Self::None(_) => None,
        }
    }

    pub fn why(&self) -> &'static str {
        match self {
            Self::Same(_) => "",
            Self::Near(_, why) | Self::None(why) => why,
        }
    }
}

use Equal::{Near, Same};

/// Which nation of Settlers II a tribe looks like if nobody chooses.
pub fn nation(tribe: &str) -> Nation {
    match tribe {
        "barbarians" | "frisians" => Nation::Vikings,
        "amazons" => Nation::Africans,
        "atlanteans" => Nation::Japanese,
        // (and tribes of add-ons)
        _ => Nation::Romans,
    }
}

/// What lies before the door of a stand-in and tells what house it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heap {
    Nothing,
    /// By its name in Widelands' data.
    Ware(&'static str),
    /// The same with a pick: from a mine that was dug deeper once more.
    Dug(&'static str),
    Good(Good),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct House {
    pub like: Building,
    /// A drawing of ours to be taken if there is one in the manner of the people; then nothing has
    /// to lie before the door, see [`Self::heap`].
    pub own: Option<Own>,
    pub heap: Heap,
    /// What people and animals do at the house that is shown fits this one.
    pub busy: bool,
    /// Only a tent.
    pub tent: bool,
}

/// Which drawing of ours shows the building: for what Settlers II has not, or has only from an
/// add-on that not all of its peoples have pictures of.
fn drawing(tribe: &str, name: &str) -> Option<Own> {
    Some(match name {
        "charcoal_kiln" => Own::Charburner,
        "reed_yard" | "reed_farm" => Own::ReedYard,
        "lime_kiln" | "brick_kiln" => Own::LimeKiln,
        "tavern" => Own::Tavern,
        "inn" => Own::Inn,
        "big_inn" | "drinking_hall" => Own::BigInn,
        "barracks" | "initiation_site" => Own::Barracks,
        "scouts_hut" | "scouts_house" => Own::ScoutHouse,
        "battlearena" | "arena" | "training_camp" | "dungeon" | "warriors_gathering" => Own::Arena,
        "trainingcamp" | "training_arena" | "labyrinth" | "training_glade" => Own::TrainingCamp,
        "colosseum" => Own::Colosseum,
        "helmsmithy" | "armorsmithy" | "armor_smithy_large" => Own::ArmorSmithy,
        "warmill" => Own::WarMill,
        "brewery" if tribe == "barbarians" => Own::SecondBrewery,
        "mead_brewery" | "chocolate_brewery" => Own::SecondBrewery,
        "cassava_root_cooker" => Own::Cook,
        "furnace" if tribe == "amazons" => Own::GoldSmelter,
        "stone_workshop" => Own::StoneWorkshop,
        "weaving_mill" | "rope_weaver_booth" => Own::WeavingMill,
        "dressmakery" | "tailors_shop" => Own::Tailor,
        "sewing_room" => Own::SewingRoom,
        "gold_spinning_mill" => Own::GoldSpinner,
        "spiderfarm" => Own::SpiderFarm,
        "gamekeepers_hut" | "wilderness_keepers_tent" => Own::Gamekeeper,
        "fishbreeders_house" | "aqua_farm" => Own::FishBreeder,
        "smokery" | "food_preserver" => Own::Smokery,
        "blackroot_farm" | "cassava_plantation" => Own::SecondCrop,
        "berry_farm" => Own::BerryFarm,
        "collectors_house" => Own::Collector,
        "beekeepers_house" => Own::Beekeeper,
        "clay_pit" => Own::ClayPit,
        "charcoal_burners_house" => Own::CoalBurner,
        "dikers_house" => Own::Diker,
        "honey_bread_bakery" => Own::SecondBakery,
        "recycling_center" => Own::RecyclingCentre,
        "cocoa_farm" => Own::DrinkFarm,
        "gardening_center" => Own::GardeningCentre,
        "liana_cutters_hut" => Own::LianaCutter,
        "rare_tree_plantation" => Own::RareTrees,
        "rare_tree_cutters_hut" => Own::RareTreeCutter,
        "ferry_yard" => Own::FerryYard,
        "market" => Own::Market,
        "citadel" | "fortification" => Own::Citadel,
        "castle" if tribe == "empire" => Own::Citadel,
        "vineyard" => Own::Vineyard,
        "winery" => Own::Winery,
        "sheepfarm" => Own::SheepFarm,
        "stonemasons_house" => Own::Stonemason,
        "outpost" | "guardhall" => Own::Outpost,
        "barrier" if tribe == "empire" => Own::Barrier,
        "tower" if tribe == "frisians" => Own::HighTower,
        "tower_high" | "observation_tower" => Own::HighTower,
        "wooden_tower_high" | "treetop_sentry" => Own::Sentry,
        _ if name.contains("mine_deep") => Own::DeepMine,
        _ => return None,
    })
}

const fn house(like: Building) -> House {
    House { like, own: None, heap: Heap::Nothing, busy: true, tent: false }
}

fn same(like: Building) -> Equal<House> {
    Same(house(like))
}

fn near(like: Building, heap: &'static str, why: &'static str) -> Equal<House> {
    let heap = if heap.is_empty() { Heap::Nothing } else { Heap::Ware(heap) };
    Near(House { heap, ..house(like) }, why)
}

/// The same with nobody at work before the house: he does something else there.
fn quiet(like: Building, heap: &'static str, why: &'static str) -> Equal<House> {
    match near(like, heap, why) {
        Near(house, why) => Near(House { busy: false, ..house }, why),
        other => other,
    }
}

const SMALL_SOLDIERS: &str = "Settlers II has two small houses for soldiers";
const MORE_TOWERS: &str = "Settlers II has one tower of this size";
const LARGER_CASTLE: &str = "the enhanced fortress; Settlers II has one";
const TRAINING: &str = "nobody trains outside of the headquarters in Settlers II";
const BARRACKS: &str = "soldiers are made in storehouses in Settlers II";
const DEEP: &str = "Settlers II has one mine for each kind of ore";
const KITCHEN: &str = "Settlers II has no kitchens; the butcher's is the nearest";
const TEXTILES: &str = "Settlers II has no textiles; a workshop of the same size";
const PLANTS: &str = "somebody else who plants things around his house";
const ANIMALS: &str = "Settlers II breeds donkeys";
const KILN: &str = "the other house with a furnace";
const BIG_FIELDS: &str = "a farm for something else than corn";
const SCOUT: &str = "the scout of Settlers II sits in his tower";
const ONLY_THERE: &str = "only Widelands has it";
const FERRY: &str = "a small shipyard";

/// `name`: without the tribe before it.
pub fn building(tribe: &str, name: &str) -> Equal<House> {
    let own = drawing(tribe, name);
    match without_drawings(tribe, name) {
        Same(house) => Same(House { own, ..house }),
        Near(house, why) => Near(House { own, ..house }, why),
        none => none,
    }
}

fn without_drawings(tribe: &str, name: &str) -> Equal<House> {
    use Building as B;
    let weapon = match tribe {
        "barbarians" => "ax",
        "empire" => "spear_wooden",
        "atlanteans" => "trident_light",
        "frisians" => "sword_short",
        _ => "spear_wooden",
    };
    match name {
        // --- all tribes
        "headquarters" => same(B::Headquarters),
        "headquarters_interim" | "headquarters_shipwreck" => {
            Near(House { tent: true, ..house(B::Headquarters) }, "the tent of Settlers II's missions")
        }
        "warehouse" => same(B::Storehouse),
        "port" => same(B::Harbor),
        "market" => near(B::Storehouse, "gold", "Settlers II has no trade"),
        "shipyard" => same(B::Shipyard),
        "ferry_yard" => Near(House { heap: Heap::Good(Good::Boat), ..house(B::Shipyard) }, FERRY),
        "barracks" | "initiation_site" => near(B::Storehouse, weapon, BARRACKS),
        "charcoal_kiln" => same(B::Charburner),
        "scouts_hut" | "scouts_house" => near(B::LookoutTower, "", SCOUT),

        // --- soldiers, from small to large
        "sentry" if tribe == "barbarians" => same(B::Barracks),
        "blockhouse" | "guardhouse" | "wooden_tower" | "patrol_post" => same(B::Barracks),
        "sentry" | "tower_small" | "sentinel" => same(B::Guardhouse),
        "wooden_tower_high" | "treetop_sentry" => near(B::LookoutTower, weapon, SMALL_SOLDIERS),
        "barrier" if tribe == "barbarians" => same(B::Guardhouse),
        "warriors_dwelling" => same(B::Guardhouse),
        "outpost" | "guardhall" => near(B::Guardhouse, weapon, "a small house on larger ground"),
        "tower" if tribe == "frisians" => near(B::Watchtower, weapon, "a small house on larger ground"),
        "tower" => same(B::Watchtower),
        "barrier" => near(B::Watchtower, "granite", MORE_TOWERS),
        "tower_high" | "observation_tower" => near(B::Watchtower, weapon, MORE_TOWERS),
        "fortress" => same(B::Fortress),
        "castle" if tribe == "atlanteans" => same(B::Fortress),
        "citadel" | "castle" | "fortification" => near(B::Fortress, weapon, LARGER_CASTLE),

        // --- where they are trained
        "battlearena" => near(B::Fortress, "barbarians_bread", TRAINING),
        "arena" => near(B::Fortress, "fish", TRAINING),
        "colosseum" => near(B::Fortress, "empire_bread", TRAINING),
        "labyrinth" => near(B::Fortress, "atlanteans_bread", TRAINING),
        "training_arena" => near(B::Fortress, "bread_frisians", TRAINING),
        "training_glade" => near(B::Fortress, "chocolate", TRAINING),
        "trainingcamp" if tribe == "barbarians" => near(B::Fortress, "helmet", TRAINING),
        "trainingcamp" => near(B::Fortress, "armor_helmet", TRAINING),
        "dungeon" => near(B::Watchtower, "trident_long", TRAINING),
        "training_camp" => near(B::Watchtower, "sword_long", TRAINING),
        "warriors_gathering" => near(B::Watchtower, "chocolate", TRAINING),

        // --- wood and stone
        "lumberjacks_hut" | "lumberjacks_house" | "woodcutters_hut" | "woodcutters_house" => same(B::Woodcutter),
        "rangers_hut" | "foresters_house" | "jungle_preservers_hut" => same(B::Forester),
        "quarry" | "stonecutters_hut" => same(B::Quarry),
        "sawmill" | "wood_hardener" => same(B::Sawmill),
        "stonemasons_house" => near(B::Quarry, "marble_column", "Settlers II cuts no columns"),
        "liana_cutters_hut" => near(B::Woodcutter, "liana", "cuts something else"),
        "rare_tree_cutters_hut" => near(B::Woodcutter, "ironwood", "cuts special trees"),
        "rare_tree_plantation" => near(B::Forester, "ironwood", PLANTS),
        "gardening_center" => near(B::Forester, "water", PLANTS),

        // --- mines
        "coalmine" => same(B::CoalMine),
        "ironmine" => same(B::IronMine),
        "goldmine" | "gold_digger_dwelling" => same(B::GoldMine),
        "granitemine" | "marblemine" | "crystalmine" | "rockmine" | "stonemine" => same(B::GraniteMine),
        "coalmine_deep" => near(B::CoalMine, "coal", DEEP),
        "coalmine_deeper" => Near(House { heap: Heap::Dug("coal"), ..house(B::CoalMine) }, DEEP),
        "ironmine_deep" => near(B::IronMine, "iron_ore", DEEP),
        "ironmine_deeper" => Near(House { heap: Heap::Dug("iron_ore"), ..house(B::IronMine) }, DEEP),
        "goldmine_deep" => near(B::GoldMine, "gold_ore", DEEP),
        "goldmine_deeper" => Near(House { heap: Heap::Dug("gold_ore"), ..house(B::GoldMine) }, DEEP),
        "marblemine_deep" => near(B::GraniteMine, "marble", DEEP),
        "rockmine_deep" => near(B::GraniteMine, "granite", DEEP),

        // --- food
        "fishers_hut" | "fishers_house" => same(B::Fishery),
        "fishbreeders_house" | "aqua_farm" => near(B::Fishery, "fish", "Settlers II breeds no fish"),
        "hunters_hut" | "hunters_house" | "hunter_gatherers_hut" => same(B::Hunter),
        "gamekeepers_hut" => near(B::Hunter, "wheat", "Settlers II breeds no game"),
        "wilderness_keepers_tent" => near(B::Hunter, "cassavaroot", "Settlers II breeds no game"),
        "collectors_house" => near(B::Woodcutter, "fruit", "a small house of somebody who gathers things"),
        "well" | "water_gatherers_hut" => same(B::Well),
        "farm" => same(B::Farm),
        "blackroot_farm" => near(B::Farm, "blackroot", BIG_FIELDS),
        "cassava_plantation" => near(B::Farm, "cassavaroot", BIG_FIELDS),
        "cocoa_farm" => near(B::Farm, "cocoa_beans", BIG_FIELDS),
        "berry_farm" => near(B::Forester, "fruit", PLANTS),
        "reed_yard" | "reed_farm" => near(B::Forester, "reed", PLANTS),
        "vineyard" => near(B::Brewery, "grape", "Settlers II's own is as large as a farm"),
        "beekeepers_house" => near(B::Forester, "honey", "a small house in the open"),
        "mill" => same(B::Mill),
        "bakery" => same(B::Bakery),
        "honey_bread_bakery" => near(B::Bakery, "honey_bread", "a second bakery"),
        "cassava_root_cooker" => near(B::Bakery, "", "makes the bread of the Amazons"),
        "piggery" => same(B::PigFarm),
        "brewery" if tribe == "barbarians" => near(B::Brewery, "beer_strong", "a second brewery"),
        "brewery" | "micro_brewery" => same(B::Brewery),
        "mead_brewery" => near(B::Brewery, "mead", "a second brewery"),
        "winery" => same(B::Winery),
        "chocolate_brewery" => near(B::Brewery, "chocolate", "makes another drink"),
        "tavern" => near(B::Slaughterhouse, "ration", KITCHEN),
        "inn" => near(B::Slaughterhouse, "snack", KITCHEN),
        "big_inn" | "drinking_hall" => near(B::Slaughterhouse, "meal", KITCHEN),
        "food_preserver" => near(B::Slaughterhouse, "ration", KITCHEN),
        "smokery" => near(B::Slaughterhouse, "smoked_fish", "Settlers II smokes nothing"),

        // --- animals
        "donkeyfarm" => same(B::DonkeyBreeding),
        "cattlefarm" | "horsefarm" | "reindeer_farm" | "tapir_farm" => near(B::DonkeyBreeding, "", ANIMALS),
        "sheepfarm" => quiet(B::PigFarm, "wool", "Settlers II breeds pigs and donkeys"),
        "spiderfarm" => quiet(B::PigFarm, "spider_silk", "Settlers II breeds pigs and donkeys"),

        // --- metal
        "smelting_works" => same(B::IronSmelter),
        "furnace" if tribe == "amazons" => near(B::Mint, "", "melts gold, as the mint does"),
        "furnace" => same(B::IronSmelter),
        "metal_workshop" | "toolsmithy" | "blacksmithy" => same(B::Metalworks),
        "stone_workshop" => near(B::Metalworks, "", "makes tools, from stone"),
        "recycling_center" => near(B::Metalworks, "scrap_metal_mixed", "Settlers II throws nothing away"),
        "ax_workshop" | "weaponsmithy" | "armor_smithy_small" => same(B::Armory),
        "warmill" => near(B::Armory, "ax_broad", "a second armoury"),
        "helmsmithy" => near(B::Armory, "helmet", "a second armoury"),
        "armorsmithy" if tribe == "atlanteans" => near(B::Armory, "shield_steel", "a second armoury"),
        "armorsmithy" => near(B::Armory, "armor_helmet", "a second armoury"),
        "armor_smithy_large" => near(B::Armory, "helmet_golden", "a second armoury"),

        // --- earth and fire
        "lime_kiln" => quiet(B::Mint, "grout", KILN),
        "brick_kiln" => quiet(B::Mint, "brick", KILN),
        "charcoal_burners_house" => near(B::Forester, "coal", "the charburner without a kiln"),
        "clay_pit" => near(B::Quarry, "clay", "digs something else out of the ground"),
        "dikers_house" => near(B::Quarry, "log", "Settlers II builds no dikes"),

        // --- cloth
        "weaving_mill" if tribe == "atlanteans" => quiet(B::Sawmill, "spidercloth", TEXTILES),
        "weaving_mill" => quiet(B::Sawmill, "cloth", TEXTILES),
        "rope_weaver_booth" => quiet(B::Sawmill, "rope", TEXTILES),
        "dressmakery" => quiet(B::Sawmill, "tunic", TEXTILES),
        "sewing_room" => quiet(B::Sawmill, "fur_garment", TEXTILES),
        "tailors_shop" => quiet(B::Sawmill, "fur_garment_golden", TEXTILES),
        "gold_spinning_mill" => near(B::Hunter, "gold_thread", "Settlers II spins nothing; a small house"),
        _ => Equal::None("not known"),
    }
}

/// Who walks there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Worker(Job),
    /// A soldier; the rank comes from what he has learned.
    Soldier,
    Carrier,
    /// A pack animal.
    Donkey,
    Ferry,
}

/// `name`: without the tribe before it.
pub fn worker(name: &str) -> Equal<Who> {
    use Job as J;
    let same = |job| Same(Who::Worker(job));
    let near = |job, why| Near(Who::Worker(job), why);
    match name {
        "carrier" => Same(Who::Carrier),
        "soldier" => Same(Who::Soldier),
        "ferry" => Same(Who::Ferry),
        "donkey" => Same(Who::Donkey),
        "ox" | "horse" | "reindeer" | "tapir" => Near(Who::Donkey, "the pack animal of Settlers II"),
        "builder" => same(J::Builder),
        "geologist" => same(J::Geologist),
        "scout" => same(J::Scout),
        "shipwright" => same(J::Shipwright),
        "recruit" => near(J::Helper, "no soldier yet"),
        "trainer" => near(J::Officer, "an old soldier"),

        "lumberjack" | "woodcutter" | "woodcutter_master" => same(J::Woodcutter),
        "liana_cutter" => near(J::Woodcutter, "cuts something else"),
        "ranger" | "forester" | "jungle_preserver" | "jungle_master" => same(J::Forester),
        "stonemason" | "stonecutter" => same(J::Stonemason),
        "carpenter" | "sawyer" => same(J::Carpenter),
        "miner" | "miner_chief" | "miner_master" | "gold_digger" => same(J::Miner),
        "claydigger" => near(J::Planer, "works with a shovel"),
        "diker" => near(J::Planer, "works with a shovel"),

        "fisher" => same(J::Fisher),
        "fishbreeder" => near(J::Fisher, "breeds what the other one catches"),
        "hunter" | "hunter_gatherer" => same(J::Hunter),
        "gamekeeper" | "wilderness_keeper" => near(J::Hunter, "breeds what the other one shoots"),
        "farmer" => same(J::Farmer),
        "blackroot_farmer" | "berry_farmer" | "cassava_farmer" | "cocoa_farmer" | "reed_farmer" | "gardener" => {
            near(J::Farmer, "grows something else")
        }
        "vinefarmer" => same(J::Winegrower),
        "fruit_collector" => near(J::Farmer, "gathers instead of growing"),
        "beekeeper" => near(J::Helper, "nobody keeps bees in Settlers II"),
        "miller" => same(J::Miller),
        "baker" | "baker_master" => same(J::Baker),
        "cook" | "innkeeper" | "landlady" => near(J::Baker, "nobody else works in a kitchen"),
        "smoker" => near(J::Butcher, "works with meat"),
        "brewer" | "brewer_master" => same(J::Brewer),
        "vintner" => same(J::Vintner),
        "pigbreeder" => same(J::PigBreeder),
        "shepherd" => near(J::PigBreeder, "breeds other animals"),
        "spiderbreeder" => near(J::PigBreeder, "breeds other animals"),
        "donkeybreeder" => same(J::DonkeyBreeder),
        "cattlebreeder" | "horsebreeder" | "reindeer_breeder" | "tapir_breeder" => {
            near(J::DonkeyBreeder, "breeds other animals to carry things")
        }

        "charcoal_burner" => same(J::CharBurner),
        "lime_burner" | "brickmaker" => near(J::IronFounder, "works at a furnace"),
        "smelter" => same(J::IronFounder),
        "gold_smelter" => near(J::Minter, "works with gold"),
        "blacksmith" | "blacksmith_master" | "toolsmith" => same(J::Metalworker),
        "stone_carver" => near(J::Metalworker, "makes tools, from stone"),
        "weaponsmith" => same(J::Armorer),
        "armorsmith" | "helmsmith" => near(J::Armorer, "makes armour instead of weapons"),
        "weaver" | "seamstress" | "seamstress_master" | "dressmaker" => {
            near(J::Helper, "nobody works with cloth in Settlers II")
        }
        _ => Near(Who::Worker(J::Helper), "not known"),
    }
}

/// Whom Settlers II does not have and we have drawn; [`worker`] says as whom other
/// looks show him.
pub fn clothes(name: &str) -> Option<Clothes> {
    let trade = folk::Trade::of_widelands(name).map(|trade| Clothes::Trade { trade, tool: true });
    trade.or_else(|| folk::Beast::of_widelands(name).map(Clothes::Beast))
}

/// What a worker does out in the land, by the name of his animation and of the program it is in.
pub fn work(job: Job, animation: &str, program: &str) -> Option<Work> {
    let rests = animation == "idle" || animation.starts_with("release");
    match job {
        // (he stands beside the animal; there is no other picture of it)
        Job::Hunter if program == "hunt" => Some(Work::Gut),
        Job::Hunter | Job::Fisher if animation.starts_with("fish") => Some(Work::Fish { caught: true }),
        _ if rests => None,
        Job::Woodcutter => Some(Work::Chop),
        Job::Stonemason => Some(Work::Quarry),
        Job::Forester => Some(Work::Plant),
        Job::Farmer | Job::Winegrower if program.starts_with("plant") => Some(Work::Sow),
        Job::Farmer | Job::Winegrower | Job::CharBurner => Some(Work::Harvest),
        Job::Geologist => Some(Work::Dig),
        Job::Shipwright => Some(Work::BuildShip),
        Job::Planer => Some(Work::Level),
        _ => None,
    }
}

/// Two wares of one tribe never look alike, so many keep their own picture.
pub fn ware(name: &str) -> Equal<Good> {
    use Good as G;
    match name {
        "log" => Same(G::Wood),
        "planks" => Same(G::Boards),
        "blackwood" => Near(G::Boards, "the boards of the Barbarians"),
        "granite" => Same(G::Stones),
        "coal" => Same(G::Coal),
        "iron_ore" => Same(G::IronOre),
        "gold_ore" => Same(G::Gold),
        "iron" => Same(G::Iron),
        "gold" => Near(G::Coins, "gold as Settlers II's soldiers get it"),
        "water" => Same(G::Water),
        "fish" => Same(G::Fish),
        "meat" => Same(G::Meat),
        "smoked_meat" => Near(G::Ham, "meat that was prepared"),
        "wheat" => Same(G::Grain),
        "barley" => Near(G::Grain, "other corn"),
        "corn" => Near(G::Grain, "other corn"),
        "flour" => Same(G::Flour),
        "cornmeal" => Near(G::Flour, "of other corn"),
        "barbarians_bread" | "empire_bread" | "atlanteans_bread" | "bread_frisians" => Same(G::Bread),
        "amazons_bread" => Near(G::Bread, "from cassava"),
        "beer" => Same(G::Beer),
        "wine" => Same(G::Wine),
        "grape" => Same(G::Grapes),
        "fur" => Near(G::Skins, "of an addon for Settlers II"),
        "armor" => Near(G::Armor, "of an addon for Settlers II"),
        "felling_ax" => Same(G::Axe),
        "saw" => Same(G::Saw),
        "pick" => Same(G::PickAxe),
        "shovel" => Same(G::Shovel),
        "hammer" => Same(G::Hammer),
        "fire_tongs" => Same(G::Tongs),
        "scythe" => Same(G::Scythe),
        "fishing_rod" => Same(G::RodAndLine),
        "fishing_net" => Near(G::RodAndLine, "the Atlanteans have no rods"),
        "hunting_bow" => Same(G::Bow),
        "hunting_spear" => Near(G::Bow, "the weapon of Settlers II's hunters"),
        "bread_paddle" => Near(G::RollingPin, "the baker's tool"),
        "kitchen_tools" => Near(G::Cleaver, "the tool of whoever cooks"),
        "sword_short" => Same(G::Sword),
        "shield_steel" => Near(G::ShieldJapanese, "the shield of the Japanese"),
        _ => Equal::None("Settlers II has nothing like it"),
    }
}

/// Things that nobody owns and what grows on fields.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plant {
    Nature(NatureInfo),
    /// Ships are built here.
    Ship,
    /// Burns for so long as its program says.
    Fire,
}

fn lies(n: usize) -> Plant {
    Plant::Nature(NatureInfo::Decoration(MapPicture::Map(n)))
}

fn of_mission(file: usize, index: usize) -> Plant {
    Plant::Nature(NatureInfo::Decoration(MapPicture::Mission { file, index }))
}

/// The tree of Settlers II (0-8) that is most like a species of Widelands. The same number is
/// another plant in each landscape: the last ones are for the wasteland, where each has a number
/// of its own.
fn tree(species: &str) -> Equal<u8> {
    match species {
        "spruce_summer" => Same(0),
        "birch_summer" => Same(1),
        "oak_summer" => Same(2),
        "palm_coconut_desert" => Same(3),
        "palm_date_desert" => Same(4),
        "alder_summer" => Near(6, "tall and narrow"),
        "aspen_summer" => Near(1, "light bark"),
        "beech_summer" => Near(2, "a broad crown"),
        "larch_summer" => Near(8, "another tree with needles"),
        "maple_winter" => Near(2, "a broad crown"),
        "rowan_summer" => Near(7, "colourful"),
        "palm_borassus_desert" => Near(3, "another palm"),
        "palm_oil_desert" => Near(4, "another palm"),
        "palm_roystonea_desert" => Near(3, "another palm"),
        "cirrus_wasteland" => Near(6, "strange plants of the wasteland"),
        "liana_wasteland" => Near(1, "strange plants of the wasteland"),
        "twine_wasteland" => Near(0, "strange plants of the wasteland"),
        "umbrella_green_wasteland" => Near(4, "strange plants of the wasteland"),
        "umbrella_red_wasteland" => Near(3, "strange plants of the wasteland"),
        "mushroom_dark_wasteland" => Near(8, "strange plants of the wasteland"),
        "mushroom_green_wasteland" => Near(2, "strange plants of the wasteland"),
        "mushroom_red_wasteland" => Near(7, "strange plants of the wasteland"),
        _ if species.starts_with("ironwood_") => Near(2, "a rare tree with a broad crown"),
        _ if species.starts_with("rubber_") => Near(6, "a rare tree, tall and narrow"),
        _ if species.starts_with("balsa_") => Near(1, "a rare tree, light"),
        _ => Equal::None("not known"),
    }
}

/// The trees that only the amazons plant: 0 ironwood, 1 rubber, 2 balsa. [`tree`] says what they look like where there
/// is nothing better.
pub fn rare(name: &str) -> Option<u8> {
    ["ironwood_", "rubber_", "balsa_"].iter().position(|kind| name.starts_with(kind)).map(|kind| kind as u8)
}

/// The number at the end of a name, from 0.
fn last_number(name: &str) -> usize {
    let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    name[name.len() - digits..].parse().unwrap_or(0)
}

pub fn immovable(name: &str) -> Equal<Plant> {
    let nature = |n| Same(Plant::Nature(n));
    let nth = |list: &[usize]| lies(list[last_number(name).saturating_sub(1) % list.len()]);
    if let Some((thing, stage)) = land::of_widelands(name) {
        return nature(NatureInfo::Drawn(thing, stage));
    }
    if let Some((species, age)) = name.rsplit_once('_') {
        let phase = match age {
            "sapling" => Some(TreePhase::Young { size: 0, growing: None }),
            "pole" => Some(TreePhase::Young { size: 1, growing: None }),
            "mature" => Some(TreePhase::Young { size: 2, growing: None }),
            "old" => Some(TreePhase::Grown),
            _ => None,
        };
        if let Some(phase) = phase {
            let plant = |kind| Plant::Nature(NatureInfo::Tree { kind, phase });
            return match tree(species) {
                Same(kind) => Same(plant(kind)),
                Near(kind, why) => Near(plant(kind), why),
                Equal::None(_) => Equal::None(ONLY_THERE),
            };
        }
        let size = ["tiny", "small", "medium", "ripe"].iter().position(|a| *a == age);
        let field = |kind: u8, why: &'static str| {
            let plant = match (size, age) {
                (Some(size), _) => Plant::Nature(NatureInfo::Grain { kind, size: size as u8, growing: None }),
                (None, _) => lies(map::CUT_FIELD + 5 * usize::from(kind)),
            };
            if why.is_empty() { Same(plant) } else { Near(plant, why) }
        };
        match (species, size) {
            ("wheatfield", _) => return field(0, ""),
            ("barleyfield", _) => return field(1, "other corn"),
            ("cornfield", _) => return field(1, "other corn"),
            ("reedfield", Some(size)) => {
                return Near(if size < 2 { lies([515, 545][size]) } else { lies(514) }, "reed of the map");
            }
            ("grapevine", Some(size)) => {
                return nature(NatureInfo::Vine { kind: 0, size: size as u8, growing: None });
            }
            _ => {}
        }
    }
    if let Some((_, sign)) = name.split_once("_resi_") {
        let amount = if sign.ends_with('1') { 2 } else { 6 };
        let found = match sign.trim_end_matches(['1', '2', '_']) {
            "coal" => Some((Resource::Coal, amount)),
            "iron" => Some((Resource::Iron, amount)),
            "gold" => Some((Resource::Gold, amount)),
            "stones" => Some((Resource::Granite, amount)),
            "water" => Some((Resource::Water, amount)),
            _ => None,
        };
        return nature(NatureInfo::Sign { found, fading: None });
    }
    if name.ends_with("_shipconstruction") {
        return Same(Plant::Ship);
    }
    if let Some((_, size)) = name.split_once("_rocks") {
        let size = size.parse().unwrap_or(1u8).clamp(1, 6) - 1;
        return nature(NatureInfo::Granite { kind: 0, size });
    }
    match name {
        "destroyed_building" => Same(Plant::Fire),
        "ashes" => nature(NatureInfo::Ashes),
        "pond_burning" => nature(NatureInfo::Pile(PileInfo::Smouldering)),
        "pond_coal" => nature(NatureInfo::Pile(PileInfo::Harvest(0))),
        "bush1" | "bush2" | "bush3" | "bush4" | "bush5" => Same(nth(&[510, 542, 543, 544, 556])),
        "cactus1" | "cactus2" | "cactus3" | "cactus4" => Same(nth(&[512, 513])),
        "deadtree1" | "deadtree4" | "deadtree7" => Same(lies(506)),
        "deadtree2" | "deadtree5" => Same(of_mission(1, 20)),
        "deadtree3" | "deadtree6" => Same(of_mission(1, 22)),
        "fallentree" => Same(lies(505)),
        "grass1" | "grass2" | "grass3" => Same(nth(&[515, 545, 546])),
        "mushroom1" | "mushroom2" => Same(nth(&[500, 501])),
        "pebble1" | "pebble2" | "pebble3" | "pebble4" | "pebble5" | "pebble6" => {
            Same(nth(&[502, 503, 504, 551, 552, 553]))
        }
        "debris00" | "debris01" | "debris02" => Near(nth(&[554, 555]), "stones that lie about"),
        "skeleton1" | "skeleton2" | "skeleton3" | "skeleton4" => Same(nth(&[547, 548, 507, 508])),
        "snowman" => Same(lies(559)),
        _ if name.starts_with("standing_stone") => {
            let number = name["standing_stone".len()..].bytes().next().map_or(0, |b| usize::from(b.saturating_sub(b'1')));
            Same(of_mission(1, number * 2 % 14))
        }
        _ => Equal::None(ONLY_THERE),
    }
}

/// `winter`: there is snow. Then its bear can be white.
pub fn critter(name: &str, winter: bool) -> Equal<Species> {
    match name {
        "bunny" if winter => Same(Species::WhiteRabbit),
        "bunny" => Same(Species::GreyRabbit),
        "fox" => Same(Species::Fox),
        "stag" => Same(Species::Stag),
        "deer" => Same(Species::Deer),
        "duck" => Same(Species::Duck),
        "sheep" => Same(Species::Sheep),
        "brownbear" if winter => Near(Species::PolarBear, "the bear of the winter"),
        "chamois" => Near(Species::Deer, "climbs better"),
        "moose" | "reindeer" => Near(Species::Stag, "another one with antlers"),
        "wolf" | "lynx" | "marten" => Near(Species::Fox, "another beast of prey"),
        _ => Equal::None("no animal of Settlers II is like it"),
    }
}

/// Where nothing but animals of Settlers II can be shown: one for each that [`critter`] has none for.
pub fn nearest_critter(name: &str) -> Species {
    match name {
        "badger" => Species::Fox,
        "wildboar" | "brownbear" => Species::PolarBear,
        // (elk, wisent and whatever an add-on may have)
        _ => Species::Stag,
    }
}

/// The ground of Settlers II: the same numbers in each of its landscapes.
pub fn terrain(name: &str, kind: TerrainKind) -> u8 {
    match name {
        "summer_meadow1" | "meadow" | "tundra_taiga" | "ashes1" | "hardground3" => 8,
        "summer_meadow2" | "mountainmeadow" | "winter_taiga2" | "hardground2" => 9,
        "summer_meadow3" | "highmountainmeadow" | "desert_steppe" | "winter_taiga1" | "hardground1" => 10,
        "summer_meadow4" | "winter_taiga3" => 15,
        "summer_steppe" | "winter_tundra" | "hardground4" => 0,
        "summer_steppe_barren" | "drysoil" | "desert4" | "ashes2" => 14,
        "summer_mountain_meadow" | "snow" | "hardlava" => 18,
        "summer_beach" | "desert_beach" | "winter_beach" | "wasteland_beach" | "desert1" | "ice" => 4,
        "desert2" | "desert3" => 7,
        "summer_swamp" | "ice_floes" | "ice_floes2" => 3,
        "summer_snow" => 2,
        "lava" => 16,
        "lava-stone1" => 20,
        "lava-stone2" => 21,
        _ => match kind {
            TerrainKind::Arable => 8,
            TerrainKind::Walkable => 4,
            TerrainKind::Water => 5,
            TerrainKind::Unreachable => 16,
            TerrainKind::Unwalkable => 3,
            // the higher the number, the darker the rock in both games; Widelands' wasteland is
            // nearly black
            TerrainKind::Mineable if name.starts_with("wasteland") => [12, 12, 13, 12, 13][last_number(name).min(4)],
            TerrainKind::Mineable => [1, 1, 11, 12, 13][last_number(name).min(4)],
        },
    }
}

/// The landscape a kind of ground belongs to.
pub fn landscape(terrain: &str) -> Option<Landscape> {
    let starts = |all: &[&str]| all.iter().any(|a| terrain.starts_with(a));
    match () {
        _ if starts(&["winter_", "tundra", "snow", "ice"]) => Some(Landscape::Winterworld),
        _ if starts(&["ashes", "hard", "lava", "wasteland"]) => Some(Landscape::Wasteland),
        // (water is no hint)
        _ if terrain.ends_with("water") => None,
        _ => Some(Landscape::Greenland),
    }
}

/// A sum in which stones are for the walls, everything else for the frame.
pub fn is_stone(ware: &str) -> bool {
    matches!(ware, "granite" | "marble" | "marble_column" | "brick" | "grout" | "clay" | "diamond" | "quartz")
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_drawings::land::Thing;

    #[test]
    fn numbers_at_the_end() {
        assert_eq!(["bush5", "debris00", "grass", "winter_mountain3"].map(last_number), [5, 0, 0, 3]);
    }

    #[test]
    fn ages_and_signs() {
        let tree = |name| match immovable(name).thing() {
            Some(Plant::Nature(NatureInfo::Tree { kind, phase })) => Some((kind, phase)),
            _ => None,
        };
        assert_eq!(tree("oak_summer_old"), Some((2, TreePhase::Grown)));
        assert_eq!(tree("oak_summer_pole"), Some((2, TreePhase::Young { size: 1, growing: None })));
        assert_eq!(tree("cocoa_tree_old"), None);
        let drawn = |name| match immovable(name).thing() {
            Some(Plant::Nature(NatureInfo::Drawn(thing, stage))) => Some((thing, stage)),
            _ => None,
        };
        assert_eq!(drawn("cocoa_tree_old"), Some((Thing::Cocoa, 3)));
        assert_eq!(drawn("blackrootfield_harvested"), Some((Thing::Blackroot, 4)));
        assert_eq!(["pond_dry", "pond_burning", "wheatfield_ripe"].map(drawn), [Some((Thing::Pond, 0)), None, None]);
        let sign = |name| match immovable(name).thing() {
            Some(Plant::Nature(NatureInfo::Sign { found, .. })) => found,
            _ => panic!("{name}"),
        };
        assert_eq!(sign("empire_resi_none"), None);
        assert_eq!(sign("empire_resi_stones_2"), Some((Resource::Granite, 6)));
        assert_eq!(sign("frisians_resi_coal_1"), Some((Resource::Coal, 2)));
        assert_eq!(immovable("wheatfield_harvested"), Same(lies(map::CUT_FIELD)));
        assert_eq!(immovable("greenland_rocks6"), Same(Plant::Nature(NatureInfo::Granite { kind: 0, size: 5 })));
    }
}
