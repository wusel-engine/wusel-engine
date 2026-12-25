// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of scripts in Widelands. Its data files give every thing a name of its own, which is
//! `wl:<name>` here; every tribe has its own buildings and people. What an add-on brings has no
//! word.

use super::words::What;
use std::collections::HashMap;
use std::sync::LazyLock;

/// By the names of its data files, which a match looks up in what it has read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InWl {
    pub goods: Vec<&'static str>,
    pub houses: Vec<&'static str>,
    pub people: Vec<&'static str>,
    pub ships: bool,
}

const WARES: &str = "\
    amazons_bread armor armor_chain armor_gilded armor_helmet armor_wooden atlanteans_bread ax ax_battle ax_broad ax_bronze ax_sharp ax_warriors \
    balsa barbarians_bread barley basket beer beer_strong blackroot blackroot_flour blackwood boots_hero boots_sturdy boots_swift bread_frisians \
    bread_paddle brick buckets cassavaroot chisel chocolate clay cloth coal cocoa_beans corn cornmeal diamond empire_bread felling_ax fire_tongs \
    firestones fish fishing_net fishing_rod flour fruit fur fur_garment fur_garment_golden fur_garment_old fur_garment_studded gold gold_dust \
    gold_ore gold_thread granite grape grout hammer helmet helmet_golden helmet_mask helmet_warhelm helmet_wooden honey honey_bread hook_pole \
    hunting_bow hunting_spear iron iron_ore ironwood kitchen_tools liana log machete marble marble_column mead meal meat milking_tongs needles \
    pick planks protector_padded quartz ration reed rope rubber saw scrap_iron scrap_metal_mixed scythe shield_advanced shield_steel shovel \
    smoked_fish smoked_meat snack spear spear_advanced spear_hardened spear_heavy spear_stone_tipped spear_war spear_wooden spider_silk \
    spidercloth stone_bowl sword_broad sword_double sword_long sword_short tabard tabard_golden trident_double trident_heavy_double \
    trident_light trident_long trident_steel tunic vest_padded warriors_coat water wheat wine wool";

/// By tribe, whose name comes before each.
const BUILDINGS: [(&str, &str); 5] = [
    ("amazons", "\
        cassava_plantation cassava_root_cooker charcoal_kiln chocolate_brewery cocoa_farm dressmakery ferry_yard food_preserver fortification \
        fortress furnace gardening_center gold_digger_dwelling headquarters hunter_gatherers_hut initiation_site jungle_preservers_hut \
        liana_cutters_hut market observation_tower patrol_post port rare_tree_cutters_hut rare_tree_plantation rope_weaver_booth scouts_hut shipyard \
        stone_workshop stonecutters_hut stonemine tapir_farm tower training_glade treetop_sentry warehouse warriors_dwelling warriors_gathering \
        water_gatherers_hut wilderness_keepers_tent woodcutters_hut"),
    ("atlanteans", "\
        armorsmithy bakery barracks blackroot_farm castle charcoal_kiln coalmine crystalmine dungeon farm ferry_yard fishbreeders_house \
        fishers_house foresters_house gold_spinning_mill goldmine guardhall guardhouse headquarters horsefarm hunters_house ironmine labyrinth \
        market mill port quarry sawmill scouts_house shipyard smelting_works smokery spiderfarm toolsmithy tower tower_high tower_small warehouse \
        weaponsmithy weaving_mill well woodcutters_house"),
    ("barbarians", "\
        ax_workshop bakery barracks barrier battlearena big_inn brewery cattlefarm charcoal_kiln citadel coalmine coalmine_deep coalmine_deeper farm \
        ferry_yard fishers_hut fortress gamekeepers_hut goldmine goldmine_deep goldmine_deeper granitemine headquarters headquarters_interim \
        helmsmithy hunters_hut inn ironmine ironmine_deep ironmine_deeper lime_kiln lumberjacks_hut market metal_workshop micro_brewery port quarry \
        rangers_hut reed_yard scouts_hut sentry shipyard smelting_works tavern tower trainingcamp warehouse warmill weaving_mill well wood_hardener"),
    ("empire", "\
        arena armorsmithy bakery barracks barrier blockhouse brewery castle charcoal_kiln coalmine coalmine_deep colosseum donkeyfarm farm \
        ferry_yard fishers_house foresters_house fortress goldmine goldmine_deep headquarters headquarters_shipwreck hunters_house inn ironmine \
        ironmine_deep lumberjacks_house marblemine marblemine_deep market mill outpost piggery port quarry sawmill scouts_house sentry sheepfarm \
        shipyard smelting_works stonemasons_house tavern toolsmithy tower trainingcamp vineyard warehouse weaponsmithy weaving_mill well winery"),
    ("frisians", "\
        aqua_farm armor_smithy_large armor_smithy_small bakery barracks beekeepers_house berry_farm blacksmithy brewery brick_kiln \
        charcoal_burners_house charcoal_kiln clay_pit coalmine coalmine_deep collectors_house dikers_house drinking_hall farm ferry_yard \
        fishers_house foresters_house fortress furnace goldmine goldmine_deep headquarters honey_bread_bakery hunters_house ironmine ironmine_deep \
        market mead_brewery outpost port quarry recycling_center reed_farm reindeer_farm rockmine rockmine_deep scouts_house sentinel sewing_room \
        shipyard smokery tailors_shop tavern tower training_arena training_camp warehouse weaving_mill well woodcutters_house wooden_tower \
        wooden_tower_high"),
];

/// The same.
const WORKERS: [(&str, &str); 5] = [
    ("amazons", "\
        builder carrier cassava_farmer charcoal_burner cocoa_farmer cook dressmaker ferry geologist gold_digger gold_smelter hunter_gatherer \
        jungle_master jungle_preserver liana_cutter scout shipwright soldier stone_carver stonecutter tapir tapir_breeder trainer wilderness_keeper \
        woodcutter woodcutter_master"),
    ("atlanteans", "\
        armorsmith baker blackroot_farmer builder carrier charcoal_burner farmer ferry fishbreeder fisher forester geologist horse horsebreeder \
        hunter miller miner recruit sawyer scout shipwright smelter smoker soldier spiderbreeder stonecutter toolsmith trainer weaponsmith weaver \
        woodcutter"),
    ("barbarians", "\
        baker blacksmith blacksmith_master brewer brewer_master builder carrier cattlebreeder charcoal_burner farmer ferry fisher gamekeeper \
        gardener geologist helmsmith hunter innkeeper lime_burner lumberjack miner miner_chief miner_master ox ranger recruit scout shipwright \
        smelter soldier stonemason trainer weaver"),
    ("empire", "\
        armorsmith baker brewer builder carpenter carrier charcoal_burner donkey donkeybreeder farmer ferry fisher forester geologist hunter \
        innkeeper lumberjack miller miner miner_master pigbreeder recruit scout shepherd shipwright smelter soldier stonemason toolsmith trainer \
        vinefarmer vintner weaponsmith weaver"),
    ("frisians", "\
        baker baker_master beekeeper berry_farmer blacksmith blacksmith_master brewer brewer_master brickmaker builder carrier charcoal_burner \
        claydigger diker farmer ferry fisher forester fruit_collector geologist hunter landlady miner miner_master reed_farmer reindeer \
        reindeer_breeder scout seamstress seamstress_master shipwright smelter smoker soldier stonemason trainer woodcutter"),
];

fn wares() -> impl Iterator<Item = &'static str> {
    WARES.split(' ').filter(|n| !n.is_empty())
}

/// Every building with its tribe and its name without it.
fn buildings() -> &'static [(&'static str, &'static str, &'static str)] {
    static ALL: LazyLock<Vec<(&str, &str, &str)>> = LazyLock::new(|| of_tribes(&BUILDINGS));
    &ALL
}

fn workers() -> &'static [(&'static str, &'static str, &'static str)] {
    static ALL: LazyLock<Vec<(&str, &str, &str)>> = LazyLock::new(|| of_tribes(&WORKERS));
    &ALL
}

fn of_tribes(table: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str, &'static str)> {
    let names = |t: &(&'static str, &'static str)| {
        let tribe = t.0;
        // (they live as long as the program)
        t.1.split(' ').filter(|n| !n.is_empty()).map(move |n| (&*format!("{tribe}_{n}").leak(), tribe, n)).collect::<Vec<_>>()
    };
    table.iter().flat_map(names).collect()
}

/// The name as it stands here: what is new in the data has none.
pub fn known(name: &str) -> &'static str {
    static ALL: LazyLock<HashMap<&'static str, ()>> =
        LazyLock::new(|| wares().chain(buildings().iter().map(|b| b.0)).chain(workers().iter().map(|w| w.0)).map(|n| (n, ())).collect());
    ALL.get_key_value(name).map_or("", |n| n.0)
}

/// Everything with a name of its own.
pub fn all() -> impl Iterator<Item = (String, What)> {
    let what = |wl: InWl| What { wl, ..What::default() };
    let goods = wares().map(|n| InWl { goods: vec![n], ..InWl::default() });
    let houses = buildings().iter().map(|b| InWl { houses: vec![b.0], ..InWl::default() });
    let people = workers().iter().map(|w| InWl { people: vec![w.0], ..InWl::default() });
    let named = goods.chain(houses).chain(people).map(move |w| {
        let name = w.goods.iter().chain(&w.houses).chain(&w.people).next().copied().unwrap_or_default();
        (format!("wl:{name}"), what(w))
    });
    named.chain([("wl:ship".to_owned(), what(InWl { ships: true, ..InWl::default() }))])
}

/// What the buildings of several games are here, the usual one first.
fn houses_of(word: &str) -> &'static [&'static str] {
    match word {
        "woodcutter" => &["lumberjacks_hut", "lumberjacks_house", "woodcutters_hut", "woodcutters_house"],
        "forester" => &["rangers_hut", "foresters_house", "jungle_preservers_hut"],
        "sawmill" => &["sawmill", "wood_hardener"],
        "stonecutter" => &["quarry", "stonecutters_hut"],
        "well" => &["well", "water_gatherers_hut"],
        "fisher" => &["fishers_hut", "fishers_house"],
        "hunter" => &["hunters_hut", "hunters_house", "hunter_gatherers_hut"],
        "farm" => &["farm", "cassava_plantation"],
        "mill" => &["mill"],
        "bakery" => &["bakery", "cassava_root_cooker"],
        "ranch" => &["piggery"],
        "brewery" => &["micro_brewery", "brewery"],
        "coal_mine" => &["coalmine", "coalmine_deep", "coalmine_deeper"],
        "iron_mine" => &["ironmine", "ironmine_deep", "ironmine_deeper"],
        "gold_mine" => &["goldmine", "goldmine_deep", "goldmine_deeper", "gold_digger_dwelling"],
        "stone_mine" => &["granitemine", "marblemine", "marblemine_deep", "crystalmine", "rockmine", "rockmine_deep", "stonemine"],
        "charcoal_maker" => &["charcoal_kiln", "charcoal_burners_house"],
        "iron_smelter" => &["smelting_works", "furnace"],
        "gold_smelter" => &["smelting_works", "furnace"],
        "toolsmith" => &["metal_workshop", "toolsmithy", "blacksmithy", "stone_workshop"],
        "weaponsmith" => &["ax_workshop", "warmill", "weaponsmithy", "armor_smithy_small", "armor_smithy_large", "stone_workshop"],
        "barracks" => &["barracks", "initiation_site"],
        "storehouse" => &["warehouse"],
        "market" => &["market"],
        "donkey_farm" => &["donkeyfarm", "cattlefarm", "horsefarm", "reindeer_farm", "tapir_farm"],
        "harbour" => &["port"],
        "shipyard" => &["shipyard"],
        "lookout" => &["scouts_hut", "scouts_house"],
        // houses for soldiers, from small to large
        "hut" => &["sentry", "blockhouse", "guardhouse", "wooden_tower", "patrol_post"],
        "guardhouse" => &["barrier", "sentry", "tower_small", "sentinel", "warriors_dwelling"],
        "tower" | "watchtower" => &["tower"],
        "fortress" | "castle" => &["fortress", "citadel", "castle", "fortification"],
        "vineyard" => &["vineyard"],
        "winery" => &["winery"],
        _ => &[],
    }
}

/// Where a word means something else with one of the tribes.
fn is_other(word: &str, tribe: &str, name: &str) -> bool {
    match (word, name) {
        // (that of the Empire is the larger one)
        ("hut", "sentry") => tribe != "barbarians",
        ("guardhouse", "sentry") => tribe != "empire",
        ("guardhouse", "barrier") => tribe != "barbarians",
        // (the Amazons melt only gold)
        ("iron_smelter", "furnace") => tribe == "amazons",
        _ => false,
    }
}

const TOOLS: &str = "felling_ax saw pick shovel hammer scythe fishing_rod fishing_net hunting_spear hunting_bow kitchen_tools bread_paddle \
    fire_tongs hook_pole milking_tongs buckets basket machete chisel needles stone_bowl";

const FOOD: &str = "fish meat smoked_fish smoked_meat barbarians_bread empire_bread atlanteans_bread bread_frisians amazons_bread honey_bread \
    ration snack meal fruit";

fn goods_of(word: &str) -> Vec<&'static str> {
    let list: &'static str = match word {
        "log" => "log",
        "board" => "planks blackwood",
        "stone" => "granite",
        "fish" => "fish",
        "grain" => "wheat barley",
        "flour" => "flour cornmeal blackroot_flour",
        "water" => "water",
        "bread" => "barbarians_bread empire_bread atlanteans_bread bread_frisians amazons_bread",
        "meat" => "meat",
        "beer" => "beer beer_strong",
        "coal" => "coal",
        "iron_ore" => "iron_ore",
        "gold_ore" => "gold_ore gold_dust",
        "iron" => "iron",
        "gold" => "gold",
        "sword" => "sword_short sword_long sword_broad sword_double",
        "shield" => "shield_steel shield_advanced",
        "armour" => "armor armor_helmet armor_chain armor_gilded armor_wooden helmet helmet_mask helmet_warhelm",
        "axe" => "felling_ax",
        "saw" => "saw",
        "pickaxe" => "pick",
        "shovel" => "shovel",
        "hammer" => "hammer",
        "scythe" => "scythe",
        "fishing_rod" => "fishing_rod fishing_net",
        "honey" => "honey",
        "tools" => TOOLS,
        "food" => FOOD,
        _ => "",
    };
    list.split_whitespace().collect()
}

fn people_of(word: &str) -> &'static [&'static str] {
    match word {
        "carrier" => &["carrier"],
        "builder" => &["builder"],
        "swordsman" | "soldiers" => &["soldier"],
        "geologist" => &["geologist"],
        "donkey" => ANIMALS,
        _ => &[],
    }
}

const ANIMALS: &[&str] = &["donkey", "ox", "horse", "reindeer", "tapir"];

fn fights(ware: &str) -> bool {
    ["ax", "spear", "trident", "sword", "helmet", "armor", "shield"].iter().any(|w| ware == *w || ware.starts_with(&format!("{w}_")))
}

fn is_mine(name: &str) -> bool {
    name.contains("mine") || name == "gold_digger_dwelling"
}

const TOWERS: &[&str] = &[
    "sentry", "barrier", "tower", "fortress", "citadel", "blockhouse", "outpost", "castle", "guardhouse", "tower_small", "tower_high", "guardhall", "wooden_tower",
    "wooden_tower_high", "sentinel", "patrol_post", "treetop_sentry", "warriors_dwelling", "observation_tower", "fortification",
];

/// (Carriers are workers as little as soldiers: many of the others can be made out of them.)
fn works(name: &str) -> bool {
    !ANIMALS.contains(&name) && !matches!(name, "carrier" | "builder" | "geologist" | "scout" | "soldier" | "recruit" | "ferry")
}

/// What a word of all games is here, or a group.
pub fn of(word: &str) -> InWl {
    let houses_where = |f: &dyn Fn(&str) -> bool| buildings().iter().filter(|b| f(b.2)).map(|b| b.0).collect();
    let people_where = |f: &dyn Fn(&str) -> bool| workers().iter().filter(|w| f(w.2)).map(|w| w.0).collect();
    let goods = match word {
        "goods" => wares().collect(),
        "weapons" => wares().filter(|w| fights(w)).collect(),
        _ => goods_of(word),
    };
    let houses = match word {
        "buildings" => houses_where(&|_| true),
        "towers" => houses_where(&|n| TOWERS.contains(&n)),
        "headquarters" => houses_where(&|n| n.starts_with("headquarters")),
        "mines" => houses_where(&is_mine),
        _ => {
            let kinds = houses_of(word).iter();
            kinds.flat_map(|&n| buildings().iter().filter(move |b| b.2 == n && !is_other(word, b.1, n)).map(|b| b.0)).collect()
        }
    };
    let people = match word {
        "units" => people_where(&|_| true),
        "workers" => people_where(&works),
        _ => people_where(&|n| people_of(word).contains(&n)),
    };
    InWl { goods, houses, people, ships: matches!(word, "trade_ship" | "ships" | "units") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_name_what_there_is() {
        let words: Vec<&str> = super::super::words::all().iter().map(|w| w.name.as_str()).collect();
        for word in &words {
            for name in houses_of(word) {
                assert!(buildings().iter().any(|b| b.2 == *name), "{word}: {name}");
            }
            for name in goods_of(word) {
                assert!(wares().any(|w| w == name), "{word}: {name}");
            }
            for name in people_of(word) {
                assert!(workers().iter().any(|w| w.2 == *name), "{word}: {name}");
            }
        }
        for name in TOWERS {
            assert!(buildings().iter().any(|b| b.2 == *name), "{name}");
        }
        assert_eq!((known("barbarians_ox"), known("planks"), known("dragon")), ("barbarians_ox", "planks", ""));
    }

    #[test]
    fn every_tribe_has_what_all_need() {
        for word in ["woodcutter", "forester", "stonecutter", "well", "storehouse", "harbour", "shipyard", "hut", "guardhouse", "tower", "castle", "stone_mine", "bakery", "toolsmith"] {
            let own = of(word).houses;
            for (tribe, _) in BUILDINGS {
                assert!(own.iter().any(|n| n.starts_with(tribe)), "{word}: {tribe}");
            }
        }
        assert_eq!(of("hut").houses.len(), 5);
        assert_eq!(of("guardhouse").houses.len(), 5);
        assert_eq!((of("soldiers").people.len(), of("donkey").people.len(), of("weapons").goods.contains(&"felling_ax")), (5, 5, false));
    }

    /// Of the version whose data the reader knows. Set `WUSEL_DATA_WL`.
    #[test]
    fn names_are_those_of_the_data() {
        let Some(folder) = std::env::var_os("WUSEL_DATA_WL") else { return };
        let mut files = wusel_formats_wl::Files::new();
        files.mount("", std::path::Path::new(&folder)).unwrap();
        let data = wusel_formats_wl::load(&files, &[], &wusel_formats_wl::Options::default()).unwrap();
        let there = |of: Vec<&str>, own: Vec<&'static str>| {
            let missing: Vec<_> = of.iter().filter(|n| !own.contains(n) && !matches!(**n, "constructionsite" | "dismantlesite")).collect();
            let gone: Vec<_> = own.iter().filter(|n| !of.contains(n)).collect();
            assert!(missing.is_empty() && gone.is_empty(), "without a word: {missing:?}, not in the data: {gone:?}");
        };
        there(data.wares.iter().map(|w| w.object.name.as_str()).collect(), wares().collect());
        there(data.buildings.iter().map(|b| b.object.name.as_str()).collect(), buildings().iter().map(|b| b.0).collect());
        there(data.workers.iter().map(|w| w.object.name.as_str()).collect(), workers().iter().map(|w| w.0).collect());
        for tower in of("towers").houses {
            assert!(data.building(tower).is_some_and(|b| matches!(data.buildings[b.index()].kind, wusel_formats_wl::model::BuildingKind::MilitarySite(_))), "{tower}");
        }
        let soldiers = data.buildings.iter().filter(|b| matches!(b.kind, wusel_formats_wl::model::BuildingKind::MilitarySite(_))).count();
        assert_eq!(soldiers, of("towers").houses.len());
    }
}
